// SPDX-License-Identifier: GPL-3.0-or-later
//! The scene of one athlete over the clock: parts of strokes from rest, with
//! a glide to a stop between them.
//!
//! A part ends at a rest of the workout ([`RestClock`]) or at a pause in a
//! log of strokes: a row that is slower than 0.8 of its neighbours, longer
//! than its distance needs by a stroke or more, and two strokes long at
//! least ([`pauses`]). Each part is a [`Travel`] of its rows from rest: a
//! standing start, the strokes, and a glide to a stop.
//!
//! - In a rest the glide lasts the rest. The athlete holds the rest pose,
//!   then comes forward to the catch. It goes no farther than the rest
//!   distance of the logbook, where that is more than 0. The rest distance
//!   is not in the work distance, thus the scene is ahead of the logged
//!   distance by the glides of the rests.
//! - In a pause the glide and the standing start of the next part are in
//!   the time and the distance of the row. The next part starts one stroke
//!   (to the moment of the row) before the end of the row, and the glide
//!   ends there. The glide goes no farther than the distance of the row,
//!   less a quarter of a stroke for the standing start. If the athlete
//!   would glide on past that, it holds water ([`super::travel::Gap`]).
//!
//! The parts are on the clock of the playback: the work time, with the
//! rests in it ([`RestClock::clock`]). See `docs/rests-and-pauses.md`.

use crate::models::{Sport, Stroke};

use super::rests::RestClock;
use super::travel::{Gap, Travel};
use rowplay_geometry::monotone_curve::CurvePoint;
use rowplay_geometry::stroke_model::{
    Grid, StrokePose, StrokeTimeline, build_stroke_timeline, build_stroke_timeline_on, row_moment,
    time_step,
};

/// A row is a pause if its speed is less than this part of the mean speed of
/// the rows on its two sides. It is a choice: a rower who stops for a
/// moment and goes on at the same pace is well under it, and a steady row
/// of a log at whole seconds is within 10 % of its neighbours
/// (`docs/rests-and-pauses.md`).
pub const PAUSE_SPEED_SHARE: f64 = 0.8;

/// The part of a stroke of the row after a pause that the glide leaves for
/// the standing start. It is a choice: the hull from rest goes about a
/// quarter of the distance of a steady stroke in the first drive
/// ([`Travel::start_miss`]).
const START_ROOM: f64 = 0.25;

/// One part of the scene.
#[derive(Debug, Clone, PartialEq)]
struct Part {
    /// The clock (s) at the start of the part.
    from: f64,
    /// The position in the scene (m) at the start of the part.
    distance: f64,
    /// The strokes before the part.
    cycle: f64,
    /// The rows before the part.
    index: usize,
    /// The work time (s) and the logged distance (m) at the start of the
    /// part.
    work: f64,
    logged: f64,
    timeline: StrokeTimeline,
    travel: Travel,
}

/// The end of a part and the start of the next, in work time (s).
#[derive(Debug, Clone, PartialEq)]
struct Cut {
    end: f64,
    start: f64,
    /// The glide (s on the clock).
    seconds: f64,
    /// The most distance of the glide (m).
    cap: f64,
    /// The bounds of the part of the glide that is in the logged distance
    /// (m): all of it in a pause, none in a rest.
    in_log: (f64, f64),
    /// The distance of the row of a pause (m).
    row: f64,
    /// The end of the row of a pause (s), or the end of a rest.
    row_end: f64,
    /// The pauses of the log in the cut: 0 for a rest, and more than 1 where
    /// one glide holds more than one pause row.
    pauses: usize,
    /// The times of a rest in the glide (s) and the most distance in it
    /// (m), where the cut is more than one rest: each rest keeps its rest
    /// distance.
    limits: Vec<(f64, f64, f64)>,
}

/// The scene of one athlete: its parts on the clock.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    parts: Vec<Part>,
    pauses: usize,
}

/// The sample of `line` at `t`: the last row at `t` if there is one (a log
/// at whole seconds has rows at one time), else by linear interpolation,
/// with the figures of the row that holds it.
fn cut_sample(line: &[Stroke], t: f64) -> Stroke {
    let after = line.partition_point(|sample| sample.t <= t + 1e-9);
    if after > 0 && line[after - 1].t >= t - 1e-9 {
        return Stroke {
            t,
            raw_t: None,
            raw_d: None,
            ..line[after - 1]
        };
    }
    let next = after.min(line.len() - 1);
    let row = line[next];
    let before = line[next.saturating_sub(1)];
    let d = if row.t > before.t {
        before.d + (row.d - before.d) * ((t - before.t) / (row.t - before.t)).clamp(0.0, 1.0)
    } else {
        row.d
    };
    Stroke {
        t,
        d,
        raw_t: None,
        raw_d: None,
        ..row
    }
}

/// The rows of `line` after the work time `from` to `to`: the times of its
/// samples, and a part of a row at `to`.
fn rows_between(line: &[Stroke], from: f64, to: f64) -> usize {
    let mut times: Vec<f64> = line
        .iter()
        .map(|sample| sample.t)
        .filter(|t| *t > from + 1e-9 && *t < to + 1e-9)
        .collect();
    times.dedup();
    let whole = times.last().is_some_and(|t| *t > to - 1e-9);
    times.len() + usize::from(!whole)
}

/// The rows of `line` from the work time `from` to `to`, on a clock and a
/// distance that start at 0 at `from` and at `base` (m). The first sample
/// is an origin with the figures of the first row; the last is at `to`.
fn part_line(line: &[Stroke], from: f64, to: f64, base: f64) -> Vec<Stroke> {
    const EPSILON: f64 = 1e-9;
    let mut rows: Vec<Stroke> = line
        .iter()
        .filter(|sample| sample.t > from + EPSILON && sample.t <= to + EPSILON)
        .copied()
        .collect();
    if rows.last().is_none_or(|last| last.t < to - EPSILON) {
        rows.push(cut_sample(line, to));
    }
    let mut part = Vec::with_capacity(rows.len() + 1);
    part.push(Stroke {
        t: 0.0,
        d: 0.0,
        raw_t: None,
        raw_d: None,
        ..rows[0]
    });
    part.extend(rows.into_iter().map(|row| Stroke {
        t: row.t - from,
        d: row.d - base,
        ..row
    }));
    part
}

