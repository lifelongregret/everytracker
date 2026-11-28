//! Seasons and episodes for shows.
//!
//! Two rules shape this module:
//!   * an episode is a bare watched flag — there are no per-episode dates,
//!   * season status is explicit (`dropped` is a deliberate override) but flips
//!     to `watched` automatically once every episode is ticked, and back when
//!     an episode is unticked.
//!
//! The entry's own status is a rollup that is recomputed in the same
//! transaction as any change, so it can never disagree with the seasons.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::db::entries;
use crate::db::models::MediaType;
use crate::error::{Error, Result};
use crate::timeutil;

pub const MAX_SEASON_NUMBER: i64 = 100;
pub const MAX_EPISODES_PER_SEASON: i64 = 1000;
pub const MAX_EPISODE_TITLE_LEN: usize = 300;

pub const SEASON_STATUSES: [&str; 3] = ["not_watched", "watched", "dropped"];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Season {
    pub id: i64,
    pub entry_id: i64,
    pub number: i64,
    pub title: Option<String>,
    pub status: String,
    pub episode_count: i64,
    pub watched_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Episode {
    pub id: i64,
    pub season_id: i64,
    pub number: i64,
    pub title: Option<String>,
    pub air_date: Option<String>,
    pub watched: bool,
}

fn validate_season_status(status: &str) -> Result<()> {
    if SEASON_STATUSES.contains(&status) {
        Ok(())
    } else {
        Err(Error::Validation(format!(
            "'{status}' is not a valid season status"
        )))
    }
}

fn require_show(conn: &Connection, entry_id: i64) -> Result<()> {
    let entry = entries::get(conn, entry_id)?;
    if entry.media_type == MediaType::Show {
        Ok(())
    } else {
        Err(Error::Validation(
            "only shows have seasons and episodes".into(),
        ))
    }
}

fn entry_of_season(conn: &Connection, season_id: i64) -> Result<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT entry_id FROM seasons WHERE id = ?1",
            [season_id],
            |row| row.get(0),
        )
        .optional()?)
}

fn entry_of_episode(conn: &Connection, episode_id: i64) -> Result<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT s.entry_id
             FROM episodes e
             JOIN seasons s ON s.id = e.season_id
             WHERE e.id = ?1",
            [episode_id],
            |row| row.get(0),
        )
        .optional()?)
}

fn read_season(conn: &Connection, season_id: i64) -> Result<Season> {
    let season = conn
        .query_row(
            "SELECT s.id, s.entry_id, s.number, s.title, s.status,
                    COUNT(e.id),
                    COALESCE(SUM(e.watched), 0)
             FROM seasons s
             LEFT JOIN episodes e ON e.season_id = s.id
             WHERE s.id = ?1
             GROUP BY s.id",
            [season_id],
            |row| {
                Ok(Season {
                    id: row.get(0)?,
                    entry_id: row.get(1)?,
                    number: row.get(2)?,
                    title: row.get(3)?,
                    status: row.get(4)?,
                    episode_count: row.get(5)?,
                    watched_count: row.get(6)?,
                })
            },
        )
        .optional()?;

    season.ok_or(Error::NotFound(season_id))
}

pub fn seasons(conn: &Connection, entry_id: i64) -> Result<Vec<Season>> {
    let mut statement = conn.prepare_cached(
        "SELECT s.id, s.entry_id, s.number, s.title, s.status,
                COUNT(e.id),
                COALESCE(SUM(e.watched), 0)
         FROM seasons s
         LEFT JOIN episodes e ON e.season_id = s.id
         WHERE s.entry_id = ?1
         GROUP BY s.id
         ORDER BY s.number",
    )?;

    let rows = statement.query_map([entry_id], |row| {
        Ok(Season {
            id: row.get(0)?,
            entry_id: row.get(1)?,
            number: row.get(2)?,
            title: row.get(3)?,
            status: row.get(4)?,
            episode_count: row.get(5)?,
            watched_count: row.get(6)?,
        })
    })?;

    let mut result = Vec::new();
    for row in rows {
        result.push(row?);
    }
    Ok(result)
}

