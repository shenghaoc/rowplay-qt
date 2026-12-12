// SPDX-License-Identifier: GPL-3.0-or-later
//! Pure analysis helpers: like-for-like bands and sport summaries.

use std::collections::BTreeSet;

use crate::formatting::challenge_distance_metres;
use crate::models::{Sport, Stroke, Workout};
use crate::personal_bests::standard_distance_matching;

/// A like-for-like distance bucket.
#[derive(Debug, Clone, PartialEq)]
pub struct DistanceBand {
    /// A stable key, for example `"2000"` or `"r3000"`.
    pub key: String,
    /// The display label, for example `"2k"` or `"3k–7k"`.
    pub label: String,
    /// The nominal distance in metres, for the sort.
    pub nominal: f64,
}

/// Returns the band of a workout distance, thus a 2k compares with a 2k.
///
/// A standard erg distance has a window of ±6 %. Other distances go into a
/// range band. The nominal of the lowest range band is 375 (rowplay#202).
#[must_use]
pub fn distance_band(metres: f64) -> DistanceBand {
    const STANDARDS: [(f64, &str); 9] = [
        (100.0, "100m"),
        (500.0, "500m"),
        (1000.0, "1k"),
        (2000.0, "2k"),
        (5000.0, "5k"),
        (6000.0, "6k"),
        (10000.0, "10k"),
        (21097.0, "Half"),
        (42195.0, "Full"),
    ];
    for (d, label) in STANDARDS {
        if (metres - d).abs() <= d * 0.06 {
            return DistanceBand {
                key: format!("{}", d as i64),
                label: label.to_owned(),
                nominal: d,
            };
        }
    }
    const RANGES: [(f64, f64, &str); 6] = [
        (0.0, 750.0, "<750m"),
        (750.0, 1500.0, "750m–1.5k"),
        (1500.0, 3000.0, "1.5k–3k"),
        (3000.0, 7000.0, "3k–7k"),
        (7000.0, 15000.0, "7k–15k"),
        (15000.0, f64::INFINITY, "15k+"),
    ];
    for (lo, hi, label) in RANGES {
        if metres >= lo && metres < hi {
            // For the lowest band `lo == 0`, and
            // `min(hi, lo * 2)` gives a nominal of 0. Thus `hi` is the upper
            // bound there (nominal 375 for `<750m`).
            let upper = if lo == 0.0 { hi } else { hi.min(lo * 2.0) };
            return DistanceBand {
                key: format!("r{}", lo as i64),
                label: label.to_owned(),
                nominal: (lo + upper) / 2.0,
            };
        }
    }
    DistanceBand {
        key: "other".to_owned(),
        label: "Other".to_owned(),
        nominal: metres,
    }
}

/// A like-for-like duration bucket.
#[derive(Debug, Clone, PartialEq)]
pub struct DurationBand {
    /// A stable key, for example `"1800"` or `"r900"`.
    pub key: String,
    /// The display label, for example `"30 min"` or `"15–40m"`.
    pub label: String,
    /// The nominal duration in seconds, for the sort.
    pub nominal: f64,
}

/// Returns the band of a workout duration, thus a 30 min piece compares
/// with a 30 min piece. It is [`distance_band`] for fixed-time pieces. A
/// standard target has a window of ±10 %.
#[must_use]
pub fn duration_band(seconds: f64) -> DurationBand {
    const STANDARDS: [(f64, &str); 5] = [
        (60.0, "1 min"),
        (240.0, "4 min"),
        (1200.0, "20 min"),
        (1800.0, "30 min"),
        (3600.0, "60 min"),
    ];
    for (s, label) in STANDARDS {
        if (seconds - s).abs() <= s * 0.1 {
            return DurationBand {
                key: format!("{}", s as i64),
                label: label.to_owned(),
                nominal: s,
            };
        }
    }
    const RANGES: [(f64, f64, &str); 6] = [
        (0.0, 90.0, "<90s"),
        (90.0, 360.0, "90s–6m"),
        (360.0, 900.0, "6–15m"),
        (900.0, 2400.0, "15–40m"),
        (2400.0, 4800.0, "40–80m"),
        (4800.0, f64::INFINITY, "80m+"),
    ];
    for (lo, hi, label) in RANGES {
        if seconds >= lo && seconds < hi {
            // For the lowest band `lo == 0`, and `min(hi, lo * 2)` gives a
            // nominal of 0. Thus `hi` is the upper bound there.
            let upper = if lo == 0.0 { hi } else { hi.min(lo * 2.0) };
            return DurationBand {
                key: format!("r{}", lo as i64),
                label: label.to_owned(),
                nominal: (lo + upper) / 2.0,
            };
        }
    }
    DurationBand {
        key: "other".to_owned(),
        label: "Other".to_owned(),
        nominal: seconds,
    }
}

