//! Credits: who made the thing. Roles are free text because providers and the
//! user describe them differently ("developer", "publisher", "author",
//! "director", "studio"), and a fixed enum would force round-tripping through
//! "other".

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::db::entries;
use crate::error::{Error, Result};

pub const MAX_ROLE_LEN: usize = 60;
pub const MAX_NAME_LEN: usize = 200;
pub const MAX_CREDITS: usize = 100;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Credit {
    pub id: i64,
    pub role: String,
    pub name: String,
    pub position: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewCredit {
    pub role: String,
    pub name: String,
}

fn clean(value: &str, label: &str, max: usize) -> Result<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(Error::Validation(format!("a credit needs a {label}")));
    }
    if trimmed.chars().count() > max {
        return Err(Error::Validation(format!(
            "the {label} must be at most {max} characters"
        )));
    }
    Ok(trimmed.to_string())
}

pub fn for_entry(conn: &Connection, entry_id: i64) -> Result<Vec<Credit>> {
    let mut statement = conn.prepare_cached(
        "SELECT id, role, name, position
         FROM entry_credits
         WHERE entry_id = ?1
         ORDER BY position, id",
    )?;

    let rows = statement.query_map([entry_id], |row| {
        Ok(Credit {
            id: row.get(0)?,
            role: row.get(1)?,
            name: row.get(2)?,
            position: row.get(3)?,
        })
    })?;

    let mut credits = Vec::new();
    for row in rows {
        credits.push(row?);
    }
    Ok(credits)
}

/// Replaces every credit on an entry, preserving the submitted order.
pub fn replace_for_entry(
    conn: &Connection,
    entry_id: i64,
    credits: &[NewCredit],
) -> Result<Vec<Credit>> {
    entries::get(conn, entry_id)?;

    if credits.len() > MAX_CREDITS {
        return Err(Error::Validation(format!(
            "an entry can have at most {MAX_CREDITS} credits"
        )));
    }

    let cleaned: Vec<(String, String)> = credits
        .iter()
        .map(|credit| {
            Ok((
                clean(&credit.role, "role", MAX_ROLE_LEN)?,
                clean(&credit.name, "name", MAX_NAME_LEN)?,
            ))
        })
        .collect::<Result<_>>()?;

    let transaction = conn.unchecked_transaction()?;
    transaction.execute("DELETE FROM entry_credits WHERE entry_id = ?1", [entry_id])?;
    for (position, (role, name)) in cleaned.iter().enumerate() {
        transaction.execute(
            "INSERT INTO entry_credits (entry_id, role, name, position) VALUES (?1, ?2, ?3, ?4)",
            params![entry_id, role, name, position as i64],
        )?;
    }
    transaction.commit()?;

    for_entry(conn, entry_id)
}
