#![allow(clippy::unwrap_used, clippy::expect_used)]

//! Custom field definitions, values and sorting.

use everytracker_lib::db::custom_fields::{self, FieldInput, FieldKind, FieldValue};
use everytracker_lib::db::models::{EntryFilter, EntrySort, MediaType, NewEntry};
use everytracker_lib::db::{entries, open_in_memory};
use everytracker_lib::error::Error;
use rusqlite::Connection;

fn fresh() -> Connection {
    open_in_memory().expect("in-memory database")
}

fn input(label: &str, kind: FieldKind) -> FieldInput {
    FieldInput {
        label: label.to_string(),
        key: None,
        kind,
        applies_to: None,
        unit: None,
        options: Vec::new(),
    }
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
    .unwrap()
    .id
}

fn value(key: &str, raw: Option<&str>) -> FieldValue {
    FieldValue {
        key: key.to_string(),
        value: raw.map(str::to_string),
    }
}

#[test]
fn a_field_key_is_generated_from_the_label() {
    let conn = fresh();
    let field = custom_fields::create_field(&conn, &input("Lent to", FieldKind::Text)).unwrap();

    assert_eq!(field.key, "lent_to");
    assert_eq!(field.label, "Lent to");
    assert_eq!(field.applies_to, "*");
    assert_eq!(field.position, 0);
}

#[test]
fn keys_are_validated_and_unique() {
    let conn = fresh();
    custom_fields::create_field(&conn, &input("Lent to", FieldKind::Text)).unwrap();

    let duplicate = custom_fields::create_field(&conn, &input("Lent to", FieldKind::Text));
    assert!(matches!(duplicate, Err(Error::Conflict(_))));

    let mut bad = input("Bad", FieldKind::Text);
    bad.key = Some("Not_A_Key".into());
    assert!(matches!(
        custom_fields::create_field(&conn, &bad),
        Err(Error::Validation(_))
    ));
}

#[test]
fn a_list_field_needs_options() {
    let conn = fresh();
    let error = custom_fields::create_field(&conn, &input("Condition", FieldKind::Select));
    assert!(matches!(error, Err(Error::Validation(_))));

    let mut with_options = input("Condition", FieldKind::Select);
    with_options.options = vec!["  Owned ".into(), "Loaned".into(), "  ".into()];
    let field = custom_fields::create_field(&conn, &with_options).unwrap();
    assert_eq!(field.options, vec!["Owned", "Loaned"]);
}

#[test]
fn every_kind_round_trips_a_value() {
    let conn = fresh();
    let book = create(&conn, MediaType::Book, "Piranesi");

    let text = custom_fields::create_field(&conn, &input("Where", FieldKind::Text)).unwrap();
    let number =
        custom_fields::create_field(&conn, &input("Pages read", FieldKind::Number)).unwrap();
    let date = custom_fields::create_field(&conn, &input("Lent on", FieldKind::Date)).unwrap();
    let flag = custom_fields::create_field(&conn, &input("Signed", FieldKind::Boolean)).unwrap();
    let link = custom_fields::create_field(&conn, &input("Review", FieldKind::Url)).unwrap();
    let mut list = input("Condition", FieldKind::Select);
    list.options = vec!["Fine".into(), "Worn".into()];
    let select = custom_fields::create_field(&conn, &list).unwrap();

    custom_fields::set_values(
        &conn,
        book,
        &[
            value(&text.key, Some("shelf 3")),
            value(&number.key, Some("240")),
            value(&date.key, Some("2026-03-12")),
            value(&flag.key, Some("true")),
            value(&link.key, Some("https://example.com/review")),
            value(&select.key, Some("Fine")),
        ],
    )
    .unwrap();

    let stored = custom_fields::values_for_entry(&conn, book).unwrap();
    assert_eq!(stored.len(), 6);
    assert_eq!(stored[0].value.as_deref(), Some("shelf 3"));
    assert_eq!(stored[1].value.as_deref(), Some("240"));
    assert_eq!(stored[2].value.as_deref(), Some("2026-03-12"));
    assert_eq!(stored[3].value.as_deref(), Some("true"));
    assert_eq!(
        stored[4].value.as_deref(),
        Some("https://example.com/review")
    );
    assert_eq!(stored[5].value.as_deref(), Some("Fine"));
}

#[test]
fn bad_values_are_rejected_with_a_useful_message() {
    let conn = fresh();
    let book = create(&conn, MediaType::Book, "Piranesi");

    let number =
        custom_fields::create_field(&conn, &input("Pages read", FieldKind::Number)).unwrap();
    let date = custom_fields::create_field(&conn, &input("Lent on", FieldKind::Date)).unwrap();
    let link = custom_fields::create_field(&conn, &input("Review", FieldKind::Url)).unwrap();
    let mut list = input("Condition", FieldKind::Select);
    list.options = vec!["Fine".into()];
    let select = custom_fields::create_field(&conn, &list).unwrap();

    for (key, raw) in [
        (number.key.as_str(), "lots"),
        (date.key.as_str(), "2026-02-30"),
        (link.key.as_str(), "example.com"),
        (select.key.as_str(), "Shattered"),
    ] {
        let error = custom_fields::set_values(&conn, book, &[value(key, Some(raw))]).unwrap_err();
        assert!(
            matches!(error, Error::Validation(_)),
            "{raw} should be rejected"
        );
    }
}

