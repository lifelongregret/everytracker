//! Library export.
//!
//! One shape serves both jobs: the JSON file a person can read, and the
//! `manifest.json` inside a `.backlog` archive. Imports read the same structure,
//! so there is exactly one format to keep working.
//!
//! Rules that must not be broken:
//!   * `format` and `schema_version` are always present,
//!   * fields may be added, never removed or repurposed,
//!   * everything needed to rebuild the library is inside, nested under its
//!     entry, so no internal id has to survive a round trip.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::paths::AppPaths;
use crate::timeutil;

pub const FORMAT: &str = "everytracker";
pub const SCHEMA_VERSION: i64 = 2;
pub const MANIFEST_NAME: &str = "manifest.json";
pub const COVERS_PREFIX: &str = "covers";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub format: String,
    pub schema_version: i64,
    pub app_version: String,
    pub exported_at: String,
    #[serde(default)]
    pub entries: Vec<ManifestEntry>,
    /// Definitions travel with the data so values still mean something on the
    /// other side, even in a library that has never seen this field.
    #[serde(default)]
    pub custom_fields: Vec<ManifestField>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestField {
    pub key: String,
    pub label: String,
    pub kind: String,
    #[serde(default)]
    pub applies_to: Option<String>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestEntry {
    pub media_type: String,
    #[serde(default)]
    pub category: Option<String>,
    pub title: String,
    #[serde(default)]
    pub sort_title: Option<String>,
    #[serde(default)]
    pub original_title: Option<String>,
    #[serde(default)]
    pub release_year: Option<i64>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub cover_path: Option<String>,
    pub status: String,
    #[serde(default)]
    pub rating: Option<i64>,
    #[serde(default)]
    pub progress: Option<f64>,
    #[serde(default)]
    pub progress_unit: Option<String>,
    #[serde(default)]
    pub total_units: Option<f64>,
    #[serde(default)]
    pub runtime_minutes: Option<i64>,
    #[serde(default)]
    pub started_on: Option<String>,
    #[serde(default)]
    pub finished_on: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub deleted_at: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub credits: Vec<ManifestCredit>,
    #[serde(default)]
    pub external_ids: Vec<ManifestExternalId>,
    #[serde(default)]
    pub seasons: Vec<ManifestSeason>,
    #[serde(default)]
    pub custom_values: Vec<crate::db::custom_fields::FieldValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestCredit {
    pub role: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestExternalId {
    pub source: String,
    pub external_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestSeason {
    pub number: i64,
    #[serde(default)]
    pub title: Option<String>,
    pub status: String,
    #[serde(default)]
    pub episodes: Vec<ManifestEpisode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestEpisode {
    pub number: i64,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub air_date: Option<String>,
    #[serde(default)]
    pub watched: bool,
}

/// Reads the whole library into the export structure.
pub fn collect(conn: &Connection, app_version: &str) -> Result<Manifest> {
    let mut statement = conn.prepare(
        "SELECT id, media_type, category, title, sort_title, original_title, release_year,
                description, cover_path, status, rating, progress, progress_unit, total_units,
                runtime_minutes, started_on, finished_on, notes, created_at, updated_at, deleted_at
         FROM entries
         ORDER BY id",
    )?;

    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            ManifestEntry {
                media_type: row.get(1)?,
                category: row.get(2)?,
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
                tags: Vec::new(),
                credits: Vec::new(),
                external_ids: Vec::new(),
                seasons: Vec::new(),
                custom_values: Vec::new(),
            },
        ))
    })?;

    let mut entries = Vec::new();
    for row in rows {
        let (id, mut entry) = row?;
        entry.tags = tags_for(conn, id)?;
        entry.credits = credits_for(conn, id)?;
        entry.external_ids = external_ids_for(conn, id)?;
        entry.seasons = seasons_for(conn, id)?;
        entry.custom_values = crate::db::custom_fields::values_for_entry(conn, id)?;
        entries.push(entry);
    }

    let custom_fields = crate::db::custom_fields::list_fields(conn)?
        .into_iter()
        .map(|field| ManifestField {
            key: field.key,
            label: field.label,
            kind: field.kind.as_str().to_string(),
            applies_to: Some(field.applies_to),
            unit: field.unit,
            options: field.options,
        })
        .collect();

    Ok(Manifest {
        format: FORMAT.to_string(),
        schema_version: SCHEMA_VERSION,
        app_version: app_version.to_string(),
        exported_at: timeutil::now_utc_rfc3339(),
        entries,
        custom_fields,
    })
}

fn tags_for(conn: &Connection, entry_id: i64) -> Result<Vec<String>> {
    let mut statement = conn.prepare(
        "SELECT t.name FROM tags t JOIN entry_tags et ON et.tag_id = t.id
         WHERE et.entry_id = ?1 ORDER BY t.name COLLATE NOCASE",
    )?;
    let rows = statement.query_map([entry_id], |row| row.get::<_, String>(0))?;
    let mut names = Vec::new();
    for row in rows {
        names.push(row?);
    }
    Ok(names)
}

fn credits_for(conn: &Connection, entry_id: i64) -> Result<Vec<ManifestCredit>> {
    let mut statement = conn.prepare(
        "SELECT role, name FROM entry_credits WHERE entry_id = ?1 ORDER BY position, id",
    )?;
    let rows = statement.query_map([entry_id], |row| {
        Ok(ManifestCredit {
            role: row.get(0)?,
            name: row.get(1)?,
        })
    })?;
    let mut credits = Vec::new();
    for row in rows {
        credits.push(row?);
    }
    Ok(credits)
}

fn external_ids_for(conn: &Connection, entry_id: i64) -> Result<Vec<ManifestExternalId>> {
    let mut statement = conn.prepare(
        "SELECT source, external_id FROM external_ids WHERE entry_id = ?1 ORDER BY source",
    )?;
    let rows = statement.query_map([entry_id], |row| {
        Ok(ManifestExternalId {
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

fn seasons_for(conn: &Connection, entry_id: i64) -> Result<Vec<ManifestSeason>> {
    let mut statement = conn.prepare(
        "SELECT id, number, title, status FROM seasons WHERE entry_id = ?1 ORDER BY number",
    )?;
    let rows = statement.query_map([entry_id], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            ManifestSeason {
                number: row.get(1)?,
                title: row.get(2)?,
                status: row.get(3)?,
                episodes: Vec::new(),
            },
        ))
    })?;

    let mut seasons = Vec::new();
    for row in rows {
        let (season_id, mut season) = row?;
        let mut episodes = conn.prepare(
            "SELECT number, title, air_date, watched FROM episodes WHERE season_id = ?1 ORDER BY number",
        )?;
        let rows = episodes.query_map([season_id], |row| {
            let watched: i64 = row.get(3)?;
            Ok(ManifestEpisode {
                number: row.get(0)?,
                title: row.get(1)?,
                air_date: row.get(2)?,
                watched: watched != 0,
            })
        })?;
        for row in rows {
            season.episodes.push(row?);
        }
        seasons.push(season);
    }
    Ok(seasons)
}

/// Cover file names referenced by a manifest, in stable order.
pub fn referenced_covers(manifest: &Manifest) -> Vec<String> {
    let mut names: BTreeMap<String, ()> = BTreeMap::new();
    for entry in &manifest.entries {
        if let Some(name) = &entry.cover_path {
            names.insert(name.clone(), ());
        }
    }
    names.into_keys().collect()
}

pub fn to_json(manifest: &Manifest) -> Result<String> {
    serde_json::to_string_pretty(manifest)
        .map_err(|error| Error::Internal(format!("could not serialise the library: {error}")))
}

pub fn write_json(path: &Path, manifest: &Manifest) -> Result<()> {
    std::fs::write(path, to_json(manifest)?)?;
    Ok(())
}

/// Writes a `.backlog` archive: the manifest plus every cover it references.
pub fn write_archive(path: &Path, manifest: &Manifest, paths: &AppPaths) -> Result<usize> {
    let file = std::fs::File::create(path)?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o644);

    zip.start_file(MANIFEST_NAME, options).map_err(zip_error)?;
    zip.write_all(to_json(manifest)?.as_bytes())?;

    let mut included = 0;
    for name in referenced_covers(manifest) {
        let source = paths.covers_dir().join(&name);
        let Ok(bytes) = std::fs::read(&source) else {
            // A missing cover file must not destroy the export.
            continue;
        };
        zip.start_file(format!("{COVERS_PREFIX}/{name}"), options)
            .map_err(zip_error)?;
        zip.write_all(&bytes)?;
        included += 1;
    }

    zip.finish().map_err(zip_error)?;
    Ok(included)
}

fn zip_error(error: zip::result::ZipError) -> Error {
    Error::Internal(format!("could not write the archive: {error}"))
}

/// Reads a `.backlog` archive's manifest and its cover bytes.
pub fn read_archive(path: &Path) -> Result<(Manifest, BTreeMap<String, Vec<u8>>)> {
    let file = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(zip_error)?;

    let manifest = {
        let mut entry = archive
            .by_name(MANIFEST_NAME)
            .map_err(|_| Error::Validation("this archive has no manifest.json".into()))?;
        let mut text = String::new();
        std::io::Read::read_to_string(&mut entry, &mut text)?;
        serde_json::from_str::<Manifest>(&text)
            .map_err(|error| Error::Validation(format!("the manifest is not readable: {error}")))?
    };

    let mut covers = BTreeMap::new();
    let names: Vec<String> = archive
        .file_names()
        .filter_map(|name| name.ok().map(|name| name.to_string()))
        .collect();
    for name in names {
        if let Some(file_name) = name.strip_prefix(&format!("{COVERS_PREFIX}/")) {
            let mut entry = archive.by_name(&name).map_err(zip_error)?;
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(&mut entry, &mut bytes)?;
            covers.insert(file_name.to_string(), bytes);
        }
    }

    Ok((manifest, covers))
}

pub fn read_json(path: &Path) -> Result<Manifest> {
    let text = std::fs::read_to_string(path)?;
    serde_json::from_str(&text).map_err(|error| {
        Error::Validation(format!("this file is not an EveryTracker export: {error}"))
    })
}

/// True when the file starts with the zip signature.
pub fn looks_like_archive(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut magic = [0u8; 4];
    if file.read_exact(&mut magic).is_err() {
        return false;
    }
    magic == [0x50, 0x4b, 0x03, 0x04]
}

/// The error the UI shows when a file is from a newer build.
pub fn check_supported(manifest: &Manifest) -> Result<()> {
    if manifest.format != FORMAT {
        return Err(Error::Validation(
            "this file was not exported by EveryTracker".into(),
        ));
    }
    if manifest.schema_version > SCHEMA_VERSION {
        return Err(Error::SchemaTooNew {
            found: manifest.schema_version,
            supported: SCHEMA_VERSION,
        });
    }
    Ok(())
}
