// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the body solver on the authored athlete, across the dense
//! sweep: 2001 replay steps of a 30 spm stroke for each sport.
//!
//! - The hands close on their grips, and the feet on their contacts.
//! - The wrists, grips and shoulders move less than 28 mm in one step.
//! - The elbows and the knees stay in their normal range.
//! - The pose of a step does not depend on the steps before it.
//! - The grip closure seats the recorded digits.
//! - The SkiErg poles stay rigid and a planted tip does not move. The
//!   RowErg oar yaw keeps the authored branch.
//! - The SkiErg pole is 85 % of the stature of the athlete.

#![warn(clippy::shadow_unrelated)]

use glam::{DQuat, DVec3};
use rowplay_core::models::Sport;
use rowplay_core::replay::hand_grip::solve_hand_grip_closure_with_frame;
use rowplay_core::replay::rig_pose::{SportRigPose, solve_rig_pose};
use rowplay_core::replay::rower_centre;
use rowplay_core::replay::ski_equipment::{
    ATHLETE_STATURE, POLE_FIS_LENGTH, POLE_STATURE_SHARE, POLE_STRAP_ABOVE_GRIP_CENTRE,
};
use rowplay_core::replay::stroke_model::fallback_stroke_pose;
use rowplay_viewmodel::replay::athlete::{Athlete, BoneRole, Limb, Side, read_athlete};
use rowplay_viewmodel::replay::body::mass::centre_of_mass;
use rowplay_viewmodel::replay::body::{
    ArmOutcome, BIKE_MIN_TORSO_ANGLE, BodyError, BodyPosed, BodySolver, ELBOW_FLEXION,
    KNEE_FLEXION, skin_locals,
};
use rowplay_viewmodel::replay::equipment::quat_mul;
use rowplay_viewmodel::replay::glb::node_triangles;
use rowplay_viewmodel::replay::grip::{
    athlete_closure_flesh, athlete_closure_options, athlete_grip_table, athlete_hand_chains,
    closure_options, row_thumb_on_the_end_face, ski_thumb_wrap_report, warped_cycle,
};
use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};
use rowplay_viewmodel::replay::pose::{PolePlacement, geometry};
use rowplay_viewmodel::replay::ski_pole::{SKI_POLE_AGREEMENT, measure_pole};
use strum::VariantArray as _;

const GLB: &[u8] = include_bytes!("../../../assets/replay/authored/rowplay-athlete.glb");
const SHELL: &[u8] = include_bytes!("../../../assets/replay/authored/rowing-shell.glb");
const POLE: &[u8] = include_bytes!("../../../assets/replay/authored/ski-pole.glb");
const BIKE: &[u8] = include_bytes!("../../../assets/replay/authored/bike.glb");

const SPORTS: [Sport; 3] = [Sport::Rower, Sport::Skierg, Sport::Bike];
const STEPS: u32 = 2000;

/// The hand closure tolerance (m).
const HAND_CLOSURE: f64 = 0.5e-3;
/// The maximum movement of a wrist, a grip or a shoulder in one step (m).
const STEP_BOUND: f64 = 0.028;

/// Returns the grip surfaces of `athlete`, measured as `build.rs` does.
/// Returns the grip surfaces of the athlete, measured once for each test
/// process. The measure reads the hands and the drawn grips. The athletes
/// that the tests edit change only their strokes, so they share it.
fn grips() -> GripSurfaces {
    static GRIPS: std::sync::OnceLock<GripSurfaces> = std::sync::OnceLock::new();
    GRIPS
        .get_or_init(|| {
            let athlete = read_athlete(GLB).expect("the athlete");
            let meshes = GripMeshes::read(SHELL, POLE, BIKE, GLB).expect("the drawn grips");
            GripSurfaces::measure(&athlete, &meshes).expect("the grip surfaces")
        })
        .clone()
}

fn athlete() -> (Athlete, BodySolver) {
    let athlete = read_athlete(GLB).expect("the athlete");
    let solver = BodySolver::new(&athlete, grips()).expect("the body solver");
    (athlete, solver)
}

