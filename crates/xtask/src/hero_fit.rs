// SPDX-License-Identifier: GPL-3.0-or-later
//! Blender Phase 6's numbers: the athlete against the single scull.
//!
//! ```text
//! cargo xtask hero-fit
//! ```
//!
//! Poses the athlete at four RowErg phases as the app does (the rig pose, the
//! body solver, the grips and the corrective shapes), skins it as Qt draws it
//! and places the authored shell's parts with the functions that fill the
//! replay frame. It prints one Markdown table from the committed GLBs, so it
//! needs no Qt, window or capture.
//!
//! Everything is in the rig's frame: metres, y up from the waterline at rest,
//! x toward the athlete's right, z toward the stern, which the athlete faces.
//! The hull's bob, roll and surge move athlete and boat together and are left
//! out. Hand contact is not measured here: `rowplay-viewmodel`'s
//! `athlete_body` tests hold it on the grips drawn.
//!
//! No bound is set here; the phase's record holds the figures
//! (`.kiro/specs/blender-06-hero-fit/tasks.md`).

// Vector arithmetic, written as the formulas read.
#![allow(clippy::many_single_char_names)]

use std::fmt::Write as _;
use std::process::ExitCode;

use rowplay_core::models::Sport;
use rowplay_core::replay::rig_pose::{RowerRigPose, SportRigPose, solve_rig_pose};
use rowplay_core::replay::stroke_model::fallback_stroke_pose;
use rowplay_viewmodel::replay::anchors::clone_position;
use rowplay_viewmodel::replay::athlete::{Athlete, BoneRole, Side, read_athlete};
use rowplay_viewmodel::replay::body::{BodySolver, JointPose, skin_locals};
use rowplay_viewmodel::replay::equipment::{
    oar_rotations, oar_rotations_from_yaws, quat_mul, rotate_vec, rower_seat_position,
};
use rowplay_viewmodel::replay::glb::{MeshTriangles, node_triangles};
use rowplay_viewmodel::replay::grip::{GripTable, athlete_grip_table, warped_cycle};
use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};

use crate::util::{self, Result};

type V3 = [f64; 3];

const ATHLETE: &str = "assets/replay/authored/rowplay-athlete.glb";
const SHELL: &str = "assets/replay/authored/rowing-shell.glb";
const RIGS: &str = "assets/replay/rowplay-rigs-v3.glb";

/// The RowErg's phases: a name and a step of the 2000-step cycle at 30
/// strokes a minute, 3 m a step.
const PHASES: [(&str, u32); 4] = [
    ("catch", 0),
    ("mid-drive", 380),
    ("finish", 760),
    ("half slide", 1380),
];

const BOAT: &str = "equipment:row:boat-assembly:";
const SEAT: &str = "equipment:row:seat-carriage:";
const OAR: &str = "equipment:row:oar-rig:";
/// The boat's parts a leg can meet.
const LEG_OBSTACLES: [&str; 9] = [
    "gunwales",
    "cockpit-tub",
    "riggers",
    "bulkheads",
    "bow-deck",
    "stern-deck",
    "stretcher-hardware",
    "foot-stretcher",
    "slide-rails",
];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn distance(a: V3, b: V3) -> f64 {
    dot(sub(a, b), sub(a, b)).sqrt()
}

/// The least and the greatest coordinate on `axis`.
fn range(points: &[V3], axis: usize) -> (f64, f64) {
    points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p[axis]), hi.max(p[axis]))
        })
}

fn extent(points: &[V3], axis: usize) -> f64 {
    let (lo, hi) = range(points, axis);
    hi - lo
}

fn top(points: &[V3]) -> f64 {
    range(points, 1).1
}

fn centroid(points: &[V3]) -> V3 {
    let sum = points.iter().fold([0.0; 3], |sum, p| add(sum, *p));
    scale(sum, 1.0 / points.len() as f64)
}

/// A symmetric part's two halves: left (−x) and right (+x).
fn halves(points: &[V3]) -> [Vec<V3>; 2] {
    [-1.0, 1.0].map(|side: f64| {
        points
            .iter()
            .filter(|p| p[0] * side > 0.0)
            .copied()
            .collect()
    })
}

