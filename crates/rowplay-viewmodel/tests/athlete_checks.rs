// SPDX-License-Identifier: GPL-3.0-or-later
//! Checks on the athlete the app draws, whichever athlete that is.
//!
//! [`current`] is the only part that names the athlete: its files, how a
//! replay step is posed, what it calls each joint, its hand's axes and the
//! figures recorded for it.
//! Everything else reads posed joints and nothing else, the way a
//! goniometer or a photograph would. A change of athlete edits `current`
//! and leaves the checks alone.
//!
//! - Each wrist, forearm and shoulder against its published range of
//!   motion, per sport, in the ISB convention (`rowplay_core::replay::
//!   joint_angles`, the module the solver reads its ranges from). The
//!   segment frames are built from the posed joint centres and from axes
//!   fixed in a bone at the rest pose; [`RestAxes`] says which.
//! - The elbow is a hinge: no carrying angle, and its flexion inside the
//!   range.
//! - The SkiErg hand's orientation on its pole: thumb toward the top of
//!   the grip, little finger on the tip side, palm toward the shaft.
//! - The SkiErg's reference strokes, blended at every tenth of a metre
//!   across the clips and at four glides outside them: every arm-step
//!   feasible and inside its ranges, the tips on or above the snow, the
//!   planted tip slipping only outside the clips, and no joint turning more
//!   in a step than today's worst step turns it (test D), also where the
//!   distance changes between strokes. The clips' arms are reported against the sources in
//!   standard deviations, with warnings beyond 2 SD.
//!
//! Where the athlete is outside a normal range, the figure is recorded in
//! `current`, tightly, as a known defect: it cannot grow or move unseen,
//! and it is not accepted by being recorded.

#![warn(clippy::shadow_unrelated)]

use rowplay_core::models::{Sport, Stroke};
use rowplay_core::replay::joint_angles::{
    ANKLE_DORSIFLEXION, AnkleAngles, ELBOW_FLEXION, ElbowAngles, FOOT_INVERSION, FOREARM_PRONATION,
    HIP_ADDUCTION, HIP_FLEXION, HIP_ROTATION, HipAngles, Radians, RangeOfMotion,
    SHOULDER_AXIAL_ROTATION, SHOULDER_LEAST_ELEVATION, SegmentFrame, ShoulderAngles,
    WRIST_DEVIATION, WRIST_FLEXION, WristAngles, ankle, elbow, hinge, hip, humerothoracic, wrist,
};
use rowplay_core::replay::stroke_model::build_stroke_timeline;
use rowplay_viewmodel::replay::equipment::{quat_mul, rotate_vec};

type V3 = [f64; 3];

/// The joints the checks read, by what each is on any athlete.
/// [`current::joint`] says which of this athlete's joints it is.
#[derive(Clone, Copy)]
enum Joint {
    /// The trunk: a thoracic joint, and the base of the neck.
    Chest,
    Neck,
    /// The sternoclavicular joint on the arm's side, and on the other.
    Clavicle,
    ClavicleOther,
    Shoulder,
    Elbow,
    Wrist,
    /// The thumb's base and its last joint.
    Thumb,
    ThumbTip,
    /// The index and little fingers' knuckles and last joints.
    IndexKnuckle,
    PinkyKnuckle,
    IndexTip,
    PinkyTip,
    /// The pelvis, the hip joints on the leg's side and the other, the
    /// knee and the ankle.
    Pelvis,
    Hip,
    HipOther,
    Knee,
    Ankle,
}

