// SPDX-License-Identifier: GPL-3.0-or-later
//! The dashboard view model: metric tiles, personal-best cards and two trend
//! chart series.
//! PB labels are the `distance_band` labels, which are not translated.

use rowplay_core::analytics::{
    DashboardPersonalBest, DashboardSummary, dashboard_personal_bests, distance_band,
    recent_pace_workouts,
};
use rowplay_core::formatting::{fmt_distance, fmt_distance_in, fmt_pace, fmt_time};
use rowplay_core::models::{DistanceUnit, Sport, Workout};
use rowplay_core::workout_query::pb_workout_ids;
use rowplay_qtcore::Locale;

use crate::chart::ReadoutRow;
use crate::library::workout_title;

use crate::dates::fmt_date;
use crate::role::ColorRole;

/// Metres per mile.
pub const METRES_PER_MILE: f64 = 1_609.344;

/// One dashboard metric tile.
#[derive(Debug, Clone, PartialEq)]
pub struct MetricTile {
    /// Locale message id of the label.
    pub label_id: &'static str,
    /// Value text.
    pub value_text: String,
    /// Semantic colour.
    pub role: ColorRole,
    /// Value part of the screen-reader text. QML adds the translated label.
    pub accessible_value: String,
}

/// Returns the tile row: sessions, total distance, total time, average pace.
#[must_use]
pub fn tiles(summary: &DashboardSummary, unit: DistanceUnit, locale: &Locale) -> Vec<MetricTile> {
    vec![
        MetricTile {
            label_id: "dashboard.sessions",
            value_text: summary.sessions.to_string(),
            role: ColorRole::Neutral,
            accessible_value: summary.sessions.to_string(),
        },
        MetricTile {
            label_id: "dashboard.totalDistance",
            value_text: fmt_distance_in(summary.total_distance, unit, locale),
            role: ColorRole::Distance,
            accessible_value: fmt_distance(summary.total_distance, locale),
        },
        MetricTile {
            label_id: "dashboard.totalTime",
            value_text: fmt_time(summary.total_time, false, locale),
            role: ColorRole::Duration,
            accessible_value: fmt_time(summary.total_time, false, locale),
        },
        MetricTile {
            label_id: "dashboard.avgPace",
            value_text: fmt_pace(summary.average_pace, locale),
            role: ColorRole::Pace,
            accessible_value: fmt_pace(summary.average_pace, locale),
        },
    ]
}

/// One personal-best card.
#[derive(Debug, Clone, PartialEq)]
pub struct PbCard {
    /// Workout id.
    pub id: i64,
    /// `distance_band` label ("500m", "2k", "Half", "Full").
    pub label: String,
    /// Sport display name, not translated.
    pub sport_name: &'static str,
    /// Machine key for the badge style.
    pub sport_key: &'static str,
    /// Time text with tenths.
    pub time_text: String,
    /// Pace text.
    pub pace_text: String,
    /// Short locale date.
    pub date_text: String,
}

/// Returns the PB cards.
#[must_use]
pub fn pb_cards(
    workouts: &[Workout],
    sport_filter: Option<Sport>,
    unit: DistanceUnit,
    locale: &Locale,
    home_timezone: Option<&str>,
) -> Vec<PbCard> {
    let _ = unit; // The band label shows the PB distance, not the unit.
    let pb_ids = pb_workout_ids(workouts, sport_filter);
    let bests: Vec<DashboardPersonalBest> = dashboard_personal_bests(workouts, &pb_ids);
    bests
        .iter()
        .map(|pb| PbCard {
            id: pb.id,
            label: distance_band(pb.distance).label,
            sport_name: pb.sport.display_name(),
            sport_key: crate::library::sport_key(pb.sport),
            time_text: fmt_time(pb.time, true, locale),
            pace_text: fmt_pace(pb.pace, locale),
            date_text: fmt_date(&pb.date, locale, home_timezone),
        })
        .collect()
}

/// One bar of the distance-by-sport chart.
#[derive(Debug, Clone, PartialEq)]
pub struct SportBar {
    /// Sport display name, not translated.
    pub sport_name: &'static str,
    /// Machine key for the colour style.
    pub sport_key: &'static str,
    /// Kilometres or miles.
    pub value: f64,
    /// Semantic colour.
    pub role: ColorRole,
}

/// Returns the distance-by-sport bars.
#[must_use]
pub fn by_sport_series(summary: &DashboardSummary, unit: DistanceUnit) -> Vec<SportBar> {
    summary
        .by_sport
        .iter()
        .map(|item| SportBar {
            sport_name: item.sport.display_name(),
            sport_key: crate::library::sport_key(item.sport),
            value: match unit {
                DistanceUnit::Metric => item.distance / 1_000.0,
                DistanceUnit::Imperial => item.distance / METRES_PER_MILE,
            },
            role: ColorRole::Distance,
        })
        .collect()
}