pub fn episodes(conn: &Connection, season_id: i64) -> Result<Vec<Episode>> {
    let mut statement = conn.prepare_cached(
        "SELECT id, season_id, number, title, air_date, watched
         FROM episodes
         WHERE season_id = ?1
         ORDER BY number",
    )?;

    let rows = statement.query_map([season_id], |row| {
        let watched: i64 = row.get(5)?;
        Ok(Episode {
            id: row.get(0)?,
            season_id: row.get(1)?,
            number: row.get(2)?,
            title: row.get(3)?,
            air_date: row.get(4)?,
            watched: watched != 0,
        })
    })?;

    let mut result = Vec::new();
    for row in rows {
        result.push(row?);
    }
    Ok(result)
}

/// Adds a season and its placeholder episodes in one transaction.
pub fn add_season(
    conn: &Connection,
    entry_id: i64,
    number: i64,
    title: Option<&str>,
    episode_count: i64,
) -> Result<Season> {
    require_show(conn, entry_id)?;

    if !(1..=MAX_SEASON_NUMBER).contains(&number) {
        return Err(Error::Validation(format!(
            "the season number must be between 1 and {MAX_SEASON_NUMBER}"
        )));
    }
    if !(0..=MAX_EPISODES_PER_SEASON).contains(&episode_count) {
        return Err(Error::Validation(format!(
            "a season can have between 0 and {MAX_EPISODES_PER_SEASON} episodes"
        )));
    }
    if let Some(title) = title
        && title.trim().chars().count() > MAX_EPISODE_TITLE_LEN
    {
        return Err(Error::Validation(format!(
            "a season title must be at most {MAX_EPISODE_TITLE_LEN} characters"
        )));
    }

    let transaction = conn.unchecked_transaction()?;

    let duplicate: Option<i64> = transaction
        .query_row(
            "SELECT id FROM seasons WHERE entry_id = ?1 AND number = ?2",
            params![entry_id, number],
            |row| row.get(0),
        )
        .optional()?;
    if duplicate.is_some() {
        return Err(Error::Conflict(format!(
            "season {number} already exists for this show"
        )));
    }

    transaction.execute(
        "INSERT INTO seasons (entry_id, number, title, status) VALUES (?1, ?2, ?3, 'not_watched')",
        params![
            entry_id,
            number,
            title.map(str::trim).filter(|t| !t.is_empty())
        ],
    )?;
    let season_id = transaction.last_insert_rowid();

    for episode_number in 1..=episode_count {
        transaction.execute(
            "INSERT INTO episodes (season_id, number, watched) VALUES (?1, ?2, 0)",
            params![season_id, episode_number],
        )?;
    }

    recompute_entry_status(&transaction, entry_id)?;
    transaction.commit()?;

    read_season(conn, season_id)
}

/// Creates a season with concrete episodes, used when a provider supplies
/// episode titles and air dates. Skips a season that already exists.
pub fn add_season_with_episodes(
    conn: &Connection,
    entry_id: i64,
    number: i64,
    title: Option<&str>,
    episodes: &[(i64, Option<String>, Option<String>)],
) -> Result<Option<Season>> {
    require_show(conn, entry_id)?;

    let existing: Option<i64> = conn
        .query_row(
            "SELECT id FROM seasons WHERE entry_id = ?1 AND number = ?2",
            params![entry_id, number],
            |row| row.get(0),
        )
        .optional()?;
    if existing.is_some() {
        return Ok(None);
    }

    let transaction = conn.unchecked_transaction()?;
    transaction.execute(
        "INSERT INTO seasons (entry_id, number, title, status) VALUES (?1, ?2, ?3, 'not_watched')",
        params![
            entry_id,
            number,
            title.map(str::trim).filter(|t| !t.is_empty())
        ],
    )?;
    let season_id = transaction.last_insert_rowid();

    for (episode_number, episode_title, air_date) in episodes {
        transaction.execute(
            "INSERT INTO episodes (season_id, number, title, air_date, watched)
             VALUES (?1, ?2, ?3, ?4, 0)",
            params![season_id, episode_number, episode_title, air_date],
        )?;
    }

    recompute_entry_status(&transaction, entry_id)?;
    transaction.commit()?;

    Ok(Some(read_season(conn, season_id)?))
}

