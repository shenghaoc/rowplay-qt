// SPDX-License-Identifier: GPL-3.0-or-later
//! The runtime-error gate's step sequence per profile (CONTRIBUTING.md,
//! "Gate profiles"). `Main.qml` runs one step per gate tick and asks
//! [`next_step`] which step comes next, so the jumps that make a profile
//! live here, in one pure function a unit test can enumerate, and not as
//! scattered assignments in the walk.
//!
//! Steps that a step itself repeats (the step-529 strip's loop, 78 → 77) and
//! the bench steps' own sequence stay in `Main.qml`: they are content, the
//! same in every profile.

/// Which walk the gate runs (`ROWPLAY_GATE_PROFILE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateProfile {
    /// The whole walk (the default).
    Full,
    /// The shell, the languages, the member check, the syncs and one replay
    /// load, then the closing steps from 200 on.
    Quick,
    /// Only what the phase shots, their close-ups and the step-529 strip
    /// need: start-up, the route to the replay, the rower load, the tier the
    /// shots are taken at, steps 66–83 and the teardown. CI runs it beside a
    /// `full` walk with the phase shots off; together they are the full walk
    /// with the phase shots on.
    Captures,
    /// The replay-entry measurement (issue #67): start-up, then for each
    /// workout of [`entry_workouts`] select it,
    /// press Replay, hold for the route's first frames and close it. Read
    /// with `ROWPLAY_REPLAY_TRACE`; it asserts nothing, so the gate test
    /// does not run it.
    Entry,
}

impl GateProfile {
    /// The profile an environment value names; anything unknown is the full
    /// walk (the gate test refuses unknown names before it launches the app).
    #[must_use]
    pub fn parse(value: Option<&str>) -> Self {
        match value {
            Some("quick") => Self::Quick,
            Some("captures") => Self::Captures,
            Some("entry") => Self::Entry,
            _ => Self::Full,
        }
    }

    /// The name the walk logs (`gate profile: …`).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Quick => "quick",
            Self::Captures => "captures",
            Self::Entry => "entry",
        }
    }
}

/// The demo workout the entry walk opens for a sport name: the gate's own
/// rower (1001), SkiErg (1003) and BikeErg (1004) workouts.
fn entry_workout(sport: &str) -> Option<i32> {
    match sport {
        "row" => Some(1001),
        "ski" => Some(1003),
        "bike" => Some(1004),
        _ => None,
    }
}

/// The workouts the entry walk opens, in order, from `ROWPLAY_GATE_ENTRY`'s
/// comma-separated sport names (`row`, `ski`, `bike`). The default enters
/// each sport once and the rower again, which then has every cache of the
/// process warm. Unknown names are skipped (the tool checks them first).
#[must_use]
pub fn entry_workouts(value: Option<&str>) -> Vec<i32> {
    value
        .unwrap_or("row,ski,bike,row")
        .split(',')
        .filter_map(|name| entry_workout(name.trim()))
        .collect()
}

/// The walk's switches that change its sequence.
#[derive(Clone, Copy, Debug)]
pub struct GateWalk {
    pub profile: GateProfile,
    /// `ROWPLAY_PHASE_SHOTS`: steps 66–83 (phase shots and the strip).
    pub phase_shots: bool,
    /// `ROWPLAY_REPLAY_BENCH`: the bench from step 85.
    pub bench: bool,
}

/// The water walk (Blender Phase 7): the rower and a rival played into the
/// drive and paused for `water-row-middrive`, the check that the paused
/// replay then stops presenting frames, and the capture's twin without the
/// particles; then the skier, paused just after a pole plant for
/// `water-ski-plant`. It follows the tier cycle (65) in the full walk, and
/// the walk rejoins its sequence at 66.
pub const WATER_STEPS: std::ops::RangeInclusive<u32> = 110..=114;

/// Step numbers that have no step in `Main.qml`, as first and last of each
/// run: the walk passes over them. A check of one screen's logic is a QML
/// test, not a gate step (CONTRIBUTING.md, "QML component tests").
pub const NO_STEP: &[(u32, u32)] = &[(14, 21), (24, 43), (46, 46), (230, 231)];

/// Whether `Main.qml` has no step numbered `number`.
fn has_no_step(number: u32) -> bool {
    NO_STEP
        .iter()
        .any(|&(first, last)| (first..=last).contains(&number))
}

/// The step after `step`, or `None` when the walk quits.
#[must_use]
pub fn next_step(walk: GateWalk, step: u32) -> Option<u32> {
    let mut next = sequence_step(walk, step)?;
    while has_no_step(next) {
        next = sequence_step(walk, next)?;
    }
    Some(next)
}

