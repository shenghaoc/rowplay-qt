// SPDX-License-Identifier: GPL-3.0-or-later
//! Scratch probe (not committed).
#![allow(clippy::all, clippy::pedantic, missing_docs)]

use glam::{DQuat, DVec3};
use rowplay_core::models::Sport;
use rowplay_core::replay::hand_grip::{
    ClosureOptions, GripClosure, HandDigitChain, HandFrame, solve_hand_grip_closure_with_frame,
};
use rowplay_viewmodel::replay::athlete::{Side, read_athlete};
use rowplay_viewmodel::replay::body::BodySolver;
use rowplay_viewmodel::replay::grip::{athlete_closure_options, athlete_hand_chains};
use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};

const GLB: &[u8] = include_bytes!("../../../assets/replay/authored/rowplay-athlete.glb");
const SHELL: &[u8] = include_bytes!("../../../assets/replay/authored/rowing-shell.glb");
const POLE: &[u8] = include_bytes!("../../../assets/replay/authored/ski-pole.glb");
const RIGS: &[u8] = include_bytes!("../../../assets/replay/rowplay-rigs-v3.glb");

const CUP: f64 = 0.14;

fn cup_chain(chain: &HandDigitChain, side: f64) -> HandDigitChain {
    let Some(cup) = &chain.cup_node else {
        return chain.clone();
    };
    let roll = DQuat::from_axis_angle(DVec3::Y, -side.signum() * CUP);
    let conjugate = (cup.quaternion * roll) * cup.quaternion.inverse();
    let mut out = chain.clone();
    for joint in &mut out.joints {
        joint.position = conjugate * (joint.position - cup.position) + cup.position;
        joint.quaternion = conjugate * joint.quaternion;
    }
    out
}

pub fn points(chain: &HandDigitChain, flex: [f64; 3], oppose: f64) -> Vec<DVec3> {
    let mut pp = chain.joints[0].position;
    let mut pq = chain.joints[0].quaternion
        * DQuat::from_axis_angle(DVec3::Z, oppose)
        * DQuat::from_axis_angle(DVec3::X, -flex[0]);
    let mut out = vec![pp];
    for stage in 1..chain.joints.len() {
        let j = &chain.joints[stage];
        let p = &chain.joints[stage - 1];
        let lp = p.quaternion.inverse() * (j.position - p.position);
        let lq = p.quaternion.inverse() * j.quaternion;
        let wp = pq * lp + pp;
        let wq = pq * lq * DQuat::from_axis_angle(DVec3::X, -flex[stage]);
        out.push(wp);
        pp = wp;
        pq = wq;
    }
    out.push(pp + pq * DVec3::new(0.0, chain.tip_length, 0.0));
    out
}

fn solved_points(
    chains: &[HandDigitChain],
    closure: &GripClosure,
    side: f64,
) -> Vec<(&'static str, Vec<DVec3>)> {
    chains
        .iter()
        .map(|c| {
            let c2 = cup_chain(c, side);
            let mut flex = [0.0; 3];
            let mut oppose = 0.0;
            for (k, j) in c.joints.iter().enumerate() {
                let pose = closure.poses.iter().find(|p| p.helper == j.helper).unwrap();
                flex[k] = pose.flex;
                if k == 0 {
                    oppose = pose.oppose;
                }
            }
            (c.digit, points(&c2, flex, oppose))
        })
        .collect()
}

fn coords(frame: &HandFrame, side: f64, radius: f64, p: DVec3) -> [f64; 3] {
    // axial (thumbward), radial distance, and angle about the axis from the palm direction.
    let centre = frame.channel_centre(radius);
    let axis = frame.thumbward(side).normalize();
    let d = p - centre;
    let axial = d.dot(axis);
    let radial = d - axis * axial;
    let palm = (frame.palm_contact - centre);
    let palm = (palm - axis * palm.dot(axis)).normalize();
    let other = axis.cross(palm);
    let angle = radial.dot(other).atan2(radial.dot(palm)).to_degrees();
    [axial * 1000.0, radial.length() * 1000.0, angle]
}

#[test]
fn probe() {
    let athlete = read_athlete(GLB).unwrap();
    let meshes = GripMeshes::read(SHELL, POLE, RIGS).unwrap();
    let surfaces = GripSurfaces::measure(&athlete, &meshes).unwrap();
    let solver = BodySolver::new(&athlete, surfaces.clone()).unwrap();
    for side in Side::BOTH {
        let s = side.sign();
        let frame = solver.hand_frame(side);
        let g = surfaces.grip(Sport::Skierg, side);
        println!(
            "\n=== {side:?}: seat {:.3} extent {:?} drawn {:?}",
            g.surface.radius * 1000.0,
            g.extent,
            g.drawn
        );
        println!("frame {frame:?}");
        let chains = athlete_hand_chains(&athlete, side).unwrap();
        let options = athlete_closure_options(&athlete, Sport::Skierg, side, frame, &chains, &g.surface);
        println!("main oppose {:.4}", options.thumb_oppose);
        println!("flesh {:?} thumb {:?}", options.finger_flesh, options.thumb_flesh);
        let closure = solve_hand_grip_closure_with_frame(&chains, &options, frame);
        for c in &closure.contacts {
            println!("  {} d {:.5} seg {:?} contact {}", c.digit, c.surface_distance, c.segment_surface_distance, c.contact);
        }
        for p in &closure.poses {
            println!("  {} flex {:.4} oppose {:.4}", p.helper, p.flex, p.oppose);
        }
        for (digit, pts) in solved_points(&chains, &closure, s) {
            let cs: Vec<String> = pts
                .iter()
                .map(|p| {
                    let c = coords(&frame, s, g.surface.radius, *p);
                    format!("[{:.1} {:.1} {:.0}°]", c[0], c[1], c[2])
                })
                .collect();
            println!("  {digit}: {}", cs.join(" "));
        }
        // The plain closure at 1.75 on the drawn grip, no pose surface.
        let mut plain: ClosureOptions = options.clone();
        plain.thumb_oppose = 1.75;
        plain.finger_backs = None;
        let closure2 = solve_hand_grip_closure_with_frame(&chains, &plain, frame);
        println!(" plain 1.75:");
        for c in closure2.contacts.iter().filter(|c| c.digit == "thumb") {
            println!("  {} d {:.5} contact {}", c.digit, c.surface_distance, c.contact);
        }
        for p in closure2.poses.iter().filter(|p| p.helper.contains("Thumb")) {
            println!("  {} flex {:.4} oppose {:.4}", p.helper, p.flex, p.oppose);
        }
        for (digit, pts) in solved_points(&chains, &closure2, s).into_iter().filter(|x| x.0 == "thumb") {
            let cs: Vec<String> = pts
                .iter()
                .map(|p| {
                    let c = coords(&frame, s, g.surface.radius, *p);
                    format!("[{:.1} {:.1} {:.0}°]", c[0], c[1], c[2])
                })
                .collect();
            println!("  {digit}: {}", cs.join(" "));
        }
        // the thumb rest chain
        let thumb = chains.iter().find(|c| c.digit == "thumb").unwrap();
        for oppose in [0.0, 0.5, 1.0, 1.5, 1.75, 2.0] {
            let pts = points(thumb, [0.0; 3], s * oppose);
            let cs: Vec<String> = pts
                .iter()
                .map(|p| {
                    let c = coords(&frame, s, g.surface.radius, *p);
                    format!("[{:.1} {:.1} {:.0}°]", c[0], c[1], c[2])
                })
                .collect();
            println!("  thumb straight oppose {oppose}: {}", cs.join(" "));
            let axis = frame.thumbward(s).normalize();
            let q = thumb.joints[0].quaternion * DQuat::from_axis_angle(DVec3::X.cross(DVec3::Y).normalize(), s * oppose);
            let fx = q * DVec3::X;
            let ly = q * DVec3::Y;
            println!("     cmc flex axis . pole {:.3}   long . pole {:.3}", fx.dot(axis), ly.dot(axis));
        }
        let lens: Vec<f64> = thumb.joints.windows(2).map(|w| (w[1].position - w[0].position).length() * 1000.0).collect();
        println!("  thumb bone lengths {lens:?} tip {:.1}", thumb.tip_length * 1000.0);
        for c in &chains {
            let lens: Vec<f64> = c.joints.windows(2).map(|w| (w[1].position - w[0].position).length() * 1000.0).collect();
            println!("  {} lengths {:?} tip {:.1}", c.digit, lens, c.tip_length * 1000.0);
        }
        let pivot = solver.pole_pivot(side);
        println!("  pivot least {:.4}° most {:.4}° binding {:?} bound {:.5}", pivot.least.to_degrees(), pivot.most.to_degrees(), pivot.binding, pivot.bound);
    }
}

pub struct SkinMesh {
    pub rest: Vec<DVec3>,
    pub joints: Vec<[usize; 4]>,
    pub weights: Vec<[f64; 4]>,
    pub triangles: Vec<[usize; 3]>,
}

pub fn read_skin_mesh(bytes: &[u8]) -> SkinMesh {
    let gltf = gltf::Gltf::from_slice(bytes).unwrap();
    let blob = gltf.blob.as_deref().unwrap();
    let mesh = gltf.meshes().next().unwrap();
    let mut s = SkinMesh { rest: vec![], joints: vec![], weights: vec![], triangles: vec![] };
    for primitive in mesh.primitives() {
        let reader = primitive.reader(|_| Some(blob));
        let offset = s.rest.len();
        s.rest.extend(reader.read_positions().unwrap().map(|p| DVec3::from_array(p.map(f64::from))));
        s.joints.extend(reader.read_joints(0).unwrap().into_u16().map(|j| j.map(usize::from)));
        s.weights.extend(reader.read_weights(0).unwrap().into_f32().map(|w| w.map(f64::from)));
        let idx: Vec<usize> = reader.read_indices().unwrap().into_u32().map(|i| i as usize + offset).collect();
        s.triangles.extend(idx.as_chunks::<3>().0.iter().copied());
    }
    s
}

pub fn first_exit(origin: DVec3, dir: DVec3, pts: &[DVec3], tris: &[[usize; 3]]) -> Option<f64> {
    let mut best: Option<(f64, bool)> = None;
    for t in tris {
        let (a, b, c) = (pts[t[0]], pts[t[1]], pts[t[2]]);
        let e1 = b - a;
        let e2 = c - a;
        let h = dir.cross(e2);
        let det = e1.dot(h);
        if det.abs() <= 1e-18 {
            continue;
        }
        let inv = 1.0 / det;
        let s = origin - a;
        let u = inv * s.dot(h);
        let q = s.cross(e1);
        let v = inv * dir.dot(q);
        let tt = inv * e2.dot(q);
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && tt > 0.0 {
            if best.is_none_or(|(bt, _)| tt < bt) {
                best = Some((tt, e1.cross(e2).dot(dir) > 0.0));
            }
        }
    }
    best.and_then(|(t, leaves)| leaves.then_some(t))
}

