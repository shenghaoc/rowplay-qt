// SPDX-License-Identifier: GPL-3.0-or-later
//! The pose of the modelled athlete (ADR 0022).
//!
//! The SkiErg pose comes from its reference strokes, with IK for its
//! contacts (`stroke`). For the RowErg and the BikeErg, the rig pose of the
//! step gives the contact targets and the attitudes ([`BodyPose`]).
//! `docs/athlete.md`, "RowErg and BikeErg", gives the steps of the solve.
//!
//! The pose is a function of the rig pose of the step only. The solve does
//! not allocate.

use glam::{DQuat, DVec3};
use rowplay_core::models::Sport;
use rowplay_core::replay::hand_grip::{GripSurface, HandFrame};
use rowplay_core::replay::joint_angles::{RangeOfMotion, WRIST_DEVIATION, hinge};
use rowplay_core::replay::rig_pose::{Attitude, BodyPose, SportRigPose};
use rowplay_core::replay::row_equipment::{
    CROSSOVER_CHEST_TURN, CROSSOVER_PROTRACTION, crossover_weight, oarlock,
    rower_closest_grip_distance, rower_requested_wrist_reach, side_oar_roll, solve_rower_oar_yaw,
};
use rowplay_core::replay::vector::quat_normalize_or_identity;
use rowplay_core::replay::wrist::{
    WristMetrics, WristRest, constrain_wrist_frame, grip_tilt_angle, orient_hand_with_frame,
    refine_grip_tilt_with_frame,
};
use thiserror::Error;

use super::athlete::{Athlete, BoneRole, Limb, Side};
use super::equipment::{axis_angle, oar_rotations_from_yaws, quat_mul};
use super::frame;
use super::grip::{
    GripFrame, GripTable, ROWER_PALM_TILT, ROWER_PALM_TILT_COMFORT, bike_grip_frames,
    rower_grip_frames, smoothstep,
};
use super::grip::{PolePivot, ski_pole_pivot};
use super::grip_surface::{GripSurfaces, MeasuredGrip};
use super::stroke_clip::StrokeClips;
use strum::VariantArray as _;

mod deformation;
pub mod mass;
mod stroke;
use super::pose::{
    ContactTargets, PolePlacement, Residuals, RowerOarInputs, bike_targets, geometry, rower_targets,
};
pub use stroke::{ArmOutcome, ClipArm, StrokePosed, from_isb, isb};

/// The number of bones that the solver poses.
const BONES: usize = frame::JOINT_COUNT;
const IDENTITY: DQuat = DQuat::IDENTITY;

pub use rowplay_core::replay::joint_angles::{ELBOW_FLEXION, KNEE_FLEXION, Radians};

/// The direction of each elbow before the sign of the side applies to `x`.
/// ADR 0022: the bend plane `[0.65, −0.22, −0.70]` turned by 12.4°. It keeps
/// the radial deviation of the RowErg wrist in the 20° normal range (16.77°
/// maximum).
const ARM_POLE: DVec3 = DVec3::new(0.80, -0.10, -0.60);
/// The direction of each elbow of the rower at the finish: out and a
/// little down. A lower elbow bends the wrist more. `armDraw` goes from
/// [`ARM_POLE`] to it.
const ROW_FINISH_POLE: DVec3 = DVec3::new(2.0, -0.3, -0.6);
/// The direction of each knee.
const LEG_POLE: DVec3 = DVec3::new(0.12, 0.18, 0.90);

/// The margin in metres between a limb and its full reach. A straight joint
/// has no bend plane.
const REACH_MARGIN: f64 = 0.002;

/// The sine of the minimum rest bend that gives a hinge (0.5 degrees).
const MIN_REST_BEND_SINE: f64 = 0.008_726_535_498_373_935;

/// The alternation of a hand stops when its orientation changes by less
/// than this value in radians.
const ARM_TOLERANCE: f64 = 1e-10;
/// The maximum number of alternations of a hand.
const ARM_PASS_GUARD: usize = 64;

/// The maximum fraction of the shoulder-to-wrist length of the straight arm
/// that the rider uses on the drops. The hip hinge leans the trunk until the
/// arms have this extension. At 0.96, the elbow has a flexion of
/// approximately 33 degrees. The value is an owner decision.
pub(crate) const BIKE_ARM_EXTENSION: f64 = 0.96;
/// The minimum angle of the torso (hip centre to shoulder centre) above the
/// horizontal for the BikeErg hip hinge. The rider holds the drops of a
/// track handlebar. Holliday and Swart, "Anthropometrics, flexibility and
/// training history as determinants for bicycle configuration", *Sports
/// Medicine and Health Science* 3(2), 2021, Table 2, give 40 degrees for the
/// hoods of a road handlebar. Fintelman, Sterling, Hemida and Li, "Optimal
/// cycling time trial position models: aerodynamics versus power output and
/// metabolic energy", *Journal of Biomechanics* 47(8), 2014, measured 0 to
/// 24 degrees in the time-trial position of 19 cyclists. The drops lie
/// between the two; the 22 degrees is an owner decision within that range.
pub const BIKE_MIN_TORSO_ANGLE: Radians = Radians::from_degrees(22.0);
/// Half of the width of the RowErg tangency ease, in square metres of the
/// squared reach margin ([`ease_tangency`]). It limits the oar yaw to
/// approximately 0.01 rad for each replay step at the finish.
const ROW_TANGENCY_EASE: f64 = 4e-3;
/// The range of the forearm's share in the palm plane where a tilt relief
/// fades in ([`tilt_guard`]).
const TILT_PLANE_SHARE: (f64, f64) = (0.15, 0.45);
/// The reason why the solver cannot pose the skeleton.
#[derive(Debug, Error, PartialEq)]
pub enum BodyError {
    /// A bone role has no joint.
    #[error("bone {0:?} names no joint of the skeleton")]
    MissingJoint(BoneRole),
    /// The joint of a bone has the wrong parent.
    #[error("bone {role:?} is not a child of {parent:?} in the skeleton")]
    Hierarchy {
        /// The bone.
        role: BoneRole,
        /// The role of the correct parent.
        parent: Option<BoneRole>,
    },
    /// A limb bone has no length.
    #[error("bone {0:?} has no length")]
    ZeroLength(BoneRole),
    /// An elbow or a knee is straight at rest, thus it has no hinge.
    #[error("the {0:?} joint is straight at rest, so its hinge is unknown")]
    StraightAtRest(BoneRole),
    /// The pole pivot has no measurement, or a reference stroke is out of
    /// its range.
    #[error("the pole's pivot: {0}")]
    PolePivot(String),
    /// The arm of a reference stroke is out of a joint range.
    #[error("the reference strokes leave the arms' ranges: {0}")]
    StrokeRange(String),
    /// The key of a corrective shape cannot drive its weight.
    #[error("corrective key {0}")]
    CorrectiveKey(String),
}

/// Returns the transform of each skin joint relative to its parent, in skin
/// order: the data that the renderer's `Skin` draws. `grips` has one table
/// for each hand.
#[must_use]
pub fn skin_locals(athlete: &Athlete, posed: &BodyPosed, grips: &[GripTable]) -> Vec<JointPose> {
    let mut locals: Vec<JointPose> = athlete
        .joints
        .iter()
        .map(|joint| JointPose {
            translation: joint.translation,
            rotation: joint.rotation,
        })
        .collect();
    for &role in BoneRole::VARIANTS {
        locals[athlete.joint(role)] = posed.locals[role.index()];
    }
    for (helper, rotation) in grips.iter().flat_map(|grip| grip.poses.iter()) {
        if let Some(joint) = athlete.joint_index(helper) {
            locals[joint].rotation = *rotation;
        }
    }
    if let Some(halves) = athlete.shoulder_halves {
        for (joint, rotation) in [halves.left, halves.right]
            .into_iter()
            .zip(posed.deformation.shoulder_halves)
        {
            locals[joint].rotation = rotation;
        }
    }
    locals
}

