// SPDX-License-Identifier: GPL-3.0-or-later
//! Posing the modelled athlete from the rig pose alone (ADR 0022).
//!
//! No motion clip is sampled. The step's rig pose
//! ([`rowplay_core::replay::rig_pose`]) says where the pelvis, hands and
//! feet go ([`rig_targets`]) and how the trunk and feet are held
//! ([`BodyPose`]), and this module poses the athlete's own skeleton from
//! that through its bone roles:
//!
//! 1. **The trunk.** Each trunk bone keeps its rest orientation, turned by
//!    its segment's attitude: the hips by the pelvis, the chest by the
//!    torso and the spine half-way between the two, so the trunk bends
//!    over both spine joints instead of folding at one; the clavicles by
//!    the torso and the shoulder girdle, the neck and the head by the
//!    torso and their own attitudes. The hips land on the pelvis target.
//!    On the BikeErg the trunk then hinges forward at the hips when the
//!    athlete's arms are too short for the bar ([`BIKE_REFERENCE_EXTENSION`]).
//! 2. **The legs and the arms.** Each closes on its contact with an
//!    analytic two-bone solve ([`solve_limb`]). The elbow or knee flexes
//!    about its own hinge, read from the rest skeleton, inside its normal
//!    range ([`ELBOW_FLEXION`], [`KNEE_FLEXION`]); a pole says which way
//!    the joint points; the hand or foot keeps the world orientation its
//!    contact asks for, so the solve aims the terminal joint's origin and
//!    the contact closes exactly whenever it is in reach. On the BikeErg the
//!    elbow's pole turns toward the hood's contact axis until the forearm is
//!    within the wrist's ulnar range of square to it
//!    ([`WRIST_ULNAR_RANGE`]).
//! 3. **The hands.** Each takes its grip channel's frame and the sport's
//!    wrist refinements under the wrist budgets, alternating with its arm's
//!    solve until the two agree. The last step is a solve, so the contact
//!    closes. The RowErg oar yaw is solved with the arm, so the wrist lands
//!    on the reach the `armDraw` channel schedules for this athlete's bones
//!    (the web's arm authority); the SkiErg pole and grip come from the
//!    converged pole/arm closure on the posed shoulders.
//!
//! Everything comes from the step's rig pose: the same step gives the same
//! pose however the replay got there. The solve allocates nothing: the
//! skeleton it works on is the 19 bones the frame carries.

use rowplay_core::models::Sport;
use rowplay_core::replay::hand_grip::{GripSurface, HandFrame};
use rowplay_core::replay::rig_pose::{Attitude, BodyPose, SkiErgRigPose, SportRigPose};
use rowplay_core::replay::row_equipment::{
    rower_closest_grip_distance, rower_requested_wrist_reach, solve_rower_oar_yaw,
};
use rowplay_core::replay::two_bone::{add, cross, dot, length, scale, sub};
use rowplay_core::replay::wrist::{
    WristMetrics, WristRest, constrain_wrist_frame, grip_spin_angle, grip_tilt_angle,
    orient_hand_with_frame, refine_grip_tilt_with_frame, ski_humerus_roll,
};
use thiserror::Error;

use super::athlete::{Athlete, BoneRole, Limb, Side};
use super::equipment::{axis_angle, oar_rotations_from_yaws, pole_rotation, quat_mul, rotate_vec};
use super::frame;
use super::grip::{
    GripFrame, GripTable, ROWER_PALM_TILT, ROWER_PALM_TILT_COMFORT, SKI_FLAT_MAX_SPIN,
    SKI_PALM_TILT, SKI_PALM_TILT_COMFORT, grip_frames, smoothstep,
};
use super::grip_surface::GripSurfaces;
use super::pose::{
    ContactTargets, PolePlacement, Residuals, RowerOarInputs, geometry, rig_targets,
    skierg_pole_from_grip,
};

/// The number of bones the solver poses: the frame's semantic joints.
const BONES: usize = frame::JOINT_COUNT;
const IDENTITY: [f64; 4] = [0.0, 0.0, 0.0, 1.0];

/// An angle in radians.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Radians(pub f64);

impl Radians {
    /// An angle given in degrees.
    #[must_use]
    pub const fn from_degrees(degrees: f64) -> Self {
        Radians(degrees * std::f64::consts::PI / 180.0)
    }

    /// The angle in degrees.
    #[must_use]
    pub fn degrees(self) -> f64 {
        self.0.to_degrees()
    }
}

/// A hinge joint's range, from straight (no flexion) to its most flexed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlexionRange {
    /// The most flexion the joint allows.
    pub max: Radians,
}

/// The elbow's normal range: 0 to 150 degrees of flexion. The American
/// Academy of Orthopaedic Surgeons' value (*Joint Motion: Method of
/// Measuring and Recording*, 1965), as secondary tables give it; the
/// anatomy checks cite the same source for the wrist and the forearm. The
/// solve never bends the elbow further, so a contact closer than that is
/// left open and shows as a residual instead of a broken arm.
pub const ELBOW_FLEXION: FlexionRange = FlexionRange {
    max: Radians::from_degrees(150.0),
};
/// The knee's normal range: 0 to 135 degrees of flexion (same source).
pub const KNEE_FLEXION: FlexionRange = FlexionRange {
    max: Radians::from_degrees(135.0),
};

/// Which way each elbow points, before the side's sign is applied to `x`:
/// out, back and a little down. This one value is chosen, not derived (ADR
/// 0022, item 4). It is Studio's anatomical bend plane `[0.65, −0.22,
/// −0.70]` (the hint the old clip solver gave its arms) turned by 12.4°:
/// 10.3° further out and 7.3° less far down. It was found by trial. With Studio's
/// plane this athlete's RowErg wrist deviated radially past the 20° normal
/// range on 85 steps of the dense sweep (24.45° at worst); with this one it
/// stays inside the range on every step (16.77° at worst). The per-step
/// poles derived from the shoulder, the hand target, the handle and the limb
/// lengths that were measured either jumped between neighbouring steps or
/// rolled the forearm past its range; the ADR has their figures.
const ARM_POLE: [f64; 3] = [0.80, -0.10, -0.60];
/// Which way each knee points: out, forward and a little up (Studio's).
const LEG_POLE: [f64; 3] = [0.12, 0.18, 0.90];

/// How far inside its full reach a limb stays, metres: the web's margin
/// (`solvePositionTowardTarget`), which keeps the elbow and knee from
/// locking straight, where the solve would lose its bend plane.
const REACH_MARGIN: f64 = 0.002;

/// The smallest rest bend a hinge can be read from (half a degree, as its
/// sine). The athlete's elbows rest at 12.5 degrees and its knees at 5.5.
const MIN_REST_BEND_SINE: f64 = 0.008_726_535_498_373_935;

/// A hand's alternation of orientation and solve has settled when its held
/// orientation changes by less than this, radians: the contact then moves
/// by less than a nanometre.
const ARM_TOLERANCE: f64 = 1e-10;
/// A guard, not a schedule: no hand alternates more often than this.
const ARM_PASS_GUARD: usize = 64;

