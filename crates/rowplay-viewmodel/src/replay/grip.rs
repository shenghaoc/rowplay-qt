// SPDX-License-Identifier: GPL-3.0-or-later
//! The hand grip at runtime.
//!
//! This module gives the grip frames of the RowErg and the BikeErg for the
//! body solver, the digit chains for the install-time closure and the pose
//! table of each sport for the finger helper joints. The SkiErg hands come
//! from its reference strokes. All frame values are in rig-root space.

use rowplay_core::models::Sport;
use rowplay_core::replay::bike_equipment as bike;
use rowplay_core::replay::hand_grip::{
    ClosureOptions, DigitJoint, FingerFlesh, GripClosure, GripShape, GripSurface, HandDigitChain,
    HandFrame, StationFlesh, solve_hand_grip_closure_with_frame,
};
use rowplay_core::replay::rig_pose::RowerRigPose;
use rowplay_core::replay::row_equipment as row;
use rowplay_core::replay::ski_equipment as ski;

use super::athlete::{Athlete, BoneRole, Digit, DigitFlesh, HandConstants, Limb, Segment, Side};
use super::equipment::{oar_rotations, quat_mul, rotate_vec};

/// The maximum palm-tilt relief of the rower (rad).
pub(crate) const ROWER_PALM_TILT: f64 = 0.75;
/// The tilt comfort band of the rower (rad).
pub(crate) const ROWER_PALM_TILT_COMFORT: f64 = 0.3;

/// The grip frame of one hand, in rig-root space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GripFrame {
    /// The channel axis of the equipment, from the pinky to the thumb.
    pub shaft_thumbward: [f64; 3],
    /// The target direction from the wrist to the channel centre.
    pub roll_reference: [f64; 3],
    /// The start orientation for the channel alignment.
    pub base: [f64; 4],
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
            shaft_thumbward: rotate_vec(base, [-1.0, 0.0, 0.0]),
            roll_reference: [0.0, -1.0, 0.0],
            base,
            radius,
            flat_window: window,
        }
    })
}

