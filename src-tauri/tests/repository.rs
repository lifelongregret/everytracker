#![allow(clippy::unwrap_used, clippy::expect_used)]

//! Repository behaviour against a real (in-memory) SQLite database.
//!
//! Every test starts from a fresh migrated database, so tests are independent
//! and can run in parallel.

use everytracker_lib::db::entries::{self, EntryCounts};
use everytracker_lib::db::models::{
    EntryFilter, EntryPatch, EntrySort, MediaType, NewEntry, ShowCategory,
};
use everytracker_lib::db::open_in_memory;
use everytracker_lib::error::Error;
use rusqlite::Connection;

fn entry(media_type: MediaType, title: &str) -> NewEntry {
    NewEntry {
        media_type,
        category: None,
        title: title.to_string(),
        release_year: None,
        status: None,
        rating: None,
        notes: None,
    }
}

fn fresh() -> Connection {
    open_in_memory().expect("in-memory database")
}

#[test]
fn create_reads_back_with_defaults() {
    let conn = fresh();
    let created = entries::create(&conn, &entry(MediaType::Game, "Hollow Knight")).unwrap();

    assert_eq!(created.title, "Hollow Knight");
    assert_eq!(created.media_type, MediaType::Game);
    assert_eq!(created.status, "not_played");
    assert_eq!(created.sort_title, "hollow knight");
    assert!(created.rating.is_none());
    assert!(created.grade.is_none());
    assert!(created.deleted_at.is_none());
    assert_eq!(created.progress_ratio, None);

    let fetched = entries::get(&conn, created.id).unwrap();
    assert_eq!(fetched.id, created.id);
    assert_eq!(fetched.created_at, created.created_at);
}

#[test]
fn default_status_follows_the_media_type() {
    let conn = fresh();
    assert_eq!(
        entries::create(&conn, &entry(MediaType::Book, "Piranesi"))
            .unwrap()
            .status,
        "not_read"
    );
    assert_eq!(
        entries::create(&conn, &entry(MediaType::Movie, "Arrival"))
            .unwrap()
            .status,
        "not_watched"
    );
    assert_eq!(
        entries::create(&conn, &entry(MediaType::Show, "Severance"))
            .unwrap()
            .status,
        "not_watched"
    );
}

#[test]
fn titles_are_trimmed_and_titles_are_required() {
    let conn = fresh();
    let created = entries::create(&conn, &entry(MediaType::Book, "   Piranesi   ")).unwrap();
    assert_eq!(created.title, "Piranesi");

    let empty = entries::create(&conn, &entry(MediaType::Book, "   "));
    assert!(matches!(empty, Err(Error::Validation(_))));
}

#[test]
fn status_is_validated_per_media_type() {
    let conn = fresh();

    let mut wrong = entry(MediaType::Game, "Doom");
    wrong.status = Some("watched".into());
    assert!(matches!(
        entries::create(&conn, &wrong),
        Err(Error::Validation(_))
    ));

    let mut right = entry(MediaType::Game, "Doom");
    right.status = Some("played".into());
    assert_eq!(entries::create(&conn, &right).unwrap().status, "played");
}

#[test]
fn ratings_outside_one_to_ten_are_rejected() {
    let conn = fresh();

    for rating in [0_i64, 11, 99] {
        let mut input = entry(MediaType::Movie, "Solaris");
        input.rating = Some(rating);
        assert!(
            matches!(entries::create(&conn, &input), Err(Error::Validation(_))),
            "rating {rating} should be rejected"
        );
    }
}

#[test]
fn grades_match_the_shared_vector() {
    let conn = fresh();
    let vector: serde_json::Value =
        serde_json::from_str(include_str!("../../contract/grade-vector.json")).unwrap();

    for case in vector.as_array().unwrap() {
        let rating = case["rating"].as_i64();
        let expected = case["grade"].as_str().map(|grade| grade.to_string());

        let mut input = entry(MediaType::Movie, "Stalker");
        input.rating = rating;
        let created = entries::create(&conn, &input).unwrap();

        assert_eq!(
            created.grade, expected,
            "rating {rating:?} must map to {expected:?}"
        );
    }
}

