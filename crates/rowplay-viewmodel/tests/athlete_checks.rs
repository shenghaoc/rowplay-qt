// SPDX-License-Identifier: GPL-3.0-or-later
//! Checks on the athlete that the app draws.
//!
//! Only [`current`] knows the athlete: its files, its poses, its joints,
//! its hand axes and its recorded values. The checks read only posed
//! joints. To change the athlete, edit `current`.
//!
//! - Each wrist, forearm, elbow and shoulder against its published range
//!   of motion in the ISB convention (`rowplay_core::replay::joint_angles`).
//! - The orientation of the SkiErg hand on its pole.
//! - The SkiErg reference strokes, blended at each 0.1 m across the clips
//!   and at four glides out of them: feasible arm-steps, joint ranges, tip
//!   contact, slip and the turn of each joint in one step.
//!
//! Where the athlete is out of a normal range, `current` records the exact
//! value as a known defect. The record does not accept the defect. It
//! makes sure that the defect cannot change without a test failure.

#![warn(clippy::shadow_unrelated)]

use glam::{DQuat, DVec3};
use rowplay_core::models::{Sport, Stroke};
use rowplay_core::replay::joint_angles::{
    ANKLE_DORSIFLEXION, AnkleAngles, ELBOW_FLEXION, ElbowAngles, FOOT_INVERSION, FOREARM_PRONATION,
    HIP_ADDUCTION, HIP_FLEXION, HIP_ROTATION, HipAngles, Radians, RangeOfMotion,
    SHOULDER_AXIAL_ROTATION, SHOULDER_LEAST_ELEVATION, SegmentFrame, ShoulderAngles,
    WRIST_DEVIATION, WRIST_FLEXION, WristAngles, ankle, elbow, hinge, hip, humerothoracic, wrist,
};
use rowplay_core::replay::stroke_model::build_stroke_timeline;
use rowplay_viewmodel::replay::equipment::quat_mul;

type V3 = DVec3;

/// The joints that the checks read ([`current::joint`]).
#[derive(Clone, Copy)]
enum Joint {
    /// A thoracic joint and the base of the neck.
    Chest,
    Neck,
    /// The sternoclavicular joints: the side of the arm and the other side.
    Clavicle,
    ClavicleOther,
    Shoulder,
    Elbow,
    Wrist,
    Thumb,
    ThumbTip,
    IndexKnuckle,
    PinkyKnuckle,
    IndexTip,
    PinkyTip,
    /// The hip joints are for the side of the leg and the other side.
    Pelvis,
    Hip,
    HipOther,
    Knee,
    Ankle,
}

