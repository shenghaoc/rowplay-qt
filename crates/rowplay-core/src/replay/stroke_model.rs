// SPDX-License-Identifier: GPL-3.0-or-later
//! Stroke pose model, independent of the renderer.
//!
//! The renderers use `build_stroke_timeline` and `stroke_pose_at`.

use crate::models::{Sport, Stroke};
use crate::replay::motion::warp_stroke_phase;

const TAU: f64 = std::f64::consts::TAU;

/// One normalised stroke row of the timeline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokeTimelineEntry {
    /// Row index from 0, without anchor rows.
    pub index: usize,
    /// Cycle position at the row start.
    pub start_cycle: f64,
    /// Cycle position at the row end.
    pub end_cycle: f64,
    /// Catch time (s).
    pub start_t: f64,
    /// Finish time (s).
    pub end_t: f64,
    /// Cumulative distance at the catch (m).
    pub start_d: f64,
    /// Cumulative distance at the finish (m).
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

/// Pose state for one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokePose {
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

/// Seconds for each stroke, clamped for the sport. A rate of 0 or NaN is not
/// set.
fn seconds_from_rate(spm: f64, sport: Sport) -> f64 {
    let base = default_rate(sport);
    let (lo, hi) = if sport == Sport::Bike {
        (25.0, 130.0)
    } else {
        (10.0, 60.0)
    };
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
        start_t,
        end_t,
        start_d,
        end_d,
        pace: finite(stroke.pace, 0.0),
        spm: finite(stroke.spm, 0.0),
        hr: stroke.hr,
        watts: finite(stroke.watts, 0.0),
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
    if strokes.is_empty() {
        return StrokeTimeline {
            sport,
            entries: Vec::new(),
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
    let mut start_cycle = 0.0_f64;
    let mut entries: Vec<StrokeTimelineEntry> = Vec::new();
    for stroke in strokes {
        if is_non_advancing_anchor(stroke, start_t, start_d) {
            continue;
        }
        let normalized = normalize_entry(stroke, entries.len(), start_t, start_d, sport);
        let cycle_span = if real {
            1.0
        } else {
            (normalized.end_t - normalized.start_t).max(0.0)
                / seconds_from_rate(normalized.spm, sport)
        };
        let entry = StrokeTimelineEntry {
            start_cycle,
            end_cycle: start_cycle + cycle_span,
            ..normalized
        };
        start_t = entry.end_t;
        start_d = entry.end_d;
        start_cycle = entry.end_cycle;
        entries.push(entry);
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
    let entries = &timeline.entries;
    let row = entries.partition_point(|entry| entry.end_cycle <= at);
    entries
        .get(row)
        .or_else(|| entries.last())
        .map(|entry| (entry.end_d - entry.start_d) / (entry.end_cycle - entry.start_cycle))
        .filter(|meters| meters.is_finite() && *meters > 0.0)
        .unwrap_or_else(|| default_meters(timeline.sport))
}

/// Stroke rate of the row in which the cycle at position `at` starts. A
/// cycle keeps the drive part of that row, as it keeps its distance: the
/// rate of the next split does not turn a recovery back into a drive.
fn cycle_rate(timeline: &StrokeTimeline, at: f64) -> f64 {
    let entries = &timeline.entries;
    let row = entries.partition_point(|entry| entry.end_cycle <= at);
    entries
        .get(row)
        .or_else(|| entries.last())
        .map(|entry| entry.spm)
        .filter(|rate| rate.is_finite() && *rate != 0.0)
        .unwrap_or_else(|| default_rate(timeline.sport))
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
    let entry_progress = entry.map_or(0.0, |e| {
        clamp(
            (t.max(0.0) - e.start_t) / (e.end_t - e.start_t).max(0.05),
            0.0,
            1.0,
        )
    });
    let cycle = if let Some(e) = entry {
        e.start_cycle + (e.end_cycle - e.start_cycle) * entry_progress
    } else {
        t.max(0.0) / seconds_from_rate(rate, sport)
    };
    let phase = cycle * TAU;
    let watts = entry.map_or(0.0, |e| e.watts);
    let intensity_raw = if timeline.peak_watts > 0.0 {
        watts / timeline.peak_watts
    } else {
        rate / 45.0
    };
    let cycle_frac = (((phase / TAU) % 1.0) + 1.0) % 1.0;
    // A cycle keeps the distance of the row in which it starts. Thus a
    // split boundary in a cycle does not move the pose.
    let whole = cycle.max(0.0).floor();
    let stroke_meters = cycle_meters(timeline, whole);
    make_pose(
        whole as usize,
        cycle_frac,
        seconds_from_rate(rate, sport),
        stroke_meters,
        cycle_meters(timeline, whole + 1.0),
        rate,
        watts,
        clamp(intensity_raw, 0.0, 1.0),
        0.0,
        drive_fraction(sport, cycle_rate(timeline, whole)),
        false,
    )
}

/// Samples the pose at replay time `t`.
#[must_use]
pub fn stroke_pose_at(timeline: &StrokeTimeline, t: f64) -> StrokePose {
    if !timeline.real || timeline.entries.is_empty() {
        return synthetic_pose_at(timeline, t);
    }
    let Some(at) = entry_index(&timeline.entries, t.max(0.0)) else {
        return fallback_stroke_pose(timeline.sport, 0.0, 0.0);
    };
    let entry = &timeline.entries[at];

    let seconds = (entry.end_t - entry.start_t).max(0.05);
    let meters = (entry.end_d - entry.start_d).max(0.0);
    let cycle_frac = clamp((t.max(0.0) - entry.start_t) / seconds, 0.0, 0.999_999);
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
    let drive_frac = drive_fraction(timeline.sport, entry.spm);

    let next_meters = timeline
        .entries
        .get(at + 1)
        .map_or(meters, |next| (next.end_d - next.start_d).max(0.0));

    make_pose(
        entry.index,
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
        // Tolerance 1e-9, or 1e-4 m near a boundary.
        assert!((at(0.2).blend_meters - 9.4).abs() < 1e-9);
        assert!((at(2.2).blend_meters - 5.7).abs() < 1e-9);
        // Middle of the recovery: cycle fraction
        // 0.2661875 + 0.5 × 0.7338125 = 0.63309375, t = 1.2661875 s, key
        // 9.4 + (5.7 − 9.4) × 0.5 = 7.55 m.
        let half = at(1.266_187_5);
        assert!((half.blend_meters - 7.55).abs() < 1e-9);
        assert!((half.stroke_meters - 9.4).abs() < 1e-9);
        assert!((at(2.0 - 1e-6).blend_meters - 5.7).abs() < 1e-4);
        // The last stroke keeps its distance.
        assert!((at(5.9).blend_meters - 8.0).abs() < 1e-9);
        let synthetic = fallback_stroke_pose(Sport::Skierg, 4.0, 30.0);
        assert!((synthetic.blend_meters - synthetic.stroke_meters).abs() < 1e-12);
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

    /// A split that ends in a cycle does not change the drive part of that
    /// cycle: 61.35 s at 20 spm are 20.45 cycles, and the next split is at
    /// 40 spm. The cycle stays in its recovery to its end.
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
        let before = stroke_pose_at(&timeline, 61.3);
        assert_eq!(before.index, 20);
        assert!(before.cycle_frac > slow && before.cycle_frac < fast);
        assert!((before.drive_frac - slow).abs() < 1e-12);
        // The same cycle after the boundary: the cycle fraction goes on,
        // and the drive part is that of the first split.
        let mut last = before.cycle_frac;
        let mut between = 0;
        for step in 1..=20 {
            let pose = stroke_pose_at(&timeline, 61.35 + f64::from(step) * 0.01);
            if pose.index != 20 {
                break;
            }
            assert!(pose.cycle_frac > last, "{pose:?}");
            assert!((pose.drive_frac - slow).abs() < 1e-12, "{pose:?}");
            assert!(!pose.drive, "{pose:?}");
            last = pose.cycle_frac;
            between += usize::from(last < fast);
        }
        // With the drive part of the second split, these steps are a drive.
        assert!(between >= 10, "{between}");
        let next = stroke_pose_at(&timeline, 63.0);
        assert!(next.index > 20);
        assert!((next.drive_frac - fast).abs() < 1e-12);
    }

    #[test]
    fn maps_irregular_intervals_to_one_cycle_per_row() {
        let timeline = build_stroke_timeline(
            &[
                stroke(1.8, 10.0, 30.0, 180.0, Some(150.0)),
                stroke(4.4, 24.0, 23.0, 210.0, Some(150.0)),
                stroke(6.1, 36.0, 35.0, 260.0, Some(150.0)),
            ],
            Sport::Rower,
            true,
        );
        let first = stroke_pose_at(&timeline, 0.9);
        let second = stroke_pose_at(&timeline, 2.6);
        let third = stroke_pose_at(&timeline, 5.2);
        assert_eq!(first.index, 0);
        assert!((first.cycle_frac - 0.5).abs() < 0.01);
        assert_eq!(second.index, 1);
        assert!((second.stroke_seconds - 2.6).abs() < 0.01);
        assert_eq!(third.index, 2);
        assert!((third.stroke_seconds - 1.7).abs() < 0.01);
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
        assert_eq!(stroke_pose_at(&timeline, 10.5).index, 2);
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
        assert_eq!(stroke_pose_at(&timeline, 2.0).index, 1);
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
            assert_eq!(stroke_pose_at(&timeline, 1.0).index, 0);
            assert_eq!(stroke_pose_at(&timeline, 2.0).index, 1);
            assert!((stroke_pose_at(&timeline, 2.0).phase - TAU).abs() < 1e-8);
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
        let high = stroke_pose_at(&timeline, 4.0);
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
        let before = stroke_pose_at(&timeline, 3.99);
        let after = stroke_pose_at(&timeline, 4.0);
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
