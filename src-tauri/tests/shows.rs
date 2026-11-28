#![allow(clippy::unwrap_used, clippy::expect_used)]

//! Seasons, episodes and the entry status rollup.

use everytracker_lib::db::models::{EntryFilter, MediaType, NewEntry, ShowCategory};
use everytracker_lib::db::{entries, open_in_memory, shows};
use everytracker_lib::error::Error;
use rusqlite::Connection;

fn fresh() -> Connection {
    open_in_memory().expect("in-memory database")
}

fn show(conn: &Connection, title: &str) -> i64 {
    entries::create(
        conn,
        &NewEntry {
            media_type: MediaType::Show,
            category: Some(ShowCategory::Tv),
            title: title.to_string(),
            release_year: None,
            status: None,
            rating: None,
            notes: None,
        },
    )
    .expect("show")
    .id
}

fn status_of(conn: &Connection, entry_id: i64) -> String {
    entries::get(conn, entry_id).unwrap().status
}

#[test]
fn adding_a_season_creates_placeholder_episodes() {
    let conn = fresh();
    let id = show(&conn, "Severance");

    let season = shows::add_season(&conn, id, 1, Some("  The Work Is Mysterious "), 9).unwrap();

    assert_eq!(season.number, 1);
    assert_eq!(season.title.as_deref(), Some("The Work Is Mysterious"));
    assert_eq!(season.status, "not_watched");
    assert_eq!(season.episode_count, 9);
    assert_eq!(season.watched_count, 0);

    let episodes = shows::episodes(&conn, season.id).unwrap();
    assert_eq!(episodes.len(), 9);
    assert_eq!(episodes[0].number, 1);
    assert_eq!(episodes[8].number, 9);
    assert!(episodes.iter().all(|episode| !episode.watched));

    // The derived columns on the entry agree.
    let entry = entries::get(&conn, id).unwrap();
    assert_eq!(entry.season_count, 1);
    assert_eq!(entry.episode_count, 9);
    assert_eq!(entry.episodes_watched, 0);
    assert_eq!(entry.status, "not_watched");
}

#[test]
fn seasons_must_be_positive_and_unique() {
    let conn = fresh();
    let id = show(&conn, "Severance");

    assert!(matches!(
        shows::add_season(&conn, id, 0, None, 3),
        Err(Error::Validation(_))
    ));

    shows::add_season(&conn, id, 1, None, 3).unwrap();
    assert!(matches!(
        shows::add_season(&conn, id, 1, None, 3),
        Err(Error::Conflict(_))
    ));
}

#[test]
fn only_shows_have_seasons() {
    let conn = fresh();
    let movie = entries::create(
        &conn,
        &NewEntry {
            media_type: MediaType::Movie,
            category: None,
            title: "Arrival".into(),
            release_year: None,
            status: None,
            rating: None,
            notes: None,
        },
    )
    .unwrap();

    assert!(matches!(
        shows::add_season(&conn, movie.id, 1, None, 5),
        Err(Error::Validation(_))
    ));
}

#[test]
fn ticking_every_episode_watches_the_season_and_the_show() {
    let conn = fresh();
    let id = show(&conn, "Severance");
    let season = shows::add_season(&conn, id, 1, None, 3).unwrap();
    let episodes = shows::episodes(&conn, season.id).unwrap();

    shows::set_episode_watched(&conn, episodes[0].id, true).unwrap();
    let partial = shows::seasons(&conn, id).unwrap();
    assert_eq!(partial[0].status, "not_watched");
    assert_eq!(partial[0].watched_count, 1);
    assert_eq!(status_of(&conn, id), "not_watched");

    shows::set_episode_watched(&conn, episodes[1].id, true).unwrap();
    shows::set_episode_watched(&conn, episodes[2].id, true).unwrap();

    let complete = shows::seasons(&conn, id).unwrap();
    assert_eq!(complete[0].status, "watched");
    assert_eq!(complete[0].watched_count, 3);
    assert_eq!(status_of(&conn, id), "watched");
}

#[test]
fn unticking_an_episode_reopens_the_season() {
    let conn = fresh();
    let id = show(&conn, "Severance");
    let season = shows::add_season(&conn, id, 1, None, 2).unwrap();
    shows::set_season_watched(&conn, season.id, true).unwrap();
    assert_eq!(status_of(&conn, id), "watched");

    let episodes = shows::episodes(&conn, season.id).unwrap();
    shows::set_episode_watched(&conn, episodes[0].id, false).unwrap();

    assert_eq!(shows::seasons(&conn, id).unwrap()[0].status, "not_watched");
    assert_eq!(status_of(&conn, id), "not_watched");
}

