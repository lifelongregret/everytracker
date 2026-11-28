//! MyAnimeList XML export.
//!
//! MAL is XML, not CSV (a common assumption), and its status codes are numbers:
//! 1 watching, 2 completed, 3 on hold, 4 dropped, 6 plan to watch. Its dates use
//! `0000-00-00` for "unset".

use quick_xml::Reader;
use quick_xml::events::Event;

use super::{FileImporter, ImportRecord, clean_date, parse_year};
use crate::db::models::{MediaType, ShowCategory};
use crate::error::{Error, Result};

pub struct MyAnimeList;

impl FileImporter for MyAnimeList {
    fn id(&self) -> &'static str {
        "mal"
    }

    fn label(&self) -> &'static str {
        "MyAnimeList XML"
    }

    fn media_type(&self) -> MediaType {
        MediaType::Show
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["xml"]
    }

    fn note(&self) -> &'static str {
        "MyAnimeList → Profile → Anime List → Export"
    }

    fn parse(&self, bytes: &[u8]) -> Result<Vec<ImportRecord>> {
        let text = String::from_utf8_lossy(bytes);
        let mut reader = Reader::from_str(&text);
        reader.config_mut().trim_text(true);

        let mut records = Vec::new();
        let mut fields: Vec<(String, String)> = Vec::new();
        let mut current: Option<String> = None;
        let mut saw_entry = false;

        loop {
            match reader.read_event() {
                Ok(Event::Start(element)) => {
                    let name = element.name().as_ref().to_string();
                    if name == "entry" {
                        fields.clear();
                        saw_entry = true;
                    } else {
                        current = Some(name);
                    }
                }
                Ok(Event::Text(text)) => {
                    if let Some(name) = current.take() {
                        fields.push((name, unescape(&text.xml10_content()).trim().to_string()));
                    }
                }
                Ok(Event::End(element)) => {
                    let name = element.name().as_ref().to_string();
                    if name == "entry" {
                        if let Some(record) = build(&fields) {
                            records.push(record);
                        }
                        fields.clear();
                    }
                    current = None;
                }
                Ok(Event::Eof) => break,
                Err(error) => {
                    return Err(Error::Validation(format!(
                        "this is not a readable MAL export: {error}"
                    )));
                }
                _ => {}
            }
        }

        if !saw_entry {
            return Err(Error::Validation(
                "this does not look like a MyAnimeList export: no <entry> elements".into(),
            ));
        }

        Ok(records)
    }
}

/// quick-xml hands back raw text; MAL titles do contain `&amp;`.
fn unescape(value: &str) -> String {
    value
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn field<'a>(fields: &'a [(String, String)], name: &str) -> &'a str {
    fields
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
        .unwrap_or("")
}

fn build(fields: &[(String, String)]) -> Option<ImportRecord> {
    let title = field(fields, "series_title");
    if title.is_empty() {
        return None;
    }

    let mut record = ImportRecord::new(MediaType::Show, title);
    record.category = Some(ShowCategory::Anime);

    let total_episodes = field(fields, "series_episodes").parse::<i64>().ok();
    let watched = field(fields, "my_watched_episodes")
        .parse::<i64>()
        .unwrap_or(0);
    record.episode_count = total_episodes;
    record.watched_episodes = (1..=watched.max(0)).collect();

    record.status = Some(
        match field(fields, "my_status") {
            "2" => "watched",
            "4" => "dropped",
            _ => "not_watched",
        }
        .to_string(),
    );

    // my_score is already 1–10 on MAL; 0 means unrated.
    record.rating = field(fields, "my_score")
        .parse::<i64>()
        .ok()
        .filter(|score| (1..=10).contains(score));

    record.started_on = clean_date(field(fields, "my_start_date"));
    record.finished_on = clean_date(field(fields, "my_finish_date"));
    record.release_year = parse_year(field(fields, "series_start"));

    // A dropped season is how "dropped" survives our rollup, which derives the
    // entry status from its seasons.
    if record.status.as_deref() == Some("dropped") {
        record.status = Some("dropped".into());
    }

    Some(record)
}

/// Parses the older flat `<myanimelist>` exports too, where entries are `<anime>`.
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<myanimelist>
  <myinfo><user_name>someone</user_name></myinfo>
  <anime>
    <entry>
      <series_title>Frieren</series_title>
      <series_type>TV</series_type>
      <series_episodes>28</series_episodes>
      <my_watched_episodes>28</my_watched_episodes>
      <my_start_date>2023-10-01</my_start_date>
      <my_finish_date>2024-03-24</my_finish_date>
      <my_score>10</my_score>
      <my_status>2</my_status>
      <series_start>2023-09-29</series_start>
    </entry>
    <entry>
      <series_title>Dropped Show</series_title>
      <series_episodes>12</series_episodes>
      <my_watched_episodes>3</my_watched_episodes>
      <my_start_date>0000-00-00</my_start_date>
      <my_finish_date>0000-00-00</my_finish_date>
      <my_score>0</my_score>
      <my_status>4</my_status>
    </entry>
  </anime>
</myanimelist>"#;

    #[test]
    fn reads_entries_statuses_and_progress() {
        let records = MyAnimeList.parse(SAMPLE.as_bytes()).unwrap();
        assert_eq!(records.len(), 2);

        let first = &records[0];
        assert_eq!(first.title, "Frieren");
        assert_eq!(first.rating, Some(10));
        assert_eq!(first.status.as_deref(), Some("watched"));
        assert_eq!(first.finished_on.as_deref(), Some("2024-03-24"));
        assert_eq!(first.release_year, Some(2023));
        assert_eq!(first.episode_count, Some(28));

        let second = &records[1];
        assert_eq!(second.status.as_deref(), Some("dropped"));
        // 0000-00-00 means unset, not a date.
        assert!(second.started_on.is_none());
        assert_eq!(second.rating, None);
        assert_eq!(second.watched_episodes.len(), 3);
    }

    #[test]
    fn one_season_is_built_with_the_watched_episodes_ticked() {
        let records = MyAnimeList.parse(SAMPLE.as_bytes()).unwrap();
        let manifest = records[1].clone().into_manifest();

        assert_eq!(manifest.seasons.len(), 1);
        let season = &manifest.seasons[0];
        assert_eq!(season.episodes.len(), 12);
        assert!(season.episodes[0..3].iter().all(|episode| episode.watched));
        assert!(season.episodes[3..].iter().all(|episode| !episode.watched));
    }

    #[test]
    fn a_foreign_xml_file_is_rejected() {
        let error = MyAnimeList.parse(b"<rss><channel/></rss>").unwrap_err();
        assert!(matches!(error, Error::Validation(_)));
    }
}
