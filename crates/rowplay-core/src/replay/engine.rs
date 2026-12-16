// SPDX-License-Identifier: GPL-3.0-or-later
//! Replay samples and playback state.
//!
//! `sample_at` is a pure function, so that a ghost
//! track and the live track use the same clock. The core has no clock: a
//! QML `FrameAnimation` calls `tick(dt)`.
//!
//! There are two distances. [`Frame::d`] is on the straight line between two
//! logged samples, for the figures (the HUD distance, the race gap and the
//! race result). [`ReplayState::position`] is on the smooth curve through
//! the same samples, for the scene.

use super::monotone_curve::{CurvePoint, MonotoneCurve};
use crate::models::Stroke;
use glam::FloatExt as _;

/// One interpolated frame of the workout state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// The seconds from the start of the workout.
    pub t: f64,
    /// The cumulative distance (m).
    pub d: f64,
    /// The pace at this time (sec/500 m).
    pub pace: f64,
    /// The strokes per minute (rpm for the BikeErg).
    pub spm: f64,
    /// The heart rate in bpm, if recorded.
    pub hr: Option<f64>,
    /// The watts. If the logbook gives none, they come from the pace.
    pub watts: f64,
    /// The completed fraction of the workout time, 0 to 1.
    pub progress: f64,
}

impl Frame {
    /// Returns the zero frame, the result for an empty timeline.
    #[must_use]
    pub fn zero(t: f64) -> Self {
        Frame {
            t,
            d: 0.0,
            pace: 0.0,
            spm: 0.0,
            hr: None,
            watts: 0.0,
            progress: 0.0,
        }
    }
}

/// Interpolates the workout state linearly at `t` seconds.
///
/// A `t` that is not finite gives the zero frame.
#[must_use]
pub fn sample_at(strokes: &[Stroke], t: f64) -> Frame {
    let n = strokes.len();
    if n == 0 || !t.is_finite() {
        return Frame::zero(if t.is_finite() { t } else { 0.0 });
    }
    let last = strokes[n - 1].t;
    let total = if last > 0.0 { last } else { 1.0 };
    let progress = (t / total).clamp(0.0, 1.0);

    if t <= strokes[0].t {
        return frame_from(&strokes[0], t, progress);
    }
    if t >= strokes[n - 1].t {
        return frame_from(&strokes[n - 1], t, progress);
    }

    // A binary search for the two samples that bracket `t`.
    let mut lo = 0_usize;
    let mut hi = n - 1;
    while hi - lo > 1 {
        let mid = (lo + hi) >> 1;
        if strokes[mid].t <= t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let lower = &strokes[lo];
    let upper = &strokes[hi];
    let span = if upper.t - lower.t == 0.0 {
        1.0
    } else {
        upper.t - lower.t
    };
    let fraction = (t - lower.t) / span;

    Frame {
        t,
        d: lower.d.lerp_monotonic(upper.d, fraction),
        pace: lower.pace.lerp_monotonic(upper.pace, fraction),
        spm: lower.spm.lerp_monotonic(upper.spm, fraction),
        hr: match (lower.hr, upper.hr) {
            (Some(ha), Some(hb)) => Some(ha.lerp_monotonic(hb, fraction)),
            (ha, hb) => ha.or(hb),
        },
        watts: lower.watts.lerp_monotonic(upper.watts, fraction),
        progress,
    }
}

fn frame_from(s: &Stroke, t: f64, progress: f64) -> Frame {
    Frame {
        t,
        d: s.d,
        pace: s.pace,
        spm: s.spm,
        hr: s.hr,
        watts: s.watts,
        progress,
    }
}

/// The playback speed presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplaySpeed {
    /// 0.5×
    Half,
    /// 1×
    One,
    /// 1.5×
    OneAndHalf,
    /// 2×
    Two,
    /// 4×
    Four,
}

