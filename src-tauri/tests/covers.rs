#![allow(clippy::unwrap_used, clippy::expect_used)]

//! Cover normalisation and storage.

use std::path::PathBuf;

use everytracker_lib::covers;
use everytracker_lib::db::models::{MediaType, NewEntry};
use everytracker_lib::db::{entries, open_in_memory};
use everytracker_lib::error::Error;
use everytracker_lib::paths::AppPaths;
use image::{ImageFormat, RgbImage};
use rusqlite::Connection;

fn temp_paths(name: &str) -> AppPaths {
    let dir =
        std::env::temp_dir().join(format!("everytracker-covers-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let paths = AppPaths::new(dir);
    paths.ensure_dirs().unwrap();
    paths
}

fn fresh() -> Connection {
    open_in_memory().expect("in-memory database")
}

fn create(conn: &Connection) -> i64 {
    entries::create(
        conn,
        &NewEntry {
            media_type: MediaType::Movie,
            category: None,
            title: "Dune".into(),
            release_year: Some(2021),
            status: None,
            rating: None,
            notes: None,
        },
    )
    .unwrap()
    .id
}

/// A deliberately oversized PNG, so the bounds actually have to do work.
fn big_png(width: u32, height: u32) -> Vec<u8> {
    let image = RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([(x % 256) as u8, (y % 256) as u8, 128])
    });
    let mut bytes = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

#[test]
fn normalising_bounds_the_longest_edge_and_re_encodes_as_jpeg() {
    let source = big_png(600, 1800);
    let stored = covers::normalise(&source).unwrap();

    let decoded = image::load_from_memory(&stored).unwrap();
    assert!(decoded.width() <= covers::MAX_EDGE);
    assert!(decoded.height() <= covers::MAX_EDGE);
    // Aspect ratio is preserved: 600x1800 becomes 300x900.
    assert_eq!(decoded.height(), covers::MAX_EDGE);
    assert_eq!(decoded.width(), 300);

    // JPEG magic bytes.
    assert_eq!(&stored[0..2], &[0xFF, 0xD8]);
}

#[test]
fn small_images_are_not_upscaled() {
    let source = big_png(120, 180);
    let stored = covers::normalise(&source).unwrap();
    let decoded = image::load_from_memory(&stored).unwrap();

    assert_eq!(decoded.width(), 120);
    assert_eq!(decoded.height(), 180);
}

#[test]
fn junk_is_rejected_with_a_readable_message() {
    let error = covers::normalise(b"this is not an image").unwrap_err();
    assert!(matches!(error, Error::Validation(_)));
    assert!(error.to_string().contains("not a readable image"));
}

#[test]
fn storing_a_cover_writes_one_file_and_points_the_entry_at_it() {
    let conn = fresh();
    let paths = temp_paths("store");
    let id = create(&conn);

    let entry = covers::store_bytes(&conn, &paths, id, &big_png(400, 600)).unwrap();
    let file = entry.cover_path.expect("a cover path");
    assert!(file.ends_with(".jpg"));
    assert!(
        !file.contains('/'),
        "the stored path must be a bare file name"
    );
    assert!(paths.covers_dir().join(&file).is_file());

    // The same picture arriving twice must not create a second file.
    let again = covers::store_bytes(&conn, &paths, id, &big_png(400, 600)).unwrap();
    assert_eq!(again.cover_path.as_deref(), Some(file.as_str()));

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
}

#[test]
fn replacing_a_cover_deletes_the_old_file_only_when_unused() {
    let conn = fresh();
    let paths = temp_paths("replace");
    let first = create(&conn);

    // Two entries share one picture.
    let shared = big_png(400, 600);
    covers::store_bytes(&conn, &paths, first, &shared).unwrap();
    let second = entries::create(
        &conn,
        &NewEntry {
            media_type: MediaType::Book,
            category: None,
            title: "Dune Messiah".into(),
            release_year: None,
            status: None,
            rating: None,
            notes: None,
        },
    )
    .unwrap()
    .id;
    covers::store_bytes(&conn, &paths, second, &shared).unwrap();

    let first_entry = entries::get(&conn, first).unwrap();
    let old_file = first_entry.cover_path.clone().unwrap();

    // Replacing one entry's cover must not delete the file the other still uses.
    covers::store_bytes(&conn, &paths, first, &big_png(500, 700)).unwrap();
    assert!(paths.covers_dir().join(&old_file).is_file());

    // Removing the last reference does delete it.
    covers::remove(&conn, &paths, second).unwrap();
    assert!(!paths.covers_dir().join(&old_file).is_file());

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
}

#[test]
fn removing_a_cover_clears_the_column() {
    let conn = fresh();
    let paths = temp_paths("remove");
    let id = create(&conn);

    covers::store_bytes(&conn, &paths, id, &big_png(300, 400)).unwrap();
    let cleared = covers::remove(&conn, &paths, id).unwrap();

    assert!(cleared.cover_path.is_none());
    assert_eq!(std::fs::read_dir(paths.covers_dir()).unwrap().count(), 0);

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
}

#[test]
fn importing_from_a_file_reads_and_stores_it() {
    let conn = fresh();
    let paths = temp_paths("import");
    let id = create(&conn);

    let source: PathBuf = paths.data_dir().join("incoming.png");
    std::fs::write(&source, big_png(300, 450)).unwrap();

    let entry = covers::import_file(&conn, &paths, id, &source).unwrap();
    assert!(entry.cover_path.is_some());

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
}

#[test]
fn a_missing_source_file_is_a_validation_error() {
    let conn = fresh();
    let paths = temp_paths("missing");
    let id = create(&conn);

    let error =
        covers::import_file(&conn, &paths, id, &paths.data_dir().join("nope.png")).unwrap_err();
    assert!(matches!(error, Error::Validation(_)));

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
}
