// SPDX-License-Identifier: GPL-3.0-or-later
//! The view model of the Settings screen: the language picker, the
//! home-timezone picker and the unit mapping.
//!
//! QML resolves the group headers through `Tr.t`. The option labels have no
//! translation.

use rowplay_core::models::DistanceUnit;

/// One of the six UI languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Language {
    /// English.
    #[default]
    En,
    /// Chinese (simplified).
    Zh,
    /// German.
    De,
    /// Spanish.
    Es,
    /// French.
    Fr,
    /// Japanese.
    Ja,
}

impl Language {
    /// Returns the languages in the picker order.
    #[must_use]
    pub const fn all() -> [Language; 6] {
        [
            Language::En,
            Language::Zh,
            Language::De,
            Language::Es,
            Language::Fr,
            Language::Ja,
        ]
    }

    /// Parses a locale code and rejects an unknown code.
    #[must_use]
    pub fn parse(code: &str) -> Option<Language> {
        match code {
            "en" => Some(Language::En),
            "zh" => Some(Language::Zh),
            "de" => Some(Language::De),
            "es" => Some(Language::Es),
            "fr" => Some(Language::Fr),
            "ja" => Some(Language::Ja),
            _ => None,
        }
    }

    /// Returns the two-letter locale code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Language::En => "en",
            Language::Zh => "zh",
            Language::De => "de",
            Language::Es => "es",
            Language::Fr => "fr",
            Language::Ja => "ja",
        }
    }

    /// Returns the endonym for the picker.
    #[must_use]
    pub const fn endonym(self) -> &'static str {
        match self {
            Language::En => "English",
            Language::Zh => "中文",
            Language::De => "Deutsch",
            Language::Es => "Español",
            Language::Fr => "Français",
            Language::Ja => "日本語",
        }
    }

    /// Returns the stored language preference, or English if it is not
    /// valid.
    #[must_use]
    pub fn from_preference(stored: Option<&str>) -> Language {
        stored.and_then(Language::parse).unwrap_or(Language::En)
    }
}

/// A group of the timezone picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimezoneGroup {
    /// The locale message id of the group header.
    pub group_id: &'static str,
    /// The options of the group, in the picker order.
    pub options: Vec<TimezoneOption>,
}

/// One timezone option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimezoneOption {
    /// The IANA zone name, which is the stored value.
    pub value: &'static str,
    /// The display label, `(UTC±HH:MM) City`.
    pub label: &'static str,
}

