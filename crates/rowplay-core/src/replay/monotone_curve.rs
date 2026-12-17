// SPDX-License-Identifier: GPL-3.0-or-later
//! A monotone cubic Hermite curve through logged samples.
//!
//! The replay scene reads the distance of an athlete from this curve and not
//! from the straight line of [`super::engine::sample_at`]. The speed of a
//! straight line jumps at each sample, and the speed of this curve does not.
//!
//! The slopes are those of M. Steffen, "A simple method for monotonic
//! interpolation in one dimension", Astronomy and Astrophysics 239 (1990),
//! 443-450. The slope at a knot is at most two times the smaller of the two
//! adjacent chord slopes. This has two results:
//!
//! - The curve does not go back and does not go out of the range of the two
//!   adjacent samples.
//! - Between two samples that are `h` apart in value, the curve is at most
//!   `h / 4` from the straight line ([`DEVIATION_LIMIT`]).
//!
//! The code is in the project because no crate passes the rule of ADR 0007.
//! `scirs2-interpolate` is the one with many users. It brings file I/O, a
//! clock and global state, which `rowplay-core` does not permit, and its
//! PCHIP reads out of bounds for two samples.

/// The largest distance of the curve from the straight line between two
/// adjacent samples, as a fraction of the difference of their values.
///
/// With the chord slope `s` and the end slopes from 0 to `2s`, the
/// difference for the fraction `u` is at most `s · u(1 − u)` times the
/// interval, and its maximum is at `u = 1/2`.
pub const DEVIATION_LIMIT: f64 = 0.25;

/// One knot of a curve: a value and the slope there.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Knot {
    at: f64,
    value: f64,
    slope: f64,
}

/// The value and the slope of a curve at one point.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CurvePoint {
    /// The value.
    pub value: f64,
    /// The slope: a speed for a distance over time.
    pub slope: f64,
}

/// A curve that never decreases.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MonotoneCurve {
    knots: Vec<Knot>,
}

impl MonotoneCurve {
    /// Makes the curve through `samples`, pairs of a position and a value in
    /// the order of the log.
    ///
    /// The samples are cleaned first:
    ///
    /// - A sample that is not finite goes out.
    /// - A sample that goes back in position or in value goes out.
    /// - Of the samples at one position, the last one stays, which has the
    ///   largest value.
    ///
    /// Two samples with one value stay. Between them the curve is level.
    #[must_use]
    pub fn new(samples: impl IntoIterator<Item = (f64, f64)>) -> Self {
        let mut knots: Vec<Knot> = Vec::new();
        for (at, value) in samples {
            if !at.is_finite() || !value.is_finite() {
                continue;
            }
            match knots.last_mut() {
                Some(last) if at < last.at || value < last.value => {}
                Some(last) if at == last.at => last.value = value,
                _ => knots.push(Knot {
                    at,
                    value,
                    slope: 0.0,
                }),
            }
        }
        let chord = |a: &Knot, b: &Knot| (b.at - a.at, (b.value - a.value) / (b.at - a.at));
        let slopes: Vec<f64> = (0..knots.len())
            .map(|i| {
                let before = i
                    .checked_sub(1)
                    .map(|previous| chord(&knots[previous], &knots[i]));
                let after = knots.get(i + 1).map(|next| chord(&knots[i], next));
                match (before, after) {
                    (Some((h0, s0)), Some((h1, s1))) => {
                        // The slope of the parabola through the three knots.
                        let parabola = (s0 * h1 + s1 * h0) / (h0 + h1);
                        parabola.min(2.0 * s0.min(s1))
                    }
                    // The ends have the slope of their chord.
                    (Some((_, s)), None) | (None, Some((_, s))) => s,
                    (None, None) => 0.0,
                }
            })
            .collect();
        for (knot, slope) in knots.iter_mut().zip(slopes) {
            knot.slope = slope;
        }
        Self { knots }
    }

