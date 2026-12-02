// SPDX-License-Identifier: GPL-3.0-or-later
//! The replacement changes anatomy, not the semantic frame or motion graph.
use rowplay_viewmodel::replay::athlete::{LocalTransform, V4Athlete, read_v4};
use rowplay_viewmodel::replay::equipment::quat_mul;
use rowplay_viewmodel::replay::grip::collect_hand_chains;

const GLB: &[u8] = include_bytes!("../../../assets/replay/authored/rowplay-athlete-v5.glb");
const OLD_GLB: &[u8] = include_bytes!("../../../assets/replay/rowplay-athlete-v4.glb");
const CONTRACT: &str =
    include_str!("../../../assets/replay/authored/rowplay-athlete-v5.contract.json");

fn old() -> V4Athlete {
    read_v4(
        OLD_GLB,
        include_str!("../../../assets/replay/rowplay-athlete-v4.contract.json"),
    )
    .unwrap()
}

fn world(a: &V4Athlete, pose: &[LocalTransform], joint: usize) -> [f64; 4] {
    a.joints[joint].parent.map_or(pose[joint].rotation, |p| {
        quat_mul(world(a, pose, p), pose[joint].rotation)
    })
}

fn inverse(q: [f64; 4]) -> [f64; 4] {
    [-q[0], -q[1], -q[2], q[3]]
}

fn verify_old_semantic_bind_bases() {
    let size = u32::from_le_bytes(OLD_GLB[12..16].try_into().unwrap()) as usize;
    let doc: serde_json::Value = serde_json::from_slice(&OLD_GLB[20..20 + size]).unwrap();
    let skin = &doc["skins"][0];
    let accessor = &doc["accessors"][skin["inverseBindMatrices"].as_u64().unwrap() as usize];
    let view = &doc["bufferViews"][accessor["bufferView"].as_u64().unwrap() as usize];
    assert_eq!(accessor["componentType"], 5126);
    assert_eq!(accessor["type"], "MAT4");
    assert!(view.get("byteStride").is_none());
    let offset = 28
        + size
        + view["byteOffset"].as_u64().unwrap_or(0) as usize
        + accessor["byteOffset"].as_u64().unwrap_or(0) as usize;
    let before = old();
    for name in before.semantic.iter().map(|&i| &before.joints[i].name) {
        let index = skin["joints"]
            .as_array()
            .unwrap()
            .iter()
            .position(|node| doc["nodes"][node.as_u64().unwrap() as usize]["name"] == *name)
            .unwrap();
        for column in 0..3 {
            for row in 0..3 {
                let start = offset + index * 64 + (column * 4 + row) * 4;
                let actual = f32::from_le_bytes(OLD_GLB[start..start + 4].try_into().unwrap());
                assert!((actual - f32::from(column == row)).abs() < 1e-7, "{name}");
            }
        }
    }
}

#[test]
fn anatomical_rest_bases_preserve_inherited_world_motion() {
    verify_old_semantic_bind_bases();
    let a = read_v4(GLB, CONTRACT).unwrap();
    let before = old();
    assert_eq!(a.joints.len(), 51);
    assert_eq!(a.semantic.len(), 19);
    for (old_clip, new_clip) in before.clips.iter().zip(&a.clips) {
        assert_eq!(old_clip.name, new_clip.name);
        assert_eq!(old_clip.drive_end, new_clip.drive_end);
        assert_eq!(old_clip.duration, new_clip.duration);
        for (o, n) in old_clip.channels.iter().zip(&new_clip.channels) {
            assert_eq!(o.times, n.times);
            assert_eq!(o.interpolation, n.interpolation);
        }
        for time in [0.0, 0.08, 0.19, 0.38, 0.54, 0.72, 0.88, 0.999] {
            let op = before.sample(old_clip, time);
            let np = a.sample(new_clip, time);
            for (&o, &n) in before.semantic.iter().zip(&a.semantic) {
                assert_eq!(before.joints[o].name, a.joints[n].name);
                // V4 node TRS stores the initial animated pose. Its actual
                // semantic inverse-bind rotations, verified above, are identity.
                let oq = world(&before, &op, o);
                let nq = quat_mul(world(&a, &np, n), inverse(world(&a, &a.rest_pose(), n)));
                let dot: f64 = oq.iter().zip(nq).map(|(x, y)| x * y).sum();
                // float32 GLB channels, quaternion sign is immaterial.
                assert!(
                    (1.0 - dot.abs()).abs() < 2e-6,
                    "{} @ {time}",
                    a.joints[n].name
                );
            }
        }
    }
    for joint in &before.joints {
        let new = &a.joints[a.joint_index(&joint.name).unwrap()];
        assert_eq!(
            joint.parent.map(|p| &before.joints[p].name),
            new.parent.map(|p| &a.joints[p].name)
        );
    }
}

