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

use rowplay_core::models::Sport;
use rowplay_core::replay::hand_grip::{GripSurface, HandFrame};
use rowplay_core::replay::joint_angles::{RangeOfMotion, WRIST_DEVIATION, hinge};
use rowplay_core::replay::rig_pose::{Attitude, BodyPose, SportRigPose};
use rowplay_core::replay::row_equipment::{
    rower_closest_grip_distance, rower_requested_wrist_reach, solve_rower_oar_yaw,
};
use rowplay_core::replay::two_bone::{add, cross, dot, length, scale, sub};
use rowplay_core::replay::vector;
use rowplay_core::replay::wrist::{
    WristMetrics, WristRest, constrain_wrist_frame, grip_tilt_angle, orient_hand_with_frame,
    refine_grip_tilt_with_frame,
};
use thiserror::Error;

use super::athlete::{Athlete, BoneRole, Limb, Side};
use super::equipment::{axis_angle, oar_rotations_from_yaws, quat_mul, rotate_vec};
use super::frame;
use super::grip::{
    GripFrame, GripTable, ROWER_PALM_TILT, ROWER_PALM_TILT_COMFORT, bike_grip_frames,
    rower_grip_frames, smoothstep,
};
use super::grip::{PolePivot, ski_pole_pivot};
use super::grip_surface::GripSurfaces;
use super::stroke_clip::StrokeClips;

mod deformation;
mod stroke;
use super::pose::{
    ContactTargets, PolePlacement, Residuals, RowerOarInputs, bike_targets, geometry, rower_targets,
};
pub use stroke::{ArmOutcome, ClipArm, StrokePosed, from_isb, isb};

/// The number of bones that the solver poses.
const BONES: usize = frame::JOINT_COUNT;
const IDENTITY: [f64; 4] = [0.0, 0.0, 0.0, 1.0];

pub use rowplay_core::replay::joint_angles::{ELBOW_FLEXION, KNEE_FLEXION, Radians};

/// The direction of each elbow before the sign of the side applies to `x`.
/// ADR 0022: the bend plane `[0.65, −0.22, −0.70]` turned by 12.4°. It keeps
/// the radial deviation of the RowErg wrist in the 20° normal range (16.77°
/// maximum).
const ARM_POLE: [f64; 3] = [0.80, -0.10, -0.60];
/// The direction of each knee.
const LEG_POLE: [f64; 3] = [0.12, 0.18, 0.90];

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

/// Returns the arm reach of the reference athlete in metres: the upper arm,
/// the forearm and the distance from the wrist to the grip channel centre.
/// The reference motion has the size of that arm (ADR 0022). The SkiErg has
/// none.
#[must_use]
pub const fn reference_arm_reach(sport: Sport) -> Option<f64> {
    match sport {
        Sport::Rower => Some(REFERENCE_REACH_ROWER),
        Sport::Skierg => None,
        Sport::Bike => Some(REFERENCE_REACH_BIKE),
    }
}
/// See [`reference_arm_reach`].
pub const REFERENCE_REACH_ROWER: f64 = 0.801_855_477_285_968_5;
/// See [`reference_arm_reach`].
pub const REFERENCE_REACH_BIKE: f64 = 0.806_711_490_900_320_5;
/// The maximum fraction of its reach that the reference athlete uses on the
/// BikeErg bar. The hip hinge gives the athlete the same arm extension.
pub const BIKE_REFERENCE_EXTENSION: f64 = 0.978_530_576_426_840_5;
/// The minimum angle of the torso (hip centre to shoulder centre) above the
/// horizontal for the BikeErg hip hinge. Source: Holliday and Swart,
/// "Anthropometrics, flexibility and training history as determinants for
/// bicycle configuration", *Sports Medicine and Health Science* 3(2), 2021,
/// Table 2.
pub const BIKE_MIN_TORSO_ANGLE: Radians = Radians::from_degrees(40.0);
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
    for role in BoneRole::ALL {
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
    pub translation: [f64; 3],
    /// Rotation, quaternion `x, y, z, w`.
    pub rotation: [f64; 4],
}

impl JointPose {
    const REST: JointPose = JointPose {
        translation: [0.0; 3],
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
    pub shoulder_halves: [[f64; 4]; 2],
}

/// The posed skeleton of one step.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyPosed {
    /// Bone transforms in [`BoneRole::ALL`] order.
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
    hinge: [f64; 3],
    /// The axis of the lower bone in its frame.
    lower_axis: [f64; 3],
    /// Rest flexion in radians.
    rest_flexion: f64,
    range: RangeOfMotion,
    /// The direction of the joint in the rig frame.
    pole: [f64; 3],
}

