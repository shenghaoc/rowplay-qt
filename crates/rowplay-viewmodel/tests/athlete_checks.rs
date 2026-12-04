// SPDX-License-Identifier: GPL-3.0-or-later
//! Checks on the athlete the app draws, whichever athlete that is.
//!
//! [`current`] is the only part that names the athlete: its files, how a
//! replay step is posed, its hand's axes and the figures recorded for it.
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
use rowplay_viewmodel::replay::athlete::LocalTransform;
use rowplay_viewmodel::replay::equipment::{quat_mul, rotate_vec};

type V3 = [f64; 3];

/// The athlete the app draws. Edit this module when the athlete changes.
mod current {
    use super::V3;
    use rowplay_core::models::Sport;
    use rowplay_core::replay::rig_pose::solve_rig_pose;
    use rowplay_core::replay::stroke_model::fallback_stroke_pose;
    use rowplay_viewmodel::replay::athlete::{Athlete as Modelled, LocalTransform, read_athlete};
    use rowplay_viewmodel::replay::grip::{
        athlete_closure_options, collect_hand_chains, grip_frames, solve_grip_table_with_frame,
        warped_cycle,
    };
    use rowplay_viewmodel::replay::pose::{PoseSolver, clip_fraction, rig_targets};

    pub const GLB: &[u8] = include_bytes!("../../../assets/replay/authored/rowplay-athlete.glb");
    pub const CONTRACT: &str =
        include_str!("../../../assets/replay/authored/rowplay-athlete.contract.json");
    /// The contract key that pins the GLB this contract was exported with.
    pub const ARTIFACT_KEY: &str = "runtimeArtifact";
    pub const ARTIFACT_FILENAME: &str = "rowplay-athlete.glb";
    /// The key, inside that pin, of the GLB's length in bytes.
    pub const ARTIFACT_BYTES: &str = "bytes";

    pub type Athlete = Modelled;

    pub struct Rig {
        pub athlete: Athlete,
        solver: PoseSolver,
    }

    pub fn rig() -> Rig {
        let athlete = read_athlete(GLB, CONTRACT).expect("the athlete pack");
        let solver = PoseSolver::new(&athlete).expect("the pose solver");
        Rig { athlete, solver }
    }

    /// One posed replay step.
    pub struct Step {
        /// The pose as drawn, with the sport's finger closure.
        pub locals: Vec<LocalTransform>,
        /// The pose before the closure. The closure cups the finger roots,
        /// so the palm's own plane is read here.
        pub open: Vec<LocalTransform>,
        /// SkiErg, per hand (left, right): the unit direction up the pole,
        /// from the tip toward the top of the grip, and a point on its axis.
        pub poles: Option<[(V3, V3); 2]>,
    }

