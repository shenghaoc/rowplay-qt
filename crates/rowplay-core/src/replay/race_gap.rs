// SPDX-License-Identifier: GPL-3.0-or-later
//! The race gap between the player and the ghost, on the workout clock. A
//! positive gap means that the player is ahead. A distance that is not
//! finite counts as 0.
//!
//! The two athletes share one clock: the workout clock, which is 0 at the
//! start of each workout ([`rowplay_geometry::logged_line`]). Thus the ghost is
//! at its logged distance for the time of the player, with no offset from a
//! first stroke.

use crate::models::Stroke;
use crate::replay::engine::{Frame, sample_at, time_at_distance};
use rowplay_geometry::logged_line;

/// Returns the gap in metres.
#[must_use]
pub fn race_gap_metres(player_d: f64, ghost_d: f64) -> f64 {
    let player = if player_d.is_finite() { player_d } else { 0.0 };
    let ghost = if ghost_d.is_finite() { ghost_d } else { 0.0 };
    player - ghost
}

/// Returns the gap in seconds at the time `t` of the workout clock: the
/// time since the leader was at the logged distance that the trailer has
/// now. It is positive when the player leads.
///
/// `player` and `ghost` are the logged lines on the workout clock
/// ([`logged_line`]). The distances are on these lines. After the end of
/// its line, an athlete stays at its last distance.
///
/// - The two share the clock `t`. A trailer that has finished a shorter
///   workout stays where it is, and the gap grows while the leader goes on.
///   The clock stops when the two have finished, thus the gap holds there.
/// - At one distance, the gap is the time between the two arrivals there:
///   0 for two athletes that go through it together or that rest there
///   together, and the margin at the finish of one target distance.
///
/// When the leader goes by a trailer that stands still, the gap has a
/// step: before, it is the time since the trailer got there.
#[must_use]
pub fn race_gap_seconds(player: &[Stroke], ghost: &[Stroke], t: f64) -> f64 {
    let (Some(player_end), Some(ghost_end)) = (player.last(), ghost.last()) else {
        return 0.0;
    };
    let t = if t.is_finite() { t.max(0.0) } else { 0.0 };
    // The clock stops when the two have finished.
    let t = t.min(player_end.t.max(ghost_end.t));
    let player_d = sample_at(player, t.min(player_end.t)).d;
    let ghost_d = sample_at(ghost, t.min(ghost_end.t)).d;
    let gap = if player_d > ghost_d {
        time_at_distance(player, ghost_d).map_or(0.0, |leader| t - leader)
    } else if player_d < ghost_d {
        time_at_distance(ghost, player_d).map_or(0.0, |leader| leader - t)
    } else {
        match (
            time_at_distance(player, player_d),
            time_at_distance(ghost, ghost_d),
        ) {
            (Some(player_there), Some(ghost_there)) => ghost_there - player_there,
            _ => 0.0,
        }
    };
    if gap.is_finite() { gap } else { 0.0 }
}

/// Returns the logbook time of a workout: the end of its last row on the
/// workout clock.
#[must_use]
pub fn workout_duration(strokes: &[Stroke]) -> f64 {
    match strokes.last() {
        Some(last) if last.t.is_finite() => last.t.max(0.0),
        _ => 0.0,
    }
}

/// Returns the ghost frame at the time `t` of the workout clock.
#[must_use]
pub fn ghost_frame(t: f64, strokes: &[Stroke]) -> Frame {
    if strokes.is_empty() {
        return Frame::zero(0.0);
    }
    let line = logged_line(strokes);
    let end = workout_duration(&line);
    let clock = if t.is_finite() {
        t.clamp(0.0, end)
    } else {
        0.0
    };
    sample_at(&line, clock)
}

