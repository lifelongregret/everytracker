//! Pulling a whole games library out of another store.
//!
//! Steam has a proper API, so it needs only a free key and a SteamID. GOG has
//! no public library API at all, so the only honest route is the library file
//! its launchers keep on disk — Heroic's `gog_library.json` — and this module
//! says so plainly instead of pretending otherwise.

use std::path::Path;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::covers;
use crate::db::{entries, settings};
use crate::error::{Error, Result};
use crate::metadata::Http;
use crate::paths::AppPaths;

pub const STEAM_ID_KEY: &str = "steam_id";
pub const STEAM_KEY_NAME: &str = "steam-web";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryImportReport {
    pub source: String,
    pub added: usize,
    pub skipped: usize,
    pub failed: usize,
    pub covers: usize,
    pub errors: Vec<String>,
}

impl LibraryImportReport {
    fn new(source: &str) -> Self {
        Self {
            source: source.to_string(),
            added: 0,
            skipped: 0,
            failed: 0,
            covers: 0,
            errors: Vec::new(),
        }
    }

    fn fail(&mut self, message: String) {
        self.failed += 1;
        if self.errors.len() < 20 {
            self.errors.push(message);
        }
    }
}

/// A game from a store, before it becomes an entry.
#[derive(Debug)]
pub struct StoreGame {
    title: String,
    external_id: String,
    source: &'static str,
    played_minutes: Option<i64>,
    cover_url: Option<String>,
}

// ------------------------------------------------------------------- steam

#[derive(Deserialize)]
struct OwnedGames {
    response: OwnedGamesBody,
}

#[derive(Deserialize)]
struct OwnedGamesBody {
    #[serde(default)]
    games: Vec<SteamGame>,
}

#[derive(Deserialize)]
struct SteamGame {
    appid: i64,
    name: Option<String>,
    #[serde(default)]
    playtime_forever: i64,
}

/// `https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/`
pub fn steam_games(http: &dyn Http, key: &str, steam_id: &str) -> Result<Vec<StoreGame>> {
    let url = format!(
        "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key={}&steamid={}&include_appinfo=1&include_played_free_games=1&format=json",
        urlencoding::encode(key),
        urlencoding::encode(steam_id.trim())
    );

    let payload = http.get_json(&url)?;
    let parsed: OwnedGames = serde_json::from_value(payload).map_err(|error| {
        Error::Validation(format!(
            "Steam did not return a library: {error}. Check the SteamID and that the profile's game \
             details are public."
        ))
    })?;

    Ok(parsed
        .response
        .games
        .into_iter()
        .filter_map(|game| {
            let title = game.name?;
            if title.trim().is_empty() {
                return None;
            }
            Some(StoreGame {
                title,
                external_id: game.appid.to_string(),
                source: "steam",
                played_minutes: Some(game.playtime_forever),
                cover_url: Some(format!(
                    "https://cdn.akamai.steamstatic.com/steam/apps/{}/header.jpg",
                    game.appid
                )),
            })
        })
        .collect())
}

// --------------------------------------------------------------------- gog

/// Heroic's cache of a GOG account's games.
///
/// The shape is `{ "games": [ { "app_name": "…", "title": "…" } ] }`; older
/// builds wrote a bare array, so both are accepted.
pub fn gog_games_from_json(payload: &Value) -> Vec<StoreGame> {
    let list = payload
        .get("games")
        .and_then(Value::as_array)
        .or_else(|| payload.as_array());

    let Some(list) = list else {
        return Vec::new();
    };

    list.iter()
        .filter_map(|game| {
            let title = game
                .get("title")
                .or_else(|| game.get("name"))
                .and_then(Value::as_str)?
                .trim()
                .to_string();
            if title.is_empty() {
                return None;
            }

            let external_id = game
                .get("app_name")
                .or_else(|| game.get("appName"))
                .or_else(|| game.get("id"))
                .or_else(|| game.get("slug"))
                .and_then(|value| {
                    value
                        .as_str()
                        .map(str::to_string)
                        .or_else(|| value.as_i64().map(|id| id.to_string()))
                })?;

            Some(StoreGame {
                title,
                external_id,
                source: "gog",
                played_minutes: None,
                cover_url: game
                    .get("art_square")
                    .or_else(|| game.get("artSquare"))
                    .and_then(Value::as_str)
                    .map(str::to_string),
            })
        })
        .collect()
}