/// Returns the axis unit symbol (`km` or `mi`, not translated).
#[must_use]
pub const fn distance_axis_label(unit: DistanceUnit) -> &'static str {
    match unit {
        DistanceUnit::Metric => "km",
        DistanceUnit::Imperial => "mi",
    }
}

/// One point of the recent-pace line chart. `y` is `-pace`, thus faster is
/// up. Qt Graphs gets tick labels from Rust, not a date axis.
#[derive(Debug, Clone, PartialEq)]
pub struct PacePoint {
    /// Chronological index, from 0.
    pub x: f64,
    /// Negative pace (seconds per 500 m).
    pub y: f64,
    /// Short locale date.
    pub date_text: String,
    /// Pace text.
    pub pace_text: String,
    /// The workout of the point.
    pub workout_id: i64,
    /// The title of the workout, as in the sidebar.
    pub title: String,
}

impl PacePoint {
    /// Returns the values that the chart shows for the point.
    #[must_use]
    pub fn readout_rows(&self) -> Vec<ReadoutRow> {
        vec![
            ReadoutRow::new("replay.mDate", self.date_text.clone(), ColorRole::Neutral),
            ReadoutRow::new("replay.cPace", self.pace_text.clone(), ColorRole::Pace),
        ]
    }
}

/// Returns the recent-pace series for one sport: the last 10 workouts.
#[must_use]
pub fn recent_pace_series(
    workouts: &[Workout],
    sport: Sport,
    locale: &Locale,
    home_timezone: Option<&str>,
) -> Vec<PacePoint> {
    recent_pace_workouts(workouts, sport, 10)
        .iter()
        .enumerate()
        .map(|(index, workout)| PacePoint {
            x: index as f64,
            y: -workout.pace,
            date_text: fmt_date(&workout.date, locale, home_timezone),
            pace_text: fmt_pace(workout.pace, locale),
            workout_id: workout.id,
            title: workout_title(workout),
        })
        .collect()
}

/// Returns the pace axis domain: the valid paces with 12 % padding (3 s
/// minimum), negative. Without a valid pace, the domain is `-180…-60`.
#[must_use]
pub fn recent_pace_domain(workouts: &[Workout]) -> (f64, f64) {
    crate::strokes::pace_domain(workouts.iter().map(|workout| workout.pace))
}

/// Returns `tick_count` tick labels with equal spacing for the pace axis.
#[must_use]
pub fn pace_axis_labels(
    domain: (f64, f64),
    tick_count: usize,
    locale: &Locale,
) -> Vec<(f64, String)> {
    let (low, high) = domain;
    if tick_count < 2 || !(low.is_finite() && high.is_finite()) || high <= low {
        return Vec::new();
    }
    (0..tick_count)
        .map(|i| {
            let value = low + (high - low) * (i as f64) / ((tick_count - 1) as f64);
            (value, fmt_pace(-value, locale))
        })
        .collect()
}