/// The athlete the app draws. Edit this module when the athlete changes.
mod current {
    use super::{Joint, V3};
    use rowplay_core::models::Sport;
    use rowplay_core::replay::rig_pose::solve_rig_pose;
    use rowplay_core::replay::stroke_model::{
        StrokePose, StrokeTimeline, fallback_stroke_pose, stroke_pose_at,
    };
    use rowplay_viewmodel::replay::athlete::{
        Athlete as Read, BoneRole, Digit, Limb, Segment, Side, read_athlete,
    };
    use rowplay_viewmodel::replay::body::{ArmOutcome, BodySolver, JointPose, skin_locals};
    use rowplay_viewmodel::replay::grip::{GripTable, athlete_grip_table, warped_cycle};
    use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};

    pub const GLB: &[u8] = include_bytes!("../../../assets/replay/authored/rowplay-athlete.glb");
    /// The drawn equipment the grip surfaces are measured on.
    const SHELL: &[u8] = include_bytes!("../../../assets/replay/authored/rowing-shell.glb");
    const POLE: &[u8] = include_bytes!("../../../assets/replay/authored/ski-pole.glb");
    const RIGS: &[u8] = include_bytes!("../../../assets/replay/rowplay-rigs-v3.glb");

    pub type Athlete = Read;
    pub type Local = JointPose;

    pub struct Rig {
        pub athlete: Athlete,
        solver: BodySolver,
        /// Each sport's grip, per hand: solved once, as the app does.
        grips: [[GripTable; 2]; 3],
    }

    const fn slot(sport: Sport) -> usize {
        match sport {
            Sport::Rower => 0,
            Sport::Skierg => 1,
            Sport::Bike => 2,
        }
    }

    pub fn rig() -> Rig {
        let athlete = read_athlete(GLB).expect("the athlete");
        let meshes = GripMeshes::read(SHELL, POLE, RIGS).expect("the drawn grips");
        let surfaces = GripSurfaces::measure(&athlete, &meshes).expect("the grip surfaces");
        let solver = BodySolver::new(&athlete, surfaces).expect("the body solver");
        let grips = [Sport::Rower, Sport::Skierg, Sport::Bike].map(|sport| {
            Side::BOTH.map(|side| {
                athlete_grip_table(
                    &athlete,
                    sport,
                    side,
                    solver.hand_frame(side),
                    solver.grip_surface(sport, side),
                )
                .expect("the grip")
            })
        });
        Rig {
            athlete,
            solver,
            grips,
        }
    }

    /// One posed replay step.
    pub struct Step {
        pub locals: Vec<Local>,
        /// SkiErg, per hand (left, right): the unit direction up the pole,
        /// from the tip toward the top of the grip, and a point on its axis.
        pub poles: Option<[(V3, V3); 2]>,
    }

    /// The pose at replay step `at` of the 2000-step cycle, as the app
    /// solves it for this athlete.
    pub fn step(rig: &Rig, sport: Sport, at: f64) -> Step {
        let stroke = fallback_stroke_pose(sport, at / 2000.0 * std::f64::consts::TAU, 30.0);
        let pose = solve_rig_pose(sport, &stroke, at * 3.0, false);
        let posed = rig.solver.pose(&pose, warped_cycle(stroke.warped_phase));
        Step {
            locals: skin_locals(&rig.athlete, &posed, &rig.grips[slot(sport)]),
            poles: posed.poles.map(|poles| {
                poles.map(|pole| {
                    (
                        [-pole.direction[0], -pole.direction[1], -pole.direction[2]],
                        pole.root,
                    )
                })
            }),
        }
    }

    /// SkiErg: the distances a stroke its reference strokes are authored
    /// at, metres, in rising order.
    pub fn stroke_glides(rig: &Rig) -> Vec<f64> {
        rig.athlete
            .skierg_stroke
            .clips()
            .iter()
            .map(rowplay_viewmodel::replay::stroke_clip::StrokeClip::meters)
            .collect()
    }

    /// One arm of the SkiErg posed from the reference strokes.
    #[derive(Clone, PartialEq, Debug)]
    pub enum Contact {
        /// Out of contact, on its pole.
        Free,
        /// In contact, on its pole.
        Planted,
        /// Not on its pole: why.
        Infeasible(String),
    }

    /// One SkiErg step posed from the reference strokes.
    pub struct StrokeStep {
        pub locals: Vec<Local>,
        /// Per arm (left, right).
        pub contact: [Contact; 2],
        /// Each pole's snow-contact tip (left, right).
        pub tips: [V3; 2],
        /// How far the planted tips slipped on the snow, metres.
        pub slip: f64,
        /// The pole's turn across each hand (left, right), radians.
        pub turns: [f64; 2],
        /// The pole's pivot in each hand as posed (left, right), radians.
        pub pivots: [f64; 2],
    }

    /// The range the closed hand lets the pole pivot in (least, most),
    /// radians, per hand (left, right).
    pub fn pole_pivot_ranges(rig: &Rig) -> [[f64; 2]; 2] {
        [Side::Left, Side::Right].map(|side| {
            let pivot = rig.solver.pole_pivot(side);
            [pivot.least, pivot.most]
        })
    }

    /// Step `at` of the 2000-step cycle, at `meters` a stroke, posed from
    /// the reference strokes as the app solves it.
    pub fn stroke_step(rig: &Rig, meters: f64, at: f64) -> StrokeStep {
        let mut stroke =
            fallback_stroke_pose(Sport::Skierg, at / 2000.0 * std::f64::consts::TAU, 30.0);
        stroke.stroke_meters = meters;
        stroke.blend_meters = meters;
        posed_stroke(rig, &stroke, at * 3.0)
    }

    /// The SkiErg at replay time `t` of a workout's stroke rows, posed from
    /// the reference strokes as the app solves it.
    pub fn timeline_step(rig: &Rig, timeline: &StrokeTimeline, t: f64) -> StrokeStep {
        let stroke = stroke_pose_at(timeline, t);
        let entry = timeline
            .entries
            .iter()
            .find(|entry| t < entry.end_t)
            .unwrap_or(&timeline.entries[timeline.entries.len() - 1]);
        let through = ((t - entry.start_t) / (entry.end_t - entry.start_t)).clamp(0.0, 1.0);
        posed_stroke(
            rig,
            &stroke,
            entry.start_d + (entry.end_d - entry.start_d) * through,
        )
    }

    fn posed_stroke(rig: &Rig, stroke: &StrokePose, distance: f64) -> StrokeStep {
        let pose = solve_rig_pose(Sport::Skierg, stroke, distance, false);
        let posed = rig.solver.pose_stroke(&pose);
        StrokeStep {
            locals: skin_locals(&rig.athlete, &posed.posed, &rig.grips[slot(Sport::Skierg)]),
            contact: posed.arms.map(|arm| match arm {
                ArmOutcome::Free { .. } => Contact::Free,
                ArmOutcome::Planted { .. } => Contact::Planted,
                ArmOutcome::Infeasible {
                    reason, planted, ..
                } => Contact::Infeasible(format!("{reason:?}, in contact: {planted}")),
            }),
            tips: posed
                .posed
                .poles
                .expect("the SkiErg's poles")
                .map(|pole| pole.tip),
            slip: posed.slip,
            turns: posed.turns,
            pivots: posed.pivots,
        }
    }

    /// This athlete's joint for `joint`, on the left (`side` −1) or the
    /// right (+1): its index in the skeleton, found by its role.
    pub fn joint(athlete: &Athlete, side: f64, joint: Joint) -> usize {
        let (side, other) = if side < 0.0 {
            (Side::Left, Side::Right)
        } else {
            (Side::Right, Side::Left)
        };
        let bone = |limb| athlete.joint(BoneRole::sided(side, limb));
        let helper = |digit, segment| {
            athlete
                .helper(side, Some(digit), segment)
                .unwrap_or_else(|| panic!("the {side:?} {digit:?} {segment:?} helper"))
        };
        match joint {
            Joint::Chest => athlete.joint(BoneRole::Chest),
            Joint::Neck => athlete.joint(BoneRole::Neck),
            Joint::Clavicle => bone(Limb::Clavicle),
            Joint::ClavicleOther => athlete.joint(BoneRole::sided(other, Limb::Clavicle)),
            Joint::Shoulder => bone(Limb::UpperArm),
            Joint::Elbow => bone(Limb::Forearm),
            Joint::Wrist => bone(Limb::Hand),
            Joint::Thumb => helper(Digit::Thumb, Segment::Proximal),
            Joint::ThumbTip => helper(Digit::Thumb, Segment::Distal),
            Joint::IndexKnuckle => helper(Digit::Index, Segment::Proximal),
            Joint::PinkyKnuckle => helper(Digit::Pinky, Segment::Proximal),
            Joint::IndexTip => helper(Digit::Index, Segment::Distal),
            Joint::PinkyTip => helper(Digit::Pinky, Segment::Distal),
            Joint::Pelvis => athlete.joint(BoneRole::Hips),
            Joint::Hip => bone(Limb::UpperLeg),
            Joint::HipOther => athlete.joint(BoneRole::sided(other, Limb::UpperLeg)),
            Joint::Knee => bone(Limb::LowerLeg),
            Joint::Ankle => bone(Limb::Foot),
        }
    }

    /// The rest pose, as joint locals.
    pub fn rest(athlete: &Athlete) -> Vec<Local> {
        athlete
            .joints
            .iter()
            .map(|joint| Local {
                translation: joint.translation,
                rotation: joint.rotation,
            })
            .collect()
    }

    /// The hand's own axes, in the hand joint's frame.
    pub struct Hand {
        /// Wrist toward the middle finger's root.
        pub long: V3,
        /// Little-finger side toward the thumb side.
        pub thumbward: V3,
        /// Out of the palm's surface.
        pub palm_normal: V3,
    }

    /// The axes measured on the mesh, which the GLB records.
    pub fn hand(athlete: &Athlete, side: f64) -> Hand {
        let side = if side < 0.0 { Side::Left } else { Side::Right };
        let measured = athlete.hands.get(side);
        let thumbward = measured.curl_axis.map(|value| value * side.sign());
        Hand {
            long: measured.long_axis,
            thumbward,
            palm_normal: measured.palm_normal,
        }
    }

    /// What the wrists measure for this athlete over the dense sweep, per
    /// sport, in the ISB convention: the largest flexion, extension,
    /// radial and ulnar deviation in degrees, and the steps of 2001 with
    /// either wrist outside the published range. Recorded, not accepted: a
    /// figure past the range is a defect that is known and pinned, so that
    /// it cannot grow or move unseen. Truncated to two decimals.
    ///
    /// The BikeErg's elbow is swung toward the hood until the forearm is
    /// within the ulnar range's 51 degrees of square to the hood's contact
    /// axis (`body::bike_arm_pole`). That bound is on the forearm's lean,
    /// not on the ISB angle: with the wrist extended 37.65 degrees, the
    /// lean reads as 42.14 of ulnar deviation.
    ///
    /// The rower's figures are the real rig's on the hull floating with
    /// its load (2026-12-11). Its pins stand 0.0555 m higher over the water
    /// than on the rigging's seat height, so the oars pitch further to bury
    /// the blades and the handles ride higher: just after the finish, on 23
    /// steps, the wrists pass the ulnar range's 51 degrees, to 54.82, and
    /// reach 3.20 of radial deviation (tracked in #259). They were inside
    /// the range at every step at the rigging's seat height, and on pins
    /// 10 mm higher than these they reached 61.90 on 49 steps.
    pub const WRISTS: [(Sport, [f64; 4], usize); 3] = [
        (Sport::Rower, [64.12, 0.0, 3.20, 54.82], 23),
        (Sport::Skierg, [46.85, 56.06, 27.84, 45.39], 0),
        (Sport::Bike, [0.0, 37.65, 0.0, 42.14], 0),
    ];

    /// Inclusive ranges of steps.
    pub type Steps = &'static [(u32, u32)];

    /// Each elbow's carrying angle, ISB, per sport: the least and the most
    /// over both arms, degrees, and the steps with either elbow's flexion
    /// outside the published range. A hinge reads no carrying angle.
    /// Recorded, not accepted, like `WRISTS`.
    pub const ELBOWS: [(Sport, [f64; 2], Steps); 3] = [
        (Sport::Rower, [0.0, 0.0], &[]),
        (Sport::Skierg, [0.0, 0.0], &[]),
        (Sport::Bike, [0.0, 0.0], &[]),
    ];

    /// Each forearm's pronation, ISB, per sport: the least and the most
    /// over both arms, degrees, and the steps of the sweep with either
    /// outside the published range, as inclusive ranges. Recorded, not
    /// accepted, like `WRISTS`.
    pub const FOREARMS: [(Sport, [f64; 2], Steps); 3] = [
        (Sport::Rower, [72.79, 152.24], &[]),
        (Sport::Skierg, [3.46, 91.37], &[]),
        (Sport::Bike, [49.93, 54.78], &[]),
    ];

    /// Each shoulder's axial rotation, ISB, per sport: the least and the
    /// most where it is read, degrees; the steps with either outside the
    /// published range; and the arm-steps of 4002 raised too little to
    /// read (`LEAST_ELEVATION`). Recorded, not accepted, like `WRISTS`.
    ///
    /// The rower's passes the range just after the finish on the floating
    /// hull, to 79.92 degrees of internal rotation on 56 steps (799-854),
    /// every arm-step read (2026-12-11, tracked in #259). With the pins at
    /// the rigging's seat height it reached 83.18, and on pins 10 mm higher
    /// than these 75.79 on 34 steps.
    pub const SHOULDERS: [(Sport, [f64; 2], Steps, usize); 3] = [
        (Sport::Rower, [-43.78, 79.92], &[(799, 854)], 0),
        (Sport::Skierg, [-79.67, 16.87], &[], 632),
        (Sport::Bike, [-44.16, -26.24], &[], 0),
    ];

    /// One leg angle's least and most, degrees, and the steps outside.
    pub type LegRecord = ([f64; 2], Steps);

    /// Each sport's leg angles, ISB, over both legs: the least and the
    /// most, degrees, and the steps with either leg outside the range, in
    /// `LEG_RANGES`' order (hip flexion, adduction, rotation; ankle
    /// dorsiflexion, foot inversion).
    ///
    /// The rower's are inside every range, its foot held flat and along
    /// the boat by its shoe. The BikeErg's ankle stays dorsiflexed past the
    /// range's 26.9 degrees at every step, to 63.17 (2026-12-11, tracked in
    /// #259).
    pub const LEGS: [(Sport, [LegRecord; 5]); 3] = [
        (
            Sport::Rower,
            [
                ([83.46, 130.00], &[]),
                ([-18.33, -0.75], &[]),
                ([-27.92, -21.16], &[]),
                ([-28.15, 26.58], &[]),
                ([-28.80, -26.71], &[]),
            ],
        ),
        (
            Sport::Skierg,
            [
                ([9.92, 82.80], &[]),
                ([-3.07, -0.35], &[]),
                ([-7.44, -6.85], &[]),
                ([-19.87, 20.09], &[]),
                ([-9.40, -6.08], &[]),
            ],
        ),
        (
            Sport::Bike,
            [
                ([45.84, 89.12], &[]),
                ([-4.18, 6.34], &[]),
                ([-16.44, -3.00], &[]),
                ([20.37, 63.17], &[(0, 2000)]),
                ([-13.41, -9.04], &[]),
            ],
        ),
    ];
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn len(a: V3) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: V3) -> V3 {
    scale(a, 1.0 / len(a))
}
/// Every joint's world position and rotation.
fn world(athlete: &current::Athlete, locals: &[current::Local]) -> Vec<(V3, [f64; 4])> {
    fn place(
        index: usize,
        athlete: &current::Athlete,
        locals: &[current::Local],
        out: &mut Vec<Option<(V3, [f64; 4])>>,
    ) -> (V3, [f64; 4]) {
        if let Some(done) = out[index] {
            return done;
        }
        let value = match athlete.joints[index].parent {
            None => (locals[index].translation, locals[index].rotation),
            Some(parent) => {
                let (position, rotation) = place(parent, athlete, locals, out);
                (
                    add(position, rotate_vec(rotation, locals[index].translation)),
                    quat_mul(rotation, locals[index].rotation),
                )
            }
        };
        out[index] = Some(value);
        value
    }
    let mut out = vec![None; locals.len()];
    (0..locals.len())
        .map(|index| place(index, athlete, locals, &mut out))
        .collect()
}

const SIDES: [(f64, &str); 2] = [(-1.0, "Left"), (1.0, "Right")];

/// One arm and hand, read from the posed joints.
struct Arm {
    wrist: V3,
    /// World directions of the hand's axes.
    long: V3,
    thumbward: V3,
    palm_normal: V3,
    /// Out of the palm, from the joints alone: the normal of the plane
    /// through the wrist and the index and little-finger knuckles, on the
    /// side the fingers close toward.
    volar: V3,
    thumb: V3,
    thumb_tip: V3,
    index: V3,
    pinky: V3,
    index_tip: V3,
    pinky_tip: V3,
}

