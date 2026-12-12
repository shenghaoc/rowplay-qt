// SPDX-License-Identifier: GPL-3.0-or-later
//! The race gap between the player and the ghost. A positive gap means that
//! the player is ahead. A distance that is not finite counts as 0.

use crate::models::Stroke;
use crate::replay::engine::{Frame, sample_at};

/// Returns the gap in metres.
#[must_use]
pub fn race_gap_metres(player_d: f64, ghost_d: f64) -> f64 {
    let player = if player_d.is_finite() { player_d } else { 0.0 };
    let ghost = if ghost_d.is_finite() { ghost_d } else { 0.0 };
    player - ghost
}

/// Returns the approximate gap in seconds at the pace of the player. Returns
/// 0 for a pace that is not positive and finite.
#[must_use]
pub fn race_gap_seconds(gap_m: f64, player_pace_per_500m: f64) -> f64 {
    if !gap_m.is_finite() {
        return 0.0;
    }
    if !player_pace_per_500m.is_finite() || player_pace_per_500m <= 0.0 {
        return 0.0;
    }
    let speed_mps = 500.0 / player_pace_per_500m;
    gap_m / speed_mps
}

/// Returns the player finish time minus the ghost finish time, in seconds.
#[must_use]
pub fn finish_delta_sec(player_strokes: &[Stroke], ghost_strokes: &[Stroke]) -> f64 {
    let (Some(player_last), Some(ghost_last)) = (player_strokes.last(), ghost_strokes.last())
    else {
        return 0.0;
    };
    player_last.t - ghost_last.t
}

/// Returns the ghost distance when the player finishes.
#[must_use]
pub fn ghost_dist_at_player_finish(ghost_strokes: &[Stroke], player_time: f64) -> f64 {
    sample_at(ghost_strokes, player_time).d
}

/// Returns the player distance when the ghost finishes.
#[must_use]
pub fn player_dist_at_ghost_finish(player_strokes: &[Stroke], ghost_time: f64) -> f64 {
    sample_at(player_strokes, ghost_time).d
}

/// Returns the time from the first stroke to the last.
#[must_use]
pub fn relative_duration(strokes: &[Stroke]) -> f64 {
    match (strokes.first(), strokes.last()) {
        (Some(first), Some(last)) if first.t.is_finite() && last.t.is_finite() => {
            (last.t - first.t).max(0.0)
        }
        _ => 0.0,
    }
}

/// Converts a time from the first stroke to a stroke timestamp, clamped to
/// `[first.t, last.t]`.
#[must_use]
pub fn absolute_time(elapsed: f64, strokes: &[Stroke]) -> f64 {
    let (Some(first), Some(last)) = (strokes.first(), strokes.last()) else {
        return 0.0;
    };
    if !first.t.is_finite() || !last.t.is_finite() {
        return 0.0;
    }
    let safe_elapsed = if elapsed.is_finite() {
        elapsed.max(0.0)
    } else {
        0.0
    };
    let duration = (last.t - first.t).max(0.0);
    first.t + safe_elapsed.min(duration)
}

/// Returns the ghost frame at the replay time of the player.
#[must_use]
pub fn ghost_frame(elapsed: f64, strokes: &[Stroke]) -> Frame {
    if strokes.is_empty() {
        return Frame::zero(0.0);
    }
    let abs_t = absolute_time(elapsed, strokes);
    sample_at(strokes, abs_t)
}

/// Returns the ghost distance at the replay time of the player.
#[must_use]
pub fn ghost_distance(elapsed: f64, strokes: &[Stroke]) -> f64 {
    ghost_frame(elapsed, strokes).d
}

