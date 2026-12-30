// SPDX-License-Identifier: GPL-3.0-or-later
//! The readout of a chart: the point nearest to the cursor and its values.

use crate::role::ColorRole;

/// One value of a readout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadoutRow {
    /// Locale message id of the label.
    pub label_id: &'static str,
    /// Value text.
    pub value_text: String,
    /// Semantic colour.
    pub role: ColorRole,
}

impl ReadoutRow {
    pub(crate) fn new(label_id: &'static str, value_text: String, role: ColorRole) -> Self {
        ReadoutRow {
            label_id,
            value_text,
            role,
        }
    }
}

/// Returns the index of the position nearest to `x`, or `None` without a
/// finite position. Two positions at the same distance give the first.
#[must_use]
pub fn nearest_index(positions: impl IntoIterator<Item = f64>, x: f64) -> Option<usize> {
    positions
        .into_iter()
        .map(|position| (position - x).abs())
        .enumerate()
        .filter(|(_, distance)| distance.is_finite())
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_position_wins_and_a_tie_gives_the_first() {
        let positions = [0.0, 1.0, 1.0, 4.0];
        for (x, index) in [(-3.0, 0), (0.4, 0), (0.6, 1), (2.5, 1), (2.6, 3), (99.0, 3)] {
            assert_eq!(nearest_index(positions, x), Some(index), "at {x}");
        }
        assert_eq!(nearest_index([f64::NAN, 2.0], 0.0), Some(1));
        assert_eq!(nearest_index([], 0.0), None);
        assert_eq!(nearest_index(positions, f64::NAN), None);
    }
}