/// The inner width of one cross-section of a pair of rails, or NaN without
/// both rails.
fn inner_width(section: &[V3]) -> f64 {
    let [left, right] = halves(section);
    if left.is_empty() || right.is_empty() {
        f64::NAN
    } else {
        range(&right, 0).0 - range(&left, 0).1
    }
}

/// `value` of a lofted part's cross-section at station `z`, interpolated
/// between the part's own sections (vertices grouped by z to 2 mm). Sections
/// where `value` is not finite are skipped; NaN off the part.
fn at_station(points: &[V3], z: f64, value: impl Fn(&[V3]) -> f64) -> f64 {
    const STEP: f64 = 0.002;
    let key = |p: &V3| (p[2] / STEP).round() as i64;
    let mut sorted = points.to_vec();
    sorted.sort_by_key(key);
    let sections: Vec<(f64, f64)> = sorted
        .chunk_by(|a, b| key(a) == key(b))
        .filter_map(|section| {
            let v = value(section);
            v.is_finite().then(|| (key(&section[0]) as f64 * STEP, v))
        })
        .collect();
    sections
        .windows(2)
        .find(|pair| (pair[0].0..=pair[1].0).contains(&z))
        .map_or(f64::NAN, |pair| {
            let [(z0, v0), (z1, v1)] = [pair[0], pair[1]];
            v0 + (v1 - v0) * (z - z0) / (z1 - z0)
        })
}

/// The distance from `p` to the triangle `abc`: the nearest of its corners,
/// edges or face (Ericson, Real-Time Collision Detection, 5.1.5).
fn triangle_distance(p: V3, [a, b, c]: [V3; 3]) -> f64 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return distance(p, a);
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return distance(p, b);
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return distance(p, c);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return distance(p, add(a, scale(ab, d1 / (d1 - d3))));
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return distance(p, add(a, scale(ac, d2 / (d2 - d6))));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        let along = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return distance(p, add(b, scale(sub(c, b), along)));
    }
    let denominator = va + vb + vc;
    let face = add(
        add(a, scale(ab, vb / denominator)),
        scale(ac, vc / denominator),
    );
    distance(p, face)
}

/// The least distance from any of `points` to any of `meshes`' triangles, and
/// the index of the mesh it is on.
fn nearest(points: &[V3], meshes: &[MeshTriangles]) -> (f64, usize) {
    // The search near the points is quick, and a distance of `NEAR` or less
    // that it finds is the least: any triangle it skips is farther.
    const NEAR: f64 = 0.3;
    let near = nearest_within(points, meshes, NEAR);
    if near.0 <= NEAR {
        near
    } else {
        nearest_within(points, meshes, f64::INFINITY)
    }
}

/// [`nearest`] over the triangles that reach into the points' box widened by
/// `margin` on every side.
fn nearest_within(points: &[V3], meshes: &[MeshTriangles], margin: f64) -> (f64, usize) {
    let reach = [0, 1, 2].map(|axis| {
        let (lo, hi) = range(points, axis);
        (lo - margin, hi + margin)
    });
    let mut best = (f64::INFINITY, 0);
    for (index, mesh) in meshes.iter().enumerate() {
        for corners in &mesh.triangles {
            let triangle = corners.map(|i| mesh.positions[i as usize]);
            let bounds = [0, 1, 2].map(|axis| range(&triangle, axis));
            if (0..3).any(|k| bounds[k].1 < reach[k].0 || bounds[k].0 > reach[k].1) {
                continue;
            }
            for &p in points {
                // No closer than the triangle's box.
                let outside =
                    [0, 1, 2].map(|k| (bounds[k].0 - p[k]).max(p[k] - bounds[k].1).max(0.0));
                if dot(outside, outside) < best.0 * best.0 {
                    let d = triangle_distance(p, triangle);
                    if d < best.0 {
                        best = (d, index);
                    }
                }
            }
        }
    }
    best
}

/// The skin as the GLB holds it, its primitives one after another.
struct Skin {
    rest: Vec<V3>,
    joints: Vec<[usize; 4]>,
    weights: Vec<[f64; 4]>,
    /// Each corrective shape's delta for each vertex.
    shapes: Vec<Vec<V3>>,
}

