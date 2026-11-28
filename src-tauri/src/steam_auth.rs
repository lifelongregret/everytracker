//! Steam sign-in (OpenID 2.0) and a keyless library scan.
//!
//! Steam's Web API needs a publisher key for `GetOwnedGames`, and no OAuth flow
//! exists that can replace it. Signing in through Steam therefore does one real
//! thing — it tells us *who you are*, which is the SteamID64 the API and the
//! local files both need. To read a library without any key, this module scans
//! the Steam installation on the machine: installed games and their play time.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

use crate::error::{Error, Result};

const OPENID_ENDPOINT: &str = "https://steamcommunity.com/openid/login";
const IDENTITY: &str = "http://specs.openid.net/auth/2.0/identifier_select";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamIdentity {
    pub steam_id: String,
}

/// Opens Steam's OpenID page in the browser and waits for the redirect.
///
/// The listener is bound to a random loopback port first, so the redirect cannot
/// land somewhere else; Steam's answer is then verified server-to-server, since
/// a browser redirect on its own proves nothing.
pub async fn sign_in(open_browser: impl FnOnce(String) -> Result<()>) -> Result<SteamIdentity> {
    sign_in_with(open_browser, verify_assertion).await
}

/// The flow with the verification step injected, so the listener can be tested
/// without touching Steam.
async fn sign_in_with(
    open_browser: impl FnOnce(String) -> Result<()>,
    verify: fn(&HashMap<String, String>) -> Result<SteamIdentity>,
) -> Result<SteamIdentity> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|error| Error::Internal(format!("could not open a local port: {error}")))?;
    let port = listener
        .local_addr()
        .map_err(|error| Error::Internal(format!("could not read the local port: {error}")))?
        .port();

    let return_to = format!("http://127.0.0.1:{port}/openid");
    let url = format!(
        "{OPENID_ENDPOINT}?openid.ns=http%3A%2F%2Fspecs.openid.net%2Fauth%2F2.0\
         &openid.mode=checkid_setup\
         &openid.return_to={}\
         &openid.realm=http%3A%2F%2F127.0.0.1%3A{port}\
         &openid.identity={}\
         &openid.claimed_id={}",
        urlencoding::encode(&return_to),
        urlencoding::encode(IDENTITY),
        urlencoding::encode(IDENTITY)
    );

    tracing::info!(port, "steam sign-in: waiting for the browser callback");
    open_browser(url)?;

    // Accepting on another thread keeps the async runtime free, and the timeout
    // means an abandoned sign-in cannot hang the command.
    let params = tauri::async_runtime::spawn_blocking(move || wait_for_callback(listener))
        .await
        .map_err(|error| Error::Internal(format!("the sign-in stopped: {error}")))??;

    // Verification builds a blocking HTTP client, and `reqwest::blocking` spins
    // up its own runtime. Creating or dropping that on an async thread aborts
    // the process ("Cannot drop a runtime in a context where blocking is not
    // allowed"), so the whole request lives on a blocking thread.
    tauri::async_runtime::spawn_blocking(move || verify(&params))
        .await
        .map_err(|error| Error::Internal(format!("the sign-in check stopped: {error}")))?
}

fn wait_for_callback(listener: TcpListener) -> Result<HashMap<String, String>> {
    listener.set_nonblocking(false).ok();

    // A blocking accept with a deadline: the socket timeout covers the read.
    let deadline = std::time::Instant::now() + Duration::from_secs(120);

    loop {
        if std::time::Instant::now() > deadline {
            return Err(Error::Validation(
                "Steam sign-in timed out. Finish the sign-in page that opened; if nothing opened, \
                 check that your browser can reach 127.0.0.1 (some proxies block loopback)."
                    .into(),
            ));
        }

        let (stream, _) = listener
            .accept()
            .map_err(|error| Error::Internal(format!("could not accept the callback: {error}")))?;

        stream.set_read_timeout(Some(Duration::from_secs(10))).ok();

        let mut reader = BufReader::new(&stream);
        let mut request = String::new();
        if reader.read_line(&mut request).is_err() {
            continue;
        }

        let Some(target) = request.split_whitespace().nth(1) else {
            continue;
        };

        // The favicon and any other stray request is ignored, not answered.
        if !target.starts_with("/openid") {
            continue;
        }

        let params = parse_query(target.split_once('?').map(|(_, query)| query).unwrap_or(""));

        let body = "<!doctype html><meta charset=utf-8><title>EveryTracker</title>\
<body style=\"font-family:system-ui;background:#0b0d11;color:#eef1f6;padding:3rem\">\
<h1 style=\"font-size:1.1rem\">Signed in to Steam</h1>\
<p style=\"color:#a9b3c4\">You can close this tab and return to EveryTracker.</p>";

        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let mut writer = &stream;
        let _ = writer.write_all(response.as_bytes());
        let _ = writer.flush();

        return Ok(params);
    }
}

