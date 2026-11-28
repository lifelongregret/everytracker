//! Entry repository: the only place that reads or writes entries.
//!
//! Reads always go through `v_entries`, so derived values (grade, counts,
//! progress ratio) are never computed twice. Writes apply a patch to the
//! current row and persist every column, which keeps the SQL static and the
//! behaviour predictable.

use rusqlite::{Connection, Row, named_params, params};
use serde::Serialize;

use super::models::{
    Entry, EntryFilter, EntryPatch, MAX_TEXT_LEN, MediaType, NewEntry, ShowCategory,
    sort_title_for, validate_category, validate_local_date, validate_progress_unit,
    validate_rating, validate_status, validate_title, validate_year,
};
use crate::error::{Error, Result};
use crate::timeutil;

/// Lightweight aggregate used by the summary strip and diagnostics.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryCounts {
    pub total: i64,
    pub by_media_type: std::collections::BTreeMap<String, i64>,
    pub by_grade: std::collections::BTreeMap<String, i64>,
}

fn invalid_column(column: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        0,
        rusqlite::types::Type::Text,
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("unexpected value in column '{column}'"),
        )),
    )
}

fn parse_column<T: std::str::FromStr>(row: &Row<'_>, column: usize) -> rusqlite::Result<T> {
    let raw: String = row.get(column)?;
    raw.parse()
        .map_err(|_| invalid_column(COLUMN_NAMES[column]))
}

fn parse_optional_column<T: std::str::FromStr>(
    row: &Row<'_>,
    column: usize,
) -> rusqlite::Result<Option<T>> {
    let raw: Option<String> = row.get(column)?;
    match raw {
        None => Ok(None),
        Some(value) => value
            .parse()
            .map(Some)
            .map_err(|_| invalid_column(COLUMN_NAMES[column])),
    }
}

/// Names of `ENTRY_COLUMNS`, in the same order, so an error can still name the
/// column that would not parse.
const COLUMN_NAMES: [&str; 26] = [
    "id",
    "media_type",
    "category",
    "title",
    "sort_title",
    "original_title",
    "release_year",
    "description",
    "cover_path",
    "status",
    "rating",
    "progress",
    "progress_unit",
    "total_units",
    "runtime_minutes",
    "started_on",
    "finished_on",
    "notes",
    "created_at",
    "updated_at",
    "deleted_at",
    "grade",
    "season_count",
    "episode_count",
    "episodes_watched",
    "progress_ratio",
];

/// The columns `row_to_entry` reads, in the order it reads them.
///
/// Selecting these explicitly and reading them by position matters: looking a
/// column up by name costs a string comparison per column, per row, and that
/// added up to most of the time a 2,000-entry list took to load.
pub const ENTRY_COLUMNS: &str = "id, media_type, category, title, sort_title, \
     original_title, release_year, description, cover_path, status, rating, progress, \
     progress_unit, total_units, runtime_minutes, started_on, finished_on, notes, \
     created_at, updated_at, deleted_at, grade, season_count, episode_count, \
     episodes_watched, progress_ratio";

pub fn row_to_entry(row: &Row<'_>) -> rusqlite::Result<Entry> {
    Ok(Entry {
        id: row.get(0)?,
        media_type: parse_column(row, 1)?,
        category: parse_optional_column(row, 2)?,
        title: row.get(3)?,
        sort_title: row.get(4)?,
        original_title: row.get(5)?,
        release_year: row.get(6)?,
        description: row.get(7)?,
        cover_path: row.get(8)?,
        status: row.get(9)?,
        rating: row.get(10)?,
        progress: row.get(11)?,
        progress_unit: row.get(12)?,
        total_units: row.get(13)?,
        runtime_minutes: row.get(14)?,
        started_on: row.get(15)?,
        finished_on: row.get(16)?,
        notes: row.get(17)?,
        created_at: row.get(18)?,
        updated_at: row.get(19)?,
        deleted_at: row.get(20)?,
        grade: row.get(21)?,
        season_count: row.get(22)?,
        episode_count: row.get(23)?,
        episodes_watched: row.get(24)?,
        progress_ratio: row.get(25)?,
    })
}

