// SPDX-License-Identifier: GPL-3.0-or-later
//! Formats time, pace, distance and power. [`Locale`] writes each decimal
//! number, date and time of day.

use crate::models::{DistanceUnit, Sport};
use crate::num::{js_round, pad_int};
use rowplay_qtcore::Locale;

/// The text for a time or a pace that is not valid.
pub(crate) const TIME_PLACEHOLDER: &str = "--:--";
/// The text for a distance that is not valid.
pub(crate) const DISTANCE_PLACEHOLDER: &str = "--";

/// The divisor for BikeErg watts. The PM applies the cubic formula to the
/// pace per 1000 m, and the app stores sec/500 m: 2³ = 8.
pub(crate) const BIKE_WATTS_FROM_NORMALIZED_PACE_DIVISOR: f64 = 8.0;

/// 1000 ft in metres. From this distance, the imperial unit is miles.
const FEET_THRESHOLD_METRES: f64 = 304.8;
const FEET_PER_METRE: f64 = 3.28084;
const METRES_PER_MILE: f64 = 1_609.344;

/// Formats seconds as `M:SS`, as `M:SS.t` with `tenths`, or as `H:MM:SS` from
/// 1 hour. Returns the placeholder for input that is negative, not finite or
/// 1e15 hours or more.
#[must_use]
pub fn fmt_time(seconds: f64, tenths: bool, locale: &Locale) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return TIME_PLACEHOLDER.to_owned();
    }
    let hours = (seconds / 3600.0).floor();
    if hours >= 1e15 {
        return TIME_PLACEHOLDER.to_owned();
    }
    let minutes = ((seconds % 3600.0) / 60.0).floor();
    let secs = seconds % 60.0;
    if hours > 0.0 {
        return format!(
            "{}:{}:{}",
            hours as i64,
            pad_int(minutes, 2),
            pad_int(secs, 2)
        );
    }
    let secs_str = if tenths {
        format!("{:0>4}", locale.number(secs, 1))
    } else {
        pad_int(secs, 2)
    };
    format!("{}:{}", minutes as i64, secs_str)
}

/// Formats a pace in sec/500 m as `M:SS.t/500m`.
#[must_use]
pub fn fmt_pace(pace: f64, locale: &Locale) -> String {
    if !pace.is_finite() || pace <= 0.0 {
        return TIME_PLACEHOLDER.to_owned();
    }
    format!("{}/500m", fmt_time(pace, true, locale))
}

/// Formats a pace with no `/500m` suffix. Zero is valid only with
/// `allow_zero`, which is for pace differences.
#[must_use]
pub fn fmt_pace_bare(pace: f64, allow_zero: bool, locale: &Locale) -> String {
    let invalid = if allow_zero { pace < 0.0 } else { pace <= 0.0 };
    if !pace.is_finite() || invalid {
        return TIME_PLACEHOLDER.to_owned();
    }
    fmt_time(pace, true, locale)
}

/// Formats metres as `N m` below 1 km and as `X.XX km` from 1 km. Returns `--`
/// for input that is not finite.
#[must_use]
pub fn fmt_distance(metres: f64, locale: &Locale) -> String {
    if !metres.is_finite() {
        return DISTANCE_PLACEHOLDER.to_owned();
    }
    if metres >= 1000.0 {
        return format!("{} km", locale.number(metres / 1000.0, 2));
    }
    let rounded = js_round(metres);
    if rounded.abs() >= 1e15 {
        return DISTANCE_PLACEHOLDER.to_owned();
    }
    format!("{} m", rounded as i64)
}

/// Formats a distance in the athlete's unit.
///
/// The imperial output is whole feet below 1000 ft and `X.XX mi` from 1000 ft.
/// The threshold uses the absolute value.
#[must_use]
pub fn fmt_distance_in(metres: f64, unit: DistanceUnit, locale: &Locale) -> String {
    match unit {
        DistanceUnit::Metric => fmt_distance(metres, locale),
        DistanceUnit::Imperial => {
            if !metres.is_finite() {
                return DISTANCE_PLACEHOLDER.to_owned();
            }
            if metres.abs() >= FEET_THRESHOLD_METRES {
                return format!("{} mi", locale.number(metres / METRES_PER_MILE, 2));
            }
            let feet = (metres * FEET_PER_METRE).round();
            if feet.abs() >= 1e15 {
                return DISTANCE_PLACEHOLDER.to_owned();
            }
            format!("{} ft", feet as i64)
        }
    }
}

