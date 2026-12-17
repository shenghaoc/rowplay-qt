// SPDX-License-Identifier: GPL-3.0-or-later
//! The thumb that wraps a pole grip.
//!
//! In the power grip of Napier (1956), second variant, the thumb wraps the
//! shaft from the side opposite the fingers and rests across the backs of
//! the index and middle fingers. The opposition of the other closures turns
//! the thumb about the local Z of its root, which is tangential to the
//! shaft. That turn cannot put the pad on the fingers. This module gives the
//! thumb base the three rotations of the carpometacarpal (CMC) joint and
//! flexes the metacarpophalangeal (MCP) and interphalangeal (IP) joints
//! about their anatomical axes. The axes come from the pad of the thumb,
//! which is measured on the mesh: the bone rolls of the rig are not the
//! anatomy.
//!
//! The search runs one time for each athlete and grip, at build time. The
//! closure then applies the stored pose ([`ThumbWrap`]).
//!
//! # Axes
//!
//! At each thumb joint, the pronation axis is the bone (local Y), the
//! abduction axis is the pad direction made square to the bone and the
//! flexion axis is the bone × the abduction axis. A positive flexion turns
//! the bone toward the pad. The CMC turn is flexion × abduction × pronation
//! about the axes of the rest pose. The MCP and the IP flex about their own
//! flexion axes.
//!
//! # Ranges
//!
//! The ranges are measured on the posed metacarpal against the hand, not
//! against the rest pose. The thumb is in the human range if each value is
//! in its range:
//!
//! - Flexion: [`CMC_FLEXION_DEGREES`], the angle of the metacarpal from the
//!   long axis of the hand to the radial side, in the palm plane.
//! - Palmar abduction: [`CMC_PALMAR_ABDUCTION_DEGREES`], the angle between
//!   the thumb metacarpal and the second metacarpal in the plane square to
//!   the palm.
//! - Pronation: [`CMC_PRONATION_DEGREES`], the turn of the thumbnail from
//!   the back of the hand about the metacarpal.
//! - The MCP and IP flexions: `0` to the thumb stage limits of the closure.
//!
//! # The wrap
//!
//! The thumb wraps across the front of the grip toward the fingertips: the
//! tip is in the half of the grip away from the palm, and the distal
//! phalanx is within [`ACROSS_DEGREES`] of the direction round the grip.
//! No point of the proximal and the distal phalanx, with the flesh measured
//! on the mesh at that point ([`ThumbWrapSearch::flesh`]), goes into the
//! grip or a finger. The metacarpal is not tested: it is in the thenar,
//! which the seat of the hand on the grip places. The skin of the distal
//! phalanx ([`ThumbWrapSearch::distal_skin`]), the IP and the MCP are below
//! the top of the grip at each pivot of the pole in the hand
//! ([`ThumbWrapSearch::grip_top`]). The pad need not touch anything: a
//! pole held by its strap needs no thumb pressure.
//!
//! # The search
//!
//! A grid of 5° in the CMC and 0.125 rad in the MCP and the IP gives the 8
//! best poses: the least violation of the wrap first, then the
//! largest smallest margin. The Nelder–Mead solver of `argmin` refines
//! each seed in [`SIMPLEX_SIZES`] runs, each from the best pose so far. Of the
//! poses that wrap, the search keeps the most relaxed: the pose with the
//! largest smallest margin to the limits of the five ranges, each margin as
//! a fraction of its range. The search is deterministic.
//!
//! # Sources
//!
//! - Napier JR. The prehensile movements of the human hand. J Bone Joint
//!   Surg Br 1956;38-B(4):902–913.
//! - Cooney WP, Lucca MJ, Chao EY, Linscheid RL. The kinesiology of the
//!   thumb trapeziometacarpal joint. J Bone Joint Surg Am
//!   1981;63(9):1371–1381. Their 48°, 38° and 80° are the reference posture
//!   of the trapezium frame, not the centres of the ranges.
//! - Chang LY, Pollard NS. Method for determining kinematic parameters of
//!   the in vivo thumb carpometacarpal joint. IEEE Trans Biomed Eng
//!   2008;55(7):1897–1906. Their active arcs, 76°, 43° and 23°, are wider
//!   than those of Cooney et al.
//! - Barakat MJ, Field J, Taylor J. The range of movement of the thumb.
//!   Hand (N Y) 2013;8(2):179–182, doi:10.1007/s11552-013-9492-y. Palmar
//!   abduction in the standard terminology of the IFSSH: the angle between
//!   the first and the second metacarpals.
//! - Jarque-Bou NJ et al. Appl Sci 2021;11:3158. The MCP has no abduction.

