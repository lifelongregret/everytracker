//! Tags: free-form labels shared across the whole library.
//!
//! Tag names are unique case-insensitively, so "Sci-Fi" and "sci-fi" are one
//! tag. Attaching a tag that does not exist creates it.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::db::entries;
use crate::error::{Error, Result};
use crate::timeutil;

pub const MAX_TAG_LEN: usize = 60;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub id: i64,
    pub name: String,
}

/// A tag plus how many live entries carry it, for the filter dropdown.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagCount {
    pub name: String,
    pub entry_count: i64,
}

fn normalize(name: &str) -> Result<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(Error::Validation("a tag needs a name".into()));
    }
    if trimmed.chars().count() > MAX_TAG_LEN {
        return Err(Error::Validation(format!(
            "a tag must be at most {MAX_TAG_LEN} characters"
        )));
    }
    Ok(trimmed.to_string())
}

pub fn for_entry(conn: &Connection, entry_id: i64) -> Result<Vec<Tag>> {
    let mut statement = conn.prepare_cached(
        "SELECT t.id, t.name
         FROM tags t
         JOIN entry_tags et ON et.tag_id = t.id
         WHERE et.entry_id = ?1
         ORDER BY t.name COLLATE NOCASE",
    )?;

    let rows = statement.query_map([entry_id], |row| {
        Ok(Tag {
            id: row.get(0)?,
            name: row.get(1)?,
        })
    })?;

    let mut tags = Vec::new();
    for row in rows {
        tags.push(row?);
    }
    Ok(tags)
}

/// Every tag in use, with a count of live entries, ordered by name.
pub fn all_with_counts(conn: &Connection) -> Result<Vec<TagCount>> {
    let mut statement = conn.prepare_cached(
        "SELECT t.name, COUNT(e.id) AS entry_count
         FROM tags t
         JOIN entry_tags et ON et.tag_id = t.id
         JOIN entries e ON e.id = et.entry_id AND e.deleted_at IS NULL
         GROUP BY t.id
         HAVING entry_count > 0
         ORDER BY t.name COLLATE NOCASE",
    )?;

    let rows = statement.query_map([], |row| {
        Ok(TagCount {
            name: row.get(0)?,
            entry_count: row.get(1)?,
        })
    })?;

    let mut counts = Vec::new();
    for row in rows {
        counts.push(row?);
    }
    Ok(counts)
}

/// Finds a tag id by name, ignoring case and surrounding whitespace.
fn find_id(conn: &Connection, name: &str) -> Result<Option<i64>> {
    let id = conn
        .query_row(
            "SELECT id FROM tags WHERE name = ?1 COLLATE NOCASE",
            [name],
            |row| row.get(0),
        )
        .optional()?;
    Ok(id)
}

fn ensure_exists(conn: &Connection, entry_id: i64) -> Result<()> {
    // Reading the entry is the cheapest reliable existence check and keeps the
    // error consistent with the rest of the API (NotFound carries the id).
    entries::get(conn, entry_id).map(|_| ())
}

/// Attaches `name` to the entry, creating the tag if needed. Idempotent.
pub fn attach(conn: &Connection, entry_id: i64, name: &str) -> Result<Tag> {
    let name = normalize(name)?;
    ensure_exists(conn, entry_id)?;

    let tag_id = match find_id(conn, &name)? {
        Some(id) => id,
        None => {
            conn.execute(
                "INSERT INTO tags (name, created_at) VALUES (?1, ?2)",
                params![name, timeutil::now_utc_rfc3339()],
            )?;
            conn.last_insert_rowid()
        }
    };

    conn.execute(
        "INSERT OR IGNORE INTO entry_tags (entry_id, tag_id) VALUES (?1, ?2)",
        params![entry_id, tag_id],
    )?;

    // Report the canonical spelling, which may differ from what was passed in.
    let stored: String =
        conn.query_row("SELECT name FROM tags WHERE id = ?1", [tag_id], |row| {
            row.get(0)
        })?;

    Ok(Tag {
        id: tag_id,
        name: stored,
    })
}

/// Removes the link between an entry and a tag. The tag itself is kept, because
/// other entries may use it and because it may be re-attached.
pub fn detach(conn: &Connection, entry_id: i64, name: &str) -> Result<()> {
    let name = normalize(name)?;

    let Some(tag_id) = find_id(conn, &name)? else {
        return Err(Error::Validation(format!(
            "there is no tag called '{name}'"
        )));
    };

    let removed = conn.execute(
        "DELETE FROM entry_tags WHERE entry_id = ?1 AND tag_id = ?2",
        params![entry_id, tag_id],
    )?;

    if removed == 0 {
        return Err(Error::Validation(format!(
            "this entry is not tagged '{name}'"
        )));
    }
    Ok(())
}

/// Replaces every tag on an entry in one transaction, which is what the entry
/// form submits.
pub fn set_for_entry(conn: &Connection, entry_id: i64, names: &[String]) -> Result<Vec<Tag>> {
    ensure_exists(conn, entry_id)?;

    let transaction = conn.unchecked_transaction()?;
    transaction.execute("DELETE FROM entry_tags WHERE entry_id = ?1", [entry_id])?;
    for name in names {
        let name = normalize(name)?;
        let tag_id = match find_id(&transaction, &name)? {
            Some(id) => id,
            None => {
                transaction.execute(
                    "INSERT INTO tags (name, created_at) VALUES (?1, ?2)",
                    params![name, timeutil::now_utc_rfc3339()],
                )?;
                transaction.last_insert_rowid()
            }
        };
        transaction.execute(
            "INSERT OR IGNORE INTO entry_tags (entry_id, tag_id) VALUES (?1, ?2)",
            params![entry_id, tag_id],
        )?;
    }
    transaction.commit()?;

    for_entry(conn, entry_id)
}