/// SkiErg arc ([`BodySolver::ski_arm`]): the elbow's flexion at the top,
/// a right angle (the owner's decision: "elbows bent about 90°").
pub const SKI_TOP_FLEXION: f64 = std::f64::consts::FRAC_PI_2;
/// SkiErg arc: the elbow's flexion at the finish, 20 degrees: the arm long,
/// not locked.
pub const SKI_FINISH_FLEXION: f64 = 20.0 * std::f64::consts::PI / 180.0;
/// SkiErg arc: the share of the sweep through which the top's flexion is
/// held, so the arms swing down with the bend held; it eases to the
/// finish's after that.
pub const SKI_FLEXION_HELD_TO: f64 = 0.6;
/// SkiErg arc: how far the grip is above the eyes at the top, metres, in
/// the chest's frame ("slightly above eye level").
pub const SKI_TOP_ABOVE_EYES: f64 = 0.02;
/// SkiErg arc: how far the grip is behind the hip joint at the finish,
/// metres, in the chest's frame ("just behind the hips").
pub const SKI_FINISH_BEHIND_HIP: f64 = 0.03;
/// SkiErg arc: how far the grip is outside the shoulder, metres, in the
/// chest's frame: the hands pass beside the body.
pub const SKI_HAND_OUTSIDE_SHOULDER: f64 = 0.03;
/// SkiErg arc: the closed elbow's flexion is within this of the law's,
/// radians ([`BodySolver::ski_arm`]).
const SKI_ARC_FLEXION_TOLERANCE: f64 = 1e-7;
/// A guard, not a schedule: the arc's secant never runs more passes.
const SKI_ARC_PASS_GUARD: usize = 32;
/// SkiErg arc: the elbow's bend hint at the top in the chest's frame
/// (outward for the side, up, forward): out and up.
pub const SKI_ELBOW_HINT_TOP: [f64; 3] = [1.0, 1.6, 0.3];
/// SkiErg arc: the elbow's bend hint at the finish: out, down and back.
pub const SKI_ELBOW_HINT_FINISH: [f64; 3] = [1.0, -0.3, -1.0];

/// SkiErg: how far past opposite the forearm is still read as past
/// opposite about the shaft, a quarter turn. Further than that it is read
/// as coming round the other way, as the web's angle is.
pub const SKI_SPIN_PAST_OPPOSITE: f64 = std::f64::consts::FRAC_PI_2;

/// The web hero's arm reach per sport, metres: upper arm plus forearm plus
/// the distance from the wrist to the sport's grip channel centre, at rest.
/// The web sizes its motion for that arm. Measured on the hero's skeleton
/// while it was vendored (the old athlete, removed since; ADR 0022 item 4
/// and the history of `tests/athlete_body.rs` hold the derivation).
#[must_use]
pub const fn reference_arm_reach(sport: Sport) -> f64 {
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
/// The largest fraction of its reach the web hero uses on the BikeErg bar
/// over the cycle (shoulder-to-grip distance over reach). The hip hinge
/// gives the athlete the same arm extension.
pub const BIKE_REFERENCE_EXTENSION: f64 = 0.978_530_576_426_840_5;
/// The BikeErg hip hinge's plausibility bound: the torso, hip joint centre
/// to shoulder joint centre, stays at least this far above the horizontal.
/// 40 degrees is the lower edge of the "fitness cyclists" range (40 to 50
/// degrees, hands on the hoods) in Holliday and Swart, "Anthropometrics,
/// flexibility and training history as determinants for bicycle
/// configuration", *Sports Medicine and Health Science* 3(2), 2021,
/// Table 2 (after Pruitt and Matheny 2006), which measures the angle
/// between those two joint centres.
pub const BIKE_MIN_TORSO_ANGLE: Radians = Radians::from_degrees(40.0);
/// The published normal range of the wrist joint's ulnar deviation: 30
/// degrees (the American Academy of Orthopaedic Surgeons' *Joint Motion:
/// Method of Measuring and Recording*, 1965, as tabulated by Schoenmarklin
/// and Marras, *International Journal of Industrial Ergonomics* 11, 1993,
/// Table 8). On the BikeErg the hood crosses the hand along its
/// radial-ulnar line, so the wrist's ulnar deviation is how far the forearm
/// leans off square toward that contact axis, and the elbow swings until it
/// is within this range.
pub const WRIST_ULNAR_RANGE: Radians = Radians::from_degrees(30.0);
/// Half the width of the RowErg tangency ease, square metres of the
/// squared reach margin ([`ease_tangency`]). At the finish the margin
/// changes by about 1.3e-3 m² a replay step at 2,000 steps a stroke; over
/// this half width the oar's yaw then moves at most about a hundredth of a
/// radian a step, a grip step of about 10 mm on the 0.78 m inboard.
const ROW_TANGENCY_EASE: f64 = 4e-3;
/// The share of the forearm in the palm's plane over which a tilt relief
/// fades in ([`tilt_guard`]): none below 0.15 (the forearm within 9° of the
/// palm's normal), all above 0.45 (27°).
const TILT_PLANE_SHARE: (f64, f64) = (0.15, 0.45);
/// Why the athlete's skeleton cannot be posed.
#[derive(Debug, Error, PartialEq)]
pub enum BodyError {
    /// A bone role names no joint of the skeleton.
    #[error("bone {0:?} names no joint of the skeleton")]
    MissingJoint(BoneRole),
    /// A bone's joint is not the child of its parent role's joint.
    #[error("bone {role:?} is not a child of {parent:?} in the skeleton")]
    Hierarchy {
        /// The bone.
        role: BoneRole,
        /// The role its joint should hang from.
        parent: Option<BoneRole>,
    },
    /// A limb bone has no length.
    #[error("bone {0:?} has no length")]
    ZeroLength(BoneRole),
    /// An elbow or knee is straight at rest, so which way it bends is
    /// unknown.
    #[error("the {0:?} joint is straight at rest, so its hinge is unknown")]
    StraightAtRest(BoneRole),
}

/// Every skin joint's transform relative to its parent, skin order, for a
/// posed body: the athlete's rest pose, its 19 bones from `posed`, and each
/// hand helper's rotation from the sport's grip tables (one per hand).
/// This is what the renderer's `Skin` draws.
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
    locals
}

/// One bone's transform relative to its parent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JointPose {
    /// Translation from the parent joint, metres.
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

/// How far each elbow and knee is flexed, from straight.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Flexion {
    /// Left and right elbows.
    pub elbows: [Radians; 2],
    /// Left and right knees.
    pub knees: [Radians; 2],
}

/// The posed skeleton for one step.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyPosed {
    /// Each bone's transform, in [`BoneRole::ALL`] order (the frame's).
    pub locals: [JointPose; BONES],
    /// Contact residuals, always against the rig's own targets.
    pub residuals: Residuals,
    /// Per-hand wrist metrics (left, right) from the budget pass.
    pub wrist: [WristMetrics; 2],
    /// Elbow and knee flexion.
    pub flexion: Flexion,
    /// How many times each hand (left, right) alternated orientation and
    /// solve before the two agreed.
    pub hand_passes: [usize; 2],
    /// RowErg only: the oar yaws (left, right) solved from the arms' reach.
    /// The renderer draws the oars at these.
    pub oar_yaw: Option<[f64; 2]>,
    /// SkiErg only: the poles (left, right) placed from the posed
    /// shoulders. The renderer draws these.
    pub poles: Option<[PolePlacement; 2]>,
    /// SkiErg only: how many passes each arm's pole closure ran (left,
    /// right): the web's four, and more only while the hand was still open.
    pub ski_closure_passes: Option<[usize; 2]>,
    /// BikeErg only: the forward hip hinge solved from the arms' reach.
    pub hip_hinge: Option<Radians>,
}

