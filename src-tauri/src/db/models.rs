//! Domain models shared with the frontend.
//!
//! Field names are serialized as camelCase to match `src/lib/types.ts`; the
//! contract is pinned by `contract/entry-keys.json` and checked from both sides.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::timeutil;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaType {
    Game,
    Book,
    Movie,
    Show,
}

impl MediaType {
    pub const ALL: [MediaType; 4] = [
        MediaType::Game,
        MediaType::Book,
        MediaType::Movie,
        MediaType::Show,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            MediaType::Game => "game",
            MediaType::Book => "book",
            MediaType::Movie => "movie",
            MediaType::Show => "show",
        }
    }

    /// Status values accepted for this type. Mirrors the CHECK constraint in migration 0001.
    pub fn allowed_statuses(self) -> &'static [&'static str] {
        match self {
            MediaType::Game => &["not_played", "played", "finished", "dropped"],
            MediaType::Book => &["not_read", "read", "finished", "dropped"],
            MediaType::Movie => &["not_watched", "watched", "dropped"],
            MediaType::Show => &["not_watched", "watched", "dropped"],
        }
    }

    pub fn default_status(self) -> &'static str {
        match self {
            MediaType::Game => "not_played",
            MediaType::Book => "not_read",
            MediaType::Movie | MediaType::Show => "not_watched",
        }
    }
}

impl fmt::Display for MediaType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for MediaType {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        match value {
            "game" => Ok(MediaType::Game),
            "book" => Ok(MediaType::Book),
            "movie" => Ok(MediaType::Movie),
            "show" => Ok(MediaType::Show),
            other => Err(Error::Validation(format!("unknown media type: {other}"))),
        }
    }
}

/// Anime and TV share the `show` media type and are told apart by this category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShowCategory {
    Anime,
    Tv,
}

impl ShowCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            ShowCategory::Anime => "anime",
            ShowCategory::Tv => "tv",
        }
    }
}

impl fmt::Display for ShowCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ShowCategory {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        match value {
            "anime" => Ok(ShowCategory::Anime),
            "tv" => Ok(ShowCategory::Tv),
            other => Err(Error::Validation(format!("unknown show category: {other}"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntrySort {
    #[default]
    Title,
    Rating,
    Created,
    Finished,
    /// Sort by a user-defined field; `EntryFilter::custom_field` names it.
    Custom,
}

impl EntrySort {
    pub fn as_str(self) -> &'static str {
        match self {
            EntrySort::Title => "title",
            EntrySort::Rating => "rating",
            EntrySort::Created => "created",
            EntrySort::Finished => "finished",
            EntrySort::Custom => "custom",
        }
    }
}

/// An entry as read from `v_entries`: stored columns plus derived fields.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: i64,
    pub media_type: MediaType,
    pub category: Option<ShowCategory>,
    pub title: String,
    pub sort_title: String,
    pub original_title: Option<String>,
    pub release_year: Option<i64>,
    pub description: Option<String>,
    pub cover_path: Option<String>,
    pub status: String,
    pub rating: Option<i64>,
    pub progress: Option<f64>,
    pub progress_unit: Option<String>,
    pub total_units: Option<f64>,
    pub runtime_minutes: Option<i64>,
    pub started_on: Option<String>,
    pub finished_on: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub grade: Option<String>,
    pub season_count: i64,
    pub episode_count: i64,
    pub episodes_watched: i64,
    pub progress_ratio: Option<f64>,
}

/// Minimal payload for creating an entry. Everything optional falls back to a
/// sensible default, so "add a title" is a single field in the UI.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewEntry {
    pub media_type: MediaType,
    #[serde(default)]
    pub category: Option<ShowCategory>,
    pub title: String,
    #[serde(default)]
    pub release_year: Option<i64>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub rating: Option<i64>,
    #[serde(default)]
    pub notes: Option<String>,
}

/// Partial update. Absent fields are left untouched; explicit `null` clears a
/// nullable column. See `double_option` for how the two are told apart.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EntryPatch {
    #[serde(deserialize_with = "double_option::deserialize")]
    pub category: Option<Option<ShowCategory>>,
    pub title: Option<String>,
    pub sort_title: Option<String>,
    #[serde(deserialize_with = "double_option::deserialize")]
    pub original_title: Option<Option<String>>,
    #[serde(deserialize_with = "double_option::deserialize")]
    pub release_year: Option<Option<i64>>,
    #[serde(deserialize_with = "double_option::deserialize")]
    pub description: Option<Option<String>>,
    #[serde(deserialize_with = "double_option::deserialize")]
    pub cover_path: Option<Option<String>>,
    pub status: Option<String>,
    #[serde(deserialize_with = "double_option::deserialize")]
    pub rating: Option<Option<i64>>,
    #[serde(deserialize_with = "double_option::deserialize")]
    pub progress: Option<Option<f64>>,
    #[serde(deserialize_with = "double_option::deserialize")]
    pub progress_unit: Option<Option<String>>,
    #[serde(deserialize_with = "double_option::deserialize")]
    pub total_units: Option<Option<f64>>,
    #[serde(deserialize_with = "double_option::deserialize")]
    pub runtime_minutes: Option<Option<i64>>,
    #[serde(deserialize_with = "double_option::deserialize")]
    pub started_on: Option<Option<String>>,
    #[serde(deserialize_with = "double_option::deserialize")]
    pub finished_on: Option<Option<String>>,
    #[serde(deserialize_with = "double_option::deserialize")]
    pub notes: Option<Option<String>>,
}

/// `#[serde(default, deserialize_with = ...)]` treats a missing field as `None`
/// and an explicit `null` as `Some(None)`.
mod double_option {
    use serde::{Deserialize, Deserializer};

