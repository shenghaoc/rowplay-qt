// SPDX-License-Identifier: GPL-3.0-or-later
//! Posing the athlete for one frame (Phase 5b spec R2): the clip time from
//! the stroke pose (web `clipFraction`), the sampled clip over the rest pose,
//! then the contact pass — pelvis alignment and a two-bone solve on each arm
//! and leg toward the rig's contact targets (Studio
//! `ReplayAthleteContactSolver`, the web's `constrain`) — packed into the
//! frame bundle.
//!
//! Contact targets come from the sport's rig pose
//! ([`rowplay_core::replay::rig_pose`]) placed on the rig geometry the web
//! and Studio share (`rowRig.ts`, `skiEquipment.ts`, `bikeRig.js`); the ski
//! hands ride the rigid planted-pole solve. Everything is in rig-root space
//! (ground at `y = 0`, the athlete facing `+z`), which is the athlete's own
//! glTF space, so the contract's bend hints apply unrotated.

use rowplay_core::models::Sport;
use rowplay_core::replay::bike_equipment::HOOD_RADIUS;
use rowplay_core::replay::hand_grip::{HAND_FIST_CENTRE, HandFrame, hand_channel_centre};
use rowplay_core::replay::rig_pose::{BikeErgRigPose, RowerRigPose, SkiErgRigPose, SportRigPose};
use rowplay_core::replay::row_equipment::SCULL_GRIP_RADIUS;
use rowplay_core::replay::row_equipment::{
    FOREARM_LENGTH, UPPER_ARM_LENGTH, rower_requested_wrist_reach, solve_rower_oar_yaw,
};
use rowplay_core::replay::two_bone::{
    add, cross, dot, length, scale, solve_rigid_contact3d, solve3d, sub,
};
use rowplay_core::replay::wrist::{
    WristMetrics, WristRest, constrain_wrist_frame, grip_spin_angle, orient_hand_with_frame,
    pole_grip_freedom, refine_grip_spin_with_axis, refine_grip_tilt_with_frame,
};

use super::athlete::{AssetError, Athlete, Clip, LocalTransform};
use super::frame;
use super::grip::{
    GripFrame, ROWER_PALM_TILT, ROWER_PALM_TILT_COMFORT, SKI_FLAT_MAX_SPIN, SKI_PALM_TILT,
    SKI_PALM_TILT_COMFORT, smoothstep,
};

/// The web `clipFraction`: map the stroke cycle fraction onto the authored
/// clip so the source drive end lands on the clip's drive end.
#[must_use]
pub fn clip_fraction(
    cycle_frac: f64,
    phase: f64,
    source_drive_end: f64,
    authored_drive_end: f64,
) -> f64 {
    let phase_cycle =
        wrap_unit(if phase.is_finite() { phase } else { 0.0 } / std::f64::consts::TAU);
    let cycle = if cycle_frac.is_finite() {
        wrap_unit(cycle_frac)
    } else {
        phase_cycle
    };
    let source = (if source_drive_end.is_finite() {
        source_drive_end
    } else {
        0.4
    })
    .clamp(0.05, 0.95);
    let clip = (if authored_drive_end.is_finite() {
        authored_drive_end
    } else {
        0.5
    })
    .clamp(0.05, 0.95);
    if cycle < source {
        cycle / source * clip
    } else {
        clip + (cycle - source) / (1.0 - source) * (1.0 - clip)
    }
}

fn wrap_unit(value: f64) -> f64 {
    let wrapped = value - value.floor();
    if wrapped < 0.0 {
        wrapped + 1.0
    } else {
        wrapped
    }
}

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
    /// SkiErg: pole length.
    pub const SKI_POLE_LENGTH: f64 = 1.37;
    /// SkiErg: planted basket lateral offset and its height on the course.
    pub const SKI_PLANT_LATERAL: f64 = 0.46;
    /// See [`SKI_PLANT_LATERAL`].
    pub const SKI_CONTACT_Y: f64 = 0.055;
    /// SkiErg: the arm's reach the pole solve stays inside.
    pub const SKI_MAX_REACH: f64 = 0.49 + 0.47 - 0.02;
    /// SkiErg: pelvis carry at full height, the compression drop, and z.
    pub const SKI_PELVIS_Y: f64 = 0.72;
    /// See [`SKI_PELVIS_Y`].
    pub const SKI_PELVIS_COMPRESSION: f64 = 0.15;
    /// See [`SKI_PELVIS_Y`].
    pub const SKI_PELVIS_Z: f64 = 0.02;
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

/// Studio's hand reach shortfall the residual gate forgives (metres).
pub const GRIP_REACH_SHORTFALL_TOLERANCE: f64 = 0.08;
/// Studio's contact budgets: hands, soles / pelvis (metres).
pub const GRIP_CONTACT_BUDGET: f64 = 0.01;
/// See [`GRIP_CONTACT_BUDGET`].
pub const REACH_CONTACT_BUDGET: f64 = 0.12;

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
    /// groundUp · 0.026` — the fixture's `poleTipLeft/Right` oracle).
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
    /// Left and right poles (SkiErg only).
    pub poles: Option<[PolePlacement; 2]>,
    /// RowErg arm-authority inputs (RowErg only).
    pub oar: Option<RowerOarInputs>,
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
    }
}

