// SPDX-License-Identifier: GPL-3.0-or-later
//! Geometry-closure hand grip (Phase 7): the port of the web's
//! `handGrip.ts`. Solves, once per hand at install time, the per-digit
//! flexion/opposition poses that close a hand's helper chain around a held
//! piece of equipment (a scull rubber with a thumb stop, a pole, a brake
//! hood), with signed contact reports.
//!
//! The solver is pure geometry over hand-local rest-space digit chains —
//! the chains are *input data* (collected from the athlete's helper rest
//! transforms by the view-model), so this
//! module stays Qt-free and I/O-free like the rest of `rowplay-core`.
//! Evaluation order mirrors the web module (ported by reading its source).

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A point or direction in hand-local space.
pub type Vec3 = [f64; 3];
/// A rotation quaternion, `[x, y, z, w]`.
pub type Quat = [f64; 4];

/// One athlete's hand geometry, in its hand joint's basis. The web hero's
/// is [`HandFrame::legacy`], from the constants below; the modelled athlete
/// carries its own, measured on its source's bones, in its contract.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandFrame {
    /// Unsigned finger curl axis; handedness signs it thumbward.
    pub curl_axis: Vec3,
    /// Actual palm surface landmark.
    pub palm_contact: Vec3,
    /// Outward normal of the palm surface.
    pub palm_normal: Vec3,
    /// Wrist-to-middle-metacarpal direction.
    pub long_axis: Vec3,
    /// Palm-to-held-channel direction (distinct from the palm's surface normal).
    pub channel_direction: Vec3,
    /// Signed palm-seat allowance added to the equipment radius, metres.
    pub seat_flesh: f64,
}

impl HandFrame {
    /// The web hero's unchanged geometry, for golden fixtures and old evidence.
    #[must_use]
    pub fn legacy(side: f64) -> Self {
        let sign = side_sign(side);
        let direction = hand_palm_normal_in();
        Self {
            curl_axis: hand_curl_axis(side),
            palm_contact: [
                sign * HAND_PALM_CONTACT[0],
                HAND_PALM_CONTACT[1],
                HAND_PALM_CONTACT[2],
            ],
            palm_normal: hand_palm_normal_out(side),
            long_axis: hand_long_axis(side),
            channel_direction: [sign * direction[0], direction[1], direction[2]],
            seat_flesh: hand_grip_seat_flesh(),
        }
    }

    /// The held equipment's centre in this hand's local coordinates.
    #[must_use]
    pub fn channel_centre(self, radius: f64) -> Vec3 {
        add_scaled(
            self.palm_contact,
            self.channel_direction,
            self.seat_flesh + radius,
        )
    }

    /// Curl axis signed from pinky to thumb.
    #[must_use]
    pub fn thumbward(self, side: f64) -> Vec3 {
        scale(self.curl_axis, side_sign(side))
    }
}

/// Fitted hand curl axis (right hand; mirrors on Y/Z per side).
pub const HAND_CURL_AXIS: Vec3 = [-0.61, 0.16, 0.77];
/// Fitted SkiErg fist channel centre (right hand, hand-local).
pub const HAND_FIST_CENTRE: Vec3 = [0.0393, -0.0088, 0.0142];
/// Fitted fist channel radius: the circle the closed SkiErg fist's helpers
/// sit on around the 0.016 m rendered rubber.
pub const HAND_FIST_RADIUS: f64 = 0.0169;
/// The reference grip radius the fist was measured against.
pub const HAND_FIST_REFERENCE_GRIP_RADIUS: f64 = 0.016;
/// Authored palm-surface contact point (right hand) — the right hand's
/// contact offset in the web hero's contract, pinned here so the channel model and the
/// contact solver cannot drift onto two different palms.
pub const HAND_PALM_CONTACT: Vec3 = [0.08, -0.01, 0.035];
/// Outward palm normal measured from the web hero's bind geometry (right
/// hand; x mirrors per side). This is a separate measurement from
/// [`hand_palm_normal_in`] — the construction ray used to seat a cylinder
/// inside the hand — and describes the palm's true facing, which the wrist
/// tilt refinement preserves.
pub const HAND_PALM_NORMAL_OUT: Vec3 = [-0.1052, -0.8513, 0.514];
/// Hand long axis — wrist origin toward the middle-finger root.
pub const HAND_LONG_AXIS: Vec3 = [0.926, 0.105, 0.363];
/// Palm-cup carrying posture the grip channel was fitted under: rotation
/// about the finger carrier helper's (`*Fingers`) local Y applied before
/// curling.
pub const HAND_CLOSURE_CUP: f64 = 0.14;
/// Full-fist anatomical maxima (MCP ~90°, PIP ~110°, DIP ~80°).
pub const FINGER_STAGE_LIMITS: [f64; 3] = [1.57, 1.92, 1.4];
/// Thumb MCP/IP anatomical maxima (~60/80°).
pub const THUMB_STAGE_LIMITS: [f64; 3] = [1.0, 1.25, 1.35];
/// Digit-pad flesh calibrated from the rig's own approved envelope
/// (0.0169 − 0.016): a helper sits ~0.9 mm off the equipment it presses.
pub const DEFAULT_DIGIT_FLESH: f64 = HAND_FIST_RADIUS - HAND_FIST_REFERENCE_GRIP_RADIUS;
/// Axial allowance for a thumb pressing a flat handle end (the pad under the
/// estimated tip, not the tip itself).
pub const THUMB_END_PAD_ALLOWANCE: f64 = 0.0095;
/// Stage-flexion sweep resolution for emergence bracketing.
pub const CLOSURE_EMERGE_SAMPLES: u32 = 24;
/// Grid resolution of the opt-in final-pose enclosure search.
pub const WRAP_GRID_STEPS: u32 = 16;
/// Final helper points may compress into a held surface by at most 0.5 mm.
pub const WRAP_MAX_PENETRATION: f64 = 0.0005;
/// `contact` is a band around the surface, not an exact landing.
const CONTACT_BAND: f64 = 0.004;
/// Bisection iterations per stage refinement (28 ≈ limit/2^28 precision).
const BISECT_ITERATIONS: u32 = 28;

/// Inward palm normal of the right hand: palm contact toward the fitted
/// fist centre. Both endpoints are pinned measurements of the shipped rig.
pub fn hand_palm_normal_in() -> Vec3 {
    let direction = [
        HAND_FIST_CENTRE[0] - HAND_PALM_CONTACT[0],
        HAND_FIST_CENTRE[1] - HAND_PALM_CONTACT[1],
        HAND_FIST_CENTRE[2] - HAND_PALM_CONTACT[2],
    ];
    normalize(direction)
}

/// Distance from the palm skin to the surface of a held cylinder.
pub fn hand_grip_seat_flesh() -> f64 {
    distance(HAND_PALM_CONTACT, HAND_FIST_CENTRE) - HAND_FIST_RADIUS
}

/// Outward palm normal of the shipped bind geometry (web
/// `handPalmNormalOut`): the measured [`HAND_PALM_NORMAL_OUT`], mirrored on
/// x per side and normalised. Distinct from the negated construction ray:
/// the authored hand bone's metacarpal arch puts the geometric palm facing
/// well off the palm-contact→fist-centre axis.
#[must_use]
pub fn hand_palm_normal_out(side: f64) -> Vec3 {
    let mirror = side.signum();
    let mirror = if mirror == 0.0 { 1.0 } else { mirror };
    normalize([
        mirror * HAND_PALM_NORMAL_OUT[0],
        HAND_PALM_NORMAL_OUT[1],
        HAND_PALM_NORMAL_OUT[2],
    ])
}

/// Hand-local centre of the channel that a cylinder of `radius` occupies
/// when held: the palm contact pushed inward by seat flesh plus the radius.
/// x mirrors by side.
#[must_use]
pub fn hand_channel_centre(radius: f64, side: f64) -> Vec3 {
    let seat = hand_grip_seat_flesh() + radius;
    let mirror = side.signum();
    let mirror = if mirror == 0.0 { 1.0 } else { mirror };
    [
        (HAND_PALM_CONTACT[0] + hand_palm_normal_in()[0] * seat) * mirror,
        HAND_PALM_CONTACT[1] + hand_palm_normal_in()[1] * seat,
        HAND_PALM_CONTACT[2] + hand_palm_normal_in()[2] * seat,
    ]
}

/// Hand-local curl axis, mirrored the way the shipped rig mirrors hands.
#[must_use]
pub fn hand_curl_axis(side: f64) -> Vec3 {
    let mirror = side.signum();
    let mirror = if mirror == 0.0 { 1.0 } else { mirror };
    normalize([
        HAND_CURL_AXIS[0],
        HAND_CURL_AXIS[1] * mirror,
        HAND_CURL_AXIS[2] * mirror,
    ])
}

/// Thumb-ward curl axis: the curl axis signed from the pinky side toward the
/// thumb/index side, so a stopped handle's thumb end is deterministic.
#[must_use]
pub fn hand_curl_axis_thumbward(side: f64) -> Vec3 {
    let mirror = side.signum();
    let mirror = if mirror == 0.0 { 1.0 } else { mirror };
    scale(hand_curl_axis(side), mirror)
}

/// Hand long axis — wrist origin toward the middle-finger root — measured
/// from the web hero's helper rest transforms (right hand; x mirrors).
#[must_use]
pub fn hand_long_axis(side: f64) -> Vec3 {
    let mirror = side.signum();
    let mirror = if mirror == 0.0 { 1.0 } else { mirror };
    normalize([
        mirror * HAND_LONG_AXIS[0],
        HAND_LONG_AXIS[1],
        HAND_LONG_AXIS[2],
    ])
}

// --- minimal vector / quaternion algebra ---------------------------------

pub(crate) fn sub(left: Vec3, right: Vec3) -> Vec3 {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}

pub(crate) fn add(left: Vec3, right: Vec3) -> Vec3 {
    [left[0] + right[0], left[1] + right[1], left[2] + right[2]]
}

pub(crate) fn dot(left: Vec3, right: Vec3) -> f64 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

pub(crate) fn cross(left: Vec3, right: Vec3) -> Vec3 {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}

pub(crate) fn length(vector: Vec3) -> f64 {
    dot(vector, vector).sqrt()
}

pub(crate) fn distance(left: Vec3, right: Vec3) -> f64 {
    length(sub(left, right))
}

pub(crate) fn scale(vector: Vec3, factor: f64) -> Vec3 {
    [vector[0] * factor, vector[1] * factor, vector[2] * factor]
}

