//! Library import.
//!
//! Import is a merge, never a replace: nothing that already exists is
//! overwritten, because a backup restored by accident must not silently revert
//! edits made since. Duplicates are recognised by provider identity first and by
//! (media type, title, year) second, and the report says exactly what happened.

use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::Connection;
use serde::Serialize;

use crate::db::models::{MediaType, ShowCategory};
use crate::error::{Error, Result};
use crate::export::{self, Manifest, ManifestEntry};
use crate::paths::AppPaths;
use crate::timeutil;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub source: String,
    pub added: usize,
    pub skipped: usize,
    pub failed: usize,
    pub covers: usize,
    /// Capped at 20 so a broken file cannot produce a novel in the UI.
    pub errors: Vec<String>,
}

const MAX_REPORTED_ERRORS: usize = 20;

pub fn import_path(conn: &Connection, paths: &AppPaths, path: &Path) -> Result<ImportReport> {
    let source = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());

    let (manifest, covers): (Manifest, BTreeMap<String, Vec<u8>>) =
        if export::looks_like_archive(path) {
            export::read_archive(path)?
        } else {
            (export::read_json(path)?, BTreeMap::new())
        };

    export::check_supported(&manifest)?;

    let mut report = ImportReport {
        source,
        added: 0,
        skipped: 0,
        failed: 0,
        covers: 0,
        errors: Vec::new(),
    };

    // Recreate any field definitions this library has not seen yet, so the
    // values below have something to attach to.
    for field in &manifest.custom_fields {
        let kind = crate::db::custom_fields::FieldKind::parse(&field.kind)?;
        if crate::db::custom_fields::find_field(conn, &field.key)?.is_none() {
            crate::db::custom_fields::create_field(
                conn,
                &crate::db::custom_fields::FieldInput {
                    label: field.label.clone(),
                    key: Some(field.key.clone()),
                    kind,
                    applies_to: field.applies_to.clone(),
                    unit: field.unit.clone(),
                    options: field.options.clone(),
                },
            )?;
        }
    }

    for (name, bytes) in covers {
        match store_cover(paths, &name, &bytes) {
            Ok(()) => report.covers += 1,
            Err(error) => push_error(&mut report, format!("cover {name}: {error}")),
        }
    }

    for entry in &manifest.entries {
        match import_entry(conn, paths, entry) {
            Ok(Some(_)) => report.added += 1,
            Ok(None) => report.skipped += 1,
            Err(error) => push_error(&mut report, format!("{}: {error}", entry.title)),
        }
    }

    Ok(report)
}

fn push_error(report: &mut ImportReport, message: String) {
    report.failed += 1;
    if report.errors.len() < MAX_REPORTED_ERRORS {
        report.errors.push(message);
    }
}

/// Writes a cover from an archive. Names are content-addressed, so an existing
/// file is already the right picture and is left alone.
fn store_cover(paths: &AppPaths, name: &str, bytes: &[u8]) -> Result<()> {
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err(Error::Validation("unsafe cover file name".into()));
    }
    paths.ensure_dirs()?;
    let target = paths.covers_dir().join(name);
    if !target.exists() {
        std::fs::write(&target, bytes)?;
    }
    Ok(())
}