#[test]
fn probe_flesh() {
    use rowplay_viewmodel::replay::athlete::{Digit, Segment};
    let athlete = read_athlete(GLB).unwrap();
    let skin = read_skin_mesh(GLB);
    println!("vertices {} triangles {}", skin.rest.len(), skin.triangles.len());
    for side in Side::BOTH {
        for digit in [Digit::Index, Digit::Middle, Digit::Ring, Digit::Pinky, Digit::Thumb] {
            let helpers: Vec<usize> = [Segment::Proximal, Segment::Intermediate, Segment::Distal]
                .map(|s| athlete.helper(side, Some(digit), s).unwrap())
                .to_vec();
            let on_digit = |v: usize| -> f64 {
                skin.joints[v].iter().zip(skin.weights[v]).filter(|(j, _)| helpers.contains(j)).map(|(_, w)| w).sum()
            };
            let own: Vec<[usize; 3]> = skin
                .triangles
                .iter()
                .filter(|t| t.iter().all(|&v| on_digit(v) > 0.5))
                .copied()
                .collect();
            let bind = |seg: Segment| {
                let j = athlete.helper(side, Some(digit), seg).unwrap();
                athlete.joints[j].inverse_bind.inverse()
            };
            let depth = |seg: Segment, along: f64, sign: f64| {
                let m = bind(seg);
                let x = m.x_axis.truncate();
                let y = m.y_axis.truncate().normalize();
                let z = m.z_axis.truncate().normalize();
                let _ = x;
                let o = m.w_axis.truncate() + y * along;
                first_exit(o, z * sign, &skin.rest, &own)
            };
            let tip = *athlete.hands.get(side).tip_lengths.get(digit);
            let exported = athlete.hands.get(side).digit_flesh.get(digit);
            for sign in [-1.0, 1.0] {
                let i = depth(Segment::Intermediate, 0.0, sign);
                let d = depth(Segment::Distal, 0.0, sign);
                let pad = (0..=64)
                    .filter_map(|k| depth(Segment::Distal, tip * k as f64 / 64.0, sign).map(|v| (k, v)))
                    .fold((0, 0.0_f64), |b, n| if n.1 > b.1 { n } else { b });
                let prox = depth(Segment::Proximal, 0.0, sign);
                println!(
                    "{side:?} {digit:?} {} own {}: prox {:?} int {:?} dist {:?} pad {:.6} at {}/64  exported {:?}",
                    if sign < 0.0 { "palm" } else { "back" },
                    own.len(),
                    prox,
                    i,
                    d,
                    pad.1,
                    pad.0,
                    if sign < 0.0 { Some(exported) } else { None }
                );
            }
        }
    }
}

#[test]
fn dump_baseline() {
    use rowplay_core::replay::rig_pose::solve_rig_pose;
    use rowplay_core::replay::stroke_model::fallback_stroke_pose;
    use rowplay_viewmodel::replay::body::skin_locals;
    use rowplay_viewmodel::replay::grip::athlete_grip_table;
    use std::fmt::Write as _;
    let out_path = std::env::var("ZZ_BASELINE").expect("ZZ_BASELINE");
    let athlete = read_athlete(GLB).unwrap();
    let meshes = GripMeshes::read(SHELL, POLE, RIGS).unwrap();
    let surfaces = GripSurfaces::measure(&athlete, &meshes).unwrap();
    let solver = BodySolver::new(&athlete, surfaces).unwrap();
    let bits = |v: f64| format!("{:016x}", v.to_bits());
    let q = |r: DQuat| r.to_array().map(bits).join(",");
    let p = |r: DVec3| r.to_array().map(bits).join(",");
    let mut s = String::new();
    let mut tables = Vec::new();
    for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
        let both = Side::BOTH.map(|side| {
            athlete_grip_table(&athlete, sport, side, solver.hand_frame(side), solver.grip_surface(sport, side)).unwrap()
        });
        for t in &both {
            for (name, r) in &t.poses {
                let tag = if sport == Sport::Skierg && name.contains("Thumb") { "THUMB" } else { "" };
                writeln!(s, "grip {sport:?} {name} {} {tag}", q(*r)).unwrap();
            }
            writeln!(s, "grip {sport:?} contacts {}/{}", t.contacts, t.digits).unwrap();
        }
        tables.push(both);
    }
    for side in Side::BOTH {
        let pv = solver.pole_pivot(side);
        writeln!(s, "pivot {side:?} {} {} {:?} {} {} {} {} PIVOT", bits(pv.least), bits(pv.most), pv.binding, bits(pv.bound), p(pv.anchor), p(pv.thumbward), p(pv.centre)).unwrap();
    }
    for step in 0..=2000u32 {
        let at = f64::from(step);
        let stroke = fallback_stroke_pose(Sport::Skierg, at / 2000.0 * std::f64::consts::TAU, 30.0);
        let rig = solve_rig_pose(Sport::Skierg, &stroke, at * 3.0, false);
        let posed = solver.pose_stroke(&rig);
        let locals = skin_locals(&athlete, &posed.posed, &tables[1]);
        for (j, l) in locals.iter().enumerate() {
            let name = &athlete.joints[j].name;
            let tag = if name.contains("Thumb") { "THUMB" } else { "" };
            writeln!(s, "ski {step} {name} {} {} {tag}", p(l.translation), q(l.rotation)).unwrap();
        }
        writeln!(s, "ski {step} correctives {:?}", posed.posed.deformation.correctives.map(bits)).unwrap();
        if let Some(poles) = &posed.posed.poles {
            for pole in poles {
                writeln!(s, "ski {step} pole {} {} {}", p(pole.root), p(pole.tip), p(pole.basket)).unwrap();
            }
        }
    }
    std::fs::write(out_path, s).unwrap();
}

pub fn measure_backs(athlete: &rowplay_viewmodel::replay::athlete::Athlete, skin: &SkinMesh, side: Side) -> rowplay_core::replay::hand_grip::FingerFlesh {
    use rowplay_core::replay::hand_grip::{FingerFlesh, StationFlesh};
    use rowplay_viewmodel::replay::athlete::{Digit, Segment};
    let one = |digit: Digit| {
        let helpers: Vec<usize> = [Segment::Proximal, Segment::Intermediate, Segment::Distal]
            .map(|s| athlete.helper(side, Some(digit), s).unwrap())
            .to_vec();
        let on_digit = |v: usize| -> f64 {
            skin.joints[v].iter().zip(skin.weights[v]).filter(|(j, _)| helpers.contains(j)).map(|(_, w)| w).sum()
        };
        let own: Vec<[usize; 3]> = skin.triangles.iter().filter(|t| t.iter().all(|&v| on_digit(v) > 0.5)).copied().collect();
        let depth = |seg: Segment, along: f64| {
            let j = athlete.helper(side, Some(digit), seg).unwrap();
            let m = athlete.joints[j].inverse_bind.inverse();
            let y = m.y_axis.truncate().normalize();
            let z = m.z_axis.truncate().normalize();
            first_exit(m.w_axis.truncate() + y * along, z, &skin.rest, &own)
        };
        let tip = *athlete.hands.get(side).tip_lengths.get(digit);
        let pad = (0..=64).filter_map(|k| depth(Segment::Distal, tip * k as f64 / 64.0)).fold(0.0_f64, f64::max);
        StationFlesh { intermediate: depth(Segment::Intermediate, 0.0).unwrap(), distal: depth(Segment::Distal, 0.0).unwrap(), pad }
    };
    FingerFlesh { index: one(Digit::Index), middle: one(Digit::Middle), ring: one(Digit::Ring), pinky: one(Digit::Pinky) }
}

pub fn cone(point: DVec3, a: DVec3, b: DVec3, ra: f64, rb: f64) -> f64 {
    (0..=2000).map(|k| { let t = k as f64 / 2000.0; (a + (b - a) * t - point).length() - (ra + (rb - ra) * t) }).fold(f64::INFINITY, f64::min)
}

#[test]
fn scan_oppose() {
    let athlete = read_athlete(GLB).unwrap();
    let skin = read_skin_mesh(GLB);
    let meshes = GripMeshes::read(SHELL, POLE, RIGS).unwrap();
    let surfaces = GripSurfaces::measure(&athlete, &meshes).unwrap();
    let solver = BodySolver::new(&athlete, surfaces.clone()).unwrap();
    let only = std::env::var("ZZ_SIDE").ok();
    for side in Side::BOTH {
        if only.as_deref().is_some_and(|o| o != format!("{side:?}")) { continue; }
        let s = side.sign();
        let frame = solver.hand_frame(side);
        let g = surfaces.grip(Sport::Skierg, side);
        let chains = athlete_hand_chains(&athlete, side).unwrap();
        let mut options = athlete_closure_options(&athlete, Sport::Skierg, side, frame, &chains, &g.surface);
        let backs = measure_backs(&athlete, &skin, side);
        println!("\n=== {side:?} backs {backs:?}");
        options.finger_backs = Some(backs);
        let thumb_flesh = options.thumb_flesh.unwrap();
        let mut o = 0.3;
        while o <= 2.61 {
            options.thumb_oppose = o;
            let closure = solve_hand_grip_closure_with_frame(&chains, &options, frame);
            let pts = solved_points(&chains, &closure, s);
            let fingers: Vec<(&str, Vec<DVec3>)> = pts.iter().filter(|x| x.0 != "thumb").cloned().collect();
            let thumb = &pts.iter().find(|x| x.0 == "thumb").unwrap().1;
            let flex: Vec<f64> = closure.poses.iter().filter(|p| p.helper.contains("Thumb")).map(|p| p.flex).collect();
            let rep = closure.contacts.iter().find(|c| c.digit == "thumb").unwrap();
            let mut line = format!("o {o:.2} flex [{:.3} {:.3} {:.3}] rep {:+.2}mm", flex[0], flex[1], flex[2], rep.surface_distance * 1000.0);
            for (k, p) in thumb.iter().enumerate().skip(1) {
                let c = coords(&frame, s, g.surface.radius, *p);
                let fl = thumb_flesh.under(k, 3);
                // grip clearance
                let centre = frame.channel_centre(g.surface.radius);
                let axis = frame.thumbward(s).normalize();
                let d = *p - centre;
                let basis = rowplay_core::replay::hand_grip::section_basis(centre, axis);
                let gc = g.surface.clearance_at(d.dot(axis), [d.dot(basis[0]), d.dot(basis[1])]) - fl;
                let (bc, bf) = fingers.iter().map(|(name, fp)| {
                    let back = backs.of(name).unwrap();
                    let v = (0..3).map(|seg| cone(*p, fp[seg], fp[seg + 1], back.under(seg, 3), back.under(seg + 1, 3))).fold(f64::INFINITY, f64::min);
                    (v - fl, *name)
                }).fold((f64::INFINITY, ""), |b, n| if n.0 < b.0 { n } else { b });
                line += &format!(" | p{k} [{:.0} {:.0} {:.0}°] g{:+.1} {}{:+.1}", c[0], c[1], c[2], gc * 1000.0, &bf[..1], bc * 1000.0);
            }
            println!("{line}");
            o += 0.05;
        }
    }
}

