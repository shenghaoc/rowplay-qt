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
//!
//! Where the athlete is outside a normal range, the figure is recorded in
//! `current`, tightly, as a known defect: it cannot grow or move unseen,
//! and it is not accepted by being recorded.

#![warn(clippy::shadow_unrelated)]

use rowplay_core::models::Sport;
use rowplay_core::replay::joint_angles::{
    ELBOW_FLEXION, ElbowAngles, FOREARM_PRONATION, Radians, RangeOfMotion, SHOULDER_AXIAL_ROTATION,
    SegmentFrame, ShoulderAngles, WRIST_DEVIATION, WRIST_FLEXION, WristAngles, elbow, hinge,
    humerothoracic, wrist,
};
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
}

/// The athlete the app draws. Edit this module when the athlete changes.
mod current {
    use super::{Joint, V3};
    use rowplay_core::models::Sport;
    use rowplay_core::replay::rig_pose::solve_rig_pose;
    use rowplay_core::replay::stroke_model::fallback_stroke_pose;
    use rowplay_viewmodel::replay::athlete::{
        Athlete as Read, BoneRole, Digit, Limb, Segment, Side, read_athlete,
    };
    use rowplay_viewmodel::replay::body::{BodySolver, JointPose, skin_locals};
    use rowplay_viewmodel::replay::grip::{GripTable, athlete_grip_table, warped_cycle};
    use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};

    pub const GLB: &[u8] = include_bytes!("../../../assets/replay/authored/rowplay-athlete.glb");
    /// The drawn equipment the grip surfaces are measured on.
    const SHELL: &[u8] = include_bytes!("../../../assets/replay/authored/rowing-shell.glb");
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
        let meshes = GripMeshes::read(SHELL, RIGS).expect("the drawn grips");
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
    pub const WRISTS: [(Sport, [f64; 4], usize); 3] = [
        (Sport::Rower, [48.89, 0.0, 25.43, 25.22], 0),
        (Sport::Skierg, [16.48, 153.77, 89.95, 89.92], 1338),
        (Sport::Bike, [0.0, 37.65, 0.0, 42.14], 0),
    ];

    /// Inclusive ranges of steps.
    pub type Steps = &'static [(u32, u32)];

    /// Each elbow's carrying angle, ISB, per sport: the least and the most
    /// over both arms, degrees, and the steps with either elbow's flexion
    /// outside the published range. A hinge reads no carrying angle.
    /// Recorded, not accepted, like `WRISTS`.
    ///
    /// The SkiErg's is not 0: the solver moves the wrist's excess twist
    /// into the forearm, and the forearm's next bend is about its own
    /// twisted hinge, which leaves the plane of the arm.
    pub const ELBOWS: [(Sport, [f64; 2], Steps); 3] = [
        (Sport::Rower, [0.0, 0.0], &[]),
        (Sport::Skierg, [-63.23, 64.40], &[(389, 407)]),
        (Sport::Bike, [0.0, 0.0], &[]),
    ];

    /// Each forearm's pronation, ISB, per sport: the least and the most
    /// over both arms, degrees, and the steps of the sweep with either
    /// outside the published range, as inclusive ranges. Recorded, not
    /// accepted, like `WRISTS`.
    pub const FOREARMS: [(Sport, [f64; 2], Steps); 3] = [
        (Sport::Rower, [66.95, 156.05], &[]),
        (
            Sport::Skierg,
            [-173.19, 177.45],
            &[(223, 467), (509, 525), (534, 602)],
        ),
        (Sport::Bike, [49.93, 54.78], &[]),
    ];

    /// Each shoulder's axial rotation, ISB, per sport: the least and the
    /// most where it is read, degrees; the steps with either outside the
    /// published range; and the arm-steps of 4002 raised too little or too
    /// far to read (`LEAST_ELEVATION`). Recorded, not accepted, like `WRISTS`.
    /// The SkiErg's reading wraps through 180 degrees.
    pub const SHOULDERS: [(Sport, [f64; 2], Steps, usize); 3] = [
        (Sport::Rower, [-32.14, 68.12], &[], 0),
        (
            Sport::Skierg,
            [-179.92, 179.87],
            &[(340, 400), (509, 522), (525, 633), (638, 966)],
            240,
        ),
        (Sport::Bike, [-44.16, -26.24], &[], 0),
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
/// it. Outside that the plane of elevation and the axial rotation turn about
/// nearly one axis (gimbal lock), and how the split between them falls is
/// not a measurement.
/// Chosen, not published: 20 degrees.
const LEAST_ELEVATION: Radians = Radians::from_degrees(20.0);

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