/// A limb's two-bone chain and its hinge.
#[derive(Debug, Clone, Copy)]
struct Chain {
    upper: BoneRole,
    lower: BoneRole,
    terminal: BoneRole,
    /// Shoulder to elbow (hip to knee), metres.
    upper_length: f64,
    /// Elbow to wrist (knee to ankle), metres.
    lower_length: f64,
    /// The hinge in the lower bone's frame: turning the lower bone about it
    /// by a positive angle flexes the joint.
    hinge: [f64; 3],
    /// The lower bone's own axis, toward the terminal joint, in its frame.
    lower_axis: [f64; 3],
    /// The joint's flexion at rest, radians.
    rest_flexion: f64,
    range: FlexionRange,
    /// Which way the joint points, in the rig frame.
    pole: [f64; 3],
}

/// A two-bone solve's world rotations.
#[derive(Debug, Clone, Copy)]
struct LimbSolve {
    upper: [f64; 4],
    lower: [f64; 4],
    flexion: f64,
}

/// The skeleton under construction: world placements and local rotations,
/// filled parent first.
#[derive(Debug, Clone, Copy)]
struct Work {
    position: [[f64; 3]; BONES],
    rotation: [[f64; 4]; BONES],
    local: [[f64; 4]; BONES],
}

/// The trunk's world turns, applied to each bone's rest orientation.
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
        // The spine bone takes half of the turn from the pelvis to the
        // torso, so the trunk bends over the spine and the chest joints.
        let spine = quat_mul(pelvis, half_turn(quat_mul(conjugate(pelvis), torso)));
        Trunk {
            pelvis,
            spine,
            chest: torso,
            neck: quat_mul(torso, euler(body.neck)),
            head: quat_mul(torso, euler(body.head)),
            clavicles: quat_mul(torso, euler(body.girdle)),
        }
    }

    /// The same trunk turned forward about the hips by `angle`.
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

/// One SkiErg arm's pole/arm closure on its posed shoulder.
#[derive(Debug, Clone, Copy)]
struct SkiArm {
    /// The grip the hand closes on.
    hand: [f64; 3],
    /// The closure's elbow: the arm's pole.
    elbow: [f64; 3],
    pole: PolePlacement,
    passes: usize,
}

/// One hand's closed arm.
#[derive(Debug, Clone, Copy, Default)]
struct ClosedArm {
    metrics: WristMetrics,
    passes: usize,
    flexion: f64,
}

/// One RowErg arm on its oar.
#[derive(Debug, Clone, Copy)]
struct RowerArm {
    yaw: f64,
    grip: [f64; 3],
    closed: ClosedArm,
}

/// Both RowErg arms on their oars.
#[derive(Debug, Clone, Copy)]
struct RowerArms {
    yaws: [f64; 2],
    grips: [[f64; 3]; 2],
    closed: [ClosedArm; 2],
}

/// A modelled athlete's hand frame for `side`: its contract's measured
/// palm and axes, with the held channel straight out of the palm's surface
/// and no seat flesh beyond the palm contact, which is on the skin.
#[must_use]
pub fn athlete_hand_frame(athlete: &Athlete, side: Side) -> HandFrame {
    let measured = athlete.hands.get(side);
    HandFrame {
        curl_axis: measured.curl_axis,
        palm_contact: measured.palm_contact,
        palm_normal: measured.palm_normal,
        long_axis: measured.long_axis,
        // The held channel lies straight out of the palm's surface.
        channel_direction: measured.palm_normal,
        seat_flesh: 0.0,
    }
}

/// The per-athlete solver: rest skeleton, limb chains, hand frames and the
/// grip surfaces measured on the drawn equipment.
#[derive(Debug, Clone)]
pub struct BodySolver {
    rest: [JointPose; BONES],
    rest_world: [[f64; 4]; BONES],
    arms: [Chain; 2],
    legs: [Chain; 2],
    hands: [HandFrame; 2],
    wrists: [WristRest; 2],
    soles: [[f64; 3]; 2],
    grips: GripSurfaces,
    /// The eyes' rest centre in the head bone's frame
    /// ([`Athlete::rest_eyes`]): the SkiErg arc's top is measured from it.
    eyes_in_head: [f64; 3],
}

const fn slot(side: Side) -> usize {
    match side {
        Side::Left => 0,
        Side::Right => 1,
    }
}

impl BodySolver {
    /// Read the plan from the athlete: its rest skeleton through the bone
    /// roles, each elbow's and knee's hinge from its rest bend, and the
    /// hands' measured frames; and take the grip surfaces measured for this
    /// athlete on the drawn equipment ([`GripSurfaces::measure`]), which
    /// seat each hand's channel and which its closure holds.
    ///
    /// # Errors
    /// A role without a joint, a role whose joint hangs from the wrong
    /// parent, a limb bone without length, or an elbow or knee that is
    /// straight at rest.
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
        let chain = |side: Side, limbs: [Limb; 3], range: FlexionRange, pole: [f64; 3]| {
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
        let hands = [
            athlete_hand_frame(athlete, Side::Left),
            athlete_hand_frame(athlete, Side::Right),
        ];
        let wrist = |side: Side| {
            let role = BoneRole::sided(side, Limb::Hand);
            wrist_rest(rest[role.index()], hands[slot(side)])
        };
        let head = BoneRole::Head.index();
        let eyes_in_head = rotate_vec(
            conjugate(rest_work.rotation[head]),
            sub(athlete.rest_eyes, rest_work.position[head]),
        );
        Ok(BodySolver {
            eyes_in_head,
            rest,
            rest_world: rest_work.rotation,
            arms,
            legs,
            hands,
            wrists: [wrist(Side::Left), wrist(Side::Right)],
            soles: [
                athlete.feet.left.sole_contact,
                athlete.feet.right.sole_contact,
            ],
            grips,
        })
    }

    /// The surface `side`'s hand holds on `sport`'s equipment, measured on
    /// the drawn mesh: what its closure takes
    /// ([`super::grip::athlete_grip_table`]).
    #[must_use]
    pub fn grip_surface(&self, sport: Sport, side: Side) -> &GripSurface {
        &self.grips.grip(sport, side).surface
    }

    /// Both hands' seat radii on `sport`'s equipment: the measured
    /// surface's distance from the channel axis under each palm.
    fn seats(&self, sport: Sport) -> [f64; 2] {
        Side::BOTH.map(|side| self.grip_surface(sport, side).radius)
    }

    /// The hand's measured frame for `side`.
    #[must_use]
    pub const fn hand_frame(&self, side: Side) -> HandFrame {
        self.hands[slot(side)]
    }

    /// The wrist rest frame for `side`, which the wrist budget measures
    /// against.
    #[must_use]
    pub const fn wrist_rest(&self, side: Side) -> WristRest {
        self.wrists[slot(side)]
    }

    /// The grip channel's centre for `sport` in `side`'s hand frame: the
    /// point the hand closes on its equipment, the measured surface's seat
    /// radius out from the palm.
    #[must_use]
    pub fn channel(&self, sport: Sport, side: Side) -> [f64; 3] {
        self.hands[slot(side)].channel_centre(self.grip_surface(sport, side).radius)
    }

    /// Upper arm plus forearm, metres: the structural reach to the wrist.
    #[must_use]
    pub fn structural_reach(&self, side: Side) -> f64 {
        let arm = &self.arms[slot(side)];
        arm.upper_length + arm.lower_length
    }

