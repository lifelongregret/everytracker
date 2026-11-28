//! IPC surface.
//!
//! Commands are intentionally thin: validate nothing, decide nothing, just take
//! the database lock, call the repository, and map errors to `{ code, message,
//! detail }`. All business rules live in `db/`.

use std::sync::Mutex;

use rusqlite::Connection;
use serde::Serialize;
use tauri::State;

use crate::db;
use crate::db::entries::EntryCounts;
use crate::db::models::{Entry, EntryFilter, EntryPatch, NewEntry};
use crate::error::{Error, Result};
use crate::paths::AppPaths;

pub struct AppState {
    connection: Mutex<Connection>,
    pub paths: AppPaths,
}

impl AppState {
    pub fn new(connection: Connection, paths: AppPaths) -> Self {
        Self {
            connection: Mutex::new(connection),
            paths,
        }
    }

    /// Runs `action` with the database lock held.
    ///
    /// A poisoned lock means a previous command panicked mid-write; the app
    /// reports that instead of pretending the database is fine.
    fn with_connection<T>(&self, action: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| Error::Internal("the database lock was poisoned".into()))?;
        action(&connection)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub app_version: String,
    pub db_path: String,
    pub schema_version: i64,
    pub supported_schema_version: i64,
    pub entry_count: i64,
    pub integrity: String,
}

#[tauri::command]
pub fn app_status(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<AppStatus> {
    state.with_connection(|connection| {
        Ok(AppStatus {
            app_version: app.package_info().version.to_string(),
            db_path: state.paths.db_file().display().to_string(),
            schema_version: db::schema_version(connection)?,
            supported_schema_version: db::migrations::supported_version(),
            entry_count: db::entries::counts(connection)?.total,
            integrity: db::integrity_check(connection)?,
        })
    })
}

#[tauri::command]
pub fn list_entries(state: State<'_, AppState>, filter: EntryFilter) -> Result<Vec<Entry>> {
    state.with_connection(|connection| db::entries::list(connection, &filter))
}

#[tauri::command]
pub fn get_entry(state: State<'_, AppState>, id: i64) -> Result<Entry> {
    state.with_connection(|connection| db::entries::get(connection, id))
}

#[tauri::command]
pub fn create_entry(state: State<'_, AppState>, input: NewEntry) -> Result<Entry> {
    state.with_connection(|connection| db::entries::create(connection, &input))
}

#[tauri::command]
pub fn update_entry(state: State<'_, AppState>, id: i64, patch: EntryPatch) -> Result<Entry> {
    state.with_connection(|connection| db::entries::update(connection, id, &patch))
}

#[tauri::command]
pub fn delete_entry(state: State<'_, AppState>, id: i64) -> Result<()> {
    state.with_connection(|connection| db::entries::soft_delete(connection, id))
}

#[tauri::command]
pub fn restore_entry(state: State<'_, AppState>, id: i64) -> Result<()> {
    state.with_connection(|connection| db::entries::restore(connection, id))
}

#[tauri::command]
pub fn entry_counts(state: State<'_, AppState>) -> Result<EntryCounts> {
    state.with_connection(db::entries::counts)
}
