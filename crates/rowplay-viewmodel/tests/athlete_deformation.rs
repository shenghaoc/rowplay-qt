// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the shape of the athlete skin where it bends.
//!
//! The tests draw the skin as Qt does: they add the corrective shapes to
//! the rest mesh with the frame weights, then apply linear blend skinning
//! with the shoulder helpers. They take three measures on the skin near
//! each elbow, knee, shoulder and wrist, at eleven replay phases:
//!
//! - **Thin:** the share of the near vertices nearer than 0.8 of their
//!   rest distance to their own bone (the nearer bone of the joint).
//! - **Stretched:** the share of the rest area of the near skin with a
//!   largest principal stretch above 2.
//! - **Folded:** the share of that area where the posed triangle faces
//!   against its rest normal, carried through its blended skin matrix.
//!
//! The near skin of a joint is the vertices less than 8 cm from the joint
//! at rest with more than half of their weight on the bones of the joint.
//! A different division of that weight does not change the set.

#![warn(clippy::shadow_unrelated)]
#![allow(clippy::many_single_char_names, clippy::needless_range_loop)]

use rowplay_core::models::Sport;
use rowplay_core::replay::rig_pose::{SportRigPose, solve_rig_pose};
use rowplay_core::replay::stroke_model::fallback_stroke_pose;
use rowplay_core::replay::vector::{add, cross, dot, length, quat_conjugate, scale, sub};
use rowplay_viewmodel::replay::athlete::{
    Athlete, BoneRole, Limb, Segment, Side, helper_joint_name, read_athlete,
};
use rowplay_viewmodel::replay::body::{BodyPosed, BodySolver, JointPose, skin_locals};
use rowplay_viewmodel::replay::equipment::{quat_mul, rotate_vec};
use rowplay_viewmodel::replay::grip::{GripTable, athlete_grip_table, warped_cycle};
use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};

type V3 = [f64; 3];
type M3 = [V3; 3];

const GLB: &[u8] = include_bytes!("../../../assets/replay/authored/rowplay-athlete.glb");
const SHELL: &[u8] = include_bytes!("../../../assets/replay/authored/rowing-shell.glb");
const POLE: &[u8] = include_bytes!("../../../assets/replay/authored/ski-pole.glb");
const RIGS: &[u8] = include_bytes!("../../../assets/replay/rowplay-rigs-v3.glb");

/// The eleven phases: a sport and a step of the 2000-step cycle.
const PHASES: [(&str, Sport, u32); 11] = [
    ("row catch", Sport::Rower, 0),
    ("row mid-drive", Sport::Rower, 380),
    ("row finish", Sport::Rower, 760),
    ("row half-slide", Sport::Rower, 1380),
    ("ski approach", Sport::Skierg, 1900),
    ("ski plant", Sport::Skierg, 0),
    ("ski pull", Sport::Skierg, 300),
    ("ski release", Sport::Skierg, 540),
    ("ski recovery", Sport::Skierg, 1100),
    ("bike top", Sport::Bike, 0),
    ("bike quarter", Sport::Bike, 500),
];

/// A vertex is thin below this share of its rest distance to its bone.
const THIN: f64 = 0.8;
/// A triangle is stretched above this principal stretch.
const STRETCHED: f64 = 2.0;
/// The radius of the near skin about the joint at rest (m).
const NEAR: f64 = 0.08;

fn apply(m: &M3, v: V3) -> V3 {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}

#[derive(Clone, Copy)]
struct Affine {
    r: M3,
    t: V3,
}

impl Affine {
    fn of(rotation: [f64; 4], translation: V3) -> Self {
        let column = |axis: V3| rotate_vec(rotation, axis);
        let (x, y, z) = (
            column([1.0, 0.0, 0.0]),
            column([0.0, 1.0, 0.0]),
            column([0.0, 0.0, 1.0]),
        );
        Self {
            r: [[x[0], y[0], z[0]], [x[1], y[1], z[1]], [x[2], y[2], z[2]]],
            t: translation,
        }
    }

    fn of_gltf(m: &[f64; 16]) -> Self {
        Self {
            r: [[m[0], m[4], m[8]], [m[1], m[5], m[9]], [m[2], m[6], m[10]]],
            t: [m[12], m[13], m[14]],
        }
    }