#[test]
fn updates_apply_partial_patches_and_can_clear_a_rating() {
    let conn = fresh();
    let created = entries::create(&conn, &entry(MediaType::Book, "The Dispossessed")).unwrap();

    let rated = entries::update(
        &conn,
        created.id,
        &EntryPatch {
            rating: Some(Some(9)),
            notes: Some(Some("second read".into())),
            ..EntryPatch::default()
        },
    )
    .unwrap();
    assert_eq!(rated.rating, Some(9));
    assert_eq!(rated.grade.as_deref(), Some("A"));
    assert_eq!(rated.notes.as_deref(), Some("second read"));

    let cleared = entries::update(
        &conn,
        created.id,
        &EntryPatch {
            rating: Some(None),
            ..EntryPatch::default()
        },
    )
    .unwrap();
    assert_eq!(cleared.rating, None);
    assert_eq!(cleared.grade, None);
    // Untouched fields survive.
    assert_eq!(cleared.notes.as_deref(), Some("second read"));
}

#[test]
fn renaming_an_entry_recomputes_its_sort_title() {
    let conn = fresh();
    let created = entries::create(&conn, &entry(MediaType::Movie, "The Thing")).unwrap();
    assert_eq!(created.sort_title, "thing");

    let renamed = entries::update(
        &conn,
        created.id,
        &EntryPatch {
            title: Some("A Thing".into()),
            ..EntryPatch::default()
        },
    )
    .unwrap();
    assert_eq!(renamed.title, "A Thing");
    assert_eq!(renamed.sort_title, "thing");
}

#[test]
fn only_shows_carry_a_category() {
    let conn = fresh();

    let mut anime = entry(MediaType::Show, "Frieren");
    anime.category = Some(ShowCategory::Anime);
    let show = entries::create(&conn, &anime).unwrap();
    assert_eq!(show.category, Some(ShowCategory::Anime));

    let mut movie = entry(MediaType::Movie, "Akira");
    movie.category = Some(ShowCategory::Anime);
    assert!(matches!(
        entries::create(&conn, &movie),
        Err(Error::Validation(_))
    ));
}

#[test]
fn dates_are_validated() {
    let conn = fresh();
    let created = entries::create(&conn, &entry(MediaType::Book, "Piranesi")).unwrap();

    let good = entries::update(
        &conn,
        created.id,
        &EntryPatch {
            started_on: Some(Some("2026-03-12".into())),
            finished_on: Some(Some("2026-03-20".into())),
            ..EntryPatch::default()
        },
    );
    assert!(good.is_ok());

    let bad = entries::update(
        &conn,
        created.id,
        &EntryPatch {
            finished_on: Some(Some("2026-02-30".into())),
            ..EntryPatch::default()
        },
    );
    assert!(matches!(bad, Err(Error::Validation(_))));
}

#[test]
fn soft_delete_hides_and_restore_brings_back() {
    let conn = fresh();
    let created = entries::create(&conn, &entry(MediaType::Game, "Celeste")).unwrap();

    entries::soft_delete(&conn, created.id).unwrap();
    assert!(
        entries::list(&conn, &EntryFilter::default())
            .unwrap()
            .is_empty()
    );

    let with_deleted = entries::list(
        &conn,
        &EntryFilter {
            include_deleted: Some(true),
            ..EntryFilter::default()
        },
    )
    .unwrap();
    assert_eq!(with_deleted.len(), 1);
    assert!(with_deleted[0].deleted_at.is_some());

    entries::restore(&conn, created.id).unwrap();
    let restored = entries::list(&conn, &EntryFilter::default()).unwrap();
    assert_eq!(restored.len(), 1);
    assert!(restored[0].deleted_at.is_none());
}

