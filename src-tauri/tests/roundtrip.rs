#![allow(clippy::unwrap_used, clippy::expect_used)]

//! Export, import and backup behaviour, including a full round trip.

use std::path::PathBuf;

use everytracker_lib::backup;
use everytracker_lib::db::credits::{self, NewCredit};
use everytracker_lib::db::external_ids;
use everytracker_lib::db::models::{MediaType, NewEntry, ShowCategory};
use everytracker_lib::db::{entries, open_in_memory, shows, tags};
use everytracker_lib::error::Error;
use everytracker_lib::export;
use everytracker_lib::import;
use everytracker_lib::paths::AppPaths;
use rusqlite::Connection;

fn temp_paths(name: &str) -> AppPaths {
    let dir =
        std::env::temp_dir().join(format!("everytracker-export-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let paths = AppPaths::new(dir);
    paths.ensure_dirs().unwrap();
    paths
}

fn image_bytes() -> Vec<u8> {
    use image::{ImageFormat, RgbImage};
    let image = RgbImage::from_fn(80, 120, |x, y| {
        image::Rgb([(x % 255) as u8, (y % 255) as u8, 90])
    });
    let mut bytes = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

/// A library that exercises every part of the format.
fn populate(conn: &Connection, paths: &AppPaths) -> i64 {
    let game = entries::create(
        conn,
        &NewEntry {
            media_type: MediaType::Game,
            category: None,
            title: "Hades".into(),
            release_year: Some(2020),
            status: Some("finished".into()),
            rating: Some(9),
            notes: Some("second run was better".into()),
        },
    )
    .unwrap();

    tags::set_for_entry(conn, game.id, &["favourites".into(), "roguelike".into()]).unwrap();
    credits::replace_for_entry(
        conn,
        game.id,
        &[NewCredit {
            role: "Developer".into(),
            name: "Supergiant Games".into(),
        }],
    )
    .unwrap();
    external_ids::link(conn, game.id, "steam", "1145360").unwrap();

    let mut show = NewEntry {
        media_type: MediaType::Show,
        category: Some(ShowCategory::Anime),
        title: "Frieren".into(),
        release_year: Some(2023),
        status: None,
        rating: Some(10),
        notes: None,
    };
    show.category = Some(ShowCategory::Anime);
    let series = entries::create(conn, &show).unwrap();
    let season = shows::add_season(conn, series.id, 1, Some("A Journey's End"), 2).unwrap();
    let episodes = shows::episodes(conn, season.id).unwrap();
    shows::set_episode_watched(conn, episodes[0].id, true).unwrap();

    // A trashed entry must survive the round trip too.
    let trashed = entries::create(
        conn,
        &NewEntry {
            media_type: MediaType::Movie,
            category: None,
            title: "Junk".into(),
            release_year: Some(1999),
            status: None,
            rating: None,
            notes: None,
        },
    )
    .unwrap();
    entries::soft_delete(conn, trashed.id).unwrap();

    // And a cover on the game.
    everytracker_lib::covers::store_bytes(conn, paths, game.id, &image_bytes()).unwrap();

    // A user-defined field, scoped to games, with a value.
    let field = everytracker_lib::db::custom_fields::create_field(
        conn,
        &everytracker_lib::db::custom_fields::FieldInput {
            label: "Hours played".into(),
            key: None,
            kind: everytracker_lib::db::custom_fields::FieldKind::Number,
            applies_to: Some("game".into()),
            unit: Some("hours".into()),
            options: Vec::new(),
        },
    )
    .unwrap();
    everytracker_lib::db::custom_fields::set_values(
        conn,
        game.id,
        &[everytracker_lib::db::custom_fields::FieldValue {
            key: field.key,
            value: Some("42.5".into()),
        }],
    )
    .unwrap();

    game.id
}

#[test]
fn a_library_survives_an_export_and_import() {
    let paths = temp_paths("roundtrip");
    let source = open_in_memory().unwrap();
    populate(&source, &paths);

    let manifest = export::collect(&source, "0.3.0").unwrap();
    let file = paths.data_dir().join("library.json");
    export::write_json(&file, &manifest).unwrap();

    let target = open_in_memory().unwrap();
    let report = import::import_path(&target, &paths, &file).unwrap();

    assert_eq!(report.added, 3);
    assert_eq!(report.skipped, 0);
    assert_eq!(report.failed, 0);

    // Deep equality: exporting the imported copy must produce the same data.
    let again = export::collect(&target, "0.3.0").unwrap();
    let mut expected = serde_json::to_value(&manifest).unwrap();
    let mut actual = serde_json::to_value(&again).unwrap();
    // Timestamps legitimately differ.
    expected["exportedAt"] = serde_json::json!("x");
    actual["exportedAt"] = serde_json::json!("x");
    assert_eq!(actual, expected);

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
}

#[test]
fn an_archive_carries_the_covers_and_restores_them() {
    let paths = temp_paths("archive");
    let source = open_in_memory().unwrap();
    populate(&source, &paths);

    let manifest = export::collect(&source, "0.3.0").unwrap();
    let file = paths.data_dir().join("library.backlog");
    let covers = export::write_archive(&file, &manifest, &paths).unwrap();
    assert_eq!(covers, 1);

    // A different machine: fresh data dir, no covers on disk.
    let other = temp_paths("archive-target");
    let target = open_in_memory().unwrap();
    let report = import::import_path(&target, &other, &file).unwrap();

    assert_eq!(report.added, 3);
    assert_eq!(report.covers, 1);
    assert_eq!(std::fs::read_dir(other.covers_dir()).unwrap().count(), 1);

    // The game still points at its cover.
    let imported = entries::list(&target, &Default::default()).unwrap();
    let game = imported
        .iter()
        .find(|entry| entry.title == "Hades")
        .unwrap();
    assert!(game.cover_path.is_some());
    assert!(
        other
            .covers_dir()
            .join(game.cover_path.clone().unwrap())
            .is_file()
    );

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
    std::fs::remove_dir_all(other.data_dir()).unwrap();
}

#[test]
fn importing_the_same_file_twice_adds_nothing() {
    let paths = temp_paths("dedupe");
    let source = open_in_memory().unwrap();
    populate(&source, &paths);

    let manifest = export::collect(&source, "0.3.0").unwrap();
    let file = paths.data_dir().join("library.json");
    export::write_json(&file, &manifest).unwrap();

    let target = open_in_memory().unwrap();
    let first = import::import_path(&target, &paths, &file).unwrap();
    assert_eq!(first.added, 3);

    let second = import::import_path(&target, &paths, &file).unwrap();
    assert_eq!(second.added, 0);
    assert_eq!(second.skipped, 3);
    assert_eq!(second.failed, 0);
    assert_eq!(
        entries::list(&target, &Default::default()).unwrap().len(),
        2
    );

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
}

#[test]
fn an_entry_with_the_same_title_and_year_is_treated_as_a_duplicate() {
    let paths = temp_paths("title-dedupe");
    let target = open_in_memory().unwrap();

    entries::create(
        &target,
        &NewEntry {
            media_type: MediaType::Movie,
            category: None,
            title: "  Dune  ".into(),
            release_year: Some(2021),
            status: None,
            rating: None,
            notes: None,
        },
    )
    .unwrap();

    let source = open_in_memory().unwrap();
    entries::create(
        &source,
        &NewEntry {
            media_type: MediaType::Movie,
            category: None,
            title: "dune".into(),
            release_year: Some(2021),
            status: None,
            rating: None,
            notes: None,
        },
    )
    .unwrap();

    let manifest = export::collect(&source, "0.3.0").unwrap();
    let file = paths.data_dir().join("dune.json");
    export::write_json(&file, &manifest).unwrap();

    let report = import::import_path(&target, &paths, &file).unwrap();
    assert_eq!(report.added, 0);
    assert_eq!(report.skipped, 1);

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
}

#[test]
fn a_file_from_a_newer_build_is_refused() {
    let paths = temp_paths("future");
    let conn = open_in_memory().unwrap();
    populate(&conn, &paths);

    let mut manifest = export::collect(&conn, "9.0.0").unwrap();
    manifest.schema_version = export::SCHEMA_VERSION + 1;

    let file = paths.data_dir().join("future.json");
    export::write_json(&file, &manifest).unwrap();

    let error = import::import_path(&conn, &paths, &file).unwrap_err();
    assert!(matches!(error, Error::SchemaTooNew { .. }));

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
}

#[test]
fn a_foreign_json_file_is_rejected_clearly() {
    let paths = temp_paths("foreign");
    let conn = open_in_memory().unwrap();

    let file = paths.data_dir().join("notes.json");
    std::fs::write(&file, r#"{"hello":"world"}"#).unwrap();

    let error = import::import_path(&conn, &paths, &file).unwrap_err();
    assert!(matches!(error, Error::Validation(_)));

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
}

#[test]
fn empty_trash_removes_deleted_entries_and_reports_the_count() {
    let conn = open_in_memory().unwrap();
    let keep = entries::create(
        &conn,
        &NewEntry {
            media_type: MediaType::Book,
            category: None,
            title: "Piranesi".into(),
            release_year: None,
            status: None,
            rating: None,
            notes: None,
        },
    )
    .unwrap();
    let gone = entries::create(
        &conn,
        &NewEntry {
            media_type: MediaType::Book,
            category: None,
            title: "Junk".into(),
            release_year: None,
            status: None,
            rating: None,
            notes: None,
        },
    )
    .unwrap();
    entries::soft_delete(&conn, gone.id).unwrap();

    assert_eq!(entries::empty_trash(&conn).unwrap(), 1);
    let remaining = entries::list(&conn, &Default::default()).unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, keep.id);
}

#[test]
fn backups_are_pruned_to_the_newest_few() {
    let paths = temp_paths("prune");

    // Files are named with a fixed-width stamp, so names sort chronologically.
    for index in 0..12 {
        let name = format!("everytracker-202601{index:02}-0000{index:02}.db");
        std::fs::write(paths.backups_dir().join(name), b"x").unwrap();
    }

    let removed = backup::prune(&paths).unwrap();
    // Everything beyond the retention limit goes; the limit lives in one place.
    assert_eq!(removed, 12 - backup::MAX_BACKUPS);

    let left = backup::list(&paths).unwrap();
    assert_eq!(left.len(), backup::MAX_BACKUPS);
    // The newest survive.
    assert!(left[0].file_name.contains("20260111"));
    assert!(!left.last().unwrap().file_name.contains("20260100"));

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
}

#[test]
fn a_backup_is_a_readable_sqlite_copy() {
    let paths = temp_paths("backup");

    // VACUUM INTO needs the live database to be a file, so open one.
    let live = everytracker_lib::db::open(&paths.db_file()).unwrap();
    populate(&live, &paths);

    let made: PathBuf = backup::create(&live, &paths).unwrap().expect("a backup");
    assert!(made.is_file());

    let copy = Connection::open(&made).unwrap();
    let count: i64 = copy
        .query_row("SELECT COUNT(*) FROM entries", [], |row| row.get(0))
        .unwrap();
    assert!(count >= 3);

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
}
