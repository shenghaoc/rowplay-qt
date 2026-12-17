// SPDX-License-Identifier: GPL-3.0-or-later
//! The hand of the athlete, measured on its mesh for the SkiErg thumb.
//!
//! The thumb of the SkiErg wraps the pole and rests on the backs of the
//! index and middle fingers (`rowplay_core::replay::hand_grip::solve_thumb_wrap`).
//! That needs two measurements that the athlete contract does not hold. Both
//! are made on the bind pose of the skinned mesh, on the triangles of one
//! digit: those whose three vertices are weighted more than half to the
//! helpers of that digit.
//!
//! - **The back flesh of each finger.** The contract gives the flesh on the
//!   palm side. The flesh on the back is the distance from the bone axis to
//!   the first exit of a ray along the local +Z of the bone, which is the
//!   back of the finger: each fingernail faces within 33° of it. The stations
//!   are those of the palm side: the head of the intermediate bone, the head
//!   of the distal bone, and for the pad the largest depth along the distal
//!   bone to the tip.
//! - **The pad of the thumb.** The bone roll of the rig is not the anatomy:
//!   the local +Z of the thumb bones is 74° to 78° from the thumbnail. The
//!   GLB carries no face sets and no nail material, thus the measure is by
//!   geometry: the flesh round the distal bone is deeper on the pad than on
//!   the nail. The pad direction is the first harmonic of the flesh depth on
//!   72 rays round the distal bone at four stations along it. In the source
//!   `.blend`, it is within 7.3° (right) and 0.2° (left) of the normal of
//!   the nail face set.
//! - **The flesh of the thumb.** The distance from the bone axis to the
//!   skin along the pad direction, made square to each bone, at
//!   [`THUMB_FLESH_POINTS`] points of each thumb bone from its joint to the
//!   next joint or the tip. The proximal half of the metacarpal is in the
//!   thenar flesh and is not measured: its values are zero.
//! - **The skin of the distal phalanx.** The vertices of the distal phalanx
//!   that bound its skin, with their weights to the thumb bones, which keep
//!   the tip and the pad below the top of the grip.

use glam::{DMat3, DVec3};
use rowplay_core::replay::hand_grip::{
    FingerFlesh, StationFlesh, THUMB_FLESH_POINTS, ThumbSkinPoint,
};

use super::athlete::{Athlete, AthleteSkin, Digit, Segment, Side};

/// The stations of the pad measure, as fractions of the tip length.
const PAD_STATIONS: [f64; 4] = [0.3, 0.45, 0.6, 0.75];
/// The rays round the bone at each station of the pad measure.
const PAD_RAYS: u32 = 72;
/// The stations along the distal bone of the back pad measure.
const BACK_PAD_STATIONS: u32 = 64;

/// The triangles of one digit and the bind frame of each of its bones.
struct DigitMesh<'a> {
    skin: &'a AthleteSkin,
    triangles: Vec<[u32; 3]>,
    /// The bind origin and the bind X, Y and Z of each bone, proximal first.
    bones: [(DVec3, DMat3); 3],
    tip: f64,
}

impl<'a> DigitMesh<'a> {
    fn new(athlete: &Athlete, skin: &'a AthleteSkin, side: Side, digit: Digit) -> Option<Self> {
        let mut helpers = [0_usize; 3];
        let mut bones = [(DVec3::ZERO, DMat3::IDENTITY); 3];
        for (stage, segment) in [Segment::Proximal, Segment::Intermediate, Segment::Distal]
            .into_iter()
            .enumerate()
        {
            let joint = athlete.helper(side, Some(digit), segment)?;
            helpers[stage] = joint;
            let bind = athlete.joints[joint].inverse_bind.inverse();
            bones[stage] = (
                bind.w_axis.truncate(),
                DMat3::from_cols(
                    bind.x_axis.truncate().normalize(),
                    bind.y_axis.truncate().normalize(),
                    bind.z_axis.truncate().normalize(),
                ),
            );
        }
        let on_digit = |vertex: u32| -> f64 {
            let at = vertex as usize;
            skin.joints[at]
                .iter()
                .zip(skin.weights[at])
                .filter(|(joint, _)| helpers.contains(&(**joint as usize)))
                .map(|(_, weight)| f64::from(weight))
                .sum()
        };
        let triangles = skin
            .triangles
            .iter()
            .filter(|triangle| triangle.iter().all(|&vertex| on_digit(vertex) > 0.5))
            .copied()
            .collect();
        Some(Self {
            skin,
            triangles,
            bones,
            tip: *athlete.hands.get(side).tip_lengths.get(digit),
        })
    }

