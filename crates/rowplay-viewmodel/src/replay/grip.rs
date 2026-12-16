// SPDX-License-Identifier: GPL-3.0-or-later
//! The hand grip at runtime.
//!
//! This module gives the grip frames of the RowErg and the BikeErg for the
//! body solver, the digit chains for the install-time closure and the pose
//! table of each sport for the finger helper joints. The SkiErg hands come
//! from its reference strokes. All frame values are in rig-root space.

use glam::{DQuat, DVec3};
use rowplay_core::models::Sport;
use rowplay_core::replay::bike_equipment as bike;
use rowplay_core::replay::hand_grip::{
    ClosureOptions, DigitJoint, FingerFlesh, GripClosure, GripShape, GripSurface, GripTop,
    HandDigitChain, HandFrame, StationFlesh, ThumbWrap, ThumbWrapReport, ThumbWrapSearch,
    assess_thumb_wrap, solve_hand_grip_closure_with_frame,
};
use rowplay_core::replay::rig_pose::RowerRigPose;
use rowplay_core::replay::row_equipment as row;
use rowplay_core::replay::ski_equipment as ski;

use super::athlete::{Athlete, BoneRole, Digit, DigitFlesh, HandConstants, Limb, Segment, Side};
use super::bike::BikeFit;
use super::equipment::{oar_rotations, quat_mul};
use super::grip_surface::MeasuredGrip;

/// The maximum palm-tilt relief of the rower (rad).
pub(crate) const ROWER_PALM_TILT: f64 = 0.75;
/// The tilt comfort band of the rower (rad).
pub(crate) const ROWER_PALM_TILT_COMFORT: f64 = 0.3;

/// The grip frame of one hand, in rig-root space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GripFrame {
    /// The channel axis of the equipment, from the pinky to the thumb.
    pub shaft_thumbward: DVec3,
    /// The target direction from the wrist to the channel centre.
    pub roll_reference: DVec3,
    /// The start orientation for the channel alignment.
    pub base: DQuat,
    /// The seat radius (m): the distance of the held surface from the
    /// channel axis below the palm.
    pub radius: f64,
    /// The weight of the flat-wrist window of the rower. It is 1 on the
    /// BikeErg.
    pub flat_window: f64,
}

/// Returns the three.js `MathUtils.smoothstep(x, min, max)`.
#[must_use]
pub(crate) fn smoothstep(x: f64, min: f64, max: f64) -> f64 {
    if x <= min {
        return 0.0;
    }
    if x >= max {
        return 1.0;
    }
    let t = (x - min) / (max - min);
    t * t * (3.0 - 2.0 * t)
}

/// Returns the flat-wrist window of the rower.
///
/// The window is open in the drive, shut in the feather window and decreases
/// at the longest catch reach. `warped_cycle` is the warped phase, 0 to 1.
#[must_use]
pub(crate) fn row_flat_wrist_window(warped_cycle: f64) -> f64 {
    let feather_shut =
        smoothstep(warped_cycle, 0.475, 0.53) - smoothstep(warped_cycle, 0.555, 0.61);
    let catch_dip = smoothstep(warped_cycle, 0.8, 0.88) - smoothstep(warped_cycle, 0.98, 1.0);
    (1.0 - feather_shut) * (1.0 - 0.35 * catch_dip)
}

/// Returns the warped cycle fraction of the stroke, 0 to 1.
#[must_use]
pub fn warped_cycle(warped_phase: f64) -> f64 {
    if !warped_phase.is_finite() {
        return 0.0;
    }
    let cycles = warped_phase / std::f64::consts::TAU;
    cycles - cycles.floor()
}

/// Returns the RowErg grip frames (left, right) for the oars of this frame.
/// `seats` is the seat radius of each hand (left, right), measured on the
/// drawn equipment ([`super::grip_surface`]).
#[must_use]
pub(crate) fn rower_grip_frames(
    rower: &RowerRigPose,
    warped_cycle: f64,
    seats: [f64; 2],
) -> [GripFrame; 2] {
    let rotations = oar_rotations(rower.oar_sweep, rower.oar_feather);
    let window = row_flat_wrist_window(warped_cycle);
    [(rotations[0], seats[0]), (rotations[1], seats[1])].map(|(base, radius)| {
        // The two oar instances use the right template, thus the handle end is
        // local −X on each. Do not put a side sign on the vector: `base`
        // contains the π mirror of the left instance.
        GripFrame {
            shaft_thumbward: (base * DVec3::NEG_X),
            roll_reference: DVec3::NEG_Y,
            base,
            radius,
            flat_window: window,
        }
    })
}

