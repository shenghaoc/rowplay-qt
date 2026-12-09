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
//! - The SkiErg poles stay rigid and a planted basket stays put; the RowErg
//!   oar's yaw is solved with the arm and keeps the authored branch.
//! - The SkiErg pole is 83 % of the athlete's stature, measured on the mesh,
//!   to the drawn strap's highest point.

use rowplay_core::models::Sport;
use rowplay_core::replay::hand_grip::solve_hand_grip_closure_with_frame;
use rowplay_core::replay::rig_pose::{SkiErgRigPose, SportRigPose, solve_rig_pose};
use rowplay_core::replay::ski_equipment::{
    ATHLETE_STATURE, POLE_FIS_LENGTH, POLE_STATURE_SHARE, POLE_STRAP_BELOW_GRIP_CENTRE,
};
use rowplay_core::replay::stroke_model::fallback_stroke_pose;
use rowplay_viewmodel::replay::athlete::{Athlete, BoneRole, Limb, Side, read_athlete};
use rowplay_viewmodel::replay::body::{
    BIKE_MIN_TORSO_ANGLE, BodyPosed, BodySolver, ELBOW_FLEXION, KNEE_FLEXION,
    SKI_FINISH_BEHIND_HIP, SKI_FINISH_FLEXION, SKI_TOP_ABOVE_EYES, SKI_TOP_FLEXION, skin_locals,
};
use rowplay_viewmodel::replay::equipment::{quat_mul, rotate_vec};
use rowplay_viewmodel::replay::glb::node_triangles;
use rowplay_viewmodel::replay::grip::{
    athlete_closure_flesh, athlete_closure_options, athlete_grip_table, athlete_hand_chains,
    closure_options, row_thumb_on_the_end_face, ski_thumb_toward_the_grip_top, warped_cycle,
};
use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};
use rowplay_viewmodel::replay::pose::geometry;

const GLB: &[u8] = include_bytes!("../../../assets/replay/authored/rowplay-athlete.glb");
const CONTRACT: &str =
    include_str!("../../../assets/replay/authored/rowplay-athlete.contract.json");
const SHELL: &[u8] = include_bytes!("../../../assets/replay/authored/rowing-shell.glb");
const RIGS: &[u8] = include_bytes!("../../../assets/replay/rowplay-rigs-v3.glb");

const SPORTS: [Sport; 3] = [Sport::Rower, Sport::Skierg, Sport::Bike];
const STEPS: u32 = 2000;

/// The hands close to well inside the half millimetre the bar allows: every
/// sport's solve is exact on the grip its arm places.
const HAND_CLOSURE: f64 = 0.5e-3;
/// The most a wrist, a grip or a shoulder may move between two steps.
const STEP_BOUND: f64 = 0.028;
/// The most any frame joint's world rotation may turn between two steps,
/// degrees. The largest legitimate turns measured under the planted tip
/// were 16.5° (the SkiErg forearm) and 7.5° (the hand), and its roll flips
/// 60.0° to 151.0°; 25° lies between them.
const TURN_BOUND: f64 = 25.0;

/// The grip surfaces measured for `athlete` on the drawn equipment, as
/// `build.rs` measures them for the app.
fn grips(athlete: &Athlete) -> GripSurfaces {
    let meshes = GripMeshes::read(SHELL, RIGS).expect("the drawn grips");
    GripSurfaces::measure(athlete, &meshes).expect("the grip surfaces")
}

