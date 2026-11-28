//! Metadata providers.
//!
//! Everything network-facing lives on this side of the bridge: the webview never
//! talks to a provider, which keeps API keys out of the JavaScript bundle and
//! avoids CORS entirely. Providers are ordinary Rust, tested against recorded
//! payloads, so no test needs the network.

pub mod anilist;
pub mod http;
pub mod openlibrary;
pub mod steam;
pub mod steamgriddb;
pub mod tmdb;

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::models::{MediaType, ShowCategory};
use crate::error::{Error, Result};
use crate::timeutil;

pub use http::{Http, ReqwestHttp};

pub const KEYRING_SERVICE: &str = "everytracker";

// ------------------------------------------------------------------ payloads

/// One row in a provider's search results.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub provider: String,
    pub external_id: String,
    pub title: String,
    pub year: Option<i64>,
    /// Authors, studios, genres — whatever the provider offers as a hint.
    pub subtitle: Option<String>,
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditDraft {
    pub role: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalIdDraft {
    pub source: String,
    pub external_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeDraft {
    pub number: i64,
    pub title: Option<String>,
    pub air_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonDraft {
    pub number: i64,
    pub title: Option<String>,
    pub episodes: Vec<EpisodeDraft>,
}

/// Everything a provider can offer about one title. The UI shows this as a
/// diff before anything is written.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderDetails {
    pub provider: String,
    pub external_id: String,
    pub title: String,
    pub original_title: Option<String>,
    pub release_year: Option<i64>,
    pub description: Option<String>,
    pub cover_url: Option<String>,
    pub runtime_minutes: Option<i64>,
    pub category: Option<ShowCategory>,
    pub credits: Vec<CreditDraft>,
    pub external_ids: Vec<ExternalIdDraft>,
    pub seasons: Vec<SeasonDraft>,
}

/// What a provider requires us to display, and where.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attribution {
    /// The exact wording when the provider dictates one.
    pub notice: Option<String>,
    pub url: String,
    pub label: String,
}

// ---------------------------------------------------------------- provider

pub trait Provider: Send + Sync {
    fn id(&self) -> &'static str;
    fn label(&self) -> &'static str;
    fn media_types(&self) -> &'static [MediaType];
    /// True when the user must supply an API key before it can be used.
    fn requires_key(&self) -> bool;
    fn attribution(&self) -> Option<Attribution> {
        None
    }
    /// Minimum gap between requests, in milliseconds.
    fn min_interval_ms(&self) -> u64;
    fn search(
        &self,
        http: &dyn Http,
        query: &str,
        media_type: MediaType,
        key: Option<&str>,
    ) -> Result<Vec<SearchHit>>;
    fn details(
        &self,
        http: &dyn Http,
        external_id: &str,
        media_type: MediaType,
        key: Option<&str>,
    ) -> Result<ProviderDetails>;
}

static OPEN_LIBRARY: openlibrary::OpenLibrary = openlibrary::OpenLibrary;
static ANILIST: anilist::AniList = anilist::AniList;
static STEAM: steam::Steam = steam::Steam;
static TMDB: tmdb::Tmdb = tmdb::Tmdb;

static ALL: [&dyn Provider; 4] = [&OPEN_LIBRARY, &ANILIST, &STEAM, &TMDB];

pub fn all() -> &'static [&'static dyn Provider] {
    &ALL
}

pub fn find(id: &str) -> Result<&'static dyn Provider> {
    all()
        .iter()
        .copied()
        .find(|provider| provider.id() == id)
        .ok_or_else(|| Error::Validation(format!("'{id}' is not a known provider")))
}

// ------------------------------------------------------------- rate limits

fn limiter(provider: &'static str) -> &'static Mutex<Instant> {
    static LIMITERS: OnceLock<
        Mutex<std::collections::HashMap<&'static str, &'static Mutex<Instant>>>,
    > = OnceLock::new();
    let map = LIMITERS.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    let mut guard = match map.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.entry(provider).or_insert_with(|| {
        Box::leak(Box::new(Mutex::new(
            Instant::now() - Duration::from_secs(60),
        )))
    })
}

/// Waits until the provider's minimum interval has elapsed. Blocking on purpose:
/// commands run on a worker thread, and a provider must not be hammered.
pub fn respect_rate_limit(provider: &dyn Provider) {
    let slot = limiter(provider.id());
    let mut last = match slot.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };

    let interval = Duration::from_millis(provider.min_interval_ms());
    let elapsed = last.elapsed();
    if elapsed < interval {
        std::thread::sleep(interval - elapsed);
    }
    *last = Instant::now();
}

// ------------------------------------------------------------------- keys

fn keyring_entry(provider: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, provider).map_err(|error| {
        Error::Internal(format!(
            "the OS keyring is not available, so keys cannot be stored ({error})"
        ))
    })
}

pub fn set_key(provider: &str, key: &str) -> Result<()> {
    let key = key.trim();
    if key.is_empty() {
        return Err(Error::Validation("the key is empty".into()));
    }
    keyring_entry(provider)?
        .set_password(key)
        .map_err(|error| Error::Internal(format!("could not store the key: {error}")))
}

pub fn clear_key(provider: &str) -> Result<()> {
    match keyring_entry(provider)?.delete_credential() {
        Ok(()) => Ok(()),
        // Deleting a key that was never stored is not a failure.
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(Error::Internal(format!(
            "could not remove the key: {error}"
        ))),
    }
}

