//! Reading a Steam library from a signed-in web session.
//!
//! Steam's Web API needs a publisher key for `GetOwnedGames`, and its public
//! profile XML refuses anonymous requests. What does work is the session the
//! store itself uses, so this opens Steam's own login page in a window, takes
//! the cookies once the user is signed in, and reads the library the way
//! steamdb does — as the signed-in user, not as a third party.

use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use quick_xml::Reader;
use quick_xml::events::Event;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::library_import::StoreGame;
use crate::metadata::Http;

pub const SESSION_KEY: &str = "steam-session";
/// The community login page: it sets cookies for both `steamcommunity.com` and
/// `steampowered.com`, and it is the one Steam's own tools use.
pub const SIGN_IN_URL: &str = "https://steamcommunity.com/login/home/";

/// Steam's edge (Akamai) refuses WebKitGTK's default agent on some pages. A
/// plain desktop Chrome agent is what a browser would send anyway.
pub const SIGN_IN_USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 \
     (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// A cookie jar, kept as `(name, value, domain)` triples.
///
/// Steam keeps **separate** `steamLoginSecure` cookies for `steampowered.com`
/// and `steamcommunity.com`, with different values. Sending the community's to
/// the store (or the other way around) is refused, so the header is built per
/// host rather than once for everything.
#[derive(Debug, Clone, Default)]
pub struct Jar {
    pub cookies: Vec<(String, String, String)>,
}

impl Jar {
    pub fn from_cookies(cookies: Vec<(String, String, String)>) -> Self {
        let usable = cookies
            .into_iter()
            .filter(|(name, value, domain)| {
                !value.is_empty() && (domain.contains("steam") || name.starts_with("steam"))
            })
            .collect();

        Self { cookies: usable }
    }

    /// Cookies whose domain covers `host`, one per name.
    pub fn header_for(&self, host: &str) -> Option<String> {
        let mut seen = std::collections::HashSet::new();
        let mut parts = Vec::new();
        let mut logged_in = false;

        for (name, value, domain) in &self.cookies {
            let domain = domain.trim_start_matches('.');
            if !host.eq_ignore_ascii_case(domain)
                && !host
                    .to_lowercase()
                    .ends_with(&format!(".{}", domain.to_lowercase()))
            {
                continue;
            }
            if !seen.insert(name.as_str()) {
                continue;
            }
            if name == "steamLoginSecure" {
                logged_in = true;
            }
            parts.push(format!("{name}={value}"));
        }

        // Without the login cookie the rest is pointless; Steam answers with a
        // redirect either way.
        (logged_in && !parts.is_empty()).then(|| parts.join("; "))
    }

    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        self.cookies.len()
    }

    pub fn has_login(&self) -> bool {
        self.cookies
            .iter()
            .any(|(name, value, _)| name == "steamLoginSecure" && !value.is_empty())
    }

    /// The SteamID64, from whichever scope carries it.
    pub fn steam_id(&self) -> Option<String> {
        for (name, value, _) in &self.cookies {
            if name != "steamLoginSecure" {
                continue;
            }
            let decoded = urlencoding::decode(value).ok()?.into_owned();
            let id: String = decoded
                .chars()
                .take_while(|character| character.is_ascii_digit())
                .collect();
            if id.len() >= 16 {
                return Some(id);
            }
        }
        None
    }

    pub fn to_json(&self) -> String {
        let list: Vec<serde_json::Value> = self
            .cookies
            .iter()
            .map(|(name, value, domain)| serde_json::json!([name, value, domain]))
            .collect();
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string())
    }

    pub fn from_json(body: &str) -> Self {
        let Ok(list) = serde_json::from_str::<Vec<(String, String, String)>>(body) else {
            return Self::default();
        };
        Self { cookies: list }
    }
}

/// Kept for callers that only have a header string; the jar is what is stored.
pub fn steam_id_from_session(header: &str) -> Option<String> {
    let value = header
        .split(';')
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == "steamLoginSecure")
        .map(|(_, value)| value)?;

    let decoded = urlencoding::decode(value).ok()?.into_owned();
    let id: String = decoded
        .chars()
        .take_while(|character| character.is_ascii_digit())
        .collect();

    (id.len() >= 16).then_some(id)
}