/// Appends episodes so "this season has three more" does not need a re-entry of
/// the whole season.
pub fn add_episodes(conn: &Connection, season_id: i64, count: i64) -> Result<Vec<Episode>> {
    if !(1..=MAX_EPISODES_PER_SEASON).contains(&count) {
        return Err(Error::Validation(
            "you can add between 1 and 1000 episodes at a time".into(),
        ));
    }

    let Some(entry_id) = entry_of_season(conn, season_id)? else {
        return Err(Error::NotFound(season_id));
    };

    let transaction = conn.unchecked_transaction()?;
    let existing: i64 = transaction.query_row(
        "SELECT COALESCE(MAX(number), 0) FROM episodes WHERE season_id = ?1",
        [season_id],
        |row| row.get(0),
    )?;

    if existing + count > MAX_EPISODES_PER_SEASON {
        return Err(Error::Validation(format!(
            "a season can have at most {MAX_EPISODES_PER_SEASON} episodes"
        )));
    }

    for offset in 1..=count {
        transaction.execute(
            "INSERT INTO episodes (season_id, number, watched) VALUES (?1, ?2, 0)",
            params![season_id, existing + offset],
        )?;
    }

    // The season may have been watched before; new unwatched episodes reopen it.
    sync_season_status(&transaction, season_id)?;
    recompute_entry_status(&transaction, entry_id)?;
    transaction.commit()?;

    episodes(conn, season_id)
}

/// Sets a season's status explicitly. `dropped` is the manual override that is
/// allowed to contradict the episode counts.
pub fn set_season_status(conn: &Connection, season_id: i64, status: &str) -> Result<Season> {
    validate_season_status(status)?;

    let Some(entry_id) = entry_of_season(conn, season_id)? else {
        return Err(Error::NotFound(season_id));
    };

    let transaction = conn.unchecked_transaction()?;
    transaction.execute(
        "UPDATE seasons SET status = ?1 WHERE id = ?2",
        params![status, season_id],
    )?;
    recompute_entry_status(&transaction, entry_id)?;
    transaction.commit()?;

    read_season(conn, season_id)
}

pub fn rename_season(conn: &Connection, season_id: i64, title: Option<&str>) -> Result<Season> {
    if entry_of_season(conn, season_id)?.is_none() {
        return Err(Error::NotFound(season_id));
    }

    let cleaned = title.map(str::trim).filter(|t| !t.is_empty());
    if let Some(title) = cleaned
        && title.chars().count() > MAX_EPISODE_TITLE_LEN
    {
        return Err(Error::Validation(format!(
            "a season title must be at most {MAX_EPISODE_TITLE_LEN} characters"
        )));
    }

    conn.execute(
        "UPDATE seasons SET title = ?1 WHERE id = ?2",
        params![cleaned, season_id],
    )?;
    read_season(conn, season_id)
}

/// Removes a season and its episodes, then rolls the entry status up again.
pub fn remove_season(conn: &Connection, season_id: i64) -> Result<()> {
    let entry_id = entry_of_season(conn, season_id)?.ok_or(Error::NotFound(season_id))?;

    let transaction = conn.unchecked_transaction()?;
    transaction.execute("DELETE FROM seasons WHERE id = ?1", [season_id])?;
    recompute_entry_status(&transaction, entry_id)?;
    transaction.commit()?;
    Ok(())
}

pub fn rename_episode(conn: &Connection, episode_id: i64, title: Option<&str>) -> Result<Episode> {
    let cleaned = title.map(str::trim).filter(|t| !t.is_empty());
    if let Some(title) = cleaned
        && title.chars().count() > MAX_EPISODE_TITLE_LEN
    {
        return Err(Error::Validation(format!(
            "an episode title must be at most {MAX_EPISODE_TITLE_LEN} characters"
        )));
    }

    let changed = conn.execute(
        "UPDATE episodes SET title = ?1 WHERE id = ?2",
        params![cleaned, episode_id],
    )?;
    if changed == 0 {
        return Err(Error::NotFound(episode_id));
    }

    read_episode(conn, episode_id)
}