fn arm(athlete: &current::Athlete, placed: &[(V3, [f64; 4])], side: f64) -> Arm {
    let at = |joint: Joint| placed[current::joint(athlete, side, joint)];
    let (wrist, rotation) = at(Joint::Wrist);
    let hand = current::hand(athlete, side);
    // The rig's `Right` joints are at +X while it faces +Z with +Y up, so
    // in these right-handed coordinates its right hand has a left hand's
    // geometry. For that hand `pinky x index` (from the wrist) points out
    // of the palm; the other hand mirrors. `the_fingers_close_toward_the_
    // palm` holds this convention to the posed fingers.
    let volar = scale(
        unit(cross(
            sub(at(Joint::PinkyKnuckle).0, wrist),
            sub(at(Joint::IndexKnuckle).0, wrist),
        )),
        side,
    );
    Arm {
        volar,
        wrist,
        long: unit(rotate_vec(rotation, hand.long)),
        thumbward: unit(rotate_vec(rotation, hand.thumbward)),
        palm_normal: unit(rotate_vec(rotation, hand.palm_normal)),
        thumb: at(Joint::Thumb).0,
        thumb_tip: at(Joint::ThumbTip).0,
        index: at(Joint::IndexKnuckle).0,
        pinky: at(Joint::PinkyKnuckle).0,
        index_tip: at(Joint::IndexTip).0,
        pinky_tip: at(Joint::PinkyTip).0,
    }
}

/// `v`, in the rig's coordinates, in ISB right-arm coordinates for the arm
/// on `side`: X forward, Y up, Z to that arm's side. The rig faces +Z with
/// +Y up, so its `Left` joints (side −1) are at −X, on the body's right:
/// for that arm this is a turn about Y. The other arm is mirrored across
/// the sagittal plane, as the recommendation directs for a left arm.
fn isb(v: V3, side: f64) -> V3 {
    [v[2], v[1], side * v[0]]
}

/// The inverse of [`isb`].
fn from_isb(v: V3, side: f64) -> V3 {
    [side * v[2], v[1], v[0]]
}

/// `v` turned by the inverse of the unit quaternion `rotation`.
fn unrotate(rotation: [f64; 4], vector: V3) -> V3 {
    let [x, y, z, w] = rotation;
    rotate_vec([-x, -y, -z, w], vector)
}

/// The humerus frame's Z, in the upper arm's frame: the normal of the
/// plane of the rest arm, which is the hinge the elbow bends about. The
/// recommendation takes this normal at one posture too (its Note 1). The
/// forearm's and the hand's frames need no rest axis: the hand's comes
/// from its measured axes and the forearm's is built under the hand
/// (`SegmentFrame::forearm_under_hand`).
fn rest_hinge(athlete: &current::Athlete, side: f64) -> V3 {
    let placed = world(athlete, &current::rest(athlete));
    let at = |joint: Joint| placed[current::joint(athlete, side, joint)];
    let bent = hinge(
        isb(at(Joint::Shoulder).0, side),
        isb(at(Joint::Elbow).0, side),
        isb(at(Joint::Wrist).0, side),
    )
    .expect("the rest arm is bent");
    unrotate(at(Joint::Shoulder).1, from_isb(bent, side))
}

/// The shoulder is read only between this elevation and 180 degrees less
/// it (`joint_angles::SHOULDER_LEAST_ELEVATION`, 20 degrees, chosen).
const LEAST_ELEVATION: Radians = SHOULDER_LEAST_ELEVATION;

/// One arm's joint angles at one step, ISB convention.
#[derive(Clone, Copy)]
struct Angles {
    wrist: WristAngles,
    elbow: ElbowAngles,
    /// `None` within [`LEAST_ELEVATION`] of 0 or of 180 degrees.
    shoulder: Option<ShoulderAngles>,
}

/// The ISB angles of the arm on `side`, from the posed joints. Panics,
/// naming the step, where a frame is undefined: a comparison with NaN is
/// false, so an undefined angle would read as inside every range.
fn angles(
    athlete: &current::Athlete,
    rest_hinge: V3,
    placed: &[(V3, [f64; 4])],
    side: f64,
    at_step: &str,
) -> Angles {
    let at = |joint: Joint| placed[current::joint(athlete, side, joint)];
    let point = |joint: Joint| isb(at(joint).0, side);
    let carried = |joint: Joint, axis: V3| isb(rotate_vec(at(joint).1, axis), side);
    let undefined = |segment: &str| -> ! { panic!("{at_step}: the {segment} frame is undefined") };
    let thorax = SegmentFrame::thorax(
        point(Joint::Chest),
        point(Joint::Neck),
        point(Joint::Clavicle),
        point(Joint::ClavicleOther),
    )
    .unwrap_or_else(|| undefined("thorax"));
    let humerus = SegmentFrame::humerus(
        point(Joint::Shoulder),
        point(Joint::Elbow),
        carried(Joint::Shoulder, rest_hinge),
    )
    .unwrap_or_else(|| undefined("humerus"));
    let hand_axes = current::hand(athlete, side);
    let hand = SegmentFrame::hand(
        carried(Joint::Wrist, hand_axes.long),
        carried(Joint::Wrist, hand_axes.thumbward),
    )
    .unwrap_or_else(|| undefined("hand"));
    let forearm = SegmentFrame::forearm_under_hand(point(Joint::Elbow), point(Joint::Wrist), &hand)
        .unwrap_or_else(|| undefined("forearm"));
    Angles {
        wrist: wrist(&forearm, &hand),
        elbow: elbow(&humerus, &forearm),
        shoulder: humerothoracic(&thorax, &humerus, LEAST_ELEVATION),
    }
}

/// 1e-9 rad (6e-8 degrees) is rounding, not a tolerance: an angle the
/// solver holds at a range's end may read a rounding past it.
fn outside(range: RangeOfMotion, angle: Radians) -> bool {
    const ROUNDING: f64 = 1e-9;
    range.excess(angle) > ROUNDING
}

const SPORTS: [Sport; 3] = [Sport::Rower, Sport::Skierg, Sport::Bike];

/// Both arms' angles (left, right) at every step of the dense sweep.
fn sweep(rig: &current::Rig, sport: Sport) -> Vec<[Angles; 2]> {
    let hinges = SIDES.map(|(side, _)| rest_hinge(&rig.athlete, side));
    (0..=2000u32)
        .map(|step| {
            let posed = current::step(rig, sport, f64::from(step));
            let placed = world(&rig.athlete, &posed.locals);
            [0, 1].map(|index| {
                let (side, name) = SIDES[index];
                let at_step = format!("{sport:?} step {step} {name}");
                angles(&rig.athlete, hinges[index], &placed, side, &at_step)
            })
        })
        .collect()
}

/// The steps, as inclusive ranges, at which `failed` holds for either arm.
fn steps_where(samples: &[[Angles; 2]], failed: impl Fn(&Angles) -> bool) -> Vec<(u32, u32)> {
    let steps = samples
        .iter()
        .zip(0u32..)
        .filter(|(both, _)| both.iter().any(&failed))
        .map(|(_, step)| step)
        .collect();
    step_ranges(steps)
}

/// The least and the most of `value` over both arms and every step where
/// it is read, degrees.
fn extent(samples: &[[Angles; 2]], value: impl Fn(&Angles) -> Option<Radians>) -> [f64; 2] {
    samples
        .iter()
        .flatten()
        .filter_map(value)
        .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], angle| {
            [low.min(angle.degrees()), high.max(angle.degrees())]
        })
}

/// The largest flexion, extension, radial and ulnar deviation over the
/// dense sweep, degrees, and the steps with either wrist outside the range.
struct WristSweep {
    worst: [f64; 4],
    /// The step of each worst angle.
    at: [u32; 4],
    outside: usize,
}

fn wrist_sweep(samples: &[[Angles; 2]]) -> WristSweep {
    let mut worst = [0.0f64; 4];
    let mut at = [0u32; 4];
    let mut count = 0;
    for (both, step) in samples.iter().zip(0u32..) {
        let mut out = false;
        for angles in both {
            let WristAngles {
                flexion,
                ulnar_deviation,
                ..
            } = angles.wrist;
            let signed = [flexion.0, -flexion.0, -ulnar_deviation.0, ulnar_deviation.0];
            for (index, angle) in signed.into_iter().enumerate() {
                let degrees = angle.to_degrees();
                if degrees > worst[index] {
                    worst[index] = degrees;
                    at[index] = step;
                }
            }
            out |= outside(WRIST_FLEXION, flexion) || outside(WRIST_DEVIATION, ulnar_deviation);
        }
        count += usize::from(out);
    }
    WristSweep {
        worst,
        at,
        outside: count,
    }
}

/// The published wrist range as the four amounts of [`WristSweep::worst`]:
/// flexion, extension, radial and ulnar deviation, degrees.
fn wrist_norm() -> [f64; 4] {
    [
        WRIST_FLEXION.most.degrees(),
        -WRIST_FLEXION.least.degrees(),
        -WRIST_DEVIATION.least.degrees(),
        WRIST_DEVIATION.most.degrees(),
    ]
}

/// The wrist guard: each wrist against its published range of motion
/// (`joint_angles::WRIST_FLEXION`, `WRIST_DEVIATION`) at every step of the
/// dense sweep, in every sport, in the ISB convention.
///
/// The figures in `current::WRISTS` are the athlete's own, recorded to a
/// tenth of a degree and four steps. A figure past the range is a known
/// defect, not an accepted one. Each is tight, so a change in either
/// direction fails here and has to be looked at.
#[test]
fn wrists_against_the_normal_range_over_the_dense_sweep() {
    let rig = current::rig();
    let norm = wrist_norm();
    for (sport, expected, expected_outside) in current::WRISTS {
        let WristSweep { worst, outside, .. } = wrist_sweep(&sweep(&rig, sport));
        for index in 0..4 {
            assert!(
                (worst[index] - expected[index]).abs() < 0.1,
                "{sport:?}: {worst:?} against the recorded {expected:?}"
            );
        }
        assert!(
            outside.abs_diff(expected_outside) <= 4,
            "{sport:?}: {outside} steps outside, recorded {expected_outside}"
        );
        // A sport recorded inside the range is inside it on every step.
        assert!(expected_outside > 0 || outside == 0, "{sport:?}: {outside}");
        let within = (0..4).all(|index| expected[index] <= norm[index]);
        assert_eq!(
            within,
            expected_outside == 0,
            "{sport:?}: the record contradicts itself"
        );
    }
}