use argmin::core::{CostFunction, Executor};
use argmin::solver::neldermead::NelderMead;
use argmin_math::{ArgminAdd, ArgminMul, ArgminSub};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};

use super::{
    Channel, ClosureOptions, FingerFlesh, HandDigitChain, HandFrame, StationFlesh,
    THUMB_STAGE_LIMITS, cup_chain, digit_points, side_sign, solve_hand_grip_closure_with_frame,
    surface_clearance,
};

/// The CMC flexion range in degrees: the 53° flexion-extension arc of
/// Cooney et al. (1981) about the 48° of their reference posture.
pub const CMC_FLEXION_DEGREES: [f64; 2] = [21.5, 74.5];
/// The CMC palmar abduction range in degrees. The upper limit is the 70°
/// below the largest healthy value, 71°, of Barakat et al. (2013): 61.2° ±
/// 4.4°.
pub const CMC_PALMAR_ABDUCTION_DEGREES: [f64; 2] = [0.0, 70.0];
/// The CMC pronation range in degrees: the 17° axial rotation arc of Cooney
/// et al. (1981) about the 80° of their reference posture.
pub const CMC_PRONATION_DEGREES: [f64; 2] = [71.5, 88.5];
/// The gap at which the pad is seated, in metres: the line of
/// `docs/athlete.md`.
pub const PAD_SEATED: f64 = 0.002;
/// The largest angle of the distal phalanx from the direction round the
/// grip, in degrees. A larger angle lies along the pole.
pub const ACROSS_DEGREES: f64 = 45.0;
/// The points of each thumb bone at which the flesh is measured, from the
/// joint to the next joint or the tip, in even steps.
pub const THUMB_FLESH_POINTS: usize = 9;

/// The span of the search about the rest pose: flexion, abduction and
/// pronation, in degrees.
const SPAN_DEGREES: [f64; 3] = [70.0, 70.0, 50.0];
/// The steps of the coarse grid: the CMC (degrees) and the MCP and IP (rad).
const COARSE_STEP: [f64; 2] = [5.0, 0.125];
/// The violation within which a coarse pose is a seed, in metres.
const SEED_SLACK: f64 = 0.006;
/// The front of the grip: the half away from the palm, as the tip angle
/// from the palm, in radians.
const FRONT: [f64; 2] = [
    std::f64::consts::FRAC_PI_2,
    3.0 * std::f64::consts::FRAC_PI_2,
];
/// The number of seeds that the refinement starts from.
const SEEDS: usize = 8;

/// The stored pose of a wrapped thumb.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ThumbWrapPose {
    /// The CMC flexion, abduction and pronation about the axes of the rest
    /// pose, in radians.
    pub cmc: [f64; 3],
    /// The MCP flexion, in radians.
    pub mcp: f64,
    /// The IP flexion, in radians.
    pub ip: f64,
}

/// A thumb that wraps the grip, for [`ClosureOptions::thumb_wrap`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThumbWrap {
    /// The pad direction of the distal thumb bone at rest, in the rest
    /// space of the hand.
    pub pad: DVec3,
    /// The pose.
    pub pose: ThumbWrapPose,
}

/// A vertex of the skin of the thumb, posed by its weights to the three
/// thumb bones as the drawn skin is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ThumbSkinPoint {
    /// The bind position in the local frame of the distal bone, from its
    /// joint, in metres.
    pub at: DVec3,
    /// The skin weights to the metacarpal, the proximal and the distal
    /// bone. The rest of the weight is on bones that the thumb does not
    /// move.
    pub weights: [f64; 3],
}

/// The input of [`solve_thumb_wrap`].
#[derive(Debug, Clone, PartialEq)]
pub struct ThumbWrapSearch {
    /// The pad direction of the distal thumb bone at rest, in the rest
    /// space of the hand.
    pub pad: DVec3,
    /// The flesh on the back of each finger, from the bone axis to the skin.
    pub finger_backs: FingerFlesh,
    /// The flesh of the thumb on the pad side, from the bone axis to the
    /// skin, at [`THUMB_FLESH_POINTS`] points of each bone: the metacarpal,
    /// the proximal and the distal phalanx. The last point of the distal
    /// phalanx is the tip.
    pub flesh: [[f64; THUMB_FLESH_POINTS]; 3],
    /// The vertices that bound the skin of the distal phalanx in every
    /// direction, the tip and the pad included.
    pub distal_skin: Vec<ThumbSkinPoint>,
    /// The top of the grip over the pivots of the pole in the hand.
    pub grip_top: GripTop,
}

