#![allow(clippy::unwrap_used, clippy::expect_used)]

//! Tags, credits and provider links against a real (in-memory) database.

use everytracker_lib::db::credits::{self, NewCredit};
use everytracker_lib::db::external_ids;
use everytracker_lib::db::models::{MediaType, NewEntry};
use everytracker_lib::db::{entries, open_in_memory, tags};
use everytracker_lib::error::Error;
use rusqlite::Connection;

fn fresh() -> Connection {
    open_in_memory().expect("in-memory database")
}

fn create(conn: &Connection, media_type: MediaType, title: &str) -> i64 {
    entries::create(
        conn,
        &NewEntry {
            media_type,
            category: None,
            title: title.to_string(),
            release_year: None,
            status: None,
            rating: None,
            notes: None,
        },
    )
    .expect("entry")
    .id
}

// ---------------------------------------------------------------- tags

#[test]
fn attaching_a_tag_creates_it_once_and_ignores_case() {
    let conn = fresh();
    let id = create(&conn, MediaType::Book, "Piranesi");

    let first = tags::attach(&conn, id, "  favourites ").unwrap();
    assert_eq!(first.name, "favourites");

    // The same tag in a different case must not create a second row.
    let second = tags::attach(&conn, id, "Favourites").unwrap();
    assert_eq!(second.id, first.id);
    assert_eq!(second.name, "favourites");

    let attached = tags::for_entry(&conn, id).unwrap();
    assert_eq!(attached.len(), 1);
    assert_eq!(attached[0].name, "favourites");
}

#[test]
fn tags_are_ordered_and_counted() {
    let conn = fresh();
    let a = create(&conn, MediaType::Book, "Piranesi");
    let b = create(&conn, MediaType::Game, "Hades");

    tags::attach(&conn, a, "zebra").unwrap();
    tags::attach(&conn, a, "alpha").unwrap();
    tags::attach(&conn, b, "alpha").unwrap();

    let names: Vec<String> = tags::for_entry(&conn, a)
        .unwrap()
        .into_iter()
        .map(|tag| tag.name)
        .collect();
    assert_eq!(names, vec!["alpha", "zebra"]);

    let counts = tags::all_with_counts(&conn).unwrap();
    assert_eq!(counts.len(), 2);
    assert_eq!(counts[0].name, "alpha");
    assert_eq!(counts[0].entry_count, 2);
    assert_eq!(counts[1].name, "zebra");
    assert_eq!(counts[1].entry_count, 1);
}

#[test]
fn deleted_entries_do_not_count_towards_tags() {
    let conn = fresh();
    let id = create(&conn, MediaType::Book, "Piranesi");
    tags::attach(&conn, id, "shelf").unwrap();

    entries::soft_delete(&conn, id).unwrap();

    assert!(tags::all_with_counts(&conn).unwrap().is_empty());
    // The link survives, so restoring the entry restores its tags.
    assert_eq!(tags::for_entry(&conn, id).unwrap().len(), 1);

    entries::restore(&conn, id).unwrap();
    assert_eq!(tags::all_with_counts(&conn).unwrap().len(), 1);
}

#[test]
fn detaching_removes_the_link_but_keeps_the_tag() {
    let conn = fresh();
    let a = create(&conn, MediaType::Movie, "Arrival");
    let b = create(&conn, MediaType::Movie, "Solaris");
    tags::attach(&conn, a, "slow").unwrap();
    tags::attach(&conn, b, "slow").unwrap();

    tags::detach(&conn, a, "slow").unwrap();
    assert!(tags::for_entry(&conn, a).unwrap().is_empty());
    assert_eq!(tags::for_entry(&conn, b).unwrap().len(), 1);

    // Detaching something that is not attached is a validation error, not a panic.
    assert!(matches!(
        tags::detach(&conn, a, "slow"),
        Err(Error::Validation(_))
    ));
}

#[test]
fn replacing_tags_settles_on_the_submitted_set() {
    let conn = fresh();
    let id = create(&conn, MediaType::Book, "Dune");

    tags::set_for_entry(&conn, id, &["classic".into(), "sf".into()]).unwrap();
    tags::attach(&conn, id, "temporary").unwrap();

    let result = tags::set_for_entry(&conn, id, &["sf".into(), "desert".into()]).unwrap();
    let names: Vec<String> = result.into_iter().map(|tag| tag.name).collect();
    assert_eq!(names, vec!["desert", "sf"]);
}

