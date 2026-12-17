// SPDX-License-Identifier: GPL-3.0-or-later
//! Measures the athlete against the single scull (`cargo xtask hero-fit`).
//!
//! `docs/hero-fit.md` gives the frame, the phases, the bounds and the exit
//! status.

#![expect(
    clippy::many_single_char_names,
    reason = "the vector arithmetic uses the names of the formulas"
)]

use std::collections::HashMap;
use std::fmt::Write as _;
use std::process::ExitCode;

use rowplay_core::models::Sport;
use rowplay_core::replay::rig_pose::{
    ROW_SEAT_CATCH, ROW_SEAT_TRAVEL, RowerRigPose, SportRigPose, solve_rig_pose,
};
use rowplay_core::replay::row_equipment::{OARLOCK, SCULL_COLLAR_INSET, oarlock};
use rowplay_core::replay::stroke_model::fallback_stroke_pose;
use rowplay_viewmodel::replay::anchors::ROW_SEAT_CARRIAGE;
use rowplay_viewmodel::replay::athlete::{Athlete, BoneRole, Side, read_athlete};
use rowplay_viewmodel::replay::body::{BodySolver, JointPose, skin_locals};
use rowplay_viewmodel::replay::equipment::{
    BLADE_OFFSET, oar_rotations_from_yaws, quat_mul, rower_seat_position,
};
use rowplay_viewmodel::replay::glb::{MeshTriangles, node_triangles};
use rowplay_viewmodel::replay::grip::{GripTable, athlete_grip_table, warped_cycle};
use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};
use rowplay_viewmodel::replay::rowing_shell::HullSections;

use crate::util::{self, Result};
use glam::{DMat4, DQuat, DVec3};
use strum::VariantArray as _;

type V3 = DVec3;

const ATHLETE: &str = "assets/replay/authored/rowplay-athlete.glb";
const SHELL: &str = "assets/replay/authored/rowing-shell.glb";
const POLE: &str = "assets/replay/authored/ski-pole.glb";
const BIKE: &str = "assets/replay/authored/bike.glb";

/// The phases of the RowErg: a name and a step of the 2000-step cycle. The
/// cycle has 30 strokes per minute and 3 m per step.
const PHASES: [(&str, u32); 4] = [
    ("catch", 0),
    ("mid-drive", 380),
    ("finish", 760),
    ("half slide", 1380),
];

const BOAT: &str = "row:boat:";
const SEAT: &str = "row:seat:";
/// The groups of the two oars, `[left, right]`.
const OARS: [&str; 2] = ["row:oar-left:", "row:oar-right:"];
/// The parts of the blade group, from the origin of that group.
const BLADE: &str = "row:blade-right:";
/// The parts of the boat that a leg or a foot can touch.
const LEG_OBSTACLES: [&str; 9] = [
    "gunwales",
    "cockpit-tub",
    "riggers",
    "deck",
    "seat-deck",
    "stretcher-hardware",
    "foot-stretcher",
    "heel-cups",
    "slide-rails",
];
/// The closed solids of [`LEG_OBSTACLES`]. The sweep makes sure that the
/// legs and feet stay out of them, and names the open parts as skipped. A
/// part in this list that is not closed is an error.
const CLOSED_OBSTACLES: [&str; 6] = [
    "gunwales",
    "riggers",
    "stretcher-hardware",
    "foot-stretcher",
    "heel-cups",
    "slide-rails",
];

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

/// Returns the breadth across x where `mesh` crosses the plane at height
/// `y`. Returns NaN if no edge crosses the plane.
fn breadth_at_height(mesh: &MeshTriangles, y: f64) -> f64 {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for tri in &mesh.triangles {
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let (p, q) = (
                mesh.positions[tri[a] as usize],
                mesh.positions[tri[b] as usize],
            );
            if (p[1] - y) * (q[1] - y) <= 0.0 && p[1] != q[1] {
                let x = p[0] + (q[0] - p[0]) * (y - p[1]) / (q[1] - p[1]);
                lo = lo.min(x);
                hi = hi.max(x);
            }
        }
    }
    if lo <= hi { hi - lo } else { f64::NAN }
}

/// Returns the volume that a skin with an open top encloses below the plane
/// at height `h`, from the divergence theorem with the field (0, y − h, 0).
/// The flux through the plane is zero, thus only the skin below it counts.
/// The absolute value makes the result independent of the winding.
fn volume_below(mesh: &MeshTriangles, h: f64) -> f64 {
    let mut flux = 0.0;
    for tri in &mesh.triangles {
        let corners = tri.map(|i| mesh.positions[i as usize]);
        let mut clipped = Vec::with_capacity(4);
        for k in 0..3 {
            let (p, q) = (corners[k], corners[(k + 1) % 3]);
            if p[1] <= h {
                clipped.push(p);
            }
            if (p[1] - h) * (q[1] - h) < 0.0 {
                let t = (h - p[1]) / (q[1] - p[1]);
                clipped.push(p + (q - p) * t);
            }
        }
        for k in 1..clipped.len().saturating_sub(1) {
            let (a, b, c) = (clipped[0], clipped[k], clipped[k + 1]);
            let normal_y = (b - a).cross(c - a)[1] / 2.0;
            flux += normal_y * ((a[1] + b[1] + c[1]) / 3.0 - h);
        }
    }
    flux.abs()
}

fn top(points: &[V3]) -> f64 {
    range(points, 1).1
}

fn centroid(points: &[V3]) -> V3 {
    let sum = points.iter().fold(DVec3::ZERO, |sum, p| sum + *p);
    sum * (1.0 / points.len() as f64)
}

/// Returns the left (−x) and right (+x) halves of a symmetric part.
fn halves(points: &[V3]) -> [Vec<V3>; 2] {
    [-1.0, 1.0].map(|side: f64| {
        points
            .iter()
            .filter(|p| p[0] * side > 0.0)
            .copied()
            .collect()
    })
}

/// Returns the inner width of a rail-pair section, or NaN if a rail is missing.
fn inner_width(section: &[V3]) -> f64 {
    let [left, right] = halves(section);
    if left.is_empty() || right.is_empty() {
        f64::NAN
    } else {
        range(&right, 0).0 - range(&left, 0).1
    }
}

/// Returns `value` of the cross-section of a lofted part at station `z`,
/// interpolated between sections (vertices grouped by z in 2 mm steps). It
/// ignores a section where `value` is not finite. Returns NaN off the part.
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
        .array_windows()
        .find(|[a, b]| (a.0..=b.0).contains(&z))
        .map_or(f64::NAN, |&[(z0, v0), (z1, v1)]| {
            v0 + (v1 - v0) * (z - z0) / (z1 - z0)
        })
}

/// Returns the distance from `p` to the nearest point of the triangle `abc`
/// (Ericson, Real-Time Collision Detection, 5.1.5).
fn triangle_distance(p: V3, [a, b, c]: [V3; 3]) -> f64 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return p.distance(a);
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return p.distance(b);
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return p.distance(c);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return p.distance(a + (ab * (d1 / (d1 - d3))));
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return p.distance(a + (ac * (d2 / (d2 - d6))));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        let along = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return p.distance(b + (c - b) * along);
    }
    let denominator = va + vb + vc;
    let face = (a + (ab * (vb / denominator))) + (ac * (vc / denominator));
    p.distance(face)
}

/// Returns the least distance from `points` to the triangles of `meshes`,
/// and the index of the nearest mesh.
fn nearest(points: &[V3], meshes: &[MeshTriangles]) -> (f64, usize) {
    // The search near the points is quick. A distance of `NEAR` or less is
    // the least, because each skipped triangle is farther away.
    const NEAR: f64 = 0.3;
    let near = nearest_within(points, meshes, NEAR);
    if near.0 <= NEAR {
        near
    } else {
        nearest_within(points, meshes, f64::INFINITY)
    }
}

/// Does the search of [`nearest`] in the triangles that touch the box of the
/// points, made larger by `margin`.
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
                // The triangle is not nearer than its box.
                let outside = DVec3::from_array(
                    [0, 1, 2].map(|k| (bounds[k].0 - p[k]).max(p[k] - bounds[k].1).max(0.0)),
                );
                if outside.dot(outside) < best.0 * best.0 {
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

/// Returns true if each edge of `mesh` is on exactly 2 triangles, with the
/// vertices welded by position.
fn is_closed(mesh: &MeshTriangles) -> bool {
    const WELD: f64 = 1e-6;
    let key = |i: u32| {
        mesh.positions[i as usize]
            .to_array()
            .map(|c| (c / WELD).round() as i64)
    };
    let mut edges: HashMap<([i64; 3], [i64; 3]), u32> = HashMap::new();
    for corners in &mesh.triangles {
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let (a, b) = (key(corners[a]), key(corners[b]));
            *edges
                .entry(if a < b { (a, b) } else { (b, a) })
                .or_default() += 1;
        }
    }
    !edges.is_empty() && edges.values().all(|&count| count == 2)
}

/// Returns true if the plan of `p` is on the inner side of the
/// counter-clockwise plan edge `u` → `v`, or on the edge if it is a top-left
/// edge (toward +z, or along x toward −x). Thus exactly one of the 2
/// triangles that share an edge covers it.
fn covers_side(u: V3, v: V3, p: V3) -> bool {
    let (dx, dz) = (v[0] - u[0], v[2] - u[2]);
    let side = dx * (p[2] - u[2]) - dz * (p[0] - u[0]);
    side > 0.0 || (side == 0.0 && (dz > 0.0 || (dz == 0.0 && dx < 0.0)))
}

/// The connected pieces of a closed part, each a [`Solid`]. A point is in
/// the part if it is in one piece or more. Thus pieces that overlap, such as
/// a rail and its stand, make a union.
struct Solids(Vec<Solid>);

impl Solids {
    /// Returns `None` if a piece is not closed.
    fn new(mesh: &MeshTriangles) -> Option<Self> {
        const WELD: f64 = 1e-6;
        let key = |i: u32| {
            mesh.positions[i as usize]
                .to_array()
                .map(|c| (c / WELD).round() as i64)
        };
        // Triangles that share a welded vertex are in the same piece.
        let mut parent: Vec<usize> = (0..mesh.triangles.len()).collect();
        fn root(parent: &mut [usize], mut i: usize) -> usize {
            while parent[i] != i {
                parent[i] = parent[parent[i]];
                i = parent[i];
            }
            i
        }
        let mut first: HashMap<[i64; 3], usize> = HashMap::new();
        for (index, corners) in mesh.triangles.iter().enumerate() {
            for &corner in corners {
                let other = *first.entry(key(corner)).or_insert(index);
                let (a, b) = (root(&mut parent, index), root(&mut parent, other));
                parent[a] = b;
            }
        }
        let mut pieces: HashMap<usize, Vec<[u32; 3]>> = HashMap::new();
        for (index, corners) in mesh.triangles.iter().enumerate() {
            pieces
                .entry(root(&mut parent, index))
                .or_default()
                .push(*corners);
        }
        let mut solids = Vec::new();
        for triangles in pieces.into_values() {
            let piece = MeshTriangles {
                positions: mesh.positions.clone(),
                triangles,
            };
            if !is_closed(&piece) {
                return None;
            }
            solids.push(Solid::new(piece));
        }
        (!solids.is_empty()).then_some(Self(solids))
    }