pub(crate) fn add_scaled(base: Vec3, direction: Vec3, factor: f64) -> Vec3 {
    [
        base[0] + direction[0] * factor,
        base[1] + direction[1] * factor,
        base[2] + direction[2] * factor,
    ]
}

pub(crate) fn normalize(vector: Vec3) -> Vec3 {
    let len = length(vector);
    if len == 0.0 {
        return vector;
    }
    scale(vector, 1.0 / len)
}

/// Quaternion for a rotation of `angle` about the unit-ish axis `axis`
/// (three.js `setFromAxisAngle` normalises the axis).
pub(crate) fn axis_angle(axis: Vec3, angle: f64) -> Quat {
    let axis = normalize(axis);
    let half = angle / 2.0;
    let s = half.sin();
    [axis[0] * s, axis[1] * s, axis[2] * s, half.cos()]
}

pub(crate) fn quat_mul(left: Quat, right: Quat) -> Quat {
    [
        left[3] * right[0] + left[0] * right[3] + left[1] * right[2] - left[2] * right[1],
        left[3] * right[1] - left[0] * right[2] + left[1] * right[3] + left[2] * right[0],
        left[3] * right[2] + left[0] * right[1] - left[1] * right[0] + left[2] * right[3],
        left[3] * right[3] - left[0] * right[0] - left[1] * right[1] - left[2] * right[2],
    ]
}

pub(crate) fn quat_conjugate(quaternion: Quat) -> Quat {
    [
        -quaternion[0],
        -quaternion[1],
        -quaternion[2],
        quaternion[3],
    ]
}

pub(crate) fn quat_inverse(quaternion: Quat) -> Quat {
    let norm_sq = quaternion[0] * quaternion[0]
        + quaternion[1] * quaternion[1]
        + quaternion[2] * quaternion[2]
        + quaternion[3] * quaternion[3];
    scale4(quat_conjugate(quaternion), 1.0 / norm_sq)
}

pub(crate) fn scale4(quaternion: Quat, factor: f64) -> Quat {
    [
        quaternion[0] * factor,
        quaternion[1] * factor,
        quaternion[2] * factor,
        quaternion[3] * factor,
    ]
}

pub(crate) fn quat_rotate(quaternion: Quat, vector: Vec3) -> Vec3 {
    // v' = q * v * q^-1 (expanded; equivalent to three's applyQuaternion).
    let [qx, qy, qz, qw] = quaternion;
    let ix = qw * vector[0] + qy * vector[2] - qz * vector[1];
    let iy = qw * vector[1] + qz * vector[0] - qx * vector[2];
    let iz = qw * vector[2] + qx * vector[1] - qy * vector[0];
    let iw = -qx * vector[0] - qy * vector[1] - qz * vector[2];
    [
        ix * qw + iw * -qx + iy * -qz - iz * -qy,
        iy * qw + iw * -qy + iz * -qx - ix * -qz,
        iz * qw + iw * -qz + ix * -qy - iy * -qx,
    ]
}

// --- solver data model ----------------------------------------------------

/// One joint of a digit chain, in hand-local rest space.
#[derive(Debug, Clone, PartialEq)]
pub struct DigitJoint {
    /// The helper's name (`athleteLeftIndexProximal`, …).
    pub helper: String,
    /// Rest position relative to the hand bone.
    pub position: Vec3,
    /// Rest orientation relative to the hand bone.
    pub quaternion: Quat,
}

/// One digit's joint chain, proximal→distal, in hand-local rest space.
#[derive(Debug, Clone, PartialEq)]
pub struct HandDigitChain {
    /// `index` | `middle` | `ring` | `pinky` | `thumb`.
    pub digit: &'static str,
    /// Joints proximal→distal.
    pub joints: Vec<DigitJoint>,
    /// Estimated distal-tip length beyond the last joint (m).
    pub tip_length: f64,
    /// The `*Fingers` palm-cup helper the chain hangs under, when present
    /// (thumbs parent the hand directly and carry no cup node).
    pub cup_node: Option<DigitJoint>,
}

/// The held equipment: its surface about the closure's axis ([`GripShape`]),
/// the radius the palm seats it at, and an optional signed axial flat-end
/// coordinate for the thumb to press.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GripSurface {
    /// The equipment's distance from the channel axis under the palm (m):
    /// the channel centre lies this far plus the palm's seat flesh from the
    /// palm contact. For a [`GripShape::Cylinder`] it is the cylinder's
    /// radius, the web's model: the rendered rubber, shaft or hood body,
    /// *not* the hand's fist radius. The solver adds the digits' flesh
    /// itself, so passing the fist channel radius would double-count it and
    /// seat the axis too deep in the palm.
    pub radius: f64,
    /// The surface the digits close on.
    pub shape: GripShape,
    /// Signed axial coordinate along the thumb-ward channel axis of a flat
    /// handle end for the thumb to press (`None` for continuous shafts).
    pub thumb_end_axial: Option<f64>,
}

/// The held equipment's surface about the closure's axis: the channel axis
/// through the channel centre, thumb-ward positive, as the closure works.
///
/// A modelled athlete's surfaces are measured on the drawn equipment (the
/// view-model's `grip_surface`); the web's are cylinders.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub enum GripShape {
    /// A cylinder of [`GripSurface::radius`] about the axis, without ends.
    #[default]
    Cylinder,
    /// Round sections whose radius changes along the axis: `[axial,
    /// radius]` stations in ascending axial order. Between stations the
    /// radius runs linearly; the surface ends in a flat cap at the first and
    /// the last station.
    Revolution(GripStations<[f64; 2]>),
    /// Sections that are not round: the drawn outline at stations in
    /// ascending axial order. Between stations the signed distance runs
    /// linearly; the surface ends in a flat cap at the first and the last.
    Sections(GripStations<GripSection>),
}

impl GripShape {
    /// A [`Self::Revolution`] of `profile`.
    ///
    /// # Errors
    /// [`GripShapeError`] when `profile` has fewer than two stations.
    pub fn revolution(profile: Vec<[f64; 2]>) -> Result<Self, GripShapeError> {
        GripStations::new(profile).map(Self::Revolution)
    }

    /// A [`Self::Sections`] of `sections`.
    ///
    /// # Errors
    /// [`GripShapeError`] when `sections` has fewer than two stations.
    pub fn sections(sections: Vec<GripSection>) -> Result<Self, GripShapeError> {
        GripStations::new(sections).map(Self::Sections)
    }
}

/// The stations of a [`GripShape::Revolution`] or a [`GripShape::Sections`]:
/// at least two, so that the surface has a length to interpolate along and
/// a cap at each end. Built with [`GripStations::new`] or deserialised, and
/// refused with fewer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<T>", into = "Vec<T>")]
#[serde(bound(
    serialize = "T: Station + Clone + Serialize",
    deserialize = "T: Station + Deserialize<'de>"
))]
pub struct GripStations<T>(Vec<T>);

/// One station of a [`GripStations`] list.
pub trait Station {
    /// The [`GripShape`] variant whose stations these are, for errors.
    const SHAPE: &'static str;
}

impl Station for [f64; 2] {
    const SHAPE: &'static str = "Revolution";
}

impl Station for GripSection {
    const SHAPE: &'static str = "Sections";
}

/// Why a grip shape's stations are refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("a {shape} grip shape needs at least two stations, and this one has {count}")]
pub struct GripShapeError {
    /// The [`GripShape`] variant.
    pub shape: &'static str,
    /// How many stations it was given.
    pub count: usize,
}

impl<T: Station> GripStations<T> {
    /// The stations, in ascending axial order.
    ///
    /// # Errors
    /// [`GripShapeError`] naming the shape when there are fewer than two.
    pub fn new(stations: Vec<T>) -> Result<Self, GripShapeError> {
        if stations.len() < 2 {
            return Err(GripShapeError {
                shape: T::SHAPE,
                count: stations.len(),
            });
        }
        Ok(Self(stations))
    }
}

impl<T: Station> TryFrom<Vec<T>> for GripStations<T> {
    type Error = GripShapeError;

    fn try_from(stations: Vec<T>) -> Result<Self, Self::Error> {
        Self::new(stations)
    }
}

impl<T> From<GripStations<T>> for Vec<T> {
    fn from(stations: GripStations<T>) -> Self {
        stations.0
    }
}

impl<'a, T> IntoIterator for &'a GripStations<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<T> std::ops::Deref for GripStations<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.0
    }
}

/// One station of a [`GripShape::Sections`] surface.
///
/// Its coordinates are taken across the axis along [`section_basis`]: the
/// first along the channel's direction from the hand's origin, the second
/// along the thumb-ward axis crossed with the first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GripSection {
    /// Axial coordinate of the station along the thumb-ward axis, from the
    /// channel centre (m).
    pub axial: f64,
    /// The drawn outline's edges in the station's plane, each from its first
    /// point to its second with the equipment's outside on its right.
    pub edges: Vec<[[f64; 2]; 2]>,
}

impl GripSurface {
    /// Signed distance from the surface of a point at `axial` along the
    /// thumb-ward axis from the channel centre and at `across` in the
    /// [`section_basis`] (m, negative inside): the closure's clearance of a
    /// bone point before its flesh. A cylinder's and a profile's depend on
    /// the distance across alone.
    #[must_use]
    pub fn clearance_at(&self, axial: f64, across: [f64; 2]) -> f64 {
        let radial = across[0].hypot(across[1]);
        match &self.shape {
            GripShape::Cylinder => radial - self.radius,
            GripShape::Revolution(profile) => revolution_clearance(profile, axial, radial),
            GripShape::Sections(sections) => sections_clearance(sections, axial, across),
        }
    }
}

impl GripShape {
    /// The finest axial spacing of the shape's stations: the resolution a
    /// phalanx is sampled at across it. `None` for a cylinder, whose
    /// clearance over a segment is exact.
    #[must_use]
    pub fn resolution(&self) -> Option<f64> {
        let axials: Vec<f64> = match self {
            Self::Cylinder => return None,
            Self::Revolution(profile) => profile.iter().map(|station| station[0]).collect(),
            Self::Sections(sections) => sections.iter().map(|section| section.axial).collect(),
        };
        axials
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .filter(|step| *step > 0.0)
            .reduce(f64::min)
    }
}

/// The two directions across the channel axis a [`GripSection`]'s
/// coordinates are taken along, in the hand's own frame: the channel
/// centre's direction from the hand's origin, made perpendicular to the
/// thumb-ward axis, and the axis crossed with it.
///
/// It is the direction the hand's roll about its equipment resolves (`wrist`
/// `orient_hand_with_frame` without a palm roll vector), so a surface
/// measured with the equipment's roll reference as the first coordinate
/// lands on the hand's.
#[must_use]
pub fn section_basis(channel_centre: Vec3, thumbward: Vec3) -> [Vec3; 2] {
    let axis = normalize(thumbward);
    let across = normalize(add_scaled(channel_centre, axis, -dot(channel_centre, axis)));
    [across, cross(axis, across)]
}

