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
pub const SIGN_IN_URL: &str = "https://store.steampowered.com/login/";

/// Cookies worth keeping: everything scoped to Steam's own domains.
pub fn session_header(cookies: &[(String, String, String)]) -> Option<String> {
    let mut wanted = Vec::new();
    let mut logged_in = false;

    for (name, value, domain) in cookies {
        if value.is_empty() {
            continue;
        }
        if !(domain.contains("steampowered.com") || domain.contains("steamcommunity.com")) {
            continue;
        }
        if name == "steamLoginSecure" {
            logged_in = true;
        }
        wanted.push(format!("{name}={value}"));
    }

    if logged_in && !wanted.is_empty() {
        Some(wanted.join("; "))
    } else {
        None
    }
}

pub fn save_session(header: &str) -> Result<()> {
    crate::metadata::set_key(SESSION_KEY, header)
}

pub fn load_session() -> Result<Option<String>> {
    crate::metadata::get_key(SESSION_KEY)
}

pub fn clear_session() -> Result<()> {
    crate::metadata::clear_key(SESSION_KEY)
}

// ------------------------------------------------------------- the library

fn http_client() -> Result<reqwest::blocking::Client> {
    crate::metadata::http::blocking_client()
}

fn get_text(url: &str, cookie: &str) -> Result<String> {
    let client = http_client()?;
    let response = client
        .get(url)
        .header("Cookie", cookie)
        .header("Accept", "application/json, text/xml;q=0.9, */*;q=0.8")
        .send()
        .map_err(|error| Error::Internal(format!("could not reach Steam: {error}")))?;

    let status = response.status();
    let body = response
        .text()
        .map_err(|error| Error::Internal(format!("could not read Steam's answer: {error}")))?;

    if status.as_u16() == 401 || status.as_u16() == 403 {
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

/// `GetAppList` is one large, keyless map of app id to name.
pub fn parse_app_list(body: &str) -> HashMap<i64, String> {
    let mut names = HashMap::new();

    let Ok(payload) = serde_json::from_str::<Value>(body) else {
        return names;
    };

    let Some(apps) = payload.pointer("/applist/apps").and_then(Value::as_array) else {
        return names;
    };

    for app in apps {
        let (Some(id), Some(name)) = (
            app.get("appid").and_then(Value::as_i64),
            app.get("name").and_then(Value::as_str),
        ) else {
            continue;
        };
        if !name.trim().is_empty() {
            names.insert(id, name.to_string());
        }
    }

    names
}

fn app_list(http: &dyn Http, cache: &Path) -> Result<HashMap<i64, String>> {
    const WEEK: u64 = 7 * 24 * 60 * 60;

    if let Ok(meta) = std::fs::metadata(cache)
        && let Ok(modified) = meta.modified()
        && modified
            .elapsed()
            .map(|age| age.as_secs() < WEEK)
            .unwrap_or(false)
        && let Ok(body) = std::fs::read_to_string(cache)
    {
        let names = parse_app_list(&body);
        if !names.is_empty() {
            return Ok(names);
        }
    }

    let body = http.get_bytes("https://api.steampowered.com/ISteamApps/GetAppList/v2/")?;
    let text = String::from_utf8_lossy(&body).to_string();
    let names = parse_app_list(&text);

    if !names.is_empty() {
        // A failed cache write is not worth failing the import over.
        let _ = std::fs::write(cache, &text);
    }

    Ok(names)
}

/// Resolves owned app ids into importable games.
pub fn games_from_ids(http: &dyn Http, cache: &Path, ids: &[i64]) -> Result<Vec<StoreGame>> {
    let names = app_list(http, cache)?;

    let games = ids
        .iter()
        .filter_map(|id| {
            // Steam's app list includes tools, soundtracks and test apps; a name
            // is the only signal we have, so drop the obvious non-games.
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
        .collect();

    Ok(games)
}

/// Names and play time from the community XML export, which is far richer than
/// a list of ids but only answers for a signed-in session.
pub fn games_from_xml(body: &str) -> Vec<StoreGame> {
    let mut reader = Reader::from_str(body);
    reader.config_mut().trim_text(true);

    let mut games = Vec::new();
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
                    assign(
                        &tag,
                        text.xml10_content().trim(),
                        &mut app_id,
                        &mut name,
                        &mut hours,
                    );
                }
            }
            Ok(Event::CData(data)) => {
                if let Some(tag) = field.clone() {
                    assign(
                        &tag,
                        data.xml10_content().trim(),
                        &mut app_id,
                        &mut name,
                        &mut hours,
                    );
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

    games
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
    cookie: &str,
    steam_id: Option<&str>,
    app_list_cache: &Path,
) -> Result<Vec<StoreGame>> {
    if let Some(steam_id) = steam_id {
        let url = format!("https://steamcommunity.com/profiles/{steam_id}/games?tab=all&xml=1");
        if let Ok(body) = get_text(&url, cookie) {
            let games = games_from_xml(&body);
            if !games.is_empty() {
                return Ok(games);
            }
        }
    }

    let body = get_text(
        "https://store.steampowered.com/dynamicstore/userdata/",
        cookie,
    )?;

    let ids = owned_app_ids(&body);
    if ids.is_empty() {
        return Err(Error::Validation(
            "Steam returned no owned games. The session may have expired — sign in again.".into(),
        ));
    }

    games_from_ids(http, app_list_cache, &ids)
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
        let games = games_from_xml(XML);

        assert_eq!(games.len(), 2);
        assert_eq!(games[0].title, "Hades");
        assert_eq!(games[0].external_id, "1145360");
        assert_eq!(games[0].played_minutes, Some(750));
        assert_eq!(games[1].title, "Dota 2");
        assert_eq!(games[1].played_minutes, Some(0));
    }

    #[test]
    fn reads_owned_ids_from_the_store_payload() {
        let body = r#"{"rgOwnedApps":[570,"1145360",228980],"rgOwnedPackages":[0]}"#;
        assert_eq!(owned_app_ids(body), vec![570, 1145360, 228980]);
        assert!(owned_app_ids("not json").is_empty());
        assert!(owned_app_ids("{}").is_empty());
    }

    #[test]
    fn turns_app_ids_into_games_with_the_public_app_list() {
        let dir = std::env::temp_dir().join(format!("everytracker-applist-{}", std::process::id()));
        let _ = std::fs::remove_file(&dir);

        struct Fixture(&'static str);
        impl Http for Fixture {
            fn get_json(&self, _url: &str) -> Result<Value> {
                Err(Error::Internal("unused".into()))
            }
            fn get_json_with_headers(&self, _u: &str, _: &[(&str, &str)]) -> Result<Value> {
                Err(Error::Internal("unused".into()))
            }
            fn post_json(&self, _u: &str, _: &Value) -> Result<Value> {
                Err(Error::Internal("unused".into()))
            }
            fn get_bytes(&self, _url: &str) -> Result<Vec<u8>> {
                Ok(self.0.as_bytes().to_vec())
            }
        }

        let body = r#"{"applist":{"apps":[
            {"appid":570,"name":"Dota 2"},
            {"appid":1145360,"name":"Hades"},
            {"appid":228980,"name":"Steamworks Common Redistributables"},
            {"appid":999,"name":""}
        ]}}"#;

        let games =
            games_from_ids(&Fixture(body), &dir, &[570, 1145360, 228980, 999, 12345]).unwrap();

        assert_eq!(games.len(), 2);
        assert_eq!(games[0].title, "Dota 2");
        assert_eq!(games[1].title, "Hades");

        let _ = std::fs::remove_file(&dir);
    }

    #[test]
    fn only_a_signed_in_cookie_jar_counts() {
        let anonymous = vec![(
            "steamCountry".to_string(),
            "US%7Cabc".to_string(),
            ".steampowered.com".to_string(),
        )];
        assert!(session_header(&anonymous).is_none());

        let signed_in = vec![
            (
                "steamLoginSecure".to_string(),
                "76561198000000000%7Ctoken".to_string(),
                ".steampowered.com".to_string(),
            ),
            (
                "sessionid".to_string(),
                "abc".to_string(),
                "store.steampowered.com".to_string(),
            ),
            (
                "unrelated".to_string(),
                "x".to_string(),
                ".example.com".to_string(),
            ),
        ];
        let header = session_header(&signed_in).unwrap();
        assert!(header.contains("steamLoginSecure="));
        assert!(header.contains("sessionid=abc"));
        assert!(!header.contains("unrelated"));
    }
}