/// Where Heroic keeps its cache, if it is installed for this user.
pub fn heroic_library_path() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("HOME")?;

    for relative in [
        ".config/heroic/store_cache/gog_library.json",
        ".var/app/com.heroicgameslauncher.hgl/config/heroic/store_cache/gog_library.json",
    ] {
        let candidate = std::path::PathBuf::from(&home).join(relative);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    None
}

pub fn gog_games_from_file(path: &Path) -> Result<Vec<StoreGame>> {
    let bytes = std::fs::read(path).map_err(|error| {
        Error::Validation(format!("could not read {}: {error}", path.display()))
    })?;
    let payload: Value = serde_json::from_slice(&bytes).map_err(|error| {
        Error::Validation(format!(
            "{} is not the JSON this expects: {error}",
            path.display()
        ))
    })?;

    let games = gog_games_from_json(&payload);
    if games.is_empty() {
        return Err(Error::Validation(format!(
            "{} contained no games. Point this at Heroic's gog_library.json.",
            path.display()
        )));
    }
    Ok(games)
}

// ------------------------------------------------------------------ writing

fn already_present(conn: &Connection, game: &StoreGame) -> Result<bool> {
    let linked: Option<i64> = conn
        .query_row(
            "SELECT entry_id FROM external_ids WHERE source = ?1 AND external_id = ?2",
            [game.source, game.external_id.as_str()],
            |row| row.get(0),
        )
        .ok();
    if linked.is_some() {
        return Ok(true);
    }

    // A game added by hand may already sit there without a store link.
    let by_title: Option<i64> = conn
        .query_row(
            "SELECT id FROM entries WHERE media_type = 'game' AND lower(trim(title)) = lower(trim(?1)) AND deleted_at IS NULL",
            [game.title.as_str()],
            |row| row.get(0),
        )
        .ok();
    Ok(by_title.is_some())
}

fn write_games(
    conn: &Connection,
    paths: &AppPaths,
    http: Option<&dyn Http>,
    games: Vec<StoreGame>,
    fetch_covers: bool,
    mut report: LibraryImportReport,
) -> Result<LibraryImportReport> {
    for game in games {
        if already_present(conn, &game)? {
            report.skipped += 1;
            continue;
        }

        let input = crate::db::models::NewEntry {
            media_type: crate::db::models::MediaType::Game,
            category: None,
            title: game.title.clone(),
            release_year: None,
            status: Some(
                match game.played_minutes {
                    Some(minutes) if minutes > 0 => "played",
                    _ => "not_played",
                }
                .to_string(),
            ),
            rating: None,
            notes: None,
        };

        let entry = match entries::create(conn, &input) {
            Ok(entry) => entry,
            Err(error) => {
                report.fail(format!("{}: {error}", game.title));
                continue;
            }
        };

        if let Err(error) =
            crate::db::external_ids::link(conn, entry.id, game.source, &game.external_id)
        {
            report.fail(format!("{}: could not link: {error}", game.title));
        }

        // Play time becomes the progress, in hours, which is what the games
        // view already shows.
        if let Some(minutes) = game.played_minutes
            && minutes > 0
        {
            let hours = (minutes as f64 / 60.0 * 10.0).round() / 10.0;
            let patch = crate::db::models::EntryPatch {
                progress: Some(Some(hours)),
                progress_unit: Some(Some("hours".to_string())),
                ..Default::default()
            };
            if let Err(error) = entries::update(conn, entry.id, &patch) {
                report.fail(format!("{}: could not set play time: {error}", game.title));
            }
        }

        if fetch_covers && let Some(client) = http {
            // SteamGridDB first: portrait art, which is what a 2:3 card wants.
            let grid = crate::metadata::steamgriddb::store_cover(
                conn,
                paths,
                client,
                entry.id,
                &game.title,
            )
            .unwrap_or(false);

            let stored = grid
                || game
                    .cover_url
                    .as_deref()
                    .and_then(|url| client.get_bytes(url).ok())
                    .map(|bytes| covers::store_bytes(conn, paths, entry.id, &bytes).is_ok())
                    .unwrap_or(false);

            if stored {
                report.covers += 1;
            }
        }

        report.added += 1;
    }

    Ok(report)
}

pub fn import_steam(
    conn: &Connection,
    paths: &AppPaths,
    http: &dyn Http,
    key: &str,
    steam_id: &str,
    fetch_covers: bool,
) -> Result<LibraryImportReport> {
    let games = steam_games(http, key, steam_id)?;
    if games.is_empty() {
        return Err(Error::Validation(
            "Steam returned an empty library. Either the SteamID is wrong or the profile's game \
             details are private."
                .into(),
        ));
    }

    write_games(
        conn,
        paths,
        Some(http),
        games,
        fetch_covers,
        LibraryImportReport::new("Steam"),
    )
}

