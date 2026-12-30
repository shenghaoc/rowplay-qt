// SPDX-License-Identifier: GPL-3.0-or-later
//! Sidebar library view model: the workout list after the filter and the
//! sort, in day sections, with all display strings. The day sections use the
//! home time zone.

use std::collections::BTreeSet;

use rowplay_core::datetime::workout_local_day_key;
use rowplay_core::formatting::{fmt_distance_in, fmt_pace};
use rowplay_core::models::{DistanceUnit, Sport, Workout};
use rowplay_core::workout_query::{
    SortDir, WorkoutListQuery, WorkoutSortField, filter_and_sort_workouts,
};
use rowplay_qtcore::Locale;

use crate::dates::{fmt_date, fmt_time_of_day};

/// One sidebar row.
#[derive(Debug, Clone, PartialEq)]
pub struct SidebarRow {
    /// Concept2 result id (the selection key).
    pub id: i64,
    /// The logbook workout type, or the sport name.
    pub title: String,
    /// Monitor-local time of day, or an empty string without one. The date is
    /// before it if the home time zone puts the row under a different day.
    pub time_text: String,
    /// Distance in the preferred unit.
    pub distance_text: String,
    /// Pace.
    pub pace_text: String,
    /// Key for the sport badge: `rower`, `skierg` or `bike`.
    pub sport_key: &'static str,
    /// Sport display name, not translated (Concept2 trademark).
    pub sport_name: &'static str,
    /// Personal-best badge.
    pub is_pb: bool,
    /// `YYYY-MM-DD` day key in the home time zone.
    pub section: String,
    /// Locale header for `section`, on each row for the QML grouping.
    pub section_text: String,
    /// `true` on the first row of a section.
    pub is_section_start: bool,
    /// Screen-reader text.
    pub accessible_text: String,
}

/// Renders the filtered list for the sidebar. `pb_ids` is for the full
/// library (`workout_query::pb_workout_ids`), thus the filter does not
/// change the badges.
#[must_use]
pub fn sidebar_rows(
    workouts: &[Workout],
    query: &WorkoutListQuery,
    pb_ids: &BTreeSet<i64>,
    unit: DistanceUnit,
    locale: &Locale,
    home_timezone: Option<&str>,
) -> Vec<SidebarRow> {
    let filtered = filter_and_sort_workouts(workouts, query, Some(pb_ids));
    // Many rows share a day, thus the cache keeps one header for each day.
    let mut section_texts: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    let mut rows: Vec<SidebarRow> = filtered
        .iter()
        .map(|workout| {
            let section =
                workout_local_day_key(&workout.date, workout.timezone.as_deref(), home_timezone);
            let section_text = section_texts
                .entry(section.clone())
                .or_insert_with_key(|key| fmt_date(key, locale, home_timezone))
                .clone();
            sidebar_row(
                workout,
                pb_ids,
                unit,
                locale,
                home_timezone,
                (section, section_text),
            )
        })
        .collect();
    // Each row has the grouping role, thus QML makes no empty section
    // between workouts of the same day.
    let mut previous_key: Option<&str> = None;
    for row in &mut rows {
        let start = previous_key != Some(row.section.as_str());
        row.is_section_start = start;
        previous_key = Some(row.section.as_str());
    }
    rows
}

fn sidebar_row(
    workout: &Workout,
    pb_ids: &BTreeSet<i64>,
    unit: DistanceUnit,
    locale: &Locale,
    home_timezone: Option<&str>,
    (section, section_text): (String, String),
) -> SidebarRow {
    let title = workout
        .workout_type
        .clone()
        .unwrap_or_else(|| workout.sport.display_name().to_owned());
    let date_text = fmt_date(&workout.date, locale, home_timezone);
    let time_of_day = fmt_time_of_day(&workout.date, locale);
    let time_text = if date_text == section_text {
        time_of_day.clone()
    } else {
        format!("{date_text} {time_of_day}").trim_end().to_owned()
    };
    let distance_text = fmt_distance_in(workout.distance, unit, locale);
    let pace_text = fmt_pace(workout.pace, locale);
    let is_pb = pb_ids.contains(&workout.id);

    // The title is first, because it identifies the row. The sport follows
    // if it is not the title. "PB" is the badge text in each locale
    // (`dashboard.pbTag`).
    let pb_suffix = if is_pb { " PB" } else { "" };
    let sport_name = workout.sport.display_name();
    let mut spoken = vec![format!("{title}{pb_suffix}")];
    if title != sport_name {
        spoken.push(sport_name.to_owned());
    }
    spoken.push(date_text);
    if !time_of_day.is_empty() {
        spoken.push(time_of_day);
    }
    spoken.extend([distance_text.clone(), pace_text.clone()]);
    let accessible_text = spoken.join("; ");

    SidebarRow {
        id: workout.id,
        title,
        time_text,
        distance_text,
        pace_text,
        sport_key: sport_key(workout.sport),
        sport_name,
        is_pb,
        section,
        section_text,
        is_section_start: false,
        accessible_text,
    }
}