impl ReplaySpeed {
    /// Returns the multiplier for each tick.
    #[must_use]
    pub fn factor(self) -> f64 {
        match self {
            ReplaySpeed::Half => 0.5,
            ReplaySpeed::One => 1.0,
            ReplaySpeed::OneAndHalf => 1.5,
            ReplaySpeed::Two => 2.0,
            ReplaySpeed::Four => 4.0,
        }
    }

    /// Returns the UI label. It is the same in each locale.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            ReplaySpeed::Half => "0.5×",
            ReplaySpeed::One => "1×",
            ReplaySpeed::OneAndHalf => "1.5×",
            ReplaySpeed::Two => "2×",
            ReplaySpeed::Four => "4×",
        }
    }

    fn from_factor(factor: f64) -> ReplaySpeed {
        match factor {
            0.5 => ReplaySpeed::Half,
            1.5 => ReplaySpeed::OneAndHalf,
            2.0 => ReplaySpeed::Two,
            4.0 => ReplaySpeed::Four,
            _ => ReplaySpeed::One,
        }
    }
}

/// The playback state machine, which external ticks move.
///
/// The stored timeline keeps its timestamp origin, which can be other than
/// zero. The playback time is relative to the first stroke.
#[derive(Debug, Clone)]
pub struct ReplayState {
    strokes: Vec<Stroke>,
    /// The distance over the logged time.
    curve: MonotoneCurve,
    /// The time of the first stroke.
    origin_t: f64,
    /// The duration in seconds, relative to the first stroke.
    duration: f64,
    /// The playback time in seconds, relative to the origin.
    time: f64,
    playing: bool,
    speed: ReplaySpeed,
    current_frame: Frame,
}

impl ReplayState {
    /// Makes the playback state for a stroke timeline.
    #[must_use]
    pub fn new(strokes: Vec<Stroke>) -> Self {
        let origin_t = strokes.first().map_or(0.0, |s| s.t);
        let last_t = strokes.last().map_or(0.0, |s| s.t);
        let duration = (last_t - origin_t).max(0.0);
        let sampled = sample_at(&strokes, origin_t);
        let current_frame = Self::relative_frame(sampled, 0.0, duration);
        ReplayState {
            curve: MonotoneCurve::new(strokes.iter().map(|s| (s.t, s.d))),
            strokes,
            origin_t,
            duration,
            time: 0.0,
            playing: false,
            speed: ReplaySpeed::One,
            current_frame,
        }
    }

    /// Returns the duration in seconds, relative to the first stroke.
    #[must_use]
    pub fn duration(&self) -> f64 {
        self.duration
    }

    /// Returns the stroke samples of this replay.
    #[must_use]
    pub fn strokes(&self) -> &[Stroke] {
        &self.strokes
    }

    /// Returns the playback time in seconds.
    #[must_use]
    pub fn time(&self) -> f64 {
        self.time
    }

    /// Returns true if the playback is active.
    #[must_use]
    pub fn playing(&self) -> bool {
        self.playing
    }

    /// Returns the speed preset.
    #[must_use]
    pub fn speed(&self) -> ReplaySpeed {
        self.speed
    }

    /// Returns the distance curve over the logged time.
    #[must_use]
    pub(crate) fn curve(&self) -> &MonotoneCurve {
        &self.curve
    }

    /// Returns the playback time on the clock of the logged strokes (s). The
    /// playback starts at the end of the first logged stroke.
    #[must_use]
    pub fn logged_time(&self) -> f64 {
        self.origin_t + self.time
    }

    /// Returns the distance (m) and the speed (m/s) of the smooth curve at
    /// the playback time. It is a pure function of the time.
    ///
    /// At the end, the speed is that of the last stroke.
    #[must_use]
    pub fn position(&self) -> CurvePoint {
        let end = self.strokes.last().map_or(0.0, |s| s.t);
        self.curve.at(self.logged_time().min(end))
    }

    /// Returns the interpolated frame at the playback time.
    #[must_use]
    pub fn current_frame(&self) -> Frame {
        self.current_frame
    }

