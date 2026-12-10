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
//! Every row carries a bound and its source: a published rigging or
//! single-scull range, or a physical limit such as skin not passing into a
//! solid part. Where no honest source exists the row says why and is left
//! unbounded. A row outside its bound fails: the command prints the table,
//! names the row and exits with status 1, and the test
//! `the_athlete_fits_the_boat_inside_every_bound` fails. The phases' rows
//! are measured at the four phases; the inner-skin row at every step of the
//! stroke's 2000, the other whole-stroke rows at every [`SWEEP`]th.

// Vector arithmetic, written as the formulas read.
#![allow(clippy::many_single_char_names)]

use std::collections::HashMap;
use std::fmt::Write as _;
use std::process::ExitCode;

use rowplay_core::models::Sport;
use rowplay_core::replay::rig_pose::{RowerRigPose, SportRigPose, solve_rig_pose};
use rowplay_core::replay::stroke_model::fallback_stroke_pose;
use rowplay_viewmodel::replay::anchors::{ROW_SEAT_CARRIAGE, clone_position};
use rowplay_viewmodel::replay::athlete::{Athlete, BoneRole, Side, read_athlete};
use rowplay_viewmodel::replay::body::{BodySolver, JointPose, skin_locals};
use rowplay_viewmodel::replay::equipment::{
    oar_rotations, oar_rotations_from_yaws, quat_mul, rotate_vec, rower_seat_position,
};
use rowplay_viewmodel::replay::glb::{MeshTriangles, node_triangles};
use rowplay_viewmodel::replay::grip::{GripTable, athlete_grip_table, warped_cycle};
use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};
use rowplay_viewmodel::replay::rowing_shell::HullSections;

use crate::util::{self, Result};

type V3 = [f64; 3];

const ATHLETE: &str = "assets/replay/authored/rowplay-athlete.glb";
const SHELL: &str = "assets/replay/authored/rowing-shell.glb";
const POLE: &str = "assets/replay/authored/ski-pole.glb";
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
/// The boat's parts a leg or a foot can meet.
const LEG_OBSTACLES: [&str; 10] = [
    "gunwales",
    "cockpit-tub",
    "riggers",
    "bulkheads",
    "bow-deck",
    "stern-deck",
    "stretcher-hardware",
    "foot-stretcher",
    "heel-cups",
    "slide-rails",
];
/// The parts of [`LEG_OBSTACLES`] drawn as closed solids, which the sweep
/// holds the legs and feet out of. The others (the cockpit's open skin, the
/// bulkheads and the decks, open sheets) have no inside: the sweep names
/// them as skipped, and a part listed here that is not closed is an error,
/// not a silent skip.
const CLOSED_OBSTACLES: [&str; 6] = [
    "gunwales",
    "riggers",
    "stretcher-hardware",
    "foot-stretcher",
    "heel-cups",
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

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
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

/// The breadth across x where `mesh` meets the plane at height `y`: its
/// edges that cross the plane, cut there. NaN if none crosses.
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

/// The volume a skin bounds under the plane at height `y`, its open top
/// above the plane: the divergence theorem with the field (0, y − h, 0),
/// whose flux through the plane is zero, so only the skin under it counts.
/// Each triangle is clipped to the plane and fanned; the skin is wound
/// outward (`shell.py`, `orient_open`), and the sign is taken off so a
/// skin wound the other way reads the same.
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
                clipped.push(add(p, scale(sub(q, p), t)));
            }
        }
        for k in 1..clipped.len().saturating_sub(1) {
            let (a, b, c) = (clipped[0], clipped[k], clipped[k + 1]);
            let normal_y = cross(sub(b, a), sub(c, a))[1] / 2.0;
            flux += normal_y * ((a[1] + b[1] + c[1]) / 3.0 - h);
        }
    }
    flux.abs()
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