/// The number after `step` in the profile's sequence, a number in
/// [`NO_STEP`] included.
fn sequence_step(walk: GateWalk, step: u32) -> Option<u32> {
    if walk.profile == GateProfile::Full && step == 65 {
        return Some(*WATER_STEPS.start());
    }
    let next = if step == *WATER_STEPS.end() {
        66
    } else {
        step + 1
    };
    match walk.profile {
        // The quick walk's last step is 229 (the width classes at full width).
        GateProfile::Quick if step >= 229 => return None,
        // After the first replay capture (54) the quick walk tears down.
        GateProfile::Quick if (55..84).contains(&next) => return Some(84),
        // Start-up (1), then the workout the replay opens on (50), the route
        // push (52) and the rower (53); the tier the shots are taken at (65).
        GateProfile::Captures if next == 2 => return Some(50),
        GateProfile::Captures if next == 51 => return Some(52),
        GateProfile::Captures if (54..65).contains(&next) => return Some(65),
        GateProfile::Captures if step >= 84 => return None,
        // Start-up, then select (300), press (301) and close (302); 302
        // returns to 299 while workouts remain, as the strip's 78 does to 77.
        GateProfile::Entry => {
            return match step {
                1 | 299 => Some(300),
                300 | 301 => Some(next),
                _ => None,
            };
        }
        _ => {}
    }
    if !walk.phase_shots && (66..84).contains(&next) {
        return Some(84);
    }
    if next == 85 && !walk.bench {
        return Some(200);
    }
    // The full walk's last step is 246 (the compact gap's teardown).
    if next > 246 {
        return None;
    }
    Some(next)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{GateProfile, GateWalk, NO_STEP, entry_workouts, has_no_step, next_step};

    fn steps(profile: GateProfile, phase_shots: bool) -> BTreeSet<u32> {
        let walk = GateWalk {
            profile,
            phase_shots,
            bench: false,
        };
        let mut visited = BTreeSet::new();
        let mut step = Some(1);
        while let Some(current) = step {
            assert!(visited.insert(current), "step {current} visited twice");
            step = next_step(walk, current);
        }
        visited
    }

    fn range(from: u32, to: u32) -> BTreeSet<u32> {
        (from..=to).collect()
    }

    /// `numbers` without the numbers that have no step.
    fn with_steps(numbers: BTreeSet<u32>) -> BTreeSet<u32> {
        numbers
            .into_iter()
            .filter(|&number| !has_no_step(number))
            .collect()
    }

    /// CI runs the full walk with the phase shots off and the captures
    /// profile in two jobs. Together they must run every step of the full
    /// walk with the phase shots on, the walk that ran in one job before
    /// (CONTRIBUTING.md, "Gate profiles"): a step dropped from both fails here.
    #[test]
    fn the_two_ci_walks_cover_the_full_walk_with_phase_shots() {
        let whole = steps(GateProfile::Full, true);
        assert_eq!(
            whole,
            with_steps(&(&range(1, 84) | &range(110, 114)) | &range(200, 246))
        );
        let split = &steps(GateProfile::Full, false) | &steps(GateProfile::Captures, true);
        assert_eq!(
            split,
            whole,
            "steps missing from both CI walks: {:?}",
            whole.difference(&split).collect::<Vec<_>>()
        );
    }

    /// The captures profile keeps what the shots depend on: the route push
    /// (52) and the rower (53) before the shots, and step 65, which sets
    /// the tier (Medium) every phase shot is taken at.
    #[test]
    fn the_captures_walk_is_start_up_the_replay_and_the_shots() {
        let expected = &BTreeSet::from([1, 50, 52, 53]) | &range(65, 84);
        assert_eq!(steps(GateProfile::Captures, true), expected);
    }

    /// The water walk runs in the full walk only, after the tier cycle and
    /// before the phase shots or the teardown.
    #[test]
    fn the_water_walk_follows_the_tier_cycle_in_the_full_walk() {
        let walk = GateWalk {
            profile: GateProfile::Full,
            phase_shots: false,
            bench: false,
        };
        assert_eq!(next_step(walk, 65), Some(110));
        assert_eq!(next_step(walk, 113), Some(114));
        assert_eq!(next_step(walk, 114), Some(84));
        let shots = GateWalk {
            phase_shots: true,
            ..walk
        };
        assert_eq!(next_step(shots, 114), Some(66));
        assert!(!steps(GateProfile::Captures, true).contains(&110));
        assert!(!steps(GateProfile::Quick, false).contains(&110));
    }

    #[test]
    fn the_quick_walk_skips_the_replay_after_the_rower() {
        let expected = with_steps(&(&range(1, 54) | &BTreeSet::from([84])) | &range(200, 229));
        assert_eq!(steps(GateProfile::Quick, false), expected);
        assert_eq!(steps(GateProfile::Quick, true), expected);
    }

    /// No profile visits a number that has no step.
    #[test]
    fn no_profile_visits_a_number_without_a_step() {
        for profile in [GateProfile::Full, GateProfile::Quick, GateProfile::Captures] {
            for phase_shots in [false, true] {
                let visited = steps(profile, phase_shots);
                for &(first, last) in NO_STEP {
                    assert!(
                        (first..=last).all(|number| !visited.contains(&number)),
                        "{profile:?} visits a number of {first}-{last}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_entry_walk_is_start_up_and_the_press_cycle() {
        assert_eq!(
            steps(GateProfile::Entry, false),
            BTreeSet::from([1, 300, 301, 302])
        );
        let walk = GateWalk {
            profile: GateProfile::Entry,
            phase_shots: false,
            bench: false,
        };
        assert_eq!(next_step(walk, 299), Some(300));
    }

    #[test]
    fn entry_workouts_name_the_gate_demo_workouts() {
        assert_eq!(entry_workouts(None), [1001, 1003, 1004, 1001]);
        assert_eq!(entry_workouts(Some("bike")), [1004]);
        assert_eq!(entry_workouts(Some(" ski , nope,row")), [1003, 1001]);
        assert!(entry_workouts(Some("")).is_empty());
    }

    #[test]
    fn the_bench_follows_the_teardown() {
        let walk = GateWalk {
            profile: GateProfile::Full,
            phase_shots: false,
            bench: true,
        };
        assert_eq!(next_step(walk, 84), Some(85));
        assert_eq!(
            next_step(
                GateWalk {
                    bench: false,
                    ..walk
                },
                84
            ),
            Some(200)
        );
    }

    #[test]
    fn profile_names_round_trip() {
        for profile in [
            GateProfile::Full,
            GateProfile::Quick,
            GateProfile::Captures,
            GateProfile::Entry,
        ] {
            assert_eq!(GateProfile::parse(Some(profile.name())), profile);
        }
        assert_eq!(GateProfile::parse(None), GateProfile::Full);
    }
}
