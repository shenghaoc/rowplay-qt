// SPDX-License-Identifier: GPL-3.0-or-later
//! Hand orientation and wrist budgets. Source: web `handGrip.ts`
//! (`orientHandToGripChannel`, `refineGripSpinForWrist`,
//! `refineGripTiltForWrist`) and `constrainWristFrame` (see
//! `docs/source-map.md`), in the same evaluation order.
//!
//! The refinements use the free spin of the grip channel
//! ([`crate::replay::hand_grip`]) to make the wrist flat. The budget moves
//! twist above the limit into the forearm. The view-model supplies the
//! rest-frame axes of the athlete.

use crate::replay::hand_grip::{
    HandFrame, Quat, Vec3, add_scaled, axis_angle, cross, dot, length, normalize, quat_inverse,
    quat_mul, quat_rotate, scale,
};
use crate::replay::joint_angles::{Radians, SwingTwist, swing_components, swing_twist};
use crate::replay::vector::quat_normalize;

// A budget is the limit before the solver moves twist into the forearm or
// clamps the swing. It is wider than the published range of motion
// (`joint_angles::WRIST_FLEXION`, `WRIST_DEVIATION`), which the athlete
// checks use.

/// Wrist twist budget (75°). The forearm takes the rotation above it.
pub const WRIST_TWIST_BUDGET: Radians = Radians::from_degrees(75.0);
/// Wrist flexion and extension budget (150°).
pub const WRIST_FLEXION_BUDGET: Radians = Radians::from_degrees(150.0);
/// Wrist radial and ulnar deviation budget (150°).
pub const WRIST_DEVIATION_BUDGET: Radians = Radians::from_degrees(150.0);

/// Returns the shortest-arc rotation from one unit vector to another (three.js
/// `setFromUnitVectors`, with its fallback axis for opposite vectors).
fn quat_from_unit_vectors(from: Vec3, to: Vec3) -> Quat {
    let r = dot(from, to) + 1.0;
    let axis = cross(from, to);
    // The web examines only `r < EPSILON`. But two opposite vectors can
    // give `r` = one ULP of 1 with a zero cross product, which normalises
    // to the identity. Thus a cross product at the rounding level with `r`
    // near zero is also opposite.
    if r < f64::EPSILON || (r < 1e-6 && dot(axis, axis) < 1e-24) {
        let fallback = if from[0].abs() > from[2].abs() {
            normalize([-from[1], from[0], 0.0])
        } else {
            normalize([0.0, -from[2], from[1]])
        };
        return [fallback[0], fallback[1], fallback[2], 0.0];
    }
    quat_normalize([axis[0], axis[1], axis[2], r])
}

/// Orients a hand so that its grip channel goes around the equipment (web
/// `orientHandToGripChannel`). The curl axis aligns with the shaft. The
/// spin about the shaft puts the channel on the requested side.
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
    base: Quat,
    side: f64,
    radius: f64,
    shaft_thumbward: Vec3,
    roll_reference: Vec3,
    roll_vector_local: Option<Vec3>,
    frame: HandFrame,
) -> Quat {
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
    base: Quat,
    thumbward: Vec3,
    channel: Vec3,
    shaft_thumbward: Vec3,
    roll_reference: Vec3,
    roll_vector_local: Option<Vec3>,
) -> Quat {
    let mut hand = base;
    let axis = quat_rotate(hand, thumbward);
    let target = normalize(shaft_thumbward);
    hand = quat_mul(quat_from_unit_vectors(axis, target), hand);

    let mut local = match roll_vector_local {
        Some(vector) => normalize(vector),
        None => normalize(channel),
    };
    local = quat_rotate(hand, local);
    let mut reference = normalize(roll_reference);
    local = add_scaled(local, target, -dot(local, target));
    reference = add_scaled(reference, target, -dot(reference, target));
    if dot(local, local) > 1e-8 && dot(reference, reference) > 1e-8 {
        local = normalize(local);
        reference = normalize(reference);
        let cosine = dot(local, reference).clamp(-1.0, 1.0);
        // The two vectors are perpendicular to the shaft, thus their signed
        // angle is an axial roll. `atan2` keeps the 180° case on the shaft
        // axis, where a unit-vector swing has no unique axis.
        let sine = dot(cross(local, reference), target);
        hand = quat_mul(axis_angle(target, sine.atan2(cosine)), hand);
    }
    hand
}

