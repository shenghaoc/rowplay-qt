// SPDX-License-Identifier: GPL-3.0-or-later
//! The surfaces of the grip closure, measured on the drawn equipment.
//!
//! [`super::grip::closure_options`] gives a fixed radius. The closure of the
//! athlete uses the meshes that the scene draws, with no constant radius and
//! no allowance for flesh.
//!
//! | Sport | Drawn mesh | Frame |
//! | --- | --- | --- |
//! | RowErg | `row:oar-right:grip` (`authored/rowing-shell.glb`) | the frame of the right oar |
//! | SkiErg | `equipment:ski:pole-grip` (`authored/ski-pole.glb`, [`super::ski_pole`]) | the pole |
//! | BikeErg | `bike:frame:bar-tape` (`authored/bike.glb`, [`super::bike`]), the drop of the hand | the bike |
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

use glam::DVec3;
use rowplay_core::models::Sport;
use rowplay_core::replay::hand_grip::{
    FingerFlesh, GripSection, GripShape, GripSurface, HandFrame, THUMB_FLESH_POINTS,
    ThumbSkinPoint, ThumbWrapPose, ThumbWrapSearch, section_basis, solve_thumb_wrap,
};
use rowplay_core::replay::row_equipment::SCULL_GRIP_ANCHOR_FROM_END;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::athlete::{Athlete, AthleteError, AthleteSkin, Side, read_athlete_skin};
use super::bike::BikeFit;
use super::body::athlete_hand_frame;
use super::glb::{AssetError, MeshTriangles, node_triangles};
use super::grip::{HandChainError, athlete_closure_options, athlete_hand_chains, ski_grip_top};
use super::hand_flesh::{finger_backs, thumb_distal_skin, thumb_flesh, thumb_pad};
use super::pose::geometry::{ROW_GRIP_AFT, ROW_GRIP_DROP, ROW_INBOARD_CONTACT};

/// The mesh node of the RowErg grip, in `authored/rowing-shell.glb`.
pub(crate) const ROWER_GRIP_NODE: &str = "row:oar-right:grip";
/// The leaf slot of the SkiErg grip, in `authored/ski-pole.glb`.
pub(crate) const SKIERG_GRIP_NODE: &str = "equipment:ski:pole-grip";
/// The mesh node of the tape on the BikeErg drops, in `authored/bike.glb`.
pub(crate) const BIKE_GRIP_NODE: &str = super::bike::BIKE_GRIP_NODE;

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
    /// The athlete's mesh cannot be read.
    #[error(transparent)]
    Athlete(#[from] AthleteError),
    /// The SkiErg thumb finds no rest in the human range.
    #[error("the {side:?} SkiErg thumb cannot wrap the grip: {reason}")]
    ThumbWrap {
        /// The hand.
        side: Side,
        /// The failure.
        reason: &'static str,
    },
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

/// The three drawn grips, each in the frame of its equipment, and the
/// skinned mesh of the athlete for the hand ([`super::hand_flesh`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GripMeshes {
    /// The RowErg grip, in the frame of the oar rig template.
    pub rower: MeshTriangles,
    /// The SkiErg grip, in the frame of the pole.
    pub skierg: MeshTriangles,
    /// The tape of the two BikeErg drops, in the frame of the bike.
    pub bike: MeshTriangles,
    /// The markers of the bicycle.
    pub bike_fit: BikeFit,
    /// The athlete in its bind pose.
    pub athlete: AthleteSkin,
}

impl GripMeshes {
    /// Reads the three grips from the shell, the pole and the bike, and the
    /// skinned mesh from the athlete.
    ///
    /// # Errors
    /// Returns [`GripSurfaceError`] if a file or a node cannot be read.
    pub fn read(
        shell_glb: &[u8],
        pole_glb: &[u8],
        bike_glb: &[u8],
        athlete_glb: &[u8],
    ) -> Result<Self, GripSurfaceError> {
        Ok(Self {
            rower: node_triangles(shell_glb, ROWER_GRIP_NODE)?,
            skierg: node_triangles(pole_glb, SKIERG_GRIP_NODE)?,
            bike: node_triangles(bike_glb, BIKE_GRIP_NODE)?,
            bike_fit: BikeFit::read(bike_glb)?,
            athlete: read_athlete_skin(athlete_glb)?,
        })
    }
}