/// Returns the watts of the RowErg and SkiErg power model: 2.8 / pace³, with
/// the pace in sec/m. Returns 0 for a pace that is not valid.
#[must_use]
pub(crate) fn pace_to_watts(pace_per_500: f64) -> f64 {
    if !pace_per_500.is_finite() || pace_per_500 <= 0.0 {
        return 0.0;
    }
    let per_metre = pace_per_500 / 500.0;
    2.8 / per_metre.powf(3.0)
}

/// Returns the watts of a stored sec/500 m pace for the sport.
#[must_use]
pub fn pace_to_watts_for_sport(sport: Sport, pace_per_500: f64) -> f64 {
    let watts = pace_to_watts(pace_per_500);
    if sport == Sport::Bike {
        watts / BIKE_WATTS_FROM_NORMALIZED_PACE_DIVISOR
    } else {
        watts
    }
}

/// Returns the metres that count for a Concept2 logbook challenge. BikeErg
/// metres count as half.
#[must_use]
pub(crate) fn challenge_distance_metres(sport: Sport, distance: f64) -> f64 {
    if sport == Sport::Bike {
        distance / 2.0
    } else {
        distance
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use strum::VariantArray as _;

    #[test]
    fn fmt_time_web_cases() {
        assert_eq!(fmt_time(125.3, true, &Locale::c()), "2:05.3");
        assert_eq!(fmt_time(3661.0, false, &Locale::c()), "1:01:01");
        assert_eq!(fmt_time(f64::NAN, false, &Locale::c()), "--:--");
        assert_eq!(fmt_time(-1.0, false, &Locale::c()), "--:--");
    }

    #[test]
    fn fmt_pace_web_cases() {
        assert_eq!(fmt_pace(120.0, &Locale::c()), "2:00.0/500m");
        assert_eq!(fmt_pace_bare(0.0, true, &Locale::c()), "0:00.0");
        assert_eq!(fmt_pace_bare(0.0, false, &Locale::c()), "--:--");
        assert_eq!(fmt_pace(0.0, &Locale::c()), "--:--");
    }

    #[test]
    fn fmt_distance_web_cases() {
        assert_eq!(fmt_distance(500.0, &Locale::c()), "500 m");
        assert_eq!(fmt_distance(2500.0, &Locale::c()), "2.50 km");
    }

    #[test]
    fn pace_to_watts_web_cases() {
        assert!((pace_to_watts(120.0) - 202.55).abs() < 0.05);
        assert_eq!(pace_to_watts(0.0), 0.0);
    }

    #[test]
    fn bike_pace_normalisation() {
        // The API gives 190.0 s/1000 m, which is 95.0 s/500 m.
        let normalized = 1900.0 / 10.0 / 2.0;
        assert_eq!(normalized, 95.0);
        assert!(
            (pace_to_watts_for_sport(Sport::Bike, normalized) - pace_to_watts(95.0) / 8.0).abs()
                < 0.05
        );
    }

    #[test]
    fn challenge_distance_counts_bike_at_half() {
        assert_eq!(challenge_distance_metres(Sport::Bike, 8000.0), 4000.0);
        assert_eq!(challenge_distance_metres(Sport::Rower, 8000.0), 8000.0);
        assert_eq!(challenge_distance_metres(Sport::Skierg, 5000.0), 5000.0);
    }

    #[test]
    fn fmt_time_boundaries() {
        assert_eq!(fmt_time(0.0, false, &Locale::c()), "0:00");
        assert_eq!(fmt_time(45.0, false, &Locale::c()), "0:45");
        assert_eq!(fmt_time(125.0, false, &Locale::c()), "2:05");
        assert_eq!(fmt_time(65.3, true, &Locale::c()), "1:05.3");
        assert_eq!(fmt_time(0.0, true, &Locale::c()), "0:00.0");
        assert_eq!(fmt_time(f64::INFINITY, false, &Locale::c()), "--:--");
        assert_eq!(fmt_time(f64::MAX, false, &Locale::c()), "--:--");
        assert_eq!(fmt_time(1.0, false, &Locale::c()), "0:01");
        assert_eq!(fmt_time(59.0, false, &Locale::c()), "0:59");
        assert_eq!(fmt_time(60.0, false, &Locale::c()), "1:00");
        assert_eq!(fmt_time(61.0, false, &Locale::c()), "1:01");
        assert_eq!(fmt_time(3599.0, false, &Locale::c()), "59:59");
        assert_eq!(fmt_time(3600.0, false, &Locale::c()), "1:00:00");
        assert_eq!(fmt_time(125.0, true, &Locale::c()), "2:05.0");
        // The tenths can round up to "60.0".
        assert_eq!(fmt_time(119.96, true, &Locale::c()), "1:60.0");
    }

    #[test]
    fn fmt_pace_boundaries() {
        assert_eq!(fmt_pace(300.0, &Locale::c()), "5:00.0/500m");
        assert_eq!(fmt_pace(-1.0, &Locale::c()), "--:--");
        assert_eq!(fmt_pace(f64::INFINITY, &Locale::c()), "--:--");
        assert_eq!(fmt_pace(f64::NAN, &Locale::c()), "--:--");
    }

    #[test]
    fn fmt_distance_boundaries() {
        assert_eq!(fmt_distance(5000.0, &Locale::c()), "5.00 km");
        assert_eq!(fmt_distance(1000.0, &Locale::c()), "1.00 km");
        assert_eq!(fmt_distance(0.0, &Locale::c()), "0 m");
        assert_eq!(fmt_distance(f64::INFINITY, &Locale::c()), "--");
        assert_eq!(fmt_distance(f64::NAN, &Locale::c()), "--");
        assert_eq!(fmt_distance(1.0, &Locale::c()), "1 m");
        assert_eq!(fmt_distance(999.0, &Locale::c()), "999 m");
        assert_eq!(fmt_distance(1234.0, &Locale::c()), "1.23 km");
        assert_eq!(fmt_distance(1_000_000.0, &Locale::c()), "1000.00 km");
        assert_eq!(fmt_distance(-1.0, &Locale::c()), "-1 m");
        // `fmt_distance` compares the signed value with 1 km, thus a negative
        // distance is in metres.
        assert_eq!(fmt_distance(-1500.0, &Locale::c()), "-1500 m");
        assert_eq!(
            fmt_distance_in(5000.0, DistanceUnit::Metric, &Locale::c()),
            fmt_distance(5000.0, &Locale::c())
        );
    }

    #[test]
    fn fmt_distance_imperial() {
        assert_eq!(
            fmt_distance_in(100.0, DistanceUnit::Imperial, &Locale::c()),
            "328 ft"
        );
        assert_eq!(
            fmt_distance_in(1_609.344, DistanceUnit::Imperial, &Locale::c()),
            "1.00 mi"
        );
        assert_eq!(
            fmt_distance_in(-500.0, DistanceUnit::Imperial, &Locale::c()),
            "-0.31 mi"
        );
        assert_eq!(
            fmt_distance_in(304.8, DistanceUnit::Imperial, &Locale::c()),
            "0.19 mi"
        );
        assert_eq!(
            fmt_distance_in(304.0, DistanceUnit::Imperial, &Locale::c()),
            "997 ft"
        );
        let five_k = fmt_distance_in(5000.0, DistanceUnit::Imperial, &Locale::c());
        assert!(five_k.ends_with("mi") && five_k.starts_with("3."));
        assert_eq!(
            fmt_distance_in(0.0, DistanceUnit::Imperial, &Locale::c()),
            "0 ft"
        );
        assert_eq!(
            fmt_distance_in(f64::INFINITY, DistanceUnit::Imperial, &Locale::c()),
            "--"
        );
        assert_eq!(
            fmt_distance_in(f64::NAN, DistanceUnit::Imperial, &Locale::c()),
            "--"
        );
        assert_eq!(
            fmt_distance_in(1.0, DistanceUnit::Imperial, &Locale::c()),
            "3 ft"
        );
        assert_eq!(
            fmt_distance_in(1_000_000.0, DistanceUnit::Imperial, &Locale::c()),
            "621.37 mi"
        );
        let metric = fmt_distance_in(5000.0, DistanceUnit::Metric, &Locale::c());
        assert_ne!(metric, five_k);
        assert!(metric.ends_with("km"));
    }

    #[test]
    fn pace_to_watts_edge_cases() {
        assert!(pace_to_watts(90.0) > pace_to_watts(120.0));
        assert_eq!(pace_to_watts(-1.0), 0.0);
        assert_eq!(pace_to_watts(f64::INFINITY), 0.0);
        assert_eq!(pace_to_watts(f64::NAN), 0.0);
        assert!((pace_to_watts(600.0) - 1.62).abs() < 0.01);
        assert_eq!(
            pace_to_watts_for_sport(Sport::Rower, 120.0),
            pace_to_watts(120.0)
        );
        assert_eq!(
            pace_to_watts_for_sport(Sport::Skierg, 120.0),
            pace_to_watts(120.0)
        );
        assert_eq!(
            pace_to_watts_for_sport(Sport::Bike, 120.0),
            pace_to_watts(120.0) / BIKE_WATTS_FROM_NORMALIZED_PACE_DIVISOR
        );
        for &sport in Sport::VARIANTS {
            assert_eq!(pace_to_watts_for_sport(sport, -1.0), 0.0);
        }
        assert_eq!(BIKE_WATTS_FROM_NORMALIZED_PACE_DIVISOR, 8.0);
    }
}
