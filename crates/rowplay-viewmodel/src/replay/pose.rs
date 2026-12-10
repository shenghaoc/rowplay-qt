// SPDX-License-Identifier: GPL-3.0-or-later
//! The rig's contact targets for one frame: where the RowErg's and the
//! BikeErg's rigs want the pelvis, hands and feet, from the sport's rig pose
//! ([`rowplay_core::replay::rig_pose`]) placed on the rig geometry the web
//! and Studio share (`rowRig.ts`, `bikeRig.js`). The body solver
//! ([`super::body`]) closes the athlete onto them. The SkiErg has no rig
//! targets: its pelvis and hands are its reference strokes', and its feet
//! stand on [`geometry::SKI_FOOT`]. Everything is in
//! rig-root space (ground at `y = 0`, the athlete facing `+z`), which is the
//! athlete's own glTF space.

use rowplay_core::replay::rig_pose::{BikeErgRigPose, RowerRigPose, SportRigPose};
use rowplay_core::replay::two_bone::{add, cross, dot, scale};

/// Rig geometry the targets sit on (web `rowRig.ts`, `skiEquipment.ts`,
/// `bikeRig.js`; Studio's grip contracts carry the same numbers).
pub mod geometry {
    use rowplay_core::replay::row_equipment as row;

    /// RowErg: oarlock pivot in row avatar-root coordinates, the real rig's
    /// (`row_equipment::OARLOCK`; the web's is (0.88, 0.51, 0.28)).
    pub const ROW_OARLOCK: [f64; 3] = row::OARLOCK;
    /// RowErg: foot contact per side (lateral, y, z): where the sole
    /// landmark (`FootConstants::sole_contact`) rests. It stands
    /// [`ROW_FOOT_OVER_FLOOR`] above the heel cups' floor, which sits
    /// [`row::SEAT_ABOVE_HEELS`] under the seat's top (owner decision
    /// 2026-12-08, the cockpit follows real single sculls), and
    /// [`ROW_FOOT_ALONG`] along the boat.
    pub const ROW_FOOT: [f64; 3] = [
        ROW_SHOE_CENTRES / 2.0 - ROW_SOLE_INBOARD,
        row::SEAT_TOP - row::SEAT_ABOVE_HEELS + ROW_FOOT_OVER_FLOOR,
        ROW_FOOT_ALONG,
    ];
    /// The sole landmark along the boat (m): the farthest, to the
    /// millimetre, at which the final athlete's straight leg, less the leg
    /// solve's 2 mm reach margin, holds the sole on it at every step of the
    /// stroke. The leg is straight from about mid-drive to the finish, and
    /// the hip is farthest from the foot at step 410 of 2000; at 0.734 the
    /// sole falls 0.2 mm short there (`athlete_body.rs`,
    /// `the_soles_reach_their_targets_on_every_step`).
    ///
    /// The web's 0.75 was beyond this athlete's reach: with the feet in
    /// their shoes the sole fell up to 9.8 mm short of it from mid-drive to
    /// the finish (16 mm with the feet splayed at this height, and up to
    /// 7 mm at the web's foot height; Blender Phase 6, 2026-12-11).
    pub const ROW_FOOT_ALONG: f64 = 0.733;
    /// The shoes' centres apart (m): 13 cm, the shoe width Postiglione
    /// and Draper give for a single scull ("Practical boat rigging", World
    /// Rowing, 2020, page 7: 12-20 cm by boat, "1x: (13cm)"). Each shoe is
    /// screwed to the footboard parallel to the boat's axis (`body`'s shoe
    /// turn), and its centre is the heel's: the heel cup's centre.
    pub const ROW_SHOE_CENTRES: f64 = 0.13;
    /// The sole landmark inboard of the heel's centre (m), with the foot
    /// in its shoe. On the final athlete, the heel's skin spans |x|
    /// 0.024-0.106 at mid-drive with the landmark at 0.0585: its centre,
    /// 0.065, lies 0.0065 outboard of the landmark (`cargo xtask hero-fit`,
    /// the heel's lowest skin to its cup's centre).
    pub const ROW_SOLE_INBOARD: f64 = 0.0065;
    /// The sole landmark above the heel cups' floor (m), so that the heel
    /// rests on the floor in its cup at the finish and never passes into
    /// it. With the foot along its shoe, the heel lies farther behind the
    /// landmark than on the splayed rest foot, so at the shoe's pitch it
    /// hangs lower. On the final athlete 0.1303 holds the heel's lowest
    /// skin 0.4 mm over the floor at the finish and at least 0.4 mm over
    /// it through the stroke (step 440) (`cargo xtask hero-fit`, "lowest
    /// foot skin above the cockpit floor").
    ///
    /// The web's 0.181, carried over the Phase 2 floor, held this athlete's
    /// heels 0.055 over the floor and its soles 0.047–0.056 off the
    /// footboard (Blender Phase 6, 2026-12-11).
    pub const ROW_FOOT_OVER_FLOOR: f64 = 0.1303;
    /// RowErg: inboard distance from the pivot to the hand on the scull grip:
    /// the real rig's 0.88 m inboard less the handle cap and the palm
    /// anchor's 0.04 from the thumb end, 0.828 (the web's, Studio
    /// `scullInboardContact` = 0.66 + 0.32 / 2 − 0.04, was 0.78).
    pub const ROW_INBOARD_CONTACT: f64 =
        row::SCULL_INBOARD - row::SCULL_HANDLE_CAP - row::SCULL_GRIP_ANCHOR_FROM_END;
    /// RowErg: the grip anchor's drop below the pivot line.
    pub const ROW_GRIP_DROP: f64 = -0.04;
    /// Hips origin inside the moving rower group (before its vertical cue):
    /// [`ROW_PELVIS_OVER_SEAT`] above the seat's top, [`row::SEAT_TOP`].
    pub const ROW_PELVIS: [f64; 2] = [row::SEAT_TOP + ROW_PELVIS_OVER_SEAT, -0.14];
    /// The hips bone above the seat pad's top (m), so the athlete sits on the
    /// pad (owner decision 2026-12-08: the cockpit follows real single
    /// sculls). On the final athlete the lowest skin over the pad, the
    /// thighs' underside at the crease, lies 0.112–0.137 under the hips bone
    /// through the stroke (`cargo xtask hero-fit`), so the athlete never
    /// floats over the pad and presses up to 27 mm into it.
    ///
    /// This moves the Phase 5.0 reference (#130): its hips stood 0.028 under
    /// the pad's top, the web's 0.38 under 0.408, which on this athlete put
    /// the hip joints 0.086 under the pad and the skin about 0.15 into it.
    pub const ROW_PELVIS_OVER_SEAT: f64 = 0.110;
    /// SkiErg: foot anchor per side (lateral, y, z).
    pub const SKI_FOOT: [f64; 3] = [0.15, 0.055, 0.18];
    /// SkiErg: the pole's length from its tip to the hand's channel centre
    /// (`rowplay_core::replay::ski_equipment::POLE_LENGTH`: 83 % of the
    /// athlete's stature to the strap, as FIS measures it). It sizes the
    /// drawn pole and the arm's solve.
    pub const SKI_POLE_LENGTH: f64 = rowplay_core::replay::ski_equipment::POLE_LENGTH;
    /// SkiErg: the snow's height on the course, where a planted tip stands.
    pub const SKI_CONTACT_Y: f64 = 0.055;
    /// BikeErg: axle height (tyre outer radius) and bottom bracket.
    pub const BIKE_AXLE_Y: f64 = 0.31 + 0.025;
    /// See [`BIKE_AXLE_Y`].
    pub const BIKE_BB_Y: f64 = BIKE_AXLE_Y - 0.07;
    /// See [`BIKE_AXLE_Y`].
    pub const BIKE_BB_Z: f64 = -0.05;
    /// BikeErg: crank arm length and pedal lateral offset.
    pub const BIKE_CRANK_RADIUS: f64 = 0.1725;
    /// See [`BIKE_CRANK_RADIUS`].
    pub const BIKE_CRANK_LATERAL: f64 = 0.09;
    /// BikeErg: head-tube top from stack and reach.
    pub const BIKE_HEAD_TOP_Y: f64 = BIKE_BB_Y + 0.575;
    /// See [`BIKE_HEAD_TOP_Y`].
    pub const BIKE_HEAD_TOP_Z: f64 = BIKE_BB_Z + 0.385;
    /// BikeErg: brake-hood grip (y, z ahead of the head top, half span).
    pub const BIKE_GRIP_Y: f64 = BIKE_HEAD_TOP_Y;
    /// See [`BIKE_GRIP_Y`].
    pub const BIKE_GRIP_Z: f64 = BIKE_HEAD_TOP_Z + 0.175;
    /// See [`BIKE_GRIP_Y`].
    pub const BIKE_GRIP_HALF_SPAN: f64 = 0.2;
    /// BikeErg: rider pelvis z (setback behind the bottom bracket).
    pub const BIKE_PELVIS_Z: f64 = BIKE_BB_Z - 0.12;
    /// BikeErg: athlete leg segments and the knee flexion at bottom dead
    /// centre that fix the hip height over the pedals.
    pub const BIKE_THIGH: f64 = 0.4915;
    /// See [`BIKE_THIGH`].
    pub const BIKE_SHIN: f64 = 0.4794;
    /// See [`BIKE_THIGH`].
    pub const BIKE_KNEE_FLEXION_AT_BDC: f64 = 30.0 * std::f64::consts::PI / 180.0;
    /// See [`BIKE_THIGH`].
    pub const BIKE_HIP_ROOT_TO_FEMORAL_HEAD: f64 = 0.025;
    /// BikeErg seat contract: sit surface below the hip, the pad nestle.
    pub const BIKE_SIT_SURFACE_FROM_HIP_Y: f64 = -0.158;
    /// See [`BIKE_SIT_SURFACE_FROM_HIP_Y`].
    pub const BIKE_SIT_NESTLE: f64 = 0.005;

