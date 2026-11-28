//! Every filesystem path the app uses, derived from a single data directory.
//!
//! Nothing else in the codebase may build a path ad hoc: the data directory is
//! supplied by Tauri (and by tests), so the same code works on Linux, macOS and
//! Windows. Cover paths stored in the database are relative to `covers/`, never
//! absolute.

use std::path::{Path, PathBuf};

use crate::error::Result;

#[derive(Debug, Clone)]
pub struct AppPaths {
    data_dir: PathBuf,
}

impl AppPaths {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
        }
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn db_file(&self) -> PathBuf {
        self.data_dir.join("everytracker.db")
    }

    /// Covers are stored as `<covers>/<sha1>.<ext>` and referenced relatively.
    pub fn covers_dir(&self) -> PathBuf {
        self.data_dir.join("covers")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.data_dir.join("logs")
    }

    /// Creates every directory the app writes into. Safe to call repeatedly.
    pub fn ensure_dirs(&self) -> Result<()> {
        for dir in [
            self.data_dir.clone(),
            self.covers_dir(),
            self.backups_dir(),
            self.logs_dir(),
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn paths_are_derived_from_the_data_dir() {
        let paths = AppPaths::new("/tmp/everytracker-test");
        assert_eq!(
            paths.db_file(),
            Path::new("/tmp/everytracker-test/everytracker.db")
        );
        assert_eq!(
            paths.covers_dir(),
            Path::new("/tmp/everytracker-test/covers")
        );
        assert_eq!(
            paths.backups_dir(),
            Path::new("/tmp/everytracker-test/backups")
        );
        assert_eq!(paths.logs_dir(), Path::new("/tmp/everytracker-test/logs"));
    }

    #[test]
    fn ensure_dirs_creates_the_tree() {
        let dir = std::env::temp_dir().join(format!("everytracker-paths-{}", std::process::id()));
        let paths = AppPaths::new(&dir);

        paths.ensure_dirs().unwrap();
        assert!(paths.covers_dir().is_dir());
        assert!(paths.backups_dir().is_dir());
        assert!(paths.logs_dir().is_dir());

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