/// The wrapped thumb of the SkiErg on its grip, and the measures of the
/// hand that it uses ([`super::hand_flesh`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeasuredThumbWrap {
    /// The flesh on the back of each finger.
    pub finger_backs: FingerFlesh,
    /// The pad direction of the thumb in the local frame of its distal bone.
    pub pad: DVec3,
    /// The flesh of the thumb on the pad side
    /// ([`ThumbWrapSearch::flesh`]).
    pub flesh: [[f64; THUMB_FLESH_POINTS]; 3],
    /// The skin of the distal phalanx ([`ThumbWrapSearch::distal_skin`]).
    pub distal_skin: Vec<ThumbSkinPoint>,
    /// The least and the most pivot of the pole in the hand (rad), which
    /// bound the pivot in every stroke. The skin of the distal phalanx and the MCP and IP
    /// stay below the top of the grip over this range.
    pub pivots: [f64; 2],
    /// The pose of the thumb ([`solve_thumb_wrap`]).
    pub pose: ThumbWrapPose,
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
    /// The wrapped thumb: the SkiErg only.
    pub thumb_wrap: Option<MeasuredThumbWrap>,
}

/// The measured grips of all sports for the two hands of one athlete.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GripSurfaces {
    /// The grips by sport (RowErg, SkiErg, BikeErg), then by hand (left,
    /// right). The field is public because the app compiles the table that
    /// `build.rs` writes.
    pub grips: [[MeasuredGrip; 2]; 3],
    /// The markers of the bicycle, which give the BikeErg contacts.
    pub bike: BikeFit,
}

impl GripSurfaces {
    /// Measures the closure surface of each sport and each hand of `athlete`
    /// on the drawn grips, and the SkiErg thumbs that wrap their grips.
    ///
    /// # Errors
    /// Returns [`GripSurfaceError`], which names the sport and the mesh, if
    /// a surface cannot be measured, a RowErg or SkiErg grip is not round,
    /// or a SkiErg thumb finds no wrap.
    pub fn measure(athlete: &Athlete, meshes: &GripMeshes) -> Result<Self, GripSurfaceError> {
        let (surfaces, ski_thumb_wraps) = Self::measure_ski_thumb_wraps_apart(athlete, meshes)?;
        ski_thumb_wraps?;
        Ok(surfaces)
    }