/// Returns the home-timezone picker. The labels use the Unicode minus sign.
#[must_use]
pub fn timezone_options() -> [TimezoneGroup; 3] {
    [
        TimezoneGroup {
            group_id: "settings.timezoneGroupAmericas",
            options: vec![
                tz("Pacific/Honolulu", "(UTC−10:00) Honolulu"),
                tz("America/Anchorage", "(UTC−09:00) Anchorage"),
                tz("America/Los_Angeles", "(UTC−08:00) Los Angeles"),
                tz("America/Vancouver", "(UTC−08:00) Vancouver"),
                tz("America/Denver", "(UTC−07:00) Denver"),
                tz("America/Phoenix", "(UTC−07:00) Phoenix"),
                tz("America/Chicago", "(UTC−06:00) Chicago"),
                tz("America/Mexico_City", "(UTC−06:00) Mexico City"),
                tz("America/New_York", "(UTC−05:00) New York"),
                tz("America/Toronto", "(UTC−05:00) Toronto"),
                tz("America/Halifax", "(UTC−04:00) Halifax"),
                tz("America/Sao_Paulo", "(UTC−03:00) São Paulo"),
                tz("America/Argentina/Buenos_Aires", "(UTC−03:00) Buenos Aires"),
                tz("America/Santiago", "(UTC−04:00) Santiago"),
            ],
        },
        TimezoneGroup {
            group_id: "settings.timezoneGroupEuropeAfrica",
            options: vec![
                tz("Atlantic/Reykjavik", "(UTC+00:00) Reykjavik"),
                tz("Europe/London", "(UTC+00:00) London"),
                tz("Europe/Dublin", "(UTC+00:00) Dublin"),
                tz("Europe/Paris", "(UTC+01:00) Paris"),
                tz("Europe/Berlin", "(UTC+01:00) Berlin"),
                tz("Europe/Amsterdam", "(UTC+01:00) Amsterdam"),
                tz("Europe/Madrid", "(UTC+01:00) Madrid"),
                tz("Europe/Rome", "(UTC+01:00) Rome"),
                tz("Europe/Stockholm", "(UTC+01:00) Stockholm"),
                tz("Europe/Warsaw", "(UTC+01:00) Warsaw"),
                tz("Europe/Athens", "(UTC+02:00) Athens"),
                tz("Europe/Helsinki", "(UTC+02:00) Helsinki"),
                tz("Europe/Istanbul", "(UTC+03:00) Istanbul"),
                tz("Africa/Cairo", "(UTC+02:00) Cairo"),
                tz("Africa/Johannesburg", "(UTC+02:00) Johannesburg"),
                tz("Africa/Lagos", "(UTC+01:00) Lagos"),
                tz("Africa/Nairobi", "(UTC+03:00) Nairobi"),
            ],
        },
        TimezoneGroup {
            group_id: "settings.timezoneGroupAsiaPacific",
            options: vec![
                tz("Asia/Dubai", "(UTC+04:00) Dubai"),
                tz("Asia/Karachi", "(UTC+05:00) Karachi"),
                tz("Asia/Kolkata", "(UTC+05:30) Kolkata"),
                tz("Asia/Dhaka", "(UTC+06:00) Dhaka"),
                tz("Asia/Bangkok", "(UTC+07:00) Bangkok"),
                tz("Asia/Singapore", "(UTC+08:00) Singapore"),
                tz("Asia/Hong_Kong", "(UTC+08:00) Hong Kong"),
                tz("Asia/Shanghai", "(UTC+08:00) Shanghai"),
                tz("Asia/Tokyo", "(UTC+09:00) Tokyo"),
                tz("Asia/Seoul", "(UTC+09:00) Seoul"),
                tz("Australia/Perth", "(UTC+08:00) Perth"),
                tz("Australia/Adelaide", "(UTC+09:30) Adelaide"),
                tz("Australia/Sydney", "(UTC+10:00) Sydney"),
                tz("Australia/Melbourne", "(UTC+10:00) Melbourne"),
                tz("Pacific/Auckland", "(UTC+12:00) Auckland"),
                tz("Pacific/Fiji", "(UTC+12:00) Fiji"),
            ],
        },
    ]
}

const fn tz(value: &'static str, label: &'static str) -> TimezoneOption {
    TimezoneOption { value, label }
}

/// Returns `true` if `zone` is one of the picker values.
#[must_use]
pub fn is_curated_timezone(zone: &str) -> bool {
    timezone_options()
        .iter()
        .flat_map(|group| group.options.iter())
        .any(|option| option.value == zone)
}

/// The maximum filter length in characters. It is longer than each label
/// and zone name, thus a longer query matches nothing.
pub const TIMEZONE_QUERY_MAX_CHARS: usize = 64;

/// The maximum raw filter length in bytes. [`timezone_matches`] refuses a
/// longer text, for example a large paste, before a scan.
pub const TIMEZONE_QUERY_MAX_BYTES: usize = 4 * TIMEZONE_QUERY_MAX_CHARS + 64;

