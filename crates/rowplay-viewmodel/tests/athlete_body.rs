// SPDX-License-Identifier: GPL-3.0-or-later
//! The body solver on the authored athlete, over the dense sweep the
//! athlete checks use (2001 replay steps of a 30 spm stroke, per sport).
//!
//! - Both hands close on their grips, and both feet on their contacts
//!   where the leg reaches, on every step.
//! - Nothing jumps between steps: the wrists, the grips and the shoulders
//!   each move less than 28 mm a step.
//! - Elbows and knees stay inside their normal range.
//! - The pose of a step does not depend on the steps posed before it.
//! - The grip closure seats the digits the record says it does, and the
//!   SkiErg thumb lies along the pole toward the top of the grip.
//! - The web hero's reach and BikeErg extension, which the reach adaptation
//!   measures this athlete against, are the vendored V4 athlete's.

use rowplay_core::models::Sport;
use rowplay_core::replay::bike_equipment::HOOD_RADIUS;
use rowplay_core::replay::hand_grip::{HAND_FIST_CENTRE, hand_channel_centre};
use rowplay_core::replay::rig_pose::solve_rig_pose;
use rowplay_core::replay::row_equipment::SCULL_GRIP_RADIUS;
use rowplay_core::replay::stroke_model::fallback_stroke_pose;
use rowplay_viewmodel::replay::athlete::{Athlete, BoneRole, Limb, Side, read_athlete};
use rowplay_viewmodel::replay::body::{
    BIKE_MIN_TORSO_ANGLE, BIKE_REFERENCE_EXTENSION, BodyPosed, BodySolver, ELBOW_FLEXION,
    KNEE_FLEXION, reference_arm_reach, skin_locals,
};
use rowplay_viewmodel::replay::equipment::{quat_mul, rotate_vec};
use rowplay_viewmodel::replay::grip::{
    athlete_grip_table, athlete_hand_chains, closure_options, grip_frames,
    ski_thumb_toward_the_grip_top, warped_cycle,
};
use rowplay_viewmodel::replay::pose::{PoseSolver, clip_fraction, rig_targets};
use rowplay_viewmodel::replay::v4::read_v4;

const GLB: &[u8] = include_bytes!("../../../assets/replay/authored/rowplay-athlete.glb");
const CONTRACT: &str =
    include_str!("../../../assets/replay/authored/rowplay-athlete.contract.json");

const SPORTS: [Sport; 3] = [Sport::Rower, Sport::Skierg, Sport::Bike];
const STEPS: u32 = 2000;

/// The hands close to well inside the half millimetre the bar allows: the
/// RowErg and BikeErg solves are exact, and the SkiErg closure stops at
/// 0.01 mm.
const HAND_CLOSURE: f64 = 0.5e-3;
/// The most a wrist, a grip or a shoulder may move between two steps.
const STEP_BOUND: f64 = 0.028;

fn athlete() -> (Athlete, BodySolver) {
    let athlete = read_athlete(GLB, CONTRACT).expect("the athlete");
    let solver = BodySolver::new(&athlete).expect("the body solver");
    (athlete, solver)
}

fn pose(solver: &BodySolver, sport: Sport, step: u32) -> BodyPosed {
    let at = f64::from(step);
    let stroke = fallback_stroke_pose(sport, at / f64::from(STEPS) * std::f64::consts::TAU, 30.0);
    let rig = solve_rig_pose(sport, &stroke, at * 3.0, false);
    solver.pose(&rig, warped_cycle(stroke.warped_phase))
}

