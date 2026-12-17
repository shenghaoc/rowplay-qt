// SPDX-License-Identifier: GPL-3.0-or-later
//! The hand grip solver.
//!
//! One time for each hand, at installation, the solver finds the flexion and
//! opposition of each digit that closes the hand around the held equipment.
//! It reports signed contacts. The digit chains are input data in the rest
//! space of the hand, thus this module has no Qt dependency and no I/O.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use glam::{DQuat, DVec3};

mod thumb_wrap;

pub use thumb_wrap::{
    ACROSS_DEGREES, CMC_FLEXION_DEGREES, CMC_PALMAR_ABDUCTION_DEGREES, CMC_PRONATION_DEGREES,
    GripTop, PAD_SEATED, THUMB_FLESH_POINTS, THUMB_RANGE_NAMES, ThumbRest, ThumbSkinPoint,
    ThumbWrap, ThumbWrapPose, ThumbWrapReport, ThumbWrapSearch, assess_thumb_wrap,
    solve_thumb_wrap,
};

/// The hand geometry of one athlete, in the basis of its hand joint. A
/// modelled athlete has its own values in its contract.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandFrame {
    /// The finger curl axis, without the sign of the side.
    pub curl_axis: DVec3,
    /// The contact landmark on the palm surface.
    pub palm_contact: DVec3,
    /// The outward normal of the palm surface.
    pub palm_normal: DVec3,
    /// From the wrist to the middle metacarpal.
    pub long_axis: DVec3,
    /// From the palm to the held channel. Not the palm normal.
    pub channel_direction: DVec3,
    /// The signed seat allowance, added to the equipment radius, in metres.
    pub seat_flesh: f64,
}

impl HandFrame {
    /// Returns the centre of the held equipment, in hand-local coordinates.
    #[must_use]
    pub fn channel_centre(self, radius: f64) -> DVec3 {
        self.palm_contact + self.channel_direction * (self.seat_flesh + radius)
    }

    /// Returns the curl axis, signed from the pinky to the thumb.
    #[must_use]
    pub fn thumbward(self, side: f64) -> DVec3 {
        self.curl_axis * side_sign(side)
    }
}

/// The grip radius of the reference fist measurement, in metres.
pub(crate) const HAND_FIST_REFERENCE_GRIP_RADIUS: f64 = 0.016;
/// The palm cup of the fitted channel: a rotation about the local Y of the
/// `*Fingers` helper, applied before the curl.
pub(crate) const HAND_CLOSURE_CUP: f64 = 0.14;
/// The maximum flexion of the finger stages (MCP, PIP, DIP), in radians.
pub(crate) const FINGER_STAGE_LIMITS: [f64; 3] = [1.57, 1.92, 1.4];
/// The maximum flexion of the thumb stages, in radians.
pub(crate) const THUMB_STAGE_LIMITS: [f64; 3] = [1.0, 1.25, 1.35];
/// The flesh of a digit pad, in metres. The reference fist closes to a
/// channel of radius 0.0169 around the reference grip.
pub(crate) const DEFAULT_DIGIT_FLESH: f64 = 0.0169 - HAND_FIST_REFERENCE_GRIP_RADIUS;
/// The axial allowance for a thumb that presses a flat handle end.
pub(crate) const THUMB_END_PAD_ALLOWANCE: f64 = 0.0095;
/// The number of samples in a stage sweep.
pub(crate) const CLOSURE_EMERGE_SAMPLES: u32 = 24;
/// The grid resolution of the enclosure search.
pub(crate) const WRAP_GRID_STEPS: u32 = 16;
/// The maximum penetration of a final helper point: 0.5 mm.
pub const WRAP_MAX_PENETRATION: f64 = 0.0005;
/// The width of the band around the surface that counts as `contact`.
const CONTACT_BAND: f64 = 0.004;
/// The bisection iterations for each stage.
const BISECT_ITERATIONS: u32 = 28;

/// The hand frame of the tests: one fixed geometry, mirrored by side.
#[cfg(test)]
pub(crate) fn test_frame(side: f64) -> HandFrame {
    let sign = side_sign(side);
    HandFrame {
        curl_axis: DVec3::new(
            -0.612_887_371_993_452_9,
            sign * 0.160_757_343_473_692_55,
            sign * 0.773_644_715_467_145_4,
        ),
        palm_contact: DVec3::new(sign * 0.08, -0.01, 0.035),
        palm_normal: DVec3::new(
            sign * -0.105_201_329_227_192_22,
            -0.851_310_756_379_360_6,
            0.514_006_494_513_087_6,
        ),
        long_axis: DVec3::new(
            sign * 0.925_875_015_308_830_5,
            0.104_985_827_869_791_78,
            0.362_951_004_921_280_2,
        ),
        channel_direction: DVec3::new(
            sign * -0.890_147_655_397_554_8,
            0.026_245_139_716_881_215,
            -0.454_915_755_092_607_9,
        ),
        seat_flesh: 0.028_822_751_448_266_98,
    }
}

// --- vector and quaternion algebra (`glam` and `replay::vector`) --------

use crate::replay::vector::quat_inverse;

// --- solver data model ----------------------------------------------------

/// One joint of a digit chain, in the rest space of the hand.
#[derive(Debug, Clone, PartialEq)]
pub struct DigitJoint {
    /// The helper name (`athleteLeftIndexProximal`, …).
    pub helper: String,
    /// The rest position relative to the hand bone.
    pub position: DVec3,
    /// The rest orientation relative to the hand bone.
    pub quaternion: DQuat,
}

