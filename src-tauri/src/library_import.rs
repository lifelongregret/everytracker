//! Pulling a whole games library out of Steam.

use rusqlite::Connection;
use serde::Serialize;

use crate::covers;
use crate::db::{entries, settings};
use crate::error::{Error, Result};
use crate::metadata::Http;
use crate::paths::AppPaths;

pub const STEAM_ID_KEY: &str = "steam_id";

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
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    fn memory() -> Connection {
        crate::db::open_in_memory().expect("in-memory database")
    }

    #[test]
    fn imports_local_games_with_play_time() {
        let dir = std::env::temp_dir().join(format!("everytracker-local-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = AppPaths::new(dir);
        paths.ensure_dirs().unwrap();

        let conn = memory();
        let games = vec![
            crate::steam_auth::LocalSteamGame {
                app_id: "1145360".into(),
                title: "Hades".into(),
                playtime_minutes: 150,
            },
            crate::steam_auth::LocalSteamGame {
                app_id: "570".into(),
                title: "Dota 2".into(),
                playtime_minutes: 0,
            },
        ];

        let report = import_local_steam(&conn, &paths, games.clone()).unwrap();
        assert_eq!(report.added, 2);
        assert_eq!(report.covers, 0);

        let entries = crate::db::entries::list(&conn, &Default::default()).unwrap();
        let hades = entries.iter().find(|entry| entry.title == "Hades").unwrap();
        assert_eq!(hades.status, "played");
        assert_eq!(hades.progress, Some(2.5));
        assert_eq!(hades.progress_unit.as_deref(), Some("hours"));

        let dota = entries
            .iter()
            .find(|entry| entry.title == "Dota 2")
            .unwrap();
        assert_eq!(dota.status, "not_played");

        // A second pass adds nothing.
        let again = import_local_steam(&conn, &paths, games).unwrap();
        assert_eq!(again.added, 0);
        assert_eq!(again.skipped, 2);

        std::fs::remove_dir_all(paths.data_dir()).unwrap();
    }

    #[test]
    fn an_empty_scan_is_reported() {
        let dir = std::env::temp_dir().join(format!("everytracker-empty-{}", std::process::id()));
        let paths = AppPaths::new(dir);
        paths.ensure_dirs().unwrap();
        let conn = memory();

        let error = import_local_steam(&conn, &paths, Vec::new()).unwrap_err();
        assert!(matches!(error, Error::Validation(_)));

        std::fs::remove_dir_all(paths.data_dir()).unwrap();
    }
}
