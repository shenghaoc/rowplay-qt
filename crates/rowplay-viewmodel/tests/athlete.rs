// SPDX-License-Identifier: GPL-3.0-or-later
//! The athlete: its pack, its motion, its grip counts and its reach
//! adaptation. Its anatomy is modelled; its semantic frame and motion graph
//! are the web's, checked here against the web reference rig (the web's hero
//! athlete without its mesh, `tests/fixtures/web-reference-rig.glb`).
use rowplay_viewmodel::replay::athlete::{Athlete, LocalTransform, read_athlete};
use rowplay_viewmodel::replay::equipment::quat_mul;
use rowplay_viewmodel::replay::grip::collect_hand_chains;

const GLB: &[u8] = include_bytes!("../../../assets/replay/authored/rowplay-athlete.glb");
const CONTRACT: &str =
    include_str!("../../../assets/replay/authored/rowplay-athlete.contract.json");
const RIG_GLB: &[u8] = include_bytes!("../../../tests/fixtures/web-reference-rig.glb");
const RIG_CONTRACT: &str = include_str!("../../../tests/fixtures/web-reference-rig.contract.json");

/// The rig the web recorded its fixtures on, and the source of the motion.
fn web_reference_rig() -> Athlete {
    read_athlete(RIG_GLB, RIG_CONTRACT).unwrap()
}

fn world(a: &Athlete, pose: &[LocalTransform], joint: usize) -> [f64; 4] {
    a.joints[joint].parent.map_or(pose[joint].rotation, |p| {
        quat_mul(world(a, pose, p), pose[joint].rotation)
    })
}

fn inverse(q: [f64; 4]) -> [f64; 4] {
    [-q[0], -q[1], -q[2], q[3]]
}

fn verify_reference_semantic_bind_bases() {
    let size = u32::from_le_bytes(RIG_GLB[12..16].try_into().unwrap()) as usize;
    let doc: serde_json::Value = serde_json::from_slice(&RIG_GLB[20..20 + size]).unwrap();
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
    let before = web_reference_rig();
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
                let actual = f32::from_le_bytes(RIG_GLB[start..start + 4].try_into().unwrap());
                assert!((actual - f32::from(column == row)).abs() < 1e-7, "{name}");
            }
        }
    }
}

#[test]
fn anatomical_rest_bases_preserve_inherited_world_motion() {
    verify_reference_semantic_bind_bases();
    let a = read_athlete(GLB, CONTRACT).unwrap();
    let before = web_reference_rig();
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
                // The reference rig's node TRS stores the initial animated
                // pose. Its semantic inverse-bind rotations, verified above,
                // are identity.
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
    let a = read_athlete(GLB, CONTRACT).unwrap();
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
        assert!(read_athlete(GLB, &c.to_string()).is_err(), "missing {key}");
    }
    let mut c = original;
    c["measurements"]["triangles"] = 1.into();
    assert!(read_athlete(GLB, &c.to_string()).is_err());
}

fn sha(bytes: &[u8]) -> String {
    rowplay_fixtures::sha256_hex(bytes)
}

