// SPDX-License-Identifier: GPL-3.0-or-later
//! Workout-detail view model: the header, the metric strip, the table of
//! splits or intervals and the targets read-out.
//!
//! The unit suffixes (W, Cal, bpm, spm, rpm) have no translation.

use rowplay_core::formatting::{
    Locale, fmt_distance_in, fmt_pace, fmt_time, pace_to_watts_for_sport,
};
use rowplay_core::models::{DistanceUnit, Split, Sport, WorkoutDetail};

use crate::dates::{fmt_date, fmt_time_of_day};
use crate::role::ColorRole;

/// The header of the detail view.
#[derive(Debug, Clone, PartialEq)]
pub struct DetailHeader {
    /// Logbook workout type, or the sport name.
    pub title: String,
    /// Sport display name, not translated.
    pub sport_name: &'static str,
    /// Locale short date.
    pub date_text: String,
    /// Monitor-local time of day.
    pub time_text: String,
    /// Concept2 `source` when present.
    pub source_text: String,
    /// `true` for an interval piece.
    pub is_interval: bool,
    /// Athlete comments ("" when absent).
    pub comments: String,
    /// Screen-reader line: date, time and source. QML adds the interval tag
    /// (`workout.tag.interval`).
    pub accessible_text: String,
}

/// One entry of the metric strip.
#[derive(Debug, Clone, PartialEq)]
pub struct StripMetric {
    /// Message id of the label.
    pub label_id: &'static str,
    /// Value with its unit symbol.
    pub value_text: String,
    /// Semantic colour of the value.
    pub role: ColorRole,
    /// Accessible label, if different.
    pub accessible_label_id: Option<&'static str>,
    /// Accessible value, if different (`fmt_pace`, without tenths).
    pub accessible_value: Option<String>,
}

/// One row of the table of splits or intervals.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitRow {
    /// 0-based index.
    pub index: u32,
    /// Row number: `index + 1`.
    pub number_text: String,
    /// Distance in the preferred unit, `—` on a rest row.
    pub distance_text: String,
    /// Elapsed time with tenths.
    pub time_text: String,
    /// Split pace, `—` on a rest row or without a pace.
    pub pace_text: String,
    /// Integer cadence, "-" when absent.
    pub cadence_text: String,
    /// `power_text` for the split pace.
    pub power_text: String,
    /// Integer average heart rate, "-" when absent.
    pub hr_text: String,
    /// `true` for a rest segment.
    pub is_rest: bool,
}

/// One row of the targets read-out.
#[derive(Debug, Clone, PartialEq)]
pub struct TargetRow {
    /// Message id (`replay.mTarget*`).
    pub label_id: &'static str,
    /// Target value with its unit symbol.
    pub value_text: String,
}

/// Returns the watts for a pace as text, or "-" for an input that is not
/// usable.
#[must_use]
pub fn power_text(sport: Sport, pace: f64) -> String {
    if !pace.is_finite() || pace <= 0.0 {
        return "-".to_owned();
    }
    let watts = pace_to_watts_for_sport(sport, pace);
    if !watts.is_finite() || watts < 0.0 || watts > 100_000.0 {
        return "-".to_owned();
    }
    watts.round().to_string()
}

/// Returns the detail header of a workout.
#[must_use]
pub fn header(
    detail: &WorkoutDetail,
    locale: &dyn Locale,
    home_timezone: Option<&str>,
) -> DetailHeader {
    let workout = &detail.workout;
    let title = workout
        .workout_type
        .clone()
        .unwrap_or_else(|| workout.sport.display_name().to_owned());
    let date_text = fmt_date(&workout.date, locale, home_timezone);
    let time_text = fmt_time_of_day(&workout.date, locale);
    let source_text = workout.source.clone().unwrap_or_default();

    let mut parts = vec![date_text.clone(), time_text.clone()];
    if !source_text.is_empty() {
        parts.push(source_text.clone());
    }

    DetailHeader {
        title,
        sport_name: workout.sport.display_name(),
        date_text,
        time_text,
        source_text,
        is_interval: workout.is_interval,
        comments: workout.comments.clone().unwrap_or_default(),
        accessible_text: parts.join(", "),
    }
}