/// The joint chain of one digit, in the rest space of the hand.
#[derive(Debug, Clone, PartialEq)]
pub struct HandDigitChain {
    /// `index` | `middle` | `ring` | `pinky` | `thumb`.
    pub digit: &'static str,
    /// From proximal to distal.
    pub joints: Vec<DigitJoint>,
    /// The estimated tip length after the last joint, in metres.
    pub tip_length: f64,
    /// The `*Fingers` palm-cup helper above the chain. `None` for a thumb.
    pub cup_node: Option<DigitJoint>,
}

/// The held equipment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GripSurface {
    /// The distance of the equipment surface from the channel axis below
    /// the palm, in metres. For a [`GripShape::Cylinder`], the radius of the
    /// drawn part. Do not give the fist radius: the solver adds the flesh.
    pub radius: f64,
    /// The surface on which the digits close.
    pub shape: GripShape,
    /// The axial coordinate of a flat handle end for the thumb, along the
    /// thumb-ward axis. `None` for a continuous shaft.
    pub thumb_end_axial: Option<f64>,
}

/// The surface of the held equipment about the channel axis. The axis goes
/// through the channel centre and is positive to the thumb.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub enum GripShape {
    /// A cylinder of [`GripSurface::radius`], with no ends.
    #[default]
    Cylinder,
    /// Round sections: `[axial, radius]` stations in ascending axial order.
    /// The radius is linear between stations. Each end has a flat cap.
    Revolution(GripStations<[f64; 2]>),
    /// Sections that are not round, in ascending axial order. The signed
    /// distance is linear between stations. Each end has a flat cap.
    Sections(GripStations<GripSection>),
}

impl GripShape {
    /// Makes a [`Self::Revolution`].
    ///
    /// # Errors
    /// Returns [`GripShapeError`] if `profile` has fewer than two stations.
    pub fn revolution(profile: Vec<[f64; 2]>) -> Result<Self, GripShapeError> {
        GripStations::new(profile).map(Self::Revolution)
    }

    /// Makes a [`Self::Sections`].
    ///
    /// # Errors
    /// Returns [`GripShapeError`] if `sections` has fewer than two stations.
    pub fn sections(sections: Vec<GripSection>) -> Result<Self, GripShapeError> {
        GripStations::new(sections).map(Self::Sections)
    }
}

/// The stations of a [`GripShape`]: two or more.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<T>", into = "Vec<T>")]
#[serde(bound(
    serialize = "T: Station + Clone + Serialize",
    deserialize = "T: Station + Deserialize<'de>"
))]
pub struct GripStations<T>(Vec<T>);

/// One station of a [`GripStations`] list.
pub trait Station {
    /// The name of the [`GripShape`] variant, for errors.
    const SHAPE: &'static str;
}

impl Station for [f64; 2] {
    const SHAPE: &'static str = "Revolution";
}

impl Station for GripSection {
    const SHAPE: &'static str = "Sections";
}

/// The error for a grip shape with fewer than two stations.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("a {shape} grip shape needs at least two stations, and this one has {count}")]
pub struct GripShapeError {
    /// The [`GripShape`] variant.
    pub shape: &'static str,
    /// The number of stations.
    pub count: usize,
}

impl<T: Station> GripStations<T> {
    /// Makes the list. The stations must be in ascending axial order.
    ///
    /// # Errors
    /// Returns [`GripShapeError`] if there are fewer than two stations.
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

/// One station of a [`GripShape::Sections`] surface. Its coordinates across
/// the axis are along [`section_basis`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GripSection {
    /// The axial coordinate from the channel centre, in metres.
    pub axial: f64,
    /// The edges of the outline. Each edge goes from its first point to its
    /// second, with the outside of the equipment on its right.
    pub edges: Vec<[[f64; 2]; 2]>,
}

impl GripSurface {
    /// Returns the signed distance from the surface, in metres, of a point
    /// at `axial` and at `across` in the [`section_basis`]. Negative is
    /// inside. The value does not include the flesh.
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
    /// Returns the smallest axial distance between stations, or `None` for
    /// a cylinder.
    #[must_use]
    pub(crate) fn resolution(&self) -> Option<f64> {
        let axials: Vec<f64> = match self {
            Self::Cylinder => return None,
            Self::Revolution(profile) => profile.iter().map(|station| station[0]).collect(),
            Self::Sections(sections) => sections.iter().map(|section| section.axial).collect(),
        };
        axials
            .array_windows()
            .map(|[a, b]| b - a)
            .filter(|step| *step > 0.0)
            .reduce(f64::min)
    }
}

/// Returns the two directions across the channel axis for a [`GripSection`],
/// in the hand frame. The first is the direction of the channel centre from
/// the hand origin, made perpendicular to the thumb-ward axis. The second is
/// the axis × the first.
///
/// The hand roll about its equipment uses the same first direction (`wrist`
/// `orient_hand_with_frame`).
#[must_use]
pub fn section_basis(channel_centre: DVec3, thumbward: DVec3) -> [DVec3; 2] {
    let axis = thumbward.normalize_or_zero();
    let across = (channel_centre + axis * (-channel_centre.dot(axis))).normalize_or_zero();
    [across, axis.cross(across)]
}

/// Returns the signed distance of a point from a capped surface of
/// revolution.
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

/// Returns the signed distance of a point from a capped sectioned surface.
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

/// Inside a capped surface, returns the smaller depth of the side and the
/// caps.
fn inside_caps(side: f64, axial: f64, first: f64, last: f64) -> f64 {
    if side < 0.0 {
        side.max((axial - last).max(first - axial))
    } else {
        side
    }
}

