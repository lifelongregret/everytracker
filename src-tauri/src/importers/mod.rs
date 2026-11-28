//! Importers for other services' export files.
//!
//! Every importer produces the same `ImportRecord`, which is then handed to the
//! one merge path the library already uses. That is what keeps deduplication,
//! validation and the report identical whether the data came from EveryTracker,
//! Goodreads, Letterboxd, MyAnimeList or AniList.
//!
//! Rating scales differ per service and are mapped to 1–10 explicitly; guessing
//! produces libraries that look right and rank wrong.

pub mod anilist;
pub mod goodreads;
pub mod letterboxd;
pub mod mal;

use serde::Serialize;

use crate::db::models::{MediaType, ShowCategory};
use crate::error::{Error, Result};
use crate::export::ManifestEntry;

/// One row from a foreign export, before validation.
#[derive(Debug, Clone)]
pub struct ImportRecord {
    pub media_type: MediaType,
    pub category: Option<ShowCategory>,
    pub title: String,
    pub release_year: Option<i64>,
    pub status: Option<String>,
    pub rating: Option<i64>,
    pub progress: Option<f64>,
    pub progress_unit: Option<String>,
    pub total_units: Option<f64>,
    pub started_on: Option<String>,
    pub finished_on: Option<String>,
    pub notes: Option<String>,
    pub tags: Vec<String>,
    pub credits: Vec<(String, String)>,
    pub external_ids: Vec<(String, String)>,
    /// Watched episode numbers, for services that only export a count or flag.
    pub watched_episodes: Vec<i64>,
    pub episode_count: Option<i64>,
}

impl ImportRecord {
    pub fn new(media_type: MediaType, title: &str) -> Self {
        Self {
            media_type,
            category: None,
            title: title.trim().to_string(),
            release_year: None,
            status: None,
            rating: None,
            progress: None,
            progress_unit: None,
            total_units: None,
            started_on: None,
            finished_on: None,
            notes: None,
            tags: Vec::new(),
            credits: Vec::new(),
            external_ids: Vec::new(),
            watched_episodes: Vec::new(),
            episode_count: None,
        }
    }

    /// Turns a foreign row into the shape the merge path understands.
    pub fn into_manifest(self) -> ManifestEntry {
        let seasons = build_seasons(&self);

        ManifestEntry {
            media_type: self.media_type.as_str().to_string(),
            category: self.category.map(|category| category.as_str().to_string()),
            title: self.title,
            sort_title: None,
            original_title: None,
            release_year: self.release_year,
            description: None,
            cover_path: None,
            status: self.status.unwrap_or_else(|| "not_watched".to_string()),
            rating: self.rating,
            progress: self.progress,
            progress_unit: self.progress_unit,
            total_units: self.total_units,
            runtime_minutes: None,
            started_on: self.started_on,
            finished_on: self.finished_on,
            notes: self.notes,
            created_at: None,
            updated_at: None,
            deleted_at: None,
            tags: self.tags,
            credits: self
                .credits
                .into_iter()
                .map(|(role, name)| crate::export::ManifestCredit { role, name })
                .collect(),
            external_ids: self
                .external_ids
                .into_iter()
                .map(|(source, external_id)| crate::export::ManifestExternalId {
                    source,
                    external_id,
                })
                .collect(),
            seasons,
            custom_values: Vec::new(),
        }
    }
}

/// Services that only know "episode 7 of 12" become one season of placeholders
/// with the right ones ticked, so the checklist is accurate on arrival.
fn build_seasons(record: &ImportRecord) -> Vec<crate::export::ManifestSeason> {
    let Some(total) = record.episode_count.filter(|count| *count > 0) else {
        return Vec::new();
    };

    let episodes = (1..=total)
        .map(|number| crate::export::ManifestEpisode {
            number,
            title: None,
            air_date: None,
            watched: record.watched_episodes.contains(&number),
        })
        .collect();

    let all_watched = record.watched_episodes.len() as i64 >= total;
    // A dropped show must arrive dropped; the season is what carries it, because
    // the entry status is derived from its seasons.
    let dropped = record.status.as_deref() == Some("dropped");
    vec![crate::export::ManifestSeason {
        number: 1,
        title: None,
        status: if dropped {
            "dropped".to_string()
        } else if all_watched {
            "watched".to_string()
        } else {
            "not_watched".to_string()
        },
        episodes,
    }]
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImporterInfo {
    pub id: String,
    pub label: String,
    pub media_type: String,
    pub extensions: Vec<String>,
    pub note: String,
}

pub trait FileImporter: Send + Sync {
    fn id(&self) -> &'static str;
    fn label(&self) -> &'static str;
    fn media_type(&self) -> MediaType;
    fn extensions(&self) -> &'static [&'static str];
    /// One line explaining where the file comes from.
    fn note(&self) -> &'static str;
    fn parse(&self, bytes: &[u8]) -> Result<Vec<ImportRecord>>;
}

