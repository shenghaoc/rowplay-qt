// SPDX-License-Identifier: GPL-3.0-or-later
//! Animation helpers for the 2D and 3D replay.
//!
//! The functions are pure and do not depend on the frame rate.

const TAU: f64 = std::f64::consts::TAU;

/// The longest frame delta that the animation integrates, in seconds.
const MAX_DT: f64 = 0.1;

/// Converts a frame delta in milliseconds to clamped seconds.
#[must_use]
pub fn clamp_dt(ms: f64) -> f64 {
    if !ms.is_finite() || ms <= 0.0 {
        return 0.0;
    }
    (ms / 1000.0).min(MAX_DT)
}

/// Returns the factor `f` for `current += (target - current) * f`.
#[must_use]
pub fn damp_factor(rate: f64, dt: f64) -> f64 {
    1.0 - (-rate * dt.max(0.0)).exp()
}

/// A cubic Hermite ramp on `[0, 1]` with slope `k` at the two ends:
/// `h(t, k) = t²(3 − 2t) + k·t(1 − t)(1 − 2t)`. Two halves with equal end
/// slopes join with C1 continuity.
fn hermite(t: f64, k: f64) -> f64 {
    t * t * (3.0 - 2.0 * t) + k * t * (1.0 - t) * (1.0 - 2.0 * t)
}

/// The derivative of [`hermite`]: `6t(1 − t) + k(1 − 6t + 6t²)`.
fn hermite_derivative(t: f64, k: f64) -> f64 {
    6.0 * t * (1.0 - t) + k * (1.0 - 6.0 * t + 6.0 * t * t)
}

fn sanitized_drive_frac(drive_frac: f64) -> f64 {
    if drive_frac.is_finite() {
        drive_frac.clamp(0.01, 0.99)
    } else {
        0.4
    }
}

/// Warps a stroke phase to make the drive quick and the recovery slow.
///
/// The phase is in radians, with the catch at each multiple of 2π. The drive
/// is the first `drive_frac` of a cycle and maps to the first half of the
/// output cycle.
///
/// Each half is a cubic Hermite ramp with an end slope of two times the
/// width of the half, so the rate does not jump at the end of the drive:
///
/// ```text
/// w(u) = 0.5 · h(u / f, 2f)                     for u <  f   (drive)
///      = 0.5 + 0.5 · h((u − f)/(1 − f), 2(1−f)) for u ≥ f   (recovery)
/// ```
///
/// Thus `dw/du` is 1 at the catch and at the finish, and the warp is C1 and
/// periodic. It is monotonic for `f` in `[0.01, 0.99]`, because the end
/// slopes are less than 3. At `f = 0.5` it is the identity.
#[must_use]
pub fn warp_stroke_phase(phase: f64, drive_frac: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let cycles = (phase / TAU).floor();
    let u = phase / TAU - cycles; // 0..1 in the cycle
    let f = sanitized_drive_frac(drive_frac);
    let w = if u < f {
        0.5 * hermite(u / f, 2.0 * f)
    } else {
        0.5 + 0.5 * hermite((u - f) / (1.0 - f), 2.0 * (1.0 - f))
    };
    (cycles + w) * TAU
}

/// Returns the derivative `dw/du` of [`warp_stroke_phase`] by the input
/// phase.
#[must_use]
pub fn warp_stroke_phase_rate(phase: f64, drive_frac: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let cycles = (phase / TAU).floor();
    let u = phase / TAU - cycles;
    let f = sanitized_drive_frac(drive_frac);
    // dw/du = h′(·, 2f)/(2f) on the drive and h′(·, 2(1−f))/(2(1−f)) on the
    // recovery.
    if u < f {
        hermite_derivative(u / f, 2.0 * f) / (2.0 * f)
    } else {
        hermite_derivative((u - f) / (1.0 - f), 2.0 * (1.0 - f)) / (2.0 * (1.0 - f))
    }
}

/// Returns the surge offset of the hull, in −1..1: −1 at the catch, +1 at
/// the finish.
#[must_use]
pub fn stroke_surge(warped_phase: f64) -> f64 {
    -warped_phase.cos()
}