/// The direction from the wrist to the centre of the drop for a hand on
/// `side`: down, and in to the centre plane. The hand is on the outside of
/// the drop and above it.
#[must_use]
pub(crate) fn bike_roll_reference(side: Side) -> DVec3 {
    DVec3::new(-0.45 * side.sign(), -1.0, 0.0).normalize()
}

/// Returns the BikeErg grip frames (left, right): each hand on its drop,
/// with the thumb to the front. `seats` is as in [`rower_grip_frames`].
#[must_use]
pub(crate) fn bike_grip_frames(bike: &BikeFit, seats: [f64; 2]) -> [GripFrame; 2] {
    let frame = |side: Side, radius: f64| GripFrame {
        shaft_thumbward: bike.drop_axis(side),
        roll_reference: bike_roll_reference(side),
        base: DQuat::IDENTITY,
        radius,
        flat_window: 1.0,
    };
    [frame(Side::Left, seats[0]), frame(Side::Right, seats[1])]
}

/// Returns the install-time closure options of a sport.
#[must_use]
pub fn closure_options(sport: Sport, side: f64) -> ClosureOptions {
    let (surface, thumb_oppose, wrap_finger_stages) = match sport {
        Sport::Rower => (
            GripSurface {
                radius: row::SCULL_GRIP_RADIUS,
                shape: GripShape::Cylinder,
                thumb_end_axial: Some(row::SCULL_GRIP_ANCHOR_FROM_END),
            },
            row::SCULL_THUMB_OPPOSE,
            false,
        ),
        Sport::Skierg => (
            GripSurface {
                radius: ski::POLE_GRIP_RADIUS,
                shape: GripShape::Cylinder,
                thumb_end_axial: None,
            },
            ski::POLE_THUMB_OPPOSE,
            false,
        ),
        Sport::Bike => (
            GripSurface {
                radius: bike::DROP_RADIUS,
                shape: GripShape::Cylinder,
                thumb_end_axial: None,
            },
            bike::DROP_THUMB_OPPOSE,
            true,
        ),
    };
    ClosureOptions {
        side,
        surface,
        thumb_oppose,
        finger_flesh: None,
        thumb_flesh: None,
        thumb_wrap: None,
        wrap_finger_stages,
    }
}

/// The reason why a hand of the athlete has no digit chains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HandChainError {
    /// The contract names no helper for this segment of the digit.
    #[error("the {hand:?} hand has no {segment:?} helper for the {digit:?}")]
    MissingHelper {
        /// The hand.
        hand: Side,
        /// The digit.
        digit: Digit,
        /// The segment.
        segment: Segment,
    },
    /// The joint of a helper is not a descendant of the hand bone.
    #[error("helper joint {0} does not hang from its hand")]
    NotUnderHand(usize),
}

/// The digits in closure order.
const WEB_DIGITS: [(Digit, &str); 5] = [
    (Digit::Index, "index"),
    (Digit::Middle, "middle"),
    (Digit::Ring, "ring"),
    (Digit::Pinky, "pinky"),
    (Digit::Thumb, "thumb"),
];

