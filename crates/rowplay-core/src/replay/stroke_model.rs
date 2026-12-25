// SPDX-License-Identifier: GPL-3.0-or-later
//! Stroke pose model, independent of the renderer.
//!
//! The renderers use `build_stroke_timeline` and `stroke_pose_at`.

use crate::models::{Sport, Stroke};
use crate::replay::monotone_curve::MonotoneCurve;
use crate::replay::motion::warp_stroke_phase;
use crate::replay::motion_graph::blade_release;

const TAU: f64 = std::f64::consts::TAU;

/// One normalised stroke row of the timeline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokeTimelineEntry {
    /// Row index from 0, without anchor rows.
    pub index: usize,
    /// Cycle position at the row start.
    pub start_cycle: f64,
    /// Cycle position at the row end: the moment of the stroke at which the
    /// row ends ([`row_moment`]), not a catch.
    pub end_cycle: f64,
    /// The strokes of the row ([`strokes_in_row`]), at least the logged
    /// rows at its time.
    pub strokes: f64,
    /// True for the last row of a log of strokes where it ends at the
    /// finish in a stroke, not at the end of a drive.
    pub to_finish: bool,
    /// The time at the end of the row before (s).
    pub start_t: f64,
    /// The time at the end of the row (s).
    pub end_t: f64,
    /// The cumulative distance at the end of the row before (m).
    pub start_d: f64,
    /// The cumulative distance at the end of the row (m).
    pub end_d: f64,
    /// Pace (s/500 m).
    pub pace: f64,
    /// Stroke rate (spm, rpm on the BikeErg).
    pub spm: f64,
    /// Heart rate (bpm).
    pub hr: Option<f64>,
    /// Watts, from the pace if not recorded.
    pub watts: f64,
}

/// Timeline with the aggregates that normalise the pose.
#[derive(Debug, Clone, PartialEq)]
pub struct StrokeTimeline {
    /// Sport.
    pub sport: Sport,
    /// True if each row is a real stroke.
    pub real: bool,
    /// Stroke rows, without anchor rows.
    pub entries: Vec<StrokeTimelineEntry>,
    /// Smooth cycle position over time: a monotone curve through the end of
    /// each row. The cadence has no jump where the stroke time changes.
    pub phase: MonotoneCurve,
    /// Duration (s).
    pub duration: f64,
    /// Distance (m).
    pub distance: f64,
    /// Median positive watts (0 if none).
    pub median_watts: f64,
    /// Peak watts.
    pub peak_watts: f64,
    /// Median stroke distance (m).
    pub median_dps: f64,
    /// Median positive heart rate (0 if none).
    pub median_hr: f64,
    /// Maximum heart rate.
    pub max_hr: f64,
}

/// The stroke on the replay clock. The phase of a logged workout does not
/// run at one speed through a stroke, thus a time in seconds is not a fixed
/// part of the cycle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokeClock {
    /// The time since the centre of the blade left the water (s). It is
    /// negative before that.
    pub since_release: f64,
    /// The time to the next catch (s).
    pub to_catch: f64,
    /// The speed of the phase (cycles/s).
    pub cycles_per_second: f64,
    /// The rate at which that speed changes (cycles/s²).
    pub cycles_per_second_rate: f64,
}

/// The speed of the cycle after the last row, where the athlete goes to
/// the rest pose and the cycle slows down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CycleSpeed {
    /// The speed of the cycle (cycles/s).
    pub cycles_per_second: f64,
    /// The rate at which that speed changes (cycles/s²).
    pub cycles_per_second_rate: f64,
}

/// Pose state for one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokePose {
    /// The replay clock of a logged stroke. `None` for a pose with a phase
    /// of one speed: the stroke duration then gives each time.
    pub clock: Option<StrokeClock>,
    /// The speed of the cycle after the last row
    /// ([`super::travel::Travel::pose`]). `None` in the rows.
    pub glide: Option<CycleSpeed>,
    /// Row index: the key for a catch transition.
    pub index: usize,
    /// Phase (rad). One stroke is one cycle.
    pub phase: f64,
    /// Phase, warped by the drive fraction.
    pub warped_phase: f64,
    /// Cycle position, 0..1.
    pub cycle_frac: f64,
    /// Drive fraction from published data. Not a measured value.
    pub drive_frac: f64,
    /// True in the drive.
    pub drive: bool,
    /// Drive progress, 0..1.
    pub drive_progress: f64,
    /// Recovery progress, 0..1.
    pub recovery_progress: f64,
    /// Stroke duration (s).
    pub stroke_seconds: f64,
    /// Distance of one cycle (m). On a timeline of splits: the split distance
    /// divided by its cycles.
    pub stroke_meters: f64,
    /// Blend key of the SkiErg reference strokes
    /// (`rowplay_viewmodel::replay::stroke_clip`), m. In the drive it is
    /// [`Self::stroke_meters`]. In the recovery it eases to the next stroke
    /// distance, thus the next plant has no step.
    pub blend_meters: f64,
    /// Stroke rate (spm, rpm on the BikeErg).
    pub rate: f64,
    /// Watts, from the pace if not recorded.
    pub watts: f64,
    /// Intensity, 0..1.
    pub intensity: f64,
    /// Amplitude multiplier, 0.94..1.06.
    pub amplitude: f64,
    /// Fatigue, 0..1.
    pub fatigue: f64,
    /// True if the pose comes from real strokes.
    pub real: bool,
    /// The weight of the rest pose, 0..1: 0 in a stroke, 1 at rest. The
    /// motion graph blends the RowErg blades to the rest pose with it
    /// (`motion_graph::sample_motion_graph`).
    pub rest: f64,
    /// The rate of [`Self::rest`] (1/s).
    pub rest_rate: f64,
    /// The rate of [`Self::rest_rate`] (1/s²).
    pub rest_rate_change: f64,
    /// True in the first stroke after a standing start. The RowErg blades
    /// are buried from the start line: that stroke has no blade entry
    /// (`motion_graph::sample_motion_graph`).
    pub from_rest: bool,
}

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}

fn finite(v: f64, fallback: f64) -> f64 {
    if v.is_finite() { v } else { fallback }
}

fn default_rate(sport: Sport) -> f64 {
    match sport {
        Sport::Bike => 80.0,
        Sport::Skierg => 32.0,
        Sport::Rower => 28.0,
    }
}

