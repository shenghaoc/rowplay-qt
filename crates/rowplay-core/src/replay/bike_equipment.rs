// SPDX-License-Identifier: GPL-3.0-or-later
//! The bike fit. The frame has road-bike geometry. The leg reach from the
//! bottom bracket gives the hip position of the rider.

/// The femur length of the web athlete, hip joint to knee joint (m).
pub const ATHLETE_THIGH: f64 = 0.4915;
/// The tibia length of the web athlete, knee joint to ankle joint (m).
pub const ATHLETE_SHIN: f64 = 0.4794;
/// The drop from the ankle to the sole (m).
pub const ATHLETE_SOLE_DROP: f64 = 0.055;
/// From the pelvis root down to the femoral head (m).
pub const HIP_ROOT_TO_FEMORAL_HEAD: f64 = 0.025;
/// The knee flexion at bottom dead centre (rad). The Holmes road-fit range is
/// 25° to 35°, and 30° is the middle.
pub const KNEE_FLEXION_AT_BDC: f64 = 30.0 * std::f64::consts::PI / 180.0;
/// The wheel radius at the rim centreline (m).
pub const WHEEL_RADIUS: f64 = 0.31;
/// The radial thickness of the tyre (m).
pub const TYRE_TUBE: f64 = 0.025;
/// The drop of the bottom bracket below the axle line (m).
pub const BB_DROP: f64 = 0.07;
/// The height of the bottom bracket (m): the axle line minus the drop.
pub const BB_Y: f64 = 0.335 - BB_DROP;
/// The fore-aft position of the bottom bracket (m).
pub const BB_Z: f64 = -0.05;
/// The length of the crank arm (m).
pub const CRANK_RADIUS: f64 = 0.1725;
/// The setback of the femoral head behind the bottom bracket (m).
pub const PELVIS_SETBACK: f64 = 0.12;
/// The head tube angle from horizontal (rad, 73°).
pub const HEAD_ANGLE: f64 = 73.0 * std::f64::consts::PI / 180.0;
/// The head tube length (m).
pub const HEAD_TUBE_LENGTH: f64 = 0.155;
/// The frame stack from the bottom bracket (m).
pub const STACK: f64 = 0.575;
/// The frame reach from the bottom bracket (m).
pub const REACH: f64 = 0.385;
/// The fork offset forward of the steering axis (m).
pub const FORK_RAKE: f64 = 0.05;
/// The chainstay length (m).
pub const CHAINSTAY: f64 = 0.41;
/// The height of the sit-bone surface from the hips joint (m).
pub const SIT_SURFACE_FROM_HIP_Y: f64 = -0.158;
/// The height of the perineal centreline from the hips joint (m).
pub const PERINEUM_FROM_HIP_Y: f64 = -0.1952;
/// The depth that the sit surface goes into the soft pad (m).
pub const SIT_NESTLE: f64 = 0.005;
/// The half-height of the saddle pad above the saddle centre (m).
pub const SADDLE_PAD_HALF_HEIGHT: f64 = 0.022;
/// The fore-aft position of the sit-bone contact from the pelvis root (m).
pub const SIT_CONTACT_Z_FROM_HIP: f64 = -0.115;
/// The seat-tube angle (rad, 73°).
pub const SEAT_TUBE_ANGLE: f64 = 73.0 * std::f64::consts::PI / 180.0;
/// The seatpost length between the seat cluster and the rail clamp (m).
pub const SEATPOST_EXPOSED: f64 = 0.06;
/// The offset of the rail clamp forward of the saddle origin (m).
pub const SADDLE_CLAMP_Z: f64 = 0.05;
/// The lateral offset of the crank (m).
pub const CRANK_LATERAL: f64 = 0.09;
/// The half-span of the 40 cm handlebar (m).
pub const HANDLEBAR_GRIP_HALF_SPAN: f64 = 0.2;
/// The X rotation of the hood body, also used by the hood mesh (rad).
pub const HOOD_ROTATION_X: f64 = -0.24;
/// The contact radius of the hood body, half of its 36 mm section (m).
pub const HOOD_RADIUS: f64 = 0.018;
/// The thumb opposition under the hood body, in the thumb-root bone frame
/// (rad). The fitted range is 1.52 to 1.60. The pad
/// does not touch the drawn hood (`docs/athlete.md`, "Thumbs").
pub const HOOD_THUMB_OPPOSE: f64 = 1.56;

