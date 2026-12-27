// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout of the frame bundle that crosses the bridge.
//!
//! One `tick` makes one flat `Vec<f32>`. QML reads it with the named offsets
//! in this module, which [`layout_json`] exports. The units are metres and
//! seconds, degrees for the camera field of view and radians for rig angles.
//! A joint is three translation components and then a quaternion
//! `x, y, z, w`.
//!
//! The deformation block follows the equipment block (ADR 0025). QML assigns
//! each value with no change.

use serde_json::{Map, Value, json};

/// The index of the frame sequence number (a `u32` kept as `f32` bits).
pub const SEQUENCE: usize = 0;

/// The HUD block: distance (m), pace (s/500 m), rate (spm), elapsed time (s),
/// speed (m/s), ghost gap (m, NaN if there is no ghost), finish ETA (s) and
/// progress (0 to 1).
pub const HUD_DISTANCE: usize = 1;
/// See [`HUD_DISTANCE`].
pub(crate) const HUD_PACE: usize = 2;
/// See [`HUD_DISTANCE`].
pub(crate) const HUD_RATE: usize = 3;
/// See [`HUD_DISTANCE`].
pub const HUD_ELAPSED: usize = 4;
/// See [`HUD_DISTANCE`].
pub(crate) const HUD_SPEED: usize = 5;
/// See [`HUD_DISTANCE`].
pub(crate) const HUD_GHOST_GAP: usize = 6;
/// See [`HUD_DISTANCE`].
pub(crate) const HUD_FINISH_ETA: usize = 7;
/// See [`HUD_DISTANCE`].
pub const HUD_PROGRESS: usize = 8;

/// The camera block: position xyz, aim xyz and vertical field of view
/// (degrees).
pub const CAMERA_POSITION: usize = 9;
/// See [`CAMERA_POSITION`].
pub const CAMERA_AIM: usize = 12;
/// See [`CAMERA_POSITION`].
pub const CAMERA_FOV: usize = 15;

/// The course block: the x and z of the rig root on the loop and its yaw as
/// a quaternion `x, y, z, w`. Then the profile accents: bob (m), surge (m)
/// and the roll with the pitch as a quaternion.
pub const COURSE_X: usize = 16;
/// See [`COURSE_X`].
pub const COURSE_Z: usize = 17;
/// See [`COURSE_X`].
pub const COURSE_YAW: usize = 18;
/// See [`COURSE_X`].
pub const ACCENT_BOB: usize = 22;
/// See [`COURSE_X`].
pub const ACCENT_SURGE: usize = 23;
/// See [`COURSE_X`].
pub const ACCENT_ROLL: usize = 24;

/// The number of semantic athlete joints in a frame, in contract order.
pub const JOINT_COUNT: usize = 19;
/// The floats of one joint: translation xyz, then rotation xyzw.
pub(crate) const JOINT_STRIDE: usize = 7;
/// The start of the joint block (`JOINT_COUNT × JOINT_STRIDE` floats).
pub const JOINTS: usize = 28;

/// The equipment block, which has the same layout for all sports. An entry
/// that a sport does not use is zero or the identity. Each rotation is a
/// quaternion `x, y, z, w`.
pub const EQUIPMENT: usize = JOINTS + JOINT_COUNT * JOINT_STRIDE;
/// The z offset of the RowErg seat carriage (m).
pub(crate) const EQ_SEAT_Z: usize = EQUIPMENT;
/// The rotation of the RowErg left oar-rig instance, with the mirror, the
/// sweep and the feather.
pub(crate) const EQ_OAR_LEFT: usize = EQUIPMENT + 1;
/// The rotation of the RowErg right oar-rig instance.
pub(crate) const EQ_OAR_RIGHT: usize = EQUIPMENT + 5;
/// The orientation of the SkiErg left shaft and grip, with +Z along the
/// shaft. It uses the oar slot, which the SkiErg does not use.
pub const EQ_POLE_VISUAL_LEFT: usize = EQ_OAR_LEFT;
/// The right equivalent of [`EQ_POLE_VISUAL_LEFT`].
pub const EQ_POLE_VISUAL_RIGHT: usize = EQ_OAR_RIGHT;
/// The roll of the RowErg blade about the shaft (degrees).
pub(crate) const EQ_BLADE_ROLL_DEG: usize = EQUIPMENT + 9;
/// The SkiErg left pole: root position xyz, then rotation xyzw.
pub const EQ_POLE_LEFT: usize = EQUIPMENT + 10;
/// The position xyz of the RowErg carriage, in the left-pole slot, which the
/// RowErg does not use.
pub(crate) const EQ_SEAT_POSITION: usize = EQ_POLE_LEFT;
/// The SkiErg right pole: root position xyz, then rotation xyzw.
pub const EQ_POLE_RIGHT: usize = EQUIPMENT + 17;
/// The BikeErg crank rotation about local X.
pub const EQ_CRANK: usize = EQUIPMENT + 24;
/// The rotation of the two BikeErg wheels about local X.
pub const EQ_WHEEL: usize = EQUIPMENT + 28;