/// Returns the number of catches between two stroke phases, for a jump of
/// two cycles at most.
#[must_use]
pub fn catch_events(prev_phase: f64, next_phase: f64) -> u32 {
    catch_events_up_to(prev_phase, next_phase, 2)
}

/// As [`catch_events`], with the limit `max_cycles`. Returns 0 for a larger
/// jump, thus a seek does not start a burst of splashes.
#[must_use]
pub fn catch_events_up_to(prev_phase: f64, next_phase: f64, max_cycles: u32) -> u32 {
    if !prev_phase.is_finite()
        || !next_phase.is_finite()
        || max_cycles == 0
        || next_phase <= prev_phase
    {
        return 0;
    }
    if next_phase - prev_phase > f64::from(max_cycles) * TAU {
        return 0;
    }
    let crossings = (next_phase / TAU).floor() - (prev_phase / TAU).floor();
    if crossings <= 0.0 || crossings > f64::from(max_cycles) {
        return 0;
    }
    crossings as u32
}

/// The adaptive degradation ladder.
///
/// The governor increases `level` when the frame deltas stay above the
/// budget. A level does not go back up, to prevent oscillation. The budget
/// is calibrated to the display: 1.6 times the median frame delta, between
/// one and two times the floor.
pub struct PerfGovernor {
    floor_budget_ms: f64,
    window: u32,
    grace_frames: u32,
    maximum_level: u32,
    calibration: Vec<f64>,
    cal_count: usize,
    budget: Option<f64>,
    ema_ms: f64,
    over: u32,
    grace: u32,
    level: u32,
    /// The reference for the payoff check: the active budget plus 1 ms, set
    /// at a step down. Zero means that no check is pending.
    pre_step_ema: f64,
    /// True after a step down that gave no improvement.
    locked: bool,
}

impl PerfGovernor {
    /// Makes a governor.
    #[must_use]
    pub fn new(
        budget_ms: f64,
        window: u32,
        grace_frames: u32,
        max_level: u32,
        calibration_frames: usize,
    ) -> Self {
        let calibration_frames = calibration_frames.max(1);
        PerfGovernor {
            floor_budget_ms: if budget_ms.is_finite() && budget_ms > 0.0 {
                budget_ms
            } else {
                22.0
            },
            window: window.max(1),
            grace_frames,
            maximum_level: max_level,
            calibration: vec![0.0; calibration_frames],
            cal_count: 0,
            budget: None,
            ema_ms: 0.0,
            over: 0,
            grace: 0,
            level: 0,
            pre_step_ema: 0.0,
            locked: false,
        }
    }

    /// Returns the degradation level. 0 is full quality.
    #[must_use]
    pub fn level(&self) -> u32 {
        self.level
    }

    /// Returns the calibrated budget, or the floor during calibration.
    #[must_use]
    pub fn active_budget_ms(&self) -> f64 {
        self.budget.unwrap_or(self.floor_budget_ms)
    }

    /// Returns true when the calibration is complete.
    #[must_use]
    pub fn is_calibrated(&self) -> bool {
        self.cal_count == self.calibration.len()
    }