/// Returns the digit chains of one hand of the athlete.
///
/// The tip length of each digit is the value that the exporter measures on
/// the mesh.
///
/// # Errors
///
/// Returns [`HandChainError`] if a helper of a digit is absent or is not a
/// descendant of the hand.
pub fn athlete_hand_chains(
    athlete: &Athlete,
    side: Side,
) -> Result<Vec<HandDigitChain>, HandChainError> {
    let hand = athlete.joint(BoneRole::sided(side, Limb::Hand));
    let carrier = athlete.helper(side, None, Segment::Carrier);
    let mut chains = Vec::with_capacity(WEB_DIGITS.len());
    for (digit, name) in WEB_DIGITS {
        let mut joints = Vec::with_capacity(3);
        let mut cup_node = None;
        for segment in [Segment::Proximal, Segment::Intermediate, Segment::Distal] {
            let joint = athlete.helper(side, Some(digit), segment).ok_or(
                HandChainError::MissingHelper {
                    hand: side,
                    digit,
                    segment,
                },
            )?;
            let mut path = Vec::new();
            let mut node = joint;
            while node != hand {
                if path.len() > athlete.joints.len() {
                    return Err(HandChainError::NotUnderHand(joint));
                }
                path.push(node);
                node = athlete.joints[node]
                    .parent
                    .ok_or(HandChainError::NotUnderHand(joint))?;
            }
            let mut position = DVec3::ZERO;
            let mut quaternion = DQuat::IDENTITY;
            for &step in path.iter().rev() {
                let rest = &athlete.joints[step];
                position += quaternion * rest.translation;
                quaternion = quat_mul(quaternion, rest.rotation);
                if cup_node.is_none() && Some(step) == carrier {
                    cup_node = Some(DigitJoint {
                        helper: rest.name.clone(),
                        position,
                        quaternion,
                    });
                }
            }
            joints.push(DigitJoint {
                helper: athlete.joints[joint].name.clone(),
                position,
                quaternion,
            });
        }
        chains.push(HandDigitChain {
            digit: name,
            joints,
            tip_length: *athlete.hands.get(side).tip_lengths.get(digit),
            cup_node,
        });
    }
    Ok(chains)
}

/// Returns the digit flesh of the athlete for the closure, from the stations
/// of the athlete contract.
#[must_use]
pub fn athlete_closure_flesh(hand: &HandConstants) -> (FingerFlesh, StationFlesh) {
    let station = |flesh: &DigitFlesh| StationFlesh {
        intermediate: flesh.intermediate,
        distal: flesh.distal,
        pad: flesh.pad,
    };
    let digits = &hand.digit_flesh;
    (
        FingerFlesh {
            index: station(&digits.index),
            middle: station(&digits.middle),
            ring: station(&digits.ring),
            pinky: station(&digits.pinky),
        },
        station(&digits.thumb),
    )
}

/// Returns the closure options of the athlete for one sport and one hand.
///
/// The options are those of [`closure_options`] with these changes:
///
/// - `surface` is the drawn equipment of `grip` ([`super::grip_surface`]).
/// - The digit flesh is that of the athlete ([`athlete_closure_flesh`]).
/// - On the RowErg, the thumb opposition seats the thumb on the end face of
///   the handle ([`row_thumb_on_the_end_face`]), or keeps its value.
/// - On the SkiErg, the thumb wraps the grip with the pose that the
///   measurement of `grip` solved ([`MeasuredGrip::thumb_wrap`]). It rests
///   near the backs of the index and middle fingers, not seated.
///
/// The BikeErg thumb pads do not touch the drawn drop, and the SkiErg pads
/// touch neither the grip nor the fingers. See "Thumbs" and "Open work" in
/// `docs/athlete.md`.
#[must_use]
pub fn athlete_closure_options(
    athlete: &Athlete,
    sport: Sport,
    side: Side,
    frame: HandFrame,
    chains: &[HandDigitChain],
    grip: &MeasuredGrip,
) -> ClosureOptions {
    let mut options = closure_options(sport, side.sign());
    options.surface = grip.surface.clone();
    let (fingers, thumb) = athlete_closure_flesh(athlete.hands.get(side));
    options.finger_flesh = Some(fingers);
    options.thumb_flesh = Some(thumb);
    if sport == Sport::Rower
        && let Some(oppose) = row_thumb_on_the_end_face(chains, frame, &options)
    {
        options.thumb_oppose = oppose;
    }
    if sport == Sport::Skierg
        && let Some(wrap) = &grip.thumb_wrap
        && let Some(pad) = thumb_pad_in_hand(chains, wrap.pad)
    {
        options.thumb_wrap = Some(ThumbWrap {
            pad,
            pose: wrap.pose,
        });
    }
    options
}

/// Returns the pad direction of the thumb in the rest space of the hand,
/// from its direction `pad` in the frame of the distal thumb bone.
fn thumb_pad_in_hand(chains: &[HandDigitChain], pad: DVec3) -> Option<DVec3> {
    let distal = chains
        .iter()
        .find(|chain| chain.digit == "thumb")?
        .joints
        .get(2)?
        .quaternion;
    Some(distal * pad)
}

