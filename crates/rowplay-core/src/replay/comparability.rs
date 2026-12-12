// SPDX-License-Identifier: GPL-3.0-or-later
//! Gives the comparison axis of a workout: distance or time.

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
pub(crate) fn classify_axis(workout_type: Option<&str>) -> ComparabilityAxis {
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
