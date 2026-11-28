//! Date and time helpers.
//!
//! Two kinds of value exist, and mixing them is a bug:
//!   * local dates (`YYYY-MM-DD`) for facts about the world, and
//!   * UTC timestamps (RFC 3339) for facts about a database row.

use time::OffsetDateTime;
use time::macros::format_description;

const LOCAL_DATE: &[time::format_description::FormatItem<'static>] =
    format_description!("[year]-[month]-[day]");

/// Current instant, UTC, RFC 3339. Used for `created_at` / `updated_at`.
pub fn now_utc_rfc3339() -> String {
    OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| String::from("1970-01-01T00:00:00Z"))
}

/// True when `value` is a real calendar date in `YYYY-MM-DD` form.
pub fn is_valid_local_date(value: &str) -> bool {
    // Reject timestamps early: a local date is exactly ten characters.
    if value.len() != 10 {
        return false;
    }
    time::Date::parse(value, LOCAL_DATE).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_real_calendar_dates() {
        assert!(is_valid_local_date("2026-03-12"));
        assert!(is_valid_local_date("2024-02-29"));
    }

    #[test]
    fn rejects_invalid_dates() {
        assert!(!is_valid_local_date("2023-02-29"));
        assert!(!is_valid_local_date("2026-13-01"));
        assert!(!is_valid_local_date("2026-3-12"));
        assert!(!is_valid_local_date("2026-03-12T00:00:00Z"));
        assert!(!is_valid_local_date(""));
    }

    #[test]
    fn timestamps_look_like_rfc3339() {
        let now = now_utc_rfc3339();
        assert!(now.len() >= 20);
        assert!(now.contains('T'));
        assert!(now.ends_with('Z'));
    }
}