#[test]
fn blank_tags_are_rejected() {
    let conn = fresh();
    let id = create(&conn, MediaType::Book, "Dune");

    assert!(matches!(
        tags::attach(&conn, id, "   "),
        Err(Error::Validation(_))
    ));
    assert!(matches!(
        tags::attach(&conn, 999, "orphan"),
        Err(Error::NotFound(999))
    ));
}

// ------------------------------------------------------------- credits

#[test]
fn credits_are_replaced_in_submitted_order() {
    let conn = fresh();
    let id = create(&conn, MediaType::Book, "Piranesi");

    credits::replace_for_entry(
        &conn,
        id,
        &[
            NewCredit {
                role: "Author".into(),
                name: " Susanna Clarke ".into(),
            },
            NewCredit {
                role: "Publisher".into(),
                name: "Bloomsbury".into(),
            },
        ],
    )
    .unwrap();

    let stored = credits::for_entry(&conn, id).unwrap();
    assert_eq!(stored.len(), 2);
    assert_eq!(stored[0].role, "Author");
    assert_eq!(stored[0].name, "Susanna Clarke");
    assert_eq!(stored[0].position, 0);
    assert_eq!(stored[1].position, 1);

    // Replacing removes the previous set entirely.
    let replaced = credits::replace_for_entry(
        &conn,
        id,
        &[NewCredit {
            role: "Director".into(),
            name: "Denis Villeneuve".into(),
        }],
    )
    .unwrap();
    assert_eq!(replaced.len(), 1);
    assert_eq!(replaced[0].name, "Denis Villeneuve");
}

#[test]
fn incomplete_credits_are_rejected_without_writing() {
    let conn = fresh();
    let id = create(&conn, MediaType::Movie, "Arrival");

    let bad = credits::replace_for_entry(
        &conn,
        id,
        &[
            NewCredit {
                role: "Director".into(),
                name: "Denis Villeneuve".into(),
            },
            NewCredit {
                role: "  ".into(),
                name: "Nobody".into(),
            },
        ],
    );
    assert!(matches!(bad, Err(Error::Validation(_))));

    // Nothing was written, not even the valid first credit.
    assert!(credits::for_entry(&conn, id).unwrap().is_empty());
}

// -------------------------------------------------------- external ids

#[test]
fn provider_links_are_unique_across_entries() {
    let conn = fresh();
    let first = create(&conn, MediaType::Game, "Hades");
    let second = create(&conn, MediaType::Game, "Hades II");

    external_ids::link(&conn, first, "steam", "1145360").unwrap();

    // Linking the same entry again is a no-op, not an error.
    external_ids::link(&conn, first, "steam", "1145360").unwrap();
    assert_eq!(external_ids::for_entry(&conn, first).unwrap().len(), 1);

    // A different entry cannot steal the identity.
    let stolen = external_ids::link(&conn, second, "steam", "1145360");
    assert!(matches!(stolen, Err(Error::Conflict(_))));

    // ... and the guard reports which entry owns it.
    assert_eq!(
        external_ids::owner_of(&conn, "steam", "1145360").unwrap(),
        Some(first)
    );
}

#[test]
fn provider_links_can_be_looked_up_and_removed() {
    let conn = fresh();
    let id = create(&conn, MediaType::Show, "Severance");
    external_ids::link(&conn, id, "tmdb", "95396").unwrap();

    let found = external_ids::find_entry(&conn, "tmdb", "95396").unwrap();
    assert_eq!(found.map(|entry| entry.id), Some(id));
    assert!(
        external_ids::find_entry(&conn, "tmdb", "1")
            .unwrap()
            .is_none()
    );

    external_ids::unlink(&conn, id, "tmdb", "95396").unwrap();
    assert!(external_ids::for_entry(&conn, id).unwrap().is_empty());
    assert!(matches!(
        external_ids::unlink(&conn, id, "tmdb", "95396"),
        Err(Error::Validation(_))
    ));
}

#[test]
fn deleting_an_entry_releases_its_provider_links() {
    let conn = fresh();
    let id = create(&conn, MediaType::Game, "Celeste");
    external_ids::link(&conn, id, "steam", "504230").unwrap();

    entries::hard_delete(&conn, id).unwrap();

    assert!(
        external_ids::owner_of(&conn, "steam", "504230")
            .unwrap()
            .is_none()
    );
}