    fn contains(&self, p: V3) -> bool {
        self.0.iter().any(|solid| solid.contains(p))
    }
}

/// A closed part. `cells` maps each square plan cell of side `CELL` to the
/// triangles above and below it, which makes the point test fast.
struct Solid {
    mesh: MeshTriangles,
    bounds: [(f64, f64); 3],
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl Solid {
    const CELL: f64 = 0.01;

    fn cell(x: f64, z: f64) -> (i64, i64) {
        (
            (x / Self::CELL).floor() as i64,
            (z / Self::CELL).floor() as i64,
        )
    }

    fn new(mesh: MeshTriangles) -> Self {
        let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (index, corners) in mesh.triangles.iter().enumerate() {
            let triangle = corners.map(|i| mesh.positions[i as usize]);
            let (x, z) = (range(&triangle, 0), range(&triangle, 2));
            let (lo, hi) = (Self::cell(x.0, z.0), Self::cell(x.1, z.1));
            for i in lo.0..=hi.0 {
                for k in lo.1..=hi.1 {
                    cells.entry((i, k)).or_default().push(index);
                }
            }
        }
        let bounds = [0, 1, 2].map(|axis| range(&mesh.positions, axis));
        Self {
            mesh,
            bounds,
            cells,
        }
    }

    /// Returns true if the vertical ray up from `p` crosses an odd number
    /// of triangles. [`covers_side`] counts a shared edge one time.
    fn contains(&self, p: V3) -> bool {
        if !(0..3).all(|k| (self.bounds[k].0..=self.bounds[k].1).contains(&p[k])) {
            return false;
        }
        let Some(candidates) = self.cells.get(&Self::cell(p[0], p[2])) else {
            return false;
        };
        let crossings = candidates
            .iter()
            .filter(|&&index| {
                let [a, mut b, mut c] =
                    self.mesh.triangles[index].map(|i| self.mesh.positions[i as usize]);
                let mut det = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
                if det.abs() < 1e-15 {
                    return false;
                }
                if det < 0.0 {
                    std::mem::swap(&mut b, &mut c);
                    det = -det;
                }
                if ![(a, b), (b, c), (c, a)]
                    .iter()
                    .all(|&(u, v)| covers_side(u, v, p))
                {
                    return false;
                }
                let (x0, z0) = (b[0] - a[0], b[2] - a[2]);
                let (x1, z1) = (c[0] - a[0], c[2] - a[2]);
                let (xp, zp) = (p[0] - a[0], p[2] - a[2]);
                let s = (xp * z1 - x1 * zp) / det;
                let t = (x0 * zp - xp * z0) / det;
                a[1] + s * (b[1] - a[1]) + t * (c[1] - a[1]) > p[1]
            })
            .count();
        crossings % 2 == 1
    }
}

/// Returns the height of the highest floor face of `mesh` under `p` that is
/// not more than 5 cm above `p`, or `None`. A floor face has a normal less
/// than 60° from vertical, up or down, and its plan contains `p`.
fn surface_under(p: V3, mesh: &MeshTriangles) -> Option<f64> {
    let mut best: Option<f64> = None;
    for corners in &mesh.triangles {
        let [a, b, c] = corners.map(|i| mesh.positions[i as usize]);
        let normal = (b - a).cross(c - a);
        let length = normal.dot(normal).sqrt();
        if length == 0.0 || normal[1].abs() < 0.5 * length {
            continue;
        }
        // Barycentric coordinates in plan (x, z).
        let (x0, z0) = (b[0] - a[0], b[2] - a[2]);
        let (x1, z1) = (c[0] - a[0], c[2] - a[2]);
        let (xp, zp) = (p[0] - a[0], p[2] - a[2]);
        let det = x0 * z1 - x1 * z0;
        let s = (xp * z1 - x1 * zp) / det;
        let t = (x0 * zp - xp * z0) / det;
        if s < 0.0 || t < 0.0 || s + t > 1.0 {
            continue;
        }
        let y = a[1] + s * (b[1] - a[1]) + t * (c[1] - a[1]);
        if y <= p[1] + 0.05 && best.is_none_or(|best| y > best) {
            best = Some(y);
        }
    }
    best
}

/// Returns the broad face of a closed slab on the side of the feet: its
/// outward unit normal and its offset `n · v`. It is the plane with the
/// largest area among those that point up and toward the bow.
fn face_toward_feet(mesh: &MeshTriangles) -> (V3, f64) {
    let mut planes: HashMap<[i64; 3], (f64, V3)> = HashMap::new();
    for corners in &mesh.triangles {
        let [a, b, c] = corners.map(|i| mesh.positions[i as usize]);
        let normal = (b - a).cross(c - a);
        let area = normal.dot(normal).sqrt() / 2.0;
        if area == 0.0 {
            continue;
        }
        let unit = normal * (0.5 / area);
        if unit[1] <= 0.0 || unit[2] >= 0.0 {
            continue;
        }
        let key = unit.to_array().map(|c| (c * 1e3).round() as i64);
        let entry = planes.entry(key).or_insert((0.0, DVec3::ZERO));
        entry.0 += area;
        entry.1 += unit * area;
    }
    let (_, sum) = planes
        .into_values()
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or((0.0, DVec3::splat(f64::NAN)));
    let normal = sum.normalize();
    let offset = mesh
        .positions
        .iter()
        .map(|&v| normal.dot(v))
        .fold(f64::NEG_INFINITY, f64::max);
    (normal, offset)
}

/// The face of the footboard on the side of the feet, and its outline.
struct Board {
    normal: V3,
    offset: f64,
    up: V3,
    across: (f64, f64),
    along: (f64, f64),
}

impl Board {
    fn new(mesh: &MeshTriangles) -> Self {
        let (normal, offset) = face_toward_feet(mesh);
        let up = DVec3::X.cross(normal);
        let along =
            mesh.positions
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| {
                    let u = up.dot(v);
                    (lo.min(u), hi.max(u))
                });
        Self {
            normal,
            offset,
            up,
            across: range(&mesh.positions, 0),
            along,
        }
    }

    /// Returns the least distance from the face of the `points` in the
    /// outline of the board. A negative value is a point in the board.
    fn gap(&self, points: &[V3]) -> f64 {
        points
            .iter()
            .filter(|v| {
                (self.across.0..=self.across.1).contains(&v[0])
                    && (self.along.0..=self.along.1).contains(&self.up.dot(**v))
            })
            .map(|&v| self.normal.dot(v) - self.offset)
            .fold(f64::INFINITY, f64::min)
    }

    /// Returns the angle of the face from horizontal, in degrees.
    fn angle(&self) -> f64 {
        self.normal[1].clamp(-1.0, 1.0).acos().to_degrees()
    }
}

/// Returns the least height of `points` above the floor below them. A
/// negative value is a point in the floor.
fn floor_gap(points: &[V3], floor: &MeshTriangles) -> f64 {
    points
        .iter()
        .filter_map(|&v| surface_under(v, floor).map(|y| v[1] - y))
        .fold(f64::INFINITY, f64::min)
}

/// The skin from the GLB, with its primitives in sequence.
struct Skin {
    rest: Vec<V3>,
    joints: Vec<[usize; 4]>,
    weights: Vec<[f64; 4]>,
    /// The delta of each corrective shape for each vertex.
    shapes: Vec<Vec<V3>>,
    triangles: Vec<[u32; 3]>,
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
        triangles: Vec::new(),
    };
    for primitive in mesh.primitives() {
        let reader = primitive.reader(|_| Some(blob));
        let offset = skin.rest.len();
        skin.rest.extend(
            reader
                .read_positions()
                .ok_or("a primitive has no positions")?
                .map(|p| DVec3::from_array(p.map(f64::from))),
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
        let first = u32::try_from(offset)?;
        let indices: Vec<u32> = reader
            .read_indices()
            .ok_or("a primitive has no indices")?
            .into_u32()
            .map(|index| first + index)
            .collect();
        skin.triangles
            .extend(indices.as_chunks::<3>().0.iter().copied());
        for (shape, (deltas, _, _)) in reader.read_morph_targets().enumerate() {
            if skin.shapes.len() <= shape {
                skin.shapes.push(vec![DVec3::ZERO; offset]);
            }
            skin.shapes[shape].extend(
                deltas
                    .ok_or("a shape has no positions")?
                    .map(|d| DVec3::from_array(d.map(f64::from))),
            );
        }
    }
    Ok(skin)
}

