// SPDX-License-Identifier: GPL-3.0-or-later
//! The course loop and the sport motion profiles.
//!
//! The RowErg and the SkiErg athletes move on a circle of 1 km:
//! `a = metres / 1000 · 2π`, position `(r·sin a, 0, r·cos a)`, unit tangent
//! `(cos a, −sin a)`. The BikeErg riders ride the 250 m velodrome
//! ([`super::velodrome`]): the live rider on the measuring line, the ghost on
//! the stayers' line, up and down the banking. The rig yaws to the tangent.
//! The row rig turns π more, because the rower faces the stern.

use rowplay_core::models::Sport;
use rowplay_core::replay::motion_graph::ReplayMotionGraph;

use super::velodrome;

pub(crate) const COURSE_LOOP_METERS: f64 = 1000.0;
/// Radius of the live lane in metres.
pub const LIVE_LOOP_RADIUS: f64 = 30.0;
/// Radius of the comparison lane in metres.
pub const GHOST_LOOP_RADIUS: f64 = 26.0;

/// The accent amplitudes of one sport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SportProfile {
    /// Bob amplitude in metres.
    pub bob_amp: f64,
    /// Surge amplitude in metres.
    pub surge_amp: f64,
    /// `true` if the rig rolls (only the shell).
    pub roll: bool,
}

/// Returns the accent amplitudes of a sport.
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

/// The lane of a participant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    /// The athlete of the workout.
    Live,
    /// The comparison.
    Ghost,
}

impl Lane {
    /// The radius of the lane on the loop, in metres.
    #[must_use]
    pub fn radius(self) -> f64 {
        match self {
            Lane::Live => LIVE_LOOP_RADIUS,
            Lane::Ghost => GHOST_LOOP_RADIUS,
        }
    }
}

/// The position and the direction of the rig root on the course.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// World x in metres.
    pub x: f64,
    /// World y in metres: the height of the surface under the rig.
    pub y: f64,
    /// World z in metres.
    pub z: f64,
    /// Unit tangent x (direction of increasing distance).
    pub tx: f64,
    /// Unit tangent z.
    pub tz: f64,
    /// Rig yaw about +Y in radians (`atan2(tx, tz)`, plus π for the shell).
    pub yaw: f64,
    /// The banking under the rig in radians: the rig leans by it about its
    /// direction of travel, into the bend. Only the velodrome is banked.
    pub bank: f64,
}

/// Puts the rig root `metres` along the course in `lane`. A non-finite
/// distance gives the start line.
#[must_use]
pub fn place(sport: Sport, metres: f64, lane: Lane) -> Placement {
    let metres = if metres.is_finite() { metres } else { 0.0 };
    if sport == Sport::Bike {
        let ruling = match lane {
            Lane::Live => velodrome::LIVE_RULING,
            Lane::Ghost => velodrome::GHOST_RULING,
        };
        let point = velodrome::point(metres, ruling);
        let [tx, tz] = point.tangent;
        return Placement {
            x: point.position[0],
            y: point.position[1],
            z: point.position[2],
            tx,
            tz,
            yaw: tx.atan2(tz),
            bank: point.bank,
        };
    }
    place_on_loop(sport, metres, lane.radius())
}

/// Puts the rig root `metres` along the loop of `radius`. A non-finite
/// distance gives the start line.
#[must_use]
pub fn place_on_loop(sport: Sport, metres: f64, radius: f64) -> Placement {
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
        y: 0.0,
        z: radius * cos,
        tx,
        tz,
        yaw,
        bank: 0.0,
    }
}

/// The distance in the scene between two course distances along the loop, the
/// shorter way around, in metres. The loop draws 1000 m of course on a circle
/// of [`LIVE_LOOP_RADIUS`], thus this is the gap that the viewer sees. A
/// non-finite distance gives infinity.
#[must_use]
pub fn loop_gap(a: f64, b: f64) -> f64 {
    let difference = a - b;
    if !difference.is_finite() {
        return f64::INFINITY;
    }
    let forward = difference.rem_euclid(COURSE_LOOP_METERS);
    let turn = forward.min(COURSE_LOOP_METERS - forward) / COURSE_LOOP_METERS;
    turn * std::f64::consts::TAU * LIVE_LOOP_RADIUS
}

