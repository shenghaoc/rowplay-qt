// SPDX-License-Identifier: GPL-3.0-or-later
//! The rig's contact targets for one frame: where the rig wants the pelvis,
//! hands and feet, and the SkiErg poles, from the sport's rig pose
//! ([`rowplay_core::replay::rig_pose`]) placed on the rig geometry the web
//! and Studio share (`rowRig.ts`, `skiEquipment.ts`, `bikeRig.js`). The body
//! solver ([`super::body`]) closes the athlete onto them. Everything is in
//! rig-root space (ground at `y = 0`, the athlete facing `+z`), which is the
//! athlete's own glTF space.

use rowplay_core::replay::rig_pose::{BikeErgRigPose, RowerRigPose, SkiErgRigPose, SportRigPose};
use rowplay_core::replay::two_bone::{add, cross, dot, scale};

/// Rig geometry the targets sit on (web `rowRig.ts`, `skiEquipment.ts`,
/// `bikeRig.js`; Studio's grip contracts carry the same numbers).
pub mod geometry {
    /// RowErg: oarlock pivot in row avatar-root coordinates.
    pub const ROW_OARLOCK: [f64; 3] = [0.88, 0.51, 0.28];
    /// RowErg: foot contact per side (lateral, y, z).
    pub const ROW_FOOT: [f64; 3] = [0.12, 0.215, 0.75];
    /// RowErg: inboard distance from the pivot to the hand on the scull grip
    /// (Studio `scullInboardContact` = 0.66 + grip length / 2 − anchor).
    pub const ROW_INBOARD_CONTACT: f64 = 0.66 + 0.32 / 2.0 - 0.04;
    /// RowErg: the grip anchor's drop below the pivot line.
    pub const ROW_GRIP_DROP: f64 = -0.04;
    /// Web hips origin inside the moving rower group (before its vertical cue).
    pub const ROW_PELVIS: [f64; 2] = [0.38, -0.14];
    /// SkiErg: foot anchor per side (lateral, y, z).
    pub const SKI_FOOT: [f64; 3] = [0.15, 0.055, 0.18];
    /// SkiErg: shoulder half width and the hand's extra lateral margin.
    pub const SKI_SHOULDER_HALF_WIDTH: f64 = 0.25;
    /// See [`SKI_SHOULDER_HALF_WIDTH`].
    pub const SKI_HAND_LATERAL_MARGIN: f64 = 0.05;
    /// SkiErg: the pole's length from its tip to the hand's channel centre
    /// (`rowplay_core::replay::ski_equipment::POLE_LENGTH`: 83 % of the
    /// athlete's stature to the strap, as FIS measures it). It sizes the
    /// drawn pole and the arm's solve.
    pub const SKI_POLE_LENGTH: f64 = rowplay_core::replay::ski_equipment::POLE_LENGTH;
    /// SkiErg: planted basket lateral offset and its height on the course.
    pub const SKI_PLANT_LATERAL: f64 = 0.46;
    /// See [`SKI_PLANT_LATERAL`].
    pub const SKI_CONTACT_Y: f64 = 0.055;
    /// SkiErg: the arm's reach the pole solve stays inside (web
    /// `MAX_ARM_REACH` = upper arm + forearm − 0.02).
    pub const SKI_MAX_REACH: f64 = 0.49 + 0.47 - 0.02;
    /// SkiErg: the arm's folded-chain floor the pole solve stays outside
    /// (web `MINIMUM_ARM_REACH` = |upper arm − forearm| + 0.008).
    pub const SKI_MIN_REACH: f64 = (0.49 - 0.47) + 0.008;
    /// SkiErg: the upper arm's share of the arm, which splits the pole/arm
    /// closure's two-bone reach (web `UPPER_ARM_SHARE`).
    pub const SKI_UPPER_ARM_SHARE: f64 = 0.49 / (0.49 + 0.47);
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
    /// Left and right poles (SkiErg only), placed from the rig's authored
    /// shoulder line: the web's procedural pole layer (`placePoleArms`
    /// before the skin is sampled). The body solver re-places them from the
    /// posed shoulders ([`super::body::BodyPosed::poles`]), which is what
    /// the athlete renders.
    pub poles: Option<[PolePlacement; 2]>,
    /// RowErg arm-authority inputs (RowErg only).
    pub oar: Option<RowerOarInputs>,
    /// SkiErg: the rig pose the body solver re-solves the pole/arm closure
    /// from once the posed shoulders are known (SkiErg only).
    pub ski: Option<SkiErgRigPose>,
}

