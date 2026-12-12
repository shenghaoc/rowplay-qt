// SPDX-License-Identifier: GPL-3.0-or-later
//! The surfaces of the grip closure, measured on the drawn equipment.
//!
//! [`super::grip::closure_options`] gives a fixed radius. The closure of the
//! athlete uses the meshes that the scene draws, with no constant radius and
//! no allowance for flesh.
//!
//! | Sport | Drawn mesh | Frame |
//! | --- | --- | --- |
//! | RowErg | `equipment:row:oar-rig:grip` (`authored/rowing-shell.glb`) | the oar rig template |
//! | SkiErg | `equipment:ski:pole-grip` (`authored/ski-pole.glb`, [`super::ski_pole`]) | the pole |
//! | BikeErg | `equipment:bike:frame-assembly:brake-hoods` (`rowplay-rigs-v3.glb`), the hood of the hand | the bike |
//!
//! # The closure frame
//!
//! The body solver puts the channel centre of the hand on the hand target
//! and the thumb-ward curl axis along the thumb-ward shaft of the equipment
//! (`super::grip::rower_grip_frames`, `super::grip::bike_grip_frames`).
//! Thus the closure axis is the line through the hand target along that
//! shaft. Each drawn point has an axial coordinate, thumb-ward from the
//! target, and two coordinates across the axis.
//!
//! # The surface
//!
//! Planes across the axis cut the mesh at stations, and `RAYS` rays from
//! the axis sample each outline. The held part is the set of connected mesh
//! parts whose cut at the hand target encloses the axis.
//!
//! A round grip is a [`GripShape::Revolution`] of the midrange radius of
//! each station, with caps at its ends. A round grip with one radius and a
//! thumb end stop ([`GripSurface::thumb_end_axial`], the RowErg handle) is a
//! [`GripShape::Cylinder`] with no ends. All other grips are
//! [`GripShape::Sections`]: the drawn outlines of the full mesh.
//!
//! The wrist refinements of the RowErg and the SkiErg turn the hand about
//! the equipment. Thus only a round surface is correct for their closure,
//! and the measurement refuses sections for these sports.
//!
//! Away from the surface, the model clearance is a distance in the station
//! plane, not the distance in space.
//!
//! # The seat
//!
//! The palm seats on the surface. The distance from the palm contact to the
//! channel centre is the seat radius plus the seat flesh of the palm
//! ([`HandFrame::channel_centre`]).

use std::collections::HashMap;

use rowplay_core::models::Sport;
use rowplay_core::replay::bike_equipment::HOOD_ROTATION_X;
use rowplay_core::replay::hand_grip::{
    GripSection, GripShape, GripSurface, HandFrame, section_basis,
};
use rowplay_core::replay::row_equipment::SCULL_GRIP_ANCHOR_FROM_END;
use rowplay_core::replay::vector::{add_scaled, cross, dot, normalize, scale, sub};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::athlete::{Athlete, Side};
use super::body::athlete_hand_frame;
use super::glb::{AssetError, MeshTriangles, node_triangles};
use super::grip::{HandChainError, athlete_hand_chains};
use super::pose::geometry::{
    BIKE_GRIP_HALF_SPAN, BIKE_GRIP_Y, BIKE_GRIP_Z, ROW_GRIP_DROP, ROW_INBOARD_CONTACT,
};

/// The mesh node of the RowErg grip, in `authored/rowing-shell.glb`.
pub(crate) const ROWER_GRIP_NODE: &str = "equipment:row:oar-rig:grip";
/// The leaf slot of the SkiErg grip, in `authored/ski-pole.glb`.
pub(crate) const SKIERG_GRIP_NODE: &str = "equipment:ski:pole-grip";
/// The mesh node of the BikeErg hoods, in `rowplay-rigs-v3.glb`.
pub(crate) const BIKE_HOOD_NODE: &str = "equipment:bike:frame-assembly:brake-hoods";

/// The tolerance for a round section (m): the maximum distance of its
/// outline from a circle about the axis.
pub(crate) const ROUND_WITHIN: f64 = 0.002;
/// The maximum axial spacing of the stations (m).
pub(crate) const STATION_SPACING: f64 = 0.001;
/// The number of rays from the axis that sample each outline.
pub(crate) const RAYS: u32 = 360;

/// The reason why a grip surface cannot be measured.
#[derive(Debug, Error, PartialEq)]
pub enum GripSurfaceError {
    /// An equipment file or a mesh cannot be read.
    #[error(transparent)]
    Asset(#[from] AssetError),
    /// The hand of the athlete has no digit chains.
    #[error(transparent)]
    Chains(#[from] HandChainError),
    /// The mesh does not give a valid surface or seat.
    #[error("the {sport:?} grip ({node}) cannot be measured: {reason}")]
    Unmeasurable {
        /// The sport.
        sport: Sport,
        /// The drawn mesh.
        node: &'static str,
        /// The failure.
        reason: String,
    },
}

/// The three drawn grips, each in the frame of its equipment. `build.rs`
/// embeds them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GripMeshes {
    /// The RowErg grip, in the frame of the oar rig template.
    pub rower: MeshTriangles,
    /// The SkiErg grip, in the frame of the pole.
    pub skierg: MeshTriangles,
    /// The two BikeErg hoods, in the frame of the bike.
    pub bike: MeshTriangles,
}

impl GripMeshes {
    /// Reads the three grips from the shell, the pole and the rig pack.
    ///
    /// # Errors
    /// Returns [`AssetError`] if a file or a node cannot be read.
    pub fn read(shell_glb: &[u8], pole_glb: &[u8], rigs_glb: &[u8]) -> Result<Self, AssetError> {
        Ok(Self {
            rower: node_triangles(shell_glb, ROWER_GRIP_NODE)?,
            skierg: node_triangles(pole_glb, SKIERG_GRIP_NODE)?,
            bike: node_triangles(rigs_glb, BIKE_HOOD_NODE)?,
        })
    }
}

/// The measured grip of one hand.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeasuredGrip {
    /// The surface that the closure uses.
    pub surface: GripSurface,
    /// The maximum distance (m), in the held part, between the drawn outline
    /// of a station and the best circle about the axis. `None` if an outline
    /// does not enclose the axis.
    pub roundness: Option<f64>,
    /// The minimum and the maximum distance (m) of the drawn outline from
    /// the axis in the held part, if the grip is round.
    pub radii: Option<[f64; 2]>,
    /// The axial extent of the measured surface (m), thumb-ward from the
    /// channel centre.
    pub extent: [f64; 2],
    /// The axial extent of the full drawn mesh (m).
    pub drawn: [f64; 2],
}