/// Returns the ghost replay time at the first stroke time of the player plus
/// `player_elapsed`.
///
/// [`ghost_frame`] uses the first stroke time of the ghost. The two agree only if the two workouts
/// start at the same stroke time. The result is not clamped: a seek of a
/// [`crate::replay::engine::ReplayState`] clamps it.
#[must_use]
pub fn ghost_elapsed_at(
    player_elapsed: f64,
    player_strokes: &[Stroke],
    ghost_strokes: &[Stroke],
) -> f64 {
    let first = |strokes: &[Stroke]| {
        strokes
            .first()
            .map(|s| s.t)
            .filter(|t| t.is_finite())
            .unwrap_or(0.0)
    };
    let elapsed = if player_elapsed.is_finite() {
        player_elapsed
    } else {
        0.0
    };
    first(player_strokes) + elapsed - first(ghost_strokes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strokes(times: &[f64], dists: &[f64]) -> Vec<Stroke> {
        times
            .iter()
            .zip(dists)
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

    #[test]
    fn race_gap_metres_signs() {
        assert!((race_gap_metres(250.0, 230.0) - 20.0).abs() < 1e-9);
        assert!((race_gap_metres(210.0, 250.0) - (-40.0)).abs() < 1e-9);
        assert_eq!(race_gap_metres(500.0, 500.0), 0.0);
    }

    #[test]
    fn race_gap_seconds_conversion() {
        assert!((race_gap_seconds(20.0, 120.0) - 4.8).abs() < 1e-9);
        assert_eq!(race_gap_seconds(20.0, 0.0), 0.0);
        assert!((race_gap_seconds(-20.0, 120.0) - (-4.8)).abs() < 1e-9);
    }

    #[test]
    fn finish_delta_sec_signs_and_empties() {
        let player = strokes(&[0.0, 480.0], &[0.0, 2000.0]);
        let ghost = strokes(&[0.0, 495.0], &[0.0, 2000.0]);
        assert!((finish_delta_sec(&player, &ghost) - (-15.0)).abs() < 1e-9);
        let slower_player = strokes(&[0.0, 500.0], &[0.0, 2000.0]);
        let faster_ghost = strokes(&[0.0, 490.0], &[0.0, 2000.0]);
        assert!((finish_delta_sec(&slower_player, &faster_ghost) - 10.0).abs() < 1e-9);
        let s = strokes(&[0.0, 480.0], &[0.0, 2000.0]);
        assert_eq!(finish_delta_sec(&s, &s), 0.0);
        assert_eq!(finish_delta_sec(&[], &[]), 0.0);
        assert_eq!(finish_delta_sec(&s, &[]), 0.0);
    }

    #[test]
    fn ghost_and_player_distance_at_finish() {
        let ghost = strokes(&[0.0, 100.0, 200.0], &[0.0, 500.0, 1000.0]);
        assert!((ghost_dist_at_player_finish(&ghost, 150.0) - 750.0).abs() < 1e-9);
        let short_ghost = strokes(&[0.0, 100.0], &[0.0, 1000.0]);
        assert_eq!(ghost_dist_at_player_finish(&short_ghost, 200.0), 1000.0);
        let player = strokes(&[0.0, 100.0, 200.0], &[0.0, 500.0, 1000.0]);
        assert!((player_dist_at_ghost_finish(&player, 50.0) - 250.0).abs() < 1e-9);
    }

    #[test]
    fn relative_helpers_handle_non_zero_origins() {
        let ghost = strokes(&[5.0, 15.0, 25.0], &[50.0, 150.0, 250.0]);
        assert_eq!(relative_duration(&ghost), 20.0);
        // An elapsed time of 15 gives t = 20, thus d = 200.
        assert!((ghost_distance(15.0, &ghost) - 200.0).abs() < 1e-9);
        assert!((absolute_time(0.0, &ghost) - 5.0).abs() < 1e-9);
        assert!((absolute_time(1e9, &ghost) - 25.0).abs() < 1e-9);
        assert_eq!(relative_duration(&[]), 0.0);
        assert_eq!(absolute_time(10.0, &[]), 0.0);
        let empty = ghost_frame(10.0, &[]);
        assert_eq!(empty.d, 0.0);
    }

    #[test]
    fn ghost_elapsed_at_follows_the_players_absolute_time() {
        // The player starts at 2 s and the ghost at 1 s. At 4 s of the player
        // replay, the web samples at t = 6: 5 s of the ghost replay.
        let player = strokes(&[2.0, 12.0], &[10.0, 110.0]);
        let ghost = strokes(&[1.0, 11.0], &[0.0, 100.0]);
        let elapsed = ghost_elapsed_at(4.0, &player, &ghost);
        assert!((elapsed - 5.0).abs() < 1e-12);
        let web = sample_at(&ghost, 2.0 + 4.0).d;
        assert!((absolute_time(elapsed, &ghost) - 6.0).abs() < 1e-12);
        assert!((sample_at(&ghost, absolute_time(elapsed, &ghost)).d - web).abs() < 1e-12);
        // The Studio sample is 1 s early: 10 m less.
        assert!((web - ghost_distance(4.0, &ghost) - 10.0).abs() < 1e-12);
        let same = strokes(&[2.0, 12.0], &[0.0, 100.0]);
        assert!((ghost_elapsed_at(4.0, &player, &same) - 4.0).abs() < 1e-12);
        // A ghost that starts later gives a negative time.
        let late = strokes(&[5.0, 15.0], &[0.0, 100.0]);
        assert!((ghost_elapsed_at(1.0, &player, &late) - (-2.0)).abs() < 1e-12);
        assert!((ghost_elapsed_at(f64::NAN, &player, &ghost) - 1.0).abs() < 1e-12);
        assert!((ghost_elapsed_at(4.0, &[], &ghost) - 3.0).abs() < 1e-12);
        assert!((ghost_elapsed_at(4.0, &player, &[]) - 6.0).abs() < 1e-12);
    }
}