    fn then(&self, inner: &Self) -> Self {
        let mut r = [[0.0; 3]; 3];
        for (i, row) in r.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = (0..3).map(|k| self.r[i][k] * inner.r[k][j]).sum();
            }
        }
        Self {
            r,
            t: add(apply(&self.r, inner.t), self.t),
        }
    }
}

/// The skin of the GLB, with its primitives in sequence.
struct Skin {
    rest: Vec<V3>,
    joints: Vec<[usize; 4]>,
    weights: Vec<[f64; 4]>,
    triangles: Vec<[usize; 3]>,
    /// The delta of each corrective shape for each vertex.
    shapes: Vec<Vec<V3>>,
}

fn read_skin(bytes: &[u8]) -> Skin {
    let gltf = gltf::Gltf::from_slice(bytes).expect("the GLB");
    let blob = gltf.blob.as_deref().expect("the binary chunk");
    let mesh = gltf.meshes().next().expect("the mesh");
    let mut skin = Skin {
        rest: Vec::new(),
        joints: Vec::new(),
        weights: Vec::new(),
        triangles: Vec::new(),
        shapes: Vec::new(),
    };
    for primitive in mesh.primitives() {
        let reader = primitive.reader(|_| Some(blob));
        let offset = skin.rest.len();
        let positions: Vec<V3> = reader
            .read_positions()
            .expect("positions")
            .map(|p| p.map(f64::from))
            .collect();
        skin.joints.extend(
            reader
                .read_joints(0)
                .expect("joints")
                .into_u16()
                .map(|j| j.map(usize::from)),
        );
        skin.weights.extend(
            reader
                .read_weights(0)
                .expect("weights")
                .into_f32()
                .map(|w| w.map(f64::from)),
        );
        let indices: Vec<usize> = reader
            .read_indices()
            .expect("indices")
            .into_u32()
            .map(|i| i as usize + offset)
            .collect();
        skin.triangles
            .extend(indices.as_chunks::<3>().0.iter().copied());
        for (shape, (deltas, _, _)) in reader.read_morph_targets().enumerate() {
            if skin.shapes.len() <= shape {
                skin.shapes.push(vec![[0.0; 3]; offset]);
            }
            let deltas: Vec<V3> = deltas
                .expect("a position target")
                .map(|d| d.map(f64::from))
                .collect();
            assert_eq!(deltas.len(), positions.len(), "one delta a vertex");
            skin.shapes[shape].extend(deltas);
        }
        skin.rest.extend(positions);
    }
    for shape in &skin.shapes {
        assert_eq!(
            shape.len(),
            skin.rest.len(),
            "every primitive has the shape"
        );
    }
    skin
}

struct Rig {
    athlete: Athlete,
    solver: BodySolver,
    grips: [[GripTable; 2]; 3],
    skin: Skin,
    inverse_binds: Vec<Affine>,
    rest: Vec<Affine>,
}

const SPORTS: [Sport; 3] = [Sport::Rower, Sport::Skierg, Sport::Bike];

