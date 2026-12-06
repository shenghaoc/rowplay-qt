// SPDX-License-Identifier: GPL-3.0-or-later
//! The web's course loop and sport motion profiles (Phase 5b spec R3.4;
//! `renderer3d.ts` `placeAvatar`, `SPORT_PROFILES`; `renderer3dAvatarKit.ts`
//! `COURSE_LOOP_METERS`).
//!
//! The live athlete rides a circle whose circumference is one kilometre:
//! `a = metres / 1000 · 2π`, position `(r·sin a, 0, r·cos a)`, unit tangent
//! `(cos a, −sin a)`. The rig yaws to the tangent — rowing shells travel
//! bow-first while the rower faces the stern, so the row rig turns a further
//! π. The profile accents (bob, surge, roll) come straight from the motion
//! graph's accent channels scaled by the sport's amplitudes; the shell's roll
//! is steadied while its blades are buried. Venue geometry is Phase 6; this is
//! pure motion.

use rowplay_core::models::Sport;
use rowplay_core::replay::motion_graph::ReplayMotionGraph;

/// One lap of the visual loop, metres (web `COURSE_LOOP_METERS`).
pub const COURSE_LOOP_METERS: f64 = 1000.0;
/// Radius of the live lane, metres (web `CourseRenderer3D.loopRadius`).
pub const LIVE_LOOP_RADIUS: f64 = 30.0;
/// Radius of the comparison lane, metres (web `ghostRadius`; Phase 5c).
pub const GHOST_LOOP_RADIUS: f64 = 26.0;

/// The per-sport accent amplitudes of the web's `SPORT_PROFILES`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SportProfile {
    /// Vertical bob amplitude, metres, applied to the accent channel.
    pub bob_amp: f64,
    /// Longitudinal surge amplitude, metres.
    pub surge_amp: f64,
    /// Whether the rig rolls (the shell rocks; skis and bikes do not).
    pub roll: bool,
}

/// The web's `SPORT_PROFILES` accents per sport.
#[must_use]
pub fn profile(sport: Sport) -> SportProfile {
    match sport {
        Sport::Rower => SportProfile {
            bob_amp: 0.13,
            surge_amp: 0.48,
            roll: true,
        },
        Sport::Skierg => SportProfile {
            bob_amp: 0.08,
            surge_amp: 1.45,
            roll: false,
        },
        Sport::Bike => SportProfile {
            bob_amp: 0.03,
            surge_amp: 0.0,
            roll: false,
        },
    }
}

/// Where the rig root sits on the loop and which way it faces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// World x, metres.
    pub x: f64,
    /// World z, metres.
    pub z: f64,
    /// Unit tangent x (direction of increasing distance).
    pub tx: f64,
    /// Unit tangent z.
    pub tz: f64,
    /// Rig yaw about +Y, radians (`atan2(tx, tz)`, plus π for the row shell).
    pub yaw: f64,
}

/// Place the rig root `metres` along the loop of `radius` (web `placeAvatar`).
///
/// Non-finite distances place the rig at the start line.
#[must_use]
pub fn place(sport: Sport, metres: f64, radius: f64) -> Placement {
    let metres = if metres.is_finite() { metres } else { 0.0 };
    let a = metres / COURSE_LOOP_METERS * std::f64::consts::TAU;
    let (sin, cos) = a.sin_cos();
    let tx = cos;
    let tz = -sin;
    let mut yaw = tx.atan2(tz);
    if sport == Sport::Rower {
        yaw += std::f64::consts::PI;
    }
    Placement {
        x: radius * sin,
        z: radius * cos,
        tx,
        tz,
        yaw,
    }
}

/// The rig's per-frame accents (web `placeAvatar`: bob, surge, roll).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Accents {
    /// Vertical offset of the rig group, metres.
    pub bob: f64,
    /// Longitudinal offset of the rig group, metres (the shell checks at the
    /// catch and runs out through the drive; negative along the rower's
    /// local z, positive for the other sports).
    pub surge: f64,
    /// Roll about the rig's local z, radians.
    pub roll: f64,
}

/// How much of the hull roll the buried blades take out (web
/// `renderer3dRowAvatar.ts`: `rollDamp = 1 − 0.8 · bladeWater`). Two spoons
/// locked in the water steady a scull like outriggers; left undamped, the
/// roll swings the long oars far enough to sink one blade and lift the other
/// through the drive (issue #186).
pub const BURIED_BLADE_ROLL_DAMPING: f64 = 0.8;