/// Uses the free spin about the shaft to make the wrist flat, limited by
/// `max_palm_deviation` (web `refineGripSpinForWrist`).
#[must_use]
pub fn refine_grip_spin_with_axis(
    hand: Quat,
    long_axis: Vec3,
    shaft_dir: Vec3,
    forearm_dir: Vec3,
    max_palm_deviation: f64,
) -> Quat {
    let Some(angle) = grip_spin_angle(hand, long_axis, shaft_dir, forearm_dir) else {
        return hand;
    };
    let clamped = angle.clamp(-max_palm_deviation, max_palm_deviation);
    if clamped.abs() < 1e-6 {
        return hand;
    }
    quat_mul(axis_angle(normalize(shaft_dir), clamped), hand)
}

/// Returns the signed angle about the shaft from the hand long axis to the
/// forearm. `None` if a projection is zero. Wraps at ±π.
#[must_use]
pub fn grip_spin_angle(
    hand: Quat,
    long_axis: Vec3,
    shaft_dir: Vec3,
    forearm_dir: Vec3,
) -> Option<f64> {
    let shaft = normalize(shaft_dir);
    let mut long = quat_rotate(hand, long_axis);
    long = add_scaled(long, shaft, -dot(long, shaft));
    let mut forearm = add_scaled(forearm_dir, shaft, -dot(forearm_dir, shaft));
    if dot(long, long) < 1e-8 || dot(forearm, forearm) < 1e-6 {
        return None;
    }
    long = normalize(long);
    forearm = normalize(forearm);
    Some(dot(cross(long, forearm), shaft).atan2(dot(long, forearm)))
}

/// Lets the shaft go diagonally across the palm to decrease the wrist bend
/// (web `refineGripTiltForWrist`). The rotation is about the palm normal.
#[must_use]
pub fn refine_grip_tilt_with_frame(
    hand: Quat,
    frame: HandFrame,
    forearm_dir: Vec3,
    comfort: f64,
    max_tilt: f64,
    strength: f64,
) -> Quat {
    let Some(angle) = grip_tilt_angle(hand, frame, forearm_dir) else {
        return hand;
    };
    let normal = normalize(quat_rotate(hand, frame.palm_normal));
    let excess = (angle.abs() - comfort).max(0.0);
    let clamped = angle.signum() * excess.min(max_tilt) * strength.clamp(0.0, 1.0);
    if clamped.abs() < 1e-6 {
        return hand;
    }
    quat_mul(axis_angle(normal, clamped), hand)
}

/// Returns the signed angle in the palm plane from the hand long axis to
/// the forearm. `None` if a projection is zero. Wraps at ±π.
#[must_use]
pub fn grip_tilt_angle(hand: Quat, frame: HandFrame, forearm_dir: Vec3) -> Option<f64> {
    let normal = normalize(quat_rotate(hand, frame.palm_normal));
    let mut long = quat_rotate(hand, frame.long_axis);
    long = add_scaled(long, normal, -dot(long, normal));
    let mut forearm = add_scaled(forearm_dir, normal, -dot(forearm_dir, normal));
    if dot(long, long) < 1e-8 || dot(forearm, forearm) < 1e-6 {
        return None;
    }
    long = normalize(long);
    forearm = normalize(forearm);
    Some(dot(cross(long, forearm), normal).atan2(dot(long, forearm)))
}

/// Rest frame of a wrist-budget solve, in the forearm-local frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WristRest {
    /// Rest orientation of the hand.
    pub hand_rest: Quat,
    /// Bone axis: the twist axis.
    pub bone_axis_local: Vec3,
    /// Forearm long axis.
    pub forearm_axis_local: Vec3,
    /// Curl axis: the flexion axis.
    pub flex_axis_local: Vec3,
    /// Deviation axis.
    pub deviation_axis_local: Vec3,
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
    pub effector: Quat,
    /// Axial rotation for the forearm (`middle * twist`).
    pub forearm_twist: Quat,
    /// True if the forearm takes a rotation.
    pub redistributed: bool,
    /// Metrics.
    pub metrics: WristMetrics,
}