#[derive(Debug, Clone, Copy)]
struct LimbSolve {
    upper: [f64; 4],
    lower: [f64; 4],
    flexion: f64,
}

/// The skeleton during the solve, parent first.
#[derive(Debug, Clone, Copy)]
struct Work {
    position: [[f64; 3]; BONES],
    rotation: [[f64; 4]; BONES],
    local: [[f64; 4]; BONES],
}

/// The world turns of the trunk bones from their rest orientations.
#[derive(Debug, Clone, Copy)]
struct Trunk {
    pelvis: [f64; 4],
    spine: [f64; 4],
    chest: [f64; 4],
    neck: [f64; 4],
    head: [f64; 4],
    clavicles: [f64; 4],
}

impl Trunk {
    fn new(body: &BodyPose) -> Self {
        let pelvis = euler(body.pelvis);
        let torso = euler(body.torso);
        // The spine takes half of the turn, thus the trunk bends at two
        // joints.
        let spine = quat_mul(
            pelvis,
            half_turn(quat_mul(vector::quat_conjugate(pelvis), torso)),
        );
        Trunk {
            pelvis,
            spine,
            chest: torso,
            neck: quat_mul(torso, euler(body.neck)),
            head: quat_mul(torso, euler(body.head)),
            clavicles: quat_mul(torso, euler(body.girdle)),
        }
    }

