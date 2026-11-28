//! Database access. Nothing in this module depends on Tauri, so all of it is
//! testable against an in-memory SQLite database.

pub mod credits;
pub mod custom_fields;
pub mod entries;
pub mod external_ids;
pub mod migrations;
pub mod models;
pub mod shows;
pub mod tags;

use std::path::Path;
use std::time::Duration;

use rusqlite::Connection;

use crate::error::Result;

/// Opens (or creates) the database file, applies the connection pragmas, and
/// runs migrations. WAL is used for file databases only; in-memory databases
/// do not support it.
pub fn open(path: &Path) -> Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.query_row("PRAGMA journal_mode = WAL", [], |row| {
        row.get::<_, String>(0)
    })?;
    configure(&conn)?;
    migrations::apply(&mut conn)?;
    Ok(conn)
}

/// A fresh, migrated, in-memory database. This is what every repository test uses.
pub fn open_in_memory() -> Result<Connection> {
    let mut conn = Connection::open_in_memory()?;
    configure(&conn)?;
    migrations::apply(&mut conn)?;
    Ok(conn)
}

fn configure(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.busy_timeout(Duration::from_secs(5))?;

    // WAL plus NORMAL is the usual recommendation: durable across app crashes,
    // and far fewer fsyncs than FULL. FULL is not worth the cost for a local
    // catalogue that also keeps its own backups.
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    // 32 MiB of page cache and temporary tables in memory: this database is
    // small enough to live almost entirely in cache.
    conn.pragma_update(None, "cache_size", -32_000)?;
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    Ok(())
}

pub fn schema_version(conn: &Connection) -> Result<i64> {
    migrations::current_version(conn)
}

/// `PRAGMA integrity_check` returns "ok" for a healthy database.
pub fn integrity_check(conn: &Connection) -> Result<String> {
    let result: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    Ok(result)
}

pub fn foreign_key_check(conn: &Connection) -> Result<Vec<String>> {
    let mut statement = conn.prepare("PRAGMA foreign_key_check")?;
    let rows = statement.query_map([], |row| {
        let table: String = row.get(0)?;
        let rowid: i64 = row.get(1)?;
        Ok(format!("{table} row {rowid}"))
    })?;

    let mut violations = Vec::new();
    for row in rows {
        violations.push(row?);
    }
    Ok(violations)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_database_is_migrated_and_healthy() {
        let conn = open_in_memory().unwrap();
        assert_eq!(
            schema_version(&conn).unwrap(),
            migrations::LATEST_SCHEMA_VERSION
        );
        assert_eq!(integrity_check(&conn).unwrap(), "ok");
        assert!(foreign_key_check(&conn).unwrap().is_empty());
    }

    #[test]
    fn foreign_keys_are_enforced() {
        let conn = open_in_memory().unwrap();
        let result = conn.execute(
            "INSERT INTO entry_tags (entry_id, tag_id) VALUES (999, 999)",
            [],
        );
        assert!(result.is_err());
    }

    #[test]
    fn file_database_is_created_and_uses_wal() {
        let dir = std::env::temp_dir().join(format!("everytracker-db-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.db");

        {
            let conn = open(&path).unwrap();
            let mode: String = conn
                .query_row("PRAGMA journal_mode", [], |row| row.get(0))
                .unwrap();
            assert_eq!(mode, "wal");
        }

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
