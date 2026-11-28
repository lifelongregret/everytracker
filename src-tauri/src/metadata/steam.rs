//! Steam: games, keyless, via the public store endpoints.

use serde_json::Value;

use super::{CreditDraft, ExternalIdDraft, Http, Provider, ProviderDetails, SearchHit};
use crate::db::models::MediaType;
use crate::error::{Error, Result};

const STORE: &str = "https://store.steampowered.com";

pub struct Steam;

impl Provider for Steam {
    fn id(&self) -> &'static str {
        "steam"
    }

    fn label(&self) -> &'static str {
        "Steam"
    }

    fn media_types(&self) -> &'static [MediaType] {
        &[MediaType::Game]
    }

    fn requires_key(&self) -> bool {
        false
    }

    fn attribution(&self) -> Option<super::Attribution> {
        Some(super::Attribution {
            notice: None,
            url: "https://store.steampowered.com".into(),
            label: "Steam".into(),
        })
    }

    fn min_interval_ms(&self) -> u64 {
        1500
    }

    fn search(
        &self,
        http: &dyn Http,
        query: &str,
        _media_type: MediaType,
        _key: Option<&str>,
    ) -> Result<Vec<SearchHit>> {
        let url = format!(
            "{STORE}/api/storesearch/?term={}&l=english&cc=us",
            urlencoding::encode(query)
        );
        let payload = http.get_json(&url)?;

        let items = payload
            .get("items")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        Ok(items
            .iter()
            .filter_map(|item| {
                let id = item.get("id")?.as_i64()?;
                Some(SearchHit {
                    provider: self.id().to_string(),
                    external_id: id.to_string(),
                    title: item.get("name")?.as_str()?.to_string(),
                    year: None,
                    subtitle: None,
                    cover_url: item
                        .get("tiny_image")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                })
            })
            .collect())
    }

    fn details(
        &self,
        http: &dyn Http,
        external_id: &str,
        _media_type: MediaType,
        _key: Option<&str>,
    ) -> Result<ProviderDetails> {
        match app_details(http, external_id) {
            Ok(data) => details_from_data(data, external_id),
            // Steam's store API answers `success: false` for age-gated or
            // region-restricted apps. The page itself is still public, so fall
            // back to its metadata rather than failing the lookup outright.
            Err(_) => details_from_store_page(http, external_id),
        }
    }
}

/// The store API, retried with a couple of storefront regions before giving up.
///
/// The default region depends on the caller's IP, and some titles are gated in
/// some regions and not others.
fn app_details(http: &dyn Http, external_id: &str) -> Result<Value> {
    let mut last: Option<Value> = None;

    for region in ["us", "gb", ""] {
        let url = if region.is_empty() {
            format!("{STORE}/api/appdetails?appids={external_id}&l=english")
        } else {
            format!("{STORE}/api/appdetails?appids={external_id}&l=english&cc={region}")
        };

        let Ok(payload) = http.get_json(&url) else {
            continue;
        };

        let Some(app) = payload.get(external_id) else {
            continue;
        };

        if app.get("success").and_then(Value::as_bool) == Some(true)
            && let Some(data) = app.get("data")
        {
            return Ok(data.clone());
        }

        last = Some(payload);
    }

    let _ = last;
    Err(Error::Validation(
        "Steam has no store data for that app".into(),
    ))
}

fn details_from_data(data: Value, external_id: &str) -> Result<ProviderDetails> {
    let data = &data;

    let title = data
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Validation("that app has no name".into()))?
        .to_string();

    let description = data
        .get("detailed_description")
        .or_else(|| data.get("short_description"))
        .and_then(Value::as_str)
        .map(super::strip_html)
        .filter(|text| !text.is_empty());

    let year = data
        .pointer("/release_date/date")
        .and_then(Value::as_str)
        .and_then(year_from_text);

    let mut credits = Vec::new();
    for (field, role) in [("developers", "Developer"), ("publishers", "Publisher")] {
        if let Some(names) = data.get(field).and_then(Value::as_array) {
            for name in names.iter().filter_map(Value::as_str) {
                credits.push(CreditDraft {
                    role: role.to_string(),
                    name: name.to_string(),
                });
            }
        }
    }
    if let Some(genres) = data.get("genres").and_then(Value::as_array) {
        for genre in genres
            .iter()
            .filter_map(|entry| entry.get("description").and_then(Value::as_str))
        {
            credits.push(CreditDraft {
                role: "Genre".into(),
                name: genre.to_string(),
            });
        }
    }

    Ok(ProviderDetails {
        provider: "steam".to_string(),
        external_id: external_id.to_string(),
        title,
        original_title: data
            .get("name_localized")
            .and_then(Value::as_str)
            .map(str::to_string),
        release_year: year,
        description,
        cover_url: data
            .get("header_image")
            .and_then(Value::as_str)
            .map(str::to_string),
        runtime_minutes: None,
        category: None,
        credits,
        external_ids: vec![ExternalIdDraft {
            source: "steam".into(),
            external_id: external_id.to_string(),
        }],
        seasons: Vec::new(),
    })
}