#[test]
fn terminal_reach_is_the_saved_mesh_measurement() {
    let a = read_v4(GLB, CONTRACT).unwrap();
    for side in [-1.0, 1.0] {
        let c = a.calibration_for_hand(side).unwrap();
        for chain in collect_hand_chains(&a, side).unwrap() {
            assert_eq!(
                chain.tip_length,
                c.terminal_lengths[&chain.joints[2].helper]
            );
        }
    }
}

#[test]
fn incomplete_calibration_and_false_counts_fail_closed() {
    let original: serde_json::Value = serde_json::from_str(CONTRACT).unwrap();
    for key in ["handCalibration", "materialParameters"] {
        let mut c = original.clone();
        c.as_object_mut().unwrap().remove(key);
        assert!(read_v4(GLB, &c.to_string()).is_err(), "missing {key}");
    }
    let mut c = original;
    c["measurements"]["triangles"] = 1.into();
    assert!(read_v4(GLB, &c.to_string()).is_err());
}

fn sha(bytes: &[u8]) -> String {
    rowplay_fixtures::sha256_hex(bytes)
}

#[test]
fn glb_and_contract_come_from_one_export() {
    use rowplay_viewmodel::replay::athlete::{runtime_artifact, verify_export_pair};
    let pin = runtime_artifact(CONTRACT)
        .unwrap()
        .expect("V5 pins its GLB");
    assert_eq!(pin.filename, "rowplay-athlete-v5.glb");
    verify_export_pair(GLB, CONTRACT, &sha(GLB)).expect("the committed pair matches");

    // Same length, one byte changed: only the hash can tell.
    let mut edited = GLB.to_vec();
    let last = edited.len() - 1;
    edited[last] ^= 1;
    let error = verify_export_pair(&edited, CONTRACT, &sha(&edited)).unwrap_err();
    assert!(error.to_string().contains("SHA-256"), "{error}");

    // Another export's GLB beside this contract.
    let error = verify_export_pair(OLD_GLB, CONTRACT, &sha(OLD_GLB)).unwrap_err();
    assert!(error.to_string().contains("bytes"), "{error}");

    // A caller cannot pass by quoting the pin instead of hashing the bytes
    // it will package: the length is checked against the bytes themselves.
    assert!(verify_export_pair(OLD_GLB, CONTRACT, &pin.sha256).is_err());

    // A modelled contract without the pin fails closed.
    let mut c: serde_json::Value = serde_json::from_str(CONTRACT).unwrap();
    c.as_object_mut().unwrap().remove("runtimeArtifact");
    assert!(verify_export_pair(GLB, &c.to_string(), &sha(GLB)).is_err());
    let mut c: serde_json::Value = serde_json::from_str(CONTRACT).unwrap();
    c["runtimeArtifact"]["sha256"] = "not-a-hash".into();
    assert!(verify_export_pair(GLB, &c.to_string(), &sha(GLB)).is_err());

    // The historical V4 contract carries no pin; its pack is pinned by the
    // asset hash test instead.
    let old_contract = include_str!("../../../assets/replay/rowplay-athlete-v4.contract.json");
    assert_eq!(runtime_artifact(old_contract).unwrap(), None);
    verify_export_pair(OLD_GLB, old_contract, &sha(OLD_GLB)).unwrap();
}

