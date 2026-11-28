#![allow(clippy::unwrap_used, clippy::expect_used)]

//! The importers, end to end: parse a file, preview it, merge it.

use everytracker_lib::db::{entries, open_in_memory};
use everytracker_lib::importers::{self, commit, preview};
use everytracker_lib::paths::AppPaths;
use rusqlite::Connection;

const GOODREADS: &str = "Book Id,Title,Author,ISBN13,My Rating,Number of Pages,Year Published,Date Read,Bookshelves,Exclusive Shelf,My Review\n1,Piranesi,Susanna Clarke,9781635575637,5,245,2020,2021/03/12,\"fantasy, favourites\",read,\n2,Dune,Frank Herbert,9780441172719,4,412,1965,2020/01/01,classic,read,\n";

const LETTERBOXD: &str = "Date,Name,Year,Letterboxd URI,Rating,Rewatch,Tags,Watched Date\n2024-03-01,Dune: Part Two,2024,https://boxd.it/abc,4.5,false,epic,2024-03-01\n";

const MAL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<myanimelist><anime><entry>
  <series_title>Frieren</series_title>
  <series_episodes>4</series_episodes>
  <my_watched_episodes>4</my_watched_episodes>
  <my_start_date>2023-10-01</my_start_date>
  <my_finish_date>2024-03-24</my_finish_date>
  <my_score>10</my_score>
  <my_status>2</my_status>
</entry></anime></myanimelist>"#;

fn temp_paths(name: &str) -> AppPaths {
    let dir = std::env::temp_dir().join(format!(
        "everytracker-importers-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let paths = AppPaths::new(dir);
    paths.ensure_dirs().unwrap();
    paths
}

fn write(paths: &AppPaths, name: &str, body: &str) -> std::path::PathBuf {
    let file = paths.data_dir().join(name);
    std::fs::write(&file, body).unwrap();
    file
}

fn fresh() -> Connection {
    open_in_memory().expect("in-memory database")
}

#[test]
fn a_goodreads_export_imports_and_then_reports_itself_as_duplicates() {
    let paths = temp_paths("goodreads");
    let conn = fresh();
    let file = write(&paths, "goodreads_library_export.csv", GOODREADS);
    let importer = importers::find("goodreads").unwrap();

    let first = preview(&conn, importer, &file).unwrap();
    assert_eq!(first.total, 2);
    assert_eq!(first.duplicates, 0);
    assert_eq!(first.ready, 2);

    let report = commit(&conn, &paths, importer, &file).unwrap();
    assert_eq!(report.added, 2);
    assert_eq!(report.skipped, 0);

    let second = preview(&conn, importer, &file).unwrap();
    assert_eq!(second.duplicates, 2);
    assert_eq!(second.ready, 0);

    let again = commit(&conn, &paths, importer, &file).unwrap();
    assert_eq!(again.added, 0);
    assert_eq!(again.skipped, 2);

    let books = entries::list(&conn, &Default::default()).unwrap();
    assert_eq!(books.len(), 2);
    let piranesi = books
        .iter()
        .find(|entry| entry.title == "Piranesi")
        .unwrap();
    assert_eq!(piranesi.rating, Some(10));
    assert_eq!(piranesi.finished_on.as_deref(), Some("2021-03-12"));
    assert_eq!(piranesi.grade.as_deref(), Some("S"));

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
}

#[test]
fn a_letterboxd_export_becomes_watched_movies() {
    let paths = temp_paths("letterboxd");
    let conn = fresh();
    let file = write(&paths, "reviews.csv", LETTERBOXD);
    let importer = importers::find("letterboxd").unwrap();

    let report = commit(&conn, &paths, importer, &file).unwrap();
    assert_eq!(report.added, 1);

    let movies = entries::list(&conn, &Default::default()).unwrap();
    assert_eq!(movies[0].title, "Dune: Part Two");
    assert_eq!(movies[0].status, "watched");
    assert_eq!(movies[0].rating, Some(9));

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
}

#[test]
fn a_mal_export_creates_the_season_and_derives_the_show_status() {
    let paths = temp_paths("mal");
    let conn = fresh();
    let file = write(&paths, "animelist.xml", MAL);
    let importer = importers::find("mal").unwrap();

    let report = commit(&conn, &paths, importer, &file).unwrap();
    assert_eq!(report.added, 1);

    let shows = entries::list(&conn, &Default::default()).unwrap();
    let show = &shows[0];

    assert_eq!(show.title, "Frieren");
    assert_eq!(
        show.media_type,
        everytracker_lib::db::models::MediaType::Show
    );
    assert_eq!(
        show.category.as_ref().map(|category| category.as_str()),
        Some("anime")
    );
    // All four episodes were watched, so the rollup makes the show watched.
    assert_eq!(show.status, "watched");
    assert_eq!(show.season_count, 1);
    assert_eq!(show.episode_count, 4);
    assert_eq!(show.episodes_watched, 4);

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
}

#[test]
fn a_file_from_another_service_is_refused_with_a_clear_message() {
    let paths = temp_paths("foreign");
    let conn = fresh();
    let file = write(&paths, "notes.csv", "a,b\n1,2\n");
    let importer = importers::find("goodreads").unwrap();

    let error = preview(&conn, importer, &file).unwrap_err();
    assert!(error.to_string().contains("no Title column"));

    std::fs::remove_dir_all(paths.data_dir()).unwrap();
}
