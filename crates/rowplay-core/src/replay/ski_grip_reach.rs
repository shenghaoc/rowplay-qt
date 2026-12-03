// SPDX-License-Identifier: GPL-3.0-or-later
//! The SkiErg grip-reach closure between one V4 arm and its rigid pole (web
//! `skiGripReach.ts`).
//!
//! The sport rig authors a contact point (the fitted fist-channel centre),
//! while the V4 chain reaches with a wrist bone plus an oriented
//! fist-channel offset. Treating that offset as a scalar "extra arm length"
//! is only valid when it points along the shoulder→contact ray; through
//! recovery it does not, which is the web's recorded 135 mm one-sided grip
//! gap. [`SkiGripReachSolver::solve`] converts the channel offset into world
//! space, shifts the arm's reach sphere to the matching origin and
//! intersects it with the rigid pole sphere; a released basket that leaves
//! the two spheres disjoint is moved by the minimum distance that makes them
//! touch, and a planted one never moves.
//!
//! The web runs this inside `placePoleArms` once the posed V4 shoulders are
//! known (`refineV4Targets`), as a short fixed point whose every pass also
//! re-establishes the rigid pole and the wrist frame; the viewmodel's pose
//! pass (`rowplay_viewmodel::replay::pose`) owns that loop. The unit tests
//! below re-express the web `skiGripReach.test.ts` suite.

use crate::replay::hand_grip::{HAND_FIST_CENTRE, Quat, Vec3, length, quat_rotate};
use crate::replay::motion_graph::{SKI_POLE_FLIGHT_APEX_CYCLE, SKI_POLE_OFF_CYCLE};
use crate::replay::two_bone::{add, scale, solve_rigid_contact3d, sub};

/// Solver margin retained at the straight-arm boundary (metres).
pub const SKI_GRIP_REACH_MARGIN_M: f64 = 0.002;
/// Maximum arm extension is held briefly after the 0.29 pole-off landmark.
pub const SKI_POST_RELEASE_EXTENSION_CYCLE: f64 = 0.34;
/// The reach floor is fully released when the free-pole flight reaches its
/// apex.
pub const SKI_POST_RELEASE_EXTENSION_END_CYCLE: f64 = SKI_POLE_FLIGHT_APEX_CYCLE;
/// Keeps the post-release peak fractionally ahead of pole-off: a 0.1 mm
/// continuation inside the solver's 2 mm straight-arm margin, so fixed-point
/// rounding cannot read as an elbow re-bend.
const SKI_POST_RELEASE_REACH_CONTINUATION_M: f64 = 0.0001;
/// Small reachable interval retained at peak extension. Collapsing minimum
/// and maximum reach to one tangent sphere leaves two neighbouring pole/arm
/// branches numerically indistinguishable (the web's measured 0.138 m grip
/// jump); 60 mm still biases a visibly extended arm while keeping a unique
/// continuous solution around the preferred contact.
pub const SKI_POST_RELEASE_REACH_WINDOW_M: f64 = 0.06;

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

/// The C² window that keeps the arm from re-bending as the basket leaves the
/// snow, then hands authority back to the authored recovery arc (web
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

/// The length of the fitted fist-channel offset (web `channelLength`).
#[must_use]
pub fn ski_grip_channel_length() -> f64 {
    length(HAND_FIST_CENTRE)
}

/// One arm's closure against its rigid pole (web `SkiGripReachSolver`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkiGripReachSolver {
    /// The rigid pole's length (grip to snow tip).
    pub pole_length: f64,
    /// The arm's folded-chain floor the closure keeps out of.
    pub minimum_reach: f64,
}

impl SkiGripReachSolver {
    /// Keep the authored free-pole preference inside the visible arm envelope
    /// (web `clampPreferredContact`). The preference is the fist-channel
    /// centre, not the wrist bone, so room for the oriented channel is
    /// preserved; [`Self::solve`] enforces the exact wrist reach.
    #[must_use]
    pub fn clamp_preferred_contact(
        &self,
        shoulder: Vec3,
        preferred: Vec3,
        structural_reach: f64,
    ) -> Vec3 {
        let maximum = self.maximum_contact_reach(structural_reach);
        let delta = sub(preferred, shoulder);
        let desired = length(delta);
        if desired > maximum && desired > 1e-6 {
            add(shoulder, scale(delta, maximum / desired))
        } else {
            preferred
        }
    }

    /// Broad contact-point reach used only to seed the oriented fixed point
    /// (web `maximumContactReach`).
    #[must_use]
    pub fn maximum_contact_reach(&self, structural_reach: f64) -> f64 {
        SKI_GRIP_REACH_MARGIN_M
            .max(structural_reach + ski_grip_channel_length() - SKI_GRIP_REACH_MARGIN_M)
    }