/// The athlete that the app draws.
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

    pub(crate) const GLB: &[u8] =
        include_bytes!("../../../assets/replay/authored/rowplay-athlete.glb");
    /// The equipment for the measurement of the grip surfaces.
    const SHELL: &[u8] = include_bytes!("../../../assets/replay/authored/rowing-shell.glb");
    const POLE: &[u8] = include_bytes!("../../../assets/replay/authored/ski-pole.glb");
    const BIKE: &[u8] = include_bytes!("../../../assets/replay/authored/bike.glb");

    pub(crate) type Athlete = Read;
    pub(crate) type Local = JointPose;

    pub(crate) struct Rig {
        pub athlete: Athlete,
        solver: BodySolver,
        /// The grip of each sport for each hand.
        grips: [[GripTable; 2]; 3],
    }

    const fn slot(sport: Sport) -> usize {
        match sport {
            Sport::Rower => 0,
            Sport::Skierg => 1,
            Sport::Bike => 2,
        }
    }

    pub(crate) fn rig() -> Rig {
        let athlete = read_athlete(GLB).expect("the athlete");
        let meshes = GripMeshes::read(SHELL, POLE, BIKE, GLB).expect("the drawn grips");
        let surfaces = GripSurfaces::measure(&athlete, &meshes).expect("the grip surfaces");
        let solver = BodySolver::new(&athlete, surfaces).expect("the body solver");
        let grips = [Sport::Rower, Sport::Skierg, Sport::Bike].map(|sport| {
            Side::BOTH.map(|side| {
                athlete_grip_table(
                    &athlete,
                    sport,
                    side,
                    solver.hand_frame(side),
                    solver.measured_grip(sport, side),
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

    pub(crate) struct Step {
        pub locals: Vec<Local>,
        /// SkiErg, for each hand (left, right): the unit direction up the
        /// pole and a point on its axis.
        pub poles: Option<[(V3, V3); 2]>,
        /// The flexion of the knees from straight, in degrees.
        pub knees: [f64; 2],
    }

    /// Returns the pose at step `at` of the 2000-step cycle.
    pub(crate) fn step(rig: &Rig, sport: Sport, at: f64) -> Step {
        let stroke = fallback_stroke_pose(sport, at / 2000.0 * std::f64::consts::TAU, 30.0);
        let pose = solve_rig_pose(sport, &stroke, at * 3.0, false);
        let posed = rig.solver.pose(&pose, warped_cycle(stroke.warped_phase));
        Step {
            locals: skin_locals(&rig.athlete, &posed, &rig.grips[slot(sport)]),
            poles: posed
                .poles
                .map(|poles| poles.map(|pole| (-pole.direction, pole.root))),
            knees: posed.flexion.knees.map(|knee| knee.0.to_degrees()),
        }
    }

    /// Returns the stroke distances of the SkiErg reference strokes (m).
    pub(crate) fn stroke_glides(rig: &Rig) -> Vec<f64> {
        rig.athlete
            .skierg_stroke
            .clips()
            .iter()
            .map(rowplay_viewmodel::replay::stroke_clip::StrokeClip::meters)
            .collect()
    }

    #[derive(Clone, PartialEq, Debug)]
    pub(crate) enum Contact {
        /// On its pole, out of contact.
        Free,
        /// On its pole, in contact.
        Planted,
        /// Not on its pole, with the cause.
        Infeasible(String),
    }

    pub(crate) struct StrokeStep {
        pub locals: Vec<Local>,
        pub contact: [Contact; 2],
        /// The snow-contact tip of each pole.
        pub tips: [V3; 2],
        /// The slip of the planted tips on the snow (m).
        pub slip: f64,
        /// The turn of the pole across each hand (radians).
        pub turns: [f64; 2],
        /// The posed pivot of the pole in each hand (radians).
        pub pivots: [f64; 2],
    }

    /// Returns the pivot range of the pole in each closed hand (radians).
    pub(crate) fn pole_pivot_ranges(rig: &Rig) -> [[f64; 2]; 2] {
        [Side::Left, Side::Right].map(|side| {
            let pivot = rig.solver.pole_pivot(side);
            [pivot.least, pivot.most]
        })
    }

    /// Returns step `at` of the 2000-step cycle at `meters` for each
    /// stroke.
    pub(crate) fn stroke_step(rig: &Rig, meters: f64, at: f64) -> StrokeStep {
        let mut stroke =
            fallback_stroke_pose(Sport::Skierg, at / 2000.0 * std::f64::consts::TAU, 30.0);
        stroke.stroke_meters = meters;
        stroke.blend_meters = meters;
        posed_stroke(rig, &stroke, at * 3.0)
    }

    /// Returns the SkiErg pose at replay time `t` of `timeline`.
    pub(crate) fn timeline_step(rig: &Rig, timeline: &StrokeTimeline, t: f64) -> StrokeStep {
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

    /// Returns the skeleton index of `joint` on the left (`side` −1) or the
    /// right (+1).
    pub(crate) fn joint(athlete: &Athlete, side: f64, joint: Joint) -> usize {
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

    pub(crate) fn rest(athlete: &Athlete) -> Vec<Local> {
        athlete
            .joints
            .iter()
            .map(|joint| Local {
                translation: joint.translation,
                rotation: joint.rotation,
            })
            .collect()
    }

    /// The axes of the hand, in the frame of the hand joint.
    pub(crate) struct Hand {
        /// From the wrist to the root of the middle finger.
        pub long: V3,
        /// From the little-finger side to the thumb side.
        pub thumbward: V3,
        /// Out of the palm.
        pub palm_normal: V3,
    }

    pub(crate) fn hand(athlete: &Athlete, side: f64) -> Hand {
        let side = if side < 0.0 { Side::Left } else { Side::Right };
        let measured = athlete.hands.get(side);
        let thumbward = measured.curl_axis.map(|value| value * side.sign());
        Hand {
            long: measured.long_axis,
            thumbward,
            palm_normal: measured.palm_normal,
        }
    }

    /// The wrist record for each sport: the largest flexion, extension,
    /// radial deviation and ulnar deviation (degrees, truncated) and the
    /// number of steps of 2001 with a wrist out of range.
    ///
    /// BikeErg: `body::bike_arm_pole` limits the lean of the forearm, not
    /// the ISB angle.
    ///
    pub(crate) const WRISTS: [(Sport, [f64; 4], usize); 3] = [
        (Sport::Rower, [58.89, 0.0, 0.0, 17.19], 0),
        (Sport::Skierg, [46.85, 56.06, 27.84, 45.39], 0),
        (Sport::Bike, [0.38, 7.50, 0.0, 5.06], 0),
    ];

    pub(crate) type Steps = &'static [(u32, u32)];

    /// The elbow record for each sport: the minimum and the maximum
    /// carrying angle (degrees) and the steps with the flexion out of
    /// range.
    pub(crate) const ELBOWS: [(Sport, [f64; 2], Steps); 3] = [
        (Sport::Rower, [0.0, 0.0], &[]),
        (Sport::Skierg, [0.0, 0.0], &[]),
        (Sport::Bike, [0.0, 0.0], &[]),
    ];

    /// The forearm record for each sport: the minimum and the maximum
    /// pronation (degrees) and the steps out of range.
    pub(crate) const FOREARMS: [(Sport, [f64; 2], Steps); 3] = [
        (Sport::Rower, [56.07, 124.80], &[]),
        (Sport::Skierg, [3.46, 91.37], &[]),
        (Sport::Bike, [32.83, 34.73], &[]),
    ];

    /// The shoulder record for each sport: the minimum and the maximum
    /// axial rotation (degrees), the steps out of range and the number of
    /// arm-steps of 4002 below `LEAST_ELEVATION`.
    pub(crate) const SHOULDERS: [(Sport, [f64; 2], Steps, usize); 3] = [
        (Sport::Rower, [-33.71, 13.28], &[], 0),
        (Sport::Skierg, [-79.67, 16.87], &[], 632),
        (Sport::Bike, [-54.24, -29.44], &[], 0),
    ];

    pub(crate) type LegRecord = ([f64; 2], Steps);

    /// The leg record for each sport, in the order of `LEG_RANGES`.
    ///
    /// BikeErg: the pitch of each shoe is the pedal angle of
    /// `bike_equipment::shoe_pitch`.
    pub(crate) const LEGS: [(Sport, [LegRecord; 5]); 3] = [
        (
            Sport::Rower,
            [
                ([57.32, 135.20], &[]),
                ([-22.95, -3.84], &[]),
                ([-27.23, -23.24], &[]),
                ([-19.77, 25.53], &[]),
                ([-36.20, -25.70], &[]),
            ],
        ),
        (
            Sport::Skierg,
            [
                ([9.48, 82.62], &[]),
                ([-0.67, 2.30], &[]),
                ([-9.13, -7.48], &[]),
                ([-20.53, 20.13], &[]),
                ([-12.13, -8.73], &[]),
            ],
        ),
        (
            Sport::Bike,
            [
                ([72.49, 121.71], &[]),
                ([-5.21, 3.13], &[]),
                ([-14.83, -0.81], &[]),
                ([7.01, 25.37], &[]),
                ([-13.49, -8.03], &[]),
            ],
        ),
    ];
}

/// Returns the world position and rotation of each joint.
fn world(athlete: &current::Athlete, locals: &[current::Local]) -> Vec<(V3, DQuat)> {
    fn place(
        index: usize,
        athlete: &current::Athlete,
        locals: &[current::Local],
        out: &mut Vec<Option<(V3, DQuat)>>,
    ) -> (V3, DQuat) {
        if let Some(done) = out[index] {
            return done;
        }
        let value = match athlete.joints[index].parent {
            None => (locals[index].translation, locals[index].rotation),
            Some(parent) => {
                let (position, rotation) = place(parent, athlete, locals, out);
                (
                    (position + (rotation * locals[index].translation)),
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

struct Arm {
    wrist: V3,
    long: V3,
    thumbward: V3,
    palm_normal: V3,
    /// The direction out of the palm: the normal of the plane through the
    /// wrist and the knuckles of the index and little fingers.
    volar: V3,
    thumb: V3,
    thumb_tip: V3,
    index: V3,
    pinky: V3,
    index_tip: V3,
    pinky_tip: V3,
}

fn arm(athlete: &current::Athlete, placed: &[(V3, DQuat)], side: f64) -> Arm {
    let at = |joint: Joint| placed[current::joint(athlete, side, joint)];
    let (wrist, rotation) = at(Joint::Wrist);
    let hand = current::hand(athlete, side);
    // The `Right` joints of the rig are at +X while the rig faces +Z. Thus
    // its right hand has the geometry of a left hand
    // (`the_fingers_close_toward_the_palm`).
    let volar = (((at(Joint::PinkyKnuckle).0 - wrist).cross(at(Joint::IndexKnuckle).0 - wrist))
        .normalize_or_zero())
        * side;
    Arm {
        volar,
        wrist,
        long: (rotation * hand.long).normalize_or_zero(),
        thumbward: (rotation * hand.thumbward).normalize_or_zero(),
        palm_normal: (rotation * hand.palm_normal).normalize_or_zero(),
        thumb: at(Joint::Thumb).0,
        thumb_tip: at(Joint::ThumbTip).0,
        index: at(Joint::IndexKnuckle).0,
        pinky: at(Joint::PinkyKnuckle).0,
        index_tip: at(Joint::IndexTip).0,
        pinky_tip: at(Joint::PinkyTip).0,
    }
}

/// Converts `v` from rig coordinates to ISB right-arm coordinates for the
/// arm on `side`: X forward, Y up, Z to the side of that arm. The other
/// arm mirrors across the sagittal plane, as ISB specifies.
fn isb(v: V3, side: f64) -> V3 {
    DVec3::new(v[2], v[1], side * v[0])
}

/// The inverse of [`isb`].
fn from_isb(v: V3, side: f64) -> V3 {
    DVec3::new(side * v[2], v[1], v[0])
}

fn unrotate(rotation: DQuat, vector: V3) -> V3 {
    rotation.conjugate() * vector
}

/// Returns the Z of the humerus frame in the upper arm: the normal of the
/// plane of the rest arm, which is the elbow hinge (ISB Note 1).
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

/// The check reads the shoulder only between this elevation and 180
/// degrees minus it.
const LEAST_ELEVATION: Radians = SHOULDER_LEAST_ELEVATION;

#[derive(Clone, Copy)]
struct Angles {
    wrist: WristAngles,
    elbow: ElbowAngles,
    /// `None` near 0 and 180 degrees of elevation ([`LEAST_ELEVATION`]).
    shoulder: Option<ShoulderAngles>,
}

/// Returns the ISB angles of the arm on `side`. Panics where a frame is
/// undefined, because a NaN angle reads as in range.
fn angles(
    athlete: &current::Athlete,
    rest_hinge: V3,
    placed: &[(V3, DQuat)],
    side: f64,
    at_step: &str,
) -> Angles {
    let at = |joint: Joint| placed[current::joint(athlete, side, joint)];
    let point = |joint: Joint| isb(at(joint).0, side);
    let carried = |joint: Joint, axis: V3| isb((at(joint).1) * axis, side);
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

/// Returns `true` if `angle` is out of `range`, with a 1e-9 rad margin
/// for rounding.
fn outside(range: RangeOfMotion, angle: Radians) -> bool {
    const ROUNDING: f64 = 1e-9;
    range.excess(angle) > ROUNDING
}

const SPORTS: [Sport; 3] = [Sport::Rower, Sport::Skierg, Sport::Bike];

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

/// Returns the steps, as inclusive ranges, where `failed` is true.
fn steps_where(samples: &[[Angles; 2]], failed: impl Fn(&Angles) -> bool) -> Vec<(u32, u32)> {
    let steps = samples
        .iter()
        .zip(0u32..)
        .filter(|(both, _)| both.iter().any(&failed))
        .map(|(_, step)| step)
        .collect();
    step_ranges(steps)
}

fn extent(samples: &[[Angles; 2]], value: impl Fn(&Angles) -> Option<Radians>) -> [f64; 2] {
    samples
        .iter()
        .flatten()
        .filter_map(value)
        .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], angle| {
            [low.min(angle.degrees()), high.max(angle.degrees())]
        })
}

/// The largest wrist angles in the dense sweep (degrees) and the steps
/// with a wrist out of range.
struct WristSweep {
    worst: [f64; 4],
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

/// Returns the published wrist range in the order of
/// [`WristSweep::worst`], in degrees.
fn wrist_norm() -> [f64; 4] {
    [
        WRIST_FLEXION.most.degrees(),
        -WRIST_FLEXION.least.degrees(),
        -WRIST_DEVIATION.least.degrees(),
        WRIST_DEVIATION.most.degrees(),
    ]
}

/// Each wrist against `joint_angles::WRIST_FLEXION` and `WRIST_DEVIATION`
/// at each step. The values must agree with `current::WRISTS`.
#[test]
fn wrists_against_the_normal_range_over_the_dense_sweep() {
    let rig = current::rig();
    let norm = wrist_norm();
    for (sport, expected, expected_outside) in current::WRISTS {
        let WristSweep { worst, outside, .. } = wrist_sweep(&sweep(&rig, sport));
        for index in 0..4 {
            // A record of 0 is a wrist that does not go to that side.
            assert!(
                (worst[index] - expected[index]).abs() < 0.1,
                "{sport:?}: {worst:?} against the recorded {expected:?}"
            );
        }
        assert!(
            outside.abs_diff(expected_outside) <= 4,
            "{sport:?}: {outside} steps outside, recorded {expected_outside}"
        );
        assert!(expected_outside > 0 || outside == 0, "{sport:?}: {outside}");
        let within = (0..4).all(|index| expected[index] <= norm[index]);
        assert_eq!(
            within,
            expected_outside == 0,
            "{sport:?}: the record contradicts itself"
        );
    }
}

/// Returns `true` if the record agrees with the measurement: each extreme
/// to 0.1 degree and each range end to four steps.
fn as_recorded(found: ([f64; 2], &[(u32, u32)]), recorded: ([f64; 2], &[(u32, u32)])) -> bool {
    let (extent, ranges) = found;
    let (recorded_extent, recorded_ranges) = recorded;
    (0..2).all(|index| (extent[index] - recorded_extent[index]).abs() < 0.1)
        && ranges.len() == recorded_ranges.len()
        && ranges.iter().zip(recorded_ranges).all(|(range, record)| {
            range.0.abs_diff(record.0) <= 4 && range.1.abs_diff(record.1) <= 4
        })
}

/// The pronation of each forearm against
/// `joint_angles::FOREARM_PRONATION`, with the record `current::FOREARMS`.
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

/// The axial rotation of each shoulder against
/// `joint_angles::SHOULDER_AXIAL_ROTATION`, with the record
/// `current::SHOULDERS`.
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

/// The elbow is a hinge: it has no ISB carrying angle, and its flexion
/// stays in `joint_angles::ELBOW_FLEXION`. The record is
/// `current::ELBOWS`. A record of no carrying angle must hold to
/// 1e-6 rad, the rounding through the joint chain.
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

/// The palm side from the knuckles (`Arm::volar`) is the side to which
/// the fingers close. The orientation checks depend on this convention.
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
                let curl = (tip - knuckle).dot(arm.volar);
                assert!(curl > 0.002, "{sport:?} {name}: {curl}");
            }
            let agree = arm.volar.dot(arm.palm_normal);
            assert!(agree > 0.9, "{sport:?} {name}: {agree}");
            // After the mirror, the X of the ISB hand frame is also volar.
            let hand = SegmentFrame::hand(isb(arm.long, side), isb(arm.thumbward, side))
                .expect("the hand frame");
            let volar = hand.x.dot(isb(arm.volar, side));
            assert!(volar > 0.9, "{sport:?} {name}: ISB X . volar {volar}");
        }
    }
}

struct OnPole {
    step: u32,
    side: &'static str,
    /// The cosine between the thumbward axis and the up direction of the
    /// pole, and the height of the thumb base above the knuckle of the
    /// little finger (m).
    thumb_up: (f64, f64),
    /// The cosine between the thumb and the up direction of the pole.
    thumb_bone: f64,
    /// The cosine between the long axis of the hand and the up direction
    /// of the pole.
    long_up: f64,
    /// The distance of the little finger below the index finger along the
    /// pole (m), at the knuckles and the last joints.
    pinky_below: (f64, f64),
    /// The distance of the pole axis in front of the palm (m).
    palm_to_shaft: f64,
}

impl OnPole {
    /// Returns the name of the first NaN measurement. A NaN passes each
    /// comparison below, thus [`ski_sweep`] refuses it.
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
            let up = up.normalize_or_zero();
            let palm_centre = (arm.wrist + arm.index + arm.pinky) * (1.0 / 3.0);
            let from_axis = palm_centre - on_axis;
            let nearest = on_axis + (up * from_axis.dot(up));
            let sample = OnPole {
                step,
                side: name,
                thumb_up: (arm.thumbward.dot(up), (arm.thumb - arm.pinky).dot(up)),
                thumb_bone: (arm.thumb_tip - arm.thumb).normalize_or_zero().dot(up),
                long_up: arm.long.dot(up),
                pinky_below: (
                    (arm.index - arm.pinky).dot(up),
                    (arm.index_tip - arm.pinky_tip).dot(up),
                ),
                palm_to_shaft: arm.volar.dot(nearest - palm_centre),
            };
            if let Some(measurement) = sample.undefined() {
                panic!("step {step} {name}: {measurement} is undefined");
            }
            out.push(sample);
        }
    }
    out
}

/// Returns the steps, as inclusive ranges, where `failed` is true.
fn failing_ranges(samples: &[OnPole], failed: impl Fn(&OnPole) -> bool) -> Vec<(u32, u32)> {
    let steps = samples
        .iter()
        .filter(|s| failed(s))
        .map(|s| s.step)
        .collect();
    step_ranges(steps)
}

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

/// The sweep refuses a NaN measurement with its name.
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
    assert!(no_palm.palm_to_shaft.partial_cmp(&0.0).is_none());
    let nan = Radians(f64::NAN);
    assert!(outside(WRIST_FLEXION, nan));
}

/// The thumbward axis and the thumb point up the pole, at each step and
/// in the two hands.
#[test]
fn the_skierg_thumb_is_toward_the_top_of_the_pole() {
    let samples = ski_sweep(&current::rig());
    let failed = failing(&samples, thumb_down);
    assert!(
        failed.starts_with("0 of"),
        "thumb toward the tip at {failed}"
    );
}

/// The little finger is below the index finger along the pole, at each
/// step and in the two hands.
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

/// The palm faces the shaft, at each step and in the two hands.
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

/// Returns `true` if the shaft is nearer to the long axis of the hand
/// than to the line across the palm.
fn shaft_along_the_hand(sample: &OnPole) -> bool {
    sample.thumb_up.0 <= sample.long_up.abs()
}

/// The shaft goes across the palm, not along the fingers or the wrist.
#[test]
fn the_skierg_shaft_leaves_the_hand_on_the_little_finger_side() {
    let samples = ski_sweep(&current::rig());
    let failed = failing(&samples, shaft_along_the_hand);
    assert!(
        failed.starts_with("0 of"),
        "shaft along the fingers or the wrist at {failed}"
    );
}

/// Prints the measurements of the checks above:
/// `cargo test -p rowplay-viewmodel --test athlete_checks print_ -- --ignored --nocapture`.
#[test]
#[ignore = "prints the measurements; run it for a report"]
fn print_the_measurements() {
    let rig = current::rig();
    for sport in SPORTS {
        for ((name, _, _), (extent, out)) in
            LEG_RANGES.iter().zip(leg_extents(&leg_sweep(&rig, sport)))
        {
            println!(
                "leg {sport:?}: {name} [{:.2}, {:.2}] degrees, outside at {}",
                extent[0],
                extent[1],
                listed(&out)
            );
        }
        let knees = (0..=2000u32)
            .flat_map(|step| current::step(&rig, sport, f64::from(step)).knees)
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], knee| {
                [low.min(knee), high.max(knee)]
            });
        println!(
            "leg {sport:?}: knee flexion [{:.2}, {:.2}] degrees",
            knees[0], knees[1]
        );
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

/// The SkiErg reference strokes, blended by stroke distance. The sweep
/// uses each 0.1 m of the covered glides, with 2,000 steps for each
/// stroke, and the shortest strokes of the demo workouts out of them.
mod skierg_stroke {
    use super::{
        Angles, ELBOW_FLEXION, FOREARM_PRONATION, SHOULDER_AXIAL_ROTATION, SIDES, V3,
        WRIST_DEVIATION, WRIST_FLEXION, angles, current, outside, rest_hinge, world,
    };
    use current::Contact;
    use glam::DQuat;
    use rowplay_core::replay::joint_angles::ELBOW_CARRYING_ANGLE;
    use rowplay_viewmodel::replay::pose::geometry;
    use std::sync::OnceLock;

    pub(crate) const STEPS: u32 = 2000;
    const OUTSIDE: [f64; 4] = [2.2, 3.9, 5.0, 12.0];

    pub(crate) struct Sample {
        pub angles: [Angles; 2],
        pub rotations: Vec<DQuat>,
        pub contact: [Contact; 2],
        pub tips: [V3; 2],
        pub slip: f64,
        /// The turn of the pole across each hand (radians).
        pub turns: [f64; 2],
        /// The posed pivot of the pole in each hand (radians).
        pub pivots: [f64; 2],
    }

    pub(crate) struct Glide {
        pub meters: f64,
        pub samples: Vec<Sample>,
    }

    /// Returns the smallest and the largest glide of the reference strokes.
    pub(crate) fn covered() -> [f64; 2] {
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

    pub(crate) fn sample(meters: f64, step: u32) -> Sample {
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

    /// Returns the sweep. Each test binary computes it one time.
    pub(crate) fn glides() -> &'static [Glide] {
        static SWEEP: OnceLock<Vec<Glide>> = OnceLock::new();
        SWEEP.get_or_init(|| {
            let [least, most] = covered();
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

    pub(crate) fn turned(a: DQuat, b: DQuat) -> f64 {
        2.0 * a.dot(b).abs().min(1.0).acos()
    }

    /// The height of the snow, and the numerical tolerance for a tip out
    /// of contact (`SNOW_TOLERANCE` in `tools/blender/skierg_stroke.py`).
    pub(crate) const SNOW: f64 = geometry::SKI_CONTACT_Y;
    pub(crate) const SNOW_TOLERANCE: f64 = 1e-4;

    /// Returns the name of the first ISB range that an arm-step is out of.
    pub(crate) fn outside_a_range(angles: &Angles) -> Option<&'static str> {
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

/// At each glide, no step in contact is infeasible, and the contact phase
/// has the same steps.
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

/// In the covered glides, a planted tip does not move on the snow. Out of
/// them, it slips by the travel that the clips do not cover. The largest
/// slip is at pole-off (cycle position 0.266): (5.7 − 2.2) × 0.266 =
/// 0.931 m at 2.2 m, and (12.0 − 9.4) × 0.266 = 0.6916 m at 12 m.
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

/// A timeline of splits keys each cycle by the split distance divided by
/// its cycles. A planted tip does not slip in the covered glides.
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
    let timeline = build_stroke_timeline(
        &[split(60.0, 255.0), split(120.0, 450.0)],
        Sport::Skierg,
        false,
    );
    let rig = current::rig();
    // The poling phase is the first 0.2662 of a cycle.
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

/// No joint turns more than 4.9 degrees between two steps, with the wrap
/// of the cycle included. The worst measured step is 4.885 degrees: the
/// right upper arm at pole-off, at 7.2 m for each stroke.
#[test]
fn nothing_turns_far_between_steps_at_any_glide() {
    const BOUND: f64 = 4.9;
    let glides = skierg_stroke::glides();
    let largest = |a: &[DQuat], b: &[DQuat]| {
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

/// Where the distance changes between two strokes, the blend key eases to
/// the next distance through the recovery. No joint turns more than 1.25
/// degrees between two 1 ms steps. Worst measured: 1.241, in the drive of
/// the first full stroke, where the phase from the start runs a little
/// fast; 1.226 in a steady drive, with or without the change.
#[test]
fn nothing_turns_far_where_the_distance_changes_between_strokes() {
    const BOUND: f64 = 1.25;
    let [least, most] = skierg_stroke::covered();
    let rig = current::rig();
    let ends = [2.2, least, most, 12.0];
    for from in ends {
        for to in ends {
            if from == to {
                continue;
            }
            // A log at 30 spm whose rows end at the end of each drive: the
            // first after one drive from rest (a quarter of a stroke's
            // distance, `docs/rows-and-strokes.md`), then two strokes of
            // `from` m and one of `to` m.
            let row = |t: f64, d: f64| Stroke {
                t,
                d,
                pace: 120.0,
                spm: 30.0,
                hr: None,
                watts: 200.0,
                raw_t: None,
                raw_d: None,
            };
            let first = from / 4.0;
            let timeline = build_stroke_timeline(
                &[
                    row(0.6, first),
                    row(2.6, first + from),
                    row(4.6, first + 2.0 * from),
                    row(6.6, first + 2.0 * from + to),
                ],
                Sport::Skierg,
                true,
            );
            let mut previous: Option<Vec<DQuat>> = None;
            for step in 0..6600u32 {
                let t = f64::from(step) / 1000.0;
                let posed = current::timeline_step(&rig, &timeline, t);
                for (arm, (_, name)) in posed.contact.iter().zip(SIDES) {
                    assert!(
                        !matches!(arm, current::Contact::Infeasible(_)),
                        "{from} m to {to} m, {t} s: the {name} arm is {arm:?}"
                    );
                }
                let rotations: Vec<DQuat> = world(&rig.athlete, &posed.locals)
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

/// Each arm-step of the blend, at each glide, is in the published ranges.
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

/// The arms of the reference strokes against Stöggl and Holmberg 2016
/// ([S], Table 3, flat, 24 km/h): the elbow angle at the plant, at its
/// minimum (30 % of the poling phase, [H]) and at pole-off, and the
/// shoulder at the plant. A difference of more than 2 SD is a warning
/// (`docs/athlete-motion.md`).
///
/// [S] gives its shoulder angles without their axes. The test reads them
/// as flexion about the lateral axis of the thorax, then abduction. That
/// sequence is ill-conditioned above the horizontal, thus the test also
/// reports the elevation and its plane.
#[test]
fn the_reference_strokes_report_their_departures() {
    use rowplay_core::replay::stroke_model::SKIERG_POLING_SHARE;
    let poling = f64::from(skierg_stroke::STEPS) * SKIERG_POLING_SHARE;
    // The plant, the elbow minimum and the last step in contact.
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

/// The pivot range of the closed hand is a hard limit
/// (`docs/athlete-motion.md`): the posed pivot (`StrokePosed::pivots`) is
/// always in the range of `BodySolver::pole_pivot`.
///
/// The turn that the pole asks of the hand (`StrokePosed::turns`) can
/// exceed the range. The hand then turns by the excess about the normal
/// of its palm, and the wrist stays in range. The test reports the excess
/// and records the largest free-phase turns in truncated degrees.
#[test]
fn the_closed_hand_holds_the_pole_inside_its_pivot_range() {
    /// The glide of each clip and its largest free-phase turn.
    const CLIPS: [(f64, f64); 4] = [(5.7, 20.78), (6.5, 20.71), (8.0, 20.76), (9.4, 20.74)];
    /// The largest free-phase turn across the blend sweep, and its glide.
    const BLEND: (f64, f64) = (7.3, 21.47);
    /// The tolerance between the mirrored turns of the hands (degrees).
    const MIRRORED: f64 = 1e-3;
    /// The rounding tolerance of a zero turn (radians).
    const ROUNDING: f64 = 1e-9;
    let rig = current::rig();
    let ranges = current::pole_pivot_ranges(&rig);
    let [least, most] = skierg_stroke::covered();
    let mut largest = (0.0, f64::NEG_INFINITY);
    let mut found = Vec::new();
    // For each hand: the largest excess in and out of contact (radians) and
    // the arm-steps with an excess.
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
                assert!(
                    (low..=high).contains(&pivot),
                    "{at}: the pole pivots {pivot} rad in a hand that allows {low}..{high}"
                );
                let excess = (turn - high).max(low - turn);
                if excess > ROUNDING {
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
                // Each 50th step is a clip sample.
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

/// At each stored key of each clip out of contact, the turn that the pole
/// asks of each hand is in the range of that hand.
#[test]
fn a_clips_stored_free_keys_turn_the_pole_inside_the_hands_ranges() {
    use rowplay_core::replay::stroke_model::SKIERG_POLING_SHARE;
    /// The precision of the f32 clip values (radians).
    const STORED: f64 = 1e-6;
    let rig = current::rig();
    let ranges = current::pole_pivot_ranges(&rig);
    for clip in rig.athlete.skierg_stroke.clips() {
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

/// The rest axes for the ISB frames of the leg (`joint_angles`), each in
/// the frame of its bone.
struct LegAxes {
    pelvis_up: V3,
    /// The lateral hinge of the knee, in the thigh and in the shank.
    thigh_lateral: V3,
    shank_lateral: V3,
    /// The rest frame of the tibia (X, Y, Z), in the foot.
    calcaneus: [V3; 3],
}

/// Returns the leg axes. The knee hinge is the normal of the plane of the
/// rest thigh and shank. The rest knee has a bend, thus the plane exists.
fn leg_axes(athlete: &current::Athlete, side: f64) -> LegAxes {
    let placed = world(athlete, &current::rest(athlete));
    let at = |joint: Joint| placed[current::joint(athlete, side, joint)];
    let point = |joint: Joint| isb(at(joint).0, side);
    let bent = hinge(point(Joint::Hip), point(Joint::Knee), point(Joint::Ankle))
        .expect("the rest knee is bent");
    // The knee bends opposite to the elbow, thus `hinge` points medially.
    let lateral = if bent[2] < 0.0 { bent * -1.0 } else { bent };
    let tibia = SegmentFrame::from_y_and_z(point(Joint::Knee) - point(Joint::Ankle), lateral)
        .expect("the rest tibia");
    let in_bone = |joint: Joint, v: V3| unrotate(at(joint).1, from_isb(v, side));
    LegAxes {
        pelvis_up: unrotate(at(Joint::Pelvis).1, DVec3::Y),
        thigh_lateral: in_bone(Joint::Hip, lateral),
        shank_lateral: in_bone(Joint::Knee, lateral),
        calcaneus: [tibia.x, tibia.y, tibia.z].map(|axis| in_bone(Joint::Ankle, axis)),
    }
}

#[derive(Clone, Copy)]
struct LegAngles {
    hip: HipAngles,
    ankle: AnkleAngles,
}

/// Returns the ISB angles of the leg on `side`. Panics where a frame is
/// undefined.
fn leg_angles(
    athlete: &current::Athlete,
    axes: &LegAxes,
    placed: &[(V3, DQuat)],
    side: f64,
    at_step: &str,
) -> LegAngles {
    let at = |joint: Joint| placed[current::joint(athlete, side, joint)];
    let point = |joint: Joint| isb(at(joint).0, side);
    let carried = |joint: Joint, axis: V3| isb((at(joint).1) * axis, side);
    let undefined = |segment: &str| -> ! { panic!("{at_step}: the {segment} frame is undefined") };
    let pelvis = SegmentFrame::from_y_and_z(
        carried(Joint::Pelvis, axes.pelvis_up),
        point(Joint::Hip) - point(Joint::HipOther),
    )
    .unwrap_or_else(|| undefined("pelvis"));
    let femur = SegmentFrame::from_y_and_z(
        point(Joint::Hip) - point(Joint::Knee),
        carried(Joint::Hip, axes.thigh_lateral),
    )
    .unwrap_or_else(|| undefined("femur"));
    let tibia = SegmentFrame::from_y_and_z(
        point(Joint::Knee) - point(Joint::Ankle),
        carried(Joint::Knee, axes.shank_lateral),
    )
    .unwrap_or_else(|| undefined("tibia"));
    let [x, y, z] = axes.calcaneus.map(|axis| carried(Joint::Ankle, axis));
    LegAngles {
        hip: hip(&pelvis, &femur),
        ankle: ankle(&tibia, &SegmentFrame { x, y, z }),
    }
}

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

/// The minimum and the maximum of a leg angle (degrees) and the steps
/// out of range.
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

/// The ISB hip and ankle angles of each leg (Wu et al. 2002) against the
/// ranges of Roaas and Andersson, with the record `current::LEGS`.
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

/// The wrist of the rower and of the rider has no jump on one step of the
/// dense sweep: each angle is within 0.1 degree of the mean of the steps
/// before and after it. The largest value is 0.04 degree, in the ulnar
/// deviation of the rower.
///
/// The record of a neutral wrist was 0 on one platform and 0.93 to 0.94
/// degree on another: single steps of the arm solver. With the published
/// arm recovery (ADR 0032) the sweep has no such step on Linux, and this
/// test fails on a platform that has one.
#[test]
fn the_wrists_have_no_jump_on_one_step() {
    let rig = current::rig();
    for sport in [Sport::Rower, Sport::Bike] {
        let samples = sweep(&rig, sport);
        let mut largest = 0.0_f64;
        let angles = |angles: &Angles| {
            [angles.wrist.flexion.0, angles.wrist.ulnar_deviation.0].map(f64::to_degrees)
        };
        for (step, three) in samples.windows(3).enumerate() {
            for (side, here) in three[1].iter().enumerate() {
                let (before, here, after) = (
                    angles(&three[0][side]),
                    angles(here),
                    angles(&three[2][side]),
                );
                for axis in 0..2 {
                    let off = (here[axis] - f64::midpoint(before[axis], after[axis])).abs();
                    largest = largest.max(off);
                    assert!(
                        off < 0.1,
                        "{sport:?}, step {}, side {side}: {off}",
                        step + 1
                    );
                }
            }
        }
        println!("{sport:?}: {largest:.3} degree at most");
    }
}