/// Digits that do not report contact, as `(side, digit, surface distance)`.
fn open_digits(
    athlete: &V4Athlete,
    sport: rowplay_core::models::Sport,
    thumb_oppose: Option<f64>,
) -> Vec<(f64, String, f64)> {
    use rowplay_core::replay::hand_grip::solve_hand_grip_closure_with_frame;
    use rowplay_viewmodel::replay::grip::closure_options;
    let mut open = Vec::new();
    for side in [-1.0, 1.0] {
        let chains = collect_hand_chains(athlete, side).unwrap();
        let mut options = closure_options(sport, side);
        if let Some(value) = thumb_oppose {
            options.thumb_oppose = value;
        }
        let solved =
            solve_hand_grip_closure_with_frame(&chains, &options, athlete.hand_frame(side));
        assert_eq!(solved.contacts.len(), 5);
        for contact in solved.contacts {
            if !contact.contact {
                open.push((side, contact.digit, contact.surface_distance));
            }
        }
    }
    open
}

/// The helper closure counts of the two athletes differ, and both are pinned.
///
/// The web's counts (`replay-current-main-grips.json`: rower 10/10, SkiErg
/// 8/10, bike 10/10) are properties of the V4 hand. They stay the V4 parity
/// assertion. V5 is a different hand, so it has its own expected counts:
///
/// - SkiErg 10/10. V4's pinkies stop short of the pole grip. V5's anatomical
///   pinkies reach it.
/// - BikeErg 10/10.
/// - RowErg 8/10: both thumbs are open, and that is recorded, not accepted.
///   The web's 0.3 rad scull opposition is measured from V4's thumb rest
///   pose and its 24 mm first thumb segment. V5's thumb root is at the
///   anatomical base with a 54.5 mm first segment, so the same angle swings
///   the knuckle 14.6 mm inside the flat handle-end stop.
///
/// These counts say where the helper chains stop. They do not prove contact
/// of the deformed skin; that is Layer C's measurement.
#[test]
fn v4_keeps_the_web_counts_and_v5_has_its_own() {
    use rowplay_core::models::Sport;
    let v4 = old();
    assert!(open_digits(&v4, Sport::Rower, None).is_empty());
    assert!(open_digits(&v4, Sport::Bike, None).is_empty());
    let ski: Vec<_> = open_digits(&v4, Sport::Skierg, None)
        .into_iter()
        .map(|(_, digit, _)| digit)
        .collect();
    assert_eq!(ski, ["pinky", "pinky"]);

    let v5 = read_v4(GLB, CONTRACT).unwrap();
    assert!(open_digits(&v5, Sport::Skierg, None).is_empty());
    assert!(open_digits(&v5, Sport::Bike, None).is_empty());
    let row = open_digits(&v5, Sport::Rower, None);
    assert_eq!(row.len(), 2, "{row:?}");
    for (_, digit, distance) in row {
        assert_eq!(digit, "thumb");
        // Measured -14.6 mm on both hands (2026-12-02).
        assert!((-0.0150..-0.0142).contains(&distance), "{distance}");
    }
}

