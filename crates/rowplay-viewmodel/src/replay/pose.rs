// SPDX-License-Identifier: GPL-3.0-or-later
//! The contact targets of the rig for one frame.
//!
//! The targets are the positions of the pelvis, the hands and the feet for
//! the RowErg rig and the BikeErg rig, from the rig pose of the sport
//! ([`rowplay_core::replay::rig_pose`]). The body solver ([`super::body`])
//! puts the athlete on them.
//!
//! The SkiErg has no rig targets. Its pelvis and hands come from its
//! reference strokes, and its feet are on [`geometry::SKI_FOOT`].
//!
//! All values are in rig-root space: the ground is at `y = 0` and the
//! athlete looks along `+z`. This is the glTF space of the athlete.

use rowplay_core::replay::rig_pose::{BikeErgRigPose, RowerRigPose, SportRigPose};
use rowplay_core::replay::two_bone::add;
use rowplay_core::replay::vector::{quat_mul, quat_normalize_or_identity, quat_rotate};

/// The rig geometry for the targets.
pub mod geometry {
    use rowplay_core::replay::row_equipment as row;

    /// RowErg: the oarlock pivot in the coordinates of the row avatar root,
    /// as on a real rig.
    pub const ROW_OARLOCK: [f64; 3] = row::OARLOCK;
    /// RowErg: the foot contact of one side (lateral, y, z), which is the
    /// position of the sole landmark (`FootConstants::sole_contact`).
    pub const ROW_FOOT: [f64; 3] = [
        ROW_SHOE_CENTRES / 2.0 - ROW_SOLE_INBOARD,
        row::SEAT_TOP - row::SEAT_ABOVE_HEELS + ROW_FOOT_OVER_FLOOR,
        ROW_FOOT_ALONG,
    ];
    /// The position of the sole landmark along the boat (m).
    ///
    /// This is the maximum value, to 1 mm, at which the straight leg of the
    /// athlete keeps the sole on the landmark at each step of the stroke
    /// (`athlete_body.rs`, `the_soles_reach_their_targets_on_every_step`).
    pub const ROW_FOOT_ALONG: f64 = 0.733;
    /// The distance between the shoe centres (m), from Postiglione and
    /// Draper for a single scull ("Practical boat rigging", World Rowing,
    /// 2020, page 7). The centre of a shoe is the centre of its heel cup.
    pub const ROW_SHOE_CENTRES: f64 = 0.13;
    /// The distance of the sole landmark inboard of the heel centre (m),
    /// with the foot in its shoe (`cargo xtask hero-fit`).
    pub const ROW_SOLE_INBOARD: f64 = 0.0065;
    /// The height of the sole landmark above the floor of the heel cups (m).
    /// With this value, the heel is on the floor of its cup at the finish
    /// (`cargo xtask hero-fit`).
    pub const ROW_FOOT_OVER_FLOOR: f64 = 0.1303;
    /// RowErg: the inboard distance from the pivot to the hand on the scull
    /// grip (m). This is the inboard of a real rig, less the handle cap and
    /// less the distance from the thumb end to the palm anchor.
    pub const ROW_INBOARD_CONTACT: f64 =
        row::SCULL_INBOARD - row::SCULL_HANDLE_CAP - row::SCULL_GRIP_ANCHOR_FROM_END;
    /// RowErg: the offset of the grip anchor from the pivot line (m). The
    /// anchor is below the line.
    pub const ROW_GRIP_DROP: f64 = -0.04;
    /// The hips origin (y, z) in the moving rower group, before the vertical
    /// cue of the group. The y is [`ROW_PELVIS_OVER_SEAT`] above
    /// [`row::SEAT_TOP`].
    pub const ROW_PELVIS: [f64; 2] = [row::SEAT_TOP + ROW_PELVIS_OVER_SEAT, -0.14];
    /// The height of the hips bone above the top of the seat pad (m). With
    /// this value the athlete sits on the pad at each step
    /// (`cargo xtask hero-fit`).
    pub const ROW_PELVIS_OVER_SEAT: f64 = 0.110;
    /// SkiErg: the foot anchor of one side (lateral, y, z).
    pub const SKI_FOOT: [f64; 3] = [0.15, 0.055, 0.18];
    /// SkiErg: the length of the pole from its tip to the channel centre of
    /// the hand.
    pub const SKI_POLE_LENGTH: f64 = rowplay_core::replay::ski_equipment::POLE_LENGTH;
    /// SkiErg: the height of the snow on the course (m), which is the height
    /// of a planted pole tip.
    pub const SKI_CONTACT_Y: f64 = 0.055;
    /// BikeErg: the axle height (the outer radius of the tyre) and the
    /// bottom bracket.
    pub const BIKE_AXLE_Y: f64 = 0.31 + 0.025;
    /// See [`BIKE_AXLE_Y`].
    pub const BIKE_BB_Y: f64 = BIKE_AXLE_Y - 0.07;
    /// See [`BIKE_AXLE_Y`].
    pub const BIKE_BB_Z: f64 = -0.05;
    /// BikeErg: the length of the crank arm and the lateral offset of the
    /// pedal.
    pub const BIKE_CRANK_RADIUS: f64 = 0.1725;
    /// See [`BIKE_CRANK_RADIUS`].
    pub const BIKE_CRANK_LATERAL: f64 = 0.09;
    /// BikeErg: the top of the head tube, from the stack and the reach.
    pub const BIKE_HEAD_TOP_Y: f64 = BIKE_BB_Y + 0.575;
    /// See [`BIKE_HEAD_TOP_Y`].
    pub const BIKE_HEAD_TOP_Z: f64 = BIKE_BB_Z + 0.385;
    /// BikeErg: the brake-hood grip: y, z forward of the head-tube top and
    /// the half span.
    pub const BIKE_GRIP_Y: f64 = BIKE_HEAD_TOP_Y;
    /// See [`BIKE_GRIP_Y`].
    pub const BIKE_GRIP_Z: f64 = BIKE_HEAD_TOP_Z + 0.175;
    /// See [`BIKE_GRIP_Y`].
    pub const BIKE_GRIP_HALF_SPAN: f64 = 0.2;
    /// BikeErg: the z of the rider pelvis, aft of the bottom bracket.
    pub const BIKE_PELVIS_Z: f64 = BIKE_BB_Z - 0.12;
    /// BikeErg: the leg segments of the athlete and the knee flexion at
    /// bottom dead centre. They set the hip height above the pedals.
    pub const BIKE_THIGH: f64 = 0.4915;
    /// See [`BIKE_THIGH`].
    pub const BIKE_SHIN: f64 = 0.4794;
    /// See [`BIKE_THIGH`].
    pub const BIKE_KNEE_FLEXION_AT_BDC: f64 = 30.0 * std::f64::consts::PI / 180.0;
    /// See [`BIKE_THIGH`].
    pub const BIKE_HIP_ROOT_TO_FEMORAL_HEAD: f64 = 0.025;
    /// BikeErg seat contract: the sit surface from the hip, and the depth of
    /// the body in the pad.
    pub const BIKE_SIT_SURFACE_FROM_HIP_Y: f64 = -0.158;
    /// See [`BIKE_SIT_SURFACE_FROM_HIP_Y`].
    pub const BIKE_SIT_NESTLE: f64 = 0.005;