/// Returns the distance from the femoral head to the pedal at bottom dead
/// centre. The sole drop adds no reach.
#[must_use]
pub fn leg_reach() -> f64 {
    (ATHLETE_THIGH * ATHLETE_THIGH + ATHLETE_SHIN * ATHLETE_SHIN
        - 2.0 * ATHLETE_THIGH * ATHLETE_SHIN * (std::f64::consts::PI - KNEE_FLEXION_AT_BDC).cos())
    .sqrt()
}

/// Returns the position of the bottom bracket (m).
#[must_use]
pub fn bottom_bracket() -> [f64; 3] {
    [0.0, BB_Y, BB_Z]
}

/// Returns the fore-aft position of the pelvis (m).
#[must_use]
pub fn pelvis_z() -> f64 {
    BB_Z - PELVIS_SETBACK
}

/// Returns the axle height that puts the tyre on the ground (m).
#[must_use]
pub fn wheel_axle_y() -> f64 {
    WHEEL_RADIUS + TYRE_TUBE
}

/// Returns the fore-aft position of the front axle (m).
#[must_use]
pub fn front_axle_z() -> f64 {
    head_top()[2] + (head_top()[1] - wheel_axle_y()) / HEAD_ANGLE.tan() + FORK_RAKE
}

/// Returns the fore-aft position of the rear axle (m).
#[must_use]
pub fn rear_axle_z() -> f64 {
    BB_Z - CHAINSTAY
}

/// Returns the top of the head tube (m).
#[must_use]
pub fn head_top() -> [f64; 3] {
    [0.0, BB_Y + STACK, BB_Z + REACH]
}

/// Returns the bottom of the head tube (m).
#[must_use]
pub fn head_bottom() -> [f64; 3] {
    let top = head_top();
    [
        0.0,
        top[1] - HEAD_TUBE_LENGTH,
        top[2] + HEAD_TUBE_LENGTH / HEAD_ANGLE.tan(),
    ]
}

/// Returns the saddle centre (m).
#[must_use]
pub fn saddle() -> [f64; 3] {
    [0.0, saddle_y(), saddle_z()]
}

/// Returns the height of the saddle centre (m).
#[must_use]
pub fn saddle_y() -> f64 {
    saddle_pad_top_y() - SADDLE_PAD_HALF_HEIGHT
}

/// Returns the fore-aft position of the saddle origin, below the sit bones
/// (m).
#[must_use]
pub fn saddle_z() -> f64 {
    pelvis_z() + SIT_CONTACT_Z_FROM_HIP
}

/// Returns the height of the pad top, which follows the hip (m).
#[must_use]
pub fn saddle_pad_top_y() -> f64 {
    rider_hip_y() + SIT_NESTLE + SIT_SURFACE_FROM_HIP_Y
}

/// Returns the position of the rail clamp (m).
#[must_use]
pub fn saddle_clamp() -> [f64; 3] {
    [
        0.0,
        saddle_y() - SADDLE_PAD_HALF_HEIGHT,
        saddle_z() + SADDLE_CLAMP_Z,
    ]
}

/// Returns the top of the seat tube (m): `SEATPOST_EXPOSED` down the
/// seat-tube axis from the rail clamp.
#[must_use]
pub fn seat_cluster() -> [f64; 3] {
    let clamp = saddle_clamp();
    [
        0.0,
        clamp[1] - SEATPOST_EXPOSED * SEAT_TUBE_ANGLE.sin(),
        clamp[2] + SEATPOST_EXPOSED * SEAT_TUBE_ANGLE.cos(),
    ]
}

/// Returns the stem clamp, the centre of the bar (m).
#[must_use]
pub fn handlebar_base() -> [f64; 3] {
    let top = head_top();
    [0.0, top[1] + 0.015, top[2] + 0.09]
}

/// Returns the grip point on the brake hood: height, fore-aft position and
/// half-span (m).
#[must_use]
pub fn handlebar_grip() -> [f64; 3] {
    let top = head_top();
    [top[1], top[2] + 0.175, HANDLEBAR_GRIP_HALF_SPAN]
}