/// The aggregate of the sessions of one sport.
#[derive(Debug, Clone, PartialEq)]
pub struct SportSummary {
    /// The machine family.
    pub sport: Sport,
    /// The session count.
    pub sessions: usize,
    /// The total metres.
    pub distance: f64,
    /// The total seconds.
    pub time: f64,
    /// The distance-weighted average pace (sec/500 m). 0 with no distance.
    pub avg_pace: f64,
    /// The best (lowest) average pace of the sessions of this sport. `None`
    /// if no session has a positive pace.
    pub best_pace: Option<f64>,
    /// The longest session in metres.
    pub longest: f64,
}

/// Summarises workouts by sport, with the largest total distance first.
/// Sports with equal distances stay in first-seen order.
#[must_use]
pub(crate) fn summarise_by_sport(workouts: &[Workout]) -> Vec<SportSummary> {
    let mut groups: Vec<(Sport, Vec<&Workout>)> = Vec::new();
    for workout in workouts {
        match groups.iter_mut().find(|(sport, _)| *sport == workout.sport) {
            Some((_, list)) => list.push(workout),
            None => groups.push((workout.sport, vec![workout])),
        }
    }
    let mut out: Vec<SportSummary> = groups
        .into_iter()
        .map(|(sport, list)| {
            let mut distance = 0.0;
            let mut time = 0.0;
            let mut best_pace = f64::INFINITY;
            let mut longest = f64::NEG_INFINITY;
            for w in &list {
                distance += w.distance;
                time += w.time;
                if w.pace > 0.0 && w.pace < best_pace {
                    best_pace = w.pace;
                }
                if w.distance > longest {
                    longest = w.distance;
                }
            }
            let avg_pace = if distance > 0.0 {
                time / (distance / 500.0)
            } else {
                0.0
            };
            SportSummary {
                sport,
                sessions: list.len(),
                distance,
                time,
                avg_pace,
                best_pace: if best_pace.is_finite() {
                    Some(best_pace)
                } else {
                    None
                },
                longest,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        b.distance
            .partial_cmp(&a.distance)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

/// The aggregate of the strokes of a workout.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StrokeSummary {
    /// The stroke count.
    pub count: usize,
    /// The mean pace (sec/500 m).
    pub average_pace: f64,
    /// The mean watts.
    pub average_watts: f64,
    /// The maximum watts.
    pub peak_watts: f64,
}

/// Returns the stroke aggregate in one pass.
#[must_use]
pub fn stroke_summary(strokes: &[Stroke]) -> StrokeSummary {
    if strokes.is_empty() {
        return StrokeSummary::default();
    }
    let mut total_pace = 0.0;
    let mut total_watts = 0.0;
    let mut peak_watts = f64::NEG_INFINITY;
    for stroke in strokes {
        total_pace += stroke.pace;
        total_watts += stroke.watts;
        if stroke.watts > peak_watts {
            peak_watts = stroke.watts;
        }
    }
    let count = strokes.len();
    StrokeSummary {
        count,
        average_pace: total_pace / count as f64,
        average_watts: total_watts / count as f64,
        peak_watts,
    }
}

/// The dashboard totals.
#[derive(Debug, Clone, PartialEq)]
pub struct DashboardSummary {
    /// The session count.
    pub sessions: usize,
    /// The total metres.
    pub total_distance: f64,
    /// The metres that count for Concept2 challenges (BikeErg at half).
    pub challenge_distance: f64,
    /// The total seconds.
    pub total_time: f64,
    /// The distance-weighted average pace (sec/500 m).
    pub average_pace: f64,
    /// The breakdown by sport.
    pub by_sport: Vec<SportSummary>,
}

/// Returns the dashboard totals in one pass.
#[must_use]
pub fn dashboard_summary(workouts: &[Workout]) -> DashboardSummary {
    let mut total_distance = 0.0;
    let mut challenge_distance = 0.0;
    let mut total_time = 0.0;
    for workout in workouts {
        total_distance += workout.distance;
        challenge_distance += challenge_distance_metres(workout.sport, workout.distance);
        total_time += workout.time;
    }
    let average_pace = if total_distance > 0.0 {
        total_time / (total_distance / 500.0)
    } else {
        0.0
    };
    DashboardSummary {
        sessions: workouts.len(),
        total_distance,
        challenge_distance,
        total_time,
        average_pace,
        by_sport: summarise_by_sport(workouts),
    }
}

/// A personal-best row for the dashboard.
#[derive(Debug, Clone, PartialEq)]
pub struct DashboardPersonalBest {
    /// The workout id.
    pub id: i64,
    /// The machine family.
    pub sport: Sport,
    /// The standard distance that the workout matched, in metres.
    pub distance: f64,
    /// The elapsed seconds.
    pub time: f64,
    /// The average pace (sec/500 m).
    pub pace: f64,
    /// The logbook date string.
    pub date: String,
}

/// Returns the rows for the PB card: the workouts in `pb_ids` that match a
/// standard distance. The sort is by distance ascending, then date
/// descending.
#[must_use]
pub fn dashboard_personal_bests(
    workouts: &[Workout],
    pb_ids: &BTreeSet<i64>,
) -> Vec<DashboardPersonalBest> {
    let mut rows: Vec<DashboardPersonalBest> = workouts
        .iter()
        .filter(|w| pb_ids.contains(&w.id))
        .filter_map(|w| {
            standard_distance_matching(w.distance).map(|distance| DashboardPersonalBest {
                id: w.id,
                sport: w.sport,
                distance,
                time: w.time,
                pace: w.pace,
                date: w.date.clone(),
            })
        })
        .collect();
    rows.sort_by(|a, b| {
        a.distance
            .partial_cmp(&b.distance)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.date.cmp(&a.date))
    });
    rows
}

/// Returns the latest `limit` workouts of a sport in date order.
#[must_use]
pub fn recent_pace_workouts(workouts: &[Workout], sport: Sport, limit: usize) -> Vec<&Workout> {
    if limit == 0 {
        return Vec::new();
    }
    let mut matching: Vec<&Workout> = workouts.iter().filter(|w| w.sport == sport).collect();
    matching.sort_by(|a, b| a.date.cmp(&b.date));
    let skip = matching.len().saturating_sub(limit);
    matching.split_off(skip)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::mock_workouts;

    fn workout(id: i64, sport: Sport, distance: f64, time: f64) -> Workout {
        let pace = if distance > 0.0 {
            time / (distance / 500.0)
        } else {
            0.0
        };
        Workout::new(id, "2023-11-14 22:13:20", sport, distance, time, pace)
    }

    #[test]
    fn distance_band_buckets() {
        assert_eq!(distance_band(2000.0).key, "2000");
        assert_eq!(distance_band(2003.0).key, "2000");
        assert_eq!(distance_band(2003.0).label, "2k");
        assert_eq!(distance_band(3500.0).label, "3k–7k");
        assert_eq!(distance_band(8000.0).label, "7k–15k");
        assert_eq!(distance_band(8000.0).key, "r7000");
        assert_eq!(distance_band(8000.0).nominal, 10500.0);
        assert_eq!(distance_band(300.0).key, "r0");
        assert_eq!(
            distance_band(300.0).nominal,
            375.0,
            "web rowplay#202: lowest band nominal is hi/2, not 0"
        );
        assert_eq!(distance_band(20000.0).label, "Half", "within 6% of 21097");
        assert_eq!(distance_band(17000.0).label, "15k+");
        assert_eq!(distance_band(17000.0).nominal, 22500.0);
        assert_eq!(distance_band(-5.0).key, "other");
        assert_eq!(distance_band(f64::NAN).label, "Other");
    }

    #[test]
    fn duration_band_buckets() {
        assert_eq!(duration_band(1750.0).key, "1800");
        assert_eq!(duration_band(600.0).key, "r360");
        assert_eq!(duration_band(90.0).key, "r90");
        assert_eq!(duration_band(30.0).key, "r0");
        assert_eq!(duration_band(30.0).nominal, 45.0);
        assert_eq!(duration_band(-1.0).key, "other");
        assert_eq!(duration_band(-1.0).nominal, -1.0);
        assert!(duration_band(f64::NAN).nominal.is_nan());
        assert_eq!(duration_band(f64::INFINITY).label, "Other");
    }

    #[test]
    fn summarise_by_sport_aggregates_demo_history() {
        let rows = summarise_by_sport(&mock_workouts());
        assert!(rows.len() >= 2);
        let rower = rows.iter().find(|r| r.sport == Sport::Rower).unwrap();
        assert!(rower.sessions > 0 && rower.distance > 0.0 && rower.avg_pace > 0.0);
        assert!(rows.windows(2).all(|w| w[0].distance >= w[1].distance));
    }

    #[test]
    fn summarise_by_sport_without_positive_pace() {
        let rows = summarise_by_sport(&[
            Workout::new(1, "2026-05-01 06:00:00", Sport::Rower, 2000.0, 500.0, 0.0),
            Workout::new(2, "2026-05-01 06:00:00", Sport::Rower, 1000.0, 260.0, -1.0),
        ]);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].sessions, 2);
        assert_eq!(rows[0].best_pace, None);
        assert!((rows[0].avg_pace - 760.0 / 6.0).abs() < 1e-9);
        assert_eq!(rows[0].longest, 2000.0);
    }

    #[test]
    fn summarise_by_sport_best_pace_and_longest() {
        let rows = summarise_by_sport(&[
            workout(1, Sport::Rower, 2000.0, 480.0),
            workout(2, Sport::Rower, 5000.0, 1250.0),
            workout(3, Sport::Rower, 3000.0, 690.0),
            workout(4, Sport::Skierg, 1000.0, 250.0),
        ]);
        let rower = rows.iter().find(|r| r.sport == Sport::Rower).unwrap();
        assert_eq!(rower.sessions, 3);
        assert!((rower.distance - 10_000.0).abs() < 1e-9);
        assert!((rower.time - 2420.0).abs() < 1e-9);
        assert!((rower.best_pace.unwrap() - 115.0).abs() < 1e-9);
        assert_eq!(rower.longest, 5000.0);
        let ski = rows.iter().find(|r| r.sport == Sport::Skierg).unwrap();
        assert_eq!(ski.sessions, 1);
        assert!((ski.best_pace.unwrap() - 125.0).abs() < 1e-9);
        assert_eq!(ski.longest, 1000.0);
    }

    #[test]
    fn dashboard_summary_accounts_for_bike_challenge_distance() {
        let workouts = mock_workouts();
        let summary = dashboard_summary(&workouts);
        let bike: f64 = workouts
            .iter()
            .filter(|w| w.sport == Sport::Bike)
            .map(|w| w.distance)
            .sum();
        assert_eq!(summary.sessions, workouts.len());
        assert!((summary.challenge_distance - (summary.total_distance - bike / 2.0)).abs() < 1e-6);
        assert_eq!(
            summary.by_sport.first().map(|s| s.sport),
            Some(Sport::Rower)
        );
        assert!(summary.average_pace > 0.0);
        assert_eq!(dashboard_summary(&[]).average_pace, 0.0);
    }

    #[test]
    fn stroke_summary_single_pass() {
        let strokes = [
            Stroke {
                hr: Some(150.0),
                ..Stroke::new(0.0, 0.0, 120.0, 28.0, 200.0)
            },
            Stroke {
                hr: Some(152.0),
                ..Stroke::new(2.0, 10.0, 130.0, 29.0, 240.0)
            },
            Stroke {
                hr: Some(154.0),
                ..Stroke::new(4.0, 20.0, 110.0, 30.0, 220.0)
            },
        ];
        let summary = stroke_summary(&strokes);
        assert_eq!(summary.count, 3);
        assert!((summary.average_pace - 120.0).abs() < 1e-9);
        assert!((summary.average_watts - 220.0).abs() < 1e-9);
        assert_eq!(summary.peak_watts, 240.0);
        assert_eq!(stroke_summary(&[]), StrokeSummary::default());
    }

    #[test]
    fn dashboard_personal_bests_uses_supplied_ids() {
        let workouts = [
            workout(1, Sport::Rower, 2000.0, 420.0),
            workout(2, Sport::Rower, 2000.0, 430.0),
            workout(3, Sport::Skierg, 5000.0, 1100.0),
        ];
        let pbs = dashboard_personal_bests(&workouts, &BTreeSet::from([1, 3]));
        assert_eq!(pbs.iter().map(|p| p.id).collect::<Vec<_>>(), vec![1, 3]);
        assert_eq!(
            pbs.iter().map(|p| p.sport).collect::<Vec<_>>(),
            vec![Sport::Rower, Sport::Skierg]
        );
        assert_eq!(
            pbs.iter().map(|p| p.distance).collect::<Vec<_>>(),
            vec![2000.0, 5000.0]
        );
    }

    #[test]
    fn recent_pace_workouts_returns_latest_in_date_order() {
        let mut workouts = vec![
            workout(1, Sport::Rower, 2000.0, 480.0),
            workout(2, Sport::Skierg, 2000.0, 480.0),
            workout(3, Sport::Rower, 2000.0, 480.0),
            workout(4, Sport::Rower, 2000.0, 480.0),
        ];
        for (i, w) in workouts.iter_mut().enumerate() {
            w.date = format!("2026-01-0{} 06:00:00", i + 2);
        }
        let recent = recent_pace_workouts(&workouts, Sport::Rower, 2);
        assert_eq!(recent.iter().map(|w| w.id).collect::<Vec<_>>(), vec![3, 4]);
        assert!(recent_pace_workouts(&workouts, Sport::Rower, 0).is_empty());
    }
}