/// Returns the report of the wrapped SkiErg thumb of `side` on `grip`: its
/// ranges, its margins and the gap of its pad. `None` if the grip has no
/// wrapped thumb.
///
/// # Errors
///
/// Returns [`HandChainError`] as [`athlete_hand_chains`] does.
pub fn ski_thumb_wrap_report(
    athlete: &Athlete,
    side: Side,
    frame: HandFrame,
    grip: &MeasuredGrip,
) -> Result<Option<ThumbWrapReport>, HandChainError> {
    let chains = athlete_hand_chains(athlete, side)?;
    let Some(wrap) = &grip.thumb_wrap else {
        return Ok(None);
    };
    let Some(pad) = thumb_pad_in_hand(&chains, wrap.pad) else {
        return Ok(None);
    };
    let options = athlete_closure_options(athlete, Sport::Skierg, side, frame, &chains, grip);
    let search = ThumbWrapSearch {
        pad,
        finger_backs: wrap.finger_backs,
        flesh: wrap.flesh,
        distal_skin: wrap.distal_skin.clone(),
        grip_top: ski_grip_top(athlete, side, frame, grip)?,
    };
    Ok(assess_thumb_wrap(
        &chains, &options, frame, &search, &wrap.pose,
    ))
}

/// Returns the grip table of one sport for one hand of the athlete, in the
/// measured frame of the hand, on the measured `grip`.
///
/// # Errors
///
/// Returns [`HandChainError`] as [`athlete_hand_chains`] does.
pub fn athlete_grip_table(
    athlete: &Athlete,
    sport: Sport,
    side: Side,
    frame: HandFrame,
    grip: &MeasuredGrip,
) -> Result<GripTable, HandChainError> {
    let chains = athlete_hand_chains(athlete, side)?;
    let options = athlete_closure_options(athlete, sport, side, frame, &chains, grip);
    let rest = |name: &str| {
        athlete
            .joint_index(name)
            .map(|joint| athlete.joints[joint].rotation)
    };
    Ok(solve_grip_table_with_frame(&chains, &options, &rest, frame))
}

/// Returns the RowErg thumb opposition that seats the thumb on the end face
/// of the handle.
///
/// With `SCULL_THUMB_OPPOSE`, the longer thumb of the athlete cannot touch
/// the face. The search starts at that value and returns the nearest result
/// in the two directions. Returns `None` if the thumb does not seat in a
/// quarter turn.
#[must_use]
pub fn row_thumb_on_the_end_face(
    chains: &[HandDigitChain],
    frame: HandFrame,
    options: &ClosureOptions,
) -> Option<f64> {
    let web = options.thumb_oppose;
    let step = 1.0_f64.to_radians();
    let up = first_on_the_surface(chains, frame, options, web, step);
    let down = first_on_the_surface(chains, frame, options, web, -step);
    match (up, down) {
        (Some(up), Some(down)) => Some(if (up - web).abs() <= (down - web).abs() {
            up
        } else {
            down
        }),
        (up, down) => up.or(down),
    }
}

/// Returns the first opposition from `from`, in steps of `step`, at which
/// the closure solve puts the thumb pad on the surface.
fn first_on_the_surface(
    chains: &[HandDigitChain],
    frame: HandFrame,
    options: &ClosureOptions,
    from: f64,
    step: f64,
) -> Option<f64> {
    let mut trial = options.clone();
    let mut on_the_surface = |oppose: f64| {
        trial.thumb_oppose = oppose;
        solve_hand_grip_closure_with_frame(chains, &trial, frame)
            .contacts
            .iter()
            .find(|contact| contact.digit == "thumb")
            .is_some_and(|contact| contact.surface_distance.abs() < ON_THE_SURFACE)
    };
    let mut before = from;
    for _ in 0..90 {
        let after = before + step;
        if on_the_surface(after) {
            let (mut off, mut on) = (before, after);
            for _ in 0..24 {
                let middle = 0.5 * (off + on);
                if on_the_surface(middle) {
                    on = middle;
                } else {
                    off = middle;
                }
            }
            return Some(on);
        }
        before = after;
    }
    None
}

