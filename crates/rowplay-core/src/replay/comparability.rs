// SPDX-License-Identifier: GPL-3.0-or-later
//! Decides if two workouts are comparable.

use crate::analytics::{distance_band, duration_band};
use crate::models::Sport;

/// The quantity that a workout fixes: distance or time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComparabilityAxis {
    /// A fixed-distance piece, the Concept2 default.
    Distance,
    /// A timed piece (`JustRow`, `FixedTime*`).
    Time,
}

/// The markers of a time-axis `workout_type`.
///
/// The Concept2 `workout_type` does not depend on the machine. `JustRow` is
/// the only "Just*" value in the API, and it applies to all ergs. `FixedTime`
/// matches `FixedTimeSplits` and `FixedTimeInterval`.
const TIME_AXIS_MARKERS: [&str; 2] = ["JUSTROW", "FIXEDTIME"];

/// Returns the axis of a Concept2 `workout_type`.
///
/// A timed type gives the time axis. All other types give the distance axis,
/// because the Concept2 default piece has a fixed distance. This includes
/// unknown strings and the calorie, watt-minute and variable-interval types.
#[must_use]
pub fn classify_axis(workout_type: Option<&str>) -> ComparabilityAxis {
    let Some(workout_type) = workout_type else {
        return ComparabilityAxis::Distance;
    };
    let upper = workout_type.to_uppercase();
    if TIME_AXIS_MARKERS
        .iter()
        .any(|marker| upper.contains(marker))
    {
        ComparabilityAxis::Time
    } else {
        ComparabilityAxis::Distance
    }
}

/// The data of one workout for the comparison.
#[derive(Debug, Clone, PartialEq)]
pub struct ComparableContext {
    /// The machine family.
    pub sport: Sport,
    /// The total distance (m).
    pub distance: f64,
    /// The total elapsed time (s).
    pub time: f64,
    /// The Concept2 `workout_type`. A list payload can be without it.
    pub workout_type: Option<String>,
}

/// Returns true only when `a` and `b` have the same sport, the same axis and
/// the same band on that axis.
#[must_use]
pub fn are_comparable(a: &ComparableContext, b: &ComparableContext) -> bool {
    if a.sport != b.sport {
        return false;
    }
    let axis_a = classify_axis(a.workout_type.as_deref());
    let axis_b = classify_axis(b.workout_type.as_deref());
    if axis_a != axis_b {
        return false;
    }
    match axis_a {
        ComparabilityAxis::Distance => {
            distance_band(a.distance).key == distance_band(b.distance).key
        }
        ComparabilityAxis::Time => duration_band(a.time).key == duration_band(b.time).key,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(
        sport: Sport,
        distance: f64,
        time: f64,
        workout_type: Option<&str>,
    ) -> ComparableContext {
        ComparableContext {
            sport,
            distance,
            time,
            workout_type: workout_type.map(String::from),
        }
    }

    #[test]
    fn classifies_time_axis_markers() {
        assert_eq!(classify_axis(None), ComparabilityAxis::Distance);
        assert_eq!(
            classify_axis(Some("2000m test")),
            ComparabilityAxis::Distance
        );
        assert_eq!(classify_axis(Some("JustRow")), ComparabilityAxis::Time);
        assert_eq!(
            classify_axis(Some("FixedTimeSplits")),
            ComparabilityAxis::Time
        );
        assert_eq!(
            classify_axis(Some("fixedtimeinterval")),
            ComparabilityAxis::Time
        );
        // The calorie and variable types give the distance axis.
        assert_eq!(
            classify_axis(Some("FixedCalorieSplits")),
            ComparabilityAxis::Distance
        );
        assert_eq!(
            classify_axis(Some("VariableInterval")),
            ComparabilityAxis::Distance
        );
    }

    #[test]
    fn comparability_requires_same_sport_axis_and_band() {
        let a = ctx(Sport::Rower, 2000.0, 480.0, None);
        assert!(are_comparable(&a, &ctx(Sport::Rower, 2010.0, 470.0, None)));
        assert!(!are_comparable(
            &a,
            &ctx(Sport::Skierg, 2000.0, 480.0, None)
        ));
        assert!(!are_comparable(
            &a,
            &ctx(Sport::Rower, 7500.0, 1800.0, None)
        ));
        assert!(!are_comparable(
            &a,
            &ctx(Sport::Rower, 2000.0, 1800.0, Some("JustRow"))
        ));
        // The time axis uses the duration bands.
        let t = ctx(Sport::Rower, 7500.0, 1800.0, Some("JustRow"));
        assert!(are_comparable(
            &t,
            &ctx(Sport::Rower, 6500.0, 1790.0, Some("JustRow30min"))
        ));
        assert!(!are_comparable(
            &t,
            &ctx(Sport::Rower, 500.0, 120.0, Some("FixedTimeInterval"))
        ));
    }
}