/// The measured grips of all sports for the two hands of one athlete.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GripSurfaces {
    /// The grips by sport (RowErg, SkiErg, BikeErg), then by hand (left,
    /// right). The field is public because the app compiles the table that
    /// `build.rs` writes.
    pub grips: [[MeasuredGrip; 2]; 3],
}

impl GripSurfaces {
    /// Measures the closure surface of each sport and each hand of `athlete`
    /// on the drawn grips.
    ///
    /// # Errors
    /// Returns [`GripSurfaceError`], which names the sport and the mesh, if
    /// a surface cannot be measured or a RowErg or SkiErg grip is not round.
    pub fn measure(athlete: &Athlete, meshes: &GripMeshes) -> Result<Self, GripSurfaceError> {
        let measure = |sport: Sport| -> Result<[MeasuredGrip; 2], GripSurfaceError> {
            let left = measure_grip(athlete, meshes, sport, Side::Left)?;
            let right = measure_grip(athlete, meshes, sport, Side::Right)?;
            Ok([left, right])
        };
        Ok(Self {
            grips: [
                measure(Sport::Rower)?,
                measure(Sport::Skierg)?,
                measure(Sport::Bike)?,
            ],
        })
    }

    /// Returns the measured grip for `sport` and `side`.
    #[must_use]
    pub fn grip(&self, sport: Sport, side: Side) -> &MeasuredGrip {
        let sport = match sport {
            Sport::Rower => 0,
            Sport::Skierg => 1,
            Sport::Bike => 2,
        };
        let side = match side {
            Side::Left => 0,
            Side::Right => 1,
        };
        &self.grips[sport][side]
    }
}

struct Axis {
    /// The hand target, which is the position of the channel centre.
    origin: [f64; 3],
    /// The thumb-ward shaft.
    along: [f64; 3],
    /// The roll reference across the shaft, and the shaft crossed with it.
    /// `None` for a round grip, where the roll of the hand is not fixed.
    across: Option<[[f64; 3]; 2]>,
}

impl Axis {
    fn coordinates(&self, point: [f64; 3]) -> (f64, [f64; 2]) {
        let delta = sub(point, self.origin);
        let [first, second] = self.across.unwrap_or_else(|| perpendiculars(self.along));
        (
            dot(delta, self.along),
            [dot(delta, first), dot(delta, second)],
        )
    }
}

/// On the BikeErg, the mesh is only the hood of that hand.
fn equipment(meshes: &GripMeshes, sport: Sport, side: Side) -> (Axis, MeshTriangles, &'static str) {
    match sport {
        // The two oars draw the right template. Thus the target of each
        // hand is the same template point, and the handle end is local −X.
        Sport::Rower => (
            Axis {
                origin: [-ROW_INBOARD_CONTACT, ROW_GRIP_DROP, 0.0],
                along: [-1.0, 0.0, 0.0],
                across: None,
            },
            meshes.rower.clone(),
            ROWER_GRIP_NODE,
        ),
        // The local +Z of the pole goes from its root, which the hand
        // holds, to its tip. The thumb points to the grip top.
        Sport::Skierg => (
            Axis {
                origin: [0.0, 0.0, 0.0],
                along: [0.0, 0.0, -1.0],
                across: None,
            },
            meshes.skierg.clone(),
            SKIERG_GRIP_NODE,
        ),
        // The shaft and the roll reference of `bike_grip_frames`, through
        // the hand target of `rig_targets`.
        Sport::Bike => {
            let along = [0.0, -HOOD_ROTATION_X.sin(), HOOD_ROTATION_X.cos()];
            let reference = [0.0, -HOOD_ROTATION_X.cos(), -HOOD_ROTATION_X.sin()];
            let first = normalize(add_scaled(reference, along, -dot(reference, along)));
            let hood = &meshes.bike;
            let triangles = hood
                .triangles
                .iter()
                .filter(|triangle| {
                    triangle
                        .iter()
                        .all(|&index| hood.positions[index as usize][0] * side.sign() > 0.0)
                })
                .copied()
                .collect();
            (
                Axis {
                    origin: [side.sign() * BIKE_GRIP_HALF_SPAN, BIKE_GRIP_Y, BIKE_GRIP_Z],
                    along,
                    across: Some([first, cross(along, first)]),
                },
                MeshTriangles {
                    positions: hood.positions.clone(),
                    triangles,
                },
                BIKE_HOOD_NODE,
            )
        }
    }
}

/// One mesh in the closure frame: the coordinates of each vertex, the
/// triangles with outward winding and the connected part of each triangle.
///
/// Some parts are open. A fan to the rim centroid closes each open rim, thus
/// each part encloses a volume and each cut is a closed curve.
struct Framed {
    points: Vec<(f64, [f64; 2])>,
    triangles: Vec<[usize; 3]>,
    parts: Vec<usize>,
}