/// Signed distance of a point from a surface of revolution, from its axial
/// and radial coordinates: radial outside, the nearer cap's depth inside,
/// and the cap's rim or face beyond an end.
fn revolution_clearance(profile: &[[f64; 2]], axial: f64, radial: f64) -> f64 {
    let (Some(first), Some(last)) = (profile.first(), profile.last()) else {
        return f64::INFINITY;
    };
    if axial > last[0] {
        return beyond_cap(axial - last[0], radial - last[1]);
    }
    if axial < first[0] {
        return beyond_cap(first[0] - axial, radial - first[1]);
    }
    let after = profile
        .partition_point(|station| station[0] <= axial)
        .clamp(1, profile.len() - 1);
    let (low, high) = (profile[after - 1], profile[after]);
    let span = high[0] - low[0];
    let radius = if span > 0.0 {
        low[1] + (axial - low[0]) / span * (high[1] - low[1])
    } else {
        low[1]
    };
    inside_caps(radial - radius, axial, first[0], last[0])
}

/// Signed distance of a point from a sectioned surface, from its axial
/// coordinate and its coordinates across the axis.
fn sections_clearance(sections: &[GripSection], axial: f64, across: [f64; 2]) -> f64 {
    let (Some(first), Some(last)) = (sections.first(), sections.last()) else {
        return f64::INFINITY;
    };
    if axial > last.axial {
        return beyond_cap(axial - last.axial, section_distance(last, across));
    }
    if axial < first.axial {
        return beyond_cap(first.axial - axial, section_distance(first, across));
    }
    let after = sections
        .partition_point(|section| section.axial <= axial)
        .clamp(1, sections.len() - 1);
    let (low, high) = (&sections[after - 1], &sections[after]);
    let (near, far) = (
        section_distance(low, across),
        section_distance(high, across),
    );
    if !near.is_finite() || !far.is_finite() {
        return f64::INFINITY;
    }
    let span = high.axial - low.axial;
    let distance = if span > 0.0 {
        near + (axial - low.axial) / span * (far - near)
    } else {
        near
    };
    inside_caps(distance, axial, first.axial, last.axial)
}

/// Inside a capped surface, the shallower of the side's and the caps'
/// depths; outside, the side's distance.
fn inside_caps(side: f64, axial: f64, first: f64, last: f64) -> f64 {
    if side < 0.0 {
        side.max((axial - last).max(first - axial))
    } else {
        side
    }
}

/// Distance beyond a flat cap: `beyond` past its plane, `across` the signed
/// distance across the axis from its edge (inside it when negative).
fn beyond_cap(beyond: f64, across: f64) -> f64 {
    if across <= 0.0 {
        beyond
    } else {
        beyond.hypot(across)
    }
}

/// Signed distance of a point from one station's outline in its plane: the
/// distance to the nearest edge, negative on the edge's left (inside). At a
/// point two edges share, the edge the point lies more squarely off decides
/// the side.
fn section_distance(section: &GripSection, point: [f64; 2]) -> f64 {
    let mut best = f64::INFINITY;
    let mut side = 0.0_f64;
    for [start, end] in &section.edges {
        let run = [end[0] - start[0], end[1] - start[1]];
        let run_sq = run[0] * run[0] + run[1] * run[1];
        let offset = [point[0] - start[0], point[1] - start[1]];
        let along = if run_sq > 0.0 {
            ((offset[0] * run[0] + offset[1] * run[1]) / run_sq).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let off = [offset[0] - along * run[0], offset[1] - along * run[1]];
        let distance_sq = off[0] * off[0] + off[1] * off[1];
        // The right-hand normal is (run.y, −run.x).
        let facing = if distance_sq > 0.0 && run_sq > 0.0 {
            (off[0] * run[1] - off[1] * run[0]) / (distance_sq * run_sq).sqrt()
        } else {
            0.0
        };
        // Two edges meeting at the nearest point reach it to within rounding.
        let tie = best.is_finite() && (distance_sq - best).abs() <= 1e-12 * best;
        if (distance_sq < best && !tie) || (tie && facing.abs() > side.abs()) {
            best = distance_sq;
            side = facing;
        }
    }
    if !best.is_finite() {
        return f64::INFINITY;
    }
    let distance = best.sqrt();
    if side < 0.0 { -distance } else { distance }
}

/// The flesh under one digit's held bone points (m): how far its palm-side
/// skin lies from the bone at each point the closure holds off a surface.
/// The closure holds a point at the surface plus its station's flesh, so
/// the skin, not the bone, meets the surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StationFlesh {
    /// At the head of the intermediate bone (and before it).
    pub intermediate: f64,
    /// At the head of the distal bone.
    pub distal: f64,
    /// Under the pad: the flesh the fingertip point is held by.
    pub pad: f64,
}

impl StationFlesh {
    /// The same flesh at every station.
    #[must_use]
    pub const fn uniform(flesh: f64) -> Self {
        Self {
            intermediate: flesh,
            distal: flesh,
            pad: flesh,
        }
    }

    /// The flesh under bone point `point` of a chain whose tip is point
    /// `tip`, numbered as the solver poses them: the joints proximal to
    /// distal, then the tip.
    #[must_use]
    pub const fn under(self, point: usize, tip: usize) -> f64 {
        if point >= tip {
            self.pad
        } else if point + 1 == tip {
            self.distal
        } else {
            self.intermediate
        }
    }
}

/// [`StationFlesh`] for each of the four fingers.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct FingerFlesh {
    pub index: StationFlesh,
    pub middle: StationFlesh,
    pub ring: StationFlesh,
    pub pinky: StationFlesh,
}

impl FingerFlesh {
    /// The flesh of the finger a chain names (`index` … `pinky`); `None` for
    /// the thumb or any other name.
    #[must_use]
    pub fn of(&self, digit: &str) -> Option<StationFlesh> {
        match digit {
            "index" => Some(self.index),
            "middle" => Some(self.middle),
            "ring" => Some(self.ring),
            "pinky" => Some(self.pinky),
            _ => None,
        }
    }
}

/// Closure options, mirroring the web `HandGripClosureOptions`.
#[derive(Debug, Clone, PartialEq)]
pub struct ClosureOptions {
    /// −1 left hand, +1 right hand.
    pub side: f64,
    /// The held equipment's channel geometry.
    pub surface: GripSurface,
    /// Base opposition (local Z at the thumb root) bringing the thumb across.
    pub thumb_oppose: f64,
    /// Each finger's flesh per station; `None` holds every finger point by
    /// [`DEFAULT_DIGIT_FLESH`], the web's (a modelled athlete measures its
    /// own, in its contract).
    pub finger_flesh: Option<FingerFlesh>,
    /// The thumb's flesh per station; `None` holds every thumb point by
    /// [`DEFAULT_DIGIT_FLESH`], or by [`THUMB_END_PAD_ALLOWANCE`] when
    /// pressing a flat handle end, the web's.
    pub thumb_flesh: Option<StationFlesh>,
    /// A surface the thumb is posed on in place of [`Self::surface`]; `None`
    /// poses it on [`Self::surface`]. The thumb's contact is always reported
    /// against [`Self::surface`], in that surface's mode (radial or flat
    /// end) and, without [`Self::thumb_flesh`], with that surface's default
    /// flesh; the pose takes the pose surface's. For a thumb that lies along a shaft past
    /// the end of the drawn grip: closing on the grip itself finds nothing
    /// under the pad and flexes every stage to its limit.
    pub thumb_pose_surface: Option<GripSurface>,
    /// Solve all three bounded finger stages together for a final enclosure.
    pub wrap_finger_stages: bool,
}

/// One solved helper pose.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DigitStagePose {
    /// The helper joint's name (`athleteLeftIndexProximal`, …).
    pub helper: String,
    /// Flexion about the helper's local X (radians, sign as the web solver).
    pub flex: f64,
    /// Opposition about the helper's local Z (thumb root only).
    pub oppose: f64,
}

/// One digit's contact report.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DigitContact {
    /// `index` | `middle` | `ring` | `pinky` | `thumb`.
    pub digit: String,
    /// Signed clearance of the digit from the equipment surface: the least,
    /// over the bone points the closure holds, of a point's distance to the
    /// surface less its flesh (negative = penetration). With measured flesh
    /// it is the skin's clearance as the closure models it.
    pub surface_distance: f64,
    /// The same clearance over each complete phalanx segment, its flesh
    /// interpolated between its ends, for final-enclosure contracts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segment_surface_distance: Option<f64>,
    /// True when the digit stopped because it reached the surface, not its
    /// flex limit (a 4 mm band around the surface).
    pub contact: bool,
    /// Solved tip position in hand-local space.
    pub tip: Vec3,
}

/// The solved closure: per-helper poses (document order) + per-digit reports.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GripClosure {
    /// One pose per helper joint, in document order.
    pub poses: Vec<DigitStagePose>,
    /// One report per digit, in chain order.
    pub contacts: Vec<DigitContact>,
}

// --- solver internals ------------------------------------------------------

fn local_axis(index: usize) -> Vec3 {
    match index {
        0 => [1.0, 0.0, 0.0],
        1 => [0.0, 1.0, 0.0],
        _ => [0.0, 0.0, 1.0],
    }
}

fn side_sign(side: f64) -> f64 {
    let s = side.signum();
    if s == 0.0 { 1.0 } else { s }
}

/// Apply one solved digit-stage pose to a helper's rest orientation: the
/// live bone rotation the renderer holds (web `applyGripHelpers`). The
/// `*Fingers` cup helper holds the carrying posture the channel was fitted
/// in (rest × Y-rotation); every other helper composes rest × oppose (local
/// Z) × flex (local X). `side` signs the cup like the web (`-side * cup`).
#[must_use]
pub fn pose_digit_stage(rest: Quat, flex: f64, oppose: f64, side: f64, is_cup: bool) -> Quat {
    if is_cup {
        let sign = side_sign(side);
        return quat_mul(rest, axis_angle(local_axis(1), -sign * HAND_CLOSURE_CUP));
    }
    let secondary = axis_angle(local_axis(2), oppose);
    let curl = axis_angle(local_axis(0), -flex);
    quat_mul(rest, quat_mul(secondary, curl))
}