/// The motion-graph channel values the accents are built from.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AccentCues {
    /// Vertical cue: the rower's `accents.vertical`, the skier's
    /// `accents.rebound`, zero for the bike.
    pub vertical: f64,
    /// The `accents.surge` channel (zero for the bike).
    pub surge: f64,
    /// How deep the blades are in the water, 0 (clear) to 1 (buried): the
    /// rower's `contacts.bladeWater`, zero for the sports without blades.
    pub blade_water: f64,
}

impl AccentCues {
    /// The cues one sampled motion graph supplies (what each web avatar's
    /// `animate` returns to `placeAvatar`).
    #[must_use]
    pub fn from_graph(graph: &ReplayMotionGraph) -> Self {
        match graph {
            ReplayMotionGraph::Rower(graph) => Self {
                vertical: graph.accents.vertical.value,
                surge: graph.accents.surge.value,
                blade_water: graph.contacts.blade_water.value,
            },
            ReplayMotionGraph::Skierg(graph) => Self {
                vertical: graph.accents.rebound.value,
                surge: graph.accents.surge.value,
                blade_water: 0.0,
            },
            ReplayMotionGraph::Bike(_) => Self::default(),
        }
    }
}

/// Compose the accents (web `placeAvatar` lines 2574–2588).
///
/// `anim_phase` is the renderer's free-running clock (advanced by
/// [`advance_anim_phase`]) and `cadence` the current stroke rate; reduce
/// motion zeroes everything. The roll, a slow ambient rock plus a check with
/// the surge, loses [`BURIED_BLADE_ROLL_DAMPING`] of itself in proportion to
/// how deep the blades are.
#[must_use]
pub fn accents(
    sport: Sport,
    cues: AccentCues,
    anim_phase: f64,
    cadence: f64,
    reduce_motion: bool,
) -> Accents {
    let profile = profile(sport);
    if reduce_motion {
        return Accents::default();
    }
    let bob = if profile.bob_amp == 0.0 {
        0.0
    } else {
        cues.vertical * profile.bob_amp
    };
    let surge = if profile.surge_amp == 0.0 {
        0.0
    } else {
        cues.surge * profile.surge_amp
    };
    let surge = if sport == Sport::Rower { -surge } else { surge };
    let roll = if profile.roll {
        let ambient = (anim_phase + cadence * 0.05).sin() * 0.035;
        let stroke = cues.surge * 0.045;
        let steadiness = 1.0 - BURIED_BLADE_ROLL_DAMPING * cues.blade_water;
        (ambient + stroke) * steadiness
    } else {
        0.0
    };
    Accents {
        bob: finite(bob),
        surge: finite(surge),
        roll: finite(roll),
    }
}

/// Advance the renderer's free-running phase (web `renderer3d.ts` line
/// 2731: `animPhase += (2.4 + spm / 13) · dt` while playing and not reduced).
#[must_use]
pub fn advance_anim_phase(
    anim_phase: f64,
    spm: f64,
    dt: f64,
    playing: bool,
    reduce_motion: bool,
) -> f64 {
    if !playing || reduce_motion || !dt.is_finite() || dt <= 0.0 {
        return anim_phase;
    }
    let spm = if spm.is_finite() { spm } else { 0.0 };
    anim_phase + (2.4 + spm / 13.0) * dt
}