/// Returns the distance from a flat cap. `beyond` is the distance after its
/// plane. `across` is the signed distance from its edge.
fn beyond_cap(beyond: f64, across: f64) -> f64 {
    if across <= 0.0 {
        beyond
    } else {
        beyond.hypot(across)
    }
}

/// Returns the signed distance of a point from the outline of one station:
/// negative on the left of the nearest edge (inside). Where two edges share
/// the nearest point, the edge that faces the point more directly gives the
/// sign.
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
        // Two edges that share the nearest point.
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

/// The flesh below the held bone points of one digit, in metres. The closure
/// holds each point at the surface plus its flesh, thus the skin touches the
/// surface.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StationFlesh {
    /// At the head of the intermediate bone and proximal to it.
    pub intermediate: f64,
    /// At the head of the distal bone.
    pub distal: f64,
    /// Below the pad, for the tip point.
    pub pad: f64,
}

impl StationFlesh {
    /// Makes the same flesh at each station.
    #[must_use]
    pub const fn uniform(flesh: f64) -> Self {
        Self {
            intermediate: flesh,
            distal: flesh,
            pad: flesh,
        }
    }

    /// Returns the flesh below point `point` of a chain with its tip at
    /// point `tip`. The points are the joints, then the tip.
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

/// The [`StationFlesh`] of each finger.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[expect(missing_docs, reason = "the field names are the fingers")]
pub struct FingerFlesh {
    pub index: StationFlesh,
    pub middle: StationFlesh,
    pub ring: StationFlesh,
    pub pinky: StationFlesh,
}

impl FingerFlesh {
    /// Returns the flesh of the named finger. `None` for other names.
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

/// The closure options.
#[derive(Debug, Clone, PartialEq)]
pub struct ClosureOptions {
    /// −1 for the left hand, +1 for the right hand.
    pub side: f64,
    /// The held equipment.
    pub surface: GripSurface,
    /// The opposition at the thumb root (local Z).
    pub thumb_oppose: f64,
    /// The flesh of each finger. `None` uses `DEFAULT_DIGIT_FLESH`.
    pub finger_flesh: Option<FingerFlesh>,
    /// The flesh of the thumb. `None` uses `DEFAULT_DIGIT_FLESH`, or
    /// `THUMB_END_PAD_ALLOWANCE` for a flat handle end.
    pub thumb_flesh: Option<StationFlesh>,
    /// A thumb that wraps the grip with its anatomical axes, in place of
    /// the thumb closure. The pad rests on the backs of the fingers
    /// ([`solve_thumb_wrap`]). [`Self::thumb_oppose`] does not apply.
    pub thumb_wrap: Option<ThumbWrap>,
    /// Solves the three finger stages together for a final enclosure.
    pub wrap_finger_stages: bool,
}

/// The solved pose of one helper.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DigitStagePose {
    /// The helper name.
    pub helper: String,
    /// The flexion about the local X, in radians.
    pub flex: f64,
    /// The opposition about the local Z (thumb root only).
    pub oppose: f64,
    /// A local turn in place of the opposition and the flexion: the joint
    /// of a wrapped thumb ([`ThumbWrap`]).
    #[serde(default)]
    pub turn: Option<DQuat>,
}

/// The contact report of one digit.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DigitContact {
    /// `index` | `middle` | `ring` | `pinky` | `thumb`.
    pub digit: String,
    /// The signed clearance from the equipment surface: the minimum, for the
    /// held bone points, of the distance minus the flesh. Negative is a
    /// penetration.
    pub surface_distance: f64,
    /// The same clearance along each full phalanx segment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segment_surface_distance: Option<f64>,
    /// True if the digit is in a band of 4 mm around the surface.
    pub contact: bool,
    /// The solved tip position, in hand-local space.
    pub tip: DVec3,
}

/// The solved closure.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GripClosure {
    /// One pose for each helper joint, in document order.
    pub poses: Vec<DigitStagePose>,
    /// One report for each digit, in chain order.
    pub contacts: Vec<DigitContact>,
}

// --- solver internals ------------------------------------------------------

fn local_axis(index: usize) -> DVec3 {
    match index {
        0 => DVec3::X,
        1 => DVec3::Y,
        _ => DVec3::Z,
    }
}

fn side_sign(side: f64) -> f64 {
    let s = side.signum();
    if s == 0.0 { 1.0 } else { s }
}

/// Returns the bone rotation for one solved pose. The `*Fingers` cup helper is rest × a Y rotation of `-side * cup`. Each
/// other helper is rest × oppose (local Z) × flex (local X).
#[must_use]
pub fn pose_digit_stage(rest: DQuat, flex: f64, oppose: f64, side: f64, is_cup: bool) -> DQuat {
    if is_cup {
        let sign = side_sign(side);
        return rest
            * DQuat::from_axis_angle(local_axis(1).normalize_or_zero(), -sign * HAND_CLOSURE_CUP);
    }
    let secondary = DQuat::from_axis_angle(local_axis(2).normalize_or_zero(), oppose);
    let curl = DQuat::from_axis_angle(local_axis(0).normalize_or_zero(), -flex);
    rest * (secondary * curl)
}