/// The RowErg left blade leaf: position xyz, then rotation xyzw.
pub const EQ_BLADE_LEFT: usize = EQUIPMENT + 32;
/// The RowErg right blade leaf: position xyz, then rotation xyzw.
pub const EQ_BLADE_RIGHT: usize = EQUIPMENT + 39;
/// The positions of the SkiErg left pole leaves: shaft, grip and basket.
/// Each leaf is at the pole root. The shaft and the grip turn by
/// `EQ_POLE_VISUAL_LEFT`, and the basket by the rotation of `EQ_POLE_LEFT`.
pub const EQ_POLE_LEAVES_LEFT: usize = EQUIPMENT + 46;
/// The positions of the SkiErg right pole leaves.
pub const EQ_POLE_LEAVES_RIGHT: usize = EQUIPMENT + 55;
/// The BikeErg left pedal: the position xyz of its axle, then the rotation
/// xyzw.
pub const EQ_PEDAL_LEFT: usize = EQUIPMENT + 64;
/// The BikeErg right pedal: position xyz, then rotation xyzw.
pub const EQ_PEDAL_RIGHT: usize = EQUIPMENT + 71;

/// The number of floats in the equipment block.
pub const EQUIPMENT_COUNT: usize = 78;

/// The start of the deformation block: one weight for each corrective shape,
/// in the order of [`CORRECTIVE_NAMES`].
pub const CORRECTIVES: usize = EQUIPMENT + EQUIPMENT_COUNT;
/// The corrective shapes: the morph targets of the athlete GLB, in GLB
/// order.
pub const CORRECTIVE_NAMES: [&str; 8] = [
    "correctiveLeftElbow",
    "correctiveRightElbow",
    "correctiveLeftKnee",
    "correctiveRightKnee",
    "correctiveLeftWrist",
    "correctiveRightWrist",
    "correctiveLeftShoulder",
    "correctiveRightShoulder",
];
/// The number of corrective shapes.
pub const CORRECTIVE_COUNT: usize = CORRECTIVE_NAMES.len();
/// The rotation of the left shoulder half-angle helper, `x, y, z, w`.
pub(crate) const SHOULDER_HALF_LEFT: usize = CORRECTIVES + CORRECTIVE_COUNT;
/// The rotation of the right shoulder half-angle helper, `x, y, z, w`.
pub(crate) const SHOULDER_HALF_RIGHT: usize = SHOULDER_HALF_LEFT + 4;
/// The number of floats in the deformation block.
pub(crate) const DEFORMATION_COUNT: usize = CORRECTIVE_COUNT + 8;

/// The frame length in floats.
pub const LENGTH: usize = CORRECTIVES + DEFORMATION_COUNT;

/// Returns the offset of the translation x of joint `index`.
#[must_use]
pub(crate) const fn joint_offset(index: usize) -> usize {
    JOINTS + index * JOINT_STRIDE
}

/// Returns the layout as a JSON object for QML (`Replay.frameLayout`).
#[must_use]
pub fn layout_json() -> Value {
    let mut map = Map::new();
    for (name, value) in [
        ("sequence", SEQUENCE),
        ("hudDistance", HUD_DISTANCE),
        ("hudPace", HUD_PACE),
        ("hudRate", HUD_RATE),
        ("hudElapsed", HUD_ELAPSED),
        ("hudSpeed", HUD_SPEED),
        ("hudGhostGap", HUD_GHOST_GAP),
        ("hudFinishEta", HUD_FINISH_ETA),
        ("hudProgress", HUD_PROGRESS),
        ("cameraPosition", CAMERA_POSITION),
        ("cameraAim", CAMERA_AIM),
        ("cameraFov", CAMERA_FOV),
        ("courseX", COURSE_X),
        ("courseZ", COURSE_Z),
        ("courseYaw", COURSE_YAW),
        ("accentBob", ACCENT_BOB),
        ("accentSurge", ACCENT_SURGE),
        ("accentRoll", ACCENT_ROLL),
        ("joints", JOINTS),
        ("jointCount", JOINT_COUNT),
        ("jointStride", JOINT_STRIDE),
        ("equipment", EQUIPMENT),
        ("seatZ", EQ_SEAT_Z),
        ("seatPosition", EQ_SEAT_POSITION),
        ("poleVisualLeft", EQ_POLE_VISUAL_LEFT),
        ("poleVisualRight", EQ_POLE_VISUAL_RIGHT),
        ("oarLeft", EQ_OAR_LEFT),
        ("oarRight", EQ_OAR_RIGHT),
        ("bladeRollDeg", EQ_BLADE_ROLL_DEG),
        ("poleLeft", EQ_POLE_LEFT),
        ("poleRight", EQ_POLE_RIGHT),
        ("crank", EQ_CRANK),
        ("wheel", EQ_WHEEL),
        ("bladeLeft", EQ_BLADE_LEFT),
        ("bladeRight", EQ_BLADE_RIGHT),
        ("poleLeavesLeft", EQ_POLE_LEAVES_LEFT),
        ("poleLeavesRight", EQ_POLE_LEAVES_RIGHT),
        ("pedalLeft", EQ_PEDAL_LEFT),
        ("pedalRight", EQ_PEDAL_RIGHT),
        ("correctives", CORRECTIVES),
        ("correctiveCount", CORRECTIVE_COUNT),
        ("shoulderHalfLeft", SHOULDER_HALF_LEFT),
        ("shoulderHalfRight", SHOULDER_HALF_RIGHT),
        ("length", LENGTH),
    ] {
        map.insert(name.to_owned(), json!(value));
    }
    Value::Object(map)
}

