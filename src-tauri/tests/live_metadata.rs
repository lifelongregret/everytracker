#![allow(clippy::unwrap_used, clippy::expect_used)]

//! Live provider checks.
//!
//! `#[ignore]` on purpose: the suite must never depend on the network. Run them
//! by hand when a provider's payload may have changed:
//!
//! ```text
//! cargo test --manifest-path src-tauri/Cargo.toml --test live_metadata -- --ignored --nocapture
//! ```

use everytracker_lib::db::models::MediaType;
use everytracker_lib::metadata::Provider;
use everytracker_lib::metadata::ReqwestHttp;
use everytracker_lib::metadata::anilist::AniList;
use everytracker_lib::metadata::openlibrary::OpenLibrary;
use everytracker_lib::metadata::steam::Steam;

#[test]
#[ignore = "hits the network; run manually"]
fn open_library_still_answers_the_way_we_parse() {
    let http = ReqwestHttp::new().unwrap();

    let hits = OpenLibrary
        .search(&http, "piranesi", MediaType::Book, None)
        .unwrap();
    assert!(!hits.is_empty(), "no results");
    println!("openlibrary hit: {} ({:?})", hits[0].title, hits[0].year);

    let details = OpenLibrary
        .details(&http, &hits[0].external_id, MediaType::Book, None)
        .unwrap();
    println!(
        "openlibrary details: {} / year {:?} / {} credits / cover {:?}",
        details.title,
        details.release_year,
        details.credits.len(),
        details.cover_url.is_some()
    );
    assert!(!details.title.is_empty());
}

#[test]
#[ignore = "hits the network; run manually"]
fn steam_still_answers_the_way_we_parse() {
    let http = ReqwestHttp::new().unwrap();

    let hits = Steam.search(&http, "hades", MediaType::Game, None).unwrap();
    assert!(!hits.is_empty(), "no results");

    let details = Steam
        .details(&http, "1145360", MediaType::Game, None)
        .unwrap();
    println!(
        "steam details: {} / year {:?} / {} credits / cover {:?}",
        details.title,
        details.release_year,
        details.credits.len(),
        details.cover_url.is_some()
    );

    assert_eq!(details.title, "Hades");
    assert!(
        details
            .credits
            .iter()
            .any(|credit| credit.role == "Developer")
    );
}

#[test]
#[ignore = "hits the network; run manually"]
fn anilist_still_answers_the_way_we_parse() {
    let http = ReqwestHttp::new().unwrap();
    let hits = AniList
        .search(&http, "frieren", MediaType::Show, None)
        .unwrap();
    assert!(!hits.is_empty(), "no results");

    let details = AniList
        .details(&http, &hits[0].external_id, MediaType::Show, None)
        .unwrap();
    println!(
        "anilist details: {} / {} seasons / first season {} episodes",
        details.title,
        details.seasons.len(),
        details
            .seasons
            .first()
            .map(|season| season.episodes.len())
            .unwrap_or(0)
    );
    assert!(!details.title.is_empty());
    assert!(details.cover_url.is_some());
}

#[test]
#[ignore = "hits the network; run manually"]
fn suggestions_come_back_for_every_type_that_has_a_keyless_provider() {
    use everytracker_lib::metadata::suggest;

    let http = ReqwestHttp::new().unwrap();

    let games = suggest(&http, MediaType::Game, "hades", 12);
    println!(
        "games: {:?}",
        games
            .iter()
            .map(|hit| hit.title.as_str())
            .collect::<Vec<_>>()
    );
    assert!(!games.is_empty());
    assert!(games.iter().all(|hit| hit.provider == "steam"));

    let books = suggest(&http, MediaType::Book, "piranesi", 12);
    println!(
        "books: {:?}",
        books
            .iter()
            .map(|hit| hit.title.as_str())
            .collect::<Vec<_>>()
    );
    assert!(!books.is_empty());

    let shows = suggest(&http, MediaType::Show, "frieren", 12);
    println!(
        "shows: {:?}",
        shows
            .iter()
            .map(|hit| hit.title.as_str())
            .collect::<Vec<_>>()
    );
    assert!(!shows.is_empty());

    // Two characters is the floor; one is not worth a request.
    assert!(suggest(&http, MediaType::Game, "h", 12).is_empty());
}

#[test]
#[ignore = "reads the Steam installation on this machine"]
fn the_local_steam_scan_finds_games_and_play_time() {
    let roots = everytracker_lib::steam_auth::steam_roots();
    println!("steam roots: {roots:?}");

    let games = everytracker_lib::steam_auth::installed_games();
    println!("{} games found", games.len());
    for game in games.iter().take(8) {
        println!("  {} — {} min", game.title, game.playtime_minutes);
    }

    if !roots.is_empty() {
        assert!(
            !games.is_empty(),
            "Steam is installed but no manifests were read"
        );
        assert!(games.iter().all(|game| !game.title.trim().is_empty()));
    }
}

#[test]
#[ignore = "hits the network; run manually"]
fn steam_names_come_from_the_store() {
    // GetAppList is gone (404), so names are fetched per id and cached.
    let dir = std::env::temp_dir().join("everytracker-names-live.json");
    let _ = std::fs::remove_file(&dir);

    let names =
        everytracker_lib::steam_session::names_for_ids(&[570, 1145360, 228980], &dir).unwrap();
    println!("names: {names:?}");

    assert_eq!(names.get(&570).map(String::as_str), Some("Dota 2"));
    assert_eq!(names.get(&1145360).map(String::as_str), Some("Hades"));

    let _ = std::fs::remove_file(&dir);
}
