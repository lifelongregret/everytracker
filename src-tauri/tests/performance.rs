//! A manual performance check, not part of the normal suite.
//!
//! Run with `cargo test --test performance -- --ignored --nocapture` to see how
//! long the library queries take on a seeded database. It seeds 2,000 entries
//! with shows carrying seasons and episodes, which is far larger than a real
//! library and therefore a useful ceiling.

#![allow(clippy::unwrap_used)]

use std::time::Instant;

use everytracker_lib::db::{self, entries, models::EntryFilter, models::EntrySort};

#[test]
#[ignore = "manual performance check"]
fn the_library_queries_stay_fast_on_a_large_database() {
    let conn = db::open_in_memory().unwrap();
    seed(&conn, 2000, 200);

    for (label, filter) in [
        ("all, by title", EntryFilter::default()),
        (
            "all, by rating",
            EntryFilter {
                sort: Some(EntrySort::Rating),
                descending: Some(true),
                ..EntryFilter::default()
            },
        ),
        (
            "all, by time added",
            EntryFilter {
                sort: Some(EntrySort::Created),
                ..EntryFilter::default()
            },
        ),
        (
            "games only",
            EntryFilter {
                media_type: Some(everytracker_lib::db::models::MediaType::Game),
                ..EntryFilter::default()
            },
        ),
        (
            "search 'show'",
            EntryFilter {
                search: Some("show".into()),
                ..EntryFilter::default()
            },
        ),
    ] {
        let start = Instant::now();
        let rows = entries::list(&conn, &filter).unwrap();
        println!("{label}: {} rows in {:?}", rows.len(), start.elapsed());
    }

    let start = Instant::now();
    let counts = entries::counts(&conn).unwrap();
    println!("counts in {:?}: {:?}", start.elapsed(), counts);

    // Where the time actually goes: the view itself vs turning rows into structs.
    let start = Instant::now();
    let _: i64 = conn
        .query_row("SELECT COUNT(*) FROM v_entries", [], |row| row.get(0))
        .unwrap();
    println!("view count in {:?}", start.elapsed());

    let start = Instant::now();
    let _: i64 = conn
        .query_row("SELECT COUNT(*) FROM entries", [], |row| row.get(0))
        .unwrap();
    println!("table count in {:?}", start.elapsed());

    let start = Instant::now();
    let _: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM v_entries WHERE media_type = 'game'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    println!("view count filtered in {:?}", start.elapsed());

    // The same view, but only ten rows: an aggregating view pays for every
    // group, while a correlated-subquery view pays per returned row.
    let start = Instant::now();
    let _: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM v_entries WHERE id BETWEEN 1 AND 10",
            [],
            |row| row.get(0),
        )
        .unwrap();
    println!("view count of 10 rows in {:?}", start.elapsed());
}

fn seed(conn: &rusqlite::Connection, total: usize, shows: usize) {
    let tx = conn.unchecked_transaction().unwrap();
    for index in 0..total {
        let is_show = index < shows;
        tx.execute(
            "INSERT INTO entries (media_type, category, title, sort_title, release_year, status,
                                  rating, progress, progress_unit, total_units, finished_on,
                                  created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            rusqlite::params![
                if is_show { "show" } else { "game" },
                if is_show { Some("tv") } else { None },
                format!("Entry {index}"),
                format!("entry {index:05}"),
                1990 + (index % 35) as i64,
                match (index % 3 == 0, is_show) {
                    (true, true) => "watched",
                    (true, false) => "finished",
                    (false, true) => "not_watched",
                    (false, false) => "not_played",
                },
                if index % 4 == 0 {
                    Some((index % 10 + 1) as i64)
                } else {
                    None
                },
                0,
                "hours",
                0,
                if index % 3 == 0 {
                    Some("2026-01-01")
                } else {
                    None
                },
                "2026-01-01T00:00:00Z",
                "2026-01-01T00:00:00Z",
            ],
        )
        .unwrap();

        if !is_show {
            continue;
        }

        let entry_id = tx.last_insert_rowid();
        for season_index in 0..3 {
            tx.execute(
                "INSERT INTO seasons (entry_id, number, title, status) VALUES (?, ?, ?, 'watched')",
                rusqlite::params![
                    entry_id,
                    season_index + 1,
                    format!("Season {}", season_index + 1)
                ],
            )
            .unwrap();
            let season_id = tx.last_insert_rowid();
            for episode_index in 0..12 {
                tx.execute(
                    "INSERT INTO episodes (season_id, number, title, watched) VALUES (?, ?, ?, ?)",
                    rusqlite::params![
                        season_id,
                        episode_index + 1,
                        format!("Episode {}", episode_index + 1),
                        i32::from(episode_index % 2 == 0)
                    ],
                )
                .unwrap();
            }
        }
    }
    tx.commit().unwrap();
}