pub fn save_session(jar: &Jar) -> Result<()> {
    crate::metadata::set_key(SESSION_KEY, &jar.to_json())
}

pub fn load_session() -> Result<Option<Jar>> {
    // An unreadable or empty jar counts as "not signed in": the app then falls
    // through to a key or the local scan instead of failing at the first step.
    Ok(crate::metadata::get_key(SESSION_KEY)?
        .map(|body| Jar::from_json(&body))
        .filter(Jar::has_login))
}

pub fn clear_session() -> Result<()> {
    crate::metadata::clear_key(SESSION_KEY)
}

// ------------------------------------------------------------- the library

/// Fetches one URL with the session cookie.
///
/// Everything — building the client, using it, dropping it — happens on one
/// plain thread. `reqwest::blocking` owns a runtime, and dropping it inside an
/// async context aborts the process, so the client must never escape to the
/// caller's thread.
fn get_text(url: &str, jar: &Jar) -> Result<String> {
    let host = url
        .split("//")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .unwrap_or_default()
        .to_string();

    let Some(cookie) = jar.header_for(&host) else {
        return Err(Error::Validation(
            "Steam did not accept the session. Sign in again.".into(),
        ));
    };

    let url = url.to_string();

    std::thread::spawn(move || {
        let client = crate::metadata::http::blocking_client_with(false)?;
        let response = client
            .get(&url)
            .header("Cookie", cookie)
            .header("Accept", "application/json, text/xml;q=0.9, */*;q=0.8")
            .header("Accept-Language", "en-US,en;q=0.9")
            // The store's own front end marks these as XHR; matching it avoids
            // whatever the "not a browser" path does.
            .header("X-Requested-With", "XMLHttpRequest")
            .header("Referer", "https://store.steampowered.com/")
            .send()
            .map_err(|error| Error::Internal(format!("could not reach Steam: {error}")))?;

        let status = response.status();
        let body = response
            .text()
            .map_err(|error| Error::Internal(format!("could not read Steam's answer: {error}")))?;

        // Steam answers an unauthenticated request with a redirect to its login
        // page. Following it would hand back HTML that looks like a success, so
        // a 3xx is treated as "the session is not valid".
        if status.is_redirection() || status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(Error::Validation(
                "Steam did not accept the session. Sign in again.".into(),
            ));
        }
        if !status.is_success() {
            return Err(Error::Internal(format!(
                "Steam answered {status} for {url}"
            )));
        }

        Ok(body)
    })
    .join()
    .map_err(|_| Error::Internal("the Steam request failed".into()))?
}

/// The owned-games list, as the store's own frontend fetches it.
///
/// `rgOwnedApps` is a list of app ids; names come from Steam's public app list.
pub fn owned_app_ids(body: &str) -> Vec<i64> {
    let Ok(payload) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };

    let Some(list) = payload.get("rgOwnedApps").and_then(Value::as_array) else {
        return Vec::new();
    };

    list.iter()
        .filter_map(|value| {
            value
                .as_i64()
                .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
        })
        .collect()
}