    /// The rider's hip height over the pedals (web `RIDER_HIP_Y`).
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

    /// The saddle pad's top (web `SADDLE_PAD_TOP_Y`).
    #[must_use]
    pub fn bike_saddle_pad_top_y() -> f64 {
        bike_rider_hip_y() + BIKE_SIT_NESTLE + BIKE_SIT_SURFACE_FROM_HIP_Y
    }
}

/// Where the rig wants the pelvis, hands and feet this frame (rig-root space).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactTargets {
    /// Pelvis (hip bone) position.
    pub pelvis: [f64; 3],
    /// Left palm contact.
    pub left_hand: [f64; 3],
    /// Right palm contact.
    pub right_hand: [f64; 3],
    /// Left sole contact.
    pub left_foot: [f64; 3],
    /// Right sole contact.
    pub right_foot: [f64; 3],
}

/// A ski pole's placement this frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PolePlacement {
    /// The pole root (the solved hand / grip).
    pub root: [f64; 3],
    /// Unit direction from the grip down the shaft to the basket.
    pub direction: [f64; 3],
    /// The basket point: the snow-contact tip raised 0.026 m up-shaft
    /// (the rendered basket node, web `pole.basket.position = tip +
    /// groundUp · 0.026`).
    pub basket: [f64; 3],
    /// The snow-contact tip the rigid shaft spans to (`|tip − root| =
    /// SKI_POLE_LENGTH` exactly; web `placeFigureSegmentBetween(pole.shaft,
    /// handPoint, tipLocalPoint)`).
    pub tip: [f64; 3],
}