fn rig(bytes: &[u8]) -> Rig {
    let athlete = read_athlete(bytes).expect("the athlete");
    let meshes = GripMeshes::read(SHELL, POLE, RIGS).expect("the drawn grips");
    let surfaces = GripSurfaces::measure(&athlete, &meshes).expect("the grip surfaces");
    let solver = BodySolver::new(&athlete, surfaces).expect("the body solver");
    let grips = SPORTS.map(|sport| {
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
    let rest_locals: Vec<JointPose> = athlete
        .joints
        .iter()
        .map(|joint| JointPose {
            translation: joint.translation,
            rotation: joint.rotation,
        })
        .collect();
    Rig {
        rest: world(&athlete, &rest_locals),
        inverse_binds: athlete
            .joints
            .iter()
            .map(|joint| Affine::of_gltf(&joint.inverse_bind))
            .collect(),
        skin: read_skin(bytes),
        athlete,
        solver,
        grips,
    }
}

/// Returns the transform of each skin joint in the rig frame.
fn world(athlete: &Athlete, locals: &[JointPose]) -> Vec<Affine> {
    let mut placed: Vec<Option<([f64; 4], V3)>> = vec![None; locals.len()];
    fn place(
        at: usize,
        athlete: &Athlete,
        locals: &[JointPose],
        placed: &mut Vec<Option<([f64; 4], V3)>>,
    ) -> ([f64; 4], V3) {
        if let Some(done) = placed[at] {
            return done;
        }
        let value = match athlete.joints[at].parent {
            None => (locals[at].rotation, locals[at].translation),
            Some(parent) => {
                let (rotation, position) = place(parent, athlete, locals, placed);
                (
                    quat_mul(rotation, locals[at].rotation),
                    add(position, rotate_vec(rotation, locals[at].translation)),
                )
            }
        };
        placed[at] = Some(value);
        value
    }
    (0..locals.len())
        .map(|at| {
            let (rotation, position) = place(at, athlete, locals, &mut placed);
            Affine::of(rotation, position)
        })
        .collect()
}

fn slot(sport: Sport) -> usize {
    SPORTS
        .iter()
        .position(|s| *s == sport)
        .expect("a replay sport")
}

fn pose(rig: &Rig, sport: Sport, step: u32) -> BodyPosed {
    let at = f64::from(step);
    let stroke = fallback_stroke_pose(sport, at / 2000.0 * std::f64::consts::TAU, 30.0);
    let rig_pose = solve_rig_pose(sport, &stroke, at * 3.0, false);
    if let SportRigPose::SkiErg(_) = rig_pose {
        rig.solver.pose_stroke(&rig_pose).posed
    } else {
        rig.solver
            .pose(&rig_pose, warped_cycle(stroke.warped_phase))
    }
}

struct Drawn {
    joints: Vec<Affine>,
    /// The rest mesh plus the corrective shapes.
    shaped: Vec<V3>,
    posed: Vec<V3>,
    /// The linear part of the blended skin matrix of each vertex.
    blend: Vec<M3>,
}

fn draw(rig: &Rig, sport: Sport, posed: &BodyPosed) -> Drawn {
    let locals = skin_locals(&rig.athlete, posed, &rig.grips[slot(sport)]);
    let joints = world(&rig.athlete, &locals);
    let palette: Vec<Affine> = joints
        .iter()
        .zip(&rig.inverse_binds)
        .map(|(joint, inverse)| joint.then(inverse))
        .collect();
    let skin = &rig.skin;
    let mut shaped = skin.rest.clone();
    for (shape, weight) in skin.shapes.iter().zip(posed.deformation.correctives) {
        if weight != 0.0 {
            for (vertex, delta) in shaped.iter_mut().zip(shape) {
                *vertex = add(*vertex, scale(*delta, weight));
            }
        }
    }
    let mut out = Vec::with_capacity(shaped.len());
    let mut blend = Vec::with_capacity(shaped.len());
    for (vertex, at) in shaped.iter().enumerate() {
        let mut r = [[0.0; 3]; 3];
        let mut t = [0.0; 3];
        for (joint, weight) in skin.joints[vertex].iter().zip(skin.weights[vertex]) {
            let m = &palette[*joint];
            for i in 0..3 {
                for j in 0..3 {
                    r[i][j] += weight * m.r[i][j];
                }
                t[i] += weight * m.t[i];
            }
        }
        out.push(add(apply(&r, *at), t));
        blend.push(r);
    }
    Drawn {
        joints,
        shaped,
        posed: out,
        blend,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hinge {
    Elbow,
    Knee,
    Shoulder,
    Wrist,
}

const HINGES: [Hinge; 4] = [Hinge::Elbow, Hinge::Knee, Hinge::Shoulder, Hinge::Wrist];

struct Near {
    /// The joints `a`, `b`, `c`. The skin is about `b`.
    bones: [usize; 3],
    vertices: Vec<usize>,
    /// `true` for each vertex whose own bone is `a`–`b`.
    upper: Vec<bool>,
    /// The rest distance of each vertex to its own bone.
    rest_distance: Vec<f64>,
    triangles: Vec<[usize; 3]>,
}

fn segment_distance(p: V3, a: V3, b: V3) -> f64 {
    let d = sub(b, a);
    let t = (dot(sub(p, a), d) / dot(d, d)).clamp(0.0, 1.0);
    length(sub(p, add(a, scale(d, t))))
}

fn near(rig: &Rig, hinge: Hinge, side: Side) -> Near {
    let athlete = &rig.athlete;
    let bone = |limb| athlete.joint(BoneRole::sided(side, limb));
    let bones = match hinge {
        Hinge::Elbow => [bone(Limb::UpperArm), bone(Limb::Forearm), bone(Limb::Hand)],
        Hinge::Knee => [bone(Limb::UpperLeg), bone(Limb::LowerLeg), bone(Limb::Foot)],
        Hinge::Shoulder => [
            bone(Limb::Clavicle),
            bone(Limb::UpperArm),
            bone(Limb::Forearm),
        ],
        Hinge::Wrist => [
            bone(Limb::Forearm),
            bone(Limb::Hand),
            athlete
                .joint_index(&helper_joint_name(side, None, Segment::Carrier))
                .expect("the finger carrier"),
        ],
    };
    // The shoulder helper is at the middle of the blend between the clavicle
    // and the upper arm. Half of its weight counts for each.
    let between = (hinge == Hinge::Shoulder)
        .then(|| athlete.shoulder_halves.map(|halves| *halves.get(side)))
        .flatten();
    let [a, b, c] = bones.map(|joint| rig.rest[joint].t);
    let skin = &rig.skin;
    let mut out = Near {
        bones,
        vertices: Vec::new(),
        upper: Vec::new(),
        rest_distance: Vec::new(),
        triangles: Vec::new(),
    };
    let mut inside = vec![false; skin.rest.len()];
    for (vertex, at) in skin.rest.iter().enumerate() {
        let (mut upper, mut lower) = (0.0, 0.0);
        for (joint, weight) in skin.joints[vertex].iter().zip(skin.weights[vertex]) {
            if *joint == bones[0] {
                upper += weight;
            } else if *joint == bones[1] {
                lower += weight;
            } else if Some(*joint) == between {
                upper += weight / 2.0;
                lower += weight / 2.0;
            }
        }
        if upper + lower > 0.5 && length(sub(*at, b)) < NEAR {
            inside[vertex] = true;
            out.vertices.push(vertex);
            out.upper.push(upper >= lower);
            let distance = if upper >= lower {
                segment_distance(*at, a, b)
            } else {
                segment_distance(*at, b, c)
            };
            out.rest_distance.push(distance.max(1e-4));
        }
    }
    out.triangles = skin
        .triangles
        .iter()
        .filter(|t| t.iter().all(|v| inside[*v]))
        .copied()
        .collect();
    out
}

/// The three measures of the near skin of one joint, as shares (0 to 1).
#[derive(Clone, Copy, Debug)]
struct Measure {
    thin: f64,
    stretched: f64,
    folded: f64,
}

/// Returns the largest principal stretch of a triangle: the square root
/// of the largest eigenvalue of `FᵀF`, where `F` maps the rest plane to
/// the posed plane.
fn principal_stretch(rest: [V3; 3], posed: [V3; 3]) -> Option<f64> {
    let (u, v) = (sub(rest[1], rest[0]), sub(rest[2], rest[0]));
    let e1 = scale(u, 1.0 / length(u));
    let across = sub(v, scale(e1, dot(v, e1)));
    if length(u) < 1e-9 || length(across) < 1e-9 {
        return None;
    }
    let e2 = scale(across, 1.0 / length(across));
    // The rest edges in the plane: U = (ux, 0), V = (vx, vy).
    let (ux, vx, vy) = (length(u), dot(v, e1), dot(v, e2));
    let (a, b) = (sub(posed[1], posed[0]), sub(posed[2], posed[0]));
    // The columns of F = [a b] [U V]⁻¹.
    let f1 = scale(a, 1.0 / ux);
    let f2 = scale(sub(b, scale(f1, vx)), 1.0 / vy);
    let (c11, c12, c22) = (dot(f1, f1), dot(f1, f2), dot(f2, f2));
    let mean = (c11 + c22) / 2.0;
    let spread = ((c11 - c22) / 2.0).hypot(c12);
    Some((mean + spread).sqrt())
}

fn determinant(m: &M3) -> f64 {
    dot(m[0], cross(m[1], m[2]))
}

/// Applies the cofactor matrix of `m` to the normal `n`.
fn carry_normal(m: &M3, n: V3) -> V3 {
    let rows = [cross(m[1], m[2]), cross(m[2], m[0]), cross(m[0], m[1])];
    apply(&rows, n)
}

fn measure(rig: &Rig, near: &Near, drawn: &Drawn) -> Measure {
    let [a, b, c] = near.bones.map(|joint| drawn.joints[joint].t);
    let thin = near
        .vertices
        .iter()
        .zip(&near.upper)
        .zip(&near.rest_distance)
        .filter(|((vertex, upper), rest)| {
            let at = drawn.posed[**vertex];
            let distance = if **upper {
                segment_distance(at, a, b)
            } else {
                segment_distance(at, b, c)
            };
            distance / **rest < THIN
        })
        .count();
    let (mut area, mut stretched, mut fold_area, mut folded) = (0.0, 0.0, 0.0, 0.0);
    for triangle in &near.triangles {
        let rest = triangle.map(|v| rig.skin.rest[v]);
        let posed = triangle.map(|v| drawn.posed[v]);
        let size = length(cross(sub(rest[1], rest[0]), sub(rest[2], rest[0]))) / 2.0;
        if let Some(stretch) = principal_stretch(rest, posed) {
            area += size;
            if stretch > STRETCHED {
                stretched += size;
            }
        }
        // The fold: the shaped triangle against its skinned orientation.
        let shaped = triangle.map(|v| drawn.shaped[v]);
        let normal = cross(sub(shaped[1], shaped[0]), sub(shaped[2], shaped[0]));
        let mut mean = [[0.0; 3]; 3];
        for vertex in triangle {
            for i in 0..3 {
                for j in 0..3 {
                    mean[i][j] += drawn.blend[*vertex][i][j] / 3.0;
                }
            }
        }
        let expected = scale(carry_normal(&mean, normal), determinant(&mean).signum());
        let turned = cross(sub(posed[1], posed[0]), sub(posed[2], posed[0]));
        fold_area += length(normal);
        if dot(turned, expected) < 0.0 {
            folded += length(normal);
        }
    }
    #[allow(clippy::cast_precision_loss)]
    Measure {
        thin: thin as f64 / near.vertices.len() as f64,
        stretched: stretched / area,
        folded: folded / fold_area,
    }
}

fn included(a: V3, b: V3, c: V3) -> f64 {
    let (u, v) = (sub(a, b), sub(c, b));
    (dot(u, v) / length(u) / length(v))
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

fn turn(from: [f64; 4], to: [f64; 4]) -> f64 {
    let d: f64 = from.iter().zip(to).map(|(a, b)| a * b).sum();
    (2.0 * d.abs().min(1.0).acos()).to_degrees()
}

/// Returns each measure as `[phase][hinge][side]`, with the joint angle.
/// The angle of an elbow or a knee is the included angle. The angle of a
/// shoulder or a wrist is the turn of the lower bone from rest.
fn table(rig: &Rig) -> Vec<[[(f64, Measure); 2]; 4]> {
    let nears: Vec<[Near; 2]> = HINGES
        .iter()
        .map(|hinge| Side::BOTH.map(|side| near(rig, *hinge, side)))
        .collect();
    PHASES
        .iter()
        .map(|(_, sport, step)| {
            let posed = pose(rig, *sport, *step);
            let drawn = draw(rig, *sport, &posed);
            let mut row = [[(
                0.0,
                Measure {
                    thin: 0.0,
                    stretched: 0.0,
                    folded: 0.0,
                },
            ); 2]; 4];
            for (h, hinge) in HINGES.iter().enumerate() {
                for (s, near) in nears[h].iter().enumerate() {
                    let [a, b, c] = near.bones.map(|joint| drawn.joints[joint].t);
                    let angle = match hinge {
                        Hinge::Elbow | Hinge::Knee => included(a, b, c),
                        Hinge::Shoulder | Hinge::Wrist => {
                            let lower = near.bones[1];
                            let role = BoneRole::ALL
                                .into_iter()
                                .find(|role| rig.athlete.joint(*role) == lower)
                                .expect("a semantic bone");
                            turn(
                                rig.athlete.joints[lower].rotation,
                                posed.locals[role.index()].rotation,
                            )
                        }
                    };
                    row[h][s] = (angle, measure(rig, near, &drawn));
                }
            }
            row
        })
        .collect()
}

/// Returns a share as a percentage, truncated to one decimal.
fn percent(share: f64) -> String {
    format!("{:.1}", (share * 1000.0).floor() / 10.0)
}

/// Prints the table for the committed athlete, or for the GLB in
/// `ROWPLAY_ATHLETE_GLB`.
#[test]
#[ignore = "prints the deformation table; run it for a report"]
fn print_the_deformation_table() {
    let other =
        std::env::var_os("ROWPLAY_ATHLETE_GLB").map(|path| std::fs::read(path).expect("the GLB"));
    let rig = rig(other.as_deref().unwrap_or(GLB));
    let rows = table(&rig);
    println!(
        "joints {}, shapes {}, helpers {}",
        rig.athlete.joints.len(),
        rig.skin.shapes.len(),
        rig.athlete.shoulder_halves.is_some()
    );
    for (h, hinge) in HINGES.iter().enumerate() {
        for (s, side) in Side::BOTH.iter().enumerate() {
            println!("\n{side:?} {hinge:?}: angle, thin / stretched / folded %, weight");
            for ((name, sport, step), row) in PHASES.iter().zip(&rows) {
                let (angle, m) = row[h][s];
                let weight = pose(&rig, *sport, *step).deformation.correctives[h_slot(*hinge) + s];
                println!(
                    "| {name} | {:.0}° | {} / {} / {} | {:.2} |",
                    angle.floor(),
                    percent(m.thin),
                    percent(m.stretched),
                    percent(m.folded),
                    (weight * 100.0).floor() / 100.0,
                );
            }
        }
    }
}

/// Returns the position of the left weight of a hinge in the frame.
const fn h_slot(hinge: Hinge) -> usize {
    match hinge {
        Hinge::Elbow => 0,
        Hinge::Knee => 2,
        Hinge::Wrist => 4,
        Hinge::Shoulder => 6,
    }
}

/// Prints the deepest pose of each joint in the dense sweep. The key pose
/// of a corrective shape comes from this data.
#[test]
#[ignore = "prints each joint's deepest pose; run it to choose a key pose"]
fn print_the_deepest_poses() {
    let rig = rig(GLB);
    for hinge in HINGES {
        for side in Side::BOTH {
            let near = near(&rig, hinge, side);
            let lower = near.bones[1];
            let role = BoneRole::ALL
                .into_iter()
                .find(|role| rig.athlete.joint(*role) == lower)
                .expect("a semantic bone");
            for sport in SPORTS {
                let mut deepest: Option<(f64, u32, [f64; 4])> = None;
                for step in (0..2000).step_by(10) {
                    let posed = pose(&rig, sport, step);
                    let local = posed.locals[role.index()].rotation;
                    let depth = match hinge {
                        Hinge::Elbow | Hinge::Knee => {
                            let locals = skin_locals(&rig.athlete, &posed, &rig.grips[slot(sport)]);
                            let joints = world(&rig.athlete, &locals);
                            let [a, b, c] = near.bones.map(|joint| joints[joint].t);
                            180.0 - included(a, b, c)
                        }
                        Hinge::Shoulder | Hinge::Wrist => {
                            turn(rig.athlete.joints[lower].rotation, local)
                        }
                    };
                    if deepest.is_none_or(|(most, _, _)| depth > most) {
                        deepest = Some((depth, step, local));
                    }
                }
                for (name, at, step) in PHASES {
                    if at == sport {
                        let local = pose(&rig, sport, step).locals[role.index()].rotation;
                        println!("KEY {side:?} {hinge:?} {name}: {local:?}");
                    }
                }
                let (depth, step, local) = deepest.expect("a step");
                println!(
                    "KEY {side:?} {hinge:?} {sport:?} deepest: {local:?} ({depth:.1}° at step {step})"
                );
            }
        }
    }
}

/// The maximum share of each measure (thin, stretched, folded) for each
/// joint. Each limit is the measured worst value plus one point.
///
/// With the feet of the rower in their shoes, the thin skin of the right
/// knee at the catch is 13.2 %, because the knee shape has its key on
/// splayed feet. Thus the limit is 14.5 % (tracked in #259).
const BOUNDS: [(Hinge, [f64; 3]); 4] = [
    (Hinge::Elbow, [0.135, 0.075, 0.065]),
    (Hinge::Knee, [0.145, 0.08, 0.10]),
    (Hinge::Shoulder, [0.14, 0.015, 0.035]),
    (Hinge::Wrist, [0.065, 0.055, 0.035]),
];

#[test]
fn the_skin_holds_its_shape_at_every_phase() {
    let rig = rig(GLB);
    for ((name, _, _), row) in PHASES.iter().zip(table(&rig)) {
        for (h, hinge) in HINGES.iter().enumerate() {
            let (_, bound) = BOUNDS[h];
            assert_eq!(BOUNDS[h].0, *hinge);
            for (side, (_, m)) in Side::BOTH.iter().zip(row[h]) {
                for (what, value, most) in [
                    ("thin", m.thin, bound[0]),
                    ("stretched", m.stretched, bound[1]),
                    ("folded", m.folded, bound[2]),
                ] {
                    assert!(
                        value <= most,
                        "{name}: {side:?} {hinge:?} {what} {value:.4} over {most}"
                    );
                }
            }
        }
    }
}

/// The key pose of each shape: the sport and the steps (left, right). At
/// that pose the weight of the shape is 1, unless a share is recorded.
///
/// The shoulder key comes from a rower finish on a different rig. On the
/// floating hull, the arm at the finish has 0.410 of the key. A new
/// key is a change to the `.blend` of the athlete (tracked in #259).
const KEYS: [(Hinge, Sport, [u32; 2], Option<f64>); 4] = [
    (Hinge::Elbow, Sport::Skierg, [310, 310], None),
    (Hinge::Knee, Sport::Rower, [0, 0], None),
    (Hinge::Wrist, Sport::Bike, [490, 1510], None),
    (Hinge::Shoulder, Sport::Rower, [760, 760], Some(0.40953)),
];

#[test]
fn each_shape_is_whole_at_its_key_and_thickens_the_skin_there() {
    let rig = rig(GLB);
    for (hinge, sport, steps, share) in KEYS {
        for (s, side) in Side::BOTH.into_iter().enumerate() {
            let posed = pose(&rig, sport, steps[s]);
            let weight = posed.deformation.correctives[h_slot(hinge) + s];
            // `acos` resolves an angle near 0 to approximately 1e-8.
            let (expected, tolerance) = share.map_or((1.0, 1e-6), |share| (share, 1e-4));
            assert!(
                (weight - expected).abs() < tolerance,
                "{side:?} {hinge:?}: {weight}"
            );
            let near = near(&rig, hinge, side);
            let with = measure(&rig, &near, &draw(&rig, sport, &posed));
            let mut bare = posed.clone();
            bare.deformation.correctives = [0.0; 8];
            let without = measure(&rig, &near, &draw(&rig, sport, &bare));
            assert!(
                with.thin < without.thin,
                "{side:?} {hinge:?}: thin {} with the shape, {} without",
                with.thin,
                without.thin
            );
        }
    }
}

/// The joint that each pair of shapes follows, in the frame order.
const DRIVEN: [Limb; 4] = [Limb::Forearm, Limb::LowerLeg, Limb::Hand, Limb::UpperArm];

#[test]
fn the_weights_and_helpers_follow_the_pose_at_every_step() {
    let rig = rig(GLB);
    let arms = Side::BOTH.map(|side| BoneRole::sided(side, Limb::UpperArm));
    for sport in SPORTS {
        let mut last: Option<BodyPosed> = None;
        for step in 0..=2000 {
            let posed = pose(&rig, sport, step % 2000);
            let weights = posed.deformation.correctives;
            assert!(
                weights.iter().all(|w| (0.0..=1.0).contains(w)),
                "{sport:?} {step}: {weights:?}"
            );
            // No shape pops. Each key is more than 0.5 rad from rest, thus a
            // turn of θ changes the weight by 2θ maximum. The 1e-6 margin is
            // for the `acos` resolution of `turn`.
            if let Some(last) = &last {
                for (k, (a, b)) in last.deformation.correctives.iter().zip(weights).enumerate() {
                    let bone = BoneRole::sided(Side::BOTH[k % 2], DRIVEN[k / 2]).index();
                    let turned =
                        turn(last.locals[bone].rotation, posed.locals[bone].rotation).to_radians();
                    assert!(
                        (a - b).abs() <= 2.0 * turned + 1e-6,
                        "{sport:?} {step}: shape {k} {a} to {b} in a turn of {turned}"
                    );
                }
            }
            // Two times the turn of a helper from rest is the turn of its arm.
            for (arm, half) in arms.iter().zip(posed.deformation.shoulder_halves) {
                let rest = rig.athlete.joints[rig.athlete.joint(*arm)].rotation;
                let once = quat_mul(quat_conjugate(rest), half);
                let twice = quat_mul(once, once);
                let whole = quat_mul(quat_conjugate(rest), posed.locals[arm.index()].rotation);
                let same: f64 = twice.iter().zip(whole).map(|(a, b)| a * b).sum();
                assert!(1.0 - same.abs() < 1e-9, "{sport:?} {step}: {arm:?}");
            }
            last = Some(posed);
        }
    }
}

/// A shape moves no vertex more than the 30 mm limit of the exporter, and
/// duplicate vertices at a seam move together.
#[test]
fn the_shapes_are_small_and_keep_the_seams_closed() {
    let skin = read_skin(GLB);
    assert_eq!(skin.shapes.len(), 8);
    let mut places: std::collections::HashMap<[u32; 3], usize> = std::collections::HashMap::new();
    for (name, shape) in rowplay_viewmodel::replay::frame::CORRECTIVE_NAMES
        .iter()
        .zip(&skin.shapes)
    {
        let largest = shape.iter().map(|d| length(*d)).fold(0.0, f64::max);
        assert!(largest > 1e-3 && largest <= 0.03, "{name}: {largest}");
        places.clear();
        for (vertex, at) in skin.rest.iter().enumerate() {
            #[allow(clippy::cast_possible_truncation)]
            let place = at.map(|v| (v as f32).to_bits());
            let first = *places.entry(place).or_insert(vertex);
            // `float32` storage.
            assert!(
                length(sub(shape[first], shape[vertex])) < 1e-6,
                "{name}: vertices {first} and {vertex} part"
            );
        }
    }
}

/// The shoulder shapes, the last two of the eight, move the upper sleeves
/// (an outfit region, ADR 0026) and not the eight role primitives, which
/// are the first eight of the mesh. The corrective probe of the gate
/// depends on this (ADR 0025).
#[test]
fn the_shoulder_shapes_move_the_upper_sleeves_and_no_role() {
    let gltf = gltf::Gltf::from_slice(GLB).expect("the GLB");
    let blob = gltf.blob.as_deref().expect("the binary chunk");
    let mesh = gltf.meshes().next().expect("the mesh");
    let names = rowplay_viewmodel::replay::frame::CORRECTIVE_NAMES;
    assert_eq!(
        names[6..],
        ["correctiveLeftShoulder", "correctiveRightShoulder"]
    );
    for (at, primitive) in mesh.primitives().enumerate() {
        let material = primitive.material().name().expect("a named material");
        assert_eq!(at == 0, material == "athlete-skin", "{material}");
        let reader = primitive.reader(|_| Some(blob));
        let moved: Vec<usize> = reader
            .read_morph_targets()
            .map(|(deltas, _, _)| {
                deltas
                    .expect("a position target")
                    .filter(|d| d.iter().any(|v| *v != 0.0))
                    .count()
            })
            .collect();
        for shoulder in &moved[6..] {
            if material == "athlete-region-upper-sleeve" {
                assert!(at >= 8 && *shoulder > 100, "{moved:?}");
            } else {
                assert_eq!(*shoulder, 0, "{material}: {moved:?}");
            }
        }
    }
}