/// Whether the recorded `extent` and `outside` ranges match the measured
/// ones: each extreme to a tenth of a degree, each range's ends to four
/// steps, so a range cannot move while its length stays.
fn as_recorded(found: ([f64; 2], &[(u32, u32)]), recorded: ([f64; 2], &[(u32, u32)])) -> bool {
    let (extent, ranges) = found;
    let (recorded_extent, recorded_ranges) = recorded;
    (0..2).all(|index| (extent[index] - recorded_extent[index]).abs() < 0.1)
        && ranges.len() == recorded_ranges.len()
        && ranges.iter().zip(recorded_ranges).all(|(range, record)| {
            range.0.abs_diff(record.0) <= 4 && range.1.abs_diff(record.1) <= 4
        })
}

/// Each forearm's pronation (the ISB elbow's third angle) against the
/// range (`joint_angles::FOREARM_PRONATION`, 2 to 182 degrees
/// from full supination), at every step in every sport. The least and the
/// most, and the steps outside, are the athlete's own record
/// (`current::FOREARMS`); a step outside is a known defect.
#[test]
fn forearm_pronation_against_the_normal_range() {
    let rig = current::rig();
    for (sport, recorded_extent, recorded_outside) in current::FOREARMS {
        let samples = sweep(&rig, sport);
        let found = extent(&samples, |angles| Some(angles.elbow.pronation));
        let out = steps_where(&samples, |angles| {
            outside(FOREARM_PRONATION, angles.elbow.pronation)
        });
        assert!(
            as_recorded((found, &out), (recorded_extent, recorded_outside)),
            "{sport:?}: pronation {found:?}, outside at {}; recorded {recorded_extent:?}, {}",
            listed(&out),
            listed(recorded_outside)
        );
    }
}

/// Each shoulder's axial rotation (the third angle of the ISB humerus
/// relative to the thorax, internal positive) against the published range
/// (`joint_angles::SHOULDER_AXIAL_ROTATION`), at every step in every sport
/// where the arm's elevation lets it be read ([`LEAST_ELEVATION`]). The
/// least, the most, the steps outside and the count of arm-steps not read
/// are the athlete's own record (`current::SHOULDERS`), the count exactly.
#[test]
fn shoulder_axial_rotation_against_the_normal_range() {
    let rig = current::rig();
    for (sport, recorded_extent, recorded_outside, recorded_unread) in current::SHOULDERS {
        let samples = sweep(&rig, sport);
        let unread = samples
            .iter()
            .flatten()
            .filter(|angles| angles.shoulder.is_none())
            .count();
        assert_eq!(unread, recorded_unread, "{sport:?}: arm-steps not read");
        let found = extent(&samples, |angles| {
            angles.shoulder.map(|shoulder| shoulder.axial_rotation)
        });
        let out = steps_where(&samples, |angles| {
            angles
                .shoulder
                .is_some_and(|shoulder| outside(SHOULDER_AXIAL_ROTATION, shoulder.axial_rotation))
        });
        assert!(
            as_recorded((found, &out), (recorded_extent, recorded_outside)),
            "{sport:?}: axial rotation {found:?}, outside at {}; recorded {recorded_extent:?}, {}",
            listed(&out),
            listed(recorded_outside)
        );
    }
}

/// The elbow is a hinge: read in the ISB convention it has no carrying
/// angle, and its flexion stays inside the published range
/// (`joint_angles::ELBOW_FLEXION`), at every step in every sport. The
/// carrying angle's least and most and the steps with the flexion outside
/// are the athlete's own record (`current::ELBOWS`). A sport recorded at
/// no carrying angle is held to 1e-6 rad, rounding through the joint
/// chain; any other figure is a known defect.
#[test]
fn the_elbow_bends_as_a_hinge_inside_its_range() {
    let rig = current::rig();
    for (sport, recorded_carrying, recorded_outside) in current::ELBOWS {
        let samples = sweep(&rig, sport);
        let carrying = extent(&samples, |angles| Some(angles.elbow.carrying));
        let out = steps_where(&samples, |angles| {
            outside(ELBOW_FLEXION, angles.elbow.flexion)
        });
        assert!(
            as_recorded((carrying, &out), (recorded_carrying, recorded_outside)),
            "{sport:?}: carrying angle {carrying:?} degrees, flexion outside at {}; recorded {recorded_carrying:?}, {}",
            listed(&out),
            listed(recorded_outside)
        );
        if recorded_carrying == [0.0, 0.0] {
            assert!(
                carrying
                    .iter()
                    .all(|degrees| degrees.to_radians().abs() < 1e-6),
                "{sport:?}: carrying angle {carrying:?} degrees"
            );
        }
    }
}

/// The palm's side, as the checks read it from the knuckles (`Arm::volar`),
/// is the side the fingers close toward: in a closed grip each finger's
/// last joint is in front of the palm's plane, and the hand's own palm
/// normal agrees. This holds the left/right convention the orientation
/// checks rest on.
#[test]
fn the_fingers_close_toward_the_palm() {
    let rig = current::rig();
    for (sport, at) in [
        (Sport::Rower, 0.0),
        (Sport::Skierg, 0.0),
        (Sport::Bike, 0.0),
    ] {
        let posed = current::step(&rig, sport, at);
        let placed = world(&rig.athlete, &posed.locals);
        for (side, name) in SIDES {
            let arm = arm(&rig.athlete, &placed, side);
            for (tip, knuckle) in [(arm.index_tip, arm.index), (arm.pinky_tip, arm.pinky)] {
                let curl = dot(sub(tip, knuckle), arm.volar);
                assert!(curl > 0.002, "{sport:?} {name}: {curl}");
            }
            let agree = dot(arm.volar, arm.palm_normal);
            assert!(agree > 0.9, "{sport:?} {name}: {agree}");
            // The ISB hand frame's X is volar too, after the mirror.
            let hand = SegmentFrame::hand(isb(arm.long, side), isb(arm.thumbward, side))
                .expect("the hand frame");
            let volar = dot(hand.x, isb(arm.volar, side));
            assert!(volar > 0.9, "{sport:?} {name}: ISB X . volar {volar}");
        }
    }
}

/// One SkiErg hand at one step, measured against its pole.
struct OnPole {
    step: u32,
    side: &'static str,
    /// Cosine between the hand's thumbward axis and the pole's upward
    /// direction, and how far the thumb's base is above the little
    /// finger's knuckle along the pole, metres.
    thumb_up: (f64, f64),
    /// Cosine between the thumb itself, from its base to its last joint,
    /// and the pole's upward direction.
    thumb_bone: f64,
    /// Cosine between the hand's long axis (wrist toward the fingers) and
    /// the pole's upward direction: 0 with the pole square across the palm.
    long_up: f64,
    /// How far the little finger is below the index finger along the pole,
    /// metres: at the knuckles and at the last joints.
    pinky_below: (f64, f64),
    /// How far the pole's axis is in front of the palm, metres: its
    /// distance from the plane through the wrist and the index and
    /// little-finger knuckles, on the palm's side, at the palm's centre.
    palm_to_shaft: f64,
}

impl OnPole {
    /// The first measurement that is not a number, by name. A comparison
    /// with NaN is false, so such a measurement (a zero-length bone gives
    /// one) would pass every check below; [`ski_sweep`] refuses it.
    fn undefined(&self) -> Option<&'static str> {
        [
            ("thumbward . up", self.thumb_up.0),
            ("thumb base above the little finger", self.thumb_up.1),
            ("thumb . up", self.thumb_bone),
            ("long axis . up", self.long_up),
            ("little finger below, knuckles", self.pinky_below.0),
            ("little finger below, last joints", self.pinky_below.1),
            ("pole in front of the palm", self.palm_to_shaft),
        ]
        .into_iter()
        .find(|(_, value)| !value.is_finite())
        .map(|(name, _)| name)
    }
}

fn ski_sweep(rig: &current::Rig) -> Vec<OnPole> {
    let mut out = Vec::new();
    for step in 0..=2000u32 {
        let posed = current::step(rig, Sport::Skierg, f64::from(step));
        let placed = world(&rig.athlete, &posed.locals);
        let poles = posed.poles.expect("SkiErg poles");
        for (index, (side, name)) in SIDES.into_iter().enumerate() {
            let arm = arm(&rig.athlete, &placed, side);
            let (up, on_axis) = poles[index];
            let up = unit(up);
            let palm_centre = scale(add(add(arm.wrist, arm.index), arm.pinky), 1.0 / 3.0);
            let from_axis = sub(palm_centre, on_axis);
            let nearest = add(on_axis, scale(up, dot(from_axis, up)));
            let sample = OnPole {
                step,
                side: name,
                thumb_up: (dot(arm.thumbward, up), dot(sub(arm.thumb, arm.pinky), up)),
                thumb_bone: dot(unit(sub(arm.thumb_tip, arm.thumb)), up),
                long_up: dot(arm.long, up),
                pinky_below: (
                    dot(sub(arm.index, arm.pinky), up),
                    dot(sub(arm.index_tip, arm.pinky_tip), up),
                ),
                palm_to_shaft: dot(arm.volar, sub(nearest, palm_centre)),
            };
            if let Some(measurement) = sample.undefined() {
                panic!("step {step} {name}: {measurement} is undefined");
            }
            out.push(sample);
        }
    }
    out
}

/// The steps, as inclusive ranges, at which `failed` holds for either hand.
fn failing_ranges(samples: &[OnPole], failed: impl Fn(&OnPole) -> bool) -> Vec<(u32, u32)> {
    let steps = samples
        .iter()
        .filter(|s| failed(s))
        .map(|s| s.step)
        .collect();
    step_ranges(steps)
}

/// Ascending steps, repeats allowed, as inclusive ranges.
fn step_ranges(mut steps: Vec<u32>) -> Vec<(u32, u32)> {
    steps.dedup();
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for step in steps {
        match ranges.last_mut() {
            Some((_, end)) if *end + 1 == step => *end = step,
            _ => ranges.push((step, step)),
        }
    }
    ranges
}

/// Those ranges as text: how many steps, and which.
fn listed(ranges: &[(u32, u32)]) -> String {
    let total: u32 = ranges.iter().map(|(a, b)| b - a + 1).sum();
    let list: Vec<String> = ranges
        .iter()
        .map(|(a, b)| {
            if a == b {
                a.to_string()
            } else {
                format!("{a}-{b}")
            }
        })
        .collect();
    format!("{total} of 2001 steps: {}", list.join(", "))
}

fn failing(samples: &[OnPole], failed: impl Fn(&OnPole) -> bool) -> String {
    listed(&failing_ranges(samples, failed))
}