pub fn get(conn: &Connection, id: i64) -> Result<Entry> {
    let mut statement = conn.prepare_cached(&format!(
        "SELECT {ENTRY_COLUMNS} FROM v_entries WHERE id = ?1"
    ))?;
    match statement.query_row([id], row_to_entry) {
        Ok(entry) => Ok(entry),
        Err(rusqlite::Error::QueryReturnedNoRows) => Err(Error::NotFound(id)),
        Err(other) => Err(Error::Database(other)),
    }
}

pub fn create(conn: &Connection, input: &NewEntry) -> Result<Entry> {
    let title = input.title.trim().to_string();
    validate_title(&title)?;

    let status = match &input.status {
        Some(status) => status.clone(),
        None => input.media_type.default_status().to_string(),
    };
    validate_status(input.media_type, &status)?;
    validate_category(input.media_type, input.category)?;

    if let Some(rating) = input.rating {
        validate_rating(rating)?;
    }
    if let Some(year) = input.release_year {
        validate_year(year)?;
    }
    if let Some(notes) = &input.notes {
        validate_text(notes, "notes")?;
    }

    let now = timeutil::now_utc_rfc3339();
    let sort_title = sort_title_for(&title);

    conn.execute(
        "INSERT INTO entries
             (media_type, category, title, sort_title, release_year, status, rating, notes,
              created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
        params![
            input.media_type.as_str(),
            input.category.map(ShowCategory::as_str),
            title,
            sort_title,
            input.release_year,
            status,
            input.rating,
            input.notes,
            now,
        ],
    )?;

    get(conn, conn.last_insert_rowid())
}

/// Applies a partial update. Absent fields keep their current value; explicit
/// nulls clear nullable columns.
pub fn update(conn: &Connection, id: i64, patch: &EntryPatch) -> Result<Entry> {
    let current = get(conn, id)?;

    let title = match &patch.title {
        Some(next) => next.trim().to_string(),
        None => current.title.clone(),
    };
    validate_title(&title)?;

    let sort_title = match (&patch.title, &patch.sort_title) {
        (_, Some(next)) => next.trim().to_string(),
        (Some(_), None) => sort_title_for(&title),
        (None, None) => current.sort_title.clone(),
    };

    let status = patch
        .status
        .clone()
        .unwrap_or_else(|| current.status.clone());
    if patch.status.is_some() && current.media_type == MediaType::Show {
        return Err(Error::Validation(
            "a show's status follows its seasons; change the seasons instead".into(),
        ));
    }
    validate_status(current.media_type, &status)?;

    let category = resolved(&patch.category, current.category);
    validate_category(current.media_type, category)?;

    let original_title = resolved(&patch.original_title, current.original_title.clone());
    let release_year = resolved(&patch.release_year, current.release_year);
    let description = resolved(&patch.description, current.description.clone());
    let cover_path = resolved(&patch.cover_path, current.cover_path.clone());
    let rating = resolved(&patch.rating, current.rating);
    let progress = resolved(&patch.progress, current.progress);
    let progress_unit = resolved(&patch.progress_unit, current.progress_unit.clone());
    let total_units = resolved(&patch.total_units, current.total_units);
    let runtime_minutes = resolved(&patch.runtime_minutes, current.runtime_minutes);
    let started_on = resolved(&patch.started_on, current.started_on.clone());
    let finished_on = resolved(&patch.finished_on, current.finished_on.clone());
    let notes = resolved(&patch.notes, current.notes.clone());

    if let Some(year) = release_year {
        validate_year(year)?;
    }
    if let Some(rating) = rating {
        validate_rating(rating)?;
    }
    if let Some(unit) = &progress_unit {
        validate_progress_unit(unit)?;
    }
    if let Some(value) = progress {
        validate_non_negative(value, "progress")?;
    }
    if let Some(value) = total_units {
        validate_non_negative(value, "total units")?;
    }
    if let Some(value) = runtime_minutes
        && value < 0
    {
        return Err(Error::Validation("runtime cannot be negative".into()));
    }
    if let Some(value) = &started_on {
        validate_local_date(value)?;
    }
    if let Some(value) = &finished_on {
        validate_local_date(value)?;
    }
    if let Some(text) = &description {
        validate_text(text, "description")?;
    }
    if let Some(text) = &notes {
        validate_text(text, "notes")?;
    }

    conn.execute(
        "UPDATE entries SET
             category = :category,
             title = :title,
             sort_title = :sort_title,
             original_title = :original_title,
             release_year = :release_year,
             description = :description,
             cover_path = :cover_path,
             status = :status,
             rating = :rating,
             progress = :progress,
             progress_unit = :progress_unit,
             total_units = :total_units,
             runtime_minutes = :runtime_minutes,
             started_on = :started_on,
             finished_on = :finished_on,
             notes = :notes,
             updated_at = :updated_at
         WHERE id = :id",
        named_params! {
            ":category": category.map(ShowCategory::as_str),
            ":title": title,
            ":sort_title": sort_title,
            ":original_title": original_title,
            ":release_year": release_year,
            ":description": description,
            ":cover_path": cover_path,
            ":status": status,
            ":rating": rating,
            ":progress": progress,
            ":progress_unit": progress_unit,
            ":total_units": total_units,
            ":runtime_minutes": runtime_minutes,
            ":started_on": started_on,
            ":finished_on": finished_on,
            ":notes": notes,
            ":updated_at": timeutil::now_utc_rfc3339(),
            ":id": id,
        },
    )?;

    get(conn, id)
}

pub fn list(conn: &Connection, filter: &EntryFilter) -> Result<Vec<Entry>> {
    let mut sql = format!("SELECT {ENTRY_COLUMNS} FROM v_entries v WHERE 1 = 1");
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

    if !filter.include_deleted.unwrap_or(false) {
        sql.push_str(" AND v.deleted_at IS NULL");
    }
    if let Some(media_type) = filter.media_type {
        sql.push_str(" AND v.media_type = ?");
        args.push(Box::new(media_type.as_str().to_string()));
    }
    if let Some(category) = filter.category {
        sql.push_str(" AND v.category = ?");
        args.push(Box::new(category.as_str().to_string()));
    }
    if let Some(status) = &filter.status {
        sql.push_str(" AND v.status = ?");
        args.push(Box::new(status.clone()));
    }
    if let Some(grade) = &filter.grade {
        if grade.eq_ignore_ascii_case("none") {
            sql.push_str(" AND v.grade IS NULL");
        } else {
            sql.push_str(" AND v.grade = ?");
            args.push(Box::new(grade.to_uppercase()));
        }
    }
    if let Some(tag) = &filter.tag {
        sql.push_str(
            " AND EXISTS (
                  SELECT 1 FROM entry_tags et
                  JOIN tags t ON t.id = et.tag_id
                  WHERE et.entry_id = v.id AND t.name = ? COLLATE NOCASE
              )",
        );
        args.push(Box::new(tag.clone()));
    }
    if let Some(search) = &filter.search {
        let needle = format!("%{}%", search.trim());
        if needle.len() > 2 {
            sql.push_str(" AND (v.title LIKE ? OR v.notes LIKE ?)");
            args.push(Box::new(needle.clone()));
            args.push(Box::new(needle));
        }
    }

    let sort = filter.sort.unwrap_or_default();
    sql.push_str(" ORDER BY ");
    sql.push_str(&order_clause(sort, filter.descending.unwrap_or(false)));

    // Cached: the library re-runs the same query after every edit.
    let mut statement = conn.prepare_cached(&sql)?;
    let params: Vec<&dyn rusqlite::ToSql> = args.iter().map(|arg| arg.as_ref()).collect();
    let rows = statement.query_map(params.as_slice(), row_to_entry)?;

    let mut entries = Vec::new();
    for row in rows {
        entries.push(row?);
    }
    Ok(entries)
}