/// Applies the palm cup to a finger chain, as the renderer does. A chain
/// with no cup node does not change.
fn cup_chain(chain: &HandDigitChain, side: f64) -> HandDigitChain {
    let Some(cup) = &chain.cup_node else {
        return chain.clone();
    };
    let roll = DQuat::from_axis_angle(
        local_axis(1).normalize_or_zero(),
        -side_sign(side) * HAND_CLOSURE_CUP,
    );
    let conjugate = (cup.quaternion * roll) * quat_inverse(cup.quaternion);
    let joints = chain
        .joints
        .iter()
        .map(|joint| DigitJoint {
            helper: joint.helper.clone(),
            position: conjugate * (joint.position - cup.position) + cup.position,
            quaternion: (conjugate * joint.quaternion),
        })
        .collect();
    HandDigitChain {
        digit: chain.digit,
        joints,
        tip_length: chain.tip_length,
        cup_node: chain.cup_node.clone(),
    }
}

/// The forward kinematics of one digit chain. `points[stage]` is the origin
/// of a joint and `points[len]` is the tip. The function does not allocate.
fn digit_points(chain: &HandDigitChain, flexions: &[f64; 3], oppose: f64, points: &mut [DVec3]) {
    let mut parent_position = chain.joints[0].position;
    let mut parent_quaternion = chain.joints[0].quaternion;
    let oppose_rot = DQuat::from_axis_angle(local_axis(2).normalize_or_zero(), oppose);
    let stage_rot = DQuat::from_axis_angle(local_axis(0).normalize_or_zero(), -flexions[0]);
    parent_quaternion = (parent_quaternion * oppose_rot) * stage_rot;
    points[0] = parent_position;
    for stage in 1..chain.joints.len() {
        let joint = &chain.joints[stage];
        let previous = &chain.joints[stage - 1];
        // The rest transform of the child relative to its parent joint.
        let local_position =
            quat_inverse(previous.quaternion) * (joint.position - previous.position);
        let local_quaternion = quat_inverse(previous.quaternion) * joint.quaternion;
        let world_position = (parent_quaternion * local_position) + parent_position;
        let mut world_quaternion = parent_quaternion * local_quaternion;
        let stage_rotation =
            DQuat::from_axis_angle(local_axis(0).normalize_or_zero(), -flexions[stage]);
        world_quaternion *= stage_rotation;
        points[stage] = world_position;
        parent_position = world_position;
        parent_quaternion = world_quaternion;
    }
    let tip_offset = parent_quaternion * DVec3::new(0.0, chain.tip_length, 0.0);
    points[chain.joints.len()] = parent_position + tip_offset;
}

/// Returns the radial distance from a point to the grip axis.
fn distance_to_axis(point: DVec3, centre: DVec3, axis: DVec3) -> f64 {
    let delta = point - centre;
    let along = delta.dot(axis);
    (delta.dot(delta) - along * along).max(0.0).sqrt()
}

/// Returns the minimum clearance of a phalanx segment from a cylinder about
/// the grip axis, with the flesh linear between the two ends.
///
/// The clearance is convex in `t`, thus its minimum is at an end or at its
/// one stationary point. Let `s` and `d` be the radial parts of `start` and
/// `end − start`, `a = d·d`, `b = s·d`, `k` the slope of the flesh,
/// `u = a·t + b` and `D = a·(s·s) − b²`. The stationary point is at
/// `u = k·√(D / (a − k²))` if `a > k²`.
fn segment_clearance(
    start: DVec3,
    end: DVec3,
    centre: DVec3,
    axis: DVec3,
    radius: f64,
    flesh_start: f64,
    flesh_end: f64,
) -> f64 {
    let from = (start - centre) + axis * (-(start - centre).dot(axis));
    let mut run = end - centre;
    run = run + axis * (-run.dot(axis));
    run -= from;
    // `a`, `b` and `s·s` of the derivation.
    let (run_sq, cross, from_sq) = (run.dot(run), from.dot(run), from.dot(from));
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

/// Returns the signed coordinate of a point along the grip axis.
fn axial_coordinate(point: DVec3, centre: DVec3, axis: DVec3) -> f64 {
    (point - centre).dot(axis)
}

/// The frame of the closure about the held surface.
#[derive(Debug, Clone, Copy)]
struct Channel {
    centre: DVec3,
    axis: DVec3,
    across: [DVec3; 2],
    resolution: Option<f64>,
}

impl Channel {
    fn new(centre: DVec3, axis: DVec3, surface: &GripSurface) -> Self {
        Self {
            centre,
            axis,
            across: section_basis(centre, axis),
            resolution: surface.shape.resolution(),
        }
    }
}

/// Returns the signed distance of a bone point from the surface, without
/// its flesh.
fn surface_clearance(surface: &GripSurface, channel: &Channel, point: DVec3) -> f64 {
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
            let delta = point - channel.centre;
            sections_clearance(
                sections,
                delta.dot(channel.axis),
                [delta.dot(channel.across[0]), delta.dot(channel.across[1])],
            )
        }
    }
}

/// Returns the minimum clearance of a phalanx segment. The result is exact
/// against a cylinder. Against a measured shape, the sample interval is not
/// larger than the station interval.
fn phalanx_clearance(
    surface: &GripSurface,
    channel: &Channel,
    [start, end]: [DVec3; 2],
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
    let count = (start.distance(end) / step).ceil().max(1.0);
    let mut least = f64::INFINITY;
    let mut sample = 0.0;
    while sample <= count {
        let along = sample / count;
        let point = start + (end - start) * along;
        let flesh = flesh_start + along * (flesh_end - flesh_start);
        least = least.min(surface_clearance(surface, channel, point) - flesh);
        sample += 1.0;
    }
    least
}