/// Returns the rotation and the position of each joint in the rig frame.
fn world(athlete: &Athlete, locals: &[JointPose]) -> Vec<(DQuat, V3)> {
    fn place(
        at: usize,
        athlete: &Athlete,
        locals: &[JointPose],
        placed: &mut [Option<(DQuat, V3)>],
    ) -> (DQuat, V3) {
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
                (quat_mul(turn, rotation), (origin + (turn * translation)))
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

struct Rig {
    athlete: Athlete,
    solver: BodySolver,
    grips: [GripTable; 2],
    skin: Skin,
    /// For each vertex, the role of the joint with the largest weight. A
    /// shoulder helper counts as its upper arm. A hand helper has no role.
    roles: Vec<Option<BoneRole>>,
    shell: Vec<u8>,
    /// The section law of the hull in the cockpit.
    sections: HullSections,
}

impl Rig {
    fn load() -> Result<Self> {
        let root = util::repo_root();
        let bytes = std::fs::read(root.join(ATHLETE))?;
        let shell = std::fs::read(root.join(SHELL))?;
        let athlete = read_athlete(&bytes)?;
        let meshes = GripMeshes::read(
            &shell,
            &std::fs::read(root.join(POLE))?,
            &std::fs::read(root.join(BIKE))?,
            &bytes,
        )?;
        // The fit reads the RowErg only, thus a SkiErg thumb without a wrap
        // does not stop it.
        let (surfaces, ski_thumb_wraps) =
            GripSurfaces::measure_ski_thumb_wraps_apart(&athlete, &meshes)?;
        if let Err(error) = ski_thumb_wraps {
            eprintln!("warning: {error}; the RowErg fit does not use the SkiErg thumb");
        }
        let solver = BodySolver::new(&athlete, surfaces)?;
        let grip = |side| {
            athlete_grip_table(
                &athlete,
                Sport::Rower,
                side,
                solver.hand_frame(side),
                solver.measured_grip(Sport::Rower, side),
            )
        };
        let grips = [grip(Side::Left)?, grip(Side::Right)?];
        let skin = read_skin(&bytes)?;
        let sections = HullSections::read(&shell)?;
        let mut joint_roles = vec![None; athlete.joints.len()];
        for &role in BoneRole::VARIANTS {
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
            sections,
        })
    }

    fn part(&self, name: &str) -> Result<MeshTriangles> {
        Ok(node_triangles(&self.shell, name)?)
    }

    /// Returns the skin triangles of a joint and the joints below it.
    fn limb(&self, role: BoneRole) -> Vec<[u32; 3]> {
        let top = self.athlete.joint(role);
        let below: Vec<bool> = (0..self.athlete.joints.len())
            .map(|joint| {
                std::iter::successors(Some(joint), |&at| self.athlete.joints[at].parent)
                    .any(|at| at == top)
            })
            .collect();
        let held = |vertex: u32| {
            let vertex = vertex as usize;
            let weight: f64 = self.skin.joints[vertex]
                .iter()
                .zip(&self.skin.weights[vertex])
                .filter(|(joint, _)| below[**joint])
                .map(|(_, weight)| weight)
                .sum();
            weight > 0.5
        };
        self.skin
            .triangles
            .iter()
            .filter(|corners| corners.iter().all(|&vertex| held(vertex)))
            .copied()
            .collect()
    }

    fn vertices(&self, name: &str, place: impl Fn(V3) -> V3) -> Result<Vec<V3>> {
        Ok(self.part(name)?.positions.into_iter().map(place).collect())
    }
}

struct Pose {
    rower: RowerRigPose,
    oar_yaw: Option<[f64; 2]>,
    oar_roll: Option<[f64; 2]>,
    joints: Vec<(DQuat, V3)>,
    points: Vec<V3>,
}

impl Pose {
    /// The solved rotation of each oar.
    fn oars(&self) -> Result<[DQuat; 2]> {
        match (self.oar_yaw, self.oar_roll) {
            (Some(yaws), Some(rolls)) => Ok(oar_rotations_from_yaws(yaws, rolls)),
            _ => Err("the RowErg pose has no oars".into()),
        }
    }
}

fn pose(rig: &Rig, step: u32) -> Result<Pose> {
    pose_with(rig, step, None)
}

/// Does the work of [`pose`], but skins only the vertices that `keep` marks.
/// The other vertices are at the origin.
fn pose_with(rig: &Rig, step: u32, keep: Option<&[bool]>) -> Result<Pose> {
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
    // Apply the shapes to the rest mesh, then blend each vertex through its
    // joints, as Qt does.
    let mut shaped = rig.skin.rest.clone();
    for (shape, weight) in rig.skin.shapes.iter().zip(posed.deformation.correctives) {
        for (vertex, delta) in shaped.iter_mut().zip(shape) {
            *vertex += *delta * weight;
        }
    }
    let binds: Vec<DMat4> = rig.athlete.joints.iter().map(|j| j.inverse_bind).collect();
    let points = shaped
        .iter()
        .zip(&rig.skin.joints)
        .zip(&rig.skin.weights)
        .enumerate()
        .map(|(index, ((&vertex, indices), weights))| {
            if keep.is_some_and(|keep| !keep[index]) {
                return DVec3::ZERO;
            }
            indices
                .iter()
                .zip(weights)
                .fold(DVec3::ZERO, |sum, (&joint, &weight)| {
                    let bound = binds[joint].transform_point3(vertex);
                    let (turn, origin) = joints[joint];
                    sum + ((turn * bound) + origin) * weight
                })
        })
        .collect();
    Ok(Pose {
        rower,
        oar_yaw: posed.oar_yaw,
        oar_roll: posed.oar_roll,
        joints,
        points,
    })
}

/// The storage tolerance in metres. A GLB stores f32 positions and a measure
/// adds some of them. Thus a value exactly on a published limit, such as the
/// 1.60 m span, can be some micrometres past it.
const STORAGE: f64 = 1e-5;

/// The phases at which a bound applies, as an index into [`PHASES`].
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phases {
    All,
    Only(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Bound {
    /// A range with its source. Each side can be open.
    Range {
        lo: Option<f64>,
        hi: Option<f64>,
        at: Phases,
        source: &'static str,
    },
    /// Skin on a surface. The value is 0 or more at each phase, and
    /// `within` or less at phase `at`.
    Contact {
        at: usize,
        within: f64,
        source: &'static str,
    },
    /// No source exists. The table shows the row without a limit.
    Unbounded(&'static str),
    /// A published range that the boat does not agree with. The verdict is
    /// "mismatch" outside the range, and the row does not fail. The source
    /// names the issue that tracks it.
    Mismatch {
        lo: f64,
        hi: f64,
        source: &'static str,
    },
}

use Bound::{Contact, Mismatch, Range, Unbounded};

const fn between(lo: f64, hi: f64, source: &'static str) -> Bound {
    Range {
        lo: Some(lo),
        hi: Some(hi),
        at: Phases::All,
        source,
    }
}

const fn at_least(lo: f64, source: &'static str) -> Bound {
    Range {
        lo: Some(lo),
        hi: None,
        at: Phases::All,
        source,
    }
}

const fn at_most(hi: f64, source: &'static str) -> Bound {
    Range {
        lo: None,
        hi: Some(hi),
        at: Phases::All,
        source,
    }
}

impl Bound {
    fn fails(&self, phase: usize, value: f64) -> bool {
        match *self {
            Unbounded(_) | Mismatch { .. } => false,
            Range { lo, hi, at, .. } => {
                let held = match at {
                    Phases::All => true,
                    Phases::Only(only) => only == phase,
                };
                held && (!value.is_finite()
                    || lo.is_some_and(|lo| value < lo - STORAGE)
                    || hi.is_some_and(|hi| value > hi + STORAGE))
            }
            Contact { at, within, .. } => {
                !value.is_finite() || value < -STORAGE || (phase == at && value > within + STORAGE)
            }
        }
    }

    fn text(&self) -> String {
        match *self {
            Unbounded(_) => "none".to_owned(),
            Mismatch { lo, hi, .. } if lo == hi => format!("{lo}, recorded"),
            Mismatch { lo, hi, .. } if hi.is_infinite() => format!("≥ {lo}, recorded"),
            Mismatch { lo, hi, .. } => format!("{lo}–{hi}, recorded"),
            Contact { at, within, .. } => format!("≥ 0; ≤ {within} at the {}", PHASES[at].0),
            Range { lo, hi, at, .. } => {
                let range = match (lo, hi) {
                    (Some(lo), Some(hi)) => format!("{lo}–{hi}"),
                    (Some(lo), None) => format!("≥ {lo}"),
                    (None, Some(hi)) => format!("≤ {hi}"),
                    (None, None) => "any".to_owned(),
                };
                match at {
                    Phases::All => range,
                    Phases::Only(phase) => format!("{range} at the {}", PHASES[phase].0),
                }
            }
        }
    }

    fn source(&self) -> &'static str {
        match *self {
            Unbounded(why) => why,
            Range { source, .. } | Contact { source, .. } | Mismatch { source, .. } => source,
        }
    }

    /// Returns true if `value` is outside the range of a `Mismatch`.
    fn misses(&self, value: f64) -> bool {
        match *self {
            Mismatch { lo, hi, .. } => {
                !value.is_finite() || value < lo - STORAGE || value > hi + STORAGE
            }
            _ => false,
        }
    }
}

/// One row of the table. Each phase has one value or a left / right pair.
struct Row {
    measure: &'static str,
    unit: &'static str,
    bound: Bound,
    values: Vec<Vec<f64>>,
    notes: Vec<String>,
    /// True for a whole-stroke row, which has one value and its own section.
    over_stroke: bool,
}

impl Row {
    fn failures(&self) -> Vec<usize> {
        (0..self.values.len())
            .filter(|&phase| {
                self.values[phase]
                    .iter()
                    .any(|&value| self.bound.fails(phase, value))
            })
            .collect()
    }

    fn verdict(&self) -> &'static str {
        let missed = self.values.iter().flatten().any(|&v| self.bound.misses(v));
        match (self.bound, self.failures().is_empty()) {
            (Unbounded(_), _) => "unbounded",
            (Mismatch { .. }, _) if missed => "mismatch",
            (_, true) => "pass",
            (_, false) => "FAIL",
        }
    }
}

#[derive(Default)]
struct Table(Vec<Row>);

impl Table {
    fn push(
        &mut self,
        measure: &'static str,
        unit: &'static str,
        bound: Bound,
        values: Vec<f64>,
        note: String,
    ) {
        if let Some(row) = self.0.iter_mut().find(|row| row.measure == measure) {
            row.values.push(values);
            row.notes.push(note);
        } else {
            self.0.push(Row {
                measure,
                unit,
                bound,
                values: vec![values],
                notes: vec![note],
                over_stroke: false,
            });
        }
    }

    fn stroke(
        &mut self,
        measure: &'static str,
        unit: &'static str,
        bound: Bound,
        value: f64,
        note: String,
    ) {
        self.0.push(Row {
            measure,
            unit,
            bound,
            values: vec![vec![value]],
            notes: vec![note],
            over_stroke: true,
        });
    }

    fn metres(&mut self, measure: &'static str, bound: Bound, value: f64) {
        self.push(measure, "m", bound, vec![value], String::new());
    }

    /// Adds a left / right pair.
    fn pair(&mut self, measure: &'static str, unit: &'static str, bound: Bound, pair: [f64; 2]) {
        self.push(measure, unit, bound, pair.to_vec(), String::new());
    }

    fn failing(&self) -> Vec<&Row> {
        self.0
            .iter()
            .filter(|row| !row.failures().is_empty())
            .collect()
    }

    fn markdown(&self, phases: &[&str]) -> String {
        let mut out = format!(
            "| Measure | {} | Unit | Bound | Verdict |\n",
            phases.join(" | ")
        );
        out.push_str(&"|---".repeat(phases.len() + 4));
        out.push_str("|\n");
        for row in self.0.iter().filter(|row| !row.over_stroke) {
            let values: Vec<String> = row
                .values
                .iter()
                .zip(&row.notes)
                .map(|(values, note)| row.shown(values, note))
                .chain(std::iter::repeat_n(
                    String::new(),
                    phases.len().saturating_sub(row.values.len()),
                ))
                .collect();
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} |",
                row.measure,
                values.join(" | "),
                row.unit,
                row.bound.text(),
                row.verdict()
            );
        }
        let stroke: Vec<&Row> = self.0.iter().filter(|row| row.over_stroke).collect();
        if !stroke.is_empty() {
            out.push_str(
                "\nOver the whole stroke:\n\n| Measure | Value | Unit | Bound | Verdict |\n\
                 |---|---|---|---|---|\n",
            );
            for row in stroke {
                let _ = writeln!(
                    out,
                    "| {} | {} | {} | {} | {} |",
                    row.measure,
                    row.shown(&row.values[0], &row.notes[0]),
                    row.unit,
                    row.bound.text(),
                    row.verdict()
                );
            }
        }
        out.push_str("\nWhere each bound comes from, or why a row has none:\n\n");
        for row in &self.0 {
            let _ = writeln!(out, "- **{}**: {}", row.measure, row.bound.source());
        }
        out
    }
}

impl Row {
    fn shown(&self, values: &[f64], note: &str) -> String {
        let shown: Vec<String> = values
            .iter()
            .map(|v| match (self.unit, self.bound) {
                ("vertices", _) => format!("{v:.0}"),
                ("°", _) => format!("{v:.2}"),
                (_, Contact { .. })
                | (
                    "m",
                    Range {
                        lo: Some(0.0),
                        hi: None,
                        ..
                    },
                ) => format!("{v:.4}"),
                _ => format!("{v:.3}"),
            })
            .collect();
        let shown = shown.join(" / ");
        if note.is_empty() {
            shown
        } else {
            format!("{shown} ({note})")
        }
    }
}

/// The bounds and their sources. `docs/hero-fit.md` has the links.
mod bounds {
    use super::{Bound, Contact, Mismatch, Phases, Range, Unbounded, at_least, at_most, between};

