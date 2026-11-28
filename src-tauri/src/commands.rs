//! IPC surface.
//!
//! Commands are intentionally thin: validate nothing, decide nothing, just take
//! the database lock, call the repository, and map errors to `{ code, message,
//! detail }`. All business rules live in `db/`.

use std::sync::Mutex;

use rusqlite::Connection;
use serde::Serialize;
use tauri::State;

use crate::backup::{self, BackupInfo};
use crate::db;
use crate::db::credits::{Credit, NewCredit};
use crate::db::custom_fields::{CustomField, FieldInput, FieldValue};
use crate::db::entries::EntryCounts;
use crate::db::external_ids::ExternalId;
use crate::db::models::{Entry, EntryFilter, EntryPatch, NewEntry};
use crate::db::shows::{Episode, Season};
use crate::db::tags::{Tag, TagCount};
use crate::error::{Error, Result};
use crate::export;
use crate::import::{self, ImportReport};
use crate::importers::{self, FileImportPreview, FileImportReport, ImporterInfo};
use crate::library_import::{self, LibraryImportReport};
use crate::metadata::{self, Http, ProviderDetails, ProviderInfo, SearchHit};
use crate::paths::AppPaths;
use crate::steam_auth;
use crate::steam_session;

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
    pub covers_dir: String,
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
            covers_dir: state.paths.covers_dir().display().to_string(),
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

/// Permanent removal. Used by "empty trash" and by the in-app smoke test.
#[tauri::command]
pub fn purge_entry(state: State<'_, AppState>, id: i64) -> Result<()> {
    state.with_connection(|connection| db::entries::hard_delete(connection, id))
}

#[tauri::command]
pub fn set_cover(state: State<'_, AppState>, entry_id: i64, source_path: String) -> Result<Entry> {
    state.with_connection(|connection| {
        crate::covers::import_file(
            connection,
            &state.paths,
            entry_id,
            std::path::Path::new(&source_path),
        )
    })
}

#[tauri::command]
pub fn cover_data_urls(
    state: State<'_, AppState>,
    entry_ids: Vec<i64>,
) -> Result<std::collections::HashMap<i64, String>> {
    state.with_connection(|connection| {
        crate::covers::data_urls(connection, &state.paths, &entry_ids)
    })
}

/// Writes a PNG produced by the webview to a file the user picks.
///
/// The dialog lives on this side so no arbitrary path has to cross IPC: the
/// frontend supplies bytes and a suggested name, nothing else.
#[tauri::command]
pub async fn export_tier_list(
    app: tauri::AppHandle,
    png_base64: String,
    suggested_name: String,
) -> Result<Option<String>> {
    use base64::Engine as _;

    let bytes = base64::engine::general_purpose::STANDARD
        .decode(png_base64.as_bytes())
        .map_err(|error| Error::Validation(format!("the image could not be decoded: {error}")))?;

    let Some(path) = pick_save(app, suggested_name, "PNG image", vec!["png"]).await? else {
        return Ok(None);
    };

    std::fs::write(&path, bytes)?;
    Ok(Some(path.display().to_string()))
}

/// Writes the whole library to a file the user picks.
///
/// `format` is `"json"` for a readable file or `"archive"` for a `.backlog` zip
/// that carries the covers too. The dialog lives here so no path crosses IPC.
#[tauri::command]
pub async fn export_library(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    format: String,
) -> Result<Option<String>> {
    let archive = format == "archive";
    let extension = if archive { "backlog" } else { "json" };
    let suggested = format!("everytracker-{}.{extension}", stamp_for_name());

    let Some(path) = pick_save(
        app.clone(),
        suggested,
        "EveryTracker library",
        vec!["backlog", "json"],
    )
    .await?
    else {
        return Ok(None);
    };

    let app_version = app.package_info().version.to_string();

    state.with_connection(|connection| {
        let manifest = export::collect(connection, &app_version)?;
        if archive {
            export::write_archive(&path, &manifest, &state.paths)?;
        } else {
            export::write_json(&path, &manifest)?;
        }
        Ok(())
    })?;

    Ok(Some(path.display().to_string()))
}