/// Returns the picker positions that match a typed filter.
///
/// Position 0 is the "UTC (default)" entry with the translated label
/// `default_label`. The zones follow in the order of [`timezone_options`].
/// A query matches the label or the IANA zone name. The match ignores
/// case and outer spaces. `_` matches a space and `-` matches `−`. An
/// empty query keeps all entries.
#[must_use]
pub fn timezone_matches(query: &str, default_label: &str) -> Vec<usize> {
    if query.len() > TIMEZONE_QUERY_MAX_BYTES {
        return Vec::new();
    }
    let query = query.trim();
    if query.chars().take(TIMEZONE_QUERY_MAX_CHARS + 1).count() > TIMEZONE_QUERY_MAX_CHARS {
        return Vec::new();
    }
    let needle = fold_for_matching(query);
    let keeps = |text: &str| needle.is_empty() || fold_for_matching(text).contains(&needle);
    let mut matches = Vec::new();
    if keeps(default_label) {
        matches.push(0);
    }
    let zones = timezone_options()
        .into_iter()
        .flat_map(|group| group.options);
    for (index, option) in zones.enumerate() {
        if keeps(option.label) || keeps(option.value) {
            matches.push(index + 1);
        }
    }
    matches
}

/// Folds the text: lower case, the Unicode minus to `-` and `_` to a
/// space.
fn fold_for_matching(text: &str) -> String {
    text.to_lowercase()
        .replace('\u{2212}', "-")
        .replace('_', " ")
}