/// The top of a grip that pivots in the hand about an anchor, over a range
/// of pivots. At the pivot `t`, the grip axis is
/// `cos t · thumbward + sin t · distal`, and the top is `height` from the
/// anchor along it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GripTop {
    /// The anchor of the pivot.
    pub anchor: DVec3,
    /// The thumb-ward grip axis at pivot 0.
    pub thumbward: DVec3,
    /// The direction to which a positive pivot turns the axis, square to
    /// [`Self::thumbward`].
    pub distal: DVec3,
    /// The distance of the top from the anchor along the axis, in metres.
    pub height: f64,
    /// The least and the most pivot, in radians.
    pub pivots: [f64; 2],
}

impl GripTop {
    /// Returns the least distance of `point` below the top over the pivots,
    /// in metres. The distance is `A cos t + B sin t + height`, thus its
    /// least value is at an end of the range or at its one minimum.
    #[must_use]
    pub fn below(&self, point: DVec3) -> f64 {
        let from = self.anchor - point;
        let (a, b) = (from.dot(self.thumbward), from.dot(self.distal));
        let at = |turn: f64| {
            let (sin, cos) = turn.sin_cos();
            a * cos + b * sin + self.height
        };
        let [least, most] = self.pivots;
        let minimum = b.atan2(a) + std::f64::consts::PI;
        [minimum - std::f64::consts::TAU, minimum]
            .into_iter()
            .filter(|turn| (least..=most).contains(turn))
            .map(at)
            .fold(at(least).min(at(most)), f64::min)
    }
}

/// What the pad of a wrapped thumb is nearest to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThumbRest {
    /// The backs of the index and middle fingers.
    FingerBacks,
    /// The grip.
    Grip,
}

/// The ranges of a wrapped thumb, in the order of
/// [`ThumbWrapReport::margins`].
pub const THUMB_RANGE_NAMES: [&str; 5] = [
    "CMC flexion",
    "CMC palmar abduction",
    "CMC pronation",
    "MCP flexion",
    "IP flexion",
];

/// The assessment of one wrapped thumb pose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThumbWrapReport {
    /// The pose.
    pub pose: ThumbWrapPose,
    /// The CMC flexion, palmar abduction and pronation against the hand, in
    /// degrees.
    pub cmc_degrees: [f64; 3],
    /// The margin to the nearer limit of each range, as a fraction of the
    /// range, in the order of [`THUMB_RANGE_NAMES`].
    pub margins: [f64; 5],
    /// What the pad is nearest to.
    pub rest: ThumbRest,
    /// The gap between the skin of the pad and the backs of the index and
    /// middle fingers or the grip, whichever is nearer, in metres.
    pub gap: f64,
    /// The smallest clearance of the sampled thumb from the grip and the
    /// fingers, in metres.
    pub clearance: f64,
    /// The least distance of the skin of the distal phalanx, the tip and
    /// the pad included, below the top of the grip over the pivots, in
    /// metres.
    pub tip_below_top: f64,
    /// The least distance of the MCP and the IP below the top of the grip
    /// over the pivots, in metres.
    pub joints_below_top: f64,
    /// The angle of the tip about the grip axis from the palm, toward the
    /// fingertips, in degrees. The front of the grip is from 90° to 270°.
    pub tip_angle: f64,
    /// The angle of the distal phalanx from the direction round the grip
    /// toward the fingertips, in degrees.
    pub across: f64,
}

impl ThumbWrapReport {
    /// Returns the smallest margin.
    #[must_use]
    pub fn least_margin(&self) -> f64 {
        self.margins.iter().copied().fold(f64::INFINITY, f64::min)
    }

    /// Returns true if the pad is seated: its gap is no larger than
    /// [`PAD_SEATED`].
    #[must_use]
    pub fn seated(&self) -> bool {
        self.gap <= PAD_SEATED
    }
}

/// The anatomical axes of each thumb joint, in the local frame of the
/// joint: flexion, abduction and pronation.
fn joint_axes(chain: &HandDigitChain, pad: DVec3) -> [[DVec3; 3]; 3] {
    let mut axes = [[DVec3::ZERO; 3]; 3];
    for (joint_axes, joint) in axes.iter_mut().zip(&chain.joints) {
        let local = joint.quaternion.inverse() * pad;
        let abduction = (local - DVec3::Y * local.dot(DVec3::Y)).normalize();
        *joint_axes = [DVec3::Y.cross(abduction), abduction, DVec3::Y];
    }
    axes
}