fn order_clause(sort: super::models::EntrySort, descending: bool) -> String {
    use super::models::EntrySort;

    let direction = if descending { "DESC" } else { "ASC" };
    match sort {
        EntrySort::Title => format!("v.sort_title {direction}, v.release_year {direction}, v.id"),
        // Unrated entries always sort last, in both directions.
        EntrySort::Rating => {
            format!("v.rating IS NULL ASC, v.rating {direction}, v.sort_title ASC, v.id")
        }
        EntrySort::Created => format!("v.created_at {direction}, v.id {direction}"),
        // Entries without a completion date always sort last.
        EntrySort::Finished => {
            format!("v.finished_on IS NULL ASC, v.finished_on {direction}, v.sort_title ASC, v.id")
        }
    }
}

pub fn counts(conn: &Connection) -> Result<EntryCounts> {
    let total: i64 = conn.query_row(
        "SELECT COUNT(*) FROM entries WHERE deleted_at IS NULL",
        [],
        |row| row.get(0),
    )?;

    let mut by_media_type = std::collections::BTreeMap::new();
    let mut statement = conn.prepare_cached(
        "SELECT media_type, COUNT(*) FROM entries WHERE deleted_at IS NULL GROUP BY 1",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
    })?;
    for row in rows {
        let (media_type, count) = row?;
        by_media_type.insert(media_type, count);
    }

    let mut by_grade = std::collections::BTreeMap::new();
    let mut statement = conn.prepare_cached(
        "SELECT COALESCE(grade, 'none'), COUNT(*) FROM v_entries
         WHERE deleted_at IS NULL GROUP BY 1",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
    })?;
    for row in rows {
        let (grade, count) = row?;
        by_grade.insert(grade, count);
    }

    Ok(EntryCounts {
        total,
        by_media_type,
        by_grade,
    })
}

