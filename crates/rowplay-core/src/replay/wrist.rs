// SPDX-License-Identifier: GPL-3.0-or-later
//! Hand orientation and wrist budgets.
//!
//! The tilt refinement turns the hand in the grip channel
//! ([`crate::replay::hand_grip`]) to make the wrist flat. The budget moves
//! twist above the limit into the forearm. The view-model supplies the
//! rest-frame axes of the athlete.

use glam::{DQuat, DVec3};

use crate::replay::hand_grip::HandFrame;
use crate::replay::joint_angles::{Radians, SwingTwist, swing_components, swing_twist};
use crate::replay::vector::{quat_inverse, quat_normalize};

// A budget is the limit before the solver moves twist into the forearm or
// clamps the swing. It is wider than the published range of motion
// (`joint_angles::WRIST_FLEXION`, `WRIST_DEVIATION`), which the athlete
// checks use.

/// Wrist twist budget (75°). The forearm takes the rotation above it.
pub(crate) const WRIST_TWIST_BUDGET: Radians = Radians::from_degrees(75.0);
/// Wrist flexion and extension budget (150°).
pub(crate) const WRIST_FLEXION_BUDGET: Radians = Radians::from_degrees(150.0);
/// Wrist radial and ulnar deviation budget (150°).
pub(crate) const WRIST_DEVIATION_BUDGET: Radians = Radians::from_degrees(150.0);

/// Returns the shortest-arc rotation from one unit vector to another (three.js
/// `setFromUnitVectors`, with its fallback axis for opposite vectors).
fn quat_from_unit_vectors(from: DVec3, to: DVec3) -> DQuat {
    let r = from.dot(to) + 1.0;
    let axis = from.cross(to);
    // three.js examines only `r < EPSILON`. But two opposite vectors can
    // give `r` = one ULP of 1 with a zero cross product, which normalises
    // to the identity. Thus a cross product at the rounding level with `r`
    // near zero is also opposite.
    if r < f64::EPSILON || (r < 1e-6 && axis.dot(axis) < 1e-24) {
        let fallback = if from[0].abs() > from[2].abs() {
            DVec3::new(-from[1], from[0], 0.0).normalize_or_zero()
        } else {
            DVec3::new(0.0, -from[2], from[1]).normalize_or_zero()
        };
        return DQuat::from_xyzw(fallback[0], fallback[1], fallback[2], 0.0);
    }
    quat_normalize(DQuat::from_xyzw(axis[0], axis[1], axis[2], r))
}

/// Orients a hand so that its grip channel goes around the equipment. The
/// curl axis aligns with the shaft. The spin about the shaft puts the
/// channel on the requested side.
///
/// - `shaft_thumbward`: channel axis, from the pinky side to the thumb side.
/// - `roll_reference`: direction from the wrist to the channel centre.
/// - `base`: start orientation (the clip sample at runtime).
/// - `roll_vector_local`: roll vector, in place of the channel-centre ray.
/// - `frame`: the hand geometry of the athlete.
///
/// An equipment roll about its axis has no effect.
#[must_use]
pub fn orient_hand_with_frame(
    base: DQuat,
    side: f64,
    radius: f64,
    shaft_thumbward: DVec3,
    roll_reference: DVec3,
    roll_vector_local: Option<DVec3>,
    frame: HandFrame,
) -> DQuat {
    orient_to_channel(
        base,
        frame.thumbward(side),
        frame.channel_centre(radius),
        shaft_thumbward,
        roll_reference,
        roll_vector_local,
    )
}

fn orient_to_channel(
    base: DQuat,
    thumbward: DVec3,
    channel: DVec3,
    shaft_thumbward: DVec3,
    roll_reference: DVec3,
    roll_vector_local: Option<DVec3>,
) -> DQuat {
    let mut hand = base;
    let axis = hand * thumbward;
    let target = shaft_thumbward.normalize_or_zero();
    hand = quat_from_unit_vectors(axis, target) * hand;

    let mut local = match roll_vector_local {
        Some(vector) => vector.normalize_or_zero(),
        None => channel.normalize_or_zero(),
    };
    local = hand * local;
    let mut reference = roll_reference.normalize_or_zero();
    local = local + target * (-local.dot(target));
    reference = reference + target * (-reference.dot(target));
    if local.dot(local) > 1e-8 && reference.dot(reference) > 1e-8 {
        local = local.normalize_or_zero();
        reference = reference.normalize_or_zero();
        let cosine = local.dot(reference).clamp(-1.0, 1.0);
        // The two vectors are perpendicular to the shaft, thus their signed
        // angle is an axial roll. `atan2` keeps the 180° case on the shaft
        // axis, where a unit-vector swing has no unique axis.
        let sine = local.cross(reference).dot(target);
        hand = DQuat::from_axis_angle(target.normalize_or_zero(), sine.atan2(cosine)) * hand;
    }
    hand
}

