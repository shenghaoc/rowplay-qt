// SPDX-License-Identifier: GPL-3.0-or-later
//! Vector, quaternion and matrix operations for the replay's geometry,
//! computed by `glam` (`DVec3`, `DVec4`, `DQuat`, `DMat4`; ADR 0007).
//!
//! The replay's data model keeps plain arrays (`[x, y, z]`, quaternions as
//! `[x, y, z, w]`, matrices column-major), because they cross into serde,
//! QML and the fixtures as they are. These functions convert at the edge and
//! leave the arithmetic to `glam`. The only rules of ours are the fallbacks
//! for degenerate input, each stated on its function.

use glam::{DMat4, DQuat, DVec3, DVec4};

/// A point or direction.
pub type Vec3 = [f64; 3];
/// A rotation quaternion, `[x, y, z, w]`.
pub type Quat = [f64; 4];

fn v3(vector: Vec3) -> DVec3 {
    DVec3::from_array(vector)
}

fn q4(quaternion: Quat) -> DQuat {
    DQuat::from_array(quaternion)
}

/// `left + right`.
#[must_use]
pub fn add(left: Vec3, right: Vec3) -> Vec3 {
    (v3(left) + v3(right)).to_array()
}

/// `left − right`.
#[must_use]
pub fn sub(left: Vec3, right: Vec3) -> Vec3 {
    (v3(left) - v3(right)).to_array()
}

/// `vector · factor`.
#[must_use]
pub fn scale(vector: Vec3, factor: f64) -> Vec3 {
    (v3(vector) * factor).to_array()
}

/// `base + direction · factor`.
#[must_use]
pub fn add_scaled(base: Vec3, direction: Vec3, factor: f64) -> Vec3 {
    (v3(base) + v3(direction) * factor).to_array()
}

/// Dot product.
#[must_use]
pub fn dot(left: Vec3, right: Vec3) -> f64 {
    v3(left).dot(v3(right))
}

/// Cross product.
#[must_use]
pub fn cross(left: Vec3, right: Vec3) -> Vec3 {
    v3(left).cross(v3(right)).to_array()
}

/// Euclidean length.
#[must_use]
pub fn length(vector: Vec3) -> f64 {
    v3(vector).length()
}

/// Euclidean distance between two points.
#[must_use]
pub fn distance(left: Vec3, right: Vec3) -> f64 {
    v3(left).distance(v3(right))
}

/// The unit vector along `vector`; a zero (or non-finite-length) vector is
/// returned unchanged.
#[must_use]
pub fn normalize(vector: Vec3) -> Vec3 {
    v3(vector).normalize_or(v3(vector)).to_array()
}

/// `from` toward `to` by `factor`, in the monotonic form
/// `from + (to − from) · factor`.
#[must_use]
pub fn lerp(from: Vec3, to: Vec3, factor: f64) -> Vec3 {
    v3(from).lerp_monotonic(v3(to), factor).to_array()
}

/// Rotation of `angle` radians about `axis`, which is normalised first
/// (three.js `setFromAxisAngle` does the same).
#[must_use]
pub fn axis_angle(axis: Vec3, angle: f64) -> Quat {
    DQuat::from_axis_angle(v3(normalize(axis)), angle).to_array()
}

/// Hamilton product `left · right`.
#[must_use]
pub fn quat_mul(left: Quat, right: Quat) -> Quat {
    (q4(left) * q4(right)).to_array()
}

/// Conjugate (the inverse of a unit quaternion).
#[must_use]
pub fn quat_conjugate(quaternion: Quat) -> Quat {
    q4(quaternion).conjugate().to_array()
}

/// Inverse of any non-zero quaternion: the conjugate over the squared norm.
/// (`DQuat::inverse` assumes a unit quaternion.)
#[must_use]
pub fn quat_inverse(quaternion: Quat) -> Quat {
    let quaternion = q4(quaternion);
    (DVec4::from(quaternion.conjugate()) / quaternion.length_squared()).to_array()
}

/// `quaternion · factor`, component-wise.
#[must_use]
pub fn quat_scale(quaternion: Quat, factor: f64) -> Quat {
    (DVec4::from_array(quaternion) * factor).to_array()
}

/// Four-component dot product.
#[must_use]
pub fn quat_dot(left: Quat, right: Quat) -> f64 {
    q4(left).dot(q4(right))
}

/// `vector` rotated by the unit quaternion `quaternion`.
#[must_use]
pub fn quat_rotate(quaternion: Quat, vector: Vec3) -> Vec3 {
    (q4(quaternion) * v3(vector)).to_array()
}

/// The unit quaternion along `quaternion`; a zero quaternion is returned
/// unchanged.
#[must_use]
pub fn quat_normalize(quaternion: Quat) -> Quat {
    let quaternion = DVec4::from_array(quaternion);
    let norm = quaternion.length();
    if norm == 0.0 {
        return quaternion.to_array();
    }
    (quaternion / norm).to_array()
}

/// The unit quaternion along `quaternion`, or the identity when its norm is
/// not finite or under `minimum_norm`.
#[must_use]
pub fn quat_normalize_or_identity(quaternion: Quat, minimum_norm: f64) -> Quat {
    let quaternion = DVec4::from_array(quaternion);
    let norm = quaternion.length();
    if !norm.is_finite() || norm < minimum_norm {
        return DQuat::IDENTITY.to_array();
    }
    (quaternion / norm).to_array()
}

/// The rotation taking the world axes onto the orthonormal right-handed
/// axes `x`, `y`, `z`.
#[must_use]
pub fn quat_from_axes(x: Vec3, y: Vec3, z: Vec3) -> Quat {
    DQuat::from_rotation_axes(v3(x), v3(y), v3(z)).to_array()
}

/// Spherical interpolation from `from` to `to` by `factor` on the shorter
/// arc, renormalised (both inputs are unit quaternions).
#[must_use]
pub fn quat_slerp(from: Quat, to: Quat, factor: f64) -> Quat {
    q4(from).slerp(q4(to), factor).normalize().to_array()
}

/// Column-major matrix product `left · right`.
#[must_use]
pub fn mat4_mul(left: &[f64; 16], right: &[f64; 16]) -> [f64; 16] {
    (DMat4::from_cols_array(left) * DMat4::from_cols_array(right)).to_cols_array()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn degenerate_input_keeps_its_fallbacks() {
        assert_eq!(normalize([0.0; 3]), [0.0; 3]);
        assert_eq!(
            quat_normalize_or_identity([0.0, 0.0, 1e-13, 0.0], 1e-12),
            [0.0, 0.0, 0.0, 1.0]
        );
        assert_eq!(
            quat_normalize_or_identity([f64::NAN, 0.0, 0.0, 1.0], 1e-12),
            [0.0, 0.0, 0.0, 1.0]
        );
    }

    #[test]
    fn the_inverse_holds_for_a_non_unit_quaternion() {
        let quaternion = [0.0, 0.0, 2.0, 2.0];
        let product = quat_mul(quaternion, quat_inverse(quaternion));
        for (got, want) in product.iter().zip([0.0, 0.0, 0.0, 1.0]) {
            assert!((got - want).abs() < 1e-15);
        }
    }
}