/// Returns the minimum clearance of the constrained points for one set of
/// stage flexions. For a thumb at a flat handle end, the distance is axial.
fn stage_clearance(
    chain: &HandDigitChain,
    flexions: &[f64; 3],
    oppose: f64,
    thumb_end: bool,
    surface: &GripSurface,
    flesh: StationFlesh,
    channel: &Channel,
    first_collision_point: usize,
    points: &mut [DVec3; 4],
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

/// Closes each digit of one hand around an equipment surface.
///
/// The channel axis goes through `frame.channel_centre(radius)` along the
/// curl axis of the frame. Each stage flexes until a constrained bone point
/// touches the surface plus its flesh. The solver minimises penetration but
/// does not prevent it, thus `surface_distance` can be negative.
///
/// Call this function one time at installation, not for each frame.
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
    mut axis: DVec3,
    centre: DVec3,
) -> GripClosure {
    let posed: Vec<HandDigitChain> = chains
        .iter()
        .map(|chain| cup_chain(chain, options.side))
        .collect();
    // The axis must point from the pinky to the index on the two hands.
    let index = posed.iter().find(|chain| chain.digit == "index");
    let pinky = posed.iter().find(|chain| chain.digit == "pinky");
    if let (Some(index), Some(pinky)) = (index, pinky) {
        let delta = index.joints[0].position - pinky.joints[0].position;
        if delta.dot(axis) < 0.0 {
            axis = -axis;
        }
    }

    let channel = Channel::new(centre, axis, &options.surface);
    let mut closure = GripClosure::default();
    let mut points = [DVec3::ZERO; 4];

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
        let thumb_end = is_thumb && options.surface.thumb_end_axial.is_some();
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
        if let Some(wrap) = options.thumb_wrap.as_ref().filter(|_| is_thumb) {
            let turns = wrap.turns(chain);
            thumb_wrap::turned_points(chain, &turns, &mut points);
            report_digit(
                chain,
                &points,
                [Some(turns[0]), Some(turns[1]), Some(turns[2])],
                [&flexions, &[0.0; 3]],
                thumb_end,
                chain.joints.len(),
                &options.surface,
                digit_flesh(thumb_end),
                &channel,
                false,
                &mut closure,
            );
            continue;
        }
        let flesh = digit_flesh(thumb_end);
        let tip = chain.joints.len();

        // A radial thumb is almost parallel to the shaft, thus only its pad
        // tip is constrained. For a finger, each point distal to the stage
        // is constrained.
        let first_collision_point = |stage: usize| {
            if is_thumb && !thumb_end {
                chain.joints.len()
            } else {
                stage + 1
            }
        };
        macro_rules! clearance {
            ($stage:expr) => {
                stage_clearance(
                    chain,
                    &flexions,
                    oppose,
                    thumb_end,
                    &options.surface,
                    flesh,
                    &channel,
                    first_collision_point($stage),
                    &mut points,
                )
            };
        }

        let mut wrapped_solved = false;
        if options.wrap_finger_stages && !is_thumb {
            // Search the three joint ranges together for a final pose in
            // which each phalanx segment is outside the equipment.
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
                        // The tip test and the point test are less costly
                        // than the phalanx test.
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
                // The stage starts outside the surface.
                flexions[stage] = limit;
                if clearance!(stage) > 0.0 {
                    // The sweep is not monotone and can touch the surface in
                    // the middle of the range. Scan, then bisect.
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
                            // No touch. A finger stage that is not the last
                            // curls fully, to move the next segment around
                            // the shaft. The other stages hold the nearest
                            // approach.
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
                // Full flexion touches the surface. Bisect [0, limit].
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

            // The stage starts inside the surface. Close until the segment
            // comes out on the far side. Sample first, then bisect.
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
                    // No flexion in the range is clear. Hold the flexion
                    // with the smallest penetration.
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
            thumb_end,
            first_collision_point(0),
            &options.surface,
            flesh,
            &channel,
            false,
            &mut points,
            &mut closure,
        );
    }
    closure
}