/// Returns the local turn of each thumb joint for `pose` with the joint
/// axes `axes`. The pose of a helper is its rest × its turn.
fn joint_turns(axes: &[[DVec3; 3]; 3], pose: &ThumbWrapPose) -> [DQuat; 3] {
    let [flexion, abduction, pronation] = pose.cmc;
    [
        DQuat::from_axis_angle(axes[0][0], flexion)
            * DQuat::from_axis_angle(axes[0][1], abduction)
            * DQuat::from_axis_angle(axes[0][2], pronation),
        DQuat::from_axis_angle(axes[1][0], pose.mcp),
        DQuat::from_axis_angle(axes[2][0], pose.ip),
    ]
}

impl ThumbWrap {
    /// Returns the local turn of each joint of the thumb `chain`, in chain
    /// order.
    #[must_use]
    pub fn turns(&self, chain: &HandDigitChain) -> [DQuat; 3] {
        joint_turns(&joint_axes(chain, self.pad), &self.pose)
    }
}

/// The forward kinematics of a chain with a local turn for each joint.
pub(super) fn turned_points(chain: &HandDigitChain, turns: &[DQuat; 3], points: &mut [DVec3; 4]) {
    turned_points_and_orientations(chain, turns, points);
}

/// As [`turned_points`], and returns the posed orientation of each bone.
fn turned_points_and_orientations(
    chain: &HandDigitChain,
    turns: &[DQuat; 3],
    points: &mut [DVec3; 4],
) -> [DQuat; 3] {
    let mut parent_position = chain.joints[0].position;
    let mut parent_quaternion = chain.joints[0].quaternion * turns[0];
    let mut orientations = [parent_quaternion; 3];
    points[0] = parent_position;
    for stage in 1..chain.joints.len() {
        let joint = &chain.joints[stage];
        let previous = &chain.joints[stage - 1];
        let inverse = previous.quaternion.inverse();
        let local_position = inverse * (joint.position - previous.position);
        let local_quaternion = inverse * joint.quaternion;
        let position = parent_quaternion * local_position + parent_position;
        parent_quaternion = parent_quaternion * local_quaternion * turns[stage];
        points[stage] = position;
        orientations[stage] = parent_quaternion;
        parent_position = position;
    }
    points[chain.joints.len()] =
        parent_position + parent_quaternion * DVec3::new(0.0, chain.tip_length, 0.0);
    orientations
}

/// Returns the smallest clearance of a point from a cone with its axis from
/// `start` to `end` and the radius linear from `start_radius` to
/// `end_radius`. The clearance is convex along the axis, thus its minimum is
/// at an end or at its one stationary point.
fn cone_clearance(
    point: DVec3,
    [start, end]: [DVec3; 2],
    [start_radius, end_radius]: [f64; 2],
) -> f64 {
    let from = start - point;
    let run = end - start;
    let (run_sq, cross, from_sq) = (run.dot(run), from.dot(run), from.dot(from));
    let slope = end_radius - start_radius;
    let at = |t: f64| {
        (run_sq * t * t + 2.0 * cross * t + from_sq).max(0.0).sqrt() - (start_radius + slope * t)
    };
    let mut least = at(0.0).min(at(1.0));
    if run_sq > f64::EPSILON && run_sq > slope * slope {
        let spread = (run_sq * from_sq - cross * cross).max(0.0);
        let stationary = slope * (spread / (run_sq - slope * slope)).sqrt();
        least = least.min(at(((stationary - cross) / run_sq).clamp(0.0, 1.0)));
    }
    least
}

/// A closed finger: its joints and tip, and its back flesh.
struct ClosedFinger {
    points: [DVec3; 4],
    back: StationFlesh,
    /// The index or the middle finger, under the pad.
    under_pad: bool,
}

impl ClosedFinger {
    fn clearance(&self, point: DVec3) -> f64 {
        (0..3)
            .map(|k| {
                cone_clearance(
                    point,
                    [self.points[k], self.points[k + 1]],
                    [self.back.under(k, 3), self.back.under(k + 1, 3)],
                )
            })
            .fold(f64::INFINITY, f64::min)
    }
}

/// A vertex of the skin of the distal phalanx at rest: its position in the
/// rest frame of each thumb bone, its weights, and the part of its rest
/// position that the bones that do not move carry.
struct RestSkin {
    local: [DVec3; 3],
    weights: [f64; 3],
    still: DVec3,
}

impl RestSkin {
    fn new(point: &ThumbSkinPoint, chain: &HandDigitChain) -> Self {
        let joints = &chain.joints;
        let rest = joints[2].position + joints[2].quaternion * point.at;
        Self {
            local: std::array::from_fn(|bone| {
                joints[bone].quaternion.inverse() * (rest - joints[bone].position)
            }),
            weights: point.weights,
            still: rest * (1.0 - point.weights.iter().sum::<f64>()),
        }
    }
}