fn read_skin(bytes: &[u8]) -> Result<Skin> {
    let gltf = gltf::Gltf::from_slice(bytes)?;
    let blob = gltf
        .blob
        .as_deref()
        .ok_or("the athlete has no binary chunk")?;
    let mesh = gltf.meshes().next().ok_or("the athlete has no mesh")?;
    let mut skin = Skin {
        rest: Vec::new(),
        joints: Vec::new(),
        weights: Vec::new(),
        shapes: Vec::new(),
    };
    for primitive in mesh.primitives() {
        let reader = primitive.reader(|_| Some(blob));
        let offset = skin.rest.len();
        skin.rest.extend(
            reader
                .read_positions()
                .ok_or("a primitive has no positions")?
                .map(|p| p.map(f64::from)),
        );
        skin.joints.extend(
            reader
                .read_joints(0)
                .ok_or("a primitive has no joints")?
                .into_u16()
                .map(|j| j.map(usize::from)),
        );
        skin.weights.extend(
            reader
                .read_weights(0)
                .ok_or("a primitive has no weights")?
                .into_f32()
                .map(|w| w.map(f64::from)),
        );
        for (shape, (deltas, _, _)) in reader.read_morph_targets().enumerate() {
            if skin.shapes.len() <= shape {
                skin.shapes.push(vec![[0.0; 3]; offset]);
            }
            skin.shapes[shape].extend(
                deltas
                    .ok_or("a shape has no positions")?
                    .map(|d| d.map(f64::from)),
            );
        }
    }
    Ok(skin)
}

/// Each joint's place in the rig's frame: its rotation and position.
fn world(athlete: &Athlete, locals: &[JointPose]) -> Vec<([f64; 4], V3)> {
    fn place(
        at: usize,
        athlete: &Athlete,
        locals: &[JointPose],
        placed: &mut [Option<([f64; 4], V3)>],
    ) -> ([f64; 4], V3) {
        if let Some(done) = placed[at] {
            return done;
        }
        let JointPose {
            translation,
            rotation,
        } = locals[at];
        let value = match athlete.joints[at].parent {
            None => (rotation, translation),
            Some(parent) => {
                let (turn, origin) = place(parent, athlete, locals, placed);
                (
                    quat_mul(turn, rotation),
                    add(origin, rotate_vec(turn, translation)),
                )
            }
        };
        placed[at] = Some(value);
        value
    }
    let mut placed = vec![None; locals.len()];
    (0..locals.len())
        .map(|at| place(at, athlete, locals, &mut placed))
        .collect()
}

/// The athlete, its solver and the files measured.
struct Rig {
    athlete: Athlete,
    solver: BodySolver,
    grips: [GripTable; 2],
    skin: Skin,
    /// The role of the joint each vertex weighs most on; the shoulder
    /// helpers count as their upper arm, the hand helpers as none.
    roles: Vec<Option<BoneRole>>,
    shell: Vec<u8>,
}

impl Rig {
    fn load() -> Result<Self> {
        let root = util::repo_root();
        let bytes = std::fs::read(root.join(ATHLETE))?;
        let shell = std::fs::read(root.join(SHELL))?;
        let athlete = read_athlete(&bytes)?;
        let meshes = GripMeshes::read(&shell, &std::fs::read(root.join(RIGS))?)?;
        let surfaces = GripSurfaces::measure(&athlete, &meshes)?;
        let solver = BodySolver::new(&athlete, surfaces)?;
        let grip = |side| {
            athlete_grip_table(
                &athlete,
                Sport::Rower,
                side,
                solver.hand_frame(side),
                solver.grip_surface(Sport::Rower, side),
            )
        };
        let grips = [grip(Side::Left)?, grip(Side::Right)?];
        let skin = read_skin(&bytes)?;
        let mut joint_roles = vec![None; athlete.joints.len()];
        for role in BoneRole::ALL {
            joint_roles[athlete.joint(role)] = Some(role);
        }
        if let Some(helpers) = athlete.shoulder_halves {
            joint_roles[helpers.left] = Some(BoneRole::LeftUpperArm);
            joint_roles[helpers.right] = Some(BoneRole::RightUpperArm);
        }
        let roles = skin
            .joints
            .iter()
            .zip(&skin.weights)
            .map(|(joints, weights)| {
                let most = (0..4)
                    .max_by(|&a, &b| weights[a].total_cmp(&weights[b]))
                    .unwrap_or(0);
                joint_roles[joints[most]]
            })
            .collect();
        Ok(Self {
            athlete,
            solver,
            grips,
            skin,
            roles,
            shell,
        })
    }