/// Returns the contact reports of a solved closure against its surface on a
/// different channel, through `centre` along `axis`. The digits keep their
/// solved poses. Use it for equipment that moves in the closed hand, for
/// example a pole that pivots.
#[must_use]
pub fn closure_clearance(
    chains: &[HandDigitChain],
    options: &ClosureOptions,
    closure: &GripClosure,
    centre: DVec3,
    mut axis: DVec3,
) -> Vec<DigitContact> {
    let posed: Vec<HandDigitChain> = chains
        .iter()
        .map(|chain| cup_chain(chain, options.side))
        .collect();
    let index = posed.iter().find(|chain| chain.digit == "index");
    let pinky = posed.iter().find(|chain| chain.digit == "pinky");
    if let (Some(index), Some(pinky)) = (index, pinky) {
        let delta = index.joints[0].position - pinky.joints[0].position;
        if delta.dot(axis) < 0.0 {
            axis = -axis;
        }
    }
    let channel = Channel::new(centre, axis, &options.surface);
    let mut measured = GripClosure::default();
    let mut points = [DVec3::ZERO; 4];
    for chain in &posed {
        let is_thumb = chain.digit == "thumb";
        let mut flexions = [0.0_f64; 3];
        let mut oppose = 0.0;
        let mut turns = [None; 3];
        for (stage, joint) in chain.joints.iter().enumerate() {
            if let Some(pose) = closure
                .poses
                .iter()
                .find(|pose| pose.helper == joint.helper)
            {
                flexions[stage] = pose.flex;
                turns[stage] = pose.turn;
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
        if let [Some(cmc), Some(mcp), Some(ip)] = turns {
            thumb_wrap::turned_points(chain, &[cmc, mcp, ip], &mut points);
            report_digit(
                chain,
                &points,
                turns,
                [&flexions, &[oppose, 0.0, 0.0]],
                thumb_end,
                first_point,
                &options.surface,
                flesh,
                &channel,
                !is_thumb,
                &mut measured,
            );
            continue;
        }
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
    points: &mut [DVec3; 4],
    closure: &mut GripClosure,
) {
    digit_points(chain, flexions, oppose, points);
    report_digit(
        chain,
        points,
        [None; 3],
        [flexions, &[oppose, 0.0, 0.0]],
        thumb_end,
        first_point,
        surface,
        flesh,
        channel,
        report_segments,
        closure,
    );
}

/// Records the posed `points` of a digit: its contact and the pose of each
/// helper, from `turns` or from `[flexions, opposes]`.
fn report_digit(
    chain: &HandDigitChain,
    points: &[DVec3; 4],
    turns: [Option<DQuat>; 3],
    [flexions, opposes]: [&[f64; 3]; 2],
    thumb_end: bool,
    first_point: usize,
    surface: &GripSurface,
    flesh: StationFlesh,
    channel: &Channel,
    report_segments: bool,
    closure: &mut GripClosure,
) {
    let tip = chain.joints.len();
    let mut surface_distance = f64::INFINITY;
    // The same constrained points as in the solver.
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
            oppose: opposes[stage],
            turn: turns[stage],
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test finger chain: three joints in a line along +Y. The index and
    /// pinky chains set the thumb-ward sign.
    fn chain(digit: &'static str, root: DVec3) -> HandDigitChain {
        let joints = (0..3)
            .map(|stage| DigitJoint {
                helper: format!("test:{digit}:{stage}"),
                position: DVec3::new(root[0], root[1] + 0.02 * f64::from(stage), root[2]),
                quaternion: DQuat::IDENTITY,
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
            chain("index", DVec3::new(0.03, 0.0, 0.0)),
            chain("middle", DVec3::ZERO),
            chain("pinky", DVec3::new(-0.03, 0.0, 0.0)),
            chain("thumb", DVec3::new(0.03, -0.04, 0.0)),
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
            thumb_wrap: None,
            wrap_finger_stages: false,
        }
    }

    fn solve(chains: &[HandDigitChain], options: &ClosureOptions) -> GripClosure {
        solve_hand_grip_closure_with_frame(chains, options, test_frame(options.side))
    }

    /// The least distance below a pivoting grip top is the least of the
    /// distances at dense pivots, whether the least is at an end of the
    /// range or inside it.
    #[test]
    fn the_grip_top_is_below_at_every_pivot() {
        let top = GripTop {
            anchor: DVec3::new(0.01, -0.02, 0.03),
            thumbward: DVec3::Y,
            distal: DVec3::Z,
            height: 0.05,
            pivots: [0.0, 0.4],
        };
        for point in [
            DVec3::new(0.0, 0.02, 0.0),
            DVec3::new(0.0, 0.0, 0.05),
            DVec3::new(0.0, 0.03, -0.04),
            DVec3::new(0.0, -0.02, 0.06),
        ] {
            let sampled = (0..=4000)
                .map(|k| {
                    let turn = 0.4 * f64::from(k) / 4000.0;
                    let axis = turn.cos() * top.thumbward + turn.sin() * top.distal;
                    (top.anchor + axis * top.height - point).dot(axis)
                })
                .fold(f64::INFINITY, f64::min);
            assert!(
                (top.below(point) - sampled).abs() < 1e-8,
                "{point}: {} against {sampled}",
                top.below(point)
            );
        }
    }

    #[test]
    fn stage_application_composes_rest_oppose_flex() {
        let rest = DQuat::IDENTITY;
        let posed = pose_digit_stage(rest, 0.5, 0.25, 1.0, false);
        let expected = DQuat::from_axis_angle(local_axis(2).normalize_or_zero(), 0.25)
            * DQuat::from_axis_angle(local_axis(0).normalize_or_zero(), -0.5);
        for (got, want) in posed.to_array().into_iter().zip(expected.to_array()) {
            assert!((got - want).abs() < 1e-15);
        }
        // The cup ignores the flex and the oppose.
        let cup = pose_digit_stage(rest, 0.5, 0.25, 1.0, true);
        let expected_cup =
            DQuat::from_axis_angle(local_axis(1).normalize_or_zero(), -HAND_CLOSURE_CUP);
        for (got, want) in cup.to_array().into_iter().zip(expected_cup.to_array()) {
            assert!((got - want).abs() < 1e-15);
        }
        // The cup mirrors by side.
        let cup_left = pose_digit_stage(rest, 0.5, 0.25, -1.0, true);
        assert!((cup_left.y + expected_cup.y).abs() < 1e-15);
        assert!((cup_left.w - expected_cup.w).abs() < 1e-15);
    }

    #[test]
    fn every_solved_flexion_stays_within_anatomical_limits() {
        // The gate walk does the check of the reach of real hands. This test
        // does the check of the limits only.
        let closure = solve(&chains_with_thumb(), &options(0.02, None));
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
        let closure = solve(&chains_with_thumb(), &options(0.02, None));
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
    fn a_wrapped_thumb_turns_the_thumb_and_nothing_else() {
        let chains = chains_with_thumb();
        let held = options(0.02, None);
        let plain = solve(&chains, &held);
        let mut wrapped = held.clone();
        let pose = ThumbWrapPose {
            cmc: [0.3, -0.2, 0.1],
            mcp: 0.4,
            ip: 0.5,
        };
        wrapped.thumb_wrap = Some(ThumbWrap {
            pad: DVec3::new(0.2, -0.3, -0.9).normalize(),
            pose,
        });
        let closure = solve(&chains, &wrapped);
        for (with, without) in closure.poses.iter().zip(&plain.poses) {
            if with.helper.starts_with("test:thumb") {
                assert!(with.turn.is_some(), "{} has no turn", with.helper);
                assert_eq!((with.flex, with.oppose), (0.0, 0.0));
            } else {
                assert_eq!(with, without, "a finger moved");
            }
        }
        // The pivot measure poses the thumb from the same turns.
        let frame = test_frame(1.0);
        let again = closure_clearance(
            &chains,
            &wrapped,
            &closure,
            frame.channel_centre(wrapped.surface.radius),
            frame.curl_axis,
        );
        let thumb = |contacts: &[DigitContact]| {
            contacts
                .iter()
                .find(|contact| contact.digit == "thumb")
                .expect("the thumb's report")
                .clone()
        };
        assert_eq!(thumb(&again).tip, thumb(&closure.contacts).tip);
    }

    #[test]
    fn a_wrap_of_zero_is_the_rest_thumb() {
        let chains = chains_with_thumb();
        let thumb = chains
            .iter()
            .find(|chain| chain.digit == "thumb")
            .expect("a thumb");
        let wrap = ThumbWrap {
            pad: DVec3::new(0.1, 0.4, -0.9).normalize(),
            pose: ThumbWrapPose {
                cmc: [0.0; 3],
                mcp: 0.0,
                ip: 0.0,
            },
        };
        let mut turned = [DVec3::ZERO; 4];
        thumb_wrap::turned_points(thumb, &wrap.turns(thumb), &mut turned);
        let mut rest = [DVec3::ZERO; 4];
        digit_points(thumb, &[0.0; 3], 0.0, &mut rest);
        for (a, b) in turned.iter().zip(&rest) {
            assert!(a.distance(*b) < 1e-12, "{a} vs {b}");
        }
    }

    #[test]
    fn a_wrapped_thumb_flexes_toward_its_pad() {
        let chains = chains_with_thumb();
        let thumb = chains
            .iter()
            .find(|chain| chain.digit == "thumb")
            .expect("a thumb");
        let pad = DVec3::new(0.1, 0.4, -0.9).normalize();
        let tip = |pose: ThumbWrapPose| {
            let mut points = [DVec3::ZERO; 4];
            thumb_wrap::turned_points(thumb, &ThumbWrap { pad, pose }.turns(thumb), &mut points);
            points
        };
        let rest = tip(ThumbWrapPose {
            cmc: [0.0; 3],
            mcp: 0.0,
            ip: 0.0,
        });
        // Each flexion moves the distal points to the pad side of the bone
        // above the joint.
        for (stage, pose) in [
            ThumbWrapPose {
                cmc: [0.2, 0.0, 0.0],
                mcp: 0.0,
                ip: 0.0,
            },
            ThumbWrapPose {
                cmc: [0.0; 3],
                mcp: 0.2,
                ip: 0.0,
            },
            ThumbWrapPose {
                cmc: [0.0; 3],
                mcp: 0.0,
                ip: 0.2,
            },
        ]
        .into_iter()
        .enumerate()
        {
            let bent = tip(pose);
            let local = thumb.joints[stage].quaternion.inverse() * pad;
            let pad_side = thumb.joints[stage].quaternion
                * (local - DVec3::Y * local.dot(DVec3::Y)).normalize();
            assert!(
                (bent[3] - rest[3]).dot(pad_side) > 0.0,
                "stage {stage} does not flex to the pad"
            );
        }
    }

    #[test]
    fn an_unreachably_thin_shaft_leaves_the_tip_short() {
        // The chains cannot get to a shaft of 0.1 mm. The report must show
        // no contact.
        let closure = solve(&chains_with_thumb(), &options(0.0001, None));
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
        // The solver adds the flesh to the surface radius.
        let thin = solve(&chains_with_thumb(), &options(0.02, None));
        let mut fat_options = options(0.02, None);
        let fat_flesh = StationFlesh::uniform(DEFAULT_DIGIT_FLESH + 0.005);
        fat_options.finger_flesh = Some(FingerFlesh {
            index: fat_flesh,
            middle: fat_flesh,
            ring: fat_flesh,
            pinky: fat_flesh,
        });
        let fat = solve(&chains_with_thumb(), &fat_options);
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
        // Points: proximal joint 0, intermediate 1, distal 2, tip 3. Point 0
        // is not held.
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
        // `None` is equal to the uniform default allowances.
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
                solve(&chains_with_thumb(), &unset),
                solve(&chains_with_thumb(), &set)
            );
        }
    }

    #[test]
    fn segment_clearance_by_hand() {
        let z = DVec3::Z;
        let origin = DVec3::ZERO;
        // Parallel to the axis at 0.03 m: 0.03 − 0.02 − 0.008 = 0.002.
        let along = segment_clearance(
            DVec3::new(0.03, 0.0, 0.0),
            DVec3::new(0.03, 0.0, 0.05),
            origin,
            z,
            0.02,
            0.004,
            0.008,
        );
        assert!((along - 0.002).abs() < 1e-15, "{along}");
        // Radially outward from 0.025 to 0.035 m: 0.003 + 0.004t, minimum
        // 0.003. With an end flesh of 0.014: 0.003 − 0.002t, minimum 0.001.
        let outward = segment_clearance(
            DVec3::new(0.025, 0.0, 0.0),
            DVec3::new(0.035, 0.0, 0.0),
            origin,
            z,
            0.02,
            0.002,
            0.008,
        );
        assert!((outward - 0.003).abs() < 1e-15, "{outward}");
        let steep = segment_clearance(
            DVec3::new(0.025, 0.0, 0.0),
            DVec3::new(0.035, 0.0, 0.0),
            origin,
            z,
            0.02,
            0.002,
            0.014,
        );
        assert!((steep - 0.001).abs() < 1e-15, "{steep}");
        // Across the axis at 0.03 m: 0.03 − 0.02 − 0.005 = 0.005.
        let across = segment_clearance(
            DVec3::new(0.03, -0.01, 0.0),
            DVec3::new(0.03, 0.01, 0.0),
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
        // The exact minimum is not above a sample of 2^16 intervals, and not
        // more than 1e-6 m below the lowest sample.
        let axis = DVec3::new(0.2, -0.3, 0.9).normalize_or_zero();
        let centre = DVec3::new(0.01, 0.02, -0.01);
        let cases = [
            (
                DVec3::new(0.04, -0.03, 0.0),
                DVec3::new(0.03, 0.04, 0.02),
                0.0,
                0.008,
            ),
            (
                DVec3::new(0.04, -0.03, 0.0),
                DVec3::new(0.03, 0.04, 0.02),
                0.011,
                0.007,
            ),
            (
                DVec3::new(0.05, 0.01, 0.01),
                DVec3::new(0.02, 0.03, -0.01),
                0.009,
                0.009,
            ),
            (
                DVec3::new(0.03, 0.03, 0.0),
                DVec3::new(0.031, 0.029, 0.04),
                0.012,
                0.003,
            ),
        ];
        for (start, end, flesh_start, flesh_end) in cases {
            let exact = segment_clearance(start, end, centre, axis, 0.016, flesh_start, flesh_end);
            let steps = 1 << 16;
            let sampled = (0..=steps)
                .map(|step| {
                    let t = f64::from(step) / f64::from(steps);
                    let point = start + (end - start) * t;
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
        // The report for a flat handle end is an axial distance.
        let closure = solve(&chains_with_thumb(), &options(0.02, Some(0.01)));
        let thumb = closure
            .contacts
            .iter()
            .find(|c| c.digit == "thumb")
            .unwrap();
        assert!(thumb.surface_distance.is_finite());
        // Only the thumb root has an opposition.
        let root = closure
            .poses
            .iter()
            .find(|pose| pose.helper == "test:thumb:0")
            .unwrap();
        assert!((root.oppose.abs() - 0.3).abs() < 1e-12);
    }

    #[test]
    fn wrap_mode_never_reports_beyond_the_penetration_bound() {
        // If the enclosure search finds no pose, the sequential solver runs
        // and gives no segment report.
        let mut wrap_options = options(0.02, None);
        wrap_options.wrap_finger_stages = true;
        let closure = solve(&chains_with_thumb(), &wrap_options);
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
        let first = solve(&chains_with_thumb(), &options(0.023, Some(0.04)));
        let second = solve(&chains_with_thumb(), &options(0.023, Some(0.04)));
        assert_eq!(first, second);
    }

    /// A square outline with the half-side `half`, counter-clockwise.
    fn square(axial: f64, half: f64) -> GripSection {
        let corners = [[half, -half], [half, half], [-half, half], [-half, -half]];
        GripSection {
            axial,
            edges: (0..4)
                .map(|at| [corners[at], corners[(at + 1) % 4]])
                .collect(),
        }
    }

    /// A regular polygon with the corner radius `radius`, counter-clockwise.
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
        // A 20 mm square. At (9, 9) two sides are at the same distance.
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
            // Halfway, 12 mm out: 2 + 0.5 × (−8 − 2) = −3 mm.
            (0.005, [0.012, 0.0], -0.003),
            // 3 mm after the cap and 4 mm out from its side: 5 mm.
            (0.013, [0.024, 0.0], 0.005),
            // 3 mm after the cap, on the axis.
            (0.013, [0.0, 0.0], 0.003),
            // 2 mm before the small square, on the axis.
            (-0.002, [0.0, 0.0], 0.002),
            // 1 mm before the cap, on the axis: −19 mm from the sides, 1 mm
            // from the cap.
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
        // A radius of 10 mm at −10 mm and of 20 mm at +10 mm.
        let surface = GripSurface {
            radius: 0.015,
            shape: GripShape::revolution(vec![[-0.01, 0.01], [0.01, 0.02]]).expect("two stations"),
            thumb_end_axial: None,
        };
        for (axial, radial, expected) in [
            // The radius is 15 mm halfway.
            (0.0, 0.017, 0.002),
            // 3 mm after the top and 4 mm out from its rim: 5 mm.
            (0.013, 0.024, 0.005),
            // 0.5 mm above the bottom cap, on the axis.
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
        // The sides of the 256-sided polygon are 20 × (1 − cos(π/256)) =
        // 0.0015 mm inside the circle. Thus the angles agree to 1 mrad and
        // the distances to 0.01 mm.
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
            let reference = solve(&chains_with_thumb(), &cylinder);
            for shape in [&profile, &sections] {
                let mut measured = cylinder.clone();
                measured.surface.shape = shape.clone();
                let closure = solve(&chains_with_thumb(), &measured);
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