    pub(super) const SHOULDER_BREADTH: Bound = Unbounded(
        "surveys (ANSUR II's bideltoid breadth) measure it standing with the arms at the sides; \
         here the arms move the deltoids, and no figure for a rowing posture is published",
    );
    pub(super) const HIP_BREADTH: Bound = Unbounded(
        "surveys measure the seated hip breadth upright with the knees together, not in the \
         stroke's postures; the hips' clearance to the gunwales is the bound that matters",
    );
    pub(super) const OPENING: Bound = Unbounded(
        "builders publish the waterline beam, not the opening between the gunwales; the hips' \
         clearance holds it against the athlete",
    );
    pub(super) const HIP_CLEARANCE: Bound = at_least(
        0.0,
        "physical: the hull and its gunwales are solid. Below the gunwales' top the skin stays \
         inside their inner face; outside it, the skin stays above their top: a seated \
         rower's hips overhang the hull's sides over the gunwales",
    );
    pub(super) const GUNWALE_OVER_SEAT: Bound = Unbounded("no published figure");
    pub(super) const FREEBOARD: Bound = Unbounded(
        "no published figure: about 10–13 cm is judged from the reference photographs, not \
         measured. The sheer at the cockpit is the highest that keeps the athlete's hips and \
         thighs out of the gunwales (the hip and closed-parts rows)",
    );
    pub(super) const HULL_DEPTH: Bound = Mismatch {
        lo: 0.2225,
        hi: 0.2225,
        source: "Falcon's 7.8 m single-scull moulds, 0.2225 m deep. With the elliptic bottom \
                 the hull floats at 0.084 m, and that depth would put the sheer 0.14 m above \
                 the water and 0.04 m above the seat, where the hips and thighs of this \
                 athlete go into the gunwales. A recorded mismatch, tracked in #259",
    };
    pub(super) const BEAM: Bound = Unbounded(
        "the hull's breadth at its sheer; builders publish the waterline beam, a different \
         breadth",
    );
    pub(super) const HULL_BEAM: Bound = between(
        0.317,
        0.375,
        "Falcon's single-scull moulds, \"max width\" 0.317–0.375 m (0.345 and 0.347 m for its \
         7.8 m moulds), the hull without its gunwales",
    );
    pub(super) const GUNWALE_BREADTH: Bound = between(
        0.400,
        0.440,
        "Falcon's single-scull moulds, \"gunwale max width\" 0.400–0.440 m (0.425 and 0.430 m \
         for its 7.8 m moulds); Maas's 27, 16.5 in (0.419 m) at the washbox",
    );
    pub(super) const WATERLINE_BEAM: Bound = between(
        0.251,
        0.305,
        "the single sculls builders publish, Peinert's narrowest to Maas's widest: Peinert \
         9.9–11 in (0.251–0.279 m), Falcon's single moulds 0.258–0.300 m (its 7.8 m moulds \
         0.273–0.278 m), Maas's 27 12 in (0.305 m); Empacher's 0.26–0.28 m lie inside",
    );
    /// 15 % of the 102.81 kg load (`LOAD_KG`), in each direction.
    pub(super) const EQUILIBRIUM_RESIDUAL: Bound = between(
        -15.42,
        15.42,
        "a residual, not acceptance: `rowing-shell.md` places the water where the hull's sections \
         carry the load, so this row is zero by construction, less what the drawn mesh's facets \
         differ from the sections the float solve integrates. ±15 % of the load only catches a \
         float solve that has broken. The load is World Rowing's 14 kg minimum for a single \
         (the Rule 40 bye-law's appendix as Rowing Australia's 2025 appendix quotes it; the \
         bye-law itself was not read) and 88.8 kg, Busta et al. 2023's heavyweight men (91 kg \
         at 1.899 m) scaled to this athlete's 1.876 m at their body-mass index, an estimate. \
         The acceptance is the waterline beam at that equilibrium against the builders' design \
         waterline beam",
    );
    /// The load on the hull in kg: 14 for the boat and an estimated 88.8 for
    /// the athlete. 14 + 91 × (1.876 / 1.899)² = 102.81.
    pub(super) const LOAD_KG: f64 =
        14.0 + 91.0 * (1.875_996_112_823 / 1.899) * (1.875_996_112_823 / 1.899);
    pub(super) const HULL_LENGTH: Bound = between(
        7.08,
        8.645,
        "the single sculls builders publish, 7.08 m (Empacher's shortest) to 8.645 m (Dudley \
         Dix's Ultra-Heavy Vision single); Empacher's 7.78–7.92 m are for 75–90 kg. This row \
         checks only that range: the 7.8 m itself is the shell's constraint, which \
         `the_hull_is_the_7_8_m_shell` (rowing_shell.rs) holds",
    );
    pub(super) const SEAT_WIDTH: Bound = Unbounded("no published figure");
    pub(super) const PRESSED: Bound = at_least(
        0.0,
        "physical: the athlete sits on the pad, so some skin over it reaches the pad's surface \
         under it; how far soft tissue presses in has no accessible published figure",
    );
    pub(super) const SEAT_OVER_WATER: Bound = Unbounded(
        "no figure is used: the seat follows from the rig. The heels stand where the hull is \
         wide enough for them, the seat 15 cm over them and the swivel the gate height over \
         the seat",
    );
    pub(super) const SEAT_OVER_HEELS: Bound = between(
        0.15,
        0.20,
        "British Rowing, \"Rigging for success\": 15–20 cm from the seat to the heels, \
         from the seat's lowest point",
    );
    pub(super) const RAILS: Bound = between(
        0.165,
        0.280,
        "the track widths, rail to rail centres, Carl Douglas makes its Lo-Glide seat for, \
         165–280 mm",
    );
    pub(super) const STRETCHER: Bound = Unbounded("no published figure");
    pub(super) const FEET: Bound = Unbounded("no published figure; the shoes on the board set it");
    pub(super) const HEEL_IN_CUP: Bound = Range {
        lo: None,
        hi: Some(0.033),
        at: Phases::Only(2),
        source: "physical: at the finish the heel rests in its cup, its lowest skin inside \
                 the cup's 0.033 m inner radius as drawn. At the other phases the \
                 heels may lift",
    };
    pub(super) const HEEL_ON_FLOOR: Bound = Contact {
        at: 2,
        within: 0.002,
        source: "physical: no skin passes into the floor, and at the finish, legs flat, the \
                 heels rest on it; 2 mm is this table's reading of \"rest\", not a published \
                 tolerance",
    };
    pub(super) const SOLE_ON_BOARD: Bound = Contact {
        at: 2,
        within: 0.002,
        source: "physical: no skin passes into the footboard, and at the finish the soles lie \
                 on it; 2 mm is this table's reading of \"lie on\", not a published tolerance",
    };
    pub(super) const BOARD_ANGLE: Bound = between(
        38.0,
        42.0,
        "World Rowing, Basic Rigging (coaching development programme, level 2, \
         chapter 1): a good angle of the foot stretcher is between 38 and 42 degrees",
    );
    pub(super) const INTO_FLOOR: Bound = at_least(0.0, "physical: no skin passes into the floor");
    pub(super) const INTO_BOARD: Bound =
        at_least(0.0, "physical: no skin passes into the footboard");
    pub(super) const INSIDE: Bound = at_most(0.0, "physical: no skin passes into a solid part");
    pub(super) const INNER_SKIN: Bound = at_least(
        0.0,
        "physical: the hull is solid from its outer skin to the cockpit's inner skin: its \
         section inset by its skin (7 mm), the bottom raised by the same, \
         the law the shell carries in its hull node (`replayHullSections`, \
         `rowing_shell::HullSections`), held at every step of the stroke; the bottom is an ellipse, as the semicircular section of a racing shell",
    );
    pub(super) const ROLLERS: Bound = at_least(
        0.0,
        "physical: each roller rides on its rail, its contact under the wheel's centre on the \
         rail's length and width, at both ends of the seat's travel (seat z 0.36 and −0.18), \
         which bound every position between",
    );
    pub(super) const KNEE_SPREAD: Bound = Unbounded("no published figure");
    pub(super) const KNEE_TOP: Bound = Unbounded("no published figure");
    pub(super) const LEG_BOAT: Bound = Unbounded(
        "an unsigned distance: it cannot tell skin outside a part from skin inside it; the \
         closed parts' row below holds the legs out of them over the whole stroke",
    );
    pub(super) const LEG_GRIPS: Bound = Unbounded(
        "an unsigned distance: it cannot tell skin outside a grip from skin inside it, and no \
         published figure sets how near the knees pass the handles",
    );
    pub(super) const SPAN: Bound = between(
        1.59,
        1.60,
        "British Rowing's rigging table, men's single: 159–160 cm (Concept2: 157–161 cm)",
    );
    pub(super) const GATE: Bound = between(
        0.16,
        0.18,
        "British Rowing's rigging table, men's single: 16–18 cm above the seat; World \
         Rowing's Basic Rigging measures it from the lowest point of the seat, here the pad's \
         sitting surface",
    );
    pub(super) const SILL_OVER_WATER: Bound = between(
        0.22,
        0.26,
        "the rigging guides (Croker, via rowperfect.co.uk): the bottom of the swivel 22–26 cm \
         above the water",
    );
    pub(super) const INBOARD: Bound = between(
        0.88,
        0.90,
        "British Rowing's rigging table, men's single: 88–90 cm",
    );
    pub(super) const OAR_LENGTH: Bound = between(2.88, 2.90, "British Rowing");
    pub(super) const CATCH_ANGLE: Bound = between(
        56.8,
        67.2,
        "Holt et al. 2020, men's single sculls: 62.0 ± 5.2°",
    );
    pub(super) const FINISH_ANGLE: Bound = between(
        41.2,
        45.8,
        "Holt et al. 2020, men's single sculls: 43.5 ± 2.3°",
    );
    pub(super) const CATCH_TRUNK: Bound =
        between(20.0, 29.0, "Kleshnev, the world's best rowers: 24.5 ± 4.5°");
    pub(super) const FINISH_TRUNK: Bound =
        between(21.9, 30.7, "Kleshnev, the world's best rowers: 26.3 ± 4.4°");
    pub(super) const CROSSING: Bound = at_most(
        0.0,
        "physical: the hands cross, and no arm, hand or handle goes into another",
    );
    pub(super) const HANDS_BODY: Bound = at_most(
        0.0,
        "physical: the hands stop in front of the body and pass over the knees",
    );
    pub(super) const OVERLAP_SQUARE: Bound = between(0.12, 0.20, "Concept2");
    pub(super) const REACH: Bound = Unbounded("held through its share of the arm's length, below");
    pub(super) const REACH_SHARE: Bound = at_most(
        1.0,
        "physical: the grip is no farther from the shoulder than the arm, shoulder to palm, \
         reaches",
    );
    pub(super) const OVERLAP: Bound = Unbounded(
        "Concept2's overlap is with the oars square, which the row 'handle overlap, oars \
         square' holds; at a phase it follows the stroke",
    );
    pub(super) const HANDLE_HEIGHT: Bound = Unbounded("no published figure");
    pub(super) const SKIN_TOP: Bound =
        Unbounded("surveys' sitting height is upright; the stroke leans the trunk");
    pub(super) const SCALE: Bound = Unbounded(
        "both terms are fixed: the athlete by ADR 0021, the hull by the 7.8 m constraint, \
         which `the_hull_is_the_7_8_m_shell` (rowing_shell.rs) holds",
    );
}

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

    // The boat is at the origin of the rig. The seat is at the carriage
    // position of the frame. Each oar rig is on its pin.
    let boat = |name: &str| rig.vertices(&format!("{BOAT}{name}"), |v| v);
    let carriage = rower_seat_position(&p.rower);
    let seat = rig.vertices(&format!("{SEAT}seat-pad"), |v| carriage + v)?;
    let [left_oar, right_oar] = p.oars()?;
    let oar = |name: &str, side: usize| {
        let (turn, sign) = [(left_oar, -1.0), (right_oar, 1.0)][side];
        let pin = oarlock(sign);
        rig.vertices(&format!("{}{name}", OARS[side]), |v| pin + (turn * v))
    };
    // The right oar in its own frame, with the pin at the origin.
    let unturned = |name: &str| rig.vertices(&format!("{}{name}", OARS[1]), |v| v);
    let blade = rig.vertices(&format!("{BLADE}blade"), |v| BLADE_OFFSET + v)?;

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
    upper.retain(|&v| shoulders.iter().any(|&s| v.distance(s) <= 0.10));
    table.metres(
        "shoulder breadth, skin",
        bounds::SHOULDER_BREADTH,
        extent(&upper, 0),
    );
    let mut seat_band = skin(&[Bone::Hips, Bone::LeftUpperLeg, Bone::RightUpperLeg]);
    seat_band.retain(|v| (v[1] - hip_height).abs() <= 0.05);
    table.metres(
        "hip breadth, skin",
        bounds::HIP_BREADTH,
        extent(&seat_band, 0),
    );

    let gunwales = boat("gunwales")?;
    let seat_top = top(&seat);
    table.metres(
        "cockpit opening at the hips",
        bounds::OPENING,
        at_station(&gunwales, hips[2], inner_width),
    );
    // Measure each hip-band vertex against the solid of the hull at its
    // station. Below the top of the gunwales, the skin must be inside their
    // inner face. Outside that face, the skin must be above their top. The
    // cockpit skin below the sheer is outboard of that inner face.
    let hip_skin = skin(&[Bone::Hips, Bone::LeftUpperLeg, Bone::RightUpperLeg]);
    let (cockpit_lo, cockpit_hi) = range(&seat_band, 2);
    let stations = sections(&gunwales);
    let mut clearance = [f64::INFINITY; 2];
    for v in hip_skin
        .iter()
        .filter(|v| (cockpit_lo - 0.05..=cockpit_hi + 0.05).contains(&v[2]))
    {
        let Some((inner_left, inner_right, gunwale_top)) = section_at(&stations, v[2]) else {
            continue;
        };
        let (side, inside) = if v[0] < 0.0 {
            (0, v[0] - inner_left)
        } else {
            (1, inner_right - v[0])
        };
        let gap = if inside >= 0.0 {
            if v[1] > gunwale_top {
                continue;
            }
            inside
        } else {
            v[1] - gunwale_top
        };
        clearance[side] = clearance[side].min(gap);
    }
    table.pair(
        "hip skin to the hull's solid, left / right (negative: into it)",
        "m",
        bounds::HIP_CLEARANCE,
        clearance,
    );
    table.metres(
        "gunwale top above the seat",
        bounds::GUNWALE_OVER_SEAT,
        at_station(&gunwales, hips[2], top) - seat_top,
    );
    let hull = boat("hull")?;
    table.metres(
        "freeboard at the cockpit",
        bounds::FREEBOARD,
        at_station(&hull, hips[2], top),
    );
    table.metres(
        "hull depth at the cockpit, keel to sheer",
        bounds::HULL_DEPTH,
        at_station(&hull, hips[2], |q| extent(q, 1)),
    );
    table.metres(
        "cockpit beam at the hips",
        bounds::BEAM,
        at_station(&hull, hips[2], |q| extent(q, 0)),
    );
    table.metres("hull beam, greatest", bounds::HULL_BEAM, extent(&hull, 0));
    table.metres(
        "gunwale breadth, outside",
        bounds::GUNWALE_BREADTH,
        extent(&gunwales, 0),
    );
    let hull_mesh = rig.part(&format!("{BOAT}hull"))?;
    table.metres(
        "hull beam at the waterline",
        bounds::WATERLINE_BEAM,
        breadth_at_height(&hull_mesh, 0.0),
    );
    table.push(
        "equilibrium residual: the hull's volume under the water × 1000 kg/m³, less the load",
        "kg",
        bounds::EQUILIBRIUM_RESIDUAL,
        vec![volume_below(&hull_mesh, 0.0) * 1000.0 - bounds::LOAD_KG],
        String::new(),
    );
    table.metres("hull length", bounds::HULL_LENGTH, extent(&hull, 2));
    table.metres("seat width", bounds::SEAT_WIDTH, extent(&seat, 0));
    let pad = MeshTriangles {
        positions: seat.clone(),
        triangles: rig.part(&format!("{SEAT}seat-pad"))?.triangles,
    };
    // The sitting surface of the seat is the bottom of its dish, on the two
    // sides of the holes for the sitting bones, which are 0.12 m to the bow
    // of the origin of the carriage. The area has no channel for the tail
    // bone and no rolled edge. It is the "lowest point of the seat" of Basic Rigging
    // (`row_equipment::SEAT_DATUM`). The gate height and the seat height
    // above the heels start from it.
    let seat_datum = [0.03, 0.085]
        .iter()
        .flat_map(|&x| [-0.14, -0.12, -0.10].map(|z| DVec3::new(x, seat_top, carriage[2] + z)))
        .filter_map(|at| surface_under(at, &pad))
        .fold(f64::INFINITY, f64::min);
    table.push(
        "seat's sitting surface above the water",
        "m",
        bounds::SEAT_OVER_WATER,
        vec![seat_datum],
        format!("crest {seat_top:.4}"),
    );
    // The depth of the skin in the pad top below it. A negative value shows
    // that each vertex is above the surface.
    let (across, along) = (range(&seat, 0), range(&seat, 2));
    let pressed = p
        .points
        .iter()
        .filter(|v| (across.0..=across.1).contains(&v[0]) && (along.0..=along.1).contains(&v[2]))
        .filter_map(|v| surface_under(*v, &pad).map(|surface| surface - v[1]))
        .fold(f64::NEG_INFINITY, f64::max);
    table.metres(
        "deepest skin into the seat pad's surface under it (negative: floating over it)",
        bounds::PRESSED,
        pressed,
    );
    let cups = boat("heel-cups")?;
    let floor = range(&cups, 1).0;
    table.push(
        "seat's sitting surface above the heel cups",
        "m",
        bounds::SEAT_OVER_HEELS,
        vec![seat_datum - floor],
        format!("crest {:.4}", seat_top - floor),
    );
    let [rail_left, rail_right] = halves(&boat("slide-rails")?);
    table.metres(
        "slide rail spacing, centres",
        bounds::RAILS,
        centroid(&rail_right)[0] - centroid(&rail_left)[0],
    );
    table.metres(
        "stretcher width",
        bounds::STRETCHER,
        extent(&boat("foot-stretcher")?, 0),
    );
    let feet = [skin(&[Bone::LeftFoot]), skin(&[Bone::RightFoot])];
    table.metres(
        "feet breadth, skin",
        bounds::FEET,
        extent(&feet.concat(), 0),
    );
    // For each foot, the heel must rest on the floor and the sole on the
    // footboard.
    let tub = rig.part(&format!("{BOAT}cockpit-tub"))?;
    table.pair(
        "lowest foot skin above the cockpit floor, left / right (negative: into it)",
        "m",
        bounds::HEEL_ON_FLOOR,
        [floor_gap(&feet[0], &tub), floor_gap(&feet[1], &tub)],
    );
    let board = Board::new(&rig.part(&format!("{BOAT}foot-stretcher"))?);
    table.pair(
        "sole skin to the footboard's face, left / right (negative: into it)",
        "m",
        bounds::SOLE_ON_BOARD,
        [board.gap(&feet[0]), board.gap(&feet[1])],
    );
    table.push(
        "footboard angle from horizontal",
        "°",
        bounds::BOARD_ANGLE,
        vec![board.angle()],
        String::new(),
    );
    let cups = halves(&cups);
    table.pair(
        "the heel's lowest skin to its cup's centre, in plan, left / right",
        "m",
        bounds::HEEL_IN_CUP,
        [0, 1].map(|side| {
            // The cup is a ring around a vertical axis. Its centre is the
            // middle of its plan extent on x and its front edge on z.
            let (x0, x1) = range(&cups[side], 0);
            let centre = [f64::midpoint(x0, x1), range(&cups[side], 2).1];
            // The heel is the lowest skin of the foot.
            let heel = feet[side]
                .iter()
                .min_by(|a, b| a[1].total_cmp(&b[1]))
                .copied()
                .unwrap_or(DVec3::splat(f64::NAN));
            (heel[0] - centre[0]).hypot(heel[2] - centre[1])
        }),
    );

    let legs = skin(&[
        Bone::LeftUpperLeg,
        Bone::RightUpperLeg,
        Bone::LeftLowerLeg,
        Bone::RightLowerLeg,
    ]);
    table.metres(
        "knee spread, joints",
        bounds::KNEE_SPREAD,
        (knees[0][0] - knees[1][0]).abs(),
    );
    table.metres(
        "knee skin top above the gunwale",
        bounds::KNEE_TOP,
        top(&legs) - top(&gunwales),
    );
    let obstacles: Vec<MeshTriangles> = LEG_OBSTACLES
        .iter()
        .map(|name| rig.part(&format!("{BOAT}{name}")))
        .collect::<Result<_>>()?;
    let (gap, part) = nearest(&legs, &obstacles);
    table.push(
        "leg skin to the nearest boat surface",
        "m",
        bounds::LEG_BOAT,
        vec![gap],
        LEG_OBSTACLES[part].to_owned(),
    );
    let grips: Vec<MeshTriangles> = [0, 1]
        .map(|side| {
            Ok(MeshTriangles {
                positions: oar("grip", side)?,
                triangles: rig.part(&format!("{}grip", OARS[side]))?.triangles,
            })
        })
        .into_iter()
        .collect::<Result<_>>()?;
    table.metres(
        "leg skin to the oar grips",
        bounds::LEG_GRIPS,
        nearest(&legs, &grips).0,
    );

    // Measure the rig as British Rowing and Concept2 do: pin to pin, the
    // seat and the water to the sill of the swivel, and the end of the grip
    // to the blade side of the collar and to the tip of the blade. The plain
    // part of the sleeve, next to the collar, rests on the sill.
    // Above the swivel, the part has only the two pins and their nuts.
    let mut pins = boat("oarlocks")?;
    pins.retain(|v| v.y > OARLOCK.y + 0.02);
    let locks = halves(&pins).map(|half| {
        let (x0, x1) = range(&half, 0);
        f64::midpoint(x0, x1)
    });
    let mut sleeve = rig.vertices(&format!("{BLADE}sleeve"), |v| BLADE_OFFSET + v)?;
    sleeve.retain(|v| (0.0..0.0525).contains(&v.x));
    let sill = OARLOCK.y + range(&sleeve, 1).0;
    let grip = unturned("grip")?;
    let handle_end = range(&grip, 0).0;
    let inboard = -SCULL_COLLAR_INSET - handle_end;
    let span = locks[1] - locks[0];
    table.metres("oarlock span, pin to pin", bounds::SPAN, span);
    table.metres(
        "gate height: the seat's sitting surface to the swivel's sill",
        bounds::GATE,
        sill - seat_datum,
    );
    table.metres(
        "swivel's sill above the water",
        bounds::SILL_OVER_WATER,
        sill,
    );
    table.metres("inboard", bounds::INBOARD, inboard);
    table.metres(
        "oar length",
        bounds::OAR_LENGTH,
        range(&blade, 0).1 - handle_end,
    );
    table.metres(
        "handle overlap, oars square (2 × inboard − span)",
        bounds::OVERLAP_SQUARE,
        2.0 * inboard - span,
    );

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
        let centre = DVec3::from_array([0, 1, 2].map(|axis| {
            let (lo, hi) = range(&grip, axis);
            f64::midpoint(lo, hi)
        }));
        let (turn, at) = p.joints[rig.athlete.joint(wrist)];
        let palm = at + (turn * (rig.athlete.hands.get(hand).palm_contact));
        let arm = joint(forearm).distance(joint(upper_arm))
            + at.distance(joint(forearm))
            + palm.distance(at);
        reach[side] = centre.distance(joint(upper_arm));
        share[side] = reach[side] / arm;
    }
    table.pair("shoulder to grip, left / right", "m", bounds::REACH, reach);
    table.pair(
        "shoulder to grip over arm length, left / right",
        "",
        bounds::REACH_SHARE,
        share,
    );
    // The face at the end of each handle.
    let end = |side: usize| -> Result<DVec3> {
        let drawn = oar("grip", side)?;
        let own = rig.vertices(&format!("{}grip", OARS[side]), |v| v)?;
        let face: Vec<DVec3> = drawn
            .into_iter()
            .zip(own)
            .filter(|(_, own)| own.x < handle_end + 1e-4)
            .map(|(drawn, _)| drawn)
            .collect();
        Ok(centroid(&face))
    };
    let ends = [end(0)?, end(1)?];
    table.metres(
        "handle overlap (positive: the handles cross)",
        bounds::OVERLAP,
        ends[0][0] - ends[1][0],
    );
    table.metres(
        "handle height above the seat",
        bounds::HANDLE_HEIGHT,
        f64::midpoint(ends[0][1], ends[1][1]) - seat_top,
    );
    table.metres(
        "skin top above the seat",
        bounds::SKIN_TOP,
        top(&p.points) - seat_top,
    );
    table.push(
        "stature over hull length",
        "",
        bounds::SCALE,
        vec![extent(&rig.skin.rest, 1) / extent(&hull, 2)],
        String::new(),
    );
    Ok(())
}