/// Returns the canonical form of a `YYYY-MM-DD` day key from a date-range
/// field: `Some(None)` for empty text, `None` for text that does not parse.
#[must_use]
pub fn normalize_day_key(text: &str) -> Option<Option<String>> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Some(None);
    }
    rowplay_core::datetime::naive_date_from_key(trimmed)
        .map(|date| Some(date.format("%Y-%m-%d").to_string()))
}

/// Returns the message id of the mistake in a date-range field, or `None` for
/// a text that [`normalize_day_key`] accepts.
#[must_use]
pub fn day_key_error(text: &str) -> Option<&'static str> {
    if normalize_day_key(text).is_some() {
        return None;
    }
    let shape = text
        .trim()
        .chars()
        .map(|c| if c.is_ascii_digit() { '0' } else { c });
    Some(if shape.eq("0000-00-00".chars()) {
        "workoutList.dateNotReal"
    } else {
        "workoutList.dateWrongFormat"
    })
}

/// Returns the key that QML uses for the badge style.
#[must_use]
pub const fn sport_key(sport: Sport) -> &'static str {
    match sport {
        Sport::Rower => "rower",
        Sport::Skierg => "skierg",
        Sport::Bike => "bike",
    }
}

/// Returns the query for a click on `field`. The same field flips the
/// direction. A new field starts descending, but pace and time start ascending (best first).
#[must_use]
pub fn toggle_sort(query: &WorkoutListQuery, field: WorkoutSortField) -> WorkoutListQuery {
    let mut next = query.clone();
    if next.sort == field {
        next.dir = match next.dir {
            SortDir::Asc => SortDir::Desc,
            SortDir::Desc => SortDir::Asc,
        };
    } else {
        next.sort = field;
        next.dir = match field {
            WorkoutSortField::Pace | WorkoutSortField::Time => SortDir::Asc,
            _ => SortDir::Desc,
        };
    }
    next
}

/// Returns the message id of a sort-field menu entry.
#[must_use]
pub const fn sort_field_id(field: WorkoutSortField) -> &'static str {
    match field {
        WorkoutSortField::Date => "workoutList.sortDate",
        WorkoutSortField::Distance => "workoutList.sortDistance",
        WorkoutSortField::Time => "workoutList.sortTime",
        WorkoutSortField::Pace => "workoutList.sortPace",
        WorkoutSortField::Power => "workoutList.sortPower",
    }
}

/// The sort fields in menu order.
#[must_use]
pub const fn sort_fields() -> [WorkoutSortField; 5] {
    [
        WorkoutSortField::Date,
        WorkoutSortField::Distance,
        WorkoutSortField::Time,
        WorkoutSortField::Pace,
        WorkoutSortField::Power,
    ]
}

#[cfg(test)]
mod tests {
    use rowplay_core::demo::mock_workouts;
    use rowplay_core::models::Sport;
    use rowplay_core::workout_query::pb_workout_ids;

    use super::*;

    fn demo_rows(unit: DistanceUnit) -> Vec<SidebarRow> {
        let workouts = mock_workouts();
        let pb_ids = pb_workout_ids(&workouts, None);
        sidebar_rows(
            &workouts,
            &WorkoutListQuery::default(),
            &pb_ids,
            unit,
            &Locale::c(),
            None,
        )
    }