    /// Returns the trunk turned forward about the hips by `angle`.
    fn hinged(self, angle: f64) -> Self {
        let turn = axis_angle([1.0, 0.0, 0.0], angle);
        let on = |q: [f64; 4]| normalise(quat_mul(turn, q));
        Trunk {
            pelvis: on(self.pelvis),
            spine: on(self.spine),
            chest: on(self.chest),
            neck: on(self.neck),
            head: on(self.head),
            clavicles: on(self.clavicles),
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
    grip: [f64; 3],
    closed: ClosedArm,
}

#[derive(Debug, Clone, Copy)]
struct RowerArms {
    yaws: [f64; 2],
    grips: [[f64; 3]; 2],
    closed: [ClosedArm; 2],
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
    rest_world: [[f64; 4]; BONES],
    arms: [Chain; 2],
    legs: [Chain; 2],
    /// The rest hinge of each elbow (left, right) in the frame of the upper
    /// arm, with the sign of the ISB humerus frame.
    rest_hinges: [[f64; 3]; 2],
    hands: [HandFrame; 2],
    wrists: [WristRest; 2],
    soles: [[f64; 3]; 2],
    grips: GripSurfaces,
    stroke: StrokeClips,
    /// The plant point of each pole (left, right) for each clip.
    plant_tips: Vec<[[f64; 3]; 2]>,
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
        for role in BoneRole::ALL {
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
                rotation: normalise(joint.rotation),
            };
        }
        let mut rest_work = Work {
            position: [[0.0; 3]; BONES],
            rotation: [IDENTITY; BONES],
            local: [IDENTITY; BONES],
        };
        for role in BoneRole::ALL {
            let world = role.parent().map_or(rest[role.index()].rotation, |parent| {
                quat_mul(
                    rest_work.rotation[parent.index()],
                    rest[role.index()].rotation,
                )
            });
            rest_work.place(&rest, role, rest[0].translation, normalise(world));
        }
        let chain = |side: Side, limbs: [Limb; 3], range: RangeOfMotion, pole: [f64; 3]| {
            let [upper, lower, terminal] = limbs.map(|limb| BoneRole::sided(side, limb));
            Chain::measure(&rest, &rest_work, [upper, lower, terminal], range, {
                [side.sign() * pole[0], pole[1], pole[2]]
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
            Ok::<_, BodyError>(rotate_vec(
                vector::quat_conjugate(rest_work.rotation[upper]),
                stroke::from_isb(bent, side),
            ))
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
                solver.grip_surface(Sport::Skierg, side),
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

    /// Returns the wrist rest frame for `side`.
    #[must_use]
    pub const fn wrist_rest(&self, side: Side) -> WristRest {
        self.wrists[slot(side)]
    }

    /// Returns the centre of the grip channel of `sport` in the hand frame
    /// of `side`.
    #[must_use]
    pub fn channel(&self, sport: Sport, side: Side) -> [f64; 3] {
        self.hands[slot(side)].channel_centre(self.grip_surface(sport, side).radius)
    }

    /// Returns the upper arm plus the forearm in metres.
    #[must_use]
    pub fn structural_reach(&self, side: Side) -> f64 {
        let arm = &self.arms[slot(side)];
        arm.upper_length + arm.lower_length
    }

    /// Returns the structural reach plus the distance from the wrist to the
    /// grip channel centre, in metres.
    #[must_use]
    pub fn arm_reach(&self, sport: Sport, side: Side) -> f64 {
        self.structural_reach(side) + length(self.channel(sport, side))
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
                bike_targets(bike),
                bike_grip_frames(self.seats(Sport::Bike)),
            ),
            SportRigPose::SkiErg(_) => return self.pose_stroke(rig).posed,
        };
        let mut contacts = targets.contacts;
        let mut work = Work {
            position: [[0.0; 3]; BONES],
            rotation: [IDENTITY; BONES],
            local: [IDENTITY; BONES],
        };

        let trunk = Trunk::new(body);
        self.place_trunk(&mut work, &trunk, contacts.pelvis);
        let hip_hinge = (sport == Sport::Bike).then(|| self.bike_hip_hinge(&work, &contacts));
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
        let mut arm_poles = [self.arms[0].pole, self.arms[1].pole];
        let mut closed_rower = None;
        if let Some(oar) = targets.oar {
            let arms = self.rower_arms(&mut work, oar, &mut frames);
            for side in Side::BOTH {
                set_hand(&mut contacts, side, arms.grips[slot(side)]);
            }
            oar_yaw = Some(arms.yaws);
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

        let contact = |role: BoneRole, offset: [f64; 3], target: [f64; 3]| {
            let at = add(
                work.position[role.index()],
                rotate_vec(work.rotation[role.index()], offset),
            );
            let value = length(sub(at, target));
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
            pelvis: Some(length(sub(
                work.position[BoneRole::Hips.index()],
                contacts.pelvis,
            ))),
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
            poles: None,
            hip_hinge: hip_hinge.map(Radians),
        }
    }

    /// Writes the 19 bones (translation xyz, rotation xyzw) and the
    /// deformation block into `frame`.
    pub fn pack(posed: &BodyPosed, frame: &mut [f32]) {
        let deformation = posed
            .deformation
            .correctives
            .iter()
            .chain(posed.deformation.shoulder_halves.iter().flatten());
        if let Some(out) = frame.get_mut(frame::CORRECTIVES..frame::LENGTH) {
            for (value, target) in deformation.zip(out) {
                #[allow(clippy::cast_possible_truncation)]
                {
                    *target = *value as f32;
                }
            }
        }
        for (slot, local) in posed.locals.iter().enumerate() {
            let at = frame::joint_offset(slot);
            let Some(out) = frame.get_mut(at..at + frame::JOINT_STRIDE) else {
                break;
            };
            for (value, target) in local.translation.iter().chain(&local.rotation).zip(out) {
                #[allow(clippy::cast_possible_truncation)]
                {
                    *target = *value as f32;
                }
            }
        }
    }

    fn locals(&self, work: &Work) -> [JointPose; BONES] {
        let mut locals = self.rest;
        for role in BoneRole::ALL {
            let local = &mut locals[role.index()];
            local.rotation = normalise(work.local[role.index()]);
            if role == BoneRole::Hips {
                local.translation = work.position[role.index()];
            }
            for value in &mut local.translation {
                if !value.is_finite() {
                    *value = 0.0;
                }
            }
        }
        locals
    }

    fn place_trunk(&self, work: &mut Work, trunk: &Trunk, pelvis: [f64; 3]) {
        let world = |role: BoneRole, turn: [f64; 4]| {
            normalise(quat_mul(turn, self.rest_world[role.index()]))
        };
        for (role, turn) in [
            (BoneRole::Hips, trunk.pelvis),
            (BoneRole::Spine, trunk.spine),
            (BoneRole::Chest, trunk.chest),
            (BoneRole::Neck, trunk.neck),
            (BoneRole::Head, trunk.head),
            (BoneRole::LeftClavicle, trunk.clavicles),
            (BoneRole::RightClavicle, trunk.clavicles),
        ] {
            work.place(&self.rest, role, pelvis, world(role, turn));
        }
    }

    fn shoulder(&self, work: &Work, side: Side) -> [f64; 3] {
        self.child_position(work, BoneRole::sided(side, Limb::UpperArm))
    }

    /// Returns the position of the joint of `role` from its placed parent.
    fn child_position(&self, work: &Work, role: BoneRole) -> [f64; 3] {
        let parent = role.parent().map_or(0, BoneRole::index);
        add(
            work.position[parent],
            rotate_vec(work.rotation[parent], self.rest[role.index()].translation),
        )
    }

    /// Returns the turn of the RowErg shoe about the vertical. The shoe is
    /// parallel to the axis of the boat, thus the axis of the foot (ankle to
    /// sole landmark, in plan) is along +z for all rest splays.
    fn shoe_turn(&self, side: Side) -> [f64; 4] {
        let terminal = self.legs[slot(side)].terminal.index();
        let axis = rotate_vec(self.rest_world[terminal], self.soles[slot(side)]);
        axis_angle([0.0, 1.0, 0.0], -axis[0].atan2(axis[2]))
    }

    /// Closes one leg on its sole target and returns the flexion of the
    /// knee. `shoe` turns the foot first.
    fn place_leg(
        &self,
        work: &mut Work,
        side: Side,
        foot: Attitude,
        shoe: Option<[f64; 4]>,
        target: [f64; 3],
    ) -> f64 {
        let chain = &self.legs[slot(side)];
        let rest = self.rest_world[chain.terminal.index()];
        let held = normalise(quat_mul(
            euler(foot),
            shoe.map_or(rest, |turn| quat_mul(turn, rest)),
        ));
        let ankle = sub(target, rotate_vec(held, self.soles[slot(side)]));
        let parent = work.rotation[BoneRole::Hips.index()];
        let hip = self.child_position(work, chain.upper);
        let limb = solve_limb(chain, &self.rest, parent, hip, ankle, chain.pole);
        let pelvis = work.position[0];
        work.place(&self.rest, chain.upper, pelvis, limb.upper);
        work.place(&self.rest, chain.lower, pelvis, limb.lower);
        work.place(&self.rest, chain.terminal, pelvis, held);
        limb.flexion
    }

    /// Closes one arm on its grip. The grip orientation and the arm solve
    /// alternate until they agree, in the wrist budget.
    fn close_arm(
        &self,
        work: &mut Work,
        sport: Sport,
        side: Side,
        target: [f64; 3],
        frame: &GripFrame,
        pole: [f64; 3],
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
            let wrist = sub(target, rotate_vec(held, channel));
            let limb = solve_limb(chain, &self.rest, parent, shoulder, wrist, pole);
            let forearm = unit_or(rotate_vec(limb.lower, chain.lower_axis), [0.0, -1.0, 0.0]);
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
        desired: [f64; 4],
        side: Side,
    ) -> ([f64; 4], [f64; 4], WristMetrics) {
        let local = normalise(quat_mul(vector::quat_conjugate(limb.lower), desired));
        match constrain_wrist_frame(local, &self.wrists[slot(side)]) {
            Some(solved) => {
                let twist = if solved.redistributed {
                    solved.forearm_twist
                } else {
                    IDENTITY
                };
                let allowed = normalise(quat_mul(quat_mul(limb.lower, twist), solved.effector));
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
        twist: [f64; 4],
        hand: [f64; 4],
    ) {
        let origin = work.position[0];
        work.place(&self.rest, chain.upper, origin, limb.upper);
        work.place(
            &self.rest,
            chain.lower,
            origin,
            normalise(quat_mul(limb.lower, twist)),
        );
        work.place(&self.rest, chain.terminal, origin, hand);
    }

    /// Closes the two RowErg arms on their oars and turns the frames to the
    /// solved oars.
    fn rower_arms(
        &self,
        work: &mut Work,
        oar: RowerOarInputs,
        frames: &mut [GripFrame; 2],
    ) -> RowerArms {
        let mut arms = RowerArms {
            yaws: [0.0; 2],
            grips: [[0.0; 3]; 2],
            closed: [ClosedArm::default(); 2],
        };
        for side in Side::BOTH {
            let s = slot(side);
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
        use geometry::{ROW_GRIP_DROP, ROW_INBOARD_CONTACT, ROW_OARLOCK};
        let s = slot(side);
        let sign = side.sign();
        let chain = &self.arms[s];
        let channel = self.channel(Sport::Rower, side);
        let clavicle = BoneRole::sided(side, Limb::Clavicle).index();
        let parent = work.rotation[clavicle];
        let shoulder = self.shoulder(work, side);
        let pivot = [sign * ROW_OARLOCK[0], ROW_OARLOCK[1], ROW_OARLOCK[2]];
        let inboard = -sign * ROW_INBOARD_CONTACT;
        let roll = -sign * oar.roll;
        let (lever, lever_roll) = grip_lever(inboard, ROW_GRIP_DROP, roll);
        let wrist_reach =
            rower_requested_wrist_reach(oar.draw, chain.upper_length, chain.lower_length);
        // The first pass uses the preferred yaw of the oar.
        frame.base = oar_rotations_from_yaws([sign * oar.preferred_yaw; 2], oar.roll)[s];
        frame.shaft_thumbward = rotate_vec(frame.base, [-1.0, 0.0, 0.0]);
        let mut aim = self.channel_orientation(side, frame);
        let mut passes = 0;
        loop {
            passes += 1;
            let offset = rotate_vec(aim, channel);
            let origin = add(shoulder, offset);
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
                sign * oar.preferred_yaw,
                true,
            );
            // The grip at that yaw, yaw then roll, as the yaw solve assumes.
            let orientation = quat_mul(
                axis_angle([0.0, 1.0, 0.0], yaw),
                axis_angle([0.0, 0.0, 1.0], roll),
            );
            let grip = add(
                pivot,
                rotate_vec(orientation, [inboard, ROW_GRIP_DROP, 0.0]),
            );
            frame.base = oar_rotations_from_yaws([yaw; 2], oar.roll)[s];
            frame.shaft_thumbward = rotate_vec(frame.base, [-1.0, 0.0, 0.0]);
            let wrist = sub(grip, offset);
            let limb = solve_limb(chain, &self.rest, parent, shoulder, wrist, chain.pole);
            let forearm = unit_or(rotate_vec(limb.lower, chain.lower_axis), [0.0, -1.0, 0.0]);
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
    /// shoulders to [`BIKE_REFERENCE_EXTENSION`] of their reach from the
    /// bar, limited by [`BIKE_MIN_TORSO_ANGLE`].
    fn bike_hip_hinge(&self, work: &Work, contacts: &ContactTargets) -> f64 {
        let pivot = work.position[BoneRole::Hips.index()];
        let turned = |point: [f64; 3], angle: f64| {
            add(
                pivot,
                rotate_vec(axis_angle([1.0, 0.0, 0.0], angle), sub(point, pivot)),
            )
        };
        let shoulders = [
            self.shoulder(work, Side::Left),
            self.shoulder(work, Side::Right),
        ];
        let hips = [
            self.child_position(work, BoneRole::LeftUpperLeg),
            self.child_position(work, BoneRole::RightUpperLeg),
        ];
        let hands = [contacts.left_hand, contacts.right_hand];
        let limits = [
            self.arm_reach(Sport::Bike, Side::Left) * BIKE_REFERENCE_EXTENSION,
            self.arm_reach(Sport::Bike, Side::Right) * BIKE_REFERENCE_EXTENSION,
        ];
        let reaches = |angle: f64| {
            (0..2).all(|i| length(sub(hands[i], turned(shoulders[i], angle))) <= limits[i])
        };
        let torso_angle = |angle: f64| {
            let hip = scale(add(turned(hips[0], angle), turned(hips[1], angle)), 0.5);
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
    /// shoulder-to-wrist line to the contact axis of the hood. The turn is
    /// the minimum that brings the forearm to 51 degrees from square to that
    /// axis, the ulnar limit of [`WRIST_DEVIATION`]. The limit is on the
    /// lean of the forearm, not on the ISB wrist angle. The hand and the
    /// trunk do not move with the pole.
    fn bike_arm_pole(
        &self,
        work: &Work,
        side: Side,
        target: [f64; 3],
        frame: &GripFrame,
    ) -> [f64; 3] {
        let chain = &self.arms[slot(side)];
        let parent = work.rotation[BoneRole::sided(side, Limb::Clavicle).index()];
        let shoulder = self.shoulder(work, side);
        let hand = self.channel_orientation(side, frame);
        let wrist = sub(target, rotate_vec(hand, self.channel(Sport::Bike, side)));
        let axis = frame.shaft_thumbward;
        let line = unit_or(sub(wrist, shoulder), [0.0, -1.0, 0.0]);
        let around = |v: [f64; 3]| unit_or(sub(v, scale(line, dot(v, line))), any_normal(line));
        let from = around(chain.pole);
        let to = around(axis);
        let swing = dot(cross(from, to), line).atan2(dot(from, to));
        let pole = |share: f64| rotate_vec(axis_angle(line, share * swing), from);
        let within = |share: f64| {
            let limb = solve_limb(chain, &self.rest, parent, shoulder, wrist, pole(share));
            let along_upper = self.rest[chain.lower.index()].translation;
            let elbow = add(shoulder, rotate_vec(limb.upper, along_upper));
            dot(unit_or(sub(wrist, elbow), line), axis) <= WRIST_DEVIATION.most.0.sin()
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
    fn channel_orientation(&self, side: Side, frame: &GripFrame) -> [f64; 4] {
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
        forearm: [f64; 3],
    ) -> [f64; 4] {
        let hand = self.hands[slot(side)];
        let mut desired = self.channel_orientation(side, frame);
        let shaft = frame.shaft_thumbward;
        let across = {
            let along = dot(forearm, shaft);
            length(sub(forearm, scale(shaft, along)))
        };
        match sport {
            Sport::Rower => {
                let weight = frame.flat_window * smoothstep(across, 0.12, 0.3);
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
                    weight * guard,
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
        pole: [f64; 3],
    ) -> Result<Self, BodyError> {
        let upper_length = length(rest[lower.index()].translation);
        if upper_length <= 1e-6 {
            return Err(BodyError::ZeroLength(upper));
        }
        let lower_length = length(rest[terminal.index()].translation);
        if lower_length <= 1e-6 {
            return Err(BodyError::ZeroLength(lower));
        }
        let first = sub(
            placed.position[lower.index()],
            placed.position[upper.index()],
        );
        let second = sub(
            placed.position[terminal.index()],
            placed.position[lower.index()],
        );
        let normal = cross(first, second);
        if length(normal) < MIN_REST_BEND_SINE * length(first) * length(second) {
            return Err(BodyError::StraightAtRest(lower));
        }
        let hinge = rotate_vec(
            vector::quat_conjugate(placed.rotation[lower.index()]),
            scale(normal, 1.0 / length(normal)),
        );
        Ok(Chain {
            upper,
            lower,
            terminal,
            upper_length,
            lower_length,
            hinge,
            lower_axis: scale(rest[terminal.index()].translation, 1.0 / lower_length),
            rest_flexion: length(normal).atan2(dot(first, second)),
            range,
            pole,
        })
    }
}

impl Work {
    /// Puts `role` at its world rotation. The hips go to `pelvis`.
    fn place(
        &mut self,
        rest: &[JointPose; BONES],
        role: BoneRole,
        pelvis: [f64; 3],
        rotation: [f64; 4],
    ) {
        let index = role.index();
        match role.parent() {
            None => {
                self.position[index] = pelvis;
                self.local[index] = rotation;
            }
            Some(parent) => {
                let parent = parent.index();
                self.position[index] = add(
                    self.position[parent],
                    rotate_vec(self.rotation[parent], rest[index].translation),
                );
                self.local[index] = normalise(quat_mul(
                    vector::quat_conjugate(self.rotation[parent]),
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
    parent: [f64; 4],
    root: [f64; 3],
    target: [f64; 3],
    pole: [f64; 3],
) -> LimbSolve {
    let (a, b) = (chain.upper_length, chain.lower_length);
    // The minimum root-to-terminal distance of the flexed limb.
    let folded = (a * a + b * b + 2.0 * a * b * chain.range.most.0.cos())
        .max(0.0)
        .sqrt()
        .max((a - b).abs() + REACH_MARGIN);
    let longest = a + b - REACH_MARGIN;
    let to_target = sub(target, root);
    let distance = length(to_target).clamp(folded, longest);
    let cosine = ((distance * distance - a * a - b * b) / (2.0 * a * b)).clamp(-1.0, 1.0);
    let flexion = cosine.acos().min(chain.range.most.0);
    let lower_local = quat_mul(
        rest[chain.lower.index()].rotation,
        axis_angle(chain.hinge, flexion - chain.rest_flexion),
    );
    // The chain in the frame of the upper bone.
    let elbow = rest[chain.lower.index()].translation;
    let reach = add(
        elbow,
        rotate_vec(lower_local, rest[chain.terminal.index()].translation),
    );
    let x1 = unit_or(reach, [0.0, -1.0, 0.0]);
    let hinge = rotate_vec(lower_local, chain.hinge);
    let y1 = unit_or(sub(hinge, scale(x1, dot(hinge, x1))), any_normal(x1));
    let z1 = cross(x1, y1);
    let side = if dot(elbow, z1) < 0.0 { -1.0 } else { 1.0 };
    // The same frame in the world.
    let rest_upper = quat_mul(parent, rest[chain.upper.index()].rotation);
    let x2 = unit_or(to_target, rotate_vec(rest_upper, x1));
    let across = sub(pole, scale(x2, dot(pole, x2)));
    let z2 = scale(
        unit_or(across, unit_or(rotate_vec(rest_upper, z1), any_normal(x2))),
        side,
    );
    let z2 = unit_or(sub(z2, scale(x2, dot(z2, x2))), any_normal(x2));
    let y2 = cross(z2, x2);
    let upper = normalise(quat_mul(
        quat_from_axes(x2, y2, z2),
        vector::quat_conjugate(quat_from_axes(x1, y1, z1)),
    ));
    LimbSolve {
        upper,
        lower: normalise(quat_mul(upper, lower_local)),
        flexion,
    }
}

/// Returns the weight of a tilt relief: the wrap guard multiplied by a fade over [`TILT_PLANE_SHARE`].
///
/// The tilt angle uses the projection of the forearm into the palm plane.
/// With the wrist flexed almost square, the projection is short and the
/// angle moves through the ±π wrap in a few steps. The fade removes the
/// relief before that.
fn tilt_guard(desired: [f64; 4], hand: HandFrame, forearm: [f64; 3]) -> f64 {
    let Some(angle) = grip_tilt_angle(desired, hand, forearm) else {
        return 0.0;
    };
    let normal = unit_or(rotate_vec(desired, hand.palm_normal), [0.0, 1.0, 0.0]);
    let in_plane = length(sub(forearm, scale(normal, dot(forearm, normal))));
    wrap_guard(angle) * smoothstep(in_plane, TILT_PLANE_SHARE.0, TILT_PLANE_SHARE.1)
}

/// Returns the hand with the RowErg flat-wrist roll: a rotation about the shaft that puts the long axis of the hand on the
/// forearm. The roll decreases to zero near its ±π wrap.
fn flat_wrist_roll(
    hand: [f64; 4],
    long_axis: [f64; 3],
    shaft: [f64; 3],
    forearm: [f64; 3],
    weight: f64,
) -> [f64; 4] {
    let project = |direction: [f64; 3]| sub(direction, scale(shaft, dot(direction, shaft)));
    let long = project(rotate_vec(hand, long_axis));
    let fore = project(forearm);
    if dot(long, long) <= 1e-8 || dot(fore, fore) <= 1e-8 {
        return hand;
    }
    let long = scale(long, 1.0 / length(long));
    let fore = scale(fore, 1.0 / length(fore));
    let angle = dot(cross(long, fore), shaft).atan2(dot(long, fore).clamp(-1.0, 1.0));
    let applied = angle * weight * wrap_guard(angle);
    if applied.abs() < 1e-9 {
        return hand;
    }
    normalise(quat_mul(axis_angle(shaft, applied), hand))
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
    let bone_axis_local = unit_or(hand.translation, [0.0, 1.0, 0.0]);
    let long_in_forearm = rotate_vec(hand.rotation, frame.long_axis);
    let align = rotation_between(long_in_forearm, bone_axis_local);
    let hand_rest = normalise(quat_mul(align, hand.rotation));
    let flex = rotate_vec(hand_rest, frame.curl_axis);
    let flex = sub(flex, scale(bone_axis_local, dot(flex, bone_axis_local)));
    let flex_axis_local = unit_or(flex, [1.0, 0.0, 0.0]);
    let deviation_axis_local = unit_or(cross(bone_axis_local, flex_axis_local), [0.0, 0.0, 1.0]);
    WristRest {
        hand_rest,
        bone_axis_local,
        forearm_axis_local: bone_axis_local,
        flex_axis_local,
        deviation_axis_local,
    }
}

fn set_hand(contacts: &mut ContactTargets, side: Side, at: [f64; 3]) {
    match side {
        Side::Left => contacts.left_hand = at,
        Side::Right => contacts.right_hand = at,
    }
}

/// Returns an attitude as a quaternion in the Euler XYZ order of three.js.
fn euler(attitude: Attitude) -> [f64; 4] {
    normalise(quat_mul(
        quat_mul(
            axis_angle([1.0, 0.0, 0.0], attitude.pitch),
            axis_angle([0.0, 1.0, 0.0], attitude.yaw),
        ),
        axis_angle([0.0, 0.0, 1.0], attitude.roll),
    ))
}

/// Returns half of a rotation on its shorter arc.
fn half_turn(q: [f64; 4]) -> [f64; 4] {
    let q = if q[3] < 0.0 {
        [-q[0], -q[1], -q[2], -q[3]]
    } else {
        q
    };
    normalise([q[0], q[1], q[2], q[3] + 1.0])
}

/// Returns the unit quaternion, or the identity for a degenerate quaternion.
fn normalise(q: [f64; 4]) -> [f64; 4] {
    vector::quat_normalize_or_identity(q, 1e-12)
}

/// Returns the angle between two orientations in radians. `acos` cannot
/// resolve angles below approximately 1e-8, thus this uses `atan2`.
fn quat_angle(a: [f64; 4], b: [f64; 4]) -> f64 {
    let relative = quat_mul(vector::quat_conjugate(a), b);
    let sine = length([relative[0], relative[1], relative[2]]);
    2.0 * sine.atan2(relative[3].abs())
}

/// Returns the rotation from the world axes to the orthonormal right-handed
/// axes `x`, `y`, `z`.
fn quat_from_axes(x: [f64; 3], y: [f64; 3], z: [f64; 3]) -> [f64; 4] {
    normalise(vector::quat_from_axes(x, y, z))
}

/// Returns the lever of the RowErg grip on its oar as `(signed length,
/// roll)`, the form that [`solve_rower_oar_yaw`] takes.
///
/// The grip is `drop` below the shaft. The lever includes the drop, thus the
/// grip is exactly on the requested sphere. Without the drop, the grip is up
/// to 2 cm off.
fn grip_lever(inboard: f64, drop: f64, roll: f64) -> (f64, f64) {
    let (sine, cosine) = roll.sin_cos();
    let along = inboard * cosine - drop * sine;
    let lift = inboard * sine + drop * cosine;
    let length = inboard.signum() * inboard.hypot(drop);
    (length, (lift / length).atan2(along / length))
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

fn rotation_between(from: [f64; 3], to: [f64; 3]) -> [f64; 4] {
    let from = unit_or(from, [0.0, 1.0, 0.0]);
    let to = unit_or(to, [0.0, 1.0, 0.0]);
    let cosine = dot(from, to).clamp(-1.0, 1.0);
    if cosine < -0.999_999 {
        return axis_angle(any_normal(from), std::f64::consts::PI);
    }
    let c = cross(from, to);
    normalise([c[0], c[1], c[2], 1.0 + cosine])
}

fn any_normal(v: [f64; 3]) -> [f64; 3] {
    let basis = if v[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    unit_or(cross(v, basis), [0.0, 0.0, 1.0])
}

fn unit_or(v: [f64; 3], fallback: [f64; 3]) -> [f64; 3] {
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

    /// A dead zone (identity for small angles) leaves the 0.2 degree case
    /// 0.2 degrees off.
    #[test]
    fn rotation_between_has_no_dead_zone() {
        let source = [0.3, -0.5, 0.81];
        let axis = normalise_vec(cross(source, [0.0, 1.0, 0.0]));
        for degrees in [1e-6, 0.01, 0.2, 0.25, 0.3, 5.0] {
            let target = rotate_vec(axis_angle(axis, f64::to_radians(degrees)), source);
            let turned = rotate_vec(rotation_between(source, target), source);
            let off = length(sub(turned, target)) / length(source);
            assert!(off < 1e-12, "{degrees} degrees apart: {off} off");
        }
    }

    /// The elbow pole is the reference bend plane turned by the angle in ADR
    /// 0022. Dot product: 0.962 / 0.985140 = 0.976511, thus 12.444°. Out:
    /// atan2(0.80, 0.60) − atan2(0.65, 0.70) = 10.251°. Down:
    /// asin(0.22 / 0.980255) − asin(0.10 / 1.004988) = 7.259°.
    #[test]
    fn the_elbow_pole_is_studios_plane_turned_by_twelve_degrees() {
        let studio = normalise_vec([0.65, -0.22, -0.70]);
        let pole = normalise_vec(ARM_POLE);
        let turned = dot(studio, pole).acos().to_degrees();
        assert!((turned - 12.444).abs() < 1e-3, "{turned}");
        let out = |v: [f64; 3]| v[0].atan2(-v[2]).to_degrees();
        let down = |v: [f64; 3]| (-v[1]).asin().to_degrees();
        assert!((out(pole) - out(studio) - 10.251).abs() < 0.01);
        assert!((down(studio) - down(pole) - 7.259).abs() < 0.01);
    }

    #[test]
    fn axes_round_trip_through_a_quaternion() {
        let q = normalise([0.3, -0.2, 0.5, 0.78]);
        let (x, y, z) = (
            rotate_vec(q, [1.0, 0.0, 0.0]),
            rotate_vec(q, [0.0, 1.0, 0.0]),
            rotate_vec(q, [0.0, 0.0, 1.0]),
        );
        assert!(quat_angle(quat_from_axes(x, y, z), q) < 1e-12);
    }

    #[test]
    fn half_turn_is_half_the_angle() {
        let q = axis_angle(normalise_vec([0.2, 0.9, -0.1]), 1.7);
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
        let v = [0.1, 0.7, -0.2];
        let expected = rotate_vec(
            axis_angle([1.0, 0.0, 0.0], 0.4),
            rotate_vec(
                axis_angle([0.0, 1.0, 0.0], -0.3),
                rotate_vec(axis_angle([0.0, 0.0, 1.0], 0.2), v),
            ),
        );
        let got = rotate_vec(euler(attitude), v);
        assert!(length(sub(got, expected)) < 1e-12);
    }

    #[test]
    fn a_positive_pitch_tips_up_toward_the_athletes_front() {
        let up = rotate_vec(euler(Attitude::pitch(0.3)), [0.0, 1.0, 0.0]);
        assert!(up[2] > 0.0 && up[1] > 0.0);
    }

    fn normalise_vec(v: [f64; 3]) -> [f64; 3] {
        unit_or(v, [0.0, 1.0, 0.0])
    }
}