    /// Returns the distance along `direction` from `origin` to the point
    /// where the ray leaves the digit, if it does.
    fn exit(&self, origin: DVec3, direction: DVec3) -> Option<f64> {
        let mut nearest: Option<(f64, bool)> = None;
        for triangle in &self.triangles {
            let [first, second, third] =
                triangle.map(|vertex| self.skin.positions[vertex as usize]);
            let (edge, other) = (second - first, third - first);
            let normal_part = direction.cross(other);
            let det = edge.dot(normal_part);
            if det.abs() <= 1e-18 {
                continue;
            }
            let inverse = 1.0 / det;
            let from = origin - first;
            let along_edge = inverse * from.dot(normal_part);
            let turn = from.cross(edge);
            let along_other = inverse * direction.dot(turn);
            let distance = inverse * other.dot(turn);
            if along_edge >= 0.0
                && along_other >= 0.0
                && along_edge + along_other <= 1.0
                && distance > 0.0
                && nearest.is_none_or(|(best, _)| distance < best)
            {
                nearest = Some((distance, edge.cross(other).dot(direction) > 0.0));
            }
        }
        nearest.and_then(|(distance, leaves)| leaves.then_some(distance))
    }
}

/// Measures the back flesh of each finger of one hand. Returns `None` if a
/// helper is absent or a ray does not leave its finger.
#[must_use]
pub fn finger_backs(athlete: &Athlete, skin: &AthleteSkin, side: Side) -> Option<FingerFlesh> {
    let finger = |digit: Digit| -> Option<StationFlesh> {
        let mesh = DigitMesh::new(athlete, skin, side, digit)?;
        let depth = |stage: usize, along: f64| {
            let (origin, axes) = mesh.bones[stage];
            mesh.exit(origin + axes.y_axis * along, axes.z_axis)
        };
        let pad = (0..=BACK_PAD_STATIONS)
            .filter_map(|k| depth(2, mesh.tip * f64::from(k) / f64::from(BACK_PAD_STATIONS)))
            .reduce(f64::max)?;
        Some(StationFlesh {
            intermediate: depth(1, 0.0)?,
            distal: depth(2, 0.0)?,
            pad,
        })
    };
    Some(FingerFlesh {
        index: finger(Digit::Index)?,
        middle: finger(Digit::Middle)?,
        ring: finger(Digit::Ring)?,
        pinky: finger(Digit::Pinky)?,
    })
}

/// Measures the pad direction of the thumb of one hand, in the local frame
/// of its distal bone. Returns `None` if a helper is absent or the flesh has
/// no first harmonic.
#[must_use]
pub fn thumb_pad(athlete: &Athlete, skin: &AthleteSkin, side: Side) -> Option<DVec3> {
    let mesh = DigitMesh::new(athlete, skin, side, Digit::Thumb)?;
    let (origin, axes) = mesh.bones[2];
    let (mut cosine, mut sine) = (0.0, 0.0);
    for station in PAD_STATIONS {
        for ray in 0..PAD_RAYS {
            // From the local −Z (0) toward the local +X (a quarter turn).
            let angle = std::f64::consts::TAU * f64::from(ray) / f64::from(PAD_RAYS);
            let direction = axes.x_axis * angle.sin() - axes.z_axis * angle.cos();
            let depth = mesh
                .exit(origin + axes.y_axis * (mesh.tip * station), direction)
                .unwrap_or(0.0);
            cosine += depth * angle.cos();
            sine += depth * angle.sin();
        }
    }
    if cosine.hypot(sine) <= f64::EPSILON {
        return None;
    }
    let angle = sine.atan2(cosine);
    Some(DVec3::new(angle.sin(), 0.0, -angle.cos()))
}