/// Whether `mesh` is closed: with its vertices welded by position, every
/// edge borders exactly two triangles, so each point is inside it or not.
fn is_closed(mesh: &MeshTriangles) -> bool {
    const WELD: f64 = 1e-6;
    #[allow(clippy::cast_possible_truncation)]
    let key = |i: u32| mesh.positions[i as usize].map(|c| (c / WELD).round() as i64);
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

/// Whether `p`'s plan lies on the inner side of the counter-clockwise plan
/// edge `u` → `v`, or on the edge itself when the edge is a top-left one: it
/// runs toward +z, or along x toward −x. A shared edge runs the other way in
/// its neighbour, so exactly one of the two covers it.
fn covers_side(u: V3, v: V3, p: V3) -> bool {
    let (dx, dz) = (v[0] - u[0], v[2] - u[2]);
    let side = dx * (p[2] - u[2]) - dz * (p[0] - u[0]);
    side > 0.0 || (side == 0.0 && (dz > 0.0 || (dz == 0.0 && dx < 0.0)))
}

/// A closed part as its connected pieces, each a [`Solid`]: a point is
/// inside the part when any piece holds it, so pieces that overlap (a rail
/// and the stand under it) are a union, not an odd/even count across both.
struct Solids(Vec<Solid>);

impl Solids {
    /// `None` unless every piece is closed.
    fn new(mesh: &MeshTriangles) -> Option<Self> {
        const WELD: f64 = 1e-6;
        #[allow(clippy::cast_possible_truncation)]
        let key = |i: u32| mesh.positions[i as usize].map(|c| (c / WELD).round() as i64);
        // Triangles joined through the welded vertices they share.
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

/// A closed part, its triangles filed by the plan cells (`CELL` square) that
/// their plan boxes cover, so that a point is tested against the few above
/// and below it.
struct Solid {
    mesh: MeshTriangles,
    bounds: [(f64, f64); 3],
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl Solid {
    const CELL: f64 = 0.01;

    #[allow(clippy::cast_possible_truncation)]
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

    /// Whether `p` is inside: the vertical ray up from `p` crosses an odd
    /// number of triangles. A face along the ray crosses nothing. Each
    /// triangle's plan is taken counter-clockwise and covers its interior
    /// and only its top-left edges (half-open), so a ray through an edge
    /// that two triangles share crosses one of them, not both or neither.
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

/// The height of `mesh`'s highest floor-like face under `p`, at most 5 cm
/// above it, or `None` where there is none: a face whose normal is within
/// 60° of vertical, either way up, and whose plan contains `p`'s.
fn surface_under(p: V3, mesh: &MeshTriangles) -> Option<f64> {
    let mut best: Option<f64> = None;
    for corners in &mesh.triangles {
        let [a, b, c] = corners.map(|i| mesh.positions[i as usize]);
        let normal = cross(sub(b, a), sub(c, a));
        let length = dot(normal, normal).sqrt();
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

/// A closed slab's broad face toward the feet: its outward unit normal
/// (pointing up and toward the bow) and its offset, `n · v` on the face.
/// The face is the outward-facing plane with the greatest area; the bevels
/// around it are narrow.
fn face_toward_feet(mesh: &MeshTriangles) -> (V3, f64) {
    let mut planes: HashMap<[i64; 3], (f64, V3)> = HashMap::new();
    for corners in &mesh.triangles {
        let [a, b, c] = corners.map(|i| mesh.positions[i as usize]);
        let normal = cross(sub(b, a), sub(c, a));
        let area = dot(normal, normal).sqrt() / 2.0;
        if area == 0.0 {
            continue;
        }
        let unit = scale(normal, 0.5 / area);
        if unit[1] <= 0.0 || unit[2] >= 0.0 {
            continue;
        }
        #[allow(clippy::cast_possible_truncation)]
        let key = unit.map(|c| (c * 1e3).round() as i64);
        let entry = planes.entry(key).or_insert((0.0, [0.0; 3]));
        entry.0 += area;
        entry.1 = add(entry.1, scale(unit, area));
    }
    let (_, sum) = planes
        .into_values()
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or((0.0, [f64::NAN; 3]));
    let normal = scale(sum, 1.0 / dot(sum, sum).sqrt());
    let offset = mesh
        .positions
        .iter()
        .map(|&v| dot(normal, v))
        .fold(f64::NEG_INFINITY, f64::max);
    (normal, offset)
}

/// The footboard's face toward the feet and its outline on it.
struct Board {
    normal: V3,
    offset: f64,
    /// Up the face, across the boat.
    up: V3,
    across: (f64, f64),
    along: (f64, f64),
}

impl Board {
    fn new(mesh: &MeshTriangles) -> Self {
        let (normal, offset) = face_toward_feet(mesh);
        let up = cross([1.0, 0.0, 0.0], normal);
        let along =
            mesh.positions
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| {
                    let u = dot(up, v);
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

    /// The least distance of `points` over the board's outline from its face
    /// (negative: into it).
    fn gap(&self, points: &[V3]) -> f64 {
        points
            .iter()
            .filter(|v| {
                (self.across.0..=self.across.1).contains(&v[0])
                    && (self.along.0..=self.along.1).contains(&dot(self.up, **v))
            })
            .map(|&v| dot(self.normal, v) - self.offset)
            .fold(f64::INFINITY, f64::min)
    }

    /// The face's angle from horizontal, degrees.
    fn angle(&self) -> f64 {
        self.normal[1].clamp(-1.0, 1.0).acos().to_degrees()
    }
}

/// The least height of `points` over the floor under them (negative: into
/// it).
fn floor_gap(points: &[V3], floor: &MeshTriangles) -> f64 {
    points
        .iter()
        .filter_map(|&v| surface_under(v, floor).map(|y| v[1] - y))
        .fold(f64::INFINITY, f64::min)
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
    /// The hull's section law over the cockpit, from the shell's hull node.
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
            &std::fs::read(root.join(RIGS))?,
        )?;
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
        let sections = HullSections::read(&shell)?;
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
            sections,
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
    pose_with(rig, step, None)
}

/// [`pose`], skinning only the vertices `keep` marks (the rest read as the
/// origin) when a row needs a few of them at many steps.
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
        .enumerate()
        .map(|(index, ((&vertex, indices), weights))| {
            if keep.is_some_and(|keep| !keep[index]) {
                return [0.0; 3];
            }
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

/// Storage tolerance (m): a GLB holds f32 positions, and a measure sums a few
/// of them, so a figure set exactly on a published edge (the 1.60 m span)
/// reads up to a few micrometres past it. It is far under any fit.
const STORAGE: f64 = 1e-5;

/// Which phases a bound holds at: index into [`PHASES`].
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phases {
    All,
    Only(usize),
}

/// What a row is held to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bound {
    /// A range, either side open, at some phases, and where it comes from.
    Range {
        lo: Option<f64>,
        hi: Option<f64>,
        at: Phases,
        source: &'static str,
    },
    /// Skin against a surface: never into it (at least 0 at every phase),
    /// and resting on it, at most `within` from it, at phase `at`.
    Contact {
        at: usize,
        within: f64,
        source: &'static str,
    },
    /// No honest source exists: the row is reported and held to nothing.
    Unbounded(&'static str),
    /// A published range the boat is known to miss: the row is reported
    /// against it, its verdict "mismatch" outside it, and it fails nothing.
    /// Each one names its tracking issue in its source.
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
    /// Whether `value`, measured at phase `phase`, is outside the bound.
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

    /// Whether a recorded mismatch's value is outside its range.
    fn misses(&self, value: f64) -> bool {
        match *self {
            Mismatch { lo, hi, .. } => {
                !value.is_finite() || value < lo - STORAGE || value > hi + STORAGE
            }
            _ => false,
        }
    }
}

/// One row of the table: a measure, its unit, its bound, and a value (or a
/// left / right pair) per phase.
struct Row {
    measure: &'static str,
    unit: &'static str,
    bound: Bound,
    values: Vec<Vec<f64>>,
    notes: Vec<String>,
    /// A whole-stroke row: one value, shown in its own section, not under a
    /// phase.
    over_stroke: bool,
}

impl Row {
    /// The phases where a value is outside the bound.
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

    /// A whole-stroke row: one value and a note saying where it was found.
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

    /// Left and right.
    fn pair(&mut self, measure: &'static str, unit: &'static str, bound: Bound, pair: [f64; 2]) {
        self.push(measure, unit, bound, pair.to_vec(), String::new());
    }

    /// The rows outside their bounds.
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
    /// One cell: a value or a left / right pair, and its note.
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

/// The bounds and their sources (`docs/blender-phase6-references.md`,
/// "Hero-fit bounds", has the links).
mod bounds {
    use super::{Bound, Contact, Mismatch, Phases, Range, Unbounded, at_least, at_most, between};

    pub const SHOULDER_BREADTH: Bound = Unbounded(
        "surveys (ANSUR II's bideltoid breadth) measure it standing with the arms at the sides; \
         here the arms move the deltoids, and no figure for a rowing posture is published",
    );
    pub const HIP_BREADTH: Bound = Unbounded(
        "surveys measure the seated hip breadth upright with the knees together, not in the \
         stroke's postures; the hips' clearance to the gunwales is the bound that matters",
    );
    pub const OPENING: Bound = Unbounded(
        "builders publish the waterline beam, not the opening between the gunwales; the hips' \
         clearance holds it against the athlete",
    );
    pub const HIP_CLEARANCE: Bound = at_least(
        0.0,
        "physical: the hull and its gunwales are solid. Below the gunwales' top the skin stays \
         inside their inner face; outside it, the skin stays above their top: a seated \
         rower's hips overhang the hull's sides over the gunwales",
    );
    pub const GUNWALE_OVER_SEAT: Bound = Unbounded("no published figure");
    pub const FREEBOARD: Bound = Unbounded(
        "no published figure: about 10–13 cm is judged from the reference photographs, not \
         measured. The hull floats with its load (the equilibrium residual), so its freeboard \
         follows from its sections and is not fitted",
    );
    pub const BEAM: Bound = Unbounded(
        "the hull's breadth at its sheer; builders publish the waterline beam, a different \
         breadth",
    );
    pub const HULL_BEAM: Bound = between(
        0.317,
        0.375,
        "Falcon's single-scull moulds, \"max width\" 0.317–0.375 m (0.345 and 0.347 m for its \
         7.8 m moulds), the hull without its gunwales",
    );
    pub const GUNWALE_BREADTH: Bound = between(
        0.400,
        0.440,
        "Falcon's single-scull moulds, \"gunwale max width\" 0.400–0.440 m (0.425 and 0.430 m \
         for its 7.8 m moulds); Maas's 27, 16.5 in (0.419 m) at the washbox",
    );
    pub const WATERLINE_BEAM: Bound = between(
        0.251,
        0.305,
        "the single sculls builders publish, Peinert's narrowest to Maas's widest: Peinert \
         9.9–11 in (0.251–0.279 m), Falcon's single moulds 0.258–0.300 m (its 7.8 m moulds \
         0.273–0.278 m), Maas's 27 12 in (0.305 m); Empacher's 0.26–0.28 m lie inside",
    );
    /// 15 % of the 102.81 kg load (`LOAD_KG`), either way.
    pub const EQUILIBRIUM_RESIDUAL: Bound = between(
        -15.42,
        15.42,
        "a residual, not acceptance: `shell.py` places the water where the hull's sections \
         carry the load, so this row is zero by construction, less what the drawn mesh's facets \
         differ from the sections the float solve integrates. ±15 % of the load only catches a \
         float solve that has broken. The load is World Rowing's 14 kg minimum for a single \
         (the Rule 40 bye-law's appendix as Rowing Australia's 2025 appendix quotes it; the \
         bye-law itself was not read) and 88.8 kg, Busta et al. 2023's heavyweight men (91 kg \
         at 1.899 m) scaled to this athlete's 1.876 m at their body-mass index, an estimate. \
         The acceptance is the waterline beam at that equilibrium against the builders' design \
         waterline beam",
    );
    /// The load the hull floats: the boat's 14 kg and the athlete's
    /// estimated 88.8 kg, 14 + 91 × (1.876 / 1.899)² = 102.81.
    pub const LOAD_KG: f64 =
        14.0 + 91.0 * (1.875_996_112_823 / 1.899) * (1.875_996_112_823 / 1.899);
    pub const HULL_LENGTH: Bound = between(
        7.08,
        8.645,
        "the single sculls builders publish, 7.08 m (Empacher's shortest) to 8.645 m (Dudley \
         Dix's Ultra-Heavy Vision single); Empacher's 7.78–7.92 m are for 75–90 kg. This row \
         checks only that range: the 7.8 m itself is the shell's constraint, which \
         `the_hull_is_the_7_8_m_shell` (rowing_shell.rs) holds",
    );
    pub const SEAT_WIDTH: Bound = Unbounded("no published figure");
    pub const PRESSED: Bound = Mismatch {
        lo: 0.0,
        hi: f64::INFINITY,
        source: "physical: the athlete sits on the pad, so some skin over it reaches the \
                 pad's surface under it; how far soft tissue presses in has no accessible \
                 published figure. At the catch the lowest skin floats 4.5 mm over the \
                 sitting surface: the hips bone stands a fixed 0.110 m over the pad's crest \
                 (`ROW_PELVIS_OVER_SEAT`) at every phase, so as the pelvis pitches forward \
                 its sitting bones swing up off the pad. A recorded mismatch, tracked in #259",
    };
    pub const SEAT_OVER_WATER: Bound = Mismatch {
        lo: 0.05,
        hi: 0.05,
        source: "World Rowing, Intermediate Rigging, Figure 1: the sculling seat 5 cm above \
                 the water (B), under a swivel 17 cm above the seat (A) and 22 cm above the \
                 water (C). The seat follows the floating hull and stands 0.040 m over its \
                 sheer, where the knees and calves clear the gunwales. A recorded mismatch, \
                 tracked in #259",
    };
    pub const SEAT_OVER_HEELS: Bound = Mismatch {
        lo: 0.15,
        hi: 0.18,
        source: "World Rowing coaching manual and the sculling ergonomics table, 15–18 cm \
                 (Rowing Chat: 16–18; Angus Rowboats: 15–20), from the seat's lowest point. \
                 The pad's crest stands 0.155 over the heel cups' floor and its sitting \
                 surface 0.145: the floor lies 0.04 under the water at the hull's inner skin, \
                 so the heels cannot go lower, and a higher seat would put the calves into \
                 the slide rails at the finish. A recorded mismatch, tracked in #259",
    };
    pub const RAILS: Bound = between(
        0.165,
        0.280,
        "the track widths, rail to rail centres, Carl Douglas makes its Lo-Glide seat for, \
         165–280 mm",
    );
    pub const STRETCHER: Bound = Unbounded("no published figure");
    pub const FEET: Bound = Unbounded("no published figure; the shoes on the board set it");
    pub const HEEL_IN_CUP: Bound = Range {
        lo: None,
        hi: Some(0.033),
        at: Phases::Only(2),
        source: "physical: at the finish the heel rests in its cup, its lowest skin inside \
                 the cup's 0.033 m inner radius as `shell.py` draws it. At the other phases the \
                 heels may lift",
    };
    pub const HEEL_ON_FLOOR: Bound = Contact {
        at: 2,
        within: 0.002,
        source: "physical: no skin passes into the floor, and at the finish, legs flat, the \
                 heels rest on it; 2 mm is this table's reading of \"rest\", not a published \
                 tolerance",
    };
    pub const SOLE_ON_BOARD: Bound = Contact {
        at: 2,
        within: 0.002,
        source: "physical: no skin passes into the footboard, and at the finish the soles lie \
                 on it; 2 mm is this table's reading of \"lie on\", not a published tolerance",
    };
    pub const BOARD_ANGLE: Bound = between(
        38.0,
        42.0,
        "World Rowing, Basic Rigging (coaching development programme, level 2, \
         chapter 1): a good angle of the foot stretcher is between 38 and 42 degrees",
    );
    pub const INTO_FLOOR: Bound = at_least(0.0, "physical: no skin passes into the floor");
    pub const INTO_BOARD: Bound = at_least(0.0, "physical: no skin passes into the footboard");
    pub const INSIDE: Bound = at_most(0.0, "physical: no skin passes into a solid part");
    pub const INNER_SKIN: Bound = at_least(
        0.0,
        "physical: the hull is solid from its outer skin to the cockpit's inner skin: its \
         section inset by its skin (`shell.py` `SKIN`, 7 mm), the bottom raised by the same, \
         the law the shell carries in its hull node (`replayHullSections`, \
         `rowing_shell::HullSections`), held at every step of the stroke; the bottom's \
         fullness (`FULLNESS`) is the finest that keeps the legs and feet inside it",
    );
    pub const ROLLERS: Bound = at_least(
        0.0,
        "physical: each roller rides on its rail, its contact under the wheel's centre on the \
         rail's length and width, at both ends of the seat's travel (seat z 0.26 and −0.18), \
         which bound every position between",
    );
    pub const KNEE_SPREAD: Bound = Unbounded("no published figure");
    pub const KNEE_TOP: Bound = Unbounded("no published figure");
    pub const LEG_BOAT: Bound = Unbounded(
        "an unsigned distance: it cannot tell skin outside a part from skin inside it; the \
         closed parts' row below holds the legs out of them over the whole stroke",
    );
    pub const LEG_GRIPS: Bound = Unbounded(
        "an unsigned distance: it cannot tell skin outside a grip from skin inside it, and no \
         published figure sets how near the knees pass the handles",
    );
    pub const SPAN: Bound = between(
        1.59,
        1.60,
        "British Rowing, single scull, men (Concept2: 157–161 cm)",
    );
    pub const GATE: Bound = between(
        0.16,
        0.18,
        "British Rowing, men; World Rowing's Basic Rigging measures it from the lowest point \
         of the seat, here the pad's sitting surface",
    );
    pub const SILL_OVER_WATER: Bound = Mismatch {
        lo: 0.21,
        hi: 0.23,
        source: "World Rowing, Intermediate Rigging, section 4.1: \"it is recommended that the \
                 height of the swivel above the water be 24 cm in sweep rowing boats and 22 cm \
                 in sculling boats\"; ±1 cm is this table's reading. The hull floats with its \
                 load on the finest bottom that keeps the feet inside its inner skin, and the \
                 seat stands over the sheer where the knees and calves clear the gunwales; a \
                 finer bottom would sink the rig to the bound but put the feet into the hull. \
                 A recorded mismatch, tracked in #259",
    };
    pub const INBOARD: Bound = between(0.88, 0.90, "British Rowing");
    pub const OAR_LENGTH: Bound = between(2.88, 2.90, "British Rowing");
    pub const OVERLAP_SQUARE: Bound = between(0.12, 0.20, "Concept2");
    pub const REACH: Bound = Unbounded("held through its share of the arm's length, below");
    pub const REACH_SHARE: Bound = at_most(
        1.0,
        "physical: the grip is no farther from the shoulder than the arm, shoulder to palm, \
         reaches",
    );
    pub const OVERLAP: Bound = Unbounded(
        "Concept2's overlap is with the oars square, which the row 'handle overlap, oars \
         square' holds; at a phase it follows the stroke",
    );
    pub const HANDLE_HEIGHT: Bound = Unbounded("no published figure");
    pub const SKIN_TOP: Bound =
        Unbounded("surveys' sitting height is upright; the stroke leans the trunk");
    pub const SCALE: Bound = Unbounded(
        "both terms are fixed: the athlete by ADR 0021, the hull by the 7.8 m constraint, \
         which `the_hull_is_the_7_8_m_shell` (rowing_shell.rs) holds",
    );
}

/// The rows of one phase.
#[allow(clippy::too_many_lines)]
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
    // The oar rig unturned, in its own frame (the pin at the origin).
    let unturned = |name: &str| rig.vertices(&format!("{OAR}{name}"), |v| v);
    let blade = rig.part("equipment:row:blade")?.positions;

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
    // Each hip-band vertex against the hull's solid at its own station:
    // below the gunwales' top, inside their inner face; outside that face,
    // above their top. The cockpit's skin below the sheer lies outboard of
    // the gunwales' inner face.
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
    // The seat's sitting surface: the pad's top under the sitting bones
    // (|x| 0.05–0.08, 0–0.02 ahead of the seat's origin, where the skin
    // presses deepest at mid-drive and the finish), outside the relief
    // channel and short of the front relief, at its lowest: this table's
    // reading of Basic Rigging's "lowest point of the seat"
    // (`row_equipment::SEAT_DATUM`, which rowing_shell.rs holds the drawn pad
    // to). The gate and the seat over the heels are measured from it; the
    // crest behind it is noted.
    let seat_datum = [0.05, 0.065, 0.08]
        .iter()
        .flat_map(|&x| [0.0, 0.01, 0.02].map(|z| [x, seat_top, carriage[2] + z]))
        .filter_map(|at| surface_under(at, &pad))
        .fold(f64::INFINITY, f64::min);
    table.push(
        "seat's sitting surface above the water",
        "m",
        bounds::SEAT_OVER_WATER,
        vec![seat_datum],
        format!("crest {seat_top:.4}"),
    );
    // How deep the skin over the pad presses into the pad's top under it
    // (negative: every vertex floats over the surface under it).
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
    // The heels on the floor and the soles on the footboard, each foot on
    // its own: both must rest.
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
            // The cup is a ring about a vertical axis; its centre is the
            // middle of its plan extent across and its front edge along.
            let (x0, x1) = range(&cups[side], 0);
            let centre = [f64::midpoint(x0, x1), range(&cups[side], 2).1];
            // The heel where it rests: the foot's lowest skin.
            let heel = feet[side]
                .iter()
                .min_by(|a, b| a[1].total_cmp(&b[1]))
                .copied()
                .unwrap_or([f64::NAN; 3]);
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
                triangles: rig.part(&format!("{OAR}grip"))?.triangles,
            })
        })
        .into_iter()
        .collect::<Result<_>>()?;
    table.metres(
        "leg skin to the oar grips",
        bounds::LEG_GRIPS,
        nearest(&legs, &grips).0,
    );

    // The rig as British Rowing and Concept2 measure it: pin to pin, the
    // seat's top and the water to the swivel's sill (the sleeve's lowest
    // point resting on it), the grip's end to the collar's blade side and to
    // the blade's tip.
    let locks = halves(&boat("oarlocks")?).map(|half| {
        let (x0, x1) = range(&half, 0);
        f64::midpoint(x0, x1)
    });
    let pin = clone_position("equipment:row:oar-rig", 0).map(f64::from);
    let sill = pin[1] + range(&unturned("blade-sleeve")?, 1).0;
    let handle_end = range(&unturned("handle-cap")?, 0).0;
    let inboard = range(&unturned("collar")?, 0).1 - handle_end;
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
        rowplay_viewmodel::replay::equipment::BLADE_OFFSET[0] + range(&blade, 0).1 - handle_end,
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
    table.pair("shoulder to grip, left / right", "m", bounds::REACH, reach);
    table.pair(
        "shoulder to grip over arm length, left / right",
        "",
        bounds::REACH_SHARE,
        share,
    );
    let ends = [
        centroid(&oar("handle-cap", 0)?),
        centroid(&oar("handle-cap", 1)?),
    ];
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

/// How far a point lies inside the cockpit's inner skin (negative: into the
/// hull's solid), from the law the shell carries ([`HullSections`]): the
/// hull's section inset by its skin, the bottom raised by the same. Under
/// that bottom the depth below it; outside the cockpit span the distance
/// past its end wall (negative); `None` above the sheer, where the hull has
/// no side.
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

/// A lofted part's cross-sections, keyed by z to 2 mm: each section's inner
/// faces (the left rail's greatest x, the right rail's least) and its top.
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

/// [`sections`] interpolated at `z`: the inner faces and the top, or `None`
/// off the part.
fn section_at(sections: &[(f64, f64, f64, f64)], z: f64) -> Option<(f64, f64, f64)> {
    sections
        .windows(2)
        .find(|pair| (pair[0].0..=pair[1].0).contains(&z))
        .map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let t = (z - a.0) / (b.0 - a.0);
            (
                a.1 + (b.1 - a.1) * t,
                a.2 + (b.2 - a.2) * t,
                a.3 + (b.3 - a.3) * t,
            )
        })
}

/// The whole-stroke rows that test the skin against the drawn parts sample
/// every `SWEEP`th step of the 2000; the inner-skin row runs at every step.
const SWEEP: u32 = 20;

/// The rows held over the whole stroke, not only at the four phases: the
/// legs and feet against the boat's closed parts. A part that is not closed
/// (the cockpit's open skin, the gunwales' strip) has no inside; the floor,
/// hip and seat rows hold the athlete against those.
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
    // The legs' and feet's vertices are all the inner-skin row needs.
    let leg_mask: Vec<bool> = rig
        .roles
        .iter()
        .map(|role| role.is_some_and(|role| roles.contains(&role)))
        .collect();
    for step in 0..2000 {
        // The inner skin is held at every step; the rows that test the skin
        // against the drawn parts at every `SWEEP`th.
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
    #[allow(clippy::cast_precision_loss)]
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

/// The seat origin's z at the two ends of its travel, the frame's `seatZ`:
/// 0.26 at the catch and 0.26 − 0.44 at the finish (`rig_pose`'s
/// `solve_rower`, which its tests hold to −0.18..=0.26). Every position
/// between lies between them.
const SEAT_LIMITS: [f64; 2] = [0.26, 0.26 - 0.44];

/// Each of the seat's four rollers rides on its rail at both ends of the
/// travel: the contact under the wheel's centre lies on the rail's length
/// and over its width. The least margin, in metres (negative: off the rail).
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

/// Measure every phase, then the whole stroke, into one table.
fn tabulate() -> Result<Table> {
    let rig = Rig::load()?;
    let mut table = Table::default();
    for (_, step) in PHASES {
        measure(&rig, step, &mut table)?;
    }
    sweep(&rig, &mut table)?;
    Ok(table)
}

pub fn run(args: &[String]) -> Result<ExitCode> {
    if !args.is_empty() {
        return Err("hero-fit takes no arguments".into());
    }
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
        // Within the storage tolerance of the edge, and past it.
        assert!(!span.fails(0, 1.60 + 0.5 * STORAGE));
        assert!(span.fails(0, 1.60 + 2.0 * STORAGE));
        assert!(span.fails(0, 1.58));
        assert!(span.fails(0, f64::NAN));
        // Held at the finish only.
        let cup = Range {
            lo: None,
            hi: Some(0.033),
            at: Phases::Only(2),
            source: "test",
        };
        assert!(!cup.fails(0, 0.2) && cup.fails(2, 0.2) && !cup.fails(2, 0.03));
        // Never into the surface; resting on it at the finish.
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

    /// A unit box with its top face left open, from y −0.5 to 0.5: the
    /// volume under y = 0 is 1 × 1 × 0.5, and under y = 0.25, 0.75.
    #[test]
    fn the_volume_under_the_water_counts_the_skin_under_it() {
        let mut open = cuboid([0.0, -0.5, 0.0], [1.0, 0.5, 1.0]);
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

    /// The residual's bound is 15 % of the load: 102.81 × 0.15 = 15.42,
    /// to the centigram.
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

    /// A hull 0.2 wide at the waterline over its cockpit span z 0..1, its
    /// sides straight (fullness 1, flare 1, the waterline the full beam),
    /// 0.1 deep and 0.1 high, with a 7 mm skin. At the waterline a point at
    /// x 0.05 is 0.1 − 0.007 − 0.05 = 0.043 inside the inner skin and one
    /// at x 0.095 is 0.002 into the solid; one 0.11 under the water is 0.017
    /// under the inner bottom, raised to −0.093; 0.05 under the water the
    /// inset section is 0.093 · (1 − 0.05 / 0.093) = 0.043 wide, so a point
    /// at x 0.02 is 0.023 inside; one above the sheer is not held, and one
    /// 0.1 past the stern wall reads −0.1.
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
        near([0.05, 0.0, 0.5], 0.043);
        near([-0.095, 0.0, 0.5], -0.002);
        near([0.0, -0.11, 0.5], -0.017);
        near([0.02, -0.05, 0.5], 0.023);
        near([0.0, 0.0, 1.1], -0.1);
        assert!(inner_skin_margin(&law, [0.0, 0.2, 0.5]).is_none());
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

    /// A box from `lo` to `hi`, its faces wound outward.
    fn cuboid(lo: V3, hi: V3) -> MeshTriangles {
        let corner = |i: usize| {
            [0, 1, 2].map(|axis| {
                if i >> axis & 1 == 1 {
                    hi[axis]
                } else {
                    lo[axis]
                }
            })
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
        let cube = cuboid([0.0; 3], [1.0; 3]);
        assert!(is_closed(&cube));
        let solid = Solid::new(cube.clone());
        assert!(solid.contains([0.3, 0.5, 0.6]));
        // Beside, above and below it.
        assert!(!solid.contains([1.3, 0.5, 0.6]));
        assert!(!solid.contains([0.3, 1.5, 0.6]));
        assert!(!solid.contains([0.3, -0.5, 0.6]));
        // The centre: its ray meets the top face's diagonal, which the
        // face's two triangles share. It crosses one of them, not both.
        assert!(solid.contains([0.5, 0.5, 0.5]));
        // A face missing: it has no inside.
        let mut open = cube;
        open.triangles.pop();
        assert!(!is_closed(&open));
        assert!(Solids::new(&open).is_none());
    }

    /// Two boxes that overlap, in one mesh: a point in both is inside the
    /// part. One odd/even count over both would cross two faces above it
    /// and call it outside.
    #[test]
    fn overlapping_pieces_are_a_union() {
        let mut part = cuboid([0.0; 3], [1.0; 3]);
        let other = cuboid([0.5, 0.5, 0.25], [1.5, 1.5, 0.75]);
        let base = u32::try_from(part.positions.len()).unwrap();
        part.positions.extend(other.positions);
        part.triangles
            .extend(other.triangles.iter().map(|t| t.map(|i| i + base)));
        let solids = Solids::new(&part).expect("both pieces are closed");
        assert_eq!(solids.0.len(), 2);
        let both = [0.75, 0.8, 0.5];
        assert!(!Solid::new(part.clone()).contains(both));
        assert!(solids.contains(both));
        assert!(solids.contains([0.25, 0.25, 0.5]) && solids.contains([1.25, 1.25, 0.5]));
        assert!(!solids.contains([1.25, 0.25, 0.5]));
    }

    /// The review's point in the stern stand of the right slide rail, where
    /// the stand and the rail overlap (the point it found on the earlier
    /// GLB, moved 0.14 m toward the bow with the rails, which now carry the
    /// seat carriage's offset, and up with the seat as the hull floats,
    /// 0.1155 − 0.05 = 0.0655 m).
    #[test]
    fn a_point_where_a_rail_and_its_stand_overlap_is_inside() {
        let rig_shell = std::fs::read(util::repo_root().join(SHELL)).expect("the shell");
        let mesh = node_triangles(&rig_shell, &format!("{BOAT}slide-rails")).expect("the rails");
        let solids = Solids::new(&mesh).expect("closed");
        let y = -0.054 + 0.0655;
        assert!(solids.contains([0.0831, y, 0.1209]));
        assert!(solids.contains([0.0831, y, 0.1001]));
    }

    #[test]
    fn the_floor_under_a_point_is_the_highest_face_not_far_above_it() {
        let floor = |y: f64| [[-1.0, y, -1.0], [1.0, y, -1.0], [0.0, y, 1.0]];
        let wall = [[-1.0, 0.0, 0.5], [1.0, 0.0, 0.5], [0.0, 1.0, 0.5]];
        let mesh = MeshTriangles {
            positions: [floor(0.0), floor(0.2), wall].concat(),
            triangles: vec![[0, 1, 2], [3, 4, 5], [6, 7, 8]],
        };
        // The face at 0.2 is more than 5 cm above a point at 0.1; at 0.18 it
        // is the floor, and the point is 2 cm into it.
        assert_eq!(surface_under([0.0, 0.1, 0.0], &mesh), Some(0.0));
        assert_eq!(surface_under([0.0, 0.18, 0.0], &mesh), Some(0.2));
        assert_eq!(surface_under([5.0, 0.1, 0.0], &mesh), None);
        assert!((floor_gap(&[[0.0, 0.18, 0.0], [0.0, 0.3, 0.0]], &mesh) + 0.02).abs() < 1e-12);
    }

    #[test]
    fn the_footboard_face_is_its_broad_side_toward_the_feet() {
        // A 12 mm board turned 42° about x, its broad face up and toward the
        // bow: local (x, y, z) goes to (x, y cos θ + z sin θ, z cos θ − y sin θ).
        let theta = 42f64.to_radians();
        let turn = |[x, y, z]: V3| {
            [
                x,
                y * theta.cos() + z * theta.sin(),
                z * theta.cos() - y * theta.sin(),
            ]
        };
        let mut board = cuboid([-0.2, -0.012, 0.0], [0.2, 0.0, 0.3]);
        board.positions = board.positions.into_iter().map(turn).collect();
        let face = Board::new(&board);
        assert!((face.angle() - 42.0).abs() < 1e-9, "{}", face.angle());
        // 1 cm off the face over its middle, 1 cm into it, and off its outline.
        assert!((face.gap(&[turn([0.0, 0.01, 0.15])]) - 0.01).abs() < 1e-12);
        assert!((face.gap(&[turn([0.0, -0.01, 0.15])]) + 0.01).abs() < 1e-12);
        assert!(face.gap(&[turn([0.0, -0.01, 0.5])]).is_infinite());
    }

    /// The shell's parts are drawn as the sweep expects: every part of
    /// [`CLOSED_OBSTACLES`] closed, every other leg obstacle open.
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

    /// The athlete on main against the authored shell: every row inside its
    /// bound (the table is printed on failure). Posing and skinning the
    /// athlete over the stroke takes minutes in a debug build, so the test
    /// runs only without debug assertions: `cargo test --release -p xtask`.
    /// CI's Qt-free job runs it so, like the pose budget.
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