/// Returns the BikeErg grip frames (left, right), which are the same on the
/// two sides. `seats` is as in [`rower_grip_frames`].
#[must_use]
pub(crate) fn bike_grip_frames(seats: [f64; 2]) -> [GripFrame; 2] {
    let rotation = bike::HOOD_ROTATION_X;
    let base = super::equipment::axis_angle([1.0, 0.0, 0.0], rotation);
    seats.map(|radius| GripFrame {
        shaft_thumbward: [0.0, -rotation.sin(), rotation.cos()],
        roll_reference: [0.0, -rotation.cos(), -rotation.sin()],
        base,
        radius,
        flat_window: 1.0,
    })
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
                radius: bike::HOOD_RADIUS,
                shape: GripShape::Cylinder,
                thumb_end_axial: None,
            },
            bike::HOOD_THUMB_OPPOSE,
            true,
        ),
    };
    ClosureOptions {
        side,
        surface,
        thumb_oppose,
        finger_flesh: None,
        thumb_flesh: None,
        thumb_pose_surface: None,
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
            let mut position = [0.0; 3];
            let mut quaternion = [0.0, 0.0, 0.0, 1.0];
            for &step in path.iter().rev() {
                let rest = &athlete.joints[step];
                position = add_vec(position, rotate_vec(quaternion, rest.translation));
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
/// - `surface` is the drawn equipment ([`super::grip_surface`]).
/// - The digit flesh is that of the athlete ([`athlete_closure_flesh`]).
/// - On the RowErg, the thumb opposition seats the thumb on the end face of
///   the handle ([`row_thumb_on_the_end_face`]), or keeps its value.
/// - On the SkiErg, the thumb opposition points the thumb to the top of the
///   grip ([`ski_thumb_toward_the_grip_top`]).
///
/// The SkiErg and BikeErg thumb pads do not touch the drawn grip. See
/// "Thumbs" and "Open work" in `docs/athlete.md`.
#[must_use]
pub fn athlete_closure_options(
    athlete: &Athlete,
    sport: Sport,
    side: Side,
    frame: HandFrame,
    chains: &[HandDigitChain],
    surface: &GripSurface,
) -> ClosureOptions {
    let mut options = closure_options(sport, side.sign());
    options.surface = surface.clone();
    let (fingers, thumb) = athlete_closure_flesh(athlete.hands.get(side));
    options.finger_flesh = Some(fingers);
    options.thumb_flesh = Some(thumb);
    if sport == Sport::Rower
        && let Some(oppose) = row_thumb_on_the_end_face(chains, frame, &options)
    {
        options.thumb_oppose = oppose;
    }
    if sport == Sport::Skierg {
        // The straight SkiErg thumb goes past the top of the drawn grip. Thus
        // the thumb direction and its joint poses use the shaft below the palm:
        // a cylinder of the measured seat radius with no end. The contact
        // report uses the drawn grip.
        let pole = GripSurface {
            radius: surface.radius,
            shape: GripShape::Cylinder,
            thumb_end_axial: None,
        };
        let mut shaft = options.clone();
        shaft.surface = pole.clone();
        if let Some(oppose) = ski_thumb_toward_the_grip_top(chains, side, frame, &shaft) {
            options.thumb_oppose = oppose;
        }
        options.thumb_pose_surface = Some(pole);
    }
    options
}

/// Returns the grip table of one sport for one hand of the athlete, in the
/// measured frame of the hand, on the measured `surface`.
///
/// # Errors
///
/// Returns [`HandChainError`] as [`athlete_hand_chains`] does.
pub fn athlete_grip_table(
    athlete: &Athlete,
    sport: Sport,
    side: Side,
    frame: HandFrame,
    surface: &GripSurface,
) -> Result<GripTable, HandChainError> {
    let chains = athlete_hand_chains(athlete, side)?;
    let options = athlete_closure_options(athlete, sport, side, frame, &chains, surface);
    let rest = |name: &str| {
        athlete
            .joint_index(name)
            .map(|joint| athlete.joints[joint].rotation)
    };
    Ok(solve_grip_table_with_frame(&chains, &options, &rest, frame))
}

/// Returns the SkiErg thumb opposition that puts the thumb along the pole
/// with its tip to the top of the grip.
///
/// Two opposition ranges put the thumb pad on the pole. The value of
/// [`closure_options`] is in the range that points the thumb to the pole
/// tip. The search starts at the opposition that makes the thumb parallel to
/// the pole and turns to that value. Returns `None` if the pad does not
/// touch the pole in a quarter turn.
#[must_use]
pub fn ski_thumb_toward_the_grip_top(
    chains: &[HandDigitChain],
    side: Side,
    frame: HandFrame,
    options: &ClosureOptions,
) -> Option<f64> {
    let root = chains
        .iter()
        .find(|chain| chain.digit == "thumb")?
        .joints
        .first()?
        .quaternion;
    let x = rotate_vec(root, [1.0, 0.0, 0.0]);
    let y = rotate_vec(root, [0.0, 1.0, 0.0]);
    let shaft = frame.thumbward(side.sign());
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (along_x, along_y) = (dot(shaft, x), dot(shaft, y));
    if along_x.hypot(along_y) < 1e-6 {
        return None;
    }
    // The thumb points along the local Y of its root.
    let parallel = side.sign() * (along_y.atan2(along_x) - std::f64::consts::FRAC_PI_2);
    let step = (options.thumb_oppose - parallel).signum().to_radians();
    first_on_the_surface(chains, frame, options, parallel, step)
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
    pub anchor: [f64; 3],
    /// The thumb-ward channel axis at pivot 0.
    pub thumbward: [f64; 3],
    /// The long axis of the hand, made perpendicular to
    /// [`Self::thumbward`]. A positive pivot turns the thumb-ward end of the
    /// pole to the fingers.
    pub distal: [f64; 3],
    /// The channel centre at pivot 0.
    pub centre: [f64; 3],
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
    pub fn axis(&self, pivot: f64) -> [f64; 3] {
        let (sin, cos) = pivot.sin_cos();
        std::array::from_fn(|k| cos * self.thumbward[k] + sin * self.distal[k])
    }

    /// Returns the grip centre at `pivot`: the channel centre, turned about
    /// the anchor with the pole.
    #[must_use]
    pub fn grip(&self, pivot: f64) -> [f64; 3] {
        let along: f64 = (0..3)
            .map(|k| (self.centre[k] - self.anchor[k]) * self.thumbward[k])
            .sum();
        let axis = self.axis(pivot);
        std::array::from_fn(|k| self.anchor[k] + along * axis[k])
    }
}

/// Returns the SkiErg pole pivot for the hand of `side`.
///
/// The function solves the closure one time on `surface` in `frame` and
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
    surface: &GripSurface,
) -> Result<PolePivot, HandChainError> {
    use rowplay_core::replay::hand_grip::{WRAP_MAX_PENETRATION, closure_clearance};
    let chains = athlete_hand_chains(athlete, side)?;
    let options = athlete_closure_options(athlete, Sport::Skierg, side, frame, &chains, surface);
    let closure = solve_hand_grip_closure_with_frame(&chains, &options, frame);
    let unit = |v: [f64; 3]| {
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|x| x / n)
    };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let root = |digit: &str| {
        chains
            .iter()
            .find(|chain| chain.digit == digit)
            .map(|chain| chain.joints[0].position)
    };
    let centre = frame.channel_centre(surface.radius);
    // The axis points from the pinky to the index finger, as in the closure.
    let mut thumbward = unit(frame.curl_axis);
    if let (Some(index), Some(pinky)) = (root("index"), root("pinky")) {
        let delta: [f64; 3] = std::array::from_fn(|k| index[k] - pinky[k]);
        if dot(delta, thumbward) < 0.0 {
            thumbward = thumbward.map(|x| -x);
        }
    }
    let long = frame.long_axis;
    let along_long = dot(long, thumbward);
    let distal = unit(std::array::from_fn(|k| long[k] - along_long * thumbward[k]));
    let web = match (root("thumb"), root("index")) {
        (Some(thumb), Some(index)) => std::array::from_fn(|k| 0.5 * (thumb[k] + index[k])),
        _ => centre,
    };
    let level = dot(std::array::from_fn(|k| web[k] - centre[k]), thumbward);
    let anchor: [f64; 3] = std::array::from_fn(|k| centre[k] + level * thumbward[k]);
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

fn add_vec(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    [left[0] + right[0], left[1] + right[1], left[2] + right[2]]
}

/// The solved grip table of one sport.
#[derive(Debug, Clone, PartialEq)]
pub struct GripTable {
    /// `(helper objectName, local rotation xyzw)`, in closure order.
    pub poses: Vec<(String, [f64; 4])>,
    /// The number of digits that report contact.
    pub contacts: usize,
    /// The number of digits in the closure.
    pub digits: usize,
}

/// Solves the install-time closure of one sport in the measured frame of a
/// hand and bakes the local rotations of the helpers.
///
/// The cup helper holds the carrier posture. Each other helper composes
/// rest × oppose × flex. The solve runs one time for each sport change.
#[must_use]
pub(crate) fn solve_grip_table_with_frame(
    chains: &[HandDigitChain],
    options: &ClosureOptions,
    rest_rotation_of: &dyn Fn(&str) -> Option<[f64; 4]>,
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
    rest_rotation_of: &dyn Fn(&str) -> Option<[f64; 4]>,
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
            let (flex, oppose) = by_helper
                .get(helper)
                .map_or((0.0, 0.0), |pose| (pose.flex, pose.oppose));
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
        assert!((bike.surface.radius - 0.018).abs() < 1e-15);
        assert_eq!(bike.surface.thumb_end_axial, None);
        assert!((bike.thumb_oppose - 1.56).abs() < 1e-15);
        assert!(bike.wrap_finger_stages);
    }

    #[test]
    fn shafts_point_where_the_anatomy_needs_them() {
        use rowplay_core::replay::rig_pose::SportRigPose;
        let stroke = fallback_stroke_pose(Sport::Rower, 1.0, 30.0);
        let SportRigPose::Rower(rower) = solve_rig_pose(Sport::Rower, &stroke, 3.0, false) else {
            panic!("the RowErg's rig");
        };
        // The thumb points to the inboard handle end. Thus the shaft points
        // to the midline on the two sides.
        let frames = rower_grip_frames(&rower, 0.25, [0.02; 2]);
        for (side, frame) in [(-1.0, frames[0]), (1.0, frames[1])] {
            assert!(
                side * frame.shaft_thumbward[0] < -0.5,
                "{side}: {:?}",
                frame.shaft_thumbward
            );
        }
        for frame in bike_grip_frames([0.02; 2]) {
            assert!((frame.shaft_thumbward[1] - 0.237_702_626_427_134_6).abs() < 1e-12);
            assert!((frame.shaft_thumbward[2] - 0.971_337_974_852_029_7).abs() < 1e-12);
        }
    }
}