fn skierg_targets(rig: &SkiErgRigPose) -> RigTargets {
    use geometry::{
        SKI_CONTACT_Y, SKI_FOOT, SKI_HAND_LATERAL_MARGIN, SKI_MAX_REACH, SKI_PELVIS_COMPRESSION,
        SKI_PELVIS_Y, SKI_PELVIS_Z, SKI_POLE_LENGTH, SKI_SHOULDER_HALF_WIDTH,
    };
    let place = |side: f64| -> PolePlacement {
        // Phase 7.5 rewrite (web `placePoleArms` + `setPlantTipWorld`):
        // the plant anchor is fixed at the catch in course space, so in
        // rig-local it only rotates with the course turn (~5e-3 m drift
        // over the contact window, pinned by the fixture's `poleTipLeft`);
        // the carried tip is authored from the technique-phase attitude,
        // then rotated in DIRECTION space toward the hand→plant ray so it
        // converges exactly at contact — at contact the hand→plant
        // distance IS the pole length, so tip position and velocity are
        // continuous at both boundaries. The previous position lerp of a
        // retreating plant slid the basket ~2 m rearward through every
        // pull (0.977 m at the hand, visible on screen) and could pass
        // underneath the hand — the web's own rejected law (its comment
        // records the measured 955 mm wrist snap).
        let desired_hand = [
            side * (SKI_SHOULDER_HALF_WIDTH + SKI_HAND_LATERAL_MARGIN),
            rig.preferred_hand_y,
            rig.preferred_hand_z,
        ];

        // Plant anchor in rig-local under the course-turn rotation.
        let plant_basket = [
            rig.plant_course_turn_x(side),
            SKI_CONTACT_Y,
            rig.plant_course_turn_z(side),
        ];

        // Carried-tip attitude (web `poleAngle = degToRad(80 − sweep·57)`
        // from horizontal, snow-clearance clamped): the vertical drop and
        // its Pythagorean horizontal remainder keep the shaft exactly
        // `SKI_POLE_LENGTH`; trail behind the hand, splayed outboard so
        // the two shafts read separately.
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

        // Direction-space blend toward the plant: rotate the carried
        // direction onto the hand→plant ray by the angle between them,
        // scaled by (1 − flight) and the early-release fade. Antiparallel
        // shafts rotate through the stable lateral axis.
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
        // Final contact lerp (web `tipWorld.lerpVectors`): the direction
        // rotation above has already converged the carried tip onto the
        // hand→plant ray, so this lerp is ~zero at the boundary and lands
        // the tip exactly on the plant at full contact — continuous in
        // position and velocity at both ends (the property the web's
        // comment records; without the rotation step the same lerp can
        // pass underneath the hand and flip the shaft).
        let blended = add(
            rotated_free,
            scale(
                sub(plant_basket, rotated_free),
                rig.pole_contact.clamp(0.0, 1.0),
            ),
        );
        // The rendered basket sits 0.026 m up-shaft from the tip (web
        // `pole.basket.position = tipLocalPoint + groundUp · 0.026`); the
        // fixture's `poleTipLeft` records that basket node.
        let basket_node = [blended[0], blended[1] + 0.026, blended[2]];

        let shoulder = [
            side * SKI_SHOULDER_HALF_WIDTH,
            rig.shoulder_y,
            rig.shoulder_z,
        ];
        let (root, _feasible) = solve_rigid_contact3d(
            shoulder,
            desired_hand,
            blended,
            SKI_POLE_LENGTH,
            0.0,
            SKI_MAX_REACH,
        );
        PolePlacement {
            root,
            direction: normalised_or(sub(blended, root), [0.0, -1.0, 0.0]),
            basket: basket_node,
            tip: blended,
        }
    };
    let left = place(-1.0);
    let right = place(1.0);
    RigTargets {
        contacts: ContactTargets {
            pelvis: [
                0.0,
                SKI_PELVIS_Y - rig.hip_compression.clamp(0.0, 1.0) * SKI_PELVIS_COMPRESSION,
                SKI_PELVIS_Z,
            ],
            left_hand: left.root,
            right_hand: right.root,
            left_foot: [-SKI_FOOT[0], SKI_FOOT[1], SKI_FOOT[2]],
            right_foot: [SKI_FOOT[0], SKI_FOOT[1], SKI_FOOT[2]],
        },
        poles: Some([left, right]),
        oar: None,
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

impl Residuals {
    /// Studio's usability gate: hands inside the grip budget plus the
    /// forgiven reach shortfall, soles and pelvis inside the reach budget.
    #[must_use]
    pub fn is_usable(&self) -> bool {
        let values = [
            self.left_hand,
            self.right_hand,
            self.left_foot,
            self.right_foot,
            self.pelvis,
        ];
        values.iter().all(|v| v.is_finite())
            && self.left_hand.max(self.right_hand)
                <= GRIP_CONTACT_BUDGET + GRIP_REACH_SHORTFALL_TOLERANCE
            && self.left_foot.max(self.right_foot) <= REACH_CONTACT_BUDGET
            && self.pelvis <= REACH_CONTACT_BUDGET
    }
}

/// The posed skeleton: every joint's local transform plus the residuals.
#[derive(Debug, Clone, PartialEq)]
pub struct Posed {
    /// Local transforms, skin order.
    pub locals: Vec<LocalTransform>,
    /// Contact residuals.
    pub residuals: Residuals,
    /// Per-hand wrist metrics (left, right) from the budget pass.
    pub wrist: [WristMetrics; 2],
    /// RowErg only: the composed oar yaws (left, right) solved from the arm's
    /// requested reach (web `placeArms` → `rowRig.solveRowerOarYaw`). The
    /// renderer packs these as the oar rotations; `oar_sweep` alone is only
    /// the solve's branch fallback.
    pub oar_yaw: Option<[f64; 2]>,
    /// BikeErg, modelled athletes only (ADR 0020): the forward hip hinge
    /// solved from the athlete's reach, radians. `None` for V4.
    pub hip_hinge: Option<f64>,
}

/// Reach adaptation for a modelled athlete (ADR 0020).
///
/// The web's motion and contact targets are sized for the web's hero
/// athlete, whose shoulder-to-wrist length is not a person's. The modelled
/// athlete keeps the contract's meaning and adapts its size from its own
/// measured reach. The web reference rig (the web's hero athlete without
/// its mesh, used by the parity tests) takes none of these paths: on it the
/// solver keeps the web's motion exactly.
pub mod adaptation {
    use rowplay_core::models::Sport;

    /// SkiErg: how far past opposite the arm is still read as past
    /// opposite about the pole's shaft, a quarter turn. Past that it is
    /// read as coming round the other way, like the web's angle.
    ///
    /// An angle about the shaft has to be cut somewhere on the circle, and
    /// a hand turned from one side of the cut lands a full turn from a hand
    /// turned from the other. The web cuts at opposite (the arm's side
    /// exactly opposite the square grip's hand). That is where the
    /// athlete's arm is through the release: the wrist moved 102.3 mm in
    /// one step there. The cut has to keep two angles apart: opposite,
    /// which the arm reaches from its own side, and the square grip a full
    /// turn on. A quarter turn past opposite is halfway between them, so it
    /// is as far as a cut can be from both. It is not fitted to the motion.
    /// Measured over the dense sweep, hinge trials included: the arm's side
    /// stays between 39.6 degrees short of square and 7.3 degrees past
    /// opposite, at least 50 degrees from the cut on either side.
    pub const SKI_SPIN_PAST_OPPOSITE: f64 = std::f64::consts::FRAC_PI_2;

    /// The web reference rig's arm reach per sport, metres: upper arm plus
    /// forearm plus the distance from the wrist to the sport's grip channel
    /// centre, at rest. `the_reference_reach_is_the_web_rigs_measured_reach`
    /// derives these from `tests/fixtures/web-reference-rig.glb`.
    #[must_use]
    pub fn reference_arm_reach(sport: Sport) -> f64 {
        match sport {
            Sport::Rower => REFERENCE_REACH_ROWER,
            Sport::Skierg => REFERENCE_REACH_SKIERG,
            Sport::Bike => REFERENCE_REACH_BIKE,
        }
    }
    /// See [`reference_arm_reach`].
    pub const REFERENCE_REACH_ROWER: f64 = 0.801_855_477_285_968_5;
    /// See [`reference_arm_reach`].
    pub const REFERENCE_REACH_SKIERG: f64 = 0.807_784_273_914_399_2;
    /// See [`reference_arm_reach`].
    pub const REFERENCE_REACH_BIKE: f64 = 0.806_711_490_900_320_5;
    /// The largest fraction of its reach that the web reference rig uses on
    /// the BikeErg bar over the cycle (shoulder-to-grip distance over reach). The hip hinge
    /// gives a modelled athlete the same arm extension.
    pub const BIKE_REFERENCE_EXTENSION: f64 = 0.978_530_576_426_840_5;
    /// The web's margin inside the arm's reach for the SkiErg pole solve
    /// (`SKI_MAX_REACH` is the rig's arm less 0.02 m).
    pub const SKI_REACH_MARGIN: f64 = 0.02;
    /// Plausibility bound of the BikeErg hip hinge: the torso angle from
    /// the horizontal, hip joint centre to shoulder joint centre, never
    /// goes below this. 40 degrees is the lower edge of the "fitness
    /// cyclists" range (40 to 50 degrees, hands on the hoods) in Holliday
    /// and Swart, "Anthropometrics, flexibility and training history as
    /// determinants for bicycle configuration", Sports Medicine and Health
    /// Science 3(2), 2021, Table 2 (after Pruitt and Matheny 2006), which
    /// defines the angle between those two joint centres.
    pub const BIKE_MIN_TORSO_ANGLE: f64 = 40.0 * std::f64::consts::PI / 180.0;
    /// Plausibility bound of the SkiErg hip hinge: the hip angle (shoulder
    /// midpoint, hip joint midpoint, knee midpoint) the hinge may move
    /// toward, radians. 92 degrees is the smallest mean minimum during the
    /// poling phase and 148 degrees the largest mean angle at its start, in
    /// Lindinger, Holmberg, Stöggl and Müller, "Different technical
    /// strategies and biomechanical aspects of double poling in elite
    /// cross-country skiing", ISBS 2005 (Beijing), pp. 206-209, Table 1:
    /// eleven elite skiers double poling on roller skis at 85 % of maximal
    /// velocity, hip angle by goniometer. It is double poling, the movement
    /// the SkiErg trains, not a measurement on a SkiErg; Concept2's
    /// technique pages give no angle.
    ///
    /// The bound is one-sided, because the web's own motion already holds
    /// the hip angle under the range for part of the cycle (the reference
    /// rig: 58.6 to 101.3 degrees). The hinge flexes the trunk only while
    /// the angle stays at or over the least, and extends it only while the
    /// angle stays at or under the most. It never moves the angle away
    /// from the range.
    pub const SKI_HIP_ANGLE_RANGE: (f64, f64) = (
        92.0 * std::f64::consts::PI / 180.0,
        148.0 * std::f64::consts::PI / 180.0,
    );
}

#[derive(Debug, Clone, Copy)]
struct Binding {
    upper: usize,
    lower: usize,
    terminal: usize,
    offset: [f64; 3],
    bend_hint: [f64; 3],
}

/// The hand contact point the arm chain actually closes on, per sport (web
/// `gripEffectorOffsets` in `renderer3d.ts`).
///
/// The V4 contract's authored hand offsets are the **palm surface** points
/// (`v4LeftHand` = [−0.08, −0.01, 0.035], the `HAND_PALM_CONTACT` the grip
/// channel was fitted from). The web's controller overrides them before the
/// contact pass: SkiErg drives the fitted **fist-channel centre** ("the centre
/// of the closed fist onto the shaft, not the authored palm-surface point: the
/// latter lays the pole across the knuckles and the fingers shut beside it
/// instead of around it"), RowErg and BikeErg drive the **channel centre** for
/// their equipment radius, and the feet keep the authored sole offsets.
///
/// Porting the authored palm offsets instead had two measured consequences
/// (issue #40, ranking 13):
///
/// 1. The hand never closed on its grip: with the web's own target the port
///    sat 5–10 cm short of it through the SkiErg contact window (0.090 at
///    step 518 rising to 0.102 at 528), while the web V4 hero chain drives
///    its fist-channel centre onto that target to `0.0000007` m at every step
///    of the same 2000-step sweep.
/// 2. The wrist refinements' ±π snaps displaced the hand further: the
///    angular change moves the *terminal bone origin* by `|Δ(R·offset)|`, and
///    the palm offset is 0.0874 m against the fist centre's 0.0427 m, so the
///    same world-frame change swings the origin roughly twice as far.
fn effective_hand_offset(sport: Sport, side: f64, authored: [f64; 3]) -> [f64; 3] {
    let offset = match sport {
        // Mirrored exactly as the web's override is: x by side, y/z unchanged.
        Sport::Skierg => [
            side * HAND_FIST_CENTRE[0],
            HAND_FIST_CENTRE[1],
            HAND_FIST_CENTRE[2],
        ],
        Sport::Rower => hand_channel_centre(SCULL_GRIP_RADIUS, side),
        Sport::Bike => hand_channel_centre(HOOD_RADIUS, side),
    };
    if offset.iter().all(|value| value.is_finite()) {
        offset
    } else {
        authored
    }
}

/// Build one hand's wrist rest frame from the athlete's rest hierarchy
/// (web `wristRest` construction): the twist axis is the hand joint's own
/// offset in its parent (the forearm), the rest orientation is aligned so
/// the hand's long axis continues that bone axis, and flexion/deviation
/// complete the triad off the curl axis.
fn build_wrist_rest(athlete: &Athlete, hand: usize, side: f64) -> WristRest {
    let frame = athlete.hand_frame(side);
    let rest = &athlete.joints[hand];
    let bone_axis_local = normalised_or(rest.translation, [0.0, 1.0, 0.0]);
    let mut hand_rest = rest.rotation;
    let long_in_forearm = rotate(hand_rest, frame.long_axis);
    let align = rotation_between(long_in_forearm, bone_axis_local);
    hand_rest = normalise(quat_mul(align, hand_rest));
    let mut flex = rotate(hand_rest, frame.curl_axis);
    let along = dot(flex, bone_axis_local);
    flex = [
        flex[0] - bone_axis_local[0] * along,
        flex[1] - bone_axis_local[1] * along,
        flex[2] - bone_axis_local[2] * along,
    ];
    let flex_axis_local = normalised_or(flex, [1.0, 0.0, 0.0]);
    let dev = cross(bone_axis_local, flex_axis_local);
    let deviation_axis_local = normalised_or(dev, [0.0, 0.0, 1.0]);
    WristRest {
        hand_rest,
        bone_axis_local,
        forearm_axis_local: bone_axis_local,
        flex_axis_local,
        deviation_axis_local,
    }
}

/// The per-athlete solver plan: hierarchy order and the four contact chains.
#[derive(Debug, Clone)]
pub struct PoseSolver {
    parent: Vec<Option<usize>>,
    order: Vec<usize>,
    hips: usize,
    semantic: Vec<usize>,
    /// left hand, right hand, left foot, right foot.
    bindings: [Binding; 4],
    /// Wrist rest frames (left, right) the budget pass measures against.
    wrists: [WristRest; 2],
    /// Measured axes in each athlete hand's own rest basis.
    hands: [HandFrame; 2],
    /// How obliquely each closed hand holds a pole, radians
    /// (`Athlete::closed_grip_obliquity`; 0 on the web reference rig).
    pole_obliquity: [f64; 2],
    modelled_hands: bool,
}

impl PoseSolver {
    /// Parent joint index (test/debug FK reconstruction).
    #[must_use]
    pub fn parent_of(&self, joint: usize) -> Option<usize> {
        self.parent.get(joint).copied().flatten()
    }

    /// The elbow (lower) joint index for hand binding `index`
    /// (test/debug FK reconstruction).
    #[must_use]
    pub fn elbow_index(&self, index: usize) -> usize {
        self.bindings[index].lower
    }

    /// Build the plan for `athlete` (hierarchy order, contact chains).
    ///
    /// # Errors
    /// A contact bone without two ancestors, or a broken hierarchy.
    pub fn new(athlete: &Athlete) -> Result<Self, AssetError> {
        let parent: Vec<Option<usize>> = athlete.joints.iter().map(|joint| joint.parent).collect();
        let mut order = Vec::with_capacity(parent.len());
        let mut queue: Vec<usize> = (0..parent.len()).filter(|&i| parent[i].is_none()).collect();
        let mut cursor = 0;
        while cursor < queue.len() {
            let index = queue[cursor];
            cursor += 1;
            order.push(index);
            queue.extend((0..parent.len()).filter(|&child| parent[child] == Some(index)));
        }
        if order.len() != parent.len() {
            return Err(AssetError::Athlete("cyclic joint hierarchy".to_owned()));
        }
        let hips = *athlete
            .semantic
            .first()
            .ok_or_else(|| AssetError::Athlete("no semantic bones".to_owned()))?;
        let binding = |role: &str, hint: [f64; 3]| -> Result<Binding, AssetError> {
            let (bone, _, offset) = athlete
                .contacts
                .iter()
                .find(|(_, contact_role, _)| contact_role == role)
                .ok_or_else(|| AssetError::Athlete(format!("no {role} contact")))?;
            let terminal = athlete
                .joint_index(bone)
                .ok_or_else(|| AssetError::Athlete(format!("{role} names unknown bone {bone}")))?;
            let lower = parent[terminal]
                .ok_or_else(|| AssetError::Athlete(format!("{role} chain too short at {bone}")))?;
            let upper = parent[lower].ok_or_else(|| {
                AssetError::Athlete(format!("{role} chain too short above {bone}"))
            })?;
            Ok(Binding {
                upper,
                lower,
                terminal,
                offset: *offset,
                bend_hint: hint,
            })
        };
        // Studio's anatomical bend planes, remapped from its +90° X workspace
        // back into glTF space ((x, y, z)_ws → (x, z, −y)): elbows out, back
        // and slightly down; knees out and forward.
        let bindings = [
            binding("left-hand", [-0.65, -0.22, -0.70])?,
            binding("right-hand", [0.65, -0.22, -0.70])?,
            binding("left-foot", [-0.12, 0.18, 0.90])?,
            binding("right-foot", [0.12, 0.18, 0.90])?,
        ];
        Ok(PoseSolver {
            parent,
            order,
            hips,
            semantic: athlete.semantic.clone(),
            bindings,
            wrists: [
                build_wrist_rest(athlete, bindings[0].terminal, -1.0),
                build_wrist_rest(athlete, bindings[1].terminal, 1.0),
            ],
            hands: [athlete.hand_frame(-1.0), athlete.hand_frame(1.0)],
            pole_obliquity: [
                athlete.closed_grip_obliquity(-1.0),
                athlete.closed_grip_obliquity(1.0),
            ],
            modelled_hands: !athlete.hand_calibration.is_empty(),
        })
    }

    /// Whether this athlete takes the ADR 0020 reach adaptation (the
    /// modelled athlete does; the web reference rig does not).
    #[must_use]
    pub fn adapts_to_reach(&self) -> bool {
        self.modelled_hands
    }

    /// The arm reach per hand (left, right) for `sport`, metres: upper arm
    /// plus forearm plus the distance from the wrist to the sport's grip
    /// channel centre, from the rest skeleton.
    #[must_use]
    pub fn arm_reach(&self, athlete: &Athlete, sport: Sport) -> [f64; 2] {
        let one = |index: usize, side: f64| {
            let binding = &self.bindings[index];
            length(athlete.joints[binding.lower].translation)
                + length(athlete.joints[binding.terminal].translation)
                + length(self.hand_offset(sport, side, binding.offset))
        };
        [one(0, -1.0), one(1, 1.0)]
    }

    /// The rig's targets adapted to a modelled athlete's reach (ADR 0020).
    /// V4, and every sport but the SkiErg, get `targets` back unchanged.
    ///
    /// SkiErg: the web's hand arc is sized for the rig's arm. Each hand
    /// target is scaled toward the athlete's own shoulder by the ratio of
    /// its reach to the reference reach, then put back on the rigid pole:
    /// the nearest point at pole length from the tip that the arm reaches.
    /// The pole tips, and so the plants and baskets, stay where the web
    /// puts them.
    ///
    /// "Reaches" is the arm with its hand as it holds the pole. The reach
    /// of [`Self::arm_reach`] counts the wrist-to-grip distance in line
    /// with the arm, and a hand closed on a pole is not in line with it:
    /// its long axis lies across the shaft. Late in the pull the grip was
    /// on that sphere and up to 26 mm past what the closed hand reaches
    /// (measured 2026-12-02), and the hip hinge took the whole difference
    /// inside five steps of 2000. So the sphere shrinks, by the smallest
    /// amount, until the solver's own first arm solve closes
    /// ([`Self::ski_one_arm_demand`], the hinge's own measure). `frames`
    /// gives the grip frames for a pair of pole placements
    /// (`grip::grip_frames` for this stroke).
    #[must_use]
    pub fn adapt_targets(
        &self,
        athlete: &Athlete,
        sport: Sport,
        clip: &Clip,
        clip_time: f64,
        targets: &RigTargets,
        frames: &dyn Fn([PolePlacement; 2]) -> [GripFrame; 2],
    ) -> RigTargets {
        let mut out = *targets;
        let (true, Sport::Skierg, Some(mut poles)) = (self.modelled_hands, sport, out.poles) else {
            return out;
        };
        let mut work = Workspace::new(athlete.sample(clip, clip_time), &self.parent, &self.order);
        let shift = sub(targets.contacts.pelvis, work.world_pos[self.hips]);
        work.locals[self.hips].translation = add(work.locals[self.hips].translation, shift);
        work.recompute_subtree(self.hips);
        let reach = self.arm_reach(athlete, sport);
        let reference = adaptation::reference_arm_reach(sport);
        for index in 0..2 {
            let shoulder = work.world_pos[self.bindings[index].upper];
            let ratio = (reach[index] / reference).min(1.0);
            let desired = add(shoulder, scale(sub(poles[index].root, shoulder), ratio));
            let binding = Binding {
                offset: self.hand_offset(
                    sport,
                    if index == 0 { -1.0 } else { 1.0 },
                    self.bindings[index].offset,
                ),
                ..self.bindings[index]
            };
            // The pole with its grip inside the in-line reach less `cut`,
            // and how much of its reach the arm then needs.
            let placed = |cut: f64| {
                let mut pole = poles[index];
                let (root, _feasible) = solve_rigid_contact3d(
                    shoulder,
                    desired,
                    pole.tip,
                    geometry::SKI_POLE_LENGTH,
                    0.0,
                    reach[index] - adaptation::SKI_REACH_MARGIN - cut,
                );
                pole.root = root;
                pole.direction = normalised_or(sub(pole.tip, root), pole.direction);
                pole
            };
            let demand = |pole: PolePlacement| {
                let mut pair = poles;
                pair[index] = pole;
                let frame = frames(pair)[index];
                let mut trial = work.copy();
                self.ski_one_arm_demand(&mut trial, &binding, index, pole.root, &frame)
            };
            let mut pole = placed(0.0);
            if demand(pole) > 1.0 {
                // Anywhere from the in-line reach down to the shoulder.
                let (mut low, mut high) = (0.0, reach[index] - adaptation::SKI_REACH_MARGIN);
                for _ in 0..40 {
                    let middle = 0.5 * (low + high);
                    if demand(placed(middle)) > 1.0 {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                pole = placed(high);
            }
            poles[index] = pole;
        }
        out.contacts.left_hand = poles[0].root;
        out.contacts.right_hand = poles[1].root;
        out.poles = Some(poles);
        out
    }

    /// The unrefined grip-channel orientation of one hand (web
    /// `orientHandToGripChannel`), before the sport's wrist refinements.
    fn channel_orientation(&self, side: f64, frame: &GripFrame) -> [f64; 4] {
        let hand_frame = self.hands[usize::from(side >= 0.0)];
        let roll_local = frame.palm_roll.then_some(hand_frame.palm_normal);
        orient_hand_with_frame(
            frame.base,
            side,
            frame.radius,
            frame.shaft_thumbward,
            frame.roll_reference,
            roll_local,
            hand_frame,
        )
    }

    /// The SkiErg hand on its pole for a forearm direction.
    ///
    /// The web reference rig keeps the web's law verbatim
    /// (`refineGripSpinForWrist` then `refineGripTiltForWrist`): a spin
    /// about the shaft of at most 48 degrees and a tilt in the palm of at
    /// most 0.65 rad, both fitted to the web's hero athlete. On the
    /// modelled athlete that law left the wrist far outside its normal
    /// range (extension 139.8 degrees at the release), and its two signed
    /// angles wrap where the athlete's arm sits (102.3 mm and 73.2 mm in
    /// one step).
    ///
    /// The modelled athlete takes the pole's own freedom instead
    /// ([`pole_grip`]). `reach` is the side the arm comes to the grip from
    /// ([`reach_direction`]).
    fn ski_refined(
        &self,
        side: f64,
        mut desired: [f64; 4],
        hand_frame: HandFrame,
        frame: &GripFrame,
        forearm: [f64; 3],
        reach: [f64; 3],
    ) -> [f64; 4] {
        let shaft = frame.shaft_thumbward;
        if self.modelled_hands {
            let oblique = self.pole_obliquity[usize::from(side >= 0.0)];
            return pole_grip(side, desired, hand_frame, frame, forearm, reach, oblique);
        }
        let along = dot(forearm, shaft);
        let across = length(sub(forearm, scale(shaft, along)));
        let weight = smoothstep(across, 0.12, 0.35);
        if weight > 1e-4 {
            desired = refine_grip_spin_with_axis(
                desired,
                hand_frame.long_axis,
                shaft,
                forearm,
                SKI_FLAT_MAX_SPIN * weight,
            );
        }
        refine_grip_tilt_with_frame(
            desired,
            hand_frame,
            forearm,
            SKI_PALM_TILT_COMFORT,
            SKI_PALM_TILT,
            1.0,
        )
    }

    /// The forearm direction the SkiErg wrist refinements read, after the
    /// arm's first position solve on `work`.
    ///
    /// The web reads the first solve's forearm and keeps it for the frame.
    /// On a modelled athlete the grip frame then turns the hand about the
    /// pole, the wrist moves with it, and the arm re-solves to a forearm
    /// the frame was not made for (measured: made for 32 degrees between
    /// forearm and pole, drawn at 9.5, and the wrist 71 degrees ulnar). So
    /// the athlete's forearm is the one the frame and the arm agree on:
    /// orient, re-solve and average with the last, until it stops moving.
    fn settled_pole_forearm(
        &self,
        work: &Workspace<'_>,
        binding: &Binding,
        side: f64,
        frame: &GripFrame,
        target: [f64; 3],
        measured: (f64, f64),
    ) -> [f64; 3] {
        let mut forearm = normalised_or(
            sub(
                work.world_pos[binding.terminal],
                work.world_pos[binding.lower],
            ),
            [0.0, -1.0, 0.0],
        );
        if !self.modelled_hands {
            return forearm;
        }
        let index = usize::from(side >= 0.0);
        let shoulder = work.world_pos[binding.upper];
        let reach = reach_direction(work, binding, frame, target, measured);
        let hint = project_bend_hint(frame.ski_bend_hint, shoulder, target);
        let s = work.world_scale[binding.terminal];
        let offset = [
            binding.offset[0] * s[0],
            binding.offset[1] * s[1],
            binding.offset[2] * s[2],
        ];
        let square = self.channel_orientation(side, frame);
        let (first, second) = measured;
        let maximum = first + second - LIMB_REACH_MARGIN;
        let minimum = (first - second).abs() + LIMB_REACH_MARGIN;
        for _ in 0..POLE_FOREARM_PASSES {
            let hand = self.ski_refined(side, square, self.hands[index], frame, forearm, reach);
            // The limb solve's own arithmetic (`solve_limb_measured`).
            let wrist = sub(target, rotate(hand, offset));
            let chord = sub(wrist, shoulder);
            let distance = length(chord);
            let wrist = if distance > 1e-6 {
                add(
                    shoulder,
                    scale(chord, distance.clamp(minimum, maximum) / distance),
                )
            } else {
                wrist
            };
            let elbow = solve3d(shoulder, wrist, first, second, hint).joint;
            let solved = normalised_or(sub(wrist, elbow), forearm);
            let next = normalised_or(add(forearm, solved), forearm);
            let moved = length(sub(next, forearm));
            forearm = next;
            if moved < 1e-12 {
                break;
            }
        }
        forearm
    }

    /// SkiErg: how much of its reach the longer-stretched arm needs with
    /// the trunk flexed by `angle` about the hip bone: shoulder-to-wrist
    /// distance over the limb solve's own limit, so above 1 the hand
    /// cannot close.
    ///
    /// It runs the solver's own first arm solve on a copy of the pose and
    /// reads the forearm from it, as the wrist refinements do. An estimate
    /// from the shoulder-to-wrist chord differed from the solved wrist and
    /// left up to 3.6 mm open.
    fn ski_arm_demand(
        &self,
        work: &Workspace<'_>,
        bindings: &[Binding; 4],
        targets: &ContactTargets,
        frames: &[GripFrame; 2],
        angle: f64,
    ) -> f64 {
        let mut trial = work.copy();
        if angle != 0.0 {
            let world = quat_mul(
                axis_angle([1.0, 0.0, 0.0], angle),
                trial.world_rot[self.hips],
            );
            trial.set_world_rotation(self.hips, world);
        }
        let mut worst = 0.0f64;
        for (index, target) in [(0usize, targets.left_hand), (1, targets.right_hand)] {
            worst = worst.max(self.ski_one_arm_demand(
                &mut trial,
                &bindings[index],
                index,
                target,
                &frames[index],
            ));
        }
        worst
    }

    /// [`Self::ski_arm_demand`] for one arm, on `trial` as it stands. It
    /// solves that arm on `trial`.
    fn ski_one_arm_demand(
        &self,
        trial: &mut Workspace<'_>,
        binding: &Binding,
        index: usize,
        target: [f64; 3],
        frame: &GripFrame,
    ) -> f64 {
        let side = if index == 0 { -1.0 } else { 1.0 };
        {
            let shoulder = trial.world_pos[binding.upper];
            let measured = (
                length(sub(trial.world_pos[binding.lower], shoulder)),
                length(sub(
                    trial.world_pos[binding.terminal],
                    trial.world_pos[binding.lower],
                )),
            );
            let (clamped, _) = trial.clamp_hand_target(binding, target);
            let hint = project_bend_hint(frame.ski_bend_hint, shoulder, clamped);
            trial.solve_limb_measured(binding, clamped, hint, Some(measured), true);
            let forearm = self.settled_pole_forearm(trial, binding, side, frame, target, measured);
            let refined = self.ski_refined(
                side,
                self.channel_orientation(side, frame),
                self.hands[index],
                frame,
                forearm,
                reach_direction(trial, binding, frame, target, measured),
            );
            let s = trial.world_scale[binding.terminal];
            let offset = [
                binding.offset[0] * s[0],
                binding.offset[1] * s[1],
                binding.offset[2] * s[2],
            ];
            let wrist = sub(target, rotate(refined, offset));
            let limit = measured.0 + measured.1 - LIMB_REACH_MARGIN;
            length(sub(wrist, shoulder)) / limit
        }
    }

    /// SkiErg: the hip angle (shoulders, hip joints, knees; degrees of
    /// arc in radians) with the trunk flexed by `angle` and the feet
    /// re-closed on the skis.
    fn ski_hip_angle(
        &self,
        work: &Workspace<'_>,
        bindings: &[Binding; 4],
        targets: &ContactTargets,
        angle: f64,
    ) -> f64 {
        let mut trial = work.copy();
        let world = quat_mul(
            axis_angle([1.0, 0.0, 0.0], angle),
            trial.world_rot[self.hips],
        );
        trial.set_world_rotation(self.hips, world);
        trial.solve_limb_contact(&bindings[2], targets.left_foot);
        trial.solve_limb_contact(&bindings[3], targets.right_foot);
        let mid = |a: usize, b: usize| scale(add(trial.world_pos[a], trial.world_pos[b]), 0.5);
        let hip = mid(bindings[2].upper, bindings[3].upper);
        let trunk = normalised_or(
            sub(mid(bindings[0].upper, bindings[1].upper), hip),
            [0.0, 1.0, 0.0],
        );
        let thigh = normalised_or(
            sub(mid(bindings[2].lower, bindings[3].lower), hip),
            [0.0, -1.0, 0.0],
        );
        dot(trunk, thigh).clamp(-1.0, 1.0).acos()
    }

    /// SkiErg, modelled athletes (ADR 0020): the smallest trunk turn about
    /// the hip bone (radians; flexion positive, extension negative) that
    /// brings both arms inside their reach of the grips, on top of the arc
    /// scale. The pelvis and the poles stay where the web puts them, and
    /// the legs re-close on the skis.
    ///
    /// The direction is the one that shortens the demand. The size is
    /// bounded by [`adaptation::SKI_HIP_ANGLE_RANGE`], read on the hip
    /// angle after the legs re-close. Where the bound stops the hinge
    /// short, it returns the bound and the residual stays open.
    fn solve_ski_hip_hinge(
        &self,
        work: &Workspace<'_>,
        bindings: &[Binding; 4],
        targets: &ContactTargets,
        frames: &[GripFrame; 2],
    ) -> f64 {
        let demand = |angle: f64| self.ski_arm_demand(work, bindings, targets, frames, angle);
        let limit = 1.0;
        if demand(0.0) <= limit {
            return 0.0;
        }
        let hip = |angle: f64| self.ski_hip_angle(work, bindings, targets, angle);
        let (least, most) = adaptation::SKI_HIP_ANGLE_RANGE;
        // Flexing forward closes the hip angle; extending opens it.
        let direction = if demand(0.01) < demand(-0.01) {
            1.0
        } else {
            -1.0
        };
        let allowed = |size: f64| {
            let angle = hip(direction * size);
            if direction > 0.0 {
                angle >= least
            } else {
                angle <= most
            }
        };
        let mut bound = 0.0;
        if allowed(0.0) {
            let (mut low, mut high) = (0.0, std::f64::consts::FRAC_PI_2);
            for _ in 0..30 {
                let mid = 0.5 * (low + high);
                if allowed(mid) {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            bound = low;
        }
        if demand(direction * bound) > limit {
            return direction * bound;
        }
        let (mut low, mut high) = (0.0, bound);
        for _ in 0..40 {
            let mid = 0.5 * (low + high);
            if demand(direction * mid) <= limit {
                high = mid;
            } else {
                low = mid;
            }
        }
        direction * high
    }

    /// The smallest forward hip hinge (radians, about the lateral axis
    /// through the hip bone) that brings both shoulders within the
    /// reference arm extension of their bar targets, bounded by
    /// [`adaptation::BIKE_MIN_TORSO_ANGLE`].
    fn solve_bike_hip_hinge(
        &self,
        work: &Workspace<'_>,
        bindings: &[Binding; 4],
        targets: &ContactTargets,
    ) -> f64 {
        let pivot = work.world_pos[self.hips];
        let turned = |point: [f64; 3], angle: f64| {
            add(
                pivot,
                rotate(axis_angle([1.0, 0.0, 0.0], angle), sub(point, pivot)),
            )
        };
        let reach = |binding: &Binding| {
            length(work.locals[binding.lower].translation)
                + length(work.locals[binding.terminal].translation)
                + length(binding.offset)
        };
        let shoulders = [
            work.world_pos[bindings[0].upper],
            work.world_pos[bindings[1].upper],
        ];
        let hands = [targets.left_hand, targets.right_hand];
        let limits = [
            reach(&bindings[0]) * adaptation::BIKE_REFERENCE_EXTENSION,
            reach(&bindings[1]) * adaptation::BIKE_REFERENCE_EXTENSION,
        ];
        let reaches = |angle: f64| {
            (0..2).all(|i| length(sub(hands[i], turned(shoulders[i], angle))) <= limits[i])
        };
        // Hip joint centres: the parents' origins of the two leg chains.
        let hip_joints = [
            work.world_pos[bindings[2].upper],
            work.world_pos[bindings[3].upper],
        ];
        let torso_angle = |angle: f64| {
            let hip = scale(
                add(turned(hip_joints[0], angle), turned(hip_joints[1], angle)),
                0.5,
            );
            let shoulder = scale(
                add(turned(shoulders[0], angle), turned(shoulders[1], angle)),
                0.5,
            );
            let rise = sub(shoulder, hip);
            rise[1].atan2(rise[2].abs())
        };
        if reaches(0.0) {
            return 0.0;
        }
        // The plausibility bound first: the largest hinge that keeps the
        // torso at or above the minimum angle.
        let mut bound = 0.0;
        if torso_angle(0.0) > adaptation::BIKE_MIN_TORSO_ANGLE {
            let (mut low, mut high) = (0.0, std::f64::consts::FRAC_PI_2);
            for _ in 0..40 {
                let mid = 0.5 * (low + high);
                if torso_angle(mid) >= adaptation::BIKE_MIN_TORSO_ANGLE {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            bound = low;
        }
        if !reaches(bound) {
            return bound;
        }
        let (mut low, mut high) = (0.0, bound);
        for _ in 0..40 {
            let mid = 0.5 * (low + high);
            if reaches(mid) {
                high = mid;
            } else {
                low = mid;
            }
        }
        high
    }

    fn hand_offset(&self, sport: Sport, side: f64, authored: [f64; 3]) -> [f64; 3] {
        if !self.modelled_hands {
            return effective_hand_offset(sport, side, authored);
        }
        let radius = match sport {
            Sport::Rower => SCULL_GRIP_RADIUS,
            Sport::Skierg => rowplay_core::replay::ski_equipment::POLE_GRIP_RADIUS,
            Sport::Bike => HOOD_RADIUS,
        };
        self.hands[usize::from(side >= 0.0)].channel_centre(radius)
    }

    /// Pose the athlete: sample `clip` at the stroke's clip time, align the
    /// pelvis, close the four contacts (Studio `solve`, web `constrain`),
    /// then replace the clip's authored wrist orientation with the grip
    /// channel frame (web `orientHandToGripChannel` + the sport refinements)
    /// under the wrist budgets, and re-close the hands onto their targets.
    #[must_use]
    pub fn pose(
        &self,
        athlete: &Athlete,
        sport: Sport,
        clip: &Clip,
        clip_time: f64,
        targets: &ContactTargets,
        frames: &[GripFrame; 2],
        oar: Option<RowerOarInputs>,
    ) -> Posed {
        let mut targets = *targets;
        let mut frames = *frames;
        let mut work = Workspace::new(athlete.sample(clip, clip_time), &self.parent, &self.order);
        // Clip snapshot of both forearm locals: the shoulder-share pass
        // measures the elbow-seam excess against these after the solves.
        let snapshot = [
            work.locals[self.bindings[0].lower].rotation,
            work.locals[self.bindings[1].lower].rotation,
        ];
        // The sport's effective hand contact offsets: the web overrides the
        // contract's authored palm points per sport before the contact pass
        // (`gripEffectorOffsets`), and the arm chains — the reach clamp, the
        // measured distal length, the alternation's contact chord and the
        // contact residual — must all close on the same point the visible
        // equipment sits at. See [`effective_hand_offset`].
        let bindings = [
            Binding {
                offset: self.hand_offset(sport, -1.0, self.bindings[0].offset),
                ..self.bindings[0]
            },
            Binding {
                offset: self.hand_offset(sport, 1.0, self.bindings[1].offset),
                ..self.bindings[1]
            },
            self.bindings[2],
            self.bindings[3],
        ];

        // Row's long reach benefits from an initial arm clearance solve
        // before the pelvis is placed; its clamp results are throwaway.
        if sport == Sport::Rower {
            for (binding, target) in [
                (bindings[0], targets.left_hand),
                (bindings[1], targets.right_hand),
            ] {
                let target = work.clamp_hand_target(&binding, target).0;
                work.solve_limb(&binding, target);
            }
        }

        // Translation-only pelvis alignment: move the root joint so the hip
        // bone lands on its target; the authored hip pitch/roll stay.
        let hips_world = work.world_pos[self.hips];
        let shift = sub(targets.pelvis, hips_world);
        work.locals[self.hips].translation = add(work.locals[self.hips].translation, shift);
        work.recompute_subtree(self.hips);
        if sport == Sport::Bike {
            // Seat contract: keep the posterior on the pad rather than
            // sinking through it (lift only, never drag down).
            let sit_y = work.world_pos[self.hips][1] + geometry::BIKE_SIT_SURFACE_FROM_HIP_Y;
            let lift = geometry::bike_saddle_pad_top_y() - geometry::BIKE_SIT_NESTLE - sit_y;
            if lift > 1e-5 && lift <= REACH_CONTACT_BUDGET {
                work.locals[self.hips].translation[1] += lift;
                work.recompute_subtree(self.hips);
            }
        }

        // ADR 0020: a modelled athlete hinges forward at the hip until its
        // arms have the extension the web reference rig's have on the same bar. The pelvis
        // stays on its target; the legs re-close on the pedals below.
        let mut hip_hinge = None;
        if self.modelled_hands && sport == Sport::Bike {
            let angle = self.solve_bike_hip_hinge(&work, &bindings, &targets);
            if angle > 0.0 {
                let world = quat_mul(
                    axis_angle([1.0, 0.0, 0.0], angle),
                    work.world_rot[self.hips],
                );
                work.set_world_rotation(self.hips, world);
            }
            hip_hinge = Some(angle);
        }
        if self.modelled_hands && sport == Sport::Skierg {
            let angle = self.solve_ski_hip_hinge(&work, &bindings, &targets, &frames);
            if angle != 0.0 {
                let world = quat_mul(
                    axis_angle([1.0, 0.0, 0.0], angle),
                    work.world_rot[self.hips],
                );
                work.set_world_rotation(self.hips, world);
            }
            hip_hinge = Some(angle);
        }

        // RowErg arm-authority composition (web `placeArms`): the `armDraw`
        // channel schedules the requested shoulder→wrist reach, and the rigid
        // oar's yaw is solved to put the inboard grip on that reach sphere.
        // The authored sweep is only the solve's branch fallback, so the hand
        // targets must be recomputed from the solved yaw before the arm
        // solves below — otherwise the arms chase a grip the web never
        // renders (the port fell ~0.13 m short at the forward catch).
        let mut oar_yaw = None;
        if sport == Sport::Rower {
            if let Some(oar) = oar {
                let mut solved = [0.0f64; 2];
                for (index, side) in [(0usize, -1.0f64), (1usize, 1.0f64)] {
                    let binding = bindings[index];
                    let shoulder = work.world_pos[binding.upper];
                    let elbow = work.world_pos[binding.lower];
                    let wrist = work.point(binding.offset, binding.terminal);
                    // The skeleton's reach, as the web reads it from the V4
                    // refinement (`armReaches`).
                    let arm_reach = length(sub(elbow, shoulder)) + length(sub(wrist, elbow));
                    let share = UPPER_ARM_LENGTH / (UPPER_ARM_LENGTH + FOREARM_LENGTH);
                    let upper = arm_reach * share;
                    let requested = rower_requested_wrist_reach(oar.draw, upper, arm_reach - upper);
                    let yaw = solve_rower_oar_yaw(
                        shoulder,
                        side * geometry::ROW_OARLOCK[0],
                        geometry::ROW_OARLOCK[1],
                        geometry::ROW_OARLOCK[2],
                        -side * geometry::ROW_INBOARD_CONTACT,
                        -side * oar.roll,
                        requested,
                        side * oar.preferred_yaw,
                        true,
                    );
                    solved[index] = yaw;
                    // Rebuild this side's grip target from the solved yaw
                    // (same rigid circle `rower_targets` uses, but with the
                    // solved sweep instead of the authored one) — the web's
                    // Euler-XYZ order (yaw ⊗ roll), whose yaw-independent
                    // roll lift `solve_rower_oar_yaw` assumes.
                    let yaw_q = axis_angle([0.0, 1.0, 0.0], yaw);
                    let roll_q = axis_angle([0.0, 0.0, 1.0], -side * oar.roll);
                    let orientation = quat_mul(yaw_q, roll_q);
                    let local = [
                        -side * geometry::ROW_INBOARD_CONTACT,
                        geometry::ROW_GRIP_DROP,
                        0.0,
                    ];
                    let pivot = [
                        side * geometry::ROW_OARLOCK[0],
                        geometry::ROW_OARLOCK[1],
                        geometry::ROW_OARLOCK[2],
                    ];
                    let target = add(pivot, rotate(orientation, local));
                    if index == 0 {
                        targets.left_hand = target;
                    } else {
                        targets.right_hand = target;
                    }
                }
                // The wrist and equipment must consume the same final frame.
                // The web placeArms updates the grip channel after its reach
                // solve; retaining the authored sweep here turned the hand
                // across an oar whose yaw had already changed.
                let rotations = crate::replay::equipment::oar_rotations_from_yaws(solved, oar.roll);
                for index in 0..2 {
                    frames[index].base = rotations[index];
                    frames[index].shaft_thumbward = rotate(rotations[index], [-1.0, 0.0, 0.0]);
                }
                oar_yaw = Some(solved);
            }
        }

        let mut effective = targets;
        // Structural segment lengths per hand chain, measured once per frame
        // from the clip-sampled pose (web `correctContactChain`:
        // `proximalLength = |elbow − shoulder|`, `distalLength = |hand −
        // elbow|`). Both are **bone** lengths — neither contains the terminal
        // contact offset — so they cannot move when a solve re-aims the hand,
        // and every pass below consumes the same pair (the alternating-pass
        // re-measure was the elbow-branch snap at near-extension). The web's
        // `solvePositionTowardTarget` then aims the *hand bone's origin* at
        // `anchor − R·offset`, which is what makes the offset's rotation a
        // rigid re-aim about a fixed contact instead of a chord that moves
        // with the wrist frame (issue #40).
        let measured_hands = [
            (
                length(sub(
                    work.world_pos[bindings[0].lower],
                    work.world_pos[bindings[0].upper],
                )),
                length(sub(
                    work.world_pos[bindings[0].terminal],
                    work.world_pos[bindings[0].lower],
                )),
            ),
            (
                length(sub(
                    work.world_pos[bindings[1].lower],
                    work.world_pos[bindings[1].upper],
                )),
                length(sub(
                    work.world_pos[bindings[1].terminal],
                    work.world_pos[bindings[1].lower],
                )),
            ),
        ];
        let roles = [
            (0, targets.left_hand, true),
            (1, targets.right_hand, true),
            (2, targets.left_foot, false),
            (3, targets.right_foot, false),
        ];
        for (index, target, is_hand) in roles {
            let binding = bindings[index];
            let solve_target = if is_hand {
                let (clamped, forgiven) = work.clamp_hand_target(&binding, target);
                // A modelled athlete's residual is always against the real
                // target. Forgiving a shortfall moves the target, and the
                // switch at the tolerance moved the hand in one step
                // (measured 83 mm, SkiErg step 454).
                if forgiven && !self.modelled_hands {
                    if index == 0 {
                        effective.left_hand = clamped;
                    } else {
                        effective.right_hand = clamped;
                    }
                }
                clamped
            } else {
                target
            };
            // SkiErg hands solve against the per-phase bend plane (web
            // `setArmBendHint`): the phase hint projected perpendicular to
            // the shoulder→hand chord, with the web's pure-side-out
            // fallback if that degenerates. The static Studio hint flips
            // the elbow branch where it crosses the chord under the fixed
            // plant (measured 1.74 rad wrist-demand snap at cyc 0.2745).
            // Hands keep the effector frame the orient chose (the web's
            // counter-rotation); feet close the sole directly.
            if is_hand && sport == Sport::Skierg && index < frames.len() {
                let hint = project_bend_hint(
                    frames[index].ski_bend_hint,
                    work.world_pos[binding.upper],
                    solve_target,
                );
                work.solve_limb_measured(
                    &binding,
                    solve_target,
                    hint,
                    Some(measured_hands[index]),
                    true,
                );
            } else if is_hand {
                work.solve_limb_measured(
                    &binding,
                    solve_target,
                    binding.bend_hint,
                    Some(measured_hands[index]),
                    true,
                );
            } else {
                work.solve_limb_contact(&binding, solve_target);
            }
        }

        // Terminal orientation: the hands adopt the full grip-channel frame
        // (the clip's authored wrist orientation is replaced for the current
        // sport), refined per sport and held inside the wrist budgets; the
        // position pass afterwards re-closes the palm with the solved frame.
        // A second alternating pass does not converge further (measured:
        // identical worst residuals) — the extreme-phase shortfall is a
        // reach limit, inside the usability budget, not an iteration count.
        let mut wrist = [WristMetrics::default(), WristMetrics::default()];
        if sport == Sport::Skierg {
            // The refinements' forearm input is captured ONCE per frame
            // (after the first position solve), matching the web: the
            // procedural `placePoleArms` reads the pole-solved
            // `handPoint − elbowPoint` of its own pass — a stable per-frame
            // input — while the V4 loop's orient never re-reads the live
            // forearm. Reading the live pose inside the loop instead fed
            // the refinements their own previous output (the loop rotates
            // the wrist, the solve re-aims the elbow, the refinement sees
            // a different forearm...), and the wrist frame oscillated
            // between two solutions pass-to-pass (measured: `desired`
            // alternating 2 rad within one frame at cyc ≈ 0.26).
            let stable_forearms = [
                self.settled_pole_forearm(
                    &work,
                    &bindings[0],
                    -1.0,
                    &frames[0],
                    effective.left_hand,
                    measured_hands[0],
                ),
                self.settled_pole_forearm(
                    &work,
                    &bindings[1],
                    1.0,
                    &frames[1],
                    effective.right_hand,
                    measured_hands[1],
                ),
            ];
            let reaches = [
                reach_direction(
                    &work,
                    &bindings[0],
                    &frames[0],
                    effective.left_hand,
                    measured_hands[0],
                ),
                reach_direction(
                    &work,
                    &bindings[1],
                    &frames[1],
                    effective.right_hand,
                    measured_hands[1],
                ),
            ];
            // Web V4 `correctContactChain` (renderer3dV4Motion), arm path,
            // in the web's exact order:
            //
            // 1. `softOrientEffector` once — establish the grip frame.
            // 2. Six position-only passes with `preserve_terminal` (the
            //    web's `solvePositionTowardTarget` counter-rotation): the
            //    two-bone geometry closes on the contact *before* any
            //    orient re-set. The counter-rotation holds the hand's
            //    world frame through the parent swings, so these passes
            //    move only the elbow/forearm — they cannot snap the hand.
            // 3. Four alternating orient → solve passes, position LAST —
            //    "a trailing orientation set rotates the contact offset
            //    and reopens the gap it just closed". The pole-led grip
            //    frame moves the palm centimetres relative to the clip
            //    wrist, so frame and position must be closed alternately.
            //
            // The port previously went straight into the alternating loop
            // (no settling passes): at the near-extension boundary (cyc ≈
            // 0.2645) the pass-1 orient saw an unsettled geometry whose
            // contact offset pointed out of family, and the loop landed in
            // a different convergence basin than the neighbouring frames —
            // the hand snapped 0.096 m / 1.30 rad in one 1/2000-cycle step
            // while the elbow stayed smooth. The web's own history has the
            // same class of bug: switching solver precision per phase
            // "produced a genuine discontinuity (measured 0.17 m … hand
            // jump in one sample)"; their fix — always converge fully, the
            // same structure this port now matches.
            for (index, side) in [(0, -1.0), (1, 1.0)] {
                let binding = bindings[index];
                let frame = frames[index];
                wrist[index] = self.orient_hand_with_forearm(
                    &mut work,
                    sport,
                    binding,
                    side,
                    &frame,
                    Some(stable_forearms[index]),
                    Some(reaches[index]),
                );
            }
            for _ in 0..6 {
                for (index, target) in [(0, effective.left_hand), (1, effective.right_hand)] {
                    let hint = project_bend_hint(
                        frames[index].ski_bend_hint,
                        work.world_pos[bindings[index].upper],
                        target,
                    );
                    work.solve_limb_measured(
                        &bindings[index],
                        target,
                        hint,
                        Some(measured_hands[index]),
                        true,
                    );
                }
            }
            for _pass in 0..4 {
                for (index, side) in [(0, -1.0), (1, 1.0)] {
                    let binding = bindings[index];
                    let frame = frames[index];
                    wrist[index] = self.orient_hand_with_forearm(
                        &mut work,
                        sport,
                        binding,
                        side,
                        &frame,
                        Some(stable_forearms[index]),
                        Some(reaches[index]),
                    );
                }
                for (index, target) in [(0, effective.left_hand), (1, effective.right_hand)] {
                    let hint = project_bend_hint(
                        frames[index].ski_bend_hint,
                        work.world_pos[bindings[index].upper],
                        target,
                    );
                    work.solve_limb_measured(
                        &bindings[index],
                        target,
                        hint,
                        Some(measured_hands[index]),
                        true,
                    );
                }
            }
        } else {
            for (index, side) in [(0, -1.0), (1, 1.0)] {
                let binding = bindings[index];
                let frame = frames[index];
                wrist[index] = self.orient_hand(&mut work, sport, binding, side, &frame);
            }
            for (index, target) in [(0, effective.left_hand), (1, effective.right_hand)] {
                work.solve_limb_measured(
                    &bindings[index],
                    target,
                    bindings[index].bend_hint,
                    Some(measured_hands[index]),
                    true,
                );
            }
        }
        if sport == Sport::Skierg {
            for (index, side) in [(0, -1.0), (1, 1.0)] {
                let binding = bindings[index];
                wrist[index].humerus_roll =
                    self.distribute_ski_elbow_twist(&mut work, snapshot[index], binding, side);
            }
        }

        let residual = |binding: &Binding, target: [f64; 3]| -> f64 {
            let actual = work.point(binding.offset, binding.terminal);
            let value = length(sub(actual, target));
            if value.is_finite() {
                value
            } else {
                f64::INFINITY
            }
        };
        let residuals = Residuals {
            left_hand: residual(&bindings[0], effective.left_hand),
            right_hand: residual(&bindings[1], effective.right_hand),
            left_foot: residual(&bindings[2], effective.left_foot),
            right_foot: residual(&bindings[3], effective.right_foot),
            pelvis: length(sub(work.world_pos[self.hips], targets.pelvis)),
        };
        for local in &mut work.locals {
            local.rotation = normalise(local.rotation);
            for value in local.translation.iter_mut().chain(local.scale.iter_mut()) {
                if !value.is_finite() {
                    *value = 0.0;
                }
            }
        }
        Posed {
            oar_yaw,
            hip_hinge,
            locals: work.locals,
            residuals,
            wrist,
        }
    }

    /// Orient one hand onto its grip frame with the sport's refinements,
    /// then hold the wrist inside its budgets (web `softOrientEffector` +
    /// `constrainWristFrame`). Returns the solve metrics.
    fn orient_hand(
        &self,
        work: &mut Workspace<'_>,
        sport: Sport,
        binding: Binding,
        side: f64,
        frame: &GripFrame,
    ) -> WristMetrics {
        self.orient_hand_with_forearm(work, sport, binding, side, frame, None, None)
    }

    /// [`Self::orient_hand`] with a per-frame-stable forearm direction for
    /// the wrist refinements (the skierg alternating loop passes the
    /// captured first-solve direction; `None` reads the live pose for the
    /// single-pass sports).
    fn orient_hand_with_forearm(
        &self,
        work: &mut Workspace<'_>,
        sport: Sport,
        binding: Binding,
        side: f64,
        frame: &GripFrame,
        stable_forearm: Option<[f64; 3]>,
        reach: Option<[f64; 3]>,
    ) -> WristMetrics {
        let elbow = work.world_pos[binding.lower];
        let hand = work.world_pos[binding.terminal];
        let forearm = stable_forearm.unwrap_or_else(|| {
            let f = sub(hand, elbow);
            let l = length(f);
            if l.is_finite() && l > 1e-6 {
                scale(f, 1.0 / l)
            } else {
                [0.0, -1.0, 0.0]
            }
        });
        let hand_frame = self.hands[usize::from(side >= 0.0)];
        let mut desired = self.channel_orientation(side, frame);
        let shaft = frame.shaft_thumbward;
        let across = |direction: [f64; 3]| -> f64 {
            let along = dot(direction, shaft);
            length(sub(direction, scale(shaft, along)))
        };
        match sport {
            Sport::Skierg => {
                desired = self.ski_refined(
                    side,
                    desired,
                    hand_frame,
                    frame,
                    forearm,
                    reach.unwrap_or(forearm),
                );
            }
            Sport::Rower => {
                let weight = frame.flat_window * smoothstep(across(forearm), 0.12, 0.3);
                if weight > 1e-4 {
                    desired =
                        flat_wrist_roll(desired, hand_frame.long_axis, shaft, forearm, weight);
                }
                desired = refine_grip_tilt_with_frame(
                    desired,
                    hand_frame,
                    forearm,
                    ROWER_PALM_TILT_COMFORT,
                    ROWER_PALM_TILT,
                    weight,
                );
            }
            Sport::Bike => {}
        }
        let parent_world = work.world_rot[binding.lower];
        let local = normalise(quat_mul(conjugate(parent_world), desired));
        let previous = work.locals[binding.terminal].rotation;
        work.locals[binding.terminal].rotation = local;
        work.recompute_subtree(binding.terminal);
        let rest = &self.wrists[usize::from(side >= 0.0)];
        let Some(solved) = constrain_wrist_frame(local, rest, sport) else {
            work.locals[binding.terminal].rotation = previous;
            work.recompute_subtree(binding.terminal);
            return WristMetrics::default();
        };
        if solved.redistributed {
            work.locals[binding.lower].rotation = normalise(quat_mul(
                work.locals[binding.lower].rotation,
                solved.forearm_twist,
            ));
        }
        work.locals[binding.terminal].rotation = solved.effector;
        work.recompute_subtree(binding.lower);
        solved.metrics
    }

    /// Post-solve shoulder share of the SkiErg pronation (web
    /// `distributeSkiElbowTwist`): after the passes settle, the forearm's
    /// local rotation relative to the humerus carries whatever axial twist
    /// the hold demanded beyond the wrist keep. Measured against the clip
    /// snapshot's forearm local, the excess rolls into the humerus about its
    /// own long axis — shoulder internal rotation — and the forearm's world
    /// orientation is restored, which restores every descendant including
    /// the solved grip hand. Joint positions and the hand frame are
    /// bit-exact; only the seam distribution changes. Returns the humerus
    /// roll (0 below the web's 1e-6 threshold).
    fn distribute_ski_elbow_twist(
        &self,
        work: &mut Workspace<'_>,
        snapshot_middle: [f64; 4],
        binding: Binding,
        side: f64,
    ) -> f64 {
        let rest = &self.wrists[usize::from(side >= 0.0)];
        work.split_seam_excess(&binding, snapshot_middle, rest.forearm_axis_local)
    }

    /// The wrist rest frame for one side (forearm-local anatomical axes).
    #[must_use]
    pub fn wrist_rest(&self, side: f64) -> WristRest {
        self.wrists[usize::from(side >= 0.0)]
    }

    /// Write the 19 semantic joints (translation xyz, rotation xyzw) into
    /// `frame` at the layout's joint block.
    pub fn pack(&self, posed: &Posed, frame: &mut [f32]) {
        for (slot, &joint) in self.semantic.iter().enumerate().take(frame::JOINT_COUNT) {
            let at = frame::joint_offset(slot);
            if at + frame::JOINT_STRIDE > frame.len() {
                break;
            }
            let local = &posed.locals[joint];
            for (i, value) in local.translation.iter().enumerate() {
                frame[at + i] = *value as f32;
            }
            for (i, value) in local.rotation.iter().enumerate() {
                frame[at + 3 + i] = *value as f32;
            }
        }
    }
}

/// A modelled athlete's hand on a ski pole.
///
/// It starts from the web's square grip (thumb up the shaft, palm toward
/// the midline) and takes three steps:
///
/// 1. The hand comes to the pole from the arm's side: it turns about the
///    shaft until its long axis lies along `reach`, the forearm the arm
///    would have with its wrist at the grip. That direction does not move
///    with the hand. Following the solved forearm itself does not settle
///    where the forearm runs along the pole (measured: the wrist 89.7 mm in
///    one step), because turning the hand about the pole moves the wrist,
///    and the forearm with it. The angle is read on the hand's own side
///    ([`adaptation::SKI_SPIN_PAST_OPPOSITE`]) and fades out where `reach`
///    runs along the shaft and has no angle about it (the web's own weight
///    for that).
/// 2. The closed hand holds the pole obliquely across the palm, at
///    `oblique` (`Athlete::closed_grip_obliquity`). From there the pole
///    pivots in the palm for the wrist deviation past the normal
///    range, but only as far as the strap carries the pole
///    ([`GripFrame::pole_carried`], from the web's own contact channel). Through the
///    plant and the pull the hand is closed on the grip and the pole does
///    not pivot: the wrist's deviation there is the motion's own, and it
///    is left to show.
/// 3. The hand turns further about the shaft for the flexion or extension
///    still past the normal range.
///
/// Steps 2 and 3 are `pole_grip_freedom`, which cites the grip and strap
/// geometry and the range.
fn pole_grip(
    side: f64,
    desired: [f64; 4],
    hand_frame: HandFrame,
    frame: &GripFrame,
    forearm: [f64; 3],
    reach: [f64; 3],
    oblique: f64,
) -> [f64; 4] {
    let shaft = normalised_or(frame.shaft_thumbward, [0.0, 1.0, 0.0]);
    let across = |direction: [f64; 3]| length(sub(direction, scale(shaft, dot(direction, shaft))));
    // Step 1: the turn to the arm's side, read on the hand's own side.
    let own_side = |angle: f64| {
        let own = -side * angle;
        if own < adaptation::SKI_SPIN_PAST_OPPOSITE - std::f64::consts::PI {
            own + 2.0 * std::f64::consts::PI
        } else {
            own
        }
    };
    let follow = |direction: [f64; 3]| smoothstep(across(direction), 0.12, 0.35);
    let turn = grip_spin_angle(desired, hand_frame.long_axis, shaft, reach)
        .map_or(0.0, |angle| own_side(angle) * follow(reach));
    let turned = normalise(quat_mul(axis_angle(shaft, -side * turn), desired));
    // Steps 2 and 3: what the forearm still asks of the wrist, and the
    // freedom that brings it inside the normal range.
    let own = grip_spin_angle(turned, hand_frame.long_axis, shaft, forearm)
        .map_or(0.0, |angle| -side * angle);
    let freedom = pole_grip_freedom(own, dot(forearm, shaft), frame.pole_carried, oblique);
    let spun = normalise(quat_mul(
        axis_angle(shaft, -side * (own - freedom.kept_spin)),
        turned,
    ));
    let normal = normalised_or(rotate(spun, hand_frame.palm_normal), [0.0, 0.0, 1.0]);
    normalise(quat_mul(axis_angle(normal, side * freedom.pivot), spun))
}

/// The forearm an arm would have with its wrist at the contact target
/// itself: the side the arm comes to the target from. It does not depend on
/// how the hand is turned.
fn reach_direction(
    work: &Workspace<'_>,
    binding: &Binding,
    frame: &GripFrame,
    target: [f64; 3],
    measured: (f64, f64),
) -> [f64; 3] {
    let shoulder = work.world_pos[binding.upper];
    let hint = project_bend_hint(frame.ski_bend_hint, shoulder, target);
    let elbow = solve3d(shoulder, target, measured.0, measured.1, hint).joint;
    normalised_or(sub(target, elbow), [0.0, -1.0, 0.0])
}

/// The web's guard for a signed angle that wraps at ±π (`placeArms`): 1
/// away from the wrap, fading to 0 within 0.6 rad of it and 0 inside
/// 0.15 rad.
fn wrap_guard(angle: f64) -> f64 {
    smoothstep(std::f64::consts::PI - angle.abs(), 0.15, 0.6)
}

/// Rower flat-wrist roll (web `placeArms`): an explicit extra rotation about
/// the shaft laying the hand's long axis onto the solved forearm —
/// Concept2's "wrists should be flat" made literal. The weight fades through
/// the feather window (the caller folds the window in) and guards the ±π
/// wrap, so the applied roll goes smoothly to zero on both sides of it.
fn flat_wrist_roll(
    hand: [f64; 4],
    long_axis: [f64; 3],
    shaft: [f64; 3],
    forearm: [f64; 3],
    weight: f64,
) -> [f64; 4] {
    let project = |direction: [f64; 3]| -> [f64; 3] {
        let along = dot(direction, shaft);
        sub(direction, scale(shaft, along))
    };
    let long = project(rotate(hand, long_axis));
    let fore = project(forearm);
    if dot(long, long) <= 1e-8 || dot(fore, fore) <= 1e-8 {
        return hand;
    }
    let long = scale(long, 1.0 / length(long));
    let fore = scale(fore, 1.0 / length(fore));
    let cosine = dot(long, fore).clamp(-1.0, 1.0);
    let sine = dot(cross(long, fore), shaft);
    let angle = sine.atan2(cosine);
    let applied = angle * weight * wrap_guard(angle);
    if applied.abs() < 1e-9 {
        return hand;
    }
    normalise(quat_mul(axis_angle(shaft, applied), hand))
}

/// The web's absolute margin inside a limb's reach, and outside its folded
/// length, metres (`solvePositionTowardTarget`).
const LIMB_REACH_MARGIN: f64 = 0.002;

/// The most passes [`PoseSolver::settled_pole_forearm`] makes. It stops
/// earlier, once the forearm's direction stops moving (by less than 1e-12).
/// It is a cap on work, not a fitted value: over the dense sweep the
/// direction that still moved at the cap moved by at most 7.8e-12.
const POLE_FOREARM_PASSES: usize = 48;

/// Mutable world-transform workspace over the local pose (Studio
/// `ReplayAthleteMatrixWorkspace`): changing a joint recomputes only its
/// subtree.
struct Workspace<'a> {
    locals: Vec<LocalTransform>,
    parent: &'a [Option<usize>],
    order: &'a [usize],
    world_pos: Vec<[f64; 3]>,
    world_rot: Vec<[f64; 4]>,
    world_scale: Vec<[f64; 3]>,
}

impl<'a> Workspace<'a> {
    /// A copy to try a pose on.
    fn copy(&self) -> Self {
        Workspace {
            locals: self.locals.clone(),
            parent: self.parent,
            order: self.order,
            world_pos: self.world_pos.clone(),
            world_rot: self.world_rot.clone(),
            world_scale: self.world_scale.clone(),
        }
    }

    fn new(locals: Vec<LocalTransform>, parent: &'a [Option<usize>], order: &'a [usize]) -> Self {
        let n = locals.len();
        let mut work = Workspace {
            locals,
            parent,
            order,
            world_pos: vec![[0.0; 3]; n],
            world_rot: vec![[0.0, 0.0, 0.0, 1.0]; n],
            world_scale: vec![[1.0; 3]; n],
        };
        for &index in order {
            work.recompute(index);
        }
        work
    }

    fn recompute(&mut self, index: usize) {
        let local = self.locals[index];
        if let Some(parent) = self.parent[index] {
            let ps = self.world_scale[parent];
            let scaled = [
                local.translation[0] * ps[0],
                local.translation[1] * ps[1],
                local.translation[2] * ps[2],
            ];
            self.world_pos[index] = add(
                self.world_pos[parent],
                rotate(self.world_rot[parent], scaled),
            );
            self.world_rot[index] = normalise(quat_mul(self.world_rot[parent], local.rotation));
            self.world_scale[index] = [
                ps[0] * local.scale[0],
                ps[1] * local.scale[1],
                ps[2] * local.scale[2],
            ];
        } else {
            self.world_pos[index] = local.translation;
            self.world_rot[index] = normalise(local.rotation);
            self.world_scale[index] = local.scale;
        }
    }

    fn recompute_subtree(&mut self, root: usize) {
        // The evaluation order lists parents before children, so a single
        // pass over the suffix starting at `root` covers its subtree.
        let start = self.order.iter().position(|&i| i == root).unwrap_or(0);
        let mut in_subtree = vec![false; self.locals.len()];
        in_subtree[root] = true;
        for &index in &self.order[start..] {
            if index == root || self.parent[index].is_some_and(|p| in_subtree[p]) {
                in_subtree[index] = true;
                self.recompute(index);
            }
        }
    }

    fn point(&self, offset: [f64; 3], joint: usize) -> [f64; 3] {
        add(self.world_pos[joint], self.offset_world(offset, joint))
    }

    /// The joint's scaled contact offset rotated into world space — the
    /// vector from the joint's origin to its contact point.
    fn offset_world(&self, offset: [f64; 3], joint: usize) -> [f64; 3] {
        let s = self.world_scale[joint];
        let scaled = [offset[0] * s[0], offset[1] * s[1], offset[2] * s[2]];
        rotate(self.world_rot[joint], scaled)
    }

    /// Clamp a hand target into the arm's reach (web parity: best-effort
    /// constrain). The reach bounds apply to the **effector origin** — the
    /// anchor pulled back by the oriented contact offset, exactly the
    /// quantity `solvePositionTowardTarget` clamps — against the bone reach
    /// with the web's absolute 2 mm margins, including its folded-chain
    /// floor `|proximal − distal| + 0.002` (which keeps the two sphere
    /// intersections off their tangent point, the measured 0.138 m
    /// bifurcation). Returns the anchor to solve toward and whether the
    /// shortfall is small enough to be forgiven by the residual gate.
    fn clamp_hand_target(&self, binding: &Binding, target: [f64; 3]) -> ([f64; 3], bool) {
        let shoulder = self.world_pos[binding.upper];
        let lower = self.world_pos[binding.lower];
        let offset = self.offset_world(binding.offset, binding.terminal);
        let desired = sub(target, offset);
        let first = length(sub(lower, shoulder));
        let second = length(sub(self.world_pos[binding.terminal], lower));
        let maximum = first + second - LIMB_REACH_MARGIN;
        let minimum = (first - second).abs() + LIMB_REACH_MARGIN;
        let delta = sub(desired, shoulder);
        let distance = length(delta);
        if distance <= 1e-6 || maximum <= 1e-5 {
            return (target, false);
        }
        let clamped_distance = distance.clamp(minimum.min(maximum), maximum);
        if clamped_distance == distance {
            return (target, false);
        }
        let clamped = add(
            add(shoulder, scale(delta, clamped_distance / distance)),
            offset,
        );
        (
            clamped,
            (distance - maximum).max(0.0) <= GRIP_REACH_SHORTFALL_TOLERANCE,
        )
    }

    /// Solve one limb onto its contact with the binding's static bend hint.
    /// Hands take the origin aim (the web's terminal law); feet close the
    /// sole contact directly, which is the quantity the rig fixtures pin.
    fn solve_limb(&mut self, binding: &Binding, target: [f64; 3]) {
        self.solve_limb_hinted(binding, target, binding.bend_hint);
    }

    /// [`Self::solve_limb`] with a per-phase bend hint. The skierg arm
    /// pass recomputes the bend plane from the solved target and the
    /// technique phase (web `setArmBendHint` + its recompute pass): a
    /// static hint runs near the shoulder→hand chord through parts of the
    /// cycle and flips the elbow branch (the web's own measured 0.19 m
    /// elbow jumps; its fix — a geometry-conditioned lateral floor of at
    /// least ~0.24 through every phase — is the law implemented here).
    fn solve_limb_hinted(&mut self, binding: &Binding, target: [f64; 3], hint: [f64; 3]) {
        self.solve_limb_measured(binding, target, hint, None, false);
    }

    /// Close one foot's sole contact on its target: the chain's distal length
    /// is measured to the *contact point* and the sole is swung onto the
    /// target directly (no oriented-offset origin aim, no counter-rotation).
    /// The sole offset is part of the foot's closed geometry rather than a
    /// grip the hand frame steers, and the rig fixtures pin the sole on the
    /// pedal / plate.
    fn solve_limb_contact(&mut self, binding: &Binding, target: [f64; 3]) {
        let root = self.world_pos[binding.upper];
        let joint = self.world_pos[binding.lower];
        let contact = self.point(binding.offset, binding.terminal);
        let (first, second) = (length(sub(joint, root)), length(sub(contact, joint)));
        if !first.is_finite() || !second.is_finite() || first <= 1e-5 || second <= 1e-5 {
            return; // degenerate limb: keep the clip pose
        }
        let solution = solve3d(root, target, first, second, binding.bend_hint);
        self.aim_joint(binding.upper, root, joint, solution.joint);
        let new_joint = self.world_pos[binding.lower];
        let current_contact = self.point(binding.offset, binding.terminal);
        self.aim_joint(binding.lower, new_joint, current_contact, solution.end);
    }

    /// [`Self::solve_limb_hinted`] with fixed structural segment lengths.
    ///
    /// This is the web's `solvePositionTowardTarget` (`renderer3dV4Motion`),
    /// and its shape is what keeps a wrist-frame snap out of position:
    ///
    /// - The chain it solves is **bone only**: `first` = |elbow − shoulder|,
    ///   `second` = |hand − elbow|, measured once per correction from the
    ///   pre-solve pose and consumed unchanged by every pass. Re-measuring
    ///   inside the solve (the pre-fix port) read the *just-solved* pose, so
    ///   the distal length alternated between passes (measured 0.449/0.372 m)
    ///   and the reach boundary shifted frame-to-frame, snapping the elbow
    ///   branch at the near-extension singularity (a 2.0 rad twist-demand
    ///   jump at cyc ≈ 0.2645 in the dense guard).
    /// - The point it aims is the **effector origin** `anchor − R·offset`,
    ///   not the contact point itself: the oriented contact offset is
    ///   subtracted from the anchor before the solve and the chain is aimed
    ///   at the remainder, so the contact lands exactly on the anchor while
    ///   the offset's rotation is absorbed by the wrist bone's own re-aim.
    ///   Aiming the contact point directly (the pre-fix port solved
    ///   `target − R·offset` but swung the forearm onto the contact point)
    ///   makes the hand frame's ±π refinement snaps translate the rendered
    ///   hand by `|Δ(R·offset)|` — the issue #40 coupling.
    /// - The reach clamp is applied to that same origin, with the web's
    ///   absolute 2 mm margins on both ends.
    ///
    /// `preserve_terminal` counter-rotates the effector after the forearm
    /// swing (web `solvePositionTowardTarget`'s tail): grip-frame hands need
    /// the wrist frame chosen by `orient_hand` to survive the solve, "so the
    /// palm offset remains stable; the next pass can then close the rigid
    /// grip instead of chasing a contact point that moves with every IK
    /// pass" — the chasing is what flipped the forearm across the shaft at
    /// near-extension. It is set only inside the skierg alternating
    /// orient/solve loop; the generic rower/bike path keeps the clip wrist
    /// until `orient_hand` replaces it, as before.
    fn solve_limb_measured(
        &mut self,
        binding: &Binding,
        target: [f64; 3],
        hint: [f64; 3],
        measured: Option<(f64, f64)>,
        preserve_terminal: bool,
    ) {
        let root = self.world_pos[binding.upper];
        let joint = self.world_pos[binding.lower];
        let effector = self.world_pos[binding.terminal];
        let (first, second) =
            measured.unwrap_or_else(|| (length(sub(joint, root)), length(sub(effector, joint))));
        if !first.is_finite() || !second.is_finite() || first <= 1e-5 || second <= 1e-5 {
            return; // degenerate limb: keep the clip pose
        }
        let offset = self.offset_world(binding.offset, binding.terminal);
        let desired = sub(target, offset);
        let reach = length(sub(desired, root));
        let maximum = first + second - LIMB_REACH_MARGIN;
        let minimum = (first - second).abs() + LIMB_REACH_MARGIN;
        let reachable = if reach > maximum && reach > 1e-6 {
            add(root, scale(sub(desired, root), maximum / reach))
        } else if reach < minimum && reach > 1e-6 {
            add(root, scale(sub(desired, root), minimum / reach))
        } else {
            desired
        };
        let solution = solve3d(root, reachable, first, second, hint);
        let preserved = self.world_rot[binding.terminal];
        self.aim_joint(binding.upper, root, joint, solution.joint);
        // The forearm aims from where the upper-bone swing just left it, not
        // from the pre-swing origin: the web's `swingBoneToward(chain.middle,
        // chain.effector, solvedEnd)` reads the same just-moved joints.
        let new_joint = self.world_pos[binding.lower];
        let moved = self.world_pos[binding.terminal];
        self.aim_joint(binding.lower, new_joint, moved, solution.end);
        if preserve_terminal {
            self.set_world_rotation(binding.terminal, preserved);
        }
    }

    /// Set a joint's world rotation, preserving its local translation
    /// (web `setBoneWorldQuaternion`).
    fn set_world_rotation(&mut self, joint: usize, world: [f64; 4]) {
        let parent_world = self.parent[joint].map_or([0.0, 0.0, 0.0, 1.0], |p| self.world_rot[p]);
        let local = normalise(quat_mul(conjugate(parent_world), world));
        if local.iter().all(|v| v.is_finite()) {
            self.locals[joint].rotation = local;
            self.recompute_subtree(joint);
        }
    }

    /// Split the elbow-seam twist excess between humerus and forearm (web
    /// `distributeSkiElbowTwist` core): roll the humerus about its own long
    /// axis by half the snapshot-relative excess and restore the forearm's
    /// world orientation, preserving every descendant. Returns the humerus
    /// roll, or 0 when the excess is below threshold or the axis is
    /// degenerate (locals untouched in both cases).
    fn split_seam_excess(
        &mut self,
        binding: &Binding,
        snapshot_middle: [f64; 4],
        forearm_axis: [f64; 3],
    ) -> f64 {
        use rowplay_core::replay::wrist::ski_humerus_roll;
        let delta = quat_mul(
            conjugate(snapshot_middle),
            self.locals[binding.lower].rotation,
        );
        let dot_twist =
            delta[0] * forearm_axis[0] + delta[1] * forearm_axis[1] + delta[2] * forearm_axis[2];
        let mut excess = 2.0 * dot_twist.atan2(delta[3]);
        if excess > std::f64::consts::PI {
            excess -= 2.0 * std::f64::consts::PI;
        } else if excess < -std::f64::consts::PI {
            excess += 2.0 * std::f64::consts::PI;
        }
        let roll = ski_humerus_roll(excess);
        if roll == 0.0 {
            return 0.0;
        }
        let mut axis = sub(self.world_pos[binding.lower], self.world_pos[binding.upper]);
        if dot(axis, axis) <= 1e-16 {
            return 0.0;
        }
        axis = scale(axis, 1.0 / length(axis));
        let saved_middle_world = self.world_rot[binding.lower];
        let parent_world =
            self.parent[binding.upper].map_or([0.0, 0.0, 0.0, 1.0], |p| self.world_rot[p]);
        let rolled_upper_world = normalise(quat_mul(
            axis_angle(axis, roll),
            self.world_rot[binding.upper],
        ));
        let upper_local = normalise(quat_mul(conjugate(parent_world), rolled_upper_world));
        if !upper_local.iter().all(|v| v.is_finite()) {
            return 0.0;
        }
        self.locals[binding.upper].rotation = upper_local;
        self.recompute_subtree(binding.upper);
        let restored_middle_local = normalise(quat_mul(
            conjugate(self.world_rot[binding.upper]),
            saved_middle_world,
        ));
        if !restored_middle_local.iter().all(|v| v.is_finite()) {
            return 0.0;
        }
        self.locals[binding.lower].rotation = restored_middle_local;
        self.recompute_subtree(binding.lower);
        roll
    }

    fn aim_joint(
        &mut self,
        joint: usize,
        source_start: [f64; 3],
        source_end: [f64; 3],
        target_end: [f64; 3],
    ) {
        let source = sub(source_end, source_start);
        let destination = sub(target_end, source_start);
        if length(source) <= 1e-5 || length(destination) <= 1e-5 {
            return;
        }
        let delta = rotation_between(source, destination);
        let desired_world = quat_mul(delta, self.world_rot[joint]);
        let parent_world = self.parent[joint].map_or([0.0, 0.0, 0.0, 1.0], |p| self.world_rot[p]);
        let local = normalise(quat_mul(conjugate(parent_world), desired_world));
        if local.iter().all(|v| v.is_finite()) {
            self.locals[joint].rotation = local;
            self.recompute_subtree(joint);
        }
    }
}

// Quaternion helpers, `x, y, z, w`.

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

fn conjugate(q: [f64; 4]) -> [f64; 4] {
    [-q[0], -q[1], -q[2], q[3]]
}

fn rotate(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let u = [q[0], q[1], q[2]];
    let t = scale(cross(u, v), 2.0);
    add(add(v, scale(t, q[3])), cross(u, t))
}

/// The rotation taking unit `source` onto unit `target` (Studio `rotation(from:to:)`).
/// It has no dead zone: an earlier version returned the identity for
/// directions within 0.256 degrees (`dot > 0.99999`), which neither the web
/// nor Studio does, and which left an aligned bone that far off its target.
fn rotation_between(source: [f64; 3], target: [f64; 3]) -> [f64; 4] {
    let from = scale(source, 1.0 / length(source));
    let to = scale(target, 1.0 / length(target));
    let scalar = dot(from, to).clamp(-1.0, 1.0);
    if scalar < -0.999_99 {
        let basis = if from[0].abs() < from[1].abs() && from[0].abs() < from[2].abs() {
            [1.0, 0.0, 0.0]
        } else if from[1].abs() < from[2].abs() {
            [0.0, 1.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        let axis = cross(from, basis);
        let axis = scale(axis, 1.0 / length(axis));
        return axis_angle(axis, std::f64::consts::PI);
    }
    let c = cross(from, to);
    normalise([c[0], c[1], c[2], 1.0 + scalar])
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
    use rowplay_core::replay::motion_graph;
    use rowplay_core::replay::rig_pose::solve_rig_pose;
    use rowplay_core::replay::stroke_model::fallback_stroke_pose;

    /// `rotation_between` turns the source onto the target however close
    /// they are. With the dead zone it returned the identity under 0.256
    /// degrees, so the 0.2 degree case here stayed 0.2 degrees off.
    #[test]
    fn rotation_between_has_no_dead_zone() {
        let source = [0.3, -0.5, 0.81];
        for degrees in [1e-6, 0.01, 0.2, 0.25, 0.3, 5.0] {
            let turn = axis_angle(
                {
                    let axis = cross(source, [0.0, 1.0, 0.0]);
                    scale(axis, 1.0 / length(axis))
                },
                f64::to_radians(degrees),
            );
            let target = rotate(turn, source);
            let turned = rotate(rotation_between(source, target), source);
            let off = length(sub(turned, target));
            assert!(off < 1e-12, "{degrees} degrees apart: {off} off");
        }
    }

    fn web_reference_rig() -> Athlete {
        // The web's hero athlete without its mesh: the rig the web recorded
        // its parity fixtures on (tools/gen-web-reference-rig.py).
        let bytes = rowplay_fixtures::read_bytes("web-reference-rig.glb").expect("reference rig");
        let contract = String::from_utf8(
            rowplay_fixtures::read_bytes("web-reference-rig.contract.json").expect("contract"),
        )
        .expect("contract is UTF-8");
        super::super::athlete::read_athlete(&bytes, &contract).expect("web reference rig")
    }

    fn sport_name(sport: Sport) -> &'static str {
        match sport {
            Sport::Rower => "rower",
            Sport::Skierg => "skierg",
            Sport::Bike => "bike",
        }
    }

    /// Rebuild a [`StrokePose`] from the fixture's pose echo (the same
    /// field-for-field reconstruction core's parity harness uses).
    fn stroke_pose_from_echo(
        echo: &serde_json::Value,
    ) -> rowplay_core::replay::stroke_model::StrokePose {
        let f = |key: &str| {
            echo[key]
                .as_f64()
                .unwrap_or_else(|| panic!("pose.{key} missing"))
        };
        rowplay_core::replay::stroke_model::StrokePose {
            index: echo["index"].as_u64().expect("pose.index") as usize,
            phase: f("phase"),
            warped_phase: f("warpedPhase"),
            cycle_frac: f("cycleFrac"),
            drive_frac: f("driveFrac"),
            drive: echo["drive"].as_bool().expect("pose.drive"),
            drive_progress: f("driveProgress"),
            recovery_progress: f("recoveryProgress"),
            stroke_seconds: f("strokeSeconds"),
            stroke_meters: f("strokeMeters"),
            rate: f("rate"),
            watts: f("watts"),
            intensity: f("intensity"),
            amplitude: f("amplitude"),
            fatigue: f("fatigue"),
            real: echo["real"].as_bool().expect("pose.real"),
        }
    }

    #[test]
    fn rower_wrist_uses_the_same_solved_oar_frame_as_the_equipment() {
        use crate::replay::equipment::{oar_rotations_from_yaws, rotate_vec};
        use crate::replay::grip::{grip_frames, warped_cycle};
        let athlete = web_reference_rig();
        let solver = PoseSolver::new(&athlete).unwrap();
        let clip = athlete.clip_for("rower").unwrap();
        for step in [0, 380, 760, 1380] {
            let stroke = fallback_stroke_pose(
                Sport::Rower,
                f64::from(step) / 2000.0 * std::f64::consts::TAU,
                30.0,
            );
            let rig = solve_rig_pose(Sport::Rower, &stroke, f64::from(step) * 3.0, false);
            let SportRigPose::Rower(rower) = rig else {
                panic!("rower")
            };
            let targets = rig_targets(&rig);
            let frames = grip_frames(Sport::Rower, &rig, None, warped_cycle(stroke.warped_phase));
            let time = clip_fraction(
                stroke.cycle_frac,
                stroke.phase,
                stroke.drive_frac,
                clip.drive_end,
            ) * f64::from(clip.duration);
            let solve = |frames| {
                solver.pose(
                    &athlete,
                    Sport::Rower,
                    clip,
                    time,
                    &targets.contacts,
                    frames,
                    targets.oar,
                )
            };
            let actual = solve(&frames);
            let rotations = oar_rotations_from_yaws(actual.oar_yaw.unwrap(), rower.oar_feather);
            let mut final_frames = frames;
            for i in 0..2 {
                final_frames[i].base = rotations[i];
                final_frames[i].shaft_thumbward = rotate_vec(rotations[i], [-1.0, 0.0, 0.0]);
            }
            let supplied_final = solve(&final_frames);
            for (a, b) in actual.locals.iter().zip(&supplied_final.locals) {
                assert!(length(sub(a.translation, b.translation)) < 1e-12);
                assert!(
                    a.rotation
                        .iter()
                        .zip(b.rotation)
                        .all(|(x, y)| (x - y).abs() < 1e-12),
                    "step {step}: stale pre-reach oar frame changes the wrist"
                );
            }
        }
    }

    #[test]
    fn clip_fraction_matches_the_web_mapping() {
        assert!((clip_fraction(0.19, 0.0, 0.38, 0.38) - 0.19).abs() < 1e-12);
        assert!((clip_fraction(0.5, 0.0, 0.4, 0.5) - (0.5 + 0.1 / 0.6 * 0.5)).abs() < 1e-12);
        assert!((clip_fraction(0.2, 0.0, 0.4, 0.5) - 0.25).abs() < 1e-12);
        // Without a cycle fraction the phase (radians) wraps into the cycle.
        assert!((clip_fraction(f64::NAN, std::f64::consts::PI, 0.5, 0.5) - 0.5).abs() < 1e-12);
        assert!((clip_fraction(1.25, 0.0, 0.5, 0.5) - 0.25).abs() < 1e-12);
        assert!(
            (clip_fraction(0.5, 0.0, 0.0, 1.0) - (0.95 + (0.5 - 0.05) / 0.95 * 0.05)).abs() < 1e-12
        );
    }

    #[test]
    fn rower_pelvis_matches_every_composed_web_sample() {
        let fixture: serde_json::Value =
            rowplay_fixtures::load_json("replay-rig-phase-parity.json").expect("fixture");
        let mut checked = 0;
        for sample in fixture["samples"].as_array().expect("samples") {
            if sample["sport"] != "rower" {
                continue;
            }
            let pose = stroke_pose_from_echo(&sample["pose"]);
            let rig = solve_rig_pose(
                Sport::Rower,
                &pose,
                sample["rig"]["meters"].as_f64().unwrap(),
                false,
            );
            let pelvis = rig_targets(&rig).contacts.pelvis;
            for (axis, value) in pelvis.iter().enumerate() {
                let expected = sample["rig"]["targets"]["pelvis"][axis].as_f64().unwrap();
                assert!(
                    (value - expected).abs() < 1e-12,
                    "sample {checked} axis {axis}: {value} vs {expected}"
                );
            }
            checked += 1;
        }
        assert_eq!(checked, 128);
    }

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
        // Pelvis values are pinned independently by the composed web fixture.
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
                    (length(sub(pole.tip, pole.root)) - 1.37).abs() < 1e-9,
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

    /// The solved RowErg oar yaw against the web's **rendered** yaw, across
    /// every fixture sample (AGENTS.md: record what the web renders, not how
    /// it computes).
    ///
    /// `replay-rig-phase-parity.json` records, per sample, the arguments the
    /// web's `solveRowerOarYaw` received (shoulder→pin delta, signed inboard
    /// lever, blade roll, requested reach, preferred yaw) and the yaw the
    /// avatar actually rendered. The generator re-solves from its own
    /// recording and refuses to write the fixture unless it reproduces the
    /// rendered value, so these inputs are trustworthy. Feeding them through
    /// the same solver the pose pass calls and matching the rendered yaw is
    /// what pins the composition to the web rather than to itself.
    #[test]
    fn the_composed_oar_yaw_matches_the_web_rendered_yaw() {
        let fixture: serde_json::Value =
            rowplay_fixtures::load_json("replay-rig-phase-parity.json").expect("fixture");
        let samples = fixture["samples"].as_array().expect("samples");
        let mut checked = 0;
        for sample in samples {
            if sample["sport"].as_str() != Some("rower") {
                continue;
            }
            let solve = &sample["rig"]["oarSolve"];
            for side in solve["sides"].as_array().expect("sides") {
                let number = |key: &str| -> f64 {
                    side[key]
                        .as_f64()
                        .unwrap_or_else(|| panic!("oarSolve.{key} missing"))
                };
                let pin = side["pinDelta"].as_array().expect("pinDelta");
                let pin = |index: usize| pin[index].as_f64().expect("pinDelta value");
                let yaw = rowplay_core::replay::row_equipment::solve_rower_oar_yaw(
                    [0.0, 0.0, 0.0],
                    pin(0),
                    pin(1),
                    pin(2),
                    number("inboard"),
                    number("roll"),
                    number("requestedReach"),
                    number("preferredYaw"),
                    true,
                );
                let rendered = number("renderedYaw");
                let delta = (yaw - rendered).rem_euclid(std::f64::consts::TAU);
                let delta = delta.min(std::f64::consts::TAU - delta).abs();
                assert!(
                    delta <= 1e-9,
                    "phase {}: solved yaw {yaw} != web rendered {rendered} (delta {delta})",
                    sample["phaseIndex"]
                );
                checked += 1;
            }
        }
        assert_eq!(
            checked, 256,
            "the rower fixture carries 128 samples × 2 sides"
        );
    }

    /// The web's composed oar quaternion law, against the rendered hand
    /// targets the new `handTargets` field records (rowplay#199):
    /// `oar.group.quaternion` is three.js Euler(0, yaw, roll) in the
    /// default XYZ order — `qy(yaw) ⊗ qz(roll)` — acting on the
    /// side-signed `handleAnchor.position` (`-side · 0.78, -0.04, 0`),
    /// pivoted at `side · ROWER_OARLOCK`. The port's
    /// `oar_rotations_from_yaws` must reproduce the same grip point from
    /// the recorded solved yaw and feather, through its own template
    /// mirror composition, in rig space.
    ///
    /// Measured before any port change (the fixed order's first run): the
    /// current `qz(roll) ⊗ (qy(yaw) ⊗ mirror)` composition is off by up
    /// to 0.181 m at the catch — the web's `ROWER_OARLOCK` comment names
    /// the coupling it breaks ("the drive-side roll … puts the handles at
    /// the drive height"): under XYZ the roll's vertical lift
    /// (`0.78 · sin(roll)`) is yaw-independent, while the port's order
    /// scales it by `cos(yaw)`, collapsing the grip up to 6× at the
    /// finish where cos(1.4) ≈ 0.17.
    #[test]
    fn the_composed_oar_grip_target_matches_the_web_hand_target() {
        let fixture: serde_json::Value =
            rowplay_fixtures::load_json("replay-rig-phase-parity.json").expect("fixture");
        let samples = fixture["samples"].as_array().expect("samples");
        let mut worst = 0.0f64;
        let mut worst_at = String::new();
        let mut checked = 0;
        for sample in samples {
            if sample["sport"].as_str() != Some("rower") {
                continue;
            }
            let yaws = [
                sample["rig"]["oarSolve"]["sides"][0]["renderedYaw"]
                    .as_f64()
                    .expect("left renderedYaw"),
                sample["rig"]["oarSolve"]["sides"][1]["renderedYaw"]
                    .as_f64()
                    .expect("right renderedYaw"),
            ];
            let feather = sample["rig"]["oarSolve"]["sides"][0]["roll"]
                .as_f64()
                .expect("roll");
            // The recorded roll is the per-side `oar.rotation.z` already
            // signed (`-side · dip`); `oar_rotations_from_yaws` takes the
            // unsigned feather, so take the magnitude (the fixture records
            // exact per-side mirrors).
            let feather = feather.abs();
            let rotations = crate::replay::equipment::oar_rotations_from_yaws(yaws, feather);
            for (index, side) in [(0usize, -1.0f64), (1usize, 1.0f64)] {
                let orientation = rotations[index];
                // The template anchor is right-authored and un-signed; the
                // left instance's π mirror flips it (signing here as well
                // would double-apply — the trap `grip.rs` documents).
                let local = [-geometry::ROW_INBOARD_CONTACT, geometry::ROW_GRIP_DROP, 0.0];
                let pivot = [
                    side * geometry::ROW_OARLOCK[0],
                    geometry::ROW_OARLOCK[1],
                    geometry::ROW_OARLOCK[2],
                ];
                let grip = add(
                    pivot,
                    crate::replay::equipment::rotate_vec(orientation, local),
                );
                let key = if side < 0.0 { "left" } else { "right" };
                let recorded = sample["rig"]["handTargets"][key]
                    .as_array()
                    .unwrap_or_else(|| panic!("handTargets.{key} missing"));
                let value = |i: usize| recorded[i].as_f64().expect("handTargets component");
                let delta = length(sub(grip, [value(0), value(1), value(2)]));
                if delta > worst {
                    worst = delta;
                    worst_at = format!(
                        "{} phase {} {}",
                        sample["sweep"].as_str().unwrap_or("?"),
                        sample["phaseIndex"],
                        key
                    );
                }
                checked += 1;
            }
        }
        assert_eq!(
            checked, 256,
            "the rower fixture carries 128 samples × 2 sides"
        );
        assert!(
            worst <= 1e-9,
            "composed grip target diverges from the web hand target: worst {worst} at {worst_at}"
        );
    }

    /// The skierg pole-contact solve against the web's post-solve hand
    /// targets (`v4HandTargets` exposes `arm.handTarget` after
    /// `placePoleArms`'s contact pass overwrites it with the solved hand —
    /// renderer3dSkiAvatar.ts:1079). The comparable port quantity is
    /// `rig_targets().contacts.left_hand` (the port's own
    /// `solve_rigid_contact3d` output, asserted equal to `left.root` in
    /// `ski_poles_keep_their_length_and_the_hand_stays_in_reach`), not
    /// core's authored `preferred_hand_*` arc.
    ///
    /// This is the comparison the coverage map's None table said needed
    /// "either a generator that also records `arm.handTarget`" — rowplay#199
    /// shipped exactly that surface.
    ///
    /// Windows (first-run measurements, before any port change):
    ///
    /// - **Recovery** (`SKI_POLE_OFF_CYCLE < cyc < APPROACH_START`):
    ///   machine epsilon (6.6e-16) — the shared Bezier law.
    /// - **Contact** (`cyc ≤ 0.29`): worst **0.977 m** — the documented
    ///   `plant_basket_z` model divergence (docs/source-map.md, the
    ///   "basket drifts ~2 m rearward" defect): the web pins the tip at
    ///   rig-local (−0.46, 0.081, 0.24) through the whole contact while
    ///   the port's plant retreats with travel, dragging its solved hand
    ///   aft. Tracked as the source-map's scoped follow-up (per-frame IK
    ///   + blend rewrite + visual verification); pinned here once fixed.
    /// - **Approach** (`cyc ≥ 0.88`): worst **0.033 m** — the web's
    ///   release-fade + attitude-blended carry ramp toward the next
    ///   plant, which the port's simplified carry direction does not
    ///   model. Same follow-up.
    ///
    /// The contact/approach deltas are measured and asserted against
    /// documented expectations (not retired): the assertion fails loudly
    /// if the divergence *grows* or the recovery law regresses.
    #[test]
    fn ski_flight_pole_direction_matches_the_web() {
        let fixture: serde_json::Value =
            rowplay_fixtures::load_json("replay-rig-phase-parity.json").expect("fixture");
        let samples = fixture["samples"].as_array().expect("samples");
        let mut worst = 0.0f64;
        let mut checked = 0usize;
        for sample in samples {
            if sample["sport"].as_str() != Some("skierg") {
                continue;
            }
            let pose = stroke_pose_from_echo(&sample["pose"]);
            if !(0.6..0.8).contains(&pose.cycle_frac) {
                continue;
            }
            let meters = sample["rig"]["meters"].as_f64().expect("meters");
            let SportRigPose::SkiErg(ski) = solve_rig_pose(Sport::Skierg, &pose, meters, false)
            else {
                panic!("sport mismatch")
            };
            let poles = rig_targets(&SportRigPose::SkiErg(ski))
                .poles
                .expect("poles");
            let pole = poles[0];
            // The fixture records the basket node; the shaft thumbward
            // direction is (hand − basket) normalised. Compare against the
            // port's placement `direction` (tip→root) — same ray.
            let rec_hand = sample["rig"]["targets"]["leftHand"]
                .as_array()
                .expect("hand");
            let rec_basket = sample["rig"]["poleTipLeft"].as_array().expect("basket");
            let hand = [
                rec_hand[0].as_f64().unwrap(),
                rec_hand[1].as_f64().unwrap(),
                rec_hand[2].as_f64().unwrap(),
            ];
            let basket = [
                rec_basket[0].as_f64().unwrap(),
                rec_basket[1].as_f64().unwrap(),
                rec_basket[2].as_f64().unwrap(),
            ];
            let web_shaft = normalised_or(sub(hand, basket), [0.0, -1.0, 0.0]);
            let port_shaft = normalised_or(sub(pole.root, pole.tip), [0.0, -1.0, 0.0]);
            let delta = length(sub(web_shaft, port_shaft));
            worst = worst.max(delta);
            checked += 1;
        }
        assert!(checked > 0, "no flight-window samples found");
        // Web parity: the carried pole attitude must match the web's
        // recorded shaft direction through the flight window.
        assert!(
            worst < 2e-2,
            "flight pole direction diverges from the web by {worst}"
        );
        println!("flight shaft worst delta: {worst:.6} over {checked} samples");
    }

    #[test]
    fn the_skierg_solved_hand_matches_the_web_post_pole_solve_hand_target() {
        let fixture: serde_json::Value =
            rowplay_fixtures::load_json("replay-rig-phase-parity.json").expect("fixture");
        let samples = fixture["samples"].as_array().expect("samples");
        // Windowed worst-case, matching the windows the web's own
        // `placePoleArms` pipeline moves through (contact ≤ 0.29, recovery,
        // approach ≥ 0.88) — the failure modes differ per window.
        // Windowed worst-case, matching the windows the web's own
        // `placePoleArms` pipeline moves through — the failure modes
        // differ per window.
        let mut worst = [0.0f64; 3];
        let mut checked = 0usize;
        let mut window_counts = [0usize; 3];
        for sample in samples {
            if sample["sport"].as_str() != Some("skierg") {
                continue;
            }
            let pose = stroke_pose_from_echo(&sample["pose"]);
            let meters = sample["rig"]["meters"].as_f64().expect("meters");
            let rig = solve_rig_pose(Sport::Skierg, &pose, meters, false);
            let targets = rig_targets(&rig);
            for (key, solved) in [
                ("left", targets.contacts.left_hand),
                ("right", targets.contacts.right_hand),
            ] {
                let recorded = sample["rig"]["handTargets"][key]
                    .as_array()
                    .unwrap_or_else(|| panic!("handTargets.{key} missing"));
                let value = |i: usize| recorded[i].as_f64().expect("handTargets component");
                let delta = length(sub(solved, [value(0), value(1), value(2)]));
                let cycle = pose.cycle_frac;
                let window = if cycle <= motion_graph::SKI_POLE_OFF_CYCLE {
                    0
                } else if cycle >= motion_graph::SKI_POLE_APPROACH_START_CYCLE {
                    2
                } else {
                    1
                };
                worst[window] = worst[window].max(delta);
                window_counts[window] += 1;
                checked += 1;
            }
        }
        assert_eq!(
            checked, 256,
            "the skierg fixture carries 128 samples × 2 sides"
        );
        assert!(window_counts.iter().all(|c| *c > 0));
        assert!(
            worst[1] <= 1e-6,
            "skierg recovery Bezier diverges from the web: worst {}",
            worst[1]
        );
        // The contact and approach windows were bounded at 0.98 / 0.04 m
        // against the documented `plant_basket_z` divergence while the
        // rewrite was pending (Phase 7.5). The rewrite landed: the web's
        // plant is fixed in rig-local through contact (course-turn drift
        // of ~5e-3 m over the window) and the carried tip converges on it
        // in direction space, so both windows must now agree to
        // geometry-grade tolerance. The named residuals are the parts of
        // the web pipeline the viewmodel target layer deliberately does
        // not model (the V4 fixed-point grip passes and the course-frame
        // carry beyond the lateral splay term), not plant drift.
        assert!(
            worst[0] <= 1e-2,
            "skierg contact diverges from the web beyond the named residuals: {}",
            worst[0]
        );
        assert!(
            worst[2] <= 1e-2,
            "skierg approach diverges from the web beyond the named residuals: {}",
            worst[2]
        );
        println!(
            "skierg hand-target worst: contact={:.6} recovery={:.6} approach={:.6}",
            worst[0], worst[1], worst[2]
        );
    }

    /// The bike bar contact against the web's static handlebar anchor
    /// (`v4HandTargets` for bike is the brake-hood contact anchor in
    /// rider-local, constant across the cycle).
    #[test]
    fn the_bike_bar_contact_matches_the_web_handlebar_anchor() {
        let fixture: serde_json::Value =
            rowplay_fixtures::load_json("replay-rig-phase-parity.json").expect("fixture");
        let samples = fixture["samples"].as_array().expect("samples");
        let mut worst = 0.0f64;
        let mut checked = 0;
        for sample in samples {
            if sample["sport"].as_str() != Some("bike") {
                continue;
            }
            let pose = stroke_pose_from_echo(&sample["pose"]);
            let meters = sample["rig"]["meters"].as_f64().expect("meters");
            let rig = solve_rig_pose(Sport::Bike, &pose, meters, false);
            let targets = rig_targets(&rig);
            for (key, solved) in [
                ("left", targets.contacts.left_hand),
                ("right", targets.contacts.right_hand),
            ] {
                let recorded = sample["rig"]["handTargets"][key]
                    .as_array()
                    .unwrap_or_else(|| panic!("handTargets.{key} missing"));
                let value = |i: usize| recorded[i].as_f64().expect("handTargets component");
                let delta = length(sub(solved, [value(0), value(1), value(2)]));
                worst = worst.max(delta);
                checked += 1;
            }
        }
        assert_eq!(
            256, checked,
            "the bike fixture carries 128 samples × 2 sides"
        );
        assert!(
            worst <= 1e-6,
            "bike bar contact diverges from the web handlebar anchor: worst {worst}"
        );
    }

    /// The composed RowErg arm-authority chain: the pose pass solves each
    /// oar's yaw to place the inboard grip at the requested shoulder→wrist
    /// reach, and the returned yaws differ from the authored sweep wherever
    /// the arm cannot reach that sweep (web `placeArms`). At the forward
    /// catch the authored sweep is unreachable, so the solved yaw must move
    /// the grip *toward* the shoulder.
    #[test]
    fn the_rower_pose_composes_the_arm_authority_oar_solve() {
        let athlete = web_reference_rig();
        let Ok(solver) = PoseSolver::new(&athlete) else {
            panic!("solver");
        };
        let clip = athlete.clip_for("rower").expect("row clip");
        // A catch-ish pose: low draw, so the authored sweep is far forward.
        let mut pose = fallback_stroke_pose(Sport::Rower, 0.0, 26.0);
        pose.cycle_frac = 0.02;
        let rig = solve_rig_pose(Sport::Rower, &pose, 0.0, false);
        let targets = rig_targets(&rig);
        let SportRigPose::Rower(rower) = rig else {
            panic!()
        };
        let frames = crate::replay::grip::grip_frames(
            Sport::Rower,
            &rig,
            None,
            crate::replay::grip::warped_cycle(pose.warped_phase),
        );
        let posed = solver.pose(
            &athlete,
            Sport::Rower,
            clip,
            0.0,
            &targets.contacts,
            &frames,
            targets.oar,
        );
        let yaws = posed.oar_yaw.expect("the rower pose composes oar yaws");
        assert!(
            yaws.iter().all(|y| y.is_finite()),
            "oar yaws finite: {yaws:?}"
        );
        // The reach identity is the contract: the solved grip sits on the
        // requested reach sphere around the shoulder.
        for (index, side) in [(0usize, -1.0f64), (1usize, 1.0f64)] {
            let hand = if index == 0 {
                targets.contacts.left_hand
            } else {
                targets.contacts.right_hand
            };
            let pivot = [
                side * geometry::ROW_OARLOCK[0],
                geometry::ROW_OARLOCK[1],
                geometry::ROW_OARLOCK[2],
            ];
            // The grip rides the oar's rigid inboard circle: the lever is the
            // inboard contact offset plus the −0.04 drop, rotated (length is
            // rotation-invariant, so the yaw drops out and this is constant).
            let grip_lever = length(sub(hand, pivot));
            let expected = geometry::ROW_INBOARD_CONTACT.hypot(geometry::ROW_GRIP_DROP);
            assert!(
                (grip_lever - expected).abs() < 1e-9,
                "side {side}: the grip stays on the rigid inboard circle ({grip_lever} != {expected})"
            );
        }
        // At draw 0 the authored sweep is +0.68; the picked branch must not
        // have jumped to the far side of the circle.
        assert!(
            (yaws[1] - rower.oar_sweep).abs() < std::f64::consts::PI,
            "right yaw {} vs authored {}",
            yaws[1],
            rower.oar_sweep
        );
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

    #[test]
    fn the_contact_pass_lands_the_pelvis_and_closes_the_contacts_for_every_sport() {
        let athlete = web_reference_rig();
        let solver = PoseSolver::new(&athlete).expect("plan");
        for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
            let clip = athlete.clip_for(sport_name(sport)).expect("clip");
            for step in 0..40 {
                let phase = f64::from(step) / 40.0 * std::f64::consts::TAU;
                let stroke = fallback_stroke_pose(sport, phase, 30.0);
                let rig = solve_rig_pose(sport, &stroke, f64::from(step) * 3.0, false);
                let targets = rig_targets(&rig).contacts;
                let fraction = clip_fraction(
                    stroke.cycle_frac,
                    stroke.phase,
                    stroke.drive_frac,
                    clip.drive_end,
                );
                let posed = solver.pose(
                    &athlete,
                    sport,
                    clip,
                    fraction * f64::from(clip.duration),
                    &targets,
                    &crate::replay::grip::grip_frames(
                        sport,
                        &rig,
                        rig_targets(&rig).poles,
                        crate::replay::grip::warped_cycle(stroke.warped_phase),
                    ),
                    rig_targets(&rig).oar,
                );
                assert_eq!(posed.locals.len(), 51);
                for local in &posed.locals {
                    let q = local.rotation;
                    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
                    assert!((len - 1.0).abs() < 1e-9);
                    assert!(local.translation.iter().all(|v| v.is_finite()));
                }
                let r = posed.residuals;
                assert!(
                    r.pelvis < 1e-6,
                    "{sport:?} step {step}: pelvis {}",
                    r.pelvis
                );
                assert!(r.is_usable(), "{sport:?} step {step}: {r:?}");
                let mut frame = frame::empty_frame();
                solver.pack(&posed, &mut frame);
                assert!(
                    frame[frame::joint_offset(0)..frame::EQUIPMENT]
                        .iter()
                        .all(|v| v.is_finite())
                );
                // The hips (semantic 0) carry the pelvis target after alignment.
                let hips = posed.locals[athlete.semantic[0]];
                assert!(
                    (hips.translation[1] - f64::from(frame[frame::joint_offset(0) + 1])).abs()
                        < 1e-6
                );
            }
        }
    }

    #[test]
    fn grip_orientation_replaces_the_clip_wrist_within_budgets() {
        use crate::replay::grip::{grip_frames, warped_cycle};
        use rowplay_core::replay::wrist::{
            SKI_WRIST_TWIST_KEEP, WRIST_DEVIATION_BUDGET, WRIST_FLEXION_BUDGET, WRIST_TWIST_BUDGET,
        };
        let athlete = web_reference_rig();
        let solver = PoseSolver::new(&athlete).expect("plan");
        for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
            let clip = athlete.clip_for(sport_name(sport)).expect("clip");
            let twist_budget = match sport {
                Sport::Skierg => SKI_WRIST_TWIST_KEEP,
                Sport::Rower | Sport::Bike => WRIST_TWIST_BUDGET,
            };
            for step in 0..40 {
                let phase = f64::from(step) / 40.0 * std::f64::consts::TAU;
                let stroke = fallback_stroke_pose(sport, phase, 30.0);
                let rig = solve_rig_pose(sport, &stroke, f64::from(step) * 3.0, false);
                let targets = rig_targets(&rig);
                let frames = grip_frames(
                    sport,
                    &rig,
                    targets.poles,
                    warped_cycle(stroke.warped_phase),
                );
                let clip_time = clip_fraction(
                    stroke.cycle_frac,
                    stroke.phase,
                    stroke.drive_frac,
                    clip.drive_end,
                ) * f64::from(clip.duration);
                let posed = solver.pose(
                    &athlete,
                    sport,
                    clip,
                    clip_time,
                    &targets.contacts,
                    &frames,
                    targets.oar,
                );
                // The grip frame replaces the clip's authored wrist: the hand
                // locals differ from the raw clip sample at the same time.
                let sampled = athlete.sample(clip, clip_time);
                for (index, terminal) in [
                    (0, solver.bindings[0].terminal),
                    (1, solver.bindings[1].terminal),
                ] {
                    let posed_q = posed.locals[terminal].rotation;
                    let clip_q = sampled[terminal].rotation;
                    let dot = (posed_q[0] * clip_q[0]
                        + posed_q[1] * clip_q[1]
                        + posed_q[2] * clip_q[2]
                        + posed_q[3] * clip_q[3])
                        .abs();
                    assert!(
                        dot < 1.0 - 1e-6,
                        "{sport:?} step {step} hand {index}: orientation unchanged"
                    );
                    let metrics = posed.wrist[index];
                    assert!(
                        metrics.twist.abs() <= twist_budget + 1e-9,
                        "{sport:?} step {step} hand {index}: twist {}",
                        metrics.twist
                    );
                    assert!(
                        metrics.flexion.abs() <= WRIST_FLEXION_BUDGET + 1e-9
                            && metrics.deviation.abs() <= WRIST_DEVIATION_BUDGET + 1e-9,
                        "{sport:?} step {step} hand {index}: swing {},{}",
                        metrics.flexion,
                        metrics.deviation
                    );
                    assert!(metrics.clamped_swing >= 0.0);
                    assert!(metrics.forearm_twist.is_finite());
                }
                assert!(posed.residuals.is_usable(), "{sport:?} step {step}");
            }
        }
    }

    fn solver_parent(solver: &PoseSolver, joint: usize) -> Option<usize> {
        solver.parent_of(joint)
    }

    /// SkiErg pre-clamp twist demand saturates at the 30° keep budget.
    ///
    /// Measured (2000 samples/cycle): max `|requested_twist|` =
    /// `SKI_WRIST_TWIST_KEEP + ~1.4e-15` at step 222 — not "inside with
    /// headroom", and not a vacuous post-clamp check (`requested_twist` is
    /// the pre-clamp `twist_angle`). The flat-wrist law drives the wrist
    /// *to* the keep cap; the sub-ULP excess is below the redistribution
    /// threshold, so the forearm share stays dust and `engaged` is false.
    fn assert_skierg_twist_saturates_at_keep(max_abs_requested: f64, engaged: bool) {
        use rowplay_core::replay::wrist::SKI_WRIST_TWIST_KEEP;
        assert!(
            (max_abs_requested - SKI_WRIST_TWIST_KEEP).abs() < 1e-12,
            "skierg pre-clamp demand must saturate at the keep budget \
             (got {max_abs_requested}, keep {SKI_WRIST_TWIST_KEEP})"
        );
        assert!(
            !engaged,
            "skierg: saturating at the keep budget must not redistribute \
             into the forearm"
        );
    }

    #[test]
    fn skierg_saturation_assert_bites_on_over_budget_demand() {
        use rowplay_core::replay::wrist::SKI_WRIST_TWIST_KEEP;
        let over = std::panic::catch_unwind(|| {
            assert_skierg_twist_saturates_at_keep(SKI_WRIST_TWIST_KEEP + 0.01, false);
        });
        assert!(
            over.is_err(),
            "demand past the keep budget must fail the saturation assert"
        );
        let redistributed = std::panic::catch_unwind(|| {
            assert_skierg_twist_saturates_at_keep(SKI_WRIST_TWIST_KEEP, true);
        });
        assert!(
            redistributed.is_err(),
            "forearm redistribution must fail the no-engage half of the claim"
        );
        // The healthy saturation case still passes.
        assert_skierg_twist_saturates_at_keep(SKI_WRIST_TWIST_KEEP, false);
    }

    /// The guard's sampling density (steps per cycle).
    const STEPS: usize = 2000;
    /// Continuity budgets for the sports with no inherited ±π snap, and for
    /// the contact point itself (the hand must ride its equipment).
    const POSITION_TOL: f64 = 0.02;
    const ORIENTATION_TOL: f64 = 0.35;
    /// An oracle orientation step at or above this is one of the web's
    /// refinement ±π snaps rather than ordinary motion: the largest
    /// non-snap step the fixture records is 0.066 rad.
    const SNAP_FLOOR: f64 = 0.5;
    /// How far the port's refinement crossing may lag the web's (samples).
    const ORACLE_WINDOW: usize = 20;
    /// Slacks that absorb the port's slightly different chain geometry at the
    /// oracle's own snap, stated from measurement rather than taste: at its
    /// window-1 snap the port moves its hand bone 0.0405 m against the web's
    /// 0.0379 m (its elbow 0.0411 against 0.0154 — see the fixture's
    /// `leftForearmDelta`), and its orientation snap is 1.2993 rad against the
    /// web's 1.2953. Both land inside these slacks with ~2x headroom; the
    /// pre-fix coupling (0.0961 m hand, 0.1102 m at window 2) missed by 2-3x.
    const ORACLE_SLACK: f64 = 0.03;
    const ORIENTATION_SLACK: f64 = 0.35;

    /// One step's rendered hand: origin, elbow, orientation and the contact
    /// point the chain closed on.
    type HandFrame = ([f64; 3], [f64; 3], [f64; 4], [f64; 3]);

    /// One step of the port's measured continuity (the oracle comparison's
    /// left-hand side, kept so the two can be reported together).
    #[derive(Debug, Clone, Copy, Default)]
    struct OracleStep {
        hand: f64,
        elbow: f64,
        orientation: f64,
        contact: f64,
    }

    /// The web's own per-step hand continuity, read from the generated oracle
    /// fixture (`replay-v4-hand-parity.json`).
    struct Oracle {
        steps: Vec<OracleStep>,
    }

    impl Oracle {
        fn load() -> Self {
            let fixture: serde_json::Value =
                rowplay_fixtures::load_json("replay-v4-hand-parity.json")
                    .expect("the V4 hand oracle fixture (tools/gen-v4-hand-parity.mjs)");
            let samples = fixture["samples"].as_array().expect("oracle samples");
            let steps: Vec<OracleStep> = samples
                .iter()
                .map(|sample| {
                    let value = |key: &str| sample[key].as_f64().expect("oracle field");
                    // The fixture records both sides; the port's guard walks
                    // the left hand, so compare like for like.
                    OracleStep {
                        hand: value("leftHandDelta"),
                        elbow: value("leftForearmDelta"),
                        orientation: value("leftOrientationDelta"),
                        contact: value("leftContactDelta"),
                    }
                })
                .collect();
            assert!(
                steps.len() >= STEPS,
                "the oracle fixture must cover the guard's sweep"
            );
            Self { steps }
        }

        fn at(&self, step: usize) -> OracleStep {
            self.steps[step]
        }

        /// The web's worst per-step values within ±[`ORACLE_WINDOW`] of `step`.
        fn window(&self, step: usize) -> OracleStep {
            let lo = step.saturating_sub(ORACLE_WINDOW);
            let hi = (step + ORACLE_WINDOW).min(self.steps.len() - 1);
            let mut worst = OracleStep::default();
            for sample in &self.steps[lo..=hi] {
                worst.hand = worst.hand.max(sample.hand);
                worst.elbow = worst.elbow.max(sample.elbow);
                worst.orientation = worst.orientation.max(sample.orientation);
                worst.contact = worst.contact.max(sample.contact);
            }
            worst
        }
    }

    /// A web refinement snap is *established by the port* only when a port
    /// snap is both **in phase and of comparable magnitude**; magnitude alone
    /// does not identify a crossing. `snaps` is the port's `(step, rad)`
    /// table, `step`/`expected` the web's crossing and its magnitude.
    fn port_establishes_snap(snaps: &[(usize, f64)], step: usize, expected: f64) -> bool {
        snaps
            .iter()
            .map(|&(i, value)| (i, value, i.abs_diff(step)))
            .min_by_key(|&(_, _, distance)| distance)
            .is_some_and(|(_, value, distance)| {
                distance <= ORACLE_WINDOW && value >= expected - ORIENTATION_SLACK
            })
    }

    /// The phase half of [`port_establishes_snap`] is a real constraint, not
    /// decoration: a snap in the wrong part of the cycle must not be read as
    /// satisfying a window's record (issue #43's pin asserts an *absence*, so
    /// a stray large step would otherwise look like the fix landed).
    #[test]
    fn snap_establishment_requires_phase_and_magnitude() {
        // The guard's live table: one snap, at window 1's index.
        let port = [(532usize, 1.2993f64)];
        // Window 1's crossing at 522, magnitude 1.2953: established.
        assert!(port_establishes_snap(&port, 522, 1.2953));
        // Window 2's crossing at 1399, magnitude 1.6752: the port's only snap
        // is 867 steps away, so it is not this window's crossing.
        assert!(!port_establishes_snap(&port, 1399, 1.6752));
        // The phase half is a real constraint. A snap big enough for window
        // 2 (floor 1.6752 − 0.35 = 1.3252) but placed in window 1's phase is
        // rejected; the same magnitude moved into window 2's phase matches.
        assert!(!port_establishes_snap(&[(532, 1.40)], 1399, 1.6752));
        assert!(port_establishes_snap(&[(1399, 1.40)], 1399, 1.6752));
        // A snap that is in window 2's phase but too small is not a match.
        assert!(!port_establishes_snap(&[(1401, 1.30)], 1399, 1.6752));
        // Neither is one in the window but short of the magnitude floor
        // (window 1's floor is 1.2953 − 0.35 = 0.9453).
        assert!(!port_establishes_snap(&[(534, 0.9)], 522, 1.2953));
        // The rule is symmetric: an in-phase, large-enough snap does match.
        assert!(port_establishes_snap(&[(1401, 1.40)], 1399, 1.6752));
        // An empty table establishes nothing.
        assert!(!port_establishes_snap(&[], 522, 1.2953));
    }

    #[test]
    fn requested_twist_stays_continuous_and_engages_the_budgets() {
        // The unclamped demand distinguishes a saturating budget from an
        // upstream frame bug: the demand must evolve continuously (a ±2π
        // wrap or sign flip would read as a ~180°+ adjacent jump) and must
        // actually exceed the budgets somewhere (otherwise the clamp path
        // is untested); where nothing redistributes, kept == requested.
        //
        // SkiErg continuity is asserted at 2000 samples/cycle, not 40: the
        // skierg's late-press pronation demand against the fixed plant
        // (Phase 7.5) passes through ±π and is continuous on the circle,
        // but its scalar representation wraps there — a coarse grid that
        // straddles the wrap reads a ~1.9 rad "jump" that is really two
        // ~0.04 rad dense steps plus the ±π wrap. Comparing circularly at
        // density makes the assert measure continuity, not sampling.
        use crate::replay::grip::{grip_frames, warped_cycle};
        // The port's continuity assert is not a budget of its own invention any
        // more: where the port is allowed to snap, it is allowed exactly
        // because the web's own V4 hero chain snaps there, and that is measured
        // rather than asserted (`tools/gen-v4-hand-parity.mjs` drives the real
        // avatar through this exact sweep and records what it renders). The
        // fixture covers SkiErg, the only sport with an inherited ±π snap.
        let oracle = Oracle::load();
        let mut oracle_measured = vec![OracleStep::default(); STEPS];
        let mut oracle_residual = vec![0.0f64; STEPS];
        let athlete = web_reference_rig();
        let solver = PoseSolver::new(&athlete).expect("plan");
        for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
            let clip = athlete.clip_for(sport_name(sport)).expect("clip");
            let mut previous: Option<f64> = None;
            let mut prev_elbow: Option<HandFrame> = None;
            let mut engaged = false;
            let mut max_abs_requested = 0.0f64;
            // #130 exposes the rower reach-circle tangencies at cycles ~.398
            // and ~.433: acos(clamp(cosine)) is continuous there but its slope
            // is unbounded. Measured elbow steps shrink from 29.77 mm (2000)
            // to <20 mm (32000); retain the bounds, increase sampling. This
            // does not assert that the sharp motion is visually satisfactory.
            let steps = if sport == Sport::Rower { 32000 } else { STEPS };
            for step in 0..steps {
                let step_f = step as f64;
                let phase = step_f / steps as f64 * std::f64::consts::TAU;
                let stroke = fallback_stroke_pose(sport, phase, 30.0);
                let rig = solve_rig_pose(sport, &stroke, step_f * 3.0, false);
                let targets = rig_targets(&rig);
                let frames = grip_frames(
                    sport,
                    &rig,
                    targets.poles,
                    warped_cycle(stroke.warped_phase),
                );
                let clip_time = clip_fraction(
                    stroke.cycle_frac,
                    stroke.phase,
                    stroke.drive_frac,
                    clip.drive_end,
                ) * f64::from(clip.duration);
                let posed = solver.pose(
                    &athlete,
                    sport,
                    clip,
                    clip_time,
                    &targets.contacts,
                    &frames,
                    targets.oar,
                );
                for hand in [0, 1] {
                    let metrics = posed.wrist[hand];
                    assert!(
                        (metrics.requested_twist - (metrics.twist + metrics.forearm_twist)).abs()
                            < 1e-9,
                        "{sport:?} step {step} hand {hand}: demand must split exactly"
                    );
                    if metrics.forearm_twist.abs() > 1e-9 {
                        engaged = true;
                    } else {
                        assert!(
                            (metrics.requested_twist - metrics.twist).abs() < 1e-9,
                            "{sport:?} step {step} hand {hand}: unclamped demand passes through"
                        );
                    }
                }
                let requested = posed.wrist[0].requested_twist;
                max_abs_requested = max_abs_requested.max(requested.abs());
                max_abs_requested = max_abs_requested.max(posed.wrist[1].requested_twist.abs());
                // rendered hand + elbow world continuity, recomputed from the
                // returned locals through the same FK the Workspace runs:
                // root-local translation is world, every child adds its local
                // translation rotated by the accumulated parent rotation.
                let hand_fk = {
                    let b0 = solver.bindings[0];
                    let mut chain = vec![];
                    let mut cur = Some(b0.terminal);
                    while let Some(j) = cur {
                        chain.push(j);
                        cur = solver_parent(&solver, j);
                    }
                    chain.reverse();
                    let mut pos = [0.0f64; 3];
                    let mut rot = [0.0f64, 0.0, 0.0, 1.0];
                    for &j in &chain {
                        let l = &posed.locals[j];
                        let t = crate::replay::equipment::rotate_vec(rot, l.translation);
                        pos = [pos[0] + t[0], pos[1] + t[1], pos[2] + t[2]];
                        rot = crate::replay::equipment::quat_mul(rot, l.rotation);
                    }
                    let elbow = {
                        // position at the lower joint: accumulate through the
                        // chain minus the terminal's local contribution
                        let mut p = [0.0f64; 3];
                        let mut r = [0.0f64, 0.0, 0.0, 1.0];
                        for &j in &chain[..chain.len() - 1] {
                            let l = &posed.locals[j];
                            let t = crate::replay::equipment::rotate_vec(r, l.translation);
                            p = [p[0] + t[0], p[1] + t[1], p[2] + t[2]];
                            r = crate::replay::equipment::quat_mul(r, l.rotation);
                        }
                        p
                    };
                    // The point the arm chain actually closes on — the rig
                    // contact offset rotated by the solved hand frame. This
                    // is the quantity that must NEVER jump: the hand rides
                    // its equipment, and the equipment does not teleport.
                    let contact = add(
                        pos,
                        crate::replay::equipment::rotate_vec(
                            rot,
                            effective_hand_offset(sport, -1.0, solver.bindings[0].offset),
                        ),
                    );
                    (pos, elbow, rot, contact)
                };
                let (hand_w, elbow_w, hand_q, contact_w) = hand_fk;
                if let Some((last_e, last_h, last_q, last_c)) = prev_elbow {
                    let d = length(sub(elbow_w, last_e));
                    let dh = length(sub(hand_w, last_h));
                    let dc = length(sub(contact_w, last_c));
                    // Wrap-aware angular distance: the quaternion double
                    // cover is collapsed with |dot| (both factors of a unit
                    // quaternion). The pre-fix form was two defects in one
                    // expression — `2·acos(q[3]).clamp(-1, 1)` carried no
                    // `abs`, so the double cover was not collapsed at all
                    // (it never bit only because `q[3]` happens to stay
                    // positive through this sweep), and the clamp was applied
                    // to `acos`'s *result* rather than its argument, which is
                    // dead on the lower bound and would have saturated `dq`
                    // at 2.0 rad instead of erroring. Both are gone with the
                    // form below, and `wrap_signed(dq)` — the identity on the
                    // whole reachable range, i.e. a safeguard that could
                    // never fire — is gone with them.
                    let dq = {
                        let q = quat_mul(hand_q, conjugate(last_q));
                        2.0 * q[3].abs().min(1.0).acos()
                    };
                    if sport == Sport::Skierg {
                        let oracle_step = oracle.at(step);
                        let oracle_window = oracle.window(step);
                        assert!(
                            dc < POSITION_TOL,
                            "{sport:?} step {step}: contact jumps {dc:.4} \
                             (cyc {:.4}, oracle {:.4}, TOL {POSITION_TOL})",
                            stroke.cycle_frac,
                            oracle_step.contact
                        );
                        // Phase-tolerant parity: the port's refinements cross
                        // their ±π singularities up to ORACLE_WINDOW steps
                        // from the web's (window 1 lags 10 steps; window 2's
                        // crossing phase is the open divergence recorded as
                        // ranking 14 in docs/parity-coverage.md, issue #43),
                        // so each step is compared against the web's own
                        // worst *neighbourhood* rather than its same-index
                        // value. The `<=` bounds below are the one-sided half
                        // of this comparison (the port may not move more than
                        // the web); the two-sided half — the port may not
                        // *smooth away* a snap the web takes — is the
                        // magnitude-and-phase snap match after the loop, and
                        // it holds for window 1 only, with window 2 pinned as
                        // an absence.
                        let (w_hand, w_elbow, w_ori, w_contact) = (
                            oracle_window.hand,
                            oracle_window.elbow,
                            oracle_window.orientation,
                            oracle_window.contact,
                        );
                        assert!(
                            dh <= w_hand + ORACLE_SLACK + POSITION_TOL,
                            "{sport:?} step {step}: hand moves {dh:.4} against the web's \
                             neighbourhood worst {w_hand:.4} (cyc {:.4})",
                            stroke.cycle_frac
                        );
                        assert!(
                            d <= w_elbow + ORACLE_SLACK + POSITION_TOL,
                            "{sport:?} step {step}: elbow moves {d:.4} against the web's \
                             neighbourhood worst {w_elbow:.4} (cyc {:.4}, hand {dh:.4})",
                            stroke.cycle_frac
                        );
                        assert!(
                            dc <= w_contact + ORACLE_SLACK + POSITION_TOL,
                            "{sport:?} step {step}: contact moves {dc:.4} against the web's \
                             neighbourhood worst {w_contact:.4} (cyc {:.4})",
                            stroke.cycle_frac
                        );
                        // The orientation comparison is one-sided on purpose:
                        // the port may not rotate further in one step than
                        // the web's own neighbourhood does, but it is not
                        // required to reproduce a snap the web takes at a
                        // different phase (ranking 14). Its faithfulness
                        // where it does snap is pinned below.
                        assert!(
                            dq <= w_ori + ORIENTATION_SLACK,
                            "{sport:?} step {step}: hand orientation jumps {dq:.4} against \
                             the web's neighbourhood worst {w_ori:.4} (cyc {:.4})",
                            stroke.cycle_frac
                        );
                    } else {
                        // RowErg and BikeErg have no inherited ±π snaps: both
                        // stay under these budgets through the whole cycle
                        // at the densities above. The old 4.8 mm rower measurement
                        // used the incorrect low pelvis and is retired.
                        assert!(
                            dc < POSITION_TOL,
                            "{sport:?} step {step}: contact jumps {dc:.4}"
                        );
                        assert!(
                            dh < POSITION_TOL,
                            "{sport:?} step {step}: hand jumps {dh:.4}"
                        );
                        assert!(
                            d < POSITION_TOL,
                            "{sport:?} step {step}: elbow jumps {d:.4} (hand {dh:.4})"
                        );
                        assert!(
                            dq < ORIENTATION_TOL,
                            "{sport:?} step {step}: hand orientation jumps {dq:.4}"
                        );
                    }
                    if sport == Sport::Skierg {
                        oracle_measured[step] = OracleStep {
                            hand: dh,
                            elbow: d,
                            orientation: dq,
                            contact: dc,
                        };
                        oracle_residual[step] =
                            posed.residuals.left_hand.max(posed.residuals.right_hand);
                        // Ranking 13 of docs/parity-coverage.md: the SkiErg
                        // grip shortfall that `is_usable` never caught only
                        // because the one test sampling it strides 0.025 of
                        // the cycle across a 0.005-wide breach. With the
                        // chain closing on the sport's grip channel the hand
                        // stays on its target through the whole window
                        // (worst 0.0090 m against the 0.09 m limit, down from
                        // 0.1016 m), so the dense guard asserts it directly.
                        //
                        // `GRIP_CONTACT_BUDGET` was NOT tuned around that
                        // 0.0090: it predates this fix (Phase 5b, `558c590`)
                        // and is stricter than the old gate it replaces
                        // (`is_usable()` forgave 0.01 + 0.08 = 0.09 for
                        // hands). But the 0.0090 is the residue of issue #40's
                        // coupling — the port's snap still spreads ~2.1x
                        // further along the arm chain than the web's, whose
                        // own residual stays under 9.4e-7 through its snaps —
                        // so the ~10% margin under this budget is measuring
                        // **issue #44**, and whoever trips this assert next
                        // should read that issue before retuning the budget.
                        assert!(
                            oracle_residual[step] <= GRIP_CONTACT_BUDGET,
                            "skierg step {step}: hand misses its grip by \
                             {:.4} m (budget {GRIP_CONTACT_BUDGET})",
                            oracle_residual[step]
                        );
                    }
                }
                prev_elbow = Some((elbow_w, hand_w, hand_q, contact_w));
                if let Some(last) = previous {
                    let mut delta = (requested - last).abs();
                    if delta > std::f64::consts::PI {
                        delta = 2.0 * std::f64::consts::PI - delta;
                    }
                    assert!(
                        delta < std::f64::consts::PI / 2.0,
                        "{sport:?} step {step}: twist demand jumps {delta}"
                    );
                }
                previous = Some(requested);
            }
            // Post-Phase-7.5 invariants, per sport:
            // - The rower's sweep/feather grip still drives wrist demands far
            //   beyond the 75° budget, so its clamp path must engage.
            // - The skierg's rewritten pass structure (fixed plant + measured
            //   segments + the web's per-phase bend hint) drives the
            //   pre-clamp demand to *saturate* at the 30° keep budget
            //   (measured max |requested_twist| = π/6 + ~1.4e-15 at step
            //   222) — not "inside with headroom". Before the rewrite,
            //   branch-flip defects inflated the demand past the budget (a
            //   recorded 1.74 rad snap); the clamp engaging there was
            //   measuring the defect, not coverage. The flat-wrist law
            //   (`refine_grip_spin_for_wrist` + budgets) is separately
            //   pinned by core's unit tests, so the clamp path stays tested.
            // - The bike's static hood frame never engages — its wrist is
            //   frozen by design.
            match sport {
                Sport::Rower => {
                    assert!(engaged, "{sport:?}: the budget clamp never engaged");
                }
                Sport::Skierg => {
                    assert_skierg_twist_saturates_at_keep(max_abs_requested, engaged);
                    // Parity is two-sided. The oracle comparison above allows
                    // the port to snap where the web snaps; this half refuses
                    // the opposite failure — a port that smoothed the snap
                    // away would satisfy every `<=` above and silently
                    // diverge from the rendered oracle. Every one of the web's
                    // own large orientation steps must have a port step of
                    // comparable magnitude inside the phase window.
                    {
                        let worst = |key: fn(&OracleStep) -> f64| {
                            oracle_measured
                                .iter()
                                .enumerate()
                                .max_by(|a, b| key(a.1).total_cmp(&key(b.1)))
                                .map_or((0, 0.0), |(i, m)| (i, key(m)))
                        };
                        let web_worst = |key: fn(&OracleStep) -> f64| {
                            oracle
                                .steps
                                .iter()
                                .enumerate()
                                .max_by(|a, b| key(a.1).total_cmp(&key(b.1)))
                                .map_or((0, 0.0), |(i, m)| (i, key(m)))
                        };
                        println!(
                            "guard report: port hand {:?} web {:?} | port elbow {:?} web {:?} | \
                             port contact {:?} web {:?} | port ori {:?} web {:?}",
                            worst(|m| m.hand),
                            web_worst(|m| m.hand),
                            worst(|m| m.elbow),
                            web_worst(|m| m.elbow),
                            worst(|m| m.contact),
                            web_worst(|m| m.contact),
                            worst(|m| m.orientation),
                            web_worst(|m| m.orientation),
                        );
                        let port_snaps: Vec<(usize, f64)> = oracle_measured
                            .iter()
                            .enumerate()
                            .filter(|(_, m)| m.orientation > SNAP_FLOOR)
                            .map(|(i, m)| (i, (m.orientation * 1e4).round() / 1e4))
                            .collect();
                        let web_snaps: Vec<(usize, f64)> = oracle
                            .steps
                            .iter()
                            .enumerate()
                            .filter(|(_, m)| m.orientation > SNAP_FLOOR)
                            .map(|(i, m)| (i, (m.orientation * 1e4).round() / 1e4))
                            .collect();
                        println!("guard report: port snaps {port_snaps:?} web snaps {web_snaps:?}");
                        let worst_res = oracle_residual
                            .iter()
                            .enumerate()
                            .max_by(|a, b| a.1.total_cmp(b.1))
                            .map_or((0, 0.0), |(i, r)| (i, *r));
                        println!(
                            "guard report: port hand residual worst {:.4} at step {} (is_usable                              limit 0.09)",
                            worst_res.1, worst_res.0
                        );
                    }
                    let port_snaps: Vec<(usize, f64)> = oracle_measured
                        .iter()
                        .enumerate()
                        .filter(|(_, m)| m.orientation > SNAP_FLOOR)
                        .map(|(i, m)| (i, (m.orientation * 1e4).round() / 1e4))
                        .collect();
                    let web_snaps: Vec<(usize, f64)> = oracle
                        .steps
                        .iter()
                        .enumerate()
                        .filter(|(_, m)| m.orientation > SNAP_FLOOR)
                        .map(|(i, m)| (i, (m.orientation * 1e4).round() / 1e4))
                        .collect();
                    // The fixture's shape is part of the claim: exactly the
                    // web's two refinement ±π crossings, one per window.
                    assert_eq!(
                        web_snaps.len(),
                        2,
                        "the oracle must carry the web's two refinement snaps; got {web_snaps:?}"
                    );
                    // A web snap is established by the port only when a port
                    // snap is **in phase and of comparable magnitude** —
                    // [`port_establishes_snap`], unit-tested below. The two
                    // windows are 877 steps apart and each scans ±20, so a
                    // window-1 snap can never reach window 2 regardless; the
                    // rule's job is to refuse a stray in-phase step that
                    // would otherwise satisfy window 2's absence record (a
                    // fresh defect in the spin region reading as "ranking 14
                    // fixed"). The "one snapshot per window" assert below is
                    // what keeps "nearest" well defined.
                    for (snap_index, (step, expected)) in web_snaps.iter().enumerate() {
                        let lo = step.saturating_sub(ORACLE_WINDOW);
                        let hi = (step + ORACLE_WINDOW).min(oracle_measured.len() - 1);
                        let matched = oracle_measured[lo..=hi]
                            .iter()
                            .filter(|measured| measured.orientation >= expected - ORIENTATION_SLACK)
                            .count();
                        let nearest = port_snaps
                            .iter()
                            .map(|&(i, value)| (i, value, i.abs_diff(*step)))
                            .min_by_key(|&(_, _, distance)| distance);
                        if snap_index == 0 {
                            // Window 1 (the tilt refinement, late press) is
                            // faithful: the port must render the web's snap,
                            // within the phase window and magnitude slack.
                            assert!(
                                port_establishes_snap(&port_snaps, *step, *expected),
                                "the web snaps {expected:.4} rad about step {step}, but the \
                                 port never reaches it within ±{ORACLE_WINDOW} steps — its \
                                 window-1 snap has been smoothed away (port snaps: \
                                 {port_snaps:?}, nearest {nearest:?})"
                            );
                        } else {
                            // Window 2 (the spin refinement, mid flight) is the
                            // open divergence: ranking 14 of
                            // docs/parity-coverage.md (issue #43) records that
                            // the port's spin angle runs on a different
                            // trajectory and fired 39 samples early at 32%
                            // smaller magnitude before this fix; with the
                            // position coupling gone it no longer fires at
                            // all, while the web still snaps 1.675 rad here.
                            // Recorded, not asserted away — when ranking 14 is
                            // fixed, this branch is what must change, and the
                            // change is the point. The check is
                            // phase-and-magnitude (see `established`), so a
                            // wrong-phase port snap cannot fake the fix.
                            assert!(
                                !port_establishes_snap(&port_snaps, *step, *expected),
                                "the port renders a snap within ±{ORACLE_WINDOW} steps of step \
                                 {step} comparable to the web's {expected:.4} rad (port snaps: \
                                 {port_snaps:?}, nearest {nearest:?}, matched {matched}) — if \
                                 ranking 14 (issue #43) has been fixed, update this record (and \
                                 the docs) rather than loosening it"
                            );
                        }
                    }
                    // Whatever the port's own snap table is, it must stay one
                    // snapshot per window: a second snap in the neighbourhood
                    // is a fresh defect, not parity.
                    for (step, value) in &port_snaps {
                        let neighbours = port_snaps
                            .iter()
                            .filter(|(other, _)| other.abs_diff(*step) <= ORACLE_WINDOW)
                            .count();
                        assert_eq!(
                            neighbours, 1,
                            "step {step} ({value:.4} rad) is one of {neighbours} port snaps \
                             inside ±{ORACLE_WINDOW} steps"
                        );
                    }
                }
                Sport::Bike => {
                    assert!(
                        !engaged,
                        "{sport:?}: the static grip must stay inside its keep budget"
                    );
                }
            }
        }
    }

    #[test]
    fn seam_split_preserves_the_forearm_world_and_halves_the_excess() {
        use rowplay_core::replay::wrist::SKI_PRONATION_SHOULDER_SHARE;
        // Synthetic arm: root → upper → middle → terminal, each 0.3 along
        // −Y, identity rest rotations.
        let local = |y: f64| LocalTransform {
            translation: [0.0, y, 0.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
        };
        let parent: Vec<Option<usize>> = vec![None, Some(0), Some(1), Some(2)];
        let order = vec![0, 1, 2, 3];
        let binding = Binding {
            upper: 1,
            lower: 2,
            terminal: 3,
            offset: [0.0, 0.0, 0.0],
            bend_hint: [0.0, 0.0, 1.0],
        };
        // Twist the forearm 0.8 rad about its long axis past the snapshot.
        let snapshot = [0.0, 0.0, 0.0, 1.0];
        let twisted = axis_angle([0.0, 1.0, 0.0], 0.8);
        let mut work = Workspace::new(
            vec![local(0.0), local(-0.3), local(-0.3), local(-0.3)],
            &parent,
            &order,
        );
        work.locals[2].rotation = twisted;
        work.recompute_subtree(2);
        let middle_world_before = work.world_rot[2];
        let roll = work.split_seam_excess(&binding, snapshot, [0.0, 1.0, 0.0]);
        assert!(
            (roll - 0.8 * SKI_PRONATION_SHOULDER_SHARE).abs() < 1e-12,
            "{roll}"
        );
        // The forearm world (and therefore every descendant) is bit-exact.
        for (axis, expected) in middle_world_before.iter().enumerate() {
            assert!((work.world_rot[2][axis] - expected).abs() < 1e-12, "{axis}");
        }
        // The humerus visibly carries the roll: its world orientation moved
        // about its own (downward, elbow-minus-shoulder) long axis by
        // exactly the roll.
        let upper_world_after = work.world_rot[1];
        let expected = axis_angle([0.0, -1.0, 0.0], roll);
        for axis in 0..4 {
            assert!(
                (upper_world_after[axis] - expected[axis]).abs() < 1e-12,
                "{upper_world_after:?}"
            );
        }
        // Below-threshold excess is a no-op returning 0.
        let mut still = Workspace::new(
            vec![local(0.0), local(-0.3), local(-0.3), local(-0.3)],
            &parent,
            &order,
        );
        assert_eq!(
            still.split_seam_excess(&binding, snapshot, [0.0, 1.0, 0.0]),
            0.0
        );
        // A degenerate humerus axis (shoulder == elbow) is a no-op too.
        let mut collapsed = Workspace::new(
            vec![local(0.0), local(-0.3), local(0.0), local(-0.3)],
            &parent,
            &order,
        );
        collapsed.locals[2].rotation = twisted;
        collapsed.recompute_subtree(2);
        assert_eq!(
            collapsed.split_seam_excess(&binding, snapshot, [0.0, 1.0, 0.0]),
            0.0
        );
    }

    #[test]
    fn ski_shoulder_share_engages_on_the_water_and_rests_on_land() {
        // Pose-level: the share is SkiErg-only and engages where the seam
        // demand runs hot.
        let athlete = web_reference_rig();
        let solver = PoseSolver::new(&athlete).expect("plan");
        use crate::replay::grip::{grip_frames, warped_cycle};
        let poser = |sport: Sport, step: u32| -> Posed {
            let name = match sport {
                Sport::Rower => "rower",
                Sport::Skierg => "skierg",
                Sport::Bike => "bike",
            };
            let clip = athlete.clip_for(name).expect("clip");
            let phase = f64::from(step) / 40.0 * std::f64::consts::TAU;
            let stroke = fallback_stroke_pose(sport, phase, 30.0);
            let rig = solve_rig_pose(sport, &stroke, f64::from(step) * 3.0, false);
            let targets = rig_targets(&rig);
            let frames = grip_frames(
                sport,
                &rig,
                targets.poles,
                warped_cycle(stroke.warped_phase),
            );
            let clip_time = clip_fraction(
                stroke.cycle_frac,
                stroke.phase,
                stroke.drive_frac,
                clip.drive_end,
            ) * f64::from(clip.duration);
            solver.pose(
                &athlete,
                sport,
                clip,
                clip_time,
                &targets.contacts,
                &frames,
                targets.oar,
            )
        };
        for sport in [Sport::Rower, Sport::Bike] {
            for step in (0..40).step_by(5) {
                let posed = poser(sport, step);
                assert_eq!(posed.wrist[0].humerus_roll, 0.0);
                assert_eq!(posed.wrist[1].humerus_roll, 0.0);
            }
        }
        let mut engaged = false;
        for step in 0..40 {
            let posed = poser(Sport::Skierg, step);
            for hand in [0, 1] {
                let roll = posed.wrist[hand].humerus_roll;
                assert!(roll.is_finite());
                if roll.abs() > 1e-9 {
                    engaged = true;
                }
            }
        }
        assert!(engaged, "the shoulder share never engaged");
    }

    /// Issue #40's render-cadence re-measurement, kept as a reproducible
    /// probe (ignored: it prints a report, it does not assert).
    ///
    /// ```text
    /// cargo test -p rowplay-viewmodel --lib render_cadence_probe -- --ignored --nocapture
    /// ```
    ///
    /// The dense guard samples 2000 steps/cycle; the screen shows 60 frames
    /// per second at 41 spm, so a guard-density discontinuity is spread over a
    /// frame interval and competes with the stroke's own speed. This probe
    /// reproduces the #35 method — 60 fps, 41 spm, the rendered hand's
    /// frame-to-frame motion, all three sports — so a fix can be checked
    /// against the thing the athlete actually sees. The web's equivalent
    /// numbers come from `tools/web-tilt-probe.mjs`'s sibling driver (same
    /// avatar, same rate); the port's must stay in the same band.
    #[test]
    #[ignore = "measurement probe: prints a report, asserts nothing"]
    fn render_cadence_probe() {
        use crate::replay::equipment::rotate_vec;
        use crate::replay::grip::{grip_frames, warped_cycle};
        let athlete = web_reference_rig();
        let solver = PoseSolver::new(&athlete).expect("plan");
        const FPS: f64 = 60.0;
        const SPM: f64 = 41.0;
        const FRAMES: usize = 400;
        for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
            let clip = athlete.clip_for(sport_name(sport)).expect("clip");
            let mut prev: Option<[f64; 3]> = None;
            let mut rows: Vec<(usize, f64, f64)> = Vec::new();
            for frame in 0..FRAMES {
                let time = frame as f64 / FPS;
                let cycle = (time * SPM / 60.0).fract();
                let stroke = fallback_stroke_pose(sport, cycle * std::f64::consts::TAU, SPM);
                let rig = solve_rig_pose(sport, &stroke, time * 3.0, false);
                let targets = rig_targets(&rig);
                let frames = grip_frames(
                    sport,
                    &rig,
                    targets.poles,
                    warped_cycle(stroke.warped_phase),
                );
                let clip_time = clip_fraction(
                    stroke.cycle_frac,
                    stroke.phase,
                    stroke.drive_frac,
                    clip.drive_end,
                ) * f64::from(clip.duration);
                let posed = solver.pose(
                    &athlete,
                    sport,
                    clip,
                    clip_time,
                    &targets.contacts,
                    &frames,
                    targets.oar,
                );
                // The rendered hand origin, through the same FK the guard uses.
                let binding = solver.bindings[0];
                let mut chain = vec![];
                let mut cur = Some(binding.terminal);
                while let Some(j) = cur {
                    chain.push(j);
                    cur = solver_parent(&solver, j);
                }
                chain.reverse();
                let mut pos = [0.0f64; 3];
                let mut rot = [0.0f64, 0.0, 0.0, 1.0];
                for &j in &chain {
                    let local = &posed.locals[j];
                    let t = rotate_vec(rot, local.translation);
                    pos = [pos[0] + t[0], pos[1] + t[1], pos[2] + t[2]];
                    rot = quat_mul(rot, local.rotation);
                }
                if let Some(last) = prev {
                    rows.push((frame, stroke.cycle_frac, length(sub(pos, last))));
                }
                prev = Some(pos);
            }
            println!("--- {sport:?} (60 fps, {SPM} spm, {FRAMES} frames) ---");
            for (name, lo, hi) in [
                ("window 1 (tilt wrap)", 0.255, 0.275),
                ("window 2 (spin wrap)", 0.678, 0.698),
                ("press ramp", 0.19, 0.24),
            ] {
                let in_window = rows.iter().filter(|(_, c, _)| (lo..=hi).contains(c));
                let (worst_frame, worst_cycle, worst) =
                    in_window.fold((0usize, 0.0f64, 0.0f64), |best, (f, c, d)| {
                        if *d > best.2 { (*f, *c, *d) } else { best }
                    });
                println!(
                    "  {name}: max {worst:.4} m/frame at frame {worst_frame} (cyc {worst_cycle:.4})"
                );
            }
        }
    }

    #[test]
    fn a_broken_contract_chain_is_a_named_error() {
        let mut athlete = web_reference_rig();
        athlete.contacts[0].0 = "v4Hips".to_owned();
        let error = PoseSolver::new(&athlete).expect_err("hips have no two ancestors");
        assert!(error.to_string().contains("left-hand"), "{error}");
    }
}
