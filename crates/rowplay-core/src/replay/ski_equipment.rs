// SPDX-License-Identifier: GPL-3.0-or-later
//! SkiErg equipment contract: proportions, pole-grip contact values and
//! equipment detail for each tier. Data and one tier lookup, no Qt, no I/O.

use crate::replay::hand_grip::HAND_FIST_REFERENCE_GRIP_RADIUS;
use crate::replay::quality::RenderQuality;

/// Rest-pose stature of the web hero athlete (m).
pub const STANDING_HEIGHT: f64 = 1.64;
/// Shoulder half-width (m).
pub const SHOULDER_HALF_WIDTH: f64 = 0.25;
/// Hip half-width (m).
pub const HIP_HALF_WIDTH: f64 = 0.12;
/// Upper-arm length (m).
pub const UPPER_ARM_LENGTH: f64 = 0.49;
/// Forearm length (m).
pub const FOREARM_LENGTH: f64 = 0.47;
/// Thigh length (m).
pub const THIGH_LENGTH: f64 = 0.4;
/// Shin length (m).
pub const SHIN_LENGTH: f64 = 0.39;
/// Half of the distance between the ski centres (m).
pub const SKI_CENTER_OFFSET: f64 = 0.15;
/// Ski length (m), approximately 116 % of [`STANDING_HEIGHT`].
pub const SKI_LENGTH: f64 = 1.9;
/// Maximum ski width (m).
pub const SKI_WIDTH: f64 = 0.072;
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
/// Lateral offset of the basket plant from the ski pair (m).
pub const POLE_PLANT_LATERAL_OFFSET: f64 = 0.46;
/// Forward offset of the basket plant from the athlete centre (m).
pub const POLE_PLANT_FORWARD_OFFSET: f64 = 0.24;
/// Palm below the grip top, along the shaft (m).
pub const GRIP_SHIFT: f64 = 0.042;
/// Pole grip radius: the calibration radius of the fist channel.
pub const POLE_GRIP_RADIUS: f64 = HAND_FIST_REFERENCE_GRIP_RADIUS;
/// Thumb opposition on the pole rubber (rad, thumb-root bone frame). The
/// grip closure replaces it (`docs/athlete.md`, "Thumbs").
pub const POLE_THUMB_OPPOSE: f64 = 1.75;

/// SkiErg equipment detail for one tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkiEquipmentDetail {
    /// Radial segments of the hard-surface fallback.
    pub radial_segments: u32,
    /// Top sheet shown.
    pub top_sheet: bool,
    /// Metal edges shown.
    pub metal_edges: bool,
    /// Binding rails shown.
    pub binding_rails: bool,
    /// Boot closures shown.
    pub boot_closures: bool,
    /// Grip straps shown.
    pub grip_straps: bool,
    /// Basket ribs shown.
    pub basket_ribs: bool,
}

/// Equipment detail for a render tier.
#[must_use]
pub const fn ski_equipment_detail(quality: RenderQuality) -> SkiEquipmentDetail {
    match quality {
        RenderQuality::Low => SkiEquipmentDetail {
            radial_segments: 8,
            top_sheet: false,
            metal_edges: false,
            binding_rails: false,
            boot_closures: false,
            grip_straps: false,
            basket_ribs: false,
        },
        RenderQuality::Medium => SkiEquipmentDetail {
            radial_segments: 12,
            top_sheet: true,
            metal_edges: false,
            binding_rails: true,
            boot_closures: true,
            grip_straps: true,
            basket_ribs: false,
        },
        RenderQuality::High => SkiEquipmentDetail {
            radial_segments: 16,
            top_sheet: true,
            metal_edges: true,
            binding_rails: true,
            boot_closures: true,
            grip_straps: true,
            basket_ribs: true,
        },
        RenderQuality::Ultra => SkiEquipmentDetail {
            radial_segments: 20,
            top_sheet: true,
            metal_edges: true,
            binding_rails: true,
            boot_closures: true,
            grip_straps: true,
            basket_ribs: true,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pole_rubber_matches_fist_calibration() {
        assert_eq!(POLE_GRIP_RADIUS, HAND_FIST_REFERENCE_GRIP_RADIUS);
    }

    #[test]
    fn ski_and_pole_sit_inside_the_classic_bands() {
        // Skis: 112–117 % of the web hero.
        let ski_ratio = SKI_LENGTH / STANDING_HEIGHT;
        assert!(
            (112.0..=117.0).contains(&(ski_ratio * 100.0)),
            "{ski_ratio}"
        );
        // FIS length: 0.83 × 1.875996 = 1.557077 m. With 7.53 mm to the hand
        // channel centre: 1.564611 m.
        let fis = POLE_LENGTH - POLE_STRAP_BELOW_GRIP_CENTRE;
        assert!((fis / ATHLETE_STATURE - 0.83).abs() < 1e-12, "{fis}");
        assert!((POLE_LENGTH - 1.564_610_722).abs() < 1e-9, "{POLE_LENGTH}");
    }

    #[test]
    fn detail_grows_monotonically_with_tier() {
        let tiers = [
            RenderQuality::Low,
            RenderQuality::Medium,
            RenderQuality::High,
            RenderQuality::Ultra,
        ];
        let mut previous = 0;
        for tier in tiers {
            let detail = ski_equipment_detail(tier);
            assert!(detail.radial_segments >= previous);
            previous = detail.radial_segments;
        }
        assert!(ski_equipment_detail(RenderQuality::Low).radial_segments < previous);
    }
}