    /// Returns the value and the slope at `at`.
    ///
    /// Before the first sample and after the last one, the value is that of
    /// the sample and the slope is 0. A curve with no sample gives zeros.
    #[must_use]
    pub fn at(&self, at: f64) -> CurvePoint {
        let (Some(first), Some(last)) = (self.knots.first(), self.knots.last()) else {
            return CurvePoint::default();
        };
        if at.is_nan() || at < first.at {
            return CurvePoint {
                value: first.value,
                slope: 0.0,
            };
        }
        if at > last.at {
            return CurvePoint {
                value: last.value,
                slope: 0.0,
            };
        }
        // A binary search for the two knots about `at`.
        let next = self.knots.partition_point(|knot| knot.at <= at);
        let (Some(lower), Some(upper)) =
            (self.knots.get(next.wrapping_sub(1)), self.knots.get(next))
        else {
            return CurvePoint {
                value: last.value,
                slope: last.slope,
            };
        };
        let span = upper.at - lower.at;
        let u = (at - lower.at) / span;
        let v = 1.0 - u;
        let rise = upper.value - lower.value;
        let chord = rise / span;
        // The straight line and the Hermite terms of the slope differences.
        let (from, to) = (lower.slope - chord, upper.slope - chord);
        CurvePoint {
            value: (lower.value + rise * u + span * u * v * (from * v - to * u))
                .clamp(lower.value, upper.value),
            slope: (chord + from * v * (1.0 - 3.0 * u) + to * u * (3.0 * u - 2.0)).max(0.0),
        }
    }

    /// Returns the rate at which the slope changes at `at`: an acceleration
    /// for a distance over time. It is 0 outside the samples. At a sample it
    /// is that of the interval after it, because the curve has a continuous
    /// slope and not a continuous second derivative.
    #[must_use]
    pub fn curvature(&self, at: f64) -> f64 {
        let next = self.knots.partition_point(|knot| knot.at <= at);
        let (Some(lower), Some(upper)) =
            (self.knots.get(next.wrapping_sub(1)), self.knots.get(next))
        else {
            return 0.0;
        };
        let span = upper.at - lower.at;
        let u = (at - lower.at) / span;
        let chord = (upper.value - lower.value) / span;
        let (from, to) = (lower.slope - chord, upper.slope - chord);
        (from * (6.0 * u - 4.0) + to * (6.0 * u - 2.0)) / span
    }

    /// Returns the first position at which the curve has `value`, or `None`
    /// for a value that the curve does not reach. The curve does not
    /// decrease, thus the position is between two samples, and 60 halvings
    /// of that interval find it.
    #[must_use]
    pub fn position_of(&self, value: f64) -> Option<f64> {
        let (first, last) = (self.knots.first()?, self.knots.last()?);
        if value.is_nan() || value < first.value || value > last.value {
            return None;
        }
        let upper = self.knots.partition_point(|knot| knot.value < value);
        // The value of a sample is at that sample: where the curve comes to
        // it with no slope, the halving would stop some nanoseconds before.
        if upper == 0 || self.knots[upper].value == value {
            return Some(self.knots[upper].at);
        }
        let (mut low, mut high) = (self.knots[upper - 1].at, self.knots[upper].at);
        for _ in 0..60 {
            let middle = f64::midpoint(low, high);
            if self.at(middle).value < value {
                low = middle;
            } else {
                high = middle;
            }
        }
        Some(high)
    }

    /// Sets the slope at the first knot to `slope`, clamped to `[0, 2s]`
    /// with `s` the slope of the first chord. The clamp keeps the curve
    /// monotone and within [`DEVIATION_LIMIT`]. Returns the slope that the
    /// curve has there. A curve with fewer than two knots does not change
    /// and gives 0.
    pub(crate) fn set_first_slope(&mut self, slope: f64) -> f64 {
        let [first, second, ..] = self.knots.as_mut_slice() else {
            return 0.0;
        };
        let chord = (second.value - first.value) / (second.at - first.at);
        first.slope = if slope.is_finite() {
            slope.clamp(0.0, 2.0 * chord)
        } else {
            chord
        };
        first.slope
    }

