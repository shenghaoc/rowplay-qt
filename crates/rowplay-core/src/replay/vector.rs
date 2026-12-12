// SPDX-License-Identifier: GPL-3.0-or-later
//! Vector, quaternion and matrix operations for the replay geometry. `glam`
//! does the arithmetic (`DVec3`, `DVec4`, `DQuat`, `DMat4`, ADR 0007).
//!
//! The replay data model uses plain arrays: `[x, y, z]`, quaternions as
//! `[x, y, z, w]` and column-major matrices. Serde, QML and the fixtures use
//! these arrays directly. Thus these functions convert at the boundary. The
//! doc of each function gives its fallback for degenerate input.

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

/// Returns the unit vector along `vector`. If the length is zero or not
/// finite, returns `vector` unchanged.
#[must_use]
pub fn normalize(vector: Vec3) -> Vec3 {
    v3(vector).normalize_or(v3(vector)).to_array()
}

/// Interpolates from `from` to `to` by `factor`, in the monotonic form
/// `from + (to − from) · factor`.
#[must_use]
pub fn lerp(from: Vec3, to: Vec3, factor: f64) -> Vec3 {
    v3(from).lerp_monotonic(v3(to), factor).to_array()
}

/// Returns the rotation of `angle` radians about `axis`. The function
/// normalises `axis` first, as three.js `setFromAxisAngle` does.
#[must_use]
pub fn axis_angle(axis: Vec3, angle: f64) -> Quat {
    DQuat::from_axis_angle(v3(normalize(axis)), angle).to_array()
}

/// Hamilton product `left · right`.
#[must_use]
pub fn quat_mul(left: Quat, right: Quat) -> Quat {
    (q4(left) * q4(right)).to_array()
}

/// Returns the conjugate, which is the inverse of a unit quaternion.
#[must_use]
pub fn quat_conjugate(quaternion: Quat) -> Quat {
    q4(quaternion).conjugate().to_array()
}

/// Returns the inverse of a non-zero quaternion: the conjugate divided by
/// the squared norm. `DQuat::inverse` is correct only for a unit quaternion.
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

/// Returns `vector` rotated by the unit quaternion `quaternion`.
#[must_use]
pub fn quat_rotate(quaternion: Quat, vector: Vec3) -> Vec3 {
    (q4(quaternion) * v3(vector)).to_array()
}

/// Returns the unit quaternion along `quaternion`. If the norm is zero,
/// returns `quaternion` unchanged.
#[must_use]
pub fn quat_normalize(quaternion: Quat) -> Quat {
    let quaternion = DVec4::from_array(quaternion);
    let norm = quaternion.length();
    if norm == 0.0 {
        return quaternion.to_array();
    }
    (quaternion / norm).to_array()
}

/// Returns the unit quaternion along `quaternion`. If the norm is not
/// finite or is less than `minimum_norm`, returns the identity.
#[must_use]
pub fn quat_normalize_or_identity(quaternion: Quat, minimum_norm: f64) -> Quat {
    let quaternion = DVec4::from_array(quaternion);
    let norm = quaternion.length();
    if !norm.is_finite() || norm < minimum_norm {
        return DQuat::IDENTITY.to_array();
    }
    (quaternion / norm).to_array()
}

/// Returns the rotation that turns the world axes onto the orthonormal
/// right-handed axes `x`, `y` and `z`.
#[must_use]
pub fn quat_from_axes(x: Vec3, y: Vec3, z: Vec3) -> Quat {
    DQuat::from_rotation_axes(v3(x), v3(y), v3(z)).to_array()
}

/// Interpolates on the shorter arc from the unit quaternion `from` to the
/// unit quaternion `to` by `factor`. The result is normalised again.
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