pub fn import_gog(
    conn: &Connection,
    paths: &AppPaths,
    http: &dyn Http,
    path: &Path,
    fetch_covers: bool,
) -> Result<LibraryImportReport> {
    let games = gog_games_from_file(path)?;
    write_games(
        conn,
        paths,
        Some(http),
        games,
        fetch_covers,
        LibraryImportReport::new("GOG"),
    )
}

/// Imports the games installed on this machine, with no key and no network.
pub fn import_local_steam(
    conn: &Connection,
    paths: &AppPaths,
    games: Vec<crate::steam_auth::LocalSteamGame>,
) -> Result<LibraryImportReport> {
    if games.is_empty() {
        return Err(Error::Validation(
            "No Steam games were found on this machine. If Steam lives elsewhere, sign in and use              the full library instead."
                .into(),
        ));
    }

    let store_games = games
        .into_iter()
        .map(|game| StoreGame {
            title: game.title,
            external_id: game.app_id,
            source: "steam",
            played_minutes: Some(game.playtime_minutes),
            cover_url: None,
        })
        .collect();

    // No HTTP client: the local scan has no artwork to fetch.
    write_games(
        conn,
        paths,
        None,
        store_games,
        false,
        LibraryImportReport::new("Steam (installed)"),
    )
}

pub fn remember_steam_id(conn: &Connection, steam_id: &str) -> Result<()> {
    settings::set(conn, STEAM_ID_KEY, steam_id.trim())
}

pub fn remembered_steam_id(conn: &Connection) -> Result<Option<String>> {
    settings::get(conn, STEAM_ID_KEY)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn reads_heroic_libraries_in_both_shapes() {
        let wrapped = serde_json::json!({
            "games": [
                { "app_name": "1207658924", "title": "Disco Elysium", "art_square": "https://x/a.jpg" },
                { "app_name": "1423049311", "title": "Cyberpunk 2077" },
                { "title": "" }
            ]
        });
        let games = gog_games_from_json(&wrapped);
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].title, "Disco Elysium");
        assert_eq!(games[0].external_id, "1207658924");
        assert_eq!(games[0].source, "gog");
        assert_eq!(games[0].cover_url.as_deref(), Some("https://x/a.jpg"));

        let bare = serde_json::json!([{ "id": 7, "name": "Morrowind" }]);
        let games = gog_games_from_json(&bare);
        assert_eq!(games[0].title, "Morrowind");
        assert_eq!(games[0].external_id, "7");
    }

    #[test]
    fn parses_a_steam_owned_games_response() {
        struct Fixture(Value);
        impl Http for Fixture {
            fn get_json(&self, _url: &str) -> Result<Value> {
                Ok(self.0.clone())
            }
            fn get_json_with_headers(&self, url: &str, _: &[(&str, &str)]) -> Result<Value> {
                self.get_json(url)
            }
            fn post_json(&self, _: &str, _: &Value) -> Result<Value> {
                Err(Error::Internal("unused".into()))
            }
            fn get_bytes(&self, _: &str) -> Result<Vec<u8>> {
                Err(Error::Internal("unused".into()))
            }
        }

        let http = Fixture(serde_json::json!({
            "response": { "games": [
                { "appid": 1145360, "name": "Hades", "playtime_forever": 150 },
                { "appid": 2, "name": "Unnamed" },
                { "appid": 3 }
            ]}
        }));

        let games = steam_games(&http, "key", "76561198000000000").unwrap();
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].external_id, "1145360");
        assert_eq!(games[0].played_minutes, Some(150));
        assert_eq!(
            games[0].cover_url.as_deref(),
            Some("https://cdn.akamai.steamstatic.com/steam/apps/1145360/header.jpg")
        );
    }

    #[test]
    fn a_private_profile_is_reported_clearly() {
        struct Empty;
        impl Http for Empty {
            fn get_json(&self, _url: &str) -> Result<Value> {
                Ok(serde_json::json!({}))
            }
            fn get_json_with_headers(&self, url: &str, _: &[(&str, &str)]) -> Result<Value> {
                self.get_json(url)
            }
            fn post_json(&self, _: &str, _: &Value) -> Result<Value> {
                Err(Error::Internal("unused".into()))
            }
            fn get_bytes(&self, _: &str) -> Result<Vec<u8>> {
                Err(Error::Internal("unused".into()))
            }
        }

        let error = steam_games(&Empty, "key", "1").unwrap_err();
        assert!(matches!(error, Error::Validation(_)));
    }
}
