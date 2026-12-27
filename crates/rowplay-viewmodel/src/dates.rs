// SPDX-License-Identifier: GPL-3.0-or-later
//! The dates and the times of day of the logbook as text. [`Locale`] gives
//! their form, and this module gives their time zone.
//!
//! ISO instants use the home time zone of the caller, or UTC. Logbook strings
//! and day keys use fixed UTC.

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use rowplay_core::datetime::{day_key_epoch_millis, parse_instant_millis, parse_logbook_date_time};
use rowplay_qtcore::Locale;

/// Returns the date of a logbook string, an ISO instant or a day key.
/// Returns the input if it does not parse, or if Qt does not have the date.
#[must_use]
pub fn fmt_date(value: &str, locale: &Locale, home_timezone: Option<&str>) -> String {
    display_date(value, home_timezone)
        .and_then(|date| locale.date(date))
        .unwrap_or_else(|| value.to_owned())
}

/// Returns the time of day for epoch milliseconds. An unknown IANA
/// `timezone` gives UTC.
#[must_use]
pub fn fmt_time_from_epoch_millis(
    epoch_ms: f64,
    locale: &Locale,
    timezone: Option<&str>,
) -> String {
    in_timezone(epoch_ms, timezone).map_or_else(|| "--".to_owned(), |dt| locale.time(dt.time()))
}

/// Returns the wall-clock time of a logbook timestamp, without a zone
/// conversion. Returns an empty string for an input without a time.
#[must_use]
pub(crate) fn fmt_time_of_day(value: &str, locale: &Locale) -> String {
    parse_logbook_date_time(value)
        .and_then(rowplay_core::datetime::LogbookDateTime::to_naive)
        .map_or_else(String::new, |wall| locale.time(wall.time()))
}

fn display_date(value: &str, home_timezone: Option<&str>) -> Option<NaiveDate> {
    let instant_ms = parse_instant_millis(value);
    if instant_ms.is_finite() {
        return in_timezone(instant_ms, home_timezone).map(|dt| dt.date());
    }
    if let Some(parts) = parse_logbook_date_time(value) {
        return parts.to_naive().map(|wall| wall.date());
    }
    let key_ms = day_key_epoch_millis(value);
    if key_ms.is_finite() {
        return naive_date_from_millis(key_ms);
    }
    None
}

fn naive_date_from_millis(ms: f64) -> Option<NaiveDate> {
    DateTime::<Utc>::from_timestamp_millis(ms as i64).map(|dt| dt.date_naive())
}

/// An unset or unknown `timezone` gives UTC.
fn in_timezone(epoch_ms: f64, timezone: Option<&str>) -> Option<NaiveDateTime> {
    let naive_utc = DateTime::<Utc>::from_timestamp_millis(epoch_ms as i64)?.naive_utc();
    match timezone.and_then(|name| name.parse::<chrono_tz::Tz>().ok()) {
        Some(tz) => {
            use chrono::TimeZone as _;
            Some(tz.from_utc_datetime(&naive_utc).naive_local())
        }
        None => Some(naive_utc),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_key_and_a_logbook_string_keep_their_date() {
        assert_eq!(fmt_date("2026-01-01", &Locale::c(), None), "1 Jan 2026");
        assert_eq!(
            fmt_date("2026-03-05 06:07:08", &Locale::c(), None),
            "5 Mar 2026"
        );
        assert_eq!(
            fmt_date("2026-03-05 23:59:59", &Locale::c(), Some("Asia/Tokyo")),
            "5 Mar 2026"
        );
    }

    #[test]
    fn fmt_date_falls_back_to_the_input() {
        assert_eq!(fmt_date("not a date", &Locale::c(), None), "not a date");
        // `QDate` has no year 0.
        assert_eq!(fmt_date("0000-06-05", &Locale::c(), None), "0000-06-05");
        assert_eq!(fmt_date("0001-06-05", &Locale::c(), None), "5 Jun 0001");
    }

    #[test]
    fn a_time_from_epoch_millis_is_in_the_time_zone() {
        let ms = 1_741_154_820_000.0; // 2025-03-05T06:07:00Z
        let time = |timezone| fmt_time_from_epoch_millis(ms, &Locale::c(), timezone);
        assert_eq!(time(None), "06:07");
        assert_eq!(time(Some("UTC")), "06:07");
        assert_eq!(time(Some("Asia/Tokyo")), "15:07");
        assert_eq!(fmt_time_from_epoch_millis(1e30, &Locale::c(), None), "--");
    }

    #[test]
    fn fmt_time_of_day_reads_the_monitor_clock() {
        let time = |value| fmt_time_of_day(value, &Locale::c());
        assert_eq!(time("2026-03-05 06:07:08"), "06:07");
        assert_eq!(time("2026-03-05 23:59:59"), "23:59");
        assert_eq!(time("2026-03-05"), "");
        assert_eq!(time("garbage"), "");
    }

    #[test]
    fn fmt_date_uses_the_home_timezone_for_instants() {
        let date = |timezone| fmt_date("2026-03-05T23:30:00.000Z", &Locale::c(), timezone);
        assert_eq!(date(None), "5 Mar 2026");
        assert_eq!(date(Some("Asia/Tokyo")), "6 Mar 2026");
        assert_eq!(date(Some("Not/AZone")), "5 Mar 2026");
    }
}