/// Lets the shaft go diagonally across the palm to decrease the wrist bend.
/// The rotation is about the palm normal.
#[must_use]
pub fn refine_grip_tilt_with_frame(
    hand: DQuat,
    frame: HandFrame,
    forearm_dir: DVec3,
    comfort: f64,
    max_tilt: f64,
    strength: f64,
) -> DQuat {
    let Some(angle) = grip_tilt_angle(hand, frame, forearm_dir) else {
        return hand;
    };
    let normal = (hand * frame.palm_normal).normalize_or_zero();
    let excess = (angle.abs() - comfort).max(0.0);
    let clamped = angle.signum() * excess.min(max_tilt) * strength.clamp(0.0, 1.0);
    if clamped.abs() < 1e-6 {
        return hand;
    }
    DQuat::from_axis_angle(normal.normalize_or_zero(), clamped) * hand
}

/// Returns the signed angle in the palm plane from the hand long axis to
/// the forearm. `None` if a projection is zero. Wraps at ±π.
#[must_use]
pub fn grip_tilt_angle(hand: DQuat, frame: HandFrame, forearm_dir: DVec3) -> Option<f64> {
    let normal = (hand * frame.palm_normal).normalize_or_zero();
    let mut long = hand * frame.long_axis;
    long = long + normal * (-long.dot(normal));
    let mut forearm = forearm_dir + normal * (-forearm_dir.dot(normal));
    if long.dot(long) < 1e-8 || forearm.dot(forearm) < 1e-6 {
        return None;
    }
    long = long.normalize_or_zero();
    forearm = forearm.normalize_or_zero();
    Some(long.cross(forearm).dot(normal).atan2(long.dot(forearm)))
}

/// Rest frame of a wrist-budget solve, in the forearm-local frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WristRest {
    /// Rest orientation of the hand.
    pub hand_rest: DQuat,
    /// Bone axis: the twist axis.
    pub bone_axis_local: DVec3,
    /// Forearm long axis.
    pub forearm_axis_local: DVec3,
    /// Curl axis: the flexion axis.
    pub flex_axis_local: DVec3,
    /// Deviation axis.
    pub deviation_axis_local: DVec3,
}

/// Wrist metrics after a constrained solve (rad).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WristMetrics {
    /// Wrist twist from rest.
    pub twist: f64,
    /// Wrist flexion.
    pub flexion: f64,
    /// Wrist deviation.
    pub deviation: f64,
    /// Twist that the forearm takes.
    pub forearm_twist: f64,
    /// Swing that the clamp removes.
    pub clamped_swing: f64,
    /// Twist request before the clamp. A request of 120°, or a sign change
    /// near the catch, shows a grip-frame defect that the clamp hides.
    pub requested_twist: f64,
}

/// A constrained wrist solve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WristSolve {
    /// Constrained local orientation of the hand, with the inverse forearm
    /// rotation applied.
    pub effector: DQuat,
    /// Axial rotation for the forearm (`middle * twist`).
    pub forearm_twist: DQuat,
    /// True if the forearm takes a rotation.
    pub redistributed: bool,
    /// Metrics.
    pub metrics: WristMetrics,
}