/// Names for owned app ids.
///
/// Steam's bulk `GetAppList` endpoint answers 404 to anonymous callers now, and
/// `appdetails` takes exactly one id per request, so names are fetched a few at
/// a time and cached next to the database. A second import needs no network for
/// games it has already seen.
pub fn names_for_ids(ids: &[i64], cache: &Path) -> Result<HashMap<i64, String>> {
    let mut names = read_name_cache(cache);

    let missing: Vec<i64> = ids
        .iter()
        .copied()
        .filter(|id| !names.contains_key(id))
        .collect();

    if missing.is_empty() {
        return Ok(names);
    }

    const WORKERS: usize = 3;
    // Long enough for a few thousand games, short enough that a stalled network
    // cannot hold the import open forever.
    let deadline = std::time::Instant::now() + Duration::from_secs(240);

    let queue = std::sync::Arc::new(std::sync::Mutex::new(missing));
    let results = std::sync::Arc::new(std::sync::Mutex::new(HashMap::<i64, String>::new()));

    let mut handles = Vec::with_capacity(WORKERS);
    for _ in 0..WORKERS {
        let queue = std::sync::Arc::clone(&queue);
        let results = std::sync::Arc::clone(&results);

        handles.push(std::thread::spawn(move || {
            let Ok(client) = crate::metadata::http::blocking_client() else {
                return;
            };

            while std::time::Instant::now() < deadline {
                let Some(id) = queue.lock().ok().and_then(|mut q| q.pop()) else {
                    break;
                };
                // Politeness: a handful of requests per second total.
                std::thread::sleep(Duration::from_millis(120));

                let url =
                    format!("https://store.steampowered.com/api/appdetails?appids={id}&l=english");
                let Ok(response) = client.get(&url).send() else {
                    continue;
                };
                let Ok(body) = response.text() else {
                    continue;
                };

                let Ok(payload) = serde_json::from_str::<Value>(&body) else {
                    continue;
                };
                let Some(name) = payload
                    .get(id.to_string())
                    .and_then(|app| app.get("data"))
                    .and_then(|data| data.get("name"))
                    .and_then(Value::as_str)
                else {
                    continue;
                };

                if let Ok(mut results) = results.lock()
                    && !name.trim().is_empty()
                {
                    results.insert(id, name.to_string());

                    if results.len().is_multiple_of(25) {
                        tracing::info!(resolved = results.len(), "steam import: names so far");
                    }
                }
            }
        }));
    }

    for handle in handles {
        let _ = handle.join();
    }

    tracing::info!(
        fetched = results.lock().map(|map| map.len()).unwrap_or(0),
        total = ids.len(),
        "steam import: names resolved"
    );

    if let Ok(fetched) = results.lock() {
        names.extend(fetched.iter().map(|(id, name)| (*id, name.clone())));
    }

    write_name_cache(cache, &names);

    Ok(names)
}

fn read_name_cache(path: &Path) -> HashMap<i64, String> {
    let Ok(body) = std::fs::read_to_string(path) else {
        return HashMap::new();
    };
    let Ok(payload) = serde_json::from_str::<Value>(&body) else {
        return HashMap::new();
    };
    let Some(map) = payload.as_object() else {
        return HashMap::new();
    };

    map.iter()
        .filter_map(|(key, value)| {
            let id = key.parse().ok()?;
            let name = value.as_str()?;
            Some((id, name.to_string()))
        })
        .collect()
}

fn write_name_cache(path: &Path, names: &HashMap<i64, String>) {
    // A cache write is a convenience, never a reason to fail an import.
    if let Ok(body) = serde_json::to_string(names) {
        let _ = std::fs::write(path, body);
    }
}

/// Resolves owned app ids into importable games.
pub fn games_from_ids(names: &HashMap<i64, String>, ids: &[i64]) -> Vec<StoreGame> {
    ids.iter()
        .filter_map(|id| {
            // Steam's ids include tools, soundtracks and test apps; a name is the
            // only signal we have, so drop the obvious non-games.
            let title = names.get(id)?;
            if title.trim().is_empty() || crate::steam_auth::is_tool(title) {
                return None;
            }
            Some(StoreGame {
                title: title.clone(),
                external_id: id.to_string(),
                source: "steam",
                played_minutes: None,
                cover_url: None,
            })
        })
        .collect()
}

/// What the XML export tells us beyond the games themselves.
#[derive(Debug, Default)]
pub struct XmlGames {
    pub persona: Option<String>,
    pub steam_id: Option<String>,
    pub games: Vec<StoreGame>,
}