impl Framed {
    fn new(mesh: &MeshTriangles, axis: &Axis) -> Self {
        // Weld the vertices that have the same position, because the
        // exporter splits them by normal and texture.
        let mut welded = HashMap::new();
        let mut positions = Vec::new();
        let root: Vec<usize> = mesh
            .positions
            .iter()
            .map(|&point| {
                *welded.entry(point.map(f64::to_bits)).or_insert_with(|| {
                    positions.push(point);
                    positions.len() - 1
                })
            })
            .collect();
        let mut triangles: Vec<[usize; 3]> = mesh
            .triangles
            .iter()
            .map(|triangle| triangle.map(|index| root[index as usize]))
            .collect();
        let mut parent: Vec<usize> = (0..positions.len()).collect();
        let find = |roots: &mut Vec<usize>, mut at: usize| {
            while roots[at] != at {
                roots[at] = roots[roots[at]];
                at = roots[at];
            }
            at
        };
        for &[a, b, c] in &triangles {
            for (x, y) in [(a, b), (b, c)] {
                let (x, y) = (find(&mut parent, x), find(&mut parent, y));
                if x != y {
                    parent[x] = y;
                }
            }
        }
        let mut parts: Vec<usize> = triangles
            .iter()
            .map(|triangle| find(&mut parent, triangle[0]))
            .collect();

        // An open edge has one triangle only. The fan has the winding
        // opposite to the open edge.
        let mut uses: HashMap<(usize, usize), (u32, [usize; 2], usize)> = HashMap::new();
        for (triangle, &part) in triangles.iter().zip(&parts) {
            for side in 0..3 {
                let (from, to) = (triangle[side], triangle[(side + 1) % 3]);
                let entry =
                    uses.entry((from.min(to), from.max(to)))
                        .or_insert((0, [from, to], part));
                entry.0 += 1;
            }
        }
        let mut open: Vec<([usize; 2], usize)> = uses
            .into_values()
            .filter(|(count, ..)| *count == 1)
            .map(|(_, edge, part)| (edge, part))
            .collect();
        open.sort_unstable();
        let mut rim: Vec<usize> = (0..positions.len()).collect();
        for &([from, to], _) in &open {
            let (x, y) = (find(&mut rim, from), find(&mut rim, to));
            if x != y {
                rim[x] = y;
            }
        }
        let mut centres: HashMap<usize, ([f64; 3], f64)> = HashMap::new();
        let mut corners: Vec<usize> = open.iter().flat_map(|(edge, _)| *edge).collect();
        corners.sort_unstable();
        corners.dedup();
        for corner in corners {
            let entry = centres
                .entry(find(&mut rim, corner))
                .or_insert(([0.0; 3], 0.0));
            entry.0 = add_scaled(entry.0, positions[corner], 1.0);
            entry.1 += 1.0;
        }
        let mut centre_index = HashMap::new();
        for ([from, to], part) in open {
            let key = find(&mut rim, from);
            let centre = *centre_index.entry(key).or_insert_with(|| {
                let (sum, count) = centres[&key];
                positions.push(scale(sum, 1.0 / count));
                positions.len() - 1
            });
            triangles.push([to, from, centre]);
            parts.push(part);
        }

        // Give each part an outward winding. A part with a negative volume
        // has an inward winding.
        let mut volume: HashMap<usize, f64> = HashMap::new();
        for (triangle, part) in triangles.iter().zip(&parts) {
            let [a, b, c] = triangle.map(|index| positions[index]);
            *volume.entry(*part).or_default() += dot(a, cross(b, c)) / 6.0;
        }
        for (triangle, part) in triangles.iter_mut().zip(&parts) {
            if volume[part] < 0.0 {
                triangle.swap(1, 2);
            }
        }
        let points = positions
            .iter()
            .map(|&point| axis.coordinates(point))
            .collect();
        Self {
            points,
            triangles,
            parts,
        }
    }

    /// The outside of the mesh is on the right of each edge.
    fn cut(&self, axial: f64, keep: &dyn Fn(usize) -> bool) -> Vec<[[f64; 2]; 2]> {
        let mut edges = Vec::new();
        for (index, triangle) in self.triangles.iter().enumerate() {
            if !keep(index) {
                continue;
            }
            let corners = triangle.map(|vertex| self.points[vertex]);
            let mut crossing = Vec::with_capacity(2);
            for side in 0..3 {
                let (from, to) = (corners[side], corners[(side + 1) % 3]);
                let (above, below) = (from.0 - axial, to.0 - axial);
                if (above < 0.0) != (below < 0.0) {
                    let along = above / (above - below);
                    crossing.push([
                        from.1[0] + along * (to.1[0] - from.1[0]),
                        from.1[1] + along * (to.1[1] - from.1[1]),
                    ]);
                }
            }
            let [start, end] = match crossing.as_slice() {
                [start, end] => [*start, *end],
                _ => continue,
            };
            let [a, b, c] = corners;
            let first = [b.0 - a.0, b.1[0] - a.1[0], b.1[1] - a.1[1]];
            let second = [c.0 - a.0, c.1[0] - a.1[0], c.1[1] - a.1[1]];
            let normal = cross(first, second);
            let run = [end[0] - start[0], end[1] - start[1]];
            if run[1] * normal[1] - run[0] * normal[2] < 0.0 {
                edges.push([end, start]);
            } else {
                edges.push([start, end]);
            }
        }
        edges
    }

    /// Returns the outline of the union of the drawn parts: the cut of each
    /// part without the segments that are in another part.
    fn outline(&self, axial: f64) -> Vec<[[f64; 2]; 2]> {
        let mut parts = self.parts.clone();
        parts.sort_unstable();
        parts.dedup();
        let cuts: Vec<_> = parts
            .iter()
            .map(|&part| self.cut(axial, &|index| self.parts[index] == part))
            .collect();
        let mut outline = Vec::new();
        for (own, cut) in cuts.iter().enumerate() {
            let others = || {
                cuts.iter()
                    .enumerate()
                    .filter(move |(other, _)| *other != own)
            };
            for &[start, end] in cut {
                let run = [end[0] - start[0], end[1] - start[1]];
                let mut breaks = vec![0.0, 1.0];
                for (_, other) in others() {
                    for &[from, to] in other {
                        if let Some(along) = crossing(start, run, from, to) {
                            breaks.push(along);
                        }
                    }
                }
                breaks.sort_by(f64::total_cmp);
                for pair in breaks.windows(2) {
                    let middle = 0.5 * (pair[0] + pair[1]);
                    let point = [start[0] + middle * run[0], start[1] + middle * run[1]];
                    if pair[1] > pair[0] && !others().any(|(_, other)| encloses(other, point)) {
                        outline.push([
                            [start[0] + pair[0] * run[0], start[1] + pair[0] * run[1]],
                            [start[0] + pair[1] * run[0], start[1] + pair[1] * run[1]],
                        ]);
                    }
                }
            }
        }
        outline
    }
}

/// Returns the fraction of `run` at which the edge from `start` crosses the
/// edge `from`→`to`. The fraction must be between 0 and 1, not at the ends.
fn crossing(start: [f64; 2], run: [f64; 2], from: [f64; 2], to: [f64; 2]) -> Option<f64> {
    let other = [to[0] - from[0], to[1] - from[1]];
    let denominator = run[0] * other[1] - run[1] * other[0];
    if denominator.abs() < f64::EPSILON * f64::EPSILON {
        return None;
    }
    let gap = [from[0] - start[0], from[1] - start[1]];
    let along = (gap[0] * other[1] - gap[1] * other[0]) / denominator;
    let on_other = (gap[0] * run[1] - gap[1] * run[0]) / denominator;
    ((0.0..=1.0).contains(&on_other) && along > 0.0 && along < 1.0).then_some(along)
}

fn encloses(edges: &[[[f64; 2]; 2]], point: [f64; 2]) -> bool {
    let moved: Vec<[[f64; 2]; 2]> = edges
        .iter()
        .map(|[start, end]| {
            [
                [start[0] - point[0], start[1] - point[1]],
                [end[0] - point[0], end[1] - point[1]],
            ]
        })
        .collect();
    encloses_axis(&moved)
}

