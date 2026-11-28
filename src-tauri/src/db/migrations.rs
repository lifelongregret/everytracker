//! Append-only migration chain.
//!
//! Rules:
//!   * never edit a migration that has shipped; add a new one,
//!   * `LATEST_SCHEMA_VERSION` must equal the number of migrations,
//!   * a database written by a newer build is refused, not upgraded or truncated.

use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

use crate::error::{Error, Result};

pub const LATEST_SCHEMA_VERSION: i64 = 2;

fn all() -> Migrations<'static> {
    Migrations::new(vec![
        M::up(include_str!("../../migrations/0001_init.sql")),
        M::up(include_str!("../../migrations/0002_performance.sql")),
    ])
}

pub fn supported_version() -> i64 {
    LATEST_SCHEMA_VERSION
}

pub fn current_version(conn: &Connection) -> Result<i64> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    Ok(version)
}

/// Brings the database up to `LATEST_SCHEMA_VERSION`, refusing to touch a
/// database that was created by a newer version of the app.
pub fn apply(conn: &mut Connection) -> Result<()> {
    let found = current_version(conn)?;
    if found > LATEST_SCHEMA_VERSION {
        return Err(Error::SchemaTooNew {
            found,
            supported: LATEST_SCHEMA_VERSION,
        });
    }

    all().to_latest(conn)?;

    // Refreshes the planner's statistics after a schema change; a no-op when
    // there is nothing to learn yet.
    conn.execute_batch("PRAGMA optimize")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn migration_count_matches_the_declared_version() {
        // `Migrations::len` is not public, so this guards the invariant directly:
        // a fresh database must land exactly on LATEST_SCHEMA_VERSION.
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn).unwrap();
        assert_eq!(current_version(&conn).unwrap(), LATEST_SCHEMA_VERSION);
    }

    #[test]
    fn a_newer_database_is_refused() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", LATEST_SCHEMA_VERSION + 1)
            .unwrap();

        let error = apply(&mut conn).unwrap_err();
        assert!(matches!(error, Error::SchemaTooNew { .. }));
        assert_eq!(error.code(), "schema_too_new");
    }

    #[test]
    fn a_version_one_database_upgrades_and_keeps_its_rows() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(include_str!("../../migrations/0001_init.sql"))
            .unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();

        conn.execute(
            "INSERT INTO entries (media_type, title, sort_title, status, created_at, updated_at)
             VALUES ('book', 'Piranesi', 'piranesi', 'not_read', '2026-01-01T00:00:00Z',
                     '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();

        apply(&mut conn).unwrap();

        assert_eq!(current_version(&conn).unwrap(), LATEST_SCHEMA_VERSION);
        let title: String = conn
            .query_row("SELECT title FROM v_entries", [], |row| row.get(0))
            .unwrap();
        assert_eq!(title, "Piranesi");
    }

    #[test]
    fn the_performance_indexes_exist() {
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn).unwrap();

        let mut statement = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'index' AND name LIKE 'idx_%'")
            .unwrap();
        let names: Vec<String> = statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<std::result::Result<_, _>>()
            .unwrap();

        for expected in [
            "idx_episodes_season_watched",
            "idx_entries_live_title",
            "idx_entries_live_rating",
            "idx_entries_live_created",
            "idx_entries_live_finished",
            "idx_entries_live_media",
            "idx_seasons_entry_number",
        ] {
            assert!(
                names.iter().any(|name| name == expected),
                "missing index {expected}"
            );
        }
    }

    #[test]
    fn applying_twice_is_a_no_op() {
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn).unwrap();
        apply(&mut conn).unwrap();
        assert_eq!(current_version(&conn).unwrap(), LATEST_SCHEMA_VERSION);
    }
}