/// Imports a library file the user picks. Merges: nothing existing is replaced.
#[tauri::command]
pub async fn import_library(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ImportReport>> {
    let Some(path) = pick_open(app, "EveryTracker library", vec!["backlog", "json"]).await? else {
        return Ok(None);
    };

    let report =
        state.with_connection(|connection| import::import_path(connection, &state.paths, &path))?;

    Ok(Some(report))
}

#[tauri::command]
pub fn create_backup(state: State<'_, AppState>) -> Result<Option<String>> {
    state.with_connection(|connection| {
        Ok(backup::create(connection, &state.paths)?.map(|path| path.display().to_string()))
    })
}

#[tauri::command]
pub fn list_backups(state: State<'_, AppState>) -> Result<Vec<BackupInfo>> {
    backup::list(&state.paths)
}

/// Empties the trash for good, then removes cover files nothing references.
#[tauri::command]
pub fn empty_trash(state: State<'_, AppState>) -> Result<usize> {
    state.with_connection(|connection| {
        let removed = db::entries::empty_trash(connection)?;
        let _ = crate::covers::remove_orphans(connection, &state.paths);
        Ok(removed)
    })
}

// ------------------------------------------------------- custom fields

#[tauri::command]
pub fn list_custom_fields(state: State<'_, AppState>) -> Result<Vec<CustomField>> {
    state.with_connection(db::custom_fields::list_fields)
}

#[tauri::command]
pub fn create_custom_field(state: State<'_, AppState>, input: FieldInput) -> Result<CustomField> {
    state.with_connection(|connection| db::custom_fields::create_field(connection, &input))
}

#[tauri::command]
pub fn update_custom_field(
    state: State<'_, AppState>,
    id: i64,
    input: FieldInput,
) -> Result<CustomField> {
    state.with_connection(|connection| db::custom_fields::update_field(connection, id, &input))
}

#[tauri::command]
pub fn delete_custom_field(state: State<'_, AppState>, id: i64) -> Result<()> {
    state.with_connection(|connection| db::custom_fields::delete_field(connection, id))
}

#[tauri::command]
pub fn reorder_custom_fields(state: State<'_, AppState>, ids: Vec<i64>) -> Result<()> {
    state.with_connection(|connection| db::custom_fields::reorder(connection, &ids))
}

#[tauri::command]
pub fn entry_field_values(state: State<'_, AppState>, entry_id: i64) -> Result<Vec<FieldValue>> {
    state.with_connection(|connection| db::custom_fields::values_for_entry(connection, entry_id))
}

#[tauri::command]
pub fn set_entry_field_values(
    state: State<'_, AppState>,
    entry_id: i64,
    values: Vec<FieldValue>,
) -> Result<Vec<FieldValue>> {
    state.with_connection(|connection| db::custom_fields::set_values(connection, entry_id, &values))
}

// ------------------------------------------------------------ metadata

fn http() -> Result<&'static crate::metadata::ReqwestHttp> {
    static CLIENT: std::sync::OnceLock<crate::metadata::ReqwestHttp> = std::sync::OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client);
    }
    let client = crate::metadata::ReqwestHttp::new()?;
    Ok(CLIENT.get_or_init(|| client))
}

#[tauri::command]
pub fn metadata_providers() -> Result<Vec<ProviderInfo>> {
    let mut providers = Vec::new();
    for provider in metadata::all() {
        let has_key = metadata::get_key(provider.id())?.is_some();
        providers.push(ProviderInfo {
            id: provider.id().to_string(),
            label: provider.label().to_string(),
            media_types: provider
                .media_types()
                .iter()
                .map(|media_type| media_type.as_str().to_string())
                .collect(),
            requires_key: provider.requires_key(),
            has_key,
            attribution: provider.attribution(),
        });
    }
    Ok(providers)
}

#[tauri::command]
pub fn metadata_search(
    provider: String,
    query: String,
    media_type: crate::db::models::MediaType,
) -> Result<Vec<SearchHit>> {
    let provider = metadata::find(&provider)?;
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }
    let key = if provider.requires_key() {
        Some(metadata::require_key(provider)?)
    } else {
        None
    };

    metadata::respect_rate_limit(provider);
    provider.search(http()?, query.trim(), media_type, key.as_deref())
}

/// Fetches cover art for a game from SteamGridDB.
///
/// Called after a game is added, so a manual entry gets proper portrait art the
/// same way an imported one does. A missing key or a miss is not an error.
#[tauri::command]
pub fn fetch_game_cover(state: State<'_, AppState>, entry_id: i64) -> Result<bool> {
    state.with_connection(|connection| {
        let entry = crate::db::entries::get(connection, entry_id)?;
        if entry.media_type != crate::db::models::MediaType::Game {
            return Ok(false);
        }
        crate::metadata::steamgriddb::store_cover(
            connection,
            &state.paths,
            http()?,
            entry_id,
            &entry.title,
        )
    })
}