/// Returns the distance of the last crossing of the outline along each of
/// [`RAYS`] rays from the axis, or `None` if the outline does not enclose
/// the axis.
fn silhouette(edges: &[[[f64; 2]; 2]]) -> Option<Vec<f64>> {
    (0..RAYS)
        .map(|ray| {
            let angle = std::f64::consts::TAU * f64::from(ray) / f64::from(RAYS);
            ray_exit([angle.cos(), angle.sin()], edges)
        })
        .collect()
}

fn ray_exit(direction: [f64; 2], edges: &[[[f64; 2]; 2]]) -> Option<f64> {
    let mut exit: Option<f64> = None;
    for [start, end] in edges {
        let run = [end[0] - start[0], end[1] - start[1]];
        let denominator = direction[0] * run[1] - direction[1] * run[0];
        if denominator.abs() < f64::EPSILON {
            continue;
        }
        let distance = (start[0] * run[1] - start[1] * run[0]) / denominator;
        let along = (start[0] * direction[1] - start[1] * direction[0]) / denominator;
        // A ray through a common vertex of two edges can miss the two edges
        // by a rounding error. The tolerance prevents this.
        if distance >= 0.0 && (-VERTEX_TOLERANCE..=1.0 + VERTEX_TOLERANCE).contains(&along) {
            exit = Some(exit.map_or(distance, |far: f64| far.max(distance)));
        }
    }
    exit
}

const VERTEX_TOLERANCE: f64 = 1e-9;

fn encloses_axis(edges: &[[[f64; 2]; 2]]) -> bool {
    edges
        .iter()
        .filter(|[start, end]| {
            (start[1] > 0.0) != (end[1] > 0.0)
                && start[0] + (0.0 - start[1]) / (end[1] - start[1]) * (end[0] - start[0]) > 0.0
        })
        .count()
        % 2
        == 1
}

/// The end stations are [`END_INSET`] in from the ends, because a plane
/// through the last vertices of a mesh cuts no triangle.
fn stations(low: f64, high: f64) -> Vec<f64> {
    let (low, high) = (low + END_INSET, high - END_INSET);
    let count = ((high - low) / STATION_SPACING).ceil().max(1.0);
    let mut out = Vec::new();
    let mut step = 0.0;
    while step <= count {
        out.push(low + (high - low) * step / count);
        step += 1.0;
    }
    out
}

const END_INSET: f64 = 1e-9;

fn measure_grip(
    athlete: &Athlete,
    meshes: &GripMeshes,
    sport: Sport,
    side: Side,
) -> Result<MeasuredGrip, GripSurfaceError> {
    let (axis, mesh, node) = equipment(meshes, sport, side);
    let fail = |reason: String| GripSurfaceError::Unmeasurable {
        sport,
        node,
        reason,
    };
    let framed = Framed::new(&mesh, &axis);
    if framed.triangles.is_empty() {
        return Err(fail("no triangles on this hand's side".to_owned()));
    }
    let extent_of = |keep: &dyn Fn(usize) -> bool| {
        let mut extent = [f64::INFINITY, f64::NEG_INFINITY];
        for (index, triangle) in framed.triangles.iter().enumerate() {
            if keep(index) {
                for &vertex in triangle {
                    extent[0] = extent[0].min(framed.points[vertex].0);
                    extent[1] = extent[1].max(framed.points[vertex].0);
                }
            }
        }
        extent
    };
    let drawn = extent_of(&|_| true);

    let mut held: Vec<usize> = framed.parts.clone();
    held.sort_unstable();
    held.dedup();
    held.retain(|&part| encloses_axis(&framed.cut(0.0, &|index| framed.parts[index] == part)));

    let mut round = None;
    if !held.is_empty() {
        let extent = extent_of(&|index| held.contains(&framed.parts[index]));
        let mut worst = 0.0_f64;
        let mut spread = [f64::INFINITY, f64::NEG_INFINITY];
        let mut profile = Vec::new();
        for axial in stations(extent[0], extent[1]) {
            let Some(radii) = silhouette(&framed.cut(axial, &|_| true)) else {
                worst = f64::INFINITY;
                break;
            };
            let low = radii.iter().copied().fold(f64::INFINITY, f64::min);
            let high = radii.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            worst = worst.max(0.5 * (high - low));
            spread = [spread[0].min(low), spread[1].max(high)];
            profile.push([axial, 0.5 * (low + high)]);
        }
        round = Some((worst, spread, profile, extent));
    }

    let frame = athlete_hand_frame(athlete, side);
    let thumbward = frame.thumbward(side.sign());
    let chains = athlete_hand_chains(athlete, side)?;
    let index = chains.iter().find(|chain| chain.digit == "index");
    let pinky = chains.iter().find(|chain| chain.digit == "pinky");
    if let (Some(index), Some(pinky)) = (index, pinky)
        && dot(
            sub(index.joints[0].position, pinky.joints[0].position),
            thumbward,
        ) <= 0.0
    {
        return Err(fail(
            "the hand's thumb-ward axis does not run from its pinky to its index".to_owned(),
        ));
    }
    let thumb_end_axial = (sport == Sport::Rower).then_some(SCULL_GRIP_ANCHOR_FROM_END);

    match round {
        Some((roundness, [low, high], profile, extent)) if roundness <= ROUND_WITHIN => {
            // A grip with no end stop keeps its measured ends, also if it
            // has one radius: the SkiErg grip top is the end of its body.
            let (radius, shape) = if 0.5 * (high - low) <= ROUND_WITHIN && thumb_end_axial.is_some()
            {
                (0.5 * (low + high), GripShape::Cylinder)
            } else {
                let seat = seat_on(
                    &frame,
                    thumbward,
                    |axial, _| {
                        interpolate(&profile, axial).ok_or_else(|| {
                            fail(format!(
                                "the palm's station {axial} lies outside the grip's length"
                            ))
                        })
                    },
                    &fail,
                )?;
                let shape =
                    GripShape::revolution(profile).map_err(|error| fail(error.to_string()))?;
                (seat, shape)
            };
            Ok(MeasuredGrip {
                surface: GripSurface {
                    radius,
                    shape,
                    thumb_end_axial,
                },
                roundness: Some(roundness),
                radii: Some([low, high]),
                extent,
                drawn,
            })
        }
        held_round => {
            let roundness = held_round.and_then(|(worst, ..)| worst.is_finite().then_some(worst));
            if axis.across.is_none() {
                let departs = roundness.map_or_else(
                    || "does not go round the closure's axis".to_owned(),
                    |worst| format!("departs {worst:.4} m from round about the closure's axis"),
                );
                return Err(fail(format!(
                    "the drawn section {departs}, beyond the {ROUND_WITHIN} m a closure the \
                     wrist turns about its equipment can take"
                )));
            }
            let sections: Vec<GripSection> = stations(drawn[0], drawn[1])
                .into_iter()
                .map(|axial| GripSection {
                    axial,
                    edges: framed.outline(axial),
                })
                .collect();
            if let Some(empty) = sections.iter().find(|section| section.edges.is_empty()) {
                return Err(fail(format!(
                    "the mesh has a gap across the axis at {} m",
                    empty.axial
                )));
            }
            let seat = seat_on(
                &frame,
                thumbward,
                |axial, palm| {
                    ray_exit(palm, &framed.outline(axial)).ok_or_else(|| {
                        fail(
                            "the ray from the axis toward the palm meets no drawn surface"
                                .to_owned(),
                        )
                    })
                },
                &fail,
            )?;
            let shape = GripShape::sections(sections).map_err(|error| fail(error.to_string()))?;
            Ok(MeasuredGrip {
                surface: GripSurface {
                    radius: seat,
                    shape,
                    thumb_end_axial,
                },
                roundness,
                radii: None,
                extent: drawn,
                drawn,
            })
        }
    }
}

