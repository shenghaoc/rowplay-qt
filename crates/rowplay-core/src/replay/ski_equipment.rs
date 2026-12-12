// SPDX-License-Identifier: GPL-3.0-or-later
//! SkiErg equipment contract: the pole length and the pole-grip contact
//! values. Data only, no Qt, no I/O.

use crate::replay::hand_grip::HAND_FIST_REFERENCE_GRIP_RADIUS;

/// Stature of the modelled athlete (m): its rest mesh with hair
/// (`assets/replay/authored/rowplay-athlete.glb`). It sets the pole length.
pub const ATHLETE_STATURE: f64 = 1.875_996_112_823;
/// Ratio of the classic pole to the stature: the FIS limit (*International
/// Ski Competition Rules, Book II: Cross-Country*, article 343.8.1). An
/// owner decision.
pub const POLE_STATURE_SHARE: f64 = 0.83;
/// Strap top below the hand channel centre, along the shaft (m), measured
/// on `equipment:ski:pole-grip` in `assets/replay/authored/ski-pole.glb`.
pub const POLE_STRAP_BELOW_GRIP_CENTRE: f64 = 0.007_533_948;
/// FIS pole length (m): tip to strap top.
pub const POLE_FIS_LENGTH: f64 = POLE_STATURE_SHARE * ATHLETE_STATURE;
/// Solver pole length (m): tip to hand channel centre.
pub const POLE_LENGTH: f64 = POLE_FIS_LENGTH + POLE_STRAP_BELOW_GRIP_CENTRE;
/// Basket above the tip, along the shaft (m).
pub const POLE_BASKET_RISE: f64 = 0.026;
/// Pole grip radius: the calibration radius of the fist channel.
pub const POLE_GRIP_RADIUS: f64 = HAND_FIST_REFERENCE_GRIP_RADIUS;
/// Thumb opposition on the pole rubber (rad, thumb-root bone frame). The
/// grip closure replaces it (`docs/athlete.md`, "Thumbs").
pub const POLE_THUMB_OPPOSE: f64 = 1.75;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pole_rubber_matches_fist_calibration() {
        assert_eq!(POLE_GRIP_RADIUS, HAND_FIST_REFERENCE_GRIP_RADIUS);
    }

    #[test]
    fn pole_sits_inside_the_classic_band() {
        // FIS length: 0.83 × 1.875996 = 1.557077 m. With 7.53 mm to the hand
        // channel centre: 1.564611 m.
        let fis = POLE_LENGTH - POLE_STRAP_BELOW_GRIP_CENTRE;
        assert!((fis / ATHLETE_STATURE - 0.83).abs() < 1e-12, "{fis}");
        assert!((POLE_LENGTH - 1.564_610_722).abs() < 1e-9, "{POLE_LENGTH}");
    }
}