/// Apply the carrying cup to a finger chain: conjugate every joint by the
/// cup rotation about the `*Fingers` node — exactly the composition the
/// renderer applies to the live helper. Chains without a cup node (thumbs,
/// minimal test rigs) pass through untouched.
fn cup_chain(chain: &HandDigitChain, side: f64) -> HandDigitChain {
    let Some(cup) = &chain.cup_node else {
        return chain.clone();
    };
    let roll = axis_angle(local_axis(1), -side_sign(side) * HAND_CLOSURE_CUP);
    let conjugate = quat_mul(quat_mul(cup.quaternion, roll), quat_inverse(cup.quaternion));
    let joints = chain
        .joints
        .iter()
        .map(|joint| DigitJoint {
            helper: joint.helper.clone(),
            position: add(
                quat_rotate(conjugate, sub(joint.position, cup.position)),
                cup.position,
            ),
            quaternion: quat_mul(conjugate, joint.quaternion),
        })
        .collect();
    HandDigitChain {
        digit: chain.digit,
        joints,
        tip_length: chain.tip_length,
        cup_node: chain.cup_node.clone(),
    }
}

/// Forward kinematics of one digit chain for candidate stage flexions.
/// `points[stage]` is the flexed joint origin, `points[len]` the tip; stages
/// beyond the chain keep their rest pose. Writes into `points` (len = joints
/// + 1) so the hot path allocates nothing.
fn digit_points(chain: &HandDigitChain, flexions: &[f64; 3], oppose: f64, points: &mut [Vec3]) {
    let mut parent_position = chain.joints[0].position;
    let mut parent_quaternion = chain.joints[0].quaternion;
    let oppose_rot = axis_angle(local_axis(2), oppose);
    let stage_rot = axis_angle(local_axis(0), -flexions[0]);
    parent_quaternion = quat_mul(quat_mul(parent_quaternion, oppose_rot), stage_rot);
    points[0] = parent_position;
    for stage in 1..chain.joints.len() {
        let joint = &chain.joints[stage];
        let previous = &chain.joints[stage - 1];
        // The child's rest offset/orientation relative to its parent joint.
        let local_position = quat_rotate(
            quat_inverse(previous.quaternion),
            sub(joint.position, previous.position),
        );
        let local_quaternion = quat_mul(quat_inverse(previous.quaternion), joint.quaternion);
        let world_position = add(
            quat_rotate(parent_quaternion, local_position),
            parent_position,
        );
        let mut world_quaternion = quat_mul(parent_quaternion, local_quaternion);
        let stage_rotation = axis_angle(local_axis(0), -flexions[stage]);
        world_quaternion = quat_mul(world_quaternion, stage_rotation);
        points[stage] = world_position;
        parent_position = world_position;
        parent_quaternion = world_quaternion;
    }
    let tip_offset = quat_rotate(parent_quaternion, [0.0, chain.tip_length, 0.0]);
    points[chain.joints.len()] = add(parent_position, tip_offset);
}

/// Radial distance from a point to the grip axis through `centre`.
fn distance_to_axis(point: Vec3, centre: Vec3, axis: Vec3) -> f64 {
    let delta = sub(point, centre);
    let along = dot(delta, axis);
    (dot(delta, delta) - along * along).max(0.0).sqrt()
}

/// Least clearance of a complete phalanx segment from a cylinder of
/// `radius` about the grip axis, with the flesh running linearly from
/// `flesh_start` at `start` to `flesh_end` at `end`: the minimum over
/// `t ∈ [0, 1]` of the radial distance of `start + t·(end − start)`, less
/// the radius and the flesh at `t`.
///
/// The radial distance is the norm of an affine function of `t` and the
/// flesh is affine, so the clearance is convex, and its minimum lies at an
/// end or at its one stationary point. With `s` and `d` the radial parts of
/// `start` and `end − start`, `a = d·d`, `b = s·d`, `k` the flesh's slope,
/// `u = a·t + b` and `D = a·(s·s) − b² ≥ 0`, the squared distance is
/// `(u² + D)/a` and the slope `u·√a / √(u² + D) − k`, which is zero at
/// `u = k·√(D / (a − k²))` when `a > k²`; otherwise the clearance is
/// monotone. With equal flesh (`k = 0`) the point is the closest one.
#[allow(clippy::too_many_arguments)]
fn segment_clearance(
    start: Vec3,
    end: Vec3,
    centre: Vec3,
    axis: Vec3,
    radius: f64,
    flesh_start: f64,
    flesh_end: f64,
) -> f64 {
    let from = add_scaled(sub(start, centre), axis, -dot(sub(start, centre), axis));
    let mut run = sub(end, centre);
    run = add_scaled(run, axis, -dot(run, axis));
    run = sub(run, from);
    // `a`, `b` and `s·s` of the derivation.
    let (run_sq, cross, from_sq) = (dot(run, run), dot(from, run), dot(from, from));
    let slope = flesh_end - flesh_start;
    let at = |along: f64| {
        (run_sq * along * along + 2.0 * cross * along + from_sq)
            .max(0.0)
            .sqrt()
            - radius
            - (flesh_start + slope * along)
    };
    let mut least = at(0.0).min(at(1.0));
    if run_sq > f64::EPSILON && run_sq > slope * slope {
        let spread = (run_sq * from_sq - cross * cross).max(0.0);
        let stationary = slope * (spread / (run_sq - slope * slope)).sqrt();
        least = least.min(at(((stationary - cross) / run_sq).clamp(0.0, 1.0)));
    }
    least
}

/// Signed axial coordinate of a point along the grip axis from `centre`.
fn axial_coordinate(point: Vec3, centre: Vec3, axis: Vec3) -> f64 {
    dot(sub(point, centre), axis)
}

/// The closure's frame about the held surface: the channel centre, the
/// thumb-ward axis, the [`section_basis`] across it and the resolution a
/// phalanx is sampled at against a measured shape.
#[derive(Debug, Clone, Copy)]
struct Channel {
    centre: Vec3,
    axis: Vec3,
    across: [Vec3; 2],
    resolution: Option<f64>,
}

impl Channel {
    fn new(centre: Vec3, axis: Vec3, surface: &GripSurface) -> Self {
        Self {
            centre,
            axis,
            across: section_basis(centre, axis),
            resolution: surface.shape.resolution(),
        }
    }
}

/// Signed distance of a bone point from the surface, before its flesh
/// (negative inside).
fn surface_clearance(surface: &GripSurface, channel: &Channel, point: Vec3) -> f64 {
    match &surface.shape {
        GripShape::Cylinder => {
            distance_to_axis(point, channel.centre, channel.axis) - surface.radius
        }
        GripShape::Revolution(profile) => revolution_clearance(
            profile,
            axial_coordinate(point, channel.centre, channel.axis),
            distance_to_axis(point, channel.centre, channel.axis),
        ),
        GripShape::Sections(sections) => {
            let delta = sub(point, channel.centre);
            sections_clearance(
                sections,
                dot(delta, channel.axis),
                [dot(delta, channel.across[0]), dot(delta, channel.across[1])],
            )
        }
    }
}

/// Least clearance of a complete phalanx segment, its flesh running
/// linearly between its ends: exact against a cylinder
/// ([`segment_clearance`]); against a measured shape, the least over points
/// along the segment no further apart than the shape's stations.
fn phalanx_clearance(
    surface: &GripSurface,
    channel: &Channel,
    [start, end]: [Vec3; 2],
    [flesh_start, flesh_end]: [f64; 2],
) -> f64 {
    let Some(step) = channel.resolution else {
        return segment_clearance(
            start,
            end,
            channel.centre,
            channel.axis,
            surface.radius,
            flesh_start,
            flesh_end,
        );
    };
    let count = (distance(start, end) / step).ceil().max(1.0);
    let mut least = f64::INFINITY;
    let mut sample = 0.0;
    while sample <= count {
        let along = sample / count;
        let point = add_scaled(start, sub(end, start), along);
        let flesh = flesh_start + along * (flesh_end - flesh_start);
        least = least.min(surface_clearance(surface, channel, point) - flesh);
        sample += 1.0;
    }
    least
}

/// Clearance of the constrained points for one candidate stage flexion
/// state: min over the constrained points of the signed distance to the
/// surface (to the surface, or axial for a thumb pressing a flat handle
/// end).
#[allow(clippy::too_many_arguments)]
fn stage_clearance(
    chain: &HandDigitChain,
    flexions: &[f64; 3],
    oppose: f64,
    thumb_end: bool,
    surface: &GripSurface,
    flesh: StationFlesh,
    channel: &Channel,
    first_collision_point: usize,
    points: &mut [Vec3; 4],
) -> f64 {
    digit_points(chain, flexions, oppose, points);
    let tip = chain.joints.len();
    let mut nearest = f64::INFINITY;
    for (index, point) in points
        .iter()
        .enumerate()
        .take(tip + 1)
        .skip(first_collision_point)
    {
        let flesh = flesh.under(index, tip);
        let value = if thumb_end {
            axial_coordinate(*point, channel.centre, channel.axis)
                - surface.thumb_end_axial.unwrap()
                - flesh
        } else {
            surface_clearance(surface, channel, *point) - flesh
        };
        nearest = nearest.min(value);
    }
    nearest
}

/// Close every digit of one hand around an equipment surface.
///
/// The capsule axis runs through `hand_channel_centre(radius)` along the
/// hand's curl axis, thumb-ward positive; finger chains are first posed into
/// the [`HAND_CLOSURE_CUP`] carrying posture the channel was fitted in. Each
/// stage flexes until a constrained bone point reaches the surface
/// ([`GripSurface::shape`] + that point's flesh, [`ClosureOptions::finger_flesh`] and
/// [`ClosureOptions::thumb_flesh`]); penetration is minimised, not forbidden — read the
/// contact report's `surface_distance` rather than assuming non-negative.
/// An install-time solve: cache the returned poses, never call per frame.
#[must_use]
pub fn solve_hand_grip_closure(chains: &[HandDigitChain], options: &ClosureOptions) -> GripClosure {
    solve_closure(
        chains,
        options,
        hand_curl_axis(options.side),
        hand_channel_centre(options.surface.radius, options.side),
    )
}

/// Solve the same closure against a modelled athlete's measured channel.
#[must_use]
pub fn solve_hand_grip_closure_with_frame(
    chains: &[HandDigitChain],
    options: &ClosureOptions,
    frame: HandFrame,
) -> GripClosure {
    solve_closure(
        chains,
        options,
        frame.curl_axis,
        frame.channel_centre(options.surface.radius),
    )
}