/// Returns the seat radius: the distance of the surface from the axis in
/// the palm direction at the palm station.
///
/// The solve is a fixed-point iteration, because the radius sets the channel
/// centre, and the centre sets the palm station and the palm direction.
fn seat_on(
    frame: &HandFrame,
    thumbward: [f64; 3],
    mut distance: impl FnMut(f64, [f64; 2]) -> Result<f64, GripSurfaceError>,
    fail: &dyn Fn(String) -> GripSurfaceError,
) -> Result<f64, GripSurfaceError> {
    let mut radius = 0.0;
    let mut step = f64::INFINITY;
    for _ in 0..SEAT_ITERATIONS {
        let centre = frame.channel_centre(radius);
        let [first, second] = section_basis(centre, thumbward);
        let palm = sub(frame.palm_contact, centre);
        let axial = dot(palm, thumbward);
        let across = add_scaled(palm, thumbward, -axial);
        let length = dot(across, across).sqrt();
        let direction = if length > 0.0 {
            [dot(across, first) / length, dot(across, second) / length]
        } else {
            let away = scale(frame.channel_direction, -1.0);
            [dot(away, first), dot(away, second)]
        };
        let next = distance(axial, direction)?;
        step = (next - radius).abs();
        if step <= SEAT_TOLERANCE {
            return Ok(next);
        }
        radius = next;
    }
    Err(fail(format!(
        "the seat radius does not settle: after {SEAT_ITERATIONS} steps it still moves \
         {step:e} m, beyond the {SEAT_TOLERANCE:e} m it is taken at"
    )))
}

const SEAT_ITERATIONS: u32 = 64;
/// The maximum change of the seat radius in one stable step (m).
const SEAT_TOLERANCE: f64 = 1e-12;

fn interpolate(profile: &[[f64; 2]], axial: f64) -> Option<f64> {
    let after = profile.partition_point(|station| station[0] <= axial);
    match (
        after.checked_sub(1).and_then(|i| profile.get(i)),
        profile.get(after),
    ) {
        (Some(low), Some(high)) => {
            let span = high[0] - low[0];
            Some(low[1] + (axial - low[0]) / span * (high[1] - low[1]))
        }
        (Some(low), None) if (axial - low[0]).abs() <= f64::EPSILON => Some(low[1]),
        _ => None,
    }
}