/// The geometry that the search measures a pose in.
struct Scene<'a> {
    chain: HandDigitChain,
    axes: [[DVec3; 3]; 3],
    rest_pad: DVec3,
    fingers: Vec<ClosedFinger>,
    flesh: [[f64; THUMB_FLESH_POINTS]; 3],
    options: &'a ClosureOptions,
    channel: Channel,
    distal_skin: Vec<RestSkin>,
    top: GripTop,
    /// The palm direction across the axis and the direction a quarter turn
    /// on, for the angle of a point about the axis.
    palm: [DVec3; 2],
    hand: [DVec3; 4],
    side: f64,
}

impl Scene<'_> {
    fn angle(&self, point: DVec3) -> f64 {
        let delta = point - self.channel.centre;
        self.side * delta.dot(self.palm[1]).atan2(delta.dot(self.palm[0]))
    }

    /// The CMC flexion, palmar abduction and pronation against the hand, in
    /// degrees.
    fn cmc_degrees(&self, cmc: [f64; 3]) -> [f64; 3] {
        let [long, radial, palmar, second] = self.hand;
        let turn = joint_turns(
            &self.axes,
            &ThumbWrapPose {
                cmc,
                mcp: 0.0,
                ip: 0.0,
            },
        )[0];
        let rest = self.chain.joints[0].quaternion;
        let posed = rest * turn;
        let bone = posed * DVec3::Y;
        let pad = posed * (rest.inverse() * self.rest_pad);
        let in_plane = bone - palmar * bone.dot(palmar);
        let flexion = in_plane.dot(radial).atan2(in_plane.dot(long));
        let abduction = bone.dot(palmar).atan2(bone.dot(second));
        // The back of the hand, carried with the metacarpal by the flexion
        // in the palm plane and then by the swing out of it, against the
        // nail.
        let mut pronation = f64::NAN;
        for sign in [1.0, -1.0] {
            let swing_flexion = DQuat::from_axis_angle(palmar, sign * flexion);
            let carried = swing_flexion * long;
            let about = swing_flexion * radial;
            let lift = carried.cross(bone).dot(about).atan2(carried.dot(bone));
            let swing = DQuat::from_axis_angle(about, lift);
            if (swing * carried - bone).length() > 1e-6 {
                continue;
            }
            let back = swing * (swing_flexion * -palmar);
            let nail = -(pad - bone * pad.dot(bone)).normalize();
            pronation = back.cross(nail).dot(bone).atan2(back.dot(nail)) * self.side;
            break;
        }
        [
            flexion.to_degrees(),
            abduction.to_degrees(),
            pronation.to_degrees(),
        ]
    }

    /// The joints and the tip of the posed thumb, and the posed orientation
    /// of each bone.
    fn points(&self, pose: &ThumbWrapPose) -> ([DVec3; 4], [DQuat; 3]) {
        let mut points = [DVec3::ZERO; 4];
        let orientations = turned_points_and_orientations(
            &self.chain,
            &joint_turns(&self.axes, pose),
            &mut points,
        );
        (points, orientations)
    }

    /// Poses a vertex of the skin by its weights, as the drawn skin is.
    fn skin(point: &RestSkin, points: &[DVec3; 4], turns: &[DQuat; 3]) -> DVec3 {
        let mut posed = point.still;
        for bone in 0..3 {
            posed += (points[bone] + turns[bone] * point.local[bone]) * point.weights[bone];
        }
        posed
    }

    /// The least distance of `point` below the top of the grip over the
    /// pivots.
    fn below_top(&self, point: DVec3) -> f64 {
        self.top.below(point)
    }

    fn grip(&self, point: DVec3) -> f64 {
        surface_clearance(&self.options.surface, &self.channel, point)
    }

    /// Assesses a pose. Returns `None` outside the five ranges, and the
    /// constraint violation in metres (zero for a valid rest) with the
    /// report otherwise.
    ///
    /// With [`Measure::Ranking`], a pose whose violation before the skin
    /// measures is [`SEED_SLACK`] or more takes that slack and skips them.
    /// Its report then has no clearance, and the tip of the bone in place
    /// of the skin. With [`Measure::Full`], each field of the report is
    /// measured.
    fn assess(&self, pose: &ThumbWrapPose, measure: Measure) -> Option<(f64, ThumbWrapReport)> {
        let cmc_degrees = self.cmc_degrees(pose.cmc);
        let margin =
            |value: f64, [low, high]: [f64; 2]| (value - low).min(high - value) / (high - low);
        let margins = [
            margin(cmc_degrees[0], CMC_FLEXION_DEGREES),
            margin(cmc_degrees[1], CMC_PALMAR_ABDUCTION_DEGREES),
            margin(cmc_degrees[2], CMC_PRONATION_DEGREES),
            margin(pose.mcp, [0.0, THUMB_STAGE_LIMITS[1]]),
            margin(pose.ip, [0.0, THUMB_STAGE_LIMITS[2]]),
        ];
        if margins.iter().any(|value| value.is_nan() || *value < 0.0) {
            return None;
        }
        let (points, turns) = self.points(pose);
        let pad_flesh = self.flesh[2][THUMB_FLESH_POINTS - 1];
        let joints_below_top = self.below_top(points[1]).min(self.below_top(points[2]));
        let mut violation = (-joints_below_top).max(0.0);
        // Across the front of the grip toward the fingertips: the tip in
        // the half away from the palm, the distal phalanx round the grip.
        let tip_angle = self.angle(points[3]).rem_euclid(std::f64::consts::TAU);
        let distal = points[3] - points[2];
        let radial = {
            let delta = points[3] - self.channel.centre;
            (delta - self.channel.axis * delta.dot(self.channel.axis)).normalize()
        };
        let round = self.channel.axis.cross(radial) * self.side;
        let across = distal.dot(self.channel.axis).abs().atan2(distal.dot(round));
        let lever = self.chain.tip_length;
        violation += lever * (FRONT[0] - tip_angle).max(tip_angle - FRONT[1]).max(0.0)
            + lever * (across - ACROSS_DEGREES.to_radians()).max(0.0);
        let pad = points[3];
        let backs = self
            .fingers
            .iter()
            .filter(|finger| finger.under_pad)
            .map(|finger| finger.clearance(pad))
            .fold(f64::INFINITY, f64::min)
            - pad_flesh;
        let grip = self.grip(pad) - pad_flesh;
        let (rest, gap) = if backs <= grip {
            (ThumbRest::FingerBacks, backs)
        } else {
            (ThumbRest::Grip, grip)
        };
        let mut clearance = f64::INFINITY;
        // The skin of the distal phalanx and the clearance are the costly
        // measures: a pose far from the wrap takes a fixed slack.
        let mut tip_below_top = self.below_top(points[3]);
        if measure == Measure::Full || violation < SEED_SLACK {
            tip_below_top = self
                .distal_skin
                .iter()
                .map(|skin| self.below_top(Self::skin(skin, &points, &turns)))
                .fold(f64::INFINITY, f64::min);
            violation += (-tip_below_top).max(0.0);
            for segment in 0..3 {
                for (sample, flesh) in self.flesh[segment].iter().enumerate() {
                    let along = sample as f64 / (THUMB_FLESH_POINTS - 1) as f64;
                    if segment == 0 {
                        // The metacarpal is in the thenar, which the seat
                        // of the hand on the grip places.
                        continue;
                    }
                    let point = points[segment] + (points[segment + 1] - points[segment]) * along;
                    let reach = self
                        .fingers
                        .iter()
                        .map(|finger| finger.clearance(point))
                        .fold(self.grip(point), f64::min);
                    clearance = clearance.min(reach - flesh);
                }
            }
            violation += (-clearance).max(0.0);
        } else {
            violation += SEED_SLACK;
        }
        Some((
            violation,
            ThumbWrapReport {
                pose: *pose,
                cmc_degrees,
                margins,
                rest,
                gap,
                clearance,
                tip_below_top,
                joints_below_top,
                tip_angle: tip_angle.to_degrees(),
                across: across.to_degrees(),
            },
        ))
    }
}