#[test]
fn an_empty_value_clears_the_field() {
    let conn = fresh();
    let book = create(&conn, MediaType::Book, "Piranesi");
    let field = custom_fields::create_field(&conn, &input("Where", FieldKind::Text)).unwrap();

    custom_fields::set_values(&conn, book, &[value(&field.key, Some("shelf 3"))]).unwrap();
    assert_eq!(
        custom_fields::values_for_entry(&conn, book).unwrap().len(),
        1
    );

    custom_fields::set_values(&conn, book, &[value(&field.key, None)]).unwrap();
    assert!(
        custom_fields::values_for_entry(&conn, book)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_field_only_accepts_values_from_its_media_type() {
    let conn = fresh();
    let book = create(&conn, MediaType::Book, "Piranesi");
    let movie = create(&conn, MediaType::Movie, "Arrival");

    let mut scoped = input("Lent to", FieldKind::Text);
    scoped.applies_to = Some("book".into());
    let field = custom_fields::create_field(&conn, &scoped).unwrap();

    custom_fields::set_values(&conn, book, &[value(&field.key, Some("Ana"))]).unwrap();
    // Ignored for a movie rather than failing the whole save.
    custom_fields::set_values(&conn, movie, &[value(&field.key, Some("Sam"))]).unwrap();

    assert_eq!(
        custom_fields::values_for_entry(&conn, book).unwrap().len(),
        1
    );
    assert!(
        custom_fields::values_for_entry(&conn, movie)
            .unwrap()
            .is_empty()
    );

    assert_eq!(
        custom_fields::fields_for(&conn, MediaType::Book)
            .unwrap()
            .len(),
        1
    );
    assert!(
        custom_fields::fields_for(&conn, MediaType::Movie)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn entries_sort_by_a_custom_field_with_missing_values_last() {
    let conn = fresh();
    let first = create(&conn, MediaType::Book, "Alpha");
    let second = create(&conn, MediaType::Book, "Beta");
    let third = create(&conn, MediaType::Book, "Gamma");

    let field =
        custom_fields::create_field(&conn, &input("Pages read", FieldKind::Number)).unwrap();
    custom_fields::set_values(&conn, first, &[value(&field.key, Some("300"))]).unwrap();
    custom_fields::set_values(&conn, second, &[value(&field.key, Some("120"))]).unwrap();
    // third gets no value

    let sorted = entries::list(
        &conn,
        &EntryFilter {
            sort: Some(EntrySort::Custom),
            custom_field: Some(field.key.clone()),
            ..EntryFilter::default()
        },
    )
    .unwrap();

    let titles: Vec<&str> = sorted.iter().map(|entry| entry.title.as_str()).collect();
    assert_eq!(titles, vec!["Beta", "Alpha", "Gamma"]);

    let reversed = entries::list(
        &conn,
        &EntryFilter {
            sort: Some(EntrySort::Custom),
            custom_field: Some(field.key.clone()),
            descending: Some(true),
            ..EntryFilter::default()
        },
    )
    .unwrap();
    let titles: Vec<&str> = reversed.iter().map(|entry| entry.title.as_str()).collect();
    // Unrated-style missing values stay last in both directions.
    assert_eq!(titles, vec!["Alpha", "Beta", "Gamma"]);

    // A date field sorts chronologically.
    let date = custom_fields::create_field(&conn, &input("Lent on", FieldKind::Date)).unwrap();
    custom_fields::set_values(&conn, third, &[value(&date.key, Some("2026-01-05"))]).unwrap();
    custom_fields::set_values(&conn, first, &[value(&date.key, Some("2025-12-31"))]).unwrap();
    let by_date = entries::list(
        &conn,
        &EntryFilter {
            sort: Some(EntrySort::Custom),
            custom_field: Some(date.key),
            ..EntryFilter::default()
        },
    )
    .unwrap();
    assert_eq!(by_date[0].title, "Alpha");
    assert_eq!(by_date[1].title, "Gamma");
}

#[test]
fn sorting_by_an_unknown_field_is_a_validation_error() {
    let conn = fresh();
    let error = entries::list(
        &conn,
        &EntryFilter {
            sort: Some(EntrySort::Custom),
            custom_field: Some("nope".into()),
            ..EntryFilter::default()
        },
    )
    .unwrap_err();
    assert!(matches!(error, Error::Validation(_)));
}

#[test]
fn deleting_a_field_deletes_its_values() {
    let conn = fresh();
    let book = create(&conn, MediaType::Book, "Piranesi");
    let field = custom_fields::create_field(&conn, &input("Where", FieldKind::Text)).unwrap();
    custom_fields::set_values(&conn, book, &[value(&field.key, Some("shelf 3"))]).unwrap();

    custom_fields::delete_field(&conn, field.id).unwrap();

    let remaining: i64 = conn
        .query_row("SELECT COUNT(*) FROM entry_custom_values", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(remaining, 0);
}

#[test]
fn reordering_changes_the_display_order() {
    let conn = fresh();
    let first = custom_fields::create_field(&conn, &input("First", FieldKind::Text)).unwrap();
    let second = custom_fields::create_field(&conn, &input("Second", FieldKind::Text)).unwrap();

    custom_fields::reorder(&conn, &[second.id, first.id]).unwrap();

    let listed = custom_fields::list_fields(&conn).unwrap();
    assert_eq!(listed[0].key, "second");
    assert_eq!(listed[1].key, "first");
}

#[test]
fn updating_a_definition_keeps_the_key() {
    let conn = fresh();
    let field = custom_fields::create_field(&conn, &input("Lent to", FieldKind::Text)).unwrap();

    let mut renamed = input("On loan to", FieldKind::Text);
    renamed.key = Some("something_else".into());
    let updated = custom_fields::update_field(&conn, field.id, &renamed).unwrap();

    assert_eq!(updated.label, "On loan to");
    // The key is what exports and values are addressed by, so it stays put.
    assert_eq!(updated.key, "lent_to");
}
