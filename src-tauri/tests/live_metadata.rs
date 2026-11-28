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