/// Writes the closed hand (skinned at rest with the grip table) and the grip
/// revolution, in the hand frame, as a JSON file for the renderer.
pub fn dump_hand(
    athlete: &rowplay_viewmodel::replay::athlete::Athlete,
    skin: &SkinMesh,
    side: Side,
    frame: HandFrame,
    surface: &rowplay_core::replay::hand_grip::GripSurface,
    poses: &[(String, DQuat)],
    path: &str,
) {
    use glam::DAffine3;
    use rowplay_viewmodel::replay::athlete::{BoneRole, Digit, Limb, Segment};
    let n = athlete.joints.len();
    let mut rot = vec![DQuat::IDENTITY; n];
    let mut pos = vec![DVec3::ZERO; n];
    let mut done = vec![false; n];
    fn place(i: usize, a: &rowplay_viewmodel::replay::athlete::Athlete, poses: &[(String, DQuat)], rot: &mut Vec<DQuat>, pos: &mut Vec<DVec3>, done: &mut Vec<bool>) {
        if done[i] { return; }
        let j = &a.joints[i];
        let local = poses.iter().find(|(nm, _)| *nm == j.name).map_or(j.rotation, |(_, r)| *r);
        match j.parent {
            None => { rot[i] = local; pos[i] = j.translation; }
            Some(p) => { place(p, a, poses, rot, pos, done); pos[i] = pos[p] + rot[p] * j.translation; rot[i] = rot[p] * local; }
        }
        done[i] = true;
    }
    for i in 0..n { place(i, athlete, poses, &mut rot, &mut pos, &mut done); }
    let palette: Vec<DAffine3> = (0..n).map(|i| DAffine3::from_rotation_translation(rot[i], pos[i]) * DAffine3::from_mat4(athlete.joints[i].inverse_bind)).collect();
    let hand = athlete.joint(BoneRole::sided(side, Limb::Hand));
    let to_hand = DAffine3::from_rotation_translation(rot[hand], pos[hand]).inverse();
    let tag_of = |j: usize| -> usize {
        for (k, d) in [Digit::Thumb, Digit::Index, Digit::Middle, Digit::Ring, Digit::Pinky].iter().enumerate() {
            for s in [Segment::Proximal, Segment::Intermediate, Segment::Distal] {
                if athlete.helper(side, Some(*d), s) == Some(j) { return k + 1; }
            }
        }
        0
    };
    let mut verts = Vec::new();
    let mut tags = Vec::new();
    for v in 0..skin.rest.len() {
        let mut m = DAffine3::ZERO;
        let mut best = (0.0, 0usize);
        for (j, w) in skin.joints[v].iter().zip(skin.weights[v]) {
            m.matrix3 += palette[*j].matrix3 * w;
            m.translation += palette[*j].translation * w;
            if w > best.0 { best = (w, *j); }
        }
        let p = to_hand.transform_point3(m.transform_point3(skin.rest[v]));
        verts.push(p);
        tags.push(tag_of(best.1));
    }
    let near: Vec<bool> = verts.iter().map(|p| p.length() < 0.2).collect();
    let tris: Vec<[usize; 3]> = skin.triangles.iter().filter(|t| t.iter().all(|&v| near[v])).copied().collect();
    let centre = frame.channel_centre(surface.radius);
    let axis = frame.thumbward(side.sign()).normalize();
    let basis = rowplay_core::replay::hand_grip::section_basis(centre, axis);
    let profile: Vec<[f64; 2]> = match &surface.shape {
        rowplay_core::replay::hand_grip::GripShape::Revolution(p) => p.iter().copied().collect(),
        _ => vec![[-0.08, surface.radius], [0.033, surface.radius]],
    };
    let json = serde_json::json!({
        "verts": verts.iter().map(|p| p.to_array()).collect::<Vec<_>>(),
        "tags": tags,
        "tris": tris,
        "centre": centre.to_array(),
        "axis": axis.to_array(),
        "basis": [basis[0].to_array(), basis[1].to_array()],
        "profile": profile,
        "palm": frame.palm_contact.to_array(),
    });
    std::fs::write(path, json.to_string()).unwrap();
}

#[test]
fn render_case() {
    use rowplay_viewmodel::replay::grip::athlete_grip_table;
    let _ = athlete_grip_table;
    let athlete = read_athlete(GLB).unwrap();
    let skin = read_skin_mesh(GLB);
    let meshes = GripMeshes::read(SHELL, POLE, RIGS).unwrap();
    let surfaces = GripSurfaces::measure(&athlete, &meshes).unwrap();
    let solver = BodySolver::new(&athlete, surfaces.clone()).unwrap();
    let side = if std::env::var("ZZ_SIDE").as_deref() == Ok("Left") { Side::Left } else { Side::Right };
    let frame = solver.hand_frame(side);
    let g = surfaces.grip(Sport::Skierg, side);
    let chains = athlete_hand_chains(&athlete, side).unwrap();
    let mut options = athlete_closure_options(&athlete, Sport::Skierg, side, frame, &chains, &g.surface);
    if std::env::var_os("ZZ_NOBACKS").is_none() {
        options.finger_backs = Some(measure_backs(&athlete, &skin, side));
    }
    let o: f64 = std::env::var("ZZ_OPPOSE").map(|v| v.parse().unwrap()).unwrap_or(1.75);
    options.thumb_oppose = o;
    let closure = solve_hand_grip_closure_with_frame(&chains, &options, frame);
    let rest = |name: &str| athlete.joint_index(name).map(|j| athlete.joints[j].rotation);
    let mut poses = Vec::new();
    for chain in &chains {
        let mut helpers: Vec<String> = Vec::new();
        if let Some(cup) = &chain.cup_node { helpers.push(cup.helper.clone()); }
        helpers.extend(chain.joints.iter().map(|j| j.helper.clone()));
        for h in helpers {
            if poses.iter().any(|(n, _): &(String, DQuat)| *n == h) { continue; }
            let r = rest(&h).unwrap();
            let is_cup = h.ends_with("Fingers");
            let (flex, oppose) = closure.poses.iter().find(|p| p.helper == h).map_or((0.0, 0.0), |p| (p.flex, p.oppose));
            poses.push((h, rowplay_core::replay::hand_grip::pose_digit_stage(r, flex, oppose, side.sign(), is_cup)));
        }
    }
    if let Ok(flex) = std::env::var("ZZ_THUMB_FLEX") {
        // override thumb flexes: "a,b,c"
        let f: Vec<f64> = flex.split(',').map(|v| v.parse().unwrap()).collect();
        let thumb = chains.iter().find(|c| c.digit == "thumb").unwrap();
        for (k, j) in thumb.joints.iter().enumerate() {
            let r = rest(&j.helper).unwrap();
            let oppose = if k == 0 { side.sign() * o } else { 0.0 };
            let e = poses.iter_mut().find(|(n, _)| *n == j.helper).unwrap();
            e.1 = rowplay_core::replay::hand_grip::pose_digit_stage(r, f[k], oppose, side.sign(), false);
        }
    }
    for p in closure.poses.iter().filter(|p| p.helper.contains("Thumb")) { println!("{} {:.4} {:.4}", p.helper, p.flex, p.oppose); }
    dump_hand(&athlete, &skin, side, frame, &g.surface, &poses, &std::env::var("ZZ_OUT").unwrap());
}

/// Stage flex axes and palmar directions of the thumb in pole coordinates.
#[test]
fn thumb_axes() {
    let athlete = read_athlete(GLB).unwrap();
    let meshes = GripMeshes::read(SHELL, POLE, RIGS).unwrap();
    let surfaces = GripSurfaces::measure(&athlete, &meshes).unwrap();
    let solver = BodySolver::new(&athlete, surfaces.clone()).unwrap();
    for side in Side::BOTH {
        let s = side.sign();
        let frame = solver.hand_frame(side);
        let g = surfaces.grip(Sport::Skierg, side);
        let centre = frame.channel_centre(g.surface.radius);
        let axis = frame.thumbward(s).normalize();
        let palm = frame.palm_contact - centre;
        let palm = (palm - axis * palm.dot(axis)).normalize();
        let other = axis.cross(palm);
        let chains = athlete_hand_chains(&athlete, side).unwrap();
        let thumb = cup_chain(chains.iter().find(|c| c.digit == "thumb").unwrap(), s);
        let loc = |p: DVec3, v: DVec3| {
            let d = p - centre;
            let r = d - axis * d.dot(axis);
            let rad = r.normalize();
            let tan = axis.cross(rad);
            format!("(ax {:+.2} rad {:+.2} ccw {:+.2})", v.dot(axis), v.dot(rad), v.dot(tan))
        };
        println!("=== {side:?}");
        for oppose in [0.0, 0.5, 1.0, 1.75] {
            for flex in [[0.0, 0.0, 0.0], [0.6, 0.0, 0.0]] {
                // pose frames
                let mut pp = thumb.joints[0].position;
                let mut pq = thumb.joints[0].quaternion * DQuat::from_axis_angle(DVec3::Z, s * oppose);
                let mut lines = vec![];
                for stage in 0..thumb.joints.len() {
                    if stage > 0 {
                        let j = &thumb.joints[stage];
                        let p = &thumb.joints[stage - 1];
                        let lp = p.quaternion.inverse() * (j.position - p.position);
                        let lq = p.quaternion.inverse() * j.quaternion;
                        pp = pq * lp + pp;
                        pq = pq * lq;
                    }
                    lines.push(format!("  s{stage} X {} -Z {} Y {}", loc(pp, pq * DVec3::X), loc(pp, -(pq * DVec3::Z)), loc(pp, pq * DVec3::Y)));
                    pq = pq * DQuat::from_axis_angle(DVec3::X, -flex[stage]);
                }
                println!(" oppose {oppose} flex {flex:?}");
                for l in lines { println!("{l}"); }
            }
        }
        let _ = other;
    }
}

pub fn cone_cf(point: DVec3, start: DVec3, end: DVec3, rs: f64, re: f64) -> f64 {
    let from = start - point;
    let run = end - start;
    let (run_sq, cross, from_sq) = (run.dot(run), from.dot(run), from.dot(from));
    let slope = re - rs;
    let at = |t: f64| (run_sq * t * t + 2.0 * cross * t + from_sq).max(0.0).sqrt() - (rs + slope * t);
    let mut least = at(0.0).min(at(1.0));
    if run_sq > f64::EPSILON && run_sq > slope * slope {
        let spread = (run_sq * from_sq - cross * cross).max(0.0);
        let st = slope * (spread / (run_sq - slope * slope)).sqrt();
        least = least.min(at(((st - cross) / run_sq).clamp(0.0, 1.0)));
    }
    least
}