/// Median of the finite values.
fn median(values: &mut Vec<f64>, fallback: f64) -> f64 {
    values.retain(|v| v.is_finite());
    if values.is_empty() {
        return fallback;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = values.len() / 2;
    if values.len().is_multiple_of(2) {
        (values[mid - 1] + values[mid]) / 2.0
    } else {
        values[mid]
    }
}

/// The rates of a sport (spm, rpm on the BikeErg): a stroke or a crank turn
/// of a log is in this range.
///
/// No source gives the limits of the range: they are the limits of the
/// rates of rowplay-studio. A single scull races at 30 to 40 spm (Kleshnev,
/// RBN 2012/05, Figure 1, has samples from 16 to 46 spm), thus a logged
/// rate above 60 spm is not the rate of a rower.
pub(crate) fn rate_range(sport: Sport) -> (f64, f64) {
    if sport == Sport::Bike {
        (25.0, 130.0)
    } else {
        (10.0, 60.0)
    }
}

/// A logged rate that is not the rate of its row: the rate is unknown.
///
/// A monitor can log a rate that no athlete has: a public RowErg log has a
/// row of 8 s at 76 spm between rows at 20 to 23 spm, which is 10 strokes in
/// 8 s at 2.8 m/s. A rate is unknown if it is above [`rate_range`], or if
/// it is more than twice or less than half of the rates of the rows before
/// and after it, where those two agree within 25 %. The two factors have no
/// source: the rates of a real log change by a few spm from a row to the
/// next one. A rate below the range is known: an athlete can go that slowly.
fn rate_is_unknown(sport: Sport, before: Option<f64>, rate: f64, after: Option<f64>) -> bool {
    if rate > rate_range(sport).1 {
        return true;
    }
    let (Some(before), Some(after)) = (before, after) else {
        return false;
    };
    let near = f64::midpoint(before, after);
    (before - after).abs() <= 0.25 * near && !(0.5 * near..=2.0 * near).contains(&rate)
}

/// Seconds for each stroke, clamped for the sport. A rate of 0 or NaN is not
/// set.
fn seconds_from_rate(spm: f64, sport: Sport) -> f64 {
    let base = default_rate(sport);
    let (lo, hi) = rate_range(sport);
    let raw = if spm.is_nan() || spm == 0.0 {
        base
    } else {
        spm
    };
    60.0 / clamp(raw, lo, hi)
}

/// Metres in `seconds` at `pace` (s/500 m).
fn meters_from_pace(seconds: f64, pace: f64) -> f64 {
    if !seconds.is_finite() || seconds <= 0.0 || !pace.is_finite() || pace <= 0.0 {
        return 0.0;
    }
    (seconds / pace) * 500.0
}

/// SkiErg drive fraction: the measured poling part of the double-poling
/// cycle.
///
/// - Holmberg et al. 2005 (*Med Sci Sports Exerc* 37(5):807–818, Table 2):
///   26.9 ± 2.9 %, 11 elite men, roller skis, 85 % of maximum speed.
/// - Zhu et al. 2024 (*Sci Rep* 14:7073): 26 ± 1 %, 5 experienced men,
///   roller skis, 16 km/h.
///
/// The value is the mean, weighted by participants:
/// (11 × 26.9 + 5 × 26) / 16 = 26.61875 %. It does not follow the rate:
/// Stöggl and Holmberg 2016 (*Med Sci Sports Exerc* 48(8):1580–1589)
/// measure 24 ± 3 % at 24 and at 28.5 km/h.
pub const SKIERG_POLING_SHARE: f64 = (11.0 * 0.269 + 5.0 * 0.26) / 16.0;

/// The stroke rates (spm) of the published single-scull data. The share holds
/// its end value outside them.
const ROWER_RATES: (f64, f64) = (20.0, 40.0);

/// RowErg drive fraction for a stroke rate: the drive time as a part of the
/// stroke time ("rhythm").
///
/// Kleshnev, *Rowing Biomechanics Newsletter* 2012/05 (No 134), p. 5,
/// Figure 1: `−0.00020·R² + 0.01952·R + 0.07932`, with R² = 0.79 and a
/// residual of 2.5 points, from 2,881 samples of all boat classes. The drive
/// is the time between the two reversals of the oar. It is 39 % at 20 spm,
/// 47 % at 28 spm and 54 % at 40 spm. Single sculls are 2 to 3 points higher
/// (the same author, 2003/03, p. 6, a graph with no equation).
#[must_use]
pub fn rower_drive_share(rate: f64) -> f64 {
    let rate = if rate.is_finite() && rate > 0.0 {
        clamp(rate, ROWER_RATES.0, ROWER_RATES.1)
    } else {
        default_rate(Sport::Rower)
    };
    (-0.000_20 * rate + 0.019_52) * rate + 0.079_32
}

/// Drive fraction of a stroke. The logbook has no drive time.
///
/// This is the one place that decides it. A measured drive and recovery time
/// (the PM5 stroke data) goes here, before the published share.
pub(crate) fn drive_fraction(sport: Sport, rate: f64) -> f64 {
    match sport {
        Sport::Bike => 0.5,
        Sport::Skierg => SKIERG_POLING_SHARE,
        Sport::Rower => rower_drive_share(rate),
    }
}

/// The part of a stroke at which a logbook row ends: the end of the drive on
/// the RowErg and the SkiErg, the end of a crank turn on the BikeErg.
///
/// The PM counts drives ("Drive Counter", CSAFE rev 0.27), and its stroke
/// state goes from the drive to the dwelling after the drive at the end of a
/// stroke (Concept2 PM Bluetooth Smart interface definition rev 0.19). The
/// first row of a log from rest ends 0.4 to 0.8 s after the start, the time
/// of one drive (`docs/rows-and-strokes.md`). A row is not a catch.
///
/// The PM does not say at which crank angle a BikeErg row ends: one row is
/// one crank turn in the logs, and the crank is at its start position there.
#[must_use]
pub(crate) fn row_moment(sport: Sport, rate: f64) -> f64 {
    match sport {
        Sport::Bike => 1.0,
        _ => drive_fraction(sport, rate),
    }
}

/// The strokes of a row: `round(Δt · rate / 60)`, at least 1. A log of
/// strokes has one stroke for each row; a split has the strokes of its time.
///
/// `step` is the time resolution of the log (s): its times are cut to it,
/// thus a row can be up to one step shorter than its logged time. The count
/// takes that shortest time. A log at whole seconds has rows of 2 s at 85
/// rpm that are one crank turn each.
#[must_use]
pub(crate) fn strokes_in_row(seconds: f64, rate: f64, step: f64) -> f64 {
    ((seconds - step).max(0.0) * rate / 60.0).round().max(1.0)
}

/// The time resolution of a log (s): 1 if each time is whole seconds, 0.1 if
/// each is tenths, else 0. The last row is left out: a line can end at the
/// logbook time ([`super::engine::workout_line`]).
pub(crate) fn time_step(strokes: &[Stroke]) -> f64 {
    let times = || {
        strokes[..strokes.len().saturating_sub(1)]
            .iter()
            .map(|stroke| stroke.t)
            .filter(|t| t.is_finite() && *t > 0.0)
    };
    let on = |step: f64| times().all(|t| ((t / step) - (t / step).round()).abs() < 1e-6);
    if times().next().is_none() {
        0.0
    } else if on(1.0) {
        1.0
    } else if on(0.1) {
        0.1
    } else {
        0.0
    }
}

/// The row of the stroke `index` (from 0): the row that ends its drive on the
/// RowErg and the SkiErg, the row of its crank turn on the BikeErg, the split
/// that holds it in a log of splits. The
/// figures of a stroke are those of its row.
fn stroke_row(timeline: &StrokeTimeline, index: f64) -> Option<usize> {
    let entries = &timeline.entries;
    if entries.is_empty() {
        return None;
    }
    // A crank turn and the strokes of a split end at the end of their row.
    let row = if timeline.sport == Sport::Bike || !timeline.real {
        entries.partition_point(|entry| entry.end_cycle <= index)
    } else {
        entries.partition_point(|entry| entry.end_cycle < index)
    };
    Some(row.min(entries.len() - 1))
}

/// The part of the stroke `index` (from 0) at which its drive ends: the
/// moment of its row ([`row_moment`]). The BikeErg and a split have the
/// drive share of [`drive_fraction`]. So has the stroke in which the row to
/// the finish ends ([`StrokeTimelineEntry::to_finish`]): that row ends at
/// the finish, not at the end of a drive.
#[must_use]
pub(crate) fn stroke_drive(timeline: &StrokeTimeline, index: f64) -> f64 {
    let Some(entry) = stroke_row(timeline, index).map(|row| &timeline.entries[row]) else {
        return drive_fraction(timeline.sport, 0.0);
    };
    if timeline.sport == Sport::Bike || !timeline.real || entry.to_finish {
        drive_fraction(timeline.sport, entry.spm)
    } else {
        entry.end_cycle - entry.end_cycle.floor()
    }
}

/// The cycle at which the row of the stroke `index` is at its moment
/// ([`row_moment`]): the end of the drive of the stroke on the RowErg and the
/// SkiErg, the end of its crank turn on the BikeErg.
#[must_use]
pub(crate) fn stroke_moment(timeline: &StrokeTimeline, index: f64) -> f64 {
    match stroke_row(timeline, index).map(|row| &timeline.entries[row]) {
        _ if timeline.sport == Sport::Bike => index + 1.0,
        Some(entry) if !timeline.real => index + drive_fraction(timeline.sport, entry.spm),
        Some(entry) => index + entry.end_cycle - entry.end_cycle.floor(),
        None => index + row_moment(timeline.sport, 0.0),
    }
}

/// The time (s) and the distance (m) of one stroke of a row.
fn per_stroke(entry: &StrokeTimelineEntry) -> (f64, f64) {
    (
        (entry.end_t - entry.start_t) / entry.strokes,
        ((entry.end_d - entry.start_d) / entry.strokes).max(0.0),
    )
}

fn normalize_entry(
    stroke: &Stroke,
    index: usize,
    start_t: f64,
    start_d: f64,
    sport: Sport,
) -> StrokeTimelineEntry {
    let mut end_t = finite(stroke.t, start_t);
    if end_t <= start_t {
        end_t = start_t + seconds_from_rate(stroke.spm, sport);
    }
    let mut end_d = finite(stroke.d, start_d);
    if end_d < start_d {
        end_d = start_d + meters_from_pace(end_t - start_t, stroke.pace);
    }
    // A real row can have no distance increase (a rest stroke) and a valid
    // pace.
    if end_d == start_d {
        end_d += meters_from_pace(end_t - start_t, stroke.pace);
    }
    StrokeTimelineEntry {
        index,
        start_cycle: 0.0,
        end_cycle: 0.0,
        strokes: 1.0,
        start_t,
        end_t,
        start_d,
        end_d,
        pace: finite(stroke.pace, 0.0),
        spm: finite(stroke.spm, 0.0),
        hr: stroke.hr,
        watts: finite(stroke.watts, 0.0),
        to_finish: false,
    }
}

/// True for a Concept2 interval boundary that repeats the cumulative time
/// and distance.
fn is_non_advancing_anchor(stroke: &Stroke, start_t: f64, start_d: f64) -> bool {
    if !stroke.t.is_finite() || !stroke.d.is_finite() {
        return false;
    }
    (stroke.t - start_t).abs() < 1e-6 && (stroke.d - start_d).abs() < 1e-6
}

/// Builds the normalised replay timeline.
#[must_use]
pub fn build_stroke_timeline(strokes: &[Stroke], sport: Sport, real: bool) -> StrokeTimeline {
    let grid = Grid {
        step: time_step(strokes),
        offset: 0.0,
    };
    build_stroke_timeline_on(strokes, sport, real, grid)
}

/// The times of a log: its time step ([`time_step`]) and the time of the log
/// at 0 s of the line (s). A part of a log in the scene (`scene::part_line`)
/// starts at a cut, off the step: its times are on the step of the whole
/// log after the offset.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Grid {
    pub(crate) step: f64,
    pub(crate) offset: f64,
}