/// The pivot of the pole in a closed SkiErg hand. The pole turns about the
/// strap anchor in the palm plane. All values are in the frame of the hand.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PolePivot {
    /// The strap anchor: the point of the channel axis that is level with
    /// the skin between the thumb and the index finger.
    pub anchor: DVec3,
    /// The thumb-ward channel axis at pivot 0.
    pub thumbward: DVec3,
    /// The long axis of the hand, made perpendicular to
    /// [`Self::thumbward`]. A positive pivot turns the thumb-ward end of the
    /// pole to the fingers.
    pub distal: DVec3,
    /// The channel centre at pivot 0.
    pub centre: DVec3,
    /// The minimum pivot that the closed digits permit (rad, negative).
    pub least: f64,
    /// The maximum pivot (rad).
    pub most: f64,
    /// The digit that limits [`Self::least`] and the digit that limits
    /// [`Self::most`].
    pub binding: [&'static str; 2],
    /// The clearance limit in metres: the smaller of the minimum clearance
    /// of the closure at pivot 0 and `−WRAP_MAX_PENETRATION`.
    pub bound: f64,
}

impl PolePivot {
    /// Returns the thumb-ward axis of the pole at `pivot`.
    #[must_use]
    pub fn axis(&self, pivot: f64) -> DVec3 {
        let (sin, cos) = pivot.sin_cos();
        cos * self.thumbward + sin * self.distal
    }

    /// Returns the grip centre at `pivot`: the channel centre, turned about
    /// the anchor with the pole.
    #[must_use]
    pub fn grip(&self, pivot: f64) -> DVec3 {
        let along = (self.centre - self.anchor).dot(self.thumbward);
        self.anchor + along * self.axis(pivot)
    }
}

/// Returns the top of the SkiErg `grip` of `side` over the pivots of the
/// pole in the hand ([`ski_pole_pivot`]), in the frame of the hand.
///
/// # Errors
///
/// Returns [`HandChainError`] as [`athlete_hand_chains`] does.
pub(crate) fn ski_grip_top(
    athlete: &Athlete,
    side: Side,
    frame: HandFrame,
    grip: &MeasuredGrip,
) -> Result<GripTop, HandChainError> {
    let pivot = ski_pole_pivot(athlete, side, frame, grip)?;
    Ok(GripTop {
        anchor: pivot.anchor,
        thumbward: pivot.thumbward,
        distal: pivot.distal,
        height: (pivot.centre - pivot.anchor).dot(pivot.thumbward) + grip.extent[1],
        pivots: [pivot.least, pivot.most],
    })
}

/// Returns the SkiErg pole pivot for the hand of `side`.
///
/// The function solves the closure one time on `grip` in `frame` and
/// keeps the digits at their solved poses. Then it turns the surface about
/// the strap anchor in the palm plane until the clearance of a digit is
/// below [`PolePivot::bound`].
///
/// # Errors
///
/// Returns [`HandChainError`] as [`athlete_hand_chains`] does.
pub(crate) fn ski_pole_pivot(
    athlete: &Athlete,
    side: Side,
    frame: HandFrame,
    grip: &MeasuredGrip,
) -> Result<PolePivot, HandChainError> {
    use rowplay_core::replay::hand_grip::{WRAP_MAX_PENETRATION, closure_clearance};
    let chains = athlete_hand_chains(athlete, side)?;
    let options = athlete_closure_options(athlete, Sport::Skierg, side, frame, &chains, grip);
    let surface = &grip.surface;
    let closure = solve_hand_grip_closure_with_frame(&chains, &options, frame);
    let root = |digit: &str| {
        chains
            .iter()
            .find(|chain| chain.digit == digit)
            .map(|chain| chain.joints[0].position)
    };
    let centre = frame.channel_centre(surface.radius);
    // The axis points from the pinky to the index finger, as in the closure.
    let mut thumbward = frame.curl_axis.normalize();
    if let (Some(index), Some(pinky)) = (root("index"), root("pinky"))
        && (index - pinky).dot(thumbward) < 0.0
    {
        thumbward = -thumbward;
    }
    let long = frame.long_axis;
    let distal = (long - long.dot(thumbward) * thumbward).normalize();
    let web = match (root("thumb"), root("index")) {
        (Some(thumb), Some(index)) => 0.5 * (thumb + index),
        _ => centre,
    };
    let anchor = centre + (web - centre).dot(thumbward) * thumbward;
    let mut pivot = PolePivot {
        anchor,
        thumbward,
        distal,
        centre,
        least: 0.0,
        most: 0.0,
        binding: ["", ""],
        bound: 0.0,
    };
    let clearance = |candidate: &PolePivot, turn: f64| {
        closure_clearance(
            &chains,
            &options,
            &closure,
            candidate.grip(turn),
            candidate.axis(turn),
        )
        .into_iter()
        .map(|contact| {
            let least = contact
                .segment_surface_distance
                .map_or(contact.surface_distance, |segment| {
                    segment.min(contact.surface_distance)
                });
            (least, contact.digit)
        })
        .fold((f64::INFINITY, String::new()), |best, next| {
            if next.0 < best.0 { next } else { best }
        })
    };
    let bound = clearance(&pivot, 0.0).0.min(-WRAP_MAX_PENETRATION);
    pivot.bound = bound;
    let digit_name = |name: &str| -> &'static str {
        ["index", "middle", "ring", "pinky", "thumb"]
            .into_iter()
            .find(|digit| *digit == name)
            .unwrap_or("none")
    };
    for (end, sign) in [(0usize, -1.0), (1usize, 1.0)] {
        let step = 0.1_f64.to_radians();
        let mut inside = 0.0;
        let mut outside = None;
        for k in 1..=600 {
            let turn = sign * step * f64::from(k);
            if clearance(&pivot, turn).0 < bound {
                outside = Some(turn);
                break;
            }
            inside = turn;
        }
        let edge = match outside {
            None => (inside, "none"),
            Some(mut out) => {
                for _ in 0..40 {
                    let middle = 0.5 * (inside + out);
                    if clearance(&pivot, middle).0 < bound {
                        out = middle;
                    } else {
                        inside = middle;
                    }
                }
                (inside, digit_name(&clearance(&pivot, out).1))
            }
        };
        if end == 0 {
            pivot.least = edge.0;
        } else {
            pivot.most = edge.0;
        }
        pivot.binding[end] = edge.1;
    }
    Ok(pivot)
}