    /// The pose at replay step `at` of the 2000-step cycle, as the app
    /// solves it for this athlete.
    pub fn step(rig: &Rig, sport: Sport, at: f64) -> Step {
        let name = match sport {
            Sport::Rower => "rower",
            Sport::Skierg => "skierg",
            Sport::Bike => "bike",
        };
        let stroke = fallback_stroke_pose(sport, at / 2000.0 * std::f64::consts::TAU, 30.0);
        let pose = solve_rig_pose(sport, &stroke, at * 3.0, false);
        let reference = rig_targets(&pose);
        let clip = rig.athlete.clip_for(name).expect("the sport's clip");
        let time = clip_fraction(
            stroke.cycle_frac,
            stroke.phase,
            stroke.drive_frac,
            clip.drive_end,
        ) * f64::from(clip.duration);
        let cycle = warped_cycle(stroke.warped_phase);
        // ADR 0020: the contract adapts to this athlete's reach.
        let targets = rig
            .solver
            .adapt_targets(&rig.athlete, sport, clip, time, &reference);
        let frames = grip_frames(sport, &pose, targets.poles, cycle);
        let posed = rig.solver.pose(
            &rig.athlete,
            sport,
            clip,
            time,
            &targets.contacts,
            &frames,
            targets.oar,
        );
        let open = posed.locals;
        let mut locals = open.clone();
        // The fingers and the thumb as the app draws them: it solves the
        // sport's closure once per sport switch and lays it over the pose.
        for side in [-1.0, 1.0] {
            let chains = collect_hand_chains(&rig.athlete, side).expect("the hand's digits");
            let table = solve_grip_table_with_frame(
                &chains,
                &athlete_closure_options(&rig.athlete, sport, side),
                &|helper| {
                    rig.athlete
                        .joint_index(helper)
                        .map(|index| rig.athlete.joints[index].rotation)
                },
                rig.athlete.hand_frame(side),
            );
            for (helper, rotation) in table.poses {
                let joint = rig.athlete.joint_index(&helper).expect("a closure joint");
                locals[joint].rotation = rotation;
            }
        }
        Step {
            locals,
            open,
            poles: targets.poles.map(|poles| {
                poles.map(|pole| {
                    (
                        [-pole.direction[0], -pole.direction[1], -pole.direction[2]],
                        pole.root,
                    )
                })
            }),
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

    pub fn hand(athlete: &Athlete, side: f64) -> Hand {
        let frame = athlete.hand_frame(side);
        Hand {
            long: frame.long_axis,
            thumbward: frame.thumbward(side),
            palm_normal: frame.palm_normal,
        }
    }

    /// What the wrists measure for this athlete over the dense sweep, per
    /// sport: the largest flexion, extension, radial and ulnar deviation in
    /// degrees, and the steps of 2001 with either wrist outside the normal
    /// range. Recorded, not accepted: a figure past the range is a defect
    /// that is known and pinned, so that it cannot grow or move unseen.
    pub const WRISTS: [(Sport, [f64; 4], usize); 3] = [
        (Sport::Rower, [62.78, 2.80, 36.30, 26.02], 179),
        (Sport::Skierg, [37.12, 139.82, 82.29, 76.49], 1729),
        (Sport::Bike, [0.0, 39.30, 0.0, 32.74], 2001),
    ];

    /// SkiErg: the steps of 2001 at which either forearm's roll is outside
    /// the normal range. Recorded, not accepted, like `WRISTS`. This
    /// athlete's forearm is past the range through the pull (steps 170 to
    /// 534) and late in the recovery (1268 to 1513): the elbow rises level
    /// with the hand while the hand keeps its thumb up the pole. The
    /// vendored athlete had the same on 597 steps.
    pub const SKI_ROLL_OUTSIDE: usize = 611;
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
fn world(athlete: &current::Athlete, locals: &[LocalTransform]) -> Vec<(V3, [f64; 4])> {
    fn place(
        index: usize,
        athlete: &current::Athlete,
        locals: &[LocalTransform],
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

fn arm_of(athlete: &current::Athlete, placed: &[(V3, [f64; 4])], side: f64, name: &str) -> Arm {
    let at = |joint: &str| {
        placed[athlete
            .joint_index(&format!("v4{name}{joint}"))
            .unwrap_or_else(|| panic!("joint v4{name}{joint}"))]
    };
    let (wrist, rotation) = at("Hand");
    let hand = current::hand(athlete, side);
    // The rig's `Right` joints are at +X while it faces +Z with +Y up, so
    // in these right-handed coordinates its right hand has a left hand's
    // geometry. For that hand `pinky x index` (from the wrist) points out
    // of the palm; the other hand mirrors. `the_fingers_close_toward_the_
    // palm` holds this convention to the posed fingers.
    let volar = scale(
        unit(cross(
            sub(at("PinkyProximal").0, wrist),
            sub(at("IndexProximal").0, wrist),
        )),
        side,
    );
    Arm {
        volar,
        shoulder: at("UpperArm").0,
        elbow: at("Forearm").0,
        wrist,
        long: unit(rotate_vec(rotation, hand.long)),
        thumbward: unit(rotate_vec(rotation, hand.thumbward)),
        palm_normal: unit(rotate_vec(rotation, hand.palm_normal)),
        thumb: at("Thumb").0,
        thumb_tip: at("ThumbDistal").0,
        index: at("IndexProximal").0,
        pinky: at("PinkyProximal").0,
        index_tip: at("IndexDistal").0,
        pinky_tip: at("PinkyDistal").0,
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
    let filename = pin["filename"].as_str().ok_or("no filename")?;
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
fn wrist_sweep(rig: &current::Rig, sport: Sport) -> ([f64; 4], usize) {
    let mut worst = [0.0f64; 4];
    let mut outside = 0;
    for step in 0..=2000u32 {
        let posed = current::step(rig, sport, f64::from(step));
        let placed = world(&rig.athlete, &posed.locals);
        let mut out = false;
        for (side, name) in SIDES {
            let (flexion, radial) = wrist_angles(&arm_of(&rig.athlete, &placed, side, name));
            for (index, angle) in [flexion, -flexion, radial, -radial].into_iter().enumerate() {
                let degrees = angle.to_degrees();
                worst[index] = worst[index].max(degrees);
                // 1e-7 degrees is rounding, not a tolerance.
                out |= degrees > WRIST_NORM[index] + 1e-7;
            }
        }
        outside += usize::from(out);
    }
    (worst, outside)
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
        let (worst, outside) = wrist_sweep(&rig, sport);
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
            let arm = arm_of(&rig.athlete, &placed, side, name);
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

fn ski_sweep(rig: &current::Rig) -> Vec<OnPole> {
    let mut out = Vec::new();
    for step in 0..=2000u32 {
        let posed = current::step(rig, Sport::Skierg, f64::from(step));
        let placed = world(&rig.athlete, &posed.locals);
        let poles = posed.poles.expect("SkiErg poles");
        for (index, (side, name)) in SIDES.into_iter().enumerate() {
            let arm = arm_of(&rig.athlete, &placed, side, name);
            let open = arm_of(&rig.athlete, &world(&rig.athlete, &posed.open), side, name);
            let (up, on_axis) = poles[index];
            let up = unit(up);
            let palm_centre = scale(add(add(arm.wrist, arm.index), arm.pinky), 1.0 / 3.0);
            let from_axis = sub(palm_centre, on_axis);
            let nearest = add(on_axis, scale(up, dot(from_axis, up)));
            out.push(OnPole {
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
                roll: forearm_roll(&open, side).map(f64::to_degrees),
            });
        }
    }
    out
}

/// The steps, as ranges, at which `failed` holds for either hand.
fn failing(samples: &[OnPole], failed: impl Fn(&OnPole) -> bool) -> String {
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

/// On a ski pole the thumb is toward the top of the grip. The hand's
/// thumbward axis points up the pole, the thumb's base is above the little
/// finger's knuckle along it, and the thumb itself points up it, at every
/// step and in both hands. The thumb is read as drawn, with the closure
/// laid over the pose.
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

/// The roll is read from the position the clinical range is measured from:
/// elbow at 90 degrees, upper arm at the side, forearm in its mid-position
/// with the thumb up (Norkin and White, *Measurement of Joint Motion*, as
/// summarised by Physiopedia, "Goniometry: Forearm Supination"). It is not
/// read from the rig's rest pose. This athlete's hand, held in that
/// position and turned about the forearm, reads its turn back: 0 with the
/// thumb up, pronation positive.
#[test]
fn the_forearm_roll_reads_from_the_thumb_up_neutral() {
    let rig = current::rig();
    let athlete = &rig.athlete;
    let rest = world(athlete, &athlete.rest_pose());
    // The shortest rotation from one direction to another.
    let arc = |from: V3, to: V3| {
        let (from, to) = (unit(from), unit(to));
        let axis = cross(from, to);
        let quat = [axis[0], axis[1], axis[2], 1.0 + dot(from, to)];
        let norm = quat.iter().map(|c| c * c).sum::<f64>().sqrt();
        quat.map(|c| c / norm)
    };
    let forward = [0.0, 0.0, 1.0];
    let up = [0.0, 1.0, 0.0];
    for (side, name) in SIDES {
        let index = |joint: &str| athlete.joint_index(&format!("v4{name}{joint}")).unwrap();
        let (wrist0, hand0) = rest[index("Hand")];
        let hand = current::hand(athlete, side);
        let long0 = unit(rotate_vec(hand0, hand.long));
        let thumb0 = unit(rotate_vec(hand0, hand.thumbward));
        let shoulder = [side * 0.2, 1.4, 0.0];
        let elbow = [side * 0.2, 1.1, 0.0];
        let wrist = [side * 0.2, 1.1, 0.26];
        let medial = [-side, 0.0, 0.0];
        for turn in [0.0f64, 45.0, 80.0, -45.0, -80.0] {
            let target = add(
                scale(up, turn.to_radians().cos()),
                scale(medial, turn.to_radians().sin()),
            );
            let onto_forearm = arc(long0, forward);
            let thumb = across(rotate_vec(onto_forearm, thumb0), forward);
            let spin = dot(cross(thumb, target), forward).atan2(dot(thumb, target));
            let about = [0.0, 0.0, (spin / 2.0).sin(), (spin / 2.0).cos()];
            let q = quat_mul(about, onto_forearm);
            let mut placed = rest.clone();
            for (i, joint) in athlete.joints.iter().enumerate() {
                let hand_part = [
                    "Hand", "Fingers", "Thumb", "Index", "Middle", "Ring", "Pinky",
                ]
                .iter()
                .any(|part| joint.name.starts_with(&format!("v4{name}{part}")));
                if hand_part {
                    let (p, r) = rest[i];
                    placed[i] = (add(wrist, rotate_vec(q, sub(p, wrist0))), quat_mul(q, r));
                }
            }
            placed[index("UpperArm")].0 = shoulder;
            placed[index("Forearm")].0 = elbow;
            let roll = forearm_roll(&arm_of(athlete, &placed, side, name), side)
                .expect("the elbow is bent")
                .to_degrees();
            println!("{name} turned {turn:+.0}: roll {roll:+.2}");
            assert!(
                (roll - turn).abs() < ROLL_READ_BACK,
                "{name} hand turned {turn} degrees reads a roll of {roll:.2}"
            );
        }
    }
}

/// How closely the roll reads back a turn of this athlete's hand, degrees.
/// The roll reads the knuckle plane; the turn is applied to the hand's
/// calibrated axes. They differ by a constant 2.36 degrees on this
/// athlete (measured, both hands).
const ROLL_READ_BACK: f64 = 3.0;

/// The forearm's roll against the normal range ([`FOREARM_NORM`]:
/// pronation 80 degrees, supination 80), wherever the elbow is bent enough
/// to read it. The steps outside it are the athlete's own record
/// (`current::SKI_ROLL_OUTSIDE`), to four steps: 0 for an athlete whose
/// forearm stays inside the range, and a known defect otherwise.
#[test]
fn the_skierg_forearm_roll_against_the_normal_range() {
    let samples = ski_sweep(&current::rig());
    let failed = failing(&samples, roll_outside);
    let steps: usize = failed.split(' ').next().unwrap().parse().unwrap();
    assert!(
        steps.abs_diff(current::SKI_ROLL_OUTSIDE) <= 4,
        "forearm roll outside the range at {failed}; recorded {}",
        current::SKI_ROLL_OUTSIDE
    );
}

/// The measurements behind the checks above, for a report:
/// `cargo test -p rowplay-viewmodel --test athlete_checks print_ -- --ignored --nocapture`.
#[test]
#[ignore = "prints the measurements; run it for a report"]
fn print_the_measurements() {
    let rig = current::rig();
    for sport in SPORTS {
        let (worst, outside) = wrist_sweep(&rig, sport);
        println!(
            "wrist {sport:?}: flexion {:.2} extension {:.2} radial {:.2} ulnar {:.2}, {outside} steps outside",
            worst[0], worst[1], worst[2], worst[3]
        );
        let mut rolls = [f64::INFINITY, f64::NEG_INFINITY];
        let mut unread = 0;
        for step in 0..=2000u32 {
            let posed = current::step(&rig, sport, f64::from(step));
            let placed = world(&rig.athlete, &posed.locals);
            for (side, name) in SIDES {
                match forearm_roll(&arm_of(&rig.athlete, &placed, side, name), side) {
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