#[tauri::command]
pub fn set_steamgriddb_key(key: String) -> Result<()> {
    metadata::set_key(metadata::steamgriddb::KEY_NAME, &key)
}

#[tauri::command]
pub fn clear_steamgriddb_key() -> Result<()> {
    metadata::clear_key(metadata::steamgriddb::KEY_NAME)
}

#[tauri::command]
pub fn steamgriddb_status() -> Result<bool> {
    metadata::steamgriddb::has_key()
}

/// Type-ahead for the add box: every provider that can answer, in one list.
#[tauri::command]
pub fn suggest_entries(
    media_type: crate::db::models::MediaType,
    query: String,
) -> Result<Vec<SearchHit>> {
    Ok(metadata::suggest(http()?, media_type, &query, 12))
}

#[tauri::command]
pub fn metadata_preview(
    state: State<'_, AppState>,
    provider: String,
    external_id: String,
    media_type: crate::db::models::MediaType,
    year_hint: Option<i64>,
) -> Result<ProviderDetails> {
    let provider = metadata::find(&provider)?;
    let key = if provider.requires_key() {
        Some(metadata::require_key(provider)?)
    } else {
        None
    };

    let cache_key = format!("{}-{}-{}", media_type, external_id, provider.id());
    let payload = state.with_connection(|connection| {
        metadata::cached(
            connection,
            provider.id(),
            &cache_key,
            metadata::ttl_for(provider.id()),
            || {
                metadata::respect_rate_limit(provider);
                provider
                    .details(http()?, &external_id, media_type, key.as_deref())
                    .and_then(|details| {
                        serde_json::to_string(&details).map_err(|error| {
                            Error::Internal(format!("could not cache details: {error}"))
                        })
                    })
            },
        )
    })?;

    let details: ProviderDetails = serde_json::from_str(&payload)
        .map_err(|error| Error::Internal(format!("the cached details are unreadable: {error}")))?;

    Ok(metadata::with_year_hint(details, year_hint))
}

/// Everything the UI decided in the preview, in one object.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyRequest {
    pub entry_id: i64,
    pub provider: String,
    pub external_id: String,
    pub media_type: crate::db::models::MediaType,
    #[serde(default)]
    pub fields: Vec<String>,
    #[serde(default)]
    pub add_credits: bool,
    #[serde(default)]
    pub add_seasons: bool,
    #[serde(default)]
    pub fetch_cover: bool,
}

/// Applies a provider's details to an entry, field by field.
#[tauri::command]
pub fn metadata_apply(state: State<'_, AppState>, request: ApplyRequest) -> Result<Entry> {
    let ApplyRequest {
        entry_id,
        provider,
        external_id,
        media_type,
        fields,
        add_credits,
        add_seasons,
        fetch_cover,
    } = request;

    let provider = metadata::find(&provider)?;
    let key = if provider.requires_key() {
        Some(metadata::require_key(provider)?)
    } else {
        None
    };

    metadata::respect_rate_limit(provider);
    let details = provider.details(http()?, &external_id, media_type, key.as_deref())?;

    let cover_bytes = if fetch_cover {
        details.cover_url.as_deref().and_then(|url| {
            metadata::respect_rate_limit(provider);
            http().ok().and_then(|client| client.get_bytes(url).ok())
        })
    } else {
        None
    };

    state.with_connection(|connection| {
        let mut patch = crate::db::models::EntryPatch::default();
        for field in &fields {
            match field.as_str() {
                "title" => patch.title = Some(details.title.clone()),
                "originalTitle" => {
                    patch.original_title = Some(details.original_title.clone());
                }
                "releaseYear" => patch.release_year = Some(details.release_year),
                "description" => patch.description = Some(details.description.clone()),
                "runtimeMinutes" => patch.runtime_minutes = Some(details.runtime_minutes),
                "category" => patch.category = Some(details.category),
                _ => {}
            }
        }

        let entry = crate::db::entries::update(connection, entry_id, &patch)?;

        for link in &details.external_ids {
            // A link already owned by another entry is skipped, not fatal.
            let _ = crate::db::external_ids::link(
                connection,
                entry_id,
                &link.source,
                &link.external_id,
            );
        }

        if add_credits && !details.credits.is_empty() {
            let existing = crate::db::credits::for_entry(connection, entry_id)?;
            let mut merged: Vec<crate::db::credits::NewCredit> = existing
                .into_iter()
                .map(|credit| crate::db::credits::NewCredit {
                    role: credit.role,
                    name: credit.name,
                })
                .collect();
            for credit in &details.credits {
                if merged
                    .iter()
                    .any(|current| current.role == credit.role && current.name == credit.name)
                {
                    continue;
                }
                merged.push(crate::db::credits::NewCredit {
                    role: credit.role.clone(),
                    name: credit.name.clone(),
                });
            }
            crate::db::credits::replace_for_entry(connection, entry_id, &merged)?;
        }

        if add_seasons && !details.seasons.is_empty() {
            for season in &details.seasons {
                let episodes: Vec<(i64, Option<String>, Option<String>)> = season
                    .episodes
                    .iter()
                    .map(|episode| {
                        (
                            episode.number,
                            episode.title.clone(),
                            episode.air_date.clone(),
                        )
                    })
                    .collect();
                crate::db::shows::add_season_with_episodes(
                    connection,
                    entry_id,
                    season.number,
                    season.title.as_deref(),
                    &episodes,
                )?;
            }
        }

        if let Some(bytes) = &cover_bytes {
            crate::covers::store_bytes(connection, &state.paths, entry_id, bytes)?;
        }

        crate::db::entries::get(connection, entry_id).map(|_| entry)
    })
}