#[test]
fn glb_and_contract_come_from_one_export() {
    use rowplay_viewmodel::replay::athlete::{runtime_artifact, verify_export_pair};
    let pin = runtime_artifact(CONTRACT)
        .unwrap()
        .expect("the athlete's contract pins its GLB");
    assert_eq!(pin.filename, "rowplay-athlete.glb");
    verify_export_pair(GLB, CONTRACT, &sha(GLB)).expect("the committed pair matches");

    // Same length, one byte changed: only the hash can tell.
    let mut edited = GLB.to_vec();
    let last = edited.len() - 1;
    edited[last] ^= 1;
    let error = verify_export_pair(&edited, CONTRACT, &sha(&edited)).unwrap_err();
    assert!(error.to_string().contains("SHA-256"), "{error}");

    // Another export's GLB beside this contract.
    let error = verify_export_pair(RIG_GLB, CONTRACT, &sha(RIG_GLB)).unwrap_err();
    assert!(error.to_string().contains("bytes"), "{error}");

    // A caller cannot pass by quoting the pin instead of hashing the bytes
    // it will package: the length is checked against the bytes themselves.
    assert!(verify_export_pair(RIG_GLB, CONTRACT, &pin.sha256).is_err());

    // A modelled contract without the pin fails closed.
    let mut c: serde_json::Value = serde_json::from_str(CONTRACT).unwrap();
    c.as_object_mut().unwrap().remove("runtimeArtifact");
    assert!(verify_export_pair(GLB, &c.to_string(), &sha(GLB)).is_err());
    let mut c: serde_json::Value = serde_json::from_str(CONTRACT).unwrap();
    c["runtimeArtifact"]["sha256"] = "not-a-hash".into();
    assert!(verify_export_pair(GLB, &c.to_string(), &sha(GLB)).is_err());

    // The web reference rig's contract carries no pin; the fixture manifest
    // pins both of its files instead.
    assert_eq!(runtime_artifact(RIG_CONTRACT).unwrap(), None);
    verify_export_pair(RIG_GLB, RIG_CONTRACT, &sha(RIG_GLB)).unwrap();
}