/// RowErg arm-authority inputs for the composed oar solve.
///
/// The web's `placeArms` schedules a requested shoulder→wrist reach from the
/// `armDraw` channel and then calls `rowRig.solveRowerOarYaw` to place the
/// rigid oar's inboard grip on that reach sphere; the authored sweep is only
/// the solve's `preferredYaw` branch fallback. Composing that solve needs the
/// draw fraction and the roll here, where the solved shoulder positions are
/// known.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowerOarInputs {
    /// The `armDraw` channel, 0..1 — the arm-authority velocity profile.
    pub draw: f64,
    /// The blade roll (the oar's Z rotation, unsigned).
    pub roll: f64,
    /// The authored sweep (unsigned), the solve's branch fallback.
    pub preferred_yaw: f64,
}

/// The rig's targets plus the ski poles when the sport has them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RigTargets {
    /// The contact targets.
    pub contacts: ContactTargets,
    /// RowErg arm-authority inputs (RowErg only).
    pub oar: Option<RowerOarInputs>,
}

/// Derive the contact targets from the sport's rig pose (Studio's
/// `ReplayRowerRig` / `ReplayBikeErgRig.applyPose`). None for the SkiErg,
/// which is posed from its reference strokes.
#[must_use]
pub fn rig_targets(pose: &SportRigPose) -> Option<RigTargets> {
    match pose {
        SportRigPose::Rower(rig) => Some(rower_targets(rig)),
        SportRigPose::SkiErg(_) => None,
        SportRigPose::Bike(rig) => Some(bike_targets(rig)),
    }
}