/// Fetches provider artwork through Rust and returns it as a data URL.
///
/// The webview never loads a remote image: that keeps the CSP closed, avoids
/// leaking requests to CDNs we did not choose, and sidesteps mixed-origin
/// surprises in WebKitGTK.
#[tauri::command]
pub fn metadata_thumbnail(url: String) -> Result<Option<String>> {
    use base64::Engine as _;

    if !url.starts_with("https://") {
        return Err(Error::Validation("only https images are fetched".into()));
    }

    let bytes = match http()?.get_bytes(&url) {
        Ok(bytes) => bytes,
        // A missing thumbnail is not worth an error dialog.
        Err(_) => return Ok(None),
    };

    if bytes.len() > 4 * 1024 * 1024 {
        return Ok(None);
    }

    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(Some(format!("data:image/jpeg;base64,{encoded}")))
}

#[tauri::command]
pub fn set_provider_key(provider: String, key: String) -> Result<()> {
    metadata::find(&provider)?;
    metadata::set_key(&provider, &key)
}

#[tauri::command]
pub fn clear_provider_key(provider: String) -> Result<()> {
    metadata::find(&provider)?;
    metadata::clear_key(&provider)
}

// ------------------------------------------------------- file importers

#[tauri::command]
pub fn importer_list() -> Result<Vec<ImporterInfo>> {
    Ok(importers::describe())
}

/// Parses the file and reports what would happen, without writing.
///
/// When `path` is absent a native open dialog is shown; the chosen path comes
/// back in the preview so the commit step does not ask twice.
#[tauri::command]
pub async fn importer_preview(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    importer: String,
    path: Option<String>,
) -> Result<Option<FileImportPreview>> {
    let importer = importers::find(&importer)?;

    let file = match path {
        Some(path) => std::path::PathBuf::from(path),
        None => {
            let extensions: Vec<&'static str> = importer.extensions().to_vec();
            let Some(chosen) = pick_open(app, "Export file", extensions).await? else {
                return Ok(None);
            };
            chosen
        }
    };

    state
        .with_connection(|connection| importers::preview(connection, importer, &file))
        .map(Some)
}

#[tauri::command]
pub fn importer_commit(
    state: State<'_, AppState>,
    importer: String,
    path: String,
) -> Result<FileImportReport> {
    let importer = importers::find(&importer)?;
    state.with_connection(|connection| {
        importers::commit(
            connection,
            &state.paths,
            importer,
            std::path::Path::new(&path),
        )
    })
}

// ------------------------------------------------------------------ dialogs

