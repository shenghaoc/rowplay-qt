// SPDX-License-Identifier: GPL-3.0-or-later
//! The bike fit. The frame has road-bike geometry. The leg reach from the
//! bottom bracket gives the hip position of the rider.

/// The femur length of the web athlete, hip joint to knee joint (m).
pub(crate) const ATHLETE_THIGH: f64 = 0.4915;
/// The tibia length of the web athlete, knee joint to ankle joint (m).
pub(crate) const ATHLETE_SHIN: f64 = 0.4794;
/// The knee flexion at bottom dead centre (rad). The Holmes road-fit range is
/// 25° to 35°, and 30° is the middle.
pub(crate) const KNEE_FLEXION_AT_BDC: f64 = 30.0 * std::f64::consts::PI / 180.0;
/// The length of the crank arm (m).
pub(crate) const CRANK_RADIUS: f64 = 0.1725;
/// The frame reach from the bottom bracket (m).
pub const REACH: f64 = 0.385;
/// The lateral offset of the crank (m).
pub(crate) const CRANK_LATERAL: f64 = 0.09;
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

/// Returns the lateral offset and the arm length of the crank (m).
#[must_use]
pub fn crank() -> [f64; 2] {
    [CRANK_LATERAL, CRANK_RADIUS]
}