/// Returns the unit picker entries in the order of the segmented control.
/// The labels `km` and `mi` have no translation.
#[must_use]
pub const fn unit_options() -> [(DistanceUnit, &'static str); 2] {
    [(DistanceUnit::Metric, "km"), (DistanceUnit::Imperial, "mi")]
}

/// Validates a stored unit string. An unknown string gives metric.
#[must_use]
pub fn unit_from_preference(stored: Option<&str>) -> DistanceUnit {
    stored
        .and_then(DistanceUnit::parse)
        .unwrap_or(DistanceUnit::Metric)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_codes_round_trip_in_web_order() {
        let codes: Vec<&str> = Language::all().iter().map(|l| l.as_str()).collect();
        assert_eq!(codes, ["en", "zh", "de", "es", "fr", "ja"]);
        for language in Language::all() {
            assert_eq!(Language::parse(language.as_str()), Some(language));
        }
        assert_eq!(Language::parse("pt"), None);
        assert_eq!(Language::parse("en-US"), None);
    }

    #[test]
    fn language_preference_falls_back_to_english() {
        assert_eq!(Language::from_preference(Some("ja")), Language::Ja);
        assert_eq!(Language::from_preference(Some("klingon")), Language::En);
        assert_eq!(Language::from_preference(None), Language::En);
    }

    #[test]
    fn endonyms_match_the_web_picker() {
        let endonyms: Vec<&str> = Language::all().iter().map(|l| l.endonym()).collect();
        assert_eq!(
            endonyms,
            [
                "English",
                "中文",
                "Deutsch",
                "Español",
                "Français",
                "日本語"
            ]
        );
    }

    #[test]
    fn timezone_groups_match_the_web_list() {
        let groups = timezone_options();
        assert_eq!(groups.len(), 3);
        assert_eq!(groups[0].group_id, "settings.timezoneGroupAmericas");
        assert_eq!(groups[1].group_id, "settings.timezoneGroupEuropeAfrica");
        assert_eq!(groups[2].group_id, "settings.timezoneGroupAsiaPacific");
        assert_eq!(groups[0].options.len(), 14);
        assert_eq!(groups[1].options.len(), 17);
        assert_eq!(groups[2].options.len(), 16);
        assert_eq!(groups[0].options[0].value, "Pacific/Honolulu");
        assert_eq!(groups[0].options[0].label, "(UTC−10:00) Honolulu");
        assert_eq!(groups[1].options[0].value, "Atlantic/Reykjavik");
        assert_eq!(groups[2].options[15].value, "Pacific/Fiji");
    }

    #[test]
    fn curated_timezone_lookup_accepts_only_listed_zones() {
        assert!(is_curated_timezone("Europe/Berlin"));
        assert!(is_curated_timezone("America/Argentina/Buenos_Aires"));
        assert!(!is_curated_timezone("Mars/Olympus_Mons"));
        assert!(!is_curated_timezone(""));
    }

    #[test]
    fn every_curated_zone_resolves_through_chrono_tz() {
        for group in timezone_options() {
            for option in group.options {
                assert!(
                    option.value.parse::<chrono_tz::Tz>().is_ok(),
                    "{} is not a chrono-tz zone",
                    option.value
                );
            }
        }
    }

    fn picker_position(zone: &str) -> usize {
        timezone_options()
            .into_iter()
            .flat_map(|group| group.options)
            .position(|option| option.value == zone)
            .expect("a curated zone")
            + 1
    }

    #[test]
    fn an_empty_timezone_filter_keeps_every_entry() {
        let all = timezone_matches("", "UTC (default)");
        assert_eq!(all, (0..=47).collect::<Vec<_>>());
        assert_eq!(timezone_matches("   ", "UTC (default)"), all);
    }

    #[test]
    fn a_timezone_filter_matches_labels_and_zone_names() {
        let new_york = picker_position("America/New_York");
        assert_eq!(timezone_matches("york", "UTC (default)"), [new_york]);
        assert_eq!(timezone_matches("NEW YORK", "UTC (default)"), [new_york]);
        assert_eq!(timezone_matches("new_york", "UTC (default)"), [new_york]);
        let americas: Vec<usize> = timezone_matches("america/", "UTC (default)");
        assert!(americas.contains(&new_york));
        assert!(!americas.contains(&picker_position("Europe/Berlin")));
        assert!(!americas.contains(&0));
    }

    #[test]
    fn a_typed_hyphen_matches_the_labels_minus_sign() {
        let hyphen = timezone_matches("-05:00", "UTC (default)");
        assert_eq!(hyphen, timezone_matches("\u{2212}05:00", "UTC (default)"));
        assert!(hyphen.contains(&picker_position("America/New_York")));
        assert!(hyphen.contains(&picker_position("America/Toronto")));
        assert!(!hyphen.contains(&picker_position("Europe/London")));
    }

    #[test]
    fn the_translated_default_entry_matches_its_own_label() {
        // Each label contains "(UTC…)".
        assert_eq!(timezone_matches("utc", "UTC (default)").len(), 48);
        assert_eq!(timezone_matches("既定", "UTC（既定）"), [0]);
        assert!(timezone_matches("既定", "UTC (default)").is_empty());
    }

    #[test]
    fn an_oversized_paste_is_refused_before_any_scan() {
        let paste = format!("york{}", " ".repeat(TIMEZONE_QUERY_MAX_BYTES));
        assert!(timezone_matches(&paste, "UTC (default)").is_empty());
        let padded = format!("{}york{}", " ".repeat(20), " ".repeat(20));
        assert_eq!(
            timezone_matches(&padded, "UTC (default)"),
            timezone_matches("york", "UTC (default)")
        );
    }

    #[test]
    fn an_overlong_timezone_filter_matches_nothing() {
        let long = "a".repeat(TIMEZONE_QUERY_MAX_CHARS + 1);
        assert!(timezone_matches(&long, &long).is_empty());
        let at_bound = "a".repeat(TIMEZONE_QUERY_MAX_CHARS);
        assert_eq!(timezone_matches(&at_bound, &at_bound), [0]);
    }

    #[test]
    fn unit_preference_round_trips_with_metric_fallback() {
        assert_eq!(
            unit_from_preference(Some("imperial")),
            DistanceUnit::Imperial
        );
        assert_eq!(unit_from_preference(Some("metric")), DistanceUnit::Metric);
        assert_eq!(unit_from_preference(Some("furlongs")), DistanceUnit::Metric);
        assert_eq!(unit_from_preference(None), DistanceUnit::Metric);
        assert_eq!(unit_options()[0].1, "km");
        assert_eq!(unit_options()[1].1, "mi");
    }
}