/// Runs a native save dialog off the main thread.
///
/// The dialog plugin's blocking helpers must not run on the main thread: they
/// deadlock against the event loop, and with `panic = "abort"` in release builds
/// that ends the process. Commands that need a dialog are therefore `async` and
/// push the dialog onto the blocking pool.
async fn pick_save(
    app: tauri::AppHandle,
    suggested: String,
    filter: &'static str,
    extensions: Vec<&'static str>,
) -> Result<Option<std::path::PathBuf>> {
    use tauri_plugin_dialog::DialogExt;

    let chosen = tauri::async_runtime::spawn_blocking(move || {
        // The plugin's blocking helpers unwrap an internal rendezvous channel,
        // so an unexpected close aborts the process. Waiting on our own channel
        // with a timeout turns that into a plain "cancelled".
        let (tx, rx) = std::sync::mpsc::channel();

        app.dialog()
            .file()
            .set_file_name(suggested)
            .add_filter(filter, &extensions)
            .save_file(move |path| {
                let _ = tx.send(path);
            });

        rx.recv_timeout(std::time::Duration::from_secs(300))
            .unwrap_or_default()
    })
    .await
    .map_err(|error| Error::Internal(format!("the save dialog failed: {error}")))?;

    chosen
        .map(|path| {
            path.into_path().map_err(|error| {
                Error::Validation(format!("that destination is not usable: {error}"))
            })
        })
        .transpose()
}

async fn pick_open(
    app: tauri::AppHandle,
    filter: &'static str,
    extensions: Vec<&'static str>,
) -> Result<Option<std::path::PathBuf>> {
    use tauri_plugin_dialog::DialogExt;

    let chosen = tauri::async_runtime::spawn_blocking(move || {
        let (tx, rx) = std::sync::mpsc::channel();

        app.dialog()
            .file()
            .add_filter(filter, &extensions)
            .pick_file(move |path| {
                let _ = tx.send(path);
            });

        rx.recv_timeout(std::time::Duration::from_secs(300))
            .unwrap_or_default()
    })
    .await
    .map_err(|error| Error::Internal(format!("the open dialog failed: {error}")))?;

    chosen
        .map(|path| {
            path.into_path()
                .map_err(|error| Error::Validation(format!("that file is not usable: {error}")))
        })
        .transpose()
}

// ------------------------------------------------- store library import

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamSettings {
    pub steam_id: Option<String>,
    pub persona: Option<String>,
    pub has_session: bool,
    pub has_key: bool,
}

#[tauri::command]
pub fn steam_settings(state: State<'_, AppState>) -> Result<SteamSettings> {
    let steam_id = state.with_connection(library_import::remembered_steam_id)?;
    let persona = state.with_connection(library_import::remembered_steam_persona)?;

    Ok(SteamSettings {
        steam_id: steam_id.filter(|id| !id.trim().is_empty()),
        persona: persona.filter(|name| !name.trim().is_empty()),
        has_session: steam_session::load_session()?.is_some(),
        has_key: metadata::get_key(library_import::STEAM_KEY_NAME)?.is_some(),
    })
}

/// Signs in through Steam and remembers the SteamID64.
///
/// Steam's OpenID proves who the user is; it grants no API access, so the
/// library comes either from this machine's installation or from a stored key.
#[tauri::command]
pub async fn steam_sign_in(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<SteamSettings> {
    use tauri_plugin_opener::OpenerExt;

    let identity = steam_auth::sign_in(|url| {
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|error| Error::Internal(format!("could not open the browser: {error}")))
    })
    .await?;

    state.with_connection(|connection| {
        library_import::remember_steam_id(connection, &identity.steam_id)
    })?;

    Ok(SteamSettings {
        steam_id: Some(identity.steam_id),
        persona: None,
        has_session: steam_session::load_session()?.is_some(),
        has_key: metadata::get_key(library_import::STEAM_KEY_NAME)?.is_some(),
    })
}

