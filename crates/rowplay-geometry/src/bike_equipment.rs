// SPDX-License-Identifier: GPL-3.0-or-later
//! The contact of the rider with the track bicycle. The dimensions of the
//! bicycle are in `assets/replay/authored/bike.glb`, not here.

use std::f64::consts::TAU;

/// The contact radius of the taped drop of the handlebar (m): a 23.8 mm bar
/// and its tape.
pub const DROP_RADIUS: f64 = 0.0136;
/// The thumb opposition on the drop, in the thumb-root bone frame (rad).
pub const DROP_THUMB_OPPOSE: f64 = 1.56;
/// The height of the sole above the pedal axle (m): the platform of a
/// clipless pedal and the cleat.
pub const SOLE_OVER_AXLE: f64 = 0.012;

/// The angle of the pedal (degrees) at each 10° of crank angle from top
/// dead centre. A negative angle is toe down.
///
/// Source: S. A. Kautz et al. (1991), "The pedaling technique of elite
/// endurance cyclists: changes with increasing workload at constant
/// cadence", Int. J. Sport Biomech. 7, 29-53. The values are the column
/// SPINDLE of `highw.avg` in the ISB data archive
/// (<https://isbweb.org/data/kautz/>): the average of 14 cyclists at
/// 90.3 rpm. The archive does not give the sign. The sign here is the
/// reading that agrees with the paper: the heel is low in the downstroke.
const PEDAL_ANGLE_DEG: [f64; 36] = [
    -19.65, -15.14, -10.43, -5.94, -1.88, 1.47, 4.19, 6.13, 7.51, 8.48, 9.27, 9.89, 10.44, 10.66,
    10.43, 9.41, 7.46, 4.47, 0.59, -4.08, -9.11, -14.24, -19.03, -23.25, -26.65, -29.15, -30.94,
    -32.10, -32.74, -33.01, -32.90, -32.44, -31.37, -29.58, -27.02, -23.67,
];

/// Returns the forward pitch of the shoe and of its pedal (rad) for a crank
/// angle from top dead centre (rad). Positive is toe down. The cleat locks
/// the sole to the pedal, thus the two have one angle.
#[must_use]
pub fn shoe_pitch(crank_from_top: f64) -> f64 {
    if !crank_from_top.is_finite() {
        return -PEDAL_ANGLE_DEG[0].to_radians();
    }
    let steps = crank_from_top.rem_euclid(TAU) / TAU * 36.0;
    let index = (steps.floor() as usize) % 36;
    let t = steps - steps.floor();
    let at = |offset: usize| PEDAL_ANGLE_DEG[(index + 35 + offset) % 36];
    // A Catmull-Rom segment through the four nearest table values.
    let (p0, p1, p2, p3) = (at(0), at(1), at(2), at(3));
    let degrees = 0.5
        * (2.0 * p1
            + (p2 - p0) * t
            + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t
            + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t * t * t);
    -degrees.to_radians()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shoe_pitch_goes_through_the_table() {
        for (index, degrees) in PEDAL_ANGLE_DEG.iter().enumerate() {
            let crank = (index as f64) * TAU / 36.0;
            assert!((shoe_pitch(crank) + degrees.to_radians()).abs() < 1e-12);
            assert!((shoe_pitch(crank + TAU) + degrees.to_radians()).abs() < 1e-9);
        }
        // The heel is low in the downstroke and the toe is low in the
        // upstroke.
        assert!(shoe_pitch(TAU * 0.3) < 0.0 && shoe_pitch(TAU * 0.8) > 0.5);
        assert!(shoe_pitch(f64::NAN).is_finite());
    }
}
