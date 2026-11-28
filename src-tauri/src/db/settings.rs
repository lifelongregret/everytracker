//! Machine-local preferences: a Steam id, the last import folder, and so on.
//!
//! Not secrets — those live in the OS keyring.

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::Result;

pub fn get(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()?)
}

pub fn set(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value, crate::timeutil::now_utc_rfc3339()],
    )?;
    Ok(())
}

pub fn remove(conn: &Connection, key: &str) -> Result<()> {
    conn.execute("DELETE FROM settings WHERE key = ?1", [key])?;
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    #[test]
    fn writes_reads_and_overwrites() {
        let conn = open_in_memory().unwrap();
        assert_eq!(get(&conn, "steam_id").unwrap(), None);

        set(&conn, "steam_id", "76561198000000000").unwrap();
        assert_eq!(
            get(&conn, "steam_id").unwrap().as_deref(),
            Some("76561198000000000")
        );

        set(&conn, "steam_id", "76561198000000001").unwrap();
        assert_eq!(
            get(&conn, "steam_id").unwrap().as_deref(),
            Some("76561198000000001")
        );

        remove(&conn, "steam_id").unwrap();
        assert_eq!(get(&conn, "steam_id").unwrap(), None);
    }
}
