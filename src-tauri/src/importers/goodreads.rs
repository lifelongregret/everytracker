//! Goodreads CSV: `import from Goodreads` on their site.
//!
//! Their `My Rating` is 0–5 in whole stars, so 5 becomes 10 and 0 means unrated.
//! Exclusive Shelf is the status; Bookshelves are tags.

use std::collections::HashMap;

use super::{FileImporter, ImportRecord, clean_date, parse_year, scale_five_to_ten, split_tags};
use crate::db::models::{MediaType, validate_local_date};
use crate::error::{Error, Result};

pub struct Goodreads;

fn status_for(shelf: &str) -> &'static str {
    match shelf.trim().to_lowercase().as_str() {
        // Goodreads marks a finished book "read"; "currently-reading" means started.
        "read" => "finished",
        "currently-reading" => "read",
        _ => "not_read",
    }
}

impl FileImporter for Goodreads {
    fn id(&self) -> &'static str {
        "goodreads"
    }

    fn label(&self) -> &'static str {
        "Goodreads CSV"
    }

    fn media_type(&self) -> MediaType {
        MediaType::Book
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["csv"]
    }

    fn note(&self) -> &'static str {
        "Goodreads → My Books → Import and export → Export library"
    }

    fn parse(&self, bytes: &[u8]) -> Result<Vec<ImportRecord>> {
        let text = decode(bytes);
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

        if !index.contains_key("title") {
            return Err(Error::Validation(
                "this does not look like a Goodreads export: no Title column".into(),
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

            let title = get("title");
            if title.is_empty() {
                continue;
            }

            let mut record = ImportRecord::new(MediaType::Book, &title);
            record.status = Some(status_for(&get("exclusive shelf")).to_string());
            record.rating = get("my rating")
                .parse::<f64>()
                .ok()
                .and_then(scale_five_to_ten);
            record.release_year = parse_year(&get("year published"))
                .or_else(|| parse_year(&get("original publication year")));

            // Goodreads has no page progress, but it does know the length.
            if let Ok(pages) = get("number of pages").parse::<f64>()
                && pages > 0.0
            {
                record.total_units = Some(pages);
                record.progress_unit = Some("pages".into());
            }

            record.finished_on = clean_date(&get("date read"));
            record.started_on = None;
            let review = get("my review");
            if !review.is_empty() {
                record.notes = Some(review);
            }

            let author = get("author");
            if !author.is_empty() {
                record.credits.push(("Author".into(), author));
            }

            let isbn = get("isbn13");
            if !isbn.is_empty() && isbn != "=\"\"" {
                record.external_ids.push((
                    "isbn".into(),
                    isbn.trim_matches('=').trim_matches('"').to_string(),
                ));
            }

            // Bookshelves are the user's own tags; the exclusive shelf is status.
            record.tags = split_tags(&get("bookshelves"))
                .into_iter()
                .filter(|tag| {
                    !matches!(
                        tag.to_lowercase().as_str(),
                        "read" | "currently-reading" | "to-read"
                    )
                })
                .collect();

            records.push(record);
        }

        Ok(records)
    }
}

/// Goodreads writes UTF-8, but exports from older accounts can be CP1252.
fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => bytes.iter().map(|byte| *byte as char).collect(),
    }
}

// Used by the parser above through `clean_date`, which validates.
#[allow(dead_code)]
fn is_date(value: &str) -> bool {
    validate_local_date(value).is_ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const SAMPLE: &str = "Book Id,Title,Author,Author l-f,ISBN,ISBN13,My Rating,Average Rating,Publisher,Binding,Number of Pages,Year Published,Original Publication Year,Date Read,Date Added,Bookshelves,Bookshelves with positions,Exclusive Shelf,My Review,Spoiler,Private Notes,Read Count,Owned Copies
1,Piranesi,Susanna Clarke,\"Clarke, Susanna\",,9781635575637,5,4.24,Bloomsbury,Hardcover,245,2020,2020,2021/03/12,2020/09/15,\"fantasy, favourites\",\"fantasy (#1), favourites (#2)\",read,\"A house of infinite halls.\",,true,2,1
2,To Read Later,Someone,,,=\"\",0,3.5,,Paperback,300,2019,2018,,2022/01/02,\"reading, slow\",\"reading (#1)\",to-read,,,false,1,1
";

    #[test]
    fn reads_rows_shelves_ratings_and_dates() {
        let records = Goodreads.parse(SAMPLE.as_bytes()).unwrap();
        assert_eq!(records.len(), 2);

        let first = &records[0];
        assert_eq!(first.title, "Piranesi");
        assert_eq!(first.status.as_deref(), Some("finished"));
        assert_eq!(first.rating, Some(10)); // five stars of five
        assert_eq!(first.release_year, Some(2020));
        assert_eq!(first.total_units, Some(245.0));
        assert_eq!(first.finished_on.as_deref(), Some("2021-03-12"));
        assert_eq!(first.credits[0].1, "Susanna Clarke");
        assert_eq!(first.tags, vec!["fantasy", "favourites"]);
        assert_eq!(first.external_ids[0].0, "isbn");
        assert_eq!(first.notes.as_deref(), Some("A house of infinite halls."));
    }

    #[test]
    fn an_unrated_book_and_a_to_read_shelf_map_sensibly() {
        let records = Goodreads.parse(SAMPLE.as_bytes()).unwrap();
        let second = &records[1];

        assert_eq!(second.status.as_deref(), Some("not_read"));
        assert_eq!(second.rating, None); // 0 stars means unrated
        assert!(second.finished_on.is_none());
        // The shelf itself is not a tag.
        assert_eq!(second.tags, vec!["reading", "slow"]);
        assert_eq!(second.external_ids.len(), 0);
    }

    #[test]
    fn another_csv_is_rejected() {
        let error = Goodreads.parse(b"name,year\nDune,2021\n").unwrap_err();
        assert!(matches!(error, Error::Validation(_)));
    }
}
