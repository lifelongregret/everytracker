//! Cover images: one normaliser for every source.
//!
//! Providers hand back wildly different sizes and formats, and users pick
//! whatever file they have. Everything is decoded, bounded, re-encoded and
//! stored once, named by the SHA-1 of its own bytes so the same picture used by
//! several entries occupies one file.

use std::path::Path;

use rusqlite::Connection;
use sha1::{Digest, Sha1};

use crate::db::entries;
use crate::db::models::Entry;
use crate::error::{Error, Result};
use crate::paths::AppPaths;

/// Longest edge of a stored cover. Big enough for a 2x retina card, small
/// enough that a library of thousands stays light.
pub const MAX_EDGE: u32 = 900;
pub const JPEG_QUALITY: u8 = 88;
const MAX_SOURCE_BYTES: u64 = 40 * 1024 * 1024;

/// Reads an image file, normalises it, stores it, and points the entry at it.
pub fn import_file(
    conn: &Connection,
    paths: &AppPaths,
    entry_id: i64,
    source: &Path,
) -> Result<Entry> {
    let metadata = std::fs::metadata(source)
        .map_err(|error| Error::Validation(format!("cannot read {}: {error}", source.display())))?;
    if !metadata.is_file() {
        return Err(Error::Validation("that is not a file".into()));
    }
    if metadata.len() > MAX_SOURCE_BYTES {
        return Err(Error::Validation("that image is larger than 40 MB".into()));
    }

    let bytes = std::fs::read(source)?;
    store_bytes(conn, paths, entry_id, &bytes)
}

/// The shared path for provider artwork and imported files alike.
pub fn store_bytes(
    conn: &Connection,
    paths: &AppPaths,
    entry_id: i64,
    bytes: &[u8],
) -> Result<Entry> {
    let entry = entries::get(conn, entry_id)?;

    let encoded = normalise(bytes)?;
    let file_name = format!("{}.jpg", hex_digest(&encoded));
    let target = paths.covers_dir().join(&file_name);

    paths.ensure_dirs()?;
    if !target.exists() {
        std::fs::write(&target, &encoded)?;
    }

    conn.execute(
        "UPDATE entries SET cover_path = ?1, updated_at = ?2 WHERE id = ?3",
        rusqlite::params![file_name, crate::timeutil::now_utc_rfc3339(), entry_id],
    )?;

    // Only delete the old file when nothing else references it.
    if let Some(previous) = entry.cover_path
        && previous != file_name
    {
        let still_used: i64 = conn.query_row(
            "SELECT COUNT(*) FROM entries WHERE cover_path = ?1",
            [&previous],
            |row| row.get(0),
        )?;
        if still_used == 0 {
            let _ = std::fs::remove_file(paths.covers_dir().join(previous));
        }
    }

    entries::get(conn, entry_id)
}

pub fn remove(conn: &Connection, paths: &AppPaths, entry_id: i64) -> Result<Entry> {
    let entry = entries::get(conn, entry_id)?;

    conn.execute(
        "UPDATE entries SET cover_path = NULL, updated_at = ?1 WHERE id = ?2",
        rusqlite::params![crate::timeutil::now_utc_rfc3339(), entry_id],
    )?;

    if let Some(previous) = entry.cover_path {
        let still_used: i64 = conn.query_row(
            "SELECT COUNT(*) FROM entries WHERE cover_path = ?1",
            [&previous],
            |row| row.get(0),
        )?;
        if still_used == 0 {
            let _ = std::fs::remove_file(paths.covers_dir().join(previous));
        }
    }

    entries::get(conn, entry_id)
}

/// Decode, bound and re-encode as JPEG. Returns the bytes to store.
pub fn normalise(bytes: &[u8]) -> Result<Vec<u8>> {
    let image = image::load_from_memory(bytes).map_err(|error| {
        Error::Validation(format!("that file is not a readable image: {error}"))
    })?;

    let resized = if image.width() > MAX_EDGE || image.height() > MAX_EDGE {
        image.resize(MAX_EDGE, MAX_EDGE, image::imageops::FilterType::Lanczos3)
    } else {
        image
    };

    // JPEG has no alpha channel; flatten to RGB.
    let rgb = resized.to_rgb8();

    let mut output = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut output, JPEG_QUALITY);
    encoder
        .encode_image(&rgb)
        .map_err(|error| Error::Internal(format!("could not encode the cover: {error}")))?;
    Ok(output)
}

/// Deletes cover files no entry points at any more. Returns how many went.
pub fn remove_orphans(conn: &Connection, paths: &AppPaths) -> Result<usize> {
    let dir = paths.covers_dir();
    if !dir.is_dir() {
        return Ok(0);
    }

    let mut removed = 0;
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let references: i64 = conn.query_row(
            "SELECT COUNT(*) FROM entries WHERE cover_path = ?1",
            [name],
            |row| row.get(0),
        )?;
        if references == 0 && std::fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

pub fn hex_digest(bytes: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Base64 data URLs for the given entries, for the tier-list exporter.
///
/// The exporter draws covers into a canvas; loading them through the asset
/// protocol would taint the canvas on some platforms and break `toBlob`, so the
/// bytes are handed over directly instead.
pub fn data_urls(
    conn: &Connection,
    paths: &AppPaths,
    entry_ids: &[i64],
) -> Result<std::collections::HashMap<i64, String>> {
    use base64::Engine as _;

    let mut result = std::collections::HashMap::new();
    for id in entry_ids {
        let entry = entries::get(conn, *id)?;
        let Some(file_name) = entry.cover_path else {
            continue;
        };
        let path = paths.covers_dir().join(file_name);
        let Ok(bytes) = std::fs::read(&path) else {
            // A missing cover file should not fail the whole export.
            continue;
        };
        let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
        result.insert(*id, format!("data:image/jpeg;base64,{encoded}"));
    }
    Ok(result)
}