/// A comparison with NaN is false, so a measurement that is not a number
/// would pass a check that asks whether it is at or below zero. The sweep
/// refuses such a sample by the measurement's name.
#[test]
fn an_undefined_measurement_is_refused_not_passed() {
    let measured = OnPole {
        step: 0,
        side: "Left",
        thumb_up: (1.0, 0.06),
        thumb_bone: 0.5,
        long_up: 0.0,
        pinky_below: (0.06, 0.09),
        palm_to_shaft: 0.004,
    };
    assert_eq!(measured.undefined(), None);
    // A thumb whose base and last joint coincide has no direction.
    let no_thumb = OnPole {
        thumb_bone: f64::NAN,
        ..measured
    };
    assert_eq!(no_thumb.undefined(), Some("thumb . up"));
    assert!(!thumb_down(&no_thumb));
    let no_palm = OnPole {
        palm_to_shaft: f64::NAN,
        ..measured
    };
    assert_eq!(no_palm.undefined(), Some("pole in front of the palm"));
    // The hole it closes: the check's own comparison does not see it.
    assert!(no_palm.palm_to_shaft.partial_cmp(&0.0).is_none());
    // The ranges' own check does see it: a reading that is not a number is
    // outside every range. `angles` refuses an undefined frame before that.
    let nan = Radians(f64::NAN);
    assert!(outside(WRIST_FLEXION, nan));
}

/// On a ski pole the thumb is toward the top of the grip. The hand's
/// thumbward axis points up the pole, the thumb's base is above the little
/// finger's knuckle along it, and the thumb itself points up it, at every
/// step and in both hands.
#[test]
fn the_skierg_thumb_is_toward_the_top_of_the_pole() {
    let samples = ski_sweep(&current::rig());
    let failed = failing(&samples, thumb_down);
    assert!(
        failed.starts_with("0 of"),
        "thumb toward the tip at {failed}"
    );
}

/// The shaft leaves the fist on the little-finger side: the little finger
/// is below the index finger along the pole, at the knuckles and at the
/// last joints, at every step and in both hands.
#[test]
fn the_skierg_little_finger_is_on_the_tip_side_of_the_fist() {
    let samples = ski_sweep(&current::rig());
    let failed = failing(&samples, |s| {
        s.pinky_below.0 <= 0.0 || s.pinky_below.1 <= 0.0
    });
    assert!(
        failed.starts_with("0 of"),
        "little finger above the index finger at {failed}"
    );
}

/// The palm faces the shaft: the pole's axis is in front of the palm, on
/// the side the fingers close toward, at every step and in both hands.
#[test]
fn the_skierg_palm_faces_the_shaft() {
    let samples = ski_sweep(&current::rig());
    let failed = failing(&samples, |s| s.palm_to_shaft <= 0.0);
    assert!(
        failed.starts_with("0 of"),
        "palm away from the shaft at {failed}"
    );
}

fn thumb_down(sample: &OnPole) -> bool {
    sample.thumb_up.0 <= 0.0 || sample.thumb_up.1 <= 0.0 || sample.thumb_bone <= 0.0
}

/// The shaft runs along the fingers or the wrist: it is nearer the hand's
/// long axis than the line across the palm, so it does not leave the hand
/// on the little-finger side.
fn shaft_along_the_hand(sample: &OnPole) -> bool {
    sample.thumb_up.0 <= sample.long_up.abs()
}

/// The shaft leaves the hand on the little-finger side, not along the
/// fingers and not along the wrist: the pole is nearer the line across the
/// palm than the hand's long axis, at every step and in both hands.
#[test]
fn the_skierg_shaft_leaves_the_hand_on_the_little_finger_side() {
    let samples = ski_sweep(&current::rig());
    let failed = failing(&samples, shaft_along_the_hand);
    assert!(
        failed.starts_with("0 of"),
        "shaft along the fingers or the wrist at {failed}"
    );
}

/// The measurements behind the checks above, for a report:
/// `cargo test -p rowplay-viewmodel --test athlete_checks print_ -- --ignored --nocapture`.
#[test]
#[ignore = "prints the measurements; run it for a report"]
fn print_the_measurements() {
    let rig = current::rig();
    for sport in SPORTS {
        let samples = sweep(&rig, sport);
        let WristSweep {
            worst,
            at,
            outside: count,
        } = wrist_sweep(&samples);
        println!(
            "wrist {sport:?}: flexion {:.4} (step {}) extension {:.4} (step {}) radial {:.4} (step {}) ulnar {:.4} (step {}), {count} steps outside",
            worst[0], at[0], worst[1], at[1], worst[2], at[2], worst[3], at[3]
        );
        println!(
            "wrist {sport:?}: its own rotation {:?} degrees (zero by construction)",
            extent(&samples, |angles| Some(angles.wrist.pronation))
        );
        let pronation = steps_where(&samples, |angles| {
            outside(FOREARM_PRONATION, angles.elbow.pronation)
        });
        println!(
            "forearm {sport:?}: pronation {:.4?} degrees, outside at {}",
            extent(&samples, |angles| Some(angles.elbow.pronation)),
            listed(&pronation)
        );
        println!(
            "elbow {sport:?}: flexion {:.4?}, carrying {:?} degrees, flexion outside at {}",
            extent(&samples, |angles| Some(angles.elbow.flexion)),
            extent(&samples, |angles| Some(angles.elbow.carrying)),
            listed(&steps_where(&samples, |angles| outside(
                ELBOW_FLEXION,
                angles.elbow.flexion
            )))
        );
        let unread = samples
            .iter()
            .flatten()
            .filter(|angles| angles.shoulder.is_none())
            .count();
        let rotation = steps_where(&samples, |angles| {
            angles
                .shoulder
                .is_some_and(|shoulder| outside(SHOULDER_AXIAL_ROTATION, shoulder.axial_rotation))
        });
        println!(
            "shoulder {sport:?}: elevation {:.4?}, plane {:.4?}, axial rotation {:.4?} degrees, outside at {}, {unread} arm-steps not read",
            extent(&samples, |angles| angles.shoulder.map(|s| s.elevation)),
            extent(&samples, |angles| angles
                .shoulder
                .map(|s| s.plane_of_elevation)),
            extent(&samples, |angles| angles.shoulder.map(|s| s.axial_rotation)),
            listed(&rotation)
        );
    }
    let samples = ski_sweep(&rig);
    let range = |value: &dyn Fn(&OnPole) -> f64| {
        samples
            .iter()
            .map(value)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
                (low.min(v), high.max(v))
            })
    };
    println!("thumbward . up: {:?}", range(&|s| s.thumb_up.0));
    println!(
        "thumb base above pinky knuckle, m: {:?}",
        range(&|s| s.thumb_up.1)
    );
    println!(
        "index above pinky, knuckles, m: {:?}",
        range(&|s| s.pinky_below.0)
    );
    println!(
        "index above pinky, last joints, m: {:?}",
        range(&|s| s.pinky_below.1)
    );
    println!(
        "pole axis in front of the palm, m: {:?}",
        range(&|s| s.palm_to_shaft)
    );
    println!("thumb toward the tip: {}", failing(&samples, thumb_down));
    println!("thumb . up: {:?}", range(&|s| s.thumb_bone));
    println!("long axis . up: {:?}", range(&|s| s.long_up));
    println!(
        "shaft along the fingers or the wrist: {}",
        failing(&samples, shaft_along_the_hand)
    );
    println!(
        "little finger above: {}",
        failing(&samples, |s| s.pinky_below.0 <= 0.0
            || s.pinky_below.1 <= 0.0)
    );
    println!(
        "palm away: {}",
        failing(&samples, |s| s.palm_to_shaft <= 0.0)
    );
    for step in [0u32, 300, 540, 1100, 1900] {
        for s in samples.iter().filter(|s| s.step == step) {
            println!(
                "step {step} {}: thumb.up {:.3} ({:.1} mm), pinky below {:.1}/{:.1} mm, shaft {:.1} mm in front of the palm",
                s.side,
                s.thumb_up.0,
                s.thumb_up.1 * 1000.0,
                s.pinky_below.0 * 1000.0,
                s.pinky_below.1 * 1000.0,
                s.palm_to_shaft * 1000.0,
            );
        }
    }
}

/// The SkiErg's reference strokes, blended by the stroke's distance
/// (`stroke_clip::StrokeClips::blend`), swept every 0.1 m over the glides
/// they cover and at distances outside it, 2,000 steps a stroke.
///
/// Outside the covered glides the blend is the nearest clip's, and only
/// the tip's slip on the snow changes: the distances chosen there are the
/// SkiErg demo workouts' shortest strokes (2.2 m in workout 1008, 3.9 m in
/// 1015) and one each side of the covered glides.
mod skierg_stroke {
    use super::{
        Angles, ELBOW_FLEXION, FOREARM_PRONATION, SHOULDER_AXIAL_ROTATION, SIDES, V3,
        WRIST_DEVIATION, WRIST_FLEXION, angles, current, outside, rest_hinge, world,
    };
    use current::Contact;
    use rowplay_core::replay::joint_angles::ELBOW_CARRYING_ANGLE;
    use rowplay_viewmodel::replay::pose::geometry;
    use std::sync::OnceLock;

    pub const STEPS: u32 = 2000;
    const OUTSIDE: [f64; 4] = [2.2, 3.9, 5.0, 12.0];

    /// One step of one glide's sweep.
    pub struct Sample {
        pub angles: [Angles; 2],
        /// Every joint's world rotation.
        pub rotations: Vec<[f64; 4]>,
        pub contact: [Contact; 2],
        pub tips: [V3; 2],
        pub slip: f64,
        /// The pole's turn across each hand (left, right), radians.
        pub turns: [f64; 2],
        /// The pole's pivot in each hand as posed (left, right), radians.
        pub pivots: [f64; 2],
    }

    pub struct Glide {
        pub meters: f64,
        pub samples: Vec<Sample>,
    }

    /// The reference strokes' glides, least and most.
    pub fn covered() -> [f64; 2] {
        let glides = current::stroke_glides(&rig().0);
        [glides[0], glides[glides.len() - 1]]
    }