    fn part(&self, name: &str) -> Result<MeshTriangles> {
        Ok(node_triangles(&self.shell, name)?)
    }

    /// A part's vertices, each placed by `place`.
    fn vertices(&self, name: &str, place: impl Fn(V3) -> V3) -> Result<Vec<V3>> {
        Ok(self.part(name)?.positions.into_iter().map(place).collect())
    }
}

/// The athlete posed at one step: its joints, its skin and the rig's pose.
struct Pose {
    rower: RowerRigPose,
    oar_yaw: Option<[f64; 2]>,
    joints: Vec<([f64; 4], V3)>,
    points: Vec<V3>,
}

fn pose(rig: &Rig, step: u32) -> Result<Pose> {
    let at = f64::from(step);
    let stroke = fallback_stroke_pose(Sport::Rower, at / 2000.0 * std::f64::consts::TAU, 30.0);
    let rig_pose = solve_rig_pose(Sport::Rower, &stroke, at * 3.0, false);
    let posed = rig
        .solver
        .pose(&rig_pose, warped_cycle(stroke.warped_phase));
    let SportRigPose::Rower(rower) = rig_pose else {
        return Err("the RowErg's rig pose is not a rower's".into());
    };
    let joints = world(&rig.athlete, &skin_locals(&rig.athlete, &posed, &rig.grips));
    // As Qt draws it: the shapes on the rest mesh, then each vertex blended
    // through its joints.
    let mut shaped = rig.skin.rest.clone();
    for (shape, weight) in rig.skin.shapes.iter().zip(posed.deformation.correctives) {
        for (vertex, delta) in shaped.iter_mut().zip(shape) {
            *vertex = add(*vertex, scale(*delta, weight));
        }
    }
    let binds: Vec<&[f64; 16]> = rig.athlete.joints.iter().map(|j| &j.inverse_bind).collect();
    let points = shaped
        .iter()
        .zip(&rig.skin.joints)
        .zip(&rig.skin.weights)
        .map(|((&vertex, indices), weights)| {
            indices
                .iter()
                .zip(weights)
                .fold([0.0; 3], |sum, (&joint, &weight)| {
                    // The glTF matrix is column-major.
                    let m = binds[joint];
                    let bound = [0, 1, 2].map(|row| {
                        m[row] * vertex[0]
                            + m[row + 4] * vertex[1]
                            + m[row + 8] * vertex[2]
                            + m[row + 12]
                    });
                    let (turn, origin) = joints[joint];
                    add(sum, scale(add(rotate_vec(turn, bound), origin), weight))
                })
        })
        .collect();
    Ok(Pose {
        rower,
        oar_yaw: posed.oar_yaw,
        joints,
        points,
    })
}

/// One row of the table: a measure, its unit and a value per phase.
struct Row {
    measure: &'static str,
    unit: &'static str,
    values: Vec<String>,
}

#[derive(Default)]
struct Table(Vec<Row>);

impl Table {
    fn push(&mut self, measure: &'static str, unit: &'static str, value: String) {
        match self.0.iter_mut().find(|row| row.measure == measure) {
            Some(row) => row.values.push(value),
            None => self.0.push(Row {
                measure,
                unit,
                values: vec![value],
            }),
        }
    }

    fn metres(&mut self, measure: &'static str, value: f64) {
        self.push(measure, "m", format!("{value:.3}"));
    }

    /// Left and right.
    fn pair(&mut self, measure: &'static str, unit: &'static str, [left, right]: [f64; 2]) {
        self.push(measure, unit, format!("{left:.3} / {right:.3}"));
    }