    /// Measures as [`Self::measure`] does, but returns the failure of a
    /// SkiErg thumb wrap apart from the surfaces. A SkiErg hand without a
    /// wrap keeps the ordinary thumb closure
    /// ([`MeasuredGrip::thumb_wrap`] is `None`). Thus a tool that reads
    /// only another sport, such as `cargo xtask hero-fit`, does not stop on
    /// a SkiErg pose.
    ///
    /// # Errors
    /// Returns [`GripSurfaceError`] if a surface cannot be measured or a
    /// RowErg or SkiErg grip is not round.
    pub fn measure_ski_thumb_wraps_apart(
        athlete: &Athlete,
        meshes: &GripMeshes,
    ) -> Result<(Self, Result<(), GripSurfaceError>), GripSurfaceError> {
        let measure = |sport: Sport| -> Result<[MeasuredGrip; 2], GripSurfaceError> {
            let left = measure_grip(athlete, meshes, sport, Side::Left)?;
            let right = measure_grip(athlete, meshes, sport, Side::Right)?;
            Ok([left, right])
        };
        let mut skierg = measure(Sport::Skierg)?;
        let mut ski_thumb_wraps = Ok(());
        for (grip, side) in skierg.iter_mut().zip([Side::Left, Side::Right]) {
            match measure_thumb_wrap(athlete, &meshes.athlete, side, grip) {
                Ok(wrap) => grip.thumb_wrap = Some(wrap),
                // The first failure is the one that is reported.
                Err(error) => ski_thumb_wraps = ski_thumb_wraps.and(Err(error)),
            }
        }
        let surfaces = Self {
            grips: [measure(Sport::Rower)?, skierg, measure(Sport::Bike)?],
            bike: meshes.bike_fit,
        };
        Ok((surfaces, ski_thumb_wraps))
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
    origin: DVec3,
    /// The thumb-ward shaft.
    along: DVec3,
    /// The roll reference across the shaft, and the shaft crossed with it.
    /// `None` for a round grip, where the roll of the hand is not fixed.
    across: Option<[DVec3; 2]>,
}

impl Axis {
    fn coordinates(&self, point: DVec3) -> (f64, [f64; 2]) {
        let delta = point - self.origin;
        let [first, second] = self.across.unwrap_or_else(|| perpendiculars(self.along));
        (delta.dot(self.along), [delta.dot(first), delta.dot(second)])
    }
}

/// On the BikeErg, the mesh is only the taped drop of that hand.
fn equipment(meshes: &GripMeshes, sport: Sport, side: Side) -> (Axis, MeshTriangles, &'static str) {
    match sport {
        // The grip is round, thus the right oar is the measure of the two
        // hands. The handle end is local −X on each oar.
        Sport::Rower => (
            Axis {
                origin: DVec3::new(-ROW_INBOARD_CONTACT, ROW_GRIP_DROP, ROW_GRIP_AFT),
                along: DVec3::NEG_X,
                across: None,
            },
            meshes.rower.clone(),
            ROWER_GRIP_NODE,
        ),
        // The local +Z of the pole goes from its root, which the hand
        // holds, to its tip. The thumb points to the grip top.
        Sport::Skierg => (
            Axis {
                origin: DVec3::ZERO,
                along: DVec3::NEG_Z,
                across: None,
            },
            meshes.skierg.clone(),
            SKIERG_GRIP_NODE,
        ),
        // The shaft and the roll reference of `bike_grip_frames`, through
        // the grip marker of the side. The mesh is the tape of the two
        // drops, thus only the triangles of the side are measured.
        Sport::Bike => {
            let fit = &meshes.bike_fit;
            let along = fit.drop_axis(side);
            let reference = super::grip::bike_roll_reference(side);
            let first = (reference + along * (-reference.dot(along))).normalize_or_zero();
            let tape = &meshes.bike;
            let triangles = tape
                .triangles
                .iter()
                .filter(|triangle| {
                    triangle
                        .iter()
                        .all(|&index| tape.positions[index as usize][0] * side.sign() > 0.0)
                })
                .copied()
                .collect();
            let s = usize::from(side == Side::Right);
            (
                Axis {
                    origin: DVec3::from(fit.grips[s]),
                    along,
                    across: Some([first, along.cross(first)]),
                },
                MeshTriangles {
                    positions: tape.positions.clone(),
                    triangles,
                },
                BIKE_GRIP_NODE,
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
                *welded
                    .entry(point.to_array().map(f64::to_bits))
                    .or_insert_with(|| {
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
        let mut centres: HashMap<usize, (DVec3, f64)> = HashMap::new();
        let mut corners: Vec<usize> = open.iter().flat_map(|(edge, _)| *edge).collect();
        corners.sort_unstable();
        corners.dedup();
        for corner in corners {
            let entry = centres
                .entry(find(&mut rim, corner))
                .or_insert((DVec3::ZERO, 0.0));
            entry.0 += positions[corner] * 1.0;
            entry.1 += 1.0;
        }
        let mut centre_index = HashMap::new();
        for ([from, to], part) in open {
            let key = find(&mut rim, from);
            let centre = *centre_index.entry(key).or_insert_with(|| {
                let (sum, count) = centres[&key];
                positions.push(sum * (1.0 / count));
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
            *volume.entry(*part).or_default() += a.dot(b.cross(c)) / 6.0;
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
            let first = DVec3::new(b.0 - a.0, b.1[0] - a.1[0], b.1[1] - a.1[1]);
            let second = DVec3::new(c.0 - a.0, c.1[0] - a.1[0], c.1[1] - a.1[1]);
            let normal = first.cross(second);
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
                for &[a, b] in breaks.array_windows() {
                    let middle = 0.5 * (a + b);
                    let point = [start[0] + middle * run[0], start[1] + middle * run[1]];
                    if b > a && !others().any(|(_, other)| encloses(other, point)) {
                        outline.push([
                            [start[0] + a * run[0], start[1] + a * run[1]],
                            [start[0] + b * run[0], start[1] + b * run[1]],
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
            // Only the held parts: a strap is not a surface for the palm.
            let held_cut = framed.cut(axial, &|index| held.contains(&framed.parts[index]));
            let Some(radii) = silhouette(&held_cut) else {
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
        && (index.joints[0].position - pinky.joints[0].position).dot(thumbward) <= 0.0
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
                thumb_wrap: None,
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
                thumb_wrap: None,
            })
        }
    }
}

/// Measures the hand of `side` and solves its thumb that wraps the SkiErg
/// `grip`. The top of the grip is the top of its measured extent.
fn measure_thumb_wrap(
    athlete: &Athlete,
    skin: &AthleteSkin,
    side: Side,
    grip: &MeasuredGrip,
) -> Result<MeasuredThumbWrap, GripSurfaceError> {
    let fail = |reason| GripSurfaceError::ThumbWrap { side, reason };
    let backs = finger_backs(athlete, skin, side)
        .ok_or_else(|| fail("the back of a finger cannot be measured"))?;
    let pad = thumb_pad(athlete, skin, side).ok_or_else(|| fail("the pad cannot be measured"))?;
    let flesh = thumb_flesh(athlete, skin, side, pad)
        .ok_or_else(|| fail("the flesh of the thumb cannot be measured"))?;
    let distal_skin = thumb_distal_skin(athlete, skin, side)
        .ok_or_else(|| fail("the skin of the thumb tip cannot be measured"))?;
    let frame = athlete_hand_frame(athlete, side);
    let chains = athlete_hand_chains(athlete, side)?;
    let distal = chains
        .iter()
        .find(|chain| chain.digit == "thumb")
        .and_then(|chain| chain.joints.get(2))
        .ok_or_else(|| fail("the hand has no thumb"))?
        .quaternion;
    let options = athlete_closure_options(athlete, Sport::Skierg, side, frame, &chains, grip);
    let grip_top = ski_grip_top(athlete, side, frame, grip)?;
    let pivots = grip_top.pivots;
    let search = ThumbWrapSearch {
        pad: distal * pad,
        finger_backs: backs,
        flesh,
        distal_skin: distal_skin.clone(),
        grip_top,
    };
    let report = solve_thumb_wrap(&chains, &options, frame, &search).ok_or_else(|| {
        fail("no pose in the human range wraps the front of the grip clear of it")
    })?;
    Ok(MeasuredThumbWrap {
        finger_backs: backs,
        pad,
        flesh,
        distal_skin,
        pivots,
        pose: report.pose,
    })
}

/// Returns the seat radius: the distance of the surface from the axis in
/// the palm direction at the palm station.
///
/// The solve is a fixed-point iteration, because the radius sets the channel
/// centre, and the centre sets the palm station and the palm direction.
fn seat_on(
    frame: &HandFrame,
    thumbward: DVec3,
    mut distance: impl FnMut(f64, [f64; 2]) -> Result<f64, GripSurfaceError>,
    fail: &dyn Fn(String) -> GripSurfaceError,
) -> Result<f64, GripSurfaceError> {
    let mut radius = 0.0;
    let mut step = f64::INFINITY;
    for _ in 0..SEAT_ITERATIONS {
        let centre = frame.channel_centre(radius);
        let [first, second] = section_basis(centre, thumbward);
        let palm = frame.palm_contact - centre;
        let axial = palm.dot(thumbward);
        let across = palm + thumbward * (-axial);
        let length = across.dot(across).sqrt();
        let direction = if length > 0.0 {
            [across.dot(first) / length, across.dot(second) / length]
        } else {
            let away = frame.channel_direction * -1.0;
            [away.dot(first), away.dot(second)]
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

fn perpendiculars(along: DVec3) -> [DVec3; 2] {
    let helper = if along.x.abs() < 0.9 {
        DVec3::X
    } else {
        DVec3::Y
    };
    let first = (helper + along * (-helper.dot(along))).normalize_or_zero();
    [first, along.cross(first)]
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
            &asset("authored/bike.glb"),
            &asset("authored/rowplay-athlete.glb"),
        )
        .expect("the drawn grips")
    }

    /// A SkiErg thumb without a wrap is a SkiErg failure. The strict
    /// measure refuses it, as the app build does. The other measure returns
    /// it apart: the RowErg and BikeErg grips are the same, and the body
    /// solver accepts the surfaces, as `cargo xtask hero-fit` needs.
    #[test]
    fn a_skierg_thumb_without_a_wrap_does_not_stop_the_other_sports() {
        use crate::replay::body::BodySolver;
        let athlete = athlete();
        let whole = meshes();
        let measured = GripSurfaces::measure(&athlete, &whole).expect("the grip surfaces");
        // Without faces, the hand cannot be measured.
        let mut meshes = whole;
        meshes.athlete.triangles.clear();
        let refused = GripSurfaces::measure(&athlete, &meshes);
        assert!(
            matches!(
                refused,
                Err(GripSurfaceError::ThumbWrap {
                    side: Side::Left,
                    ..
                })
            ),
            "{refused:?}"
        );
        let (surfaces, wraps) = GripSurfaces::measure_ski_thumb_wraps_apart(&athlete, &meshes)
            .expect("the grip surfaces");
        assert!(
            matches!(wraps, Err(GripSurfaceError::ThumbWrap { .. })),
            "{wraps:?}"
        );
        for side in Side::BOTH {
            for sport in [Sport::Rower, Sport::Bike] {
                assert_eq!(
                    surfaces.grip(sport, side),
                    measured.grip(sport, side),
                    "{sport:?} {side:?}"
                );
            }
            let ski = surfaces.grip(Sport::Skierg, side);
            assert!(ski.thumb_wrap.is_none(), "{side:?}");
            assert_eq!(
                ski.surface,
                measured.grip(Sport::Skierg, side).surface,
                "{side:?}"
            );
        }
        BodySolver::new(&athlete, surfaces).expect("the body solver");
    }

    /// Returns the distance from `point` to the triangle `[a, b, c]`
    /// (Ericson, *Real-Time Collision Detection* 5.1.5).
    fn triangle_distance(point: DVec3, [a, b, c]: [DVec3; 3]) -> f64 {
        let (ab, ac, ap) = (b - a, c - a, point - a);
        let (d1, d2) = (ab.dot(ap), ac.dot(ap));
        let closest = if d1 <= 0.0 && d2 <= 0.0 {
            a
        } else {
            let bp = point - b;
            let (d3, d4) = (ab.dot(bp), ac.dot(bp));
            let cp = point - c;
            let (d5, d6) = (ab.dot(cp), ac.dot(cp));
            let (vc, vb, va) = (d1 * d4 - d3 * d2, d5 * d2 - d1 * d6, d3 * d6 - d5 * d4);
            if d3 >= 0.0 && d4 <= d3 {
                b
            } else if d6 >= 0.0 && d5 <= d6 {
                c
            } else if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
                a + ab * (d1 / (d1 - d3))
            } else if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
                a + ac * (d2 / (d2 - d6))
            } else if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
                b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)))
            } else {
                let total = 1.0 / (va + vb + vc);
                (a + ab * (vb * total)) + ac * (vc * total)
            }
        };
        let off = point - closest;
        off.dot(off).sqrt()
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
                let triangles: Vec<[DVec3; 3]> = mesh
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
                            let point = ((axis.origin + axis.along * axial)
                                + first * (ray[0] * reach))
                                + second * (ray[1] * reach);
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
                "revolution",
                305,
                22.40,
                Some(0.11),
                Some([17.61, 23.30]),
                [-263.99, 39.99],
                [-263.99, 39.99],
            ),
            (
                Sport::Skierg,
                SKIERG_GRIP_NODE,
                "revolution",
                137,
                15.76,
                Some(0.15),
                Some([8.33, 16.0]),
                [-101.99, 34.0],
                [-101.99, 34.0],
            ),
            (
                Sport::Bike,
                BIKE_GRIP_NODE,
                "sections",
                181,
                13.0,
                None,
                None,
                [-110.2, 69.0],
                [-110.2, 69.0],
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
                [0xdb12_f0d3_51e8_0ff4, 0xdb12_f0d3_51e8_0ff4],
            ),
            (
                Sport::Skierg,
                SKIERG_GRIP_NODE,
                [0x6399_9225_9adc_81b7, 0x6399_9225_9adc_81b7],
            ),
            (
                Sport::Bike,
                BIKE_GRIP_NODE,
                [0x9cce_c7ff_ba6b_026e, 0xf27b_16f9_395c_b308],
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
        let lift = |(along, off_axis): (f64, [f64; 2])| DVec3::new(along, off_axis[0], off_axis[1]);
        let point = lift((axial, across));
        let direction = DVec3::new(0.311, 0.547, 0.778).normalize_or_zero();
        let mut parity: HashMap<usize, bool> = HashMap::new();
        for (triangle, part) in framed.triangles.iter().zip(&framed.parts) {
            let [first, second, third] = triangle.map(|index| lift(framed.points[index]));
            let (along_first, along_second) = (second - first, third - first);
            let normal = direction.cross(along_second);
            let determinant = along_first.dot(normal);
            if determinant.abs() < 1e-18 {
                continue;
            }
            let offset = point - first;
            let toward_second = offset.dot(normal) / determinant;
            let turned = offset.cross(along_first);
            let toward_third = direction.dot(turned) / determinant;
            let reach = along_second.dot(turned) / determinant;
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
    fn the_drop_is_signed_from_its_outside() {
        // Each segment between two crossings of the model surface must be in
        // the model only if it is in the drawn drop. The test ignores points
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
                    for &[a, b] in ends.array_windows() {
                        let reach = 0.5 * (a + b);
                        let across = [ray[0] * reach, ray[1] * reach];
                        let clearance = surface.clearance_at(axial, across);
                        if clearance.abs() < 0.001 {
                            continue;
                        }
                        assert_eq!(
                            clearance < 0.0,
                            inside_drawn(&framed, axial, across),
                            "{side:?} at {axial} m, {degree} degrees, {reach} m out: the model's \
                             clearance {clearance} m disagrees with the drawn drop"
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
                let point = axis.origin + axis.along * (*end);
                let point = point + first * (radius * angle.cos());
                positions.push(point + second * (radius * angle.sin()));
            }
        }
        positions.push(axis.origin + axis.along * axial[0]);
        positions.push(axis.origin + axis.along * axial[1]);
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
        // Each drawn grip is closed and gets no cap.
        let meshes = meshes();
        for (sport, mesh, caps) in [
            (Sport::Rower, &meshes.rower, false),
            (Sport::Skierg, &meshes.skierg, false),
            (Sport::Bike, &meshes.bike, false),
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