/// Returns the metric strip: distance, time, pace, cadence and power, then
/// the optional calories and heart rate.
#[must_use]
pub fn metric_strip(
    detail: &WorkoutDetail,
    unit: DistanceUnit,
    locale: &dyn Locale,
) -> Vec<StripMetric> {
    let workout = &detail.workout;
    let sport = workout.sport;
    let mut strip = vec![
        StripMetric {
            label_id: "dashboard.distance",
            value_text: fmt_distance_in(workout.distance, unit, locale),
            role: ColorRole::Distance,
            accessible_label_id: None,
            accessible_value: None,
        },
        StripMetric {
            label_id: "dashboard.time",
            value_text: fmt_time(workout.time, true, locale),
            role: ColorRole::Neutral,
            accessible_label_id: None,
            accessible_value: None,
        },
        StripMetric {
            label_id: "replay.pacePer500m",
            value_text: fmt_time(workout.pace, true, locale),
            role: ColorRole::Pace,
            // The screen reader reads "Average Pace: 1:58", without tenths.
            accessible_label_id: Some("dashboard.avgPace"),
            accessible_value: Some(fmt_pace(workout.pace, locale)),
        },
        StripMetric {
            label_id: "dashboard.avgRate",
            value_text: match workout.stroke_rate {
                Some(rate) if rate.is_finite() => {
                    format!("{} {}", rate.round(), sport.cadence_unit())
                }
                _ => "-".to_owned(),
            },
            role: ColorRole::Cadence,
            accessible_label_id: None,
            accessible_value: None,
        },
        StripMetric {
            label_id: "replay.cPower",
            value_text: match power_text(sport, workout.pace) {
                watts if watts == "-" => "-".to_owned(),
                watts => format!("{watts} W"),
            },
            role: ColorRole::Watts,
            accessible_label_id: None,
            accessible_value: None,
        },
    ];
    if let Some(calories) = workout.calories_total {
        strip.push(StripMetric {
            label_id: "replay.mCalories",
            value_text: format!("{} Cal", calories.round()),
            role: ColorRole::Neutral,
            accessible_label_id: None,
            accessible_value: None,
        });
    }
    if let Some(hr) = workout.heart_rate_avg {
        strip.push(StripMetric {
            label_id: "replay.cHeart",
            value_text: format!("{} bpm", hr.round()),
            role: ColorRole::HeartRate,
            accessible_label_id: None,
            accessible_value: None,
        });
    }
    strip
}

/// Returns the rows of splits or intervals in log order.
#[must_use]
pub fn split_rows(
    detail: &WorkoutDetail,
    unit: DistanceUnit,
    locale: &dyn Locale,
) -> Vec<SplitRow> {
    let sport = detail.workout.sport;
    detail
        .splits
        .iter()
        .map(|split| split_row(split, sport, unit, locale))
        .collect()
}

fn split_row(split: &Split, sport: Sport, unit: DistanceUnit, locale: &dyn Locale) -> SplitRow {
    // The scalar `hr` is the fallback for `heart_rate.average`.
    let hr = split
        .heart_rate
        .as_ref()
        .and_then(|detail| detail.average)
        .or(split.hr);
    let is_rest = split.is_rest.unwrap_or(false);
    SplitRow {
        index: split.index,
        number_text: (u64::from(split.index) + 1).to_string(),
        distance_text: if is_rest {
            REST_PLACEHOLDER.to_owned()
        } else {
            fmt_distance_in(split.distance, unit, locale)
        },
        time_text: fmt_time(split.time, true, locale),
        // `pace > 0` is false for NaN.
        pace_text: if !is_rest && split.pace > 0.0 {
            fmt_pace(split.pace, locale)
        } else {
            REST_PLACEHOLDER.to_owned()
        },
        cadence_text: match split.spm {
            Some(cadence) if cadence.is_finite() => cadence.round().to_string(),
            _ => "-".to_owned(),
        },
        power_text: power_text(sport, split.pace),
        hr_text: match hr {
            Some(average) if average.is_finite() => (average.round() as i64).to_string(),
            _ => "-".to_owned(),
        },
        is_rest,
    }
}