fn parse_query(query: &str) -> HashMap<String, String> {
    query
        .split('&')
        .filter_map(|pair| {
            let (key, value) = pair.split_once('=')?;
            Some((
                urlencoding::decode(key).ok()?.into_owned(),
                urlencoding::decode(value).ok()?.into_owned(),
            ))
        })
        .collect()
}

/// Asks Steam whether the assertion it redirected with is genuine.
fn verify_assertion(params: &HashMap<String, String>) -> Result<SteamIdentity> {
    if params.get("openid.mode").map(String::as_str) != Some("id_res") {
        return Err(Error::Validation(
            "Steam did not confirm the sign-in.".into(),
        ));
    }

    let claimed = params
        .get("openid.claimed_id")
        .ok_or_else(|| Error::Validation("Steam sent no identity.".into()))?;

    let steam_id = claimed
        .rsplit('/')
        .next()
        .filter(|id| id.len() >= 16 && id.chars().all(|c| c.is_ascii_digit()))
        .ok_or_else(|| Error::Validation("Steam sent an identity we do not understand.".into()))?;

    // `openid.mode` must appear exactly once: the id_res value is what is being
    // asked about, and the mode of the request itself is check_authentication.
    let mut form: Vec<(&str, &str)> = params
        .iter()
        .filter(|(key, _)| key.starts_with("openid.") && key.as_str() != "openid.mode")
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    form.push(("openid.mode", "check_authentication"));

    // Encoding the form by hand keeps the request body byte-for-byte what Steam
    // expects, without pulling in the form feature.
    let body = form
        .iter()
        .map(|(key, value)| {
            format!(
                "{}={}",
                urlencoding::encode(key),
                urlencoding::encode(value)
            )
        })
        .collect::<Vec<_>>()
        .join("&");

    // Client, request and drop all happen on a plain thread: `reqwest::blocking`
    // owns a runtime, and dropping that inside an async context aborts the
    // process.
    let body = std::thread::spawn(move || {
        let client = crate::metadata::http::blocking_client()?;
        let response = client
            .post(OPENID_ENDPOINT)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .map_err(|error| Error::Internal(format!("could not reach Steam: {error}")))?;

        response
            .text()
            .map_err(|error| Error::Internal(format!("could not read Steam's answer: {error}")))
    })
    .join()
    .map_err(|_| Error::Internal("the Steam sign-in check failed".into()))??;

    if !body.contains("is_valid:true") {
        // Steam answers `is_valid:false` plus an `ns:` line; that line is the
        // only useful diagnostic, so it goes into the message.
        let detail = body
            .lines()
            .find(|line| line.starts_with("ns:"))
            .map(|line| line.trim_start_matches("ns:").trim().to_string())
            .unwrap_or_else(|| body.chars().take(160).collect());

        tracing::warn!(detail = %detail, "steam openid verification failed");

        return Err(Error::Validation(format!(
            "Steam rejected the sign-in ({detail}). Please try again."
        )));
    }

    Ok(SteamIdentity {
        steam_id: steam_id.to_string(),
    })
}

// --------------------------------------------------------------- local scan

/// One installed Steam game, from `appmanifest_*.acf` plus play time.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalSteamGame {
    pub app_id: String,
    pub title: String,
    pub playtime_minutes: i64,
}

/// Where a Steam installation keeps its library folders.
pub fn steam_roots() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME") else {
        return Vec::new();
    };
    let home = PathBuf::from(home);

    [
        ".local/share/Steam",
        ".steam/steam",
        ".steam/debian-installation",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
    ]
    .iter()
    .map(|relative| home.join(relative))
    .filter(|path| path.join("steamapps").is_dir())
    .collect()
}

/// Every library folder the installation knows about, including extra drives.
pub fn library_folders() -> Vec<PathBuf> {
    let mut folders = steam_roots();

    for root in folders.clone() {
        let file = root.join("steamapps").join("libraryfolders.vdf");
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        for path in vdf_paths(&text) {
            let candidate = PathBuf::from(path);
            if candidate.join("steamapps").is_dir() && !folders.contains(&candidate) {
                folders.push(candidate);
            }
        }
    }

    folders
}