    /// Starts the playback. At the end, it starts again from the beginning.
    pub fn play(&mut self) {
        if self.playing || self.duration <= 0.0 {
            return;
        }
        if self.time >= self.duration {
            self.time = 0.0;
        }
        self.playing = true;
        self.emit();
    }

    /// Pauses the playback.
    pub fn pause(&mut self) {
        self.playing = false;
        self.emit();
    }

    /// Changes between play and pause.
    pub fn toggle(&mut self) {
        if self.playing {
            self.pause();
        } else {
            self.play();
        }
    }

    /// Moves to a time, clamped to `[0, duration]`.
    pub fn seek(&mut self, t: f64) {
        self.time = t.clamp(0.0, self.duration);
        self.emit();
    }

    /// Sets the playback speed. A factor that is not a preset gives 1×.
    pub fn set_speed(&mut self, factor: f64) {
        self.speed = ReplaySpeed::from_factor(factor);
    }

    /// Moves the clock `dt` seconds of wall time forward if the playback is
    /// active. Returns true if the frame changed. The playback stops at the
    /// end.
    pub fn tick(&mut self, dt: f64) -> bool {
        if !self.playing || !dt.is_finite() || dt <= 0.0 {
            return false;
        }
        self.time += dt * self.speed.factor();
        if self.time >= self.duration {
            self.time = self.duration;
            self.playing = false;
            self.emit();
            return true;
        }
        self.emit();
        true
    }

    fn emit(&mut self) {
        let sampled = sample_at(&self.strokes, self.time + self.origin_t);
        self.current_frame = Self::relative_frame(sampled, self.time, self.duration);
    }

