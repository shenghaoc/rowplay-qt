// SPDX-License-Identifier: GPL-3.0-or-later
//! The equipment motion and placement for the scene.
//!
//! This module gives the rotations of the oar rigs, ski poles, cranks and
//! wheels for each frame as quaternions, and the static instance placements
//! of the repeated templates. The input angles are in radians. QML composes
//! one rotation only: the roll of the blade about its shaft.

use std::f64::consts::PI;

use glam::{DQuat, DVec3};
use rowplay_core::replay::rig_pose::RowerRigPose;
use rowplay_core::replay::vector::quat_normalize_or_identity;
use serde_json::{Value, json};

use super::anchors::{OARLOCK_PIVOT, SKI_ANCHOR};
use super::frame;
use super::pose::geometry::{BIKE_AXLE_Y, BIKE_BB_Z, BIKE_HEAD_TOP_Y, BIKE_HEAD_TOP_Z};

/// Returns the seat position: the carriage attachment plus the offset of the
/// moving rower group.
#[must_use]
pub fn rower_seat_position(rig: &RowerRigPose) -> DVec3 {
    super::anchors::ROW_SEAT_CARRIAGE + DVec3::new(0.0, rig.seat_y, rig.seat_z)
}

/// The position of the blade leaf in the oar frame, whose origin is the
/// oarlock (m). The value is that of a real rig.
pub const BLADE_OFFSET: DVec3 = rowplay_core::replay::row_equipment::BLADE_OFFSET;

/// The scales of the blade leaves, `[left, right]`. The left leaf is the
/// authored right blade with a reflection in its own z, because a hatchet
/// blade has a handedness.
pub(crate) const BLADE_LEAF_SCALES: [DVec3; 2] =
    [DVec3::new(1.0, 1.0, -1.0), DVec3::new(1.0, 1.0, 1.0)];

/// The sign of the blade roll on each leaf, `[left, right]`.
///
/// The authored blade is flat, with its concave drive face on +y and its
/// long edge on +z (`tools/blender/shell.py`). The left oar rig ends in a π
/// turn about y ([`oar_rotations`]), which reverses a roll about x. Thus the
/// left leaf has the opposite sign. `replay-rig-phase-parity.json` pins this.
pub(crate) const BLADE_ROLL_SIGNS: [f64; 2] = [-1.0, 1.0];

const BIKE_HEAD_ANGLE: f64 = 73.0 * PI / 180.0;
/// Fork rake and chainstay (m).
const BIKE_FORK_RAKE: f64 = 0.05;
const BIKE_CHAINSTAY: f64 = 0.41;

/// Returns the z of the front axle on the bike frame.
#[must_use]
pub(crate) fn bike_front_axle_z() -> f64 {
    BIKE_HEAD_TOP_Z + (BIKE_HEAD_TOP_Y - BIKE_AXLE_Y) / BIKE_HEAD_ANGLE.tan() + BIKE_FORK_RAKE
}

/// Returns the z of the rear axle on the bike frame.
#[must_use]
pub(crate) fn bike_rear_axle_z() -> f64 {
    BIKE_BB_Z - BIKE_CHAINSTAY
}

/// Returns the rotation about a unit axis (`DQuat::from_axis_angle`), or the
/// identity for an angle that is not finite.
#[must_use]
pub fn axis_angle(axis: DVec3, angle: f64) -> DQuat {
    if angle.is_finite() {
        DQuat::from_axis_angle(axis, angle)
    } else {
        DQuat::IDENTITY
    }
}

/// Returns the quaternion product `a · b`, which applies `b` and then `a`.
#[must_use]
pub fn quat_mul(a: DQuat, b: DQuat) -> DQuat {
    quat_normalize_or_identity(a * b)
}

/// Returns the blade position: `oarlock + oarQuat × BLADE_OFFSET`.
#[must_use]
pub(crate) fn blade_position(oarlock: DVec3, oar_quat: DQuat) -> DVec3 {
    oarlock + (oar_quat * BLADE_OFFSET)
}