    /// The arm's reach for `sport`, metres: upper arm plus forearm plus the
    /// distance from the wrist to the sport's grip channel centre, the
    /// measure [`reference_arm_reach`] gives for the web hero.
    #[must_use]
    pub fn arm_reach(&self, sport: Sport, side: Side) -> f64 {
        self.structural_reach(side) + length(self.channel(sport, side))
    }

    /// Pose the athlete for one step. `warped_cycle` is the stroke's warped
    /// cycle fraction ([`super::grip::warped_cycle`]), the clock of the
    /// RowErg's flat-wrist window.
    #[must_use]
    pub fn pose(&self, rig: &SportRigPose, warped_cycle: f64) -> BodyPosed {
        let sport = match rig {
            SportRigPose::Rower(_) => Sport::Rower,
            SportRigPose::SkiErg(_) => Sport::Skierg,
            SportRigPose::Bike(_) => Sport::Bike,
        };
        let targets = rig_targets(rig);
        let mut contacts = targets.contacts;
        let body = rig.body();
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
        let mut frames = grip_frames(sport, rig, targets.poles, warped_cycle, self.seats(sport));

        let mut flexion = Flexion::default();
        for side in Side::BOTH {
            let target = match side {
                Side::Left => contacts.left_foot,
                Side::Right => contacts.right_foot,
            };
            flexion.knees[slot(side)] =
                Radians(self.place_leg(&mut work, side, body.feet[slot(side)], target));
        }

        let mut oar_yaw = None;
        let mut poles = None;
        let mut ski_closure_passes = None;
        let mut arm_poles = [self.arms[0].pole, self.arms[1].pole];
        let mut fixed_forearms = [None; 2];
        let mut closed_rower = None;
        match rig {
            SportRigPose::Rower(_) => {
                if let Some(oar) = targets.oar {
                    let arms = self.rower_arms(&mut work, oar, &mut frames);
                    for side in Side::BOTH {
                        set_hand(&mut contacts, side, arms.grips[slot(side)]);
                    }
                    oar_yaw = Some(arms.yaws);
                    closed_rower = Some(arms.closed);
                }
            }
            SportRigPose::SkiErg(ski) => {
                let mut placed = [PolePlacement::default(); 2];
                let mut passes = [0; 2];
                for side in Side::BOTH {
                    let s = slot(side);
                    let shoulder = self.shoulder(&work, side);
                    let arm = self.ski_arm(&work, ski, side, shoulder, &frames[s]);
                    set_hand(&mut contacts, side, arm.hand);
                    frames[s] = ski_pole_frame(&frames[s], &arm.pole);
                    // The closure's elbow says which way the elbow points,
                    // and its forearm is what the wrist refinements read:
                    // the web's arm copies the wrist frame its closure
                    // solved and never re-reads its own forearm.
                    arm_poles[s] = sub(arm.elbow, shoulder);
                    fixed_forearms[s] =
                        Some(normalised_or(sub(arm.hand, arm.elbow), [0.0, -1.0, 0.0]));
                    placed[s] = arm.pole;
                    passes[s] = arm.passes;
                }
                poles = Some(placed);
                ski_closure_passes = Some(passes);
            }
            SportRigPose::Bike(_) => {
                for side in Side::BOTH {
                    let s = slot(side);
                    let target = match side {
                        Side::Left => contacts.left_hand,
                        Side::Right => contacts.right_hand,
                    };
                    arm_poles[s] = self.bike_arm_pole(&work, side, target, &frames[s]);
                }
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
                || {
                    self.close_arm(
                        &mut work,
                        sport,
                        side,
                        target,
                        &frames[s],
                        arm_poles[s],
                        fixed_forearms[s],
                    )
                },
                |closed| closed[s],
            );
            wrist[s] = closed.metrics;
            hand_passes[s] = closed.passes;
            flexion.elbows[s] = Radians(closed.flexion);
            if sport == Sport::Skierg {
                wrist[s].humerus_roll = self.share_ski_pronation(&mut work, side);
            }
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
            pelvis: length(sub(work.position[BoneRole::Hips.index()], contacts.pelvis)),
        };
        BodyPosed {
            locals: self.locals(&work),
            residuals,
            wrist,
            flexion,
            hand_passes,
            oar_yaw,
            poles,
            ski_closure_passes,
            hip_hinge: hip_hinge.map(Radians),
        }
    }