fn pose(solver: &BodySolver, sport: Sport, step: u32) -> BodyPosed {
    let at = f64::from(step);
    let stroke = fallback_stroke_pose(sport, at / f64::from(STEPS) * std::f64::consts::TAU, 30.0);
    let rig = solve_rig_pose(sport, &stroke, at * 3.0, false);
    solver.pose(&rig, warped_cycle(stroke.warped_phase))
}

fn world(posed: &BodyPosed) -> ([DVec3; 19], [DQuat; 19]) {
    let mut position = [DVec3::ZERO; 19];
    let mut rotation = [DQuat::IDENTITY; 19];
    for &role in BoneRole::VARIANTS {
        let local = posed.locals[role.index()];
        let (p, r) = match role.parent() {
            None => (local.translation, local.rotation),
            Some(parent) => {
                let moved = (rotation[parent.index()]) * local.translation;
                (
                    position[parent.index()] + moved,
                    quat_mul(rotation[parent.index()], local.rotation),
                )
            }
        };
        position[role.index()] = p;
        rotation[role.index()] = r;
    }
    (position, rotation)
}

/// Returns the points with a step limit for each side: wrist, grip
/// (channel centre of the hand) and shoulder.
fn tracked(solver: &BodySolver, sport: Sport, posed: &BodyPosed) -> [DVec3; 6] {
    let (position, rotation) = world(posed);
    let mut out = [DVec3::ZERO; 6];
    for (index, side) in Side::BOTH.into_iter().enumerate() {
        let hand = BoneRole::sided(side, Limb::Hand).index();
        let channel = rotation[hand] * solver.channel(sport, side);
        let wrist = position[hand];
        out[index * 3] = wrist;
        out[index * 3 + 1] = wrist + channel;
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
            // Only the clip positions the SkiErg hips.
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

/// The soles are at their targets on each step, to 0.5 mm.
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
                let moved = previous[index].distance(current[index]);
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

/// BikeErg: the hip hinge leans the trunk until the arms reach the bar,
/// but not more than the cited torso limit.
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

/// The solver keeps no state between frames. A step alone is
/// bit-identical to the step in sequence.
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
        let alone = BodySolver::new(&fresh, grips()).expect("the body solver");
        assert_eq!(
            pose(&alone, sport, 1234).locals,
            pose(&solver, sport, 1234).locals
        );
    }
}

/// The closure seats the four fingers of each hand in each sport, with
/// the skin of the digit on the surface. The RowErg thumb seats on the
/// flat end of the handle. The SkiErg thumb wraps the front of the grip and
/// rests near the backs of the index and middle fingers, 21 mm off them on
/// the skin: not seated, and not on the grip. The BikeErg thumb does not
/// seat, which is open work ("Thumbs" and "Open work" in
/// `docs/athlete.md`).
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
                solver.measured_grip(sport, side),
            )
            .expect("the grip");
            assert_eq!(table.digits, 5, "{sport:?} {side:?}");
            assert_eq!(table.contacts, contacts, "{sport:?} {side:?}");
        }
    }
}