/// Opens Steam's own login page in a window and keeps the resulting session.
///
/// This is what makes a keyless full-library import possible: the store's own
/// front end reads the owned-games list with this cookie, so the app can do the
/// same as the signed-in user.
#[tauri::command]
pub async fn steam_web_sign_in(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<SteamSettings> {
    use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

    const LABEL: &str = "steam-login";

    if let Some(existing) = app.get_webview_window(LABEL) {
        let _ = existing.close();
    }

    let window = WebviewWindowBuilder::new(
        &app,
        LABEL,
        WebviewUrl::External(
            steam_session::SIGN_IN_URL
                .parse()
                .map_err(|_| Error::Internal("bad Steam login URL".into()))?,
        ),
    )
    .title("Sign in to Steam")
    .inner_size(520.0, 760.0)
    .center()
    .user_agent(steam_session::SIGN_IN_USER_AGENT)
    .build()
    .map_err(|error| Error::Internal(format!("could not open the sign-in window: {error}")))?;

    // Polling must stop the moment the window goes away: asking a destroyed
    // webview for its cookies panics inside the runtime (a channel with no
    // receiver), and a panic aborts the process.
    let alive = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    window.on_window_event({
        let alive = std::sync::Arc::clone(&alive);
        move |event| {
            if matches!(
                event,
                tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed
            ) {
                alive.store(false, std::sync::atomic::Ordering::SeqCst);
            }
        }
    });

    let handle = window.clone();
    let captured = tauri::async_runtime::spawn_blocking(move || {
        let deadline = std::time::Instant::now() + steam_session::SIGN_IN_TIMEOUT;
        let mut seen_cookie = false;
        let mut refused: Option<Error> = None;
        let mut refusals = 0;

        while std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(1500));

            if !alive.load(std::sync::atomic::Ordering::SeqCst) {
                break;
            }

            // Both scopes: the store sets the login cookie, the community site
            // needs its own copy for the XML export.
            let mut jar: Vec<(String, String, String)> = Vec::new();
            for target in [
                "https://store.steampowered.com",
                "https://steamcommunity.com",
            ] {
                let Ok(url) = target.parse() else {
                    continue;
                };
                if let Ok(cookies) = handle.cookies_for_url(url) {
                    jar.extend(cookies.into_iter().map(|cookie| {
                        (
                            cookie.name().to_string(),
                            cookie.value().to_string(),
                            cookie.domain().unwrap_or_default().to_string(),
                        )
                    }));
                }
            }

            // Some webviews scope their cookie query narrowly; the whole jar is
            // the safety net, filtered by domain in `session_header`.
            if let Ok(cookies) = handle.cookies() {
                jar.extend(cookies.into_iter().map(|cookie| {
                    (
                        cookie.name().to_string(),
                        cookie.value().to_string(),
                        cookie.domain().unwrap_or_default().to_string(),
                    )
                }));
            }

            let jar = steam_session::Jar::from_cookies(jar);

            if jar.has_login() {
                seen_cookie = true;

                // Presence is not proof: a stale cookie looks exactly like a
                // fresh one. Steam has to answer a library request with it.
                match steam_session::verify_session(&jar) {
                    Ok(()) => return Some(Ok(jar)),
                    Err(error) => {
                        tracing::warn!(
                            cookies = jar.len(),
                            %error,
                            "steam sign-in: session not accepted yet"
                        );

                        refusals += 1;
                        refused = Some(error);

                        // Four tries is enough to know it is not a timing problem;
                        // reporting now beats waiting five minutes in silence.
                        if refusals >= 4 {
                            return Some(Err(refused.unwrap_or_else(|| {
                                Error::Validation("Steam refused the session.".into())
                            })));
                        }
                    }
                }
            } else {
                tracing::info!(cookies = jar.len(), "steam sign-in: no login cookie yet");
            }

            if !alive.load(std::sync::atomic::Ordering::SeqCst) {
                break;
            }
        }

        if seen_cookie {
            // Signed in, but Steam would not answer with that cookie.
            return Some(Err(refused.unwrap_or_else(|| {
                Error::Validation("Steam would not answer a library request.".into())
            })));
        }

        None
    })
    .await
    .map_err(|error| Error::Internal(format!("the sign-in stopped: {error}")))?;

    let _ = window.close();

    let jar = match captured {
        Some(Ok(jar)) => jar,
        Some(Err(error)) => {
            return Err(Error::Validation(format!(
                "Steam signed you in, but the app's own request was refused: {error}"
            )));
        }
        None => {
            return Err(Error::Validation(
                "Steam sign-in did not complete. Try again and finish the login page.".into(),
            ));
        }
    };

    steam_session::save_session(&jar)?;

    if let Some(id) = jar.steam_id() {
        state.with_connection(|connection| library_import::remember_steam_id(connection, &id))?;
    }

    Ok(SteamSettings {
        steam_id: state.with_connection(library_import::remembered_steam_id)?,
        persona: state.with_connection(library_import::remembered_steam_persona)?,
        has_session: true,
        has_key: metadata::get_key(library_import::STEAM_KEY_NAME)?.is_some(),
    })
}