    #[test]
    fn renders_every_demo_workout_with_display_strings() {
        let rows = demo_rows(DistanceUnit::Metric);
        assert_eq!(rows.len(), mock_workouts().len());
        let first = &rows[0];
        assert!(first.time_text.contains(':'));
        assert!(first.distance_text.ends_with("km") || first.distance_text.ends_with(" m"));
        assert!(first.pace_text.contains(':'));
        assert!(!first.accessible_text.is_empty());
        assert!(matches!(first.sport_key, "rower" | "skierg" | "bike"));
    }

    #[test]
    fn a_row_is_named_by_its_title_first() {
        let rows = demo_rows(DistanceUnit::Metric);
        for row in &rows {
            let parts: Vec<&str> = row.accessible_text.split("; ").collect();
            let title = if row.is_pb {
                format!("{} PB", row.title)
            } else {
                row.title.clone()
            };
            assert_eq!(parts[0], title, "{}", row.accessible_text);
            assert_eq!(
                parts[parts.len() - 3..],
                [
                    row.time_text.as_str(),
                    row.distance_text.as_str(),
                    row.pace_text.as_str()
                ]
            );
        }
        assert!(
            rows.iter().any(|row| row.is_pb),
            "the demo has personal bests"
        );

        // The text does not give the sport two times.
        let mut typed = mock_workouts()[0].clone();
        typed.workout_type = Some("2000m test".to_owned());
        let mut untyped = typed.clone();
        untyped.workout_type = None;
        let render = |workout: &Workout| {
            sidebar_rows(
                std::slice::from_ref(workout),
                &WorkoutListQuery::default(),
                &BTreeSet::new(),
                DistanceUnit::Metric,
                &Locale::c(),
                None,
            )
            .remove(0)
        };
        let sport = typed.sport.display_name();
        let typed_row = render(&typed);
        assert!(
            typed_row
                .accessible_text
                .starts_with(&format!("2000m test; {sport}; ")),
            "{}",
            typed_row.accessible_text
        );
        let untyped_row = render(&untyped);
        assert_eq!(untyped_row.title, sport);
        assert_eq!(untyped_row.accessible_text.split("; ").count(), 5);
    }

    #[test]
    fn day_sections_mark_only_the_first_row() {
        let rows = demo_rows(DistanceUnit::Metric);
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for row in &rows {
            if row.is_section_start {
                assert!(
                    seen.insert(row.section.clone()),
                    "section {} started twice",
                    row.section
                );
                assert!(!row.section_text.is_empty());
            }
        }
        assert!(rows[0].is_section_start);
    }

    #[test]
    fn same_day_workouts_share_a_heading_and_show_their_times() {
        let mut first = mock_workouts()[0].clone();
        first.date = "2026-05-27 18:40:00".to_owned();
        let mut second = first.clone();
        second.id += 1;
        second.date = "2026-05-27 06:05:00".to_owned();
        let rows = sidebar_rows(
            &[first, second],
            &WorkoutListQuery::default(),
            &BTreeSet::new(),
            DistanceUnit::Metric,
            &Locale::c(),
            None,
        );
        assert_eq!(rows.len(), 2);
        assert!(rows[0].is_section_start);
        assert!(!rows[1].is_section_start);
        assert!(!rows[0].section_text.is_empty());
        assert_eq!(rows[0].section_text, rows[1].section_text);
        assert_eq!(
            [&*rows[0].time_text, &*rows[1].time_text],
            ["18:40", "06:05"]
        );
        assert!(rows[1].accessible_text.contains("; 27 May 2026; 06:05; "));
    }

    #[test]
    fn a_workout_without_a_time_has_no_time_text() {
        let mut workout = mock_workouts()[0].clone();
        workout.date = "2026-05-27".to_owned();
        let rows = sidebar_rows(
            &[workout],
            &WorkoutListQuery::default(),
            &BTreeSet::new(),
            DistanceUnit::Metric,
            &Locale::c(),
            None,
        );
        assert_eq!(rows[0].section_text, "27 May 2026");
        assert_eq!(rows[0].time_text, "");
        assert!(!rows[0].accessible_text.contains("; ;"));
    }

