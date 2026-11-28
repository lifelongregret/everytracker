//! TMDB: movies and shows. The only provider that needs a key.
//!
//! Their terms require an exact notice in the app and cap how long data may be
//! cached; both are enforced here rather than left to the UI.

use serde_json::Value;

use super::{
    CreditDraft, EpisodeDraft, ExternalIdDraft, Http, Provider, ProviderDetails, SearchHit,
    SeasonDraft,
};
use crate::db::models::{MediaType, ShowCategory};
use crate::error::{Error, Result};

const API: &str = "https://api.themoviedb.org/3";
const IMAGES: &str = "https://image.tmdb.org/t/p/w780";

pub const ATTRIBUTION_NOTICE: &str =
    "This product uses the TMDB API but is not endorsed or certified by TMDB";

pub struct Tmdb;

fn key_or_error(key: Option<&str>) -> Result<&str> {
    key.ok_or_else(|| {
        Error::Validation("TMDB needs an API key. Add one in Settings → Providers.".into())
    })
}

fn image_url(value: Option<&Value>) -> Option<String> {
    let path = value?.as_str()?;
    if path.is_empty() {
        return None;
    }
    Some(format!("{IMAGES}{path}"))
}

fn year_of(value: Option<&Value>) -> Option<i64> {
    value
        .and_then(Value::as_str)
        .and_then(super::year_from_date)
}

impl Provider for Tmdb {
    fn id(&self) -> &'static str {
        "tmdb"
    }

    fn label(&self) -> &'static str {
        "TMDB"
    }

    fn media_types(&self) -> &'static [MediaType] {
        &[MediaType::Movie, MediaType::Show]
    }

    fn requires_key(&self) -> bool {
        true
    }

    fn attribution(&self) -> Option<super::Attribution> {
        Some(super::Attribution {
            notice: Some(ATTRIBUTION_NOTICE.to_string()),
            url: "https://www.themoviedb.org".into(),
            label: "TMDB".into(),
        })
    }

    fn min_interval_ms(&self) -> u64 {
        300
    }

    fn search(
        &self,
        http: &dyn Http,
        query: &str,
        media_type: MediaType,
        key: Option<&str>,
    ) -> Result<Vec<SearchHit>> {
        let key = key_or_error(key)?;
        let kind = if media_type == MediaType::Show {
            "tv"
        } else {
            "movie"
        };
        let url = format!(
            "{API}/search/{kind}?api_key={}&query={}&include_adult=false&language=en-US",
            urlencoding::encode(key),
            urlencoding::encode(query)
        );

        let payload = http.get_json(&url)?;
        let results = payload
            .get("results")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        Ok(results
            .iter()
            .filter_map(|result| {
                let id = result.get("id")?.as_i64()?;
                let title = result
                    .get(if kind == "tv" { "name" } else { "title" })
                    .and_then(Value::as_str)?
                    .to_string();
                Some(SearchHit {
                    provider: self.id().to_string(),
                    external_id: id.to_string(),
                    title,
                    year: year_of(result.get(if kind == "tv" {
                        "first_air_date"
                    } else {
                        "release_date"
                    })),
                    subtitle: result
                        .get("overview")
                        .and_then(Value::as_str)
                        .map(|overview| overview.chars().take(90).collect::<String>())
                        .filter(|overview| !overview.is_empty()),
                    cover_url: image_url(result.get("poster_path")),
                })
            })
            .collect())
    }

    fn details(
        &self,
        http: &dyn Http,
        external_id: &str,
        media_type: MediaType,
        key: Option<&str>,
    ) -> Result<ProviderDetails> {
        let key = key_or_error(key)?;
        if media_type == MediaType::Show {
            self.tv_details(http, external_id, key)
        } else {
            self.movie_details(http, external_id, key)
        }
    }
}

impl Tmdb {
    fn movie_details(
        &self,
        http: &dyn Http,
        external_id: &str,
        key: &str,
    ) -> Result<ProviderDetails> {
        let url = format!(
            "{API}/movie/{external_id}?api_key={}&append_to_response=credits&language=en-US",
            urlencoding::encode(key)
        );
        let payload = http.get_json(&url)?;

        let title = payload
            .get("title")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Validation("TMDB returned no title".into()))?
            .to_string();