/// Returns the distance of a point inside the inner skin of the cockpit,
/// from [`HullSections`]. A negative value is a point in the solid of the
/// hull. The inner skin is the section of the hull inset by its skin, with
/// the bottom raised by the same distance. Outside the cockpit span, the
/// result is the negative distance past the end wall. Returns `None` above
/// the sheer, where the hull has no side.
fn inner_skin_margin(law: &HullSections, p: V3) -> Option<f64> {
    if p[1] > law.topside {
        return None;
    }
    if !law.spans(p[2]) {
        return Some((p[2] - law.span[0]).min(law.span[1] - p[2]));
    }
    let bottom = law.skin - law.draft;
    if p[1] <= bottom {
        return Some(p[1] - bottom);
    }
    Some(law.half_width(p[2], p[1], law.skin) - p[0].abs())
}

/// Returns the cross-sections of a lofted part, grouped by z in 2 mm steps.
/// Each has its z, the inner faces of its left and right rails, and its top.
fn sections(points: &[V3]) -> Vec<(f64, f64, f64, f64)> {
    const STEP: f64 = 0.002;
    let key = |p: &V3| (p[2] / STEP).round() as i64;
    let mut sorted = points.to_vec();
    sorted.sort_by_key(key);
    sorted
        .chunk_by(|a, b| key(a) == key(b))
        .filter_map(|section| {
            let [left, right] = halves(section);
            (!left.is_empty() && !right.is_empty()).then(|| {
                (
                    key(&section[0]) as f64 * STEP,
                    range(&left, 0).1,
                    range(&right, 0).0,
                    top(section),
                )
            })
        })
        .collect()
}