/// Last resort: the public store page's Open Graph metadata.
///
/// It carries a title, a description and header art — enough to fill an entry
/// in, even when the API refuses to talk about the app.
fn details_from_store_page(http: &dyn Http, external_id: &str) -> Result<ProviderDetails> {
    let url = format!("{STORE}/app/{external_id}/?l=english");
    let bytes = http.get_bytes(&url).map_err(|_| {
        Error::Validation(format!(
            "Steam would not describe app {external_id}. Open the store page to check the id."
        ))
    })?;
    let html = String::from_utf8_lossy(&bytes);

    let title = meta_content(&html, "og:title")
        .or_else(|| meta_content(&html, "twitter:title"))
        .ok_or_else(|| {
            Error::Validation(format!(
                "Steam returned no metadata for app {external_id}; the store page may be age-gated."
            ))
        })?;

    let description = meta_content(&html, "og:description")
        .or_else(|| meta_content(&html, "description"))
        .map(|text| super::strip_html(&text))
        .filter(|text| !text.is_empty());

    Ok(ProviderDetails {
        provider: "steam".to_string(),
        external_id: external_id.to_string(),
        title,
        original_title: None,
        release_year: None,
        description,
        cover_url: meta_content(&html, "og:image"),
        runtime_minutes: None,
        category: None,
        credits: Vec::new(),
        external_ids: vec![ExternalIdDraft {
            source: "steam".into(),
            external_id: external_id.to_string(),
        }],
        seasons: Vec::new(),
    })
}

/// Reads `<meta property="…" content="…">` without pulling in an HTML parser.
fn meta_content(html: &str, property: &str) -> Option<String> {
    for chunk in html.split("<meta").skip(1) {
        let tag = &chunk[..chunk.find('>').unwrap_or(chunk.len())];
        if !tag.contains(property) {
            continue;
        }

        let at = tag.find("content=")?;
        let rest = &tag[at + "content=".len()..];
        let quote = rest.chars().next()?;
        if quote != '"' && quote != '\'' {
            continue;
        }
        let body = &rest[1..];
        let end = body.find(quote)?;
        let value = &body[..end];
        if !value.trim().is_empty() {
            return Some(value.trim().to_string());
        }
    }
    None
}

/// `22 Oct, 2020` or `2020` -> 2020, without a date library.
fn year_from_text(text: &str) -> Option<i64> {
    text.split(|character: char| !character.is_ascii_digit())
        .filter(|token| token.len() == 4)
        .find_map(|token| token.parse().ok())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::metadata::http::FixtureHttp;

    #[test]
    fn parses_search_results() {
        let http = FixtureHttp {
            routes: vec![(
                "storesearch".into(),
                serde_json::json!({
                    "items": [
                        { "id": 1145360, "name": "Hades", "tiny_image": "https://cdn/t.jpg" },
                        { "id": 2, "name": "Unknown" }
                    ]
                }),
            )],
        };

        let hits = Steam.search(&http, "hades", MediaType::Game, None).unwrap();
        assert_eq!(hits[0].external_id, "1145360");
        assert_eq!(hits[0].title, "Hades");
        assert_eq!(hits[0].cover_url.as_deref(), Some("https://cdn/t.jpg"));
        assert_eq!(hits.len(), 2);
    }

    #[test]
    fn parses_details_and_flattens_html() {
        let http = FixtureHttp {
            routes: vec![(
                "appdetails".into(),
                serde_json::json!({
                    "1145360": {
                        "success": true,
                        "data": {
                            "name": "Hades",
                            "detailed_description": "<h1>Defy</h1><p>the <b>god</b> of death.</p>",
                            "developers": ["Supergiant Games"],
                            "publishers": ["Supergiant Games"],
                            "genres": ["Action", { "description": "Roguelike" }],
                            "release_date": { "date": "17 Sep, 2020" },
                            "header_image": "https://cdn/header.jpg"
                        }
                    }
                }),
            )],
        };

        let details = Steam
            .details(&http, "1145360", MediaType::Game, None)
            .unwrap();

        assert_eq!(details.title, "Hades");
        assert_eq!(details.release_year, Some(2020));
        assert_eq!(
            details.description.as_deref(),
            Some("Defy the god of death.")
        );
        assert_eq!(details.credits[0].role, "Developer");
        assert_eq!(details.credits[0].name, "Supergiant Games");
        assert!(
            details
                .credits
                .iter()
                .any(|credit| credit.name == "Roguelike")
        );
        assert_eq!(details.cover_url.as_deref(), Some("https://cdn/header.jpg"));
    }

    #[test]
    fn a_missing_store_page_is_reported_clearly() {
        let http = FixtureHttp {
            routes: vec![(
                "appdetails".into(),
                serde_json::json!({ "999": { "success": false } }),
            )],
        };

        let error = Steam
            .details(&http, "999", MediaType::Game, None)
            .unwrap_err();
        assert!(matches!(error, Error::Validation(_)));
    }
}