/// Returns the oar-rig instance rotations `[left, right]` for a sweep and a
/// feather.
///
/// The quaternion is `qy(yaw) ⊗ qz(roll)`, as a three.js XYZ Euler. Do not
/// compose `qz ⊗ qy`: that order multiplies the lift of the grip by
/// `cos(yaw)`.
///
/// The authored template is the right oar. The left instance applies a π
/// mirror first.
#[must_use]
pub fn oar_rotations(sweep: f64, feather: f64) -> [DQuat; 2] {
    oar_rotations_from_yaws([-sweep, sweep], feather)
}

/// Returns the oar-rig instance rotations for a solved yaw on each side and
/// a common feather, as [`oar_rotations`]. `yaws` is `[left, right]` with
/// the signs applied.
#[must_use]
pub fn oar_rotations_from_yaws(yaws: [f64; 2], feather: f64) -> [DQuat; 2] {
    let side = |sign: f64, yaw_angle: f64| -> DQuat {
        let yaw = axis_angle(DVec3::Y, yaw_angle);
        let roll = axis_angle(DVec3::Z, -feather * sign);
        let mirror = if sign < 0.0 {
            axis_angle(DVec3::Y, PI)
        } else {
            DQuat::IDENTITY
        };
        quat_mul(quat_mul(yaw, roll), mirror)
    };
    [side(-1.0, yaws[0]), side(1.0, yaws[1])]
}