    /// Returns the hip height of the rider.
    #[must_use]
    pub fn bike_rider_hip_y() -> f64 {
        let leg_reach = (BIKE_THIGH * BIKE_THIGH + BIKE_SHIN * BIKE_SHIN
            - 2.0
                * BIKE_THIGH
                * BIKE_SHIN
                * (std::f64::consts::PI - BIKE_KNEE_FLEXION_AT_BDC).cos())
        .sqrt();
        let femoral_head_rise = (leg_reach * leg_reach - 0.12 * 0.12).sqrt();
        (BIKE_BB_Y - BIKE_CRANK_RADIUS) + femoral_head_rise + BIKE_HIP_ROOT_TO_FEMORAL_HEAD
    }

    /// Returns the height of the saddle pad top.
    #[must_use]
    pub fn bike_saddle_pad_top_y() -> f64 {
        bike_rider_hip_y() + BIKE_SIT_NESTLE + BIKE_SIT_SURFACE_FROM_HIP_Y
    }
}

/// The rig targets for the pelvis, the hands and the feet in one frame, in
/// rig-root space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactTargets {
    /// The position of the pelvis (the hip bone).
    pub pelvis: [f64; 3],
    /// The left palm contact.
    pub left_hand: [f64; 3],
    /// The right palm contact.
    pub right_hand: [f64; 3],
    /// The left sole contact.
    pub left_foot: [f64; 3],
    /// The right sole contact.
    pub right_foot: [f64; 3],
}

/// The placement of a ski pole in one frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PolePlacement {
    /// The pole root, which is the solved hand.
    pub root: [f64; 3],
    /// The unit direction from the grip along the shaft to the basket.
    pub direction: [f64; 3],
    /// The basket point: 0.026 m up from the tip on the snow.
    pub basket: [f64; 3],
    /// The tip on the snow. `|tip − root|` is `SKI_POLE_LENGTH`.
    pub tip: [f64; 3],
}