/// Interpolates [`sections`] at `z`. Returns the inner faces and the top, or
/// `None` if `z` is not on the part.
fn section_at(sections: &[(f64, f64, f64, f64)], z: f64) -> Option<(f64, f64, f64)> {
    sections
        .array_windows()
        .find(|[a, b]| (a.0..=b.0).contains(&z))
        .map(|&[a, b]| {
            let t = (z - a.0) / (b.0 - a.0);
            (
                a.1 + (b.1 - a.1) * t,
                a.2 + (b.2 - a.2) * t,
                a.3 + (b.3 - a.3) * t,
            )
        })
}

/// The step interval of the whole-stroke rows that test the skin against
/// the drawn parts. The inner-skin row uses each step.
const SWEEP: u32 = 20;

/// Adds the whole-stroke rows for the legs and feet. An open part has no
/// inside, thus the floor, hip and seat rows measure the athlete against the
/// open parts.
fn sweep(rig: &Rig, table: &mut Table) -> Result<()> {
    use BoneRole as Bone;
    let mut closed = Vec::new();
    let mut skipped = Vec::new();
    for name in LEG_OBSTACLES {
        let mesh = rig.part(&format!("{BOAT}{name}"))?;
        match Solids::new(&mesh) {
            Some(solids) => closed.push((name, solids)),
            None if CLOSED_OBSTACLES.contains(&name) => {
                return Err(format!("{name} is drawn open; the sweep expects it closed").into());
            }
            None => skipped.push(name),
        }
    }
    let roles = [
        Bone::LeftUpperLeg,
        Bone::RightUpperLeg,
        Bone::LeftLowerLeg,
        Bone::RightLowerLeg,
        Bone::LeftFoot,
        Bone::RightFoot,
    ];
    let tub = rig.part(&format!("{BOAT}cockpit-tub"))?;
    let mut skin = (f64::INFINITY, 0);
    let board = Board::new(&rig.part(&format!("{BOAT}foot-stretcher"))?);
    let feet_roles = [Bone::LeftFoot, Bone::RightFoot];
    let mut floor = (f64::INFINITY, 0);
    let mut sole = (f64::INFINITY, 0);
    let mut worst = (0, 0, "");
    // The inner-skin row uses only the vertices of the legs and feet.
    let leg_mask: Vec<bool> = rig
        .roles
        .iter()
        .map(|role| role.is_some_and(|role| roles.contains(&role)))
        .collect();
    for step in 0..2000 {
        let full = step % SWEEP == 0;
        let p = pose_with(rig, step, (!full).then_some(leg_mask.as_slice()))?;
        let legs: Vec<V3> = p
            .points
            .iter()
            .zip(&rig.roles)
            .filter(|(_, role)| role.is_some_and(|role| roles.contains(&role)))
            .map(|(point, _)| *point)
            .collect();
        if let Some(least) = legs
            .iter()
            .filter_map(|&v| inner_skin_margin(&rig.sections, v))
            .reduce(f64::min)
            && least < skin.0
        {
            skin = (least, step);
        }
        if !full {
            continue;
        }
        let feet: Vec<V3> = p
            .points
            .iter()
            .zip(&rig.roles)
            .filter(|(_, role)| role.is_some_and(|role| feet_roles.contains(&role)))
            .map(|(point, _)| *point)
            .collect();
        let gap = floor_gap(&feet, &tub);
        if gap < floor.0 {
            floor = (gap, step);
        }
        let gap = board.gap(&feet);
        if gap < sole.0 {
            sole = (gap, step);
        }
        for (name, solid) in &closed {
            let count = legs.iter().filter(|&&v| solid.contains(v)).count();
            if count > worst.0 {
                worst = (count, step, *name);
            }
        }
    }
    crossover(rig, table)?;
    table.stroke(
        "lowest foot skin above the cockpit floor, least over the stroke",
        "m",
        bounds::INTO_FLOOR,
        floor.0,
        format!("step {}", floor.1),
    );
    table.stroke(
        "sole skin to the footboard's face, least over the stroke",
        "m",
        bounds::INTO_BOARD,
        sole.0,
        format!("step {}", sole.1),
    );
    table.stroke(
        "leg and foot skin inside the hull's inner skin, least over the stroke",
        "m",
        bounds::INNER_SKIN,
        skin.0,
        format!("every step; step {}", skin.1),
    );
    let parts: Vec<&str> = closed.iter().map(|(name, _)| *name).collect();
    let note = if worst.0 == 0 {
        format!(
            "every {SWEEP}th step; closed: {}; open, skipped: {}",
            parts.join(", "),
            skipped.join(", ")
        )
    } else {
        format!("{} at step {}", worst.2, worst.1)
    };
    let count = worst.0 as f64;
    table.stroke(
        "leg and foot skin inside the boat's closed parts, over the stroke",
        "vertices",
        bounds::INSIDE,
        count,
        note,
    );
    rollers_on_rails(rig, table)
}

/// The step interval of the rows for the oar angles and the crossing hands.
const CROSS_SWEEP: u32 = 5;

/// Returns the number of triangles of `a` that go through a triangle of `b`.
fn pierced(a: &[[V3; 3]], b: &[[V3; 3]]) -> usize {
    /// The edge of a cell of the search grid (m).
    const CELL: f64 = 0.02;
    let cells = |corners: &[V3; 3]| {
        let [x, y, z] = [0, 1, 2].map(|axis| {
            let (lo, hi) = range(corners, axis);
            (lo / CELL).floor() as i64..=(hi / CELL).floor() as i64
        });
        x.flat_map(move |i| {
            let z = z.clone();
            y.clone()
                .flat_map(move |j| z.clone().map(move |k| (i, j, k)))
        })
    };
    let mut grid: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::new();
    for (index, corners) in b.iter().enumerate() {
        for cell in cells(corners) {
            grid.entry(cell).or_default().push(index);
        }
    }
    a.iter()
        .filter(|t| {
            cells(t).any(|cell| {
                grid.get(&cell).is_some_and(|near| {
                    near.iter().any(|&other| {
                        let other = b[other];
                        (0..3).any(|k| {
                            crosses(t[k], t[(k + 1) % 3], other)
                                || crosses(other[k], other[(k + 1) % 3], **t)
                        })
                    })
                })
            })
        })
        .count()
}

/// Returns true if the segment from `p` to `q` goes through the triangle.
fn crosses(p: V3, q: V3, [a, b, c]: [V3; 3]) -> bool {
    let side = |x: V3, y: V3, z: V3, w: V3| (y - x).cross(z - x).dot(w - x);
    if side(a, b, c, p) * side(a, b, c, q) >= 0.0 {
        return false;
    }
    let turns = [side(p, q, a, b), side(p, q, b, c), side(p, q, c, a)];
    turns.iter().all(|&t| t > 0.0) || turns.iter().all(|&t| t < 0.0)
}

