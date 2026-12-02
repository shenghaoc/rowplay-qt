// SPDX-License-Identifier: GPL-3.0-or-later
//! The runtime-error gate's step sequence per profile (AGENTS.md, "Gate
//! profiles"). `Main.qml` runs one step per gate tick and asks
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
}

impl GateProfile {
    /// The profile an environment value names; anything unknown is the full
    /// walk (the gate test refuses unknown names before it launches the app).
    #[must_use]
    pub fn parse(value: Option<&str>) -> Self {
        match value {
            Some("quick") => Self::Quick,
            Some("captures") => Self::Captures,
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
        }
    }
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

/// The step after `step`, or `None` when the walk quits.
#[must_use]
pub fn next_step(walk: GateWalk, step: u32) -> Option<u32> {
    let next = step + 1;
    match walk.profile {
        // The quick walk's last step is 231 (the timezone filter's reset).
        GateProfile::Quick if step >= 231 => return None,
        // After the first replay capture (54) the quick walk tears down.
        GateProfile::Quick if (55..84).contains(&next) => return Some(84),
        // Start-up (1), then the workout the replay opens on (50), the route
        // push (52) and the rower (53); the tier the shots are taken at (65).
        GateProfile::Captures if next == 2 => return Some(50),
        GateProfile::Captures if next == 51 => return Some(52),
        GateProfile::Captures if (54..65).contains(&next) => return Some(65),
        GateProfile::Captures if step >= 84 => return None,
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

    use super::{GateProfile, GateWalk, next_step};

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

    /// CI runs the full walk with the phase shots off and the captures
    /// profile in two jobs. Together they must run every step of the full
    /// walk with the phase shots on, the walk that ran in one job before
    /// (AGENTS.md, "Gate profiles"): a step dropped from both fails here.
    #[test]
    fn the_two_ci_walks_cover_the_full_walk_with_phase_shots() {
        let whole = steps(GateProfile::Full, true);
        assert_eq!(whole, &range(1, 84) | &range(200, 246));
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

    #[test]
    fn the_quick_walk_skips_the_replay_after_the_rower() {
        let expected = &(&range(1, 54) | &BTreeSet::from([84])) | &range(200, 231);
        assert_eq!(steps(GateProfile::Quick, false), expected);
        assert_eq!(steps(GateProfile::Quick, true), expected);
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
        for profile in [GateProfile::Full, GateProfile::Quick, GateProfile::Captures] {
            assert_eq!(GateProfile::parse(Some(profile.name())), profile);
        }
        assert_eq!(GateProfile::parse(None), GateProfile::Full);
    }
}