/// The RowErg's targets: the hands on their oars' inboard grips.
#[must_use]
pub fn rower_targets(rig: &RowerRigPose) -> RigTargets {
    use geometry::{ROW_FOOT, ROW_GRIP_DROP, ROW_INBOARD_CONTACT, ROW_OARLOCK, ROW_PELVIS};
    let hand = |side: f64| -> [f64; 3] {
        // Each inboard grip rides its own rigid circle, in the web's
        // composition order (three.js Euler-XYZ: `qy(yaw) ⊗ qz(roll)`, the
        // roll's yaw-independent vertical lift — see `oar_rotations`).
        let yaw = axis_angle([0.0, 1.0, 0.0], rig.oar_sweep * side);
        let roll = axis_angle([0.0, 0.0, 1.0], -rig.oar_feather * side);
        let orientation = quat_mul(yaw, roll);
        let local = [-side * ROW_INBOARD_CONTACT, ROW_GRIP_DROP, 0.0];
        let pivot = [side * ROW_OARLOCK[0], ROW_OARLOCK[1], ROW_OARLOCK[2]];
        add(pivot, rotate(orientation, local))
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

/// The BikeErg's targets: the hands on the hoods, the feet on the pedals.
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

/// Residual distances after the contact pass, metres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Residuals {
    /// Left palm to its target.
    pub left_hand: f64,
    /// Right palm to its target.
    pub right_hand: f64,
    /// Left sole to its target.
    pub left_foot: f64,
    /// Right sole to its target.
    pub right_foot: f64,
    /// Hip bone to the pelvis target; `None` where the pose has no pelvis
    /// contact.
    pub pelvis: Option<f64>,
}

fn axis_angle(axis: [f64; 3], angle: f64) -> [f64; 4] {
    let half = angle * 0.5;
    let s = half.sin();
    normalise([axis[0] * s, axis[1] * s, axis[2] * s, half.cos()])
}

fn quat_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let av = [a[0], a[1], a[2]];
    let bv = [b[0], b[1], b[2]];
    let v = add(add(scale(bv, a[3]), scale(av, b[3])), cross(av, bv));
    [v[0], v[1], v[2], a[3] * b[3] - dot(av, bv)]
}

fn rotate(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let u = [q[0], q[1], q[2]];
    let t = scale(cross(u, v), 2.0);
    add(add(v, scale(t, q[3])), cross(u, t))
}

fn normalise(q: [f64; 4]) -> [f64; 4] {
    let magnitude = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if !magnitude.is_finite() || magnitude < 1e-6 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    [
        q[0] / magnitude,
        q[1] / magnitude,
        q[2] / magnitude,
        q[3] / magnitude,
    ]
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
        // 0.1303 above the heel cups' floor, 0.1155 − 0.155 = −0.0395 under
        // the water: 0.0908; half the 0.13 shoe centres less the landmark's
        // 0.0065 inboard.
        assert!((c.left_foot[1] - 0.0908).abs() < 1e-12);
        assert!((c.left_foot[0] + 0.0585).abs() < 1e-12);
        assert!((c.left_foot[2] - 0.733).abs() < 1e-12);
        // Pelvis values are covered by the composed pose tests below.
        // With no sweep the hands sit inboard of the oarlocks, rolled only by
        // the neutral pitch (the web's −0.06 rad, carried onto the real rig)
        // about the pivot's z axis. The real rig's handles overlap, so the
        // right hand may cross the centre line, but not past the handle's
        // end, half the 0.16 m overlap beyond it.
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
        // The neutral pitch is the recovery's: the blade leaf clears the water
        // by `RECOVERY_BLADE_CLEARANCE`, and the handle rides that pitch's
        // lever above the pin line, 0.25 m or more over the seat's top
        // (`row_equipment::SEAT_TOP`).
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