/// RowErg: the derived thumb opposition seats the pad on the end face of
/// the handle, less than a quarter turn from `SCULL_THUMB_OPPOSE` (0.3 rad).
#[test]
fn the_rowerg_thumb_seats_on_the_end_face() {
    use rowplay_core::replay::row_equipment::{SCULL_GRIP_ANCHOR_FROM_END, SCULL_THUMB_OPPOSE};
    let (athlete, solver) = athlete();
    for side in Side::BOTH {
        let frame = solver.hand_frame(side);
        let grip = solver.measured_grip(Sport::Rower, side);
        let surface = &grip.surface;
        assert_eq!(surface.thumb_end_axial, Some(SCULL_GRIP_ANCHOR_FROM_END));
        let chains = athlete_hand_chains(&athlete, side).expect("the hand");
        let mut options = closure_options(Sport::Rower, side.sign());
        options.surface = surface.clone();
        let (fingers, thumb) = athlete_closure_flesh(athlete.hands.get(side));
        options.finger_flesh = Some(fingers);
        options.thumb_flesh = Some(thumb);
        let oppose = row_thumb_on_the_end_face(&chains, frame, &options)
            .expect("an opposition that seats the thumb");
        let derived = athlete_closure_options(&athlete, Sport::Rower, side, frame, &chains, grip);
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
        // With `SCULL_THUMB_OPPOSE`, the thumb is 16 mm short of the end.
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

/// SkiErg: the thumb wraps the front of the grip, across it toward the
/// index finger, and rests near the backs of the index and middle fingers,
/// not seated on them. Its pose is the most relaxed of the human range that
/// does this. A joint within 10 % of its range from a limit reads as
/// strained, thus each joint is farther than that from its limits. The
/// skin of the distal phalanx and the MCP and IP are below the top of the
/// grip at every pivot of the pole in the hand. No sampled point of the
/// phalanges goes into the grip or a finger. See "The SkiErg thumb" in
/// `docs/athlete.md`.
#[test]
fn the_skierg_thumb_wraps_onto_the_fingers() {
    use rowplay_core::replay::hand_grip::{
        ACROSS_DEGREES, CMC_PALMAR_ABDUCTION_DEGREES, THUMB_RANGE_NAMES, ThumbRest,
    };
    use rowplay_viewmodel::replay::athlete::{Digit, Segment};
    // The floor of the margin of a joint from its limits, as a fraction of
    // its range: nearer than this reads as strained. The search maximises
    // the least margin, and the drawn grip sets its value. Thus the floor
    // catches strain, and it does not pin the pose.
    const MARGIN: f64 = 0.10;
    let (athlete, solver) = athlete();
    for side in Side::BOTH {
        let frame = solver.hand_frame(side);
        let grip = solver.measured_grip(Sport::Skierg, side);
        let report = ski_thumb_wrap_report(&athlete, side, frame, grip)
            .expect("the hand")
            .expect("a wrapped thumb");
        eprintln!(
            "{side:?} thumb: CMC flexion {:.2}°, palmar abduction {:.2}°, pronation {:.2}°, \
             MCP {:.3} rad, IP {:.3} rad; margins {:?}; pad {:.2} mm off the {:?}; \
             clearance {:.2} mm; distal skin {:.2} mm and joints {:.2} mm below the top; \
             tip at {:.1}°, {:.1}° from round the grip",
            report.cmc_degrees[0],
            report.cmc_degrees[1],
            report.cmc_degrees[2],
            report.pose.mcp,
            report.pose.ip,
            THUMB_RANGE_NAMES
                .iter()
                .zip(report.margins)
                .map(|(name, margin)| format!("{name} {margin:.4}"))
                .collect::<Vec<_>>(),
            report.gap * 1e3,
            report.rest,
            report.clearance * 1e3,
            report.tip_below_top * 1e3,
            report.joints_below_top * 1e3,
            report.tip_angle,
            report.across,
        );
        for (name, margin) in THUMB_RANGE_NAMES.iter().zip(report.margins) {
            assert!(
                margin >= MARGIN,
                "{side:?}: the {name} is {margin:.4} of its range from a limit"
            );
        }
        assert!(report.cmc_degrees[1] <= CMC_PALMAR_ABDUCTION_DEGREES[1]);
        assert_eq!(report.rest, ThumbRest::FingerBacks, "{side:?}");
        assert!(report.gap > 0.0, "{side:?}: the pad is in the fingers");
        assert!(report.clearance >= 0.0, "{side:?}");
        assert!(report.tip_below_top >= 0.0, "{side:?}");
        assert!(report.joints_below_top >= 0.0, "{side:?}");
        assert!(
            (90.0..=270.0).contains(&report.tip_angle),
            "{side:?}: the tip is at {:.1}°, on the palm side",
            report.tip_angle
        );
        assert!(report.across <= ACROSS_DEGREES + 1e-9, "{side:?}");

        // The report of a pose far from the wrap is measured as well: the
        // straight thumb has a clearance, and its skin, not the tip of its
        // bone, is measured against the top.
        let mut straight = grip.clone();
        let wrap = straight.thumb_wrap.as_mut().expect("the wrap");
        (wrap.pose.mcp, wrap.pose.ip) = (0.0, 0.0);
        let far = ski_thumb_wrap_report(&athlete, side, frame, &straight)
            .expect("the hand")
            .expect("a pose in the ranges");
        assert!(far.clearance.is_finite(), "{side:?}: {far:?}");
        assert!(
            far.tip_below_top < report.tip_below_top,
            "{side:?}: the straight thumb is {:.2} mm below the top",
            far.tip_below_top * 1e3
        );

        // The grip table turns the three thumb joints and counts the
        // fingers only: the pad is not on the grip.
        let table =
            athlete_grip_table(&athlete, Sport::Skierg, side, frame, grip).expect("the grip");
        assert_eq!(
            table.contacts, 4,
            "{side:?}: the fingers seat, the thumb rests on them"
        );
        for segment in [Segment::Proximal, Segment::Intermediate, Segment::Distal] {
            let rest = &athlete.joints[athlete
                .helper(side, Some(Digit::Thumb), segment)
                .expect("the thumb")];
            let posed = table
                .poses
                .iter()
                .find(|(name, _)| *name == rest.name)
                .map(|(_, rotation)| *rotation)
                .expect("the thumb's helper");
            assert_ne!(
                posed, rest.rotation,
                "{side:?}: the {segment:?} joint is at rest"
            );
        }
    }
}

/// The skin locals contain the solved bones and the grip helpers. The
/// other bones are at rest.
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
            solver.measured_grip(Sport::Rower, side),
        )
        .expect("the grip")
    });
    let locals = skin_locals(&athlete, &posed, &grips);
    assert_eq!(locals.len(), athlete.joints.len());
    for &role in BoneRole::VARIANTS {
        assert_eq!(locals[athlete.joint(role)], posed.locals[role.index()]);
    }
    for (helper, rotation) in grips.iter().flat_map(|grip| grip.poses.iter()) {
        let joint = athlete.joint_index(helper).expect("the helper");
        assert_eq!(locals[joint].rotation, *rotation);
        assert_eq!(locals[joint].translation, athlete.joints[joint].translation);
    }
}