fn perpendiculars(along: [f64; 3]) -> [[f64; 3]; 2] {
    let helper = if along[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let first = normalize(add_scaled(helper, along, -dot(helper, along)));
    [first, cross(along, first)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::athlete::read_athlete;
    use std::path::PathBuf;

    fn asset(path: &str) -> Vec<u8> {
        let full = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/replay")
            .join(path);
        std::fs::read(&full).unwrap_or_else(|error| panic!("read {}: {error}", full.display()))
    }

    fn athlete() -> Athlete {
        read_athlete(&asset("authored/rowplay-athlete.glb")).expect("the athlete")
    }

    fn meshes() -> GripMeshes {
        GripMeshes::read(
            &asset("authored/rowing-shell.glb"),
            &asset("authored/ski-pole.glb"),
            &asset("rowplay-rigs-v3.glb"),
        )
        .expect("the drawn grips")
    }

    /// Returns the distance from `point` to the triangle `[a, b, c]`
    /// (Ericson, *Real-Time Collision Detection* 5.1.5).
    fn triangle_distance(point: [f64; 3], [a, b, c]: [[f64; 3]; 3]) -> f64 {
        let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(point, a));
        let (d1, d2) = (dot(ab, ap), dot(ac, ap));
        let closest = if d1 <= 0.0 && d2 <= 0.0 {
            a
        } else {
            let bp = sub(point, b);
            let (d3, d4) = (dot(ab, bp), dot(ac, bp));
            let cp = sub(point, c);
            let (d5, d6) = (dot(ab, cp), dot(ac, cp));
            let (vc, vb, va) = (d1 * d4 - d3 * d2, d5 * d2 - d1 * d6, d3 * d6 - d5 * d4);
            if d3 >= 0.0 && d4 <= d3 {
                b
            } else if d6 >= 0.0 && d5 <= d6 {
                c
            } else if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
                add_scaled(a, ab, d1 / (d1 - d3))
            } else if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
                add_scaled(a, ac, d2 / (d2 - d6))
            } else if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
                add_scaled(b, sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6)))
            } else {
                let total = 1.0 / (va + vb + vc);
                add_scaled(add_scaled(a, ab, vb * total), ac, vc * total)
            }
        };
        let off = sub(point, closest);
        dot(off, off).sqrt()
    }

    fn modelled_crossings(surface: &GripSurface, axial: f64, ray: [f64; 2]) -> Vec<f64> {
        let at = |reach: f64| surface.clearance_at(axial, [ray[0] * reach, ray[1] * reach]);
        let mut out = Vec::new();
        let mut step = 0_u32;
        while step < 320 {
            let (mut low, mut high) = (f64::from(step) * 0.000_25, f64::from(step + 1) * 0.000_25);
            step += 1;
            let inside = at(low) <= 0.0;
            if inside == (at(high) <= 0.0) {
                continue;
            }
            for _ in 0..40 {
                let middle = 0.5 * (low + high);
                if (at(middle) <= 0.0) == inside {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            out.push(0.5 * (low + high));
        }
        out
    }

    /// Returns the value in millimetres, truncated to 0.01 mm, as the pins
    /// use it.
    fn mm(metres: f64) -> f64 {
        (metres * 100_000.0).trunc() / 100.0
    }

    #[test]
    fn a_digit_seated_on_the_model_touches_the_drawn_grip() {
        // At each sample point of the model surface, the drawn triangles must
        // be in `ROUND_WITHIN`.
        let athlete = athlete();
        let meshes = meshes();
        let surfaces = GripSurfaces::measure(&athlete, &meshes).expect("measured");
        for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
            for side in Side::BOTH {
                let grip = surfaces.grip(sport, side);
                let (axis, mesh, node) = equipment(&meshes, sport, side);
                let [first, second] = axis.across.unwrap_or_else(|| perpendiculars(axis.along));
                let triangles: Vec<[[f64; 3]; 3]> = mesh
                    .triangles
                    .iter()
                    .map(|triangle| triangle.map(|index| mesh.positions[index as usize]))
                    .collect();
                let (mut worst, mut worst_at, mut samples) = (0.0_f64, [0.0; 3], 0_u32);
                let mut axial = grip.extent[0] + 0.000_5;
                while axial < grip.extent[1] {
                    for degree in (0..360).step_by(10) {
                        let angle = f64::from(degree).to_radians();
                        let ray = [angle.cos(), angle.sin()];
                        for reach in modelled_crossings(&grip.surface, axial, ray) {
                            let point = add_scaled(
                                add_scaled(
                                    add_scaled(axis.origin, axis.along, axial),
                                    first,
                                    ray[0] * reach,
                                ),
                                second,
                                ray[1] * reach,
                            );
                            let drawn = triangles
                                .iter()
                                .map(|triangle| triangle_distance(point, *triangle))
                                .fold(f64::INFINITY, f64::min);
                            if drawn > worst {
                                worst = drawn;
                                worst_at = [axial, f64::from(degree), reach];
                            }
                            samples += 1;
                        }
                    }
                    axial += 0.002_5;
                }
                println!(
                    "{sport:?} {side:?}: {samples} samples, the drawn grip at most {:.2} mm \
                     from the model (at {worst_at:?})",
                    mm(worst)
                );
                assert!(samples >= 500, "{node}: only {samples} samples");
                assert!(
                    worst <= ROUND_WITHIN,
                    "{sport:?} {side:?}: the drawn {node} lies {worst} m from the closure's \
                     model of it, beyond the {ROUND_WITHIN} m acceptance"
                );
            }
        }
    }

    /// The length quantum of [`closure_fingerprint`] (m), which is much
    /// larger than a rounding difference between platforms.
    const FINGERPRINT_QUANTUM: f64 = 1e-6;

    /// Returns an FNV-1a fingerprint of all the values of a surface that the
    /// closure reads. Each length is an integer number of
    /// [`FINGERPRINT_QUANTUM`], thus the fingerprint is the same on all
    /// platforms.
    fn closure_fingerprint(surface: &GripSurface) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        let mut take = |value: i64| {
            for byte in value.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        };
        #[allow(clippy::cast_possible_truncation)]
        let length = |metres: f64| (metres / FINGERPRINT_QUANTUM).round() as i64;
        take(length(surface.radius));
        take(surface.thumb_end_axial.map_or(i64::MIN, length));
        match &surface.shape {
            GripShape::Cylinder => take(0),
            GripShape::Revolution(profile) => {
                take(1);
                for &[axial, radius] in profile {
                    take(length(axial));
                    take(length(radius));
                }
            }
            GripShape::Sections(sections) => {
                take(2);
                for section in sections {
                    take(length(section.axial));
                    take(i64::try_from(section.edges.len()).expect("edges"));
                    for edge in &section.edges {
                        for point in edge {
                            take(length(point[0]));
                            take(length(point[1]));
                        }
                    }
                }
            }
        }
        hash
    }

    #[test]
    fn the_measured_grips_are_pinned() {
        // This pin fails when a drawn grip changes, because the change moves
        // the hands, the arms and the wrists. Then examine them and pin them
        // again (`athlete_checks.rs` and the helper counts of the gate).
        let surfaces = GripSurfaces::measure(&athlete(), &meshes()).expect("measured");
        // Sport, node, shape, station count, seat, roundness, radii, extent
        // and drawn extent (mm).
        type Pin = (
            Sport,
            &'static str,
            &'static str,
            usize,
            f64,
            Option<f64>,
            Option<[f64; 2]>,
            [f64; 2],
            [f64; 2],
        );
        let pins: [Pin; 3] = [
            (
                Sport::Rower,
                ROWER_GRIP_NODE,
                "cylinder",
                0,
                22.35,
                Some(0.09),
                Some([21.41, 23.30]),
                [-280.00, 39.99],
                [-280.00, 39.99],
            ),
            // The drawn length truncates to 116.99 mm, because the pole
            // stores the grip in float32.
            (
                Sport::Skierg,
                SKIERG_GRIP_NODE,
                "revolution",
                115,
                15.34,
                Some(1.17),
                Some([6.75, 17.24]),
                [-80.63, 32.99],
                [-116.99, 32.99],
            ),
            (
                Sport::Bike,
                BIKE_HOOD_NODE,
                "sections",
                131,
                20.92,
                None,
                None,
                [-84.03, 45.09],
                [-84.03, 45.09],
            ),
        ];
        for (sport, node, shape, stations, seat, roundness, radii, extent, drawn) in pins {
            for side in Side::BOTH {
                let grip = surfaces.grip(sport, side);
                let (kind, count) = match &grip.surface.shape {
                    GripShape::Cylinder => ("cylinder", 0),
                    GripShape::Revolution(profile) => ("revolution", profile.len()),
                    GripShape::Sections(sections) => ("sections", sections.len()),
                };
                let measured = (
                    kind,
                    count,
                    mm(grip.surface.radius),
                    grip.roundness.map(mm),
                    grip.radii.map(|pair| pair.map(mm)),
                    grip.extent.map(mm),
                    grip.drawn.map(mm),
                );
                assert_eq!(
                    measured,
                    (shape, stations, seat, roundness, radii, extent, drawn),
                    "the drawn {node} ({sport:?}, {side:?}) is not the grip the closure was \
                     checked on. The closure measures it afresh, so its hands, arms and wrists \
                     move with it: print the new surfaces with `cargo run -p rowplay-viewmodel \
                     --example grip_surfaces`, re-take the skin distances on the drawn \
                     equipment, re-pin what moved and then this"
                );
            }
        }
        // The `closure_fingerprint` of each hand: left, then right.
        let fingerprints: [(Sport, &str, [u64; 2]); 3] = [
            (
                Sport::Rower,
                ROWER_GRIP_NODE,
                [0x0cfd_d55b_6d64_f3d6, 0x0cfd_d55b_6d64_f3d6],
            ),
            (
                Sport::Skierg,
                SKIERG_GRIP_NODE,
                [0x9860_ca3d_1265_ded0, 0x9860_ca3d_1265_ded0],
            ),
            (
                Sport::Bike,
                BIKE_HOOD_NODE,
                [0x3233_4648_62ab_8c90, 0xe2f5_7002_fc06_c363],
            ),
        ];
        let measured = fingerprints.map(|(sport, ..)| {
            Side::BOTH.map(|side| closure_fingerprint(&surfaces.grip(sport, side).surface))
        });
        for ((sport, node, pinned), measured_pair) in fingerprints.iter().zip(&measured) {
            assert_eq!(
                measured_pair,
                pinned,
                "the drawn {node} ({sport:?}) has moved a station or an outline point the \
                 closure reads by a micrometre or more, though its summary may read the same. \
                 Its hands move with it: re-take the skin record, the agreement table and the \
                 native captures, re-pin what moved \
                 (`athlete_checks.rs`, the gate's helper counts) and then this. Every sport's, \
                 measured: {}",
                measured
                    .iter()
                    .map(|[left, right]| format!("[0x{left:016x}, 0x{right:016x}]"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }

    /// Returns true if the point is in a closed part of the drawn mesh, by ray
    /// parity (Möller and Trumbore). No edge of these meshes is parallel to the
    /// ray direction.
    fn inside_drawn(framed: &Framed, axial: f64, across: [f64; 2]) -> bool {
        let lift = |(along, off_axis): (f64, [f64; 2])| [along, off_axis[0], off_axis[1]];
        let point = lift((axial, across));
        let direction = normalize([0.311, 0.547, 0.778]);
        let mut parity: HashMap<usize, bool> = HashMap::new();
        for (triangle, part) in framed.triangles.iter().zip(&framed.parts) {
            let [first, second, third] = triangle.map(|index| lift(framed.points[index]));
            let (along_first, along_second) = (sub(second, first), sub(third, first));
            let normal = cross(direction, along_second);
            let determinant = dot(along_first, normal);
            if determinant.abs() < 1e-18 {
                continue;
            }
            let offset = sub(point, first);
            let toward_second = dot(offset, normal) / determinant;
            let turned = cross(offset, along_first);
            let toward_third = dot(direction, turned) / determinant;
            let reach = dot(along_second, turned) / determinant;
            if toward_second >= 0.0
                && toward_third >= 0.0
                && toward_second + toward_third <= 1.0
                && reach > 0.0
            {
                *parity.entry(*part).or_default() ^= true;
            }
        }
        parity.values().any(|&odd| odd)
    }

    #[test]
    fn the_hood_is_signed_from_its_outside() {
        // Each segment between two crossings of the model surface must be in
        // the model only if it is in the drawn hood. The test ignores points
        // less than 1 mm from the surface.
        let athlete = athlete();
        let meshes = meshes();
        let surfaces = GripSurfaces::measure(&athlete, &meshes).expect("measured");
        for side in Side::BOTH {
            let surface = &surfaces.grip(Sport::Bike, side).surface;
            let (axis, mesh, _) = equipment(&meshes, Sport::Bike, side);
            let framed = Framed::new(&mesh, &axis);
            let mut checked = 0_u32;
            let mut axial = -0.06;
            while axial <= 0.04 {
                for degree in (0..360).step_by(15) {
                    let angle = f64::from(degree).to_radians();
                    let ray = [angle.cos(), angle.sin()];
                    let crossings = modelled_crossings(surface, axial, ray);
                    let mut ends = vec![0.0];
                    ends.extend(&crossings);
                    ends.push(0.08);
                    for pair in ends.windows(2) {
                        let reach = 0.5 * (pair[0] + pair[1]);
                        let across = [ray[0] * reach, ray[1] * reach];
                        let clearance = surface.clearance_at(axial, across);
                        if clearance.abs() < 0.001 {
                            continue;
                        }
                        assert_eq!(
                            clearance < 0.0,
                            inside_drawn(&framed, axial, across),
                            "{side:?} at {axial} m, {degree} degrees, {reach} m out: the model's \
                             clearance {clearance} m disagrees with the drawn hood"
                        );
                        checked += 1;
                    }
                }
                axial += 0.005;
            }
            assert!(checked > 500, "{checked} stretches checked");
        }
    }

    fn frustum(axis: &Axis, axial: [f64; 2], radii: [f64; 2], sides: u32) -> MeshTriangles {
        let [first, second] = perpendiculars(axis.along);
        let mut positions = Vec::new();
        for (end, radius) in axial.iter().zip(radii) {
            for side in 0..sides {
                let angle = std::f64::consts::TAU * f64::from(side) / f64::from(sides);
                let point = add_scaled(axis.origin, axis.along, *end);
                let point = add_scaled(point, first, radius * angle.cos());
                positions.push(add_scaled(point, second, radius * angle.sin()));
            }
        }
        positions.push(add_scaled(axis.origin, axis.along, axial[0]));
        positions.push(add_scaled(axis.origin, axis.along, axial[1]));
        let (low_centre, high_centre) = (2 * sides, 2 * sides + 1);
        let mut triangles = Vec::new();
        for side in 0..sides {
            let next = (side + 1) % sides;
            triangles.push([side, next, sides + next]);
            triangles.push([side, sides + next, sides + side]);
            triangles.push([low_centre, next, side]);
            triangles.push([high_centre, sides + side, sides + next]);
        }
        MeshTriangles {
            positions,
            triangles,
        }
    }

    #[test]
    fn a_round_grip_is_a_cylinder_and_a_square_one_is_refused() {
        let athlete = athlete();
        let mut meshes = meshes();
        let (axis, ..) = equipment(&meshes, Sport::Rower, Side::Right);
        meshes.rower = frustum(&axis, [-0.2, 0.05], [0.02, 0.02], 64);
        let grip = measure_grip(&athlete, &meshes, Sport::Rower, Side::Right).expect("round");
        assert_eq!(grip.surface.shape, GripShape::Cylinder);
        // The sides of a polygon are at `cos(π / sides)` of its corner radius.
        let midrange = 0.01 * (1.0 + (std::f64::consts::PI / 64.0).cos());
        assert!(
            (grip.surface.radius - midrange).abs() < 1e-6,
            "{}",
            grip.surface.radius
        );
        assert!((grip.extent[0] + 0.2).abs() < 1e-6 && (grip.extent[1] - 0.05).abs() < 1e-6);

        // The roundness of a square is more than `ROUND_WITHIN`.
        meshes.rower = frustum(&axis, [-0.2, 0.05], [0.03, 0.03], 4);
        let refused = measure_grip(&athlete, &meshes, Sport::Rower, Side::Right);
        assert!(
            matches!(
                refused,
                Err(GripSurfaceError::Unmeasurable {
                    sport: Sport::Rower,
                    node: ROWER_GRIP_NODE,
                    ..
                })
            ),
            "{refused:?}"
        );
    }

    #[test]
    fn a_skierg_grip_of_one_radius_keeps_its_top() {
        // A grip with no end stop has caps at its drawn ends. A thumb past
        // its top is not on it.
        let athlete = athlete();
        let mut meshes = meshes();
        let (axis, ..) = equipment(&meshes, Sport::Skierg, Side::Right);
        meshes.skierg = frustum(&axis, [-0.08, 0.03], [0.016, 0.016], 64);
        let grip = measure_grip(&athlete, &meshes, Sport::Skierg, Side::Right).expect("round");
        let GripShape::Revolution(profile) = &grip.surface.shape else {
            panic!("a SkiErg grip is a profile, not {:?}", grip.surface.shape);
        };
        let (first, last) = (profile[0], profile[profile.len() - 1]);
        assert!((first[0] + 0.08).abs() < 1e-6 && (last[0] - 0.03).abs() < 1e-6);
        assert!((grip.extent[0] + 0.08).abs() < 1e-6 && (grip.extent[1] - 0.03).abs() < 1e-6);
        let midrange = 0.008 * (1.0 + (std::f64::consts::PI / 64.0).cos());
        assert!((grip.surface.radius - midrange).abs() < 1e-6);
        let above = grip.surface.clearance_at(0.035, [0.0, 0.0]);
        assert!((above - 0.005).abs() < 1e-6, "{above}");
    }

    #[test]
    fn a_seat_that_does_not_settle_is_refused() {
        // A distance that alternates between two radii is not stable.
        let frame = athlete_hand_frame(&athlete(), Side::Right);
        let thumbward = frame.thumbward(Side::Right.sign());
        let fail = |reason: String| GripSurfaceError::Unmeasurable {
            sport: Sport::Skierg,
            node: SKIERG_GRIP_NODE,
            reason,
        };
        let mut calls = 0_u32;
        let swinging = seat_on(
            &frame,
            thumbward,
            |_, _| {
                calls += 1;
                Ok(if calls.is_multiple_of(2) {
                    0.015
                } else {
                    0.016
                })
            },
            &fail,
        );
        let Err(GripSurfaceError::Unmeasurable {
            sport: Sport::Skierg,
            node: SKIERG_GRIP_NODE,
            reason,
        }) = swinging
        else {
            panic!("{swinging:?}");
        };
        assert!(reason.contains("does not settle"), "{reason}");
        assert_eq!(calls, SEAT_ITERATIONS);
        let settled = seat_on(&frame, thumbward, |_, _| Ok(0.015), &fail);
        assert_eq!(settled, Ok(0.015));
    }

    #[test]
    fn a_tapering_grip_is_a_surface_of_revolution() {
        // Each end of the cone is 3 mm from one cylinder, thus the result
        // keeps the radius of each station.
        let athlete = athlete();
        let mut meshes = meshes();
        let (axis, ..) = equipment(&meshes, Sport::Skierg, Side::Right);
        meshes.skierg = frustum(&axis, [-0.08, 0.03], [0.016, 0.010], 64);
        let grip = measure_grip(&athlete, &meshes, Sport::Skierg, Side::Right).expect("round");
        let GripShape::Revolution(profile) = &grip.surface.shape else {
            panic!("a tapering grip is a profile, not {:?}", grip.surface.shape);
        };
        assert!((grip.extent[0] + 0.08).abs() < 1e-6 && (grip.extent[1] - 0.03).abs() < 1e-6);
        let half_spread = 0.016 * (1.0 - (std::f64::consts::PI / 64.0).cos()) / 2.0;
        for &[axial, radius] in profile {
            let cone = 0.016 + (axial + 0.08) / 0.11 * (0.010 - 0.016);
            assert!(
                (radius - cone).abs() <= half_spread + 1e-9,
                "{axial}: {radius} vs {cone}"
            );
        }
        assert!(grip.surface.radius > 0.010 && grip.surface.radius < 0.016);
    }

    #[test]
    fn framing_closes_every_drawn_part() {
        // The RowErg grip is closed and gets no cap. The hood lever and some
        // SkiErg parts are open.
        let meshes = meshes();
        for (sport, mesh, caps) in [
            (Sport::Rower, &meshes.rower, false),
            (Sport::Skierg, &meshes.skierg, true),
            (Sport::Bike, &meshes.bike, true),
        ] {
            let (axis, ..) = equipment(&meshes, sport, Side::Right);
            let framed = Framed::new(mesh, &axis);
            let mut edges: HashMap<(usize, usize), (i32, u32, usize)> = HashMap::new();
            for (triangle, &part) in framed.triangles.iter().zip(&framed.parts) {
                for side in 0..3 {
                    let (from, to) = (triangle[side], triangle[(side + 1) % 3]);
                    let entry = edges
                        .entry((from.min(to), from.max(to)))
                        .or_insert((0, 0, part));
                    entry.0 += if from < to { 1 } else { -1 };
                    entry.1 += 1;
                    assert_eq!(entry.2, part, "{sport:?}: an edge joins two parts");
                }
            }
            for (edge, (balance, count, _)) in &edges {
                assert!(
                    *count == 2 && *balance == 0,
                    "{sport:?}: edge {edge:?} is used {count} times"
                );
            }
            assert_eq!(
                framed.triangles.len() > mesh.triangles.len(),
                caps,
                "{sport:?}"
            );
        }
    }
}