/// Brute-force search of thumb poses that wrap onto the finger backs.
#[test]
fn search_wrap() {
    let athlete = read_athlete(GLB).unwrap();
    let skin = read_skin_mesh(GLB);
    let meshes = GripMeshes::read(SHELL, POLE, RIGS).unwrap();
    let surfaces = GripSurfaces::measure(&athlete, &meshes).unwrap();
    let solver = BodySolver::new(&athlete, surfaces.clone()).unwrap();
    let only = std::env::var("ZZ_SIDE").ok();
    for side in Side::BOTH {
        if only.as_deref().is_some_and(|o| o != format!("{side:?}")) { continue; }
        let s = side.sign();
        let frame = solver.hand_frame(side);
        let g = surfaces.grip(Sport::Skierg, side);
        let chains = athlete_hand_chains(&athlete, side).unwrap();
        let options = athlete_closure_options(&athlete, Sport::Skierg, side, frame, &chains, &g.surface);
        let backs = measure_backs(&athlete, &skin, side);
        let closure = solve_hand_grip_closure_with_frame(&chains, &options, frame);
        let pts = solved_points(&chains, &closure, s);
        let fingers: Vec<(&str, Vec<DVec3>)> = pts.iter().filter(|x| x.0 != "thumb").cloned().collect();
        let tf = options.thumb_flesh.unwrap();
        let thumb = cup_chain(chains.iter().find(|c| c.digit == "thumb").unwrap(), s);
        let centre = frame.channel_centre(g.surface.radius);
        let axis = frame.thumbward(s).normalize();
        let basis = rowplay_core::replay::hand_grip::section_basis(centre, axis);
        let top = g.extent[1];
        let grip = |p: DVec3| { let d = p - centre; g.surface.clearance_at(d.dot(axis), [d.dot(basis[0]), d.dot(basis[1])]) };
        let back = |p: DVec3, which: &[&str]| -> f64 {
            fingers.iter().filter(|(n, _)| which.is_empty() || which.contains(n)).map(|(n, fp)| {
                let b = backs.of(n).unwrap();
                (0..3).map(|k| cone_cf(p, fp[k], fp[k + 1], b.under(k, 3), b.under(k + 1, 3))).fold(f64::INFINITY, f64::min)
            }).fold(f64::INFINITY, f64::min)
        };
        let limits = [1.0, 1.25, 1.35];
        println!("\n=== {side:?}");
        let mut theta = -0.6;
        while theta <= 3.01 {
            let mut count = 0;
            let mut best: Option<(f64, [f64; 3], f64, f64, Vec<DVec3>)> = None;
            for a in 0..=25 { for b in 0..=25 { for c in 0..=27 {
                let f = [a as f64 * 0.04, b as f64 * 0.05, c as f64 * 0.05];
                if f[0] > limits[0] - 0.02 || f[1] > limits[1] - 0.02 || f[2] > limits[2] - 0.02 { continue; }
                let p = points(&thumb, f, s * theta);
                // tip below top (bone) by its pad
                if (p[3] - centre).dot(axis) > top - 0.008 { continue; }
                let pad_back = back(p[3], &["index", "middle"]) - tf.pad;
                if !(-0.002..=0.002).contains(&pad_back) { continue; }
                // samples
                let mut worst = f64::INFINITY;
                let first_seg: usize = std::env::var("ZZ_SEG").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
                for seg in first_seg..3 {
                    let n = 8;
                    for k in 0..=n {
                        let t = k as f64 / n as f64;
                        if seg == 0 && t < 0.5 { continue; }
                        let q = p[seg] + (p[seg + 1] - p[seg]) * t;
                        let fl = tf.under(seg, 3) + (tf.under(seg + 1, 3) - tf.under(seg, 3)) * t;
                        worst = worst.min(grip(q) - fl).min(back(q, &[]) - fl);
                    }
                }
                count += 1;
                let score = worst;
                if best.as_ref().is_none_or(|b| score > b.0) { best = Some((score, f, pad_back, worst, p)); }
            }}}
            if let Some((_, f, pb, w, p)) = best {
                let cs: Vec<String> = p.iter().map(|q| { let c = coords(&frame, s, g.surface.radius, *q); format!("[{:.0} {:.0} {:.0}°]", c[0], c[1], c[2]) }).collect();
                println!("θ {theta:.2} n {count} best flex {f:?} pad {:.1} worst {:.1} {}", pb * 1000.0, w * 1000.0, cs.join(" "));
            } else {
                println!("θ {theta:.2} n 0");
            }
            theta += 0.1;
        }
    }
}

/// Reach of a clear thumb.
#[test]
fn search_reach() {
    let athlete = read_athlete(GLB).unwrap();
    let skin = read_skin_mesh(GLB);
    let meshes = GripMeshes::read(SHELL, POLE, RIGS).unwrap();
    let surfaces = GripSurfaces::measure(&athlete, &meshes).unwrap();
    let solver = BodySolver::new(&athlete, surfaces.clone()).unwrap();
    let only = std::env::var("ZZ_SIDE").ok();
    for side in Side::BOTH {
        if only.as_deref().is_some_and(|o| o != format!("{side:?}")) { continue; }
        let s = side.sign();
        let frame = solver.hand_frame(side);
        let g = surfaces.grip(Sport::Skierg, side);
        let chains = athlete_hand_chains(&athlete, side).unwrap();
        let options = athlete_closure_options(&athlete, Sport::Skierg, side, frame, &chains, &g.surface);
        let backs = measure_backs(&athlete, &skin, side);
        let closure = solve_hand_grip_closure_with_frame(&chains, &options, frame);
        let pts = solved_points(&chains, &closure, s);
        let fingers: Vec<(&str, Vec<DVec3>)> = pts.iter().filter(|x| x.0 != "thumb").cloned().collect();
        let tf = options.thumb_flesh.unwrap();
        let thumb = cup_chain(chains.iter().find(|c| c.digit == "thumb").unwrap(), s);
        let centre = frame.channel_centre(g.surface.radius);
        let axis = frame.thumbward(s).normalize();
        let basis = rowplay_core::replay::hand_grip::section_basis(centre, axis);
        let top = g.extent[1];
        let grip = |p: DVec3| { let d = p - centre; g.surface.clearance_at(d.dot(axis), [d.dot(basis[0]), d.dot(basis[1])]) };
        let back = |p: DVec3, which: &[&str]| -> f64 {
            fingers.iter().filter(|(n, _)| which.is_empty() || which.contains(n)).map(|(n, fp)| {
                let b = backs.of(n).unwrap();
                (0..3).map(|k| cone_cf(p, fp[k], fp[k + 1], b.under(k, 3), b.under(k + 1, 3))).fold(f64::INFINITY, f64::min)
            }).fold(f64::INFINITY, f64::min)
        };
        let limits = [1.0, 1.25, 1.35];
        println!("\n=== {side:?}");
        let mut theta = -3.1;
        while theta <= 3.15 {
            let mut count = 0;
            let mut best: Option<(f64, [f64; 3], f64, f64, Vec<DVec3>)> = None;
            for a in 0..=25 { for b in 0..=25 { for c in 0..=27 {
                let f = [a as f64 * 0.04, b as f64 * 0.05, c as f64 * 0.05];
                if f[0] > limits[0] - 0.02 || f[1] > limits[1] - 0.02 || f[2] > limits[2] - 0.02 { continue; }
                let p = points(&thumb, f, s * theta);
                // tip below top (bone) by its pad
                let below = (p[3] - centre).dot(axis) <= top - 0.008;
                let pad_back = back(p[3], &["index", "middle"]) - tf.pad;
                // samples
                let mut worst = f64::INFINITY;
                let first_seg: usize = std::env::var("ZZ_SEG").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
                for seg in first_seg..3 {
                    let n = 8;
                    for k in 0..=n {
                        let t = k as f64 / n as f64;
                        if seg == 0 && t < 0.5 { continue; }
                        let q = p[seg] + (p[seg + 1] - p[seg]) * t;
                        let fl = tf.under(seg, 3) + (tf.under(seg + 1, 3) - tf.under(seg, 3)) * t;
                        worst = worst.min(grip(q) - fl).min(back(q, &[]) - fl);
                    }
                }
                if worst < -std::env::var("ZZ_PEN").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0015) || (!below && std::env::var_os("ZZ_ANYTOP").is_none()) { continue; }
                count += 1;
                let score = -pad_back;
                if best.as_ref().is_none_or(|b| score > b.0) { best = Some((score, f, pad_back, worst, p)); }
            }}}
            if let Some((_, f, pb, w, p)) = best {
                let cs: Vec<String> = p.iter().map(|q| { let c = coords(&frame, s, g.surface.radius, *q); format!("[{:.0} {:.0} {:.0}°]", c[0], c[1], c[2]) }).collect();
                println!("θ {theta:.2} n {count} best flex {f:?} pad {:.1} worst {:.1} {}", pb * 1000.0, w * 1000.0, cs.join(" "));
            } else {
                println!("θ {theta:.2} n 0");
            }
            theta += 0.2;
        }
    }
}

/// Seats of a clear thumb on the grip or any finger.
#[test]
fn search_seat() {
    let athlete = read_athlete(GLB).unwrap();
    let skin = read_skin_mesh(GLB);
    let meshes = GripMeshes::read(SHELL, POLE, RIGS).unwrap();
    let surfaces = GripSurfaces::measure(&athlete, &meshes).unwrap();
    let solver = BodySolver::new(&athlete, surfaces.clone()).unwrap();
    let only = std::env::var("ZZ_SIDE").ok();
    for side in Side::BOTH {
        if only.as_deref().is_some_and(|o| o != format!("{side:?}")) { continue; }
        let s = side.sign();
        let frame = solver.hand_frame(side);
        let g = surfaces.grip(Sport::Skierg, side);
        let chains = athlete_hand_chains(&athlete, side).unwrap();
        let options = athlete_closure_options(&athlete, Sport::Skierg, side, frame, &chains, &g.surface);
        let backs = measure_backs(&athlete, &skin, side);
        let closure = solve_hand_grip_closure_with_frame(&chains, &options, frame);
        let pts = solved_points(&chains, &closure, s);
        let fingers: Vec<(&str, Vec<DVec3>)> = pts.iter().filter(|x| x.0 != "thumb").cloned().collect();
        let tf = options.thumb_flesh.unwrap();
        let thumb = cup_chain(chains.iter().find(|c| c.digit == "thumb").unwrap(), s);
        let centre = frame.channel_centre(g.surface.radius);
        let axis = frame.thumbward(s).normalize();
        let basis = rowplay_core::replay::hand_grip::section_basis(centre, axis);
        let top = g.extent[1];
        let grip = |p: DVec3| { let d = p - centre; g.surface.clearance_at(d.dot(axis), [d.dot(basis[0]), d.dot(basis[1])]) };
        let back = |p: DVec3, which: &[&str]| -> f64 {
            fingers.iter().filter(|(n, _)| which.is_empty() || which.contains(n)).map(|(n, fp)| {
                let b = backs.of(n).unwrap();
                (0..3).map(|k| cone_cf(p, fp[k], fp[k + 1], b.under(k, 3), b.under(k + 1, 3))).fold(f64::INFINITY, f64::min)
            }).fold(f64::INFINITY, f64::min)
        };
        let limits = [1.0, 1.25, 1.35];
        println!("\n=== {side:?}");
        let mut theta = -1.0;
        while theta <= 3.15 {
            let mut count = 0;
            let mut best: Option<(f64, [f64; 3], f64, f64, Vec<DVec3>)> = None;
            for a in 0..=25 { for b in 0..=25 { for c in 0..=27 {
                let f = [a as f64 * 0.04, b as f64 * 0.05, c as f64 * 0.05];
                if f[0] > limits[0] - 0.02 || f[1] > limits[1] - 0.02 || f[2] > limits[2] - 0.02 { continue; }
                let p = points(&thumb, f, s * theta);
                // tip below top (bone) by its pad
                let tip_ax = (p[3] - centre).dot(axis);
                let lo: f64 = std::env::var("ZZ_LO").ok().and_then(|v| v.parse().ok()).unwrap_or(-0.030); let below = tip_ax <= top - 0.008 && tip_ax >= lo;
                let pad_back = (back(p[3], &[]) - tf.pad).min(grip(p[3]) - tf.pad);
                if !(-0.0015..=0.002).contains(&pad_back) { continue; }
                // samples
                let mut worst = f64::INFINITY;
                let first_seg: usize = std::env::var("ZZ_SEG").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
                for seg in first_seg..3 {
                    let n = 8;
                    for k in 0..=n {
                        let t = k as f64 / n as f64;
                        if seg == 0 && t < 0.5 { continue; }
                        let q = p[seg] + (p[seg + 1] - p[seg]) * t;
                        let fl = tf.under(seg, 3) + (tf.under(seg + 1, 3) - tf.under(seg, 3)) * t;
                        worst = worst.min(grip(q) - fl).min(back(q, &[]) - fl);
                    }
                }
                if worst < -std::env::var("ZZ_PEN").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0015) || (!below && std::env::var_os("ZZ_ANYTOP").is_none()) { continue; }
                count += 1;
                let ang = |q: DVec3| coords(&frame, s, g.surface.radius, q)[2] * s;
                let score = ang(p[3]) - 1000.0 * (worst.min(0.0)).abs();
                if best.as_ref().is_none_or(|b| score > b.0) { best = Some((score, f, pad_back, worst, p)); }
            }}}
            if let Some((_, f, pb, w, p)) = best {
                let cs: Vec<String> = p.iter().map(|q| { let c = coords(&frame, s, g.surface.radius, *q); format!("[{:.0} {:.0} {:.0}°]", c[0], c[1], c[2]) }).collect();
                println!("θ {theta:.2} n {count} best flex {f:?} pad {:.1} worst {:.1} {}", pb * 1000.0, w * 1000.0, cs.join(" "));
            } else {
                println!("θ {theta:.2} n 0");
            }
            theta += 0.1;
        }
    }
}

