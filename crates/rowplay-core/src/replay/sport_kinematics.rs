// SPDX-License-Identifier: GPL-3.0-or-later
//! Compatibility projections from the motion graph to the legacy compact 2D
//! channels (web `replay/sportKinematics.ts`).
//!
//! The motion graph is the single source of choreography; these names keep
//! Canvas-style consumers (and the golden 2D corpus) on the same poses while
//! they adopt the richer graph incrementally. The SkiErg has none: it is
//! posed from its reference strokes (ADR 0022's amendment of 2026-12-10).

use crate::replay::motion_graph::{sample_bike_motion_graph, sample_rower_motion_graph};
use crate::replay::stroke_model::StrokePose;

/// Normalised rowing pose channels; main joints in 0..1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowerKinematics {
    /// Seat / leg drive, 0 at the catch and 1 fully driven back.
    pub leg_extension: f64,
    /// Torso swing, 0 body-over and 1 open at the finish.
    pub body_swing: f64,
    /// Handle draw, 0 long arms and 1 at the body.
    pub arm_draw: f64,
    /// Blade immersion envelope, 0..1.
    pub blade_depth: f64,
    /// Blade feather during recovery, 0..1.
    pub blade_feather: f64,
    /// Signed propulsion accent.
    pub surge: f64,
    /// Signed vertical accent.
    pub vertical: f64,
}

/// Bike crank angle and restrained secondary joint rotations, in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BikeKinematics {
    /// Crank angle in radians, `[0, 2π)`.
    pub crank_angle: f64,
    /// Restrained side-to-side torso cue (radians).
    pub torso_sway: f64,
    /// Restrained pelvis rock cue (radians).
    pub hip_rock: f64,
    /// Left ankle articulation (radians).
    pub ankle_pitch_left: f64,
    /// Right ankle articulation (radians).
    pub ankle_pitch_right: f64,
}

fn clamp_unit(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn secondary_scale(intensity: f64) -> f64 {
    let normalized = if intensity.is_finite() {
        clamp_unit(intensity)
    } else {
        0.5
    };
    // Logged effort may make secondary motion more legible, but must not
    // change the authored technique sequence, contact paths, or pose limits.
    0.9 + normalized * 0.1
}

/// Rower projection (web `solveRowerKinematics`).
#[must_use]
pub fn solve_rower_kinematics(pose: &StrokePose) -> RowerKinematics {
    let graph = sample_rower_motion_graph(pose);
    RowerKinematics {
        leg_extension: graph.body.leg_extension.value,
        body_swing: graph.body.spine_hinge.value,
        arm_draw: graph.body.arm_draw.value,
        blade_depth: graph.contacts.blade_water.value,
        blade_feather: graph.contacts.blade_feather.value,
        surge: graph.accents.surge.value,
        vertical: graph.accents.vertical.value,
    }
}

/// BikeErg projection (web `solveBikeKinematics`). The graph's larger
/// coordinate-neutral values are projected into the equipment-safe contact
/// envelope instead of making the rider thrash.
#[must_use]
pub fn solve_bike_kinematics(pose: &StrokePose) -> BikeKinematics {
    let graph = sample_bike_motion_graph(pose);
    let effort = secondary_scale(pose.intensity);
    BikeKinematics {
        crank_angle: graph.crank.angle,
        torso_sway: graph.body.torso_sway.value * 0.34 * effort,
        hip_rock: graph.body.pelvis_rock.value * 0.3 * effort,
        ankle_pitch_left: -0.05 + graph.left_pedal.ankle_flex.value * 0.3,
        ankle_pitch_right: -0.05 + graph.right_pedal.ankle_flex.value * 0.3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Sport;

    fn pose(sport: Sport, cycle: f64) -> StrokePose {
        StrokePose {
            index: 0,
            phase: cycle * std::f64::consts::TAU,
            warped_phase: 0.0,
            cycle_frac: cycle,
            drive_frac: match sport {
                Sport::Bike => 0.5,
                Sport::Skierg => crate::replay::stroke_model::SKIERG_POLING_SHARE,
                Sport::Rower => 0.38,
            },
            drive: false,
            drive_progress: 0.0,
            recovery_progress: 0.0,
            stroke_seconds: 2.0,
            stroke_meters: 10.0,
            blend_meters: 10.0,
            rate: 30.0,
            watts: 200.0,
            intensity: 0.5,
            amplitude: 1.0,
            fatigue: 0.0,
            real: true,
        }
    }

    #[test]
    fn rower_projection_stays_in_authored_ranges() {
        for i in 0..=100 {
            let k = solve_rower_kinematics(&pose(Sport::Rower, f64::from(i) / 100.0));
            assert!((0.0..=1.0).contains(&k.leg_extension));
            assert!((0.0..=1.0).contains(&k.body_swing));
            assert!((-1.0..=1.0).contains(&k.arm_draw));
            assert!((0.0..=1.0).contains(&k.blade_depth));
        }
    }

    #[test]
    fn bike_projection_scales_secondary_motion_with_effort() {
        let mut low = pose(Sport::Bike, 0.25);
        low.intensity = 0.0;
        let mut high = pose(Sport::Bike, 0.25);
        high.intensity = 1.0;
        let kl = solve_bike_kinematics(&low);
        let kh = solve_bike_kinematics(&high);
        assert!(kh.torso_sway.abs() > kl.torso_sway.abs());
        assert_eq!(kl.crank_angle, kh.crank_angle);
        // Ankle pitch is restrained around the neutral -0.05 offset.
        assert!(kl.ankle_pitch_left <= -0.05 + 0.3 * 0.55 + 1e-9);
    }
}
