// SPDX-License-Identifier: GPL-3.0-or-later
//! The rig's contact targets for one frame: where the rig wants the pelvis,
//! hands and feet, and the SkiErg poles, from the sport's rig pose
//! ([`rowplay_core::replay::rig_pose`]) placed on the rig geometry the web
//! and Studio share (`rowRig.ts`, `skiEquipment.ts`, `bikeRig.js`). The body
//! solver ([`super::body`]) closes the athlete onto them. Everything is in
//! rig-root space (ground at `y = 0`, the athlete facing `+z`), which is the
//! athlete's own glTF space.

use rowplay_core::replay::rig_pose::{BikeErgRigPose, RowerRigPose, SkiErgRigPose, SportRigPose};
use rowplay_core::replay::two_bone::{add, cross, dot, length, scale, solve_rigid_contact3d, sub};

use super::grip::smoothstep;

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

/// Project a skierg arm-bend hint perpendicular to the shoulder→hand chord
/// (web `setArmBendHint` tail): the solver's bend plane must not collapse
/// onto the limb's own line. Falls back to pure side-out when the
/// projection degenerates.
#[must_use]
fn project_bend_hint(hint: [f64; 3], shoulder: [f64; 3], hand: [f64; 3]) -> [f64; 3] {
    let chord = sub(hand, shoulder);
    let chord_len = length(chord);
    if chord_len > 1e-6 {
        let chord = scale(chord, 1.0 / chord_len);
        let along = dot(hint, chord);
        let projected = sub(hint, scale(chord, along));
        if dot(projected, projected) >= 1e-6 {
            return projected;
        }
    }
    [hint[0].signum() * 1.0, 0.25, 0.0]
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

/// The pole tip this frame for a hand carried at `desired_hand` (web
/// `placePoleArms`, from `setPlantTipWorld` to the contact lerp).
///
/// Phase 7.5 rewrite (web `placePoleArms` + `setPlantTipWorld`): the plant
/// anchor is fixed at the catch in course space, so in rig-local it only
/// rotates with the course turn (~5e-3 m drift over the contact window,
/// measured when the rig was ported); the carried tip is authored from
/// the technique-phase attitude, then rotated in DIRECTION space toward the
/// hand→plant ray so it converges exactly at contact — at contact the
/// hand→plant distance IS the pole length, so tip position and velocity are
/// continuous at both boundaries. The previous position lerp of a retreating
/// plant slid the basket ~2 m rearward through every pull (0.977 m at the
/// hand, visible on screen) and could pass underneath the hand — the web's
/// own rejected law (its comment records the measured 955 mm wrist snap).
pub(crate) fn skierg_pole_tip(rig: &SkiErgRigPose, side: f64, desired_hand: [f64; 3]) -> [f64; 3] {
    use geometry::{SKI_CONTACT_Y, SKI_POLE_LENGTH};
    // Plant anchor in rig-local under the course-turn rotation.
    let plant_basket = [
        rig.plant_course_turn_x(side),
        SKI_CONTACT_Y,
        rig.plant_course_turn_z(side),
    ];

    // Carried-tip attitude (web `poleAngle = degToRad(80 − sweep·57)` from
    // horizontal, snow-clearance clamped): the vertical drop and its
    // Pythagorean horizontal remainder keep the shaft exactly
    // `SKI_POLE_LENGTH`; trail behind the hand, splayed outboard so the two
    // shafts read separately.
    let attitude = rig.pole_attitude;
    let clearance = 0.015 + rig.pole_lift * 0.2;
    let desired_vertical = -attitude.sin() * SKI_POLE_LENGTH;
    let vertical = desired_vertical
        .max(SKI_CONTACT_Y + clearance - desired_hand[1])
        .min(SKI_POLE_LENGTH * 0.985);
    let horizontal = (SKI_POLE_LENGTH * SKI_POLE_LENGTH - vertical * vertical)
        .max(0.0)
        .sqrt();
    let lateral = side * 0.22;
    let forward = -(1.0 - lateral * lateral).max(0.0).sqrt();
    let carried_dir = [lateral, 0.0, forward];
    let free_basket = [
        desired_hand[0] + carried_dir[0] * horizontal,
        desired_hand[1] + vertical,
        desired_hand[2] + carried_dir[2] * horizontal,
    ];

    // Direction-space blend toward the plant: rotate the carried direction
    // onto the hand→plant ray by the angle between them, scaled by
    // (1 − flight) and the early-release fade. Antiparallel shafts rotate
    // through the stable lateral axis.
    let mut to_plant = sub(plant_basket, desired_hand);
    let to_plant_len = length(to_plant);
    let mut fore = normalised_or(sub(free_basket, desired_hand), [0.0, -1.0, 0.0]);
    if to_plant_len > 1e-4 && rig.pole_flight < 1.0 {
        to_plant = scale(to_plant, 1.0 / to_plant_len);
        let cosine = dot(fore, to_plant).clamp(-1.0, 1.0);
        let blend_angle = cosine.acos() * (1.0 - rig.pole_flight) * rig.release_fade;
        let mut axis = cross(fore, to_plant);
        if dot(axis, axis) < 1e-10 {
            axis = [side, 0.0, 0.0];
        }
        axis = normalised_or(axis, [0.0, -1.0, 0.0]);
        fore = crate::replay::equipment::rotate_vec(axis_angle(axis, blend_angle), fore);
    }
    let rotated_free = add(desired_hand, scale(fore, SKI_POLE_LENGTH));
    // Final contact lerp (web `tipWorld.lerpVectors`): the direction rotation
    // above has already converged the carried tip onto the hand→plant ray, so
    // this lerp is ~zero at the boundary and lands the tip exactly on the
    // plant at full contact — continuous in position and velocity at both
    // ends (the property the web's comment records; without the rotation step
    // the same lerp can pass underneath the hand and flip the shaft).
    add(
        rotated_free,
        scale(
            sub(plant_basket, rotated_free),
            rig.pole_contact.clamp(0.0, 1.0),
        ),
    )
}

/// The rigid pole from the solved grip to its snow tip.
pub(crate) fn skierg_pole(root: [f64; 3], tip: [f64; 3]) -> PolePlacement {
    PolePlacement {
        root,
        direction: normalised_or(sub(tip, root), [0.0, -1.0, 0.0]),
        // The rendered basket sits 0.026 m up-shaft from the tip (web
        // `pole.basket.position = tipLocalPoint + groundUp · 0.026`); the
        // (the web's rendered basket node).
        basket: [tip[0], tip[1] + 0.026, tip[2]],
        tip,
    }
}

/// The rig's SkiErg targets on the web's procedural pole layer: each hand
/// rides the rigid pole solved against the authored shoulder line (the
/// `placePoleArms` branch with no skin sampled). The body solver re-solves
/// the poles and hands from the posed shoulders; the pelvis target is the
/// hinging torso frame's origin, the carry the web writes to
/// `upper.position`, which the body solver lands the hip bone on.
fn skierg_targets(rig: &SkiErgRigPose) -> RigTargets {
    use geometry::{SKI_FOOT, SKI_MAX_REACH, SKI_POLE_LENGTH, SKI_SHOULDER_HALF_WIDTH};
    let place = |side: f64| -> PolePlacement {
        let desired_hand = skierg_preferred_hand(rig, side);
        let tip = skierg_pole_tip(rig, side, desired_hand);
        let shoulder = [
            side * SKI_SHOULDER_HALF_WIDTH,
            rig.shoulder_y,
            rig.shoulder_z,
        ];
        let (root, _feasible) = solve_rigid_contact3d(
            shoulder,
            desired_hand,
            tip,
            SKI_POLE_LENGTH,
            0.0,
            SKI_MAX_REACH,
        );
        skierg_pole(root, tip)
    };
    let left = place(-1.0);
    let right = place(1.0);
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

/// The SkiErg flight hang hold's weight this frame (web `placePoleArms`
/// `hangHold`): through the free-pole hang and early lift the elbow is pinned
/// below the shoulder→hand chord, faded out across the plant window so the
/// retrace hint carries the elbow into the next plant.
pub(crate) fn skierg_hang_hold(rig: &SkiErgRigPose) -> f64 {
    let cycle = rig.cycle_frac;
    let plant_flare = smoothstep(cycle, 0.82, 0.94).max(1.0 - smoothstep(cycle, 0.06, 0.16));
    rig.pole_flight
        * (1.0 - plant_flare)
        * smoothstep(cycle, 0.56, 0.7)
        * (1.0 - smoothstep(cycle, 0.76, 0.86))
        * 0.9
}

/// The SkiErg pole/arm closure's bend plane for a hand at `hand` (web
/// `setArmBendHint` + `applyHangHold`): the phase hint projected
/// perpendicular to the shoulder→hand chord, then — while the hang hold is
/// engaged — blended toward a below-chord direction. The hang direction
/// `(side·0.18, −1, 0)` is authored in the hinging torso frame, so it is
/// pitched into the rig root like the phase hint (see `grip_frames`).
pub(crate) fn skierg_arm_hint(
    raw_hint: [f64; 3],
    shoulder: [f64; 3],
    hand: [f64; 3],
    side: f64,
    hang_hold: f64,
    torso_pitch: f64,
) -> [f64; 3] {
    let hint = project_bend_hint(raw_hint, shoulder, hand);
    if hang_hold <= 1e-4 {
        return hint;
    }
    let chord = sub(hand, shoulder);
    if dot(chord, chord) < 1e-8 {
        return hint;
    }
    let chord = scale(chord, 1.0 / length(chord));
    let hang = [side * 0.18, -torso_pitch.cos(), -torso_pitch.sin()];
    let hang = sub(hang, scale(chord, dot(hang, chord)));
    if dot(hang, hang) < 1e-6 {
        return hint;
    }
    let hang = scale(hang, 1.0 / length(hang));
    let blended = add(hint, scale(sub(hang, hint), hang_hold));
    normalised_or(blended, hint)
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

fn normalised_or(v: [f64; 3], fallback: [f64; 3]) -> [f64; 3] {
    let len = length(v);
    if len.is_finite() && len > 1e-9 {
        scale(v, 1.0 / len)
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rowplay_core::models::Sport;
    use rowplay_core::replay::rig_pose::solve_rig_pose;
    use rowplay_core::replay::stroke_model::fallback_stroke_pose;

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