/// The measures that an assessment takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Measure {
    /// For the ranking of the search: a pose far from the wrap skips the
    /// costly measures.
    Ranking,
    /// Every field of the report.
    Full,
}

/// Returns true if the CMC flexion, palmar abduction and pronation, in
/// degrees, are in their ranges.
fn in_cmc_ranges(degrees: [f64; 3]) -> bool {
    degrees
        .iter()
        .zip([
            CMC_FLEXION_DEGREES,
            CMC_PALMAR_ABDUCTION_DEGREES,
            CMC_PRONATION_DEGREES,
        ])
        .all(|(value, [low, high])| (low..=high).contains(value))
}

/// Returns true if `a` is a better pose than `b`: a smaller violation, then
/// a larger smallest margin.
fn better(a: &(f64, ThumbWrapReport), b: &(f64, ThumbWrapReport)) -> bool {
    if a.0 > 0.0 || b.0 > 0.0 {
        return a.0 < b.0;
    }
    a.1.least_margin() > b.1.least_margin()
}

/// Searches the wrapped thumb of one hand.
///
/// The fingers close as [`solve_hand_grip_closure_with_frame`] closes them
/// with `options`, then the thumb wraps them. Returns the report of the
/// pose with the largest smallest margin, or `None` if no pose in the human
/// range wraps the front of the grip clear of the grip and the fingers.
#[must_use]
pub fn solve_thumb_wrap(
    chains: &[HandDigitChain],
    options: &ClosureOptions,
    frame: HandFrame,
    search: &ThumbWrapSearch,
) -> Option<ThumbWrapReport> {
    let scene = scene(chains, options, frame, search)?;
    let step = COARSE_STEP[0].to_radians();
    let count = |span: f64| (span / COARSE_STEP[0]).round() as i32;
    let stages = |limit: f64| (limit / COARSE_STEP[1]).floor() as i32;
    let mut seeds: Vec<(f64, ThumbWrapReport)> = Vec::new();
    for flexion in -count(SPAN_DEGREES[0])..=count(SPAN_DEGREES[0]) {
        for abduction in -count(SPAN_DEGREES[1])..=count(SPAN_DEGREES[1]) {
            for pronation in -count(SPAN_DEGREES[2])..=count(SPAN_DEGREES[2]) {
                let cmc = [
                    f64::from(flexion) * step,
                    f64::from(abduction) * step,
                    f64::from(pronation) * step,
                ];
                if !in_cmc_ranges(scene.cmc_degrees(cmc)) {
                    continue;
                }
                for mcp in 0..=stages(THUMB_STAGE_LIMITS[1]) {
                    for ip in 0..=stages(THUMB_STAGE_LIMITS[2]) {
                        let pose = ThumbWrapPose {
                            cmc,
                            mcp: f64::from(mcp) * COARSE_STEP[1],
                            ip: f64::from(ip) * COARSE_STEP[1],
                        };
                        let Some(assessed) = scene.assess(&pose, Measure::Ranking) else {
                            continue;
                        };
                        if assessed.0 >= SEED_SLACK {
                            continue;
                        }
                        let at = seeds.partition_point(|seed| !better(&assessed, seed));
                        if at < SEEDS {
                            seeds.insert(at, assessed);
                            seeds.truncate(SEEDS);
                        }
                    }
                }
            }
        }
    }
    let mut best: Option<(f64, ThumbWrapReport)> = None;
    for seed in seeds {
        let refined = refine(&scene, seed);
        if best.as_ref().is_none_or(|best| better(&refined, best)) {
            best = Some(refined);
        }
    }
    best.filter(|(violation, _)| *violation == 0.0)
        .map(|(_, report)| report)
}