pub fn points_roll(chain: &HandDigitChain, flex: [f64; 3], oppose: f64, roll: f64) -> Vec<DVec3> {
    let mut pp = chain.joints[0].position;
    let mut pq = chain.joints[0].quaternion
        * DQuat::from_axis_angle(DVec3::Z, oppose)
        * DQuat::from_axis_angle(DVec3::Y, roll)
        * DQuat::from_axis_angle(DVec3::X, -flex[0]);
    let mut out = vec![pp];
    for stage in 1..chain.joints.len() {
        let j = &chain.joints[stage];
        let p = &chain.joints[stage - 1];
        let lp = p.quaternion.inverse() * (j.position - p.position);
        let lq = p.quaternion.inverse() * j.quaternion;
        let wp = pq * lp + pp;
        let wq = pq * lq * DQuat::from_axis_angle(DVec3::X, -flex[stage]);
        out.push(wp);
        pp = wp;
        pq = wq;
    }
    out.push(pp + pq * DVec3::new(0.0, chain.tip_length, 0.0));
    out
}

/// With a roll of the metacarpal about its own axis, can the pad seat on the index/middle backs?
#[test]
fn search_roll() {
    let athlete = read_athlete(GLB).unwrap();
    let skin = read_skin_mesh(GLB);
    let meshes = GripMeshes::read(SHELL, POLE, RIGS).unwrap();
    let surfaces = GripSurfaces::measure(&athlete, &meshes).unwrap();
    let solver = BodySolver::new(&athlete, surfaces.clone()).unwrap();
    let only = std::env::var("ZZ_SIDE").ok();
    for side in Side::BOTH {
        if only.as_deref().is_some_and(|o| o != format!("{side:?}")) { continue; }
        let s = side.sign();
        let frame = solver.hand_frame(side);
        let g = surfaces.grip(Sport::Skierg, side);
        let chains = athlete_hand_chains(&athlete, side).unwrap();
        let options = athlete_closure_options(&athlete, Sport::Skierg, side, frame, &chains, &g.surface);
        let backs = measure_backs(&athlete, &skin, side);
        let closure = solve_hand_grip_closure_with_frame(&chains, &options, frame);
        let pts = solved_points(&chains, &closure, s);
        let fingers: Vec<(&str, Vec<DVec3>)> = pts.iter().filter(|x| x.0 != "thumb").cloned().collect();
        let tf = options.thumb_flesh.unwrap();
        let thumb = cup_chain(chains.iter().find(|c| c.digit == "thumb").unwrap(), s);
        let centre = frame.channel_centre(g.surface.radius);
        let axis = frame.thumbward(s).normalize();
        let basis = rowplay_core::replay::hand_grip::section_basis(centre, axis);
        let top = g.extent[1];
        let grip = |p: DVec3| { let d = p - centre; g.surface.clearance_at(d.dot(axis), [d.dot(basis[0]), d.dot(basis[1])]) };
        let back = |p: DVec3, which: &[&str]| -> f64 {
            fingers.iter().filter(|(n, _)| which.is_empty() || which.contains(n)).map(|(n, fp)| {
                let b = backs.of(n).unwrap();
                (0..3).map(|k| cone_cf(p, fp[k], fp[k + 1], b.under(k, 3), b.under(k + 1, 3))).fold(f64::INFINITY, f64::min)
            }).fold(f64::INFINITY, f64::min)
        };
        let limits = [1.0, 1.25, 1.35];
        println!("\n=== {side:?}");
        let mut found = 0;
        for ti in -10..=25 { for ri in -31..=31 {
            let theta = ti as f64 * 0.1; let roll = ri as f64 * 0.1;
            let mut best: Option<(f64, [f64; 3], f64, f64, Vec<DVec3>)> = None;
            for a in 0..=24 { for b in 0..=24 { for c in 0..=26 {
                let f = [a as f64 * 0.04, b as f64 * 0.05, c as f64 * 0.05];
                if f[0] > limits[0] - 0.02 || f[1] > limits[1] - 0.02 || f[2] > limits[2] - 0.02 { continue; }
                let p = points_roll(&thumb, f, s * theta, s * roll);
                if (p[3] - centre).dot(axis) > top - 0.008 { continue; }
                let pad_back = back(p[3], &["index", "middle"]) - tf.pad;
                if !(-0.0015..=0.002).contains(&pad_back) { continue; }
                let mut worst = f64::INFINITY;
                for seg in 0..3 { for k in 0..=8 {
                    let t = k as f64 / 8.0;
                    if seg == 0 && t < 0.5 { continue; }
                    let q = p[seg] + (p[seg + 1] - p[seg]) * t;
                    let fl = tf.under(seg, 3) + (tf.under(seg + 1, 3) - tf.under(seg, 3)) * t;
                    worst = worst.min(grip(q) - fl).min(back(q, &[]) - fl);
                }}
                if worst < -0.0015 { continue; }
                if best.as_ref().is_none_or(|b| worst > b.0) { best = Some((worst, f, pad_back, worst, p)); }
            }}}
            if let Some((_, f, pb, w, p)) = best {
                found += 1;
                let cs: Vec<String> = p.iter().map(|q| { let c = coords(&frame, s, g.surface.radius, *q); format!("[{:.0} {:.0} {:.0}°]", c[0], c[1], c[2]) }).collect();
                println!("θ {theta:.1} roll {roll:.1} flex {f:?} pad {:.1} worst {:.1} {}", pb * 1000.0, w * 1000.0, cs.join(" "));
            }
        }}
        println!("found {found}");
    }
}

/// The rig's thumb metacarpal rest orientation relative to the third metacarpal (bind pose).
#[test]
fn thumb_rest_vs_cooney() {
    let athlete = read_athlete(GLB).unwrap();
    for side in Side::BOTH {
        let world = |name: &str| athlete.joints[athlete.joint_index(name).unwrap()].inverse_bind.inverse();
        let p = |name: &str| world(name).w_axis.truncate();
        let ax = |name: &str, k: usize| { let m = world(name); [m.x_axis, m.y_axis, m.z_axis][k].truncate().normalize() };
        let n = |s: &str| format!("athlete{side:?}{s}");
        let long = (p(&n("MiddleProximal")) - p(&n("Hand"))).normalize();
        let radial0 = p(&n("IndexProximal")) - p(&n("PinkyProximal"));
        let radial = (radial0 - long * radial0.dot(long)).normalize();
        let mut palmar = long.cross(radial);
        if palmar.dot(-ax(&n("MiddleProximal"), 2)) < 0.0 { palmar = -palmar; }
        let dorsal = -palmar;
        let t = ax(&n("ThumbProximal"), 1);
        let tdorsal = ax(&n("ThumbProximal"), 2);
        let in_plane = t - palmar * t.dot(palmar);
        let div = in_plane.dot(radial).atan2(in_plane.dot(long)).to_degrees();
        let abd = t.dot(palmar).asin().to_degrees();
        // transport the hand dorsal to the thumb axis by the minimal rotation from long to t
        let q = DQuat::from_rotation_arc(long, t);
        let d0 = q * dorsal;
        let pron = d0.cross(tdorsal).dot(t).atan2(d0.dot(tdorsal)).to_degrees();
        // Euler: flex about the dorsal-palmar axis, then abduction about the moved radio-ulnar axis, then twist.
        for sf in [1.0, -1.0] {
            let qf = DQuat::from_axis_angle(palmar, sf * div.to_radians());
            let l1 = qf * long;
            let r1 = qf * radial;
            let abd2 = l1.cross(t).dot(r1).atan2(l1.dot(t));
            let qa = DQuat::from_axis_angle(r1, abd2);
            let tt = qa * l1;
            let d2 = qa * (qf * dorsal);
            let pron2 = d2.cross(tdorsal).dot(t).atan2(d2.dot(tdorsal)).to_degrees();
            println!("   euler sf {sf}: flex {div:.1} abd {:.1} twist {pron2:.1} (axis err {:.4})", abd2.to_degrees(), (tt - t).length());
        }
        // nail direction in the hand frame
        println!("{side:?}: thumb axis (radial {:.2}, distal {:.2}, palmar {:.2}); toward radial {div:.1}° in palm plane, palmar abduction {abd:.1}°, axial rotation of nail vs hand dorsum {pron:.1}° (nail dir radial {:.2} distal {:.2} palmar {:.2})",
            t.dot(radial), t.dot(long), t.dot(palmar), tdorsal.dot(radial), tdorsal.dot(long), tdorsal.dot(palmar));
        let cmc = p(&n("ThumbProximal")) - p(&n("Hand"));
        println!("   cmc offset from hand head (radial {:.1} distal {:.1} palmar {:.1}) mm", cmc.dot(radial)*1e3, cmc.dot(long)*1e3, cmc.dot(palmar)*1e3);
    }
}