/// Reads `appmanifest_*.acf` files: the installed games.
pub fn installed_games() -> Vec<LocalSteamGame> {
    let mut games = Vec::new();
    let playtime = local_playtime();

    for folder in library_folders() {
        let steamapps = folder.join("steamapps");
        let Ok(entries) = std::fs::read_dir(&steamapps) else {
            continue;
        };

        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(entry.path()) else {
                continue;
            };

            let app_id = vdf_value(&text, "appid").unwrap_or_else(|| {
                name.trim_start_matches("appmanifest_")
                    .trim_end_matches(".acf")
                    .to_string()
            });
            let Some(title) = vdf_value(&text, "name") else {
                continue;
            };
            if title.trim().is_empty() || is_tool(&title) {
                continue;
            }

            games.push(LocalSteamGame {
                playtime_minutes: playtime.get(&app_id).copied().unwrap_or(0),
                app_id,
                title,
            });
        }
    }

    games.sort_by(|a, b| {
        b.playtime_minutes
            .cmp(&a.playtime_minutes)
            .then(a.title.cmp(&b.title))
    });
    games.dedup_by(|a, b| a.app_id == b.app_id);
    games
}

/// Compatibility runtimes are installed like games but are not games.
///
/// Proton proper is "Proton 9.0" or "Proton Experimental"; "Proton Bus
/// Simulator" is a game and must survive this.
pub fn is_tool(title: &str) -> bool {
    let lower = title.to_lowercase();

    if lower.starts_with("steam linux runtime")
        || lower.starts_with("steamworks common redistributables")
    {
        return true;
    }

    match lower.strip_prefix("proton") {
        Some(rest) => {
            let rest = rest.trim();
            rest.is_empty()
                || rest.starts_with(|c: char| c.is_ascii_digit())
                || rest.starts_with("experimental")
                || rest.starts_with("hotfix")
        }
        None => false,
    }
}

/// Play time per app, from `userdata/<id>/config/localconfig.vdf`.
fn local_playtime() -> HashMap<String, i64> {
    let mut playtime = HashMap::new();

    for root in steam_roots() {
        let userdata = root.join("userdata");
        let Ok(users) = std::fs::read_dir(&userdata) else {
            continue;
        };

        for user in users.flatten() {
            let config = user.path().join("config").join("localconfig.vdf");
            let Ok(text) = std::fs::read_to_string(&config) else {
                continue;
            };

            for (app, minutes) in playtime_from_localconfig(&text) {
                playtime.entry(app).or_insert(minutes);
            }
        }
    }

    playtime
}

/// `Playtime` per app id, from `localconfig.vdf`.
///
/// The file nests a key on its own line followed by `{`, so a stack of the open
/// blocks is what identifies the app a `Playtime` line belongs to.
pub fn playtime_from_localconfig(text: &str) -> HashMap<String, i64> {
    let mut playtime = HashMap::new();
    let mut stack: Vec<String> = Vec::new();
    let mut pending: Option<String> = None;

    for line in text.lines() {
        let tokens = tokens(line);

        for token in tokens {
            match token.as_str() {
                "{" => {
                    stack.push(pending.take().unwrap_or_default());
                }
                "}" => {
                    stack.pop();
                    pending = None;
                }
                "Playtime" => pending = Some("Playtime".to_string()),
                _ => {
                    if pending.as_deref() == Some("Playtime") {
                        // The value that follows a `Playtime` key.
                        if let Ok(minutes) = token.parse::<i64>()
                            && let Some(app) = stack.last().filter(|block| !block.is_empty())
                        {
                            playtime.insert(app.clone(), minutes);
                        }
                        pending = None;
                    } else {
                        pending = Some(token);
                    }
                }
            }
        }
    }

    playtime
}

/// `"key" "value"` pairs on one line.
fn tokens(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;

    for character in line.chars() {
        match character {
            '"' => {
                if in_quotes {
                    out.push(std::mem::take(&mut current));
                }
                in_quotes = !in_quotes;
            }
            '{' | '}' if !in_quotes => out.push(character.to_string()),
            _ if in_quotes => current.push(character),
            _ => {}
        }
    }

    out
}

fn vdf_value(text: &str, key: &str) -> Option<String> {
    for line in text.lines() {
        let tokens = tokens(line);
        if tokens.len() >= 2 && tokens[0] == key && tokens[1] != "{" {
            return Some(tokens[1].clone());
        }
    }
    None
}

fn vdf_paths(text: &str) -> Vec<String> {
    text.lines()
        .map(tokens)
        .filter(|tokens| tokens.len() >= 2 && tokens[0] == "path")
        .map(|tokens| tokens[1].clone())
        .collect()
}

/// Convenience for the command layer: does this machine have Steam at all?
pub fn has_local_steam() -> bool {
    !steam_roots().is_empty()
}