#[test]
fn missing_or_already_deleted_entries_report_not_found() {
    let conn = fresh();

    assert!(matches!(
        entries::get(&conn, 404),
        Err(Error::NotFound(404))
    ));
    assert!(matches!(
        entries::soft_delete(&conn, 404),
        Err(Error::NotFound(404))
    ));

    let created = entries::create(&conn, &entry(MediaType::Movie, "Arrival")).unwrap();
    entries::soft_delete(&conn, created.id).unwrap();
    assert!(matches!(
        entries::soft_delete(&conn, created.id),
        Err(Error::NotFound(_))
    ));

    // Restoring a trashed entry works once, then reports not found.
    entries::restore(&conn, created.id).unwrap();
    assert!(matches!(
        entries::restore(&conn, created.id),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn filters_narrow_the_result_set() {
    let conn = fresh();
    entries::create(&conn, &entry(MediaType::Game, "Hades")).unwrap();
    entries::create(&conn, &entry(MediaType::Book, "Piranesi")).unwrap();
    let movie = entries::create(&conn, &entry(MediaType::Movie, "Arrival")).unwrap();
    let mut anime = entry(MediaType::Show, "Frieren");
    anime.category = Some(ShowCategory::Anime);
    entries::create(&conn, &anime).unwrap();

    entries::update(
        &conn,
        movie.id,
        &EntryPatch {
            rating: Some(Some(10)),
            ..EntryPatch::default()
        },
    )
    .unwrap();

    let games = entries::list(
        &conn,
        &EntryFilter {
            media_type: Some(MediaType::Game),
            ..EntryFilter::default()
        },
    )
    .unwrap();
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].title, "Hades");

    let shows = entries::list(
        &conn,
        &EntryFilter {
            category: Some(ShowCategory::Anime),
            ..EntryFilter::default()
        },
    )
    .unwrap();
    assert_eq!(shows.len(), 1);
    assert_eq!(shows[0].title, "Frieren");

    let unrated = entries::list(
        &conn,
        &EntryFilter {
            grade: Some("none".into()),
            ..EntryFilter::default()
        },
    )
    .unwrap();
    assert_eq!(unrated.len(), 3);

    let perfect = entries::list(
        &conn,
        &EntryFilter {
            grade: Some("S".into()),
            ..EntryFilter::default()
        },
    )
    .unwrap();
    assert_eq!(perfect.len(), 1);
    assert_eq!(perfect[0].title, "Arrival");

    let searched = entries::list(
        &conn,
        &EntryFilter {
            search: Some("pir".into()),
            ..EntryFilter::default()
        },
    )
    .unwrap();
    assert_eq!(searched.len(), 1);
    assert_eq!(searched[0].title, "Piranesi");
}

#[test]
fn sorting_by_rating_puts_unrated_last() {
    let conn = fresh();
    let a = entries::create(&conn, &entry(MediaType::Movie, "A")).unwrap();
    let b = entries::create(&conn, &entry(MediaType::Movie, "B")).unwrap();
    entries::create(&conn, &entry(MediaType::Movie, "C")).unwrap();

    for (id, rating) in [(a.id, 7), (b.id, 10)] {
        entries::update(
            &conn,
            id,
            &EntryPatch {
                rating: Some(Some(rating)),
                ..EntryPatch::default()
            },
        )
        .unwrap();
    }

    let sorted = entries::list(
        &conn,
        &EntryFilter {
            sort: Some(EntrySort::Rating),
            descending: Some(true),
            ..EntryFilter::default()
        },
    )
    .unwrap();

    let titles: Vec<&str> = sorted.iter().map(|entry| entry.title.as_str()).collect();
    assert_eq!(titles, vec!["B", "A", "C"]);
}

#[test]
fn sorting_by_title_ignores_leading_articles() {
    let conn = fresh();
    for title in ["The Matrix", "Arrival", "A Clockwork Orange"] {
        entries::create(&conn, &entry(MediaType::Movie, title)).unwrap();
    }

    let sorted = entries::list(&conn, &EntryFilter::default()).unwrap();
    let titles: Vec<&str> = sorted.iter().map(|entry| entry.title.as_str()).collect();
    assert_eq!(titles, vec!["Arrival", "A Clockwork Orange", "The Matrix"]);
}

#[test]
fn progress_ratio_is_derived_from_total_units() {
    let conn = fresh();
    let book = entries::create(&conn, &entry(MediaType::Book, "Dune")).unwrap();

    let updated = entries::update(
        &conn,
        book.id,
        &EntryPatch {
            progress: Some(Some(240.0)),
            total_units: Some(Some(600.0)),
            progress_unit: Some(Some("pages".into())),
            ..EntryPatch::default()
        },
    )
    .unwrap();

    let ratio = updated.progress_ratio.expect("a ratio");
    assert!((ratio - 0.4).abs() < 1e-9);

    // Progress beyond the total is clamped, never above 1.
    let over = entries::update(
        &conn,
        book.id,
        &EntryPatch {
            progress: Some(Some(900.0)),
            ..EntryPatch::default()
        },
    )
    .unwrap();
    assert!((over.progress_ratio.expect("a ratio") - 1.0).abs() < 1e-9);
}

#[test]
fn a_shows_status_is_derived_from_its_seasons() {
    let conn = fresh();
    let mut anime = entry(MediaType::Show, "Frieren");
    anime.category = Some(ShowCategory::Anime);
    let created = entries::create(&conn, &anime).unwrap();

    // The initial status is set at creation time...
    assert_eq!(created.status, "not_watched");

    // ... but afterwards it belongs to the season rollup.
    let rejected = entries::update(
        &conn,
        created.id,
        &EntryPatch {
            status: Some("watched".into()),
            ..EntryPatch::default()
        },
    );
    assert!(matches!(rejected, Err(Error::Validation(_))));

    // Editing other fields is still fine.
    let renamed = entries::update(
        &conn,
        created.id,
        &EntryPatch {
            title: Some("Sousou no Frieren".into()),
            ..EntryPatch::default()
        },
    )
    .unwrap();
    assert_eq!(renamed.title, "Sousou no Frieren");
}

#[test]
fn deleting_an_entry_cascades_to_seasons_and_episodes() {
    let conn = fresh();
    let mut show = entry(MediaType::Show, "Severance");
    show.category = Some(ShowCategory::Tv);
    let created = entries::create(&conn, &show).unwrap();

    conn.execute(
        "INSERT INTO seasons (entry_id, number, title, status) VALUES (?1, 1, 'Season 1', 'not_watched')",
        [created.id],
    )
    .unwrap();
    let season_id = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO episodes (season_id, number, title, watched) VALUES (?1, 1, 'Good News About Hell', 1)",
        [season_id],
    )
    .unwrap();

    let fetched = entries::get(&conn, created.id).unwrap();
    assert_eq!(fetched.season_count, 1);
    assert_eq!(fetched.episode_count, 1);
    assert_eq!(fetched.episodes_watched, 1);

    entries::hard_delete(&conn, created.id).unwrap();

    let seasons: i64 = conn
        .query_row("SELECT COUNT(*) FROM seasons", [], |row| row.get(0))
        .unwrap();
    let episodes: i64 = conn
        .query_row("SELECT COUNT(*) FROM episodes", [], |row| row.get(0))
        .unwrap();
    assert_eq!(seasons, 0);
    assert_eq!(episodes, 0);
}

#[test]
fn counts_group_by_media_type_and_grade() {
    let conn = fresh();
    entries::create(&conn, &entry(MediaType::Game, "Hades")).unwrap();
    let movie = entries::create(&conn, &entry(MediaType::Movie, "Arrival")).unwrap();
    entries::update(
        &conn,
        movie.id,
        &EntryPatch {
            rating: Some(Some(10)),
            ..EntryPatch::default()
        },
    )
    .unwrap();

    let deleted = entries::create(&conn, &entry(MediaType::Book, "Piranesi")).unwrap();
    entries::soft_delete(&conn, deleted.id).unwrap();

    let EntryCounts {
        total,
        by_media_type,
        by_grade,
    } = entries::counts(&conn).unwrap();

    assert_eq!(total, 2);
    assert_eq!(by_media_type.get("game"), Some(&1));
    assert_eq!(by_media_type.get("movie"), Some(&1));
    assert_eq!(by_media_type.get("book"), None);
    assert_eq!(by_grade.get("S"), Some(&1));
    assert_eq!(by_grade.get("none"), Some(&1));
}