/// The maximum distance at which a pad is on the surface (m).
const ON_THE_SURFACE: f64 = 1e-5;

/// The solved grip table of one sport.
#[derive(Debug, Clone, PartialEq)]
pub struct GripTable {
    /// `(helper objectName, local rotation xyzw)`, in closure order.
    pub poses: Vec<(String, DQuat)>,
    /// The number of digits that report contact.
    pub contacts: usize,
    /// The number of digits in the closure.
    pub digits: usize,
}

/// Solves the install-time closure of one sport in the measured frame of a
/// hand and bakes the local rotations of the helpers.
///
/// The cup helper holds the carrier posture. Each other helper composes
/// rest × oppose × flex, or rest × turn for a wrapped thumb. The solve runs one time for each sport change.
#[must_use]
pub(crate) fn solve_grip_table_with_frame(
    chains: &[HandDigitChain],
    options: &ClosureOptions,
    rest_rotation_of: &dyn Fn(&str) -> Option<DQuat>,
    frame: HandFrame,
) -> GripTable {
    grip_table(
        chains,
        options,
        rest_rotation_of,
        &solve_hand_grip_closure_with_frame(chains, options, frame),
    )
}

fn grip_table(
    chains: &[HandDigitChain],
    options: &ClosureOptions,
    rest_rotation_of: &dyn Fn(&str) -> Option<DQuat>,
    solved: &GripClosure,
) -> GripTable {
    let by_helper: std::collections::HashMap<
        &str,
        &rowplay_core::replay::hand_grip::DigitStagePose,
    > = solved
        .poses
        .iter()
        .map(|pose| (pose.helper.as_str(), pose))
        .collect();
    let mut poses = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for chain in chains {
        let mut helpers: Vec<&str> = Vec::with_capacity(4);
        if let Some(cup) = &chain.cup_node {
            helpers.push(cup.helper.as_str());
        }
        helpers.extend(chain.joints.iter().map(|joint| joint.helper.as_str()));
        for helper in helpers {
            if !seen.insert(helper) {
                continue;
            }
            let Some(rest) = rest_rotation_of(helper) else {
                continue;
            };
            let is_cup = helper.ends_with("Fingers");
            let pose = by_helper.get(helper);
            if let Some(turn) = pose.and_then(|pose| pose.turn) {
                poses.push((helper.to_owned(), rest * turn));
                continue;
            }
            let (flex, oppose) = pose.map_or((0.0, 0.0), |pose| (pose.flex, pose.oppose));
            poses.push((
                helper.to_owned(),
                rowplay_core::replay::hand_grip::pose_digit_stage(
                    rest,
                    flex,
                    oppose,
                    options.side,
                    is_cup,
                ),
            ));
        }
    }
    GripTable {
        poses,
        contacts: solved
            .contacts
            .iter()
            .filter(|contact| contact.contact)
            .count(),
        digits: solved.contacts.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rowplay_core::replay::rig_pose::solve_rig_pose;
    use rowplay_core::replay::stroke_model::fallback_stroke_pose;

    #[test]
    fn smoothstep_matches_the_three_blend() {
        assert_eq!(smoothstep(0.1, 0.2, 0.5), 0.0);
        assert_eq!(smoothstep(0.6, 0.2, 0.5), 1.0);
        assert!((smoothstep(0.35, 0.2, 0.5) - 0.5).abs() < 1e-15);
    }

    #[test]
    fn warped_cycle_wraps_like_euclidean_modulo() {
        use std::f64::consts::TAU;
        assert_eq!(warped_cycle(0.0), 0.0);
        assert!((warped_cycle(TAU) - 0.0).abs() < 1e-15);
        assert!((warped_cycle(-std::f64::consts::PI) - 0.5).abs() < 1e-15);
        assert_eq!(warped_cycle(f64::NAN), 0.0);
    }

    #[test]
    fn flat_window_opens_through_the_drive_only() {
        assert!((row_flat_wrist_window(0.2) - 1.0).abs() < 1e-12);
        assert_eq!(row_flat_wrist_window(0.54), 0.0);
        assert!((row_flat_wrist_window(0.9) - 0.65).abs() < 1e-12);
        assert!((row_flat_wrist_window(0.0) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn closure_surfaces_use_the_per_sport_grip_contract_options() {
        let rower = closure_options(Sport::Rower, -1.0);
        assert!((rower.surface.radius - 0.023).abs() < 1e-15);
        assert_eq!(rower.surface.thumb_end_axial, Some(0.04));
        assert!((rower.thumb_oppose - 0.3).abs() < 1e-15);
        assert!(!rower.wrap_finger_stages);
        let ski = closure_options(Sport::Skierg, 1.0);
        assert!((ski.surface.radius - 0.016).abs() < 1e-15);
        assert_eq!(ski.surface.thumb_end_axial, None);
        assert!((ski.thumb_oppose - 1.75).abs() < 1e-15);
        assert!(!ski.wrap_finger_stages);
        let bike = closure_options(Sport::Bike, -1.0);
        assert!((bike.surface.radius - 0.0136).abs() < 1e-15);
        assert_eq!(bike.surface.thumb_end_axial, None);
        assert!((bike.thumb_oppose - 1.56).abs() < 1e-15);
        assert!(bike.wrap_finger_stages);
    }

    #[test]
    fn shafts_point_where_the_anatomy_needs_them() {
        use rowplay_core::replay::rig_pose::SportRigPose;
        // The finish. At the catch the oar is at 62°.
        let stroke = fallback_stroke_pose(Sport::Rower, 3.0, 30.0);
        let SportRigPose::Rower(rower) = solve_rig_pose(Sport::Rower, &stroke, 3.0, false) else {
            panic!("the RowErg's rig");
        };
        // The thumb points to the inboard handle end. Thus the shaft points
        // to the midline on the two sides. At the catch the oar is 60 degrees
        // from square, thus the share is near cos 60.
        let frames = rower_grip_frames(&rower, 0.25, [0.02; 2]);
        for (side, frame) in [(-1.0, frames[0]), (1.0, frames[1])] {
            assert!(
                side * frame.shaft_thumbward[0] < -0.4,
                "{side}: {:?}",
                frame.shaft_thumbward
            );
        }
        // In the hook of the drops the thumb points to the front and up, and
        // the palm closes from the outside.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/replay/authored/bike.glb");
        let fit = BikeFit::read(&std::fs::read(path).expect("bike.glb")).expect("the markers");
        for (side, frame) in
            [(-1.0, 0), (1.0, 1)].map(|(s, i)| (s, bike_grip_frames(&fit, [0.02; 2])[i]))
        {
            assert!(
                frame.shaft_thumbward[2] > 0.7 && frame.shaft_thumbward[1] > 0.5,
                "{:?}",
                frame.shaft_thumbward
            );
            assert!(side * frame.roll_reference[0] < -0.3 && frame.roll_reference[1] < -0.8);
        }
    }
}
