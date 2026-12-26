// SPDX-License-Identifier: GPL-3.0-or-later
//! Numbers, dates and times of day in the notation of a language, from
//! `QLocale`.

use std::cell::OnceCell;

use chrono::{Datelike, NaiveDate, NaiveTime, Timelike};
use cxx::UniquePtr;
use rowplay_core::formatting::Locale;

#[cxx::bridge(namespace = "rowplay")]
mod ffi {
    unsafe extern "C++" {
        include!("rowplay-qtcore/src/locale.h");

        type QLocale;

        fn locale_new(language: &str) -> UniquePtr<QLocale>;
        fn locale_set_default(locale: &QLocale);
        fn locale_number(locale: &QLocale, value: f64, decimals: i32) -> String;
        fn locale_long_date_format(locale: &QLocale) -> String;
        fn locale_date(locale: &QLocale, year: i32, month: i32, day: i32, format: &str) -> String;
        fn locale_time(locale: &QLocale, hour: i32, minute: i32) -> String;
    }
}

/// The notation of one language: a `QLocale`.
pub struct QtLocale {
    locale: UniquePtr<ffi::QLocale>,
    /// The medium date format, at the first date.
    date_format: OnceCell<String>,
}

impl QtLocale {
    /// Returns the locale of a language code (`de`), with the territory that
    /// Qt gives for the language.
    #[must_use]
    pub fn new(language: &str) -> Self {
        QtLocale {
            locale: ffi::locale_new(language),
            date_format: OnceCell::new(),
        }
    }

    /// Makes this the default `QLocale` of the process. Qt Quick writes its
    /// numbers in this notation. A new `QQmlApplicationEngine` loads the
    /// catalogue of its language before it loads QML.
    pub fn set_default(&self) {
        ffi::locale_set_default(&self.locale);
    }
}

impl std::fmt::Debug for QtLocale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QtLocale")
            .field("date_format", &self.date_format)
            .finish_non_exhaustive()
    }
}

impl Locale for QtLocale {
    fn number(&self, value: f64, decimals: u8) -> String {
        ffi::locale_number(&self.locale, value, decimals.into())
    }

    fn date(&self, date: NaiveDate) -> String {
        let format = self
            .date_format
            .get_or_init(|| medium_date_format(&ffi::locale_long_date_format(&self.locale)));
        ffi::locale_date(
            &self.locale,
            date.year(),
            date.month().cast_signed(),
            date.day().cast_signed(),
            format,
        )
    }

    fn time(&self, time: NaiveTime) -> String {
        ffi::locale_time(
            &self.locale,
            time.hour().cast_signed(),
            time.minute().cast_signed(),
        )
    }
}

/// `QLocale` has a long and a short date, and no medium one. Returns the long
/// format without the weekday and the quoted words, and with the short name
/// of the month: `dddd, d 'de' MMMM 'de' yyyy` gives `d MMM yyyy`.
fn medium_date_format(long: &str) -> String {
    let unquoted: String = long.split('\'').step_by(2).collect();
    unquoted
        .replace("dddd,", "")
        .replace("dddd", "")
        .replace("MMMM", "MMM")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rowplay_core::formatting::fmt_pace;

    /// The medium dates of the CLDR, as `Intl.DateTimeFormat` gives them.
    #[test]
    fn dates_are_the_medium_dates_of_each_language() {
        let date = |month| NaiveDate::from_ymd_opt(2026, month, 5).expect("a date");
        for (language, march, september) in [
            ("en", "Mar 5, 2026", "Sep 5, 2026"),
            ("de", "5. März 2026", "5. Sept. 2026"),
            ("es", "5 mar 2026", "5 sept 2026"),
            ("fr", "5 mars 2026", "5 sept. 2026"),
            ("ja", "2026年3月5日", "2026年9月5日"),
            ("zh", "2026年3月5日", "2026年9月5日"),
        ] {
            let locale = QtLocale::new(language);
            assert_eq!(locale.date(date(3)), march, "{language}");
            assert_eq!(locale.date(date(9)), september, "{language}");
        }
    }

    #[test]
    fn a_decimal_has_the_sign_of_the_language_and_no_group_sign() {
        for (language, number, pace) in [
            ("en", "12345.68", "1:58.3/500m"),
            ("de", "12345,68", "1:58,3/500m"),
            ("es", "12345,68", "1:58,3/500m"),
            ("fr", "12345,68", "1:58,3/500m"),
            ("ja", "12345.68", "1:58.3/500m"),
            ("zh", "12345.68", "1:58.3/500m"),
        ] {
            let locale = QtLocale::new(language);
            assert_eq!(locale.number(12_345.678, 2), number, "{language}");
            assert_eq!(fmt_pace(118.3, &locale), pace, "{language}");
        }
        // An exact tie rounds away from zero.
        assert_eq!(QtLocale::new("en").number(0.25, 1), "0.3");
    }

    #[test]
    fn a_time_of_day_has_the_clock_of_the_language() {
        let time = NaiveTime::from_hms_opt(18, 7, 9).expect("a time");
        // English has a (narrow) no-break space before `PM`.
        let english = QtLocale::new("en").time(time);
        assert_eq!(
            english.split_whitespace().collect::<Vec<_>>(),
            ["6:07", "PM"]
        );
        for language in ["de", "es", "fr", "ja", "zh"] {
            assert_eq!(QtLocale::new(language).time(time), "18:07", "{language}");
        }
    }
}