/// The placeholder (an em dash) on a rest row.
const REST_PLACEHOLDER: &str = "\u{2014}";

/// Returns the title id of the splits section.
#[must_use]
pub const fn splits_section_id(is_interval: bool) -> &'static str {
    if is_interval {
        "replay.intervalBreakdown"
    } else {
        "replay.splitBreakdown"
    }
}

/// Returns the column header ids of the splits table. The power column uses
/// `replay.cPower`, because `replay.thWattMin` is watt-minutes.
#[must_use]
pub const fn split_column_ids() -> [&'static str; 7] {
    [
        "replay.thNum",
        "replay.thDist",
        "replay.thTime",
        "replay.thPace",
        "replay.thRate",
        "replay.cPower",
        "replay.thHr",
    ]
}

/// Returns the targets read-out, or no rows without targets.
#[must_use]
pub fn target_rows(detail: &WorkoutDetail, locale: &dyn Locale) -> Vec<TargetRow> {
    let Some(targets) = &detail.workout.targets else {
        return Vec::new();
    };
    let sport = detail.workout.sport;
    let mut rows = Vec::new();
    if let Some(pace) = targets.pace
        && pace.is_finite()
        && pace > 0.0
    {
        rows.push(TargetRow {
            label_id: "replay.mTargetPace",
            value_text: fmt_pace(pace, locale),
        });
    }
    if let Some(watts) = targets.watts
        && watts.is_finite()
        && watts > 0.0
    {
        rows.push(TargetRow {
            label_id: "replay.mTargetWatts",
            value_text: format!("{} W", watts.round()),
        });
    }
    if let Some(rate) = targets.stroke_rate
        && rate.is_finite()
        && rate > 0.0
    {
        rows.push(TargetRow {
            label_id: "replay.mTargetRate",
            value_text: format!("{} {}", rate.round(), sport.cadence_unit()),
        });
    }
    if let Some(zone) = targets.heart_rate_zone
        && zone.is_finite()
        && zone > 0.0
    {
        rows.push(TargetRow {
            label_id: "replay.mTargetHrZone",
            value_text: zone.round().to_string(),
        });
    }
    if let Some(calories) = targets.calories
        && calories.is_finite()
        && calories > 0.0
    {
        rows.push(TargetRow {
            label_id: "replay.mTargetCalories",
            value_text: format!("{} Cal", calories.round()),
        });
    }
    rows
}

#[cfg(test)]
mod tests {
    use rowplay_core::demo::{demo_details, mock_workout_detail};

    use rowplay_core::formatting::CLocale;

    use super::*;

    fn demo_2000m() -> WorkoutDetail {
        mock_workout_detail(1001).expect("demo 1001")
    }

    /// Rounded core watts, or "-" for an input out of bounds.
    #[test]
    fn power_text_matches_studio() {
        let rower = pace_to_watts_for_sport(Sport::Rower, 120.0);
        assert_eq!(power_text(Sport::Rower, 120.0), rower.round().to_string());
        // BikeErg uses the divisor 8.0.
        let bike = pace_to_watts_for_sport(Sport::Bike, 120.0);
        assert_eq!(power_text(Sport::Bike, 120.0), bike.round().to_string());
        assert_ne!(
            power_text(Sport::Rower, 120.0),
            power_text(Sport::Bike, 120.0)
        );
        assert_eq!(power_text(Sport::Rower, 0.0), "-");
        assert_eq!(power_text(Sport::Rower, -5.0), "-");
        assert_eq!(power_text(Sport::Rower, f64::NAN), "-");
        assert_eq!(power_text(Sport::Rower, f64::INFINITY), "-");
    }

    #[test]
    fn header_renders_the_demo_piece() {
        let detail = demo_2000m();
        let header = header(&detail, &CLocale, None);
        assert!(!header.title.is_empty());
        assert_eq!(header.sport_name, "RowErg");
        assert!(!header.date_text.is_empty());
        assert!(header.time_text.contains(':'));
        assert!(header.accessible_text.contains(&header.date_text));
    }

