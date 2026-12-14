// SPDX-License-Identifier: GPL-3.0-or-later
//! The light of the BikeErg hall: the emission of the lamps and the
//! skylights (ADR 0016). The box of the hall probe is
//! `VenuePackage::hall_box`, from the walls and the roof of the venue.
//!
//! The lamps and the skylights of the vendored venue are light sources of
//! the cube of the hall probe. Medium, High and Ultra have the lamps and
//! the skylights of Ultra, each with one emission.

/// The prefixes of the names of the light sources of the hall: the body of
/// a lamp, its glow panel, and a skylight. Medium and High draw the nodes
/// of Ultra with these names in place of their own (build.rs), thus their
/// node count differs from their contract.
pub const EMITTER_NODES: [&str; 3] = [
    "environment:bike:hangar-light-",
    "environment:bike:hangar-lights-part-",
    "environment:bike:skylight-",
];

/// The luminous flux of one lamp in lumens. The glow panel of a lamp is
/// 0.35 m by 1.5 m, the size of a 1 ft by 4 ft linear LED high bay. A 200 W
/// fixture of that size gives 26,000 lm to 31,000 lm.
pub const LAMP_FLUX: f64 = 28_000.0;

/// The illuminance in lux that makes a white diffuse surface 1.0 in the
/// scene: the horizontal illuminance of a hall for competition. The key
/// light gives that level.
pub const HALL_ILLUMINANCE: f64 = 750.0;

/// The area of the glow panel of a lamp in square metres: a plane of 1.5 m
/// by 0.35 m (`addBikeHangarLights` in `renderer3dEnvironment.ts`).
pub const LAMP_AREA: f64 = 1.5 * 0.35;

/// The emission of a skylight, as a multiple of its colour.
pub const SKYLIGHT_EMISSION: f64 = 1.0;

/// Returns the emission of a lamp panel, as a multiple of the white of
/// the scene.
///
/// A diffuse panel with the flux Φ and the area A has the luminance
/// Φ / (π A). A white diffuse surface under the illuminance E has the
/// luminance E / π. The emission is their ratio, Φ / (A E).
#[must_use]
pub fn lamp_emission() -> f64 {
    LAMP_FLUX / (LAMP_AREA * HALL_ILLUMINANCE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lamp_emission_is_the_luminance_ratio() {
        let emission = lamp_emission();
        assert!((emission - 71.1).abs() < 0.05, "{emission}");
    }
}
