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
//! - The GLB and its contract are one export.
//! - Each wrist against the normal range of motion, per sport.
//! - The SkiErg hand's orientation on its pole: thumb toward the top of
//!   the grip, little finger on the tip side, palm toward the shaft, and
//!   the forearm's roll against the normal range.
//!
//! Where the athlete is outside a normal range, the figure is recorded in
//! `current`, tightly, as a known defect: it cannot grow or move unseen,
//! and it is not accepted by being recorded.

use rowplay_core::models::Sport;
use rowplay_viewmodel::replay::equipment::{quat_mul, rotate_vec};

type V3 = [f64; 3];

/// The joints the checks read, by what each is on any athlete.
/// [`current::joint`] says which of this athlete's joints it is.
#[derive(Clone, Copy)]
enum Joint {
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
    pub const CONTRACT: &str =
        include_str!("../../../assets/replay/authored/rowplay-athlete.contract.json");
    /// The contract key that pins the GLB this contract was exported with.
    pub const ARTIFACT_KEY: &str = "glb";
    pub const ARTIFACT_FILENAME: &str = "rowplay-athlete.glb";
    /// The keys, inside that pin, of the GLB's name and length in bytes.
    pub const ARTIFACT_NAME: &str = "file";
    pub const ARTIFACT_BYTES: &str = "bytes";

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
        let athlete = read_athlete(GLB, CONTRACT).expect("the athlete");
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
    /// right (+1): its index in the skeleton, found by the role the
    /// contract gives it.
    pub fn joint(athlete: &Athlete, side: f64, joint: Joint) -> usize {
        let side = if side < 0.0 { Side::Left } else { Side::Right };
        let bone = |limb| athlete.joint(BoneRole::sided(side, limb));
        let helper = |digit, segment| {
            athlete
                .helper(side, Some(digit), segment)
                .unwrap_or_else(|| panic!("the {side:?} {digit:?} {segment:?} helper"))
        };
        match joint {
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

    /// The hand's own axes, in the hand joint's frame.
    pub struct Hand {
        /// Wrist toward the middle finger's root.
        pub long: V3,
        /// Little-finger side toward the thumb side.
        pub thumbward: V3,
        /// Out of the palm's surface.
        pub palm_normal: V3,
    }

    /// The axes the contract measured on the mesh.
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
    /// sport: the largest flexion, extension, radial and ulnar deviation in
    /// degrees, and the steps of 2001 with either wrist outside the normal
    /// range. Recorded, not accepted: a figure past the range is a defect
    /// that is known and pinned, so that it cannot grow or move unseen.
    ///
    /// Truncated to two decimals. Recorded with the fist's channel on the
    /// seat radius measured on the drawn grip (`grip_surface`), at the same
    /// steps as on the web's radii before it: RowErg 22.35 mm for 23 mm
    /// (flexion 51.40 to 51.69), SkiErg 15.34 mm for 16 mm (every figure
    /// within 0.24) and BikeErg 20.92 mm for 18 mm (extension 44.10 to
    /// 45.75, ulnar 32.95 to 33.00).
    ///
    /// The BikeErg's elbow is swung toward the hood until each forearm is
    /// within 30 degrees of square to its contact axis (`WRIST_ULNAR_RANGE`),
    /// so the ulnar deviation is 30.00 at most, and no step is outside the
    /// range.
    ///
    /// The SkiErg arm follows the hand's arc and the pole follows the hand
    /// (Layer C): flexion 12.81, no extension, radial 27.72 and ulnar 52.24,
    /// with 792 steps outside. Under the planted tip with the 83 % pole they
    /// were 65.62, 134.69, 85.74 and 85.70, with 1790 steps outside (53.67,
    /// 127.11, 85.74 and 79.78, 1634 steps, with the web's 1.37 m pole).
    pub const WRISTS: [(Sport, [f64; 4], usize); 3] = [
        (Sport::Rower, [51.69, 0.0, 16.76, 24.81], 0),
        (Sport::Skierg, [12.81, 0.0, 27.72, 52.24], 792),
        (Sport::Bike, [0.0, 46.40, 0.0, 30.00], 0),
    ];

    /// SkiErg: the steps of the sweep at which either forearm's roll is
    /// outside the normal range, as inclusive ranges. Recorded, not
    /// accepted, like `WRISTS`; empty for an athlete whose forearm stays
    /// inside the range. This athlete's forearm is past the range through
    /// the top of the arc. Under the hand's arc (Layer C) the roll is past
    /// the range from the late recovery through the top into the drive, and
    /// through the top it is past 180 degrees of supination, so this reading
    /// crosses its own ±180° seam there and returns; it does not wind. At
    /// the top the elbow is raised above the forearm, so the forearm meets
    /// the pole within 135 degrees, and the thumb, up the pole, points away
    /// from the shoulder, which this check reads as supination. The solver's
    /// own twist (`WristMetrics::requested_twist`) stays 15.9 degrees short
    /// of its seam, so no joint flips (`athlete_body.rs`). Under the planted
    /// tip the roll wound once a cycle, past the range on 159 to 534 and
    /// 1351 to 1357 (192 to 525 with the web's 1.37 m pole).
    pub const SKI_ROLL_OUTSIDE: &[(u32, u32)] = &[(0, 418), (1074, 2000)];

    /// SkiErg: the hand-steps of 4002 at which the elbow is too straight to
    /// read the forearm's roll. Such a hand is not measured, so the ranges
    /// above describe the whole sweep only while this is 0.
    pub const SKI_ROLL_UNREAD: usize = 0;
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
/// `a` without its part along unit `axis`, normalised.
fn across(a: V3, axis: V3) -> V3 {
    unit(sub(a, scale(axis, dot(a, axis))))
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
    shoulder: V3,
    elbow: V3,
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
        shoulder: at(Joint::Shoulder).0,
        elbow: at(Joint::Elbow).0,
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

/// What a goniometer reads at the wrist: the forearm's direction in the
/// hand's own frame, as (flexion, radial deviation) in radians. Extension
/// and ulnar deviation are negative.
fn wrist_angles(arm: &Arm) -> (f64, f64) {
    let long = arm.long;
    let normal = across(arm.palm_normal, long);
    let thumb = unit(cross(normal, long));
    let thumb = scale(thumb, dot(thumb, arm.thumbward).signum());
    let forearm = unit(sub(arm.wrist, arm.elbow));
    let flexion = (-dot(forearm, normal)).atan2(dot(forearm, long));
    let radial = (-dot(forearm, thumb)).clamp(-1.0, 1.0).asin();
    (flexion, radial)
}

/// The forearm's roll, radians: pronation positive, supination negative,
/// 0 with the palm facing the body's midline and the thumb toward the
/// shoulder (the neutral position the range is measured from). `None`
/// when the elbow is within 5 degrees of straight, where the upper arm no
/// longer says which way the forearm has turned.
///
/// It reads the palm's facing about the forearm, against the plane the
/// upper arm and the forearm span. Wrist deviation turns the hand about
/// the palm's normal and so does not change it.
fn forearm_roll(arm: &Arm, side: f64) -> Option<f64> {
    let upper = unit(sub(arm.elbow, arm.shoulder));
    let forearm = unit(sub(arm.wrist, arm.elbow));
    let hinge = cross(upper, forearm);
    if len(hinge) < 5.0f64.to_radians().sin() {
        return None;
    }
    // With the rig's `Right` at +X (see `arm`), `upper x forearm` of that
    // arm, hanging with the forearm forward, points toward the midline.
    // The other arm mirrors.
    let medial = scale(unit(hinge), side);
    let toward_shoulder = across(scale(upper, -1.0), forearm);
    let palm = across(arm.volar, forearm);
    Some((-dot(palm, toward_shoulder)).atan2(dot(palm, medial)))
}

/// Normal range of motion, degrees. Wrist: flexion 80, extension 70, radial
/// deviation 20, ulnar deviation 30. Forearm: pronation 80, supination 80.
/// These are the American Academy of Orthopaedic Surgeons' values (*Joint
/// Motion: Method of Measuring and Recording*, 1965). The wrist values are
/// as tabulated by Schoenmarklin and Marras, "Dynamic capabilities of the
/// wrist joint in industrial workers", *International Journal of
/// Industrial Ergonomics* 11 (1993) 207-224, Table 8. The forearm values
/// are as secondary tables give them; the 1965 booklet itself was not
/// available to read.
const WRIST_NORM: [f64; 4] = [80.0, 70.0, 20.0, 30.0];
const FOREARM_NORM: [f64; 2] = [80.0, 80.0];

const SPORTS: [Sport; 3] = [Sport::Rower, Sport::Skierg, Sport::Bike];

fn artifact_matches(glb: &[u8], contract: &str) -> Result<(), String> {
    let contract: serde_json::Value = serde_json::from_str(contract).map_err(|e| e.to_string())?;
    let pin = contract
        .get(current::ARTIFACT_KEY)
        .ok_or_else(|| format!("the contract has no {}", current::ARTIFACT_KEY))?;
    let filename = pin[current::ARTIFACT_NAME].as_str().ok_or("no filename")?;
    if filename != current::ARTIFACT_FILENAME {
        return Err(format!("the contract pins {filename}"));
    }
    let bytes = pin[current::ARTIFACT_BYTES]
        .as_u64()
        .ok_or("the pin has no byte count")?;
    if bytes != glb.len() as u64 {
        return Err(format!("{} bytes, the contract pins {bytes}", glb.len()));
    }
    let sha = pin["sha256"].as_str().ok_or("no sha256")?;
    let actual = rowplay_fixtures::sha256_hex(glb);
    if sha != actual {
        return Err(format!("SHA-256 {actual}, the contract pins {sha}"));
    }
    Ok(())
}

/// The GLB the app packages and the contract it reads beside it come from
/// one export: the contract pins the GLB's name, length and SHA-256.
#[test]
fn glb_and_contract_are_one_export() {
    artifact_matches(current::GLB, current::CONTRACT).expect("the committed pair matches");

    // Same length, one byte changed: only the hash can tell.
    let mut edited = current::GLB.to_vec();
    let last = edited.len() - 1;
    edited[last] ^= 1;
    let error = artifact_matches(&edited, current::CONTRACT).unwrap_err();
    assert!(error.contains("SHA-256"), "{error}");

    // Another file beside this contract.
    let error = artifact_matches(&edited[..last], current::CONTRACT).unwrap_err();
    assert!(error.contains("bytes"), "{error}");

    // A contract without the pin fails closed.
    let mut contract: serde_json::Value = serde_json::from_str(current::CONTRACT).unwrap();
    contract
        .as_object_mut()
        .unwrap()
        .remove(current::ARTIFACT_KEY);
    assert!(artifact_matches(current::GLB, &contract.to_string()).is_err());
}

/// The largest flexion, extension, radial and ulnar deviation over the
/// dense sweep, degrees, and the steps with either wrist outside the range.
struct WristSweep {
    worst: [f64; 4],
    /// The step of each worst angle.
    at: [u32; 4],
    outside: usize,
}

fn wrist_sweep(rig: &current::Rig, sport: Sport) -> WristSweep {
    let mut worst = [0.0f64; 4];
    let mut at = [0u32; 4];
    let mut outside = 0;
    for step in 0..=2000u32 {
        let posed = current::step(rig, sport, f64::from(step));
        let placed = world(&rig.athlete, &posed.locals);
        let mut out = false;
        for (side, name) in SIDES {
            let (flexion, radial) = wrist_angles(&arm(&rig.athlete, &placed, side));
            // A comparison with NaN is false: it would read as inside.
            assert!(
                flexion.is_finite() && radial.is_finite(),
                "{sport:?} step {step} {name}: the wrist's angles are undefined"
            );
            for (index, angle) in [flexion, -flexion, radial, -radial].into_iter().enumerate() {
                let degrees = angle.to_degrees();
                if degrees > worst[index] {
                    worst[index] = degrees;
                    at[index] = step;
                }
                // 1e-7 degrees is rounding, not a tolerance.
                out |= degrees > WRIST_NORM[index] + 1e-7;
            }
        }
        outside += usize::from(out);
    }
    WristSweep { worst, at, outside }
}

/// The wrist guard: each wrist against the normal range of motion
/// ([`WRIST_NORM`]) at every step of the dense sweep, in every sport. The
/// angles are what a goniometer reads on the posed joints.
///
/// The figures in `current::WRISTS` are the athlete's own, recorded to a
/// tenth of a degree and four steps. A figure past the range is a known
/// defect, not an accepted one. Each is tight, so a change in either
/// direction fails here and has to be looked at.
#[test]
fn wrists_against_the_normal_range_over_the_dense_sweep() {
    let rig = current::rig();
    for (sport, expected, expected_outside) in current::WRISTS {
        let WristSweep { worst, outside, .. } = wrist_sweep(&rig, sport);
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
        let within = (0..4).all(|index| expected[index] <= WRIST_NORM[index]);
        assert_eq!(
            within,
            expected_outside == 0,
            "{sport:?}: the record contradicts itself"
        );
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
    /// Forearm roll, degrees, pronation positive.
    roll: Option<f64>,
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
            ("forearm roll", self.roll.unwrap_or(0.0)),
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
                roll: forearm_roll(&arm, side).map(f64::to_degrees),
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
    let mut steps: Vec<u32> = samples
        .iter()
        .filter(|s| failed(s))
        .map(|s| s.step)
        .collect();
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
        roll: None,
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
    let no_roll = OnPole {
        roll: Some(f64::NAN),
        ..measured
    };
    assert_eq!(no_roll.undefined(), Some("forearm roll"));
    // The hole it closes: the check's own comparison does not see it.
    assert!(!roll_outside(&no_roll));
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

fn roll_outside(sample: &OnPole) -> bool {
    sample
        .roll
        .is_some_and(|roll| roll > FOREARM_NORM[0] || roll < -FOREARM_NORM[1])
}

/// The forearm's roll against the normal range ([`FOREARM_NORM`]:
/// pronation 80 degrees, supination 80). The steps outside it are the
/// athlete's own record (`current::SKI_ROLL_OUTSIDE`): the same ranges,
/// each end to four steps, so a range cannot move while its length stays.
/// It is empty for an athlete whose forearm stays inside the range, and a
/// known defect otherwise.
///
/// The roll is read only where the elbow is bent enough ([`forearm_roll`]).
/// A hand it cannot read is not measured, so the count of those is a
/// record too (`current::SKI_ROLL_UNREAD`), exactly.
#[test]
fn the_skierg_forearm_roll_against_the_normal_range() {
    let samples = ski_sweep(&current::rig());
    let unread = samples.iter().filter(|s| s.roll.is_none()).count();
    assert_eq!(
        unread,
        current::SKI_ROLL_UNREAD,
        "hand-steps with the elbow too straight to read the roll"
    );
    let outside = failing_ranges(&samples, roll_outside);
    let recorded = current::SKI_ROLL_OUTSIDE;
    let as_recorded = outside.len() == recorded.len()
        && outside.iter().zip(recorded).all(|(found, record)| {
            found.0.abs_diff(record.0) <= 4 && found.1.abs_diff(record.1) <= 4
        });
    assert!(
        as_recorded,
        "forearm roll outside the range at {}; recorded {}",
        listed(&outside),
        listed(recorded)
    );
}

/// The measurements behind the checks above, for a report:
/// `cargo test -p rowplay-viewmodel --test athlete_checks print_ -- --ignored --nocapture`.
#[test]
#[ignore = "prints the measurements; run it for a report"]
fn print_the_measurements() {
    let rig = current::rig();
    for sport in SPORTS {
        let WristSweep { worst, at, outside } = wrist_sweep(&rig, sport);
        println!(
            "wrist {sport:?}: flexion {:.2} (step {}) extension {:.2} (step {}) radial {:.2} (step {}) ulnar {:.2} (step {}), {outside} steps outside",
            worst[0], at[0], worst[1], at[1], worst[2], at[2], worst[3], at[3]
        );
        let mut rolls = [f64::INFINITY, f64::NEG_INFINITY];
        let mut unread = 0;
        for step in 0..=2000u32 {
            let posed = current::step(&rig, sport, f64::from(step));
            let placed = world(&rig.athlete, &posed.locals);
            for (side, _) in SIDES {
                match forearm_roll(&arm(&rig.athlete, &placed, side), side) {
                    Some(roll) => {
                        rolls[0] = rolls[0].min(roll.to_degrees());
                        rolls[1] = rolls[1].max(roll.to_degrees());
                    }
                    None => unread += 1,
                }
            }
        }
        println!(
            "forearm roll {sport:?}: {:.1} to {:.1} degrees (pronation positive), {unread} hand-steps unread",
            rolls[0], rolls[1]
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
    println!("roll outside: {}", failing(&samples, roll_outside));
    for step in [0u32, 300, 540, 1100, 1900] {
        for s in samples.iter().filter(|s| s.step == step) {
            println!(
                "step {step} {}: thumb.up {:.3} ({:.1} mm), pinky below {:.1}/{:.1} mm, shaft {:.1} mm in front of the palm, roll {:?}",
                s.side,
                s.thumb_up.0,
                s.thumb_up.1 * 1000.0,
                s.pinky_below.0 * 1000.0,
                s.pinky_below.1 * 1000.0,
                s.palm_to_shaft * 1000.0,
                s.roll.map(|r| (r * 10.0).round() / 10.0)
            );
        }
    }
}