/// Connected components of the GLB triangles on each digit's distal helper.
#[test]
fn nail_components() {
    use rowplay_viewmodel::replay::athlete::{Digit, Segment};
    let athlete = read_athlete(GLB).unwrap();
    let skin = read_skin_mesh(GLB);
    for side in Side::BOTH {
        for digit in [Digit::Thumb, Digit::Index, Digit::Middle] {
            let distal = athlete.helper(side, Some(digit), Segment::Distal).unwrap();
            let w = |v: usize| -> f64 { skin.joints[v].iter().zip(skin.weights[v]).filter(|(j, _)| **j == distal).map(|(_, w)| w).sum() };
            let tris: Vec<[usize; 3]> = skin.triangles.iter().filter(|t| t.iter().all(|&v| w(v) > 0.5)).copied().collect();
            // union-find over vertices
            let mut parent: std::collections::HashMap<usize, usize> = Default::default();
            fn find(p: &mut std::collections::HashMap<usize, usize>, x: usize) -> usize { let y = *p.entry(x).or_insert(x); if y == x { x } else { let r = find(p, y); p.insert(x, r); r } }
            for t in &tris { let a = find(&mut parent, t[0]); for &v in &t[1..] { let b = find(&mut parent, v); parent.insert(b, a); } }
            let mut comps: std::collections::BTreeMap<usize, (usize, DVec3)> = Default::default();
            for t in &tris {
                let r = find(&mut parent, t[0]);
                let [a, b, c] = t.map(|v| skin.rest[v]);
                let n = (b - a).cross(c - a);
                let e = comps.entry(r).or_insert((0, DVec3::ZERO)); e.0 += 1; e.1 += n;
            }
            let mut v: Vec<_> = comps.values().map(|(k, n)| (*k, n.normalize(), n.length() * 0.5 * 1e4)).collect();
            v.sort_by_key(|x| x.0);
            println!("{side:?} {digit:?}: {} tris, components {:?}", tris.len(), v.iter().map(|(k, n, a)| format!("{k} tris {a:.2}cm2 n({:.2},{:.2},{:.2})", n.x, n.y, n.z)).collect::<Vec<_>>());
        }
    }
}

/// Depth of the thumb's own flesh round each bone, to find the pad direction by geometry.
#[test]
fn thumb_pad_sweep() {
    use rowplay_viewmodel::replay::athlete::{Digit, Segment};
    let athlete = read_athlete(GLB).unwrap();
    let skin = read_skin_mesh(GLB);
    for side in Side::BOTH {
        let helpers: Vec<usize> = [Segment::Proximal, Segment::Intermediate, Segment::Distal].map(|s| athlete.helper(side, Some(Digit::Thumb), s).unwrap()).to_vec();
        let on = |v: usize| -> f64 { skin.joints[v].iter().zip(skin.weights[v]).filter(|(j, _)| helpers.contains(j)).map(|(_, w)| w).sum() };
        let own: Vec<[usize; 3]> = skin.triangles.iter().filter(|t| t.iter().all(|&v| on(v) > 0.5)).copied().collect();
        let tip = *athlete.hands.get(side).tip_lengths.get(Digit::Thumb);
        for (k, seg) in [Segment::Proximal, Segment::Intermediate, Segment::Distal].into_iter().enumerate() {
            let m = athlete.joints[helpers[k]].inverse_bind.inverse();
            let o = m.w_axis.truncate(); let x = m.x_axis.truncate().normalize(); let y = m.y_axis.truncate().normalize(); let z = m.z_axis.truncate().normalize();
            let len = if k < 2 { (athlete.joints[helpers[k + 1]].inverse_bind.inverse().w_axis.truncate() - o).length() } else { tip };
            let mut prof = vec![0.0; 72];
            let st = [0.3, 0.45, 0.6, 0.75];
            for f in st { for a in 0..72 {
                let ang = (a as f64) * 5f64.to_radians();
                let dir = x * ang.sin() + (-z) * ang.cos(); // 0° = bone -Z (rig palmar), +90° = bone +X
                prof[a] += first_exit(o + y * (len * f), dir, &skin.rest, &own).unwrap_or(0.0) / st.len() as f64;
            }}
            let (amax, dmax) = prof.iter().enumerate().fold((0, 0.0), |b, (i, d)| if *d > b.1 { (i, *d) } else { b });
            let (amin, dmin) = prof.iter().enumerate().fold((0, 1.0), |b, (i, d)| if *d < b.1 { (i, *d) } else { b });
            // circular-mean direction of the depth excess (first harmonic)
            let (mut c, mut s) = (0.0, 0.0);
            for (i, d) in prof.iter().enumerate() { let a = (i as f64 * 5.0).to_radians(); c += d * a.cos(); s += d * a.sin(); }
            let h1 = s.atan2(c).to_degrees();
            let pdir = x * h1.to_radians().sin() + (-z) * h1.to_radians().cos();
            // the nail face set's normal from the .blend (Blender (x,y,z) -> glTF (x,z,-y)), right then left
            let nail_b = if side == Side::Right { DVec3::new(0.01, -0.55, 0.83) } else { DVec3::new(0.04, -0.54, 0.84) };
            let nail = DVec3::new(nail_b.x, nail_b.z, -nail_b.y).normalize();
            let pad = -nail; let pp = pad - y * pad.dot(y);
            let nail_roll = pp.dot(x).atan2(pp.dot(-z)).to_degrees();
            println!("   nail-set pad roll {nail_roll:+.1}° (harmonic − nail {:+.1}°)", h1 - nail_roll);
            println!("{side:?} {seg:?}: max depth {:.1}mm at {}°, min {:.1}mm at {}°, 1st harmonic toward {h1:+.1}° (from bone -Z toward +X); pad dir world ({:.2},{:.2},{:.2})", dmax * 1e3, amax * 5, dmin * 1e3, amin * 5, pdir.x, pdir.y, pdir.z);
        }
    }
}

pub struct AnatThumb {
    pub chain: HandDigitChain,
    /// per joint, local axes: flexion (M), abduction (P), pronation (L)
    pub axes: Vec<[DVec3; 3]>,
}

/// Anatomical thumb: pad direction measured on the distal bone (first harmonic of flesh depth).
pub fn anat_thumb(athlete: &rowplay_viewmodel::replay::athlete::Athlete, skin: &SkinMesh, side: Side, chain: &HandDigitChain, palmar_hand: DVec3) -> (AnatThumb, DVec3) {
    use rowplay_viewmodel::replay::athlete::{Digit, Segment};
    let helpers: Vec<usize> = [Segment::Proximal, Segment::Intermediate, Segment::Distal].map(|s| athlete.helper(side, Some(Digit::Thumb), s).unwrap()).to_vec();
    let on = |v: usize| -> f64 { skin.joints[v].iter().zip(skin.weights[v]).filter(|(j, _)| helpers.contains(j)).map(|(_, w)| w).sum() };
    let own: Vec<[usize; 3]> = skin.triangles.iter().filter(|t| t.iter().all(|&v| on(v) > 0.5)).copied().collect();
    let tip = *athlete.hands.get(side).tip_lengths.get(Digit::Thumb);
    let m = athlete.joints[helpers[2]].inverse_bind.inverse();
    let o = m.w_axis.truncate(); let x = m.x_axis.truncate().normalize(); let y = m.y_axis.truncate().normalize(); let z = m.z_axis.truncate().normalize();
    let (mut c, mut s) = (0.0, 0.0);
    for f in [0.3, 0.45, 0.6, 0.75] { for a in 0..72 {
        let ang = (a as f64 * 5.0).to_radians();
        let d = first_exit(o + y * (tip * f), x * ang.sin() + (-z) * ang.cos(), &skin.rest, &own).unwrap_or(0.0);
        c += d * ang.cos(); s += d * ang.sin();
    }}
    let h = s.atan2(c);
    let pad_bind = x * h.sin() + (-z) * h.cos();
    // The chain is in the closure's frame (hand space of the solver); its joint quaternions are bind-relative? Map via the distal joint.
    // Express the pad in the distal joint's local frame (bind), then carry it to each joint through the chain's rest.
    let pad_local_distal = DQuat::from_mat3(&glam::DMat3::from_cols(x, y, z)).inverse() * pad_bind;
    let qd = chain.joints[2].quaternion;
    let pad_chain = qd * pad_local_distal;
    let mut axes = vec![];
    for j in &chain.joints {
        let yl = DVec3::Y;
        let pl = j.quaternion.inverse() * pad_chain;
        let p = (pl - yl * pl.dot(yl)).normalize();
        let mflex = yl.cross(p);
        axes.push([mflex, p, yl]);
    }
    let _ = palmar_hand;
    (AnatThumb { chain: chain.clone(), axes }, pad_chain)
}

/// rot = [flex, abd, pron] at the CMC; flex at MCP, IP.
pub fn anat_points(t: &AnatThumb, cmc: [f64; 3], mcp: f64, ip: f64) -> Vec<DVec3> {
    let ch = &t.chain;
    let a = &t.axes[0];
    let q0 = DQuat::from_axis_angle(a[0], cmc[0]) * DQuat::from_axis_angle(a[1], cmc[1]) * DQuat::from_axis_angle(a[2], cmc[2]);
    let mut pp = ch.joints[0].position;
    let mut pq = ch.joints[0].quaternion * q0;
    let mut out = vec![pp];
    let fl = [0.0, mcp, ip];
    for stage in 1..ch.joints.len() {
        let j = &ch.joints[stage]; let p = &ch.joints[stage - 1];
        let lp = p.quaternion.inverse() * (j.position - p.position);
        let lq = p.quaternion.inverse() * j.quaternion;
        let wp = pq * lp + pp;
        let wq = pq * lq * DQuat::from_axis_angle(t.axes[stage][0], fl[stage]);
        out.push(wp); pp = wp; pq = wq;
    }
    out.push(pp + pq * DVec3::new(0.0, ch.tip_length, 0.0));
    out
}