/// Derive the contact targets from the sport's rig pose (Studio's
/// `ReplayRowerRig` / `ReplaySkiErgRig` / `ReplayBikeErgRig.applyPose`).
#[must_use]
pub fn rig_targets(pose: &SportRigPose) -> RigTargets {
    match pose {
        SportRigPose::Rower(rig) => rower_targets(rig),
        SportRigPose::SkiErg(rig) => skierg_targets(rig),
        SportRigPose::Bike(rig) => bike_targets(rig),
    }
}

fn rower_targets(rig: &RowerRigPose) -> RigTargets {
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
        poles: None,
        ski: None,
    }
}

/// The SkiErg preferred contact (web `skiPreferredHand`): the authored
/// shoulder-arc hand path, already evaluated in the hinging torso frame by
/// the rig pose, pushed out by the hand's lateral margin.
pub(crate) fn skierg_preferred_hand(rig: &SkiErgRigPose, side: f64) -> [f64; 3] {
    use geometry::{SKI_HAND_LATERAL_MARGIN, SKI_SHOULDER_HALF_WIDTH};
    [
        side * (SKI_SHOULDER_HALF_WIDTH + SKI_HAND_LATERAL_MARGIN),
        rig.preferred_hand_y,
        rig.preferred_hand_z,
    ]
}

/// The pole from the grip (Layer C, the owner's decision of 2026-12-08):
/// the pole follows the hand, and its tip is derived. A recorded divergence
/// from the web's planted tip (`setPlantTipWorld`), which held the tip on
/// the snow and solved the grip onto the pole's sphere about it.
///
/// The hand stays closed on the pole, so the pole hangs from the grip; its
/// tip trails straight behind the hand, in the plane of the arm's swing
/// (the arc is carried in the chest's sagittal plane, which pitches but
/// never yaws), and lies on the snow ([`geometry::SKI_CONTACT_Y`]) wherever the grip is no
/// higher than the pole's length above it. In the recovery the snow the
/// tip is laid on is lifted by [`SKI_POLE_CLEARANCE`] times the rig's
/// `pole_flight` (the web's channel for the pole off the snow), so the tip
/// leaves the snow at the finish and returns to it as the flight ends:
/// contact is where the lift is zero and the tip reaches the snow. A grip
/// higher than that hangs the pole straight down, off the snow.
///
/// The tip is not held in place: it slides on the snow as the hand moves,
/// and that slip is measured and reported, not tuned.
#[must_use]
pub fn skierg_pole_from_grip(rig: &SkiErgRigPose, grip: [f64; 3]) -> PolePlacement {
    use geometry::{SKI_CONTACT_Y, SKI_POLE_LENGTH};
    let snow = SKI_CONTACT_Y + SKI_POLE_CLEARANCE * rig.pole_flight.clamp(0.0, 1.0);
    let drop = ((grip[1] - snow) / SKI_POLE_LENGTH).clamp(-1.0, 1.0);
    let direction = [0.0, -drop, -(1.0 - drop * drop).sqrt()];
    let tip = add(grip, scale(direction, SKI_POLE_LENGTH));
    PolePlacement {
        root: grip,
        direction,
        // The rendered basket sits 0.026 m up-shaft from the tip (web
        // `pole.basket.position = tipLocalPoint + groundUp · 0.026`).
        basket: [tip[0], tip[1] + 0.026, tip[2]],
        tip,
    }
}

/// How far the snow the tip is laid on is lifted at full `pole_flight`,
/// metres: the tip's clearance in the recovery.
pub const SKI_POLE_CLEARANCE: f64 = 0.25;

