//! AniList: anime. Keyless GraphQL; rate limited harder than the REST providers.

use serde_json::{Value, json};

use super::{
    CreditDraft, EpisodeDraft, ExternalIdDraft, Http, Provider, ProviderDetails, SearchHit,
    SeasonDraft,
};
use crate::db::models::{MediaType, ShowCategory};
use crate::error::{Error, Result};

const ENDPOINT: &str = "https://graphql.anilist.co";

const SEARCH_QUERY: &str = r#"
query ($search: String) {
  Page(perPage: 12) {
    media(search: $search, type: ANIME, sort: SEARCH_MATCH) {
      id
      title { romaji english }
      startDate { year }
      coverImage { medium }
      episodes
      format
    }
  }
}
"#;

const DETAILS_QUERY: &str = r#"
query ($id: Int) {
  Media(id: $id, type: ANIME) {
    id
    title { romaji english native }
    description(asHtml: false)
    startDate { year }
    coverImage { extraLarge large }
    episodes
    duration
    studios { nodes { name isAnimationStudio } }
    genres
  }
}
"#;

pub struct AniList;

fn preferred_title(title: &Value) -> Option<String> {
    for key in ["english", "romaji", "native"] {
        if let Some(value) = title.get(key).and_then(Value::as_str)
            && !value.trim().is_empty()
        {
            return Some(value.to_string());
        }
    }
    None
}

