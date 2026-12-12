// SPDX-License-Identifier: GPL-3.0-or-later
//! Semantic colour roles for metrics. `Theme.qml` holds the palette
//! (`docs/design-system.md`). The view model gives each value its role as
//! the `index` integer, thus QML does not select the colour.

/// The semantic colour of a displayed value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum ColorRole {
    /// The primary text colour.
    #[default]
    Neutral = 0,
    /// Monitor Blue: distance and primary emphasis.
    Distance = 1,
    /// Duration Teal: time values.
    Duration = 2,
    /// Pace blue: pace values.
    Pace = 3,
    /// Split Orange: watts, speed and splits.
    Watts = 4,
    /// Red Zone Red: heart rate.
    HeartRate = 5,
    /// Cadence Violet: stroke rate and cadence.
    Cadence = 6,
}

impl ColorRole {
    /// Returns the integer for `Theme.metricColor(role)`.
    #[must_use]
    pub const fn index(self) -> i32 {
        self as i32
    }

    /// Returns the role for an index. An unknown value gives `Neutral`.
    #[must_use]
    pub const fn from_index(index: i32) -> ColorRole {
        match index {
            1 => ColorRole::Distance,
            2 => ColorRole::Duration,
            3 => ColorRole::Pace,
            4 => ColorRole::Watts,
            5 => ColorRole::HeartRate,
            6 => ColorRole::Cadence,
            _ => ColorRole::Neutral,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indices_round_trip() {
        for role in [
            ColorRole::Neutral,
            ColorRole::Distance,
            ColorRole::Duration,
            ColorRole::Pace,
            ColorRole::Watts,
            ColorRole::HeartRate,
            ColorRole::Cadence,
        ] {
            assert_eq!(ColorRole::from_index(role.index()), role);
        }
        assert_eq!(ColorRole::from_index(99), ColorRole::Neutral);
        assert_eq!(ColorRole::from_index(-1), ColorRole::Neutral);
    }
}