/// Returns `Ok(None)` when the entry already exists.
pub(crate) fn import_entry(
    conn: &Connection,
    paths: &AppPaths,
    entry: &ManifestEntry,
) -> Result<Option<i64>> {
    let media_type: MediaType = entry.media_type.parse()?;
    let category: Option<ShowCategory> = match &entry.category {
        Some(value) => Some(value.parse()?),
        None => None,
    };
    crate::db::models::validate_status(media_type, &entry.status)?;
    crate::db::models::validate_category(media_type, category)?;
    if let Some(rating) = entry.rating {
        crate::db::models::validate_rating(rating)?;
    }

    if is_duplicate(conn, entry, media_type)? {
        return Ok(None);
    }

    let transaction = conn.unchecked_transaction()?;
    let now = timeutil::now_utc_rfc3339();

    transaction.execute(
        "INSERT INTO entries
             (media_type, category, title, sort_title, original_title, release_year, description,
              cover_path, status, rating, progress, progress_unit, total_units, runtime_minutes,
              started_on, finished_on, notes, deleted_at, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
        rusqlite::params![
            media_type.as_str(),
            category.map(ShowCategory::as_str),
            entry.title.trim(),
            entry
                .sort_title
                .clone()
                .unwrap_or_else(|| crate::db::models::sort_title_for(&entry.title)),
            entry.original_title,
            entry.release_year,
            entry.description,
            normalise_cover(entry, paths),
            entry.status,
            entry.rating,
            entry.progress,
            entry.progress_unit,
            entry.total_units,
            entry.runtime_minutes,
            entry.started_on,
            entry.finished_on,
            entry.notes,
            entry.deleted_at,
            entry.created_at.clone().unwrap_or_else(|| now.clone()),
            entry.updated_at.clone().unwrap_or_else(|| now.clone()),
        ],
    )?;
    let id = transaction.last_insert_rowid();

    for name in &entry.tags {
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        transaction.execute(
            "INSERT OR IGNORE INTO tags (name, created_at) VALUES (?1, ?2)",
            rusqlite::params![name, now],
        )?;
        let tag_id: i64 = transaction.query_row(
            "SELECT id FROM tags WHERE name = ?1 COLLATE NOCASE",
            [name],
            |row| row.get(0),
        )?;
        transaction.execute(
            "INSERT OR IGNORE INTO entry_tags (entry_id, tag_id) VALUES (?1, ?2)",
            rusqlite::params![id, tag_id],
        )?;
    }

    for (position, credit) in entry.credits.iter().enumerate() {
        transaction.execute(
            "INSERT INTO entry_credits (entry_id, role, name, position) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![id, credit.role.trim(), credit.name.trim(), position as i64],
        )?;
    }

    for link in &entry.external_ids {
        // The unique index would abort on a conflict, which is exactly what the
        // duplicate check above already prevented for this entry.
        transaction.execute(
            "INSERT OR IGNORE INTO external_ids (entry_id, source, external_id) VALUES (?1, ?2, ?3)",
            rusqlite::params![id, link.source.trim(), link.external_id.trim()],
        )?;
    }

    for season in &entry.seasons {
        transaction.execute(
            "INSERT INTO seasons (entry_id, number, title, status) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![id, season.number, season.title, season.status],
        )?;
        let season_id = transaction.last_insert_rowid();
        for episode in &season.episodes {
            transaction.execute(
                "INSERT INTO episodes (season_id, number, title, air_date, watched)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![
                    season_id,
                    episode.number,
                    episode.title,
                    episode.air_date,
                    i64::from(episode.watched)
                ],
            )?;
        }
    }

    transaction.commit()?;

    if !entry.custom_values.is_empty() {
        crate::db::custom_fields::set_values(conn, id, &entry.custom_values)?;
    }

    // A show's status is derived, so re-derive it rather than trusting the file.
    // The rollup touches `updated_at`; put it back, because importing is not an
    // edit and the file's history is the truth.
    if media_type == MediaType::Show {
        crate::db::shows::recompute_entry_status(conn, id)?;
        if let Some(updated_at) = &entry.updated_at {
            conn.execute(
                "UPDATE entries SET updated_at = ?1 WHERE id = ?2",
                rusqlite::params![updated_at, id],
            )?;
        }
    }

    Ok(Some(id))
}

/// Keeps a cover reference only when the file actually exists here.
fn normalise_cover(entry: &ManifestEntry, paths: &AppPaths) -> Option<String> {
    let name = entry.cover_path.as_ref()?;
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return None;
    }
    if paths.covers_dir().join(name).is_file() {
        Some(name.clone())
    } else {
        None
    }
}

pub(crate) fn is_duplicate(
    conn: &Connection,
    entry: &ManifestEntry,
    media_type: MediaType,
) -> Result<bool> {
    for link in &entry.external_ids {
        let owner: Option<i64> = conn
            .query_row(
                "SELECT entry_id FROM external_ids WHERE source = ?1 AND external_id = ?2",
                rusqlite::params![link.source.trim(), link.external_id.trim()],
                |row| row.get(0),
            )
            .optional_row()?;
        if owner.is_some() {
            return Ok(true);
        }
    }

    let existing: Option<i64> = conn
        .query_row(
            "SELECT id FROM entries
             WHERE media_type = ?1 AND release_year IS ?2
               AND lower(trim(title)) = lower(trim(?3))
             LIMIT 1",
            rusqlite::params![media_type.as_str(), entry.release_year, entry.title.trim()],
            |row| row.get(0),
        )
        .optional_row()?;

    Ok(existing.is_some())
}

/// `rusqlite::OptionalExtension` behind a name that reads better at the call site.
trait OptionalRow<T> {
    fn optional_row(self) -> rusqlite::Result<Option<T>>;
}

impl<T> OptionalRow<T> for rusqlite::Result<T> {
    fn optional_row(self) -> rusqlite::Result<Option<T>> {
        match self {
            Ok(value) => Ok(Some(value)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(error) => Err(error),
        }
    }
}