    #[test]
    fn an_interval_header_leaves_its_tag_to_the_translated_ui() {
        let mut detail = demo_2000m();
        detail.workout.is_interval = true;
        let header = header(&detail, &CLocale, None);
        assert!(header.is_interval);
        assert!(
            !header.accessible_text.to_lowercase().contains("interval"),
            "{}",
            header.accessible_text
        );
        assert!(header.accessible_text.starts_with(&header.date_text));
    }

    #[test]
    fn metric_strip_carries_roles_and_optional_entries() {
        let detail = demo_2000m();
        let strip = metric_strip(&detail, DistanceUnit::Metric, &CLocale);
        assert!(strip.len() >= 5);
        assert_eq!(strip[0].label_id, "dashboard.distance");
        assert_eq!(strip[0].role, ColorRole::Distance);
        assert_eq!(strip[2].label_id, "replay.pacePer500m");
        assert_eq!(
            strip[2].accessible_value.as_deref(),
            Some(fmt_pace(detail.workout.pace, &CLocale).as_str())
        );
        assert!(strip[4].value_text.ends_with('W') || strip[4].value_text == "-");

        let with_extras = demo_details()
            .into_iter()
            .find(|d| d.workout.heart_rate_avg.is_some() && d.workout.calories_total.is_some())
            .expect("demo piece with HR and calories");
        let extras_strip = metric_strip(&with_extras, DistanceUnit::Metric, &CLocale);
        assert!(
            extras_strip
                .iter()
                .any(|m| m.label_id == "replay.mCalories")
        );
        let hr = extras_strip
            .iter()
            .find(|m| m.label_id == "replay.cHeart")
            .expect("hr entry");
        assert!(hr.value_text.ends_with("bpm"));
        assert_eq!(hr.role, ColorRole::HeartRate);
    }

    #[test]
    fn split_rows_render_every_demo_split() {
        let detail = demo_2000m();
        let rows = split_rows(&detail, DistanceUnit::Metric, &CLocale);
        assert_eq!(rows.len(), detail.splits.len());
        for row in &rows {
            assert!(row.time_text.contains(':'));
            assert!(row.pace_text.contains(':') || row.pace_text == "\u{2014}");
            assert!(!row.distance_text.is_empty());
        }
        assert_eq!(splits_section_id(false), "replay.splitBreakdown");
        assert_eq!(splits_section_id(true), "replay.intervalBreakdown");
        assert_eq!(split_column_ids().len(), 7);
    }

    #[test]
    fn interval_demo_pieces_flag_rest_rows() {
        let interval = demo_details()
            .into_iter()
            .find(|d| d.workout.is_interval)
            .expect("demo interval piece");
        let rows = split_rows(&interval, DistanceUnit::Metric, &CLocale);
        assert!(!rows.is_empty());
        assert!(rows.iter().any(|r| r.is_rest));
    }

    #[test]
    fn split_rows_number_from_one_and_blank_rest_rows_like_the_web() {
        let interval = demo_details()
            .into_iter()
            .find(|d| d.workout.is_interval)
            .expect("demo interval piece");
        let rows = split_rows(&interval, DistanceUnit::Metric, &CLocale);
        for (position, row) in rows.iter().enumerate() {
            assert_eq!(row.number_text, (row.index + 1).to_string());
            assert_eq!(row.index as usize, position);
            if row.is_rest {
                assert_eq!(row.distance_text, "\u{2014}");
                assert_eq!(row.pace_text, "\u{2014}");
                assert!(row.time_text.contains(':'));
            } else {
                assert_ne!(row.distance_text, "\u{2014}");
                assert!(row.pace_text.contains(':'));
            }
        }
        assert_eq!(rows[0].number_text, "1");
    }

    #[test]
    fn targets_render_when_present() {
        let with_targets = demo_details()
            .into_iter()
            .find(|d| d.workout.targets.is_some())
            .expect("demo piece with targets");
        let rows = target_rows(&with_targets, &CLocale);
        assert!(!rows.is_empty());
        for row in &rows {
            assert!(row.label_id.starts_with("replay.mTarget"));
            assert!(!row.value_text.is_empty());
        }
        let without = demo_details()
            .into_iter()
            .find(|d| d.workout.targets.is_none())
            .expect("demo piece without targets");
        assert!(target_rows(&without, &CLocale).is_empty());
    }
}