/// The transform of one bone relative to its parent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JointPose {
    /// Translation from the parent joint in metres.
    pub translation: DVec3,
    /// Rotation, quaternion `x, y, z, w`.
    pub rotation: DQuat,
}

impl JointPose {
    const REST: JointPose = JointPose {
        translation: DVec3::ZERO,
        rotation: IDENTITY,
    };
}

/// The flexion of each elbow and knee from straight.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Flexion {
    /// Left and right elbows.
    pub elbows: [Radians; 2],
    /// Left and right knees.
    pub knees: [Radians; 2],
}

/// The deformation block of the frame (ADR 0025).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Deformation {
    /// Weights of the corrective shapes, 0 to 1, in
    /// [`frame::CORRECTIVE_NAMES`] order.
    pub correctives: [f64; frame::CORRECTIVE_COUNT],
    /// Rotation of each shoulder helper relative to its clavicle (left,
    /// right), quaternion `x, y, z, w`.
    pub shoulder_halves: [DQuat; 2],
}

/// The posed skeleton of one step.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyPosed {
    /// Bone transforms in [`BoneRole::VARIANTS`] order.
    pub locals: [JointPose; BONES],
    /// The deformation block.
    pub deformation: Deformation,
    /// Contact residuals against the rig targets.
    pub residuals: Residuals,
    /// Wrist metrics (left, right). `None` for the SkiErg.
    pub wrist: Option<[WristMetrics; 2]>,
    /// Elbow and knee flexion.
    pub flexion: Flexion,
    /// Number of alternations of each hand (left, right).
    pub hand_passes: [usize; 2],
    /// RowErg only: the solved oar yaws (left, right).
    pub oar_yaw: Option<[f64; 2]>,
    /// RowErg only: the roll of each oar (left, right), with no sign. The two
    /// differ, because the gates have two heights and the hands cross.
    pub oar_roll: Option<[f64; 2]>,
    /// RowErg only: the weight of the crossover of the hands, 0 to 1
    /// ([`rowplay_core::replay::row_equipment::crossover_boat_roll`]).
    pub crossover: f64,
    /// SkiErg only: the poles (left, right).
    pub poles: Option<[PolePlacement; 2]>,
    /// BikeErg only: the forward hip hinge.
    pub hip_hinge: Option<Radians>,
}

/// The two-bone chain of a limb and its hinge.
#[derive(Debug, Clone, Copy)]
struct Chain {
    upper: BoneRole,
    lower: BoneRole,
    terminal: BoneRole,
    /// Shoulder to elbow (hip to knee) in metres.
    upper_length: f64,
    /// Elbow to wrist (knee to ankle) in metres.
    lower_length: f64,
    /// The hinge in the frame of the lower bone. A positive turn flexes the
    /// joint.
    hinge: DVec3,
    /// The axis of the lower bone in its frame.
    lower_axis: DVec3,
    /// Rest flexion in radians.
    rest_flexion: f64,
    range: RangeOfMotion,
    /// The direction of the joint in the rig frame.
    pole: DVec3,
}

#[derive(Debug, Clone, Copy)]
struct LimbSolve {
    upper: DQuat,
    lower: DQuat,
    flexion: f64,
}

/// The skeleton during the solve, parent first.
#[derive(Debug, Clone, Copy)]
struct Work {
    position: [DVec3; BONES],
    rotation: [DQuat; BONES],
    local: [DQuat; BONES],
}

/// The world turns of the trunk bones from their rest orientations.
#[derive(Debug, Clone, Copy)]
struct Trunk {
    pelvis: DQuat,
    spine: DQuat,
    chest: DQuat,
    neck: DQuat,
    head: DQuat,
    clavicles: DQuat,
    /// [`BodyPose::protraction`].
    protraction: f64,
}

impl Trunk {
    fn new(body: &BodyPose) -> Self {
        let pelvis = euler(body.pelvis);
        let torso = euler(body.torso);
        // The spine takes half of the turn, thus the trunk bends at two
        // joints.
        let spine = quat_mul(pelvis, half_turn(quat_mul(pelvis.conjugate(), torso)));
        Trunk {
            pelvis,
            spine,
            chest: torso,
            neck: quat_mul(torso, euler(body.neck)),
            head: quat_mul(torso, euler(body.head)),
            clavicles: quat_mul(torso, euler(body.girdle)),
            protraction: body.protraction,
        }
    }

    /// Returns the trunk turned forward about the hips by `angle`. The neck
    /// takes half of the turn and the head takes none, thus the rider
    /// continues to look along the track.
    fn hinged(self, angle: f64) -> Self {
        let turn = axis_angle(DVec3::X, angle);
        let on = |q: DQuat| quat_normalize_or_identity(quat_mul(turn, q));
        let half = axis_angle(DVec3::X, 0.5 * angle);
        Trunk {
            pelvis: on(self.pelvis),
            spine: on(self.spine),
            chest: on(self.chest),
            neck: quat_normalize_or_identity(quat_mul(half, self.neck)),
            head: self.head,
            clavicles: on(self.clavicles),
            protraction: self.protraction,
        }
    }

