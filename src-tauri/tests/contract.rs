#![allow(clippy::unwrap_used, clippy::expect_used)]

//! Pins the IPC contract shared with `src/lib/types.ts`.
//!
//! If a field is added, renamed or removed in `db/models.rs`, this test fails
//! until `contract/entry-keys.json` and the TypeScript type are updated too.

use everytracker_lib::db::models::{Entry, MediaType, ShowCategory};
use everytracker_lib::db::shows::{Episode, Season};
use everytracker_lib::error::Error;

fn sample_season() -> Season {
    Season {
        id: 1,
        entry_id: 1,
        number: 1,
        title: Some("Season 1".into()),
        status: "not_watched".into(),
        episode_count: 9,
        watched_count: 0,
    }
}

fn sample_episode() -> Episode {
    Episode {
        id: 1,
        season_id: 1,
        number: 1,
        title: Some("Good News About Hell".into()),
        air_date: Some("2022-02-18".into()),
        watched: false,
    }
}

fn keys_of<T: serde::Serialize>(value: &T) -> Vec<String> {
    let json = serde_json::to_value(value).unwrap();
    let mut keys: Vec<String> = json
        .as_object()
        .expect("an object")
        .keys()
        .cloned()
        .collect();
    keys.sort();
    keys
}

#[test]
fn season_keys_match_the_frontend_contract() {
    let expected: Vec<String> =
        serde_json::from_str(include_str!("../../contract/season-keys.json")).unwrap();
    assert_eq!(
        keys_of(&sample_season()),
        expected,
        "keep contract/season-keys.json and src/lib/types.ts in sync with db/shows.rs"
    );
}

#[test]
fn episode_keys_match_the_frontend_contract() {
    let expected: Vec<String> =
        serde_json::from_str(include_str!("../../contract/episode-keys.json")).unwrap();
    assert_eq!(
        keys_of(&sample_episode()),
        expected,
        "keep contract/episode-keys.json and src/lib/types.ts in sync with db/shows.rs"
    );
}

fn sample_entry() -> Entry {
    Entry {
        id: 1,
        media_type: MediaType::Show,
        category: Some(ShowCategory::Anime),
        title: "Frieren".into(),
        sort_title: "frieren".into(),
        original_title: Some("Sousou no Frieren".into()),
        release_year: Some(2023),
        description: None,
        cover_path: None,
        status: "not_watched".into(),
        rating: Some(10),
        progress: None,
        progress_unit: Some("episodes".into()),
        total_units: Some(28.0),
        runtime_minutes: Some(24),
        started_on: None,
        finished_on: None,
        notes: None,
        created_at: "2026-11-28T00:00:00Z".into(),
        updated_at: "2026-11-28T00:00:00Z".into(),
        deleted_at: None,
        grade: Some("S".into()),
        season_count: 1,
        episode_count: 28,
        episodes_watched: 0,
        progress_ratio: None,
    }
}

#[test]
fn entry_keys_match_the_frontend_contract() {
    let value = serde_json::to_value(sample_entry()).unwrap();
    let mut keys: Vec<String> = value
        .as_object()
        .expect("an object")
        .keys()
        .cloned()
        .collect();
    keys.sort();

    let expected: Vec<String> =
        serde_json::from_str(include_str!("../../contract/entry-keys.json")).unwrap();

    assert_eq!(
        keys, expected,
        "keep contract/entry-keys.json and src/lib/types.ts in sync with db/models.rs"
    );
}

#[test]
fn entry_fields_are_camel_case() {
    let value = serde_json::to_value(sample_entry()).unwrap();
    for key in [
        "mediaType",
        "releaseYear",
        "sortTitle",
        "progressUnit",
        "episodesWatched",
    ] {
        assert!(value.get(key).is_some(), "missing camelCase field {key}");
    }
    assert!(value.get("media_type").is_none());
}

#[test]
fn enum_values_match_the_typescript_unions() {
    let media_types: Vec<String> = MediaType::ALL
        .iter()
        .map(|media_type| {
            serde_json::to_string(media_type)
                .unwrap()
                .trim_matches('"')
                .to_string()
        })
        .collect();
    assert_eq!(media_types, vec!["game", "book", "movie", "show"]);

    assert_eq!(
        serde_json::to_string(&ShowCategory::Anime).unwrap(),
        "\"anime\""
    );
    assert_eq!(serde_json::to_string(&ShowCategory::Tv).unwrap(), "\"tv\"");
}

/// Every command the frontend may invoke must exist here, and every command here
/// must be declared to the frontend. A typo in an `invoke` name is otherwise a
/// runtime error that only appears when that screen is opened.
#[test]
fn command_names_match_the_frontend_contract() {
    let source = include_str!("../src/commands.rs");
    let expected: Vec<String> =
        serde_json::from_str(include_str!("../../contract/commands.json")).unwrap();

    for name in &expected {
        assert!(
            source.contains(&format!("pub fn {name}("))
                || source.contains(&format!("pub async fn {name}(")),
            "`{name}` is listed in contract/commands.json but not defined in commands.rs"
        );
    }

    let defined: Vec<String> = source
        .lines()
        .filter_map(|line| {
            // Commands that open a native dialog are `async` so the dialog can run
            // off the main thread; both forms are commands.
            line.strip_prefix("pub fn ")
                .or_else(|| line.strip_prefix("pub async fn "))
        })
        .filter_map(|rest| rest.split('(').next())
        .map(str::to_string)
        .collect();

    for name in &defined {
        assert!(
            expected.contains(name),
            "`{name}` is defined in commands.rs but missing from contract/commands.json"
        );
    }
}

#[test]
fn errors_serialize_as_code_message_detail() {
    let value = serde_json::to_value(Error::Validation("a title is required".into())).unwrap();
    let object = value.as_object().expect("an object");

    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(keys, vec!["code", "detail", "message"]);
    assert_eq!(object["code"], "validation");
    assert!(
        object["message"]
            .as_str()
            .unwrap()
            .contains("a title is required")
    );

    let not_found = serde_json::to_value(Error::NotFound(7)).unwrap();
    assert_eq!(not_found["code"], "not_found");
    assert!(not_found["message"].as_str().unwrap().contains('7'));
}