impl Provider for AniList {
    fn id(&self) -> &'static str {
        "anilist"
    }

    fn label(&self) -> &'static str {
        "AniList"
    }

    fn media_types(&self) -> &'static [MediaType] {
        &[MediaType::Show]
    }

    fn requires_key(&self) -> bool {
        false
    }

    fn attribution(&self) -> Option<super::Attribution> {
        Some(super::Attribution {
            notice: None,
            url: "https://anilist.co".into(),
            label: "AniList".into(),
        })
    }

    fn min_interval_ms(&self) -> u64 {
        800
    }

    fn search(
        &self,
        http: &dyn Http,
        query: &str,
        _media_type: MediaType,
        _key: Option<&str>,
    ) -> Result<Vec<SearchHit>> {
        let payload = http.post_json(
            ENDPOINT,
            &json!({ "query": SEARCH_QUERY, "variables": { "search": query } }),
        )?;

        let media = payload
            .pointer("/data/Page/media")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        Ok(media
            .iter()
            .filter_map(|entry| {
                let id = entry.get("id")?.as_i64()?;
                let title = preferred_title(entry.get("title")?)?;
                Some(SearchHit {
                    provider: self.id().to_string(),
                    external_id: id.to_string(),
                    title,
                    year: entry.pointer("/startDate/year").and_then(Value::as_i64),
                    subtitle: entry
                        .get("episodes")
                        .and_then(Value::as_i64)
                        .map(|count| format!("{count} episodes")),
                    cover_url: entry
                        .pointer("/coverImage/medium")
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
        let id: i64 = external_id
            .parse()
            .map_err(|_| Error::Validation("that AniList id is not a number".into()))?;

        let payload = http.post_json(
            ENDPOINT,
            &json!({ "query": DETAILS_QUERY, "variables": { "id": id } }),
        )?;

        let media = payload
            .pointer("/data/Media")
            .ok_or_else(|| Error::Validation("AniList returned no entry".into()))?;

        let title = media
            .get("title")
            .and_then(preferred_title)
            .ok_or_else(|| Error::Validation("that entry has no title".into()))?;

        let original_title = media
            .pointer("/title/romaji")
            .and_then(Value::as_str)
            .filter(|romaji| *romaji != title)
            .map(str::to_string);

        let description = media
            .get("description")
            .and_then(Value::as_str)
            .map(super::strip_html)
            .filter(|text| !text.is_empty());

        let episode_count = media.get("episodes").and_then(Value::as_i64).unwrap_or(0);

        let mut credits = Vec::new();
        if let Some(studios) = media.pointer("/studios/nodes").and_then(Value::as_array) {
            for studio in studios {
                if studio.get("isAnimationStudio").and_then(Value::as_bool) != Some(true) {
                    continue;
                }
                if let Some(name) = studio.get("name").and_then(Value::as_str) {
                    credits.push(CreditDraft {
                        role: "Studio".into(),
                        name: name.to_string(),
                    });
                }
            }
        }
        if let Some(genres) = media.get("genres").and_then(Value::as_array) {
            for genre in genres.iter().filter_map(Value::as_str) {
                credits.push(CreditDraft {
                    role: "Genre".into(),
                    name: genre.to_string(),
                });
            }
        }

        // AniList counts episodes, not seasons, so the whole run becomes one
        // season of placeholders the user can still tick off.
        let seasons = if (1..=1000).contains(&episode_count) {
            vec![SeasonDraft {
                number: 1,
                title: None,
                episodes: (1..=episode_count)
                    .map(|number| EpisodeDraft {
                        number,
                        title: None,
                        air_date: None,
                    })
                    .collect(),
            }]
        } else {
            Vec::new()
        };

        Ok(ProviderDetails {
            provider: self.id().to_string(),
            external_id: external_id.to_string(),
            title,
            original_title,
            release_year: media.pointer("/startDate/year").and_then(Value::as_i64),
            description,
            cover_url: media
                .pointer("/coverImage/extraLarge")
                .or_else(|| media.pointer("/coverImage/large"))
                .and_then(Value::as_str)
                .map(str::to_string),
            runtime_minutes: media.get("duration").and_then(Value::as_i64),
            category: Some(ShowCategory::Anime),
            credits,
            external_ids: vec![ExternalIdDraft {
                source: "anilist".into(),
                external_id: external_id.to_string(),
            }],
            seasons,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::metadata::http::FixtureHttp;

    #[test]
    fn parses_search_results_preferring_english_titles() {
        let http = FixtureHttp {
            routes: vec![(
                "graphql.anilist.co".into(),
                serde_json::json!({
                    "data": { "Page": { "media": [
                        { "id": 154587, "title": { "romaji": "Sousou no Frieren", "english": "Frieren" },
                          "startDate": { "year": 2023 }, "coverImage": { "medium": "https://img/m.jpg" },
                          "episodes": 28, "format": "TV" },
                        { "id": 1, "title": { "romaji": "Only Romaji" }, "episodes": 1 }
                    ]}}
                }),
            )],
        };

        let hits = AniList
            .search(&http, "frieren", MediaType::Show, None)
            .unwrap();

        assert_eq!(hits[0].external_id, "154587");
        assert_eq!(hits[0].title, "Frieren");
        assert_eq!(hits[0].subtitle.as_deref(), Some("28 episodes"));
        assert_eq!(hits[1].title, "Only Romaji");
    }

    #[test]
    fn details_become_a_single_placeholder_season() {
        let http = FixtureHttp {
            routes: vec![(
                "graphql.anilist.co".into(),
                serde_json::json!({
                    "data": { "Media": {
                        "id": 154587,
                        "title": { "romaji": "Sousou no Frieren", "english": "Frieren" },
                        "description": "A mage <i>walks</i>.",
                        "startDate": { "year": 2023 },
                        "coverImage": { "extraLarge": "https://img/xl.jpg" },
                        "episodes": 3,
                        "duration": 24,
                        "studios": { "nodes": [
                            { "name": "Madhouse", "isAnimationStudio": true },
                            { "name": "Not a studio", "isAnimationStudio": false }
                        ]},
                        "genres": ["Adventure"]
                    }}
                }),
            )],
        };

        let details = AniList
            .details(&http, "154587", MediaType::Show, None)
            .unwrap();

        assert_eq!(details.title, "Frieren");
        assert_eq!(details.original_title.as_deref(), Some("Sousou no Frieren"));
        assert_eq!(details.release_year, Some(2023));
        assert_eq!(details.description.as_deref(), Some("A mage walks."));
        assert_eq!(details.runtime_minutes, Some(24));
        assert_eq!(details.category, Some(ShowCategory::Anime));
        assert_eq!(details.credits[0].name, "Madhouse");
        assert_eq!(details.seasons.len(), 1);
        assert_eq!(details.seasons[0].episodes.len(), 3);
        assert_eq!(details.seasons[0].episodes[2].number, 3);
    }
}
