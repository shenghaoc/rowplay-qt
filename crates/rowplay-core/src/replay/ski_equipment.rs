// SPDX-License-Identifier: GPL-3.0-or-later
//! SkiErg equipment contract (Phase 7): the port of the web's
//! `skiEquipment.ts` human-scale proportions, pole-grip contact numbers and
//! per-tier equipment detail.
//!
//! Pure data plus one tier lookup; Qt-free and I/O-free like the rest of
//! `rowplay-core`.

use crate::replay::hand_grip::HAND_FIST_REFERENCE_GRIP_RADIUS;
use crate::replay::quality::RenderQuality;

/// Measured rest-pose stature of the web's hero athlete (m).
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
/// Half of ski centre-to-centre stance (m).
pub const SKI_CENTER_OFFSET: f64 = 0.15;
/// Runner length (m, ~116% of stature).
pub const SKI_LENGTH: f64 = 1.9;
/// Maximum shovel width (m).
pub const SKI_WIDTH: f64 = 0.072;
/// The modelled athlete's stature (m): the height of its rest mesh, hair
/// included (`assets/replay/authored/rowplay-athlete.glb`). The pole is
/// sized from it, not from the web hero's [`STANDING_HEIGHT`]; the
/// viewmodel's athlete tests measure it on the mesh and pin it.
pub const ATHLETE_STATURE: f64 = 1.875_996_112_823;
/// The classic pole's share of stature: the cap for classical technique in
/// the FIS rules (*International Ski Competition Rules, Book II:
/// Cross-Country*, article 343.8.1, October 2026 edition). An owner
/// decision (2026-12-08), a recorded divergence from the web's 1.37 m.
pub const POLE_STATURE_SHARE: f64 = 0.83;
/// How far the drawn strap's highest point lies below the hand's channel
/// centre, along the shaft (m): the top of the strap ring of
/// `equipment:ski:pole-grip` in the drawn pole
/// (`assets/replay/authored/ski-pole.glb`). `build.rs` and the viewmodel's
/// athlete tests measure it on the drawn grip.
pub const POLE_STRAP_BELOW_GRIP_CENTRE: f64 = 0.007_533_948;
/// The pole's length as FIS measures it (m): from the tip to the strap's
/// highest attachment, [`POLE_STATURE_SHARE`] of [`ATHLETE_STATURE`].
pub const POLE_FIS_LENGTH: f64 = POLE_STATURE_SHARE * ATHLETE_STATURE;
/// The pole's length as the solver holds it (m): from the tip to the
/// hand's channel centre, which lies [`POLE_STRAP_BELOW_GRIP_CENTRE`] above
/// the strap's highest point. The web's is 1.37 m.
pub const POLE_LENGTH: f64 = POLE_FIS_LENGTH + POLE_STRAP_BELOW_GRIP_CENTRE;
/// How far up the shaft from the tip the basket sits (m): where the solver
/// places the basket, and the mid-plane of the drawn basket's rim
/// (`assets/replay/authored/ski-pole.glb`).
pub const POLE_BASKET_RISE: f64 = 0.026;
/// Basket plant lateral offset outside the ski pair (m).
pub const POLE_PLANT_LATERAL_OFFSET: f64 = 0.46;
/// Basket plant forward offset ahead of the athlete's centre (m).
pub const POLE_PLANT_FORWARD_OFFSET: f64 = 0.24;
/// Palm ride down the shaft from the grip top (m).
pub const GRIP_SHIFT: f64 = 0.042;
/// Physical radius of the rendered pole-grip capsule: the rubber the fist
/// channel was calibrated against, so this *is*
/// [`HAND_FIST_REFERENCE_GRIP_RADIUS`] and the two cannot drift apart.
pub const POLE_GRIP_RADIUS: f64 = HAND_FIST_REFERENCE_GRIP_RADIUS;
/// Thumb opposition closing the fist onto the pole rubber (rad, thumb-root
/// bone frame).
pub const POLE_THUMB_OPPOSE: f64 = 1.75;

/// Per-tier SkiErg equipment detail (web `SkiEquipmentDetail`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkiEquipmentDetail {
    /// Radial resolution for the visible hard-surface fallback.
    pub radial_segments: u32,
    /// Detail earning geometry only when the tier can display it.
    pub top_sheet: bool,
    /// Detail earning geometry only when the tier can display it.
    pub metal_edges: bool,
    /// Detail earning geometry only when the tier can display it.
    pub binding_rails: bool,
    /// Detail earning geometry only when the tier can display it.
    pub boot_closures: bool,
    /// Detail earning geometry only when the tier can display it.
    pub grip_straps: bool,
    /// Detail earning geometry only when the tier can display it.
    pub basket_ribs: bool,
}

/// Equipment detail for a render tier (web `skiEquipmentDetail`): geometry
/// is progressive, not only pixel density.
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
        // Skis at ~116% of the web hero (112–117% band).
        let ski_ratio = SKI_LENGTH / STANDING_HEIGHT;
        assert!(
            (112.0..=117.0).contains(&(ski_ratio * 100.0)),
            "{ski_ratio}"
        );
        // The pole, measured as FIS measures it, is 83 % of the athlete:
        // 0.83 × 1.875996 = 1.557077 m to the strap, and 7.53 mm more to
        // the hand's channel centre, 1.564611 m.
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
