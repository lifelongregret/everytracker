//! AniList export: JSON, optionally gzipped (`.json.gz`).
//!
//! Scores arrive in whatever format the account uses. Values above 10 are
//! treated as a 100-point scale and divided, because that is the only mapping
//! that keeps rankings in the right order.

use std::io::Read;

use serde_json::Value;

use super::{FileImporter, ImportRecord, clean_date, parse_year};
use crate::db::models::{MediaType, ShowCategory};
use crate::error::{Error, Result};

pub struct AniListExport;

impl FileImporter for AniListExport {
    fn id(&self) -> &'static str {
        "anilist"
    }

    fn label(&self) -> &'static str {
        "AniList JSON"
    }

    fn media_type(&self) -> MediaType {
        MediaType::Show
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["json", "gz"]
    }

    fn note(&self) -> &'static str {
        "AniList → Settings → Apps → Export (JSON, or JSON.gz)"
    }

    fn parse(&self, bytes: &[u8]) -> Result<Vec<ImportRecord>> {
        let text = decode(bytes)?;
        let payload: Value = serde_json::from_str(&text)
            .map_err(|error| Error::Validation(format!("this JSON is not readable: {error}")))?;

        let lists = payload
            .get("lists")
            .and_then(Value::as_array)
            .ok_or_else(|| {
                Error::Validation("this does not look like an AniList export: no lists".into())
            })?;

        let mut records = Vec::new();
        for list in lists {
            let Some(entries) = list.get("entries").and_then(Value::as_array) else {
                continue;
            };
            for entry in entries {
                if let Some(record) = build(entry) {
                    records.push(record);
                }
            }
        }

        Ok(records)
    }
}

fn decode(bytes: &[u8]) -> Result<String> {
    // gzip magic: 1f 8b
    if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut decoder = flate2::read::GzDecoder::new(bytes);
        let mut text = String::new();
        decoder
            .read_to_string(&mut text)
            .map_err(|error| Error::Validation(format!("could not unzip the export: {error}")))?;
        return Ok(text);
    }

    Ok(String::from_utf8_lossy(bytes).to_string())
}

fn title_of(media: &Value) -> Option<String> {
    let title = media.get("title")?;
    for key in ["english", "romaji", "native"] {
        if let Some(value) = title.get(key).and_then(Value::as_str)
            && !value.trim().is_empty()
        {
            return Some(value.to_string());
        }
    }
    None
}

fn date_of(value: Option<&Value>) -> Option<String> {
    let parts = value?;
    let year = parts.get("year").and_then(Value::as_i64)?;
    let month = parts.get("month").and_then(Value::as_i64).unwrap_or(1);
    let day = parts.get("day").and_then(Value::as_i64).unwrap_or(1);
    clean_date(&format!("{year:04}-{month:02}-{day:02}"))
}

fn build(entry: &Value) -> Option<ImportRecord> {
    let media = entry.get("media")?;
    let title = title_of(media)?;

    let mut record = ImportRecord::new(MediaType::Show, &title);
    record.category = Some(ShowCategory::Anime);
    record.release_year = media
        .pointer("/startDate/year")
        .and_then(Value::as_i64)
        .or_else(|| parse_year(""));

    let episodes = media.get("episodes").and_then(Value::as_i64).unwrap_or(0);
    let progress = entry.get("progress").and_then(Value::as_i64).unwrap_or(0);
    record.episode_count = if episodes > 0 { Some(episodes) } else { None };
    record.watched_episodes = (1..=progress.max(0)).collect();

    record.status = Some(
        match entry.get("status").and_then(Value::as_str) {
            Some("COMPLETED") => "watched",
            Some("DROPPED") => "dropped",
            _ => "not_watched",
        }
        .to_string(),
    );

    record.rating = entry
        .get("score")
        .and_then(Value::as_f64)
        .filter(|score| *score > 0.0)
        .map(|score| {
            if score > 10.0 {
                (score / 10.0).round().clamp(1.0, 10.0) as i64
            } else {
                score.round().clamp(1.0, 10.0) as i64
            }
        });

    record.started_on = date_of(entry.get("startedAt"));
    record.finished_on = date_of(entry.get("completedAt"));

    if let Some(id) = media.get("id").and_then(Value::as_i64) {
        record.external_ids.push(("anilist".into(), id.to_string()));
    }

    Some(record)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "lists": [
        { "name": "Completed", "entries": [
            { "status": "COMPLETED", "score": 95, "progress": 28,
              "startedAt": { "year": 2023, "month": 10, "day": 1 },
              "completedAt": { "year": 2024, "month": 3, "day": 24 },
              "media": { "id": 154587, "episodes": 28,
                         "title": { "romaji": "Sousou no Frieren", "english": "Frieren" },
                         "startDate": { "year": 2023 } } }
        ]},
        { "name": "Watching", "entries": [
            { "status": "CURRENT", "score": 0, "progress": 3,
              "media": { "id": 21, "episodes": 12, "title": { "romaji": "One Piece" } } }
        ]}
      ]
    }"#;

    #[test]
    fn reads_lists_and_maps_a_hundred_point_score() {
        let records = AniListExport.parse(SAMPLE.as_bytes()).unwrap();
        assert_eq!(records.len(), 2);

        let first = &records[0];
        assert_eq!(first.title, "Frieren");
        assert_eq!(first.rating, Some(10)); // 95 on a 100 point scale
        assert_eq!(first.status.as_deref(), Some("watched"));
        assert_eq!(first.started_on.as_deref(), Some("2023-10-01"));
        assert_eq!(first.finished_on.as_deref(), Some("2024-03-24"));
        assert_eq!(first.external_ids[0].0, "anilist");

        let second = &records[1];
        assert_eq!(second.rating, None); // score 0 is unrated
        assert_eq!(second.status.as_deref(), Some("not_watched"));
        assert_eq!(second.watched_episodes.len(), 3);
    }

    #[test]
    fn scores_on_a_ten_point_scale_are_left_alone() {
        let json = r#"{"lists":[{"entries":[{"status":"COMPLETED","score":7,
            "media":{"id":1,"episodes":1,"title":{"romaji":"X"}}}]}]}"#;
        let records = AniListExport.parse(json.as_bytes()).unwrap();
        assert_eq!(records[0].rating, Some(7));
    }

    #[test]
    fn a_gzipped_export_is_read() {
        use flate2::Compression;
        use flate2::write::GzEncoder;
        use std::io::Write;

        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(SAMPLE.as_bytes()).unwrap();
        let gz = encoder.finish().unwrap();

        let records = AniListExport.parse(&gz).unwrap();
        assert_eq!(records.len(), 2);
    }

    #[test]
    fn a_foreign_json_file_is_rejected() {
        let error = AniListExport.parse(b"{\"hello\":1}").unwrap_err();
        assert!(matches!(error, Error::Validation(_)));
    }
}