    fn markdown(&self, phases: &[&str]) -> String {
        let mut out = format!("| Measure | {} | Unit |\n", phases.join(" | "));
        out.push_str(&"|---".repeat(phases.len() + 2));
        out.push_str("|\n");
        for row in &self.0 {
            let values = row.values.join(" | ");
            let _ = writeln!(out, "| {} | {values} | {} |", row.measure, row.unit);
        }
        out
    }
}

/// The rows of one phase.
fn measure(rig: &Rig, step: u32, table: &mut Table) -> Result<()> {
    use BoneRole as Bone;
    let p = pose(rig, step)?;
    let skin = |roles: &[Bone]| -> Vec<V3> {
        p.points
            .iter()
            .zip(&rig.roles)
            .filter(|(_, role)| role.is_some_and(|role| roles.contains(&role)))
            .map(|(point, _)| *point)
            .collect()
    };
    let joint = |role| p.joints[rig.athlete.joint(role)].1;

    // The boat sits at the rig's origin, the seat on the frame's carriage
    // position, each oar rig on its pin.
    let boat = |name: &str| rig.vertices(&format!("{BOAT}{name}"), |v| v);
    let carriage = rower_seat_position(&p.rower);
    let seat = rig.vertices(&format!("{SEAT}seat-pad"), |v| add(carriage, v))?;
    let [left_oar, right_oar] = match p.oar_yaw {
        Some(yaws) => oar_rotations_from_yaws(yaws, p.rower.oar_feather),
        None => oar_rotations(p.rower.oar_sweep, p.rower.oar_feather),
    };
    // `clone_position` index 0 is the right pin, 1 the left.
    let oar = |name: &str, side: usize| {
        let (turn, index) = [(left_oar, 1), (right_oar, 0)][side];
        let pin = clone_position("equipment:row:oar-rig", index).map(f64::from);
        rig.vertices(&format!("{OAR}{name}"), |v| add(pin, rotate_vec(turn, v)))
    };

    let hips = joint(Bone::Hips);
    let hip_height = (joint(Bone::LeftUpperLeg)[1] + joint(Bone::RightUpperLeg)[1]) / 2.0;
    let shoulders = [joint(Bone::LeftUpperArm), joint(Bone::RightUpperArm)];
    let knees = [joint(Bone::LeftLowerLeg), joint(Bone::RightLowerLeg)];

    let mut upper = skin(&[
        Bone::Chest,
        Bone::LeftClavicle,
        Bone::RightClavicle,
        Bone::LeftUpperArm,
        Bone::RightUpperArm,
    ]);
    upper.retain(|&v| shoulders.iter().any(|&s| distance(v, s) <= 0.10));
    table.metres("shoulder breadth, skin", extent(&upper, 0));
    let mut seat_band = skin(&[Bone::Hips, Bone::LeftUpperLeg, Bone::RightUpperLeg]);
    seat_band.retain(|v| (v[1] - hip_height).abs() <= 0.05);
    table.metres("hip breadth, skin", extent(&seat_band, 0));

    let gunwales = boat("gunwales")?;
    let seat_top = top(&seat);
    table.metres(
        "cockpit opening at the hips",
        at_station(&gunwales, hips[2], inner_width),
    );
    let inner = [
        at_station(&gunwales, hips[2], |q| range(&halves(q)[0], 0).1),
        at_station(&gunwales, hips[2], |q| range(&halves(q)[1], 0).0),
    ];
    let (leftmost, rightmost) = range(&seat_band, 0);
    table.pair(
        "hip skin to gunwale, left / right (negative: over the edge)",
        "m",
        [leftmost - inner[0], inner[1] - rightmost],
    );
    table.metres(
        "gunwale top above the seat",
        at_station(&gunwales, hips[2], top) - seat_top,
    );
    let hull = boat("hull")?;
    table.metres("freeboard at the cockpit", top(&hull));
    table.metres(
        "cockpit beam at the hips",
        at_station(&hull, hips[2], |q| extent(q, 0)),
    );
    table.metres("hull length", extent(&hull, 2));
    table.metres("seat width", extent(&seat, 0));
    table.metres("seat top above the water", seat_top);
    let (across, along) = (range(&seat, 0), range(&seat, 2));
    let lowest = p
        .points
        .iter()
        .filter(|v| (across.0..=across.1).contains(&v[0]) && (along.0..=along.1).contains(&v[2]))
        .fold(f64::INFINITY, |least, v| least.min(v[1]));
    table.metres(
        "hips bone to the lowest skin over the seat pad",
        hips[1] - lowest,
    );
    let cups = boat("heel-cups")?;
    table.metres("seat top above the heel cups", seat_top - range(&cups, 1).0);
    let [rail_left, rail_right] = halves(&boat("slide-rails")?);
    table.metres(
        "slide rail spacing, centres",
        centroid(&rail_right)[0] - centroid(&rail_left)[0],
    );
    table.metres("stretcher width", extent(&boat("foot-stretcher")?, 0));
    let feet = [skin(&[Bone::LeftFoot]), skin(&[Bone::RightFoot])];
    table.metres("feet breadth, skin", extent(&feet.concat(), 0));
    let cups = halves(&cups);
    table.pair(
        "heel cup centre to the nearest foot skin, left / right",
        "m",
        [0, 1].map(|side| {
            let centre = centroid(&cups[side]);
            feet[side]
                .iter()
                .map(|&v| distance(v, centre))
                .fold(f64::INFINITY, f64::min)
        }),
    );

    let legs = skin(&[
        Bone::LeftUpperLeg,
        Bone::RightUpperLeg,
        Bone::LeftLowerLeg,
        Bone::RightLowerLeg,
    ]);
    table.metres("knee spread, joints", (knees[0][0] - knees[1][0]).abs());
    table.metres(
        "knee skin top above the gunwale",
        top(&legs) - top(&gunwales),
    );
    let obstacles: Vec<MeshTriangles> = LEG_OBSTACLES
        .iter()
        .map(|name| rig.part(&format!("{BOAT}{name}")))
        .collect::<Result<_>>()?;
    let (clearance, part) = nearest(&legs, &obstacles);
    table.push(
        "leg skin to the nearest boat surface",
        "m",
        format!("{clearance:.3} ({})", LEG_OBSTACLES[part]),
    );
    let grips: Vec<MeshTriangles> = [0, 1]
        .map(|side| {
            Ok(MeshTriangles {
                positions: oar("grip", side)?,
                triangles: rig.part(&format!("{OAR}grip"))?.triangles,
            })
        })
        .into_iter()
        .collect::<Result<_>>()?;
    table.metres("leg skin to the oar grips", nearest(&legs, &grips).0);

    let locks = halves(&boat("oarlocks")?).map(|half| centroid(&half));
    let lock_height = f64::midpoint(locks[0][1], locks[1][1]);
    table.metres("oarlock span", locks[1][0] - locks[0][0]);
    table.metres("oarlock height above the seat", lock_height - seat_top);
    table.metres("oarlock height above the water", lock_height);
    let mut reach = [0.0; 2];
    let mut share = [0.0; 2];
    for (side, (hand, upper_arm, forearm, wrist)) in [
        (
            Side::Left,
            Bone::LeftUpperArm,
            Bone::LeftForearm,
            Bone::LeftHand,
        ),
        (
            Side::Right,
            Bone::RightUpperArm,
            Bone::RightForearm,
            Bone::RightHand,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let grip = oar("grip", side)?;
        let centre = [0, 1, 2].map(|axis| {
            let (lo, hi) = range(&grip, axis);
            f64::midpoint(lo, hi)
        });
        let (turn, at) = p.joints[rig.athlete.joint(wrist)];
        let palm = add(
            at,
            rotate_vec(turn, rig.athlete.hands.get(hand).palm_contact),
        );
        let arm = distance(joint(forearm), joint(upper_arm))
            + distance(at, joint(forearm))
            + distance(palm, at);
        reach[side] = distance(centre, joint(upper_arm));
        share[side] = reach[side] / arm;
    }
    table.pair("shoulder to grip, left / right", "m", reach);
    table.pair("shoulder to grip over arm length, left / right", "", share);
    let ends = [
        centroid(&oar("handle-cap", 0)?),
        centroid(&oar("handle-cap", 1)?),
    ];
    table.metres(
        "handle overlap (positive: the handles cross)",
        ends[0][0] - ends[1][0],
    );
    table.metres(
        "handle height above the seat",
        f64::midpoint(ends[0][1], ends[1][1]) - seat_top,
    );
    table.metres("skin top above the seat", top(&p.points) - seat_top);
    table.push(
        "stature over hull length",
        "",
        format!("{:.3}", extent(&rig.skin.rest, 1) / extent(&hull, 2)),
    );
    Ok(())
}

pub fn run(args: &[String]) -> Result<ExitCode> {
    if !args.is_empty() {
        return Err("hero-fit takes no arguments".into());
    }
    let rig = Rig::load()?;
    let mut table = Table::default();
    for (_, step) in PHASES {
        measure(&rig, step, &mut table)?;
    }
    print!("{}", table.markdown(&PHASES.map(|(name, _)| name)));
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Two sections of a symmetric rail pair, 0.40 m and 0.44 m apart inside,
    // at z = 0 and z = 0.1.
    const RAILS: [V3; 8] = [
        [-0.20, 0.0, 0.0],
        [-0.25, 0.0, 0.0],
        [0.20, 0.0, 0.0],
        [0.25, 0.0, 0.0],
        [-0.22, 0.0, 0.1],
        [-0.27, 0.0, 0.1],
        [0.22, 0.0, 0.1],
        [0.27, 0.0, 0.1],
    ];

    #[test]
    fn a_section_value_is_interpolated_between_stations() {
        // Halfway between the stations the width is halfway: 0.42.
        assert!((at_station(&RAILS, 0.05, inner_width) - 0.42).abs() < 1e-12);
        assert!((at_station(&RAILS, 0.0, inner_width) - 0.40).abs() < 1e-12);
        assert!(at_station(&RAILS, 0.2, inner_width).is_nan());
        // A one-sided section between them has no width and is skipped.
        let mut points = RAILS.to_vec();
        points.push([0.3, 0.0, 0.05]);
        assert!((at_station(&points, 0.05, inner_width) - 0.42).abs() < 1e-12);
    }

    #[test]
    fn a_distance_is_to_the_nearest_face_edge_or_corner() {
        let triangle = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        // Over the face, 0.5 up.
        assert!((triangle_distance([0.25, 0.25, 0.5], triangle) - 0.5).abs() < 1e-12);
        // Beside the edge on y = 0, and beyond the corner at the origin (a
        // 3-4-5 triangle).
        assert!((triangle_distance([0.5, -2.0, 0.0], triangle) - 2.0).abs() < 1e-12);
        assert!((triangle_distance([-3.0, -4.0, 0.0], triangle) - 5.0).abs() < 1e-12);
        // Beyond the long edge from (1, 0) to (0, 1): (1, 1) is √2/2 from it.
        let half_root_two = std::f64::consts::SQRT_2 / 2.0;
        assert!((triangle_distance([1.0, 1.0, 0.0], triangle) - half_root_two).abs() < 1e-12);
    }

    #[test]
    fn the_nearest_triangle_is_found_however_far_it_is() {
        // One triangle in the plane z = 2, over the point at the origin.
        let mesh = MeshTriangles {
            positions: vec![[-1.0, -1.0, 2.0], [1.0, -1.0, 2.0], [0.0, 1.0, 2.0]],
            triangles: vec![[0, 1, 2]],
        };
        let (found, part) = nearest(&[[0.0, 0.0, 0.0]], std::slice::from_ref(&mesh));
        assert!((found - 2.0).abs() < 1e-12 && part == 0, "{found}");
    }

    #[test]
    fn a_measure_is_one_row_with_a_column_a_phase() {
        let mut table = Table::default();
        table.metres("seat width", 0.304);
        table.metres("seat width", 0.305);
        assert_eq!(
            table.markdown(&["catch", "finish"]),
            "| Measure | catch | finish | Unit |\n|---|---|---|---|\n\
             | seat width | 0.304 | 0.305 | m |\n"
        );
    }
}
