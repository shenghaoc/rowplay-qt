// SPDX-License-Identifier: GPL-3.0-or-later
//! The oriented closure between one V4 SkiErg arm and its rigid pole: the
//! port of the web's `skiGripReach.ts` (issue #44).
//!
//! The sport rig authors a contact point — the fitted fist-channel centre on
//! the pole grip — while the V4 arm reaches with a wrist bone plus that
//! channel offset, oriented by the hand frame. Treating the offset as a scalar
//! "extra arm length" is only valid when it points along the
//! shoulder→contact ray. The solver converts the offset into world space,
//! shifts the arm's reach sphere to the matching origin, and intersects that
//! sphere with the rigid pole's. Once a basket is released, an infeasible
//! authored basket point is translated by the minimum distance that makes the
//! two spheres touch; a planted basket never moves.
//!
//! Pure geometry; Qt-free and I/O-free like the rest of `rowplay-core`.

use crate::replay::hand_grip::{HAND_FIST_CENTRE, Quat, Vec3, quat_rotate};
use crate::replay::motion_graph::{SKI_POLE_FLIGHT_APEX_CYCLE, SKI_POLE_OFF_CYCLE};
use crate::replay::two_bone::{add, length, scale, solve_rigid_contact3d, sub};

/// Solver margin retained at the straight-arm boundary (m).
pub const SKI_GRIP_REACH_MARGIN: f64 = 0.002;
/// Maximum arm extension is held briefly after the 0.29 pole-off landmark.
pub const SKI_POST_RELEASE_EXTENSION_CYCLE: f64 = 0.34;
/// The reach floor is fully released when the free-pole flight reaches its
/// apex.
pub const SKI_POST_RELEASE_EXTENSION_END_CYCLE: f64 = SKI_POLE_FLIGHT_APEX_CYCLE;
/// Keeps the post-release peak fractionally ahead of pole-off: a 0.1 mm
/// continuation inside the 2 mm straight-arm margin, so fixed-point rounding
/// does not read as an elbow re-bend (m).
const SKI_POST_RELEASE_REACH_CONTINUATION: f64 = 0.0001;
/// Reachable interval kept at peak extension. Collapsing the minimum and
/// maximum reach onto one tangent sphere left two neighbouring pole/arm
/// intersection branches numerically indistinguishable (the web measured a
/// 0.138 m grip jump); a 60 mm window still biases a visibly extended arm (m).
pub const SKI_POST_RELEASE_REACH_WINDOW: f64 = 0.06;

/// three.js `MathUtils.smootherstep(x, min, max)`.
fn smootherstep(x: f64, min: f64, max: f64) -> f64 {
    if x <= min {
        return 0.0;
    }
    if x >= max {
        return 1.0;
    }
    let t = (x - min) / (max - min);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// The C² window that stops the arm re-bending as the basket leaves the snow,
/// then hands authority back to the authored recovery arc (web
/// `skiPostReleaseExtensionAuthority`).
#[must_use]
pub fn ski_post_release_extension_authority(cycle: f64) -> f64 {
    if cycle <= SKI_POLE_OFF_CYCLE || cycle >= SKI_POST_RELEASE_EXTENSION_END_CYCLE {
        return 0.0;
    }
    if cycle <= SKI_POST_RELEASE_EXTENSION_CYCLE {
        return smootherstep(cycle, SKI_POLE_OFF_CYCLE, SKI_POST_RELEASE_EXTENSION_CYCLE);
    }
    1.0 - smootherstep(
        cycle,
        SKI_POST_RELEASE_EXTENSION_CYCLE,
        SKI_POST_RELEASE_EXTENSION_END_CYCLE,
    )
}

/// One oriented grip contact (web `SkiGripReachSolver.solve`'s outputs).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkiGripReach {
    /// The contact point, always on the rigid pole sphere around `tip`.
    pub contact: Vec3,
    /// The pole tip, translated only for a released basket whose sphere
    /// could not meet the arm's.
    pub tip: Vec3,
    /// Whether both spheres were met exactly.
    pub exact: bool,
}

/// The closure between one V4 SkiErg arm and its rigid pole (web
/// `SkiGripReachSolver`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkiGripReachSolver {
    pole_length: f64,
    minimum_reach: f64,
}

impl SkiGripReachSolver {
    /// A solver for a pole of `pole_length` and an arm whose folded reach
    /// floor is `minimum_reach`.
    #[must_use]
    pub fn new(pole_length: f64, minimum_reach: f64) -> Self {
        Self {
            pole_length,
            minimum_reach,
        }
    }