/// Returns the report of `pose`, if it is in the human range.
#[must_use]
pub fn assess_thumb_wrap(
    chains: &[HandDigitChain],
    options: &ClosureOptions,
    frame: HandFrame,
    search: &ThumbWrapSearch,
    pose: &ThumbWrapPose,
) -> Option<ThumbWrapReport> {
    scene(chains, options, frame, search)?
        .assess(pose, Measure::Full)
        .map(|(_, report)| report)
}

/// The weight of a constraint violation against a margin in the
/// refinement: 0.1 mm of violation weighs as 0.01 of a range.
const VIOLATION_WEIGHT: f64 = 100.0;
/// The simplex sizes of the refinement restarts (rad). Each restart starts
/// from the best pose so far.
const SIMPLEX_SIZES: [f64; 8] = [0.04, 0.02, 0.04, 0.02, 0.01, 0.02, 0.01, 0.005];
/// The standard deviation of the simplex costs at which a refinement run
/// stops.
const SIMPLEX_COST_SPREAD: f64 = 1e-9;
/// The iterations of one refinement run.
const SIMPLEX_ITERATIONS: u64 = 400;

/// A thumb pose as the five values of the refinement: the CMC turns, then
/// the MCP and the IP flexion.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Joints([f64; 5]);

impl Joints {
    fn of(pose: &ThumbWrapPose) -> Self {
        Self([pose.cmc[0], pose.cmc[1], pose.cmc[2], pose.mcp, pose.ip])
    }

    fn pose(&self) -> ThumbWrapPose {
        let [a, b, c, mcp, ip] = self.0;
        ThumbWrapPose {
            cmc: [a, b, c],
            mcp,
            ip,
        }
    }
}

impl ArgminAdd<Joints, Joints> for Joints {
    fn add(&self, other: &Joints) -> Joints {
        Joints(std::array::from_fn(|k| self.0[k] + other.0[k]))
    }
}

impl ArgminSub<Joints, Joints> for Joints {
    fn sub(&self, other: &Joints) -> Joints {
        Joints(std::array::from_fn(|k| self.0[k] - other.0[k]))
    }
}

impl ArgminMul<f64, Joints> for Joints {
    fn mul(&self, other: &f64) -> Joints {
        Joints(self.0.map(|value| value * other))
    }
}