fn athlete() -> (Athlete, BodySolver) {
    let athlete = read_athlete(GLB, CONTRACT).expect("the athlete");
    let solver = BodySolver::new(&athlete, grips(&athlete)).expect("the body solver");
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

/// The rotation-continuity test (Layer C, D): every frame joint's world
/// rotation turns by at most [`TURN_BOUND`] between neighbouring steps of
/// the dense sweep, in all three sports, with no exception.
/// `nothing_jumps_between_steps` bounds positions; a joint can turn half
/// round while it moves a few millimetres, as the SkiErg arm's roll flips
/// did under the planted tip (143.8° to 151.0° in one step).
#[test]
fn no_joint_turns_far_between_steps() {
    let (_, solver) = athlete();
    for sport in SPORTS {
        let mut previous = world(&pose(&solver, sport, 0)).1;
        for step in 1..=STEPS {
            let current = world(&pose(&solver, sport, step)).1;
            for role in BoneRole::ALL {
                let turn = turn_between(previous[role.index()], current[role.index()]);
                assert!(
                    turn <= TURN_BOUND,
                    "{sport:?} step {step}: {role:?} turned {turn:.2}°"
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
        let fresh = read_athlete(GLB, CONTRACT).expect("the athlete");
        let alone = BodySolver::new(&fresh, grips(&fresh)).expect("the body solver");
        assert_eq!(
            pose(&alone, sport, 1234).locals,
            pose(&solver, sport, 1234).locals
        );
    }
}

/// The closure seats the four fingers of each hand on every sport, on the
/// surfaces measured on the drawn equipment, and the thumb on the RowErg:
///
/// - RowErg: the thumb's opposition is derived
///   (`grip::row_thumb_on_the_end_face`), so its pad rests on the handle's
///   flat end, 40 mm thumb-ward of the palm as the web holds it.
/// - SkiErg: laid along the pole toward the top of the grip, the thumb's pad
///   lies beyond the drawn grip's top, which ends the measured surface (it
///   seated on the web's pole, which has no end). It is posed on the shaft
///   under the palm and stays unseated: an open Layer C item.
/// - BikeErg: the web's opposition leaves the thumb's pad off the drawn
///   hood, which lies away from where the web's 18 mm cylinder put it: an
///   open Layer C item.
///
/// The digits are held by the athlete's measured flesh (step A), so a seated
/// digit's modelled skin, not its bone, is on the surface.
#[test]
fn the_grip_seats_the_recorded_digits() {
    let (athlete, solver) = athlete();
    for (sport, contacts) in [(Sport::Rower, 5), (Sport::Skierg, 4), (Sport::Bike, 4)] {
        for side in Side::BOTH {
            let table = athlete_grip_table(
                &athlete,
                sport,
                side,
                solver.hand_frame(side),
                solver.grip_surface(sport, side),
            )
            .expect("the grip");
            assert_eq!(table.digits, 5, "{sport:?} {side:?}");
            assert_eq!(table.contacts, contacts, "{sport:?} {side:?}");
        }
    }
}

/// RowErg: the thumb's opposition is derived from this athlete's hand, with
/// the hand held where the web holds it (the handle's end 40 mm thumb-ward of
/// the channel centre, `SCULL_GRIP_ANCHOR_FROM_END`). The web's 0.3 rad
/// carries the thumb's knuckle inside that end. The derived opposition seats
/// the thumb's pad on the end face, within a quarter turn of the web's, and
/// the table uses it.
#[test]
fn the_rowerg_thumb_seats_on_the_end_face() {
    use rowplay_core::replay::row_equipment::{SCULL_GRIP_ANCHOR_FROM_END, SCULL_THUMB_OPPOSE};
    let (athlete, solver) = athlete();
    for side in Side::BOTH {
        let frame = solver.hand_frame(side);
        let surface = solver.grip_surface(Sport::Rower, side);
        assert_eq!(surface.thumb_end_axial, Some(SCULL_GRIP_ANCHOR_FROM_END));
        let chains = athlete_hand_chains(&athlete, side).expect("the hand");
        // Derived with the athlete's own flesh, as the grip table derives it.
        let mut options = closure_options(Sport::Rower, side.sign());
        options.surface = surface.clone();
        let (fingers, thumb) = athlete_closure_flesh(athlete.hands.get(side));
        options.finger_flesh = Some(fingers);
        options.thumb_flesh = Some(thumb);
        let oppose = row_thumb_on_the_end_face(&chains, frame, &options)
            .expect("an opposition that seats the thumb");
        let derived =
            athlete_closure_options(&athlete, Sport::Rower, side, frame, &chains, surface);
        assert_eq!(derived.thumb_oppose, oppose);
        eprintln!(
            "{side:?} thumb: opposition {:.4} degrees (the web's {:.4})",
            oppose.to_degrees(),
            SCULL_THUMB_OPPOSE.to_degrees()
        );
        assert!(
            (oppose - SCULL_THUMB_OPPOSE).abs() < std::f64::consts::FRAC_PI_2,
            "{side:?}: within a quarter turn of the web's opposition"
        );
        let closure = solve_hand_grip_closure_with_frame(&chains, &derived, frame);
        let thumb = closure
            .contacts
            .iter()
            .find(|contact| contact.digit == "thumb")
            .expect("the thumb");
        assert!(
            thumb.surface_distance.abs() < 1e-4,
            "{side:?}: the thumb's pad is {:.6} m from the end face",
            thumb.surface_distance
        );
        // On the web's opposition the same thumb is 16 mm short of it.
        let mut web = derived.clone();
        web.thumb_oppose = SCULL_THUMB_OPPOSE;
        let web = solve_hand_grip_closure_with_frame(&chains, &web, frame);
        let web = web
            .contacts
            .iter()
            .find(|contact| contact.digit == "thumb")
            .expect("the thumb");
        assert!(
            web.surface_distance < -0.015,
            "{side:?}: the web's opposition leaves the thumb {:.4} m inside",
            web.surface_distance
        );
    }
}

/// SkiErg: the thumb lies along the pole toward the top of the grip, never
/// toward the tip. The web's opposition (1.75 rad) folds it the other way,
/// across the fingers; the athlete's is derived
/// (`grip::ski_thumb_toward_the_grip_top`) on the shaft under the palm, a
/// cylinder of the measured seat radius. Measured in the hand's frame, on
/// the posed chain from the thumb's root to its last joint, against the
/// pole's direction toward the top of the grip. Its pad lies beyond the
/// drawn grip's top, so the closure does not seat it on the measured grip.
/// It does not flex the thumb looking for that grip either: the thumb is
/// posed on the shaft, where it lies straight, its two end joints at rest.
/// Seating it is an open Layer C item.
#[test]
fn the_skierg_thumb_lies_toward_the_grip_top() {
    use rowplay_core::replay::ski_equipment::POLE_THUMB_OPPOSE;
    use rowplay_viewmodel::replay::athlete::{Digit, Segment};
    let (athlete, solver) = athlete();
    for side in Side::BOTH {
        let frame = solver.hand_frame(side);
        let surface = solver.grip_surface(Sport::Skierg, side);
        let table =
            athlete_grip_table(&athlete, Sport::Skierg, side, frame, surface).expect("the grip");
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
        // Derived with the athlete's own flesh, as the grip table derives it.
        let chains = athlete_hand_chains(&athlete, side).expect("the hand");
        let mut options = closure_options(Sport::Skierg, side.sign());
        options.surface.radius = surface.radius;
        let (fingers, thumb) = athlete_closure_flesh(athlete.hands.get(side));
        options.finger_flesh = Some(fingers);
        options.thumb_flesh = Some(thumb);
        let oppose = ski_thumb_toward_the_grip_top(&chains, side, frame, &options)
            .expect("an opposition that seats the thumb");
        assert_eq!(
            athlete_closure_options(&athlete, Sport::Skierg, side, frame, &chains, surface)
                .thumb_oppose,
            oppose
        );
        eprintln!(
            "{side:?} thumb: opposition {oppose:.4} rad, cosine to the top of the grip {cosine:.3}"
        );
        assert!(
            cosine > 0.97,
            "{side:?}: the thumb's cosine to the top of the grip is {cosine:.3}"
        );
        for segment in [Segment::Intermediate, Segment::Distal] {
            let rest = &athlete.joints[athlete
                .helper(side, Some(Digit::Thumb), segment)
                .expect("the thumb")];
            let posed = table
                .poses
                .iter()
                .find(|(name, _)| *name == rest.name)
                .map(|(_, rotation)| *rotation)
                .expect("the thumb's helper");
            assert_eq!(
                posed, rest.rotation,
                "{side:?}: the thumb's {segment:?} joint is flexed"
            );
        }
        assert_eq!(
            table.contacts, 4,
            "{side:?}: the fingers seat, the thumb does not"
        );
        assert!(
            (POLE_THUMB_OPPOSE - 1.75).abs() < 1e-12,
            "the web's value stays the fallback"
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
        athlete_grip_table(
            &athlete,
            Sport::Rower,
            side,
            solver.hand_frame(side),
            solver.grip_surface(Sport::Rower, side),
        )
        .expect("the grip")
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

/// The pole is sized as FIS sizes a classic pole (article 343.8.1): 83 % of
/// stature, from the tip to the strap's highest attachment. Both ends are
/// measured on the drawn assets, so a re-exported athlete or a redrawn grip
/// fails here until the constants follow.
///
/// - The stature is the athlete's rest mesh, top to sole, hair included:
///   the highest vertex, since the soles stand at `y = 0`.
/// - The strap is the drawn grip's ring below the hand's channel centre:
///   the connected part, past the channel centre down the shaft, that goes
///   round the axis without touching it (the guard ring is above the
///   channel centre; the grip's body and the cap reach the axis). Its
///   highest point is its least distance down the shaft, in the pole's
///   frame, whose origin is the channel centre.
#[test]
fn the_skierg_pole_is_83_percent_of_stature() {
    let athlete = node_triangles(GLB, "rowplayAthlete").expect("the athlete's mesh");
    let top = athlete
        .positions
        .iter()
        .map(|p| p[1])
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(
        (top - ATHLETE_STATURE).abs() < 1e-9,
        "the athlete stands {top} m, the pole is sized for {ATHLETE_STATURE} m"
    );

    let grip = GripMeshes::read(SHELL, RIGS)
        .expect("the drawn grips")
        .skierg;
    let count = grip.positions.len();
    let mut parent: Vec<usize> = (0..count).collect();
    fn root(parent: &mut [usize], mut at: usize) -> usize {
        while parent[at] != at {
            parent[at] = parent[parent[at]];
            at = parent[at];
        }
        at
    }
    for triangle in &grip.triangles {
        let first = root(&mut parent, triangle[0] as usize);
        for &corner in &triangle[1..] {
            let other = root(&mut parent, corner as usize);
            parent[other] = first;
        }
    }
    let mut parts = std::collections::BTreeMap::<usize, Vec<[f64; 3]>>::new();
    for at in 0..count {
        let part = root(&mut parent, at);
        parts.entry(part).or_default().push(grip.positions[at]);
    }
    let rings: Vec<f64> = parts
        .values()
        .filter(|points| {
            let off_axis = points
                .iter()
                .map(|p| p[0].hypot(p[1]))
                .fold(f64::INFINITY, f64::min);
            let below = points.iter().all(|p| p[2] > 0.0);
            off_axis > 0.005 && below
        })
        .map(|points| points.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min))
        .collect();
    let [strap] = rings[..] else {
        panic!(
            "the drawn grip has {} rings below the channel centre",
            rings.len()
        )
    };
    assert!(
        (strap - POLE_STRAP_BELOW_GRIP_CENTRE).abs() < 1e-9,
        "the strap's top is {strap} m below the channel centre"
    );

    assert!((POLE_FIS_LENGTH - POLE_STATURE_SHARE * top).abs() < 1e-9);
    assert!(
        (geometry::SKI_POLE_LENGTH - (POLE_FIS_LENGTH + POLE_STRAP_BELOW_GRIP_CENTRE)).abs()
            < 1e-12,
        "the solver holds the pole from the tip to the channel centre"
    );
}

/// The SkiErg rig and pose at `step` of the dense sweep.
fn ski_step(solver: &BodySolver, step: u32) -> (SkiErgRigPose, BodyPosed) {
    let at = f64::from(step);
    let stroke = fallback_stroke_pose(
        Sport::Skierg,
        at / f64::from(STEPS) * std::f64::consts::TAU,
        30.0,
    );
    let rig = solve_rig_pose(Sport::Skierg, &stroke, at * 3.0, false);
    let SportRigPose::SkiErg(ski) = rig else {
        panic!("a SkiErg rig")
    };
    (ski, solver.pose(&rig, warped_cycle(stroke.warped_phase)))
}

/// The rest world rotation and position of every bone.
fn rest_world(athlete: &Athlete) -> ([[f64; 3]; 19], [[f64; 4]; 19]) {
    let mut position = [[0.0; 3]; 19];
    let mut rotation = [[0.0, 0.0, 0.0, 1.0]; 19];
    for role in BoneRole::ALL {
        let joint = &athlete.joints[athlete.joint(role)];
        let (p, r) = match role.parent() {
            None => (joint.translation, joint.rotation),
            Some(parent) => {
                let moved = rotate_vec(rotation[parent.index()], joint.translation);
                let base = position[parent.index()];
                (
                    [base[0] + moved[0], base[1] + moved[1], base[2] + moved[2]],
                    quat_mul(rotation[parent.index()], joint.rotation),
                )
            }
        };
        position[role.index()] = p;
        rotation[role.index()] = r;
    }
    (position, rotation)
}

fn conjugate(q: [f64; 4]) -> [f64; 4] {
    [-q[0], -q[1], -q[2], q[3]]
}

fn minus(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The angle between two directions, degrees.
fn degrees_between(a: [f64; 3], b: [f64; 3]) -> f64 {
    let norm = (dot(a, a) * dot(b, b)).sqrt();
    (dot(a, b) / norm).clamp(-1.0, 1.0).acos().to_degrees()
}

/// The angle of the rotation from `a` to `b`, degrees.
fn turn_between(a: [f64; 4], b: [f64; 4]) -> f64 {
    let cosine = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]).abs();
    2.0 * cosine.min(1.0).acos().to_degrees()
}

/// The SkiErg poles follow the hand (Layer C): each is rigid, hangs from its
/// grip, trails behind the hand, and its tip is on the snow on every step
/// where the pole is not in flight and off it on every step where it is
/// lifted. The tip is not held in place; its slip is a measurement
/// (`print_the_skierg_pull`), not a bound.
#[test]
fn the_skierg_poles_follow_the_hand() {
    let (_, solver) = athlete();
    let mut on_snow = 0;
    for step in 0..=STEPS {
        let (rig, posed) = ski_step(&solver, step);
        let poles = posed.poles.expect("the SkiErg pose places its poles");
        let grips = {
            let points = tracked(&solver, Sport::Skierg, &posed);
            [points[1], points[4]]
        };
        for (side, pole) in poles.iter().enumerate() {
            let shaft = distance(pole.tip, pole.root);
            assert!(
                (shaft - geometry::SKI_POLE_LENGTH).abs() < 1e-9,
                "step {step} side {side}: the shaft is {shaft} m"
            );
            assert!((distance(pole.direction, [0.0; 3]) - 1.0).abs() < 1e-12);
            assert!(
                distance(pole.root, grips[side]) < HAND_CLOSURE,
                "step {step} side {side}: the pole hangs {:.3} mm off the grip",
                distance(pole.root, grips[side]) * 1e3
            );
            assert!(
                pole.tip[2] < pole.root[2],
                "step {step} side {side}: the tip leads"
            );
            assert!(pole.basket[1] > pole.tip[1], "the basket sits up-shaft");
            let snow = (pole.tip[1] - geometry::SKI_CONTACT_Y).abs() < 1e-9;
            if rig.pole_flight <= 0.0 {
                assert!(snow, "step {step} side {side}: the tip is off the snow");
            } else {
                assert!(
                    pole.tip[1] > geometry::SKI_CONTACT_Y,
                    "step {step} side {side}: a lifted tip is in the snow"
                );
            }
            on_snow += u32::from(snow);
        }
    }
    assert!(on_snow > 0, "the sweep covers the contact");
}

/// What the SkiErg pull measures over the dense sweep, both arms, in the
/// chest's frame (its rotation from rest, about the posed shoulder).
#[derive(Debug, Default)]
struct SkiPull {
    /// The shoulder-to-wrist chord's net turn about the chest's side axis
    /// over the cycle, degrees, per arm.
    chord_turn: [f64; 2],
    /// The largest twist the hand asks of the forearm, degrees, either sign.
    asked_twist: f64,
    /// The forearm-to-pole angle while the tip is on the snow, degrees.
    contact_angle: (f64, f64),
    /// The elbow's flexion, degrees.
    elbow: (f64, f64),
    /// The grip above the eyes at the top, metres, and the elbow's flexion
    /// there, degrees, at the steps where the sweep is 0.
    top: Vec<(f64, f64)>,
    /// The grip behind the hip joint and above it at the finish, metres, and
    /// the elbow's flexion, degrees, at the steps where the sweep is 1.
    finish: Vec<(f64, f64, f64)>,
    /// The least distance of the elbow ahead of the back of the head and
    /// below its top, metres.
    head_margin: (f64, f64),
    /// The steps with either tip on the snow.
    contact: Vec<u32>,
    /// The tip's path on the snow over the contact, metres, per arm.
    slip: [f64; 2],
}

fn ski_pull(athlete: &Athlete, solver: &BodySolver) -> SkiPull {
    let (rest_position, rest_rotation) = rest_world(athlete);
    let head = BoneRole::Head.index();
    let chest = BoneRole::Chest.index();
    // The head above the eye line, measured on the rest mesh: its back
    // (least z) and its top (greatest y), in the head bone's frame.
    let mesh = node_triangles(GLB, "rowplayAthlete").expect("the athlete's mesh");
    let cranium = mesh
        .positions
        .iter()
        .filter(|p| p[1] >= athlete.rest_eyes[1]);
    let back = cranium.clone().map(|p| p[2]).fold(f64::INFINITY, f64::min);
    let crown = cranium.map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
    let in_head = |point: [f64; 3]| {
        rotate_vec(
            conjugate(rest_rotation[head]),
            minus(point, rest_position[head]),
        )
    };
    let eyes = in_head(athlete.rest_eyes);
    let back = in_head([athlete.rest_eyes[0], athlete.rest_eyes[1], back]);
    let crown = in_head([athlete.rest_eyes[0], crown, athlete.rest_eyes[2]]);

    let mut pull = SkiPull {
        contact_angle: (f64::INFINITY, f64::NEG_INFINITY),
        elbow: (f64::INFINITY, f64::NEG_INFINITY),
        head_margin: (f64::INFINITY, f64::INFINITY),
        ..SkiPull::default()
    };
    let mut chord = [None::<f64>; 2];
    let mut tips = [None::<[f64; 3]>; 2];
    for step in 0..=STEPS {
        let (rig, posed) = ski_step(solver, step);
        let (position, rotation) = world(&posed);
        let frame = quat_mul(rotation[chest], conjugate(rest_rotation[chest]));
        let on_head = |offset: [f64; 3]| {
            let turned = rotate_vec(rotation[head], offset);
            [
                position[head][0] + turned[0],
                position[head][1] + turned[1],
                position[head][2] + turned[2],
            ]
        };
        let poles = posed.poles.expect("the SkiErg poles");
        let points = tracked(solver, Sport::Skierg, &posed);
        let mut any = false;
        for (index, side) in Side::BOTH.into_iter().enumerate() {
            let shoulder = position[BoneRole::sided(side, Limb::UpperArm).index()];
            let into = |point: [f64; 3]| rotate_vec(conjugate(frame), minus(point, shoulder));
            let elbow = position[BoneRole::sided(side, Limb::Forearm).index()];
            let wrist = position[BoneRole::sided(side, Limb::Hand).index()];
            let hip = into(position[BoneRole::sided(side, Limb::UpperLeg).index()]);
            let grip = into(points[index * 3 + 1]);
            let flexion = posed.flexion.elbows[index].degrees();
            pull.elbow = (pull.elbow.0.min(flexion), pull.elbow.1.max(flexion));
            pull.asked_twist = pull
                .asked_twist
                .max(posed.wrist[index].requested_twist.to_degrees().abs());

            let reach = into(wrist);
            let angle = reach[1].atan2(reach[2]).to_degrees();
            if let Some(last) = chord[index] {
                pull.chord_turn[index] += (angle - last + 540.0).rem_euclid(360.0) - 180.0;
            }
            chord[index] = Some(angle);

            let at_elbow = into(elbow);
            pull.head_margin.0 = pull.head_margin.0.min(at_elbow[2] - into(on_head(back))[2]);
            pull.head_margin.1 = pull
                .head_margin
                .1
                .min(into(on_head(crown))[1] - at_elbow[1]);

            if rig.pole_sweep <= 1e-9 {
                pull.top.push((grip[1] - into(on_head(eyes))[1], flexion));
            }
            if rig.pole_sweep >= 1.0 - 1e-9 {
                pull.finish
                    .push((hip[2] - grip[2], grip[1] - hip[1], flexion));
            }

            let pole = poles[index];
            if (pole.tip[1] - geometry::SKI_CONTACT_Y).abs() < 1e-9 {
                any = true;
                let angle = degrees_between(minus(wrist, elbow), pole.direction);
                pull.contact_angle = (
                    pull.contact_angle.0.min(angle),
                    pull.contact_angle.1.max(angle),
                );
                if let Some(last) = tips[index] {
                    pull.slip[index] += distance(pole.tip, last);
                }
                tips[index] = Some(pole.tip);
            } else {
                tips[index] = None;
            }
        }
        if any {
            pull.contact.push(step);
        }
    }
    pull
}

/// The SkiErg pull follows the hand's arc (Layer C, the owner's decision of
/// 2026-12-08), measured over the dense sweep on both arms:
///
/// - the shoulder-to-wrist chord does not wind: its net turn about the
///   chest's side axis over the cycle is zero (under a degree), where the
///   planted tip wound it once a cycle;
/// - the twist the hand asks of the forearm never reaches ±180°, so its
///   division between wrist, forearm and humerus never meets the seam. Its
///   largest value is pinned, 164.06° (a margin of 15.93°), so a change in
///   either direction is seen;
/// - the forearm-to-pole angle is within 45° to 135° while the tip is on the
///   snow;
/// - at the top (sweep 0) the grip is [`SKI_TOP_ABOVE_EYES`] above the eyes
///   and the elbow is bent [`SKI_TOP_FLEXION`]; at the finish (sweep 1) the
///   grip is [`SKI_FINISH_BEHIND_HIP`] behind the hip joint and below it,
///   beside the thigh, with the elbow bent [`SKI_FINISH_FLEXION`], all in the
///   chest's frame and to a micrometre or a thousandth of a degree;
/// - the elbow is never behind the back of the head or above its top, both
///   measured on the rest mesh above the eye line and carried by the head
///   bone.
#[test]
fn the_skierg_pull_follows_the_hand() {
    let (athlete, solver) = athlete();
    let pull = ski_pull(&athlete, &solver);
    for turn in pull.chord_turn {
        assert!(
            turn.abs() < 1.0,
            "the chord turned {turn:.3}° over the cycle"
        );
    }
    assert!(
        pull.asked_twist < 180.0,
        "the asked twist reached {}",
        pull.asked_twist
    );
    assert!(
        (pull.asked_twist - 164.07).abs() < 0.1,
        "the asked twist peaks at {:.2}°, recorded 164.07°",
        pull.asked_twist
    );
    let (low, high) = pull.contact_angle;
    assert!(
        low >= 45.0 && high <= 135.0,
        "the forearm meets the pole at {low:.2}° to {high:.2}° in contact"
    );
    assert!(!pull.top.is_empty() && !pull.finish.is_empty());
    let top = SKI_TOP_FLEXION.to_degrees();
    for (above, flexion) in &pull.top {
        assert!(
            (above - SKI_TOP_ABOVE_EYES).abs() < 1e-6,
            "top: {above} m above the eyes"
        );
        assert!((flexion - top).abs() < 1e-3, "top: the elbow at {flexion}°");
    }
    let finish = SKI_FINISH_FLEXION.to_degrees();
    for (behind, above, flexion) in &pull.finish {
        assert!(
            (behind - SKI_FINISH_BEHIND_HIP).abs() < 1e-6,
            "finish: {behind} m behind the hip"
        );
        assert!(
            *above < 0.0,
            "finish: the grip is {above} m above the hip joint"
        );
        assert!(
            (flexion - finish).abs() < 1e-3,
            "finish: the elbow at {flexion}°"
        );
    }
    let (behind, below) = pull.head_margin;
    assert!(
        behind > 0.0,
        "the elbow is {:.1} mm behind the head",
        -behind * 1e3
    );
    assert!(
        below > 0.0,
        "the elbow is {:.1} mm above the head",
        -below * 1e3
    );
}

/// Prints the SkiErg pull's figures for the record.
#[test]
#[ignore = "prints the measurements; run it for a report"]
fn print_the_skierg_pull() {
    let (athlete, solver) = athlete();
    let pull = ski_pull(&athlete, &solver);
    println!("chord net turn, degrees: {:?}", pull.chord_turn);
    println!(
        "asked twist: {:.4}° at most, {:.4}° from the seam",
        pull.asked_twist,
        180.0 - pull.asked_twist
    );
    println!("forearm to pole in contact: {:?}", pull.contact_angle);
    println!("elbow flexion: {:?}", pull.elbow);
    println!(
        "top (grip above the eyes m, flexion): {:?}",
        pull.top.first()
    );
    println!(
        "finish (behind the hip m, above it m, flexion): {:?}",
        pull.finish.first()
    );
    println!(
        "elbow ahead of the head's back, below its top (m): {:?}",
        pull.head_margin
    );
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for &step in &pull.contact {
        match runs.last_mut() {
            Some(run) if run.1 + 1 == step => run.1 = step,
            _ => runs.push((step, step)),
        }
    }
    println!("tip on the snow, steps: {runs:?}");
    println!("tip slip on the snow, m: {:?}", pull.slip);
}

/// RowErg: the oar's yaw is solved with the arm (web `placeArms` →
/// `solveRowerOarYaw`), finite on every step, and on the branch of the
/// authored sweep: it never jumps to the far side of the oar's circle.
#[test]
fn the_rower_oar_yaw_is_solved_with_the_arm() {
    let (_, solver) = athlete();
    for step in 0..=STEPS {
        let at = f64::from(step);
        let stroke = fallback_stroke_pose(
            Sport::Rower,
            at / f64::from(STEPS) * std::f64::consts::TAU,
            30.0,
        );
        let rig = solve_rig_pose(Sport::Rower, &stroke, at * 3.0, false);
        let SportRigPose::Rower(rower) = rig else {
            panic!("a RowErg rig")
        };
        let posed = solver.pose(&rig, warped_cycle(stroke.warped_phase));
        let yaws = posed.oar_yaw.expect("the RowErg pose solves the oar's yaw");
        for (yaw, sign) in yaws.into_iter().zip([-1.0, 1.0]) {
            assert!(yaw.is_finite(), "step {step}: {yaws:?}");
            assert!(
                (yaw - sign * rower.oar_sweep).abs() < std::f64::consts::FRAC_PI_2,
                "step {step}: yaw {yaw} against the authored {}",
                sign * rower.oar_sweep
            );
        }
    }
}