    /// Returns the trunk with the chest turned about the vertical by `angle`.
    /// The pelvis stays on the seat, the spine takes half of the turn, and the
    /// head continues to look along the boat.
    fn turned(self, angle: f64) -> Self {
        let on = |share: f64, q: DQuat| {
            quat_normalize_or_identity(quat_mul(axis_angle(DVec3::Y, share * angle), q))
        };
        Trunk {
            spine: on(0.5, self.spine),
            chest: on(1.0, self.chest),
            neck: on(0.5, self.neck),
            clavicles: on(1.0, self.clavicles),
            ..self
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ClosedArm {
    metrics: WristMetrics,
    passes: usize,
    flexion: f64,
}

#[derive(Debug, Clone, Copy)]
struct RowerArm {
    yaw: f64,
    grip: DVec3,
    closed: ClosedArm,
}

#[derive(Debug, Clone, Copy)]
struct RowerArms {
    yaws: [f64; 2],
    grips: [DVec3; 2],
    closed: [ClosedArm; 2],
    rolls: [f64; 2],
    crossover: f64,
}

/// Returns the hand frame of the athlete for `side`. The seat flesh is 0,
/// because the palm contact is on the skin.
#[must_use]
pub fn athlete_hand_frame(athlete: &Athlete, side: Side) -> HandFrame {
    let measured = athlete.hands.get(side);
    HandFrame {
        curl_axis: measured.curl_axis,
        palm_contact: measured.palm_contact,
        palm_normal: measured.palm_normal,
        long_axis: measured.long_axis,
        channel_direction: measured.palm_normal,
        seat_flesh: 0.0,
    }
}

/// The solver for one athlete.
#[derive(Debug, Clone)]
pub struct BodySolver {
    rest: [JointPose; BONES],
    rest_world: [DQuat; BONES],
    arms: [Chain; 2],
    legs: [Chain; 2],
    /// The rest hinge of each elbow (left, right) in the frame of the upper
    /// arm, with the sign of the ISB humerus frame.
    rest_hinges: [DVec3; 2],
    hands: [HandFrame; 2],
    wrists: [WristRest; 2],
    soles: [DVec3; 2],
    grips: GripSurfaces,
    stroke: StrokeClips,
    /// The plant point of each pole (left, right) for each clip.
    plant_tips: Vec<[DVec3; 2]>,
    /// The poles (left, right) of each clip at each sample.
    clip_poles: Vec<Vec<[stroke::ClipPole; 2]>>,
    pivots: [PolePivot; 2],
    drivers: deformation::Drivers,
}

const fn slot(side: Side) -> usize {
    match side {
        Side::Left => 0,
        Side::Right => 1,
    }
}

impl BodySolver {
    /// Makes the solver from the athlete and the grip surfaces of the drawn
    /// equipment ([`GripSurfaces::measure`]).
    ///
    /// # Errors
    /// Returns an error for a role without a joint, a joint with the wrong
    /// parent, a limb bone without length, a joint that is straight at rest,
    /// or a reference stroke out of range.
    pub fn new(athlete: &Athlete, grips: GripSurfaces) -> Result<Self, BodyError> {
        let mut rest = [JointPose::REST; BONES];
        for &role in BoneRole::VARIANTS {
            let joint = athlete
                .joints
                .get(athlete.joint(role))
                .ok_or(BodyError::MissingJoint(role))?;
            let parent = role.parent();
            if joint.parent != parent.map(|parent| athlete.joint(parent)) {
                return Err(BodyError::Hierarchy { role, parent });
            }
            rest[role.index()] = JointPose {
                translation: joint.translation,
                rotation: quat_normalize_or_identity(joint.rotation),
            };
        }
        let mut rest_work = Work {
            position: [DVec3::ZERO; BONES],
            rotation: [IDENTITY; BONES],
            local: [IDENTITY; BONES],
        };
        for &role in BoneRole::VARIANTS {
            let world = role.parent().map_or(rest[role.index()].rotation, |parent| {
                quat_mul(
                    rest_work.rotation[parent.index()],
                    rest[role.index()].rotation,
                )
            });
            rest_work.place(
                &rest,
                role,
                rest[0].translation,
                quat_normalize_or_identity(world),
            );
        }
        let chain = |side: Side, limbs: [Limb; 3], range: RangeOfMotion, pole: DVec3| {
            let [upper, lower, terminal] = limbs.map(|limb| BoneRole::sided(side, limb));
            Chain::measure(&rest, &rest_work, [upper, lower, terminal], range, {
                DVec3::new(side.sign() * pole[0], pole[1], pole[2])
            })
        };
        let arm = [Limb::UpperArm, Limb::Forearm, Limb::Hand];
        let leg = [Limb::UpperLeg, Limb::LowerLeg, Limb::Foot];
        let arms = [
            chain(Side::Left, arm, ELBOW_FLEXION, ARM_POLE)?,
            chain(Side::Right, arm, ELBOW_FLEXION, ARM_POLE)?,
        ];
        let legs = [
            chain(Side::Left, leg, KNEE_FLEXION, LEG_POLE)?,
            chain(Side::Right, leg, KNEE_FLEXION, LEG_POLE)?,
        ];
        let rest_hinge = |side: Side| {
            let at = |limb: Limb| rest_work.position[BoneRole::sided(side, limb).index()];
            let [shoulder, elbow, wrist] = arm.map(|limb| stroke::isb(at(limb), side));
            let bent = hinge(shoulder, elbow, wrist)
                .ok_or_else(|| BodyError::StraightAtRest(BoneRole::sided(side, Limb::Forearm)))?;
            let upper = BoneRole::sided(side, Limb::UpperArm).index();
            Ok::<_, BodyError>(rest_work.rotation[upper].conjugate() * stroke::from_isb(bent, side))
        };
        let rest_hinges = [rest_hinge(Side::Left)?, rest_hinge(Side::Right)?];
        let hands = [
            athlete_hand_frame(athlete, Side::Left),
            athlete_hand_frame(athlete, Side::Right),
        ];
        let wrist = |side: Side| {
            let role = BoneRole::sided(side, Limb::Hand);
            wrist_rest(rest[role.index()], hands[slot(side)])
        };
        let mut solver = BodySolver {
            rest,
            rest_world: rest_work.rotation,
            arms,
            legs,
            rest_hinges,
            hands,
            wrists: [wrist(Side::Left), wrist(Side::Right)],
            soles: [
                athlete.feet.left.sole_contact,
                athlete.feet.right.sole_contact,
            ],
            grips,
            stroke: athlete.skierg_stroke.clone(),
            plant_tips: Vec::new(),
            clip_poles: Vec::new(),
            pivots: [PolePivot::default(); 2],
            drivers: deformation::Drivers::new(athlete, &rest)?,
        };
        for side in Side::BOTH {
            let pivot = ski_pole_pivot(
                athlete,
                side,
                solver.hands[slot(side)],
                solver.measured_grip(Sport::Skierg, side),
            )
            .map_err(|error| BodyError::PolePivot(error.to_string()))?;
            // Tolerance for the f32 storage.
            let slack = 1e-6;
            for clip in athlete.skierg_stroke.clips() {
                if let Some((k, value)) = clip
                    .pivots()
                    .iter()
                    .map(|pivots| pivots[slot(side)])
                    .enumerate()
                    .find(|(_, value)| *value < pivot.least - slack || *value > pivot.most + slack)
                {
                    return Err(BodyError::PolePivot(format!(
                        "the {} m stroke's {side:?} pivot at sample {k} is {value} rad, outside {}..{}",
                        clip.meters(),
                        pivot.least,
                        pivot.most
                    )));
                }
            }
            solver.pivots[slot(side)] = pivot;
        }
        solver.plant_tips = athlete
            .skierg_stroke
            .clips()
            .iter()
            .map(|clip| solver.stroke_plant_tips(clip))
            .collect();
        solver.clip_poles = athlete
            .skierg_stroke
            .clips()
            .iter()
            .map(|clip| solver.stroke_clip_poles(clip))
            .collect();
        let outside: Vec<String> = athlete
            .skierg_stroke
            .clips()
            .iter()
            .flat_map(|clip| solver.stroke_clip_outside(clip))
            .collect();
        if !outside.is_empty() {
            return Err(BodyError::StrokeRange(outside.join("; ")));
        }
        Ok(solver)
    }

    /// Returns the measured surface that the hand of `side` holds on the
    /// equipment of `sport`.
    #[must_use]
    pub fn grip_surface(&self, sport: Sport, side: Side) -> &GripSurface {
        &self.grips.grip(sport, side).surface
    }

    /// Returns the measured grip of the hand of `side` on the equipment of
    /// `sport`: its surface, its extent and the wrapped SkiErg thumb.
    #[must_use]
    pub fn measured_grip(&self, sport: Sport, side: Side) -> &MeasuredGrip {
        self.grips.grip(sport, side)
    }

    /// Returns the pivot of the SkiErg pole in the closed hand of `side`.
    #[must_use]
    pub fn pole_pivot(&self, side: Side) -> &PolePivot {
        &self.pivots[slot(side)]
    }

    fn seats(&self, sport: Sport) -> [f64; 2] {
        Side::BOTH.map(|side| self.grip_surface(sport, side).radius)
    }

    /// Returns the hand frame for `side`.
    #[must_use]
    pub const fn hand_frame(&self, side: Side) -> HandFrame {
        self.hands[slot(side)]
    }

    /// Returns the centre of the grip channel of `sport` in the hand frame
    /// of `side`.
    #[must_use]
    pub fn channel(&self, sport: Sport, side: Side) -> DVec3 {
        self.hands[slot(side)].channel_centre(self.grip_surface(sport, side).radius)
    }

    /// Returns the upper arm plus the forearm in metres.
    #[must_use]
    pub(crate) fn structural_reach(&self, side: Side) -> f64 {
        let arm = &self.arms[slot(side)];
        arm.upper_length + arm.lower_length
    }

    /// Poses the athlete for one step. `warped_cycle`
    /// ([`super::grip::warped_cycle`]) is the clock of the RowErg's
    /// flat-wrist window. The SkiErg uses [`Self::pose_stroke`].
    #[must_use]
    pub fn pose(&self, rig: &SportRigPose, warped_cycle: f64) -> BodyPosed {
        let (sport, body, targets, mut frames) = match rig {
            SportRigPose::Rower(rower) => (
                Sport::Rower,
                &rower.body,
                rower_targets(rower),
                rower_grip_frames(rower, warped_cycle, self.seats(Sport::Rower)),
            ),
            SportRigPose::Bike(bike) => (
                Sport::Bike,
                &bike.body,
                bike_targets(bike, &self.grips.bike),
                bike_grip_frames(&self.grips.bike, self.seats(Sport::Bike)),
            ),
            SportRigPose::SkiErg(_) => return self.pose_stroke(rig).posed,
        };
        let mut contacts = targets.contacts;
        let mut work = Work {
            position: [DVec3::ZERO; BONES],
            rotation: [IDENTITY; BONES],
            local: [IDENTITY; BONES],
        };

        let trunk = Trunk::new(body);
        self.place_trunk(&mut work, &trunk, contacts.pelvis);
        let hip_hinge =
            (sport == Sport::Bike).then(|| self.bike_hip_hinge(&work, &contacts, &frames));
        if let Some(angle) = hip_hinge.filter(|angle| *angle > 0.0) {
            self.place_trunk(&mut work, &trunk.hinged(angle), contacts.pelvis);
        }

        let mut flexion = Flexion::default();
        for side in Side::BOTH {
            let target = match side {
                Side::Left => contacts.left_foot,
                Side::Right => contacts.right_foot,
            };
            let shoe = (sport == Sport::Rower).then(|| self.shoe_turn(side));
            flexion.knees[slot(side)] =
                Radians(self.place_leg(&mut work, side, body.feet[slot(side)], shoe, target));
        }

        let mut oar_yaw = None;
        let mut oar_roll = None;
        let mut crossover = 0.0;
        let mut arm_poles = [self.arms[0].pole, self.arms[1].pole];
        let mut closed_rower = None;
        if let Some(oar) = targets.oar {
            let arms = self.rower_arms(&mut work, trunk, oar, &mut frames);
            for side in Side::BOTH {
                set_hand(&mut contacts, side, arms.grips[slot(side)]);
            }
            oar_yaw = Some(arms.yaws);
            oar_roll = Some(arms.rolls);
            crossover = arms.crossover;
            closed_rower = Some(arms.closed);
        } else {
            for side in Side::BOTH {
                let s = slot(side);
                let target = match side {
                    Side::Left => contacts.left_hand,
                    Side::Right => contacts.right_hand,
                };
                arm_poles[s] = self.bike_arm_pole(&work, side, target, &frames[s]);
            }
        }

        let mut wrist = [WristMetrics::default(); 2];
        let mut hand_passes = [0; 2];
        for side in Side::BOTH {
            let s = slot(side);
            let target = match side {
                Side::Left => contacts.left_hand,
                Side::Right => contacts.right_hand,
            };
            let closed = closed_rower.map_or_else(
                || self.close_arm(&mut work, sport, side, target, &frames[s], arm_poles[s]),
                |closed| closed[s],
            );
            wrist[s] = closed.metrics;
            hand_passes[s] = closed.passes;
            flexion.elbows[s] = Radians(closed.flexion);
        }

        let contact = |role: BoneRole, offset: DVec3, target: DVec3| {
            let at = work.position[role.index()] + ((work.rotation[role.index()]) * offset);
            let value = (at - target).length();
            if value.is_finite() {
                value
            } else {
                f64::INFINITY
            }
        };
        let residuals = Residuals {
            left_hand: contact(
                BoneRole::LeftHand,
                self.channel(sport, Side::Left),
                contacts.left_hand,
            ),
            right_hand: contact(
                BoneRole::RightHand,
                self.channel(sport, Side::Right),
                contacts.right_hand,
            ),
            left_foot: contact(BoneRole::LeftFoot, self.soles[0], contacts.left_foot),
            right_foot: contact(BoneRole::RightFoot, self.soles[1], contacts.right_foot),
            pelvis: Some((work.position[BoneRole::Hips.index()] - contacts.pelvis).length()),
        };
        let locals = self.locals(&work);
        BodyPosed {
            deformation: self.deformation(&locals),
            locals,
            residuals,
            wrist: Some(wrist),
            flexion,
            hand_passes,
            oar_yaw,
            oar_roll,
            crossover,
            poles: None,
            hip_hinge: hip_hinge.map(Radians),
        }
    }

    /// Writes the 19 bones (translation xyz, rotation xyzw) and the
    /// deformation block into `frame`.
    pub fn pack(posed: &BodyPosed, frame: &mut [f32]) {
        let deformation = posed.deformation.correctives.iter().copied().chain(
            posed
                .deformation
                .shoulder_halves
                .iter()
                .flat_map(glam::DQuat::to_array),
        );
        if let Some(out) = frame.get_mut(frame::CORRECTIVES..frame::LENGTH) {
            for (value, target) in deformation.zip(out) {
                {
                    *target = value as f32;
                }
            }
        }
        for (slot, local) in posed.locals.iter().enumerate() {
            let at = frame::joint_offset(slot);
            let Some(out) = frame.get_mut(at..at + frame::JOINT_STRIDE) else {
                break;
            };
            let values = local
                .translation
                .to_array()
                .into_iter()
                .chain(local.rotation.to_array());
            for (value, target) in values.zip(out) {
                {
                    *target = value as f32;
                }
            }
        }
    }

    fn locals(&self, work: &Work) -> [JointPose; BONES] {
        let mut locals = self.rest;
        for &role in BoneRole::VARIANTS {
            let local = &mut locals[role.index()];
            local.rotation = quat_normalize_or_identity(work.local[role.index()]);
            if role == BoneRole::Hips {
                local.translation = work.position[role.index()];
            }
            local.translation = DVec3::select(
                local.translation.is_finite_mask(),
                local.translation,
                DVec3::ZERO,
            );
        }
        locals
    }

    fn place_trunk(&self, work: &mut Work, trunk: &Trunk, pelvis: DVec3) {
        let world = |role: BoneRole, turn: DQuat| {
            quat_normalize_or_identity(quat_mul(turn, self.rest_world[role.index()]))
        };
        for (role, turn) in [
            (BoneRole::Hips, trunk.pelvis),
            (BoneRole::Spine, trunk.spine),
            (BoneRole::Chest, trunk.chest),
            (BoneRole::Neck, trunk.neck),
            (BoneRole::Head, trunk.head),
        ] {
            work.place(&self.rest, role, pelvis, world(role, turn));
        }
        for side in Side::BOTH {
            self.place_clavicle(work, trunk, side, trunk.protraction);
        }
    }

    /// Places one clavicle, turned forward by `protraction` about the
    /// vertical of the chest.
    fn place_clavicle(&self, work: &mut Work, trunk: &Trunk, side: Side, protraction: f64) {
        let role = BoneRole::sided(side, Limb::Clavicle);
        let turn = quat_mul(
            trunk.clavicles,
            axis_angle(DVec3::Y, -side.sign() * protraction),
        );
        let origin = work.position[0];
        work.place(
            &self.rest,
            role,
            origin,
            quat_normalize_or_identity(quat_mul(turn, self.rest_world[role.index()])),
        );
    }

    fn shoulder(&self, work: &Work, side: Side) -> DVec3 {
        self.child_position(work, BoneRole::sided(side, Limb::UpperArm))
    }

    /// Returns the position of the joint of `role` from its placed parent.
    fn child_position(&self, work: &Work, role: BoneRole) -> DVec3 {
        let parent = role.parent().map_or(0, BoneRole::index);
        work.position[parent] + (work.rotation[parent] * (self.rest[role.index()].translation))
    }

    /// Returns the turn of the RowErg shoe about the vertical. The shoe is
    /// parallel to the axis of the boat, thus the axis of the foot (ankle to
    /// sole landmark, in plan) is along +z for all rest splays.
    fn shoe_turn(&self, side: Side) -> DQuat {
        let terminal = self.legs[slot(side)].terminal.index();
        let axis = self.rest_world[terminal] * (self.soles[slot(side)]);
        axis_angle(DVec3::Y, -axis[0].atan2(axis[2]))
    }

    /// Closes one leg on its sole target and returns the flexion of the
    /// knee. `shoe` turns the foot first.
    fn place_leg(
        &self,
        work: &mut Work,
        side: Side,
        foot: Attitude,
        shoe: Option<DQuat>,
        target: DVec3,
    ) -> f64 {
        let rest = self.rest_world[self.legs[slot(side)].terminal.index()];
        let held = quat_normalize_or_identity(quat_mul(
            euler(foot),
            shoe.map_or(rest, |turn| quat_mul(turn, rest)),
        ));
        self.place_leg_held(work, side, held, target)
    }

    /// Closes one arm on its grip. The grip orientation and the arm solve
    /// alternate until they agree, in the wrist budget.
    fn close_arm(
        &self,
        work: &mut Work,
        sport: Sport,
        side: Side,
        target: DVec3,
        frame: &GripFrame,
        pole: DVec3,
    ) -> ClosedArm {
        let s = slot(side);
        let chain = &self.arms[s];
        let channel = self.channel(sport, side);
        let clavicle = BoneRole::sided(side, Limb::Clavicle).index();
        let parent = work.rotation[clavicle];
        let shoulder = self.shoulder(work, side);
        // Each step starts from the plain channel orientation, thus the
        // result depends on the step only.
        let mut held = self.channel_orientation(side, frame);
        let mut passes = 0;
        loop {
            passes += 1;
            let wrist = target - (held * channel);
            let limb = solve_limb(chain, &self.rest, parent, shoulder, wrist, pole);
            let forearm = (limb.lower * chain.lower_axis).normalize_or(DVec3::NEG_Y);
            let desired = self.grip_orientation(sport, frame, side, forearm);
            let (twist, next, metrics) = self.wrist_budget(&limb, desired, side);
            if quat_angle(held, next) <= ARM_TOLERANCE || passes >= ARM_PASS_GUARD {
                self.place_arm(work, chain, &limb, twist, held);
                return ClosedArm {
                    metrics,
                    passes,
                    flexion: limb.flexion,
                };
            }
            held = next;
        }
    }

    /// Applies the wrist budget to a solved arm.
    /// Returns the forearm roll, the permitted hand orientation and the
    /// metrics. Without a finite solve, the hand keeps `desired`.
    fn wrist_budget(
        &self,
        limb: &LimbSolve,
        desired: DQuat,
        side: Side,
    ) -> (DQuat, DQuat, WristMetrics) {
        let local = quat_normalize_or_identity(quat_mul(limb.lower.conjugate(), desired));
        match constrain_wrist_frame(local, &self.wrists[slot(side)]) {
            Some(solved) => {
                let twist = if solved.redistributed {
                    solved.forearm_twist
                } else {
                    IDENTITY
                };
                let allowed = quat_normalize_or_identity(quat_mul(
                    quat_mul(limb.lower, twist),
                    solved.effector,
                ));
                (twist, allowed, solved.metrics)
            }
            None => (IDENTITY, desired, WristMetrics::default()),
        }
    }

    /// Puts a solved arm into `work`. The hand keeps the orientation that
    /// the solve used, thus the contact closes exactly.
    fn place_arm(
        &self,
        work: &mut Work,
        chain: &Chain,
        limb: &LimbSolve,
        twist: DQuat,
        hand: DQuat,
    ) {
        let origin = work.position[0];
        work.place(&self.rest, chain.upper, origin, limb.upper);
        work.place(
            &self.rest,
            chain.lower,
            origin,
            quat_normalize_or_identity(quat_mul(limb.lower, twist)),
        );
        work.place(&self.rest, chain.terminal, origin, hand);
    }

    /// Closes the two RowErg arms on their oars and turns the frames to the
    /// solved oars.
    ///
    /// The handles overlap when the oars are square, thus the hands cross. The
    /// left hand, on the starboard oar, goes over the right hand and leads to the
    /// stern. The first pass closes the arms with no crossover. Its mean
    /// yaw gives the weight of the crossover for the second pass.
    fn rower_arms(
        &self,
        work: &mut Work,
        trunk: Trunk,
        oar: RowerOarInputs,
        frames: &mut [GripFrame; 2],
    ) -> RowerArms {
        let mut arms = RowerArms {
            yaws: [0.0; 2],
            grips: [DVec3::ZERO; 2],
            closed: [ClosedArm::default(); 2],
            rolls: [0.0; 2],
            crossover: 0.0,
        };
        let mean = Side::BOTH
            .map(|side| {
                let arm = self.close_rower_arm(work, side, oar, &mut frames[slot(side)]);
                side.sign() * arm.yaw / 2.0
            })
            .iter()
            .sum();
        arms.crossover = crossover_weight(mean);
        let turned = trunk.turned(-arms.crossover * CROSSOVER_CHEST_TURN);
        self.place_trunk(work, &turned, work.position[0]);
        for side in Side::BOTH {
            let s = slot(side);
            let lead = side.sign() * arms.crossover * CROSSOVER_PROTRACTION;
            self.place_clavicle(work, &turned, side, trunk.protraction + lead);
            arms.rolls[s] = side_oar_roll(oar.roll, side.sign(), arms.crossover);
            let oar = RowerOarInputs {
                roll: arms.rolls[s],
                ..oar
            };
            let arm = self.close_rower_arm(work, side, oar, &mut frames[s]);
            arms.yaws[s] = arm.yaw;
            arms.grips[s] = arm.grip;
            arms.closed[s] = arm.closed;
        }
        arms
    }

    /// Closes one RowErg arm on its oar.
    ///
    /// The `armDraw` channel schedules the elbow flexion, which gives a
    /// shoulder-to-wrist reach ([`rower_requested_wrist_reach`]). The oar
    /// yaw puts the grip at that reach. The yaw solve uses a sphere about
    /// the shoulder, moved by the channel offset in the hand orientation.
    /// The hand orientation depends on the yaw, thus
    /// one loop finds the two.
    ///
    /// On a short arm, the schedule can ask for a grip nearer than the oar
    /// can come. Then the oar stops at the nearest point and the elbow folds
    /// less. [`ease_tangency`] limits the speed of the oar near that point.
    fn close_rower_arm(
        &self,
        work: &mut Work,
        side: Side,
        oar: RowerOarInputs,
        frame: &mut GripFrame,
    ) -> RowerArm {
        use geometry::{ROW_GRIP_AFT, ROW_GRIP_DROP, ROW_INBOARD_CONTACT};
        let s = slot(side);
        let sign = side.sign();
        let chain = &self.arms[s];
        let channel = self.channel(Sport::Rower, side);
        let clavicle = BoneRole::sided(side, Limb::Clavicle).index();
        let parent = work.rotation[clavicle];
        let shoulder = self.shoulder(work, side);
        let pivot = oarlock(sign);
        let pole = ARM_POLE.lerp(ROW_FINISH_POLE, oar.draw) * DVec3::new(sign, 1.0, 1.0);
        let inboard = -sign * ROW_INBOARD_CONTACT;
        let roll = -sign * oar.roll;
        let (lever, lever_roll, lead) = grip_lever(inboard, ROW_GRIP_DROP, ROW_GRIP_AFT, roll);
        let wrist_reach =
            rower_requested_wrist_reach(oar.draw, chain.upper_length, chain.lower_length);
        // The first pass uses the preferred yaw of the oar.
        frame.base = oar_rotations_from_yaws([sign * oar.preferred_yaw; 2], [oar.roll; 2])[s];
        frame.shaft_thumbward = frame.base * DVec3::NEG_X;
        let mut aim = self.channel_orientation(side, frame);
        let mut passes = 0;
        loop {
            passes += 1;
            let offset = aim * channel;
            let origin = shoulder + offset;
            let nearest = rower_closest_grip_distance(origin, pivot, lever, lever_roll);
            let radius = ease_tangency(wrist_reach, nearest);
            let yaw = solve_rower_oar_yaw(
                origin,
                pivot[0],
                pivot[1],
                pivot[2],
                lever,
                lever_roll,
                radius,
                sign * oar.preferred_yaw + lead,
                true,
            ) - lead;
            // The grip at that yaw, yaw then roll, as the yaw solve assumes.
            let orientation = quat_mul(axis_angle(DVec3::Y, yaw), axis_angle(DVec3::Z, roll));
            let grip = pivot + (orientation * DVec3::new(inboard, ROW_GRIP_DROP, ROW_GRIP_AFT));
            frame.base = oar_rotations_from_yaws([yaw; 2], [oar.roll; 2])[s];
            frame.shaft_thumbward = frame.base * DVec3::NEG_X;
            let wrist = grip - offset;
            let limb = solve_limb(chain, &self.rest, parent, shoulder, wrist, pole);
            let forearm = (limb.lower * chain.lower_axis).normalize_or(DVec3::NEG_Y);
            let desired = self.grip_orientation(Sport::Rower, frame, side, forearm);
            let (twist, next, metrics) = self.wrist_budget(&limb, desired, side);
            if quat_angle(aim, next) <= ARM_TOLERANCE || passes >= ARM_PASS_GUARD {
                self.place_arm(work, chain, &limb, twist, aim);
                return RowerArm {
                    yaw,
                    grip,
                    closed: ClosedArm {
                        metrics,
                        passes,
                        flexion: limb.flexion,
                    },
                };
            }
            aim = next;
        }
    }

    /// Returns the minimum forward hip hinge in radians that brings the two
    /// shoulders to [`BIKE_ARM_EXTENSION`] of their reach from the wrists
    /// on the bar, limited by [`BIKE_MIN_TORSO_ANGLE`].
    fn bike_hip_hinge(
        &self,
        work: &Work,
        contacts: &ContactTargets,
        frames: &[GripFrame; 2],
    ) -> f64 {
        let pivot = work.position[BoneRole::Hips.index()];
        let turned =
            |point: DVec3, angle: f64| pivot + (axis_angle(DVec3::X, angle) * (point - pivot));
        let shoulders = [
            self.shoulder(work, Side::Left),
            self.shoulder(work, Side::Right),
        ];
        let hips = [
            self.child_position(work, BoneRole::LeftUpperLeg),
            self.child_position(work, BoneRole::RightUpperLeg),
        ];
        // The wrist of each hand, with the hand in its channel orientation.
        let wrist = |side: Side, target: DVec3| {
            let hand = self.channel_orientation(side, &frames[slot(side)]);
            target - (hand * self.channel(Sport::Bike, side))
        };
        let hands = [
            wrist(Side::Left, contacts.left_hand),
            wrist(Side::Right, contacts.right_hand),
        ];
        let limits = [
            self.structural_reach(Side::Left) * BIKE_ARM_EXTENSION,
            self.structural_reach(Side::Right) * BIKE_ARM_EXTENSION,
        ];
        let reaches = |angle: f64| {
            (0..2).all(|i| (hands[i] - turned(shoulders[i], angle)).length() <= limits[i])
        };
        let torso_angle = |angle: f64| {
            let hip = (turned(hips[0], angle) + turned(hips[1], angle)) * 0.5;
            let shoulder = (turned(shoulders[0], angle) + turned(shoulders[1], angle)) * 0.5;
            let rise = shoulder - hip;
            rise[1].atan2(rise[2].abs())
        };
        if reaches(0.0) {
            return 0.0;
        }
        // The maximum hinge that keeps the torso above the minimum angle.
        let minimum = BIKE_MIN_TORSO_ANGLE.0;
        let mut bound = 0.0;
        if torso_angle(0.0) > minimum {
            let (mut low, mut high) = (0.0, std::f64::consts::FRAC_PI_2);
            for _ in 0..40 {
                let mid = 0.5 * (low + high);
                if torso_angle(mid) >= minimum {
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

    /// Returns the pole of the BikeErg elbow: the arm pole, turned about the
    /// shoulder-to-wrist line to the contact axis of the drop. The turn is
    /// the minimum that brings the forearm to 51 degrees from square to that
    /// axis, the ulnar limit of [`WRIST_DEVIATION`]. The limit is on the
    /// lean of the forearm, not on the ISB wrist angle. The hand and the
    /// trunk do not move with the pole.
    fn bike_arm_pole(&self, work: &Work, side: Side, target: DVec3, frame: &GripFrame) -> DVec3 {
        let chain = &self.arms[slot(side)];
        let parent = work.rotation[BoneRole::sided(side, Limb::Clavicle).index()];
        let shoulder = self.shoulder(work, side);
        let hand = self.channel_orientation(side, frame);
        let wrist = target - (hand * self.channel(Sport::Bike, side));
        let axis = frame.shaft_thumbward;
        let line = (wrist - shoulder).normalize_or(DVec3::NEG_Y);
        let around =
            |v: DVec3| (v - (line * v.dot(line))).normalize_or(line.any_orthonormal_vector());
        let from = around(chain.pole);
        let to = around(axis);
        let swing = from.cross(to).dot(line).atan2(from.dot(to));
        let pole = |share: f64| axis_angle(line, share * swing) * from;
        let within = |share: f64| {
            let limb = solve_limb(chain, &self.rest, parent, shoulder, wrist, pole(share));
            let along_upper = self.rest[chain.lower.index()].translation;
            let elbow = shoulder + (limb.upper * along_upper);
            (wrist - elbow).normalize_or(line).dot(axis) <= WRIST_DEVIATION.most.0.sin()
        };
        if within(0.0) {
            return chain.pole;
        }
        // Bisect to the minimum swing in the limit, or use the full swing.
        let (mut outside, mut inside) = (0.0, 1.0);
        for _ in 0..40 {
            let share = 0.5 * (outside + inside);
            if within(share) {
                inside = share;
            } else {
                outside = share;
            }
        }
        pole(inside)
    }

    /// Returns the grip-channel orientation of one hand without wrist
    /// refinements.
    fn channel_orientation(&self, side: Side, frame: &GripFrame) -> DQuat {
        let hand = self.hands[slot(side)];
        orient_hand_with_frame(
            frame.base,
            side.sign(),
            frame.radius,
            frame.shaft_thumbward,
            frame.roll_reference,
            None,
            hand,
        )
    }

    /// Returns the desired world frame of the hand on its grip, with the
    /// wrist refinements of the sport. `forearm` is the unit vector from the
    /// elbow to the wrist.
    fn grip_orientation(
        &self,
        sport: Sport,
        frame: &GripFrame,
        side: Side,
        forearm: DVec3,
    ) -> DQuat {
        let hand = self.hands[slot(side)];
        let mut desired = self.channel_orientation(side, frame);
        let shaft = frame.shaft_thumbward;
        let across = {
            let along = forearm.dot(shaft);
            (forearm - (shaft * along)).length()
        };
        match sport {
            Sport::Rower => {
                // The fingers roll the handle to feather the blade, thus the
                // flat-wrist roll stops there. The shaft stays diagonal in the
                // palm through the full stroke.
                let tilt = smoothstep(across, 0.12, 0.3);
                let weight = frame.flat_window * tilt;
                if weight > 1e-4 {
                    desired = flat_wrist_roll(desired, hand.long_axis, shaft, forearm, weight);
                }
                let guard = tilt_guard(desired, hand, forearm);
                desired = refine_grip_tilt_with_frame(
                    desired,
                    hand,
                    forearm,
                    ROWER_PALM_TILT_COMFORT,
                    ROWER_PALM_TILT,
                    tilt * guard,
                );
            }
            // The SkiErg hands come from `pose_stroke`.
            Sport::Bike | Sport::Skierg => {}
        }
        desired
    }
}

impl Chain {
    /// Reads the chain of a limb from the rest skeleton. The hinge is the
    /// normal of the plane of the rest bend.
    fn measure(
        rest: &[JointPose; BONES],
        placed: &Work,
        [upper, lower, terminal]: [BoneRole; 3],
        range: RangeOfMotion,
        pole: DVec3,
    ) -> Result<Self, BodyError> {
        let upper_length = rest[lower.index()].translation.length();
        if upper_length <= 1e-6 {
            return Err(BodyError::ZeroLength(upper));
        }
        let lower_length = rest[terminal.index()].translation.length();
        if lower_length <= 1e-6 {
            return Err(BodyError::ZeroLength(lower));
        }
        let first = placed.position[lower.index()] - placed.position[upper.index()];
        let second = placed.position[terminal.index()] - placed.position[lower.index()];
        let normal = first.cross(second);
        if normal.length() < MIN_REST_BEND_SINE * first.length() * second.length() {
            return Err(BodyError::StraightAtRest(lower));
        }
        let hinge = placed.rotation[lower.index()].conjugate() * normal.normalize();
        Ok(Chain {
            upper,
            lower,
            terminal,
            upper_length,
            lower_length,
            hinge,
            lower_axis: (rest[terminal.index()].translation * (1.0 / lower_length)),
            rest_flexion: normal.length().atan2(first.dot(second)),
            range,
            pole,
        })
    }
}

impl Work {
    /// Puts `role` at its world rotation. The hips go to `pelvis`.
    fn place(&mut self, rest: &[JointPose; BONES], role: BoneRole, pelvis: DVec3, rotation: DQuat) {
        let index = role.index();
        match role.parent() {
            None => {
                self.position[index] = pelvis;
                self.local[index] = rotation;
            }
            Some(parent) => {
                let parent = parent.index();
                self.position[index] =
                    self.position[parent] + (self.rotation[parent] * rest[index].translation);
                self.local[index] = quat_normalize_or_identity(quat_mul(
                    self.rotation[parent].conjugate(),
                    rotation,
                ));
            }
        }
        self.rotation[index] = rotation;
    }
}

/// The analytic two-bone solve. The law of cosines gives the flexion of the
/// lower bone for the distance from `root` to `target`, clamped to the range
/// of the joint and the reach of the limb. The upper bone points the chain
/// at `target` with the joint on the `pole` side. `parent` is the world
/// rotation of the parent of the upper bone.
fn solve_limb(
    chain: &Chain,
    rest: &[JointPose; BONES],
    parent: DQuat,
    root: DVec3,
    target: DVec3,
    pole: DVec3,
) -> LimbSolve {
    let (a, b) = (chain.upper_length, chain.lower_length);
    // The minimum root-to-terminal distance of the flexed limb.
    let folded = (a * a + b * b + 2.0 * a * b * chain.range.most.0.cos())
        .max(0.0)
        .sqrt()
        .max((a - b).abs() + REACH_MARGIN);
    let longest = a + b - REACH_MARGIN;
    let to_target = target - root;
    let distance = to_target.length().clamp(folded, longest);
    let cosine = ((distance * distance - a * a - b * b) / (2.0 * a * b)).clamp(-1.0, 1.0);
    let flexion = cosine.acos().min(chain.range.most.0);
    let lower_local = quat_mul(
        rest[chain.lower.index()].rotation,
        axis_angle(chain.hinge, flexion - chain.rest_flexion),
    );
    // The chain in the frame of the upper bone.
    let elbow = rest[chain.lower.index()].translation;
    let reach = elbow + (lower_local * (rest[chain.terminal.index()].translation));
    let x1 = reach.normalize_or(DVec3::NEG_Y);
    let hinge = lower_local * chain.hinge;
    let y1 = (hinge - (x1 * hinge.dot(x1))).normalize_or(x1.any_orthonormal_vector());
    let z1 = x1.cross(y1);
    let side = if elbow.dot(z1) < 0.0 { -1.0 } else { 1.0 };
    // The same frame in the world.
    let rest_upper = quat_mul(parent, rest[chain.upper.index()].rotation);
    let x2 = to_target.normalize_or(rest_upper * x1);
    let across = pole - (x2 * pole.dot(x2));
    let z2 =
        (across.normalize_or((rest_upper * z1).normalize_or(x2.any_orthonormal_vector()))) * side;
    let z2 = (z2 - (x2 * z2.dot(x2))).normalize_or(x2.any_orthonormal_vector());
    let y2 = z2.cross(x2);
    let upper = quat_normalize_or_identity(quat_mul(
        quat_from_axes(x2, y2, z2),
        quat_from_axes(x1, y1, z1).conjugate(),
    ));
    LimbSolve {
        upper,
        lower: quat_normalize_or_identity(quat_mul(upper, lower_local)),
        flexion,
    }
}

/// Returns the weight of a tilt relief: the wrap guard multiplied by a fade over [`TILT_PLANE_SHARE`].
///
/// The tilt angle uses the projection of the forearm into the palm plane.
/// With the wrist flexed almost square, the projection is short and the
/// angle moves through the ±π wrap in a few steps. The fade removes the
/// relief before that.
fn tilt_guard(desired: DQuat, hand: HandFrame, forearm: DVec3) -> f64 {
    let Some(angle) = grip_tilt_angle(desired, hand, forearm) else {
        return 0.0;
    };
    let normal = (desired * hand.palm_normal).normalize_or(DVec3::Y);
    let in_plane = (forearm - (normal * forearm.dot(normal))).length();
    wrap_guard(angle) * smoothstep(in_plane, TILT_PLANE_SHARE.0, TILT_PLANE_SHARE.1)
}

/// Returns the hand with the RowErg flat-wrist roll: a rotation about the shaft that puts the long axis of the hand on the
/// forearm. The roll decreases to zero near its ±π wrap.
fn flat_wrist_roll(
    hand: DQuat,
    long_axis: DVec3,
    shaft: DVec3,
    forearm: DVec3,
    weight: f64,
) -> DQuat {
    let project = |direction: DVec3| direction - (shaft * direction.dot(shaft));
    let long = project(hand * long_axis);
    let fore = project(forearm);
    if long.dot(long) <= 1e-8 || fore.dot(fore) <= 1e-8 {
        return hand;
    }
    let long = long.normalize();
    let fore = fore.normalize();
    let angle = long
        .cross(fore)
        .dot(shaft)
        .atan2(long.dot(fore).clamp(-1.0, 1.0));
    let applied = angle * weight * wrap_guard(angle);
    if applied.abs() < 1e-9 {
        return hand;
    }
    quat_normalize_or_identity(quat_mul(axis_angle(shaft, applied), hand))
}

/// The guard for a signed angle that wraps at ±π: 1 at more than 0.6 rad
/// from the wrap, 0 at less than 0.15 rad.
fn wrap_guard(angle: f64) -> f64 {
    wrap_guard_window(std::f64::consts::PI - angle.abs())
}

fn wrap_guard_window(to_wrap: f64) -> f64 {
    smoothstep(to_wrap, 0.15, 0.6)
}

/// Returns the wrist rest frame of one hand. The twist axis is the offset of
/// the hand joint in the forearm.
fn wrist_rest(hand: JointPose, frame: HandFrame) -> WristRest {
    let bone_axis_local = hand.translation.normalize_or(DVec3::Y);
    let long_in_forearm = hand.rotation * frame.long_axis;
    let align = DQuat::from_rotation_arc(long_in_forearm.normalize_or(DVec3::Y), bone_axis_local);
    let hand_rest = quat_normalize_or_identity(quat_mul(align, hand.rotation));
    let flex = hand_rest * frame.curl_axis;
    let flex = flex - (bone_axis_local * flex.dot(bone_axis_local));
    let flex_axis_local = flex.normalize_or(DVec3::X);
    let deviation_axis_local = bone_axis_local
        .cross(flex_axis_local)
        .normalize_or(DVec3::Z);
    WristRest {
        hand_rest,
        bone_axis_local,
        forearm_axis_local: bone_axis_local,
        flex_axis_local,
        deviation_axis_local,
    }
}

fn set_hand(contacts: &mut ContactTargets, side: Side, at: DVec3) {
    match side {
        Side::Left => contacts.left_hand = at,
        Side::Right => contacts.right_hand = at,
    }
}

/// Returns an attitude as a quaternion in the Euler XYZ order of three.js.
fn euler(attitude: Attitude) -> DQuat {
    quat_normalize_or_identity(quat_mul(
        quat_mul(
            axis_angle(DVec3::X, attitude.pitch),
            axis_angle(DVec3::Y, attitude.yaw),
        ),
        axis_angle(DVec3::Z, attitude.roll),
    ))
}

/// Returns half of a rotation on its shorter arc.
fn half_turn(q: DQuat) -> DQuat {
    let q = if q.w < 0.0 { -q } else { q };
    quat_normalize_or_identity(DQuat::from_xyzw(q.x, q.y, q.z, q.w + 1.0))
}

/// Returns the angle between two orientations in radians. `acos` cannot
/// resolve angles below approximately 1e-8, thus this uses `atan2`.
fn quat_angle(a: DQuat, b: DQuat) -> f64 {
    let relative = quat_mul(a.conjugate(), b);
    let sine = relative.xyz().length();
    2.0 * sine.atan2(relative.w.abs())
}

/// Returns the rotation from the world axes to the orthonormal right-handed
/// axes `x`, `y`, `z`.
fn quat_from_axes(x: DVec3, y: DVec3, z: DVec3) -> DQuat {
    quat_normalize_or_identity(DQuat::from_rotation_axes(x, y, z))
}

/// Returns the lever of the RowErg grip on its oar as `(signed length,
/// roll, lead)`. The first two are in the form that [`solve_rower_oar_yaw`]
/// takes. `lead` is the yaw of the lever when the yaw of the oar is zero.
///
/// The grip is `drop` from the pivot line and `aft` to the stern of it. The
/// lever includes the two offsets, thus the grip is exactly on the requested
/// sphere.
fn grip_lever(inboard: f64, drop: f64, aft: f64, roll: f64) -> (f64, f64, f64) {
    let (sine, cosine) = roll.sin_cos();
    let along = inboard * cosine - drop * sine;
    let lift = inboard * sine + drop * cosine;
    let side = inboard.signum();
    let level = side * along.hypot(aft);
    let length = side * level.hypot(lift);
    (
        length,
        (lift / length).atan2(level / length),
        (-aft / level).asin(),
    )
}

/// Returns the radius in metres of the sphere for the RowErg yaw solve.
/// `requested` is the wrist reach and `nearest` is the minimum distance of
/// the oar's grip, from the reach origin.
///
/// The yaw offset is the square root of the margin
/// `requested² − nearest²`, thus its rate has no limit at the tangency.
/// [`soft_ramp`] eases the margin over [`ROW_TANGENCY_EASE`], which limits
/// the rate. The grip is not nearer than requested.
fn ease_tangency(requested: f64, nearest: f64) -> f64 {
    let margin = requested * requested - nearest * nearest;
    (nearest * nearest + soft_ramp(margin, ROW_TANGENCY_EASE)).sqrt()
}

/// A C¹ `max(value, 0)`: zero below `−half_width`, `value` above
/// `half_width`, and `(value + half_width)² / (4·half_width)` between them.
/// It is not below `max(value, 0)`.
fn soft_ramp(value: f64, half_width: f64) -> f64 {
    if value >= half_width {
        value
    } else if value <= -half_width {
        0.0
    } else {
        (value + half_width) * (value + half_width) / (4.0 * half_width)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `DQuat::from_rotation_arc` returns the identity only if the dot
    /// product is above `1 − 2ε`, which is an angle below `2√ε` (3e-8 rad).
    /// A wider dead zone (the identity for small angles) leaves the 0.2
    /// degree case 0.2 degrees off.
    #[test]
    fn the_shortest_arc_has_a_dead_zone_only_at_the_rounding_level() {
        let source = DVec3::new(0.3, -0.5, 0.81);
        let axis = source.cross(DVec3::Y).normalize();
        for degrees in [1e-6, 1e-5, 0.01, 0.2, 0.25, 0.3, 5.0] {
            let angle = f64::to_radians(degrees);
            let target = axis_angle(axis, angle) * source;
            let arc = DQuat::from_rotation_arc(source.normalize(), target.normalize());
            let turned = arc * source;
            let off = (turned - target).length() / source.length();
            // Inside the dead zone the arc is the identity: `off` is the angle.
            let dead = if angle < 2.0 * f64::EPSILON.sqrt() {
                angle
            } else {
                0.0
            };
            let limit = dead + 1e-12;
            assert!(off <= limit, "{degrees} degrees apart: {off} off");
        }
    }

    /// The elbow pole is the reference bend plane turned by the angle in ADR
    /// 0022. Dot product: 0.962 / 0.985140 = 0.976511, thus 12.444°. Out:
    /// atan2(0.80, 0.60) − atan2(0.65, 0.70) = 10.251°. Down:
    /// asin(0.22 / 0.980255) − asin(0.10 / 1.004988) = 7.259°.
    #[test]
    fn the_elbow_pole_is_studios_plane_turned_by_twelve_degrees() {
        let studio = DVec3::new(0.65, -0.22, -0.70).normalize();
        let pole = ARM_POLE.normalize();
        let turned = studio.dot(pole).acos().to_degrees();
        assert!((turned - 12.444).abs() < 1e-3, "{turned}");
        let out = |v: DVec3| v[0].atan2(-v[2]).to_degrees();
        let down = |v: DVec3| (-v[1]).asin().to_degrees();
        assert!((out(pole) - out(studio) - 10.251).abs() < 0.01);
        assert!((down(studio) - down(pole) - 7.259).abs() < 0.01);
    }

    #[test]
    fn axes_round_trip_through_a_quaternion() {
        let q = quat_normalize_or_identity(DQuat::from_xyzw(0.3, -0.2, 0.5, 0.78));
        let (x, y, z) = ((q * DVec3::X), (q * DVec3::Y), (q * DVec3::Z));
        assert!(quat_angle(quat_from_axes(x, y, z), q) < 1e-12);
    }

    #[test]
    fn half_turn_is_half_the_angle() {
        let q = axis_angle(DVec3::new(0.2, 0.9, -0.1).normalize(), 1.7);
        let half = half_turn(q);
        assert!(quat_angle(quat_mul(half, half), q) < 1e-12);
        assert!((quat_angle(half, IDENTITY) - 0.85).abs() < 1e-12);
    }

    #[test]
    fn euler_order_is_x_then_y_then_z() {
        // three.js XYZ: R = Rx · Ry · Rz, thus Z turns the vector first.
        let attitude = Attitude {
            pitch: 0.4,
            yaw: -0.3,
            roll: 0.2,
        };
        let v = DVec3::new(0.1, 0.7, -0.2);
        let expected = axis_angle(DVec3::X, 0.4)
            * (axis_angle(DVec3::Y, -0.3) * (axis_angle(DVec3::Z, 0.2) * v));
        let got = euler(attitude) * v;
        assert!((got - expected).length() < 1e-12);
    }

    #[test]
    fn a_positive_pitch_tips_up_toward_the_athletes_front() {
        let up = euler(Attitude::pitch(0.3)) * DVec3::Y;
        assert!(up[2] > 0.0 && up[1] > 0.0);
    }
}
