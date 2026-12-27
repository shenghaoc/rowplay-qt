// SPDX-License-Identifier: GPL-3.0-or-later
//! The light of the BikeErg hall: the emission of the lenses of the
//! floodlights of the velodrome (ADR 0016, ADR 0029). The box of the hall
//! probe is the box of the hall in `velodrome-line.json`
//! (`velodrome::hall_box`).
//!
//! The light on the hall itself is baked: each mesh of `velodrome.glb` but
//! the lamps has it as its vertex colour (`tools/blender/velodrome.md`,
//! step 22). The lenses (`velodrome:lamps`) are what the eye and the cube
//! of the hall probe see of the floodlights.

/// The luminous flux of one floodlight in lumens (an estimate: an LED
/// floodlight of 200 W at 140 lm/W).
pub const FIXTURE_FLUX: f64 = 28_000.0;

/// The illuminance in lux that makes a white diffuse surface 1.0 in the
/// scene: the horizontal illuminance of a hall for competition. The baked
/// light is 1.0 where the timber is brightest, and the key light gives
/// that level.
pub const HALL_ILLUMINANCE: f64 = 750.0;

/// The area of the lens of a floodlight over the track, in square metres:
/// 0.7 m by 0.45 m (`velodrome.blend`, step 19).
pub const LENS_AREA: f64 = 0.7 * 0.45;

/// Returns the emission of a lens, as a multiple of the white of the
/// scene.
///
/// A diffuse panel with the flux Φ and the area A has the luminance
/// Φ / (π A). A white diffuse surface under the illuminance E has the
/// luminance E / π. The emission is their ratio, Φ / (A E).
#[must_use]
pub fn lamp_emission() -> f64 {
    FIXTURE_FLUX / (LENS_AREA * HALL_ILLUMINANCE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lamp_emission_is_the_luminance_ratio() {
        let emission = lamp_emission();
        assert!((emission - 118.5).abs() < 0.05, "{emission}");
    }
}
