//! Provider identities.
//!
//! `(source, external_id)` is unique across the whole library, which is what
//! makes import and provider lookups deduplicate instead of duplicating.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::db::entries;
use crate::db::models::Entry;
use crate::error::{Error, Result};

pub const MAX_SOURCE_LEN: usize = 40;
pub const MAX_EXTERNAL_ID_LEN: usize = 200;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalId {
    pub source: String,
    pub external_id: String,
}

fn clean(value: &str, label: &str, max: usize) -> Result<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(Error::Validation(format!("a link needs a {label}")));
    }
    if trimmed.chars().count() > max {
        return Err(Error::Validation(format!(
            "the {label} must be at most {max} characters"
        )));
    }
    Ok(trimmed.to_string())
}

pub fn for_entry(conn: &Connection, entry_id: i64) -> Result<Vec<ExternalId>> {
    let mut statement = conn.prepare_cached(
        "SELECT source, external_id
         FROM external_ids
         WHERE entry_id = ?1
         ORDER BY source, external_id",
    )?;

    let rows = statement.query_map([entry_id], |row| {
        Ok(ExternalId {
            source: row.get(0)?,
            external_id: row.get(1)?,
        })
    })?;

    let mut ids = Vec::new();
    for row in rows {
        ids.push(row?);
    }
    Ok(ids)
}

/// Which entry already claims `(source, external_id)`, if any.
pub fn owner_of(conn: &Connection, source: &str, external_id: &str) -> Result<Option<i64>> {
    let owner = conn
        .query_row(
            "SELECT entry_id FROM external_ids WHERE source = ?1 AND external_id = ?2",
            params![source, external_id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(owner)
}

/// Links an entry to a provider identity.
///
/// Fails with `Conflict` when a *different* entry already claims it, because
/// silently stealing the link would break deduplication later. Re-linking the
/// same entry is a no-op.
pub fn link(conn: &Connection, entry_id: i64, source: &str, external_id: &str) -> Result<()> {
    let source = clean(source, "source", MAX_SOURCE_LEN)?;
    let external_id = clean(external_id, "external id", MAX_EXTERNAL_ID_LEN)?;

    entries::get(conn, entry_id)?;

    if let Some(owner) = owner_of(conn, &source, &external_id)?
        && owner != entry_id
    {
        return Err(Error::Conflict(format!(
            "that {source} entry is already linked to a different entry (id {owner})"
        )));
    }

    conn.execute(
        "INSERT OR IGNORE INTO external_ids (entry_id, source, external_id) VALUES (?1, ?2, ?3)",
        params![entry_id, source, external_id],
    )?;
    Ok(())
}

pub fn unlink(conn: &Connection, entry_id: i64, source: &str, external_id: &str) -> Result<()> {
    let removed = conn.execute(
        "DELETE FROM external_ids WHERE entry_id = ?1 AND source = ?2 AND external_id = ?3",
        params![entry_id, source.trim(), external_id.trim()],
    )?;

    if removed == 0 {
        return Err(Error::Validation(
            "this entry is not linked to that provider id".into(),
        ));
    }
    Ok(())
}

/// Looks up the entry that owns a provider identity. This is the deduplication
/// primitive: match here first, fall back to title + year, and only then create.
pub fn find_entry(conn: &Connection, source: &str, external_id: &str) -> Result<Option<Entry>> {
    let owner = owner_of(conn, source.trim(), external_id.trim())?;
    match owner {
        Some(id) => Ok(Some(entries::get(conn, id)?)),
        None => Ok(None),
    }
}