/// Names and play time from the community XML export, which is far richer than
/// a list of ids but only answers for a signed-in session.
pub fn games_from_xml(body: &str) -> XmlGames {
    let mut reader = Reader::from_str(body);
    reader.config_mut().trim_text(true);

    let mut games = Vec::new();
    let mut persona: Option<String> = None;
    let mut steam_id: Option<String> = None;
    let mut field: Option<String> = None;
    let mut app_id: Option<String> = None;
    let mut name: Option<String> = None;
    let mut hours: Option<String> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                let tag = element.name().as_ref().to_string();
                if tag == "game" {
                    app_id = None;
                    name = None;
                    hours = None;
                }
                field = Some(tag);
            }
            // Steam wraps names in CDATA, so both events carry field text.
            Ok(Event::Text(text)) => {
                if let Some(tag) = field.clone() {
                    let value = text.xml10_content().trim().to_string();
                    remember_account(&tag, &value, &mut persona, &mut steam_id);
                    assign(&tag, &value, &mut app_id, &mut name, &mut hours);
                }
            }
            Ok(Event::CData(data)) => {
                if let Some(tag) = field.clone() {
                    let value = data.xml10_content().trim().to_string();
                    remember_account(&tag, &value, &mut persona, &mut steam_id);
                    assign(&tag, &value, &mut app_id, &mut name, &mut hours);
                }
            }
            Ok(Event::End(element)) => {
                if element.name().as_ref() == "game"
                    && let (Some(id), Some(title)) = (app_id.take(), name.take())
                    && !title.trim().is_empty()
                    && !crate::steam_auth::is_tool(&title)
                {
                    let minutes = hours
                        .as_deref()
                        .and_then(|value| value.replace(',', "").parse::<f64>().ok())
                        .map(|value| (value * 60.0).round() as i64)
                        .unwrap_or(0);

                    games.push(StoreGame {
                        title,
                        external_id: id,
                        source: "steam",
                        played_minutes: Some(minutes),
                        cover_url: None,
                    });
                }
                field = None;
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
    }

    XmlGames {
        persona: persona.filter(|value| !value.is_empty()),
        steam_id: steam_id.filter(|value| !value.is_empty()),
        games,
    }
}

fn remember_account(
    tag: &str,
    value: &str,
    persona: &mut Option<String>,
    steam_id: &mut Option<String>,
) {
    match tag {
        "steamID" => *persona = Some(value.to_string()),
        "steamID64" => *steam_id = Some(value.to_string()),
        _ => {}
    }
}

fn assign(
    tag: &str,
    value: &str,
    app_id: &mut Option<String>,
    name: &mut Option<String>,
    hours: &mut Option<String>,
) {
    match tag {
        "appID" => *app_id = Some(value.to_string()),
        "name" => *name = Some(value.to_string()),
        "hoursOnRecord" => *hours = Some(value.to_string()),
        _ => {}
    }
}

/// Tries the richer XML export first, then the store's own owned-apps list.
pub fn owned_games(
    http: &dyn Http,
    jar: &Jar,
    steam_id: Option<&str>,
    app_list_cache: &Path,
) -> Result<(Vec<StoreGame>, Option<String>)> {
    if let Some(steam_id) = steam_id {
        let url = format!("https://steamcommunity.com/profiles/{steam_id}/games?tab=all&xml=1");
        if let Ok(body) = get_text(&url, jar) {
            let parsed = games_from_xml(&body);
            if !parsed.games.is_empty() {
                return Ok((parsed.games, parsed.persona));
            }
        }
    }

    let body = get_text("https://store.steampowered.com/dynamicstore/userdata/", jar)?;

    let ids = owned_app_ids(&body);
    if ids.is_empty() {
        return Err(Error::Validation(
            "Steam returned no owned games. The session may have expired — sign in again.".into(),
        ));
    }

    // Names come from the store per id; `http` is kept for signature symmetry
    // with the XML path, which uses it above.
    let _ = http;
    let names = names_for_ids(&ids, app_list_cache)?;

    Ok((games_from_ids(&names, &ids), None))
}

/// Fetches one small page with the session; `Ok` means Steam accepted it.
pub fn verify_session(jar: &Jar) -> Result<()> {
    let mut last = None;

    if let Some(id) = jar.steam_id() {
        let url = format!("https://steamcommunity.com/profiles/{id}/games?tab=all&xml=1");
        match get_text(&url, jar) {
            Ok(_) => return Ok(()),
            Err(error) => last = Some(error),
        }
    }

    match get_text("https://store.steampowered.com/dynamicstore/userdata/", jar) {
        Ok(_) => Ok(()),
        Err(error) => Err(last.unwrap_or(error)),
    }
}

/// How long a sign-in window is allowed to sit there.
pub const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(300);

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<gamesList>
  <steamID64>76561198000000000</steamID64>
  <games>
    <game>
      <appID>1145360</appID>
      <name><![CDATA[Hades]]></name>
      <hoursOnRecord>12.5</hoursOnRecord>
    </game>
    <game>
      <appID>228980</appID>
      <name><![CDATA[Steamworks Common Redistributables]]></name>
      <hoursOnRecord>0</hoursOnRecord>
    </game>
    <game>
      <appID>570</appID>
      <name><![CDATA[Dota 2]]></name>
    </game>
  </games>