/// Adds the rows for the two ends of the arc of the oar and for the crossing
/// hands. The left hand, on the starboard scull, must stay above the right
/// hand and its scull.
fn crossover(rig: &Rig, table: &mut Table) -> Result<()> {
    let arms = [BoneRole::LeftForearm, BoneRole::RightForearm].map(|role| rig.limb(role));
    let mut arc = [(f64::NEG_INFINITY, 0), (f64::INFINITY, 0)];
    let hands = [BoneRole::LeftHand, BoneRole::RightHand].map(|role| rig.limb(role));
    let body: Vec<[u32; 3]> = rig
        .skin
        .triangles
        .iter()
        .filter(|corners| {
            corners.iter().all(|&vertex| {
                matches!(
                    rig.roles[vertex as usize],
                    Some(
                        BoneRole::Hips
                            | BoneRole::Spine
                            | BoneRole::Chest
                            | BoneRole::LeftUpperLeg
                            | BoneRole::RightUpperLeg
                            | BoneRole::LeftLowerLeg
                            | BoneRole::RightLowerLeg
                    )
                )
            })
        })
        .copied()
        .collect();
    let mut into_body = (0, 0);
    let mut through = (0, 0);
    // The grips in the frame of their oar: each sample turns them.
    let grips = [
        rig.part(&format!("{}grip", OARS[0]))?,
        rig.part(&format!("{}grip", OARS[1]))?,
    ];
    for step in (0..2000).step_by(CROSS_SWEEP as usize) {
        let p = pose(rig, step)?;
        let yaw = p.oar_yaw.ok_or("the RowErg pose has no oars")?[1].to_degrees();
        if yaw > arc[0].0 {
            arc[0] = (yaw, step);
        }
        if yaw < arc[1].0 {
            arc[1] = (yaw, step);
        }
        let turns = p.oars()?;
        let side = |index: usize, arm: &[[u32; 3]]| -> Vec<[V3; 3]> {
            let own = &grips[index];
            let pin = oarlock([-1.0, 1.0][index]);
            let handle = own
                .triangles
                .iter()
                .map(|t| t.map(|i| pin + turns[index] * own.positions[i as usize]));
            let arm = arm.iter().map(|t| t.map(|i| p.points[i as usize]));
            handle.chain(arm).collect()
        };
        let count = pierced(&side(0, &arms[0]), &side(1, &arms[1]));
        let trunk: Vec<[V3; 3]> = body
            .iter()
            .map(|t| t.map(|i| p.points[i as usize]))
            .collect();
        for index in [0, 1] {
            let count = pierced(&side(index, &hands[index]), &trunk);
            if count > into_body.0 {
                into_body = (count, step);
            }
        }
        if count > through.0 {
            through = (count, step);
        }
    }
    table.stroke(
        "oar angle at the catch, from square",
        "°",
        bounds::CATCH_ANGLE,
        arc[0].0,
        format!("step {}", arc[0].1),
    );
    table.stroke(
        "oar angle at the finish, from square",
        "°",
        bounds::FINISH_ANGLE,
        -arc[1].0,
        format!("step {}", arc[1].1),
    );
    for (measure, bound, step) in [
        (
            "trunk lean to the stern at the catch",
            bounds::CATCH_TRUNK,
            arc[0].1,
        ),
        (
            "trunk lean to the bow at the finish",
            bounds::FINISH_TRUNK,
            arc[1].1,
        ),
    ] {
        let p = pose(rig, step)?;
        let at = |role| p.joints[rig.athlete.joint(role)].1;
        let hips = at(BoneRole::LeftUpperLeg).midpoint(at(BoneRole::RightUpperLeg));
        let trunk = at(BoneRole::Neck) - hips;
        let lean = trunk.z.atan2(trunk.y).to_degrees().abs();
        table.stroke(measure, "°", bound, lean, format!("step {step}"));
    }
    table.stroke(
        "triangles of the left arm and scull through the right arm and scull",
        "triangles",
        bounds::CROSSING,
        through.0 as f64,
        format!("every {CROSS_SWEEP}th step; step {}", through.1),
    );
    table.stroke(
        "triangles of a hand and its handle through the trunk and the legs",
        "triangles",
        bounds::HANDS_BODY,
        into_body.0 as f64,
        format!("every {CROSS_SWEEP}th step; step {}", into_body.1),
    );
    Ok(())
}

/// The z of the seat origin (`seatZ` of the frame) at the 2 ends of its
/// travel: the catch and the finish.
const SEAT_LIMITS: [f64; 2] = [ROW_SEAT_CATCH, ROW_SEAT_CATCH - ROW_SEAT_TRAVEL];

/// Adds the row for the 4 rollers of the seat at the 2 ends of the travel.
/// The contact below the centre of each wheel must be on the rail. The value
/// is the least margin in metres. A negative value is a roller off its rail.
fn rollers_on_rails(rig: &Rig, table: &mut Table) -> Result<()> {
    let rails = halves(&rig.vertices(&format!("{BOAT}slide-rails"), |v| v)?);
    let rollers = halves(&rig.vertices(&format!("{SEAT}seat-rollers"), |v| v)?);
    let mut least = (f64::INFINITY, 0.0);
    for (rail, side) in rails.iter().zip(&rollers) {
        let middle = centroid(side)[2];
        let (along, across) = (range(rail, 2), range(rail, 0));
        for wheel in [-1.0, 1.0] {
            let points: Vec<V3> = side
                .iter()
                .filter(|p| (p[2] - middle) * wheel > 0.0)
                .copied()
                .collect();
            let centre = centroid(&points);
            for seat_z in SEAT_LIMITS {
                let z = ROW_SEAT_CARRIAGE[2] + seat_z + centre[2];
                let margin = (z - along.0)
                    .min(along.1 - z)
                    .min(centre[0] - across.0)
                    .min(across.1 - centre[0]);
                if margin < least.0 {
                    least = (margin, seat_z);
                }
            }
        }
    }
    table.stroke(
        "seat rollers' contact on the rails, least margin over the seat's travel",
        "m",
        bounds::ROLLERS,
        least.0,
        format!("seat z {:.2}", least.1),
    );
    Ok(())
}

fn tabulate() -> Result<Table> {
    let rig = Rig::load()?;
    let mut table = Table::default();
    for (_, step) in PHASES {
        measure(&rig, step, &mut table)?;
    }
    sweep(&rig, &mut table)?;
    Ok(table)
}