/// [`build_stroke_timeline`] of a line whose times are on `grid`.
pub(crate) fn build_stroke_timeline_on(
    strokes: &[Stroke],
    sport: Sport,
    real: bool,
    grid: Grid,
) -> StrokeTimeline {
    if strokes.is_empty() {
        return StrokeTimeline {
            sport,
            entries: Vec::new(),
            phase: MonotoneCurve::default(),
            real,
            duration: 0.0,
            distance: 0.0,
            median_watts: 0.0,
            peak_watts: 0.0,
            median_dps: 0.0,
            median_hr: 0.0,
            max_hr: 0.0,
        };
    }
    let mut start_t = 0.0;
    let mut start_d = 0.0;
    let mut entries: Vec<StrokeTimelineEntry> = Vec::new();
    for stroke in strokes {
        if is_non_advancing_anchor(stroke, start_t, start_d) {
            continue;
        }
        // Of the rows at one time, from a log at whole seconds, the last
        // one stays, as in the distance curve (`MonotoneCurve::new`): the
        // two are one row with the distance and the figures of the later
        // one, and the rows after keep their times. A row at that time with
        // less distance is not a row there.
        if let Some(last) = entries.last_mut()
            && stroke.t == last.end_t
            && stroke.d.is_finite()
        {
            if stroke.d > last.end_d {
                *last = StrokeTimelineEntry {
                    end_d: stroke.d,
                    strokes: last.strokes + 1.0,
                    pace: finite(stroke.pace, 0.0),
                    spm: finite(stroke.spm, 0.0),
                    hr: stroke.hr,
                    watts: finite(stroke.watts, 0.0),
                    ..*last
                };
                start_d = last.end_d;
            }
            continue;
        }
        let normalized = normalize_entry(stroke, entries.len(), start_t, start_d, sport);
        start_t = normalized.end_t;
        start_d = normalized.end_d;
        entries.push(normalized);
    }
    // A rate that is not the rate of its row is unknown
    // (`rate_is_unknown`): the row has the mean of the rates of the rows
    // before and after it.
    if real {
        let logged: Vec<f64> = entries.iter().map(|entry| entry.spm).collect();
        let known = |row: usize| Some(logged[row]).filter(|rate| rate.is_finite() && *rate > 0.0);
        let in_range = |row: usize| known(row).filter(|rate| *rate <= rate_range(sport).1);
        // The nearest rate in the range of the sport before each row and
        // after it, in one pass each: a search from each row takes the
        // square of the rows where a long part of a log has no such rate.
        let rows = logged.len();
        let (mut before, mut after) = (vec![None; rows], vec![None; rows]);
        let mut last = None;
        for (row, slot) in before.iter_mut().enumerate() {
            *slot = last;
            last = in_range(row).or(last);
        }
        last = None;
        for (row, slot) in after.iter_mut().enumerate().rev() {
            *slot = last;
            last = in_range(row).or(last);
        }
        for (row, entry) in entries.iter_mut().enumerate() {
            let Some(rate) = known(row) else { continue };
            let (before, after) = (before[row], after[row]);
            if rate_is_unknown(sport, before, rate, after) {
                entry.spm = match (before, after) {
                    (Some(before), Some(after)) => f64::midpoint(before, after),
                    (Some(near), None) | (None, Some(near)) => near,
                    (None, None) => 0.0,
                };
            }
        }
    }
    // The rate of a row with none is that of the next row with one (the
    // first row of a log has none).
    let mut next_rate = default_rate(sport);
    for entry in entries.iter_mut().rev() {
        if entry.spm.is_finite() && entry.spm > 0.0 {
            next_rate = entry.spm;
        } else {
            entry.spm = next_rate;
        }
    }
    // Each row of a log of strokes ends at its moment of the stroke
    // (`row_moment`): the strokes to its end, less 1, and the moment. Rows
    // that join are a stroke each. A split ends at a time or a distance of
    // the workout, not at a moment of a stroke: it ends after its strokes.
    //
    // A row is not a stroke if one stroke in its time is faster than the
    // sport's rates (`rate_range`), as a row of 0.8 s on the RowErg: it is
    // a sample of the distance in a stroke. It holds the part of a stroke
    // of its time at its rate, and the next row that completes a stroke
    // ends at the moment of that stroke.
    let mut carry = 0.0_f64;
    // The times of a split are those of the logbook, with no step.
    let step = if real { grid.step } else { 0.0 };
    let mut strokes_so_far = 0.0;
    let mut start_cycle = 0.0_f64;
    let rows = entries.len();
    for (row, entry) in entries.iter_mut().enumerate() {
        let rate = 60.0 / seconds_from_rate(entry.spm, sport);
        let seconds = entry.end_t - entry.start_t;
        let part = seconds * rate / 60.0;
        // A time on the step of the log can be up to a step later than
        // logged; the logbook time at the end of a line is exact.
        let logged = entry.end_t + grid.offset;
        let on_step = step > 0.0 && ((logged / step) - (logged / step).round()).abs() < 1e-6;
        let longest = seconds + if on_step { step } else { 0.0 };
        let short = longest * rate / 60.0 < 1.0;
        entry.strokes = if real && row > 0 && row + 1 == rows && entry.strokes == 1.0 && short {
            // The last row of a log of strokes that is shorter than a stroke
            // at its longest ends at the finish in a stroke:
            // the monitor ends a workout of a set distance or time where the
            // flywheel gets there, and the logbook time is that moment
            // (`engine::workout_line`). The row is the part of a stroke that
            // its time holds at its rate.
            entry.to_finish = true;
            part.max(0.0)
        } else if real
            && row > 0
            && entry.strokes == 1.0
            && longest > 0.0
            && 60.0 / longest > rate_range(sport).1
            && (carry + part).round() < 1.0
        {
            carry += part;
            entry.strokes = part;
            entry.start_cycle = start_cycle;
            entry.end_cycle = start_cycle + part;
            start_cycle = entry.end_cycle;
            continue;
        } else {
            // After a sample the strokes are those of the two times.
            let whole = if carry > 0.0 {
                (carry + part).round().max(1.0)
            } else {
                // Rows at one time were joined, with a stroke for each. They
                // are that many strokes only if the row has the time for
                // them at its rate: the last row of a workout can be at the
                // time of the row before it, a part of a stroke later.
                let most = (longest * rate / 60.0).round().max(1.0);
                entry
                    .strokes
                    .min(most)
                    .max(strokes_in_row(seconds, rate, step))
            };
            whole - carry
        };
        strokes_so_far += entry.strokes + carry;
        carry = 0.0;
        entry.start_cycle = start_cycle;
        let moment = if real { row_moment(sport, rate) } else { 1.0 };
        entry.end_cycle = (strokes_so_far - 1.0 + moment).max(start_cycle);
        start_cycle = entry.end_cycle;
    }

    let mut watts = Vec::new();
    let mut dps = Vec::new();
    let mut hrs = Vec::new();
    let mut peak_watts = 0.0_f64;
    let mut max_hr = 0.0_f64;
    for e in &entries {
        if e.watts > 0.0 {
            watts.push(e.watts);
            if e.watts > peak_watts {
                peak_watts = e.watts;
            }
        }
        let d = e.end_d - e.start_d;
        if d > 0.0 {
            dps.push(d);
        }
        if let Some(h) = e.hr
            && h > 0.0
        {
            hrs.push(h);
            if h > max_hr {
                max_hr = h;
            }
        }
    }

    let dps_fallback = match sport {
        Sport::Bike => 5.0,
        Sport::Skierg => 8.0,
        Sport::Rower => 11.0,
    };
    StrokeTimeline {
        sport,
        real: real && !entries.is_empty(),
        duration: entries.last().map_or(0.0, |e| e.end_t),
        distance: entries.last().map_or(0.0, |e| e.end_d),
        median_watts: median(&mut watts, 0.0),
        peak_watts,
        median_dps: median(&mut dps, dps_fallback),
        median_hr: median(&mut hrs, 0.0),
        max_hr,
        phase: MonotoneCurve::new(
            std::iter::once((0.0, 0.0)).chain(entries.iter().map(|e| (e.end_t, e.end_cycle))),
        ),
        entries,
    }
}

