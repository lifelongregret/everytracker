//! Rolling backups.
//!
//! One snapshot on startup, ten kept. `VACUUM INTO` writes a consistent copy
//! through SQLite itself, so a backup taken while the app is running cannot be a
//! torn page soup the way a raw file copy can.

use std::path::PathBuf;

use rusqlite::Connection;
use serde::Serialize;

use crate::error::Result;
use crate::paths::AppPaths;

pub const MAX_BACKUPS: usize = 3;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub file_name: String,
    pub path: String,
    pub size: u64,
}

/// Takes a snapshot and prunes old ones. Returns the new file, if one was made.
pub fn create(conn: &Connection, paths: &AppPaths) -> Result<Option<PathBuf>> {
    paths.ensure_dirs()?;

    let stamp = stamp();
    let target = paths.backups_dir().join(format!("everytracker-{stamp}.db"));

    // VACUUM INTO refuses to overwrite, so a collision can only mean two
    // snapshots in the same second; skip rather than fail.
    if target.exists() {
        return Ok(None);
    }

    conn.execute("VACUUM INTO ?1", [target.display().to_string()])?;
    prune(paths)?;
    Ok(Some(target))
}

fn stamp() -> String {
    use time::macros::format_description;
    let format = format_description!("[year][month][day]-[hour][minute][second]");
    time::OffsetDateTime::now_utc()
        .format(&format)
        .unwrap_or_else(|_| String::from("00000000-000000"))
}

/// Removes all but the newest `MAX_BACKUPS` snapshots. Returns how many went.
pub fn prune(paths: &AppPaths) -> Result<usize> {
    let mut files = backups(paths)?;
    // Names sort chronologically because the stamp is fixed width.
    files.sort_by(|left, right| right.0.cmp(&left.0));

    let mut removed = 0;
    for (_, path) in files.into_iter().skip(MAX_BACKUPS) {
        if std::fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

pub fn list(paths: &AppPaths) -> Result<Vec<BackupInfo>> {
    let mut entries = backups(paths)?;
    entries.sort_by(|left, right| right.0.cmp(&left.0));

    Ok(entries
        .into_iter()
        .map(|(file_name, path)| BackupInfo {
            size: std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0),
            file_name,
            path: path.display().to_string(),
        })
        .collect())
}

fn backups(paths: &AppPaths) -> Result<Vec<(String, PathBuf)>> {
    let dir = paths.backups_dir();
    if !dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut files = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        if name.starts_with("everytracker-") && name.ends_with(".db") {
            files.push((name, path));
        }
    }
    Ok(files)
}