    /// Takes one frame delta in milliseconds and returns the new level if it
    /// changes. Ignores a delta that is not finite, not positive or more
    /// than 250 ms.
    pub fn sample(&mut self, dt_ms: f64) -> Option<u32> {
        if !dt_ms.is_finite() || dt_ms <= 0.0 || dt_ms > 250.0 {
            return None;
        }
        // Clamp to 3 times the floor. A larger delta is a stall, and a lower
        // tier cannot decrease it.
        let clamped = dt_ms.min(self.floor_budget_ms * 3.0);
        if self.cal_count < self.calibration.len() {
            self.calibration[self.cal_count] = clamped;
            self.cal_count += 1;
            if self.cal_count == self.calibration.len() {
                self.finish_calibration();
            }
            return None;
        }
        if self.grace > 0 {
            self.grace -= 1;
            // The frames after a tier change are not representative.
            return None;
        }
        // Payoff check: one window after a step down, the EMA must be below
        // 90 % of the reference. If not, a lower tier does not help. Go back
        // one level and lock.
        if self.pre_step_ema > 0.0 && self.level > 0 && self.over >= self.window {
            let improved = self.ema_ms < self.pre_step_ema * 0.90;
            self.pre_step_ema = 0.0;
            if !improved {
                self.level -= 1;
                self.over = 0;
                self.locked = true;
                return Some(self.level);
            }
            self.over = 0;
        }
        if self.locked || self.level >= self.maximum_level {
            return None;
        }
        // The EMA starts at the calibrated median, thus one slow frame
        // cannot put it above the budget.
        self.ema_ms = self.ema_ms * 0.9 + clamped * 0.1;
        if self.ema_ms > self.active_budget_ms() {
            self.over += 1;
            if self.over >= self.window {
                self.level += 1;
                self.over = 0;
                self.ema_ms = 0.0;
                self.grace = self.grace_frames;
                self.pre_step_ema = self.active_budget_ms() + 1.0;
                return Some(self.level);
            }
        } else {
            self.over = 0;
        }
        None
    }

    /// Clears the calibration and the level.
    pub fn reset(&mut self) {
        self.calibration.fill(0.0);
        self.cal_count = 0;
        self.budget = None;
        self.ema_ms = 0.0;
        self.over = 0;
        self.grace = 0;
        self.level = 0;
        self.pre_step_ema = 0.0;
        self.locked = false;
    }

