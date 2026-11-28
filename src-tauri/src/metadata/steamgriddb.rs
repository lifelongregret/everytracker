//! SteamGridDB: cover art for games.
//!
//! Steam's own header images are 460×215, which looks wrong on a 2:3 card. This
//! asks SteamGridDB for a portrait grid instead. It is artwork only — no
//! metadata — and needs a free personal API key.

use serde_json::Value;

use super::{Http, get_key};
use crate::error::Result;

pub const KEY_NAME: &str = "steamgriddb";

const API: &str = "https://www.steamgriddb.com/api/v2";

/// The first portrait grid for a game title.
///
/// Titles differ between stores ("Grand Theft Auto V" / "GTA V"), so this uses
/// their autocomplete rather than an exact match.
pub fn cover_url(http: &dyn Http, key: &str, title: &str) -> Option<String> {
    let auth = format!("Bearer {key}");

    let search = format!("{API}/search/autocomplete/{}", urlencoding::encode(title));
    let found = http
        .get_json_with_headers(&search, &[("Authorization", &auth)])
        .ok()?;

    let game_id = found
        .get("data")
        .and_then(Value::as_array)
        .and_then(|games| games.first())
        .and_then(|game| game.get("id"))
        .and_then(Value::as_i64)?;

    let grids = format!("{API}/grids/game/{game_id}?dimensions=600x900&types=static&nsfw=any");
    let payload = http
        .get_json_with_headers(&grids, &[("Authorization", &auth)])
        .ok()?;

    let grids = payload.get("data").and_then(Value::as_array)?;

    // Prefer a portrait 2:3 grid, then anything tall enough to crop.
    let mut urls: Vec<&str> = grids
        .iter()
        .filter_map(|grid| grid.get("url").and_then(Value::as_str))
        .collect();
    urls.sort_by_key(|url| if url.contains("/600x900/") { 0 } else { 1 });

    urls.first().map(|url| url.to_string())
}

/// Fetches and stores a cover for an entry, if a key is configured.
///
/// Returns whether a cover was actually stored, so callers can report honestly.
pub fn store_cover(
    conn: &rusqlite::Connection,
    paths: &crate::paths::AppPaths,
    http: &dyn Http,
    entry_id: i64,
    title: &str,
) -> Result<bool> {
    // No key is not an error: cover fetching is optional everywhere it is used.
    let Some(key) = get_key(KEY_NAME)? else {
        return Ok(false);
    };

    let Some(url) = cover_url(http, &key, title) else {
        return Ok(false);
    };

    let Ok(bytes) = http.get_bytes(&url) else {
        return Ok(false);
    };

    crate::covers::store_bytes(conn, paths, entry_id, &bytes)?;
    Ok(true)
}

pub fn has_key() -> Result<bool> {
    Ok(get_key(KEY_NAME)?.is_some())
}

/// The key a caller needs, or an error naming where to get one.
pub fn required_key() -> Result<String> {
    match get_key(KEY_NAME)? {
        Some(key) => Ok(key),
        None => Err(crate::error::Error::Validation(
            "SteamGridDB needs a free API key. Add one in Settings → Store libraries.".into(),
        )),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::metadata::http::FixtureHttp;

    #[test]
    fn picks_a_portrait_grid() {
        let http = FixtureHttp {
            routes: vec![
                (
                    "search/autocomplete".into(),
                    serde_json::json!({ "success": true, "data": [{ "id": 1234, "name": "Hades" }] }),
                ),
                (
                    "grids/game/1234".into(),
                    serde_json::json!({ "success": true, "data": [
                        { "url": "https://cdn/512x512/x.png" },
                        { "url": "https://cdn/600x900/hades.png" }
                    ]}),
                ),
            ],
        };

        assert_eq!(
            cover_url(&http, "key", "Hades").as_deref(),
            Some("https://cdn/600x900/hades.png")
        );
    }

    #[test]
    fn an_unknown_game_yields_nothing() {
        let http = FixtureHttp {
            routes: vec![(
                "search/autocomplete".into(),
                serde_json::json!({ "success": true, "data": [] }),
            )],
        };

        assert_eq!(cover_url(&http, "key", "Not A Game"), None);
    }
}