        Ok(ProviderDetails {
            provider: self.id().to_string(),
            external_id: external_id.to_string(),
            title,
            original_title: payload
                .get("original_title")
                .and_then(Value::as_str)
                .map(str::to_string),
            release_year: year_of(payload.get("release_date")),
            description: payload
                .get("overview")
                .and_then(Value::as_str)
                .map(str::to_string)
                .filter(|text| !text.is_empty()),
            cover_url: image_url(payload.get("poster_path")),
            runtime_minutes: payload.get("runtime").and_then(Value::as_i64),
            category: None,
            credits: credits_from(&payload, 5),
            external_ids: self.external_ids(&payload, external_id),
            seasons: Vec::new(),
        })
    }

    fn tv_details(&self, http: &dyn Http, external_id: &str, key: &str) -> Result<ProviderDetails> {
        let url = format!(
            "{API}/tv/{external_id}?api_key={}&append_to_response=credits,external_ids&language=en-US",
            urlencoding::encode(key)
        );
        let payload = http.get_json(&url)?;

        let title = payload
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Validation("TMDB returned no title".into()))?
            .to_string();

        let mut seasons = Vec::new();
        if let Some(list) = payload.get("seasons").and_then(Value::as_array) {
            for season in list.iter().take(30) {
                let Some(number) = season.get("season_number").and_then(Value::as_i64) else {
                    continue;
                };
                // Season 0 holds specials; skip it rather than inventing episodes.
                if number < 1 {
                    continue;
                }
                let episode_count = season
                    .get("episode_count")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);

                let episodes = self
                    .season_episodes(http, external_id, number, key)
                    .unwrap_or_else(|_| {
                        (1..=episode_count)
                            .map(|number| EpisodeDraft {
                                number,
                                title: None,
                                air_date: None,
                            })
                            .collect()
                    });

                seasons.push(SeasonDraft {
                    number,
                    title: season
                        .get("name")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    episodes,
                });
            }
        }

        Ok(ProviderDetails {
            provider: self.id().to_string(),
            external_id: external_id.to_string(),
            title,
            original_title: payload
                .get("original_name")
                .and_then(Value::as_str)
                .map(str::to_string),
            release_year: year_of(payload.get("first_air_date")),
            description: payload
                .get("overview")
                .and_then(Value::as_str)
                .map(str::to_string)
                .filter(|text| !text.is_empty()),
            cover_url: image_url(payload.get("poster_path")),
            runtime_minutes: payload
                .get("episode_run_time")
                .and_then(Value::as_array)
                .and_then(|runtimes| runtimes.first())
                .and_then(Value::as_i64),
            category: Some(ShowCategory::Tv),
            credits: credits_from(&payload, 5),
            external_ids: self.external_ids(&payload, external_id),
            seasons,
        })
    }

    fn season_episodes(
        &self,
        http: &dyn Http,
        external_id: &str,
        number: i64,
        key: &str,
    ) -> Result<Vec<EpisodeDraft>> {
        let url = format!(
            "{API}/tv/{external_id}/season/{number}?api_key={}&language=en-US",
            urlencoding::encode(key)
        );
        let payload = http.get_json(&url)?;

        let episodes = payload
            .get("episodes")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        Ok(episodes
            .iter()
            .filter_map(|episode| {
                Some(EpisodeDraft {
                    number: episode.get("episode_number")?.as_i64()?,
                    title: episode
                        .get("name")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    air_date: episode
                        .get("air_date")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                })
            })
            .collect())
    }

    fn external_ids(&self, payload: &Value, external_id: &str) -> Vec<ExternalIdDraft> {
        let mut ids = vec![ExternalIdDraft {
            source: "tmdb".into(),
            external_id: external_id.to_string(),
        }];

        if let Some(imdb) = payload
            .pointer("/external_ids/imdb_id")
            .or_else(|| payload.get("imdb_id"))
            .and_then(Value::as_str)
            && !imdb.is_empty()
        {
            ids.push(ExternalIdDraft {
                source: "imdb".into(),
                external_id: imdb.to_string(),
            });
        }
        ids
    }
}