/// No single per-athlete thumb opposition value closes V5 in all three
/// sports, so none is in the contract (owner rule, 2026-12-02: one value
/// for all sports, derived from V5's measured thumb, or leave the thumb
/// open until Layer C).
///
/// The two one-value forms are an offset of the thumb's rest opposition
/// (`web - offset`) and a scale of the web's angle (`web * scale`). The
/// scale derived from the measured first thumb segments, V4 over V5, is one
/// point of the second form. RowErg needs the opposition at or below about
/// 0.08 rad; SkiErg and BikeErg need about 1.56 to 1.98 rad. No offset and
/// no scale maps 0.3, 1.75 and 1.56 into those ranges together.
#[test]
fn no_single_thumb_opposition_value_closes_v5_in_every_sport() {
    use rowplay_core::models::Sport;
    use rowplay_viewmodel::replay::grip::closure_options;
    let v5 = read_v4(GLB, CONTRACT).unwrap();
    let sports = [Sport::Rower, Sport::Skierg, Sport::Bike];
    let web = sports.map(|sport| closure_options(sport, 1.0).thumb_oppose);
    let closes_all = |map: &dyn Fn(f64) -> f64| {
        sports
            .iter()
            .zip(web)
            .all(|(&sport, value)| open_digits(&v5, sport, Some(map(value))).is_empty())
    };
    // The geometric candidate: keep the thumb pad's arc length.
    let segment = |athlete: &V4Athlete| {
        let chains = collect_hand_chains(athlete, 1.0).unwrap();
        let thumb = chains.iter().find(|chain| chain.digit == "thumb").unwrap();
        let (a, b) = (thumb.joints[0].position, thumb.joints[1].position);
        (0..3).map(|i| (b[i] - a[i]).powi(2)).sum::<f64>().sqrt()
    };
    let lever = segment(&old()) / segment(&v5);
    assert!((0.43..0.45).contains(&lever), "{lever}");
    assert!(!closes_all(&|value| value * lever));
    for step in 0..=60 {
        let offset = -0.3 + f64::from(step) * 0.01;
        assert!(!closes_all(&|value| value - offset), "offset {offset}");
    }
    for step in 0..=75 {
        let scale = f64::from(step) * 0.02;
        assert!(!closes_all(&|value| value * scale), "scale {scale}");
    }
    // Each sport alone has a closing value, so the open thumb is a
    // calibration question for Layer C, not a reach limit.
    assert!(open_digits(&v5, Sport::Rower, Some(0.0)).is_empty());
}

mod reach {
    //! ADR 0020: the contract adapts to a modelled athlete's reach.
    use super::{CONTRACT, GLB, old};
    use rowplay_core::models::Sport;
    use rowplay_core::replay::rig_pose::solve_rig_pose;
    use rowplay_core::replay::stroke_model::fallback_stroke_pose;
    use rowplay_viewmodel::replay::athlete::{LocalTransform, V4Athlete, read_v4};
    use rowplay_viewmodel::replay::equipment::{quat_mul, rotate_vec};
    use rowplay_viewmodel::replay::grip::{grip_frames, warped_cycle};
    use rowplay_viewmodel::replay::pose::{
        PoseSolver, Posed, RigTargets, adaptation, clip_fraction, geometry, rig_targets,
    };