    fn rig() -> &'static (current::Rig, [V3; 2]) {
        static RIG: OnceLock<(current::Rig, [V3; 2])> = OnceLock::new();
        RIG.get_or_init(|| {
            let rig = current::rig();
            let hinges = SIDES.map(|(side, _)| rest_hinge(&rig.athlete, side));
            (rig, hinges)
        })
    }

    /// One step of the 2000-step cycle at `meters` a stroke.
    pub fn sample(meters: f64, step: u32) -> Sample {
        let (rig, hinges) = rig();
        let posed = current::stroke_step(rig, meters, f64::from(step));
        let placed = world(&rig.athlete, &posed.locals);
        Sample {
            angles: [0, 1].map(|index| {
                let (side, name) = SIDES[index];
                let at = format!("SkiErg {meters} m step {step} {name}");
                angles(&rig.athlete, hinges[index], &placed, side, &at)
            }),
            rotations: placed.iter().map(|(_, rotation)| *rotation).collect(),
            contact: posed.contact,
            tips: posed.tips,
            slip: posed.slip,
            turns: posed.turns,
            pivots: posed.pivots,
        }
    }

    /// The sweep, once per test binary.
    pub fn glides() -> &'static [Glide] {
        static SWEEP: OnceLock<Vec<Glide>> = OnceLock::new();
        SWEEP.get_or_init(|| {
            let [least, most] = covered();
            // Tenths of a metre, as integers: 57..=94 for 5.7 to 9.4 m.
            let tenths = |metres: f64| (metres * 10.0).round() as i32;
            let inside = (tenths(least)..=tenths(most)).map(|tenth| f64::from(tenth) / 10.0);
            inside
                .chain(OUTSIDE)
                .map(|meters| Glide {
                    meters,
                    samples: (0..STEPS).map(|step| sample(meters, step)).collect(),
                })
                .collect()
        })
    }

    /// The angle between two unit quaternions' rotations, radians.
    pub fn turned(a: [f64; 4], b: [f64; 4]) -> f64 {
        let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
        2.0 * dot.abs().min(1.0).acos()
    }

    /// The snow's height, and the 0.1 mm a tip may read below it out of
    /// contact: the check's numerical tolerance, not an allowance
    /// (`tools/blender/skierg_stroke.py`'s `SNOW_TOLERANCE`).
    pub const SNOW: f64 = geometry::SKI_CONTACT_Y;
    pub const SNOW_TOLERANCE: f64 = 1e-4;

    /// The ranges every arm-step is held to, ISB: the elbow's sideways
    /// bend within the carrying angle's upper end, as the arm solver
    /// bounds it.
    pub fn outside_a_range(angles: &Angles) -> Option<&'static str> {
        let carrying = ELBOW_CARRYING_ANGLE.most.0;
        if outside(ELBOW_FLEXION, angles.elbow.flexion) {
            Some("elbow flexion")
        } else if angles.elbow.carrying.0.abs() > carrying + 1e-9 {
            Some("elbow carrying")
        } else if outside(FOREARM_PRONATION, angles.elbow.pronation) {
            Some("forearm pronation")
        } else if outside(WRIST_FLEXION, angles.wrist.flexion) {
            Some("wrist flexion")
        } else if outside(WRIST_DEVIATION, angles.wrist.ulnar_deviation) {
            Some("wrist deviation")
        } else if angles
            .shoulder
            .is_some_and(|shoulder| outside(SHOULDER_AXIAL_ROTATION, shoulder.axial_rotation))
        {
            Some("shoulder axial rotation")
        } else {
            None
        }
    }
}

/// At every glide, both arms hold their poles through the whole poling
/// phase and let go of nothing: no step in contact is infeasible, and the
/// contact phase is the same steps at every glide.
#[test]
fn the_skierg_arms_hold_their_poles_at_every_glide() {
    let glides = skierg_stroke::glides();
    let contact = |glide: &skierg_stroke::Glide| -> Vec<[bool; 2]> {
        glide
            .samples
            .iter()
            .map(|sample| {
                sample
                    .contact
                    .clone()
                    .map(|arm| arm != current::Contact::Free)
            })
            .collect()
    };
    let phase = contact(&glides[0]);
    assert!(
        phase.iter().any(|arms| arms == &[true, true]),
        "no step in contact"
    );
    for glide in glides {
        for (step, sample) in glide.samples.iter().enumerate() {
            for (arm, (_, name)) in sample.contact.iter().zip(SIDES) {
                assert!(
                    !matches!(arm, current::Contact::Infeasible(_)),
                    "{} m step {step}: the {name} arm is {arm:?}",
                    glide.meters
                );
            }
        }
        assert_eq!(
            contact(glide),
            phase,
            "{} m: the contact phase moved",
            glide.meters
        );
    }
}

/// Inside the covered glides a planted tip stays where it was planted on
/// the snow; outside them it slips by the stroke's travel the clips do not
/// cover. Hand arithmetic for the largest slip, at pole-off (step 532 of
/// 2000, cycle position 0.266): (5.7 − 2.2) × 0.266 = 0.931 m at 2.2 m a
/// stroke, (12.0 − 9.4) × 0.266 = 0.6916 m at 12 m. Out of contact no tip
/// is below the snow beyond the check's 0.1 mm tolerance.
#[test]
fn a_planted_tip_slips_only_outside_the_covered_glides() {
    let [least, most] = skierg_stroke::covered();
    for glide in skierg_stroke::glides() {
        let expected = if glide.meters < least {
            (least - glide.meters) * 0.266
        } else if glide.meters > most {
            (glide.meters - most) * 0.266
        } else {
            0.0
        };
        let largest = glide
            .samples
            .iter()
            .map(|sample| sample.slip.abs())
            .fold(0.0, f64::max);
        assert!(
            (largest - expected).abs() < 1e-9,
            "{} m: the tip slips {largest:.6} m, expected {expected:.6} m",
            glide.meters
        );
        let mut planted_at: [Option<V3>; 2] = [None; 2];
        for (step, sample) in glide.samples.iter().enumerate() {
            for (index, planted) in planted_at.iter_mut().enumerate() {
                let tip = sample.tips[index];
                if sample.contact[index] == current::Contact::Free {
                    assert!(
                        tip[1] >= skierg_stroke::SNOW - skierg_stroke::SNOW_TOLERANCE,
                        "{} m step {step}: a free tip is {:.4} mm below the snow",
                        glide.meters,
                        (skierg_stroke::SNOW - tip[1]) * 1e3
                    );
                    continue;
                }
                assert!(
                    (tip[1] - skierg_stroke::SNOW).abs() < 1e-9,
                    "{} m step {step}: a planted tip is off the snow",
                    glide.meters
                );
                let plant = *planted.get_or_insert(tip);
                assert!(
                    (tip[0] - plant[0]).abs() < 1e-9,
                    "{} m step {step}: a planted tip moved sideways",
                    glide.meters
                );
                // The rig travels the stroke's distance a cycle toward +Z:
                // the tip's own move back plus that travel is what it
                // slides on the snow, nothing inside the covered glides.
                let position = step as f64 / f64::from(skierg_stroke::STEPS);
                let travel = glide.meters * position;
                let slid = tip[2] - plant[2] + travel;
                let slips = (glide.meters - glide.meters.clamp(least, most)) * position;
                assert!(
                    (slid - slips).abs() < 1e-9,
                    "{} m step {step}: the planted tip slides {slid:.9} m, expected {slips:.9} m",
                    glide.meters
                );
            }
        }
    }
}

/// A timeline of splits has no strokes to measure: its cycles are keyed by
/// the split's distance over its cycles, so a planted tip does not slip
/// where that distance is inside the covered glides.
#[test]
fn a_split_only_timeline_plants_without_slipping() {
    use rowplay_core::models::{Sport, Stroke};
    use rowplay_core::replay::stroke_model::build_stroke_timeline;
    let split = |t: f64, d: f64| Stroke {
        t,
        d,
        pace: 120.0,
        spm: 30.0,
        hr: None,
        watts: 200.0,
        raw_t: None,
        raw_d: None,
    };
    // 30 cycles of 2 s a split: 255 m, 8.5 m a cycle, then 195 m, 6.5 m.
    let timeline = build_stroke_timeline(
        &[split(60.0, 255.0), split(120.0, 450.0)],
        Sport::Skierg,
        false,
    );
    let rig = current::rig();
    // Poling is the first 0.2662 of a cycle, 0.53 s of 2 s; the samples
    // stay off the cycle's own bounds.
    for cycle in [0.0, 29.0, 30.0, 59.0] {
        for tenth in 0..5 {
            let t = 2.0 * cycle + 0.05 + f64::from(tenth) / 10.0;
            let posed = current::timeline_step(&rig, &timeline, t);
            assert!(
                posed.contact.contains(&current::Contact::Planted),
                "{t}: {:?}",
                posed.contact
            );
            assert!(posed.slip.abs() < 1e-9, "{t}: the tip slips {}", posed.slip);
        }
    }
}

/// Test D on the blend: no joint turns more than 4.9 degrees between two
/// steps at any glide, the cycle's wrap included. The bound sits just above
/// the worst step measured, 4.885 degrees: the right upper arm at pole-off,
/// where the arm leaves the planted tip for the free pole (7.2 m a stroke).
/// It holds that jump where it is.
#[test]
fn nothing_turns_far_between_steps_at_any_glide() {
    const BOUND: f64 = 4.9;
    let glides = skierg_stroke::glides();
    let largest = |a: &[[f64; 4]], b: &[[f64; 4]]| {
        a.iter()
            .zip(b)
            .map(|(x, y)| skierg_stroke::turned(*x, *y).to_degrees())
            .enumerate()
            .fold((0.0, 0), |most, (joint, turned)| {
                if turned > most.0 {
                    (turned, joint)
                } else {
                    most
                }
            })
    };
    for glide in glides {
        let samples = &glide.samples;
        for step in 0..samples.len() {
            let next = &samples[(step + 1) % samples.len()];
            let (turned, joint) = largest(&samples[step].rotations, &next.rotations);
            assert!(
                turned <= BOUND,
                "{} m step {step}: joint {joint} turned {turned:.3} degrees",
                glide.meters
            );
        }
    }
}

