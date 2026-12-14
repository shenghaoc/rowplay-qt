// SPDX-License-Identifier: GPL-3.0-or-later
//! SkiErg equipment contract: the pole length and the pole-grip contact
//! values. Data only, no Qt, no I/O.

use crate::replay::hand_grip::HAND_FIST_REFERENCE_GRIP_RADIUS;

/// Stature of the modelled athlete (m): its rest mesh with hair
/// (`assets/replay/authored/rowplay-athlete.glb`). It sets the pole length.
pub const ATHLETE_STATURE: f64 = 1.875_996_112_823;
/// Ratio of the pole to the stature, from the tip to the highest attachment
/// of the strap: the top of the band of 83 % to 85 % (an owner decision).
/// The FIS maximum for a classic race is 83 % (*Specifications for
/// Competition Equipment*, cross-country, B 5.2.2), measured between the
/// same two points. Thus this pole is a training pole, not a race pole.
pub const POLE_STATURE_SHARE: f64 = 0.85;
/// The highest attachment of the strap above the centre of the hand, along
/// the shaft (m), measured on `equipment:ski:pole-grip` in
/// `assets/replay/authored/ski-pole.glb`.
pub const POLE_STRAP_ABOVE_GRIP_CENTRE: f64 = 0.029_985_974;
/// The pole length as FIS measures it (m): tip to strap attachment.
pub const POLE_FIS_LENGTH: f64 = POLE_STATURE_SHARE * ATHLETE_STATURE;
/// Solver pole length (m): tip to the centre of the hand.
pub const POLE_LENGTH: f64 = POLE_FIS_LENGTH - POLE_STRAP_ABOVE_GRIP_CENTRE;
/// The length of the classic ski (m). A maker's range for a racing classic
/// ski is 1.87 m to 2.07 m, and the stature plus 0.20 m to 0.30 m is the
/// usual rule (`ASSET_PROVENANCE.md`). The FIS minimum is the stature less
/// 0.10 m (the same document, B 2.2.1).
pub const SKI_LENGTH: f64 = 2.07;
/// The minimum and the maximum width of the ski (m): 41 mm at the shoulder
/// of the tip and 44 mm at the waist and the tail, the sidecut of a racing
/// classic ski (`ASSET_PROVENANCE.md`).
pub const SKI_WIDTH: [f64; 2] = [0.041, 0.044];
/// The two tracks of one skier are this far apart, centre to centre (m).
/// FIS: 0.17 m to 0.30 m (*International Ski Competition Rules, Book II:
/// Cross-Country*, article 311, "Preparation for Classical Technique").
pub const TRACK_SPACING: f64 = 0.22;

// The ski and the tracks are inside the rules.
const _: () = assert!(SKI_LENGTH >= ATHLETE_STATURE - 0.10);
const _: () = assert!(TRACK_SPACING >= 0.17 && TRACK_SPACING <= 0.30);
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
    fn pole_sits_inside_the_band() {
        // Tip to strap: 0.85 × 1.875996 = 1.594597 m. The centre of the
        // hand is 30 mm below the strap attachment: 1.564611 m.
        let fis = POLE_LENGTH + POLE_STRAP_ABOVE_GRIP_CENTRE;
        assert!((fis / ATHLETE_STATURE - 0.85).abs() < 1e-12, "{fis}");
        assert!((POLE_LENGTH - 1.564_610_722).abs() < 1e-9, "{POLE_LENGTH}");
    }
}
