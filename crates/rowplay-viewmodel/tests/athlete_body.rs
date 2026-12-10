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
//! - The SkiErg poles stay rigid and a planted tip stays put; the RowErg
//!   oar's yaw is solved with the arm and keeps the authored branch.
//! - The SkiErg pole is 83 % of the athlete's stature, measured on the mesh,
//!   to the drawn strap's highest point.

#![warn(clippy::shadow_unrelated)]

use rowplay_core::models::Sport;
use rowplay_core::replay::hand_grip::solve_hand_grip_closure_with_frame;
use rowplay_core::replay::rig_pose::{SportRigPose, solve_rig_pose};
use rowplay_core::replay::ski_equipment::{
    ATHLETE_STATURE, POLE_FIS_LENGTH, POLE_STATURE_SHARE, POLE_STRAP_BELOW_GRIP_CENTRE,
};
use rowplay_core::replay::stroke_model::fallback_stroke_pose;
use rowplay_viewmodel::replay::athlete::{Athlete, BoneRole, Limb, Side, read_athlete};
use rowplay_viewmodel::replay::body::{
    ArmOutcome, BIKE_MIN_TORSO_ANGLE, BodyError, BodyPosed, BodySolver, ELBOW_FLEXION,
    KNEE_FLEXION, skin_locals,
};
use rowplay_viewmodel::replay::equipment::{quat_mul, rotate_vec};
use rowplay_viewmodel::replay::glb::node_triangles;
use rowplay_viewmodel::replay::grip::{
    athlete_closure_flesh, athlete_closure_options, athlete_grip_table, athlete_hand_chains,
    closure_options, row_thumb_on_the_end_face, ski_thumb_toward_the_grip_top, warped_cycle,
};
use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};
use rowplay_viewmodel::replay::pose::{PolePlacement, geometry};
use rowplay_viewmodel::replay::ski_pole::{SKI_POLE_AGREEMENT, measure_pole};

const GLB: &[u8] = include_bytes!("../../../assets/replay/authored/rowplay-athlete.glb");
const SHELL: &[u8] = include_bytes!("../../../assets/replay/authored/rowing-shell.glb");
const POLE: &[u8] = include_bytes!("../../../assets/replay/authored/ski-pole.glb");
const RIGS: &[u8] = include_bytes!("../../../assets/replay/rowplay-rigs-v3.glb");

const SPORTS: [Sport; 3] = [Sport::Rower, Sport::Skierg, Sport::Bike];
const STEPS: u32 = 2000;

/// The hands close to well inside the half millimetre the bar allows: every
/// solve is exact (the SkiErg's arm IK closes on the pole's grip).
const HAND_CLOSURE: f64 = 0.5e-3;
/// The most a wrist, a grip or a shoulder may move between two steps.
const STEP_BOUND: f64 = 0.028;

/// The grip surfaces measured for `athlete` on the drawn equipment, as
/// `build.rs` measures them for the app.
fn grips(athlete: &Athlete) -> GripSurfaces {
    let meshes = GripMeshes::read(SHELL, POLE, RIGS).expect("the drawn grips");
    GripSurfaces::measure(athlete, &meshes).expect("the grip surfaces")
}

fn athlete() -> (Athlete, BodySolver) {
    let athlete = read_athlete(GLB).expect("the athlete");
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
            // The SkiErg's clip alone places its hips: no pelvis contact.
            match residuals.pelvis {
                None => assert_eq!(sport, Sport::Skierg, "step {step}: no pelvis"),
                Some(pelvis) => {
                    assert_ne!(sport, Sport::Skierg, "step {step}: a pelvis contact");
                    assert!(pelvis < 1e-9, "{sport:?} step {step}: pelvis");
                }
            }
        }
    }
}

