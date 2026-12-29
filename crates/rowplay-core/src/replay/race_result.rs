// SPDX-License-Identifier: GPL-3.0-or-later
//! The outcome of a completed race. On the distance axis, the finish time is
//! the first interpolated time at which the trace crosses the target
//! distance. A comparison of the last samples is not correct for a sparse
//! trace.
//!
//! The times are on the workout clock, from the start of each workout
//! ([`rowplay_geometry::logged_line`]), not from the first stroke.

use crate::models::{Stroke, Workout};
use crate::replay::comparability::{ComparabilityAxis, classify_axis};
use crate::replay::engine::sample_at;
use rowplay_geometry::logged_line;

/// The outcome of a completed race.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaceOutcome {
    /// The player is first.
    PlayerWon,
    /// The rival is first.
    RivalWon,
    /// The difference is in the tie tolerance.
    Tie,
}

/// The result of a race. Each number is finite and not negative.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RaceResult {
    /// The winner.
    pub outcome: RaceOutcome,
    /// The axis that decides the race.
    pub axis: ComparabilityAxis,
    /// In seconds. Distance axis only.
    pub time_margin: Option<f64>,
    /// In metres.
    pub distance_margin: Option<f64>,
    /// True if the rival did not get to the target distance.
    pub rival_did_not_finish: bool,
    /// On the workout clock.
    pub player_finish_time: Option<f64>,
    /// On the workout clock.
    pub rival_finish_time: Option<f64>,
    /// At the decision time.
    pub player_distance: Option<f64>,
    /// At the decision time.
    pub rival_distance: Option<f64>,
}

fn sanitized_non_negative(value: Option<f64>) -> Option<f64> {
    match value {
        Some(v) if v.is_finite() && v >= 0.0 => Some(v),
        _ => None,
    }
}

/// The tie tolerance on the distance axis, in seconds.
pub(crate) const DISTANCE_TIME_TIE_TOLERANCE: f64 = 0.05;
/// The tie tolerance on the time axis, in metres.
pub(crate) const TIME_DISTANCE_TIE_TOLERANCE: f64 = 0.5;

/// Returns the race result, or `None` if a trace has fewer than two strokes
/// or the player does not finish.
#[must_use]
pub fn race_result(
    player_strokes: &[Stroke],
    rival_strokes: &[Stroke],
    workout: &Workout,
) -> Option<RaceResult> {
    let (player_strokes, rival_strokes) = (logged_line(player_strokes), logged_line(rival_strokes));
    let (player_strokes, rival_strokes) = (player_strokes.as_slice(), rival_strokes.as_slice());
    if player_strokes.len() < 2 || rival_strokes.len() < 2 {
        return None;
    }
    match classify_axis(workout.workout_type.as_deref()) {
        ComparabilityAxis::Distance => {
            distance_axis_result(player_strokes, rival_strokes, workout.distance)
        }
        ComparabilityAxis::Time => time_axis_result(player_strokes, rival_strokes, workout.time),
    }
}

/// Returns the first time, from the first sample of the trace, at which the
/// trace crosses `target_distance`, by linear interpolation. Returns `None`
/// if the trace does not get to the target. [`race_result`] gives a trace on
/// the workout clock, whose first sample is at 0 s.
///
/// The line is that of [`sample_at`]: rows at one time are one sample, the
/// last of them. Thus the distance of [`distance_at_relative_time`] at the
/// crossing is the target.
#[must_use]
pub(crate) fn time_crossing_target(strokes: &[Stroke], target_distance: f64) -> Option<f64> {
    if !target_distance.is_finite() || target_distance <= 0.0 || strokes.len() < 2 {
        return None;
    }
    let origin_t = strokes[0].t;
    if !origin_t.is_finite() {
        return None;
    }

    if strokes[0].d.is_finite() && strokes[0].d >= target_distance {
        return Some(0.0);
    }

    let mut before = 0;
    for i in 1..strokes.len() {
        // Of the rows at one time the last one is the sample.
        if strokes
            .get(i + 1)
            .is_some_and(|next| next.t == strokes[i].t)
        {
            continue;
        }
        let prev = &strokes[before];
        let curr = &strokes[i];
        before = i;
        if !prev.t.is_finite() || !curr.t.is_finite() || !prev.d.is_finite() || !curr.d.is_finite()
        {
            continue;
        }
        // Ignore a segment in which the time decreases.
        if curr.t < prev.t {
            continue;
        }
        if prev.d < target_distance && curr.d >= target_distance {
            let delta = curr.d - prev.d;
            if !(delta.is_finite() && delta > 0.0) {
                continue;
            }
            let frac = ((target_distance - prev.d) / delta).clamp(0.0, 1.0);
            let absolute = prev.t + frac * (curr.t - prev.t);
            if !absolute.is_finite() {
                continue;
            }
            let relative = absolute - origin_t;
            if relative.is_finite() && relative >= 0.0 {
                return Some(relative);
            }
            return None;
        }
    }
    None
}