/// Applies the swing-twist wrist budget, measured from rest (web
/// `constrainWristFrame`).
///
/// The forearm takes the twist above the budget, about its long axis. No
/// joint moves, thus the world grip frame stays exact. Swing above its
/// budget is clamped: anatomy has priority over the channel alignment.
/// Returns `None` if the result is not finite.
#[must_use]
pub fn constrain_wrist_frame(effector: Quat, rest: &WristRest) -> Option<WristSolve> {
    // Deviation from rest in the forearm frame: current = D · rest.
    let delta = quat_mul(effector, quat_inverse(rest.hand_rest));
    let SwingTwist {
        twist: twist_angle,
        swing,
    } = swing_twist(delta, rest.bone_axis_local);

    let twist_budget = WRIST_TWIST_BUDGET.0;
    let kept_twist = twist_angle.clamp(-twist_budget, twist_budget);
    let excess = twist_angle - kept_twist;
    let redistributed = excess.abs() > 1e-5;
    let forearm_twist = axis_angle(rest.forearm_axis_local, excess);
    // The forearm long axis goes through the elbow and the wrist. Thus this
    // rotation pair keeps the world grip frame bit-exact.
    let mut constrained = effector;
    if redistributed {
        constrained = quat_mul(quat_inverse(forearm_twist), effector);
    }

    let (flexion, deviation) =
        swing_components(swing, rest.flex_axis_local, rest.deviation_axis_local);
    let kept_flexion = flexion.clamp(-WRIST_FLEXION_BUDGET.0, WRIST_FLEXION_BUDGET.0);
    let kept_deviation = deviation.clamp(-WRIST_DEVIATION_BUDGET.0, WRIST_DEVIATION_BUDGET.0);
    let clamped_swing = (flexion - kept_flexion).hypot(deviation - kept_deviation);
    if clamped_swing > 1e-5 {
        // This replaces the opposite rotation above, thus apply the forearm
        // rotation again.
        let axis = add_scaled(
            scale(rest.flex_axis_local, kept_flexion),
            rest.deviation_axis_local,
            kept_deviation,
        );
        let kept_angle = length(axis);
        let kept_swing = if kept_angle > 1e-7 {
            axis_angle(scale(axis, 1.0 / kept_angle), kept_angle)
        } else {
            [0.0, 0.0, 0.0, 1.0]
        };
        let kept_twist_quat = axis_angle(rest.bone_axis_local, kept_twist);
        constrained = quat_mul(quat_mul(kept_swing, kept_twist_quat), rest.hand_rest);
        if redistributed {
            constrained = quat_mul(quat_inverse(forearm_twist), constrained);
        }
    }

    if !constrained.iter().all(|c| c.is_finite()) || !forearm_twist.iter().all(|c| c.is_finite()) {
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
    use crate::replay::vector::quat_dot;

    /// Shortest-arc angle between two orientations.
    fn quat_angle(left: Quat, right: Quat) -> f64 {
        2.0 * quat_dot(left, right).abs().clamp(-1.0, 1.0).acos()
    }

    /// The right scull hand requests a half turn on each RowErg frame, and
    /// `dot + 1` can be one ULP of 1 with a zero cross product (arm64).
    /// Without the cross-product condition this sweep fails.
    #[test]
    fn opposite_unit_vectors_take_a_half_turn_whatever_their_rounding() {
        let opposite = |base: Quat| {
            let from = quat_rotate(base, [1.0, 0.0, 0.0]);
            let to = normalize(quat_rotate(base, [-1.0, 0.0, 0.0]));
            let turned = quat_rotate(quat_from_unit_vectors(from, to), from);
            dot(turned, to)
        };
        for step in 0..=200_000 {
            let yaw = -0.6 + 1.2 * f64::from(step) / 200_000.0;
            let aligned = opposite(axis_angle([0.0, 1.0, 0.0], yaw));
            assert!(aligned > 1.0 - 1e-12, "yaw {yaw}: {aligned}");
        }
    }

    const SCULL_RADIUS: f64 = 0.023;

    fn shaft() -> Vec3 {
        normalize([0.2, 0.05, 0.97])
    }

    fn roll() -> Vec3 {
        normalize([0.1, -1.0, 0.05])
    }

    fn orient() -> Quat {
        orient_hand_with_frame(
            [0.0, 0.0, 0.0, 1.0],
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
        let applied = quat_rotate(orient(), test_frame(1.0).thumbward(1.0));
        assert!(dot(applied, shaft()) > 0.9999);
    }

    #[test]
    fn channel_sits_on_the_requested_side() {
        let mut channel = quat_rotate(orient(), test_frame(1.0).channel_centre(SCULL_RADIUS));
        let shaft_dir = shaft();
        channel = normalize(add_scaled(channel, shaft_dir, -dot(channel, shaft_dir)));
        let mut reference = roll();
        reference = normalize(add_scaled(reference, shaft_dir, -dot(reference, shaft_dir)));
        assert!(dot(channel, reference) > 0.9999);
    }

    #[test]
    fn equipment_roll_cancels_about_the_shaft() {
        let squared = orient();
        let feathered = orient_hand_with_frame(
            axis_angle(shaft(), 0.72),
            1.0,
            SCULL_RADIUS,
            shaft(),
            roll(),
            None,
            test_frame(1.0),
        );
        assert!(quat_dot(squared, feathered).abs() > 1.0 - 1e-9);
    }

    #[test]
    fn orientation_is_deterministic() {
        let (first, second) = (orient(), orient());
        assert!(quat_dot(first, second).abs() > 1.0 - 1e-12);
    }

    #[test]
    fn opposite_roll_keeps_shaft_alignment() {
        let aligned = quat_from_unit_vectors(test_frame(1.0).thumbward(1.0), shaft());
        let mut channel = quat_rotate(aligned, test_frame(1.0).channel_centre(SCULL_RADIUS));
        let shaft_dir = shaft();
        channel = normalize(add_scaled(channel, shaft_dir, -dot(channel, shaft_dir)));
        let opposite = scale(channel, -1.0);
        let solved = orient_hand_with_frame(
            [0.0, 0.0, 0.0, 1.0],
            1.0,
            SCULL_RADIUS,
            shaft_dir,
            opposite,
            None,
            test_frame(1.0),
        );
        let applied_axis = quat_rotate(solved, test_frame(1.0).thumbward(1.0));
        let mut applied_channel = quat_rotate(solved, test_frame(1.0).channel_centre(SCULL_RADIUS));
        applied_channel = normalize(add_scaled(
            applied_channel,
            shaft_dir,
            -dot(applied_channel, shaft_dir),
        ));
        assert!(dot(applied_axis, shaft_dir) > 0.9999);
        assert!(dot(applied_channel, opposite) > 0.9999);
    }

    #[test]
    fn spin_relief_is_bounded_and_keeps_the_axis() {
        let shaft_dir = [0.0, 0.0, 1.0];
        let before = orient_hand_with_frame(
            [0.0, 0.0, 0.0, 1.0],
            1.0,
            SCULL_RADIUS,
            shaft_dir,
            [0.0, -1.0, 0.0],
            None,
            test_frame(1.0),
        );
        let after = refine_grip_spin_with_axis(
            before,
            test_frame(1.0).long_axis,
            shaft_dir,
            [0.0, 1.0, 0.0],
            0.2,
        );
        let rotation = quat_angle(before, after);
        assert!(rotation > 0.0);
        assert!(rotation <= 0.2 + 1e-9);
        let axis = quat_rotate(after, test_frame(1.0).thumbward(1.0));
        assert!(dot(axis, shaft_dir) > 0.9999);
    }

    #[test]
    fn the_spin_angle_is_what_the_relief_spends() {
        let shaft_dir = [0.0, 0.0, 1.0];
        let long_axis = test_frame(1.0).long_axis;
        let before = orient_hand_with_frame(
            [0.0, 0.0, 0.0, 1.0],
            1.0,
            SCULL_RADIUS,
            shaft_dir,
            [0.0, -1.0, 0.0],
            None,
            test_frame(1.0),
        );
        let forearm = normalize([0.3, 1.0, 0.2]);
        let angle = grip_spin_angle(before, long_axis, shaft_dir, forearm).expect("angle");
        assert!(angle.abs() > 0.1);
        let after = refine_grip_spin_with_axis(before, long_axis, shaft_dir, forearm, 4.0);
        let left = grip_spin_angle(after, long_axis, shaft_dir, forearm).expect("angle");
        assert!(left.abs() < 1e-9, "{left}");
        assert!(grip_spin_angle(before, long_axis, shaft_dir, shaft_dir).is_none());
    }

    #[test]
    fn tilt_relief_preserves_palm_facing() {
        let before = test_frame(1.0).palm_normal;
        let solved = refine_grip_tilt_with_frame(
            [0.0, 0.0, 0.0, 1.0],
            test_frame(1.0),
            [0.0, 1.0, 0.0],
            0.0,
            0.3,
            1.0,
        );
        assert!(quat_angle(solved, [0.0, 0.0, 0.0, 1.0]) > 0.0);
        let after = quat_rotate(solved, test_frame(1.0).palm_normal);
        // Limit the cosine, not the `acos` angle: near 1, `acos` makes 1-ULP
        // noise into approximately 1e-8 rad.
        assert!(dot(before, after) > 1.0 - 1e-12);
    }

    fn rest_frame() -> WristRest {
        WristRest {
            hand_rest: [0.0, 0.0, 0.0, 1.0],
            bone_axis_local: [0.0, 1.0, 0.0],
            forearm_axis_local: [0.0, 1.0, 0.0],
            flex_axis_local: [1.0, 0.0, 0.0],
            deviation_axis_local: [0.0, 0.0, 1.0],
        }
    }

    #[test]
    fn twist_beyond_budget_moves_into_the_forearm() {
        // 100° of twist: the wrist keeps 75°, the forearm takes 25°.
        let rest = rest_frame();
        let effector = axis_angle([0.0, 1.0, 0.0], 100.0 * std::f64::consts::PI / 180.0);
        let solved = constrain_wrist_frame(effector, &rest).expect("finite");
        assert!(solved.redistributed);
        assert!((solved.metrics.twist - WRIST_TWIST_BUDGET.0).abs() < 1e-9);
        assert!((solved.metrics.forearm_twist - 25.0 * std::f64::consts::PI / 180.0).abs() < 1e-9);
        assert_eq!(solved.metrics.clamped_swing, 0.0);
    }

    #[test]
    fn in_budget_pose_passes_through_untouched() {
        let rest = rest_frame();
        let effector = axis_angle([0.0, 1.0, 0.0], 0.3);
        let solved = constrain_wrist_frame(effector, &rest).expect("finite");
        assert!(!solved.redistributed);
        for (axis, expected) in effector.iter().enumerate() {
            assert!((solved.effector[axis] - expected).abs() < 1e-12);
        }
    }

    #[test]
    fn swing_beyond_budget_clamps_on_its_own_axis() {
        // 170° of flexion clamps to the 150° budget. A 55° grip extension does
        // not change.
        let rest = rest_frame();
        let over = axis_angle([1.0, 0.0, 0.0], 170.0 * std::f64::consts::PI / 180.0);
        let solved = constrain_wrist_frame(over, &rest).expect("finite");
        assert!((solved.metrics.flexion - WRIST_FLEXION_BUDGET.0).abs() < 1e-9);
        assert!(solved.metrics.clamped_swing > 0.0);
        let healthy = axis_angle([1.0, 0.0, 0.0], 55.0 * std::f64::consts::PI / 180.0);
        let kept = constrain_wrist_frame(healthy, &rest).expect("finite");
        assert_eq!(kept.metrics.clamped_swing, 0.0);
    }
}