fn solve_closure(
    chains: &[HandDigitChain],
    options: &ClosureOptions,
    mut axis: Vec3,
    centre: Vec3,
) -> GripClosure {
    let posed: Vec<HandDigitChain> = chains
        .iter()
        .map(|chain| cup_chain(chain, options.side))
        .collect();
    // Thumb-ward sign: the axis must point from the pinky side toward the
    // index/thumb side so `thumb_end_axial` has one meaning on both hands.
    let index = posed.iter().find(|chain| chain.digit == "index");
    let pinky = posed.iter().find(|chain| chain.digit == "pinky");
    if let (Some(index), Some(pinky)) = (index, pinky) {
        let delta = sub(index.joints[0].position, pinky.joints[0].position);
        if dot(delta, axis) < 0.0 {
            axis = scale(axis, -1.0);
        }
    }

    let channel = Channel::new(centre, axis, &options.surface);
    let mut closure = GripClosure::default();
    let mut points = [[0.0; 3]; 4];

    for chain in &posed {
        let is_thumb = chain.digit == "thumb";
        let limits = if is_thumb {
            THUMB_STAGE_LIMITS
        } else {
            FINGER_STAGE_LIMITS
        };
        let oppose = if is_thumb {
            side_sign(options.side) * options.thumb_oppose
        } else {
            0.0
        };
        let mut flexions = [0.0_f64; 3];
        let posed_on = options
            .thumb_pose_surface
            .as_ref()
            .filter(|_| is_thumb)
            .map(|surface| (surface, Channel::new(centre, axis, surface)));
        let (pose_surface, pose_channel) = posed_on
            .as_ref()
            .map_or((&options.surface, &channel), |(surface, channel)| {
                (*surface, channel)
            });
        // The thumb is posed against its pose surface and reported against
        // the held one: each takes its own mode and, where the thumb's flesh
        // is not measured, its own default (a flat end's pad allowance or a
        // radial surface's flesh).
        let thumb_end = is_thumb && pose_surface.thumb_end_axial.is_some();
        let reported_thumb_end = is_thumb && options.surface.thumb_end_axial.is_some();
        let digit_flesh = |at_thumb_end: bool| {
            if is_thumb {
                options
                    .thumb_flesh
                    .unwrap_or(StationFlesh::uniform(if at_thumb_end {
                        THUMB_END_PAD_ALLOWANCE
                    } else {
                        DEFAULT_DIGIT_FLESH
                    }))
            } else {
                options
                    .finger_flesh
                    .and_then(|fingers| fingers.of(chain.digit))
                    .unwrap_or(StationFlesh::uniform(DEFAULT_DIGIT_FLESH))
            }
        };
        let flesh = digit_flesh(thumb_end);
        let reported_flesh = digit_flesh(reported_thumb_end);
        let tip = chain.joints.len();

        // A thumb lies nearly along the shaft it opposes: in radial mode only
        // the pad tip is the opposing contact. Fingers wrap across the shaft
        // and constrain every downstream point.
        let collision_point = |stage: usize, at_thumb_end: bool| {
            if is_thumb && !at_thumb_end {
                chain.joints.len()
            } else {
                stage + 1
            }
        };
        let first_collision_point = |stage: usize| collision_point(stage, thumb_end);
        macro_rules! clearance {
            ($stage:expr) => {
                stage_clearance(
                    chain,
                    &flexions,
                    oppose,
                    thumb_end,
                    pose_surface,
                    flesh,
                    pose_channel,
                    first_collision_point($stage),
                    &mut points,
                )
            };
        }

        let mut wrapped_solved = false;
        if options.wrap_finger_stages && !is_thumb {
            // A palm-supported hood needs a final-pose enclosure, not the
            // first point reached while closing: search the three bounded
            // joint ranges together so the chain can land on the far side
            // with every phalanx segment outside the equipment.
            let mut best_score = f64::NEG_INFINITY;
            let mut best_flexions: Option<[f64; 3]> = None;
            for proximal in 0..=WRAP_GRID_STEPS {
                flexions[0] = (limits[0] * f64::from(proximal)) / f64::from(WRAP_GRID_STEPS);
                for intermediate in 0..=WRAP_GRID_STEPS {
                    flexions[1] =
                        (limits[1] * f64::from(intermediate)) / f64::from(WRAP_GRID_STEPS);
                    for distal in 0..=WRAP_GRID_STEPS {
                        flexions[2] = (limits[2] * f64::from(distal)) / f64::from(WRAP_GRID_STEPS);
                        digit_points(chain, &flexions, oppose, &mut points);
                        // The tip, then the points, can reject a pose before
                        // its phalanges are measured: each bound below is
                        // already broken by them alone.
                        let tip_distance =
                            surface_clearance(&options.surface, &channel, points[tip]) - flesh.pad;
                        if tip_distance.abs() >= CONTACT_BAND {
                            continue;
                        }
                        let mut nearest = f64::INFINITY;
                        for (stage, point) in points.iter().enumerate().take(tip + 1).skip(1) {
                            nearest = nearest.min(
                                surface_clearance(&options.surface, &channel, *point)
                                    - flesh.under(stage, tip),
                            );
                        }
                        if nearest < -WRAP_MAX_PENETRATION {
                            continue;
                        }
                        for segment in 1..tip {
                            nearest = nearest.min(phalanx_clearance(
                                &options.surface,
                                &channel,
                                [points[segment], points[segment + 1]],
                                [flesh.under(segment, tip), flesh.under(segment + 1, tip)],
                            ));
                        }
                        if nearest < -WRAP_MAX_PENETRATION
                            || nearest.abs() >= CONTACT_BAND
                            || tip_distance.abs() >= CONTACT_BAND
                        {
                            continue;
                        }
                        let wrap = f64::from(proximal + intermediate + distal)
                            / f64::from(WRAP_GRID_STEPS);
                        let score = wrap - 12.0 * (nearest.abs() + tip_distance.abs());
                        if score > best_score {
                            best_score = score;
                            best_flexions = Some(flexions);
                        }
                    }
                }
            }
            if let Some(best) = best_flexions {
                flexions = best;
                wrapped_solved = true;
            }
        }

        let first_point = first_collision_point(0);
        if wrapped_solved {
            record_digit(
                chain,
                &flexions,
                oppose,
                thumb_end,
                first_point,
                &options.surface,
                flesh,
                &channel,
                true,
                &mut points,
                &mut closure,
            );
            continue;
        }

        for stage in 0..chain.joints.len() {
            let limit = limits.get(stage).copied().unwrap_or(1.0);
            flexions[stage] = 0.0;
            if clearance!(stage) > 0.0 {
                // Outside the surface: close until the first constrained bone
                // point lands on it.
                flexions[stage] = limit;
                if clearance!(stage) > 0.0 {
                    // Fully flexed still clears: scan for a mid-range touch
                    // (a non-monotone sweep can dip onto the surface and
                    // recede again), then bisect the approach.
                    let mut best = limit;
                    let mut best_clearance = clearance!(stage);
                    let mut touched: Option<f64> = None;
                    let mut before = 0.0;
                    for sample in 0..CLOSURE_EMERGE_SAMPLES {
                        let candidate =
                            (limit * f64::from(sample)) / f64::from(CLOSURE_EMERGE_SAMPLES);
                        flexions[stage] = candidate;
                        let value = clearance!(stage);
                        if value <= 0.0 {
                            touched = Some(candidate);
                            break;
                        }
                        before = candidate;
                        if value < best_clearance {
                            best_clearance = value;
                            best = candidate;
                        }
                    }
                    match touched {
                        None => {
                            // No touch anywhere in range: a non-terminal
                            // finger stage still curls fully (its wrap is
                            // what brings the next segment around the
                            // shaft); the tip stage — and every stage of a
                            // radial thumb — holds the closest approach.
                            let hold_closest =
                                (is_thumb && !thumb_end) || stage == chain.joints.len() - 1;
                            flexions[stage] = if hold_closest { best } else { limit };
                            continue;
                        }
                        Some(touched) => {
                            let mut low = before;
                            let mut high = touched;
                            for _ in 0..BISECT_ITERATIONS {
                                let middle = (low + high) / 2.0;
                                flexions[stage] = middle;
                                if clearance!(stage) > 0.0 {
                                    low = middle;
                                } else {
                                    high = middle;
                                }
                            }
                            flexions[stage] = low;
                            continue;
                        }
                    }
                }
                // Fully flexed lands on the surface: bisect [0, limit] for the
                // first contact.
                let mut low = 0.0;
                let mut high = limit;
                for _ in 0..BISECT_ITERATIONS {
                    let middle = (low + high) / 2.0;
                    flexions[stage] = middle;
                    if clearance!(stage) > 0.0 {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                flexions[stage] = low;
                continue;
            }

            // The stage starts *inside* the surface: close further until the
            // segment emerges onto the far side (clearance is not monotonic
            // across that sweep, so sample first, then bisect the bracket).
            let mut previous = 0.0;
            let mut emerged: Option<f64> = None;
            for sample in 1..=CLOSURE_EMERGE_SAMPLES {
                let candidate = (limit * f64::from(sample)) / f64::from(CLOSURE_EMERGE_SAMPLES);
                flexions[stage] = candidate;
                if clearance!(stage) > 0.0 {
                    emerged = Some(candidate);
                    break;
                }
                previous = candidate;
            }
            match emerged {
                None => {
                    // No pose in anatomical range clears: hold the flexion
                    // that penetrates least so the report is the honest best
                    // this anatomy can reach.
                    let mut best = 0.0;
                    let mut best_clearance = f64::NEG_INFINITY;
                    for sample in 0..=CLOSURE_EMERGE_SAMPLES {
                        let candidate =
                            (limit * f64::from(sample)) / f64::from(CLOSURE_EMERGE_SAMPLES);
                        flexions[stage] = candidate;
                        let value = clearance!(stage);
                        if value > best_clearance {
                            best_clearance = value;
                            best = candidate;
                        }
                    }
                    flexions[stage] = best;
                }
                Some(emerged) => {
                    let mut low = previous;
                    let mut high = emerged;
                    for _ in 0..BISECT_ITERATIONS {
                        let middle = (low + high) / 2.0;
                        flexions[stage] = middle;
                        if clearance!(stage) > 0.0 {
                            high = middle;
                        } else {
                            low = middle;
                        }
                    }
                    flexions[stage] = high;
                }
            }
        }
        record_digit(
            chain,
            &flexions,
            oppose,
            reported_thumb_end,
            collision_point(0, reported_thumb_end),
            &options.surface,
            reported_flesh,
            &channel,
            false,
            &mut points,
            &mut closure,
        );
    }
    closure
}

/// A solved closure's clearance from its held surface when the surface is
/// held along another axis: the channel through `centre` along `axis`
/// (thumb-ward signed as the solve signs it), the digits kept at their
/// solved poses. Each digit is measured as the solve reports it: a radial
/// thumb at its pad tip, the fingers at every point past their root, with
/// each complete phalanx as well (`segment_surface_distance`). For a hold
/// that moves on the closed hand, such as a pole pivoting in it.
#[must_use]
pub fn closure_clearance(
    chains: &[HandDigitChain],
    options: &ClosureOptions,
    closure: &GripClosure,
    centre: Vec3,
    mut axis: Vec3,
) -> Vec<DigitContact> {
    let posed: Vec<HandDigitChain> = chains
        .iter()
        .map(|chain| cup_chain(chain, options.side))
        .collect();
    let index = posed.iter().find(|chain| chain.digit == "index");
    let pinky = posed.iter().find(|chain| chain.digit == "pinky");
    if let (Some(index), Some(pinky)) = (index, pinky) {
        let delta = sub(index.joints[0].position, pinky.joints[0].position);
        if dot(delta, axis) < 0.0 {
            axis = scale(axis, -1.0);
        }
    }
    let channel = Channel::new(centre, axis, &options.surface);
    let mut measured = GripClosure::default();
    let mut points = [[0.0; 3]; 4];
    for chain in &posed {
        let is_thumb = chain.digit == "thumb";
        let mut flexions = [0.0_f64; 3];
        let mut oppose = 0.0;
        for (stage, joint) in chain.joints.iter().enumerate() {
            if let Some(pose) = closure
                .poses
                .iter()
                .find(|pose| pose.helper == joint.helper)
            {
                flexions[stage] = pose.flex;
                if stage == 0 {
                    oppose = pose.oppose;
                }
            }
        }
        let thumb_end = is_thumb && options.surface.thumb_end_axial.is_some();
        let flesh = if is_thumb {
            options
                .thumb_flesh
                .unwrap_or(StationFlesh::uniform(if thumb_end {
                    THUMB_END_PAD_ALLOWANCE
                } else {
                    DEFAULT_DIGIT_FLESH
                }))
        } else {
            options
                .finger_flesh
                .and_then(|fingers| fingers.of(chain.digit))
                .unwrap_or(StationFlesh::uniform(DEFAULT_DIGIT_FLESH))
        };
        let first_point = if is_thumb && !thumb_end {
            chain.joints.len()
        } else {
            1
        };
        record_digit(
            chain,
            &flexions,
            oppose,
            thumb_end,
            first_point,
            &options.surface,
            flesh,
            &channel,
            !is_thumb,
            &mut points,
            &mut measured,
        );
    }
    measured.contacts
}

#[allow(clippy::too_many_arguments)]
fn record_digit(
    chain: &HandDigitChain,
    flexions: &[f64; 3],
    oppose: f64,
    thumb_end: bool,
    first_point: usize,
    surface: &GripSurface,
    flesh: StationFlesh,
    channel: &Channel,
    report_segments: bool,
    points: &mut [Vec3; 4],
    closure: &mut GripClosure,
) {
    digit_points(chain, flexions, oppose, points);
    let tip = chain.joints.len();
    let mut surface_distance = f64::INFINITY;
    // Same constrained-point rule as the solver: a radial thumb's only
    // opposing contact is its pad tip; fingers constrain every downstream
    // point.
    for (index, point) in points.iter().enumerate().take(tip + 1).skip(first_point) {
        let flesh = flesh.under(index, tip);
        let value = if thumb_end {
            axial_coordinate(*point, channel.centre, channel.axis)
                - surface.thumb_end_axial.unwrap()
                - flesh
        } else {
            surface_clearance(surface, channel, *point) - flesh
        };
        surface_distance = surface_distance.min(value);
    }
    let mut segment_surface_distance = None;
    if report_segments {
        let mut segment_nearest = f64::INFINITY;
        for segment in 1..tip {
            segment_nearest = segment_nearest.min(phalanx_clearance(
                surface,
                channel,
                [points[segment], points[segment + 1]],
                [flesh.under(segment, tip), flesh.under(segment + 1, tip)],
            ));
        }
        segment_surface_distance = Some(segment_nearest);
    }
    closure.contacts.push(DigitContact {
        digit: chain.digit.to_owned(),
        surface_distance,
        segment_surface_distance,
        contact: surface_distance.abs() < CONTACT_BAND,
        tip: points[chain.joints.len()],
    });
    for (stage, joint) in chain.joints.iter().enumerate() {
        closure.poses.push(DigitStagePose {
            helper: joint.helper.clone(),
            flex: flexions[stage],
            oppose: if stage == 0 { oppose } else { 0.0 },
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal, synthetic finger chain: three joints in a straight line
    /// along +Y (the tip direction), curling about -X in the solver's sign
    /// convention. Two of these stand in for index/pinky so the thumb-ward
    /// axis signing has a line to read.
    fn chain(digit: &'static str, root: Vec3) -> HandDigitChain {
        let joints = (0..3)
            .map(|stage| DigitJoint {
                helper: format!("test:{digit}:{stage}"),
                position: [root[0], root[1] + 0.02 * f64::from(stage), root[2]],
                quaternion: [0.0, 0.0, 0.0, 1.0],
            })
            .collect();
        HandDigitChain {
            digit,
            joints,
            tip_length: 0.018,
            cup_node: None,
        }
    }

    fn chains_with_thumb() -> Vec<HandDigitChain> {
        vec![
            chain("index", [0.03, 0.0, 0.0]),
            chain("middle", [0.0, 0.0, 0.0]),
            chain("pinky", [-0.03, 0.0, 0.0]),
            chain("thumb", [0.03, -0.04, 0.0]),
        ]
    }

    fn options(radius: f64, thumb_end_axial: Option<f64>) -> ClosureOptions {
        ClosureOptions {
            side: 1.0,
            surface: GripSurface {
                radius,
                shape: GripShape::Cylinder,
                thumb_end_axial,
            },
            thumb_oppose: 0.3,
            finger_flesh: None,
            thumb_flesh: None,
            thumb_pose_surface: None,
            wrap_finger_stages: false,
        }
    }

    #[test]
    fn stage_application_composes_rest_oppose_flex() {
        let rest = [0.0, 0.0, 0.0, 1.0];
        // Identity rest: oppose then flex about local Z then X.
        let posed = pose_digit_stage(rest, 0.5, 0.25, 1.0, false);
        let expected = quat_mul(
            axis_angle(local_axis(2), 0.25),
            axis_angle(local_axis(0), -0.5),
        );
        for axis in 0..4 {
            assert!((posed[axis] - expected[axis]).abs() < 1e-15);
        }
        // The cup holds the carrying posture, ignoring flex/oppose.
        let cup = pose_digit_stage(rest, 0.5, 0.25, 1.0, true);
        let expected_cup = axis_angle(local_axis(1), -HAND_CLOSURE_CUP);
        for axis in 0..4 {
            assert!((cup[axis] - expected_cup[axis]).abs() < 1e-15);
        }
        // Cup mirrors by side.
        let cup_left = pose_digit_stage(rest, 0.5, 0.25, -1.0, true);
        assert!((cup_left[1] + expected_cup[1]).abs() < 1e-15);
        assert!((cup_left[3] - expected_cup[3]).abs() < 1e-15);
    }

    #[test]
    fn channel_geometry_matches_its_own_constants() {
        // channelCentre(HAND_FIST_RADIUS) reproduces the pinned fist centre.
        let centre = hand_channel_centre(HAND_FIST_RADIUS, 1.0);
        for axis in 0..3 {
            assert!((centre[axis] - HAND_FIST_CENTRE[axis]).abs() < 1e-12);
        }
        // Seat flesh is the palm-to-fist distance minus the channel radius.
        assert!(
            (hand_grip_seat_flesh()
                - (distance(HAND_PALM_CONTACT, HAND_FIST_CENTRE) - HAND_FIST_RADIUS))
                .abs()
                < 1e-15
        );
        // Palm normals: the inward construction ray is unit length, and the
        // outward facing is the shipped rig's own measured normal (not the
        // negated ray — the metacarpal arch puts true facing well off axis).
        let inward = hand_palm_normal_in();
        assert!((length(inward) - 1.0).abs() < 1e-12);
        for side in [1.0, -1.0] {
            let outward = hand_palm_normal_out(side);
            assert!((length(outward) - 1.0).abs() < 1e-12);
            let mirror = side.signum();
            let raw = [
                mirror * HAND_PALM_NORMAL_OUT[0],
                HAND_PALM_NORMAL_OUT[1],
                HAND_PALM_NORMAL_OUT[2],
            ];
            let raw_len = length(raw);
            for axis in 0..3 {
                assert!((outward[axis] - raw[axis] / raw_len).abs() < 1e-15);
            }
        }
    }

    #[test]
    fn curl_axis_mirrors_by_side() {
        let right = hand_curl_axis(1.0);
        let left = hand_curl_axis(-1.0);
        assert!((right[0] - left[0]).abs() < 1e-12);
        assert!((right[1] + left[1]).abs() < 1e-12);
    }

    #[test]
    fn every_solved_flexion_stays_within_anatomical_limits() {
        // Whatever the geometry, no stage may be driven past its anatomical
        // maximum (fingers 1.57/1.92/1.40 rad, thumb 1.0/1.25/1.35). Reach
        // outcomes for real hands are covered by the app gate's digit-contact
        // counts; this guards the bound itself.
        let closure = solve_hand_grip_closure(&chains_with_thumb(), &options(0.02, None));
        for pose in &closure.poses {
            let is_thumb = pose.helper.starts_with("test:thumb");
            let limits = if is_thumb {
                THUMB_STAGE_LIMITS
            } else {
                FINGER_STAGE_LIMITS
            };
            let stage: usize = pose.helper.rsplit(':').next().unwrap().parse().unwrap();
            assert!(
                pose.flex >= 0.0 && pose.flex <= limits[stage] + 1e-12,
                "{} flex {} outside 0..{}",
                pose.helper,
                pose.flex,
                limits[stage]
            );
        }
    }

    #[test]
    fn every_contact_report_is_finite() {
        let closure = solve_hand_grip_closure(&chains_with_thumb(), &options(0.02, None));
        assert_eq!(closure.contacts.len(), 4, "one report per chain");
        for contact in &closure.contacts {
            assert!(
                contact.surface_distance.is_finite(),
                "{} distance",
                contact.digit
            );
            for axis in 0..3 {
                assert!(
                    contact.tip[axis].is_finite(),
                    "{} tip axis {axis}",
                    contact.digit
                );
            }
        }
    }

    #[test]
    fn a_thumb_pose_surface_poses_the_thumb_and_nothing_else() {
        // The thumb is posed on its own surface and reported against the
        // held one; the fingers never see the thumb's.
        let chains = chains_with_thumb();
        let held = options(0.02, None);
        let plain = solve_hand_grip_closure(&chains, &held);
        let mut same = held.clone();
        same.thumb_pose_surface = Some(held.surface.clone());
        assert_eq!(solve_hand_grip_closure(&chains, &same), plain);

        let mut thin = held.clone();
        thin.surface.radius = 0.0001;
        let unreached = solve_hand_grip_closure(&chains, &thin);
        thin.thumb_pose_surface = Some(held.surface.clone());
        let posed = solve_hand_grip_closure(&chains, &thin);
        let thumb = |closure: &GripClosure| -> Vec<f64> {
            closure
                .poses
                .iter()
                .filter(|pose| pose.helper.starts_with("test:thumb"))
                .map(|pose| pose.flex)
                .collect()
        };
        assert_eq!(thumb(&posed), thumb(&plain), "posed on its own surface");
        for (with, without) in posed.poses.iter().zip(&unreached.poses) {
            if !with.helper.starts_with("test:thumb") {
                assert_eq!(with, without, "a finger moved");
            }
        }
        let report = |closure: &GripClosure| {
            closure
                .contacts
                .iter()
                .find(|contact| contact.digit == "thumb")
                .expect("the thumb's report")
                .clone()
        };
        // Reported against the held surface, not the one it was posed on:
        // this thumb's pose is the same on both, so its report on the thin
        // shaft is the thin shaft's own, and differs from the thick one's.
        assert_eq!(thumb(&posed), thumb(&unreached));
        assert_eq!(report(&posed), report(&unreached));
        assert_ne!(report(&posed), report(&plain));
    }

    #[test]
    fn a_thumb_is_reported_with_the_held_surfaces_default_flesh() {
        // Posed against a flat end with no measured thumb flesh, the thumb
        // is held off it by the flat end's pad allowance. Reported against
        // a radial held surface, its pad tip is measured radially and less
        // the radial default flesh, not the flat end's 9.5 mm, which would
        // read it 8.6 mm nearer than it is.
        let frame = HandFrame::legacy(1.0);
        let mut options = options(0.02, None);
        options.thumb_pose_surface = Some(GripSurface {
            thumb_end_axial: Some(0.01),
            ..options.surface.clone()
        });
        let closure = solve_hand_grip_closure_with_frame(&chains_with_thumb(), &options, frame);
        let thumb = closure
            .contacts
            .iter()
            .find(|contact| contact.digit == "thumb")
            .expect("the thumb's report");
        let centre = frame.channel_centre(options.surface.radius);
        let expected = distance_to_axis(thumb.tip, centre, frame.curl_axis)
            - options.surface.radius
            - DEFAULT_DIGIT_FLESH;
        assert!(
            (thumb.surface_distance - expected).abs() < 1e-12,
            "{} vs {expected}",
            thumb.surface_distance
        );
        assert_eq!(thumb.contact, expected.abs() < CONTACT_BAND);
        // The solve still took the flat end's allowance: posed on the same
        // flat end with the radial default as its measured flesh, the
        // thumb lands elsewhere.
        let mut measured = options.clone();
        measured.thumb_flesh = Some(StationFlesh::uniform(DEFAULT_DIGIT_FLESH));
        let measured = solve_hand_grip_closure_with_frame(&chains_with_thumb(), &measured, frame);
        let tip = |solved: &GripClosure| {
            solved
                .contacts
                .iter()
                .find(|contact| contact.digit == "thumb")
                .expect("the thumb's report")
                .tip
        };
        assert_ne!(tip(&measured), thumb.tip);
    }

    #[test]
    fn an_unreachably_thin_shaft_leaves_the_tip_short() {
        // A one-micron shaft cannot be gripped by these stubby chains: the
        // tip holds its closest approach and reports a clear (non-contact)
        // standoff rather than a fabricated landing.
        let closure = solve_hand_grip_closure(&chains_with_thumb(), &options(0.0001, None));
        let index = closure
            .contacts
            .iter()
            .find(|c| c.digit == "index")
            .expect("index report");
        assert!(
            index.surface_distance > CONTACT_BAND || !index.contact,
            "an unreachable surface must not report contact, got {}",
            index.surface_distance
        );
    }

    #[test]
    fn flesh_offset_seats_the_axis() {
        // Doubling the finger flesh pushes the reported standoff out by the
        // same amount: the solver adds the flesh to the surface radius, so a
        // larger pad rests further from the shaft.
        let thin = solve_hand_grip_closure(&chains_with_thumb(), &options(0.02, None));
        let mut fat_options = options(0.02, None);
        let fat_flesh = StationFlesh::uniform(DEFAULT_DIGIT_FLESH + 0.005);
        fat_options.finger_flesh = Some(FingerFlesh {
            index: fat_flesh,
            middle: fat_flesh,
            ring: fat_flesh,
            pinky: fat_flesh,
        });
        let fat = solve_hand_grip_closure(&chains_with_thumb(), &fat_options);
        let thin_index = thin.contacts.iter().find(|c| c.digit == "index").unwrap();
        let fat_index = fat.contacts.iter().find(|c| c.digit == "index").unwrap();
        assert!(
            fat_index.surface_distance > thin_index.surface_distance,
            "a thicker pad should stand further off ({} vs {})",
            fat_index.surface_distance,
            thin_index.surface_distance
        );
    }

    #[test]
    fn each_point_takes_its_station_flesh() {
        // The solver numbers a chain's points proximal joint 0, intermediate
        // 1, distal 2, tip 3; the proximal joint is never held, and takes the
        // intermediate station's flesh if asked.
        let flesh = StationFlesh {
            intermediate: 0.010,
            distal: 0.007,
            pad: 0.011,
        };
        assert_eq!(flesh.under(0, 3), 0.010);
        assert_eq!(flesh.under(1, 3), 0.010);
        assert_eq!(flesh.under(2, 3), 0.007);
        assert_eq!(flesh.under(3, 3), 0.011);
        let fingers = FingerFlesh {
            index: StationFlesh::uniform(0.001),
            middle: StationFlesh::uniform(0.002),
            ring: StationFlesh::uniform(0.003),
            pinky: StationFlesh::uniform(0.004),
        };
        assert_eq!(fingers.of("ring"), Some(StationFlesh::uniform(0.003)));
        assert_eq!(fingers.of("thumb"), None);
    }

    #[test]
    fn unset_flesh_is_the_web_allowance_at_every_station() {
        // `None` keeps the web's scalar allowances: the same closure as the
        // uniform stations set explicitly, radial and on a flat end, with
        // and without the wrap search.
        let web = FingerFlesh {
            index: StationFlesh::uniform(DEFAULT_DIGIT_FLESH),
            middle: StationFlesh::uniform(DEFAULT_DIGIT_FLESH),
            ring: StationFlesh::uniform(DEFAULT_DIGIT_FLESH),
            pinky: StationFlesh::uniform(DEFAULT_DIGIT_FLESH),
        };
        for (end, thumb, wrap) in [
            (None, DEFAULT_DIGIT_FLESH, false),
            (None, DEFAULT_DIGIT_FLESH, true),
            (Some(0.01), THUMB_END_PAD_ALLOWANCE, false),
        ] {
            let mut unset = options(0.02, end);
            unset.wrap_finger_stages = wrap;
            let mut set = unset.clone();
            set.finger_flesh = Some(web);
            set.thumb_flesh = Some(StationFlesh::uniform(thumb));
            assert_eq!(
                solve_hand_grip_closure(&chains_with_thumb(), &unset),
                solve_hand_grip_closure(&chains_with_thumb(), &set)
            );
        }
    }

    #[test]
    fn segment_clearance_by_hand() {
        let z = [0.0, 0.0, 1.0];
        let origin = [0.0; 3];
        // Parallel to the axis 0.03 m out: the radial distance is 0.03 all
        // along, so the least clearance is at the fuller end:
        // 0.03 − 0.02 − 0.008 = 0.002.
        let along = segment_clearance(
            [0.03, 0.0, 0.0],
            [0.03, 0.0, 0.05],
            origin,
            z,
            0.02,
            0.004,
            0.008,
        );
        assert!((along - 0.002).abs() < 1e-15, "{along}");
        // Radially outward from 0.025 to 0.035 m: the clearance is
        // 0.025 + 0.01t − 0.02 − (0.002 + 0.006t) = 0.003 + 0.004t, least at
        // the start (0.003); with the flesh rising to 0.014 instead it is
        // 0.003 − 0.002t, least at the end (0.001).
        let outward = segment_clearance(
            [0.025, 0.0, 0.0],
            [0.035, 0.0, 0.0],
            origin,
            z,
            0.02,
            0.002,
            0.008,
        );
        assert!((outward - 0.003).abs() < 1e-15, "{outward}");
        let steep = segment_clearance(
            [0.025, 0.0, 0.0],
            [0.035, 0.0, 0.0],
            origin,
            z,
            0.02,
            0.002,
            0.014,
        );
        assert!((steep - 0.001).abs() < 1e-15, "{steep}");
        // Across the axis at 0.03 m with equal flesh: the closest point,
        // 0.03 − 0.02 − 0.005 = 0.005.
        let across = segment_clearance(
            [0.03, -0.01, 0.0],
            [0.03, 0.01, 0.0],
            origin,
            z,
            0.02,
            0.005,
            0.005,
        );
        assert!((across - 0.005).abs() < 1e-15, "{across}");
    }

    #[test]
    fn segment_clearance_is_the_least_over_the_segment() {
        // Against a dense sample of the segment (2^16 intervals): the exact
        // minimum is never above a sample, and no sample is more than
        // 1e-6 m above it (the clearance changes by at most ~0.1 m per unit
        // of t here, so a sample interval moves it by under 2e-6 m).
        let axis = normalize([0.2, -0.3, 0.9]);
        let centre = [0.01, 0.02, -0.01];
        let cases = [
            ([0.04, -0.03, 0.0], [0.03, 0.04, 0.02], 0.0, 0.008),
            ([0.04, -0.03, 0.0], [0.03, 0.04, 0.02], 0.011, 0.007),
            ([0.05, 0.01, 0.01], [0.02, 0.03, -0.01], 0.009, 0.009),
            ([0.03, 0.03, 0.0], [0.031, 0.029, 0.04], 0.012, 0.003),
        ];
        for (start, end, flesh_start, flesh_end) in cases {
            let exact = segment_clearance(start, end, centre, axis, 0.016, flesh_start, flesh_end);
            let steps = 1 << 16;
            let sampled = (0..=steps)
                .map(|step| {
                    let t = f64::from(step) / f64::from(steps);
                    let point = add_scaled(start, sub(end, start), t);
                    distance_to_axis(point, centre, axis)
                        - 0.016
                        - (flesh_start + (flesh_end - flesh_start) * t)
                })
                .fold(f64::INFINITY, f64::min);
            assert!(exact <= sampled + 1e-15, "{exact} above a sample {sampled}");
            assert!(
                sampled - exact < 1e-6,
                "{exact} below every sample {sampled}"
            );
        }
    }

    #[test]
    fn thumb_end_press_uses_the_pad_allowance() {
        // With a flat handle end the thumb presses axially; its report is an
        // axial distance and the radial pad flesh does not apply.
        let closure = solve_hand_grip_closure(&chains_with_thumb(), &options(0.02, Some(0.01)));
        let thumb = closure
            .contacts
            .iter()
            .find(|c| c.digit == "thumb")
            .unwrap();
        assert!(thumb.surface_distance.is_finite());
        // The thumb root is the only opposed helper.
        let root = closure
            .poses
            .iter()
            .find(|pose| pose.helper == "test:thumb:0")
            .unwrap();
        assert!((root.oppose.abs() - 0.3).abs() < 1e-12);
    }

    #[test]
    fn wrap_mode_never_reports_beyond_the_penetration_bound() {
        // When the final-enclosure search finds a bounded pose it emits a
        // segment report and that report obeys WRAP_MAX_PENETRATION; when it
        // does not (this stub geometry cannot reach), it falls back to the
        // sequential solver with no segment report. Both are honest — what
        // must never happen is a segment report outside the bound.
        let mut wrap_options = options(0.02, None);
        wrap_options.wrap_finger_stages = true;
        let closure = solve_hand_grip_closure(&chains_with_thumb(), &wrap_options);
        for contact in closure.contacts.iter().filter(|c| c.digit != "thumb") {
            if let Some(segment) = contact.segment_surface_distance {
                assert!(
                    segment > -WRAP_MAX_PENETRATION - 1e-12,
                    "{} segment penetrates {segment} beyond the wrap bound",
                    contact.digit
                );
            }
        }
    }

    #[test]
    fn closure_is_deterministic() {
        let first = solve_hand_grip_closure(&chains_with_thumb(), &options(0.023, Some(0.04)));
        let second = solve_hand_grip_closure(&chains_with_thumb(), &options(0.023, Some(0.04)));
        assert_eq!(first, second);
    }

    /// A square outline of half-side `half` about the axis at `axial`, its
    /// edges run counter-clockwise so the outside is on their right.
    fn square(axial: f64, half: f64) -> GripSection {
        let corners = [[half, -half], [half, half], [-half, half], [-half, -half]];
        GripSection {
            axial,
            edges: (0..4)
                .map(|at| [corners[at], corners[(at + 1) % 4]])
                .collect(),
        }
    }

    /// A regular `sides`-gon of corner radius `radius` at `axial`, run
    /// counter-clockwise.
    fn polygon(axial: f64, radius: f64, sides: u32) -> GripSection {
        let corner = |at: u32| {
            let angle = std::f64::consts::TAU * f64::from(at) / f64::from(sides);
            [radius * angle.cos(), radius * angle.sin()]
        };
        GripSection {
            axial,
            edges: (0..sides).map(|at| [corner(at), corner(at + 1)]).collect(),
        }
    }

    #[test]
    fn a_section_is_signed_from_its_outside() {
        // A 20 mm square about the axis: 10 mm deep at the axis, 5 mm off
        // 15 mm out across a side, √(5² + 5²) = 7.0711 mm off its corner,
        // 1 mm deep 9 mm out, and 1 mm deep at (9, 9), where two sides are
        // equally near.
        let section = square(0.0, 0.01);
        for (point, expected) in [
            ([0.0, 0.0], -0.01),
            ([0.015, 0.0], 0.005),
            ([0.0, -0.015], 0.005),
            ([0.015, 0.015], 0.005_f64.hypot(0.005)),
            ([0.0, 0.009], -0.001),
            ([0.009, 0.009], -0.001),
        ] {
            let distance = section_distance(&section, point);
            assert!(
                (distance - expected).abs() < 1e-12,
                "{point:?}: {distance} vs {expected}"
            );
        }
    }

    #[test]
    fn sections_run_linearly_between_stations_and_end_in_flat_caps() {
        // A 20 mm square at 0 and a 40 mm square at 10 mm.
        let surface = GripSurface {
            radius: 0.01,
            shape: GripShape::sections(vec![square(0.0, 0.01), square(0.01, 0.02)])
                .expect("two stations"),
            thumb_end_axial: None,
        };
        for (axial, across, expected) in [
            // Halfway, 12 mm out: 2 mm off the small square, 8 mm into the
            // large one, so 2 + 0.5 × (−8 − 2) = −3 mm.
            (0.005, [0.012, 0.0], -0.003),
            // 3 mm past the large square's cap and 4 mm out from its side:
            // 5 mm off its rim.
            (0.013, [0.024, 0.0], 0.005),
            // 3 mm past it on the axis: 3 mm off its face.
            (0.013, [0.0, 0.0], 0.003),
            // 2 mm before the small square, on the axis: 2 mm off.
            (-0.002, [0.0, 0.0], 0.002),
            // 1 mm short of the cap on the axis: −10 + 0.9 × (−20 + 10) =
            // −19 mm from the sides, but only 1 mm from the cap.
            (0.009, [0.0, 0.0], -0.001),
        ] {
            let clearance = surface.clearance_at(axial, across);
            assert!(
                (clearance - expected).abs() < 1e-12,
                "{axial}, {across:?}: {clearance} vs {expected}"
            );
        }
    }

    #[test]
    fn a_profile_runs_linearly_between_stations_and_ends_in_flat_caps() {
        // 10 mm radius at −10 mm, 20 mm at +10 mm.
        let surface = GripSurface {
            radius: 0.015,
            shape: GripShape::revolution(vec![[-0.01, 0.01], [0.01, 0.02]]).expect("two stations"),
            thumb_end_axial: None,
        };
        for (axial, radial, expected) in [
            // 15 mm radius halfway: 17 mm out is 2 mm off.
            (0.0, 0.017, 0.002),
            // 3 mm past the top and 4 mm out from its rim: 5 mm.
            (0.013, 0.024, 0.005),
            // 0.5 mm above the bottom cap, on the axis: the side is 10.25
            // mm away, the cap 0.5 mm.
            (-0.0095, 0.0, -0.0005),
        ] {
            let clearance = surface.clearance_at(axial, [radial, 0.0]);
            assert!(
                (clearance - expected).abs() < 1e-12,
                "{axial}, {radial}: {clearance} vs {expected}"
            );
        }
        assert_eq!(GripShape::Cylinder.resolution(), None);
        let uneven = GripShape::revolution(vec![[0.0, 0.01], [0.002, 0.01], [0.003, 0.01]])
            .expect("three stations");
        assert!((uneven.resolution().expect("stations") - 0.001).abs() < 1e-15);
    }

    #[test]
    fn a_profile_needs_two_stations() {
        // One station has no length to interpolate along: it is refused when
        // built and when read, naming the shape, and two are taken.
        for count in [0, 1] {
            let refused = GripShape::revolution(vec![[0.0, 0.01]; count]);
            assert_eq!(
                refused,
                Err(GripShapeError {
                    shape: "Revolution",
                    count
                })
            );
            let refused_sections = GripShape::sections(vec![square(0.0, 0.01); count]);
            assert_eq!(
                refused_sections,
                Err(GripShapeError {
                    shape: "Sections",
                    count
                })
            );
        }
        let read = |json: &str| serde_json::from_str::<GripShape>(json).map_err(|e| e.to_string());
        let error = read(r#"{"Revolution":[[0.0,0.01]]}"#).expect_err("one station");
        assert!(
            error.contains("Revolution") && error.contains("has 1"),
            "{error}"
        );
        let sections_error = read(r#"{"Sections":[{"axial":0.0,"edges":[]}]}"#).expect_err("one");
        assert!(
            sections_error.contains("Sections") && sections_error.contains("has 1"),
            "{sections_error}"
        );
        let two = GripShape::revolution(vec![[0.0, 0.01], [0.01, 0.01]]).expect("two stations");
        let json = serde_json::to_string(&two).expect("written");
        assert_eq!(json, r#"{"Revolution":[[0.0,0.01],[0.01,0.01]]}"#);
        assert_eq!(read(&json), Ok(two));
    }

    #[test]
    fn a_round_measured_shape_closes_as_its_cylinder() {
        // A 20 mm profile and a 256-gon of the same radius, both stationed
        // every millimetre well past the hand, close the stub hand as the
        // cylinder does. The polygon's sides lie 20 × (1 − cos(π/256)) =
        // 0.0015 mm inside the circle, and a phalanx is sampled where the
        // cylinder's is exact, so the angles agree within a milliradian and
        // the reported distances within 0.01 mm.
        let stations: Vec<f64> = (-100..=100).map(|at| f64::from(at) * 0.001).collect();
        let profile = GripShape::revolution(stations.iter().map(|&axial| [axial, 0.02]).collect())
            .expect("stations");
        let sections = GripShape::sections(
            stations
                .iter()
                .map(|&axial| polygon(axial, 0.02, 256))
                .collect(),
        )
        .expect("stations");
        for wrap in [false, true] {
            let mut cylinder = options(0.02, None);
            cylinder.wrap_finger_stages = wrap;
            let reference = solve_hand_grip_closure(&chains_with_thumb(), &cylinder);
            for shape in [&profile, &sections] {
                let mut measured = cylinder.clone();
                measured.surface.shape = shape.clone();
                let closure = solve_hand_grip_closure(&chains_with_thumb(), &measured);
                for (got, want) in closure.poses.iter().zip(&reference.poses) {
                    assert!(
                        (got.flex - want.flex).abs() < 1e-3,
                        "wrap {wrap}, {}: {} vs {}",
                        got.helper,
                        got.flex,
                        want.flex
                    );
                }
                for (got, want) in closure.contacts.iter().zip(&reference.contacts) {
                    assert!(
                        (got.surface_distance - want.surface_distance).abs() < 1e-5,
                        "wrap {wrap}, {}: {} vs {}",
                        got.digit,
                        got.surface_distance,
                        want.surface_distance
                    );
                    assert_eq!(got.contact, want.contact, "{}", got.digit);
                }
            }
        }
    }
}