/// The pauses of a log of strokes, whose times have the resolution `step`
/// (s): the rows that are slower than [`PAUSE_SPEED_SHARE`] of their
/// neighbours, that take a stroke and a step more than their distance needs
/// at the speed of the neighbours, and that last two strokes and a step at
/// least: the stop and the first stroke from rest. A row of a log at whole
/// seconds that holds two strokes is not a pause.
fn pauses(timeline: &StrokeTimeline, rests: &RestClock, step: f64) -> Vec<Cut> {
    let entries = &timeline.entries;
    if !timeline.real || entries.len() < 3 {
        return Vec::new();
    }
    let speed = |index: usize| {
        let entry = &entries[index];
        let seconds = entry.end_t - entry.start_t;
        if seconds > 0.0 {
            (entry.end_d - entry.start_d) / seconds
        } else {
            0.0
        }
    };
    (1..entries.len() - 1)
        .filter_map(|index| {
            let entry = &entries[index];
            let around = f64::midpoint(speed(index - 1), speed(index + 1));
            // The rate of the row of a pause is not that of a stroke: the
            // athlete goes on at the rate of the next row.
            let rate = entries[index + 1].spm;
            let period = 60.0 / rate;
            let seconds = entry.end_t - entry.start_t;
            let lost = seconds - (entry.end_d - entry.start_d) / around;
            if !(speed(index) < PAUSE_SPEED_SHARE * around
                && lost >= period + step
                && seconds >= 2.0 * period + step)
            {
                return None;
            }
            // A rest in the row is no row of a pause. A rest at its start
            // is one glide with it ([`Scene::new`]).
            if rests
                .rests()
                .iter()
                .any(|rest| rest.work > entry.start_t + 1e-6 && rest.work < entry.end_t - 1e-6)
            {
                return None;
            }
            let first = row_moment(timeline.sport, rate) * period;
            let start = entry.end_t - first;
            if !(first.is_finite() && start > entry.start_t) {
                return None;
            }
            Some(Cut {
                end: entry.start_t,
                start,
                seconds: start - entry.start_t,
                cap: (entry.end_d - entry.start_d - START_ROOM * around * period).max(0.0),
                in_log: (0.0, f64::INFINITY),
                row: entry.end_d - entry.start_d,
                row_end: entry.end_t,
                pauses: 1,
                limits: Vec::new(),
            })
        })
        .collect()
}

/// The limits of the glide of `cut` when a cut joins it: its own, and its
/// rest distance in its time, if it is a rest with one. The glide of the two
/// cuts stays within the rest distance of the first one in its time.
fn limits_with(cut: &Cut) -> Vec<(f64, f64, f64)> {
    let mut limits = cut.limits.clone();
    if cut.pauses == 0 && cut.cap.is_finite() {
        limits.push((0.0, cut.seconds, cut.cap));
    }
    limits
}

/// The cuts of `cuts`, in order of their times, with each rest at the start
/// of a pause row and that pause as one cut: one glide, the rest and the
/// pause, to the start in the row.
///
/// This is before a cut joins the cut before it over a row ([`Scene::new`]).
/// If the rest joined a rest one row before it first, the glide of the two
/// rests would start before the pause, and the pause would have no place.
fn join_rests_at_pauses(cuts: Vec<Cut>) -> Vec<Cut> {
    let mut joined: Vec<Cut> = Vec::with_capacity(cuts.len());
    for cut in cuts {
        match joined.last_mut() {
            Some(last)
                if cut.pauses > 0 && last.pauses == 0 && (cut.end - last.end).abs() < 1e-6 =>
            {
                *last = Cut {
                    seconds: last.seconds + cut.seconds,
                    cap: last.cap + cut.cap,
                    in_log: (0.0, cut.cap),
                    // The start in the row needs the glide of the pause,
                    // thus the rest has no limit of its own.
                    limits: Vec::new(),
                    ..cut
                };
            }
            _ => joined.push(cut),
        }
    }
    joined
}