pub fn get_key(provider: &str) -> Result<Option<String>> {
    match keyring_entry(provider)?.get_password() {
        Ok(key) => Ok(Some(key)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(Error::Internal(format!("could not read the key: {error}"))),
    }
}

/// The key a provider needs, or a message telling the user what to do.
pub fn require_key(provider: &dyn Provider) -> Result<String> {
    if let Some(key) = get_key(provider.id())? {
        return Ok(key);
    }
    Err(Error::Validation(format!(
        "{} needs an API key. Add one in Settings → Providers.",
        provider.label()
    )))
}

// ------------------------------------------------------------------ cache

/// Years, in seconds, that a cached payload stays fresh.
pub fn ttl_for(provider: &str) -> i64 {
    match provider {
        // Provider terms cap how long their data may be kept.
        "tmdb" => 90 * 24 * 60 * 60,
        // Catalogue data changes slowly; a week keeps corrections visible.
        "openlibrary" | "anilist" => 7 * 24 * 60 * 60,
        "steam" => 3 * 24 * 60 * 60,
        _ => 24 * 60 * 60,
    }
}

/// Runs `fetch` unless a fresh copy is cached. The cache is keyed by provider
/// and external id, so a repeated preview costs nothing.
pub fn cached(
    conn: &Connection,
    source: &str,
    external_id: &str,
    ttl_seconds: i64,
    fetch: impl FnOnce() -> Result<String>,
) -> Result<String> {
    let now = timeutil::now_utc_rfc3339();

    let existing: Option<(String, Option<String>)> = conn
        .query_row(
            "SELECT payload, expires_at FROM metadata_cache WHERE source = ?1 AND external_id = ?2",
            [source, external_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;

    if let Some((payload, expires_at)) = existing {
        let fresh = expires_at
            .as_deref()
            .map(|expiry| expiry > now.as_str())
            .unwrap_or(false);
        if fresh {
            return Ok(payload);
        }
    }

    let payload = fetch()?;
    let expires_at = expiry_after(ttl_seconds);

    conn.execute(
        "INSERT INTO metadata_cache (source, external_id, payload, fetched_at, expires_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (source, external_id) DO UPDATE SET
             payload = excluded.payload,
             fetched_at = excluded.fetched_at,
             expires_at = excluded.expires_at",
        rusqlite::params![source, external_id, payload, now, expires_at],
    )?;

    Ok(payload)
}

fn expiry_after(seconds: i64) -> Option<String> {
    let moment = time::OffsetDateTime::now_utc() + time::Duration::seconds(seconds);
    moment
        .format(&time::format_description::well_known::Rfc3339)
        .ok()
}

// ------------------------------------------------------------------ helpers

/// Strips tags from provider prose. Descriptions arrive as HTML from more than
/// one source, and rendering provider markup in our own UI is not acceptable.
pub fn strip_html(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut inside = false;

    for character in input.chars() {
        match character {
            '<' => inside = true,
            '>' => {
                inside = false;
                output.push(' ');
            }
            _ if !inside => output.push(character),
            _ => {}
        }
    }

    let text = output
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ");

    // Collapse runs of whitespace so paragraphs do not become walls of blanks.
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");

    // A tag boundary must not leave a space before punctuation.
    for (from, to) in [
        (" .", "."),
        (" ,", ","),
        (" !", "!"),
        (" ?", "?"),
        (" ;", ";"),
        (" :", ":"),
        (" )", ")"),
        ("( ", "("),
    ] {
        text = text.replace(from, to);
    }

    text
}

/// `2021-10-22` -> `2021`.
pub fn year_from_date(value: &str) -> Option<i64> {
    value.get(0..4).and_then(|year| year.parse().ok())
}

/// Providers disagree about where the number lives; keep only digits.
pub fn leading_number(value: &serde_json::Value) -> Option<i64> {
    match value {
        serde_json::Value::Number(number) => number.as_i64(),
        serde_json::Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

/// A JSON string that may be absent, null, or an object with a `value` field.
pub fn text_or_value(value: &serde_json::Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        return Some(text.to_string());
    }
    value
        .get("value")
        .and_then(|inner| inner.as_str())
        .map(str::to_string)
}

/// Search every provider that can answer for this media type.
///
/// Used by the quick-add box: a handful of providers is what makes the
/// suggestions usable ("Grand Theft Auto" from Steam, a book from Open Library).
/// A provider that fails or has no key is skipped rather than failing the whole
/// list, and duplicates across providers collapse to one row.
pub fn suggest(
    http: &dyn Http,
    media_type: MediaType,
    query: &str,
    limit: usize,
) -> Vec<SearchHit> {
    let query = query.trim();
    if query.len() < 2 {
        return Vec::new();
    }

    let mut hits: Vec<SearchHit> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for provider in all() {
        if !provider.media_types().contains(&media_type) {
            continue;
        }

        let key = if provider.requires_key() {
            match get_key(provider.id()) {
                Ok(Some(key)) => Some(key),
                // No key: nothing this provider can do, and nothing worth saying.
                _ => continue,
            }
        } else {
            None
        };

        respect_rate_limit(*provider);

        let Ok(found) = provider.search(http, query, media_type, key.as_deref()) else {
            continue;
        };

        for hit in found {
            let fingerprint = (hit.title.to_lowercase(), hit.year, hit.provider.clone());
            if seen.insert(fingerprint) {
                hits.push(hit);
            }
        }

        if hits.len() >= limit {
            break;
        }
    }

    hits.truncate(limit);
    hits
}

/// Fills gaps a provider's detail payload leaves, using what search already knew.
pub fn with_year_hint(mut details: ProviderDetails, year_hint: Option<i64>) -> ProviderDetails {
    if details.release_year.is_none() {
        details.release_year = year_hint;
    }
    details
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInfo {
    pub id: String,
    pub label: String,
    pub media_types: Vec<String>,
    pub requires_key: bool,
    pub has_key: bool,
    pub attribution: Option<Attribution>,
}