static GOODREADS: goodreads::Goodreads = goodreads::Goodreads;
static LETTERBOXD: letterboxd::Letterboxd = letterboxd::Letterboxd;
static MAL: mal::MyAnimeList = mal::MyAnimeList;
static ANILIST: anilist::AniListExport = anilist::AniListExport;

static ALL: [&dyn FileImporter; 4] = [&GOODREADS, &LETTERBOXD, &MAL, &ANILIST];

pub fn all() -> &'static [&'static dyn FileImporter] {
    &ALL
}

pub fn find(id: &str) -> Result<&'static dyn FileImporter> {
    all()
        .iter()
        .copied()
        .find(|importer| importer.id() == id)
        .ok_or_else(|| Error::Validation(format!("'{id}' is not a known importer")))
}

pub fn describe() -> Vec<ImporterInfo> {
    all()
        .iter()
        .map(|importer| ImporterInfo {
            id: importer.id().to_string(),
            label: importer.label().to_string(),
            media_type: importer.media_type().as_str().to_string(),
            extensions: importer
                .extensions()
                .iter()
                .map(|ext| ext.to_string())
                .collect(),
            note: importer.note().to_string(),
        })
        .collect()
}

// ------------------------------------------------------------- running them

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileImportPreview {
    pub path: String,
    pub source: String,
    pub importer: String,
    pub total: usize,
    pub duplicates: usize,
    pub ready: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileImportReport {
    pub source: String,
    pub added: usize,
    pub skipped: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

const MAX_ERRORS: usize = 20;

fn read_records(importer: &dyn FileImporter, path: &std::path::Path) -> Result<Vec<ImportRecord>> {
    let bytes = std::fs::read(path)?;
    let records = importer.parse(&bytes)?;
    if records.is_empty() {
        return Err(Error::Validation(
            "that file parsed, but contained no entries".into(),
        ));
    }
    Ok(records)
}

/// Counts what an import would do, without writing anything.
pub fn preview(
    conn: &rusqlite::Connection,
    importer: &dyn FileImporter,
    path: &std::path::Path,
) -> Result<FileImportPreview> {
    let records = read_records(importer, path)?;

    let mut duplicates = 0;
    let mut warnings = Vec::new();

    for record in &records {
        let entry = record.clone().into_manifest();
        if crate::import::is_duplicate(conn, &entry, record.media_type)? {
            duplicates += 1;
        }
        if record.title.trim().is_empty() {
            warnings.push("a row had no title and will be skipped".to_string());
        }
    }

    warnings.truncate(MAX_ERRORS);

    Ok(FileImportPreview {
        path: path.display().to_string(),
        source: path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default(),
        importer: importer.id().to_string(),
        total: records.len(),
        duplicates,
        ready: records.len().saturating_sub(duplicates),
        warnings,
    })
}

/// Merges the file into the library. Existing entries are never overwritten.
pub fn commit(
    conn: &rusqlite::Connection,
    paths: &crate::paths::AppPaths,
    importer: &dyn FileImporter,
    path: &std::path::Path,
) -> Result<FileImportReport> {
    let records = read_records(importer, path)?;

    let mut report = FileImportReport {
        source: path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default(),
        added: 0,
        skipped: 0,
        failed: 0,
        errors: Vec::new(),
    };

    for record in records {
        let title = record.title.clone();
        let entry = record.into_manifest();
        match crate::import::import_entry(conn, paths, &entry) {
            Ok(Some(_)) => report.added += 1,
            Ok(None) => report.skipped += 1,
            Err(error) => {
                report.failed += 1;
                if report.errors.len() < MAX_ERRORS {
                    report.errors.push(format!("{title}: {error}"));
                }
            }
        }
    }

    Ok(report)
}

// ------------------------------------------------------------------ helpers

/// `0000-00-00` is MyAnimeList's way of saying "no date"; Goodreads writes
/// `2021/03/12`. Both become `YYYY-MM-DD` or nothing.
pub fn clean_date(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.starts_with("0000")
        || trimmed.eq_ignore_ascii_case("none")
        || trimmed.eq_ignore_ascii_case("null")
    {
        return None;
    }

    let normalised = trimmed.replace('/', "-");
    crate::db::models::validate_local_date(&normalised)
        .ok()
        .map(|_| normalised)
}

/// `5` on a ten-point scale from a five-point one, rounding half stars up.
pub fn scale_five_to_ten(value: f64) -> Option<i64> {
    if value <= 0.0 {
        return None;
    }
    let scaled = (value * 2.0).round() as i64;
    Some(scaled.clamp(1, 10))
}

pub fn parse_year(value: &str) -> Option<i64> {
    let trimmed = value.trim();
    if trimmed.len() < 4 {
        return None;
    }
    trimmed
        .get(0..4)
        .and_then(|year| year.parse::<i64>().ok())
        .filter(|year| (1000..=2999).contains(year))
}

/// Splits a comma-separated tag cell, dropping blanks and case duplicates.
pub fn split_tags(value: &str) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    value
        .split(',')
        .map(|tag| tag.trim().to_string())
        .filter(|tag| !tag.is_empty())
        .filter(|tag| seen.insert(tag.to_lowercase()))
        .collect()
}