    /// The fitted fist-channel offset's length (web `channelLength`).
    #[must_use]
    pub fn channel_length() -> f64 {
        length(HAND_FIST_CENTRE)
    }

    /// Keep the authored free-pole preference inside the visible arm envelope
    /// (web `clampPreferredContact`). The preference is the fist-channel
    /// centre, not the wrist bone, so the envelope keeps room for the oriented
    /// channel; the exact solve still enforces wrist reach.
    #[must_use]
    pub fn clamp_preferred_contact(
        &self,
        shoulder: Vec3,
        preferred: Vec3,
        structural_reach: f64,
    ) -> Vec3 {
        let maximum = Self::maximum_contact_reach(structural_reach);
        let delta = sub(preferred, shoulder);
        let desired = length(delta);
        if desired > maximum && desired > 1e-6 {
            add(shoulder, scale(delta, maximum / desired))
        } else {
            preferred
        }
    }

    /// The broad contact-point reach that seeds the oriented fixed point (web
    /// `maximumContactReach`).
    #[must_use]
    pub fn maximum_contact_reach(structural_reach: f64) -> f64 {
        SKI_GRIP_REACH_MARGIN.max(structural_reach + Self::channel_length() - SKI_GRIP_REACH_MARGIN)
    }

    /// Solve one oriented grip contact (web `solve`).
    ///
    /// `hand_world` is the hand's world orientation, which orients the
    /// mirrored fist-channel offset. The tip moves only when
    /// `allow_free_tip_correction` holds and its pole sphere cannot meet the
    /// arm sphere; the contact is always on the rigid pole sphere.
    #[must_use]
    pub fn solve(
        &self,
        shoulder: Vec3,
        preferred: Vec3,
        tip: Vec3,
        structural_reach: f64,
        side: f64,
        hand_world: Quat,
        allow_free_tip_correction: bool,
        extension_authority: f64,
    ) -> SkiGripReach {
        let offset = quat_rotate(
            hand_world,
            [
                side * HAND_FIST_CENTRE[0],
                HAND_FIST_CENTRE[1],
                HAND_FIST_CENTRE[2],
            ],
        );
        let origin = add(shoulder, offset);
        let authority = extension_authority.clamp(0.0, 1.0);
        let maximum = SKI_GRIP_REACH_MARGIN.max(
            structural_reach - SKI_GRIP_REACH_MARGIN
                + authority * SKI_POST_RELEASE_REACH_CONTINUATION,
        );
        // Raise the reach floor continuously toward a narrow extension
        // window: authority 0 and the limit agree exactly, and authority 1
        // keeps enough interval for one branch rather than a tangent.
        let extension_floor = self
            .minimum_reach
            .max(maximum - SKI_POST_RELEASE_REACH_WINDOW);
        let minimum = self.minimum_reach + (extension_floor - self.minimum_reach) * authority;
        let (contact, exact) =
            solve_rigid_contact3d(origin, preferred, tip, self.pole_length, minimum, maximum);
        if exact || !allow_free_tip_correction {
            return SkiGripReach {
                contact,
                tip,
                exact,
            };
        }

        let delta = sub(origin, tip);
        let centre_distance = length(delta);
        let maximum_centre_distance = self.pole_length + maximum;
        let minimum_centre_distance = (self.pole_length - maximum).abs();
        let mut corrected = tip;
        if centre_distance > maximum_centre_distance && centre_distance > 1e-6 {
            corrected = add(
                tip,
                scale(
                    delta,
                    (centre_distance - maximum_centre_distance) / centre_distance,
                ),
            );
        } else if centre_distance < minimum_centre_distance && centre_distance > 1e-6 {
            corrected = add(
                tip,
                scale(
                    delta,
                    -(minimum_centre_distance - centre_distance) / centre_distance,
                ),
            );
        }
        let (contact, exact) = solve_rigid_contact3d(
            origin,
            preferred,
            corrected,
            self.pole_length,
            minimum,
            maximum,
        );
        SkiGripReach {
            contact,
            tip: corrected,
            exact,
        }
    }
}

#[cfg(test)]
mod tests {
    //! Re-expressed from the web's `skiGripReach.test.ts` at the pinned
    //! commit (same geometry, same tolerances: `toBeCloseTo(x, 9)` is
    //! `|Δ| < 0.5e-9`).
    use super::*;