/// Digits that do not report contact, as `(side, digit, surface distance)`.
fn open_digits(
    athlete: &Athlete,
    sport: rowplay_core::models::Sport,
    thumb_oppose: Option<f64>,
) -> Vec<(f64, String, f64)> {
    use rowplay_core::replay::hand_grip::solve_hand_grip_closure_with_frame;
    use rowplay_viewmodel::replay::grip::athlete_closure_options;
    let mut open = Vec::new();
    for side in [-1.0, 1.0] {
        let chains = collect_hand_chains(athlete, side).unwrap();
        let mut options = athlete_closure_options(athlete, sport, side);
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

/// The athlete's helper closure counts, which the runtime gate expects.
///
/// - SkiErg 10/10 and BikeErg 10/10.
/// - RowErg 8/10: both thumbs are open, and that is recorded, not accepted.
///   The web's 0.3 rad scull opposition was measured on the web's hand: its
///   thumb rest pose and its 24 mm first thumb segment. This athlete's thumb
///   root is at the anatomical base with a 54.5 mm first segment, so the
///   same angle swings the knuckle 14.6 mm inside the flat handle-end stop.
///
/// The web's own counts (`replay-current-main-grips.json`: rower 10/10,
/// SkiErg 8/10, bike 10/10) describe the web's hand. rowplay-core's
/// `grip_closure_parity` holds that parity for the pure closure.
///
/// These counts say where the helper chains stop. They do not prove contact
/// of the deformed skin; that is Layer C's measurement.
#[test]
fn the_athletes_grip_counts_are_its_own() {
    use rowplay_core::models::Sport;
    let athlete = read_athlete(GLB, CONTRACT).unwrap();
    assert!(open_digits(&athlete, Sport::Skierg, None).is_empty());
    assert!(open_digits(&athlete, Sport::Bike, None).is_empty());
    let row = open_digits(&athlete, Sport::Rower, None);
    assert_eq!(row.len(), 2, "{row:?}");
    for (_, digit, distance) in row {
        assert_eq!(digit, "thumb");
        // Measured -14.6 mm on both hands (2026-12-02).
        assert!((-0.0150..-0.0142).contains(&distance), "{distance}");
    }
}

/// No single thumb opposition value closes the athlete in all three
/// sports, so none is in the contract (owner rule, 2026-12-02: one value
/// for all sports, derived from the athlete's measured thumb, or leave the
/// thumb open until Layer C).
///
/// The two one-value forms are an offset of the thumb's rest opposition
/// (`web - offset`) and a scale of the web's angle (`web * scale`). The
/// scale derived from the measured first thumb segments, the web reference
/// rig's over the athlete's, is one point of the second form. RowErg needs the opposition at or below about
/// 0.08 rad; SkiErg and BikeErg need about 1.56 to 1.98 rad. No offset and
/// no scale maps 0.3, 1.75 and 1.56 into those ranges together.
#[test]
fn no_single_thumb_opposition_value_closes_every_sport() {
    use rowplay_core::models::Sport;
    use rowplay_viewmodel::replay::grip::closure_options;
    let athlete = read_athlete(GLB, CONTRACT).unwrap();
    let sports = [Sport::Rower, Sport::Skierg, Sport::Bike];
    let web = sports.map(|sport| closure_options(sport, 1.0).thumb_oppose);
    let closes_all = |map: &dyn Fn(f64) -> f64| {
        sports
            .iter()
            .zip(web)
            .all(|(&sport, value)| open_digits(&athlete, sport, Some(map(value))).is_empty())
    };
    // The geometric candidate: keep the thumb pad's arc length.
    let segment = |athlete: &Athlete| {
        let chains = collect_hand_chains(athlete, 1.0).unwrap();
        let thumb = chains.iter().find(|chain| chain.digit == "thumb").unwrap();
        let (a, b) = (thumb.joints[0].position, thumb.joints[1].position);
        (0..3).map(|i| (b[i] - a[i]).powi(2)).sum::<f64>().sqrt()
    };
    let lever = segment(&web_reference_rig()) / segment(&athlete);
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
    assert!(open_digits(&athlete, Sport::Rower, Some(0.0)).is_empty());
}

mod reach {
    //! ADR 0020: the contract adapts to a modelled athlete's reach.
    use super::{CONTRACT, GLB, web_reference_rig};
    use rowplay_core::models::Sport;
    use rowplay_core::replay::rig_pose::solve_rig_pose;
    use rowplay_core::replay::stroke_model::fallback_stroke_pose;
    use rowplay_viewmodel::replay::athlete::{Athlete, LocalTransform, read_athlete};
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
        pub knees: [V3; 2],
        pub wrists: [V3; 2],
    }

    fn joint_positions(athlete: &Athlete, locals: &[LocalTransform]) -> Vec<V3> {
        fn place(
            index: usize,
            athlete: &Athlete,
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
        athlete: &Athlete,
        solver: &PoseSolver,
        sport: Sport,
        step: usize,
    ) -> Frame {
        frame_at(athlete, solver, sport, step as f64 * 2000.0 / STEPS as f64)
    }

    /// The frame at replay step `at` of the 2000-step cycle.
    fn frame_at(athlete: &Athlete, solver: &PoseSolver, sport: Sport, at: f64) -> Frame {
        let name = match sport {
            Sport::Rower => "rower",
            Sport::Skierg => "skierg",
            Sport::Bike => "bike",
        };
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
            knees: [at("v4LeftLowerLeg"), at("v4RightLowerLeg")],
            wrists: [at("v4LeftHand"), at("v4RightHand")],
            posed,
        }
    }

    const SPORTS: [Sport; 3] = [Sport::Rower, Sport::Skierg, Sport::Bike];

    /// The reference reach is not a chosen number: it is the reach of the
    /// rig the web's motion was sized for.
    #[test]
    fn the_reference_reach_is_the_web_rigs_measured_reach() {
        let rig = web_reference_rig();
        let solver = PoseSolver::new(&rig).unwrap();
        for sport in SPORTS {
            for reach in solver.arm_reach(&rig, sport) {
                assert!(
                    (reach - adaptation::reference_arm_reach(sport)).abs() < 1e-12,
                    "{sport:?} {reach}"
                );
            }
        }
        let mut extension = 0.0f64;
        for step in 0..STEPS {
            let f = frame(&rig, &solver, Sport::Bike, step);
            let hands = [f.targets.contacts.left_hand, f.targets.contacts.right_hand];
            for (side, hand) in hands.iter().enumerate() {
                extension = extension.max(
                    len(sub(*hand, f.shoulders[side])) / solver.arm_reach(&rig, Sport::Bike)[side],
                );
            }
        }
        assert!(
            (extension - adaptation::BIKE_REFERENCE_EXTENSION).abs() < 1e-9,
            "{extension}"
        );
    }

    /// On the web reference rig the solver keeps the web's motion exactly:
    /// no target moves and nothing hinges. That keeps the web-parity tests
    /// valid.
    #[test]
    fn the_web_reference_rig_takes_no_reach_adaptation() {
        let rig = web_reference_rig();
        let solver = PoseSolver::new(&rig).unwrap();
        assert!(!solver.adapts_to_reach());
        for sport in SPORTS {
            for step in 0..STEPS {
                let f = frame(&rig, &solver, sport, step);
                assert_eq!(f.targets, f.reference, "{sport:?} step {step}");
                assert_eq!(f.posed.hip_hinge, None);
            }
        }
    }

    /// BikeErg: the hip hinge is solved from the athlete's reach, closes both hands
    /// with the pelvis and the bar where the web puts them, and stays inside
    /// the cited torso-angle bound.
    #[test]
    fn bike_hinge_closes_the_hands_inside_the_torso_bound() {
        let athlete = read_athlete(GLB, CONTRACT).unwrap();
        let solver = PoseSolver::new(&athlete).unwrap();
        assert!(solver.adapts_to_reach());
        let reach = solver.arm_reach(&athlete, Sport::Bike);
        for step in 0..STEPS {
            let f = frame(&athlete, &solver, Sport::Bike, step);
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
            // The arms get the reference extension, not more.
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

    /// SkiErg: the hand arc scales by the athlete's reach over the reference reach
    /// (0.778, a 22.2 % shrink), and the hand goes back on the rigid pole.
    /// The pole tips do not move. The arc scale alone left 17 of 100 frames
    /// open, 94.3 mm at worst over the dense sweep. The hip hinge closes
    /// them (`ski_hinge_closes_the_hands_toward_the_published_hip_range`).
    #[test]
    fn ski_arc_scales_from_reach_and_keeps_the_plant() {
        let athlete = read_athlete(GLB, CONTRACT).unwrap();
        let solver = PoseSolver::new(&athlete).unwrap();
        let ratio = solver.arm_reach(&athlete, Sport::Skierg)[0]
            / adaptation::reference_arm_reach(Sport::Skierg);
        assert!((ratio - 0.7782).abs() < 5e-4, "{ratio}");
        for step in 0..STEPS {
            let f = frame(&athlete, &solver, Sport::Skierg, step);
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
        }
    }

    /// The hip angle, degrees: shoulder midpoint, hip joint midpoint, knee
    /// midpoint, on the solved pose.
    fn hip_angle(f: &Frame) -> f64 {
        let mid = |p: [V3; 2]| {
            [
                0.5 * (p[0][0] + p[1][0]),
                0.5 * (p[0][1] + p[1][1]),
                0.5 * (p[0][2] + p[1][2]),
            ]
        };
        let hip = mid(f.hip_joints);
        let (trunk, thigh) = (sub(mid(f.shoulders), hip), sub(mid(f.knees), hip));
        let cosine = (trunk[0] * thigh[0] + trunk[1] * thigh[1] + trunk[2] * thigh[2])
            / (len(trunk) * len(thigh));
        cosine.clamp(-1.0, 1.0).acos().to_degrees()
    }

    /// The SkiErg cycle's phases as replay steps of the 2000-step cycle.
    const SKI_PHASES: [(&str, std::ops::Range<u32>); 5] = [
        ("plant", 0..300),
        ("pull", 300..540),
        ("release", 540..1100),
        ("recovery", 1100..1900),
        ("approach", 1900..2001),
    ];

    /// SkiErg: the hip hinge is solved from the athlete's reach, on top of
    /// the arc scale. It closes both hands over the whole dense sweep, and
    /// it only moves the hip angle toward the published range.
    ///
    /// Measured 2026-12-02, worst hand residual per phase, arc scale alone
    /// and then with the hinge:
    ///
    /// | Phase | Arc scale alone | With the hinge | Hinge |
    /// |---|---|---|---|
    /// | plant | 0.0 mm | closed | none |
    /// | pull | 58.8 mm | closed | -8.3 to 0 degrees |
    /// | release | 43.8 mm | closed | -12.0 to 0 degrees |
    /// | recovery | 21.4 mm | closed | 0 to 6.4 degrees |
    /// | approach | 21.3 mm | closed | 0 to 6.2 degrees |
    ///
    /// "Closed" is to rounding (under 1e-9 m). With `rotation_between`'s
    /// dead zone the hands were left up to 1.2 mm open; the dead zone is
    /// gone (source map, "Rotation between two directions").
    ///
    /// The hinge extends the trunk where the hands go behind the hips and
    /// flexes it before the plant. The web's own motion holds the hip angle
    /// under the published minimum for part of the cycle (the reference
    /// rig: 58.6 to 101.3 degrees; `the_web_reference_rig_sweep_is_the_comparison`).
    /// So the bound is one-sided: extension where the angle is under the
    /// range's top, flexion where it stays over the range's bottom.
    #[test]
    fn ski_hinge_closes_the_hands_toward_the_published_hip_range() {
        let athlete = read_athlete(GLB, CONTRACT).unwrap();
        let solver = PoseSolver::new(&athlete).unwrap();
        let (least, most) = adaptation::SKI_HIP_ANGLE_RANGE;
        let mut worst = [0.0f64; 5];
        let mut hinges = [(f64::MAX, f64::MIN); 5];
        let mut hips = (f64::MAX, f64::MIN);
        for step in 0..=2000u32 {
            let f = frame_at(&athlete, &solver, Sport::Skierg, f64::from(step));
            let r = f.posed.residuals;
            assert!(
                r.left_foot.max(r.right_foot).max(r.pelvis) < 1e-4,
                "step {step}: {r:?}"
            );
            let phase = SKI_PHASES
                .iter()
                .position(|(_, steps)| steps.contains(&step))
                .unwrap();
            worst[phase] = worst[phase].max(r.left_hand.max(r.right_hand));
            let hinge = f.posed.hip_hinge.unwrap();
            hinges[phase] = (hinges[phase].0.min(hinge), hinges[phase].1.max(hinge));
            let angle = hip_angle(&f);
            hips = (hips.0.min(angle), hips.1.max(angle));
            if hinge > 0.0 {
                assert!(angle >= least.to_degrees() - 1e-6, "step {step}: {angle}");
            } else if hinge < 0.0 {
                assert!(angle <= most.to_degrees() + 1e-6, "step {step}: {angle}");
            }
        }
        // Each range is tight: a change either way fails here.
        let expected = [
            (0.0, 1e-9, 0.0, 0.0),
            (0.0, 1e-9, -8.5, 0.0),
            (0.0, 1e-9, -12.2, 0.0),
            (0.0, 1e-9, 0.0, 6.6),
            (0.0, 1e-9, 0.0, 6.4),
        ];
        for (index, (name, _)) in SKI_PHASES.iter().enumerate() {
            let (low, high, least_hinge, most_hinge) = expected[index];
            assert!(
                (low..high).contains(&worst[index]),
                "{name}: {}",
                worst[index]
            );
            let (from, to) = (hinges[index].0.to_degrees(), hinges[index].1.to_degrees());
            assert!(
                from >= least_hinge && to <= most_hinge,
                "{name}: {from} to {to}"
            );
        }
        // The hinge reaches both ways: extension behind the hips, flexion
        // before the plant.
        assert!(hinges[2].0.to_degrees() < -11.5 && hinges[3].1.to_degrees() > 6.0);
        assert!(
            (62.0..63.0).contains(&hips.0) && (105.0..106.0).contains(&hips.1),
            "{hips:?}"
        );
    }

    /// RowErg takes no adaptation in Phase 5: the feet and the oar are
    /// Phase 6's. The athlete's feet miss the stretcher by 92.4 mm with the
    /// legs straight (the web reference rig's by 31.2 mm).
    #[test]
    fn rower_feet_stay_open_until_phase_6() {
        let athlete = read_athlete(GLB, CONTRACT).unwrap();
        let solver = PoseSolver::new(&athlete).unwrap();
        let mut worst = 0.0f64;
        for step in 0..STEPS {
            let f = frame(&athlete, &solver, Sport::Rower, step);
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

    /// What the dense sweep measures, per sport.
    struct Sweep {
        /// Largest one-step wrist move beyond its hand target's own move.
        snap: f64,
        /// Largest one-step wrist move, target motion included.
        wrist_step: f64,
        /// Largest one-step shoulder move.
        shoulder_step: f64,
        /// Largest one-step change of the hip hinge, radians.
        hinge_step: f64,
        /// Hip angle range, degrees.
        hips: (f64, f64),
        hand: f64,
        foot: f64,
        pelvis: f64,
    }

    /// The contact pass over the replay's own 2000-step cycle: residuals,
    /// and continuity of the wrist and of the hip hinge.
    fn sweep(athlete: &Athlete, solver: &PoseSolver, sport: Sport) -> Sweep {
        let mut out = Sweep {
            snap: 0.0,
            wrist_step: 0.0,
            shoulder_step: 0.0,
            hinge_step: 0.0,
            hips: (f64::MAX, f64::MIN),
            hand: 0.0,
            foot: 0.0,
            pelvis: 0.0,
        };
        let mut previous: Option<Frame> = None;
        for step in 0..=2000 {
            let f = frame_at(athlete, solver, sport, f64::from(step));
            let r = f.posed.residuals;
            out.hand = out.hand.max(r.left_hand.max(r.right_hand));
            out.foot = out.foot.max(r.left_foot.max(r.right_foot));
            out.pelvis = out.pelvis.max(r.pelvis);
            let angle = hip_angle(&f);
            out.hips = (out.hips.0.min(angle), out.hips.1.max(angle));
            if let Some(p) = &previous {
                let targets = [
                    (f.targets.contacts.left_hand, p.targets.contacts.left_hand),
                    (f.targets.contacts.right_hand, p.targets.contacts.right_hand),
                ];
                for (side, (now, before)) in targets.into_iter().enumerate() {
                    let moved = len(sub(f.wrists[side], p.wrists[side]));
                    out.snap = out.snap.max(moved - len(sub(now, before)));
                    out.wrist_step = out.wrist_step.max(moved);
                    out.shoulder_step = out
                        .shoulder_step
                        .max(len(sub(f.shoulders[side], p.shoulders[side])));
                }
                if let (Some(a), Some(b)) = (f.posed.hip_hinge, p.posed.hip_hinge) {
                    out.hinge_step = out.hinge_step.max((a - b).abs());
                }
            }
            previous = Some(f);
        }
        out
    }

    /// The largest one-step wrist move beyond its hand target's own move
    /// that any sport may make, metres: the RowErg's level. The athlete's
    /// RowErg measures 27.3 mm near the finish, the web reference rig's
    /// 25.1 mm.
    const WRIST_SNAP_BOUND: f64 = 0.028;

    /// Continuity over the dense sweep, every sport: no wrist moves more
    /// than the RowErg's level in one step beyond its target's own move,
    /// and no shoulder moves more than that in one step.
    ///
    /// The SkiErg's wrist moved 102.3 mm in one step before the wrist
    /// refinements read the forearm on the hand's own side
    /// (`PoseSolver::ski_refined`), and 83 mm where the reach shortfall
    /// switch moved the target.
    #[test]
    fn no_wrist_or_shoulder_jumps_over_the_dense_sweep() {
        let athlete = read_athlete(GLB, CONTRACT).unwrap();
        let solver = PoseSolver::new(&athlete).unwrap();
        for sport in SPORTS {
            let s = sweep(&athlete, &solver, sport);
            assert!(s.snap < WRIST_SNAP_BOUND, "{sport:?} wrist {}", s.snap);
            assert!(
                s.shoulder_step < WRIST_SNAP_BOUND,
                "{sport:?} shoulder {}",
                s.shoulder_step
            );
        }
    }

    /// The athlete's own closure, residual bounds and continuity over the
    /// dense sweep (measured 2026-12-02). The web-parity tests in `pose.rs`
    /// run on the web reference rig; these run on the athlete the app draws.
    /// The athlete's hand residual is always against the real grip: the
    /// web's forgiven shortfall moves the target, and the reference rig
    /// keeps it.
    ///
    /// BikeErg and SkiErg are closed and continuous. RowErg is not, and its
    /// figures are recorded, not accepted:
    ///
    /// - RowErg: the feet miss the stretcher by 92.4 mm (Phase 6), the hands
    ///   miss the handle by up to 26.4 mm, and the wrist jumps 27.3 mm in
    ///   one step near the finish. The reference rig: 31.3 mm, 4.5 mm
    ///   against its moved target, and 25.1 mm.
    /// - SkiErg: the hands close to rounding. The wrist moves at most 8.8 mm
    ///   in one step beyond its target, 22.2 mm with it (the target itself
    ///   moves 20.4 mm in one step at the release), and the shoulder 8.8 mm
    ///   as the hinge follows. The reference rig: 9.0 mm and 29.1 mm.
    ///
    /// Each range is tight, so a change in either direction fails here and
    /// the record gets updated with its cause.
    #[test]
    fn closure_residuals_and_continuity_over_the_dense_sweep() {
        let athlete = read_athlete(GLB, CONTRACT).unwrap();
        let solver = PoseSolver::new(&athlete).unwrap();

        let bike = sweep(&athlete, &solver, Sport::Bike);
        assert!(bike.hand.max(bike.foot).max(bike.pelvis) < 1e-4);
        assert!(bike.snap < 1e-4, "{}", bike.snap);
        // 0.000099 rad per step: the hinge follows the cycle smoothly.
        assert!(bike.hinge_step < 2e-4, "{}", bike.hinge_step);

        let row = sweep(&athlete, &solver, Sport::Rower);
        assert!(row.pelvis < 1e-6, "{}", row.pelvis);
        assert!((0.0920..0.0928).contains(&row.foot), "{}", row.foot);
        assert!((0.0261..0.0267).contains(&row.hand), "{}", row.hand);
        assert!((0.0268..0.0277).contains(&row.snap), "{}", row.snap);
        assert!(
            (0.0318..0.0326).contains(&row.wrist_step),
            "{}",
            row.wrist_step
        );

        let ski = sweep(&athlete, &solver, Sport::Skierg);
        assert!(ski.foot.max(ski.pelvis) < 1e-6);
        assert!(ski.hand < 1e-9, "{}", ski.hand);
        assert!((0.0084..0.0092).contains(&ski.snap), "{}", ski.snap);
        assert!(
            (0.0218..0.0227).contains(&ski.wrist_step),
            "{}",
            ski.wrist_step
        );
        assert!(
            (0.0084..0.0093).contains(&ski.shoulder_step),
            "{}",
            ski.shoulder_step
        );
        // 1.19 degrees in the step where the target itself moves 20.4 mm.
        let hinge_step = ski.hinge_step.to_degrees();
        assert!((1.1..1.3).contains(&hinge_step), "{hinge_step}");
    }

    /// The same sweep on the web reference rig, for the comparison above.
    #[test]
    fn the_web_reference_rig_sweep_is_the_comparison() {
        let rig = web_reference_rig();
        let solver = PoseSolver::new(&rig).unwrap();
        let row = sweep(&rig, &solver, Sport::Rower);
        assert!((0.0310..0.0316).contains(&row.foot), "{}", row.foot);
        assert!((0.0043..0.0046).contains(&row.hand), "{}", row.hand);
        assert!((0.0248..0.0254).contains(&row.snap), "{}", row.snap);
        let ski = sweep(&rig, &solver, Sport::Skierg);
        assert!((0.0088..0.0092).contains(&ski.hand), "{}", ski.hand);
        assert!((0.0288..0.0294).contains(&ski.snap), "{}", ski.snap);
        let bike = sweep(&rig, &solver, Sport::Bike);
        assert!(bike.hand.max(bike.foot).max(bike.pelvis) < 1e-4);
        assert!(bike.snap < 1e-4, "{}", bike.snap);
        // The web's own SkiErg motion holds the hip angle under the
        // published minimum (92 degrees) for part of the cycle.
        assert!(
            (58.0..59.0).contains(&ski.hips.0) && (101.0..102.0).contains(&ski.hips.1),
            "{:?}",
            ski.hips
        );
    }

    /// The steps the owner poses the SkiErg grip at: the plant and the
    /// release. `tools/blender/ski_grip_pose.py` writes them into the
    /// athlete's `.blend` as pose actions.
    const SKI_GRIP_POSES: [(&str, u32); 2] = [("plant", 0), ("release", 651)];

    /// The solver's pose at those steps, as the seed the pose actions start
    /// from: every joint's local transform and each pole, in the athlete's
    /// root space (metres, +Y up, facing +Z; quaternions `x, y, z, w`).
    fn ski_grip_seed() -> serde_json::Value {
        let athlete = read_athlete(GLB, CONTRACT).unwrap();
        let solver = PoseSolver::new(&athlete).unwrap();
        let transform = |t: [f64; 3], r: [f64; 4]| vec![t[0], t[1], t[2], r[0], r[1], r[2], r[3]];
        let mut poses = serde_json::Map::new();
        for (name, step) in SKI_GRIP_POSES {
            let f = frame_at(&athlete, &solver, Sport::Skierg, f64::from(step));
            let poles = f.targets.poles.unwrap();
            let pole = |index: usize| {
                let d = poles[index].direction;
                serde_json::json!({
                    "grip": poles[index].root,
                    "up": [-d[0], -d[1], -d[2]],
                })
            };
            let locals: Vec<Vec<f64>> = f
                .posed
                .locals
                .iter()
                .map(|local| transform(local.translation, local.rotation))
                .collect();
            poses.insert(
                name.to_owned(),
                serde_json::json!({
                    "step": step,
                    "locals": locals,
                    "poles": { "left": pole(0), "right": pole(1) },
                }),
            );
        }
        serde_json::json!({
            "about": "The solver's SkiErg pose at the steps the owner poses the grip at. \
                      Written by the athlete tests; never edited by hand.",
            "space": "athlete root: metres, +Y up, facing +Z; quaternions x, y, z, w; \
                      a transform is tx, ty, tz, qx, qy, qz, qw, local to the parent joint; \
                      a pole is its grip point and the unit direction up its shaft",
            "joints": athlete.joints.iter().map(|j| j.name.clone()).collect::<Vec<_>>(),
            "parents": athlete.joints.iter().map(|j| j.parent).collect::<Vec<_>>(),
            "rest": athlete
                .joints
                .iter()
                .map(|j| transform(j.translation, j.rotation))
                .collect::<Vec<_>>(),
            "poses": poses,
        })
    }

    fn numbers(value: &serde_json::Value, out: &mut Vec<f64>) {
        match value {
            serde_json::Value::Number(n) => out.push(n.as_f64().unwrap()),
            serde_json::Value::Array(items) => items.iter().for_each(|v| numbers(v, out)),
            serde_json::Value::Object(map) => map.values().for_each(|v| numbers(v, out)),
            _ => {}
        }
    }

    /// The committed seed is the solver's pose now. If the solver's SkiErg
    /// pose changes, this fails; write the seed again with
    /// `ROWPLAY_WRITE_SKI_GRIP_SEED=1 cargo test -p rowplay-viewmodel --test athlete the_ski_grip_seed`
    /// and pose the `.blend` again from it (`tools/blender/README.md`).
    #[test]
    fn the_ski_grip_seed_is_the_solvers_pose() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/blender/ski_grip_seed.json");
        let seed = ski_grip_seed();
        if std::env::var_os("ROWPLAY_WRITE_SKI_GRIP_SEED").is_some() {
            let text = serde_json::to_string_pretty(&seed).unwrap() + "\n";
            std::fs::write(&path, text).unwrap();
        }
        let committed: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(committed["joints"], seed["joints"]);
        assert_eq!(committed["parents"], seed["parents"]);
        let (mut have, mut want) = (Vec::new(), Vec::new());
        numbers(&committed, &mut have);
        numbers(&seed, &mut want);
        assert_eq!(have.len(), want.len());
        for (index, (a, b)) in have.iter().zip(&want).enumerate() {
            assert!((a - b).abs() < 1e-9, "number {index}: {a} against {b}");
        }
    }
}