fn finite(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_2, PI};

    #[test]
    fn a_kilometre_is_one_lap_and_the_tangent_follows_the_circle() {
        let start = place(Sport::Skierg, 0.0, LIVE_LOOP_RADIUS);
        assert!((start.x).abs() < 1e-12 && (start.z - 30.0).abs() < 1e-12);
        assert!((start.tx - 1.0).abs() < 1e-12 && start.tz.abs() < 1e-12);
        assert!((start.yaw - FRAC_PI_2).abs() < 1e-12);
        let quarter = place(Sport::Skierg, 250.0, LIVE_LOOP_RADIUS);
        assert!((quarter.x - 30.0).abs() < 1e-9 && quarter.z.abs() < 1e-9);
        assert!(quarter.tx.abs() < 1e-9 && (quarter.tz + 1.0).abs() < 1e-9);
        let lap = place(Sport::Skierg, 1000.0, LIVE_LOOP_RADIUS);
        assert!((lap.x - start.x).abs() < 1e-9 && (lap.z - start.z).abs() < 1e-9);
        for metres in [0.0, 137.5, 600.0, 999.9] {
            let p = place(Sport::Bike, metres, LIVE_LOOP_RADIUS);
            assert!((p.tx * p.tx + p.tz * p.tz - 1.0).abs() < 1e-12);
            assert!((p.x * p.x + p.z * p.z - 900.0).abs() < 1e-9);
        }
    }

    #[test]
    fn the_row_shell_travels_bow_first() {
        let ski = place(Sport::Skierg, 100.0, LIVE_LOOP_RADIUS);
        let row = place(Sport::Rower, 100.0, LIVE_LOOP_RADIUS);
        assert!(((row.yaw - ski.yaw) - PI).abs() < 1e-12);
        assert_eq!((row.x, row.z), (ski.x, ski.z));
        assert_eq!(
            place(Sport::Rower, f64::NAN, 30.0),
            place(Sport::Rower, 0.0, 30.0)
        );
    }

    #[test]
    fn accents_scale_the_cues_by_the_sport_profile() {
        let cues = AccentCues {
            vertical: 0.5,
            surge: 1.0,
            blade_water: 0.0,
        };
        let row = accents(Sport::Rower, cues, 0.0, 30.0, false);
        assert!((row.bob - 0.065).abs() < 1e-12);
        assert!((row.surge + 0.48).abs() < 1e-12, "rower surge is negative");
        assert!((row.roll - ((1.5_f64).sin() * 0.035 + 0.045)).abs() < 1e-12);
        let ski = accents(Sport::Skierg, cues, 0.0, 30.0, false);
        assert!((ski.bob - 0.04).abs() < 1e-12);
        assert!((ski.surge - 1.45).abs() < 1e-12);
        assert_eq!(ski.roll, 0.0);
        let bike = accents(Sport::Bike, cues, 0.0, 30.0, false);
        assert!((bike.bob - 0.015).abs() < 1e-12);
        assert_eq!(bike.surge, 0.0);
        assert_eq!(
            accents(Sport::Rower, cues, 3.0, 30.0, true),
            Accents::default()
        );
    }

    #[test]
    fn buried_blades_steady_the_hull_roll() {
        let clear = AccentCues {
            vertical: 0.2,
            surge: 0.6,
            blade_water: 0.0,
        };
        let buried = AccentCues {
            blade_water: 1.0,
            ..clear
        };
        let half = AccentCues {
            blade_water: 0.5,
            ..clear
        };
        let free = accents(Sport::Rower, clear, 0.4, 28.0, false);
        let steadied = accents(Sport::Rower, buried, 0.4, 28.0, false);
        assert!((steadied.roll - free.roll * 0.2).abs() < 1e-15);
        let partly = accents(Sport::Rower, half, 0.4, 28.0, false);
        assert!((partly.roll - free.roll * 0.6).abs() < 1e-15);
        // Only the roll: bob and surge are the same in and out of the water.
        assert_eq!((steadied.bob, steadied.surge), (free.bob, free.surge));
    }

    /// The web's rendered RowErg lane, `replay-hull-roll-parity.json`
    /// (`tools/gen-hull-roll-parity.mjs`, issue #186): per sample, the
    /// renderer clock, cadence, the cues the avatar returned and the motion
    /// graph's `bladeWater`, and the athlete group's roll, bob and surge and
    /// the lane's position and yaw as `placeAvatar` left them.
    fn hull_roll_samples() -> Vec<serde_json::Value> {
        let fixture: serde_json::Value =
            rowplay_fixtures::load_json("replay-hull-roll-parity.json").expect("fixture");
        let samples = fixture["samples"].as_array().expect("samples").clone();
        assert_eq!(samples.len(), 128);
        assert!(
            fixture["buriedSampleCount"].as_u64().expect("buried count") > 0,
            "the fixture must cover buried blades"
        );
        samples
    }

    fn number(value: &serde_json::Value, key: &str) -> f64 {
        value[key]
            .as_f64()
            .unwrap_or_else(|| panic!("{key} missing"))
    }

    fn sample_tag(sample: &serde_json::Value) -> String {
        format!(
            "{}[{}]",
            sample["sweep"].as_str().unwrap_or("?"),
            sample["phaseIndex"]
        )
    }

    /// Fed the web's own inputs, `accents` and `place` land where the web's
    /// lane rendered: the same arithmetic in the same order, with room for a
    /// few ULPs of the platform's `sin` and `atan2`. Tolerances 1e-15 for the
    /// accents (all below 0.1 m or rad) and 1e-13 for the lane's position and
    /// yaw (below 31 m and 2π).
    #[test]
    fn the_accents_match_the_web_rendered_lane() {
        const TOLERANCE: f64 = 1e-15;
        const PLACEMENT_TOLERANCE: f64 = 1e-13;
        for sample in hull_roll_samples() {
            let inputs = &sample["inputs"];
            let rendered = &sample["rendered"];
            let tag = sample_tag(&sample);
            let cues = AccentCues {
                vertical: number(inputs, "vertical"),
                surge: number(inputs, "surge"),
                blade_water: number(inputs, "bladeWater"),
            };
            let got = accents(
                Sport::Rower,
                cues,
                number(inputs, "animPhase"),
                number(inputs, "cadence"),
                false,
            );
            for (name, port, web) in [
                ("roll", got.roll, number(rendered, "roll")),
                ("bob", got.bob, number(rendered, "bob")),
                ("surge", got.surge, number(rendered, "surge")),
            ] {
                assert!(
                    (port - web).abs() <= TOLERANCE,
                    "{tag}: {name} {port} vs the web's {web}"
                );
            }
            let lane = place(
                Sport::Rower,
                number(inputs, "meters"),
                number(inputs, "radius"),
            );
            for (name, port, web) in [
                ("x", lane.x, number(rendered, "laneX")),
                ("z", lane.z, number(rendered, "laneZ")),
                ("yaw", lane.yaw, number(rendered, "laneYaw")),
            ] {
                assert!(
                    (port - web).abs() <= PLACEMENT_TOLERANCE,
                    "{tag}: lane {name} {port} vs the web's {web}"
                );
            }
        }
    }

    /// The whole chain from the pose: the port's motion graph supplies the
    /// cues the web's avatar returned, and the roll it composes is the web's
    /// rendered roll, damped wherever the blades are in the water. The
    /// bound is the motion graph's parity tolerance (1e-12), carried through
    /// a roll whose terms are scaled by at most 0.045.
    #[test]
    fn the_rower_roll_from_its_motion_graph_matches_the_web() {
        use crate::replay::test_support::stroke_pose_from_echo;
        use rowplay_core::replay::motion_graph::sample_motion_graph;
        const CUE_TOLERANCE: f64 = 1e-12;
        const ROLL_TOLERANCE: f64 = 1e-13;
        let mut damped = 0;
        for sample in hull_roll_samples() {
            let inputs = &sample["inputs"];
            let tag = sample_tag(&sample);
            let pose = stroke_pose_from_echo(&sample["pose"]);
            let cues = AccentCues::from_graph(&sample_motion_graph(Sport::Rower, &pose));
            for (name, port, web) in [
                ("vertical", cues.vertical, number(inputs, "vertical")),
                ("surge", cues.surge, number(inputs, "surge")),
                ("bladeWater", cues.blade_water, number(inputs, "bladeWater")),
            ] {
                assert!(
                    (port - web).abs() <= CUE_TOLERANCE,
                    "{tag}: {name} cue {port} vs the web's {web}"
                );
            }
            let roll = accents(
                Sport::Rower,
                cues,
                number(inputs, "animPhase"),
                number(inputs, "cadence"),
                false,
            )
            .roll;
            let web = number(&sample["rendered"], "roll");
            assert!(
                (roll - web).abs() <= ROLL_TOLERANCE,
                "{tag}: roll {roll} vs the web's {web}"
            );
            let undamped = accents(
                Sport::Rower,
                AccentCues {
                    blade_water: 0.0,
                    ..cues
                },
                number(inputs, "animPhase"),
                number(inputs, "cadence"),
                false,
            )
            .roll;
            if (undamped - web).abs() > 1e-3 {
                damped += 1;
            }
        }
        assert!(
            damped > 0,
            "no sample separates the damped roll from the undamped one"
        );
    }

    #[test]
    fn the_anim_phase_only_advances_while_playing() {
        assert_eq!(advance_anim_phase(1.0, 26.0, 0.1, false, false), 1.0);
        assert_eq!(advance_anim_phase(1.0, 26.0, 0.1, true, true), 1.0);
        let advanced = advance_anim_phase(1.0, 26.0, 0.1, true, false);
        assert!((advanced - (1.0 + (2.4 + 2.0) * 0.1)).abs() < 1e-12);
        assert_eq!(
            advance_anim_phase(1.0, f64::NAN, 0.5, true, false),
            1.0 + 2.4 * 0.5
        );
    }
}
