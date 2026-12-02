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
    use rowplay_viewmodel::replay::grip::closure_options;
    let mut open = Vec::new();
    for side in [-1.0, 1.0] {
        let chains = collect_hand_chains(athlete, side).unwrap();
        let mut options = closure_options(sport, side);
        if let Some(value) = thumb_oppose {
            options.thumb_oppose = value;
        }
        let solved = solve_hand_grip_closure_with_frame(
            &chains,
            &options,
            athlete.grip_hand_frame(sport, side),
        );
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
    use rowplay_core::replay::wrist::{
        WRIST_NORM_EXTENSION, WRIST_NORM_FLEXION, WRIST_NORM_RADIAL, WRIST_NORM_ULNAR,
    };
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
        /// Per hand: (flexion, radial deviation), radians; extension and
        /// ulnar deviation are negative.
        pub wrist_angles: [(f64, f64); 2],
        /// SkiErg, per hand: the angle between the hand's thumbward axis
        /// and the pole, radians. 0 is the square grip; a closed hand
        /// holds the pole at `Athlete::closed_grip_obliquity`.
        pub pole_pivot: [f64; 2],
    }

    fn dot(a: V3, b: V3) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }
    fn unit(a: V3) -> V3 {
        let l = len(a);
        [a[0] / l, a[1] / l, a[2] / l]
    }

    /// What a goniometer reads at the wrist, from the posed joints alone:
    /// the forearm's direction seen in the hand's own frame.
    fn wrist_angles(
        athlete: &Athlete,
        locals: &[LocalTransform],
        positions: &[V3],
    ) -> [(f64, f64); 2] {
        let mut out = [(0.0, 0.0); 2];
        for (index, (side, hand, forearm)) in [
            (-1.0, "v4LeftHand", "v4LeftForearm"),
            (1.0, "v4RightHand", "v4RightForearm"),
        ]
        .into_iter()
        .enumerate()
        {
            let hand = athlete.joint_index(hand).unwrap();
            let elbow = athlete.joint_index(forearm).unwrap();
            let frame = athlete.hand_frame(side);
            let rotation = super::world(athlete, locals, hand);
            let long = unit(rotate_vec(rotation, frame.long_axis));
            let normal = rotate_vec(rotation, frame.palm_normal);
            let normal = unit(sub(
                normal,
                [
                    long[0] * dot(normal, long),
                    long[1] * dot(normal, long),
                    long[2] * dot(normal, long),
                ],
            ));
            let thumb = rotate_vec(rotation, frame.thumbward(side));
            let t0 = dot(thumb, long);
            let t1 = dot(thumb, normal);
            let thumb = unit([
                thumb[0] - long[0] * t0 - normal[0] * t1,
                thumb[1] - long[1] * t0 - normal[1] * t1,
                thumb[2] - long[2] * t0 - normal[2] * t1,
            ]);
            let f = unit(sub(positions[hand], positions[elbow]));
            let flexion = (-dot(f, normal)).atan2(dot(f, long));
            let radial = (-dot(f, thumb)).clamp(-1.0, 1.0).asin();
            out[index] = (flexion, radial);
        }
        out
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
        frame_at_rate(athlete, solver, sport, at, 30.0)
    }

    /// The frame at replay step `at` of the 2000-step cycle, at a stroke
    /// rate in strokes per minute.
    fn frame_at_rate(
        athlete: &Athlete,
        solver: &PoseSolver,
        sport: Sport,
        at: f64,
        rate: f64,
    ) -> Frame {
        let name = match sport {
            Sport::Rower => "rower",
            Sport::Skierg => "skierg",
            Sport::Bike => "bike",
        };
        let stroke = fallback_stroke_pose(sport, at / 2000.0 * std::f64::consts::TAU, rate);
        let rig = solve_rig_pose(sport, &stroke, at * 3.0, false);
        let reference = rig_targets(&rig);
        let clip = athlete.clip_for(name).unwrap();
        let time = clip_fraction(
            stroke.cycle_frac,
            stroke.phase,
            stroke.drive_frac,
            clip.drive_end,
        ) * f64::from(clip.duration);
        let cycle = warped_cycle(stroke.warped_phase);
        let targets = solver.adapt_targets(athlete, sport, clip, time, &reference, &|poles| {
            grip_frames(sport, &rig, Some(poles), cycle)
        });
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
            wrist_angles: wrist_angles(athlete, &posed.locals, &positions),
            pole_pivot: [(-1.0, "v4LeftHand", 0), (1.0, "v4RightHand", 1)].map(
                |(side, hand, index)| {
                    let hand = athlete.joint_index(hand).unwrap();
                    let thumb = rotate_vec(
                        super::world(athlete, &posed.locals, hand),
                        athlete.hand_frame(side).thumbward(side),
                    );
                    dot(unit(thumb), frames[index].shaft_thumbward)
                        .clamp(-1.0, 1.0)
                        .acos()
                },
            ),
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
    /// Measured 2026-12-03 with the pole grip's freedom
    /// (`pole_grip_freedom`) and the pole solve on the closed hand's own
    /// reach (`adapt_targets`): every phase closes to rounding, and the
    /// hinge acts only in the release (steps 656 to 720), where it extends
    /// the trunk by at most 1.10 degrees. There the pole is in flight and
    /// the web's pole tip is further from the shoulder than the pole and
    /// the arm together, so no grip on that pole is in reach. The tips stay
    /// the web's (ADR 0020), and the trunk takes the difference.
    ///
    /// Before that the hinge also reached 2.90 degrees late in the pull,
    /// 0 to 2.7 degrees in five steps from step 458. The pole solve kept
    /// the grip inside a reach that counts the hand in line with the arm,
    /// and a hand closed across a pole is not. The oblique closed grip took
    /// it to 0.92 degrees and the pole solve's own reach to 0. Before the
    /// hand could turn about the pole the hinge reached -12.0 to +6.4
    /// degrees and left up to 1.2 mm open.
    ///
    /// The web's own motion holds the hip angle under the published minimum
    /// for part of the cycle (the reference rig: 58.6 to 101.3 degrees;
    /// `the_web_reference_rig_sweep_is_the_comparison`). So the bound is
    /// one-sided: extension where the angle is under the range's top,
    /// flexion where it stays over the range's bottom.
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
        // Each range is tight: a change either way fails here. Degrees.
        let expected = [(0.0, 0.0), (0.0, 0.0), (-1.2, -1.0), (0.0, 0.0), (0.0, 0.0)];
        for (index, (name, _)) in SKI_PHASES.iter().enumerate() {
            assert!(worst[index] < 1e-9, "{name}: {}", worst[index]);
            let (low, high) = expected[index];
            let (from, to) = (hinges[index].0.to_degrees(), hinges[index].1.to_degrees());
            assert!(
                (low..=high).contains(&from) && to == 0.0,
                "{name}: {from} to {to}"
            );
        }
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

    /// What one rendered frame at 60 fps changes, over a whole cycle from
    /// `phases` starting offsets: the hip hinge (degrees), the hip angle
    /// (degrees), the left shoulder's move (metres), and the change of that
    /// move from one frame to the next (metres).
    fn per_frame(
        athlete: &Athlete,
        solver: &PoseSolver,
        sport: Sport,
        rate: f64,
        speed: f64,
        phases: u32,
    ) -> (f64, f64, f64, f64) {
        // One frame is 1/60 s, and the cycle's 2000 steps take 60/rate s.
        let per_frame = 2000.0 * speed * rate / 3600.0;
        let mut out = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        for phase in 0..phases {
            let start = per_frame * f64::from(phase) / f64::from(phases);
            let count = (2000.0 / per_frame).ceil() as usize + 2;
            let frames: Vec<Frame> = (0..count)
                .map(|k| {
                    let at = start + per_frame * k as f64;
                    frame_at_rate(athlete, solver, sport, at, rate)
                })
                .collect();
            let mut before: Option<V3> = None;
            for pair in frames.windows(2) {
                let hinge = |f: &Frame| f.posed.hip_hinge.unwrap_or(0.0).to_degrees();
                out.0 = out.0.max((hinge(&pair[1]) - hinge(&pair[0])).abs());
                out.1 = out.1.max((hip_angle(&pair[1]) - hip_angle(&pair[0])).abs());
                let moved = sub(pair[1].shoulders[0], pair[0].shoulders[0]);
                out.2 = out.2.max(len(moved));
                if let Some(before) = before {
                    out.3 = out.3.max(len(sub(moved, before)));
                }
                before = Some(moved);
            }
        }
        out
    }

    /// The SkiErg per rendered frame at 60 fps, against the RowErg at every
    /// playback speed the app offers (measured 2026-12-02). The rates are
    /// the demo library's medians: SkiErg 40 strokes a minute, RowErg 28.
    ///
    /// | speed | SkiErg hinge | hip angle | shoulder | change | RowErg hip angle | shoulder | change |
    /// |---|---|---|---|---|---|---|---|
    /// | 0.5 | 1.10 | 1.26 | 9.3 mm | 12.3 mm | 8.75 | 17.9 mm | 5.7 mm |
    /// | 1 | 1.10 | 2.51 | 18.6 mm | 13.9 mm | 13.01 | 35.4 mm | 11.6 mm |
    /// | 1.5 | 1.10 | 3.76 | 27.8 mm | 21.3 mm | 15.71 | 52.5 mm | 16.8 mm |
    /// | 2 | 1.06 | 5.01 | 37.1 mm | 28.2 mm | 18.79 | 69.0 mm | 22.5 mm |
    /// | 4 | 1.01 | 9.96 | 73.7 mm | 61.5 mm | 28.11 | 133.0 mm | 59.5 mm |
    ///
    /// (angles in degrees; "change" is how much the shoulder's move differs
    /// from one frame to the next).
    ///
    /// The SkiErg's hip angle and shoulder move less per frame than the
    /// RowErg's at every speed. Its frame-to-frame change is still above
    /// the RowErg's at every speed, for two reasons:
    ///
    /// - From 1x up it is the web's own motion: the web reference rig's
    ///   SkiErg reads 14.8, 22.6, 29.9 and 65.1 mm, more than the athlete.
    /// - At half speed it is the hinge in the release: 12.3 mm at step 664,
    ///   against 7.1 mm for the web reference rig. The web's flying pole
    ///   tip goes out of the athlete's reach there within a few steps
    ///   (`ski_hinge_closes_the_hands_toward_the_published_hip_range`).
    ///   It is recorded and open, and nothing is smoothed.
    ///
    /// Before the oblique closed grip and the pole solve's own reach, the
    /// hinge reached 2.89 degrees per frame late in the pull, the shoulder
    /// 18.5 mm and the change 21.7 mm at half speed.
    #[test]
    fn the_skierg_per_frame_against_the_rowerg() {
        let athlete = read_athlete(GLB, CONTRACT).unwrap();
        let solver = PoseSolver::new(&athlete).unwrap();
        for speed in [0.5, 1.0, 1.5, 2.0, 4.0] {
            let ski = per_frame(&athlete, &solver, Sport::Skierg, 40.0, speed, 4);
            let row = per_frame(&athlete, &solver, Sport::Rower, 28.0, speed, 4);
            assert!(ski.0 < 1.15, "speed {speed}: hinge {}", ski.0);
            assert!(ski.1 < row.1, "speed {speed}: hip {} {}", ski.1, row.1);
            assert!(ski.2 < row.2, "speed {speed}: shoulder {} {}", ski.2, row.2);
        }
        let ski = per_frame(&athlete, &solver, Sport::Skierg, 40.0, 0.5, 8);
        let row = per_frame(&athlete, &solver, Sport::Rower, 28.0, 0.5, 8);
        assert!((0.0090..0.0096).contains(&ski.2), "ski shoulder {}", ski.2);
        assert!((0.0175..0.0183).contains(&row.2), "row shoulder {}", row.2);
        assert!((0.0119..0.0127).contains(&ski.3), "ski change {}", ski.3);
        assert!((0.0054..0.0060).contains(&row.3), "row change {}", row.3);
    }

    /// Prints the SkiErg wrist at every step of the dense sweep as CSV: the
    /// source of `docs/evidence/blender054-macos/ski-wrist-per-step.csv`.
    /// Run with `-- --ignored --nocapture` and keep the `CSV,` lines.
    #[test]
    #[ignore = "evidence generator, not a check"]
    fn print_the_skierg_wrist_per_step() {
        let athlete = read_athlete(GLB, CONTRACT).unwrap();
        let solver = PoseSolver::new(&athlete).unwrap();
        println!(
            "CSV,step,phase,side,flexion_deg,radial_deg,past_norm_deg,pole_pivot_deg,hip_hinge_deg"
        );
        for step in 0..=2000u32 {
            let f = frame_at(&athlete, &solver, Sport::Skierg, f64::from(step));
            let phase = SKI_PHASES
                .iter()
                .find(|(_, steps)| steps.contains(&step))
                .unwrap()
                .0;
            for (side, name) in ["left", "right"].into_iter().enumerate() {
                let (flexion, radial) = f.wrist_angles[side];
                let past = (flexion - WRIST_NORM_FLEXION)
                    .max(-flexion - WRIST_NORM_EXTENSION)
                    .max(radial - WRIST_NORM_RADIAL)
                    .max(-radial - WRIST_NORM_ULNAR)
                    .max(0.0);
                println!(
                    "CSV,{step},{phase},{name},{:.2},{:.2},{:.2},{:.2},{:.3}",
                    flexion.to_degrees(),
                    radial.to_degrees(),
                    past.to_degrees(),
                    f.pole_pivot[side].to_degrees(),
                    f.posed.hip_hinge.unwrap_or(0.0).to_degrees(),
                );
            }
        }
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
    /// The SkiErg's wrist moved 102.3 mm in one step while the web's wrist
    /// refinements read the forearm's angle about the pole where it wraps
    /// (the athlete's hand now takes the pole's own freedom, `pole_grip` in
    /// `pose.rs`), and 83 mm where the reach shortfall switch moved the
    /// target.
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
    /// keeps it. Dropping it for the athlete also moved the hands, because
    /// the solver's later passes aimed at the moved target: the RowErg's by
    /// up to 26.3 mm toward the handle (34.9 mm from it before, 26.4 mm
    /// now), and the BikeErg's by 34.5 to 35.8 mm onto the hoods at every
    /// step (measured 2026-12-02 against the tree before the change).
    ///
    /// BikeErg and SkiErg are closed and continuous. RowErg is not, and its
    /// figures are recorded, not accepted:
    ///
    /// - RowErg: the feet miss the stretcher by 92.4 mm (Phase 6), the hands
    ///   miss the handle by up to 26.4 mm, and the wrist jumps 27.3 mm in
    ///   one step near the finish. The reference rig: 31.3 mm, 4.5 mm
    ///   against its moved target, and 25.1 mm.
    /// - SkiErg: the hands close to rounding. The wrist moves at most
    ///   17.8 mm in one step beyond its target, 28.8 mm with it (the target
    ///   itself moves 20.4 mm in one step at the release), the shoulder
    ///   2.1 mm and the hinge 0.31 degrees. The reference rig: 9.0 mm open,
    ///   and 29.1 mm in one step.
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
        assert!((0.0173..0.0182).contains(&ski.snap), "{}", ski.snap);
        assert!(
            (0.0283..0.0293).contains(&ski.wrist_step),
            "{}",
            ski.wrist_step
        );
        assert!(
            (0.0019..0.0023).contains(&ski.shoulder_step),
            "{}",
            ski.shoulder_step
        );
        let hinge_step = ski.hinge_step.to_degrees();
        assert!((0.29..0.33).contains(&hinge_step), "{hinge_step}");
    }

    /// Worst wrist angles over the dense sweep, degrees (flexion, extension,
    /// radial deviation, ulnar deviation), the number of steps with a wrist
    /// outside the normal range, and the largest pole pivot, degrees.
    fn wrist_range(athlete: &Athlete, solver: &PoseSolver, sport: Sport) -> ([f64; 4], usize, f64) {
        wrist_range_over(athlete, solver, sport, 0..2001)
    }

    /// [`wrist_range`] over some steps of the 2000-step cycle.
    fn wrist_range_over(
        athlete: &Athlete,
        solver: &PoseSolver,
        sport: Sport,
        steps: std::ops::Range<u32>,
    ) -> ([f64; 4], usize, f64) {
        let norm = [
            WRIST_NORM_FLEXION,
            WRIST_NORM_EXTENSION,
            WRIST_NORM_RADIAL,
            WRIST_NORM_ULNAR,
        ];
        let mut worst = [0.0f64; 4];
        let mut outside = 0;
        let mut pivot = 0.0f64;
        for step in steps {
            let f = frame_at(athlete, solver, sport, f64::from(step));
            let mut out = false;
            for (side, (flexion, radial)) in f.wrist_angles.into_iter().enumerate() {
                for (index, angle) in [flexion, -flexion, radial, -radial].into_iter().enumerate() {
                    worst[index] = worst[index].max(angle.to_degrees());
                    // The solver stops at the norm itself; 1e-9 rad is
                    // rounding, not a tolerance.
                    out |= angle > norm[index] + 1e-9;
                }
                pivot = pivot.max(f.pole_pivot[side].to_degrees());
            }
            outside += usize::from(out);
        }
        (worst, outside, pivot)
    }

    /// The wrist guard: the athlete's wrists against the normal range of
    /// motion (the AAOS values, `WRIST_NORM_*`: flexion 80, extension 70,
    /// radial deviation 20, ulnar deviation 30 degrees) at every step of
    /// the dense sweep. The angles are what a goniometer reads on the posed
    /// joints (`wrist_angles`), not the solver's own bookkeeping.
    ///
    /// SkiErg (`pole_grip_freedom`): the hand turns about the pole's round
    /// grip in every phase. The closed hand holds the pole obliquely, at
    /// the athlete's own knuckle line (10.85 degrees,
    /// `Athlete::closed_grip_obliquity`), and the pole pivots in the palm
    /// from there only as far as its strap carries it, which is as far as
    /// its basket is off the course. Worst over each phase ("pole in the
    /// hand" is the pole's angle from square across the hand):
    ///
    /// | Phase | Flexion | Extension | Radial | Ulnar | Steps outside | Pole in the hand |
    /// |---|---|---|---|---|---|---|
    /// | Plant | 3.6 | 0 | 0 | 69.9 | 220 of 300 | 10.8 |
    /// | Pull | 29.9 | 0 | 6.1 | 57.4 | 114 of 240 | 21.8 |
    /// | Release | 19.6 | 4.4 | 20.0 | 0 | 0 of 560 | 70.9 |
    /// | Recovery | 26.1 | 9.0 | 20.0 | 30.0 | 0 of 800 | 74.1 |
    /// | Approach | 3.9 | 0 | 0 | 69.9 | 51 of 101 | 42.0 |
    ///
    /// The plant, the pull and the approach are outside the range in ulnar
    /// deviation, by up to 39.9 degrees, on 385 steps of 2001. With the
    /// square grip they read 79.2, 67.2 and 80.8 degrees, on 429 steps.
    /// The oblique grip is not enough, and no fixed grip could be
    /// (`no_closed_grip_holds_the_loaded_phases_inside_the_range`). It is
    /// recorded and left to show. With the pole free to pivot in every
    /// phase no step was outside, and the pole crossed a closed hand at up
    /// to 45 degrees in the plant. Before either, the sweep read extension
    /// 139.8, radial 82.3 and ulnar 76.5 degrees.
    ///
    /// RowErg and BikeErg hold a handle that cannot turn in the hand: an
    /// oar handle and a bar's hoods. Their grip frames are the web's and
    /// stay as they are. Their figures are recorded, not accepted:
    ///
    /// - RowErg: radial deviation reaches 36.3 degrees (norm 20) near the
    ///   finish, and 179 steps of 2001 are outside.
    /// - BikeErg: ulnar deviation is 32.7 degrees (norm 30) at every step.
    ///
    /// Each range is tight, so a change in either direction fails here.
    #[test]
    fn wrists_against_the_normal_range_over_the_dense_sweep() {
        let athlete = read_athlete(GLB, CONTRACT).unwrap();
        let solver = PoseSolver::new(&athlete).unwrap();
        let near = |value: f64, expected: f64| (value - expected).abs() < 0.3;

        // Flexion, extension, radial, ulnar, steps outside, pivot.
        let expected = [
            ([3.6, 0.0, 0.0, 69.9], 220, 10.8),
            ([29.9, 0.0, 6.1, 57.4], 114, 21.8),
            ([19.6, 4.4, 20.0, 0.0], 0, 70.9),
            ([26.1, 9.0, 20.0, 30.0], 0, 74.1),
            ([3.9, 0.0, 0.0, 69.9], 51, 42.0),
        ];
        let mut total = 0;
        for ((name, steps), (angles, count, most)) in SKI_PHASES.into_iter().zip(expected) {
            let (ski, outside, pivot) = wrist_range_over(&athlete, &solver, Sport::Skierg, steps);
            assert!(
                (0..4).all(|index| near(ski[index], angles[index])),
                "{name}: {ski:?}"
            );
            assert!(outside.abs_diff(count) <= 2, "{name}: {outside}");
            assert!(near(pivot, most), "{name}: {pivot}");
            total += outside;
        }
        assert!(total.abs_diff(385) <= 4, "{total}");

        let (row, outside, _) = wrist_range(&athlete, &solver, Sport::Rower);
        assert!((170..190).contains(&outside), "{outside}");
        assert!(
            near(row[0], 62.8) && near(row[1], 2.8) && near(row[2], 36.3) && near(row[3], 26.0),
            "{row:?}"
        );

        let (bike, outside, _) = wrist_range(&athlete, &solver, Sport::Bike);
        assert_eq!(outside, 2001);
        assert!(
            bike[0] == 0.0 && near(bike[1], 39.3) && bike[2] == 0.0 && near(bike[3], 32.7),
            "{bike:?}"
        );
    }

    /// The closed-grip angle is the athlete's own knuckle line, on both
    /// hands, inside the 10 to 20 degrees from square that Pheasant gives
    /// for a firmly held cylindrical handle (`Athlete::closed_grip_obliquity`
    /// cites it). The web reference rig has no hand calibration and none.
    #[test]
    fn the_closed_grip_angle_is_the_athletes_knuckle_line() {
        let athlete = read_athlete(GLB, CONTRACT).unwrap();
        for side in [-1.0, 1.0] {
            let oblique = athlete.closed_grip_obliquity(side).to_degrees();
            assert!((10.80..10.90).contains(&oblique), "{side}: {oblique}");
            assert!((10.0..=20.0).contains(&oblique));
        }
        let rig = web_reference_rig();
        assert_eq!(rig.closed_grip_obliquity(-1.0), 0.0);
        assert_eq!(rig.closed_grip_obliquity(1.0), 0.0);
    }

    /// Why the oblique grip does not bring the plant and the pull inside
    /// the range, and why no fixed grip angle could.
    ///
    /// While the basket is on the course the hand is closed and the pole
    /// lies at one angle in it. The wrist's deviation then follows the
    /// angle between the forearm and the pole, and over those steps that
    /// angle sweeps further than a wrist deviates at all: the deviation
    /// goes from 69.9 degrees ulnar at the plant (the forearm 10.8 degrees
    /// from the pole) to 2.0 degrees ulnar in the pull (the forearm across
    /// the pole), a sweep of 67.9 degrees, against a normal range of 50
    /// degrees from full radial to full ulnar. Any fixed grip angle moves
    /// both ends together.
    ///
    /// The sweep is the web's motion, not the athlete's reach: the web
    /// reference rig's forearm is 8.9 degrees from the pole at the plant
    /// and 83.2 degrees at step 300, with the elbow hanging under the hand
    /// in both.
    #[test]
    fn no_closed_grip_holds_the_loaded_phases_inside_the_range() {
        let athlete = read_athlete(GLB, CONTRACT).unwrap();
        let solver = PoseSolver::new(&athlete).unwrap();
        let closed = athlete.closed_grip_obliquity(-1.0);
        let (mut least, mut most) = (f64::MAX, f64::MIN);
        for step in 0..=2000u32 {
            let f = frame_at(&athlete, &solver, Sport::Skierg, f64::from(step));
            // Closed and loaded: the basket is on the course up to step
            // 500, and the pole lies at the closed grip's own angle.
            if step >= 500 || (f.pole_pivot[0] - closed).abs() > 1e-6 {
                continue;
            }
            let ulnar = -f.wrist_angles[0].1.to_degrees();
            least = least.min(ulnar);
            most = most.max(ulnar);
        }
        assert!((1.8..2.2).contains(&least), "{least}");
        assert!((69.7..70.1).contains(&most), "{most}");
        let range = (WRIST_NORM_RADIAL + WRIST_NORM_ULNAR).to_degrees();
        assert!(most - least > range + 10.0, "{} {range}", most - least);
    }

    /// The web reference rig's wrists over the same sweep, for comparison:
    /// the web's own motion is outside the normal range in every sport.
    #[test]
    fn the_web_reference_rig_wrists_are_the_comparison() {
        let rig = web_reference_rig();
        let solver = PoseSolver::new(&rig).unwrap();
        let near = |value: f64, expected: f64| (value - expected).abs() < 0.3;
        let (ski, outside, _) = wrist_range(&rig, &solver, Sport::Skierg);
        assert!((1650..1680).contains(&outside), "{outside}");
        assert!(
            near(ski[1], 126.1) && near(ski[2], 68.8) && near(ski[3], 65.4),
            "{ski:?}"
        );
        let (row, outside, _) = wrist_range(&rig, &solver, Sport::Rower);
        assert!((325..345).contains(&outside), "{outside}");
        assert!(near(row[3], 35.0), "{row:?}");
        let (bike, outside, _) = wrist_range(&rig, &solver, Sport::Bike);
        assert_eq!(outside, 2001);
        assert!(near(bike[1], 54.7) && near(bike[3], 31.7), "{bike:?}");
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
}