/// The soles reach their targets on every step: the RowErg's footboard
/// target (`pose::geometry::ROW_FOOT`) is inside the leg's reach at full
/// extension, and so are the SkiErg's and the BikeErg's. The tolerance is the
/// hands' (0.5 mm), so a target set past the straight leg fails here.
#[test]
fn the_soles_reach_their_targets_on_every_step() {
    let (_, solver) = athlete();
    for sport in SPORTS {
        let mut most: f64 = 0.0;
        for step in 0..=STEPS {
            let residuals = pose(&solver, sport, step).residuals;
            for residual in [residuals.left_foot, residuals.right_foot] {
                most = most.max(residual);
            }
        }
        assert!(
            most < HAND_CLOSURE,
            "{sport:?}: a sole is {:.4} mm off its target",
            most * 1e3
        );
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
                    (0.0..=ELBOW_FLEXION.most.0).contains(&elbow.0),
                    "{sport:?} step {step}: elbow {:.1}°",
                    elbow.degrees()
                );
            }
            for knee in flexion.knees {
                assert!(
                    (0.0..=KNEE_FLEXION.most.0).contains(&knee.0),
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
        let fresh = read_athlete(GLB).expect("the athlete");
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
        let thumb_contact = closure
            .contacts
            .iter()
            .find(|contact| contact.digit == "thumb")
            .expect("the thumb");
        assert!(
            thumb_contact.surface_distance.abs() < 1e-4,
            "{side:?}: the thumb's pad is {:.6} m from the end face",
            thumb_contact.surface_distance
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
                    .map_or(rest.rotation, |(_, posed)| *posed);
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
        let (fingers, thumb_flesh) = athlete_closure_flesh(athlete.hands.get(side));
        options.finger_flesh = Some(fingers);
        options.thumb_flesh = Some(thumb_flesh);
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
/// measured on the drawn assets, so a re-exported athlete or a redrawn pole
/// fails here until the constants follow, and the solver's pole is the one
/// drawn.
///
/// - The stature is the athlete's rest mesh, top to sole, hair included:
///   the highest vertex, since the soles stand at `y = 0`.
/// - The strap's top and the tip are measured on the drawn pole
///   (`authored/ski-pole.glb`), down the shaft from the hand's channel
///   centre (`ski_pole::measure_pole`): the top of the grip's one ring below
///   the channel centre, and the far end of the shaft.
/// - The solver's pole is read from its placements over a whole SkiErg
///   cycle: the root at the channel centre, the tip one pole length down
///   the shaft and the basket its rise above the tip. Each must match the
///   drawn pole to a micrometre (`ski_pole::SKI_POLE_AGREEMENT`).
#[test]
fn the_skierg_pole_is_83_percent_of_stature() {
    let mesh = node_triangles(GLB, "rowplayAthlete").expect("the athlete's mesh");
    let top = mesh
        .positions
        .iter()
        .map(|p| p[1])
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(
        (top - ATHLETE_STATURE).abs() < 1e-9,
        "the athlete stands {top} m, the pole is sized for {ATHLETE_STATURE} m"
    );

    let drawn = measure_pole(POLE).expect("the drawn pole");
    assert!(
        (drawn.strap_top - POLE_STRAP_BELOW_GRIP_CENTRE).abs() < SKI_POLE_AGREEMENT,
        "the strap's top is {} m below the channel centre",
        drawn.strap_top
    );
    let fis = drawn.tip - drawn.strap_top;
    assert!(
        (fis - POLE_STATURE_SHARE * top).abs() < SKI_POLE_AGREEMENT,
        "the drawn pole is {fis} m from the tip to the strap, {} of stature",
        fis / top
    );
    assert!((POLE_FIS_LENGTH - POLE_STATURE_SHARE * top).abs() < 1e-9);

    let (_, solver) = athlete();
    for step in (0..STEPS).step_by(50) {
        let at = f64::from(step);
        let stroke = fallback_stroke_pose(
            Sport::Skierg,
            at / f64::from(STEPS) * std::f64::consts::TAU,
            30.0,
        );
        let rig = solve_rig_pose(Sport::Skierg, &stroke, at * 3.0, false);
        let posed = solver.pose_stroke(&rig);
        let poles = posed.posed.poles.expect("the SkiErg pose places its poles");
        for (side, pole) in poles.iter().enumerate() {
            let tip = distance(pole.tip, pole.root);
            let basket = distance(pole.basket, pole.root);
            assert!(
                (tip - drawn.tip).abs() < SKI_POLE_AGREEMENT
                    && (basket - drawn.basket_rim).abs() < SKI_POLE_AGREEMENT,
                "step {step} side {side}: the solver's tip and basket lie {tip} and {basket} m \
                 down the shaft, the drawn pole's {} and {}",
                drawn.tip,
                drawn.basket_rim
            );
        }
    }
    assert!(drawn.farthest <= drawn.tip + SKI_POLE_AGREEMENT);
}

/// The SkiErg's poles keep the hardware's contracts: the shaft stays rigid
/// and a planted tip stays put on the snow. In the rig's frame, which
/// travels with the athlete, a planted tip moves back by the stroke's
/// travel since the plant and nowhere else: at the 8 m fallback stroke that
/// is 8 m × (1 / 2000) = 4 mm a step, with x and y unchanged (tolerance
/// 1e-9 m).
#[test]
fn the_skierg_poles_stay_rigid_and_planted_baskets_stay_put() {
    let (_, solver) = athlete();
    let mut planted = 0;
    let mut previous: Option<(f64, [PolePlacement; 2])> = None;
    for step in 0..=STEPS {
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
        let posed = solver.pose_stroke(&rig);
        let poles = posed.posed.poles.expect("the SkiErg pose places its poles");
        let is_planted = matches!(posed.arms[0], ArmOutcome::Planted { .. });
        for (side, pole) in poles.iter().enumerate() {
            let shaft = distance(pole.tip, pole.root);
            assert!(
                (shaft - geometry::SKI_POLE_LENGTH).abs() < 1e-9,
                "step {step} side {side}: the shaft is {shaft} m"
            );
            assert!((distance(pole.direction, [0.0; 3]) - 1.0).abs() < 1e-12);
            if let Some((cycle, before)) = previous.filter(|_| is_planted)
                && cycle < ski.cycle_frac
            {
                let back = ski.stroke_meters * (ski.cycle_frac - cycle);
                let expected = [
                    before[side].tip[0],
                    before[side].tip[1],
                    before[side].tip[2] - back,
                ];
                assert!(
                    distance(pole.tip, expected) < 1e-9,
                    "step {step} side {side}: a planted tip moved off the snow's point"
                );
            }
        }
        previous = is_planted.then_some((ski.cycle_frac, poles));
        planted += u32::from(is_planted);
    }
    assert!(planted > 0, "the sweep covers the planted window");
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

/// A reference stroke whose upper arm is rolled about its own bone, with the
/// forearm rolled back: every joint centre and the hand stay where they
/// were, so the arm solver reads the same arm, and only the upper arm's own
/// turn shows the shoulder past its range.
#[test]
fn a_stroke_whose_upper_arm_is_rolled_is_refused() {
    let (athlete, _) = athlete();
    let rolled = with_upper_arm_rolled(&athlete, Side::Right, 0, 0..121, 120.0);
    let refused = BodySolver::new(&rolled, grips(&rolled)).expect_err("rolled");
    assert!(
        matches!(&refused, BodyError::StrokeRange(why)
            if why.contains("ShoulderAxialRotation of the upper arm")),
        "{refused}"
    );
}

/// Under 20 degrees of elevation no shoulder rotation is read, so a half
/// turn of the upper arm there must show as its elbow hinge pointing the
/// other way from the arm's: one sample of the 8 m stroke at four places,
/// each arm.
#[test]
fn a_roll_where_the_shoulder_is_not_read_is_refused() {
    let (athlete, _) = athlete();
    assert!((athlete.skierg_stroke.clips()[2].meters() - 8.0).abs() < 1e-12);
    // Both arms are under 20 degrees from sample 29 to sample 47.
    for (side, k) in Side::BOTH
        .into_iter()
        .flat_map(|side| [32, 36, 40, 44].map(|k| (side, k)))
    {
        let rolled = with_upper_arm_rolled(&athlete, side, 2, k..k + 1, 180.0);
        let refused = BodySolver::new(&rolled, grips(&rolled)).expect_err("rolled");
        let wanted = format!(
            "the 8 m stroke's {side:?} arm at samples {k}..={k}: the upper arm's elbow hinge \
             is 180.000 degrees off"
        );
        assert!(
            matches!(&refused, BodyError::StrokeRange(why) if why.contains(&wanted)),
            "{refused}"
        );
    }
}

/// `athlete` with `side`'s upper arm rolled by `degrees` about its own bone
/// on `samples` of stroke `clip`, and the forearm rolled back: every joint
/// centre and the hand stay where they were.
fn with_upper_arm_rolled(
    athlete: &Athlete,
    side: Side,
    clip: usize,
    samples: std::ops::Range<usize>,
    degrees: f64,
) -> Athlete {
    let [upper, forearm] = [Limb::UpperArm, Limb::Forearm].map(|limb| BoneRole::sided(side, limb));
    let along = athlete.joints[athlete.joint(forearm)].translation;
    let length = along.iter().map(|v| v * v).sum::<f64>().sqrt();
    let half = degrees.to_radians() / 2.0;
    let roll = |sign: f64| {
        let sin = sign * half.sin() / length;
        [along[0] * sin, along[1] * sin, along[2] * sin, half.cos()]
    };
    let mut value = serde_json::to_value(athlete).expect("serialize");
    let stored = value["skierg_stroke"]["clips"][clip]["rotations"]
        .as_array_mut()
        .expect("the clip's samples");
    for sample in &mut stored[samples] {
        let read = |rotation: &serde_json::Value| -> [f64; 4] {
            serde_json::from_value(rotation.clone()).expect("a rotation")
        };
        let turned_upper = quat_mul(read(&sample[upper.index()]), roll(1.0));
        let turned_forearm = quat_mul(roll(-1.0), read(&sample[forearm.index()]));
        sample[upper.index()] = serde_json::json!(turned_upper);
        sample[forearm.index()] = serde_json::json!(turned_forearm);
    }
    serde_json::from_value(value).expect("deserialize")
}

/// `pack` writes the posed body's deformation block after the equipment's,
/// and the joint block, and nowhere else. What the block holds is
/// `athlete_deformation.rs`'s.
#[test]
fn the_deformation_block_is_packed() {
    use rowplay_viewmodel::replay::frame;
    let (_, solver) = athlete();
    for sport in SPORTS {
        for step in [0, 500, 1000, 1500] {
            let posed = pose(&solver, sport, step);
            let mut packed = vec![f32::NAN; frame::LENGTH];
            BodySolver::pack(&posed, &mut packed);
            // The header and the equipment are not `pack`'s.
            for (at, value) in packed.iter().enumerate() {
                let written = (frame::JOINTS..frame::EQUIPMENT).contains(&at)
                    || (frame::CORRECTIVES..frame::LENGTH).contains(&at);
                assert_eq!(value.is_nan(), !written, "offset {at}");
            }
            let expected = posed
                .deformation
                .correctives
                .iter()
                .chain(posed.deformation.shoulder_halves.iter().flatten());
            // float32 rounding of a value no larger than 1: 1e-7.
            for (value, block) in packed[frame::CORRECTIVES..].iter().zip(expected) {
                assert!((f64::from(*value) - block).abs() < 1e-7, "{sport:?} {step}");
            }
            assert_eq!(
                frame::LENGTH - frame::CORRECTIVES,
                frame::CORRECTIVE_COUNT + 8
            );
        }
    }
}