pub fn soft_delete(conn: &Connection, id: i64) -> Result<()> {
    let now = timeutil::now_utc_rfc3339();
    let changed = conn.execute(
        "UPDATE entries SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
        params![now, id],
    )?;

    if changed == 0 {
        // Either it does not exist, or it was already deleted; both are reported
        // as "not found" so the UI does not need to distinguish.
        return Err(Error::NotFound(id));
    }
    Ok(())
}

pub fn restore(conn: &Connection, id: i64) -> Result<()> {
    let changed = conn.execute(
        "UPDATE entries SET deleted_at = NULL, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NOT NULL",
        params![timeutil::now_utc_rfc3339(), id],
    )?;

    if changed == 0 {
        return Err(Error::NotFound(id));
    }
    Ok(())
}

/// Removes every entry already in the trash. Returns how many went.
pub fn empty_trash(conn: &Connection) -> Result<usize> {
    let removed = conn.execute("DELETE FROM entries WHERE deleted_at IS NOT NULL", [])?;
    Ok(removed)
}

/// Permanent removal, used by "empty trash".
pub fn hard_delete(conn: &Connection, id: i64) -> Result<()> {
    let changed = conn.execute("DELETE FROM entries WHERE id = ?1", params![id])?;
    if changed == 0 {
        return Err(Error::NotFound(id));
    }
    Ok(())
}

fn resolved<T: Clone>(patch: &Option<Option<T>>, current: Option<T>) -> Option<T> {
    match patch {
        Some(next) => next.clone(),
        None => current,
    }
}

fn validate_non_negative(value: f64, label: &str) -> Result<()> {
    if !value.is_finite() || value < 0.0 {
        return Err(Error::Validation(format!("{label} cannot be negative")));
    }
    Ok(())
}

fn validate_text(value: &str, label: &str) -> Result<()> {
    if value.chars().count() > MAX_TEXT_LEN {
        return Err(Error::Validation(format!(
            "{label} must be at most {MAX_TEXT_LEN} characters"
        )));
    }
    Ok(())
}