/// Test D where the distance changes between two strokes: the blend key
/// eases toward the next stroke's distance through the recovery, so no
/// joint turns more than 1.23 degrees between two steps across the change,
/// just above the worst measured, 1.222.
/// Each pair is two strokes of 2 s, 2,000 steps each, between the covered
/// glides' ends (9.4 m to 5.7 m is the largest change inside them) and
/// past them (the demo workouts' shortest stroke, 2.2 m, and 12 m).
#[test]
fn nothing_turns_far_where_the_distance_changes_between_strokes() {
    const BOUND: f64 = 1.23;
    let [least, most] = skierg_stroke::covered();
    let rig = current::rig();
    let ends = [2.2, least, most, 12.0];
    for from in ends {
        for to in ends {
            if from == to {
                continue;
            }
            let timeline = build_stroke_timeline(
                &[
                    Stroke {
                        t: 2.0,
                        d: from,
                        pace: 120.0,
                        spm: 30.0,
                        hr: None,
                        watts: 200.0,
                        raw_t: None,
                        raw_d: None,
                    },
                    Stroke {
                        t: 4.0,
                        d: from + to,
                        pace: 120.0,
                        spm: 30.0,
                        hr: None,
                        watts: 200.0,
                        raw_t: None,
                        raw_d: None,
                    },
                ],
                Sport::Skierg,
                true,
            );
            let mut previous: Option<Vec<[f64; 4]>> = None;
            for step in 0..4000u32 {
                let t = f64::from(step) / 1000.0;
                let posed = current::timeline_step(&rig, &timeline, t);
                for (arm, (_, name)) in posed.contact.iter().zip(SIDES) {
                    assert!(
                        !matches!(arm, current::Contact::Infeasible(_)),
                        "{from} m to {to} m, {t} s: the {name} arm is {arm:?}"
                    );
                }
                let rotations: Vec<[f64; 4]> = world(&rig.athlete, &posed.locals)
                    .into_iter()
                    .map(|(_, rotation)| rotation)
                    .collect();
                if let Some(before) = previous {
                    for (joint, (a, b)) in before.iter().zip(&rotations).enumerate() {
                        let turned = skierg_stroke::turned(*a, *b).to_degrees();
                        assert!(
                            turned <= BOUND,
                            "{from} m to {to} m, {t} s: joint {joint} turned {turned:.3} degrees"
                        );
                    }
                }
                previous = Some(rotations);
            }
        }
    }
}

/// Every arm-step of the blend, at every glide, is inside the published
/// ranges: the elbow, the forearm, the wrist and the shoulder's axial
/// rotation where it is read.
#[test]
fn the_skierg_arms_stay_inside_their_ranges_at_every_glide() {
    for glide in skierg_stroke::glides() {
        for (step, sample) in glide.samples.iter().enumerate() {
            for (angles, (_, name)) in sample.angles.iter().zip(SIDES) {
                if let Some(range) = skierg_stroke::outside_a_range(angles) {
                    panic!(
                        "{} m step {step}: the {name} {range} is outside its range",
                        glide.meters
                    );
                }
            }
        }
    }
}

/// The reference strokes' arms against Stöggl and Holmberg 2016 ([S],
/// Table 3, flat, 24 km/h), at each clip's own glide: the elbow's included
/// angle at the plant, at its minimum (30 % of poling, [H]'s timing) and at
/// pole-off, and the shoulder at the plant. A departure is reported in
/// standard deviations, and one beyond 2 SD is a warning, not a failure
/// (`docs/blender-phase5-reference-motion.md`, "Known departures").
///
/// [S] names its shoulder angles without their axes. They are read as a
/// Cardan sequence, flexion about the thorax's lateral axis and then
/// abduction: [S]'s 47° and 79° are an elevation of 82.5° in a plane of
/// 8.09°. That reading is ill-conditioned above the horizontal, so the
/// elevation and its plane are reported beside it.
#[test]
fn the_reference_strokes_report_their_departures() {
    use rowplay_core::replay::stroke_model::SKIERG_POLING_SHARE;
    let poling = f64::from(skierg_stroke::STEPS) * SKIERG_POLING_SHARE;
    // Steps of 2,000: the plant, the elbow's minimum, the last in contact.
    let steps = [0, (0.30 * poling).round() as usize, poling.floor() as usize];
    let elbow = [
        (77.0, 8.0, "plant"),
        (57.0, 8.0, "minimum"),
        (129.0, 9.0, "pole-off"),
    ];
    let clips = current::stroke_glides(&current::rig());
    let mut warnings = Vec::new();
    let mut depart = |what: String, value: f64, mean: f64, sd: f64| {
        assert!(value.is_finite(), "{what} is not a number");
        let departure = (value - mean) / sd;
        println!("{what}: {value:.2} against {mean} ± {sd}: {departure:+.2} SD");
        if departure.abs() > 2.0 {
            warnings.push(format!("{what}: {departure:+.2} SD"));
        }
    };
    // Every authored distance, whether or not the sweep's tenths hold it.
    for meters in clips {
        let samples = steps.map(|step| {
            skierg_stroke::sample(meters, u32::try_from(step).expect("a step of the cycle"))
        });
        for (index, (_, name)) in SIDES.iter().enumerate() {
            for (sample, (mean, sd, event)) in samples.iter().zip(elbow) {
                let flexion = sample.angles[index].elbow.flexion.0.to_degrees();
                depart(
                    format!("{meters} m {name} elbow, included, {event}"),
                    180.0 - flexion,
                    mean,
                    sd,
                );
            }
            let shoulder = samples[0].angles[index]
                .shoulder
                .expect("the shoulder is read at the plant");
            let (elevation, plane) = (shoulder.elevation.0.abs(), shoulder.plane_of_elevation.0);
            let toward = [
                elevation.sin() * plane.sin(),
                -elevation.cos(),
                elevation.sin() * plane.cos(),
            ];
            let flexion = toward[0].atan2(-toward[1]).to_degrees();
            let abduction = toward[2].clamp(-1.0, 1.0).asin().to_degrees();
            depart(
                format!("{meters} m {name} shoulder flexion, plant"),
                flexion,
                47.0,
                7.0,
            );
            depart(
                format!("{meters} m {name} shoulder abduction, plant"),
                abduction,
                79.0,
                13.0,
            );
            println!(
                "{meters} m {name} shoulder at the plant: elevation {:.2} in a plane of {:.2} \
                 ([S]: 82.52 in 8.09)",
                elevation.to_degrees(),
                plane.to_degrees()
            );
        }
    }
    for warning in &warnings {
        println!("warning: beyond 2 SD: {warning}");
    }
}

/// The closed hand's pivot range is a hard limit
/// (`docs/blender-phase5-reference-motion.md`, "The strap hold: the hand
/// stays closed"): at every glide and on
/// every step, in contact and out of it, the pole's pivot as posed
/// (`StrokePosed::pivots`) is inside the range that hand's closed digits
/// allow (`BodySolver::pole_pivot`). So the hand never has to open.
///
/// The pivot the pole asks of the hand (`StrokePosed::turns`) can pass the
/// range. The clips key the pivot inside both hands' ranges, so on a step
/// that falls on a clip's sample out of contact the turn is inside them.
/// Between samples and between clips the pole is blended by position and
/// the hand by rotation, and the turn passes the keyed one; in contact the
/// planted tip sets it. The hand then turns by the excess about its palm's
/// normal, and the wrist takes it: on every such arm-step the wrist and the
/// rest of the arm are inside their ranges.
///
/// The excess is reported, not bounded. The largest free-phase turn at
/// each clip's own glide and over the blend sweep is the athlete's own
/// record here, in degrees, truncated: the right hand's range ends 1.51°
/// before the left's, and the turn passes it by 0.7745° at most.
#[test]
fn the_closed_hand_holds_the_pole_inside_its_pivot_range() {
    /// Each clip's glide and its largest free-phase turn, either hand.
    const CLIPS: [(f64, f64); 4] = [(5.7, 20.78), (6.5, 20.71), (8.0, 20.76), (9.4, 20.74)];
    /// The largest free-phase turn over the blend sweep, and its glide.
    const BLEND: (f64, f64) = (7.3, 21.47);
    /// The hands' turns are mirrored: this far apart at most, degrees.
    const MIRRORED: f64 = 1e-3;
    /// A turn of zero as the arithmetic leaves it, radians.
    const ROUNDING: f64 = 1e-9;
    let rig = current::rig();
    let ranges = current::pole_pivot_ranges(&rig);
    let [least, most] = skierg_stroke::covered();
    let mut largest = (0.0, f64::NEG_INFINITY);
    let mut found = Vec::new();
    // Per hand: the largest excess asked in contact and out of it, radians,
    // and the arm-steps on which the wrist took one.
    let mut asked = [[0.0_f64; 2]; 2];
    let mut taken = [0_u32; 2];
    for glide in skierg_stroke::glides() {
        let meters = glide.meters;
        let covered = meters >= least - 1e-9 && meters <= most + 1e-9;
        let is_clip = CLIPS.iter().any(|(clip, _)| (clip - meters).abs() < 1e-9);
        let mut worst = [f64::NEG_INFINITY; 2];
        let mut past = [0; 2];
        for (step, sample) in glide.samples.iter().enumerate() {
            for (side, (_, name)) in SIDES.iter().enumerate() {
                let at = format!("{meters} m step {step} {name}");
                let free = match &sample.contact[side] {
                    current::Contact::Free => true,
                    current::Contact::Planted => false,
                    current::Contact::Infeasible(why) => panic!("{at}: {why}"),
                };
                let [low, high] = ranges[side];
                let (pivot, turn) = (sample.pivots[side], sample.turns[side]);
                // The hard limit: the pole as posed, on every step.
                assert!(
                    (low..=high).contains(&pivot),
                    "{at}: the pole pivots {pivot} rad in a hand that allows {low}..{high}"
                );
                let excess = (turn - high).max(low - turn);
                if excess > ROUNDING {
                    // The hand turned by the excess: the wrist took it.
                    assert_eq!(
                        skierg_stroke::outside_a_range(&sample.angles[side]),
                        None,
                        "{at}: the wrist takes {} degrees",
                        excess.to_degrees()
                    );
                    taken[side] += 1;
                    let phase = usize::from(free);
                    asked[side][phase] = asked[side][phase].max(excess);
                } else {
                    assert!((pivot - turn).abs() <= ROUNDING, "{at}: {pivot} for {turn}");
                }
                if !(free && covered) {
                    continue;
                }
                // 2,000 steps over 120 samples: every 50th step is a sample.
                if is_clip && step % 50 == 0 {
                    assert!(turn <= high, "{at}: {turn} rad on a sample");
                }
                worst[side] = worst[side].max(turn);
                past[side] += u32::from(turn > high);
            }
        }
        if !covered {
            continue;
        }
        assert_eq!(
            past[0], 0,
            "{meters} m: the left hand's range holds the free turn"
        );
        let degrees = worst.map(f64::to_degrees);
        assert!(
            (degrees[0] - degrees[1]).abs() < MIRRORED,
            "{meters} m: {degrees:?}"
        );
        println!(
            "{meters} m{}: the largest free-phase turn {:.4} (left) and {:.4} (right): \
             {:.4} inside the left hand's {:.4}, {:.4} past the right hand's {:.4} on \
             {} free steps",
            if is_clip { " (clip)" } else { "" },
            degrees[0],
            degrees[1],
            ranges[0][1].to_degrees() - degrees[0],
            ranges[0][1].to_degrees(),
            degrees[1] - ranges[1][1].to_degrees(),
            ranges[1][1].to_degrees(),
            past[1],
        );
        if is_clip {
            found.push((meters, degrees[1]));
        }
        if degrees[1] > largest.1 {
            largest = (meters, degrees[1]);
        }
    }
    for (side, (_, name)) in SIDES.iter().enumerate() {
        println!(
            "{name}: the largest excess asked of the closed hand {:.4} degrees out of \
             contact and {:.4} in contact; the wrist took one on {} arm-steps, inside \
             its range on each",
            asked[side][1].to_degrees(),
            asked[side][0].to_degrees(),
            taken[side],
        );
    }
    assert_eq!(found.len(), CLIPS.len(), "every clip is in the sweep");
    for ((meters, turn), (_, recorded)) in found.iter().zip(CLIPS) {
        assert!(
            (0.0..0.01).contains(&(turn - recorded)),
            "{meters} m: {turn} against the recorded {recorded}"
        );
    }
    assert!(
        (largest.0 - BLEND.0).abs() < 1e-9 && (0.0..0.01).contains(&(largest.1 - BLEND.1)),
        "the blend's largest turn: {largest:?} against the recorded {BLEND:?}"
    );
}

