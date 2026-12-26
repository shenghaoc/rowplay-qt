// SPDX-License-Identifier: GPL-3.0-or-later
//! Replay samples and playback state.
//!
//! `sample_at` is a pure function, so that a ghost
//! track and the live track use the same clock. The core has no clock: a
//! QML `FrameAnimation` calls `tick(dt)`.
//!
//! There are two distances. [`Frame::d`] is on the straight line between two
//! logged samples, for the figures (the HUD distance, the race gap and the
//! race result). [`super::travel::Travel`] is on the smooth curve through
//! the same samples, for the scene.
//!
//! The two use one clock: the workout clock, which is 0 at the start of the
//! workout. A log has no row at 0 s, thus [`logged_line`] puts an origin
//! there.

use super::rests::{RestClock, Resting};
use crate::formatting::Locale;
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
    // Rows at the same time, as in a log of whole seconds, are one sample:
    // the last of them, as the curve of the scene has it. Thus the line has
    // no jump.
    while hi + 1 < n && strokes[hi + 1].t == strokes[hi].t {
        hi += 1;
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

    /// Returns the UI label, such as `0.5×`.
    #[must_use]
    pub fn label(self, locale: &dyn Locale) -> String {
        let factor = self.factor();
        let decimals = u8::from(factor.fract() != 0.0);
        format!("{}×", locale.number(factor, decimals))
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

/// The seconds of playback after the last row: the finish glide.
///
/// This is a presentation choice and not a measured value. At 1× the HUD
/// holds the final figures and the verdict for this time, which is long
/// enough to read one line of text, and the athlete holds the rest pose
/// while the course runs on. A RowErg boat at 4.5 m/s loses 45 % of its
/// speed in it, thus the deceleration is visible
/// ([`super::travel::Travel`]).
pub const FINISH_GLIDE_SECONDS: f64 = 6.0;

/// Returns the logged line on the workout clock: the rows, after an origin
/// at 0 s and 0 m with the figures of the first row.
///
/// A log starts at the start of the workout, thus its first row ends after
/// 0 s. A line that already starts at 0 s, or a row that is not finite or
/// goes back in time or distance, gets no origin.
#[must_use]
pub fn logged_line(strokes: &[Stroke]) -> Vec<Stroke> {
    let mut line = Vec::with_capacity(strokes.len() + 1);
    if let Some(first) = strokes.first()
        && first.t.is_finite()
        && first.d.is_finite()
        && first.t > 0.0
        && first.d >= 0.0
    {
        line.push(Stroke {
            t: 0.0,
            d: 0.0,
            raw_t: None,
            raw_d: None,
            ..*first
        });
    }
    line.extend_from_slice(strokes);
    line
}

/// Returns the logged line of a workout ([`logged_line`]) to the logbook
/// time `time` (s) and distance `distance` (m).
///
/// A log of strokes can end before the logbook: the monitor logs a stroke
/// when it ends, and a workout of a set time or distance ends in a stroke.
/// The line then gets a last sample at the logbook time, with the larger of
/// the two distances and the figures of the last row. A logbook time that is
/// not finite or not after the last row adds nothing.
#[must_use]
pub fn workout_line(strokes: &[Stroke], time: f64, distance: f64) -> Vec<Stroke> {
    let mut line = logged_line(strokes);
    if let Some(last) = line.last().copied()
        && time.is_finite()
        && time > last.t
    {
        line.push(Stroke {
            t: time,
            d: if distance.is_finite() {
                distance.max(last.d)
            } else {
                last.d
            },
            raw_t: None,
            raw_d: None,
            ..last
        });
    }
    line
}

/// Returns the first time on `line` at which the distance is `distance`
/// (s), by linear interpolation. A distance before the start of the line
/// gives its first time, and one after its end gives `None`.
///
/// Where the line is level at `distance` (a rest), the result is the time at
/// which it got there.
///
/// The line is that of [`sample_at`]: rows at one time are one sample, the
/// last of them. Thus `sample_at` gives `distance` at the time that this
/// function returns.
#[must_use]
pub fn time_at_distance(line: &[Stroke], distance: f64) -> Option<f64> {
    let first = line.first()?;
    if !distance.is_finite() {
        return None;
    }
    if distance <= first.d {
        return Some(first.t);
    }
    // The distance of a log never decreases, thus a binary search finds the
    // first sample at or past `distance`.
    let next = line.partition_point(|sample| sample.d < distance);
    let at = line.get(next)?.t;
    // The sample at that time is the last row there, and the sample before
    // it is the last row before that time.
    let upper = line[next..].iter().take_while(|row| row.t == at).last()?;
    let Some(lower) = line[..next].iter().rfind(|row| row.t < at) else {
        return Some(at);
    };
    let rise = upper.d - lower.d;
    if rise <= 0.0 {
        return Some(upper.t);
    }
    Some(lower.t + (upper.t - lower.t) * (distance - lower.d) / rise)
}

/// The playback state machine, which external ticks move.
///
/// The playback time is the workout clock: 0 at the start of the workout,
/// with the rests of an interval workout in it ([`RestClock`]). The figures
/// are on the work time, which holds in a rest. The rows end at
/// [`Self::finish`]: the logbook time and the rests before it. The playback
/// goes on for [`FINISH_GLIDE_SECONDS`] after it, and the figures hold
/// their final values there.
#[derive(Debug, Clone)]
pub struct ReplayState {
    strokes: Vec<Stroke>,
    /// The logged line on the work time ([`logged_line`]).
    line: Vec<Stroke>,
    /// The rests on the clock.
    rests: RestClock,
    /// The end of the last row on the clock (s): the logbook time and the
    /// rests.
    finish: f64,
    /// The duration of the playback in seconds, the finish glide included.
    duration: f64,
    /// The playback time in seconds.
    time: f64,
    playing: bool,
    speed: ReplaySpeed,
    current_frame: Frame,
}

impl ReplayState {
    /// Makes the playback state for a stroke timeline.
    #[must_use]
    pub fn new(strokes: Vec<Stroke>) -> Self {
        let line = logged_line(&strokes);
        Self::with_line(strokes, line)
    }

    /// Makes the playback state for a workout: its strokes, to the logbook
    /// time and distance ([`workout_line`]).
    #[must_use]
    pub fn for_workout(strokes: Vec<Stroke>, time: f64, distance: f64) -> Self {
        let line = workout_line(&strokes, time, distance);
        Self::with_line(strokes, line)
    }

    fn with_line(strokes: Vec<Stroke>, line: Vec<Stroke>) -> Self {
        let mut state = ReplayState {
            strokes,
            line,
            rests: RestClock::default(),
            finish: 0.0,
            duration: 0.0,
            time: 0.0,
            playing: false,
            speed: ReplaySpeed::One,
            current_frame: Frame::zero(0.0),
        };
        state.set_rests(RestClock::default());
        state
    }

    /// Puts `rests` on the clock: the rests of the workout, or for a rival
    /// those of the player. The time keeps its work time.
    pub fn set_rests(&mut self, rests: RestClock) {
        let work = self.rests.work(self.time);
        self.rests = rests;
        let end = self
            .line
            .last()
            .map_or(0.0, |s| if s.t.is_finite() { s.t.max(0.0) } else { 0.0 });
        self.finish = if end > 0.0 {
            self.rests.clock(end)
        } else {
            0.0
        };
        self.duration = if self.finish > 0.0 {
            self.finish + FINISH_GLIDE_SECONDS
        } else {
            0.0
        };
        self.time = self.rests.clock(work).clamp(0.0, self.duration);
        self.emit();
    }

    /// Returns the rests on the clock.
    #[must_use]
    pub fn rests(&self) -> &RestClock {
        &self.rests
    }

    /// Returns the duration of the playback in seconds, the rests and the
    /// finish glide included.
    #[must_use]
    pub fn duration(&self) -> f64 {
        self.duration
    }

    /// Returns the end of the last row on the clock in seconds: the logbook
    /// time and the rests before it.
    #[must_use]
    pub fn finish(&self) -> f64 {
        self.finish
    }

    /// Returns the end of the last row on the work time in seconds: the
    /// logbook time, the total of the HUD.
    #[must_use]
    pub fn work_finish(&self) -> f64 {
        self.rests.work(self.finish)
    }

    /// Returns the work time at the playback time (s): it holds in a rest
    /// and at the finish.
    #[must_use]
    pub fn work_time(&self) -> f64 {
        self.rests.work(self.time.min(self.finish))
    }

    /// Returns the rest at the playback time, if it is in one.
    #[must_use]
    pub fn resting(&self) -> Option<Resting> {
        self.rests.resting(self.time)
    }

    /// Returns the stroke samples of this replay.
    #[must_use]
    pub fn strokes(&self) -> &[Stroke] {
        &self.strokes
    }

    /// Returns the logged line on the workout clock ([`logged_line`]).
    #[must_use]
    pub fn line(&self) -> &[Stroke] {
        &self.line
    }

    /// Returns the playback time in seconds: the workout clock, with the
    /// rests.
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

    /// Returns the figures at the playback time. They are on the logged
    /// line at the work time ([`Self::work_time`]), thus they hold in a rest
    /// and after the finish. `t` is the work time.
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
        self.time = if t.is_finite() {
            t.clamp(0.0, self.duration)
        } else {
            0.0
        };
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
        let clock = self.time.min(self.finish);
        let work = self.rests.work(clock);
        let mut frame = sample_at(&self.line, work);
        frame.t = work;
        frame.progress = if self.finish > 0.0 {
            (clock / self.finish).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.current_frame = frame;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::rests::Rest;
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
        /// A seek to `t` gives the same figures as playback to `t`, and the
        /// distance does not decrease on the way, also in the rest and the
        /// finish glide.
        #[test]
        fn a_seek_gives_the_same_figures_as_playback(
            steps in proptest::collection::vec((15..40_u32, 40..130_u32), 4..40),
            dts in proptest::collection::vec(0.001..2.0_f64, 1..200),
            rests in proptest::collection::vec((0.0..1.0_f64, 1.0..90.0_f64), 0..3),
        ) {
            let strokes = logged(&steps);
            let end = strokes.last().expect("a row").t;
            let mut rests: Vec<Rest> = rests
                .iter()
                .map(|(at, seconds)| Rest {
                    work: strokes[(at * strokes.len() as f64) as usize].t,
                    seconds: *seconds,
                    distance: None,
                })
                .collect();
            rests.sort_by(|a, b| a.work.total_cmp(&b.work));
            let clock = RestClock::new(rests, end);
            let mut played = ReplayState::new(strokes.clone());
            played.set_rests(clock.clone());
            played.set_speed(4.0);
            played.play();
            let mut last = played.current_frame().d;
            for dt in dts {
                played.tick(dt);
                let here = played.current_frame();
                prop_assert!(here.d >= last);
                last = here.d;
                let mut sought = ReplayState::new(strokes.clone());
                sought.set_rests(clock.clone());
                sought.seek(played.time());
                prop_assert_eq!(sought.current_frame(), here);
                prop_assert_eq!(here.t, played.work_time());
            }
        }
    }

    /// The clock is the workout clock: the line has an origin at 0 s and 0 m
    /// with the figures of the first row, and the first row ends after it.
    #[test]
    fn the_clock_is_the_workout_clock() {
        let strokes = logged(&[(20, 100), (20, 80), (20, 100), (20, 100)]);
        let mut state = ReplayState::new(strokes.clone());
        assert_eq!(state.time(), 0.0);
        assert_eq!(state.line()[0].t, 0.0);
        assert_eq!(state.line()[0].d, 0.0);
        assert_eq!(state.line()[0].pace, strokes[0].pace);
        assert_eq!(&state.line()[1..], strokes.as_slice());
        assert_eq!(state.current_frame().d, 0.0);
        state.seek(1.0);
        assert!((state.current_frame().d - 5.0).abs() < 1e-12);
        state.seek(2.0);
        assert_eq!(state.current_frame().d, 10.0);
        // A line that starts at 0 s gets no second origin.
        assert_eq!(logged_line(&ladder_strokes()), ladder_strokes());
    }

    /// A log of strokes that ends before the logbook gets a last sample at
    /// the logbook time and distance, thus the total of the HUD is the
    /// logbook time.
    #[test]
    fn the_line_ends_at_the_logbook_time() {
        let strokes = logged(&[(20, 100), (20, 80), (20, 100)]);
        let last = *strokes.last().expect("a row");
        let state = ReplayState::for_workout(strokes.clone(), last.t + 0.5, last.d + 4.0);
        assert_eq!(state.finish(), last.t + 0.5);
        assert_eq!(state.duration(), last.t + 0.5 + FINISH_GLIDE_SECONDS);
        let end = state.line().last().expect("a sample");
        assert_eq!(
            (end.t, end.d, end.pace),
            (last.t + 0.5, last.d + 4.0, last.pace)
        );
        assert_eq!((end.raw_t, end.raw_d), (None, None));
        // A logbook at the last row, or before it, adds nothing.
        let line = logged_line(&strokes);
        assert_eq!(workout_line(&strokes, last.t, last.d), line);
        assert_eq!(workout_line(&strokes, last.t - 1.0, last.d), line);
        assert_eq!(workout_line(&strokes, f64::NAN, last.d), line);
        // A logbook distance short of the log keeps the logged distance.
        let short = workout_line(&strokes, last.t + 1.0, last.d - 5.0);
        assert_eq!(short.last().expect("a sample").d, last.d);
    }

    /// The total of the HUD is the logbook time: the end of the last row.
    /// The playback goes on for the finish glide, where the figures hold.
    #[test]
    fn the_figures_hold_in_the_finish_glide() {
        let strokes = logged(&[(20, 100), (20, 80), (20, 100), (20, 100)]);
        let logbook = strokes.last().expect("a row").t;
        let mut state = ReplayState::new(strokes.clone());
        assert_eq!(state.finish(), logbook);
        assert_eq!(state.duration(), logbook + FINISH_GLIDE_SECONDS);
        state.seek(logbook);
        let end = state.current_frame();
        assert_eq!(end.t, logbook);
        assert_eq!(end.progress, 1.0);
        for after in [0.1, 3.0, FINISH_GLIDE_SECONDS, 1e9] {
            state.seek(logbook + after);
            assert_eq!(state.current_frame(), end, "{after}");
        }
        assert_eq!(state.time(), state.duration());
    }

    /// Rows at one time are one sample for the two directions: the time at
    /// which the line is at a distance is the time at which [`sample_at`]
    /// gives that distance. The rows `(2 s, 6 m)` and `(2 s, 10 m)` are the
    /// sample `(2 s, 10 m)`: the line is at 4 m at 0.8 s and at 8 m at
    /// 1.6 s, and not at 1.333 s and 2 s.
    #[test]
    fn time_at_distance_is_on_the_line_of_sample_at() {
        let row = |t: f64, d: f64| Stroke::new(t, d, 120.0, 30.0, 200.0);
        let line = [row(0.0, 0.0), row(2.0, 6.0), row(2.0, 10.0), row(4.0, 20.0)];
        for (distance, time) in [(4.0, 0.8), (6.0, 1.2), (8.0, 1.6), (10.0, 2.0), (15.0, 3.0)] {
            let at = time_at_distance(&line, distance).expect("on the line");
            assert!((at - time).abs() < 1e-12, "{distance}: {at}");
            assert!(
                (sample_at(&line, at).d - distance).abs() < 1e-12,
                "{distance}"
            );
        }
        // Three rows at one time, and a rest after them.
        let held = [
            row(0.0, 0.0),
            row(3.0, 3.0),
            row(3.0, 6.0),
            row(3.0, 9.0),
            row(8.0, 9.0),
            row(10.0, 19.0),
        ];
        for distance in [1.0, 3.0, 4.5, 6.0, 8.0, 9.0, 12.0] {
            let at = time_at_distance(&held, distance).expect("on the line");
            assert!(
                (sample_at(&held, at).d - distance).abs() < 1e-12,
                "{distance}: {at}"
            );
        }
        assert_eq!(time_at_distance(&held, 9.0), Some(3.0));
    }

    /// In a rest the work clock and the distance hold and the rest counts
    /// down. The total of the HUD is the logbook time; the clock at the
    /// finish has the rests in it.
    #[test]
    fn the_figures_hold_in_a_rest() {
        let strokes = logged(&[(20, 100), (20, 80), (20, 100), (20, 100)]);
        let logbook = strokes.last().expect("a row").t;
        let rest = Rest {
            work: strokes[1].t,
            seconds: 60.0,
            distance: None,
        };
        let mut state = ReplayState::new(strokes.clone());
        state.seek(5.0);
        state.set_rests(RestClock::new([rest], logbook));
        assert_eq!(state.time(), 65.0, "the work time stays: after the rest");
        assert_eq!(state.finish(), logbook + 60.0);
        assert_eq!(state.duration(), logbook + 60.0 + FINISH_GLIDE_SECONDS);
        state.seek(rest.work);
        let held = state.current_frame();
        assert_eq!(held.d, strokes[1].d);
        for into in [0.5, 30.0, 59.9] {
            state.seek(rest.work + into);
            let frame = state.current_frame();
            assert_eq!(
                (frame.t, frame.d, frame.pace),
                (held.t, held.d, held.pace),
                "{into}"
            );
            assert_eq!(state.work_time(), rest.work);
            let resting = state.resting().expect("a rest");
            assert!((resting.left - (60.0 - into)).abs() < 1e-9);
        }
        state.seek(rest.work + 61.0);
        assert!(state.resting().is_none());
        assert!((state.work_time() - rest.work - 1.0).abs() < 1e-9);
        state.seek(state.finish());
        assert_eq!(
            state.current_frame().t,
            logbook,
            "the HUD clock at the finish"
        );
        assert_eq!(state.work_finish(), logbook, "the HUD total");
        assert_eq!(state.current_frame().progress, 1.0);
    }

    #[test]
    fn time_at_distance_is_the_first_time_there() {
        let line = logged_line(&[
            Stroke::new(10.0, 50.0, 100.0, 30.0, 0.0),
            Stroke::new(20.0, 50.0, 100.0, 30.0, 0.0),
            Stroke::new(30.0, 150.0, 100.0, 30.0, 0.0),
        ]);
        assert_eq!(time_at_distance(&line, -1.0), Some(0.0));
        assert_eq!(time_at_distance(&line, 0.0), Some(0.0));
        assert_eq!(time_at_distance(&line, 25.0), Some(5.0));
        // The level part is a rest: the time at which it got there.
        assert_eq!(time_at_distance(&line, 50.0), Some(10.0));
        assert_eq!(time_at_distance(&line, 100.0), Some(25.0));
        assert_eq!(time_at_distance(&line, 150.0), Some(30.0));
        assert_eq!(time_at_distance(&line, 150.1), None);
        assert_eq!(time_at_distance(&[], 1.0), None);
        assert_eq!(time_at_distance(&line, f64::NAN), None);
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
        let end = 20.0 + FINISH_GLIDE_SECONDS;
        assert_eq!(state.duration(), end);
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
        assert_eq!(state.time(), end);
        state.pause();
        assert!(!state.playing());
        state.tick(1.0); // paused: the time does not change
        assert_eq!(state.time(), end);
        state.play(); // at the end: starts again
        assert_eq!(state.time(), 0.0);
        state.set_speed(4.0);
        for _ in 0..10 {
            state.tick(1.0);
        }
        assert!(!state.playing());
        assert_eq!(state.time(), end);
    }

    /// A log whose first row ends late starts at 0 s all the same: the
    /// time before the first row is in the workout.
    #[test]
    fn replay_state_counts_the_time_before_the_first_row() {
        let strokes: Vec<Stroke> = ladder_strokes()
            .into_iter()
            .map(|mut s| {
                s.t += 1000.0;
                s.d += 4000.0;
                s
            })
            .collect();
        let mut state = ReplayState::new(strokes);
        assert_eq!(state.finish(), 1020.0);
        state.play();
        state.tick(500.0);
        let frame = state.current_frame();
        assert_eq!(frame.t, 500.0);
        assert!((frame.d - 2000.0).abs() < 1e-9);
        assert!((frame.progress - 500.0 / 1020.0).abs() < 1e-9);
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
        let label = |speed: ReplaySpeed| speed.label(&crate::formatting::CLocale);
        assert_eq!(label(ReplaySpeed::Four), "4×");
        assert_eq!(label(ReplaySpeed::OneAndHalf), "1.5×");
    }
}
