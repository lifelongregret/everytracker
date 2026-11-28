//! Letterboxd CSV: `Settings → Import & export → Export your data`.
//!
//! Ratings are half-star steps on a five-star scale; 3.5 becomes 7.

use std::collections::HashMap;

use super::{FileImporter, ImportRecord, clean_date, parse_year, scale_five_to_ten, split_tags};
use crate::db::models::MediaType;
use crate::error::{Error, Result};

pub struct Letterboxd;

impl FileImporter for Letterboxd {
    fn id(&self) -> &'static str {
        "letterboxd"
    }

    fn label(&self) -> &'static str {
        "Letterboxd CSV"
    }

    fn media_type(&self) -> MediaType {
        MediaType::Movie
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["csv"]
    }

    fn note(&self) -> &'static str {
        "Letterboxd → Settings → Import & export → Export your data"
    }

    fn parse(&self, bytes: &[u8]) -> Result<Vec<ImportRecord>> {
        let text = String::from_utf8_lossy(bytes);
        let mut reader = csv::ReaderBuilder::new()
            .flexible(true)
            .from_reader(text.as_bytes());

        let headers = reader
            .headers()
            .map_err(|error| Error::Validation(format!("this CSV has no header row: {error}")))?
            .clone();

        let index: HashMap<String, usize> = headers
            .iter()
            .enumerate()
            .map(|(position, name)| (name.trim().to_lowercase(), position))
            .collect();

        if !index.contains_key("name") || !index.contains_key("letterboxd uri") {
            return Err(Error::Validation(
                "this does not look like a Letterboxd export: no Name or Letterboxd URI column"
                    .into(),
            ));
        }

        let mut records = Vec::new();
        for row in reader.records() {
            let row = row.map_err(|error| Error::Validation(format!("bad CSV row: {error}")))?;

            let get = |name: &str| -> String {
                index
                    .get(name)
                    .and_then(|position| row.get(*position))
                    .unwrap_or_default()
                    .trim()
                    .to_string()
            };

            let title = get("name");
            if title.is_empty() {
                continue;
            }

            let mut record = ImportRecord::new(MediaType::Movie, &title);
            record.status = Some("watched".into());
            record.release_year = parse_year(&get("year"));
            record.rating = get("rating")
                .parse::<f64>()
                .ok()
                .and_then(scale_five_to_ten);
            record.finished_on =
                clean_date(&get("watched date")).or_else(|| clean_date(&get("date")));
            record.tags = split_tags(&get("tags"));

            let uri = get("letterboxd uri");
            if !uri.is_empty() {
                record.external_ids.push(("letterboxd".into(), uri));
            }

            records.push(record);
        }

        Ok(records)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const SAMPLE: &str = "Date,Name,Year,Letterboxd URI,Rating,Rewatch,Tags,Watched Date
2024-03-01,Dune: Part Two,2024,https://boxd.it/abc,4.5,false,\"epic, sci-fi\",2024-03-01
2020-01-05,Arrival,2016,https://boxd.it/def,,true,,\n";

    #[test]
    fn reads_half_star_ratings_and_dates() {
        let records = Letterboxd.parse(SAMPLE.as_bytes()).unwrap();
        assert_eq!(records.len(), 2);

        let first = &records[0];
        assert_eq!(first.title, "Dune: Part Two");
        assert_eq!(first.release_year, Some(2024));
        // 4.5 of five stars is 9 of ten.
        assert_eq!(first.rating, Some(9));
        assert_eq!(first.status.as_deref(), Some("watched"));
        assert_eq!(first.finished_on.as_deref(), Some("2024-03-01"));
        assert_eq!(first.tags, vec!["epic", "sci-fi"]);
        assert_eq!(first.external_ids[0].1, "https://boxd.it/abc");

        let second = &records[1];
        assert_eq!(second.rating, None);
        assert_eq!(second.finished_on.as_deref(), Some("2020-01-05"));
    }

    #[test]
    fn another_csv_is_rejected() {
        let error = Letterboxd.parse(b"title,year\nDune,2021\n").unwrap_err();
        assert!(matches!(error, Error::Validation(_)));
    }
}