/// The pole is `POLE_STATURE_SHARE` of the stature, from the tip to the
/// highest attachment of the strap, which are the two points of the FIS rule. The test
/// measures the assets, and the solver placements must agree with them to
/// `ski_pole::SKI_POLE_AGREEMENT`.
#[test]
fn the_skierg_pole_is_its_share_of_stature() {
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
        (drawn.strap_top + POLE_STRAP_ABOVE_GRIP_CENTRE).abs() < SKI_POLE_AGREEMENT,
        "the strap attachment is {} m down from the centre of the hand",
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
            let tip = pole.tip.distance(pole.root);
            let basket = pole.basket.distance(pole.root);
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

/// The SkiErg shaft stays rigid. In the rig frame, a planted tip moves
/// back only by the stroke travel: 4 mm for each step of the 8 m stroke.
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
            let shaft = pole.tip.distance(pole.root);
            assert!(
                (shaft - geometry::SKI_POLE_LENGTH).abs() < 1e-9,
                "step {step} side {side}: the shaft is {shaft} m"
            );
            assert!((pole.direction.distance(DVec3::ZERO) - 1.0).abs() < 1e-12);
            if let Some((cycle, before)) = previous.filter(|_| is_planted)
                && cycle < ski.cycle_frac
            {
                let back = ski.stroke_meters * (ski.cycle_frac - cycle);
                let expected = DVec3::new(
                    before[side].tip[0],
                    before[side].tip[1],
                    before[side].tip[2] - back,
                );
                assert!(
                    pole.tip.distance(expected) < 1e-9,
                    "step {step} side {side}: a planted tip moved off the snow's point"
                );
            }
        }
        previous = is_planted.then_some((ski.cycle_frac, poles));
        planted += u32::from(is_planted);
    }
    assert!(planted > 0, "the sweep covers the planted window");
}

/// RowErg: the oar yaw is finite on each step and stays on the branch of
/// the authored sweep.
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