fn read_episode(conn: &Connection, episode_id: i64) -> Result<Episode> {
    let episode = conn
        .query_row(
            "SELECT id, season_id, number, title, air_date, watched FROM episodes WHERE id = ?1",
            [episode_id],
            |row| {
                let watched: i64 = row.get(5)?;
                Ok(Episode {
                    id: row.get(0)?,
                    season_id: row.get(1)?,
                    number: row.get(2)?,
                    title: row.get(3)?,
                    air_date: row.get(4)?,
                    watched: watched != 0,
                })
            },
        )
        .optional()?;

    episode.ok_or(Error::NotFound(episode_id))
}

/// Ticks or unticks an episode, then fixes up the season and entry statuses.
pub fn set_episode_watched(conn: &Connection, episode_id: i64, watched: bool) -> Result<Episode> {
    let Some(entry_id) = entry_of_episode(conn, episode_id)? else {
        return Err(Error::NotFound(episode_id));
    };

    let transaction = conn.unchecked_transaction()?;
    transaction.execute(
        "UPDATE episodes SET watched = ?1 WHERE id = ?2",
        params![i64::from(watched), episode_id],
    )?;

    let season_id: i64 = transaction.query_row(
        "SELECT season_id FROM episodes WHERE id = ?1",
        [episode_id],
        |row| row.get(0),
    )?;

    sync_season_status(&transaction, season_id)?;
    recompute_entry_status(&transaction, entry_id)?;
    transaction.commit()?;

    read_episode(conn, episode_id)
}

/// Marks every episode in a season watched or unwatched in one go.
pub fn set_season_watched(conn: &Connection, season_id: i64, watched: bool) -> Result<Season> {
    let Some(entry_id) = entry_of_season(conn, season_id)? else {
        return Err(Error::NotFound(season_id));
    };

    let transaction = conn.unchecked_transaction()?;
    transaction.execute(
        "UPDATE episodes SET watched = ?1 WHERE season_id = ?2",
        params![i64::from(watched), season_id],
    )?;
    sync_season_status(&transaction, season_id)?;
    recompute_entry_status(&transaction, entry_id)?;
    transaction.commit()?;

    read_season(conn, season_id)
}

/// Brings a season's status in line with its episodes, unless it was dropped on
/// purpose.
fn sync_season_status(conn: &Connection, season_id: i64) -> Result<()> {
    let (status, total, watched): (String, i64, i64) = conn.query_row(
        "SELECT s.status, COUNT(e.id), COALESCE(SUM(e.watched), 0)
         FROM seasons s
         LEFT JOIN episodes e ON e.season_id = s.id
         WHERE s.id = ?1
         GROUP BY s.id",
        [season_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;

    if status == "dropped" {
        return Ok(());
    }

    let next = if total > 0 && watched == total {
        "watched"
    } else {
        "not_watched"
    };

    if next != status {
        conn.execute(
            "UPDATE seasons SET status = ?1 WHERE id = ?2",
            params![next, season_id],
        )?;
    }
    Ok(())
}

/// Recomputes the entry status from its seasons:
/// any season dropped → dropped; every season watched → watched; otherwise
/// not watched. An entry with no seasons stays not watched.
pub fn recompute_entry_status(conn: &Connection, entry_id: i64) -> Result<String> {
    let mut statement = conn.prepare("SELECT status FROM seasons WHERE entry_id = ?1")?;
    let statuses: Vec<String> = statement
        .query_map([entry_id], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<String>>>()?;

    let next = if statuses.is_empty() {
        "not_watched"
    } else if statuses.iter().any(|status| status == "dropped") {
        "dropped"
    } else if statuses.iter().all(|status| status == "watched") {
        "watched"
    } else {
        "not_watched"
    };

    conn.execute(
        "UPDATE entries SET status = ?1, updated_at = ?2 WHERE id = ?3",
        params![next, timeutil::now_utc_rfc3339(), entry_id],
    )?;

    Ok(next.to_string())
}
