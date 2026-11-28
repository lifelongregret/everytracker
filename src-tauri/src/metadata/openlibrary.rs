//! Open Library: books. Keyless, open data, no attribution requirement.

use serde_json::Value;

use super::{CreditDraft, ExternalIdDraft, Http, Provider, ProviderDetails, SearchHit};
use crate::db::models::{MediaType, ShowCategory};
use crate::error::{Error, Result};

const BASE: &str = "https://openlibrary.org";

pub struct OpenLibrary;

impl Provider for OpenLibrary {
    fn id(&self) -> &'static str {
        "openlibrary"
    }

    fn label(&self) -> &'static str {
        "Open Library"
    }

    fn media_types(&self) -> &'static [MediaType] {
        &[MediaType::Book]
    }

    fn requires_key(&self) -> bool {
        false
    }

    fn attribution(&self) -> Option<super::Attribution> {
        Some(super::Attribution {
            notice: None,
            url: "https://openlibrary.org".into(),
            label: "Open Library".into(),
        })
    }

    fn min_interval_ms(&self) -> u64 {
        250
    }

    fn search(
        &self,
        http: &dyn Http,
        query: &str,
        _media_type: MediaType,
        _key: Option<&str>,
    ) -> Result<Vec<SearchHit>> {
        let url = format!(
            "{BASE}/search.json?q={}&limit=12&fields=key,title,author_name,first_publish_year,cover_i",
            urlencoding::encode(query)
        );
        let payload = http.get_json(&url)?;

        let docs = payload
            .get("docs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        Ok(docs
            .iter()
            .filter_map(|doc| {
                let key = doc.get("key")?.as_str()?;
                let external_id = key.strip_prefix("/works/").unwrap_or(key);
                Some(SearchHit {
                    provider: self.id().to_string(),
                    external_id: external_id.to_string(),
                    title: doc.get("title")?.as_str()?.to_string(),
                    year: doc.get("first_publish_year").and_then(Value::as_i64),
                    subtitle: doc
                        .get("author_name")
                        .and_then(Value::as_array)
                        .map(|names| {
                            names
                                .iter()
                                .filter_map(Value::as_str)
                                .take(3)
                                .collect::<Vec<_>>()
                                .join(", ")
                        })
                        .filter(|names| !names.is_empty()),
                    cover_url: cover_url(doc.get("cover_i").and_then(Value::as_i64), "M"),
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
        let work = http.get_json(&format!("{BASE}/works/{external_id}.json"))?;

        let title = work
            .get("title")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Validation("that work has no title".into()))?
            .to_string();

        let description = work
            .get("description")
            .and_then(super::text_or_value)
            .map(|text| super::strip_html(&text))
            .filter(|text| !text.is_empty());

        let year = work
            .get("first_publish_year")
            .and_then(Value::as_i64)
            .or_else(|| {
                work.get("first_publish_date")
                    .and_then(Value::as_str)
                    .and_then(super::year_from_date)
            });

        let cover = cover_url(
            work.get("covers")
                .and_then(Value::as_array)
                .and_then(|covers| covers.first())
                .and_then(Value::as_i64),
            "L",
        );

        // Authors live behind their own keys; fetch a handful for the credits.
        let mut credits = Vec::new();
        if let Some(authors) = work.get("authors").and_then(Value::as_array) {
            for author in authors.iter().take(5) {
                let Some(key) = author
                    .get("author")
                    .and_then(|value| value.get("key"))
                    .and_then(Value::as_str)
                else {
                    continue;
                };
                let url = format!("{BASE}{key}.json");
                if let Ok(payload) = http.get_json(&url)
                    && let Some(name) = payload.get("name").and_then(Value::as_str)
                {
                    credits.push(CreditDraft {
                        role: "Author".into(),
                        name: name.to_string(),
                    });
                }
            }
        }

        Ok(ProviderDetails {
            provider: self.id().to_string(),
            external_id: external_id.to_string(),
            title,
            original_title: None,
            release_year: year,
            description,
            cover_url: cover,
            runtime_minutes: None,
            category: None::<ShowCategory>,
            credits,
            external_ids: vec![ExternalIdDraft {
                source: "openlibrary".into(),
                external_id: external_id.to_string(),
            }],
            seasons: Vec::new(),
        })
    }
}

fn cover_url(cover_id: Option<i64>, size: &str) -> Option<String> {
    let id = cover_id?;
    if id <= 0 {
        return None;
    }
    Some(format!(
        "https://covers.openlibrary.org/b/id/{id}-{size}.jpg"
    ))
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
                "search.json".into(),
                serde_json::json!({
                    "docs": [
                        { "key": "/works/OL123W", "title": "Piranesi", "author_name": ["Susanna Clarke"],
                          "first_publish_year": 2020, "cover_i": 42 },
                        { "key": "/works/OL9W", "title": "Untitled" }
                    ]
                }),
            )],
        };

        let hits = OpenLibrary
            .search(&http, "piranesi", MediaType::Book, None)
            .unwrap();

        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].external_id, "OL123W");
        assert_eq!(hits[0].year, Some(2020));
        assert_eq!(hits[0].subtitle.as_deref(), Some("Susanna Clarke"));
        assert_eq!(
            hits[0].cover_url.as_deref(),
            Some("https://covers.openlibrary.org/b/id/42-M.jpg")
        );
        // A result with no cover must not invent one.
        assert!(hits[1].cover_url.is_none());
    }

    #[test]
    fn parses_details_with_authors_and_html_description() {
        let http = FixtureHttp {
            routes: vec![
                (
                    "/works/OL123W.json".into(),
                    serde_json::json!({
                        "title": "Piranesi",
                        "description": "<p>A house of <b>infinite</b> halls &amp; tides.</p>",
                        "first_publish_date": "2020-09-15",
                        "covers": [42],
                        "authors": [{ "author": { "key": "/authors/OL1A" } }]
                    }),
                ),
                (
                    "/authors/OL1A.json".into(),
                    serde_json::json!({ "name": "Susanna Clarke" }),
                ),
            ],
        };

        let details = OpenLibrary
            .details(&http, "OL123W", MediaType::Book, None)
            .unwrap();

        assert_eq!(details.title, "Piranesi");
        assert_eq!(details.release_year, Some(2020));
        assert_eq!(
            details.description.as_deref(),
            Some("A house of infinite halls & tides.")
        );
        assert_eq!(details.credits[0].name, "Susanna Clarke");
        assert_eq!(details.credits[0].role, "Author");
        assert_eq!(details.external_ids[0].source, "openlibrary");
    }
}