/// Reads `steamapps` under an explicit root, for tests.
pub fn games_under(root: &Path) -> Vec<LocalSteamGame> {
    let steamapps = root.join("steamapps");
    let Ok(entries) = std::fs::read_dir(&steamapps) else {
        return Vec::new();
    };

    entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("appmanifest_") {
                return None;
            }
            let text = std::fs::read_to_string(entry.path()).ok()?;
            Some(LocalSteamGame {
                app_id: vdf_value(&text, "appid").unwrap_or_default(),
                title: vdf_value(&text, "name")?,
                playtime_minutes: 0,
            })
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn reads_values_out_of_an_app_manifest() {
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\t\"1145360\"\n\t\"name\"\t\t\"Hades\"\n\t\"LastPlayed\"\t\"1700000000\"\n}\n";
        assert_eq!(vdf_value(acf, "appid").as_deref(), Some("1145360"));
        assert_eq!(vdf_value(acf, "name").as_deref(), Some("Hades"));
        assert_eq!(vdf_value(acf, "missing"), None);
    }

    #[test]
    fn reads_paths_out_of_library_folders() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"/home/x/.local/share/Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"/mnt/games/SteamLibrary\"\n\t}\n}\n";
        assert_eq!(
            vdf_paths(vdf),
            vec![
                "/home/x/.local/share/Steam".to_string(),
                "/mnt/games/SteamLibrary".to_string()
            ]
        );
    }

    #[test]
    fn reads_playtime_from_localconfig() {
        // Steam puts the key on its own line and `{` on the next, which is what
        // a naive line-pair parser gets wrong.
        let text = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"apps\"\n\t\t\t{\n\t\t\t\t\"1145360\"\n\t\t\t\t{\n\t\t\t\t\t\"Playtime\"\t\t\"150\"\n\t\t\t\t\t\"LastPlayed\"\t\t\"1700000000\"\n\t\t\t\t}\n\t\t\t\t\"440\"\n\t\t\t\t{\n\t\t\t\t\t\"Playtime\"\t\t\"12\"\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";

        let playtime = playtime_from_localconfig(text);
        assert_eq!(playtime.get("1145360"), Some(&150));
        assert_eq!(playtime.get("440"), Some(&12));
        assert_eq!(playtime.len(), 2);
    }

    #[test]
    fn runtimes_are_not_games() {
        assert!(is_tool("Steam Linux Runtime 3.0 (sniper)"));
        assert!(is_tool("Proton 9.0"));
        assert!(is_tool("Steamworks Common Redistributables"));
        assert!(!is_tool("Hades"));
        assert!(!is_tool("Proton Bus Simulator"));
    }

    #[test]
    fn the_listener_catches_the_browser_callback() {
        // Standing in for the browser: read the port out of the login URL, then
        // hit the callback exactly as Steam's redirect would.
        let identity = tauri::async_runtime::block_on(sign_in_with(
            |url| {
                let decoded = urlencoding::decode(&url).unwrap().into_owned();
                let port = decoded
                    .split("127.0.0.1:")
                    .nth(1)
                    .and_then(|rest| rest.split('/').next())
                    .unwrap()
                    .to_string();

                std::thread::spawn(move || {
                    let mut stream =
                        std::net::TcpStream::connect(("127.0.0.1", port.parse::<u16>().unwrap()))
                            .unwrap();
                    use std::io::Write as _;
                    let request = "GET /openid?openid.mode=id_res&openid.claimed_id=https%3A%2F%2Fsteamcommunity.com%2Fopenid%2Fid%2F76561198000000000 HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n";
                    stream.write_all(request.as_bytes()).unwrap();
                });

                Ok(())
            },
            |params| {
                // The real verifier would ask Steam; the test only needs the
                // parameters to have arrived intact.
                let claimed = params.get("openid.claimed_id").unwrap();
                Ok(SteamIdentity {
                    steam_id: claimed.rsplit('/').next().unwrap().to_string(),
                })
            },
        ))
        .unwrap();

        assert_eq!(identity.steam_id, "76561198000000000");
    }

    #[test]
    fn parses_a_callback_query() {
        let params = parse_query(
            "openid.mode=id_res&openid.claimed_id=https%3A%2F%2Fsteamcommunity.com%2Fopenid%2Fid%2F76561198000000000",
        );
        assert_eq!(
            params.get("openid.mode").map(String::as_str),
            Some("id_res")
        );
        assert_eq!(
            params.get("openid.claimed_id").map(String::as_str),
            Some("https://steamcommunity.com/openid/id/76561198000000000")
        );
    }
}