/// The rig's SkiErg targets before the body is posed: each hand on the
/// web's authored shoulder arc (`skiPreferredHand`) and each pole from that
/// hand ([`skierg_pole_from_grip`]). The body solver places the hands on
/// its own arc from the posed shoulders and the poles from them; the
/// pelvis target is the hinging torso frame's origin, the carry the web
/// writes to `upper.position`, which the body solver lands the hip bone on.
fn skierg_targets(rig: &SkiErgRigPose) -> RigTargets {
    use geometry::SKI_FOOT;
    let left = skierg_pole_from_grip(rig, skierg_preferred_hand(rig, -1.0));
    let right = skierg_pole_from_grip(rig, skierg_preferred_hand(rig, 1.0));
    RigTargets {
        contacts: ContactTargets {
            pelvis: [0.0, rig.pelvis_y, rig.pelvis_z],
            left_hand: left.root,
            right_hand: right.root,
            left_foot: [-SKI_FOOT[0], SKI_FOOT[1], SKI_FOOT[2]],
            right_foot: [SKI_FOOT[0], SKI_FOOT[1], SKI_FOOT[2]],
        },
        poles: Some([left, right]),
        oar: None,
        ski: Some(*rig),
    }
}

fn bike_targets(rig: &BikeErgRigPose) -> RigTargets {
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
        poles: None,
        oar: None,
        ski: None,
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
    /// Hip bone to the pelvis target.
    pub pelvis: f64,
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
        let targets = rig_targets(&rig);
        let c = targets.contacts;
        assert!(
            (c.left_hand[0] + c.right_hand[0]).abs() < 1e-9
                && (c.left_hand[1] - c.right_hand[1]).abs() < 1e-9
        );
        assert_eq!(c.left_foot, [-0.12, 0.215, 0.75]);
        // Pelvis values are covered by the composed pose tests below.
        // With no sweep the hands sit inboard of the oarlocks, rolled only by
        // the neutral feather (−0.06 rad) about the pivot's z axis.
        let neutral = rig_targets(&rowplay_core::replay::rig_pose::reduced_pose(Sport::Rower));
        let hand = neutral.contacts.right_hand;
        let pivot = [0.88, 0.51, 0.28];
        let arm = (geometry::ROW_INBOARD_CONTACT.powi(2) + geometry::ROW_GRIP_DROP.powi(2)).sqrt();
        assert!((length(sub(hand, pivot)) - arm).abs() < 1e-9);
        assert!((hand[2] - 0.28).abs() < 1e-9, "a z-axis roll keeps z");
        assert!(
            hand[0] > 0.0 && hand[0] < 0.2,
            "inboard of the oarlock: {}",
            hand[0]
        );
        assert!((hand[1] - (0.51 - 0.04)).abs() < 0.06);
        assert!(targets.poles.is_none());
    }

    #[test]
    fn ski_poles_keep_their_length_and_the_hand_stays_in_reach() {
        for phase in [0.0, 0.7, 1.5, 3.0, 4.6, 6.0] {
            let pose = fallback_stroke_pose(Sport::Skierg, phase, 34.0);
            let rig = solve_rig_pose(Sport::Skierg, &pose, 0.0, false);
            let targets = rig_targets(&rig);
            let [left, right] = targets.poles.expect("poles");
            for (side, pole) in [(-1.0, left), (1.0, right)] {
                assert!(
                    (length(sub(pole.tip, pole.root)) - geometry::SKI_POLE_LENGTH).abs() < 1e-9,
                    "rigid pole"
                );
                assert!(pole.basket[1] > pole.tip[1], "basket sits up-shaft");
                assert!((length(pole.direction) - 1.0).abs() < 1e-9);
                assert!(pole.root[0] * side > 0.0, "hand on its own side");
                let SportRigPose::SkiErg(ski) = rig else {
                    panic!()
                };
                let shoulder = [side * 0.25, ski.shoulder_y, ski.shoulder_z];
                assert!(length(sub(pole.root, shoulder)) <= geometry::SKI_MAX_REACH + 1e-6);
            }
            assert_eq!(targets.contacts.left_hand, left.root);
        }
    }

    #[test]
    fn bike_feet_ride_the_pedals_and_the_pelvis_sits_over_the_bracket() {
        let pose = fallback_stroke_pose(Sport::Bike, 2.0, 85.0);
        let rig = solve_rig_pose(Sport::Bike, &pose, 12.0, false);
        let targets = rig_targets(&rig);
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