#[test]
fn search_anat() {
    let athlete = read_athlete(GLB).unwrap();
    let skin = read_skin_mesh(GLB);
    let meshes = GripMeshes::read(SHELL, POLE, RIGS).unwrap();
    let surfaces = GripSurfaces::measure(&athlete, &meshes).unwrap();
    let solver = BodySolver::new(&athlete, surfaces.clone()).unwrap();
    let scale: f64 = std::env::var("ZZ_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(0.5);
    for side in Side::BOTH {
        let s = side.sign();
        let frame = solver.hand_frame(side);
        let g = surfaces.grip(Sport::Skierg, side);
        let chains = athlete_hand_chains(&athlete, side).unwrap();
        let options = athlete_closure_options(&athlete, Sport::Skierg, side, frame, &chains, &g.surface);
        let backs = measure_backs(&athlete, &skin, side);
        let closure = solve_hand_grip_closure_with_frame(&chains, &options, frame);
        let pts = solved_points(&chains, &closure, s);
        let fingers: Vec<(&str, Vec<DVec3>)> = pts.iter().filter(|x| x.0 != "thumb").cloned().collect();
        let tf = options.thumb_flesh.unwrap();
        let thumb = cup_chain(chains.iter().find(|c| c.digit == "thumb").unwrap(), s);
        let (at, pad) = anat_thumb(&athlete, &skin, side, &thumb, -frame.palm_normal);
        let centre = frame.channel_centre(g.surface.radius);
        let axis = frame.thumbward(s).normalize();
        let basis = rowplay_core::replay::hand_grip::section_basis(centre, axis);
        let top = g.extent[1];
        let grip = |p: DVec3| { let d = p - centre; g.surface.clearance_at(d.dot(axis), [d.dot(basis[0]), d.dot(basis[1])]) };
        let back = |p: DVec3, which: &[&str]| -> f64 {
            fingers.iter().filter(|(n, _)| which.is_empty() || which.contains(n)).map(|(n, fp)| {
                let b = backs.of(n).unwrap();
                (0..3).map(|k| cone_cf(p, fp[k], fp[k + 1], b.under(k, 3), b.under(k + 1, 3))).fold(f64::INFINITY, f64::min)
            }).fold(f64::INFINITY, f64::min)
        };
        let ang = |q: DVec3| coords(&frame, s, g.surface.radius, q)[2] * s;
        // directions in the hand frame of each CMC axis, and signs: abd + toward palmar, pron + turning the pad toward dorsal
        let a0 = thumb.joints[0].quaternion;
        let palmar = frame.palm_normal; // hand frame palm normal (toward the grip)
        let wm = a0 * at.axes[0][0]; let wp = a0 * at.axes[0][1]; let wl = a0 * at.axes[0][2];
        println!("\n=== {side:?}: pad (chain frame) ({:.2},{:.2},{:.2}); CMC axes in hand frame: flex ({:.2},{:.2},{:.2}) abd ({:.2},{:.2},{:.2}) pron ({:.2},{:.2},{:.2})",
            pad.x, pad.y, pad.z, wm.x, wm.y, wm.z, wp.x, wp.y, wp.z, wl.x, wl.y, wl.z);
        let abd_sign = if wp.cross(wl).dot(palmar) > 0.0 { 1.0 } else { -1.0 };
        let pron_sign = if wl.cross(wp).dot(-palmar) > 0.0 { 1.0 } else { -1.0 };
        println!("   signs abd {abd_sign} pron {pron_sign}; scale {scale}");
        let r = [53f64.to_radians() * scale, 42f64.to_radians() * scale, 17f64.to_radians() * scale];
        let n = 12;
        let mut best: Option<(f64, String)> = None;
        let mut ntop = 0; let mut nbelow = 0; let mut maxworst = (f64::NEG_INFINITY, String::new());
        let mut nseat = 0; let mut closest = f64::INFINITY; let mut closest_s = String::new();
        for i in -n..=n { for j in -n..=n { for k in -4..=4 {
            let cmc = [r[0] * i as f64 / n as f64, abd_sign * r[1] * j as f64 / n as f64, pron_sign * r[2] * k as f64 / 4.0];
            for b in 0..=24 { for c in 0..=26 {
                let (mcp, ip) = (b as f64 * 0.05, c as f64 * 0.05);
                let p = anat_points(&at, cmc, mcp, ip);
                let tip_ax = (p[3] - centre).dot(axis);
                ntop += 1;
                if tip_ax > top - 0.008 || (p[2] - centre).dot(axis) > top { continue; }
                nbelow += 1;
                let mut worst = f64::INFINITY;
                for seg in 0..3 { for kk in 0..=8 {
                    let t = kk as f64 / 8.0;
                    if seg == 0 && t < 0.5 { continue; }
                    let q = p[seg] + (p[seg + 1] - p[seg]) * t;
                    let fl = tf.under(seg, 3) + (tf.under(seg + 1, 3) - tf.under(seg, 3)) * t;
                    worst = worst.min(grip(q) - fl).min(back(q, &[]) - fl);
                }}
                let pb = back(p[3], &["index", "middle"]) - tf.pad;
                let a3 = ang(p[3]);
                let pg = grip(p[3]) - tf.pad;
                let on_arc = a3 > 65.0 && a3 < 176.0 && tip_ax > -0.047;
                let gap = pb.abs().min(if on_arc { pg.abs() } else { f64::INFINITY });
                if worst > maxworst.0 { maxworst = (worst, format!("cmc [{:.1} {:.1} {:.1}] mcp {mcp:.2} ip {ip:.2} pts {:?}", cmc[0].to_degrees(), cmc[1].to_degrees(), cmc[2].to_degrees(), p.iter().map(|q| { let c = coords(&frame, s, g.surface.radius, *q); [c[0].round(), c[1].round(), c[2].round()] }).collect::<Vec<_>>())); }
                if worst >= -0.0015 && gap < closest { closest = gap; closest_s = format!("cmc [{:.1} {:.1} {:.1}]° mcp {mcp:.2} ip {ip:.2} backs {:.1} grip {:.1} worst {:.1} tip [{:.0}mm {:.0}°]", cmc[0].to_degrees(), cmc[1].to_degrees(), cmc[2].to_degrees(), pb*1e3, pg*1e3, worst*1e3, tip_ax*1e3, a3); }
                if worst < -0.0015 { continue; }
                if !((-0.0015..=0.002).contains(&pb) || (on_arc && (-0.0015..=0.002).contains(&pg))) { continue; }
                nseat += 1;
                let score = worst - (mcp / 1.25).max(ip / 1.35) * 0.001;
                let desc = format!("cmc [{:.1} {:.1} {:.1}]° mcp {mcp:.2} ip {ip:.2} backs {:.1} grip {:.1} worst {:.1} tip [{:.0}mm {:.0}°]", cmc[0].to_degrees(), cmc[1].to_degrees(), cmc[2].to_degrees(), pb*1e3, pg*1e3, worst*1e3, tip_ax*1e3, a3);
                if best.as_ref().is_none_or(|b| score > b.0) { best = Some((score, desc)); }
            }}
        }}}
        println!("   poses {ntop} below-top {nbelow} max worst {:.1}mm at {}", maxworst.0 * 1e3, maxworst.1);
        println!("   seats {nseat}; best {:?}\n   closest clear: {closest_s}", best.map(|b| b.1));
    }
}

/// (in-plane divergence toward radial, palmar abduction, pronation of the pad) of a metacarpal
/// with long axis `l` and pad direction `pad`, in degrees, against the hand (long, radial, palmar).
pub fn absolute(l: DVec3, pad: DVec3, long: DVec3, radial: DVec3, palmar: DVec3) -> [f64; 3] {
    let in_plane = l - palmar * l.dot(palmar);
    let div = in_plane.dot(radial).atan2(in_plane.dot(long));
    let abd = l.dot(palmar).asin();
    for sf in [1.0, -1.0] {
        let qf = DQuat::from_axis_angle(palmar, sf * div);
        let l1 = qf * long; let r1 = qf * radial;
        let a = l1.cross(l).dot(r1).atan2(l1.dot(l));
        let qa = DQuat::from_axis_angle(r1, a);
        if (qa * l1 - l).length() > 1e-6 { continue; }
        let nail = -(pad - l * pad.dot(l)).normalize();
        let d2 = qa * (qf * -palmar);
        let pron = d2.cross(nail).dot(l).atan2(d2.dot(nail));
        let _ = abd;
        return [div.to_degrees(), a.to_degrees().abs() * if l.dot(palmar) >= 0.0 { 1.0 } else { -1.0 }, pron.to_degrees()];
    }
    [f64::NAN; 3]
}

#[test]
fn search_cooney() {
    let athlete = read_athlete(GLB).unwrap();
    let skin = read_skin_mesh(GLB);
    let meshes = GripMeshes::read(SHELL, POLE, RIGS).unwrap();
    let surfaces = GripSurfaces::measure(&athlete, &meshes).unwrap();
    let solver = BodySolver::new(&athlete, surfaces.clone()).unwrap();
    let half = [26.5f64, 21.0, 8.5];
    let neutral = [48.0f64, 38.0, 80.0];
    let widen: f64 = std::env::var("ZZ_WIDEN").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
    for side in Side::BOTH {
        let s = side.sign();
        let frame = solver.hand_frame(side);
        let g = surfaces.grip(Sport::Skierg, side);
        let chains = athlete_hand_chains(&athlete, side).unwrap();
        let options = athlete_closure_options(&athlete, Sport::Skierg, side, frame, &chains, &g.surface);
        let backs = measure_backs(&athlete, &skin, side);
        let closure = solve_hand_grip_closure_with_frame(&chains, &options, frame);
        let pts = solved_points(&chains, &closure, s);
        let fingers: Vec<(&str, Vec<DVec3>)> = pts.iter().filter(|x| x.0 != "thumb").cloned().collect();
        let tf = options.thumb_flesh.unwrap();
        let thumb = cup_chain(chains.iter().find(|c| c.digit == "thumb").unwrap(), s);
        let (at, pad0) = anat_thumb(&athlete, &skin, side, &thumb, -frame.palm_normal);
        let centre = frame.channel_centre(g.surface.radius);
        let axis = frame.thumbward(s).normalize();
        let basis = rowplay_core::replay::hand_grip::section_basis(centre, axis);
        let top = g.extent[1];
        let grip = |p: DVec3| { let d = p - centre; g.surface.clearance_at(d.dot(axis), [d.dot(basis[0]), d.dot(basis[1])]) };
        let back = |p: DVec3, which: &[&str]| -> f64 {
            fingers.iter().filter(|(n, _)| which.is_empty() || which.contains(n)).map(|(n, fp)| {
                let b = backs.of(n).unwrap();
                (0..3).map(|k| cone_cf(p, fp[k], fp[k + 1], b.under(k, 3), b.under(k + 1, 3))).fold(f64::INFINITY, f64::min)
            }).fold(f64::INFINITY, f64::min)
        };
        let ang = |q: DVec3| coords(&frame, s, g.surface.radius, q)[2] * s;
        let (long, radial, palmar) = (frame.long_axis.normalize(), frame.thumbward(s).normalize(), frame.palm_normal.normalize());
        let a0 = thumb.joints[0].quaternion;
        let mut rest_abs = absolute(a0 * DVec3::Y, pad0, long, radial, palmar); rest_abs[2] *= s;
        println!("\n=== {side:?}: rest absolute (div, abd, pron) {:?}", rest_abs.map(|v| (v * 10.0).round() / 10.0));
        let mut ninside = 0; let mut nbelow = 0; let mut maxw = (f64::NEG_INFINITY, String::new());
        let mut minabd = (f64::INFINITY, String::new());
        let mut nseat = 0; let mut best: Option<(f64, String)> = None;
        let mut closest = (f64::INFINITY, String::new());
        let mut bind = [0usize; 6];
        for i in -28..=28 { for j in -28..=28 { for k in -20..=20 {
            let cmc = [(i as f64 * 2.5).to_radians(), (j as f64 * 2.5).to_radians(), (k as f64 * 2.5).to_radians()];
            let q0 = DQuat::from_axis_angle(at.axes[0][0], cmc[0]) * DQuat::from_axis_angle(at.axes[0][1], cmc[1]) * DQuat::from_axis_angle(at.axes[0][2], cmc[2]);
            let qw = a0 * q0;
            let mut abs = absolute(qw * DVec3::Y, qw * (a0.inverse() * pad0), long, radial, palmar); abs[2] *= s;
            let ww: Vec<f64> = std::env::var("ZZ_W").unwrap_or("1,1,1".into()).split(',').map(|v| v.parse().unwrap()).collect();
            let inside = (0..3).all(|n| (abs[n] - neutral[n]).abs() <= half[n] * widen * ww[n]);
            if !inside { continue; }
            ninside += 1;
            for b in 0..=24 { for c in 0..=26 {
                let (mcp, ip) = (b as f64 * 0.05, c as f64 * 0.05);
                let p = anat_points(&at, cmc, mcp, ip);
                let tip_ax = (p[3] - centre).dot(axis);
                if tip_ax > top - 0.008 || (p[2] - centre).dot(axis) > top || (p[1] - centre).dot(axis) > top { continue; }
                nbelow += 1;
                let mut worst = f64::INFINITY;
                for seg in 0..3 { for kk in 0..=8 {
                    let t = kk as f64 / 8.0;
                    if seg == 0 && (t < 0.5 || std::env::var_os("ZZ_NOMETA").is_some()) { continue; }
                    let q = p[seg] + (p[seg + 1] - p[seg]) * t;
                    let fl = tf.under(seg, 3) + (tf.under(seg + 1, 3) - tf.under(seg, 3)) * t;
                    worst = worst.min(grip(q) - fl).min(back(q, &[]) - fl);
                }}
                let pb = back(p[3], &["index", "middle"]) - tf.pad;
                let a3 = ang(p[3]);
                let pg = grip(p[3]) - tf.pad;
                let on_arc = a3 > 65.0 && a3 < 176.0 && tip_ax > -0.047;
                let gap = pb.max(0.0).min(if on_arc { pg.max(0.0) } else { f64::INFINITY });
                let desc = || format!("cmc [{:.0} {:.0} {:.0}]° abs [{:.1} {:.1} {:.1}] mcp {mcp:.2} ip {ip:.2} backs {:.1} grip {:.1} worst {:.1} tip [{:.0}mm {:.0}°] mcp-pt {:?}", cmc[0].to_degrees(), cmc[1].to_degrees(), cmc[2].to_degrees(), abs[0], abs[1], abs[2], pb*1e3, pg*1e3, worst*1e3, tip_ax*1e3, a3, { let c = coords(&frame, s, g.surface.radius, p[1]); [c[0].round(), c[1].round(), c[2].round()] });
                if worst > maxw.0 { maxw = (worst, desc()); }
                if worst >= -0.0015 && gap < closest.0 {
                    closest = (gap, desc());
                    // which window limits are at the edge
                    for n in 0..3 { if (abs[n] - neutral[n]).abs() > half[n] * widen - 5.0 { bind[2 * n + usize::from(abs[n] > neutral[n])] += 1; } }
                }
                if worst < -0.0015 { continue; }
                if !((-0.0015..=0.002).contains(&pb) || (on_arc && (-0.0015..=0.002).contains(&pg))) { continue; }
                nseat += 1;
                if abs[1] < minabd.0 { minabd = (abs[1], desc()); }
                let score = worst - (mcp / 1.25).max(ip / 1.35) * 0.001;
                if best.as_ref().is_none_or(|b| score > b.0) { best = Some((score, desc())); }
            }}
        }}}
        println!("   cmc in window {ninside}, below top {nbelow}, max worst {:.1}: {}", maxw.0 * 1e3, maxw.1);
        println!("   least abduction with a seat: {}", minabd.1);
        println!("   seats {nseat}\n   best {:?}\n   closest clear {:.1}mm: {}", best.map(|b| b.1), closest.0 * 1e3, closest.1);
    }
}

#[test]
fn search_clinical() {
    let athlete = read_athlete(GLB).unwrap();
    let skin = read_skin_mesh(GLB);
    let meshes = GripMeshes::read(SHELL, POLE, RIGS).unwrap();
    let surfaces = GripSurfaces::measure(&athlete, &meshes).unwrap();
    let solver = BodySolver::new(&athlete, surfaces.clone()).unwrap();
    let flex_b = [21.5f64, 74.5]; let pron_b = [71.5f64, 88.5]; let abd_b = [0.0f64, std::env::var("ZZ_ABDMAX").ok().and_then(|v| v.parse().ok()).unwrap_or(70.0)];
    let step: f64 = std::env::var("ZZ_STEP").ok().and_then(|v| v.parse().ok()).unwrap_or(2.5);
    for side in Side::BOTH {
        let s = side.sign();
        let frame = solver.hand_frame(side);
        let g = surfaces.grip(Sport::Skierg, side);
        let chains = athlete_hand_chains(&athlete, side).unwrap();
        let options = athlete_closure_options(&athlete, Sport::Skierg, side, frame, &chains, &g.surface);
        let backs = measure_backs(&athlete, &skin, side);
        let closure = solve_hand_grip_closure_with_frame(&chains, &options, frame);
        let pts = solved_points(&chains, &closure, s);
        let fingers: Vec<(&str, Vec<DVec3>)> = pts.iter().filter(|x| x.0 != "thumb").cloned().collect();
        let tf = options.thumb_flesh.unwrap();
        let thumb = cup_chain(chains.iter().find(|c| c.digit == "thumb").unwrap(), s);
        let (at, pad0) = anat_thumb(&athlete, &skin, side, &thumb, -frame.palm_normal);
        let centre = frame.channel_centre(g.surface.radius);
        let axis = frame.thumbward(s).normalize();
        let basis = rowplay_core::replay::hand_grip::section_basis(centre, axis);
        let top = g.extent[1];
        let grip = |p: DVec3| { let d = p - centre; g.surface.clearance_at(d.dot(axis), [d.dot(basis[0]), d.dot(basis[1])]) };
        let back = |p: DVec3, which: &[&str]| -> f64 {
            fingers.iter().filter(|(n, _)| which.is_empty() || which.contains(n)).map(|(n, fp)| {
                let b = backs.of(n).unwrap();
                (0..3).map(|k| cone_cf(p, fp[k], fp[k + 1], b.under(k, 3), b.under(k + 1, 3))).fold(f64::INFINITY, f64::min)
            }).fold(f64::INFINITY, f64::min)
        };
        let ang = |q: DVec3| coords(&frame, s, g.surface.radius, q)[2] * s;
        let (long, radial, palmar) = (frame.long_axis.normalize(), frame.thumbward(s).normalize(), frame.palm_normal.normalize());
        let index = chains.iter().find(|c| c.digit == "index").unwrap().joints[0].position;
        let m2 = (index - palmar * index.dot(palmar)).normalize();
        let clinical = |t: DVec3| t.dot(palmar).atan2(t.dot(m2)).to_degrees();
        let a0 = thumb.joints[0].quaternion;
        let mut rest_abs = absolute(a0 * DVec3::Y, pad0, long, radial, palmar); rest_abs[2] *= s;
        println!("\n=== {side:?}: rest abs {:?} clinical abd {:.1}", rest_abs.map(|v| (v*10.0).round()/10.0), clinical(a0 * DVec3::Y));
        let mut seats: Vec<(f64, String)> = vec![];
        let n = (70.0 / step) as i32; let np = (50.0 / step) as i32;
        let centre_deg: Vec<f64> = std::env::var("ZZ_CENTRE").map(|v| v.split(',').map(|x| x.parse().unwrap()).collect()).unwrap_or(vec![0.0, 0.0, 0.0]);
        let span: f64 = std::env::var("ZZ_SPAN").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let side_only = std::env::var("ZZ_SIDE").ok();
        if side_only.as_deref().is_some_and(|o| o != format!("{side:?}")) { continue; }
        let (n, np) = if span > 0.0 { ((span / step) as i32, (span / step) as i32) } else { (n, np) };
        let fstep: f64 = std::env::var("ZZ_FSTEP").ok().and_then(|v| v.parse().ok()).unwrap_or(0.05);
        for i in -n..=n { for j in -n..=n { for k in -np..=np {
            let cmc = [(centre_deg[0] + i as f64 * step).to_radians(), (centre_deg[1] + j as f64 * step).to_radians(), (centre_deg[2] + k as f64 * step).to_radians()];
            let q0 = DQuat::from_axis_angle(at.axes[0][0], cmc[0]) * DQuat::from_axis_angle(at.axes[0][1], cmc[1]) * DQuat::from_axis_angle(at.axes[0][2], cmc[2]);
            let qw = a0 * q0;
            let t = qw * DVec3::Y;
            let mut abs = absolute(t, qw * (a0.inverse() * pad0), long, radial, palmar); abs[2] *= s;
            let cl = clinical(t);
            if abs[0] < flex_b[0] || abs[0] > flex_b[1] || abs[2] < pron_b[0] || abs[2] > pron_b[1] || cl < abd_b[0] || cl > abd_b[1] { continue; }
            for b in 0..=((1.25 / fstep).round() as i32) { for c in 0..=((1.35 / fstep).round() as i32) {
                let (mcp, ip) = (b as f64 * fstep, c as f64 * fstep);
                if mcp > 1.25 + 1e-9 || ip > 1.35 + 1e-9 { continue; }
                let p = anat_points(&at, cmc, mcp, ip);
                let tip_ax = (p[3] - centre).dot(axis);
                if tip_ax > top - 0.008 || (p[2] - centre).dot(axis) > top || (p[1] - centre).dot(axis) > top { continue; }
                let pb = back(p[3], &["index", "middle"]) - tf.pad;
                let a3 = ang(p[3]);
                let pg = grip(p[3]) - tf.pad;
                let on_arc = a3 > 65.0 && a3 < 176.0 && tip_ax > -0.047;
                let band: f64 = std::env::var("ZZ_BAND").ok().and_then(|v| v.parse().ok()).unwrap_or(0.002);
                if !((-0.0015..=band).contains(&pb) || (on_arc && (-0.0015..=band).contains(&pg))) { continue; }
                let mut worst = f64::INFINITY;
                for seg in 0..3 { for kk in 0..=8 {
                    let tt = kk as f64 / 8.0;
                    if seg == 0 && tt < 0.5 { continue; }
                    let q = p[seg] + (p[seg + 1] - p[seg]) * tt;
                    let fl = tf.under(seg, 3) + (tf.under(seg + 1, 3) - tf.under(seg, 3)) * tt;
                    worst = worst.min(grip(q) - fl).min(back(q, &[]) - fl);
                }}
                if worst < -0.0015 { continue; }
                let m = [ (abs[0]-flex_b[0]).min(flex_b[1]-abs[0]) / (flex_b[1]-flex_b[0]), (cl-abd_b[0]).min(abd_b[1]-cl)/(abd_b[1]-abd_b[0]), (abs[2]-pron_b[0]).min(pron_b[1]-abs[2])/(pron_b[1]-pron_b[0]), mcp.min(1.25-mcp)/1.25, ip.min(1.35-ip)/1.35];
                let least = m.iter().cloned().fold(f64::INFINITY, f64::min);
                let near = m.iter().filter(|x| **x < 0.1).count();
                seats.push((least, format!("cmc [{:.1} {:.1} {:.1}] abs flex {:.1} abd(own) {:.1} clin {:.1} pron {:.1} mcp {mcp:.2} ip {ip:.2} margins {:?} near10% {near} | backs {:.1} grip {:.1} worst {:.1} tip [{:.0}mm {:.0}°]", cmc[0].to_degrees(), cmc[1].to_degrees(), cmc[2].to_degrees(), abs[0], abs[1], cl, abs[2], m.map(|x| (x*100.0).round()/100.0), pb*1e3, pg*1e3, worst*1e3, tip_ax*1e3, a3)));
            }}
        }}}
        seats.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        let all_strained = seats.iter().all(|x| x.1.contains("near10% 2") || x.1.contains("near10% 3") || x.1.contains("near10% 4") || x.1.contains("near10% 5"));
        println!("   seats {}  every seat within 10% of ≥2 limits: {all_strained}", seats.len());
        for x in seats.iter().take(4) { println!("   {:.3} {}", x.0, x.1); }
        let mut by_cl: Vec<&(f64, String)> = seats.iter().collect();
        let clin = |d: &str| d.split("clin ").nth(1).unwrap().split(' ').next().unwrap().parse::<f64>().unwrap();
        by_cl.sort_by(|a, b| clin(&a.1).partial_cmp(&clin(&b.1)).unwrap());
        if let Some(x) = by_cl.first() { println!("   least clinical: {:.3} {}", x.0, x.1); }
    }
}