/// The cost of the refinement: the smallest margin less the weighted
/// violation. It keeps the best pose that it assessed: the smallest
/// violation, then the largest smallest margin.
struct Refinement<'s, 'a> {
    scene: &'s Scene<'a>,
    best: &'s std::cell::Cell<(f64, ThumbWrapReport)>,
}

impl CostFunction for Refinement<'_, '_> {
    type Param = Joints;
    type Output = f64;

    fn cost(&self, joints: &Joints) -> Result<f64, argmin::core::Error> {
        let Some(assessed) = self.scene.assess(&joints.pose(), Measure::Ranking) else {
            return Ok(f64::INFINITY);
        };
        if better(&assessed, &self.best.get()) {
            self.best.set(assessed);
        }
        Ok(VIOLATION_WEIGHT * assessed.0 - assessed.1.least_margin())
    }
}

/// Refines `seed` with Nelder-Mead runs (argmin) and returns the best pose
/// that any run assessed. Each run starts from the best pose so far with a
/// simplex of one size of [`SIMPLEX_SIZES`] on each axis: argmin runs one
/// simplex, thus the restarts are this loop.
fn refine(scene: &Scene<'_>, seed: (f64, ThumbWrapReport)) -> (f64, ThumbWrapReport) {
    let best = std::cell::Cell::new(seed);
    for size in SIMPLEX_SIZES {
        let start = Joints::of(&best.get().1.pose);
        let simplex = (0..=5)
            .map(|axis| {
                let mut point = start;
                if axis < 5 {
                    point.0[axis] += size;
                }
                point
            })
            .collect();
        let Ok(solver) = NelderMead::new(simplex).with_sd_tolerance(SIMPLEX_COST_SPREAD) else {
            break;
        };
        let refinement = Refinement { scene, best: &best };
        // The cost cannot fail, thus a failed run only ends the restarts.
        if Executor::new(refinement, solver)
            .configure(|state| state.max_iters(SIMPLEX_ITERATIONS))
            .timer(false)
            .run()
            .is_err()
        {
            break;
        }
    }
    best.get()
}

/// Closes the fingers and measures the scene of the thumb. Returns `None`
/// if the hand has no thumb, index or middle chain.
fn scene<'a>(
    chains: &[HandDigitChain],
    options: &'a ClosureOptions,
    frame: HandFrame,
    search: &ThumbWrapSearch,
) -> Option<Scene<'a>> {
    let digit = |name: &str| chains.iter().find(|chain| chain.digit == name);
    let thumb = digit("thumb")?.clone();
    let index = digit("index")?;
    // The pad is measured against the backs of the index and the middle
    // finger, thus the hand needs the two.
    digit("middle")?;
    let mut fingers_only = options.clone();
    fingers_only.thumb_wrap = None;
    let closure = solve_hand_grip_closure_with_frame(chains, &fingers_only, frame);
    let side = side_sign(options.side);
    let mut fingers = Vec::new();
    for chain in chains.iter().filter(|chain| chain.digit != "thumb") {
        let posed = cup_chain(chain, options.side);
        let mut flexions = [0.0; 3];
        for (stage, joint) in chain.joints.iter().enumerate() {
            flexions[stage] = closure
                .poses
                .iter()
                .find(|pose| pose.helper == joint.helper)?
                .flex;
        }
        let mut points = [DVec3::ZERO; 4];
        digit_points(&posed, &flexions, 0.0, &mut points);
        fingers.push(ClosedFinger {
            points,
            back: search.finger_backs.of(chain.digit)?,
            under_pad: matches!(chain.digit, "index" | "middle"),
        });
    }
    let centre = frame.channel_centre(options.surface.radius);
    let axis = frame.thumbward(side).normalize();
    let channel = Channel::new(centre, axis, &options.surface);
    let palm_across = {
        let palm = frame.palm_contact - centre;
        (palm - axis * palm.dot(axis)).normalize()
    };
    let palm = [palm_across, axis.cross(palm_across)];
    let palmar = frame.palm_normal.normalize();
    let index_root = index.joints[0].position;
    let second = (index_root - palmar * index_root.dot(palmar)).normalize();
    let hand = [frame.long_axis.normalize(), axis, palmar, second];
    let scene = Scene {
        axes: joint_axes(&thumb, search.pad),
        rest_pad: search.pad,
        fingers,
        flesh: search.flesh,
        options,
        channel,
        distal_skin: search
            .distal_skin
            .iter()
            .map(|point| RestSkin::new(point, &thumb))
            .collect(),
        top: search.grip_top,
        palm,
        hand,
        side,
        chain: thumb,
    };
    Some(scene)
}