    fn relative_frame(mut frame: Frame, playback_time: f64, duration: f64) -> Frame {
        frame.t = playback_time;
        frame.progress = if duration > 0.0 {
            (playback_time / duration).clamp(0.0, 1.0)
        } else {
            0.0
        };
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Strokes with the resolution of the logbook and a rest of one minute
    /// in the middle. The first stroke ends after the start.
    fn logged(steps: &[(u32, u32)]) -> Vec<Stroke> {
        let (mut t, mut d) = (0_u32, 0_u32);
        let mut strokes = Vec::new();
        for (at, (dt, dd)) in steps.iter().enumerate() {
            if at == steps.len() / 2 {
                t += 600;
                strokes.push(Stroke::new(
                    f64::from(t) / 10.0,
                    f64::from(d) / 10.0,
                    120.0,
                    20.0,
                    0.0,
                ));
            }
            t += dt;
            d += dd;
            strokes.push(Stroke::new(
                f64::from(t) / 10.0,
                f64::from(d) / 10.0,
                120.0,
                30.0,
                200.0,
            ));
        }
        strokes
    }

    proptest! {
        /// A seek to `t` gives the same position as playback to `t`, and the
        /// distance does not decrease on the way, also in the rest.
        #[test]
        fn a_seek_gives_the_same_position_as_playback(
            steps in proptest::collection::vec((15..40_u32, 40..130_u32), 4..40),
            dts in proptest::collection::vec(0.001..0.25_f64, 1..200),
        ) {
            let mut played = ReplayState::new(logged(&steps));
            played.set_speed(4.0);
            played.play();
            let mut last = played.position().value;
            for dt in dts {
                played.tick(dt);
                let here = played.position();
                prop_assert!(here.value >= last);
                last = here.value;
                let mut sought = ReplayState::new(logged(&steps));
                sought.seek(played.time());
                prop_assert_eq!(sought.position(), here);
                prop_assert_eq!(sought.current_frame(), played.current_frame());
            }
        }
    }

    /// The figures stay on the straight line and the scene has the curve.
    #[test]
    fn the_position_is_smooth_and_the_frame_is_linear() {
        let strokes = logged(&[(20, 100), (20, 80), (20, 100), (20, 100)]);
        let mut state = ReplayState::new(strokes.clone());
        assert_eq!(state.position().value, 10.0);
        state.seek(1.0);
        assert_eq!(state.current_frame().d, 14.0);
        // The slopes are 4 m/s at the first end and 0 at the rest.
        assert!((state.position().value - 15.0).abs() < 1e-12);
        state.seek(30.0);
        assert_eq!(
            state.position(),
            CurvePoint {
                value: 18.0,
                slope: 0.0
            }
        );
        state.seek(1e9);
        assert_eq!(state.position().value, strokes[4].d);
        assert_eq!(state.position().slope, 5.0);
    }

    fn ladder_strokes() -> Vec<Stroke> {
        let mk = |t, d, pace, spm, hr, watts| Stroke {
            t,
            d,
            pace,
            spm,
            hr: Some(hr),
            watts,
            raw_t: None,
            raw_d: None,
        };
        vec![
            mk(0.0, 0.0, 120.0, 28.0, 140.0, 100.0),
            mk(10.0, 50.0, 110.0, 30.0, 150.0, 120.0),
            mk(20.0, 100.0, 100.0, 32.0, 160.0, 140.0),
        ]
    }

    #[test]
    fn sample_at_returns_zeros_for_empty_strokes() {
        let f = sample_at(&[], 5.0);
        assert_eq!(f.d, 0.0);
        assert_eq!(f.pace, 0.0);
        assert_eq!(f.progress, 0.0);
    }

    #[test]
    fn sample_at_clamps_before_first_sample() {
        let strokes = ladder_strokes();
        let f = sample_at(&strokes, -1.0);
        assert_eq!(f.pace, strokes[0].pace);
        assert_eq!(f.d, strokes[0].d);
        assert_eq!(f.progress, 0.0);
    }

    #[test]
    fn sample_at_clamps_after_last_sample() {
        let strokes = ladder_strokes();
        let f = sample_at(&strokes, 100.0);
        let last = strokes[strokes.len() - 1];
        assert_eq!(f.pace, last.pace);
        assert_eq!(f.d, last.d);
        assert_eq!(f.progress, 1.0);
    }

    #[test]
    fn sample_at_returns_exact_values_on_stroke_timestamps() {
        let strokes = ladder_strokes();
        let mid = strokes[1];
        let f = sample_at(&strokes, mid.t);
        assert_eq!(f.pace, mid.pace);
        assert_eq!(f.d, mid.d);
        assert_eq!(f.spm, mid.spm);
        assert_eq!(f.hr, mid.hr);
    }

    #[test]
    fn sample_at_interpolates_mid_stroke() {
        let strokes = ladder_strokes();
        let f = sample_at(&strokes, 15.0);
        assert_eq!(f.t, 15.0);
        assert!(f.pace > 100.0 && f.pace < 120.0);
        assert!(f.d > 50.0 && f.d < 100.0);
        assert!((f.progress - 0.75).abs() < 1e-5);
    }

    #[test]
    fn sample_at_interpolates_heart_rate_when_both_ends_have_hr() {
        let strokes = ladder_strokes();
        let f = sample_at(&strokes, 15.0);
        let hr = f.hr.expect("hr");
        assert!(hr > 150.0 && hr < 160.0);
    }

    #[test]
    fn sample_at_carries_a_single_sided_hr() {
        let mk = |t, hr| Stroke {
            t,
            d: 0.0,
            pace: 120.0,
            spm: 28.0,
            hr,
            watts: 0.0,
            raw_t: None,
            raw_d: None,
        };
        let strokes = vec![mk(0.0, Some(140.0)), mk(10.0, None)];
        assert_eq!(sample_at(&strokes, 5.0).hr, Some(140.0));
        let late_hr_strokes = vec![mk(0.0, None), mk(10.0, Some(150.0))];
        assert_eq!(sample_at(&late_hr_strokes, 5.0).hr, Some(150.0));
    }

    #[test]
    fn player_and_ghost_share_the_engine_clock() {
        let player = vec![
            Stroke {
                t: 0.0,
                d: 0.0,
                pace: 120.0,
                spm: 28.0,
                hr: None,
                watts: 200.0,
                raw_t: None,
                raw_d: None,
            },
            Stroke {
                t: 60.0,
                d: 250.0,
                pace: 118.0,
                spm: 29.0,
                hr: None,
                watts: 210.0,
                raw_t: None,
                raw_d: None,
            },
            Stroke {
                t: 120.0,
                d: 500.0,
                pace: 116.0,
                spm: 30.0,
                hr: None,
                watts: 220.0,
                raw_t: None,
                raw_d: None,
            },
        ];
        let ghost = vec![
            Stroke {
                t: 0.0,
                d: 0.0,
                pace: 125.0,
                spm: 26.0,
                hr: None,
                watts: 180.0,
                raw_t: None,
                raw_d: None,
            },
            Stroke {
                t: 60.0,
                d: 230.0,
                pace: 124.0,
                spm: 27.0,
                hr: None,
                watts: 185.0,
                raw_t: None,
                raw_d: None,
            },
            Stroke {
                t: 120.0,
                d: 480.0,
                pace: 122.0,
                spm: 28.0,
                hr: None,
                watts: 190.0,
                raw_t: None,
                raw_d: None,
            },
        ];
        for t in [0.0, 30.0, 60.0, 90.0, 120.0, 150.0] {
            let pf = sample_at(&player, t);
            let gf = sample_at(&ghost, t);
            assert_eq!(pf.t, gf.t);
            assert_eq!(pf.t, t);
        }
    }

    #[test]
    fn replay_state_plays_seeks_and_stops_at_the_end() {
        let mut state = ReplayState::new(ladder_strokes());
        assert_eq!(state.duration(), 20.0);
        assert!(!state.playing());
        state.play();
        assert!(state.playing());
        assert!(state.tick(1.0));
        assert!((state.time() - 1.0).abs() < 1e-9);
        state.set_speed(2.0);
        state.tick(2.0);
        assert!((state.time() - 5.0).abs() < 1e-9);
        state.seek(-5.0);
        assert_eq!(state.time(), 0.0);
        state.seek(1e9);
        assert_eq!(state.time(), 20.0);
        state.pause();
        assert!(!state.playing());
        state.tick(1.0); // paused: the time does not change
        assert_eq!(state.time(), 20.0);
        state.play(); // at the end: starts again
        assert_eq!(state.time(), 0.0);
        state.set_speed(4.0);
        for _ in 0..10 {
            state.tick(1.0);
        }
        assert!(!state.playing());
        assert_eq!(state.time(), 20.0);
    }

    #[test]
    fn replay_state_handles_non_zero_origins() {
        let strokes: Vec<Stroke> = ladder_strokes()
            .into_iter()
            .map(|mut s| {
                s.t += 1000.0;
                s
            })
            .collect();
        let mut state = ReplayState::new(strokes);
        assert_eq!(state.duration(), 20.0);
        state.play();
        state.tick(10.0);
        let frame = state.current_frame();
        assert_eq!(frame.t, 10.0);
        assert!((frame.d - 50.0).abs() < 1e-9);
        assert!((frame.progress - 0.5).abs() < 1e-9);
    }

    #[test]
    fn replay_state_empty_timeline_never_plays() {
        let mut state = ReplayState::new(Vec::new());
        assert_eq!(state.duration(), 0.0);
        state.play();
        assert!(!state.playing());
        assert!(!state.tick(1.0));
    }

    #[test]
    fn replay_speed_presets_round_trip() {
        assert_eq!(ReplaySpeed::from_factor(2.0), ReplaySpeed::Two);
        assert_eq!(ReplaySpeed::from_factor(3.0), ReplaySpeed::One);
        assert_eq!(ReplaySpeed::Four.label(), "4×");
    }
}