/// At each clip's own glide and each of its stored keys out of contact,
/// where nothing is blended, the turn the pole asks of each hand
/// (`StrokePosed::turns`) is inside that hand's range: the sweep above steps
/// between the keys.
#[test]
fn a_clips_stored_free_keys_turn_the_pole_inside_the_hands_ranges() {
    use rowplay_core::replay::stroke_model::SKIERG_POLING_SHARE;
    /// The clips store their values as f32, radians.
    const STORED: f64 = 1e-6;
    let rig = current::rig();
    let ranges = current::pole_pivot_ranges(&rig);
    for clip in rig.athlete.skierg_stroke.clips() {
        // The last sample closes the cycle: it is the first again.
        let intervals = u32::try_from(clip.len() - 1).expect("a clip's samples");
        let free =
            (0..intervals).filter(|&k| f64::from(k) / f64::from(intervals) >= SKIERG_POLING_SHARE);
        for k in free {
            let step = f64::from(skierg_stroke::STEPS) * f64::from(k) / f64::from(intervals);
            let posed = current::stroke_step(&rig, clip.meters(), step);
            for (side, (_, name)) in SIDES.iter().enumerate() {
                let at = format!("{} m key {k} {name}", clip.meters());
                assert!(
                    matches!(posed.contact[side], current::Contact::Free),
                    "{at}: {:?}",
                    posed.contact[side]
                );
                let ([low, high], turn) = (ranges[side], posed.turns[side]);
                assert!(
                    (low - STORED..=high + STORED).contains(&turn),
                    "{at}: the pole asks {:.4} degrees of a hand that allows {:.4}..{:.4}",
                    turn.to_degrees(),
                    low.to_degrees(),
                    high.to_degrees()
                );
            }
        }
    }
}

/// The axes fixed in the leg's bones at the rest pose that its ISB frames
/// need (`joint_angles`, "The leg"), each in its bone's own frame.
struct LegAxes {
    /// The pelvis's up, in the pelvis bone.
    pelvis_up: V3,
    /// The knee's hinge, lateral, in the thigh and in the shank.
    thigh_lateral: V3,
    shank_lateral: V3,
    /// The tibia's rest frame (X, Y, Z), in the foot.
    calcaneus: [V3; 3],
}

/// The knee's hinge at the rest pose: the normal of the plane of the rest
/// thigh and shank, toward the leg's side. The rest knee is bent (5.5
/// degrees on this athlete), so the plane is defined; the solver flexes
/// the knee about it.
fn leg_axes(athlete: &current::Athlete, side: f64) -> LegAxes {
    let placed = world(athlete, &current::rest(athlete));
    let at = |joint: Joint| placed[current::joint(athlete, side, joint)];
    let point = |joint: Joint| isb(at(joint).0, side);
    let bent = hinge(point(Joint::Hip), point(Joint::Knee), point(Joint::Ankle))
        .expect("the rest knee is bent");
    // The knee bends the other way to the elbow: `hinge` points medially.
    let lateral = if bent[2] < 0.0 {
        scale(bent, -1.0)
    } else {
        bent
    };
    let tibia = SegmentFrame::from_y_and_z(sub(point(Joint::Knee), point(Joint::Ankle)), lateral)
        .expect("the rest tibia");
    let in_bone = |joint: Joint, v: V3| unrotate(at(joint).1, from_isb(v, side));
    LegAxes {
        pelvis_up: unrotate(at(Joint::Pelvis).1, [0.0, 1.0, 0.0]),
        thigh_lateral: in_bone(Joint::Hip, lateral),
        shank_lateral: in_bone(Joint::Knee, lateral),
        calcaneus: [tibia.x, tibia.y, tibia.z].map(|axis| in_bone(Joint::Ankle, axis)),
    }
}

/// One leg's hip and ankle at one step, ISB convention.
#[derive(Clone, Copy)]
struct LegAngles {
    hip: HipAngles,
    ankle: AnkleAngles,
}

/// The ISB angles of the leg on `side`, from the posed joints. Panics,
/// naming the step, where a frame is undefined.
fn leg_angles(
    athlete: &current::Athlete,
    axes: &LegAxes,
    placed: &[(V3, [f64; 4])],
    side: f64,
    at_step: &str,
) -> LegAngles {
    let at = |joint: Joint| placed[current::joint(athlete, side, joint)];
    let point = |joint: Joint| isb(at(joint).0, side);
    let carried = |joint: Joint, axis: V3| isb(rotate_vec(at(joint).1, axis), side);
    let undefined = |segment: &str| -> ! { panic!("{at_step}: the {segment} frame is undefined") };
    let pelvis = SegmentFrame::from_y_and_z(
        carried(Joint::Pelvis, axes.pelvis_up),
        sub(point(Joint::Hip), point(Joint::HipOther)),
    )
    .unwrap_or_else(|| undefined("pelvis"));
    let femur = SegmentFrame::from_y_and_z(
        sub(point(Joint::Hip), point(Joint::Knee)),
        carried(Joint::Hip, axes.thigh_lateral),
    )
    .unwrap_or_else(|| undefined("femur"));
    let tibia = SegmentFrame::from_y_and_z(
        sub(point(Joint::Knee), point(Joint::Ankle)),
        carried(Joint::Knee, axes.shank_lateral),
    )
    .unwrap_or_else(|| undefined("tibia"));
    let [x, y, z] = axes.calcaneus.map(|axis| carried(Joint::Ankle, axis));
    LegAngles {
        hip: hip(&pelvis, &femur),
        ankle: ankle(&tibia, &SegmentFrame { x, y, z }),
    }
}

/// Both legs' angles (left, right) at every step of the dense sweep.
fn leg_sweep(rig: &current::Rig, sport: Sport) -> Vec<[LegAngles; 2]> {
    let axes = SIDES.map(|(side, _)| leg_axes(&rig.athlete, side));
    (0..=2000u32)
        .map(|step| {
            let posed = current::step(rig, sport, f64::from(step));
            let placed = world(&rig.athlete, &posed.locals);
            [0, 1].map(|index| {
                let (side, name) = SIDES[index];
                let at_step = format!("{sport:?} step {step} {name} leg");
                leg_angles(&rig.athlete, &axes[index], &placed, side, &at_step)
            })
        })
        .collect()
}

/// The five leg angles the ranges hold, with their ranges.
/// A leg angle's name, its range and how it is read.
type LegRange = (&'static str, RangeOfMotion, fn(&LegAngles) -> Radians);

const LEG_RANGES: [LegRange; 5] = [
    ("hip flexion", HIP_FLEXION, |legs| legs.hip.flexion),
    ("hip adduction", HIP_ADDUCTION, |legs| legs.hip.adduction),
    ("hip rotation", HIP_ROTATION, |legs| legs.hip.rotation),
    ("ankle dorsiflexion", ANKLE_DORSIFLEXION, |legs| {
        legs.ankle.dorsiflexion
    }),
    ("foot inversion", FOOT_INVERSION, |legs| {
        legs.ankle.inversion
    }),
];

/// The least and the most of each leg angle over both legs and the whole
/// sweep, degrees, and the steps with either leg outside its range.
/// A leg angle's least and most, degrees, and the steps outside.
type LegExtent = ([f64; 2], Vec<(u32, u32)>);

fn leg_extents(samples: &[[LegAngles; 2]]) -> [LegExtent; 5] {
    LEG_RANGES.map(|(_, range, read)| {
        let found = samples.iter().flatten().fold(
            [f64::INFINITY, f64::NEG_INFINITY],
            |[low, high], legs| {
                let angle = read(legs).degrees();
                [low.min(angle), high.max(angle)]
            },
        );
        let steps = samples
            .iter()
            .zip(0u32..)
            .filter(|(both, _)| both.iter().any(|legs| outside(range, read(legs))))
            .map(|(_, step)| step)
            .collect();
        (found, step_ranges(steps))
    })
}

/// Each leg's hip and ankle, read in the ISB convention (Wu et al. 2002,
/// `joint_angles`, "The leg"), against Roaas and Andersson's ranges at
/// every step in every sport. The least, the most and the steps outside
/// are the athlete's own record (`current::LEGS`). The rower must stay
/// inside every range: its shoes set where its feet stand.
#[test]
fn the_legs_against_their_normal_ranges() {
    let rig = current::rig();
    for (sport, recorded) in current::LEGS {
        let found = leg_extents(&leg_sweep(&rig, sport));
        for (((name, _, _), (extent, out)), (recorded_extent, recorded_outside)) in
            LEG_RANGES.iter().zip(&found).zip(recorded)
        {
            assert!(
                as_recorded((*extent, out), (recorded_extent, recorded_outside)),
                "{sport:?} {name}: {extent:?}, outside at {}; recorded {recorded_extent:?}, {}",
                listed(out),
                listed(recorded_outside)
            );
            if sport == Sport::Rower {
                assert!(out.is_empty(), "the rower's {name} leaves its range");
            }
        }
    }
}