    /// Returns the positions and the values of the samples that the curve
    /// goes through.
    pub fn samples(&self) -> impl ExactSizeIterator<Item = (f64, f64)> + '_ {
        self.knots.iter().map(|knot| (knot.at, knot.value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// A log with the resolution of the Concept2 Logbook: tenths of a second
    /// and decimetres. A step of 0 repeats a time, a distance or the two,
    /// as at a rest or an interval boundary.
    fn log() -> impl Strategy<Value = Vec<(f64, f64)>> {
        let step = (
            prop_oneof![1 => Just(0_u32), 8 => 8..60_u32, 1 => 300..3_000_u32],
            prop_oneof![2 => Just(0_u32), 8 => 1..180_u32],
        );
        proptest::collection::vec(step, 2..80).prop_map(|steps| {
            let (mut t, mut d) = (0_u32, 0_u32);
            steps
                .into_iter()
                .map(|(dt, dd)| {
                    t += dt;
                    d += dd;
                    (f64::from(t) / 10.0, f64::from(d) / 10.0)
                })
                .collect()
        })
    }

    #[test]
    fn a_constant_speed_is_a_straight_line() {
        let curve = MonotoneCurve::new([(0.0, 0.0), (2.0, 10.0), (5.0, 25.0), (6.0, 30.0)]);
        for step in 0..=60 {
            let t = f64::from(step) / 10.0;
            let point = curve.at(t);
            assert!((point.value - 5.0 * t).abs() < 1e-12);
            assert!((point.slope - 5.0).abs() < 1e-12);
        }
    }

    /// Steffen's slope at the middle knot: the parabola gives
    /// (2·1 + 6·1) / 2 = 4, and the limit is 2·min(2, 6) = 4. With chord
    /// slopes 1 and 9 the parabola gives 5 and the limit is 2.
    #[test]
    fn the_slopes_are_those_of_steffen() {
        let curve = MonotoneCurve::new([(0.0, 0.0), (1.0, 2.0), (2.0, 8.0)]);
        assert!((curve.at(1.0).slope - 4.0).abs() < 1e-12);
        let steep = MonotoneCurve::new([(0.0, 0.0), (1.0, 1.0), (2.0, 10.0)]);
        assert!((steep.at(1.0).slope - 2.0).abs() < 1e-12);
    }

    #[test]
    fn the_samples_are_cleaned() {
        let curve = MonotoneCurve::new([
            (0.0, 0.0),
            (2.0, 10.0),
            (2.0, 10.0),
            (2.0, 10.4),
            (f64::NAN, 11.0),
            (3.0, f64::INFINITY),
            (1.5, 12.0),
            (4.0, 9.0),
            (6.0, 10.4),
            (8.0, 20.0),
        ]);
        let kept: Vec<_> = curve.samples().collect();
        assert_eq!(kept, [(0.0, 0.0), (2.0, 10.4), (6.0, 10.4), (8.0, 20.0)]);
        // The rest is level, and the speed is 0 at its two ends.
        for t in [2.0, 3.0, 4.5, 6.0] {
            assert_eq!(
                curve.at(t),
                CurvePoint {
                    value: 10.4,
                    slope: 0.0
                }
            );
        }
    }

    #[test]
    fn a_short_log_is_a_curve() {
        assert_eq!(MonotoneCurve::new([]).at(3.0), CurvePoint::default());
        let one = MonotoneCurve::new([(2.0, 7.0)]);
        assert_eq!(one.at(0.0).value, 7.0);
        assert_eq!(
            one.at(2.0),
            CurvePoint {
                value: 7.0,
                slope: 0.0
            }
        );
        let two = MonotoneCurve::new([(2.0, 7.0), (4.0, 17.0)]);
        assert!((two.at(3.0).value - 12.0).abs() < 1e-12);
        assert_eq!(two.at(4.0).slope, 5.0);
        assert_eq!(two.at(5.0).slope, 0.0);
        assert_eq!(two.at(f64::NAN).value, 7.0);
    }

    #[test]
    fn a_value_has_its_first_position() {
        let curve = MonotoneCurve::new([(0.0, 0.0), (2.0, 10.0), (5.0, 10.0), (6.0, 30.0)]);
        for at in [0.0, 0.3, 1.0, 1.999, 5.5, 6.0] {
            let found = curve.position_of(curve.at(at).value).expect("a position");
            assert!((found - at).abs() < 1e-9, "{at}: {found}");
        }
        // The curve is level from 2 to 5: the first position is 2.
        assert!((curve.position_of(10.0).expect("level") - 2.0).abs() < 1e-12);
        assert_eq!(curve.position_of(-0.1), None);
        assert_eq!(curve.position_of(30.1), None);
        assert_eq!(curve.position_of(f64::NAN), None);
        assert_eq!(MonotoneCurve::default().position_of(0.0), None);
    }

    #[test]
    fn the_curvature_is_the_change_of_the_slope() {
        let curve = MonotoneCurve::new([(0.0, 0.0), (2.0, 10.0), (5.0, 25.0), (6.0, 40.0)]);
        for at in [0.4, 1.0, 1.7, 2.5, 4.0, 5.2, 5.9] {
            let step = 1e-5;
            let measured = (curve.at(at + step).slope - curve.at(at - step).slope) / (2.0 * step);
            assert!((curve.curvature(at) - measured).abs() < 1e-6, "{at}");
        }
        assert_eq!(curve.curvature(-1.0), 0.0);
        assert_eq!(curve.curvature(7.0), 0.0);
    }

    proptest! {
        #[test]
        fn the_curve_never_goes_back(log in log(), a in 0.0..1.0_f64, b in 0.0..1.0_f64) {
            let curve = MonotoneCurve::new(log.iter().copied());
            let end = log.last().unwrap().0;
            let (low, high) = (a.min(b) * end, a.max(b) * end);
            prop_assert!(curve.at(low).value <= curve.at(high).value + 1e-9);
            prop_assert!(curve.at(low).slope >= 0.0);
        }

        /// The last sample at each time is on the curve.
        #[test]
        fn the_curve_goes_through_each_logged_sample(log in log()) {
            let curve = MonotoneCurve::new(log.iter().copied());
            for (at, (t, d)) in log.iter().enumerate() {
                if log.get(at + 1).is_none_or(|next| next.0 > *t) {
                    prop_assert!((curve.at(*t).value - d).abs() < 1e-9);
                }
            }
        }

        #[test]
        fn the_speed_has_no_jump_at_a_sample(log in log()) {
            let curve = MonotoneCurve::new(log.iter().copied());
            let knots: Vec<_> = curve.samples().collect();
            for knot in knots.iter().skip(1).take(knots.len().saturating_sub(2)) {
                let (before, after) = (curve.at(knot.0 - 1e-7), curve.at(knot.0 + 1e-7));
                prop_assert!((before.slope - after.slope).abs() < 1e-3);
            }
        }

        /// The slope is the derivative of the value.
        #[test]
        fn the_slope_is_the_speed(log in log(), at in 0.0..1.0_f64) {
            let curve = MonotoneCurve::new(log.iter().copied());
            let t = at * log.last().unwrap().0;
            let step = 1e-5;
            let measured = (curve.at(t + step).value - curve.at(t - step).value) / (2.0 * step);
            let edge = curve.samples().any(|(knot, _)| (knot - t).abs() <= step);
            prop_assume!(!edge);
            prop_assert!((measured - curve.at(t).slope).abs() < 1e-3);
        }

        /// The limit in the module documentation.
        #[test]
        fn the_curve_stays_near_the_straight_line(log in log(), u in 0.0..1.0_f64) {
            let curve = MonotoneCurve::new(log.iter().copied());
            let knots: Vec<_> = curve.samples().collect();
            for pair in knots.windows(2) {
                let ((t0, d0), (t1, d1)) = (pair[0], pair[1]);
                let line = d0 + (d1 - d0) * u;
                let apart = (curve.at(t0 + (t1 - t0) * u).value - line).abs();
                prop_assert!(apart <= (d1 - d0) * DEVIATION_LIMIT + 1e-9);
            }
        }
    }
}
