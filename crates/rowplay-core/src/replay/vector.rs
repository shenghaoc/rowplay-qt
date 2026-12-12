// SPDX-License-Identifier: GPL-3.0-or-later
//! The quaternion functions of the replay geometry that `glam` does not
//! give. The replay maths uses `glam`'s own types (`DVec3`, `DQuat`,
//! `DMat4`, ADR 0007), with its `serde` feature: a vector serialises as
//! `[x, y, z]` and a quaternion as `[x, y, z, w]`.
//!
//! The doc of each function gives its fallback for degenerate input.

use glam::{DQuat, DVec4};

/// Returns the inverse of a non-zero quaternion: the conjugate divided by
/// the squared norm. `DQuat::inverse` is correct only for a unit quaternion.
#[must_use]
pub(crate) fn quat_inverse(quaternion: DQuat) -> DQuat {
    DQuat::from_vec4(DVec4::from(quaternion.conjugate()) / quaternion.length_squared())
}

/// Returns the unit quaternion along `quaternion`. If the norm is zero,
/// returns `quaternion` unchanged.
#[must_use]
pub(crate) fn quat_normalize(quaternion: DQuat) -> DQuat {
    let norm = quaternion.length();
    if norm == 0.0 {
        return quaternion;
    }
    DQuat::from_vec4(DVec4::from(quaternion) / norm)
}

/// Returns the unit quaternion along `quaternion`. If the norm is not
/// finite or is less than `minimum_norm`, returns the identity.
#[must_use]
pub fn quat_normalize_or_identity(quaternion: DQuat, minimum_norm: f64) -> DQuat {
    let norm = quaternion.length();
    if !norm.is_finite() || norm < minimum_norm {
        return DQuat::IDENTITY;
    }
    DQuat::from_vec4(DVec4::from(quaternion) / norm)
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::*;

    #[test]
    fn degenerate_input_keeps_its_fallbacks() {
        assert_eq!(DVec3::ZERO.normalize_or_zero(), DVec3::ZERO);
        assert_eq!(
            quat_normalize_or_identity(DQuat::from_xyzw(0.0, 0.0, 1e-13, 0.0), 1e-12),
            DQuat::IDENTITY
        );
        assert_eq!(
            quat_normalize_or_identity(DQuat::from_xyzw(f64::NAN, 0.0, 0.0, 1.0), 1e-12),
            DQuat::IDENTITY
        );
    }

    #[test]
    fn the_inverse_holds_for_a_non_unit_quaternion() {
        let quaternion = DQuat::from_xyzw(0.0, 0.0, 2.0, 2.0);
        let product = quaternion * quat_inverse(quaternion);
        assert!(product.abs_diff_eq(DQuat::IDENTITY, 1e-15));
    }
}