pub(crate) fn run() -> Result<ExitCode> {
    let table = tabulate()?;
    print!("{}", table.markdown(&PHASES.map(|(name, _)| name)));
    let failing = table.failing();
    if failing.is_empty() {
        Ok(ExitCode::SUCCESS)
    } else {
        for row in failing {
            let when = if row.values.len() < PHASES.len() {
                "over the stroke".to_owned()
            } else {
                let phases: Vec<&str> = row
                    .failures()
                    .iter()
                    .map(|&phase| PHASES[phase].0)
                    .collect();
                format!("at the {}", phases.join(", "))
            };
            eprintln!(
                "hero-fit: {} is outside {} {when}",
                row.measure,
                row.bound.text(),
            );
        }
        Ok(ExitCode::FAILURE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2 sections of a symmetric rail pair, with inner widths of 0.40 m and
    // 0.44 m, at z = 0 and z = 0.1.
    const RAILS: [V3; 8] = [
        DVec3::new(-0.20, 0.0, 0.0),
        DVec3::new(-0.25, 0.0, 0.0),
        DVec3::new(0.20, 0.0, 0.0),
        DVec3::new(0.25, 0.0, 0.0),
        DVec3::new(-0.22, 0.0, 0.1),
        DVec3::new(-0.27, 0.0, 0.1),
        DVec3::new(0.22, 0.0, 0.1),
        DVec3::new(0.27, 0.0, 0.1),
    ];

    #[test]
    fn a_section_value_is_interpolated_between_stations() {
        assert!((at_station(&RAILS, 0.05, inner_width) - 0.42).abs() < 1e-12);
        assert!((at_station(&RAILS, 0.0, inner_width) - 0.40).abs() < 1e-12);
        assert!(at_station(&RAILS, 0.2, inner_width).is_nan());
        // A section with one side has no width. The function ignores it.
        let mut points = RAILS.to_vec();
        points.push(DVec3::new(0.3, 0.0, 0.05));
        assert!((at_station(&points, 0.05, inner_width) - 0.42).abs() < 1e-12);
    }

    #[test]
    fn a_distance_is_to_the_nearest_face_edge_or_corner() {
        let triangle = [DVec3::ZERO, DVec3::X, DVec3::Y];
        assert!((triangle_distance(DVec3::new(0.25, 0.25, 0.5), triangle) - 0.5).abs() < 1e-12);
        // Adjacent to the edge on y = 0, and past the corner at the origin
        // (a 3-4-5 triangle).
        assert!((triangle_distance(DVec3::new(0.5, -2.0, 0.0), triangle) - 2.0).abs() < 1e-12);
        assert!((triangle_distance(DVec3::new(-3.0, -4.0, 0.0), triangle) - 5.0).abs() < 1e-12);
        // Past the long edge from (1, 0) to (0, 1): (1, 1) is √2/2 from it.
        let half_root_two = std::f64::consts::SQRT_2 / 2.0;
        assert!(
            (triangle_distance(DVec3::new(1.0, 1.0, 0.0), triangle) - half_root_two).abs() < 1e-12
        );
    }

    #[test]
    fn the_nearest_triangle_is_found_however_far_it_is() {
        let mesh = MeshTriangles {
            positions: vec![
                DVec3::new(-1.0, -1.0, 2.0),
                DVec3::new(1.0, -1.0, 2.0),
                DVec3::new(0.0, 1.0, 2.0),
            ],
            triangles: vec![[0, 1, 2]],
        };
        let (found, part) = nearest(&[DVec3::ZERO], std::slice::from_ref(&mesh));
        assert!((found - 2.0).abs() < 1e-12 && part == 0, "{found}");
    }

    #[test]
    fn a_measure_is_one_row_with_a_column_a_phase() {
        let mut table = Table::default();
        let bound = between(0.30, 0.31, "a test range");
        table.metres("seat width", bound, 0.304);
        table.metres("seat width", bound, 0.312);
        table.metres("unheld", Unbounded("no source"), 1.0);
        assert_eq!(
            table.markdown(&["catch", "finish"]),
            "| Measure | catch | finish | Unit | Bound | Verdict |\n|---|---|---|---|---|---|\n\
             | seat width | 0.304 | 0.312 | m | 0.3–0.31 | FAIL |\n\
             | unheld | 1.000 |  | m | none | unbounded |\n\
             \nWhere each bound comes from, or why a row has none:\n\n\
             - **seat width**: a test range\n\
             - **unheld**: no source\n"
        );
        let failing = table.failing();
        assert_eq!(failing.len(), 1);
        assert_eq!(failing[0].failures(), vec![1]);
    }

    #[test]
    fn a_bound_fails_only_outside_its_range_at_its_phases() {
        let span = between(1.59, 1.60, "test");
        // In the storage tolerance of the limit, and past it.
        assert!(!span.fails(0, 1.60 + 0.5 * STORAGE));
        assert!(span.fails(0, 1.60 + 2.0 * STORAGE));
        assert!(span.fails(0, 1.58));
        assert!(span.fails(0, f64::NAN));
        let cup = Range {
            lo: None,
            hi: Some(0.033),
            at: Phases::Only(2),
            source: "test",
        };
        assert!(!cup.fails(0, 0.2) && cup.fails(2, 0.2) && !cup.fails(2, 0.03));
        let contact = Contact {
            at: 2,
            within: 0.002,
            source: "test",
        };
        assert!(contact.fails(0, -2.0 * STORAGE) && contact.fails(2, -2.0 * STORAGE));
        assert!(!contact.fails(0, 0.02) && contact.fails(2, 0.0021));
        assert!(!contact.fails(2, 0.0019));
        assert!(!Unbounded("test").fails(0, f64::NAN));
    }

    /// A unit box with an open top, from y −0.5 to 0.5. The volume below
    /// y = 0 is 1 × 1 × 0.5. The volume below y = 0.25 is 0.75.
    #[test]
    fn the_volume_under_the_water_counts_the_skin_under_it() {
        let mut open = cuboid(DVec3::new(0.0, -0.5, 0.0), DVec3::new(1.0, 0.5, 1.0));
        let top: Vec<usize> = (0..open.triangles.len())
            .filter(|&i| {
                open.triangles[i]
                    .iter()
                    .all(|&v| open.positions[v as usize][1] > 0.4)
            })
            .collect();
        assert_eq!(top.len(), 2);
        for i in top.into_iter().rev() {
            open.triangles.remove(i);
        }
        assert!((volume_below(&open, 0.0) - 0.5).abs() < 1e-12);
        assert!((volume_below(&open, 0.25) - 0.75).abs() < 1e-12);
    }

    /// The bound of the residual is 15 % of the load: 102.81 × 0.15 = 15.42,
    /// to 0.01 kg.
    #[test]
    fn the_equilibrium_residual_is_bounded_at_15_percent_of_the_load() {
        let Range {
            lo: Some(lo),
            hi: Some(hi),
            ..
        } = bounds::EQUILIBRIUM_RESIDUAL
        else {
            panic!("a range");
        };
        assert!((hi - bounds::LOAD_KG * 0.15).abs() < 0.005, "{hi}");
        assert!((lo + hi).abs() < 1e-12, "{lo}");
    }

    /// A hull with straight sides in the span z 0..1: half-beam 0.1, draft
    /// 0.1, topside 0.1 and a 7 mm skin. The inner bottom is at −0.093. At
    /// 0.05 below the water, the inner half-width is
    /// 0.093 · (1 − 0.05 / 0.093) = 0.043.
    #[test]
    fn a_point_is_measured_against_the_inner_skin() {
        let law = HullSections {
            span: [0.0, 1.0],
            beam: [0.1, 0.0, 0.0, 0.0, 0.0, 0.0],
            waterline_share: 1.0,
            draft: 0.1,
            fullness: 1.0,
            topside: 0.1,
            flare: 1.0,
            skin: 0.007,
        };
        let near = |p: V3, want: f64| {
            let got = inner_skin_margin(&law, p).expect("held");
            assert!((got - want).abs() < 1e-12, "{p:?}: {got} not {want}");
        };
        near(DVec3::new(0.05, 0.0, 0.5), 0.043);
        near(DVec3::new(-0.095, 0.0, 0.5), -0.002);
        near(DVec3::new(0.0, -0.11, 0.5), -0.017);
        near(DVec3::new(0.02, -0.05, 0.5), 0.023);
        near(DVec3::new(0.0, 0.0, 1.1), -0.1);
        assert!(inner_skin_margin(&law, DVec3::new(0.0, 0.2, 0.5)).is_none());
    }

    #[test]
    fn a_mismatch_reports_and_never_fails() {
        let seat = Mismatch {
            lo: 0.04,
            hi: 0.06,
            source: "test",
        };
        assert!(!seat.fails(0, 0.18) && seat.misses(0.18) && !seat.misses(0.05));
        let mut table = Table::default();
        table.metres("seat", seat, 0.18);
        assert!(table.failing().is_empty());
        assert_eq!(table.0[0].verdict(), "mismatch");
    }

    /// Returns a box from `lo` to `hi` with outward faces.
    fn cuboid(lo: V3, hi: V3) -> MeshTriangles {
        let corner = |i: usize| {
            DVec3::from_array([0, 1, 2].map(|axis| {
                if i >> axis & 1 == 1 {
                    hi[axis]
                } else {
                    lo[axis]
                }
            }))
        };
        MeshTriangles {
            positions: (0..8).map(corner).collect(),
            triangles: vec![
                [0, 4, 6],
                [0, 6, 2],
                [1, 3, 7],
                [1, 7, 5],
                [0, 1, 5],
                [0, 5, 4],
                [2, 6, 7],
                [2, 7, 3],
                [0, 2, 3],
                [0, 3, 1],
                [4, 5, 7],
                [4, 7, 6],
            ],
        }
    }

    #[test]
    fn a_closed_part_holds_the_points_inside_it() {
        let cube = cuboid(DVec3::ZERO, DVec3::splat(1.0));
        assert!(is_closed(&cube));
        let solid = Solid::new(cube.clone());
        assert!(solid.contains(DVec3::new(0.3, 0.5, 0.6)));
        assert!(!solid.contains(DVec3::new(1.3, 0.5, 0.6)));
        assert!(!solid.contains(DVec3::new(0.3, 1.5, 0.6)));
        assert!(!solid.contains(DVec3::new(0.3, -0.5, 0.6)));
        // The ray from the centre goes through the diagonal of the top face,
        // which 2 triangles share. It crosses exactly one of them.
        assert!(solid.contains(DVec3::new(0.5, 0.5, 0.5)));
        let mut open = cube;
        open.triangles.pop();
        assert!(!is_closed(&open));
        assert!(Solids::new(&open).is_none());
    }

    /// A point in 2 boxes that overlap in one mesh is in the part. One
    /// odd/even count for the full mesh gives "outside".
    #[test]
    fn overlapping_pieces_are_a_union() {
        let mut part = cuboid(DVec3::ZERO, DVec3::splat(1.0));
        let other = cuboid(DVec3::new(0.5, 0.5, 0.25), DVec3::new(1.5, 1.5, 0.75));
        let base = u32::try_from(part.positions.len()).unwrap();
        part.positions.extend(other.positions);
        part.triangles
            .extend(other.triangles.iter().map(|t| t.map(|i| i + base)));
        let solids = Solids::new(&part).expect("both pieces are closed");
        assert_eq!(solids.0.len(), 2);
        let both = DVec3::new(0.75, 0.8, 0.5);
        assert!(!Solid::new(part.clone()).contains(both));
        assert!(solids.contains(both));
        assert!(
            solids.contains(DVec3::new(0.25, 0.25, 0.5))
                && solids.contains(DVec3::new(1.25, 1.25, 0.5))
        );
        assert!(!solids.contains(DVec3::new(1.25, 0.25, 0.5)));
    }

    /// A point in the stern stand of the right slide rail, where the stand
    /// and the rail overlap.
    #[test]
    fn a_point_where_a_rail_and_its_stand_overlap_is_inside() {
        let rig_shell = std::fs::read(util::repo_root().join(SHELL)).expect("the shell");
        let mesh = node_triangles(&rig_shell, &format!("{BOAT}slide-rails")).expect("the rails");
        let solids = Solids::new(&mesh).expect("closed");
        // The seat is 0.10 m above the water, not the 0.05 m of the first
        // rail position: 0.10 - 0.05 = 0.05.
        let y = -0.054 + 0.05;
        assert!(solids.contains(DVec3::new(0.0831, y, 0.1209)));
        assert!(solids.contains(DVec3::new(0.0831, y, 0.1001)));
    }

    #[test]
    fn the_floor_under_a_point_is_the_highest_face_not_far_above_it() {
        let floor = |y: f64| {
            [
                DVec3::new(-1.0, y, -1.0),
                DVec3::new(1.0, y, -1.0),
                DVec3::new(0.0, y, 1.0),
            ]
        };
        let wall = [
            DVec3::new(-1.0, 0.0, 0.5),
            DVec3::new(1.0, 0.0, 0.5),
            DVec3::new(0.0, 1.0, 0.5),
        ];
        let mesh = MeshTriangles {
            positions: [floor(0.0), floor(0.2), wall].concat(),
            triangles: vec![[0, 1, 2], [3, 4, 5], [6, 7, 8]],
        };
        // The face at 0.2 is more than 5 cm above a point at 0.1. For a point
        // at 0.18 it is the floor, and the point is 2 cm in it.
        assert_eq!(surface_under(DVec3::new(0.0, 0.1, 0.0), &mesh), Some(0.0));
        assert_eq!(surface_under(DVec3::new(0.0, 0.18, 0.0), &mesh), Some(0.2));
        assert_eq!(surface_under(DVec3::new(5.0, 0.1, 0.0), &mesh), None);
        assert!(
            (floor_gap(
                &[DVec3::new(0.0, 0.18, 0.0), DVec3::new(0.0, 0.3, 0.0)],
                &mesh
            ) + 0.02)
                .abs()
                < 1e-12
        );
    }

    #[test]
    fn the_footboard_face_is_its_broad_side_toward_the_feet() {
        // A 12 mm board with a 42° rotation about x. Its broad face points up
        // and toward the bow. Local (x, y, z) goes to
        // (x, y cos θ + z sin θ, z cos θ − y sin θ).
        let theta = 42f64.to_radians();
        let turn = |DVec3 { x, y, z }: V3| {
            DVec3::new(
                x,
                y * theta.cos() + z * theta.sin(),
                z * theta.cos() - y * theta.sin(),
            )
        };
        let mut board = cuboid(DVec3::new(-0.2, -0.012, 0.0), DVec3::new(0.2, 0.0, 0.3));
        board.positions = board.positions.into_iter().map(turn).collect();
        let face = Board::new(&board);
        assert!((face.angle() - 42.0).abs() < 1e-9, "{}", face.angle());
        // 1 cm above the face, 1 cm in it, and outside its outline.
        assert!((face.gap(&[turn(DVec3::new(0.0, 0.01, 0.15))]) - 0.01).abs() < 1e-12);
        assert!((face.gap(&[turn(DVec3::new(0.0, -0.01, 0.15))]) + 0.01).abs() < 1e-12);
        assert!(face.gap(&[turn(DVec3::new(0.0, -0.01, 0.5))]).is_infinite());
    }

    /// The parts of the shell agree with the sweep: each part of
    /// [`CLOSED_OBSTACLES`] is closed and each other leg obstacle is open.
    #[test]
    fn the_closed_parts_are_the_ones_expected() {
        let shell = std::fs::read(util::repo_root().join(SHELL)).expect("the shell");
        for name in LEG_OBSTACLES {
            let mesh = node_triangles(&shell, &format!("{BOAT}{name}")).expect(name);
            assert_eq!(
                Solids::new(&mesh).is_some(),
                CLOSED_OBSTACLES.contains(&name),
                "{name}"
            );
        }
    }

    /// Each row is in its bound. A debug build takes minutes for the full
    /// stroke, thus the test runs only in a release build.
    #[cfg_attr(
        debug_assertions,
        ignore = "a release-build test: cargo test --release -p xtask"
    )]
    #[test]
    fn the_athlete_fits_the_boat_inside_every_bound() {
        let table = tabulate().expect("the committed GLBs measure");
        let failing: Vec<&str> = table.failing().iter().map(|row| row.measure).collect();
        assert!(
            failing.is_empty(),
            "outside their bounds: {failing:?}\n{}",
            table.markdown(&PHASES.map(|(name, _)| name))
        );
    }
}