    type V3 = [f64; 3];
    fn sub(a: V3, b: V3) -> V3 {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }
    fn add(a: V3, b: V3) -> V3 {
        [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
    }
    fn len(a: V3) -> f64 {
        (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
    }

    pub(super) const STEPS: usize = 100;

    pub(super) struct Frame {
        pub reference: RigTargets,
        pub targets: RigTargets,
        pub posed: Posed,
        pub shoulders: [V3; 2],
        pub hip_joints: [V3; 2],
    }

    fn joint_positions(athlete: &V4Athlete, locals: &[LocalTransform]) -> Vec<V3> {
        fn place(
            index: usize,
            athlete: &V4Athlete,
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
            .map(|index| place(index, athlete, locals, &mut out).0)
            .collect()
    }

    pub(super) fn frame(
        athlete: &V4Athlete,
        solver: &PoseSolver,
        sport: Sport,
        step: usize,
    ) -> Frame {
        let name = match sport {
            Sport::Rower => "rower",
            Sport::Skierg => "skierg",
            Sport::Bike => "bike",
        };
        let at = step as f64 * 2000.0 / STEPS as f64;
        let stroke = fallback_stroke_pose(sport, at / 2000.0 * std::f64::consts::TAU, 30.0);
        let rig = solve_rig_pose(sport, &stroke, at * 3.0, false);
        let reference = rig_targets(&rig);
        let clip = athlete.clip_for(name).unwrap();
        let time = clip_fraction(
            stroke.cycle_frac,
            stroke.phase,
            stroke.drive_frac,
            clip.drive_end,
        ) * f64::from(clip.duration);
        let targets = solver.adapt_targets(athlete, sport, clip, time, &reference);
        let frames = grip_frames(
            sport,
            &rig,
            targets.poles,
            warped_cycle(stroke.warped_phase),
        );
        let posed = solver.pose(
            athlete,
            sport,
            clip,
            time,
            &targets.contacts,
            &frames,
            targets.oar,
        );
        let positions = joint_positions(athlete, &posed.locals);
        let at = |joint: &str| positions[athlete.joint_index(joint).unwrap()];
        Frame {
            reference,
            targets,
            shoulders: [at("v4LeftUpperArm"), at("v4RightUpperArm")],
            hip_joints: [at("v4LeftUpperLeg"), at("v4RightUpperLeg")],
            posed,
        }
    }

    const SPORTS: [Sport; 3] = [Sport::Rower, Sport::Skierg, Sport::Bike];

    /// The reference reach is not a chosen number: it is V4's.
    #[test]
    fn the_reference_reach_is_v4s_measured_reach() {
        let v4 = old();
        let solver = PoseSolver::new(&v4).unwrap();
        for sport in SPORTS {
            for reach in solver.arm_reach(&v4, sport) {
                assert!(
                    (reach - adaptation::reference_arm_reach(sport)).abs() < 1e-12,
                    "{sport:?} {reach}"
                );
            }
        }
        let mut extension = 0.0f64;
        for step in 0..STEPS {
            let f = frame(&v4, &solver, Sport::Bike, step);
            let hands = [f.targets.contacts.left_hand, f.targets.contacts.right_hand];
            for (side, hand) in hands.iter().enumerate() {
                extension = extension.max(
                    len(sub(*hand, f.shoulders[side])) / solver.arm_reach(&v4, Sport::Bike)[side],
                );
            }
        }
        assert!(
            (extension - adaptation::BIKE_REFERENCE_EXTENSION).abs() < 1e-9,
            "{extension}"
        );
    }

    /// V4 keeps the web's motion exactly: no target moves and nothing hinges.
    #[test]
    fn v4_takes_no_reach_adaptation() {
        let v4 = old();
        let solver = PoseSolver::new(&v4).unwrap();
        assert!(!solver.adapts_to_reach());
        for sport in SPORTS {
            for step in 0..STEPS {
                let f = frame(&v4, &solver, sport, step);
                assert_eq!(f.targets, f.reference, "{sport:?} step {step}");
                assert_eq!(f.posed.hip_hinge, None);
            }
        }
    }

    /// BikeErg: the hip hinge is solved from V5's reach, closes both hands
    /// with the pelvis and the bar where the web puts them, and stays inside
    /// the cited torso-angle bound.
    #[test]
    fn v5_bike_hinge_closes_the_hands_inside_the_torso_bound() {
        let v5 = read_v4(GLB, CONTRACT).unwrap();
        let solver = PoseSolver::new(&v5).unwrap();
        assert!(solver.adapts_to_reach());
        let reach = solver.arm_reach(&v5, Sport::Bike);
        for step in 0..STEPS {
            let f = frame(&v5, &solver, Sport::Bike, step);
            assert_eq!(f.targets, f.reference, "the bar does not move");
            let r = f.posed.residuals;
            for residual in [
                r.left_hand,
                r.right_hand,
                r.left_foot,
                r.right_foot,
                r.pelvis,
            ] {
                assert!(residual < 1e-4, "step {step}: {r:?}");
            }
            // Measured 20.3 to 22.5 degrees over the cycle (2026-12-02).
            let hinge = f.posed.hip_hinge.unwrap().to_degrees();
            assert!((20.0..23.0).contains(&hinge), "step {step}: {hinge}");
            let mid = |points: [V3; 2]| {
                [
                    0.5 * (points[0][1] + points[1][1]),
                    0.5 * (points[0][2] + points[1][2]),
                ]
            };
            let (hip, shoulder) = (mid(f.hip_joints), mid(f.shoulders));
            let torso = (shoulder[0] - hip[0]).atan2((shoulder[1] - hip[1]).abs());
            assert!(
                torso >= adaptation::BIKE_MIN_TORSO_ANGLE,
                "step {step}: {torso}"
            );
            // The arms get V4's extension, not more.
            let hands = [f.targets.contacts.left_hand, f.targets.contacts.right_hand];
            for (side, hand) in hands.iter().enumerate() {
                let used = len(sub(*hand, f.shoulders[side])) / reach[side];
                assert!(
                    used <= adaptation::BIKE_REFERENCE_EXTENSION + 1e-6,
                    "step {step}: {used}"
                );
            }
        }
    }

    /// SkiErg: the hand arc scales by V5's reach over the reference reach
    /// (0.778, a 22.2 % shrink), and the hand goes back on the rigid pole.
    /// The pole tips do not move. The skeleton-only shrink that closed every
    /// frame was 24.5 %, so the derived value does not close them all: 17 of
    /// 100 frames stay open, 87.5 mm at worst (230.3 mm before). That is
    /// recorded, not accepted: where the grip sits beside the wrist, behind
    /// the hips, the arm's usable reach is shorter than its length.
    #[test]
    fn v5_ski_arc_scales_from_reach_and_records_what_stays_open() {
        let v5 = read_v4(GLB, CONTRACT).unwrap();
        let solver = PoseSolver::new(&v5).unwrap();
        let ratio = solver.arm_reach(&v5, Sport::Skierg)[0]
            / adaptation::reference_arm_reach(Sport::Skierg);
        assert!((ratio - 0.7782).abs() < 5e-4, "{ratio}");
        let (mut open, mut worst) = (0, 0.0f64);
        for step in 0..STEPS {
            let f = frame(&v5, &solver, Sport::Skierg, step);
            let (poles, reference) = (f.targets.poles.unwrap(), f.reference.poles.unwrap());
            for (pole, reference) in poles.iter().zip(&reference) {
                assert_eq!(pole.tip, reference.tip, "the plant does not move");
                assert_eq!(pole.basket, reference.basket);
                let shaft = len(sub(pole.tip, pole.root));
                assert!(
                    (shaft - geometry::SKI_POLE_LENGTH).abs() < 1e-6,
                    "step {step}: {shaft}"
                );
            }
            assert_eq!(f.targets.contacts.left_hand, poles[0].root);
            assert_eq!(f.targets.contacts.right_hand, poles[1].root);
            let r = f.posed.residuals;
            assert!(
                r.left_foot.max(r.right_foot).max(r.pelvis) < 1e-4,
                "step {step}: {r:?}"
            );
            let hand = r.left_hand.max(r.right_hand);
            worst = worst.max(hand);
            open += usize::from(hand > 0.001);
        }
        assert_eq!(open, 17);
        assert!((0.0870..0.0880).contains(&worst), "{worst}");
    }

    /// RowErg takes no adaptation in Phase 5: the feet and the oar are
    /// Phase 6's. V5's feet miss the stretcher by 92.4 mm with the legs
    /// straight (V4's by 31.2 mm).
    #[test]
    fn v5_rower_feet_stay_open_until_phase_6() {
        let v5 = read_v4(GLB, CONTRACT).unwrap();
        let solver = PoseSolver::new(&v5).unwrap();
        let mut worst = 0.0f64;
        for step in 0..STEPS {
            let f = frame(&v5, &solver, Sport::Rower, step);
            assert_eq!(f.targets, f.reference);
            worst = worst.max(
                f.posed
                    .residuals
                    .left_foot
                    .max(f.posed.residuals.right_foot),
            );
        }
        assert!((0.0920..0.0928).contains(&worst), "{worst}");
    }
}
