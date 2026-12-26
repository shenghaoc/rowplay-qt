// SPDX-License-Identifier: GPL-3.0-or-later
//! Numeric functions that give the same results as JavaScript.
//!
//! `Math.round` rounds a half toward +∞. Rust's `f64::round` rounds a half
//! away from zero.

/// Returns `Math.round(x)`: the nearest integer, with a tie toward +∞. Returns
/// a value that is not finite with no change.
#[must_use]
pub fn js_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let floor = x.floor();
    // `x - floor` is exact for |x| < 2^52. All values of the app are in this
    // range.
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// Returns `Math.round(x * 10) / 10`.
#[must_use]
pub(crate) fn round1(x: f64) -> f64 {
    js_round(x * 10.0) / 10.0
}

/// Returns `String(Math.floor(x)).padStart(width, "0")` for a finite `x` that
/// is not negative.
#[must_use]
pub(crate) fn pad_int(x: f64, width: usize) -> String {
    let value = x.floor();
    if !value.is_finite() || value.abs() >= 1e15 {
        return format!("{value}");
    }
    format!("{:0width$}", value as i64, width = width)
}

/// Returns the mean of a slice, or `0.0` if it is empty.
#[must_use]
pub(crate) fn avg(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

/// Returns the median of a slice, or `0.0` if it is empty.
#[must_use]
pub fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        (sorted[mid - 1] + sorted[mid]) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_round_matches_math_round() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(0.499_999_999_999_999_94), 0.0);
        assert_eq!(js_round(-0.4), -0.0);
        assert!(js_round(f64::NAN).is_nan());
    }

    #[test]
    fn pad_int_pads_with_zeros() {
        assert_eq!(pad_int(5.0, 2), "05");
        assert_eq!(pad_int(59.9, 2), "59");
        assert_eq!(pad_int(123.0, 2), "123");
    }

    #[test]
    fn avg_and_median() {
        assert_eq!(avg(&[]), 0.0);
        assert_eq!(avg(&[1.0, 2.0, 3.0]), 2.0);
        assert_eq!(median(&[]), 0.0);
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&[4.0, 1.0, 2.0, 3.0]), 2.5);
    }
}