/// Signs out of Steam: forgets the stored session, the account and the browser's
/// own Steam login, so signing in again can be a different account.
#[tauri::command]
pub async fn steam_web_sign_out(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<SteamSettings> {
    use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

    steam_session::clear_session()?;
    state.with_connection(library_import::forget_steam_account)?;

    // Steam's own logout page is the only way to drop the webview's session
    // cookies without wiping the whole browsing store (and our preferences
    // with it). It runs in a hidden window for a couple of seconds.
    const LABEL: &str = "steam-logout";
    if let Some(existing) = app.get_webview_window(LABEL) {
        let _ = existing.close();
    }

    if let Ok(url) = "https://store.steampowered.com/logout/".parse()
        && let Ok(window) = WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::External(url))
            .visible(false)
            .inner_size(400.0, 300.0)
            .build()
    {
        tauri::async_runtime::spawn_blocking(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let _ = window.close();
        })
        .await
        .ok();
    }

    Ok(SteamSettings {
        steam_id: None,
        persona: None,
        has_session: false,
        has_key: metadata::get_key(library_import::STEAM_KEY_NAME)?.is_some(),
    })
}

/// Imports a Steam library: everything owned when a web session or a Web API key
/// is available, otherwise what is installed on this machine.
///
/// Steam has no OAuth equivalent for the owned-games endpoint, so the full list
/// is not reachable from a sign-in alone. The fallback is honest about it in the
/// report's source name.
#[tauri::command]
pub async fn steam_import(
    app: tauri::AppHandle,
    key: Option<String>,
) -> Result<LibraryImportReport> {
    // A whole library is hundreds of HTTP requests and hundreds of inserts. On a
    // synchronous command that runs on the main thread, which freezes the window
    // and can take the process down with it.
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;

        let state = app.state::<AppState>();

        // A leftover sign-in window means a live webview and a poll thread while
        // hundreds of requests run; nothing there is needed once signed in.
        if let Some(window) = app.get_webview_window("steam-login") {
            let _ = window.close();
        }

        if let Some(key) = key
            .map(|key| key.trim().to_string())
            .filter(|key| !key.is_empty())
        {
            metadata::set_key(library_import::STEAM_KEY_NAME, &key)?;
        }

        let steam_id = state.with_connection(library_import::remembered_steam_id)?;
        let session = steam_session::load_session()?;
        let api_key = metadata::get_key(library_import::STEAM_KEY_NAME)?;

        // Network work happens with no database lock held: a slow provider must
        // not freeze every other command for minutes.
        if let Some(jar) = session {
            let cache = state.paths.data_dir().join("steam_applist.json");
            let (games, persona) =
                steam_session::owned_games(http()?, &jar, steam_id.as_deref(), &cache)?;

            return state.with_connection(|connection| {
                // The account's display name, so two accounts are tellable apart.
                library_import::remember_steam_persona(connection, persona.as_deref())?;

                library_import::write_store_games(
                    connection,
                    &state.paths,
                    Some(http()?),
                    games,
                    true,
                    library_import::LibraryImportReport::new("Steam"),
                )
            });
        }

        if let (Some(api_key), Some(steam_id)) =
            (api_key, steam_id.filter(|id| !id.trim().is_empty()))
        {
            let games = library_import::steam_games(http()?, &api_key, &steam_id)?;

            return state.with_connection(|connection| {
                library_import::write_store_games(
                    connection,
                    &state.paths,
                    Some(http()?),
                    games,
                    true,
                    library_import::LibraryImportReport::new("Steam"),
                )
            });
        }

        let installed = steam_auth::installed_games();
        state.with_connection(|connection| {
            library_import::import_local_steam(connection, &state.paths, installed)
        })
    })
    .await
    .map_err(|error| Error::Internal(format!("the import stopped: {error}")))?
}

fn stamp_for_name() -> String {
    use time::macros::format_description;
    let format = format_description!("[year][month][day]-[hour][minute]");
    time::OffsetDateTime::now_utc()
        .format(&format)
        .unwrap_or_else(|_| String::from("library"))
}

#[tauri::command]
pub fn clear_cover(state: State<'_, AppState>, entry_id: i64) -> Result<Entry> {
    state.with_connection(|connection| crate::covers::remove(connection, &state.paths, entry_id))
}

#[tauri::command]
pub fn entry_counts(state: State<'_, AppState>) -> Result<EntryCounts> {
    state.with_connection(db::entries::counts)
}

// ---------------------------------------------------------------- tags

#[tauri::command]
pub fn list_tags(state: State<'_, AppState>) -> Result<Vec<TagCount>> {
    state.with_connection(db::tags::all_with_counts)
}

#[tauri::command]
pub fn entry_tags(state: State<'_, AppState>, entry_id: i64) -> Result<Vec<Tag>> {
    state.with_connection(|connection| db::tags::for_entry(connection, entry_id))
}