/// The RowErg inputs for the oar solve.
///
/// The body solver does the oar solve, because it has the solved shoulder
/// positions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowerOarInputs {
    /// The `armDraw` channel, 0 to 1.
    pub draw: f64,
    /// The blade roll: the Z rotation of the oar, with no sign.
    pub roll: f64,
    /// The authored sweep, with no sign, which selects the branch of the
    /// solve.
    pub preferred_yaw: f64,
}

/// The targets of the rig, with the oar inputs for the RowErg.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RigTargets {
    /// The contact targets.
    pub contacts: ContactTargets,
    /// The oar inputs. `None` for the BikeErg.
    pub oar: Option<RowerOarInputs>,
}

/// Returns the contact targets for the rig pose of the sport. Returns `None`
/// for the SkiErg.
#[must_use]
pub fn rig_targets(pose: &SportRigPose) -> Option<RigTargets> {
    match pose {
        SportRigPose::Rower(rig) => Some(rower_targets(rig)),
        SportRigPose::SkiErg(_) => None,
        SportRigPose::Bike(rig) => Some(bike_targets(rig)),
    }
}

/// Returns the RowErg targets. The hands are on the inboard grips of the
/// oars.
#[must_use]
pub fn rower_targets(rig: &RowerRigPose) -> RigTargets {
    use geometry::{ROW_FOOT, ROW_GRIP_DROP, ROW_INBOARD_CONTACT, ROW_OARLOCK, ROW_PELVIS};
    let hand = |side: f64| -> [f64; 3] {
        // The composition order is `qy(yaw) ⊗ qz(roll)`, as in `oar_rotations`.
        let yaw = axis_angle([0.0, 1.0, 0.0], rig.oar_sweep * side);
        let roll = axis_angle([0.0, 0.0, 1.0], -rig.oar_feather * side);
        let orientation = quat_mul(yaw, roll);
        let local = [-side * ROW_INBOARD_CONTACT, ROW_GRIP_DROP, 0.0];
        let pivot = [side * ROW_OARLOCK[0], ROW_OARLOCK[1], ROW_OARLOCK[2]];
        add(pivot, quat_rotate(orientation, local))
    };
    RigTargets {
        contacts: ContactTargets {
            pelvis: [0.0, ROW_PELVIS[0] + rig.seat_y, ROW_PELVIS[1] + rig.seat_z],
            left_hand: hand(-1.0),
            right_hand: hand(1.0),
            left_foot: [-ROW_FOOT[0], ROW_FOOT[1], ROW_FOOT[2]],
            right_foot: [ROW_FOOT[0], ROW_FOOT[1], ROW_FOOT[2]],
        },
        oar: Some(RowerOarInputs {
            draw: rig.arm_draw,
            roll: rig.oar_feather,
            preferred_yaw: rig.oar_sweep,
        }),
    }
}

/// Returns the BikeErg targets. The hands are on the hoods and the feet are
/// on the pedals.
#[must_use]
pub fn bike_targets(rig: &BikeErgRigPose) -> RigTargets {
    use geometry::{
        BIKE_BB_Y, BIKE_BB_Z, BIKE_CRANK_LATERAL, BIKE_GRIP_HALF_SPAN, BIKE_GRIP_Y, BIKE_GRIP_Z,
        BIKE_PELVIS_Z, bike_rider_hip_y,
    };
    RigTargets {
        contacts: ContactTargets {
            pelvis: [0.0, bike_rider_hip_y(), BIKE_PELVIS_Z],
            left_hand: [-BIKE_GRIP_HALF_SPAN, BIKE_GRIP_Y, BIKE_GRIP_Z],
            right_hand: [BIKE_GRIP_HALF_SPAN, BIKE_GRIP_Y, BIKE_GRIP_Z],
            left_foot: [
                -BIKE_CRANK_LATERAL,
                BIKE_BB_Y + rig.pedal_pos_l.y,
                BIKE_BB_Z + rig.pedal_pos_l.z,
            ],
            right_foot: [
                BIKE_CRANK_LATERAL,
                BIKE_BB_Y + rig.pedal_pos_r.y,
                BIKE_BB_Z + rig.pedal_pos_r.z,
            ],
        },
        oar: None,
    }
}

/// The distances to the targets after the contact pass, in metres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Residuals {
    /// The left palm.
    pub left_hand: f64,
    /// The right palm.
    pub right_hand: f64,
    /// The left sole.
    pub left_foot: f64,
    /// The right sole.
    pub right_foot: f64,
    /// The hip bone. `None` if the pose has no pelvis contact.
    pub pelvis: Option<f64>,
}