#[test]
fn a_dropped_season_overrides_the_episode_counts() {
    let conn = fresh();
    let id = show(&conn, "Lost");
    let first = shows::add_season(&conn, id, 1, None, 2).unwrap();
    let second = shows::add_season(&conn, id, 2, None, 2).unwrap();

    shows::set_season_watched(&conn, first.id, true).unwrap();
    shows::set_season_status(&conn, second.id, "dropped").unwrap();
    assert_eq!(status_of(&conn, id), "dropped");

    // Ticking the dropped season's episodes does not quietly un-drop it.
    let episodes = shows::episodes(&conn, second.id).unwrap();
    for episode in episodes {
        shows::set_episode_watched(&conn, episode.id, true).unwrap();
    }
    let seasons = shows::seasons(&conn, id).unwrap();
    assert_eq!(seasons[1].status, "dropped");
    assert_eq!(status_of(&conn, id), "dropped");
}

#[test]
fn the_show_is_only_watched_when_every_season_is() {
    let conn = fresh();
    let id = show(&conn, "The Expanse");
    let first = shows::add_season(&conn, id, 1, None, 2).unwrap();
    let second = shows::add_season(&conn, id, 2, None, 2).unwrap();

    shows::set_season_watched(&conn, first.id, true).unwrap();
    assert_eq!(status_of(&conn, id), "not_watched");

    shows::set_season_watched(&conn, second.id, true).unwrap();
    assert_eq!(status_of(&conn, id), "watched");
}

#[test]
fn adding_episodes_reopens_a_watched_season() {
    let conn = fresh();
    let id = show(&conn, "Severance");
    let season = shows::add_season(&conn, id, 1, None, 2).unwrap();
    shows::set_season_watched(&conn, season.id, true).unwrap();
    assert_eq!(status_of(&conn, id), "watched");

    let episodes = shows::add_episodes(&conn, season.id, 2).unwrap();
    assert_eq!(episodes.len(), 4);
    assert_eq!(episodes[3].number, 4);

    assert_eq!(shows::seasons(&conn, id).unwrap()[0].status, "not_watched");
    assert_eq!(status_of(&conn, id), "not_watched");
}

#[test]
fn removing_a_season_recomputes_the_show_status() {
    let conn = fresh();
    let id = show(&conn, "Severance");
    let kept = shows::add_season(&conn, id, 1, None, 2).unwrap();
    let extra = shows::add_season(&conn, id, 2, None, 2).unwrap();

    shows::set_season_watched(&conn, kept.id, true).unwrap();
    assert_eq!(status_of(&conn, id), "not_watched");

    shows::remove_season(&conn, extra.id).unwrap();
    assert_eq!(status_of(&conn, id), "watched");

    // Episodes of the removed season went with it.
    let remaining: i64 = conn
        .query_row("SELECT COUNT(*) FROM episodes", [], |row| row.get(0))
        .unwrap();
    assert_eq!(remaining, 2);
}

#[test]
fn season_status_is_validated() {
    let conn = fresh();
    let id = show(&conn, "Severance");
    let season = shows::add_season(&conn, id, 1, None, 2).unwrap();

    assert!(matches!(
        shows::set_season_status(&conn, season.id, "watched_all"),
        Err(Error::Validation(_))
    ));
    // The entry's own allowlist stays untouched.
    assert_eq!(status_of(&conn, id), "not_watched");
}

#[test]
fn episode_titles_can_be_renamed() {
    let conn = fresh();
    let id = show(&conn, "Severance");
    let season = shows::add_season(&conn, id, 1, None, 1).unwrap();
    let episode = shows::episodes(&conn, season.id).unwrap()[0].id;

    let renamed = shows::rename_episode(&conn, episode, Some(" Good News About Hell ")).unwrap();
    assert_eq!(renamed.title.as_deref(), Some("Good News About Hell"));

    let cleared = shows::rename_episode(&conn, episode, None).unwrap();
    assert_eq!(cleared.title, None);
}

#[test]
fn deleting_a_show_removes_its_seasons_and_episodes() {
    let conn = fresh();
    let id = show(&conn, "Severance");
    let season = shows::add_season(&conn, id, 1, None, 3).unwrap();
    shows::set_season_watched(&conn, season.id, true).unwrap();

    entries::hard_delete(&conn, id).unwrap();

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
fn shows_appear_in_filters_by_status_after_rollup() {
    let conn = fresh();
    let id = show(&conn, "Severance");
    let season = shows::add_season(&conn, id, 1, None, 1).unwrap();
    shows::set_season_watched(&conn, season.id, true).unwrap();

    let watched = entries::list(
        &conn,
        &EntryFilter {
            media_type: Some(MediaType::Show),
            status: Some("watched".into()),
            ..EntryFilter::default()
        },
    )
    .unwrap();

    assert_eq!(watched.len(), 1);
    assert_eq!(watched[0].id, id);
    assert_eq!(watched[0].season_count, 1);
    assert_eq!(watched[0].episode_count, 1);
}