impl Scene {
    /// The scene of the logged line `line` on the work time
    /// ([`rowplay_geometry::logged_line`]), with the rests of `rests`.
    #[must_use]
    pub fn new(line: &[Stroke], sport: Sport, real: bool, rests: &RestClock) -> Self {
        let full = build_stroke_timeline(line, sport, real);
        let step = time_step(line);
        let Some(end) = line.last().map(|last| last.t).filter(|t| *t > 0.0) else {
            return Scene {
                parts: vec![Part {
                    from: 0.0,
                    distance: 0.0,
                    cycle: 0.0,
                    index: 0,
                    work: 0.0,
                    logged: 0.0,
                    travel: Travel::new(&full, line),
                    timeline: full,
                }],
                pauses: 0,
            };
        };
        let mut cuts: Vec<Cut> = rests
            .rests()
            .iter()
            .filter(|rest| rest.work > 0.0 && rest.work < end)
            .map(|rest| Cut {
                end: rest.work,
                start: rest.work,
                seconds: rest.seconds,
                cap: rest.distance.unwrap_or(f64::INFINITY),
                in_log: (0.0, 0.0),
                row: 0.0,
                row_end: rest.work,
                pauses: 0,
                limits: Vec::new(),
            })
            .chain(pauses(&full, rests, step))
            .collect();
        cuts.sort_by(|a, b| a.end.total_cmp(&b.end).then(a.pauses.cmp(&b.pauses)));
        let cuts = join_rests_at_pauses(cuts);
        let mut kept: Vec<Cut> = Vec::with_capacity(cuts.len());
        for cut in cuts {
            match kept.last_mut() {
                // A part of fewer than two rows between two cuts is one
                // glide with the cuts on its two sides. The rows are in
                // the logged distance, and the next part starts after the
                // second cut. A pause row before a rest is such a part.
                //
                // A rest with a rest distance, a row and a pause are not one
                // glide: a glide that keeps the rest distance stops in the
                // rest, and the start in the row of the pause cannot make
                // up the row and the glide of the pause. The row is a part
                // of its own, from rest ([`Travel::ending`]).
                Some(last)
                    if rows_between(line, last.start, cut.end) < 2
                        && !(cut.pauses > 0
                            && !limits_with(last).is_empty()
                            && rows_between(line, last.start, cut.end) == 1) =>
                {
                    let rows = cut_sample(line, cut.end).d - cut_sample(line, last.end).d;
                    let before = if last.pauses > 0 { 0.0 } else { last.cap };
                    // The second cut starts at this time of the glide.
                    let second = last.seconds + (cut.end - last.start);
                    let mut limits = limits_with(last);
                    // A rest keeps its rest distance in its own time also
                    // where the cut before it has no limit: the cap of the
                    // glide is then no limit for it.
                    if cut.pauses == 0 && cut.cap.is_finite() {
                        limits.push((second, second + cut.seconds, cut.cap));
                    }
                    // The glide in the log is the rows and at most the cap of
                    // the second cut; the rest distance is not in the log.
                    *last = Cut {
                        end: last.end,
                        start: cut.start,
                        seconds: second + cut.seconds,
                        cap: before + rows + cut.cap,
                        in_log: (rows + cut.in_log.0, rows + cut.in_log.1.min(cut.cap)),
                        row: rows + cut.row,
                        row_end: cut.row_end,
                        pauses: last.pauses + cut.pauses,
                        limits: if cut.pauses > 0 { Vec::new() } else { limits },
                    };
                }
                // A part has a row at least.
                Some(last) if cut.end <= last.start + 1e-6 => {}
                _ => kept.push(cut),
            }
        }
        let pause_count = kept.iter().map(|cut| cut.pauses).sum();

        let mut parts = Vec::with_capacity(kept.len() + 1);
        // `base` is the logged distance at the start of a part, `drift` the
        // distance of the scene ahead of it: the glides of the rests.
        let (mut from, mut start, mut base, mut drift) = (0.0, 0.0, 0.0, 0.0);
        let (mut cycle, mut index) = (0.0, 0);
        for cut in kept.iter().map(Some).chain(std::iter::once(None)) {
            let to = cut.map_or(end, |cut| cut.end);
            let part = part_line(line, start, to, base);
            let grid = Grid {
                step,
                offset: start,
            };
            let timeline = build_stroke_timeline_on(&part, sport, real, grid);
            let gap = cut.map(|cut| Gap {
                seconds: cut.seconds,
                cap: cut.cap,
                limits: cut.limits.clone(),
            });
            let travel = Travel::ending(&timeline, &part, gap);
            let last = part.last().map_or(0.0, |last| last.d);
            let (stop, strokes) = travel
                .end_of_gap()
                .unwrap_or((last, timeline.phase.at(to - start).value));
            let rows = timeline.entries.len();
            parts.push(Part {
                from,
                distance: base + drift,
                cycle,
                index,
                work: start,
                logged: base,
                timeline,
                travel,
            });
            let Some(cut) = cut else { break };
            from += to - start + cut.seconds;
            cycle += strokes;
            index += rows + 1;
            // The glide of a pause is in the logged distance of its row; the
            // rest distance is not in the work distance.
            let glide = stop - last;
            let in_log = glide.clamp(cut.in_log.0, cut.in_log.1);
            base = sample_at_end(line, cut.end) + in_log;
            drift += glide - in_log;
            start = cut.start;
        }
        Scene {
            parts,
            pauses: pause_count,
        }
    }

    /// The part at the clock `t`, and the time in it.
    fn part(&self, t: f64) -> (&Part, f64) {
        let index = self
            .parts
            .partition_point(|part| part.from <= t)
            .saturating_sub(1);
        let part = &self.parts[index];
        (part, t - part.from)
    }

    /// Returns the mean distance (m) and its speed (m/s) at the clock `t`
    /// ([`Travel::mean`]).
    #[must_use]
    pub fn mean(&self, t: f64) -> CurvePoint {
        let (part, tau) = self.part(t);
        shift(part.travel.mean(tau), part.distance)
    }

    /// Returns the displacement from the mean distance (m) and its speed
    /// (m/s) at `t` ([`Travel::accent`]).
    #[must_use]
    pub fn accent(&self, t: f64) -> CurvePoint {
        let (part, tau) = self.part(t);
        part.travel.accent(tau)
    }

    /// Returns the position of the athlete (m) and its speed (m/s) at `t`.
    #[must_use]
    pub fn at(&self, t: f64) -> CurvePoint {
        let (part, tau) = self.part(t);
        shift(part.travel.at(tau), part.distance)
    }

    /// Returns the pose at `t` ([`Travel::pose`]). The row index goes on
    /// from part to part. The cranks of the BikeErg go on from where the
    /// rest before the part stopped them: a rest with a rest distance of
    /// less than a turn stops them in a turn, and the pose has that share
    /// of a turn, as [`Self::cycle`] has.
    #[must_use]
    pub fn pose(&self, t: f64) -> StrokePose {
        let (part, tau) = self.part(t);
        let mut pose = part.travel.pose(&part.timeline, tau);
        pose.index += part.index;
        let turn = part.cycle - part.cycle.floor();
        if part.timeline.sport == Sport::Bike && turn > 1e-9 {
            pose = pose.turned(turn);
        }
        pose
    }

    /// Returns the distance (m) by which the scene is ahead of the logged
    /// distance in the part at `t`: the glides of the rests before it.
    #[must_use]
    pub fn lead(&self, t: f64) -> f64 {
        let (part, _) = self.part(t);
        part.distance - part.logged
    }

    /// Returns the strokes from the start at `t` and their rate (1/s).
    #[must_use]
    pub fn cycle(&self, t: f64) -> CurvePoint {
        let (part, tau) = self.part(t);
        shift(part.travel.cycle(&part.timeline, tau), part.cycle)
    }

    /// Returns the end of the standing start of the workout (s).
    #[must_use]
    pub fn start_end(&self) -> Option<f64> {
        self.parts.first()?.travel.start_end()
    }

    /// Returns the clock (s) at the start of each part.
    #[must_use]
    pub fn part_starts(&self) -> Vec<f64> {
        self.parts.iter().map(|part| part.from).collect()
    }

    /// Returns the clock (s) at the end of the standing start of each part.
    #[must_use]
    pub fn start_ends(&self) -> Vec<f64> {
        self.parts
            .iter()
            .filter_map(|part| part.travel.start_end().map(|end| part.from + end))
            .collect()
    }

    /// Returns the number of pauses in the log
    /// (`docs/rests-and-pauses.md`). One glide can hold more than one.
    #[must_use]
    pub fn pauses(&self) -> usize {
        self.pauses
    }

    /// Returns true if a guard changed the physics of a part.
    #[must_use]
    pub fn guarded(&self) -> bool {
        self.parts.iter().any(|part| part.travel.guarded())
    }