/// Returns the roll of the blade about the shaft in degrees. The blade is
/// square in the drive and flat in the recovery.
#[must_use]
pub(crate) fn blade_roll_degrees(blade_feather: f64) -> f64 {
    let feather = if blade_feather.is_finite() {
        blade_feather.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (1.0 - feather) * 90.0
}

/// Writes the RowErg equipment block of a live frame or a ghost frame.
///
/// `oar_yaw` is the solved `[left, right]` yaw from the pose pass. If it is
/// `None` (reduced motion or no clip), the function uses the sweep of the
/// rig. The blade leaves get the oar-rig quaternion, and QML adds the roll.
pub fn write_rower_frame(f: &mut [f32], rower: &RowerRigPose, oar_yaw: Option<[f64; 2]>) {
    f[frame::EQ_SEAT_Z] = rower.seat_z as f32;
    write_frame_vec3(f, frame::EQ_SEAT_POSITION, rower_seat_position(rower));
    let [left, right] = match oar_yaw {
        Some(yaws) => oar_rotations_from_yaws(yaws, rower.oar_feather),
        None => oar_rotations(rower.oar_sweep, rower.oar_feather),
    };
    write_frame_quat(f, frame::EQ_OAR_LEFT, left);
    write_frame_quat(f, frame::EQ_OAR_RIGHT, right);
    f[frame::EQ_BLADE_ROLL_DEG] = blade_roll_degrees(rower.blade_feather) as f32;
    for (at, side, oar) in [
        (frame::EQ_BLADE_LEFT, -1.0, left),
        (frame::EQ_BLADE_RIGHT, 1.0, right),
    ] {
        let oarlock = DVec3::new(
            side * f64::from(OARLOCK_PIVOT[0]),
            f64::from(OARLOCK_PIVOT[1]),
            f64::from(OARLOCK_PIVOT[2]),
        );
        write_frame_vec3(f, at, blade_position(oarlock, oar));
        write_frame_quat(f, at + 3, oar);
    }
}

fn write_frame_quat(f: &mut [f32], at: usize, q: DQuat) {
    f[at..at + 4].copy_from_slice(&q.as_quat().to_array());
}

fn write_frame_vec3(f: &mut [f32], at: usize, v: DVec3) {
    f[at..at + 3].copy_from_slice(&v.as_vec3().to_array());
}

/// Returns the rotation of a pole from its authored shaft axis `(0, −1, 0)`
/// to the solved shaft direction.
#[must_use]
pub fn pole_rotation(direction: DVec3) -> DQuat {
    DQuat::from_rotation_arc(DVec3::NEG_Y, direction.normalize_or(DVec3::NEG_Y))
}

/// Returns the orientation of the shaft and the grip in rig space. The -Y
/// frame of [`pole_rotation`] is the logical wrist frame.
#[must_use]
pub fn pole_visual_rotation(direction: DVec3, torso_lean: f64) -> DQuat {
    let upper = axis_angle(DVec3::X, torso_lean);
    let local = axis_angle(DVec3::X, -torso_lean) * direction;
    quat_mul(
        upper,
        DQuat::from_rotation_arc(DVec3::Z, local.normalize_or(DVec3::Z)),
    )
}

/// Returns the crank rotation about local X.
#[must_use]
pub fn crank_rotation(angle: f64) -> DQuat {
    axis_angle(DVec3::X, angle)
}

/// Returns the wheel rotation about local X.
#[must_use]
pub fn wheel_rotation(angle: f64) -> DQuat {
    axis_angle(DVec3::X, angle)
}

/// Returns the yaw of the rig root about Y as a quaternion.
#[must_use]
pub fn yaw_rotation(yaw: f64) -> DQuat {
    axis_angle(DVec3::Y, yaw)
}

/// Returns the roll of the rig group about its local Z as a quaternion.
#[must_use]
pub fn roll_rotation(roll: f64) -> DQuat {
    axis_angle(DVec3::Z, roll)
}

/// Returns the static equipment layout for QML (`Replay.equipmentLayout`).
#[must_use]
pub fn layout_json() -> Value {
    json!({
        "oarInstances": [
            [-OARLOCK_PIVOT[0], OARLOCK_PIVOT[1], OARLOCK_PIVOT[2]],
            [OARLOCK_PIVOT[0], OARLOCK_PIVOT[1], OARLOCK_PIVOT[2]],
        ],
        "bladeOffset": BLADE_OFFSET,
        "bladeLeafScales": BLADE_LEAF_SCALES,
        "bladeRollSigns": BLADE_ROLL_SIGNS,
        "skiInstances": [
            [-SKI_ANCHOR[0], SKI_ANCHOR[1], SKI_ANCHOR[2]],
            [SKI_ANCHOR[0], SKI_ANCHOR[1], SKI_ANCHOR[2]],
        ],
        "wheelInstances": [
            [0.0, BIKE_AXLE_Y, bike_front_axle_z()],
            [0.0, BIKE_AXLE_Y, bike_rear_axle_z()],
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_right_oar_sweeps_and_feathers_and_the_left_mirrors() {
        let [left, right] = oar_rotations(0.0, 0.0);
        assert_eq!(right, DQuat::IDENTITY);
        // The left instance turns the oar from +x outboard to −x.
        let tip = left * DVec3::new(1.72, 0.0, 0.0);
        assert!(
            (tip[0] + 1.72).abs() < 1e-9 && tip[2].abs() < 1e-9,
            "{tip:?}"
        );
        let [_, swept] = oar_rotations(0.5, 0.0);
        let swept_tip = swept * DVec3::X;
        // A positive sweep about +Y moves the +x tip to −z.
        assert!(
            (swept_tip[0] - 0.5_f64.cos()).abs() < 1e-9
                && (swept_tip[2] + 0.5_f64.sin()).abs() < 1e-9
        );
        let [left_swept, _] = oar_rotations(0.5, 0.0);
        let left_tip = left_swept * DVec3::X;
        // The outboard tip of the left oar, at −x, also moves to −z.
        assert!(
            (left_tip[0] + 0.5_f64.cos()).abs() < 1e-9
                && (left_tip[2] + 0.5_f64.sin()).abs() < 1e-9,
            "{left_tip:?}"
        );
        let [_, feathered] = oar_rotations(0.0, 0.2);
        let grip = feathered * DVec3::new(-0.83, 0.0, 0.0);
        assert!(
            grip[1] > 0.0,
            "a positive feather lifts the inboard grip: {grip:?}"
        );
    }

    /// A local X vector of the oar goes to
    /// `(cos(roll)·cos(yaw), sin(roll), −cos(roll)·sin(yaw))`, the three.js
    /// Euler-XYZ law. Only a test of the product finds the wrong order.
    #[test]
    fn a_swept_and_feathered_oar_follows_the_web_euler_xyz_composition() {
        let [_, right] = oar_rotations(1.2, 0.28);
        let tip = right * DVec3::X;
        let (yaw, roll) = (1.2f64, -0.28f64);
        assert!(
            (tip[0] - roll.cos() * yaw.cos()).abs() < 1e-12
                && (tip[1] - roll.sin()).abs() < 1e-12
                && (tip[2] + roll.cos() * yaw.sin()).abs() < 1e-12,
            "right oar local +X must land at (cos·cos, sin, −cos·sin): {tip:?}"
        );
        // The wrong order (`qz ⊗ qy`) gives a lift of `cos(yaw)·sin(roll)`.
        let wrong_lift = yaw.cos() * roll.sin();
        assert!(
            (tip[1] - wrong_lift).abs() > 1e-3,
            "the assertion must distinguish the composition orders"
        );
        // The left instance has the π mirror: each component gets the factor
        // −1.
        let [left, _] = oar_rotations(1.2, 0.28);
        let left_tip = left * DVec3::X;
        let (left_yaw, left_roll) = (-1.2f64, 0.28f64);
        assert!(
            (left_tip[0] + left_roll.cos() * left_yaw.cos()).abs() < 1e-12
                && (left_tip[1] + left_roll.sin()).abs() < 1e-12
                && (left_tip[2] - left_roll.cos() * left_yaw.sin()).abs() < 1e-12,
            "left oar template +X must follow the mirrored law: {left_tip:?}"
        );
    }

    #[test]
    fn blade_roll_squares_in_the_drive() {
        assert_eq!(blade_roll_degrees(0.0), 90.0);
        assert_eq!(blade_roll_degrees(1.0), 0.0);
        assert_eq!(blade_roll_degrees(0.5), 45.0);
        assert_eq!(blade_roll_degrees(f64::NAN), 90.0);
    }

    #[test]
    fn poles_cranks_and_wheels_turn_about_their_axes() {
        let pole = pole_rotation(DVec3::NEG_Y);
        assert_eq!(pole, DQuat::IDENTITY);
        let tilted = pole_rotation(DVec3::new(0.0, -0.8, 0.6));
        let down = tilted * DVec3::NEG_Y;
        assert!(
            (down[1] + 0.8).abs() < 1e-9 && (down[2] - 0.6).abs() < 1e-9,
            "{down:?}"
        );
        let crank = crank_rotation(std::f64::consts::FRAC_PI_2);
        let pedal = crank * DVec3::new(0.0, 0.1725, 0.0);
        assert!(
            pedal[1].abs() < 1e-9 && (pedal[2] - 0.1725).abs() < 1e-9,
            "{pedal:?}"
        );
        assert_eq!(wheel_rotation(0.0), DQuat::IDENTITY);
        let flipped = pole_rotation(DVec3::Y);
        let v = flipped * DVec3::NEG_Y;
        assert!((v[1] - 1.0).abs() < 1e-9);
        assert_eq!(pole_rotation(DVec3::ZERO), DQuat::IDENTITY);
    }

    #[test]
    fn the_layout_places_the_repeated_templates_from_the_readme_and_bike_rig() {
        let layout = layout_json();
        let near = |value: &Value, expected: [f64; 3]| {
            let got: Vec<f64> = value
                .as_array()
                .expect("triple")
                .iter()
                .map(|v| v.as_f64().expect("number"))
                .collect();
            got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-6)
        };
        assert!(near(&layout["oarInstances"][1], [0.80, 0.3511, 0.28]));
        assert!(near(&layout["skiInstances"][0], [-0.11, 0.021, 0.16]));
        let front = layout["wheelInstances"][0][2].as_f64().expect("front z");
        let rear = layout["wheelInstances"][1][2].as_f64().expect("rear z");
        assert!(
            (front - 0.5394).abs() < 1e-3 && (rear + 0.46).abs() < 1e-9,
            "{front} {rear}"
        );
        assert!(near(&layout["wheelInstances"][0], [0.0, 0.335, front]));
        let blade = layout["bladeOffset"][0].as_f64().expect("blade x");
        assert!((blade - 1.765).abs() < 1e-12, "{blade}");
    }
}