/// First entry with `end_t` after `t`.
fn entry_at(entries: &[StrokeTimelineEntry], t: f64) -> Option<&StrokeTimelineEntry> {
    entry_index(entries, t).map(|at| &entries[at])
}

fn entry_index(entries: &[StrokeTimelineEntry], t: f64) -> Option<usize> {
    if entries.is_empty() {
        return None;
    }
    if t <= entries[0].start_t {
        return Some(0);
    }
    let mut lo = 0_usize;
    let mut hi = entries.len() - 1;
    while lo < hi {
        let mid = (lo + hi) / 2;
        if t < entries[mid].end_t {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    Some(lo)
}

fn default_meters(sport: Sport) -> f64 {
    match sport {
        Sport::Bike => 5.0,
        Sport::Skierg => 8.0,
        Sport::Rower => 11.0,
    }
}

/// Scales the decorative surge and bob only.
fn amplitude(intensity: f64) -> f64 {
    clamp(0.94 + intensity * 0.12, 0.94, 1.06)
}

fn make_pose(
    index: usize,
    cycle_frac: f64,
    stroke_seconds: f64,
    stroke_meters: f64,
    next_meters: f64,
    rate: f64,
    watts: f64,
    intensity: f64,
    fatigue: f64,
    drive_frac: f64,
    real: bool,
) -> StrokePose {
    let cycle_frac = clamp(cycle_frac, 0.0, 0.999_999);
    let phase = (index as f64 + cycle_frac) * TAU;
    let drive = cycle_frac < drive_frac;
    let drive_progress = if drive { cycle_frac / drive_frac } else { 1.0 };
    let recovery_progress = if drive {
        0.0
    } else {
        (cycle_frac - drive_frac) / (1.0 - drive_frac)
    };
    let recovery_progress = clamp(recovery_progress, 0.0, 1.0);
    // Smoothstep: zero rate at the pole-off and at the next plant.
    let eased = recovery_progress * recovery_progress * (3.0 - 2.0 * recovery_progress);
    StrokePose {
        clock: None,
        glide: None,
        index,
        phase,
        warped_phase: warp_stroke_phase(phase, drive_frac),
        cycle_frac,
        drive_frac,
        drive,
        drive_progress: clamp(drive_progress, 0.0, 1.0),
        recovery_progress,
        stroke_seconds,
        stroke_meters,
        blend_meters: stroke_meters + (next_meters - stroke_meters) * eased,
        rate,
        watts,
        intensity: clamp(intensity, 0.0, 1.0),
        amplitude: amplitude(clamp(intensity, 0.0, 1.0)),
        fatigue: clamp(fatigue, 0.0, 1.0),
        real,
        rest: 0.0,
        rest_rate: 0.0,
        rest_rate_change: 0.0,
        from_rest: false,
    }
}

fn intensity_and_fatigue(
    watts: f64,
    meters: f64,
    rate: f64,
    sport: Sport,
    peak_watts: f64,
    median_watts: f64,
    median_dps: f64,
    max_hr: f64,
    hr: Option<f64>,
    median_hr: f64,
    progress: f64,
) -> (f64, f64) {
    let watts_norm = if peak_watts > 0.0 {
        watts / peak_watts
    } else if median_watts > 0.0 {
        watts / median_watts
    } else {
        0.35
    };
    let dps_norm = if median_dps > 0.0 {
        meters / median_dps
    } else {
        1.0
    };
    // Rate limits of elite sprints.
    let rate_ceiling = if sport == Sport::Bike { 120.0 } else { 36.0 };
    let rate_norm = rate / rate_ceiling;
    let intensity = clamp(
        watts_norm * 0.55 + clamp(dps_norm / 1.45, 0.0, 1.0) * 0.3 + rate_norm * 0.15,
        0.0,
        1.0,
    );

    let hr_value = hr.unwrap_or(0.0);
    let hr_fatigue = if hr_value > 0.0 && max_hr > 0.0 {
        clamp(
            (hr_value - (median_hr - 5.0).max(0.0)) / (max_hr - median_hr + 10.0).max(20.0),
            0.0,
            1.0,
        )
    } else {
        0.0
    };
    let fatigue = clamp(
        hr_fatigue * 0.65 + progress * 0.25 + (intensity - 0.75).max(0.0) * 0.1,
        0.0,
        1.0,
    );
    (intensity, fatigue)
}

/// Distance of one cycle at cycle position `at` of a timeline of splits.
fn cycle_meters(timeline: &StrokeTimeline, at: f64) -> f64 {
    stroke_row(timeline, at)
        .map(|row| per_stroke(&timeline.entries[row]).1)
        .filter(|meters| meters.is_finite() && *meters > 0.0)
        .unwrap_or_else(|| default_meters(timeline.sport))
}

/// Pose for a timeline of splits.
fn synthetic_pose_at(timeline: &StrokeTimeline, t: f64) -> StrokePose {
    let sport = timeline.sport;
    let entry = entry_at(&timeline.entries, t);
    let rate = if let Some(e) = entry {
        if e.spm.is_finite() && e.spm != 0.0 {
            e.spm
        } else {
            default_rate(sport)
        }
    } else {
        default_rate(sport)
    };
    let cycle = if entry.is_some() {
        timeline.phase.at(t.max(0.0)).value
    } else {
        t.max(0.0) / seconds_from_rate(rate, sport)
    };
    let watts = entry.map_or(0.0, |e| e.watts);
    let intensity_raw = if timeline.peak_watts > 0.0 {
        watts / timeline.peak_watts
    } else {
        rate / 45.0
    };
    // A cycle keeps the distance of the row in which it starts. Thus a
    // split boundary in a cycle does not move the pose.
    let whole = cycle.max(0.0).floor();
    // The part of the cycle is from the cycle and not from the phase in
    // radians: at a whole cycle it is 0, the catch of the cycle `whole`.
    let cycle_frac = cycle.max(0.0) - whole;
    let stroke_meters = cycle_meters(timeline, whole);
    StrokePose {
        from_rest: entry.is_some() && cycle < 1.0,
        ..make_pose(
            whole as usize,
            cycle_frac,
            seconds_from_rate(rate, sport),
            stroke_meters,
            cycle_meters(timeline, whole + 1.0),
            rate,
            watts,
            clamp(intensity_raw, 0.0, 1.0),
            0.0,
            if entry.is_some() {
                stroke_drive(timeline, whole)
            } else {
                drive_fraction(sport, rate)
            },
            false,
        )
    }
}

/// Samples the pose at replay time `t`.
#[must_use]
pub fn stroke_pose_at(timeline: &StrokeTimeline, t: f64) -> StrokePose {
    if !timeline.real || timeline.entries.is_empty() {
        return synthetic_pose_at(timeline, t);
    }
    let now = t.max(0.0);
    let phase = timeline.phase.at(now);
    let cycle = phase.value.max(0.0);
    let whole = cycle.floor();
    let cycle_frac = clamp(cycle - whole, 0.0, 0.999_999);
    let Some(at) = stroke_row(timeline, whole) else {
        return fallback_stroke_pose(timeline.sport, 0.0, 0.0);
    };
    let entry = &timeline.entries[at];
    // A row ends at its moment of the stroke, not at a catch: the figures
    // are those of the row of the stroke (`stroke_row`).
    let (seconds, meters) = per_stroke(entry);
    let seconds = seconds.max(0.05);
    let (intensity, fatigue) = intensity_and_fatigue(
        entry.watts,
        meters,
        entry.spm,
        timeline.sport,
        timeline.peak_watts,
        timeline.median_watts,
        timeline.median_dps,
        timeline.max_hr,
        entry.hr,
        timeline.median_hr,
        if timeline.duration > 0.0 {
            clamp(entry.end_t / timeline.duration, 0.0, 1.0)
        } else {
            0.0
        },
    );
    let drive_frac = stroke_drive(timeline, whole);

    let next_meters = stroke_row(timeline, whole + 1.0)
        .map_or(meters, |next| per_stroke(&timeline.entries[next]).1);

    // The times of the stroke on the replay clock: the phase is a curve,
    // and it does not run at one speed from a catch to the next one.
    let moment = |part: f64| timeline.phase.position_of(whole + part);
    let clock = moment(blade_release(timeline.sport, drive_frac))
        .zip(moment(1.0))
        .map(|(release, catch)| StrokeClock {
            since_release: now - release,
            to_catch: catch - now,
            cycles_per_second: phase.slope,
            cycles_per_second_rate: timeline.phase.curvature(now),
        });
    StrokePose {
        clock,
        from_rest: cycle < 1.0,
        ..make_pose(
            whole as usize,
            cycle_frac,
            seconds,
            meters,
            next_meters,
            entry.spm,
            entry.watts,
            intensity,
            fatigue,
            drive_frac,
            true,
        )
    }
}

impl StrokePose {
    /// The pose the share `offset` of a cycle on, with the same speed of
    /// the cycle. A part of the scene of the BikeErg starts with the cranks
    /// where the rest before it stopped them (`super::scene::Scene::pose`).
    #[must_use]
    pub(crate) fn turned(self, offset: f64) -> StrokePose {
        let cycle = self.cycle_frac + offset;
        let cycle_frac = clamp(cycle - cycle.floor(), 0.0, 0.999_999);
        let drive = cycle_frac < self.drive_frac;
        let phase = self.phase + offset * TAU;
        StrokePose {
            phase,
            warped_phase: warp_stroke_phase(phase, self.drive_frac),
            cycle_frac,
            drive,
            drive_progress: if drive {
                clamp(cycle_frac / self.drive_frac, 0.0, 1.0)
            } else {
                1.0
            },
            recovery_progress: if drive {
                0.0
            } else {
                clamp(
                    (cycle_frac - self.drive_frac) / (1.0 - self.drive_frac),
                    0.0,
                    1.0,
                )
            },
            ..self
        }
    }
}

/// Returns the pose after the last row of `timeline`, at the cycle position
/// `cycle` (in strokes from the start, as [`StrokeTimeline::phase`]) with
/// its `speed`, and the weight `rest` of the rest pose with its rate (1/s)
/// and the rate of that rate (1/s²).
///
/// The figures are those of the last row. The speed of the cycle is not
/// that of the last row: it is `speed`, which falls in the glide.
/// [`super::travel::Travel::pose`] gives the cycle and the weight.
#[must_use]
pub(crate) fn pose_after_finish(
    timeline: &StrokeTimeline,
    cycle: f64,
    speed: CycleSpeed,
    rest: [f64; 3],
) -> StrokePose {
    let Some(last) = timeline.entries.last() else {
        return fallback_stroke_pose(timeline.sport, 0.0, 0.0);
    };
    let pose = stroke_pose_at(timeline, last.end_t);
    let whole = cycle.max(0.0).floor();
    let frac = clamp(cycle - whole, 0.0, 0.999_999);
    let rebuilt = make_pose(
        whole as usize,
        frac,
        pose.stroke_seconds,
        pose.stroke_meters,
        pose.stroke_meters,
        pose.rate,
        pose.watts,
        pose.intensity,
        pose.fatigue,
        pose.drive_frac,
        pose.real,
    );
    StrokePose {
        glide: Some(CycleSpeed {
            cycles_per_second: finite(speed.cycles_per_second, 0.0),
            cycles_per_second_rate: finite(speed.cycles_per_second_rate, 0.0),
        }),
        rest: clamp(rest[0], 0.0, 1.0),
        rest_rate: finite(rest[1], 0.0),
        rest_rate_change: finite(rest[2], 0.0),
        from_rest: false,
        ..rebuilt
    }
}

/// Returns the pose for a workout without stroke data.
#[must_use]
pub fn fallback_stroke_pose(sport: Sport, phase: f64, rate: f64) -> StrokePose {
    let safe_phase = finite(phase, 0.0);
    let intensity = clamp(
        rate / if sport == Sport::Bike { 120.0 } else { 40.0 },
        0.0,
        1.0,
    );
    let cycle_frac = (((safe_phase / TAU) % 1.0) + 1.0) % 1.0;
    make_pose(
        (safe_phase.max(0.0) / TAU) as usize,
        cycle_frac,
        seconds_from_rate(rate, sport),
        default_meters(sport),
        default_meters(sport),
        rate,
        0.0,
        intensity,
        0.0,
        drive_fraction(sport, rate),
        false,
    )
}

/// Returns the pose for reduced motion: no cyclic articulation.
#[must_use]
pub fn reduced_motion(pose: &StrokePose) -> StrokePose {
    let mut frozen = *pose;
    frozen.phase = 0.0;
    frozen.warped_phase = 0.0;
    frozen.cycle_frac = 0.0;
    frozen.drive = false;
    frozen.drive_progress = 0.0;
    frozen.recovery_progress = 0.0;
    frozen
}

/// Counts catch transitions, three at most. A seek or a backward scrub
/// gives 0.
#[must_use]
pub fn catch_transitions(prev: Option<&StrokePose>, next: Option<&StrokePose>) -> u32 {
    catch_transitions_up_to(prev, next, 3)
}

/// [`catch_transitions`] with an explicit maximum.
#[must_use]
pub(crate) fn catch_transitions_up_to(
    prev: Option<&StrokePose>,
    next: Option<&StrokePose>,
    max_catches: u32,
) -> u32 {
    let (Some(prev), Some(next)) = (prev, next) else {
        return 0;
    };
    if next.index <= prev.index {
        return 0;
    }
    let diff = (next.index - prev.index) as u32;
    if diff <= max_catches { diff } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The values of the published line, in percent.
    #[test]
    fn the_rowerg_drive_share_is_the_published_share_for_the_rate() {
        for (rate, percent) in [
            (20.0, 39.0),
            (24.0, 43.3),
            (28.0, 46.9),
            (32.0, 49.9),
            (36.0, 52.3),
            (40.0, 54.0),
        ] {
            assert!(
                (rower_drive_share(rate) * 100.0 - percent).abs() < 0.06,
                "{rate}"
            );
        }
        assert_eq!(rower_drive_share(10.0), rower_drive_share(20.0));
        assert_eq!(rower_drive_share(60.0), rower_drive_share(40.0));
        for unknown in [0.0, f64::NAN, -3.0] {
            assert_eq!(rower_drive_share(unknown), rower_drive_share(28.0));
        }
    }

    #[test]
    fn the_skierg_drive_share_is_the_published_poling_share_at_every_stroke() {
        // (11 × 26.9 + 5 × 26) / 16 = 425.9 / 16 = 26.61875 %.
        assert!((SKIERG_POLING_SHARE - 0.266_187_5).abs() < 1e-12);
        for rate in [60.0, 32.0, 15.0] {
            let share = drive_fraction(Sport::Skierg, rate);
            assert!((share - SKIERG_POLING_SHARE).abs() < 1e-12);
        }
        assert!((drive_fraction(Sport::Skierg, f64::NAN) - SKIERG_POLING_SHARE).abs() < 1e-12);
    }

    fn stroke(t: f64, d: f64, spm: f64, watts: f64, hr: Option<f64>) -> Stroke {
        Stroke {
            t,
            d,
            pace: 120.0,
            spm,
            hr,
            watts,
            raw_t: None,
            raw_d: None,
        }
    }

    /// The first time (s) at which the cycle of `timeline` is `cycle`.
    fn time_of(timeline: &StrokeTimeline, cycle: f64) -> f64 {
        let (mut low, mut high) = (0.0, timeline.duration);
        for _ in 0..80 {
            let middle = f64::midpoint(low, high);
            if timeline.phase.at(middle).value < cycle {
                low = middle;
            } else {
                high = middle;
            }
        }
        high
    }

    #[test]
    fn the_blend_key_eases_to_the_next_strokes_distance_through_the_recovery() {
        // Three 2 s SkiErg strokes: 9.4 m, 5.7 m, 8.0 m.
        let timeline = build_stroke_timeline(
            &[
                stroke(2.0, 9.4, 30.0, 200.0, None),
                stroke(4.0, 15.1, 30.0, 200.0, None),
                stroke(6.0, 23.1, 30.0, 200.0, None),
            ],
            Sport::Skierg,
            true,
        );
        let at = |t: f64| stroke_pose_at(&timeline, t);
        // A row ends at the pole-off, thus a stroke has the distance of the
        // row that ends its drive, and its recovery eases to the next one.
        let share = SKIERG_POLING_SHARE;
        assert!((at(0.2).blend_meters - 9.4).abs() < 1e-9);
        let catch = time_of(&timeline, 1.0);
        assert!((at(catch + 0.1).blend_meters - 5.7).abs() < 1e-9);
        // Middle of the first recovery: cycle share + 0.5 × (1 − share), key
        // 9.4 + (5.7 − 9.4) × 0.5 = 7.55 m.
        let half = at(time_of(&timeline, share + 0.5 * (1.0 - share)));
        assert!((half.blend_meters - 7.55).abs() < 1e-6);
        assert!((half.stroke_meters - 9.4).abs() < 1e-9);
        // No jump at the row end, which is the pole-off.
        assert!((at(2.0 - 1e-6).blend_meters - at(2.0 + 1e-6).blend_meters).abs() < 1e-4);
        // The last stroke keeps its distance.
        assert!((at(5.9).blend_meters - 8.0).abs() < 1e-9);
        let synthetic = fallback_stroke_pose(Sport::Skierg, 4.0, 30.0);
        assert!((synthetic.blend_meters - synthetic.stroke_meters).abs() < 1e-12);
    }

    /// The time of a split has no step of a log: two BikeErg splits of 60 s
    /// at 80 rpm are 80 crank turns each, and not 79.
    #[test]
    fn a_split_holds_the_strokes_of_its_time() {
        let splits = [
            Stroke::new(60.0, 600.0, 50.0, 80.0, 200.0),
            Stroke::new(120.0, 1200.0, 50.0, 80.0, 200.0),
        ];
        let timeline = build_stroke_timeline(&splits, Sport::Bike, false);
        assert_eq!(timeline.entries[0].strokes, 80.0);
        assert_eq!(timeline.entries[1].strokes, 80.0);
        assert_eq!(timeline.entries[1].end_cycle, 160.0);
    }

    /// The row to the finish ends in a stroke, not at the end of a drive:
    /// ten rows of 2 s at 30 spm and a last row of 1.1 s, which is 0.55 of
    /// a stroke. It ends 0.035 of a cycle after the catch of the stroke 10,
    /// and the drive of that stroke has the share of its rate, not 0.035.
    #[test]
    fn the_stroke_at_the_finish_keeps_the_drive_share_of_its_rate() {
        let mut rows: Vec<Stroke> = (1..=10)
            .map(|i| Stroke::new(2.0 * f64::from(i), 9.4 * f64::from(i), 106.4, 30.0, 200.0))
            .collect();
        rows.push(Stroke::new(21.1, 99.2, 106.4, 30.0, 200.0));
        let timeline = build_stroke_timeline(&rows, Sport::Rower, true);
        let share = drive_fraction(Sport::Rower, 30.0);
        let last = timeline.entries.last().expect("a row");
        assert!(last.to_finish);
        assert!(timeline.entries[..10].iter().all(|entry| !entry.to_finish));
        assert!((last.strokes - 0.55).abs() < 1e-12);
        assert!((last.end_cycle - (10.0 + share - 0.45)).abs() < 1e-12);
        assert_eq!(stroke_drive(&timeline, 10.0), share);
        // The strokes before it end their drives at their rows.
        assert!((stroke_drive(&timeline, 9.0) - share).abs() < 1e-12);
        let pose = stroke_pose_at(&timeline, 21.1 - 1e-9);
        assert_eq!(pose.index, 10);
        assert!((pose.drive_frac - share).abs() < 1e-12);
        assert!(pose.drive && pose.cycle_frac < 0.04, "{pose:?}");
    }

    /// The repair of the rates looks for the nearest rate in the range of
    /// the sport before and after each row, in one pass each. A log with no
    /// such rate has the default rate of the sport in each row, and a rate
    /// out of the range between two in it has their mean.
    #[test]
    fn a_rate_out_of_the_range_has_the_nearest_rates_in_it() {
        let row = |i: u32, rate: f64| {
            Stroke::new(2.0 * f64::from(i), 9.4 * f64::from(i), 106.4, rate, 200.0)
        };
        let none: Vec<Stroke> = (1..=2_000).map(|i| row(i, 200.0)).collect();
        let timeline = build_stroke_timeline(&none, Sport::Rower, true);
        let rate = default_rate(Sport::Rower);
        assert!(timeline.entries.iter().all(|entry| entry.spm == rate));

        let rates = [24.0, 200.0, 200.0, 200.0, 28.0, 26.0, 200.0];
        let some: Vec<Stroke> = (1..=7).map(|i| row(i, rates[i as usize - 1])).collect();
        let mended = build_stroke_timeline(&some, Sport::Rower, true);
        let repaired: Vec<f64> = mended.entries.iter().map(|entry| entry.spm).collect();
        assert_eq!(repaired, [24.0, 26.0, 26.0, 26.0, 28.0, 26.0, 26.0]);
    }

    #[test]
    fn a_split_only_timeline_is_keyed_by_the_distance_of_one_cycle() {
        // Two SkiErg splits at 30 spm: 30 cycles of 250 / 30 m, then 30 of 5 m.
        let timeline = build_stroke_timeline(
            &[
                stroke(60.0, 250.0, 30.0, 200.0, None),
                stroke(120.0, 400.0, 30.0, 200.0, None),
            ],
            Sport::Skierg,
            false,
        );
        let at = |t: f64| stroke_pose_at(&timeline, t);
        // A split ends after its strokes, at no moment of a stroke.
        assert_eq!(timeline.entries[0].end_cycle, 30.0);
        assert_eq!(timeline.entries[1].end_cycle, 60.0);
        let first = 250.0 / 30.0;
        for (t, meters) in [(0.2, first), (30.2, first), (60.2, 5.0), (90.2, 5.0)] {
            let pose = at(t);
            assert!((pose.blend_meters - meters).abs() < 1e-9, "{t}: {pose:?}");
            assert!((pose.stroke_meters - meters).abs() < 1e-9, "{t}: {pose:?}");
        }
        // The last cycle of the first split eases to the second: at cycle
        // fraction 0.63309375 the key is (8.333… + 5) / 2.
        let poling = at(58.2);
        assert!((poling.blend_meters - first).abs() < 1e-9);
        let half = at(58.0 + 2.0 * 0.633_093_75);
        assert!((half.blend_meters - (first + 5.0) / 2.0).abs() < 1e-9);
        assert!((half.stroke_meters - first).abs() < 1e-9);
    }

    /// A cycle has one drive part from its start to its end, also where
    /// the stroke rate of the next split is different: 61.35 s at 20 spm,
    /// then a split at 40 spm. A split has a whole number of cycles, and no
    /// cycle goes from its recovery back to its drive.
    #[test]
    fn a_split_boundary_keeps_the_drive_part_of_the_cycle() {
        let timeline = build_stroke_timeline(
            &[
                stroke(61.35, 250.0, 20.0, 200.0, None),
                stroke(121.35, 500.0, 40.0, 200.0, None),
            ],
            Sport::Rower,
            false,
        );
        let slow = drive_fraction(Sport::Rower, 20.0);
        let fast = drive_fraction(Sport::Rower, 40.0);
        let mut last = stroke_pose_at(&timeline, 0.0);
        let mut cycles = 1;
        for step in 1..12_135 {
            let t = f64::from(step) * 0.01;
            let pose = stroke_pose_at(&timeline, t);
            let share = if t < 61.35 { slow } else { fast };
            assert!((pose.drive_frac - share).abs() < 1e-12, "{t}: {pose:?}");
            if pose.index == last.index {
                assert!(pose.cycle_frac > last.cycle_frac, "{t}: {pose:?}");
                assert_eq!(pose.drive_frac, last.drive_frac, "{t}");
                assert!(last.drive || !pose.drive, "{t}: {pose:?}");
            } else {
                assert_eq!(pose.index, last.index + 1, "{t}");
                cycles += 1;
            }
            last = pose;
        }
        assert_eq!(cycles, 60);
    }

    /// A split of 22.2 s at 30 spm ends at the cycle 11. The pose there is
    /// the catch of the cycle 11, and not the end of the recovery with the
    /// index 11.
    #[test]
    fn a_whole_cycle_of_a_split_is_a_catch() {
        let timeline = build_stroke_timeline(
            &[
                stroke(22.2, 90.0, 30.0, 200.0, None),
                stroke(44.4, 180.0, 30.0, 200.0, None),
            ],
            Sport::Skierg,
            false,
        );
        assert_eq!(timeline.entries[0].end_cycle, 11.0);
        let pose = stroke_pose_at(&timeline, 22.2);
        assert_eq!((pose.index, pose.cycle_frac), (11, 0.0));
        assert!(pose.drive && pose.drive_progress == 0.0);
    }

    /// Of two rows at one time the last one stays, as in the distance curve,
    /// and the rows after them keep their times.
    #[test]
    fn rows_at_one_time_are_one_row() {
        let rows = [
            (2.0, 7.9, 45.0),
            (2.0, 8.0, 44.0),
            (4.0, 16.0, 30.0),
            (4.0, 15.0, 30.0),
            (6.0, 24.0, 30.0),
        ];
        let timeline = build_stroke_timeline(
            &rows.map(|(t, d, spm)| stroke(t, d, spm, 200.0, None)),
            Sport::Skierg,
            true,
        );
        let ends: Vec<(f64, f64, f64)> = timeline
            .entries
            .iter()
            .map(|entry| (entry.end_t, entry.end_d, entry.spm))
            .collect();
        assert_eq!(
            ends,
            [(2.0, 8.0, 44.0), (4.0, 16.0, 30.0), (6.0, 24.0, 30.0)]
        );
        // The two rows at 2 s are two strokes of the first row: at whole
        // seconds the row has up to 3 s, the time of two strokes at 44 spm.
        let counts: Vec<f64> = timeline.entries.iter().map(|e| e.strokes).collect();
        assert_eq!(counts, [2.0, 1.0, 1.0]);
        for entry in &timeline.entries {
            assert_eq!(timeline.phase.at(entry.end_t).value, entry.end_cycle);
        }
    }

    /// The last row of a workout at the time of the row before it, as the
    /// demos have one where the flywheel gets to the distance a part of a
    /// stroke after a row: the two are one row and one stroke. With a stroke
    /// for each of them the athlete took two strokes in 2 s at 30 spm, and
    /// the hull slowed at 47 m/s².
    #[test]
    fn a_last_row_at_the_time_of_a_row_is_not_a_stroke() {
        let rows = [
            (2.0, 9.6, 30.0),
            (4.0, 19.6, 30.0),
            (6.0, 29.1, 31.0),
            (6.0, 29.4, 29.0),
        ];
        let timeline = build_stroke_timeline(
            &rows.map(|(t, d, spm)| stroke(t, d, spm, 200.0, None)),
            Sport::Rower,
            true,
        );
        let last = timeline.entries.last().expect("a row");
        assert_eq!((last.end_t, last.end_d, last.spm), (6.0, 29.4, 29.0));
        let counts: Vec<f64> = timeline.entries.iter().map(|e| e.strokes).collect();
        assert_eq!(counts, [1.0, 1.0, 1.0]);
    }

    /// A row of 8 s at 76 spm between rows at 21 and 22 spm, as the jank
    /// RowErg log has one: the rate is unknown, and the row has the 3
    /// strokes of the rates about it. A rate that changes with the rows
    /// about it is known.
    #[test]
    fn a_rate_that_no_rower_has_is_unknown() {
        let rows = [
            (2.8, 21.0),
            (5.6, 21.0),
            (13.6, 76.0),
            (16.4, 22.0),
            (19.2, 22.0),
            (20.9, 36.0),
            (22.6, 36.0),
        ];
        let timeline = build_stroke_timeline(
            &rows.map(|(t, spm)| stroke(t, t * 3.0, spm, 150.0, None)),
            Sport::Rower,
            true,
        );
        let found: Vec<(f64, f64)> = timeline
            .entries
            .iter()
            .map(|entry| (entry.spm, entry.strokes))
            .collect();
        assert_eq!(found[2], (21.5, 3.0));
        assert_eq!(found[5], (36.0, 1.0));
        assert!(rate_is_unknown(Sport::Rower, Some(21.0), 76.0, Some(22.0)));
        assert!(rate_is_unknown(Sport::Rower, Some(21.0), 50.0, Some(22.0)));
        assert!(rate_is_unknown(Sport::Rower, Some(30.0), 12.0, Some(30.0)));
        assert!(!rate_is_unknown(Sport::Rower, Some(21.0), 36.0, Some(22.0)));
        assert!(!rate_is_unknown(Sport::Rower, Some(22.0), 50.0, Some(36.0)));
        assert!(!rate_is_unknown(Sport::Bike, Some(48.0), 18.0, Some(89.0)));
        assert!(rate_is_unknown(Sport::Bike, None, 140.0, None));
    }

    /// A row for each 0.8 s at 34 spm: one stroke for each row is 75 spm,
    /// thus each second row is a sample in a stroke, and the rows that
    /// complete a stroke end at the end of its drive.
    #[test]
    fn a_row_too_short_for_a_stroke_is_a_sample() {
        let strokes: Vec<Stroke> = (1..=8)
            .map(|i| stroke(f64::from(i) * 0.8, f64::from(i) * 4.0, 34.0, 200.0, None))
            .collect();
        let timeline = build_stroke_timeline(&strokes, Sport::Rower, true);
        let drive = drive_fraction(Sport::Rower, 34.0);
        let part = 0.8 * 34.0 / 60.0;
        for (row, entry) in timeline.entries.iter().enumerate().take(7) {
            let whole = (row / 2) as f64;
            let wanted = if row % 2 == 0 {
                whole + drive
            } else {
                whole + drive + part
            };
            assert!(
                (entry.end_cycle - wanted).abs() < 1e-12,
                "{row}: {} {wanted}",
                entry.end_cycle
            );
        }
        let total: f64 = timeline.entries.iter().take(7).map(|e| e.strokes).sum();
        assert!((total - 4.0).abs() < 1e-12, "{total}");
    }

    /// The squaring takes its 0.35 s on the replay clock, and the feather
    /// its 0.25 s. A stroke between rows at 20 spm and rows at 30 spm: the
    /// phase is not at one speed in the stroke.
    #[test]
    fn the_feather_times_are_on_the_replay_clock() {
        use crate::replay::motion_graph::sample_rower_motion_graph;
        let timeline = build_stroke_timeline(
            &[
                stroke(3.0, 10.0, 20.0, 200.0, None),
                stroke(6.0, 20.0, 20.0, 200.0, None),
                stroke(8.0, 30.0, 30.0, 200.0, None),
                stroke(10.0, 40.0, 30.0, 200.0, None),
                stroke(12.0, 50.0, 30.0, 200.0, None),
            ],
            Sport::Rower,
            true,
        );
        let feather = |t: f64| {
            sample_rower_motion_graph(&stroke_pose_at(&timeline, t))
                .contacts
                .blade_feather
        };
        // The stroke of the third row: from its catch to the next one.
        let whole = timeline.entries[2].end_cycle.floor();
        let moment = |cycle: f64| timeline.phase.position_of(cycle).expect("a time");
        let (catch, next) = (moment(whole), moment(whole + 1.0));
        let release = moment(whole + blade_release(Sport::Rower, stroke_drive(&timeline, whole)));
        // The phase is not at one speed in the stroke.
        let speeds: Vec<f64> = [0.1, 0.5, 0.9]
            .map(|part| {
                stroke_pose_at(&timeline, catch + part * (next - catch))
                    .clock
                    .expect("a clock")
                    .cycles_per_second
            })
            .to_vec();
        let (slow, fast) = speeds
            .iter()
            .fold((f64::INFINITY, 0.0_f64), |(low, high), v| {
                (low.min(*v), high.max(*v))
            });
        assert!(fast > 1.05 * slow, "{speeds:?}");
        assert!(next - release > 0.25 + 0.35, "{release} {next}");
        for (t, value) in [
            (release, 0.0),
            (release + 0.125, 0.5),
            (release + 0.25, 1.0),
            (next - 0.35, 1.0),
            (next - 0.175, 0.5),
            (next - 1e-9, 0.0),
        ] {
            assert!(
                (feather(t).value - value).abs() < 1e-6,
                "{t}: {:?}",
                feather(t)
            );
        }
        // The speed of the turn is by the time, and a body channel has the
        // speed and the acceleration of the replay clock.
        let late = next - 0.2;
        let turn = (feather(late + 1e-6).value - feather(late - 1e-6).value) / 2e-6;
        assert!((feather(late).velocity - turn).abs() < 1e-5, "{turn}");
        let legs = |at: f64| {
            sample_rower_motion_graph(&stroke_pose_at(&timeline, at))
                .body
                .leg_extension
        };
        let early = catch + 0.3;
        let speed = (legs(early + 1e-6).value - legs(early - 1e-6).value) / 2e-6;
        assert!((legs(early).velocity - speed).abs() < 1e-4, "{speed}");
        let bent = (legs(early + 1e-4).velocity - legs(early - 1e-4).velocity) / 2e-4;
        assert!((legs(early).acceleration - bent).abs() < 1e-2, "{bent}");
    }

    #[test]
    fn maps_irregular_intervals_to_one_cycle_per_row() {
        let rows = [(1.8, 10.0, 30.0), (4.4, 24.0, 23.0), (6.1, 36.0, 35.0)];
        let timeline = build_stroke_timeline(
            &rows.map(|(t, d, spm)| stroke(t, d, spm, 200.0, Some(150.0))),
            Sport::Rower,
            true,
        );
        // One stroke for each row, which ends at the end of its drive.
        for (i, entry) in timeline.entries.iter().enumerate() {
            let moment = rower_drive_share(rows[i].2);
            assert!((entry.end_cycle - (i as f64 + moment)).abs() < 1e-12, "{i}");
        }
        let first = stroke_pose_at(&timeline, 0.9);
        assert_eq!(first.index, 0);
        assert!(first.drive);
        // The second stroke is the row that ends its drive at 4.4 s.
        let second = stroke_pose_at(&timeline, time_of(&timeline, 1.2));
        assert_eq!(second.index, 1);
        assert!((second.stroke_seconds - 2.6).abs() < 1e-9);
        let third = stroke_pose_at(&timeline, time_of(&timeline, 2.2));
        assert_eq!(third.index, 2);
        assert!((third.stroke_seconds - 1.7).abs() < 1e-9);
    }

    #[test]
    fn normalizes_interval_reset_rows() {
        let timeline = build_stroke_timeline(
            &[
                stroke(5.0, 52.0, 24.0, 150.0, None),
                stroke(10.0, 105.0, 25.0, 170.0, None),
                stroke(2.0, 22.0, 30.0, 220.0, None),
            ],
            Sport::Skierg,
            true,
        );
        let third = &timeline.entries[2];
        assert_eq!(third.start_t, 10.0);
        assert!(third.end_t > 10.0);
        assert!(third.end_d > third.start_d);
        assert!(stroke_pose_at(&timeline, 10.5).phase.is_finite());
    }

    #[test]
    fn skips_non_advancing_anchors() {
        let timeline = build_stroke_timeline(
            &[
                stroke(0.0, 0.0, 30.0, 0.0, None),
                stroke(2.0, 10.0, 30.0, 180.0, None),
                stroke(2.0, 10.0, 30.0, 180.0, None),
                stroke(4.0, 21.0, 30.0, 190.0, None),
            ],
            Sport::Rower,
            true,
        );
        assert_eq!(timeline.entries.len(), 2);
        assert_eq!(
            timeline.entries.iter().map(|e| e.index).collect::<Vec<_>>(),
            vec![0, 1]
        );
        assert_eq!(timeline.duration, 4.0);
        assert_eq!(timeline.distance, 21.0);
        // The row at 2 s ends the drive of the first stroke.
        let pose = stroke_pose_at(&timeline, 2.0);
        assert_eq!(pose.index, 0);
        assert!((pose.cycle_frac - rower_drive_share(30.0)).abs() < 1e-9);
    }

    #[test]
    fn infers_bikeerg_distance_from_normalized_pace() {
        let timeline = build_stroke_timeline(
            &[
                stroke(0.0, 0.0, 60.0, 0.0, None),
                Stroke {
                    t: 2.0,
                    d: 0.0,
                    pace: 100.0,
                    spm: 60.0,
                    hr: None,
                    watts: 200.0,
                    raw_t: None,
                    raw_d: None,
                },
            ],
            Sport::Bike,
            true,
        );
        assert_eq!(timeline.entries.len(), 1);
        let e = &timeline.entries[0];
        assert!((e.end_d - e.start_d - 10.0).abs() < 1e-10);
    }

    #[test]
    fn keeps_split_fallback_synthetic_and_finite() {
        let timeline = build_stroke_timeline(
            &[
                stroke(60.0, 250.0, 0.0, 0.0, None),
                stroke(120.0, 500.0, 0.0, 0.0, None),
            ],
            Sport::Rower,
            false,
        );
        let pose = stroke_pose_at(&timeline, 45.0);
        assert!(!pose.real);
        assert!(pose.phase.is_finite());
        assert!(pose.rate > 0.0);
    }

    #[test]
    fn integrates_synthetic_phase_across_changing_rates() {
        let timeline = build_stroke_timeline(
            &[
                stroke(60.0, 250.0, 20.0, 100.0, None),
                stroke(120.0, 500.0, 30.0, 120.0, None),
            ],
            Sport::Rower,
            false,
        );
        let before = stroke_pose_at(&timeline, 59.999);
        let boundary = stroke_pose_at(&timeline, 60.0);
        let after = stroke_pose_at(&timeline, 60.001);
        assert!((boundary.phase - 20.0 * TAU).abs() < 1e-8);
        assert!(boundary.phase - before.phase > 0.0 && boundary.phase - before.phase < 0.01);
        assert!(after.phase - boundary.phase > 0.0 && after.phase - boundary.phase < 0.01);
    }

    #[test]
    fn keeps_one_real_cycle_per_api_row_for_every_sport() {
        for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
            let timeline = build_stroke_timeline(
                &[
                    stroke(0.0, 0.0, 30.0, 0.0, None),
                    stroke(2.0, 10.0, 30.0, 180.0, None),
                    stroke(4.0, 20.0, 30.0, 190.0, None),
                ],
                sport,
                true,
            );
            // Each row is one stroke, and ends at the moment of its row.
            let moment = row_moment(sport, 30.0);
            let at = |t: f64| stroke_pose_at(&timeline, t).phase / TAU;
            assert!((at(2.0) - moment).abs() < 1e-8, "{sport:?}");
            assert!((at(4.0) - (1.0 + moment)).abs() < 1e-8, "{sport:?}");
        }
    }

    #[test]
    fn changes_timing_and_cues_for_harder_late_rows() {
        let timeline = build_stroke_timeline(
            &[
                stroke(3.0, 8.0, 18.0, 90.0, Some(120.0)),
                stroke(5.0, 25.0, 42.0, 420.0, Some(178.0)),
            ],
            Sport::Rower,
            true,
        );
        let low = stroke_pose_at(&timeline, 1.5);
        let high = stroke_pose_at(&timeline, time_of(&timeline, 1.2));
        assert!(high.drive_frac > low.drive_frac);
        assert!(high.amplitude > low.amplitude);
        assert!(high.fatigue > low.fatigue);
    }

    #[test]
    fn detects_catch_transitions_without_firing_on_seeks() {
        let timeline = build_stroke_timeline(
            &[
                stroke(2.0, 10.0, 30.0, 180.0, None),
                stroke(4.0, 20.0, 30.0, 185.0, None),
                stroke(6.0, 30.0, 30.0, 190.0, None),
                stroke(8.0, 40.0, 30.0, 195.0, None),
            ],
            Sport::Rower,
            true,
        );
        // The catch is between two rows: they end at the end of the drive.
        let catch = time_of(&timeline, 1.0);
        let before = stroke_pose_at(&timeline, catch - 0.01);
        let after = stroke_pose_at(&timeline, catch + 0.01);
        let seek = stroke_pose_at(&timeline, 8.0);
        assert_eq!(catch_transitions(Some(&before), Some(&after)), 1);
        assert_eq!(catch_transitions_up_to(Some(&before), Some(&seek), 1), 0);
        assert_eq!(catch_transitions(Some(&after), Some(&before)), 0);
    }

    #[test]
    fn builds_a_bike_fallback_with_symmetric_drive() {
        let pose = fallback_stroke_pose(Sport::Bike, std::f64::consts::PI, 90.0);
        assert_eq!(pose.drive_frac, 0.5);
        assert_eq!(pose.rate, 90.0);
    }

    #[test]
    fn aggregates_watts_dps_and_hr_across_the_timeline() {
        let timeline = build_stroke_timeline(
            &[
                stroke(2.0, 11.0, 28.0, 160.0, Some(140.0)),
                stroke(4.0, 23.0, 30.0, 220.0, Some(160.0)),
                stroke(6.0, 36.0, 32.0, 280.0, Some(178.0)),
            ],
            Sport::Rower,
            true,
        );
        assert_eq!(timeline.median_watts, 220.0);
        assert_eq!(timeline.peak_watts, 280.0);
        assert_eq!(timeline.median_dps, 12.0);
        assert_eq!(timeline.median_hr, 160.0);
        assert_eq!(timeline.max_hr, 178.0);
    }

    #[test]
    fn falls_back_to_defaults_without_watts_or_hr() {
        let timeline = build_stroke_timeline(
            &[
                Stroke {
                    t: 2.0,
                    d: 11.0,
                    pace: 120.0,
                    spm: 28.0,
                    hr: None,
                    watts: 0.0,
                    raw_t: None,
                    raw_d: None,
                },
                Stroke {
                    t: 4.0,
                    d: 22.0,
                    pace: 120.0,
                    spm: 28.0,
                    hr: None,
                    watts: 0.0,
                    raw_t: None,
                    raw_d: None,
                },
            ],
            Sport::Rower,
            true,
        );
        assert_eq!(timeline.median_watts, 0.0);
        assert_eq!(timeline.peak_watts, 0.0);
        assert_eq!(timeline.median_hr, 0.0);
        assert_eq!(timeline.max_hr, 0.0);
        assert_eq!(timeline.median_dps, 11.0);
    }

    #[test]
    fn web_pose_amplitude_is_restrained() {
        // The amplitude is decorative only: 0.94..1.06.
        let pose = fallback_stroke_pose(Sport::Rower, 0.0, 40.0); // intensity 1
        assert!((pose.amplitude - 1.06).abs() < 1e-12);
        let resting = fallback_stroke_pose(Sport::Rower, 0.0, 0.0); // intensity 0
        assert!((resting.amplitude - 0.94).abs() < 1e-12);
    }

    #[test]
    fn reduced_motion_freezes_the_cycle() {
        let pose = fallback_stroke_pose(Sport::Rower, 2.5 * TAU, 30.0);
        let frozen = reduced_motion(&pose);
        assert_eq!(frozen.phase, 0.0);
        assert_eq!(frozen.warped_phase, 0.0);
        assert_eq!(frozen.cycle_frac, 0.0);
        assert!(!frozen.drive);
        assert_eq!(frozen.rate, pose.rate);
    }
}