/// The accents of the rig for one frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Accents {
    /// Vertical offset in metres.
    pub bob: f64,
    /// Longitudinal offset in metres, negative along the rower's local z.
    pub surge: f64,
    /// Roll about the rig's local z in radians.
    pub roll: f64,
}

/// The part of the hull roll that buried blades remove
/// (`rollDamp = 1 − 0.8 · bladeWater`). Without it,
/// the roll sinks one blade and lifts the other during the drive.
pub(crate) const BURIED_BLADE_ROLL_DAMPING: f64 = 0.8;

/// The motion-graph channel values that make the accents.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AccentCues {
    /// The rower's `accents.vertical`, the skier's `accents.rebound`, zero
    /// for the bike.
    pub vertical: f64,
    /// The `accents.surge` channel (zero for the bike).
    pub surge: f64,
    /// The rower's `contacts.bladeWater`, from 0 (clear) to 1 (buried).
    pub blade_water: f64,
}

impl AccentCues {
    /// Returns the cues of one sampled motion graph.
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

/// Returns the accents. `anim_phase` is the renderer's
/// free clock ([`advance_anim_phase`]) and `cadence` is the stroke rate.
/// Reduced motion gives zero.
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

/// Moves the renderer's free phase forward
/// (`animPhase += (2.4 + spm / 13) · dt`).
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
        let start = place(Sport::Skierg, 0.0, Lane::Live);
        assert!((start.x).abs() < 1e-12 && (start.z - 30.0).abs() < 1e-12);
        assert!((start.tx - 1.0).abs() < 1e-12 && start.tz.abs() < 1e-12);
        assert!((start.yaw - FRAC_PI_2).abs() < 1e-12);
        let quarter = place(Sport::Skierg, 250.0, Lane::Live);
        assert!((quarter.x - 30.0).abs() < 1e-9 && quarter.z.abs() < 1e-9);
        assert!(quarter.tx.abs() < 1e-9 && (quarter.tz + 1.0).abs() < 1e-9);
        let lap = place(Sport::Skierg, 1000.0, Lane::Live);
        assert!((lap.x - start.x).abs() < 1e-9 && (lap.z - start.z).abs() < 1e-9);
        for metres in [0.0, 137.5, 600.0, 999.9] {
            let p = place(Sport::Rower, metres, Lane::Live);
            assert!((p.tx * p.tx + p.tz * p.tz - 1.0).abs() < 1e-12);
            assert!((p.x * p.x + p.z * p.z - 900.0).abs() < 1e-9);
        }
    }

    #[test]
    fn the_bike_rides_the_velodrome_and_the_ghost_rides_outside() {
        for metres in [0.0, 62.5, 137.5, 600.0, 999.9] {
            let live = place(Sport::Bike, metres, Lane::Live);
            let ghost = place(Sport::Bike, metres, Lane::Ghost);
            assert!((live.tx * live.tx + live.tz * live.tz - 1.0).abs() < 1e-9);
            assert!(live.x.hypot(live.z) < ghost.x.hypot(ghost.z));
            assert!(ghost.y > live.y && live.bank > 0.0);
        }
        // Four laps of the velodrome in a kilometre.
        let start = place(Sport::Bike, 0.0, Lane::Live);
        let four = place(Sport::Bike, 1000.0, Lane::Live);
        assert!((start.x - four.x).abs() < 1e-9 && (start.z - four.z).abs() < 1e-9);
    }

    #[test]
    fn the_row_shell_travels_bow_first() {
        let ski = place(Sport::Skierg, 100.0, Lane::Live);
        let row = place(Sport::Rower, 100.0, Lane::Live);
        assert!(((row.yaw - ski.yaw) - PI).abs() < 1e-12);
        assert_eq!((row.x, row.z), (ski.x, ski.z));
        assert_eq!(
            place(Sport::Rower, f64::NAN, Lane::Live),
            place(Sport::Rower, 0.0, Lane::Live)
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
        assert_eq!((steadied.bob, steadied.surge), (free.bob, free.surge));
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