    /// Write the 19 bones (translation xyz, rotation xyzw) into `frame` at
    /// the layout's joint block.
    pub fn pack(posed: &BodyPosed, frame: &mut [f32]) {
        for (slot, local) in posed.locals.iter().enumerate() {
            let at = frame::joint_offset(slot);
            let Some(out) = frame.get_mut(at..at + frame::JOINT_STRIDE) else {
                break;
            };
            for (value, out) in local.translation.iter().chain(&local.rotation).zip(out) {
                #[allow(clippy::cast_possible_truncation)]
                {
                    *out = *value as f32;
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

    /// Where `side`'s shoulder joint is, from its posed clavicle.
    fn shoulder(&self, work: &Work, side: Side) -> [f64; 3] {
        self.child_position(work, BoneRole::sided(side, Limb::UpperArm))
    }

    /// Where `role`'s joint is, from its placed parent.
    fn child_position(&self, work: &Work, role: BoneRole) -> [f64; 3] {
        let parent = role.parent().map_or(0, BoneRole::index);
        add(
            work.position[parent],
            rotate_vec(work.rotation[parent], self.rest[role.index()].translation),
        )
    }

    /// Close one leg on its sole target with the foot at its attitude.
    /// Returns the knee's flexion.
    fn place_leg(&self, work: &mut Work, side: Side, foot: Attitude, target: [f64; 3]) -> f64 {
        let chain = &self.legs[slot(side)];
        let held = normalise(quat_mul(
            euler(foot),
            self.rest_world[chain.terminal.index()],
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

    /// Close one arm on its grip: alternate the hand's grip orientation
    /// (which reads the forearm) and the arm's solve (which places the
    /// forearm for that orientation) until they agree, under the wrist
    /// budget. `fixed_forearm` holds the refinements' forearm for the whole
    /// step (the SkiErg closure's).
    #[allow(clippy::too_many_arguments)]
    fn close_arm(
        &self,
        work: &mut Work,
        sport: Sport,
        side: Side,
        target: [f64; 3],
        frame: &GripFrame,
        pole: [f64; 3],
        fixed_forearm: Option<[f64; 3]>,
    ) -> ClosedArm {
        let s = slot(side);
        let chain = &self.arms[s];
        let channel = self.channel(sport, side);
        let clavicle = BoneRole::sided(side, Limb::Clavicle).index();
        let parent = work.rotation[clavicle];
        let shoulder = self.shoulder(work, side);
        // Start from the bare channel orientation: the same start every
        // step, so the step alone decides where the alternation lands.
        let mut held = self.channel_orientation(side, frame);
        let mut passes = 0;
        loop {
            passes += 1;
            let wrist = sub(target, rotate_vec(held, channel));
            let limb = solve_limb(chain, &self.rest, parent, shoulder, wrist, pole);
            let forearm = fixed_forearm.unwrap_or_else(|| {
                unit_or(rotate_vec(limb.lower, chain.lower_axis), [0.0, -1.0, 0.0])
            });
            let desired = self.grip_orientation(sport, frame, side, forearm);
            let (twist, next, metrics) = self.wrist_budget(&limb, desired, sport, side);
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

    /// The wrist budget (web `constrainWristFrame`) on a solved arm for a
    /// desired hand orientation: the forearm roll it hands to the forearm,
    /// the hand orientation it allows, and its metrics. Without a finite
    /// solve the hand keeps the desired orientation.
    fn wrist_budget(
        &self,
        limb: &LimbSolve,
        desired: [f64; 4],
        sport: Sport,
        side: Side,
    ) -> ([f64; 4], [f64; 4], WristMetrics) {
        let local = normalise(quat_mul(conjugate(limb.lower), desired));
        match constrain_wrist_frame(local, &self.wrists[slot(side)], sport) {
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

    /// Place a solved arm: the forearm takes its roll, and the hand keeps
    /// the orientation the solve aimed with, so the contact closes exactly.
    /// Once the alternation has settled that orientation differs from the
    /// budget's by less than [`ARM_TOLERANCE`].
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

    /// The SkiErg shoulder share of the forearm's pronation (web
    /// `distributeSkiElbowTwist`): half of the roll the wrist budget gave
    /// the forearm turns the humerus about its own axis instead, and the
    /// forearm keeps its world orientation, so no joint moves and the hand
    /// stays exactly on its grip. Returns the humerus roll.
    fn share_ski_pronation(&self, work: &mut Work, side: Side) -> f64 {
        let chain = &self.arms[slot(side)];
        let (upper, lower) = (chain.upper.index(), chain.lower.index());
        // The forearm's roll beyond its hinge: its local rotation against
        // the hinge-only rotation, about its own axis.
        let hinged = {
            let shoulder_to_elbow = sub(work.position[lower], work.position[upper]);
            let elbow_to_wrist = sub(work.position[chain.terminal.index()], work.position[lower]);
            let flexion = cross(shoulder_to_elbow, elbow_to_wrist);
            let flexion = length(flexion).atan2(dot(shoulder_to_elbow, elbow_to_wrist));
            quat_mul(
                self.rest[lower].rotation,
                axis_angle(chain.hinge, flexion - chain.rest_flexion),
            )
        };
        let delta = quat_mul(conjugate(hinged), work.local[lower]);
        let along = dot([delta[0], delta[1], delta[2]], chain.lower_axis);
        let excess = wrap(2.0 * along.atan2(delta[3]));
        let roll = ski_humerus_roll(excess);
        if roll == 0.0 {
            return 0.0;
        }
        let axis = unit_or(
            sub(work.position[lower], work.position[upper]),
            [0.0, -1.0, 0.0],
        );
        let upper_world = normalise(quat_mul(axis_angle(axis, roll), work.rotation[upper]));
        let lower_world = work.rotation[lower];
        let origin = work.position[0];
        work.place(&self.rest, chain.upper, origin, upper_world);
        work.place(&self.rest, chain.lower, origin, lower_world);
        roll
    }

    /// Both RowErg arms closed on their oars (web `placeArms`), placed in
    /// `work`, with the frames turned to the solved oars.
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

    /// One RowErg arm on its oar (web `placeArms` → `solveRowerOarYaw`).
    ///
    /// The `armDraw` channel schedules the elbow's flexion, from the soft
    /// unlock held through the drive to the finish fold, and the law of
    /// cosines turns it into a shoulder-to-wrist reach
    /// ([`rower_requested_wrist_reach`]), here on this athlete's own upper
    /// arm and forearm. The rigid oar's yaw then puts the grip where the
    /// wrist lands on that reach: the hand holds the grip at its channel,
    /// so the yaw is solved on the sphere of that radius about the shoulder
    /// moved by the channel's offset in the hand's orientation (the web's
    /// `reachOrigins`). The orientation depends on the oar the yaw turns, so
    /// one loop finds both: the yaw for the held hand, the hand's
    /// orientation for that oar and forearm, the arm's solve and its wrist
    /// budget, until the hand settles.
    ///
    /// The finish fold was measured on the web's hero, whose longer arm
    /// keeps the grip outside the oar's nearest approach. On a shorter arm
    /// the schedule can ask for a grip nearer than any yaw brings it; there
    /// the oar settles on the circle's nearest point and the elbow folds
    /// less. Near that tangency the yaw moves as the square root of the
    /// reach's margin, so the margin is eased ([`ease_tangency`]) to keep
    /// the oar's speed bounded.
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
        // The first pass holds the hand as the oar's preferred yaw would.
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
            // The grip on the rigid circle at that yaw, in the web's
            // Euler-XYZ order (yaw, then roll), which the yaw solve
            // assumes; the hand takes the oar the renderer draws.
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
            let (twist, next, metrics) = self.wrist_budget(&limb, desired, Sport::Rower, side);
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

    /// One SkiErg arm on its arc, from its posed shoulder: the hand's arc
    /// is the law, and the pole follows the hand (Layer C, the owner's
    /// decision of 2026-12-08; a recorded divergence from the web's planted
    /// tip, `docs/source-map.md`).
    ///
    /// The grip (the centre of the fist's channel) is carried in the
    /// chest's frame, about the posed shoulder, on one arc driven by the
    /// rig's `pole_sweep`, which runs 0 to 1 through the drive and back
    /// through the recovery, so the recovery retraces the drive's arc and
    /// the chord never winds:
    ///
    /// - the elbow's flexion is [`SKI_TOP_FLEXION`] at the top, held to
    ///   [`SKI_FLEXION_HELD_TO`] of the sweep, and eases to
    ///   [`SKI_FINISH_FLEXION`] at the finish. The grip's distance from the
    ///   shoulder is solved so that the closed arm has that flexion: the
    ///   fist's channel lies well off the forearm's axis, so no fixed
    ///   segment length gives it (secant on the distance, against the
    ///   closure's own elbow, [`SKI_ARC_FLEXION_TOLERANCE`]);
    /// - the arc's angle in the chest's sagittal plane runs linearly from
    ///   the top, where the grip is [`SKI_TOP_ABOVE_EYES`] above the eyes,
    ///   to the finish, where it is [`SKI_FINISH_BEHIND_HIP`] behind the
    ///   hip joint, both measured in the chest's frame at the grip's
    ///   distance;
    /// - the grip is [`SKI_HAND_OUTSIDE_SHOULDER`] outside the shoulder;
    /// - the elbow points along the two-bone solve's, bent toward a hint
    ///   that turns from out and up at the top to out, down and back at the
    ///   finish ([`SKI_ELBOW_HINT_TOP`], [`SKI_ELBOW_HINT_FINISH`]), so the
    ///   elbow stays beside the body, never behind or above the head.
    ///
    /// The pole is then placed from the grip
    /// ([`super::pose::skierg_pole_from_grip`]): the chain runs one way, from
    /// the grip to the tip, and has no loop to wind.
    fn ski_arm(
        &self,
        work: &Work,
        rig: &SkiErgRigPose,
        side: Side,
        shoulder: [f64; 3],
        frame: &GripFrame,
    ) -> SkiArm {
        let sweep = rig.pole_sweep.clamp(0.0, 1.0);
        let wanted = SKI_TOP_FLEXION
            + (SKI_FINISH_FLEXION - SKI_TOP_FLEXION) * smoothstep(sweep, SKI_FLEXION_HELD_TO, 1.0);
        let chain = &self.arms[slot(side)];
        let upper = chain.upper_length;
        let forearm = chain.lower_length + length(self.channel(Sport::Skierg, side));
        let along = |flexion: f64| {
            (upper * upper + forearm * forearm + 2.0 * upper * forearm * flexion.cos()).sqrt()
        };
        let closed = |radius: f64| {
            let arm = self.ski_arm_at(work, rig, side, shoulder, radius);
            let mut trial = *work;
            let flexion = self
                .close_arm(
                    &mut trial,
                    Sport::Skierg,
                    side,
                    arm.hand,
                    &ski_pole_frame(frame, &arm.pole),
                    sub(arm.elbow, shoulder),
                    Some(normalised_or(sub(arm.hand, arm.elbow), [0.0, -1.0, 0.0])),
                )
                .flexion;
            (arm, flexion - wanted)
        };
        // The flexion falls as the grip moves out, and is flat where the
        // grip is out of reach. Bracket it (more bent inside, less bent
        // outside), then close the bracket by regula falsi with the Illinois
        // halving, so a flat, unreachable end never stalls it.
        let longest = upper + forearm;
        let mut outer = along(wanted).min(longest);
        let (mut arm, mut miss_outer) = closed(outer);
        let mut passes = 1;
        while miss_outer > 0.0 && outer < longest && passes < SKI_ARC_PASS_GUARD {
            outer = (outer * 1.05).min(longest);
            (arm, miss_outer) = closed(outer);
            passes += 1;
        }
        if miss_outer.abs() <= SKI_ARC_FLEXION_TOLERANCE || miss_outer > 0.0 {
            return SkiArm { passes, ..arm };
        }
        let arm_outer = arm;
        let mut inner = outer * 0.9;
        let (mut arm_inner, mut miss_inner) = closed(inner);
        passes += 1;
        while miss_inner < 0.0 && passes < SKI_ARC_PASS_GUARD {
            inner *= 0.9;
            (arm_inner, miss_inner) = closed(inner);
            passes += 1;
        }
        let mut best = if miss_inner.abs() < miss_outer.abs() {
            (arm_inner, miss_inner)
        } else {
            (arm_outer, miss_outer)
        };
        let mut kept = 0i8;
        while best.1.abs() > SKI_ARC_FLEXION_TOLERANCE && passes < SKI_ARC_PASS_GUARD {
            let radius = (inner * miss_outer - outer * miss_inner) / (miss_outer - miss_inner);
            let (trial, miss) = closed(radius);
            passes += 1;
            if miss.abs() < best.1.abs() {
                best = (trial, miss);
            }
            if miss > 0.0 {
                inner = radius;
                miss_inner = miss;
                if kept == -1 {
                    miss_outer /= 2.0;
                }
                kept = -1;
            } else {
                outer = radius;
                miss_outer = miss;
                if kept == 1 {
                    miss_inner /= 2.0;
                }
                kept = 1;
            }
        }
        arm = best.0;
        SkiArm { passes, ..arm }
    }

    /// The SkiErg arm with its grip `radius` from the shoulder on the arc
    /// [`Self::ski_arm`] describes.
    fn ski_arm_at(
        &self,
        work: &Work,
        rig: &SkiErgRigPose,
        side: Side,
        shoulder: [f64; 3],
        radius: f64,
    ) -> SkiArm {
        let sign = side.sign();
        let chain = &self.arms[slot(side)];
        let upper = chain.upper_length;
        let forearm = chain.lower_length + length(self.channel(Sport::Skierg, side));
        // The chest's frame: its rotation from rest, so its axes are the
        // athlete's right, up and forward as the chest carries them.
        let chest = BoneRole::Chest.index();
        let frame = normalise(quat_mul(
            work.rotation[chest],
            conjugate(self.rest_world[chest]),
        ));
        let into = |point: [f64; 3]| rotate_vec(conjugate(frame), sub(point, shoulder));
        let head = BoneRole::Head.index();
        let eyes = into(add(
            work.position[head],
            rotate_vec(work.rotation[head], self.eyes_in_head),
        ));
        let hip = into(work.position[BoneRole::sided(side, Limb::UpperLeg).index()]);

        let outside = SKI_HAND_OUTSIDE_SHOULDER;
        let sagittal = (radius * radius - outside * outside).max(1e-9).sqrt();
        let height = eyes[1] + SKI_TOP_ABOVE_EYES;
        let top = height.atan2((sagittal * sagittal - height * height).max(1e-9).sqrt());
        let depth = hip[2] - SKI_FINISH_BEHIND_HIP;
        let finish = (-(sagittal * sagittal - depth * depth).max(1e-9).sqrt()).atan2(depth);
        let sweep = rig.pole_sweep.clamp(0.0, 1.0);
        let angle = top + (finish - top) * sweep;
        let grip = [
            sign * outside,
            sagittal * angle.sin(),
            sagittal * angle.cos(),
        ];

        let mix = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * sweep);
        let mut hint = mix(SKI_ELBOW_HINT_TOP, SKI_ELBOW_HINT_FINISH);
        hint[0] *= sign;
        let chord = length(grip);
        let along = scale(grip, 1.0 / chord);
        let bend = normalised_or(sub(hint, scale(along, dot(hint, along))), [sign, 0.0, 0.0]);
        let cosine = ((upper * upper + chord * chord - forearm * forearm) / (2.0 * upper * chord))
            .clamp(-1.0, 1.0);
        let opening = cosine.acos();
        let elbow = scale(
            add(scale(along, opening.cos()), scale(bend, opening.sin())),
            upper,
        );

        let out = |point: [f64; 3]| add(shoulder, rotate_vec(frame, point));
        let hand = out(grip);
        SkiArm {
            hand,
            elbow: out(elbow),
            pole: skierg_pole_from_grip(rig, hand),
            passes: 1,
        }
    }

    /// The smallest forward hip hinge, radians, that brings both shoulders
    /// within [`BIKE_REFERENCE_EXTENSION`] of their reach from the bar,
    /// bounded by [`BIKE_MIN_TORSO_ANGLE`]. The web's trunk lean is sized
    /// for the hero's arm; this athlete's shorter arm hinges further until
    /// it has the extension the hero's has on the same bar.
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
        // The plausibility bound first: the largest hinge that keeps the
        // torso at or above the minimum angle.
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

    /// The BikeErg elbow's pole: the arm pole, turned about the line from
    /// the shoulder to the wrist toward the hood's contact axis only as far
    /// as the forearm needs to come within [`WRIST_ULNAR_RANGE`] of square
    /// to that axis. A step already within it keeps the arm pole.
    ///
    /// The shoulder and the wrist stay where they are, so this swing is all
    /// the elbow has. The hand and the trunk do not move with it either: the
    /// BikeErg hand takes its grip channel's orientation whatever the arm
    /// does (no wrist refinements, and the wrist budget never clamps its
    /// swing).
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
            // The forearm's lean off square toward the axis.
            dot(unit_or(sub(wrist, elbow), line), axis) <= WRIST_ULNAR_RANGE.0.sin()
        };
        if within(0.0) {
            return chain.pole;
        }
        // Bisect to the smallest swing that is within; all of it if none is.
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

    /// The bare grip-channel orientation of one hand (web
    /// `orientHandToGripChannel`), before the sport's wrist refinements.
    fn channel_orientation(&self, side: Side, frame: &GripFrame) -> [f64; 4] {
        let hand = self.hands[slot(side)];
        orient_hand_with_frame(
            frame.base,
            side.sign(),
            frame.radius,
            frame.shaft_thumbward,
            frame.roll_reference,
            frame.palm_roll.then_some(hand.palm_normal),
            hand,
        )
    }

    /// The hand's desired world frame on its grip (web
    /// `orientHandToGripChannel` plus the sport's wrist refinements), for a
    /// forearm along `forearm` (unit, elbow to wrist). The SkiErg closure
    /// and the arm solve both read it, so they hold one law.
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
            Sport::Skierg => {
                desired = ski_refined(side, desired, hand, shaft, forearm, across);
            }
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
            Sport::Bike => {}
        }
        desired
    }
}

impl Chain {
    /// Read a limb's chain from the rest skeleton: its bone lengths, and
    /// the hinge as the normal of the plane its rest bend spans, so the
    /// solve flexes the joint the way the modelled limb already bends.
    fn measure(
        rest: &[JointPose; BONES],
        placed: &Work,
        [upper, lower, terminal]: [BoneRole; 3],
        range: FlexionRange,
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
            conjugate(placed.rotation[lower.index()]),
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
    /// Place `role` at its world rotation: its joint follows from its
    /// parent's placement (the hips go to `pelvis`), and its local rotation
    /// from its parent's world rotation.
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
                self.local[index] = normalise(quat_mul(conjugate(self.rotation[parent]), rotation));
            }
        }
        self.rotation[index] = rotation;
    }
}

/// The analytic two-bone solve. The lower bone flexes about its hinge by
/// the angle the law of cosines gives for the root-to-`target` distance,
/// clamped into the joint's range and inside the limb's reach; the upper
/// bone then turns so the chain points at `target` with the joint on the
/// `pole` side of the root-to-target line. `parent` is the upper bone's
/// parent's world rotation and `root` the upper joint.
fn solve_limb(
    chain: &Chain,
    rest: &[JointPose; BONES],
    parent: [f64; 4],
    root: [f64; 3],
    target: [f64; 3],
    pole: [f64; 3],
) -> LimbSolve {
    let (a, b) = (chain.upper_length, chain.lower_length);
    // The flexed limb's shortest root-to-terminal distance.
    let folded = (a * a + b * b + 2.0 * a * b * chain.range.max.0.cos())
        .max(0.0)
        .sqrt()
        .max((a - b).abs() + REACH_MARGIN);
    let longest = a + b - REACH_MARGIN;
    let to_target = sub(target, root);
    let distance = length(to_target).clamp(folded, longest);
    let cosine = ((distance * distance - a * a - b * b) / (2.0 * a * b)).clamp(-1.0, 1.0);
    let flexion = cosine.acos().min(chain.range.max.0);
    let lower_local = quat_mul(
        rest[chain.lower.index()].rotation,
        axis_angle(chain.hinge, flexion - chain.rest_flexion),
    );
    // The chain in the upper bone's frame.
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
    // The same frame in the world: the chain along the target direction,
    // the joint toward the pole.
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
        conjugate(quat_from_axes(x1, y1, z1)),
    ));
    LimbSolve {
        upper,
        lower: normalise(quat_mul(upper, lower_local)),
        flexion,
    }
}

/// The SkiErg wrist refinements (web `refineGripSpinForWrist` then
/// `refineGripTiltForWrist`) for a forearm direction.
///
/// The web's spin relief clamps a signed angle that wraps at ±π, where the
/// forearm lies exactly opposite the hand about the shaft. The web hero's
/// forearm stays on the hand's own side of that through the release and the
/// recovery. This athlete's forearm reaches opposite in the recovery and
/// goes just past it; the wrapped angle changes sign there, the clamped
/// relief with it, and the wrist jumps. So the angle is read on the hand's
/// own side: a forearm past opposite is past it, up to
/// [`SKI_SPIN_PAST_OPPOSITE`]. That moves the wrap a quarter turn round,
/// where the forearm lies nearly along the shaft and the relief's weight is
/// low but not zero, so the relief fades to zero on both sides of the
/// moved wrap with the web's own guard for a wrap ([`wrap_guard_window`]).
/// The clamp and the weight are the web's.
///
/// The tilt relief turns by the sign of an angle that wraps the same way,
/// so it fades out toward its wrap with the same guard.
fn ski_refined(
    side: Side,
    mut desired: [f64; 4],
    hand: HandFrame,
    shaft: [f64; 3],
    forearm: [f64; 3],
    across: f64,
) -> [f64; 4] {
    let sign = side.sign();
    let weight = smoothstep(across, 0.12, 0.35);
    if weight > 1e-4 {
        if let Some(angle) = grip_spin_angle(desired, hand.long_axis, shaft, forearm) {
            let turn = std::f64::consts::TAU;
            let cut = SKI_SPIN_PAST_OPPOSITE - std::f64::consts::PI;
            let mut own = -sign * angle;
            if own < cut {
                own += turn;
            }
            // `own` now runs from the cut round to the cut.
            let guard = wrap_guard_window((own - cut).min(cut + turn - own));
            let clamp = SKI_FLAT_MAX_SPIN * weight;
            let relief = -sign * own.clamp(-clamp, clamp) * guard;
            if relief.abs() >= 1e-6 {
                desired = normalise(quat_mul(
                    axis_angle(unit_or(shaft, [0.0, 1.0, 0.0]), relief),
                    desired,
                ));
            }
        }
    }
    refine_grip_tilt_with_frame(
        desired,
        hand,
        forearm,
        SKI_PALM_TILT_COMFORT,
        SKI_PALM_TILT,
        tilt_guard(desired, hand, forearm),
    )
}

/// How much of a tilt relief (web `refineGripTiltForWrist`) to apply: the
/// web's guard toward the measured angle's ±π wrap, times a fade as the
/// angle loses its meaning.
///
/// The tilt is measured between the hand's long axis and the forearm, both
/// projected into the palm's plane. With the wrist flexed nearly square the
/// forearm lies close to the palm's normal and its projection shrinks; the
/// angle then sweeps round the circle in a few frames (16° a step through
/// the SkiErg recovery, where the projection falls to 0.18 of the
/// forearm), the wrap guard switches the relief off and on again with the
/// opposite sign, and the hand turns 75° in five steps. Faded by the
/// projection's length over [`TILT_PLANE_SHARE`], the relief is already
/// gone before the angle sweeps.
fn tilt_guard(desired: [f64; 4], hand: HandFrame, forearm: [f64; 3]) -> f64 {
    let Some(angle) = grip_tilt_angle(desired, hand, forearm) else {
        return 0.0;
    };
    let normal = unit_or(rotate_vec(desired, hand.palm_normal), [0.0, 1.0, 0.0]);
    let in_plane = length(sub(forearm, scale(normal, dot(forearm, normal))));
    wrap_guard(angle) * smoothstep(in_plane, TILT_PLANE_SHARE.0, TILT_PLANE_SHARE.1)
}

/// RowErg flat-wrist roll (web `placeArms`): an extra rotation about the
/// shaft that lays the hand's long axis onto the forearm, Concept2's
/// "wrists should be flat" made literal. The weight fades through the
/// feather window (the caller folds it in) and the roll fades out toward
/// its ±π wrap, so it goes smoothly to zero on both sides of it.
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

/// The web's guard for a signed angle that wraps at ±π (`placeArms`): 1
/// away from the wrap, fading to 0 within 0.6 rad of it, 0 inside 0.15.
fn wrap_guard(angle: f64) -> f64 {
    wrap_guard_window(std::f64::consts::PI - angle.abs())
}

/// [`wrap_guard`] by the distance to the wrap, radians.
fn wrap_guard_window(to_wrap: f64) -> f64 {
    smoothstep(to_wrap, 0.15, 0.6)
}

/// One hand's wrist rest frame (web `wristRest`): the twist axis is the
/// hand joint's own offset in the forearm, the rest orientation is turned
/// so the hand's long axis continues that axis, and flexion and deviation
/// complete the triad off the curl axis.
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

/// An attitude as a quaternion, in three.js's Euler XYZ order.
fn euler(attitude: Attitude) -> [f64; 4] {
    normalise(quat_mul(
        quat_mul(
            axis_angle([1.0, 0.0, 0.0], attitude.pitch),
            axis_angle([0.0, 1.0, 0.0], attitude.yaw),
        ),
        axis_angle([0.0, 0.0, 1.0], attitude.roll),
    ))
}

/// Half of a rotation, on its shorter arc.
fn half_turn(q: [f64; 4]) -> [f64; 4] {
    let q = if q[3] < 0.0 {
        [-q[0], -q[1], -q[2], -q[3]]
    } else {
        q
    };
    normalise([q[0], q[1], q[2], q[3] + 1.0])
}

fn conjugate(q: [f64; 4]) -> [f64; 4] {
    [-q[0], -q[1], -q[2], q[3]]
}

fn normalise(q: [f64; 4]) -> [f64; 4] {
    let magnitude = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if !magnitude.is_finite() || magnitude < 1e-12 {
        return IDENTITY;
    }
    q.map(|value| value / magnitude)
}

/// The angle between two orientations on the shorter arc, radians. It
/// reads the relative rotation's sine and cosine, since `acos` of a cosine
/// near 1 cannot resolve angles below about 1e-8.
fn quat_angle(a: [f64; 4], b: [f64; 4]) -> f64 {
    let relative = quat_mul(conjugate(a), b);
    let sine = length([relative[0], relative[1], relative[2]]);
    2.0 * sine.atan2(relative[3].abs())
}

/// The rotation taking the world axes onto the orthonormal right-handed
/// axes `x`, `y`, `z` (Shepperd's method).
fn quat_from_axes(x: [f64; 3], y: [f64; 3], z: [f64; 3]) -> [f64; 4] {
    // Matrix columns are the axes: m[row][column].
    let (m00, m01, m02) = (x[0], y[0], z[0]);
    let (m10, m11, m12) = (x[1], y[1], z[1]);
    let (m20, m21, m22) = (x[2], y[2], z[2]);
    let trace = m00 + m11 + m22;
    let q = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        [(m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s, 0.25 * s]
    } else if m00 > m11 && m00 > m22 {
        let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        [0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s]
    } else if m11 > m22 {
        let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        [(m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s]
    } else {
        let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
        [(m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s]
    };
    normalise(q)
}

/// The RowErg grip's own lever on its oar, as `(signed length, roll)` in
/// the form [`solve_rower_oar_yaw`] takes a shaft lever.
///
/// The grip hangs `drop` below the shaft (web `handleAnchor.position.y`),
/// and the web's yaw solve takes the shaft's lever alone, so its grip
/// misses the requested sphere by up to 2 cm. In the oar's frame the grip
/// sits at `Rz(roll)·[inboard, drop, 0]`, which the yaw turns like a shaft
/// lever of the same length rolled by the drop's angle as well, so passing
/// that lever lands the grip on the sphere exactly.
fn grip_lever(inboard: f64, drop: f64, roll: f64) -> (f64, f64) {
    let (sine, cosine) = roll.sin_cos();
    let along = inboard * cosine - drop * sine;
    let lift = inboard * sine + drop * cosine;
    let length = inboard.signum() * inboard.hypot(drop);
    (length, (lift / length).atan2(along / length))
}

/// The sphere radius the RowErg yaw is solved on, metres, for the requested
/// wrist reach `requested` when the oar's grip comes no nearer than
/// `nearest` (both from the reach origin).
///
/// The yaw's offset from the nearest point goes as the square root of the
/// squared margin `u = requested² − nearest²`, so its rate is unbounded at
/// the tangency. The margin is eased onto zero with a quadratic over
/// `[−δ, δ]` ([`ROW_TANGENCY_EASE`]): the square root of the eased margin
/// is then linear in `u` there, so the yaw moves at a bounded rate, and
/// the eased margin ([`soft_ramp`]) is never below `max(u, 0)`, so the grip
/// is never nearer than requested and the elbow folds less, never more,
/// than scheduled.
fn ease_tangency(requested: f64, nearest: f64) -> f64 {
    let margin = requested * requested - nearest * nearest;
    (nearest * nearest + soft_ramp(margin, ROW_TANGENCY_EASE)).sqrt()
}

/// `frame` turned to `pole`: the thumb toward the handle end, up the shaft.
/// The palm keeps the web's facing (`roll_reference`, `grip_frames`).
fn ski_pole_frame(frame: &GripFrame, pole: &PolePlacement) -> GripFrame {
    GripFrame {
        shaft_thumbward: scale(pole.direction, -1.0),
        base: pole_rotation(pole.direction),
        ..*frame
    }
}

/// A C¹ `max(value, 0)`: zero below `−half_width`, `value` above
/// `half_width`, and the quadratic `(value + half_width)² / (4·half_width)`
/// between, which meets both with matching slope. It is never below
/// `max(value, 0)`.
fn soft_ramp(value: f64, half_width: f64) -> f64 {
    if value >= half_width {
        value
    } else if value <= -half_width {
        0.0
    } else {
        (value + half_width) * (value + half_width) / (4.0 * half_width)
    }
}

/// The rotation taking unit `from` onto unit `to`.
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

/// Any unit vector perpendicular to unit `v`.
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

fn normalised_or(v: [f64; 3], fallback: [f64; 3]) -> [f64; 3] {
    unit_or(v, fallback)
}

/// An angle wrapped into (−π, π].
fn wrap(angle: f64) -> f64 {
    let turn = std::f64::consts::TAU;
    let wrapped = angle - turn * (angle / turn).round();
    if wrapped <= -std::f64::consts::PI {
        wrapped + turn
    } else {
        wrapped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `rotation_between` turns the source onto the target however close
    /// they are. A dead zone (an identity under 0.256 degrees, which an
    /// earlier solver had) would leave the 0.2 degree case 0.2 degrees off.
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

    /// The elbow pole is Studio's bend plane turned by the angle ADR 0022
    /// discloses. By hand: the dot product of the two unit vectors is
    /// (0.65·0.80 + 0.22·0.10 + 0.70·0.60) / (√0.9609 · √1.01) = 0.962 /
    /// 0.985140 = 0.976511, so the turn is 12.444°. Out of straight back,
    /// atan2(0.80, 0.60) − atan2(0.65, 0.70) = 53.130° − 42.879° = 10.251°;
    /// below the horizontal, asin(0.22 / 0.980255) − asin(0.10 / 1.004988)
    /// = 12.969° − 5.711° = 7.259°. Tolerance 0.001° and 0.01°.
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
        // three.js XYZ: R = Rx · Ry · Rz, so Z turns the vector first.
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