/// Measures the flesh of the thumb of one hand on the pad side, with the pad
/// direction `pad` in the local frame of the distal bone ([`thumb_pad`]).
/// Returns `None` if a helper is absent or a ray does not leave the thumb.
#[must_use]
pub fn thumb_flesh(
    athlete: &Athlete,
    skin: &AthleteSkin,
    side: Side,
    pad: DVec3,
) -> Option<[[f64; THUMB_FLESH_POINTS]; 3]> {
    let mesh = DigitMesh::new(athlete, skin, side, Digit::Thumb)?;
    let pad = mesh.bones[2].1 * pad;
    let mut flesh = [[0.0; THUMB_FLESH_POINTS]; 3];
    for (stage, row) in flesh.iter_mut().enumerate() {
        let (origin, axes) = mesh.bones[stage];
        let end = mesh
            .bones
            .get(stage + 1)
            .map_or(origin + axes.y_axis * mesh.tip, |(next, _)| *next);
        let bone = (end - origin).normalize();
        let direction = (pad - bone * pad.dot(bone)).normalize();
        for (point, value) in row.iter_mut().enumerate() {
            let along = point as f64 / (THUMB_FLESH_POINTS - 1) as f64;
            if stage == 0 && along < 0.5 {
                continue;
            }
            *value = mesh.exit(origin + (end - origin) * along, direction)?;
        }
    }
    Some(flesh)
}

/// The directions of the support measure of the distal skin.
const SKIN_DIRECTIONS: u32 = 400;

/// Measures the skin of the distal phalanx of the thumb of one hand: the
/// vertices weighted more than half to its helper that are the farthest in
/// one of [`SKIN_DIRECTIONS`] directions spread over the sphere, with their
/// weights to the three thumb bones. These bound the skin in every
/// direction, the tip and the pad included. Returns `None` if a helper is
/// absent or no vertex is weighted to the bone.
#[must_use]
pub fn thumb_distal_skin(
    athlete: &Athlete,
    skin: &AthleteSkin,
    side: Side,
) -> Option<Vec<ThumbSkinPoint>> {
    let mut helpers = [0_usize; 3];
    for (stage, segment) in [Segment::Proximal, Segment::Intermediate, Segment::Distal]
        .into_iter()
        .enumerate()
    {
        helpers[stage] = athlete.helper(side, Some(Digit::Thumb), segment)?;
    }
    let mesh = DigitMesh::new(athlete, skin, side, Digit::Thumb)?;
    let (origin, axes) = mesh.bones[2];
    let points: Vec<ThumbSkinPoint> = (0..skin.positions.len())
        .filter_map(|vertex| {
            let mut weights = [0.0; 3];
            for (joint, weight) in skin.joints[vertex].iter().zip(skin.weights[vertex]) {
                if let Some(bone) = helpers.iter().position(|&helper| helper == *joint as usize) {
                    weights[bone] += f64::from(weight);
                }
            }
            (weights[2] > 0.5).then(|| ThumbSkinPoint {
                at: axes.transpose() * (skin.positions[vertex] - origin),
                weights,
            })
        })
        .collect();
    if points.is_empty() {
        return None;
    }
    // A Fibonacci lattice on the sphere.
    let golden = std::f64::consts::PI * (3.0 - 5.0_f64.sqrt());
    let mut farthest: Vec<usize> = (0..SKIN_DIRECTIONS)
        .map(|k| {
            let height = 1.0 - 2.0 * (f64::from(k) + 0.5) / f64::from(SKIN_DIRECTIONS);
            let ring = (1.0 - height * height).sqrt();
            let turn = golden * f64::from(k);
            let direction = DVec3::new(ring * turn.cos(), height, ring * turn.sin());
            (0..points.len())
                .max_by(|&a, &b| {
                    points[a]
                        .at
                        .dot(direction)
                        .total_cmp(&points[b].at.dot(direction))
                })
                .unwrap_or(0)
        })
        .collect();
    farthest.sort_unstable();
    farthest.dedup();
    Some(farthest.into_iter().map(|vertex| points[vertex]).collect())
}