/// The world position and rotation of every bone.
fn world(posed: &BodyPosed) -> ([[f64; 3]; 19], [[f64; 4]; 19]) {
    let mut position = [[0.0; 3]; 19];
    let mut rotation = [[0.0, 0.0, 0.0, 1.0]; 19];
    for role in BoneRole::ALL {
        let local = posed.locals[role.index()];
        let (p, r) = match role.parent() {
            None => (local.translation, local.rotation),
            Some(parent) => {
                let moved = rotate_vec(rotation[parent.index()], local.translation);
                let base = position[parent.index()];
                (
                    [base[0] + moved[0], base[1] + moved[1], base[2] + moved[2]],
                    quat_mul(rotation[parent.index()], local.rotation),
                )
            }
        };
        position[role.index()] = p;
        rotation[role.index()] = r;
    }
    (position, rotation)
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The points whose steps are bounded, per side: the wrist, the grip (the
/// hand's channel centre) and the shoulder.
fn tracked(solver: &BodySolver, sport: Sport, posed: &BodyPosed) -> [[f64; 3]; 6] {
    let (position, rotation) = world(posed);
    let mut out = [[0.0; 3]; 6];
    for (index, side) in Side::BOTH.into_iter().enumerate() {
        let hand = BoneRole::sided(side, Limb::Hand).index();
        let channel = rotate_vec(rotation[hand], solver.channel(sport, side));
        let wrist = position[hand];
        out[index * 3] = wrist;
        out[index * 3 + 1] = [
            wrist[0] + channel[0],
            wrist[1] + channel[1],
            wrist[2] + channel[2],
        ];
        out[index * 3 + 2] = position[BoneRole::sided(side, Limb::UpperArm).index()];
    }
    out
}

#[test]
fn the_hands_close_on_every_step() {
    let (_, solver) = athlete();
    for sport in SPORTS {
        for step in 0..=STEPS {
            let residuals = pose(&solver, sport, step).residuals;
            for (side, residual) in [
                ("left", residuals.left_hand),
                ("right", residuals.right_hand),
            ] {
                assert!(
                    residual < HAND_CLOSURE,
                    "{sport:?} step {step}: the {side} hand is {:.4} mm off its grip",
                    residual * 1e3
                );
            }
            assert!(residuals.pelvis < 1e-9, "{sport:?} step {step}: pelvis");
        }
    }
}

#[test]
fn nothing_jumps_between_steps() {
    let (_, solver) = athlete();
    const NAMES: [&str; 6] = [
        "left wrist",
        "left grip",
        "left shoulder",
        "right wrist",
        "right grip",
        "right shoulder",
    ];
    for sport in SPORTS {
        let mut previous = tracked(&solver, sport, &pose(&solver, sport, 0));
        for step in 1..=STEPS {
            let current = tracked(&solver, sport, &pose(&solver, sport, step));
            for (index, name) in NAMES.into_iter().enumerate() {
                let moved = distance(previous[index], current[index]);
                assert!(
                    moved < STEP_BOUND,
                    "{sport:?} step {step}: the {name} moved {:.2} mm",
                    moved * 1e3
                );
            }
            previous = current;
        }
    }
}

#[test]
fn elbows_and_knees_stay_inside_their_range() {
    let (_, solver) = athlete();
    for sport in SPORTS {
        for step in 0..=STEPS {
            let flexion = pose(&solver, sport, step).flexion;
            for elbow in flexion.elbows {
                assert!(
                    (0.0..=ELBOW_FLEXION.max.0).contains(&elbow.0),
                    "{sport:?} step {step}: elbow {:.1}°",
                    elbow.degrees()
                );
            }
            for knee in flexion.knees {
                assert!(
                    (0.0..=KNEE_FLEXION.max.0).contains(&knee.0),
                    "{sport:?} step {step}: knee {:.1}°",
                    knee.degrees()
                );
            }
        }
    }
}

/// BikeErg: the hip hinge leans the trunk forward until the arms reach the
/// bar, and never past the cited torso bound. The torso is measured on the
/// posed skeleton, from the midpoint of the hip joints to the midpoint of
/// the shoulder joints, against the horizontal.
#[test]
fn the_bike_hinge_keeps_the_torso_inside_its_bound() {
    let (_, solver) = athlete();
    let mut hinge = (f64::MAX, f64::MIN);
    let mut torso = (f64::MAX, f64::MIN);
    for step in 0..=STEPS {
        let posed = pose(&solver, Sport::Bike, step);
        let angle = posed.hip_hinge.expect("the BikeErg hinge").0;
        hinge = (hinge.0.min(angle), hinge.1.max(angle));
        let (position, _) = world(&posed);
        let middle = |a: BoneRole, b: BoneRole| {
            let (a, b) = (position[a.index()], position[b.index()]);
            [
                (a[0] + b[0]) / 2.0,
                (a[1] + b[1]) / 2.0,
                (a[2] + b[2]) / 2.0,
            ]
        };
        let hip = middle(BoneRole::LeftUpperLeg, BoneRole::RightUpperLeg);
        let shoulder = middle(BoneRole::LeftUpperArm, BoneRole::RightUpperArm);
        let rise = (shoulder[1] - hip[1]).atan2((shoulder[2] - hip[2]).abs());
        torso = (torso.0.min(rise), torso.1.max(rise));
    }
    eprintln!(
        "BikeErg hinge {:.2} to {:.2} degrees, torso {:.2} to {:.2} degrees",
        hinge.0.to_degrees(),
        hinge.1.to_degrees(),
        torso.0.to_degrees(),
        torso.1.to_degrees()
    );
    assert!(
        hinge.0 > 0.0,
        "this athlete's arms need the hinge on every step"
    );
    assert!(
        torso.0 >= BIKE_MIN_TORSO_ANGLE.0 - 1e-9,
        "torso {:.2}°",
        torso.0.to_degrees()
    );
}

/// The solver keeps no state between frames: a step posed after a scrub
/// backwards, or on its own, is the step posed in order, bit for bit.
#[test]
fn a_step_does_not_depend_on_the_steps_before_it() {
    let (_, solver) = athlete();
    for sport in SPORTS {
        let steps: Vec<u32> = (0..=STEPS).step_by(97).collect();
        let forward: Vec<_> = steps
            .iter()
            .map(|&step| pose(&solver, sport, step).locals)
            .collect();
        let backward: Vec<_> = steps
            .iter()
            .rev()
            .map(|&step| pose(&solver, sport, step).locals)
            .collect();
        for (a, b) in forward.iter().zip(backward.iter().rev()) {
            assert_eq!(a, b, "{sport:?}");
        }
        let alone = BodySolver::new(&read_athlete(GLB, CONTRACT).expect("the athlete"))
            .expect("the body solver");
        assert_eq!(
            pose(&alone, sport, 1234).locals,
            pose(&solver, sport, 1234).locals
        );
    }
}

/// The closure seats eight digits of ten on the RowErg (the little fingers
/// hang off the end of the scull grip) and all ten on the SkiErg and the
/// BikeErg, as the record does.
#[test]
fn the_grip_seats_the_recorded_digits() {
    let (athlete, solver) = athlete();
    for (sport, contacts) in [(Sport::Rower, 4), (Sport::Skierg, 5), (Sport::Bike, 5)] {
        for side in Side::BOTH {
            let table = athlete_grip_table(&athlete, sport, side, solver.hand_frame(side))
                .expect("the grip");
            assert_eq!(table.digits, 5, "{sport:?} {side:?}");
            assert_eq!(table.contacts, contacts, "{sport:?} {side:?}");
        }
    }
}

/// SkiErg: the thumb lies along the pole toward the top of the grip, never
/// toward the tip. The web's opposition (1.75 rad) folds it the other way,
/// across the fingers; the athlete's is derived
/// (`grip::ski_thumb_toward_the_grip_top`). Measured in the hand's frame, on
/// the posed chain from the thumb's root to its last joint, against the
/// pole's direction toward the top of the grip.
#[test]
fn the_skierg_thumb_lies_toward_the_grip_top() {
    use rowplay_core::replay::ski_equipment::POLE_THUMB_OPPOSE;
    use rowplay_viewmodel::replay::athlete::{Digit, Segment};
    let (athlete, solver) = athlete();
    for side in Side::BOTH {
        let frame = solver.hand_frame(side);
        let table = athlete_grip_table(&athlete, Sport::Skierg, side, frame).expect("the grip");
        let hand = athlete.joint(BoneRole::sided(side, Limb::Hand));
        let thumb = |segment| {
            athlete
                .helper(side, Some(Digit::Thumb), segment)
                .expect("the thumb")
        };
        // Each joint's position in the hand's frame, with the grip's
        // rotations on the helpers it poses.
        let in_hand = |joint: usize| {
            let mut path = vec![joint];
            while let Some(parent) = athlete.joints[*path.last().expect("a joint")].parent {
                if parent == hand {
                    break;
                }
                path.push(parent);
            }
            let mut position = [0.0; 3];
            let mut rotation = [0.0, 0.0, 0.0, 1.0];
            for &node in path.iter().rev() {
                let rest = &athlete.joints[node];
                let moved = rotate_vec(rotation, rest.translation);
                position = [
                    position[0] + moved[0],
                    position[1] + moved[1],
                    position[2] + moved[2],
                ];
                let local = table
                    .poses
                    .iter()
                    .find(|(name, _)| *name == rest.name)
                    .map_or(rest.rotation, |(_, rotation)| *rotation);
                rotation = quat_mul(rotation, local);
            }
            position
        };
        let (root, last) = (
            in_hand(thumb(Segment::Proximal)),
            in_hand(thumb(Segment::Distal)),
        );
        let along = [last[0] - root[0], last[1] - root[1], last[2] - root[2]];
        let top = frame.thumbward(side.sign());
        let cosine =
            (along[0] * top[0] + along[1] * top[1] + along[2] * top[2]) / distance(along, [0.0; 3]);
        let oppose = ski_thumb_toward_the_grip_top(
            &athlete_hand_chains(&athlete, side).expect("the hand"),
            side,
            frame,
            &closure_options(Sport::Skierg, side.sign()),
        )
        .expect("an opposition that seats the thumb");
        eprintln!(
            "{side:?} thumb: opposition {oppose:.4} rad, cosine to the top of the grip {cosine:.3}"
        );
        assert!(
            cosine > 0.5,
            "{side:?}: the thumb's cosine to the top of the grip is {cosine:.3}"
        );
        assert_eq!(table.contacts, 5, "{side:?}: the thumb still seats");
        assert!(
            (POLE_THUMB_OPPOSE - 1.75).abs() < 1e-12,
            "the web's value is kept for V4"
        );
    }
}

/// The skin's locals carry the solved bones and the grip's helpers, and the
/// rest of the skeleton at rest.
#[test]
fn the_skin_carries_the_body_and_the_grip() {
    let (athlete, solver) = athlete();
    let posed = pose(&solver, Sport::Rower, 300);
    let grips = Side::BOTH.map(|side| {
        athlete_grip_table(&athlete, Sport::Rower, side, solver.hand_frame(side)).expect("the grip")
    });
    let locals = skin_locals(&athlete, &posed, &grips);
    assert_eq!(locals.len(), athlete.joints.len());
    for role in BoneRole::ALL {
        assert_eq!(locals[athlete.joint(role)], posed.locals[role.index()]);
    }
    for (helper, rotation) in grips.iter().flat_map(|grip| grip.poses.iter()) {
        let joint = athlete.joint_index(helper).expect("the helper");
        assert_eq!(locals[joint].rotation, *rotation);
        assert_eq!(locals[joint].translation, athlete.joints[joint].translation);
    }
}

/// The web hero's reach and BikeErg extension, measured on the vendored V4
/// athlete, which is the web hero. The reach is upper arm plus forearm at
/// rest plus the hand offset the web's arm closes on for the sport
/// (`gripEffectorOffsets`: the channel centre on the RowErg and the BikeErg,
/// the fist centre on the SkiErg). The extension is the most of that reach
/// the web's own BikeErg motion uses: the clip's shoulders to the bar. This
/// test goes when the V4 athlete leaves the repository; the constants stay,
/// with this derivation in their history.
#[test]
fn the_reference_reach_is_the_web_heros_measured_reach() {
    const V4_GLB: &[u8] = include_bytes!("../../../assets/replay/rowplay-athlete-v4.glb");
    const V4_CONTRACT: &str =
        include_str!("../../../assets/replay/rowplay-athlete-v4.contract.json");
    let hero = read_v4(V4_GLB, V4_CONTRACT).expect("the V4 athlete");
    let joint = |name: &str| hero.joint_index(name).expect(name);
    let length = |v: [f64; 3]| distance(v, [0.0; 3]);
    let mut reach = [[0.0; 2]; 3];
    for (slot, (side, sign)) in [("Left", -1.0), ("Right", 1.0)].into_iter().enumerate() {
        let forearm = &hero.joints[joint(&format!("v4{side}Forearm"))];
        let hand = &hero.joints[joint(&format!("v4{side}Hand"))];
        assert_eq!(forearm.scale, [1.0; 3]);
        assert_eq!(hand.scale, [1.0; 3]);
        let structural = length(forearm.translation) + length(hand.translation);
        let fist = [
            sign * HAND_FIST_CENTRE[0],
            HAND_FIST_CENTRE[1],
            HAND_FIST_CENTRE[2],
        ];
        for (index, offset) in [
            hand_channel_centre(SCULL_GRIP_RADIUS, sign),
            fist,
            hand_channel_centre(HOOD_RADIUS, sign),
        ]
        .into_iter()
        .enumerate()
        {
            reach[index][slot] = structural + length(offset);
        }
    }
    for (index, sport) in SPORTS.into_iter().enumerate() {
        for value in reach[index] {
            assert!(
                (value - reference_arm_reach(sport)).abs() < 1e-12,
                "{sport:?}: {value}"
            );
        }
    }

    let solver = PoseSolver::new(&hero).expect("the V4 solver");
    let clip = hero.clip_for("bike").expect("the BikeErg clip");
    let shoulders = [joint("v4LeftUpperArm"), joint("v4RightUpperArm")];
    let mut extension = 0.0f64;
    for step in 0..=STEPS {
        let at = f64::from(step);
        let stroke = fallback_stroke_pose(
            Sport::Bike,
            at / f64::from(STEPS) * std::f64::consts::TAU,
            30.0,
        );
        let rig = solve_rig_pose(Sport::Bike, &stroke, at * 3.0, false);
        let targets = rig_targets(&rig);
        let time = clip_fraction(
            stroke.cycle_frac,
            stroke.phase,
            stroke.drive_frac,
            clip.drive_end,
        ) * f64::from(clip.duration);
        let frames = grip_frames(
            Sport::Bike,
            &rig,
            targets.poles,
            warped_cycle(stroke.warped_phase),
        );
        let posed = solver.pose(
            &hero,
            Sport::Bike,
            clip,
            time,
            &targets.contacts,
            &frames,
            None,
            None,
        );
        let mut position = vec![[0.0; 3]; hero.joints.len()];
        let mut rotation = vec![[0.0, 0.0, 0.0, 1.0]; hero.joints.len()];
        for (index, joint) in hero.joints.iter().enumerate() {
            let local = &posed.locals[index];
            let (p, r) = match joint.parent {
                None => (local.translation, local.rotation),
                Some(parent) => {
                    assert!(parent < index, "the V4 joints are in hierarchy order");
                    let moved = rotate_vec(rotation[parent], local.translation);
                    let base = position[parent];
                    (
                        [base[0] + moved[0], base[1] + moved[1], base[2] + moved[2]],
                        quat_mul(rotation[parent], local.rotation),
                    )
                }
            };
            position[index] = p;
            rotation[index] = r;
        }
        for (slot, hand) in [targets.contacts.left_hand, targets.contacts.right_hand]
            .into_iter()
            .enumerate()
        {
            extension = extension.max(distance(hand, position[shoulders[slot]]) / reach[2][slot]);
        }
    }
    assert!(
        (extension - BIKE_REFERENCE_EXTENSION).abs() < 1e-9,
        "{extension}"
    );
}