/// Returns the distance at a time from the first sample of the trace,
/// clamped to the trace.
#[must_use]
pub(crate) fn distance_at_relative_time(strokes: &[Stroke], relative_time: f64) -> f64 {
    let (Some(first), Some(last)) = (strokes.first(), strokes.last()) else {
        return 0.0;
    };
    if !first.t.is_finite() || !last.t.is_finite() {
        return 0.0;
    }
    let safe_elapsed = if relative_time.is_finite() {
        relative_time.max(0.0)
    } else {
        0.0
    };
    let absolute = first.t + safe_elapsed.min((last.t - first.t).max(0.0));
    let d = sample_at(strokes, absolute).d;
    if d.is_finite() && d >= 0.0 { d } else { 0.0 }
}

fn distance_axis_result(
    player_strokes: &[Stroke],
    rival_strokes: &[Stroke],
    target_distance: f64,
) -> Option<RaceResult> {
    if !target_distance.is_finite() || target_distance <= 0.0 {
        return None;
    }
    let player_finish = time_crossing_target(player_strokes, target_distance)?;
    let Some(rival_finish) = time_crossing_target(rival_strokes, target_distance) else {
        let rival_dist = distance_at_relative_time(rival_strokes, player_finish);
        return Some(RaceResult {
            outcome: RaceOutcome::PlayerWon,
            axis: ComparabilityAxis::Distance,
            time_margin: None,
            distance_margin: sanitized_non_negative(Some(target_distance - rival_dist.max(0.0))),
            rival_did_not_finish: true,
            player_finish_time: Some(player_finish),
            rival_finish_time: None,
            player_distance: Some(target_distance),
            rival_distance: Some(rival_dist),
        });
    };

    let delta = player_finish - rival_finish;
    let abs_delta = delta.abs();

    if abs_delta <= DISTANCE_TIME_TIE_TOLERANCE {
        return Some(RaceResult {
            outcome: RaceOutcome::Tie,
            axis: ComparabilityAxis::Distance,
            time_margin: Some(0.0),
            distance_margin: Some(0.0),
            rival_did_not_finish: false,
            player_finish_time: Some(player_finish),
            rival_finish_time: Some(rival_finish),
            player_distance: Some(target_distance),
            rival_distance: Some(target_distance),
        });
    }

    if delta < 0.0 {
        let rival_at_player_finish = distance_at_relative_time(rival_strokes, player_finish);
        Some(RaceResult {
            outcome: RaceOutcome::PlayerWon,
            axis: ComparabilityAxis::Distance,
            time_margin: Some(abs_delta),
            distance_margin: sanitized_non_negative(Some(
                target_distance - rival_at_player_finish.max(0.0),
            )),
            rival_did_not_finish: false,
            player_finish_time: Some(player_finish),
            rival_finish_time: Some(rival_finish),
            player_distance: Some(target_distance),
            rival_distance: Some(rival_at_player_finish),
        })
    } else {
        let player_at_rival_finish = distance_at_relative_time(player_strokes, rival_finish);
        Some(RaceResult {
            outcome: RaceOutcome::RivalWon,
            axis: ComparabilityAxis::Distance,
            time_margin: Some(abs_delta),
            distance_margin: sanitized_non_negative(Some(
                target_distance - player_at_rival_finish.max(0.0),
            )),
            rival_did_not_finish: false,
            player_finish_time: Some(player_finish),
            rival_finish_time: Some(rival_finish),
            player_distance: Some(player_at_rival_finish),
            rival_distance: Some(target_distance),
        })
    }
}