    const POLE_LENGTH: f64 = 1.37;
    const MINIMUM_REACH: f64 = 0.028;
    const STRUCTURAL_REACH: f64 = 0.765;
    const IDENTITY: Quat = [0.0, 0.0, 0.0, 1.0];

    fn wrist_world(contact: Vec3, side: f64, hand: Quat) -> Vec3 {
        sub(
            contact,
            quat_rotate(
                hand,
                [
                    side * HAND_FIST_CENTRE[0],
                    HAND_FIST_CENTRE[1],
                    HAND_FIST_CENTRE[2],
                ],
            ),
        )
    }

    #[test]
    fn moves_only_a_released_basket_enough_to_close_an_unreachable_grip() {
        let solver = SkiGripReachSolver::new(POLE_LENGTH, MINIMUM_REACH);
        let shoulder = [0.0, 1.1, 0.0];
        let preferred = [-0.35, 1.3, 0.5];
        let tip = [-0.45, 0.055, 2.4];
        let solved = solver.solve(
            shoulder,
            preferred,
            tip,
            STRUCTURAL_REACH,
            -1.0,
            IDENTITY,
            true,
            0.0,
        );
        assert!(solved.exact);
        assert!(length(sub(solved.tip, tip)) > 0.0);
        assert!((length(sub(solved.contact, solved.tip)) - POLE_LENGTH).abs() < 0.5e-9);
        assert!(
            length(sub(wrist_world(solved.contact, -1.0, IDENTITY), shoulder)) <= STRUCTURAL_REACH
        );
    }

    #[test]
    fn never_moves_a_planted_basket_when_the_same_geometry_is_unreachable() {
        let solver = SkiGripReachSolver::new(POLE_LENGTH, MINIMUM_REACH);
        let shoulder = [0.0, 1.1, 0.0];
        let preferred = [-0.35, 1.3, 0.5];
        let tip = [-0.45, 0.055, 2.4];
        let solved = solver.solve(
            shoulder,
            preferred,
            tip,
            STRUCTURAL_REACH,
            -1.0,
            IDENTITY,
            false,
            0.0,
        );
        assert!(!solved.exact);
        assert_eq!(solved.tip, tip);
        assert!((length(sub(solved.contact, solved.tip)) - POLE_LENGTH).abs() < 0.5e-9);
    }

    #[test]
    fn mirrors_the_fitted_channel_and_clamps_free_preferences_per_arm() {
        let solver = SkiGripReachSolver::new(POLE_LENGTH, MINIMUM_REACH);
        let shoulder_left = [-0.25, 1.0, 0.0];
        let shoulder_right = [0.25, 1.0, 0.0];
        let left =
            solver.clamp_preferred_contact(shoulder_left, [-1.4, 1.4, 0.2], STRUCTURAL_REACH);
        let right =
            solver.clamp_preferred_contact(shoulder_right, [1.4, 1.4, 0.2], STRUCTURAL_REACH);
        let expected =
            STRUCTURAL_REACH + SkiGripReachSolver::channel_length() - SKI_GRIP_REACH_MARGIN;
        assert!((length(sub(left, shoulder_left)) - expected).abs() < 0.5e-9);
        assert!((length(sub(right, shoulder_right)) - expected).abs() < 0.5e-9);
        assert!((left[0] + right[0]).abs() < 0.5e-9);
        assert!((left[1] - right[1]).abs() < 0.5e-9);
        assert!((left[2] - right[2]).abs() < 0.5e-9);
    }

    #[test]
    fn holds_maximum_extension_just_after_pole_off_then_returns_recovery_authority() {
        assert_eq!(ski_post_release_extension_authority(0.29), 0.0);
        assert_eq!(
            ski_post_release_extension_authority(SKI_POST_RELEASE_EXTENSION_CYCLE),
            1.0
        );
        assert_eq!(
            ski_post_release_extension_authority(SKI_POST_RELEASE_EXTENSION_END_CYCLE),
            0.0
        );
        assert!(ski_post_release_extension_authority(0.315) > 0.0);
        assert!(ski_post_release_extension_authority(0.39) > 0.0);
        assert_eq!(ski_post_release_extension_authority(0.6), 0.0);
        const {
            assert!(SKI_POST_RELEASE_REACH_WINDOW > SKI_GRIP_REACH_MARGIN);
            assert!(SKI_POST_RELEASE_REACH_WINDOW < 0.07);
        }
    }
}