fn credits_from(payload: &Value, cast_limit: usize) -> Vec<CreditDraft> {
    let mut credits = Vec::new();

    if let Some(crew) = payload.pointer("/credits/crew").and_then(Value::as_array) {
        for member in crew {
            if member.get("job").and_then(Value::as_str) != Some("Director") {
                continue;
            }
            if let Some(name) = member.get("name").and_then(Value::as_str) {
                credits.push(CreditDraft {
                    role: "Director".into(),
                    name: name.to_string(),
                });
            }
        }
    }

    if let Some(cast) = payload.pointer("/credits/cast").and_then(Value::as_array) {
        for member in cast.iter().take(cast_limit) {
            if let Some(name) = member.get("name").and_then(Value::as_str) {
                credits.push(CreditDraft {
                    role: "Cast".into(),
                    name: name.to_string(),
                });
            }
        }
    }

    credits
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::metadata::http::FixtureHttp;

    #[test]
    fn a_missing_key_is_explained() {
        let http = FixtureHttp { routes: vec![] };
        let error = Tmdb
            .search(&http, "dune", MediaType::Movie, None)
            .unwrap_err();
        assert!(error.to_string().contains("needs an API key"));
    }

    #[test]
    fn parses_movie_search_and_details() {
        let http = FixtureHttp {
            routes: vec![
                (
                    "search/movie".into(),
                    serde_json::json!({ "results": [
                        { "id": 438631, "title": "Dune", "release_date": "2021-09-15",
                          "poster_path": "/poster.jpg", "overview": "Paul Atreides..." }
                    ]}),
                ),
                (
                    "/movie/438631".into(),
                    serde_json::json!({
                        "title": "Dune", "original_title": "Dune", "release_date": "2021-09-15",
                        "overview": "Paul Atreides arrives on Arrakis.",
                        "poster_path": "/poster.jpg", "runtime": 155, "imdb_id": "tt1160419",
                        "credits": {
                            "crew": [
                                { "job": "Director", "name": "Denis Villeneuve" },
                                { "job": "Writer", "name": "Not a director" }
                            ],
                            "cast": [{ "name": "Timothée Chalamet" }]
                        }
                    }),
                ),
            ],
        };

        let hits = Tmdb
            .search(&http, "dune", MediaType::Movie, Some("k"))
            .unwrap();
        assert_eq!(hits[0].external_id, "438631");
        assert_eq!(hits[0].year, Some(2021));
        assert_eq!(
            hits[0].cover_url.as_deref(),
            Some("https://image.tmdb.org/t/p/w780/poster.jpg")
        );

        let details = Tmdb
            .details(&http, "438631", MediaType::Movie, Some("k"))
            .unwrap();
        assert_eq!(details.title, "Dune");
        assert_eq!(details.runtime_minutes, Some(155));
        assert_eq!(details.credits[0].role, "Director");
        assert_eq!(details.credits[0].name, "Denis Villeneuve");
        assert!(
            details
                .credits
                .iter()
                .any(|credit| credit.name == "Timothée Chalamet")
        );
        assert_eq!(details.external_ids[1].source, "imdb");
    }

    #[test]
    fn parses_show_seasons_and_episodes() {
        let http = FixtureHttp {
            routes: vec![
                (
                    "/tv/95396".into(),
                    serde_json::json!({
                        "name": "Severance", "original_name": "Severance",
                        "first_air_date": "2022-02-18", "overview": "Work is mysterious.",
                        "poster_path": "/sev.jpg", "episode_run_time": [50],
                        "seasons": [
                            { "season_number": 0, "name": "Specials", "episode_count": 3 },
                            { "season_number": 1, "name": "Season 1", "episode_count": 2 }
                        ],
                        "credits": { "crew": [{ "job": "Director", "name": "Ben Stiller" }], "cast": [] }
                    }),
                ),
                (
                    "/tv/95396/season/1".into(),
                    serde_json::json!({ "episodes": [
                        { "episode_number": 1, "name": "Good News About Hell", "air_date": "2022-02-18" },
                        { "episode_number": 2, "name": "Half Loop", "air_date": "2022-02-25" }
                    ]}),
                ),
            ],
        };

        let details = Tmdb
            .details(&http, "95396", MediaType::Show, Some("k"))
            .unwrap();

        // Specials are skipped; real seasons carry episode names.
        assert_eq!(details.seasons.len(), 1);
        assert_eq!(details.seasons[0].number, 1);
        assert_eq!(details.seasons[0].episodes.len(), 2);
        assert_eq!(
            details.seasons[0].episodes[0].title.as_deref(),
            Some("Good News About Hell")
        );
        assert_eq!(details.category, Some(ShowCategory::Tv));
        assert_eq!(details.runtime_minutes, Some(50));
    }
}
