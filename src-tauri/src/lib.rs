//! EveryTracker: a local-first media tracker for games, books, movies and shows.
//!
//! Layer boundaries, enforced by convention and reviewed on every change:
//!   * `db/`       pure Rust + SQLite, no Tauri imports, fully unit tested
//!   * `commands`  the only Tauri-aware layer; validates nothing, decides nothing
//!   * `paths`     the only place that builds filesystem paths
//!   * `error`     the only error type crossing IPC

pub mod backup;
pub mod commands;
pub mod covers;
pub mod db;
pub mod error;
pub mod export;
pub mod import;
pub mod importers;
pub mod library_import;
pub mod metadata;
pub mod paths;
pub mod steam_auth;
pub mod steam_session;
pub mod timeutil;

use tauri::Manager;
use tracing_subscriber::EnvFilter;

use crate::commands::AppState;
use crate::paths::AppPaths;

/// Tracing goes to stderr and honours `RUST_LOG`. File logging arrives with the
/// diagnostics work in a later release.
fn init_logging() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("everytracker_lib=info,warn"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .try_init();
}

/// Writes a panic to the log and to `crash-<stamp>.txt` in the data directory.
///
/// Release builds abort on panic, so this is the only trace a crash leaves. It
/// deliberately does nothing that could itself panic.
fn install_panic_hook(crash_dir: std::path::PathBuf) {
    let previous = std::panic::take_hook();

    std::panic::set_hook(Box::new(move |info| {
        let message = info.to_string();
        let backtrace = std::backtrace::Backtrace::force_capture().to_string();
        let stamp = crate::timeutil::now_utc_rfc3339().replace(':', "-");

        tracing::error!(panic = %message, "the application crashed");

        let file = crash_dir.join(format!("crash-{stamp}.txt"));
        let body = format!("{message}\n\n{backtrace}\n");
        if std::fs::write(&file, body).is_ok() {
            tracing::error!(path = %file.display(), "crash report written");
        }

        previous(info);
    }));
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    init_logging();

    let builder = tauri::Builder::default()
        // Registered first: a second launch focuses the existing window instead
        // of opening a second process against the same database file.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let paths = AppPaths::new(data_dir);
            paths.ensure_dirs()?;

            install_panic_hook(paths.data_dir().to_path_buf());

            let connection = db::open(&paths.db_file())?;
            tracing::info!(
                db = %paths.db_file().display(),
                schema = db::migrations::supported_version(),
                "database ready"
            );

            // A snapshot on every start, ten kept. A failure is logged, never fatal.
            match backup::create(&connection, &paths) {
                Ok(Some(file)) => tracing::info!(backup = %file.display(), "backup written"),
                Ok(None) => {}
                Err(error) => tracing::warn!(%error, "could not write a startup backup"),
            }

            app.manage(AppState::new(connection, paths));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_status,
            commands::list_entries,
            commands::get_entry,
            commands::create_entry,
            commands::update_entry,
            commands::delete_entry,
            commands::restore_entry,
            commands::purge_entry,
            commands::entry_counts,
            commands::list_tags,
            commands::entry_tags,
            commands::set_entry_tags,
            commands::entry_credits,
            commands::set_entry_credits,
            commands::entry_external_ids,
            commands::link_external_id,
            commands::unlink_external_id,
            commands::entry_seasons,
            commands::add_season,
            commands::add_episodes,
            commands::set_season_status,
            commands::rename_season,
            commands::remove_season,
            commands::season_episodes,
            commands::set_episode_watched,
            commands::set_season_watched,
            commands::rename_episode,
            commands::set_cover,
            commands::clear_cover,
            commands::cover_data_urls,
            commands::export_tier_list,
            commands::export_library,
            commands::import_library,
            commands::create_backup,
            commands::list_backups,
            commands::empty_trash,
            commands::list_custom_fields,
            commands::create_custom_field,
            commands::update_custom_field,
            commands::delete_custom_field,
            commands::reorder_custom_fields,
            commands::entry_field_values,
            commands::set_entry_field_values,
            commands::metadata_providers,
            commands::metadata_search,
            commands::metadata_preview,
            commands::suggest_entries,
            commands::metadata_apply,
            commands::set_provider_key,
            commands::clear_provider_key,
            commands::metadata_thumbnail,
            commands::importer_list,
            commands::importer_preview,
            commands::importer_commit,
            commands::steam_settings,
            commands::steam_sign_in,
            commands::steam_web_sign_in,
            commands::steam_web_sign_out,
            commands::steam_import,
            commands::fetch_game_cover,
            commands::set_steamgriddb_key,
            commands::clear_steamgriddb_key,
            commands::steamgriddb_status,
        ]);

    if let Err(error) = builder.run(tauri::generate_context!()) {
        eprintln!("EveryTracker failed to start: {error}");
        std::process::exit(1);
    }
}