/// Returns a frame of [`LENGTH`] zeros, with the identity rotation for each
/// shoulder helper.
#[must_use]
pub fn empty_frame() -> Vec<f32> {
    let mut frame = vec![0.0; LENGTH];
    frame[SHOULDER_HALF_LEFT + 3] = 1.0;
    frame[SHOULDER_HALF_RIGHT + 3] = 1.0;
    frame
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blocks_are_contiguous_and_the_length_is_stable() {
        assert_eq!(HUD_DISTANCE, SEQUENCE + 1);
        assert_eq!(CAMERA_POSITION, HUD_PROGRESS + 1);
        assert_eq!(CAMERA_AIM, CAMERA_POSITION + 3);
        assert_eq!(CAMERA_FOV, CAMERA_AIM + 3);
        assert_eq!(COURSE_X, CAMERA_FOV + 1);
        assert_eq!(COURSE_YAW, COURSE_Z + 1);
        assert_eq!(ACCENT_BOB, COURSE_YAW + 4);
        assert_eq!(ACCENT_ROLL, ACCENT_SURGE + 1);
        assert_eq!(JOINTS, ACCENT_ROLL + 4);
        assert_eq!(EQUIPMENT, JOINTS + 19 * 7);
        assert_eq!(EQ_OAR_RIGHT, EQ_OAR_LEFT + 4);
        assert_eq!(EQ_POLE_RIGHT, EQ_POLE_LEFT + 7);
        assert_eq!(EQ_WHEEL, EQ_CRANK + 4);
        assert_eq!(EQ_WHEEL + 4, EQUIPMENT + 32);
        assert_eq!(EQ_BLADE_LEFT, EQUIPMENT + 32);
        assert_eq!(EQ_BLADE_RIGHT, EQ_BLADE_LEFT + 7);
        assert_eq!(EQ_POLE_LEAVES_LEFT, EQ_BLADE_RIGHT + 7);
        assert_eq!(EQ_POLE_LEAVES_RIGHT, EQ_POLE_LEAVES_LEFT + 9);
        assert_eq!(EQ_PEDAL_LEFT, EQ_POLE_LEAVES_RIGHT + 9);
        assert_eq!(EQ_PEDAL_RIGHT, EQ_PEDAL_LEFT + 7);
        assert_eq!(EQ_PEDAL_RIGHT + 7, EQUIPMENT + EQUIPMENT_COUNT);
        assert_eq!(CORRECTIVES, 28 + 133 + 78);
        assert_eq!(SHOULDER_HALF_LEFT, CORRECTIVES + 8);
        assert_eq!(SHOULDER_HALF_RIGHT + 4, LENGTH);
        assert_eq!(LENGTH, 28 + 133 + 78 + 8 + 2 * 4);
        assert_eq!(LENGTH, 255);
        assert_eq!(joint_offset(18) + JOINT_STRIDE, EQUIPMENT);
        assert_eq!(empty_frame().len(), LENGTH);
    }

    #[test]
    fn the_json_layout_names_every_offset() {
        let layout = layout_json();
        let object = layout.as_object().expect("object");
        assert_eq!(object["length"], json!(LENGTH));
        assert_eq!(object["joints"], json!(JOINTS));
        assert_eq!(object["jointCount"], json!(19));
        assert_eq!(object["jointStride"], json!(7));
        assert_eq!(object["cameraFov"], json!(CAMERA_FOV));
        assert_eq!(object["wheel"], json!(EQ_WHEEL));
        assert_eq!(object["correctives"], json!(EQUIPMENT + EQUIPMENT_COUNT));
        assert_eq!(object["correctiveCount"], json!(8));
        assert_eq!(object.len(), 44);
        assert_eq!(object["seatPosition"], object["poleLeft"]);
        assert_eq!(object["poleVisualLeft"], object["oarLeft"]);
        assert_eq!(object["poleVisualRight"], object["oarRight"]);
        let mut seen = std::collections::BTreeSet::new();
        for (name, value) in object {
            let value = value.as_u64().expect("integer") as usize;
            // Skip the counts and the names that share an offset.
            if matches!(
                name.as_str(),
                "jointCount"
                    | "jointStride"
                    | "correctiveCount"
                    | "length"
                    | "equipment"
                    | "seatPosition"
                    | "poleVisualLeft"
                    | "poleVisualRight"
            ) {
                continue;
            }
            assert!(value < LENGTH, "{name} past the end");
            assert!(seen.insert(value), "{name} duplicates an offset");
        }
    }
}