fn time_axis_result(
    player_strokes: &[Stroke],
    rival_strokes: &[Stroke],
    target_duration: f64,
) -> Option<RaceResult> {
    if !target_duration.is_finite() || target_duration <= 0.0 {
        return None;
    }
    if player_strokes.len() < 2 || rival_strokes.len() < 2 {
        return None;
    }
    let player_dist = distance_at_relative_time(player_strokes, target_duration);
    let rival_dist = distance_at_relative_time(rival_strokes, target_duration);
    let delta = player_dist - rival_dist;
    let abs_delta = delta.abs();

    if abs_delta <= TIME_DISTANCE_TIE_TOLERANCE {
        return Some(RaceResult {
            outcome: RaceOutcome::Tie,
            axis: ComparabilityAxis::Time,
            time_margin: None,
            distance_margin: Some(0.0),
            rival_did_not_finish: false,
            player_finish_time: Some(target_duration),
            rival_finish_time: Some(target_duration),
            player_distance: Some(player_dist),
            rival_distance: Some(rival_dist),
        });
    }

    Some(RaceResult {
        outcome: if delta > 0.0 {
            RaceOutcome::PlayerWon
        } else {
            RaceOutcome::RivalWon
        },
        axis: ComparabilityAxis::Time,
        time_margin: None,
        distance_margin: Some(abs_delta),
        rival_did_not_finish: false,
        player_finish_time: Some(target_duration),
        rival_finish_time: Some(target_duration),
        player_distance: Some(player_dist),
        rival_distance: Some(rival_dist),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Sport;

    fn strokes(pairs: &[(f64, f64)]) -> Vec<Stroke> {
        pairs
            .iter()
            .map(|(t, d)| Stroke {
                t: *t,
                d: *d,
                pace: 120.0,
                spm: 28.0,
                hr: None,
                watts: 200.0,
                raw_t: None,
                raw_d: None,
            })
            .collect()
    }

    /// Rows at one time are one sample, the last of them, for the crossing
    /// as for the distance at a time: the trace is at 8 m at 1.6 s, and the
    /// distance there is 8 m.
    #[test]
    fn the_crossing_is_on_the_line_of_the_distance() {
        let trace = strokes(&[(0.0, 0.0), (2.0, 6.0), (2.0, 10.0), (4.0, 20.0)]);
        for (target, time) in [(4.0, 0.8), (8.0, 1.6), (10.0, 2.0), (15.0, 3.0)] {
            let at = time_crossing_target(&trace, target).expect("a crossing");
            assert!((at - time).abs() < 1e-12, "{target}: {at}");
            assert!((distance_at_relative_time(&trace, at) - target).abs() < 1e-12);
        }
        // The loser at the finish of the winner is behind the target by the
        // margin, and not past it: the winner finishes 8 m at 1.5 s, where
        // this trace is at 7.5 m.
        let winner = strokes(&[(0.0, 0.0), (1.5, 8.0), (3.0, 16.0)]);
        let result = race_result(
            &winner,
            &trace,
            &workout(8.0, 1.5, Some("FixedDistanceSplits")),
        )
        .expect("a result");
        assert_eq!(result.outcome, RaceOutcome::PlayerWon);
        assert!((result.time_margin.expect("a margin") - 0.1).abs() < 1e-12);
        assert!((result.distance_margin.expect("a margin") - 0.5).abs() < 1e-12);
    }

    fn workout(distance: f64, time: f64, workout_type: Option<&str>) -> Workout {
        let mut w = Workout::new(
            1,
            "2026-01-01 00:00:00",
            Sport::Rower,
            distance,
            time,
            120.0,
        );
        w.workout_type = workout_type.map(String::from);
        w
    }

    #[test]
    fn crossing_interpolates_between_samples() {
        let trace = strokes(&[(0.0, 0.0), (480.0, 2000.0)]);
        assert!((time_crossing_target(&trace, 1000.0).unwrap_or(-1.0) - 240.0).abs() < 1e-3);
        assert_eq!(time_crossing_target(&trace, -5.0), None);
        let at_start = strokes(&[(0.0, 500.0), (10.0, 600.0)]);
        assert_eq!(time_crossing_target(&at_start, 400.0), Some(0.0));
        let short = strokes(&[(0.0, 0.0), (240.0, 1000.0)]);
        assert_eq!(time_crossing_target(&short, 2000.0), None);
        assert_eq!(time_crossing_target(&trace, f64::NAN), None);
    }

    #[test]
    fn crossing_uses_relative_time_from_non_zero_origins() {
        let trace = strokes(&[(1000.0, 0.0), (1100.0, 500.0)]);
        assert!((time_crossing_target(&trace, 500.0).unwrap_or(-1.0) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn distance_axis_player_and_rival_wins() {
        let player = strokes(&[(0.0, 0.0), (480.0, 2000.0)]);
        let rival = strokes(&[(0.0, 0.0), (520.0, 2000.0)]);
        let result = race_result(&player, &rival, &workout(2000.0, 480.0, None)).unwrap();
        assert_eq!(result.outcome, RaceOutcome::PlayerWon);
        assert!((result.time_margin.unwrap() - 40.0).abs() < 1e-9);
        assert!(!result.rival_did_not_finish);

        let rival_won = race_result(&rival, &player, &workout(2000.0, 520.0, None)).unwrap();
        assert_eq!(rival_won.outcome, RaceOutcome::RivalWon);
        assert!((rival_won.time_margin.unwrap() - 40.0).abs() < 1e-9);
    }

    #[test]
    fn distance_axis_tie_within_tolerance() {
        let player = strokes(&[(0.0, 0.0), (240.02, 1000.0)]);
        let rival = strokes(&[(0.0, 0.0), (240.0, 1000.0)]);
        let result = race_result(&player, &rival, &workout(1000.0, 240.0, None)).unwrap();
        assert_eq!(result.outcome, RaceOutcome::Tie);
        assert_eq!(result.time_margin, Some(0.0));
    }

    #[test]
    fn sparse_traces_interpolate_the_finish() {
        let player = strokes(&[(0.0, 0.0), (480.0, 2000.0)]);
        let rival = strokes(&[(0.0, 0.0), (600.0, 2000.0)]);
        let result = race_result(&player, &rival, &workout(1000.0, 480.0, None)).unwrap();
        assert_eq!(result.outcome, RaceOutcome::PlayerWon);
        assert!((result.player_finish_time.unwrap() - 240.0).abs() < 0.05);
        assert!((result.rival_finish_time.unwrap() - 300.0).abs() < 0.05);
        assert!((result.time_margin.unwrap() - 60.0).abs() < 0.05);
    }

    #[test]
    fn rival_dnf_reports_shortfall() {
        let player = strokes(&[(0.0, 0.0), (480.0, 2000.0)]);
        let rival = strokes(&[(0.0, 0.0), (240.0, 1000.0)]);
        let result = race_result(&player, &rival, &workout(2000.0, 480.0, None)).unwrap();
        assert_eq!(result.outcome, RaceOutcome::PlayerWon);
        assert!(result.rival_did_not_finish);
        assert!((result.distance_margin.unwrap() - 1000.0).abs() < 0.5);
    }

    #[test]
    fn player_dnf_yields_no_result() {
        let player = strokes(&[(0.0, 0.0), (240.0, 1000.0)]);
        let rival = strokes(&[(0.0, 0.0), (480.0, 2000.0)]);
        assert!(race_result(&player, &rival, &workout(2000.0, 480.0, None)).is_none());
        let one = strokes(&[(0.0, 0.0)]);
        assert!(race_result(&one, &rival, &workout(2000.0, 480.0, None)).is_none());
        assert!(race_result(&rival, &rival, &workout(f64::NAN, 480.0, None)).is_none());
    }

    #[test]
    fn time_axis_compares_distances_at_target_duration() {
        let player = strokes(&[(0.0, 0.0), (300.0, 1500.0)]);
        let rival = strokes(&[(0.0, 0.0), (300.0, 1250.0)]);
        let result = race_result(
            &player,
            &rival,
            &workout(1500.0, 300.0, Some("FixedTimeIntervals")),
        )
        .unwrap();
        assert_eq!(result.outcome, RaceOutcome::PlayerWon);
        assert_eq!(result.time_margin, None);
        assert!((result.distance_margin.unwrap() - 250.0).abs() < 0.5);

        let rival_ahead =
            race_result(&rival, &player, &workout(1250.0, 300.0, Some("JustRow"))).unwrap();
        assert_eq!(rival_ahead.outcome, RaceOutcome::RivalWon);

        let a = strokes(&[(0.0, 0.0), (180.0, 750.2)]);
        let b = strokes(&[(0.0, 0.0), (180.0, 750.0)]);
        let tie = race_result(&a, &b, &workout(750.2, 180.0, Some("FixedTimeIntervals"))).unwrap();
        assert_eq!(tie.outcome, RaceOutcome::Tie);
    }
}