/// Returns the lateral offset and the arm length of the crank (m).
#[must_use]
pub fn crank() -> [f64; 2] {
    [CRANK_LATERAL, CRANK_RADIUS]
}

/// Returns the target height of the hip (m), from the leg reach above the
/// bottom bracket.
#[must_use]
pub fn rider_hip_y() -> f64 {
    let bdc_pedal_y = BB_Y - CRANK_RADIUS;
    let femoral_head_rise = (leg_reach() * leg_reach() - PELVIS_SETBACK * PELVIS_SETBACK).sqrt();
    bdc_pedal_y + femoral_head_rise + HIP_ROOT_TO_FEMORAL_HEAD
}

/// Returns the target position of the hip (m).
#[must_use]
pub fn rider_root() -> [f64; 3] {
    [0.0, rider_hip_y(), pelvis_z()]
}

/// Returns the offset that puts the pelvis into the seat shell (m).
#[must_use]
pub fn rider_pelvis_offset() -> [f64; 3] {
    [0.0, 0.0, -0.005]
}

/// Returns the sit-bone surface from the hips joint of the web athlete (m).
#[must_use]
pub fn rider_sit_surface_from_hip() -> [f64; 3] {
    [0.0, SIT_SURFACE_FROM_HIP_Y, SIT_CONTACT_Z_FROM_HIP]
}

/// Returns the thigh length, the shin length and the sole drop of the rider
/// (m).
#[must_use]
pub fn rider_athlete() -> [f64; 3] {
    [ATHLETE_THIGH, ATHLETE_SHIN, ATHLETE_SOLE_DROP]
}

/// Returns the Y of the pad top in avatar-local space (m).
#[must_use]
pub fn saddle_top_y() -> f64 {
    saddle()[1] + SADDLE_PAD_HALF_HEIGHT
}

/// Returns the knee flexion from a straight leg (rad). The crank `angle` is 0
/// at top dead centre and increases forward.
#[must_use]
pub fn knee_flexion(angle: f64) -> f64 {
    let bb = bottom_bracket();
    let pedal_y = bb[1] + CRANK_RADIUS * angle.cos();
    let pedal_z = bb[2] + CRANK_RADIUS * angle.sin();
    let root = rider_root();
    let hip_y = root[1] - HIP_ROOT_TO_FEMORAL_HEAD;
    let hip_z = root[2];
    let reach = (hip_y - pedal_y).hypot(hip_z - pedal_z);
    let cos_knee = (ATHLETE_THIGH * ATHLETE_THIGH + ATHLETE_SHIN * ATHLETE_SHIN - reach * reach)
        / (2.0 * ATHLETE_THIGH * ATHLETE_SHIN);
    std::f64::consts::PI - cos_knee.clamp(-1.0, 1.0).acos()
}

/// Returns the hip Y that puts the sit surface `SIT_NESTLE` into the pad top.
#[must_use]
pub fn derived_rider_hip_y() -> f64 {
    saddle_top_y() - SIT_NESTLE - SIT_SURFACE_FROM_HIP_Y
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seating_derivation_is_self_consistent() {
        // The two hip heights are equal, thus a change of height cannot move
        // the rider through the pad.
        assert!((rider_hip_y() - derived_rider_hip_y()).abs() < 1e-12);
    }

    #[test]
    fn axle_height_rests_the_tread_on_the_ground() {
        assert!((wheel_axle_y() - (WHEEL_RADIUS + TYRE_TUBE)).abs() < 1e-15);
        assert!((BB_Y - (wheel_axle_y() - BB_DROP)).abs() < 1e-15);
    }

    #[test]
    fn bdc_flexion_is_the_road_fit_window() {
        assert!((knee_flexion(std::f64::consts::PI) - KNEE_FLEXION_AT_BDC).abs() < 1e-9);
    }

    #[test]
    fn knee_bends_further_past_top_dead_centre() {
        let tdc = knee_flexion(0.0);
        assert!(tdc > KNEE_FLEXION_AT_BDC);
        assert!(knee_flexion(std::f64::consts::PI / 2.0) > KNEE_FLEXION_AT_BDC);
    }
}