    #[test]
    fn home_timezone_shifts_day_sections_for_the_late_night_workout() {
        // Demo workout 9001 logs 2024-01-14 23:30:00 in America/New_York.
        let workouts = mock_workouts();
        let late = workouts.iter().find(|w| w.id == 9001).expect("demo 9001");
        assert_eq!(late.timezone.as_deref(), Some("America/New_York"));
        let pb = BTreeSet::new();
        let query = WorkoutListQuery::default();

        let utc_rows = sidebar_rows(
            &workouts,
            &query,
            &pb,
            DistanceUnit::Metric,
            &Locale::c(),
            None,
        );
        let tokyo_rows = sidebar_rows(
            &workouts,
            &query,
            &pb,
            DistanceUnit::Metric,
            &Locale::c(),
            Some("Asia/Tokyo"),
        );
        let utc_row = utc_rows.iter().find(|r| r.id == 9001).unwrap();
        let tokyo_row = tokyo_rows.iter().find(|r| r.id == 9001).unwrap();
        // 23:30 in New York is the next day in Tokyo.
        assert_eq!(utc_row.section, "2024-01-14");
        assert_eq!(tokyo_row.section, "2024-01-15");
        // The time is that of the monitor, thus it has its own date there.
        assert_eq!(utc_row.time_text, "23:30");
        assert_eq!(tokyo_row.time_text, "14 Jan 2024 23:30");
    }

    #[test]
    fn personal_best_badges_survive_filtering() {
        let workouts = mock_workouts();
        let pb_ids = pb_workout_ids(&workouts, None);
        assert!(!pb_ids.is_empty(), "the demo set has PBs");

        let query = WorkoutListQuery {
            sport: Some(Sport::Skierg),
            ..WorkoutListQuery::default()
        };
        let rows = sidebar_rows(
            &workouts,
            &query,
            &pb_ids,
            DistanceUnit::Metric,
            &Locale::c(),
            None,
        );
        assert!(rows.iter().all(|r| r.sport_key == "skierg"));
        // The badge set comes from the full library.
        assert!(rows.iter().any(|r| r.is_pb));
    }

    #[test]
    fn imperial_rows_use_miles() {
        let rows = demo_rows(DistanceUnit::Imperial);
        assert!(
            rows.iter()
                .any(|r| r.distance_text.contains("mi") || r.distance_text.contains("ft"))
        );
    }

    #[test]
    fn toggle_sort_flips_direction_and_resets_per_field() {
        let q = WorkoutListQuery::default(); // Date, Desc
        let q2 = toggle_sort(&q, WorkoutSortField::Date);
        assert_eq!(q2.sort, WorkoutSortField::Date);
        assert_eq!(q2.dir, SortDir::Asc);
        let q3 = toggle_sort(&q2, WorkoutSortField::Date);
        assert_eq!(q3.dir, SortDir::Desc);

        let pace = toggle_sort(&q, WorkoutSortField::Pace);
        assert_eq!(pace.sort, WorkoutSortField::Pace);
        assert_eq!(pace.dir, SortDir::Asc); // best pace first
        let time = toggle_sort(&q, WorkoutSortField::Time);
        assert_eq!(time.dir, SortDir::Asc);
        let distance = toggle_sort(&q, WorkoutSortField::Distance);
        assert_eq!(distance.dir, SortDir::Desc);
        let power = toggle_sort(&q, WorkoutSortField::Power);
        assert_eq!(power.dir, SortDir::Desc);
    }

    #[test]
    fn day_key_validation_accepts_canonical_keys_only() {
        assert_eq!(normalize_day_key(""), Some(None));
        assert_eq!(normalize_day_key("   "), Some(None));
        assert_eq!(
            normalize_day_key("2024-03-05"),
            Some(Some("2024-03-05".to_owned()))
        );
        assert_eq!(normalize_day_key("2024-13-45"), None);
        assert_eq!(normalize_day_key("yesterday"), None);
    }

    #[test]
    fn a_refused_day_key_names_its_mistake() {
        for (text, error) in [
            ("", None),
            (" 2024-03-05 ", None),
            ("2026-02-30", Some("workoutList.dateNotReal")),
            ("30/02/2026", Some("workoutList.dateWrongFormat")),
        ] {
            assert_eq!(day_key_error(text), error, "{text:?}");
        }
    }

    #[test]
    fn sort_field_ids_are_web_keys() {
        for field in sort_fields() {
            let id = sort_field_id(field);
            assert!(id.starts_with("workoutList.sort"), "{id}");
        }
        assert_eq!(sort_fields().len(), 5);
    }
}