</gamesList>"#;

    #[test]
    fn reads_names_and_hours_from_the_xml_export() {
        let parsed = games_from_xml(XML);
        let games = parsed.games;

        assert_eq!(games.len(), 2);
        assert_eq!(games[0].title, "Hades");
        assert_eq!(games[0].external_id, "1145360");
        assert_eq!(games[0].played_minutes, Some(750));
        assert_eq!(games[1].title, "Dota 2");
        assert_eq!(games[1].played_minutes, Some(0));
        assert_eq!(parsed.steam_id.as_deref(), Some("76561198000000000"));
    }

    #[test]
    fn reads_owned_ids_from_the_store_payload() {
        let body = r#"{"rgOwnedApps":[570,"1145360",228980],"rgOwnedPackages":[0]}"#;
        assert_eq!(owned_app_ids(body), vec![570, 1145360, 228980]);
        assert!(owned_app_ids("not json").is_empty());
        assert!(owned_app_ids("{}").is_empty());
    }

    #[test]
    fn turns_app_ids_into_games_from_a_name_cache() {
        let dir = std::env::temp_dir().join(format!("everytracker-names-{}", std::process::id()));
        let _ = std::fs::remove_file(&dir);

        std::fs::write(
            &dir,
            r#"{"570":"Dota 2","1145360":"Hades","228980":"Steamworks Common Redistributables"}"#,
        )
        .unwrap();

        let names = read_name_cache(&dir);
        let games = games_from_ids(&names, &[570, 1145360, 228980, 999]);

        // The redistributable is dropped and an unknown id is skipped.
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].title, "Dota 2");
        assert_eq!(games[1].title, "Hades");

        let _ = std::fs::remove_file(&dir);
    }

    #[test]
    fn the_session_cookie_carries_the_steam_id() {
        let header = "steamLoginSecure=76561198000000000%7C%7Cabcdef; sessionid=xyz";
        assert_eq!(
            steam_id_from_session(header).as_deref(),
            Some("76561198000000000")
        );

        assert_eq!(steam_id_from_session("sessionid=xyz"), None);
        // Too short to be a SteamID64.
        assert_eq!(steam_id_from_session("steamLoginSecure=123%7Ctoken"), None);
    }

    #[test]
    fn the_header_is_built_for_the_host_not_for_everything() {
        let jar = Jar::from_cookies(vec![
            (
                "steamLoginSecure".to_string(),
                "76561198000000000%7C%7Cstore".to_string(),
                "store.steampowered.com".to_string(),
            ),
            (
                "steamLoginSecure".to_string(),
                "76561198000000000%7C%7Ccommunity".to_string(),
                "steamcommunity.com".to_string(),
            ),
            (
                "sessionid".to_string(),
                "abc".to_string(),
                "steamcommunity.com".to_string(),
            ),
        ]);

        let store = jar.header_for("store.steampowered.com").unwrap();
        assert!(store.contains("%7C%7Cstore"));
        assert!(!store.contains("community"));
        assert!(!store.contains("sessionid"));

        let community = jar.header_for("steamcommunity.com").unwrap();
        assert!(community.contains("%7C%7Ccommunity"));
        assert!(community.contains("sessionid=abc"));

        // No login cookie for this host.
        assert_eq!(jar.header_for("example.com"), None);
        assert_eq!(jar.steam_id().as_deref(), Some("76561198000000000"));
    }

    #[test]
    fn a_jar_without_a_login_cookie_yields_nothing() {
        let jar = Jar::from_cookies(vec![(
            "steamCountry".to_string(),
            "US".to_string(),
            ".steampowered.com".to_string(),
        )]);
        assert!(!jar.has_login());
        assert_eq!(jar.header_for("store.steampowered.com"), None);
    }

    #[test]
    fn a_jar_round_trips_through_json() {
        let jar = Jar::from_cookies(vec![(
            "steamLoginSecure".to_string(),
            "76561198000000000%7C%7Ctoken".to_string(),
            ".steampowered.com".to_string(),
        )]);

        let restored = Jar::from_json(&jar.to_json());
        assert!(restored.header_for("store.steampowered.com").is_some());
    }
}