/// Returns the sport of the pace chart: the sport filter, else the sport with
/// the most workouts, else rower.
#[must_use]
pub fn pace_chart_sport(workouts: &[Workout], filter: Option<Sport>) -> Sport {
    if let Some(sport) = filter {
        return sport;
    }
    let mut counts: [(Sport, usize); 3] = [(Sport::Rower, 0), (Sport::Skierg, 0), (Sport::Bike, 0)];
    for workout in workouts {
        for (sport, count) in &mut counts {
            if *sport == workout.sport {
                *count += 1;
            }
        }
    }
    // Keep the first maximum. A tie gives rower.
    let mut best = Sport::Rower;
    let mut best_count = 0;
    for (sport, count) in counts {
        if count > best_count {
            best = sport;
            best_count = count;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use rowplay_core::analytics::dashboard_summary;
    use rowplay_core::demo::mock_workouts;
    use rowplay_core::models::Workout;

    use super::*;

    #[test]
    fn tiles_render_the_demo_summary() {
        let workouts = mock_workouts();
        let summary = dashboard_summary(&workouts);
        let tiles = tiles(&summary, DistanceUnit::Metric, &Locale::c());
        assert_eq!(tiles.len(), 4);
        assert_eq!(tiles[0].label_id, "dashboard.sessions");
        assert_eq!(tiles[0].value_text, "17");
        assert_eq!(tiles[1].label_id, "dashboard.totalDistance");
        assert!(tiles[1].value_text.ends_with("km"));
        assert_eq!(tiles[2].role, ColorRole::Duration);
        assert!(tiles[2].value_text.contains(':'));
        assert_eq!(tiles[3].role, ColorRole::Pace);
        assert!(tiles[3].value_text.contains(':'));
    }

    #[test]
    fn pb_cards_use_web_band_labels() {
        let workouts = mock_workouts();
        let cards = pb_cards(&workouts, None, DistanceUnit::Metric, &Locale::c(), None);
        assert!(!cards.is_empty());
        for card in &cards {
            assert!(
                ["500m", "1k", "2k", "5k", "6k", "10k", "Half", "Full"]
                    .contains(&card.label.as_str()),
                "unexpected PB label {}",
                card.label
            );
            assert!(card.time_text.contains(':'));
            assert!(!card.date_text.is_empty());
        }
        // Sorted by distance, ascending.
        let distances: Vec<f64> = cards
            .iter()
            .map(|c| match c.label.as_str() {
                "500m" => 500.0,
                "1k" => 1000.0,
                "2k" => 2000.0,
                _ => f64::MAX,
            })
            .collect();
        let mut sorted = distances.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(distances, sorted);
    }

    #[test]
    fn by_sport_bars_convert_units() {
        let workouts = mock_workouts();
        let summary = dashboard_summary(&workouts);
        let metric = by_sport_series(&summary, DistanceUnit::Metric);
        let imperial = by_sport_series(&summary, DistanceUnit::Imperial);
        assert!(!metric.is_empty());
        for (m, i) in metric.iter().zip(imperial.iter()) {
            assert_eq!(m.sport_key, i.sport_key);
            let expected = m.value * 1_000.0 / METRES_PER_MILE;
            assert!(
                (i.value - expected).abs() < 1e-9,
                "imperial bar {} vs expected {expected}",
                i.value
            );
        }
        assert_eq!(distance_axis_label(DistanceUnit::Metric), "km");
        assert_eq!(distance_axis_label(DistanceUnit::Imperial), "mi");
    }

    #[test]
    fn pace_domain_pads_twelve_percent_with_a_three_second_floor() {
        let make = |pace: f64| {
            Workout::new(
                1,
                "2024-01-01 00:00:00",
                Sport::Rower,
                2000.0,
                pace * 4.0,
                pace,
            )
        };
        let workouts = vec![make(120.0), make(130.0)];
        let (low, high) = recent_pace_domain(&workouts);
        // padding = max((130-120)*0.12, 3) = 3
        assert!((low - (-133.0)).abs() < 1e-9, "low {low}");
        assert!((high - (-117.0)).abs() < 1e-9, "high {high}");

        let single = vec![make(120.0)];
        let (single_low, single_high) = recent_pace_domain(&single);
        assert!((single_low - (-123.0)).abs() < 1e-9);
        assert!((single_high - (-117.0)).abs() < 1e-9);

        let none = vec![Workout::new(
            1,
            "2024-01-01 00:00:00",
            Sport::Rower,
            0.0,
            0.0,
            0.0,
        )];
        assert_eq!(recent_pace_domain(&none), (-180.0, -60.0));
        assert_eq!(recent_pace_domain(&[]), (-180.0, -60.0));
    }

    #[test]
    fn pace_series_is_negated_and_chronological() {
        let workouts = mock_workouts();
        let points = recent_pace_series(&workouts, Sport::Rower, &Locale::c(), None);
        assert!(!points.is_empty());
        assert!(points.len() <= 10);
        for (index, point) in points.iter().enumerate() {
            assert_eq!(point.x, index as f64);
            assert!(point.y <= 0.0);
            assert!(point.pace_text.contains(':'));
            assert!(!point.date_text.is_empty());
            let workout = workouts
                .iter()
                .find(|workout| workout.id == point.workout_id)
                .expect("the point has a workout");
            assert_eq!(point.y, -workout.pace);
            assert_eq!(Some(&point.title), workout.workout_type.as_ref());
            let values: Vec<String> = point
                .readout_rows()
                .into_iter()
                .map(|row| row.value_text)
                .collect();
            assert_eq!(
                values,
                [
                    fmt_date(&workout.date, &Locale::c(), None),
                    fmt_pace(workout.pace, &Locale::c())
                ]
            );
        }
    }

    #[test]
    fn pace_axis_labels_format_through_core() {
        let labels = pace_axis_labels((-133.0, -117.0), 4, &Locale::c());
        assert_eq!(labels.len(), 4);
        assert_eq!(labels[0].0, -133.0);
        assert_eq!(labels[3].0, -117.0);
        assert_eq!(labels[0].1, fmt_pace(133.0, &Locale::c()));
        assert!(pace_axis_labels((-133.0, -117.0), 1, &Locale::c()).is_empty());
        assert!(pace_axis_labels((0.0, 0.0), 4, &Locale::c()).is_empty());
    }

    #[test]
    fn pace_chart_sport_prefers_the_filter_then_the_majority() {
        let workouts = mock_workouts();
        assert_eq!(pace_chart_sport(&workouts, Some(Sport::Bike)), Sport::Bike);
        let majority = pace_chart_sport(&workouts, None);
        let mut rower = 0;
        let mut skierg = 0;
        let mut bike = 0;
        for w in &workouts {
            match w.sport {
                Sport::Rower => rower += 1,
                Sport::Skierg => skierg += 1,
                Sport::Bike => bike += 1,
            }
        }
        let expected = if skierg > rower && skierg > bike {
            Sport::Skierg
        } else if bike > rower && bike > skierg {
            Sport::Bike
        } else {
            Sport::Rower
        };
        assert_eq!(majority, expected);
        assert_eq!(pace_chart_sport(&[], None), Sport::Rower);
    }
}