/// A stroke with the upper arm rolled about its bone and the forearm
/// rolled back keeps each joint centre. Only the turn of the upper arm
/// shows that the shoulder is out of its range.
#[test]
fn a_stroke_whose_upper_arm_is_rolled_is_refused() {
    let (athlete, _) = athlete();
    let rolled = with_upper_arm_rolled(&athlete, Side::Right, 0, 0..121, 120.0);
    let refused = BodySolver::new(&rolled, grips()).expect_err("rolled");
    assert!(
        matches!(&refused, BodyError::StrokeRange(why)
            if why.contains("ShoulderAxialRotation of the upper arm")),
        "{refused}"
    );
}

/// Below 20 degrees of elevation, the check reads no shoulder rotation.
/// There, a half turn of the upper arm must show as an elbow hinge that
/// points opposite to that of the arm.
#[test]
fn a_roll_where_the_shoulder_is_not_read_is_refused() {
    let (athlete, _) = athlete();
    assert!((athlete.skierg_stroke.clips()[2].meters() - 8.0).abs() < 1e-12);
    // The two arms are below 20 degrees from sample 29 to sample 47.
    for (side, k) in Side::BOTH
        .into_iter()
        .flat_map(|side| [32, 36, 40, 44].map(|k| (side, k)))
    {
        let rolled = with_upper_arm_rolled(&athlete, side, 2, k..k + 1, 180.0);
        let refused = BodySolver::new(&rolled, grips()).expect_err("rolled");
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

/// Returns `athlete` with the upper arm of `side` rolled by `degrees`
/// on `samples` of stroke `clip`, and the forearm rolled back.
fn with_upper_arm_rolled(
    athlete: &Athlete,
    side: Side,
    clip: usize,
    samples: std::ops::Range<usize>,
    degrees: f64,
) -> Athlete {
    let [upper, forearm] = [Limb::UpperArm, Limb::Forearm].map(|limb| BoneRole::sided(side, limb));
    let along = athlete.joints[athlete.joint(forearm)].translation;
    let half = degrees.to_radians() / 2.0;
    let roll = |sign: f64| {
        let sin = sign * half.sin() / along.length();
        DQuat::from_vec4((along * sin).extend(half.cos()))
    };
    let mut value = serde_json::to_value(athlete).expect("serialize");
    let stored = value["skierg_stroke"]["clips"][clip]["rotations"]
        .as_array_mut()
        .expect("the clip's samples");
    for sample in &mut stored[samples] {
        let read = |rotation: &serde_json::Value| -> DQuat {
            serde_json::from_value(rotation.clone()).expect("a rotation")
        };
        let turned_upper = quat_mul(read(&sample[upper.index()]), roll(1.0));
        let turned_forearm = quat_mul(roll(-1.0), read(&sample[forearm.index()]));
        sample[upper.index()] = serde_json::json!(turned_upper);
        sample[forearm.index()] = serde_json::json!(turned_forearm);
    }
    serde_json::from_value(value).expect("deserialize")
}

/// `pack` writes only the deformation block and the joint block.
/// `athlete_deformation.rs` tests the contents.
#[test]
fn the_deformation_block_is_packed() {
    use rowplay_viewmodel::replay::frame;
    let (_, solver) = athlete();
    for sport in SPORTS {
        for step in [0, 500, 1000, 1500] {
            let posed = pose(&solver, sport, step);
            let mut packed = vec![f32::NAN; frame::LENGTH];
            BodySolver::pack(&posed, &mut packed);
            for (at, value) in packed.iter().enumerate() {
                let written = (frame::JOINTS..frame::EQUIPMENT).contains(&at)
                    || (frame::CORRECTIVES..frame::LENGTH).contains(&at);
                assert_eq!(value.is_nan(), !written, "offset {at}");
            }
            let expected = posed.deformation.correctives.iter().copied().chain(
                posed
                    .deformation
                    .shoulder_halves
                    .iter()
                    .flat_map(glam::DQuat::to_array),
            );
            // `float32` rounding.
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

/// The centre of mass of the posed rower at the part `progress` of the
/// drive or of the recovery, at `rate` (spm): toward the bow and up (m).
/// The drive part of a RowErg stroke at `rate` (spm).
fn drive_fraction(rate: f64) -> f64 {
    fallback_stroke_pose(Sport::Rower, 0.0, rate).drive_frac
}

fn posed_centre(solver: &BodySolver, drive: bool, progress: f64, rate: f64) -> [f64; 2] {
    let share = drive_fraction(rate);
    let cycle = if drive {
        progress * share
    } else {
        share + progress * (1.0 - share)
    };
    // The end of the recovery is the catch of the next stroke.
    let stroke = fallback_stroke_pose(
        Sport::Rower,
        cycle.rem_euclid(1.0) * std::f64::consts::TAU,
        rate,
    );
    let rig = solve_rig_pose(Sport::Rower, &stroke, 0.0, false);
    let posed = solver.pose(&rig, warped_cycle(stroke.warped_phase));
    let centre = centre_of_mass(solver, Sport::Rower, &posed);
    // The stern is at +z in the frame of the shell.
    [-centre.z, centre.y]
}

/// Prints the tables of `rowplay_core::replay::rower_centre`:
/// `cargo test -p rowplay-viewmodel --test athlete_body -- --ignored
/// --nocapture print_the_rower_centre_tables`.
#[test]
#[ignore = "prints the tables of rower_centre.rs"]
fn print_the_rower_centre_tables() {
    let (_, solver) = athlete();
    for (name, drive) in [("DRIVE", true), ("RECOVERY", false)] {
        println!("pub const {name}: [[f64; 2]; POINTS] = [");
        for at in 0..rower_centre::POINTS {
            let progress = at as f64 / (rower_centre::POINTS - 1) as f64;
            let [bow, up] = posed_centre(&solver, drive, progress, rower_centre::TABLE_RATE);
            println!("    [{bow:.7}, {up:.7}],");
        }
        println!("];");
    }
}

/// The tables of `rower_centre` are the centre of mass of the posed body
/// at 30 spm, to 0.01 mm at their points and to 0.1 mm between them. At
/// another rate the feather and the squaring, whose times are in seconds,
/// turn the forearms at another part of the stroke: the centre of mass is
/// then 0.15 mm from the tables in the drive and 0.6 mm in the recovery, at
/// most.
#[test]
fn the_rower_centre_tables_are_the_posed_body() {
    let (_, solver) = athlete();
    // The distance from the posed body to the curve through the tables.
    let off = |drive: bool, progress: f64, rate: f64| {
        let share = drive_fraction(rate);
        let cycle = if drive {
            progress * share
        } else {
            share + progress * (1.0 - share)
        };
        let [bow, up] = rower_centre::rower_centre(cycle, share);
        let posed = posed_centre(&solver, drive, progress, rate);
        (bow - posed[0]).hypot(up - posed[1])
    };
    let last = (rower_centre::POINTS - 1) as f64;
    let mut between = 0.0_f64;
    let mut other_rates = [0.0_f64; 2];
    for drive in [true, false] {
        let table = if drive {
            &rower_centre::DRIVE
        } else {
            &rower_centre::RECOVERY
        };
        for (at, point) in table.iter().enumerate() {
            let posed = posed_centre(&solver, drive, at as f64 / last, rower_centre::TABLE_RATE);
            assert!(
                (posed[0] - point[0]).hypot(posed[1] - point[1]) < 1.0e-5,
                "drive {drive}, point {at}: {posed:?} and {point:?}"
            );
        }
        for at in 0..400 {
            let progress = (f64::from(at) + 0.5) / 400.0;
            between = between.max(off(drive, progress, rower_centre::TABLE_RATE));
            for rate in [18.0, 24.0, 34.7, 40.0, 44.0] {
                let worst = &mut other_rates[usize::from(drive)];
                *worst = worst.max(off(drive, progress, rate));
            }
        }
    }
    let [recovery, drive] = other_rates;
    println!(
        "between the points {between:.6} m, at another rate {drive:.6} m in the drive and \
         {recovery:.6} m in the recovery"
    );
    assert!(between < 1.0e-4, "{between}");
    assert!(drive < 0.2e-3 && recovery < 0.7e-3, "{drive} {recovery}");
}