/// Returns the ghost distance at the time `t` of the workout clock.
#[must_use]
pub fn ghost_distance(t: f64, strokes: &[Stroke]) -> f64 {
    ghost_frame(t, strokes).d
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

    /// Cases by hand.
    ///
    /// - The leader goes 400 m in 100 s and 600 m in the next 100 s. The
    ///   trailer is at 300 m at 200 s. The leader was there at 75 s: the gap
    ///   is 125 s. The web estimate at the pace of the leader, 700 m at 6
    ///   m/s, is 116.7 s.
    /// - The same with the roles changed is −125 s.
    #[test]
    fn the_gap_is_the_time_since_the_leader_was_there() {
        let leader = logged_line(&strokes(&[100.0, 200.0], &[400.0, 1000.0]));
        let trailer = logged_line(&strokes(&[200.0], &[300.0]));
        assert!((race_gap_seconds(&leader, &trailer, 200.0) - 125.0).abs() < 1e-9);
        assert!((race_gap_seconds(&trailer, &leader, 200.0) + 125.0).abs() < 1e-9);
        // At 100 s the trailer is at 150 m, where the leader was at 37.5 s.
        assert!((race_gap_seconds(&leader, &trailer, 100.0) - 62.5).abs() < 1e-9);
        // At the start the two are level.
        assert_eq!(race_gap_seconds(&leader, &trailer, 0.0), 0.0);
        assert_eq!(race_gap_seconds(&leader, &trailer, -5.0), 0.0);
        assert_eq!(race_gap_seconds(&leader, &[], 5.0), 0.0);
    }

    /// Two athletes that finish 2,000 m at 400 s and 410 s: the gap is 10 s
    /// at the line and holds after it.
    #[test]
    fn the_gap_holds_after_the_two_finish() {
        let fast = logged_line(&strokes(&[200.0, 400.0], &[1000.0, 2000.0]));
        let slow = logged_line(&strokes(&[205.0, 410.0], &[1000.0, 2000.0]));
        for t in [410.0, 413.0, 1e6] {
            assert!(
                (race_gap_seconds(&fast, &slow, t) - 10.0).abs() < 1e-9,
                "{t}"
            );
            assert!(
                (race_gap_seconds(&slow, &fast, t) + 10.0).abs() < 1e-9,
                "{t}"
            );
        }
        // At 405 s the slow one is at 1,000 + 200/205 · 1,000 m. The fast one
        // was there 200/205 · 1,000 / 5 s after 200 s.
        let behind = 200.0 / 205.0 * 1000.0;
        let expected = 405.0 - (200.0 + behind / 5.0);
        assert!((race_gap_seconds(&fast, &slow, 405.0) - expected).abs() < 1e-9);
        assert!((expected - 9.878).abs() < 1e-3);
    }

    /// The player rows 2,000 m in 400 s and the ghost 1,000 m in 150 s. At
    /// 300 s the player is at 1,500 m and leads the ghost, which stays at
    /// 1,000 m, by 500 m. The player was at 1,000 m at 200 s: the gap is
    /// 100 s, and not the −50 s between the two arrivals at 1,000 m. It
    /// grows to 200 s at the finish of the player and holds. With the roles
    /// changed the gap has the other sign.
    #[test]
    fn a_trailer_that_has_finished_a_shorter_workout_is_on_the_shared_clock() {
        let long = logged_line(&strokes(&[400.0], &[2000.0]));
        let short = logged_line(&strokes(&[150.0], &[1000.0]));
        assert!((race_gap_seconds(&long, &short, 300.0) - 100.0).abs() < 1e-9);
        assert!((race_gap_seconds(&short, &long, 300.0) + 100.0).abs() < 1e-9);
        for t in [400.0, 406.0, 1e6] {
            assert!((race_gap_seconds(&long, &short, t) - 200.0).abs() < 1e-9);
        }
        // Before 200 s the ghost leads. At 180 s the player is at 900 m,
        // where the ghost was at 135 s.
        assert!((race_gap_seconds(&long, &short, 180.0) + 45.0).abs() < 1e-9);
        // At 200 s the two are at 1,000 m: the ghost got there 50 s before.
        assert!((race_gap_seconds(&long, &short, 200.0) + 50.0).abs() < 1e-9);
    }

    /// Two athletes with one line that has a rest at 50 m from 10 s to 20 s
    /// are level at each time, in the rest too.
    #[test]
    fn two_athletes_at_rest_at_one_distance_are_level() {
        let line = logged_line(&strokes(&[10.0, 20.0, 30.0], &[50.0, 50.0, 150.0]));
        for t in [0.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 40.0] {
            assert_eq!(race_gap_seconds(&line, &line, t), 0.0, "{t}");
        }
        // A ghost that got to the rest 2 s later is 2 s behind in the rest.
        let later = logged_line(&strokes(&[12.0, 20.0, 30.0], &[50.0, 50.0, 150.0]));
        assert!((race_gap_seconds(&line, &later, 15.0) - 2.0).abs() < 1e-9);
        assert!((race_gap_seconds(&later, &line, 15.0) + 2.0).abs() < 1e-9);
    }

    /// A player with two rows at 2 s, `(2 s, 6 m)` and `(2 s, 10 m)`, is at
    /// 5 m at 1 s on the line of the HUD, and the ghost at 4 m. The player
    /// was at 4 m at 0.8 s on that line: the gap is 0.2 s, with the side of
    /// the metres.
    #[test]
    fn rows_at_one_time_keep_the_side_of_the_gap() {
        let player = logged_line(&strokes(&[2.0, 2.0, 4.0], &[6.0, 10.0, 20.0]));
        let ghost = logged_line(&strokes(&[2.0, 4.0], &[8.0, 16.0]));
        assert!((sample_at(&player, 1.0).d - 5.0).abs() < 1e-12);
        assert!((race_gap_seconds(&player, &ghost, 1.0) - 0.2).abs() < 1e-12);
        assert!((race_gap_seconds(&ghost, &player, 1.0) + 0.2).abs() < 1e-12);
    }

    /// The ghost is on the workout clock: its distance at 15 s is the one of
    /// its log at 15 s, whatever the time of its first row.
    #[test]
    fn the_ghost_is_on_the_workout_clock() {
        let ghost = strokes(&[5.0, 15.0, 25.0], &[50.0, 150.0, 250.0]);
        assert!((ghost_distance(15.0, &ghost) - 150.0).abs() < 1e-9);
        assert!((ghost_distance(2.5, &ghost) - 25.0).abs() < 1e-9);
        assert_eq!(ghost_distance(-1.0, &ghost), 0.0);
        assert_eq!(ghost_distance(1e9, &ghost), 250.0);
        assert_eq!(workout_duration(&ghost), 25.0);
        assert_eq!(workout_duration(&[]), 0.0);
        assert_eq!(ghost_frame(10.0, &[]).d, 0.0);
    }
}