/// Applies the swing-twist wrist budget, measured from rest.
///
/// The forearm takes the twist above the budget, about its long axis. No
/// joint moves, thus the world grip frame stays exact. Swing above its
/// budget is clamped: anatomy has priority over the channel alignment.
/// Returns `None` if the result is not finite.
#[must_use]
pub fn constrain_wrist_frame(effector: DQuat, rest: &WristRest) -> Option<WristSolve> {
    // Deviation from rest in the forearm frame: current = D · rest.
    let delta = effector * quat_inverse(rest.hand_rest);
    let SwingTwist {
        twist: twist_angle,
        swing,
    } = swing_twist(delta, rest.bone_axis_local);

    let twist_budget = WRIST_TWIST_BUDGET.0;
    let kept_twist = twist_angle.clamp(-twist_budget, twist_budget);
    let excess = twist_angle - kept_twist;
    let redistributed = excess.abs() > 1e-5;
    let forearm_twist = DQuat::from_axis_angle(rest.forearm_axis_local.normalize_or_zero(), excess);
    // The forearm long axis goes through the elbow and the wrist. Thus this
    // rotation pair keeps the world grip frame bit-exact.
    let mut constrained = effector;
    if redistributed {
        constrained = quat_inverse(forearm_twist) * effector;
    }

    let (flexion, deviation) =
        swing_components(swing, rest.flex_axis_local, rest.deviation_axis_local);
    let kept_flexion = flexion.clamp(-WRIST_FLEXION_BUDGET.0, WRIST_FLEXION_BUDGET.0);
    let kept_deviation = deviation.clamp(-WRIST_DEVIATION_BUDGET.0, WRIST_DEVIATION_BUDGET.0);
    let clamped_swing = (flexion - kept_flexion).hypot(deviation - kept_deviation);
    if clamped_swing > 1e-5 {
        // This replaces the opposite rotation above, thus apply the forearm
        // rotation again.
        let axis =
            (rest.flex_axis_local * kept_flexion) + rest.deviation_axis_local * kept_deviation;
        let kept_angle = axis.length();
        let kept_swing = if kept_angle > 1e-7 {
            DQuat::from_axis_angle((axis * (1.0 / kept_angle)).normalize_or_zero(), kept_angle)
        } else {
            DQuat::IDENTITY
        };
        let kept_twist_quat =
            DQuat::from_axis_angle(rest.bone_axis_local.normalize_or_zero(), kept_twist);
        constrained = (kept_swing * kept_twist_quat) * rest.hand_rest;
        if redistributed {
            constrained = quat_inverse(forearm_twist) * constrained;
        }
    }

    if !constrained.is_finite() || !forearm_twist.is_finite() {
        return None;
    }
    Some(WristSolve {
        effector: constrained,
        forearm_twist,
        redistributed,
        metrics: WristMetrics {
            twist: kept_twist,
            flexion: kept_flexion,
            deviation: kept_deviation,
            forearm_twist: excess,
            clamped_swing,
            requested_twist: twist_angle,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::hand_grip::test_frame;

    /// Shortest-arc angle between two orientations.
    fn quat_angle(left: DQuat, right: DQuat) -> f64 {
        2.0 * left.dot(right).abs().clamp(-1.0, 1.0).acos()
    }

    /// The right scull hand requests a half turn on each RowErg frame, and
    /// `dot + 1` can be one ULP of 1 with a zero cross product (arm64).
    /// Without the cross-product condition this sweep fails.
    #[test]
    fn opposite_unit_vectors_take_a_half_turn_whatever_their_rounding() {
        let opposite = |base: DQuat| {
            let from = base * DVec3::X;
            let to = (base * DVec3::NEG_X).normalize_or_zero();
            let turned = quat_from_unit_vectors(from, to) * from;
            turned.dot(to)
        };
        for step in 0..=200_000 {
            let yaw = -0.6 + 1.2 * f64::from(step) / 200_000.0;
            let aligned = opposite(DQuat::from_axis_angle(DVec3::Y, yaw));
            assert!(aligned > 1.0 - 1e-12, "yaw {yaw}: {aligned}");
        }
    }

    const SCULL_RADIUS: f64 = 0.023;

    fn shaft() -> DVec3 {
        DVec3::new(0.2, 0.05, 0.97).normalize_or_zero()
    }

    fn roll() -> DVec3 {
        DVec3::new(0.1, -1.0, 0.05).normalize_or_zero()
    }

    fn orient() -> DQuat {
        orient_hand_with_frame(
            DQuat::IDENTITY,
            1.0,
            SCULL_RADIUS,
            shaft(),
            roll(),
            None,
            test_frame(1.0),
        )
    }

    #[test]
    fn curl_axis_lands_on_the_shaft() {
        let applied = orient() * test_frame(1.0).thumbward(1.0);
        assert!(applied.dot(shaft()) > 0.9999);
    }

    #[test]
    fn channel_sits_on_the_requested_side() {
        let mut channel = orient() * test_frame(1.0).channel_centre(SCULL_RADIUS);
        let shaft_dir = shaft();
        channel = (channel + shaft_dir * (-channel.dot(shaft_dir))).normalize_or_zero();
        let mut reference = roll();
        reference = (reference + shaft_dir * (-reference.dot(shaft_dir))).normalize_or_zero();
        assert!(channel.dot(reference) > 0.9999);
    }

    #[test]
    fn equipment_roll_cancels_about_the_shaft() {
        let squared = orient();
        let feathered = orient_hand_with_frame(
            DQuat::from_axis_angle(shaft().normalize_or_zero(), 0.72),
            1.0,
            SCULL_RADIUS,
            shaft(),
            roll(),
            None,
            test_frame(1.0),
        );
        assert!(squared.dot(feathered).abs() > 1.0 - 1e-9);
    }

    #[test]
    fn orientation_is_deterministic() {
        let (first, second) = (orient(), orient());
        assert!(first.dot(second).abs() > 1.0 - 1e-12);
    }

    #[test]
    fn opposite_roll_keeps_shaft_alignment() {
        let aligned = quat_from_unit_vectors(test_frame(1.0).thumbward(1.0), shaft());
        let mut channel = aligned * test_frame(1.0).channel_centre(SCULL_RADIUS);
        let shaft_dir = shaft();
        channel = (channel + shaft_dir * (-channel.dot(shaft_dir))).normalize_or_zero();
        let opposite = channel * -1.0;
        let solved = orient_hand_with_frame(
            DQuat::IDENTITY,
            1.0,
            SCULL_RADIUS,
            shaft_dir,
            opposite,
            None,
            test_frame(1.0),
        );
        let applied_axis = solved * test_frame(1.0).thumbward(1.0);
        let mut applied_channel = solved * test_frame(1.0).channel_centre(SCULL_RADIUS);
        applied_channel =
            (applied_channel + shaft_dir * (-applied_channel.dot(shaft_dir))).normalize_or_zero();
        assert!(applied_axis.dot(shaft_dir) > 0.9999);
        assert!(applied_channel.dot(opposite) > 0.9999);
    }

    #[test]
    fn tilt_relief_preserves_palm_facing() {
        let before = test_frame(1.0).palm_normal;
        let solved =
            refine_grip_tilt_with_frame(DQuat::IDENTITY, test_frame(1.0), DVec3::Y, 0.0, 0.3, 1.0);
        assert!(quat_angle(solved, DQuat::IDENTITY) > 0.0);
        let after = solved * test_frame(1.0).palm_normal;
        // Limit the cosine, not the `acos` angle: near 1, `acos` makes 1-ULP
        // noise into approximately 1e-8 rad.
        assert!(before.dot(after) > 1.0 - 1e-12);
    }

    fn rest_frame() -> WristRest {
        WristRest {
            hand_rest: DQuat::IDENTITY,
            bone_axis_local: DVec3::Y,
            forearm_axis_local: DVec3::Y,
            flex_axis_local: DVec3::X,
            deviation_axis_local: DVec3::Z,
        }
    }

    #[test]
    fn twist_beyond_budget_moves_into_the_forearm() {
        // 100° of twist: the wrist keeps 75°, the forearm takes 25°.
        let rest = rest_frame();
        let effector = DQuat::from_axis_angle(DVec3::Y, 100.0 * std::f64::consts::PI / 180.0);
        let solved = constrain_wrist_frame(effector, &rest).expect("finite");
        assert!(solved.redistributed);
        assert!((solved.metrics.twist - WRIST_TWIST_BUDGET.0).abs() < 1e-9);
        assert!((solved.metrics.forearm_twist - 25.0 * std::f64::consts::PI / 180.0).abs() < 1e-9);
        assert_eq!(solved.metrics.clamped_swing, 0.0);
    }

    #[test]
    fn in_budget_pose_passes_through_untouched() {
        let rest = rest_frame();
        let effector = DQuat::from_axis_angle(DVec3::Y, 0.3);
        let solved = constrain_wrist_frame(effector, &rest).expect("finite");
        assert!(!solved.redistributed);
        for (got, want) in solved
            .effector
            .to_array()
            .into_iter()
            .zip(effector.to_array())
        {
            assert!((got - want).abs() < 1e-12);
        }
    }

    #[test]
    fn swing_beyond_budget_clamps_on_its_own_axis() {
        // 170° of flexion clamps to the 150° budget. A 55° grip extension does
        // not change.
        let rest = rest_frame();
        let over = DQuat::from_axis_angle(DVec3::X, 170.0 * std::f64::consts::PI / 180.0);
        let solved = constrain_wrist_frame(over, &rest).expect("finite");
        assert!((solved.metrics.flexion - WRIST_FLEXION_BUDGET.0).abs() < 1e-9);
        assert!(solved.metrics.clamped_swing > 0.0);
        let healthy = DQuat::from_axis_angle(DVec3::X, 55.0 * std::f64::consts::PI / 180.0);
        let kept = constrain_wrist_frame(healthy, &rest).expect("finite");
        assert_eq!(kept.metrics.clamped_swing, 0.0);
    }
}