fn axis_angle(axis: [f64; 3], angle: f64) -> [f64; 4] {
    let half = angle * 0.5;
    let s = half.sin();
    normalise([axis[0] * s, axis[1] * s, axis[2] * s, half.cos()])
}

/// Returns the unit quaternion, or the identity for a degenerate quaternion.
fn normalise(q: [f64; 4]) -> [f64; 4] {
    quat_normalize_or_identity(q, 1e-6)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rowplay_core::models::Sport;
    use rowplay_core::replay::rig_pose::solve_rig_pose;
    use rowplay_core::replay::stroke_model::fallback_stroke_pose;
    use rowplay_core::replay::two_bone::{length, sub};

    #[test]
    fn rower_targets_mirror_and_feet_stay_on_the_stretcher() {
        let pose = fallback_stroke_pose(Sport::Rower, 1.0, 28.0);
        let rig = solve_rig_pose(Sport::Rower, &pose, 0.0, false);
        let targets = rig_targets(&rig).expect("the RowErg's targets");
        let c = targets.contacts;
        assert!(
            (c.left_hand[0] + c.right_hand[0]).abs() < 1e-9
                && (c.left_hand[1] - c.right_hand[1]).abs() < 1e-9
        );
        assert!((c.left_foot[1] - 0.0908).abs() < 1e-12);
        assert!((c.left_foot[0] + 0.0585).abs() < 1e-12);
        assert!((c.left_foot[2] - 0.733).abs() < 1e-12);
        // The handles overlap, thus the right hand can go across the centre
        // line by half the overlap.
        let neutral = rig_targets(&rowplay_core::replay::rig_pose::reduced_pose(Sport::Rower))
            .expect("the RowErg's targets");
        let hand = neutral.contacts.right_hand;
        let pivot = geometry::ROW_OARLOCK;
        let arm = (geometry::ROW_INBOARD_CONTACT.powi(2) + geometry::ROW_GRIP_DROP.powi(2)).sqrt();
        assert!((length(sub(hand, pivot)) - arm).abs() < 1e-9);
        assert!((hand[2] - 0.28).abs() < 1e-9, "a z-axis roll keeps z");
        assert!(
            hand[0] > -0.08 && hand[0] < 0.2,
            "inboard of the oarlock: {}",
            hand[0]
        );
        // The neutral pitch is that of the recovery, where the blade leaf is
        // `RECOVERY_BLADE_CLEARANCE` above the water.
        let roll = rowplay_core::replay::row_equipment::rower_oar_roll(-0.06);
        let lifted = geometry::ROW_OARLOCK[1]
            + geometry::ROW_INBOARD_CONTACT * roll.sin()
            + geometry::ROW_GRIP_DROP * roll.cos();
        assert!((hand[1] - lifted).abs() < 1e-9, "{} {lifted}", hand[1]);
        assert!(
            hand[1] - rowplay_core::replay::row_equipment::SEAT_TOP > 0.25,
            "{}",
            hand[1]
        );
    }

    #[test]
    fn the_skierg_has_no_rig_targets() {
        let pose = fallback_stroke_pose(Sport::Skierg, 1.0, 30.0);
        assert!(rig_targets(&solve_rig_pose(Sport::Skierg, &pose, 0.0, false)).is_none());
    }

    #[test]
    fn bike_feet_ride_the_pedals_and_the_pelvis_sits_over_the_bracket() {
        let pose = fallback_stroke_pose(Sport::Bike, 2.0, 85.0);
        let rig = solve_rig_pose(Sport::Bike, &pose, 12.0, false);
        let targets = rig_targets(&rig).expect("the BikeErg's targets");
        let SportRigPose::Bike(bike) = rig else {
            panic!()
        };
        let c = targets.contacts;
        assert!((c.left_foot[1] - (geometry::BIKE_BB_Y + bike.pedal_pos_l.y)).abs() < 1e-12);
        assert!((c.right_foot[2] - (geometry::BIKE_BB_Z + bike.pedal_pos_r.z)).abs() < 1e-12);
        assert_eq!(c.left_foot[0], -0.09);
        assert!((c.pelvis[1] - geometry::bike_rider_hip_y()).abs() < 1e-12);
        assert!(c.pelvis[1] > 1.0 && c.pelvis[1] < 1.1, "{}", c.pelvis[1]);
        assert_eq!(
            c.left_hand,
            [-0.2, geometry::BIKE_GRIP_Y, geometry::BIKE_GRIP_Z]
        );
        assert!(
            (geometry::BIKE_GRIP_Y - 0.84).abs() < 1e-12
                && (geometry::BIKE_GRIP_Z - 0.51).abs() < 1e-12
        );
    }
}