    /// Returns true if a guard of the start of a part acted
    /// ([`Travel::start_guarded`]).
    #[must_use]
    pub fn start_guarded(&self) -> bool {
        self.parts.iter().any(|part| part.travel.start_guarded())
    }

    /// Returns true if [`rowplay_geometry::surge::Surge::keep_forward`] made the surge
    /// of a part smaller.
    #[must_use]
    pub fn kept_forward(&self) -> bool {
        self.parts.iter().any(|part| part.travel.kept_forward())
    }

    /// Returns the largest distance (m) by which the hull of a part passes
    /// behind its first logged sample ([`Travel::start_miss`]).
    #[must_use]
    pub fn start_miss(&self) -> f64 {
        self.parts
            .iter()
            .map(|part| part.travel.start_miss())
            .fold(0.0, f64::max)
    }
}

/// The logged distance at the work time `t`.
fn sample_at_end(line: &[Stroke], t: f64) -> f64 {
    cut_sample(line, t).d
}

fn shift(point: CurvePoint, by: f64) -> CurvePoint {
    CurvePoint {
        value: point.value + by,
        slope: point.slope,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_details;
    use crate::models::{Split, Workout, WorkoutDetail};
    use crate::replay::rests::Rest;
    use crate::replay::test_logs::{fixture_rows, interval_log, real_logs};
    use proptest::prelude::*;
    use rowplay_geometry::logged_line;

    /// Sorts rests by their work time.
    trait Sorted: Iterator<Item = Rest> + Sized {
        fn sorted(self) -> std::vec::IntoIter<Rest> {
            let mut rests: Vec<Rest> = self.collect();
            rests.sort_by(|a, b| a.work.total_cmp(&b.work));
            rests.into_iter()
        }
    }
    impl<I: Iterator<Item = Rest>> Sorted for I {}

    /// The interval log with a rest of 60 s after each rep, the second of
    /// 18 m. The log has no rests of its own; the rests are as the logbook
    /// gives them for a workout of intervals.
    fn interval_workout() -> (Vec<Stroke>, RestClock) {
        let strokes = interval_log();
        let ends: Vec<f64> = strokes
            .windows(2)
            .filter(|pair| pair[1].raw_t < pair[0].raw_t)
            .map(|pair| pair[0].t)
            .collect();
        assert_eq!(ends.len(), 2, "three reps");
        let mut detail = WorkoutDetail {
            workout: Workout::new(1, "2019-01-01", Sport::Rower, 1500.0, 0.0, 0.0),
            strokes: strokes.clone(),
            splits: Vec::new(),
        };
        let mut before = 0.0;
        for (index, end) in ends
            .iter()
            .chain([&strokes.last().expect("a row").t])
            .enumerate()
        {
            detail.splits.push(Split {
                rest_time: Some(60.0),
                rest_distance: Some(if index == 1 { 18.0 } else { 0.0 }),
                ..Split::new(index as u32, 500.0, end - before, 120.0)
            });
            before = *end;
        }
        let rests = RestClock::of(&detail, &strokes);
        assert_eq!(rests.rests().len(), 2, "no rest after the last rep");
        for (rest, end) in rests.rests().iter().zip(&ends) {
            assert_eq!(rest.work, *end);
        }
        (strokes, rests)
    }

    /// Demo 1005: 4 × 1500 m with rests of 90 s, as rest splits. Each rep is
    /// rowed from rest, thus each rest is at the last row of a rep.
    fn demo_intervals() -> (WorkoutDetail, RestClock) {
        let detail = demo_details()
            .into_iter()
            .find(|detail| detail.id() == 1005)
            .expect("demo 1005");
        let rests = RestClock::of(&detail, &detail.strokes);
        assert_eq!(rests.rests().len(), 3);
        (detail, rests)
    }

    /// A steady log of 2 s rows at 4.5 m/s, with a pause in the row that
    /// ends at 40 s: it takes `seconds` for `metres`.
    fn paused(seconds: f64, metres: f64) -> Vec<Stroke> {
        let mut strokes = Vec::new();
        let (mut t, mut d) = (0.0, 0.0);
        for index in 0..40 {
            if index == 19 {
                (t, d) = (t + seconds, d + metres);
            } else {
                (t, d) = (t + 2.0, d + 9.0);
            }
            strokes.push(Stroke::new(t, d, 111.1, 30.0, 250.0));
        }
        strokes
    }

    /// Checks the scene of `line` over its clock: the distance never goes
    /// back, the speed has no step (into and out of the rests too), the
    /// strokes never go back, and each part meets its logged samples after
    /// its standing start. Returns the largest change of speed in 1 ms.
    fn check(name: &str, line: &[Stroke], scene: &Scene, rests: &RestClock) -> f64 {
        let finish = rests.clock(line.last().expect("a row").t);
        let mut edges: Vec<f64> = scene.part_starts();
        edges.extend(scene.parts.iter().filter_map(|part| {
            part.timeline
                .entries
                .last()
                .map(|last| part.from + last.end_t)
        }));
        // Fine steps about the edges of the parts and the glides, and coarse
        // ones elsewhere.
        let mut times: Vec<f64> = (0..=((finish + 6.0) * 50.0) as usize)
            .map(|step| step as f64 / 50.0)
            .collect();
        for edge in &edges {
            times.extend((0..=2000).map(|step| edge - 1.0 + f64::from(step) * 1e-3));
        }
        times.retain(|t| *t >= 0.0);
        times.sort_by(f64::total_cmp);
        times.dedup_by(|b, a| *b - *a < 1e-6);
        let mut worst = 0.0_f64;
        for pair in times.windows(2) {
            let (a, b) = (scene.at(pair[0]), scene.at(pair[1]));
            let dt = pair[1] - pair[0];
            assert!(b.value >= a.value - 1e-9, "{name}: back at {}", pair[1]);
            assert!(a.slope >= -1e-9, "{name}: speed {} at {}", a.slope, pair[0]);
            if dt > 0.0 {
                let change = (b.slope - a.slope).abs() / dt;
                // A step of speed is a change without bound as dt goes to
                // 0. The largest change in 1 ms is 18.0 m/s², on the fixture
                // `rower-interval` (13.2 m/s² on a demo, the demo 1005).
                assert!(change < 80.0, "{name}: {change} m/s² at {}", pair[0]);
                if dt <= 1.1e-3 {
                    worst = worst.max(change);
                }
            }
            let (ca, cb) = (scene.cycle(pair[0]).value, scene.cycle(pair[1]).value);
            assert!(cb >= ca - 1e-9, "{name}: strokes back at {}", pair[1]);
            assert!(cb - ca < 0.5, "{name}: strokes jump at {}", pair[1]);
        }
        for part in &scene.parts {
            let drift = part.distance - part.logged;
            let start = part.travel.start_end().unwrap_or(0.0);
            let end = part.timeline.entries.last().map_or(0.0, |last| last.end_t);
            // Rows at one time are one, with the distance of the last.
            let rows = line
                .windows(2)
                .filter(|pair| pair[1].t > pair[0].t)
                .map(|pair| pair[0]);
            for sample in rows.chain(line.last().copied()).filter(|sample| {
                sample.t > part.work + start + 1e-6 && sample.t <= part.work + end + 1e-6
            }) {
                let at = part.from + sample.t - part.work;
                let off = scene.mean(at).value - drift - sample.d;
                assert!(off.abs() < 1e-6, "{name}: {off} at {}", sample.t);
            }
        }
        worst
    }

    /// The logs: the real logs, the fixtures and the demos, each with all of
    /// its rows. No guard acts on a real log or on a demo: the last row of a
    /// demo stops at the finish line, as the row to the logbook finish of a
    /// real log does. The start of the fixture
    /// `rower-interval`, written by hand, is marked as guarded
    /// (`travel::tests::the_guard_never_acts_on_a_log`).
    #[test]
    fn the_scene_of_each_log_is_continuous() {
        let logs = real_logs()
            .into_iter()
            .map(|log| (log.name.to_owned(), log.sport, true, log.strokes))
            .chain(fixture_rows());
        for (name, sport, real, strokes) in logs {
            let line = logged_line(&strokes);
            let rests = RestClock::default();
            let scene = Scene::new(&line, sport, real, &rests);
            let worst = check(&name, &line, &scene, &rests);
            println!(
                "{name}: {} parts, {} pauses, {worst:.1} m/s² at most",
                scene.parts.len(),
                scene.pauses()
            );
            assert_eq!(scene.guarded(), name == "rower-interval", "{name}");
            assert!(!scene.kept_forward(), "{name}");
        }
        for detail in demo_details().into_iter().filter(|d| !d.strokes.is_empty()) {
            let name = format!("demo {}", detail.id());
            let line = logged_line(&detail.strokes);
            let rests = RestClock::of(&detail, &detail.strokes);
            let sport = detail.workout.sport;
            let scene = Scene::new(&line, sport, detail.workout.has_stroke_data, &rests);
            let worst = check(&name, &line, &scene, &rests);
            println!(
                "{name}: {} parts, {} pauses, {worst:.1} m/s² at most",
                scene.parts.len(),
                scene.pauses()
            );
            assert!(!scene.guarded(), "{name}");
            assert!(!scene.kept_forward(), "{name}");
        }
    }

    /// Each rep starts from rest after its rest, on the clock of the rests.
    /// In the rest the athlete glides to a stop, no farther than the rest
    /// distance, and is at the catch at its end.
    #[test]
    fn each_rest_is_a_glide_to_a_stop() {
        let (interval, interval_rests) = interval_workout();
        let (detail, demo_rests) = demo_intervals();
        for (name, strokes, rests) in [
            ("interval log", interval, interval_rests),
            ("demo 1005", detail.strokes, demo_rests),
        ] {
            let line = logged_line(&strokes);
            let scene = Scene::new(&line, Sport::Rower, true, &rests);
            assert_eq!(scene.parts.len(), rests.rests().len() + 1, "{name}");
            assert_eq!(scene.pauses(), 0, "{name}");
            check(name, &line, &scene, &rests);
            for (rest, part) in rests.rests().iter().zip(&scene.parts[1..]) {
                let (start, end) = (rests.clock(rest.work), rests.clock_after(rest.work));
                assert!((part.from - end).abs() < 1e-9, "{name}");
                assert!((part.work - rest.work).abs() < 1e-9, "{name}");
                // From rest: no speed at the start of the rep.
                assert_eq!(scene.at(end).slope, 0.0, "{name}");
                assert!(scene.at(end - 1e-6).slope.abs() < 1e-9, "{name}");
                assert!(scene.at(start).slope > 3.0, "{name}: the rep ends at speed");
                let moved = scene.at(end).value - scene.at(start).value;
                if let Some(cap) = rest.distance {
                    assert!(moved <= cap + 1e-6, "{name}: {moved} in the rest");
                }
                // The glide slows all through the rest: the least hold that
                // stops it in the rest.
                let speeds: Vec<f64> = (0..=100)
                    .map(|step| {
                        scene
                            .at(start + (end - start) * f64::from(step) / 100.0)
                            .slope
                    })
                    .collect();
                assert!(
                    speeds.windows(2).all(|pair| pair[1] <= pair[0] + 1e-9),
                    "{name}"
                );
                let pose = scene.pose(end - 1e-6);
                assert!(
                    pose.cycle_frac < 1e-3 || pose.cycle_frac > 1.0 - 1e-3,
                    "{name}: the catch at the end of the rest, {}",
                    pose.cycle_frac
                );
                println!(
                    "{name}: rest at {:.1} s of work, {moved:.2} m of glide",
                    rest.work
                );
            }
        }
    }

    /// The rests of the work time are on the clock of the scene: the clock
    /// at the finish is the work time and the rests.
    #[test]
    fn the_clock_holds_the_rests() {
        let (strokes, rests) = interval_workout();
        let finish = strokes.last().expect("a row").t;
        assert!((rests.clock(finish) - finish - 120.0).abs() < 1e-9);
        let line = logged_line(&strokes);
        let scene = Scene::new(&line, Sport::Rower, true, &rests);
        let last = scene.parts.last().expect("a part");
        assert!((last.from + finish - last.work - rests.clock(finish)).abs() < 1e-9);
    }

    /// A pause is a glide and a standing start in the time and the distance
    /// of its row: the next rows are on the logged line.
    #[test]
    fn a_pause_is_in_its_row() {
        let strokes = paused(12.0, 20.0);
        let line = logged_line(&strokes);
        let scene = Scene::new(&line, Sport::Rower, true, &RestClock::default());
        assert_eq!(scene.pauses(), 1);
        assert_eq!(scene.parts.len(), 2);
        check("a pause", &line, &scene, &RestClock::default());
        let next = &scene.parts[1];
        assert!(next.from > 38.0 && next.from < 50.0, "{}", next.from);
        assert!((next.distance - next.logged).abs() < 1e-12, "no drift");
        // The glide ends before the row ends, at rest.
        assert_eq!(scene.at(next.from).slope, 0.0);
        assert!(scene.at(next.from).value <= 171.0 + 20.0 - 0.25 * 9.0 + 1e-9);
        // The athlete stops in the pause, then starts.
        assert!(scene.at(next.from - 1.0).slope.abs() < 1e-9);
    }

    /// A pause of a short distance: the glide of the speed of the rows would
    /// go past the row, thus the athlete holds water and stops in it.
    #[test]
    fn a_short_pause_holds_water() {
        let strokes = paused(8.0, 3.0);
        let line = logged_line(&strokes);
        let scene = Scene::new(&line, Sport::Rower, true, &RestClock::default());
        assert_eq!(scene.pauses(), 1);
        check("a short pause", &line, &scene, &RestClock::default());
        let next = &scene.parts[1];
        let before = scene.at(scene.parts[0].from + 38.0);
        let stop = scene.at(next.from);
        assert!(before.slope > 3.0);
        assert!(stop.value - before.value <= 3.0 - 0.25 * 9.0 * 30.0 / 30.0 + 1e-9);
    }

    /// A log of steady strokes for [`check`]: the speed of row `i` is
    /// `speeds[i]` times that of the sport, a rest is its place in the log
    /// as a share, its time (s) and its rest distance (m), and the pause is
    /// its place, its time (s) and its share of the distance of a row.
    fn steady_log(
        sport: Sport,
        speeds: &[f64],
        rests: &[(f64, f64, f64)],
        pause: Option<(f64, f64, f64)>,
    ) -> (Vec<Stroke>, RestClock) {
        let (base, rate) = match sport {
            Sport::Rower => (4.5, 30.0),
            Sport::Skierg => (4.0, 40.0),
            Sport::Bike => (8.0, 85.0),
        };
        let period: f64 = 60.0 / rate;
        let mut strokes = Vec::new();
        let (mut t, mut d) = (0.0, 0.0);
        let stop = pause.map(|(at, _, _)| (at * speeds.len() as f64) as usize);
        for (index, speed) in speeds.iter().enumerate() {
            let (seconds, metres) = match (stop, pause) {
                (Some(row), Some((_, seconds, share))) if row == index => {
                    (period + seconds, base * speed * period * (1.0 + share))
                }
                _ => (period, base * speed * period),
            };
            t += (seconds * 10.0).round() / 10.0;
            d += metres;
            strokes.push(Stroke::new(t, d, 500.0 / base, rate, 200.0));
        }
        let finish = t;
        let rests = RestClock::new(
            rests
                .iter()
                .map(|(at, seconds, distance)| Rest {
                    work: strokes[(at * strokes.len() as f64) as usize].t,
                    seconds: *seconds,
                    distance: Some(*distance).filter(|metres| *metres > 1.0),
                })
                .collect::<Vec<_>>()
                .into_iter()
                .sorted(),
            finish,
        );
        (strokes, rests)
    }

    proptest! {
        #![proptest_config(crate::replay::property::cases(24))]

        /// Logs of steady strokes with rests and a pause at random: the
        /// scene is continuous and meets its samples ([`check`]), and
        /// each pause of the rule ([`pauses`]) is a pause of the scene.
        #[test]
        fn a_log_with_rests_and_a_pause_is_continuous(
            sport in prop_oneof![Just(Sport::Rower), Just(Sport::Skierg), Just(Sport::Bike)],
            speeds in proptest::collection::vec(0.9..1.1_f64, 60..120),
            rests in proptest::collection::vec((0.1..0.9_f64, 10.0..120.0_f64, 0.0..30.0_f64), 0..3),
            pause in proptest::option::of((0.2..0.8_f64, 5.0..15.0_f64, 0.1..0.9_f64)),
        ) {
            let (strokes, rests) = steady_log(sport, &speeds, &rests, pause);
            let line = logged_line(&strokes);
            let scene = Scene::new(&line, sport, true, &rests);
            check("random", &line, &scene, &rests);
            prop_assert!(!scene.kept_forward());
            // The rule finds the pause, or finds that the row is none
            // (`a_pause_needs_a_stroke_and_a_step_of_the_log`). The scene
            // keeps each pause that the rule finds.
            let full = build_stroke_timeline(&line, sport, true);
            let found = pauses(&full, &rests, time_step(&line)).len();
            prop_assert!(found <= usize::from(pause.is_some()));
            prop_assert_eq!(scene.pauses(), found);
        }
    }

    /// SkiErg rows of 1.5 s, a rest of 10 s with a rest distance of 2.75 m,
    /// one row, and a pause of 5 s in the next row (the CI run of 1,000
    /// cases found it; its seed is in the file). As one glide with the rest
    /// distance kept, the athlete stopped in the rest, and the start in the
    /// row of the pause had 14 m to make up in 0.4 s (141 m/s² in the step
    /// check). The row is a part of its own: the athlete keeps the rest
    /// distance, starts from rest for the row, and glides in the pause.
    #[test]
    fn a_row_between_a_rest_and_a_pause_is_a_part() {
        let mut speeds = vec![0.9; 61];
        speeds[38] = 1.052_865_332_828_089_5;
        speeds[39] = 1.071_433_087_015_957_9;
        let pause = Some((0.632_980_611_352_699_7, 5.0, 0.828_214_257_033_145_1));
        let distance = 2.750_371_394_084_732;
        let (strokes, rests) = steady_log(
            Sport::Skierg,
            &speeds,
            &[(0.604_613_455_407_047_3, 10.0, distance)],
            pause,
        );
        let line = logged_line(&strokes);
        let scene = Scene::new(&line, Sport::Skierg, true, &rests);
        assert_eq!(scene.pauses(), 1);
        assert_eq!(scene.parts.len(), 3);
        assert_eq!(scene.parts[1].timeline.entries.len(), 1);
        check("a rest, a row and a pause", &line, &scene, &rests);
        // The rest is at 55.5 s of work, and the clock holds it for 10 s.
        let moved = scene.at(65.5).value - scene.at(55.5).value;
        assert!(moved <= distance + 1e-9, "{moved} m in the rest");
        assert_eq!(scene.at(65.5).slope, 0.0);
        assert!(!scene.kept_forward());

        // A rest at the start of the row of the pause is one glide with the
        // pause: the start in the row needs the glide of the pause.
        let (at_pause, rest_at_pause) = steady_log(
            Sport::Skierg,
            &speeds,
            &[(37.5 / 61.0, 10.0, distance)],
            pause,
        );
        let pause_line = logged_line(&at_pause);
        let joined = Scene::new(&pause_line, Sport::Skierg, true, &rest_at_pause);
        assert_eq!(joined.parts.len(), 2);
        check("a rest at a pause", &pause_line, &joined, &rest_at_pause);
    }

    /// Two rests with one row between them, and a pause in the row after the
    /// second rest. CI found the first two cases (their seeds are in the
    /// file). The two rests joined first, and the pause at the second rest
    /// was then in no cut: the athlete rowed the slow row of the pause as a
    /// stroke, and `Surge::keep_forward` had to make its surge smaller. A
    /// first rest with no rest distance is one glide with the row, the
    /// second rest and the pause. A first rest with one keeps it, and the
    /// row is a part of its own.
    #[test]
    fn a_pause_at_the_second_of_two_rests_is_a_pause() {
        let first_seed = (
            82,
            [
                (0.590_679_167_072_219_8, 10.0, 0.0),
                (0.605_315_641_575_321_9, 10.0, 28.421_273_597_017_375),
            ],
            (0.614_264_432_919_865_1, 11.916_407_526_506_436, 0.1),
        );
        let second_seed = (
            98,
            [
                (0.595_976_371_192_243_1, 10.0, 0.0),
                (0.611_427_802_196_025_4, 10.0, 4.240_065_045_531_915),
            ],
            (0.622_428_445_342_738_3, 14.536_873_046_085_6, 0.1),
        );
        // The two seeds before proptest made them smaller: the first rest
        // has a rest distance.
        let mut first_limited = first_seed;
        first_limited.1[0] = (
            first_seed.1[0].0,
            13.069_794_971_391_518,
            27.351_887_920_463_888,
        );
        first_limited.1[1].1 = 46.665_245_851_547_915;
        first_limited.2.2 = 0.428_633_616_406_554_73;
        let mut second_limited = second_seed;
        second_limited.1[0] = (
            second_seed.1[0].0,
            42.736_830_579_269_78,
            4.652_038_084_148_389,
        );
        second_limited.1[1].1 = 110.694_126_726_835_53;
        second_limited.2.2 = 0.187_004_209_727_582_42;
        for (name, (rows, rests, pause), parts) in [
            ("the seed of #393", first_seed, 2),
            ("the seed of #383", second_seed, 2),
            ("the seed of #393, a first rest of 27.4 m", first_limited, 3),
            ("the seed of #383, a first rest of 4.7 m", second_limited, 3),
        ] {
            let (strokes, clock) = steady_log(Sport::Rower, &vec![0.9; rows], &rests, Some(pause));
            let line = logged_line(&strokes);
            let scene = Scene::new(&line, Sport::Rower, true, &clock);
            assert_eq!(clock.rests().len(), 2, "{name}");
            assert_eq!(scene.pauses(), 1, "{name}");
            assert_eq!(scene.parts.len(), parts, "{name}");
            assert!(!scene.kept_forward(), "{name}");
            check(name, &line, &scene, &clock);
            // The last part starts in the row of the pause, after its glide.
            let row = strokes[(pause.0 * rows as f64) as usize].t;
            let last = scene.parts.last().expect("a part");
            assert!(last.work < row && last.work > row - 2.0, "{name}");
            assert_eq!(scene.at(last.from).slope, 0.0, "{name}");
            let rest = clock.rests()[0];
            if let Some(distance) = rest.distance {
                let from = clock.clock(rest.work);
                let moved = scene.at(from + rest.seconds).value - scene.at(from).value;
                assert!(moved <= distance + 1e-9, "{name}: {moved} m in the rest");
            }
        }
    }

    /// A row of 7.0 s and 17.8 m between rows of 4.05 m/s is 2.6 s longer
    /// than its distance needs: a stroke of 2 s and 0.6 s. In a log at whole
    /// seconds the time of the row can be 1 s less, thus the row is no
    /// pause. In a log at tenths a row of 7.1 s is one. A run of 60,000 cases
    /// found the first log (its seed is in the file).
    #[test]
    fn a_pause_needs_a_stroke_and_a_step_of_the_log() {
        let mut speeds = vec![0.9; 62];
        speeds[23] = 1.082_171_683_818_614_6;
        for (seconds, step, found) in [(5.0, 1.0, 0), (5.1, 0.1, 1)] {
            let pause = Some((0.372_224_659_930_621_4, seconds, 0.830_920_273_377_160_2));
            let (strokes, rests) = steady_log(Sport::Rower, &speeds, &[], pause);
            let line = logged_line(&strokes);
            assert_eq!(time_step(&line), step);
            let scene = Scene::new(&line, Sport::Rower, true, &rests);
            assert_eq!(scene.pauses(), found, "a step of {step} s");
            assert!(!scene.kept_forward());
            check("a pause and the step", &line, &scene, &rests);
        }
    }

    /// Three pause rows one after the other, with a rest at the start of the
    /// second one, are one glide. The scene counts each of the three.
    #[test]
    fn the_scene_counts_each_pause_of_one_glide() {
        let strokes: Vec<Stroke> = [
            (2.0, 9.0),
            (10.0, 17.0),
            (18.0, 17.8),
            (26.0, 25.8),
            (28.0, 34.8),
        ]
        .map(|(t, d)| Stroke::new(t, d, 111.1, 30.0, 200.0))
        .to_vec();
        let line = logged_line(&strokes);
        let rest = Rest {
            work: 10.0,
            seconds: 10.0,
            distance: Some(3.0),
        };
        for rests in [RestClock::default(), RestClock::new([rest], 28.0)] {
            let full = build_stroke_timeline(&line, Sport::Rower, true);
            assert_eq!(pauses(&full, &rests, time_step(&line)).len(), 3);
            let scene = Scene::new(&line, Sport::Rower, true, &rests);
            assert_eq!(scene.pauses(), 3);
            assert_eq!(scene.parts.len(), 2, "one glide");
        }
    }

    /// Two rests with one row between them are one glide. The first rest
    /// has a rest distance of 3 m: the athlete moves no more than that in
    /// it, and not the 3 m and the row of 9 m of the two rests in one.
    #[test]
    fn a_rest_keeps_its_rest_distance_in_a_glide_of_two_rests() {
        let strokes: Vec<Stroke> = (1..=40)
            .map(|i| Stroke::new(2.0 * f64::from(i), 9.0 * f64::from(i), 111.1, 30.0, 250.0))
            .collect();
        let line = logged_line(&strokes);
        let rest = |work: f64, distance: Option<f64>| Rest {
            work,
            seconds: 30.0,
            distance,
        };
        for second in [None, Some(40.0)] {
            let rests = RestClock::new([rest(40.0, Some(3.0)), rest(42.0, second)], 80.0);
            let scene = Scene::new(&line, Sport::Rower, true, &rests);
            assert_eq!(scene.parts.len(), 2, "one glide for the two rests");
            let moved = scene.at(70.0).value - scene.at(40.0).value;
            assert!((0.0..=3.0 + 1e-9).contains(&moved), "{second:?}: {moved} m");
            check("two rests", &line, &scene, &rests);
        }
    }

    /// The second rest of one glide keeps its rest distance also where the
    /// first rest has none. The first rest is 4 s, thus the athlete moves
    /// through it and the row: with no limit for the second rest the
    /// athlete moves 25.7 m in it, against a rest distance of 3 m. The glide
    /// of the first rest is free, and that of the second rest is within
    /// its rest distance.
    #[test]
    fn the_second_rest_of_a_glide_keeps_its_rest_distance() {
        let strokes: Vec<Stroke> = (1..=40)
            .map(|i| Stroke::new(2.0 * f64::from(i), 9.0 * f64::from(i), 111.1, 30.0, 250.0))
            .collect();
        let line = logged_line(&strokes);
        let rests = RestClock::new(
            [
                Rest {
                    work: 40.0,
                    seconds: 4.0,
                    distance: None,
                },
                Rest {
                    work: 42.0,
                    seconds: 30.0,
                    distance: Some(3.0),
                },
            ],
            80.0,
        );
        let scene = Scene::new(&line, Sport::Rower, true, &rests);
        assert_eq!(scene.parts.len(), 2, "one glide for the two rests");
        // The second rest is from 46 s to 76 s on the clock.
        let first = scene.at(44.0).value - scene.at(40.0).value;
        let moved = scene.at(76.0).value - scene.at(46.0).value;
        println!("{first} m in the first rest, {moved} m in the second rest");
        assert!(first > 3.0, "{first} m in the first rest");
        assert!((0.0..=3.0 + 1e-9).contains(&moved), "{moved} m");
        check("a second rest", &line, &scene, &rests);
    }

    /// A rest after the first row, or before the last one, leaves a part of
    /// one row. It has a standing start: the speed has no step at its start.
    #[test]
    fn a_part_of_one_row_starts_from_rest() {
        for (sport, seconds, metres, rate) in [
            (Sport::Bike, 1.0, 9.0, 60.0),
            (Sport::Rower, 2.0, 9.0, 30.0),
            (Sport::Skierg, 1.5, 6.0, 40.0),
        ] {
            let strokes: Vec<Stroke> = (1..=40)
                .map(|i| {
                    let i = f64::from(i);
                    Stroke::new(seconds * i, metres * i, 111.1, rate, 250.0)
                })
                .collect();
            let line = logged_line(&strokes);
            for work in [seconds, 39.0 * seconds] {
                let rests = RestClock::new(
                    [Rest {
                        work,
                        seconds: 60.0,
                        distance: None,
                    }],
                    40.0 * seconds,
                );
                let scene = Scene::new(&line, sport, true, &rests);
                assert_eq!(scene.parts.len(), 2, "{sport:?} {work}");
                assert_eq!(
                    scene.start_ends().len(),
                    2,
                    "{sport:?} {work}: a start each"
                );
                let start = scene.part_starts()[1];
                assert!(scene.at(start).slope.abs() < 1e-9, "{sport:?} {work}");
                let after = scene.at(start + 1e-6).slope;
                assert!(
                    (0.0..1e-3).contains(&after),
                    "{sport:?} {work}: {after} m/s"
                );
                check("a part of one row", &line, &scene, &rests);
            }
        }
    }

    /// A BikeErg rest with a rest distance of 1 m stops the cranks in a
    /// turn of 9 m. The next part starts with the cranks there: the pose
    /// has the cycle of the scene, with no step at the end of the rest.
    #[test]
    fn the_cranks_go_on_from_where_a_rest_stops_them() {
        let strokes: Vec<Stroke> = (1..=40)
            .map(|i| Stroke::new(f64::from(i), 9.0 * f64::from(i), 111.1, 60.0, 250.0))
            .collect();
        let line = logged_line(&strokes);
        let rests = RestClock::new(
            [Rest {
                work: 20.0,
                seconds: 60.0,
                distance: Some(1.0),
            }],
            40.0,
        );
        let scene = Scene::new(&line, Sport::Bike, true, &rests);
        let start = scene.part_starts()[1];
        let turn = scene.cycle(start).value;
        assert!((turn - turn.floor() - 1.0 / 9.0).abs() < 0.02, "{turn}");
        let crank = |t: f64| scene.pose(t).phase / std::f64::consts::TAU;
        let frac = |x: f64| x - x.floor();
        for t in [
            start - 1e-6,
            start,
            start + 1e-6,
            start + 0.3,
            start + 5.0,
            75.0,
        ] {
            let (pose, cycle) = (crank(t), scene.cycle(t).value);
            let off = frac(pose - cycle + 0.5) - 0.5;
            assert!(off.abs() < 1e-6, "{t}: the pose {pose}, the cycle {cycle}");
            assert!((scene.pose(t).cycle_frac - frac(cycle)).abs() < 1e-5, "{t}");
        }
    }

    /// The guard of the clock: rests at the same time are one, and a rest
    /// at the finish is none.
    #[test]
    fn a_rest_at_the_finish_is_no_part() {
        let strokes = paused(2.0, 9.0);
        let line = logged_line(&strokes);
        let finish = line.last().expect("a row").t;
        let rests = RestClock::new(
            [Rest {
                work: finish,
                seconds: 60.0,
                distance: None,
            }],
            finish,
        );
        let scene = Scene::new(&line, Sport::Rower, true, &rests);
        assert_eq!(scene.parts.len(), 1);
    }
}