#[tauri::command]
pub fn set_entry_tags(
    state: State<'_, AppState>,
    entry_id: i64,
    names: Vec<String>,
) -> Result<Vec<Tag>> {
    state.with_connection(|connection| db::tags::set_for_entry(connection, entry_id, &names))
}

// ------------------------------------------------------------- credits

#[tauri::command]
pub fn entry_credits(state: State<'_, AppState>, entry_id: i64) -> Result<Vec<Credit>> {
    state.with_connection(|connection| db::credits::for_entry(connection, entry_id))
}

#[tauri::command]
pub fn set_entry_credits(
    state: State<'_, AppState>,
    entry_id: i64,
    credits: Vec<NewCredit>,
) -> Result<Vec<Credit>> {
    state.with_connection(|connection| {
        db::credits::replace_for_entry(connection, entry_id, &credits)
    })
}

// -------------------------------------------------- provider identities

#[tauri::command]
pub fn entry_external_ids(state: State<'_, AppState>, entry_id: i64) -> Result<Vec<ExternalId>> {
    state.with_connection(|connection| db::external_ids::for_entry(connection, entry_id))
}

#[tauri::command]
pub fn link_external_id(
    state: State<'_, AppState>,
    entry_id: i64,
    source: String,
    external_id: String,
) -> Result<()> {
    state.with_connection(|connection| {
        db::external_ids::link(connection, entry_id, &source, &external_id)
    })
}

#[tauri::command]
pub fn unlink_external_id(
    state: State<'_, AppState>,
    entry_id: i64,
    source: String,
    external_id: String,
) -> Result<()> {
    state.with_connection(|connection| {
        db::external_ids::unlink(connection, entry_id, &source, &external_id)
    })
}

// ------------------------------------------------- seasons and episodes

#[tauri::command]
pub fn entry_seasons(state: State<'_, AppState>, entry_id: i64) -> Result<Vec<Season>> {
    state.with_connection(|connection| db::shows::seasons(connection, entry_id))
}

#[tauri::command]
pub fn add_season(
    state: State<'_, AppState>,
    entry_id: i64,
    number: i64,
    title: Option<String>,
    episode_count: i64,
) -> Result<Season> {
    state.with_connection(|connection| {
        db::shows::add_season(
            connection,
            entry_id,
            number,
            title.as_deref(),
            episode_count,
        )
    })
}

#[tauri::command]
pub fn add_episodes(
    state: State<'_, AppState>,
    season_id: i64,
    count: i64,
) -> Result<Vec<Episode>> {
    state.with_connection(|connection| db::shows::add_episodes(connection, season_id, count))
}

#[tauri::command]
pub fn set_season_status(
    state: State<'_, AppState>,
    season_id: i64,
    status: String,
) -> Result<Season> {
    state.with_connection(|connection| db::shows::set_season_status(connection, season_id, &status))
}

#[tauri::command]
pub fn rename_season(
    state: State<'_, AppState>,
    season_id: i64,
    title: Option<String>,
) -> Result<Season> {
    state.with_connection(|connection| {
        db::shows::rename_season(connection, season_id, title.as_deref())
    })
}

#[tauri::command]
pub fn remove_season(state: State<'_, AppState>, season_id: i64) -> Result<()> {
    state.with_connection(|connection| db::shows::remove_season(connection, season_id))
}

#[tauri::command]
pub fn season_episodes(state: State<'_, AppState>, season_id: i64) -> Result<Vec<Episode>> {
    state.with_connection(|connection| db::shows::episodes(connection, season_id))
}

#[tauri::command]
pub fn set_episode_watched(
    state: State<'_, AppState>,
    episode_id: i64,
    watched: bool,
) -> Result<Episode> {
    state.with_connection(|connection| {
        db::shows::set_episode_watched(connection, episode_id, watched)
    })
}

#[tauri::command]
pub fn set_season_watched(
    state: State<'_, AppState>,
    season_id: i64,
    watched: bool,
) -> Result<Season> {
    state
        .with_connection(|connection| db::shows::set_season_watched(connection, season_id, watched))
}

#[tauri::command]
pub fn rename_episode(
    state: State<'_, AppState>,
    episode_id: i64,
    title: Option<String>,
) -> Result<Episode> {
    state.with_connection(|connection| {
        db::shows::rename_episode(connection, episode_id, title.as_deref())
    })
}