    /// Solve one oriented grip contact (web `solve`).
    ///
    /// `hand_world` is the hand's world orientation (the web's parent world
    /// quaternion times the hand's local one), which carries the fist-channel
    /// offset into world space. `tip` moves only when
    /// `allow_free_tip_correction` is set and its pole sphere cannot meet the
    /// arm sphere. Returns the contact — always a finite point on the rigid
    /// pole sphere — and whether the two constraints intersect.
    #[must_use]
    pub fn solve(
        &self,
        shoulder: Vec3,
        preferred: Vec3,
        tip: &mut Vec3,
        structural_reach: f64,
        side: f64,
        hand_world: Quat,
        allow_free_tip_correction: bool,
        extension_authority: f64,
    ) -> (Vec3, bool) {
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
        let maximum = SKI_GRIP_REACH_MARGIN_M.max(
            structural_reach - SKI_GRIP_REACH_MARGIN_M
                + authority * SKI_POST_RELEASE_REACH_CONTINUATION_M,
        );
        // Raise the reach floor continuously toward a narrow extension
        // window: authority 0 and its limit agree exactly, and authority 1
        // keeps enough interval for the rigid-contact solve to follow one
        // branch rather than bifurcate at a tangent intersection.
        let floor = self
            .minimum_reach
            .max(maximum - SKI_POST_RELEASE_REACH_WINDOW_M);
        let minimum = self.minimum_reach + (floor - self.minimum_reach) * authority;
        let (point, exact) =
            solve_rigid_contact3d(origin, preferred, *tip, self.pole_length, minimum, maximum);
        if exact || !allow_free_tip_correction {
            return (point, exact);
        }

        let delta = sub(origin, *tip);
        let centre_distance = length(delta);
        let maximum_centre = self.pole_length + maximum;
        let minimum_centre = (self.pole_length - maximum).abs();
        if centre_distance > maximum_centre && centre_distance > 1e-6 {
            *tip = add(
                *tip,
                scale(delta, (centre_distance - maximum_centre) / centre_distance),
            );
        } else if centre_distance < minimum_centre && centre_distance > 1e-6 {
            *tip = add(
                *tip,
                scale(delta, -(minimum_centre - centre_distance) / centre_distance),
            );
        }
        solve_rigid_contact3d(origin, preferred, *tip, self.pole_length, minimum, maximum)
    }
}

#[cfg(test)]
mod tests {
    //! Re-expressed from the web `skiGripReach.test.ts` (same inputs, same
    //! assertions; the web's `toBeCloseTo(x, 9)` is `|a − b| < 5e-10`).
    use super::*;

    const POLE_LENGTH: f64 = 1.37;
    const MINIMUM_REACH: f64 = 0.028;
    const STRUCTURAL_REACH: f64 = 0.765;
    const IDENTITY: Quat = [0.0, 0.0, 0.0, 1.0];
    const CLOSE: f64 = 5e-10;

    fn solver() -> SkiGripReachSolver {
        SkiGripReachSolver {
            pole_length: POLE_LENGTH,
            minimum_reach: MINIMUM_REACH,
        }
    }

    fn wrist_world(contact: Vec3, side: f64) -> Vec3 {
        sub(
            contact,
            [
                side * HAND_FIST_CENTRE[0],
                HAND_FIST_CENTRE[1],
                HAND_FIST_CENTRE[2],
            ],
        )
    }

    #[test]
    fn moves_only_a_released_basket_enough_to_close_an_unreachable_grip() {
        let shoulder = [0.0, 1.1, 0.0];
        let preferred = [-0.35, 1.3, 0.5];
        let original = [-0.45, 0.055, 2.4];
        let mut tip = original;
        let (solved, exact) = solver().solve(
            shoulder,
            preferred,
            &mut tip,
            STRUCTURAL_REACH,
            -1.0,
            IDENTITY,
            true,
            0.0,
        );
        assert!(exact);
        assert!(length(sub(tip, original)) > 0.0);
        assert!((length(sub(solved, tip)) - POLE_LENGTH).abs() < CLOSE);
        assert!(length(sub(wrist_world(solved, -1.0), shoulder)) <= STRUCTURAL_REACH);
    }

    #[test]
    fn never_moves_a_planted_basket_when_the_same_geometry_is_unreachable() {
        let shoulder = [0.0, 1.1, 0.0];
        let preferred = [-0.35, 1.3, 0.5];
        let original = [-0.45, 0.055, 2.4];
        let mut tip = original;
        let (solved, exact) = solver().solve(
            shoulder,
            preferred,
            &mut tip,
            STRUCTURAL_REACH,
            -1.0,
            IDENTITY,
            false,
            0.0,
        );
        assert!(!exact);
        assert_eq!(tip, original);
        assert!((length(sub(solved, tip)) - POLE_LENGTH).abs() < CLOSE);
    }

    #[test]
    fn mirrors_the_fitted_channel_and_clamps_free_preferences_per_arm() {
        let solver = solver();
        let shoulder_left = [-0.25, 1.0, 0.0];
        let shoulder_right = [0.25, 1.0, 0.0];
        let left =
            solver.clamp_preferred_contact(shoulder_left, [-1.4, 1.4, 0.2], STRUCTURAL_REACH);
        let right =
            solver.clamp_preferred_contact(shoulder_right, [1.4, 1.4, 0.2], STRUCTURAL_REACH);
        let expected = STRUCTURAL_REACH + ski_grip_channel_length() - SKI_GRIP_REACH_MARGIN_M;
        assert!((length(sub(left, shoulder_left)) - expected).abs() < CLOSE);
        assert!((length(sub(right, shoulder_right)) - expected).abs() < CLOSE);
        assert!((left[0] + right[0]).abs() < CLOSE);
        assert!((left[1] - right[1]).abs() < CLOSE);
        assert!((left[2] - right[2]).abs() < CLOSE);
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
            assert!(SKI_POST_RELEASE_REACH_WINDOW_M > SKI_GRIP_REACH_MARGIN_M);
            assert!(SKI_POST_RELEASE_REACH_WINDOW_M < 0.07);
        }
    }
}