    fn finish_calibration(&mut self) {
        let mut sorted = self.calibration.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        // An even window uses the upper middle value.
        let median = sorted[sorted.len() >> 1];
        let cal_budget_cap = self.floor_budget_ms * 2.0;
        self.budget = Some(cal_budget_cap.min(self.floor_budget_ms.max(median * 1.6)));
        self.ema_ms = median;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_dt_converts_and_clamps() {
        assert!((clamp_dt(16.7) - 0.0167).abs() < 1e-4);
        assert!((clamp_dt(5000.0) - 0.1).abs() < 1e-9);
        assert_eq!(clamp_dt(0.0), 0.0);
        assert_eq!(clamp_dt(-5.0), 0.0);
        assert_eq!(clamp_dt(f64::NAN), 0.0);
        assert_eq!(clamp_dt(f64::INFINITY), 0.0);
    }

    #[test]
    fn damp_factor_is_frame_rate_independent() {
        assert_eq!(damp_factor(8.0, 0.0), 0.0);
        assert!((damp_factor(8.0, 10.0) - 1.0).abs() < 1e-6);
        let rate = 6.0;
        let full = damp_factor(rate, 1.0 / 30.0);
        let half = damp_factor(rate, 1.0 / 60.0);
        assert!((1.0 - (1.0 - half) * (1.0 - half) - full).abs() < 1e-10);
        assert_eq!(damp_factor(8.0, -1.0), 0.0);
    }

    #[test]
    fn warp_maps_cycle_boundaries_onto_themselves() {
        assert!((warp_stroke_phase(0.0, 0.4)).abs() < 1e-10);
        assert!((warp_stroke_phase(TAU, 0.4) - TAU).abs() < 1e-10);
        assert!((warp_stroke_phase(3.0 * TAU, 0.4) - 3.0 * TAU).abs() < 1e-10);
    }

    #[test]
    fn warp_maps_the_end_of_the_drive_to_half_a_cycle() {
        assert!((warp_stroke_phase(0.4 * TAU, 0.4) - std::f64::consts::PI).abs() < 1e-10);
        assert!((warp_stroke_phase(0.3 * TAU, 0.3) - std::f64::consts::PI).abs() < 1e-10);
    }

    #[test]
    fn warp_is_monotonic_within_a_cycle() {
        // The end slope is 1.98 at most, below the monotone-cubic limit of 3.
        for f in [0.01, 0.2, 0.3, 0.4, 0.5, 0.8, 0.99] {
            let mut prev = -1.0;
            let mut u = 0.0;
            while u <= 1.0 {
                let w = warp_stroke_phase(u * TAU, f);
                assert!(w >= prev, "not monotonic at u={u} f={f}");
                prev = w;
                u += 0.001;
            }
        }
    }

    #[test]
    fn warp_is_the_identity_at_a_symmetric_split() {
        // h(t, 1) = t.
        let mut u = 0.0;
        while u <= 1.0 {
            let warped = warp_stroke_phase(u * TAU, 0.5);
            assert!(
                (warped - u * TAU).abs() <= 1e-12,
                "identity drift at u={u}: {warped} != {}",
                u * TAU
            );
            u += 0.001;
        }
    }

    #[test]
    fn warp_rate_is_one_at_the_catch_the_finish_and_the_seam() {
        for f in [0.01, 0.2, 0.3, 0.34, 0.4, 0.5, 0.8, 0.99] {
            let rate = |phase: f64| warp_stroke_phase_rate(phase, f);
            assert!(
                (rate(0.0) - 1.0).abs() <= 1e-12,
                "f={f}: dw/du at the catch {}",
                rate(0.0)
            );
            assert!(
                (rate(f * TAU) - 1.0).abs() <= 1e-9,
                "f={f}: dw/du at the seam {}",
                rate(f * TAU)
            );
            // Near a knot, the rate error scales with 1/half-width²
            // (approximately 5e-6 at f = 0.01). Thus the band is 1e-4.
            let h = 1e-9;
            assert!(
                (rate(f * TAU - h) - 1.0).abs() <= 1e-4 && (rate(f * TAU + h) - 1.0).abs() <= 1e-4,
                "f={f}: dw/du beside the seam {} / {}",
                rate(f * TAU - h),
                rate(f * TAU + h)
            );
            assert!(
                (rate(TAU - h) - 1.0).abs() <= 1e-4,
                "f={f}: dw/du at 1− {}",
                rate(TAU - h)
            );
        }
        for f in [0.2, 0.3, 0.34, 0.4, 0.5, 0.8] {
            let seam = f * TAU;
            let h = 1e-6;
            let left = (warp_stroke_phase(seam, f) - warp_stroke_phase(seam - h, f)) / h;
            let right = (warp_stroke_phase(seam + h, f) - warp_stroke_phase(seam, f)) / h;
            assert!(
                (left - 1.0).abs() <= 1e-4 && (right - 1.0).abs() <= 1e-4,
                "f={f}: numeric dw/du at the seam {left} / {right}"
            );
        }
    }

    #[test]
    fn warp_traverses_the_drive_faster_than_the_recovery() {
        let f = 0.4;
        let drive_rate = warp_stroke_phase(f * TAU, f) / (f * TAU);
        let recovery_rate =
            (warp_stroke_phase(TAU, f) - warp_stroke_phase(f * TAU, f)) / ((1.0 - f) * TAU);
        assert!(drive_rate > recovery_rate);
    }

    #[test]
    fn warp_guards_non_finite_phase_and_drive_fraction() {
        assert_eq!(warp_stroke_phase(f64::NAN, 0.4), 0.0);
        assert!(warp_stroke_phase(0.5, f64::NAN).is_finite());
        assert!(warp_stroke_phase(0.5, 0.0).is_finite());
        assert!(warp_stroke_phase(0.5, 1.0).is_finite());
    }

    #[test]
    fn warp_is_c1_continuous_at_the_drive_recovery_seam() {
        // A piecewise-linear warp has a slope ratio of (1−f)/f here and
        // fails this test.
        for &f in &[0.26, 0.3, 0.34, 0.38, 0.4, 0.46, 0.5] {
            for cycle in 0..3 {
                let seam = (f64::from(cycle) + f) * TAU;
                // Cancellation error near 14 rad limits the smallest h.
                for h in [1e-3, 1e-4, 1e-5, 1e-6] {
                    let left = (warp_stroke_phase(seam, f) - warp_stroke_phase(seam - h, f)) / h;
                    let right = (warp_stroke_phase(seam + h, f) - warp_stroke_phase(seam, f)) / h;
                    // A one-sided quotient has an O(h) bias.
                    let tolerance = 1e-6 + 5.0 * h;
                    assert!(
                        (left - right).abs() < tolerance,
                        "f={f} cycle={cycle} h={h}: d−={left} d+={right}"
                    );
                    let analytic = warp_stroke_phase_rate(seam, f);
                    assert!(
                        (left - analytic).abs() < tolerance && (right - analytic).abs() < tolerance,
                        "f={f} cycle={cycle}: analytic={analytic} left={left} right={right}"
                    );
                }
            }
        }
    }

    #[test]
    fn warp_is_c1_continuous_at_the_cycle_boundary() {
        for &f in &[0.26, 0.34, 0.4, 0.5] {
            for cycle in 1..3 {
                let seam = f64::from(cycle) * TAU;
                let h = 1e-6;
                let left = (warp_stroke_phase(seam, f) - warp_stroke_phase(seam - h, f)) / h;
                let right = (warp_stroke_phase(seam + h, f) - warp_stroke_phase(seam, f)) / h;
                assert!(
                    (left - right).abs() < 1e-6 + 100.0 * h,
                    "f={f} cycle={cycle}: d−={left} d+={right}"
                );
            }
        }
    }

    #[test]
    fn warp_derivative_is_continuous_across_a_dense_sweep() {
        let f = 0.34; // SkiErg
        let steps = 20_000;
        let dt_u = 1.0 / f64::from(steps);
        let rate_at = |u: f64| warp_stroke_phase_rate(u * TAU, f);
        let mut max_jump: f64 = 0.0;
        for i in 0..steps {
            let u = (f64::from(i) + 0.5) * dt_u;
            max_jump = max_jump.max((rate_at(u + dt_u) - rate_at(u)).abs());
        }
        // The rate has a maximum of approximately 1.7. A kink gives a jump
        // of that size.
        assert!(max_jump < 1e-3, "max derivative jump {max_jump}");
    }

    #[test]
    fn stroke_surge_checks_at_the_catch_and_peaks_at_the_finish() {
        assert_eq!(stroke_surge(0.0), -1.0);
        assert_eq!(stroke_surge(std::f64::consts::PI), 1.0);
        let mut p = 0.0;
        while p < TAU {
            let s = stroke_surge(p);
            assert!((-1.0..=1.0).contains(&s));
            p += 0.1;
        }
    }

    #[test]
    fn catch_events_reports_and_suppresses_correctly() {
        assert_eq!(catch_events(0.9 * TAU, 1.1 * TAU), 1);
        assert_eq!(catch_events(0.2 * TAU, 0.8 * TAU), 0);
        assert_eq!(catch_events(0.0, 50.0 * TAU), 0);
        assert_eq!(catch_events(2.0 * TAU, TAU), 0);
        assert_eq!(catch_events_up_to(0.5 * TAU, 2.6 * TAU, 3), 2);
    }

    fn calibrate(g: &mut PerfGovernor, frames: usize, dt: f64) {
        for _ in 0..frames {
            g.sample(dt);
        }
    }

    #[test]
    fn governor_stays_at_level_zero_within_budget() {
        let mut g = PerfGovernor::new(22.0, 10, 90, 3, 30);
        for _ in 0..200 {
            assert_eq!(g.sample(16.0), None);
        }
        assert_eq!(g.level(), 0);
    }

    #[test]
    fn governor_steps_down_after_sustained_slow_frames() {
        let mut g = PerfGovernor::new(22.0, 10, 5, 3, 30);
        calibrate(&mut g, 30, 16.0);
        let mut stepped = None;
        for _ in 0..80 {
            stepped = g.sample(40.0);
            if stepped.is_some() {
                break;
            }
        }
        assert_eq!(stepped, Some(1));
        assert_eq!(g.level(), 1);
    }

    #[test]
    fn governor_tolerates_a_refresh_capped_display() {
        let mut g = PerfGovernor::new(22.0, 10, 5, 3, 30);
        for _ in 0..600 {
            g.sample(33.4);
        }
        assert_eq!(g.level(), 0);
    }

    #[test]
    fn governor_still_degrades_when_a_capped_display_slows() {
        let mut g = PerfGovernor::new(22.0, 10, 5, 3, 30);
        calibrate(&mut g, 30, 33.4);
        let mut stepped = None;
        for _ in 0..100 {
            stepped = g.sample(80.0);
            if stepped.is_some() {
                break;
            }
        }
        assert_eq!(stepped, Some(1));
    }

    #[test]
    fn governor_ignores_single_spikes_and_tab_switches() {
        let mut g = PerfGovernor::new(22.0, 10, 90, 3, 30);
        calibrate(&mut g, 30, 16.0);
        g.sample(200.0);
        for _ in 0..100 {
            g.sample(10.0);
        }
        assert_eq!(g.level(), 0);

        let mut no_grace = PerfGovernor::new(22.0, 5, 0, 2, 30);
        calibrate(&mut no_grace, 30, 16.0);
        for _ in 0..100 {
            no_grace.sample(1000.0);
        }
        assert_eq!(no_grace.level(), 0);
    }

    #[test]
    fn governor_respects_grace_and_max_level() {
        let mut g = PerfGovernor::new(22.0, 5, 50, 3, 30);
        calibrate(&mut g, 30, 16.0);
        while g.level() == 0 {
            g.sample(40.0);
        }
        for _ in 0..50 {
            g.sample(40.0);
        }
        assert_eq!(g.level(), 1);

        let mut capped = PerfGovernor::new(22.0, 5, 0, 2, 30);
        calibrate(&mut capped, 30, 16.0);
        for _ in 0..500 {
            capped.sample(40.0);
        }
        assert_eq!(capped.level(), 2);
    }

    #[test]
    fn governor_degrades_on_an_already_overloaded_device() {
        // The budget ceiling is two times the floor: 44 ms.
        let mut g = PerfGovernor::new(22.0, 5, 5, 3, 30);
        calibrate(&mut g, 30, 100.0);
        assert!((g.active_budget_ms() - 44.0).abs() < 1e-9);
        let mut stepped = None;
        for _ in 0..50 {
            stepped = g.sample(100.0);
            if stepped.is_some() {
                break;
            }
        }
        assert_eq!(stepped, Some(1));
    }

    /// A profile measured on an Intel UHD 630 at Ultra: median 13 ms, p95
    /// 20 ms. The EMA stays below the 22 ms budget.
    #[test]
    fn governor_settles_on_uhd_630_profile() {
        let mut g = PerfGovernor::new(22.0, 30, 60, 3, 120);
        calibrate(&mut g, 120, 13.0);
        for i in 0..2000 {
            let ms = if i % 20 == 0 { 20.0 } else { 13.0 };
            g.sample(ms);
        }
        assert_eq!(g.level(), 0, "should not degrade on UHD 630");
    }

    /// Each step down decreases the frame time by 5 ms, thus each step pays.
    #[test]
    fn governor_degrades_fully_when_each_step_pays() {
        let mut g = PerfGovernor::new(22.0, 30, 60, 3, 120);
        calibrate(&mut g, 120, 16.0);
        assert!(
            (g.active_budget_ms() - 25.6).abs() < 0.1,
            "calibrated budget should be 1.6 × 16"
        );
        let mut frame_ms = 45.0;
        for _ in 0..3000 {
            if let Some(level) = g.sample(frame_ms) {
                frame_ms -= 5.0;
                let _ = level;
            }
        }
        assert_eq!(g.level(), 3, "should degrade to max level");
    }

    /// Stalls of 150 ms do not change with the tier. The governor steps down
    /// one time, finds no improvement, goes back and locks.
    #[test]
    fn governor_rolls_back_on_structural_spikes() {
        let mut g = PerfGovernor::new(22.0, 30, 60, 3, 120);
        calibrate(&mut g, 120, 14.0);
        for i in 0..2000 {
            let ms = if i % 15 == 0 { 150.0 } else { 14.0 };
            g.sample(ms);
        }
        assert!(
            g.level() <= 1,
            "governor should settle, not bottom out: level={}",
            g.level()
        );
    }
}