    pub fn deserialize<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
    where
        D: Deserializer<'de>,
        T: Deserialize<'de>,
    {
        Deserialize::deserialize(deserializer).map(Some)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EntryFilter {
    pub media_type: Option<MediaType>,
    pub category: Option<ShowCategory>,
    pub status: Option<String>,
    pub grade: Option<String>,
    pub tag: Option<String>,
    pub search: Option<String>,
    pub include_deleted: Option<bool>,
    pub sort: Option<EntrySort>,
    pub descending: Option<bool>,
    /// Field key used when `sort` is `Custom`.
    pub custom_field: Option<String>,
}

pub const MAX_TITLE_LEN: usize = 500;
pub const MAX_TEXT_LEN: usize = 20_000;

pub fn validate_title(title: &str) -> Result<()> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err(Error::Validation("a title is required".into()));
    }
    if trimmed.chars().count() > MAX_TITLE_LEN {
        return Err(Error::Validation(format!(
            "the title must be at most {MAX_TITLE_LEN} characters"
        )));
    }
    Ok(())
}

pub fn validate_status(media_type: MediaType, status: &str) -> Result<()> {
    if media_type.allowed_statuses().contains(&status) {
        Ok(())
    } else {
        Err(Error::Validation(format!(
            "'{status}' is not a valid status for a {}",
            media_type.as_str()
        )))
    }
}

pub fn validate_category(media_type: MediaType, category: Option<ShowCategory>) -> Result<()> {
    match (media_type, category) {
        (MediaType::Show, _) => Ok(()),
        (_, None) => Ok(()),
        _ => Err(Error::Validation(
            "only shows can carry an anime/tv category".into(),
        )),
    }
}

pub fn validate_rating(rating: i64) -> Result<()> {
    if (1..=10).contains(&rating) {
        Ok(())
    } else {
        Err(Error::Validation(format!(
            "the rating must be between 1 and 10, got {rating}"
        )))
    }
}

pub fn validate_year(year: i64) -> Result<()> {
    if (1000..=2999).contains(&year) {
        Ok(())
    } else {
        Err(Error::Validation(format!(
            "the release year must be between 1000 and 2999, got {year}"
        )))
    }
}

pub fn validate_progress_unit(unit: &str) -> Result<()> {
    match unit {
        "pages" | "episodes" | "hours" => Ok(()),
        other => Err(Error::Validation(format!(
            "'{other}' is not a valid progress unit"
        ))),
    }
}

pub fn validate_local_date(value: &str) -> Result<()> {
    if timeutil::is_valid_local_date(value) {
        Ok(())
    } else {
        Err(Error::Validation(format!(
            "'{value}' is not a valid date (expected YYYY-MM-DD)"
        )))
    }
}

/// A sort key that ignores leading articles and case, so `The Matrix` files under M.
pub fn sort_title_for(title: &str) -> String {
    let lowered = title.trim().to_lowercase();
    for article in ["the ", "a ", "an "] {
        if let Some(rest) = lowered.strip_prefix(article) {
            return rest.trim().to_string();
        }
    }
    lowered
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn sort_titles_ignore_leading_articles() {
        assert_eq!(sort_title_for("The Matrix"), "matrix");
        assert_eq!(sort_title_for("A Clockwork Orange"), "clockwork orange");
        assert_eq!(sort_title_for("An Education"), "education");
        assert_eq!(sort_title_for("Dune"), "dune");
    }

    #[test]
    fn status_allowlists_are_per_media_type() {
        assert!(validate_status(MediaType::Game, "played").is_ok());
        assert!(validate_status(MediaType::Game, "watched").is_err());
        assert!(validate_status(MediaType::Movie, "watched").is_ok());
        assert!(validate_status(MediaType::Movie, "finished").is_err());
        assert!(validate_status(MediaType::Book, "read").is_ok());
        assert!(validate_status(MediaType::Show, "not_watched").is_ok());
    }

    #[test]
    fn ratings_are_integers_between_one_and_ten() {
        assert!(validate_rating(1).is_ok());
        assert!(validate_rating(10).is_ok());
        assert!(validate_rating(0).is_err());
        assert!(validate_rating(11).is_err());
    }

    #[test]
    fn categories_belong_to_shows_only() {
        assert!(validate_category(MediaType::Show, Some(ShowCategory::Anime)).is_ok());
        assert!(validate_category(MediaType::Movie, Some(ShowCategory::Tv)).is_err());
        assert!(validate_category(MediaType::Movie, None).is_ok());
    }

    #[test]
    fn patch_distinguishes_absent_from_null() {
        let absent: EntryPatch = serde_json::from_str(r#"{}"#).unwrap();
        assert!(absent.rating.is_none());

        let cleared: EntryPatch = serde_json::from_str(r#"{"rating":null}"#).unwrap();
        assert_eq!(cleared.rating, Some(None));

        let set: EntryPatch = serde_json::from_str(r#"{"rating":8}"#).unwrap();
        assert_eq!(set.rating, Some(Some(8)));
    }
}
