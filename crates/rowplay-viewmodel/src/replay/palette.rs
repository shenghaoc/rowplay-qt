// SPDX-License-Identifier: GPL-3.0-or-later
//! The venue palette bridge for the 3D scene (Phase 5a spec R4.1).
//!
//! `rowplay_core::replay::theme` owns the web's per-sport venue palettes
//! (transcribed from the web); this module selects the handful of
//! entries the Qt Quick 3D scene needs — the inputs of the baked SkiErg and
//! BikeErg skies, the key light's colour, the ground plane tint and the
//! lane-paint colours — so QML binds exported strings instead of palette hex
//! literals. The palettes are *data* (the web
//! stylesheet mirrored), which is why they bypass `Theme.qml` (recorded
//! divergence, Phase 5a).

use rowplay_core::models::Sport;
use rowplay_core::replay::theme::{COLORS_DARK, COLORS_LIGHT, venues_dark, venues_light};

fn canvas(dark: bool) -> &'static rowplay_core::replay::theme::CanvasColors {
    if dark { &COLORS_DARK } else { &COLORS_LIGHT }
}

/// The four sky inputs (ADR 0004: no external HDRI). The SkiErg and BikeErg
/// skies are Qt's procedural sky baked from them (issue #67, ADR 0016):
/// `tools/blender/sport_skies.py` holds a copy, and
/// `tests/baked_sky_inputs.rs` fails when the two disagree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkyPalette {
    /// The generator's `skyTopColor`.
    pub zenith: &'static str,
    /// The generator's `skyHorizonColor`.
    pub horizon: &'static str,
    /// The generator's `groundHorizonColor` and `groundBottomColor`.
    pub ground: &'static str,
    /// The art-directed sun colour of the directional key.
    pub sun: &'static str,
}

/// Maps a sport palette onto the procedural sky (web `VENUES_*` sky family).
#[must_use]
pub fn sky_palette(sport: Sport, dark: bool) -> SkyPalette {
    let venue = if dark {
        venues_dark(sport)
    } else {
        venues_light(sport)
    };
    SkyPalette {
        zenith: venue.sky_top,
        horizon: venue.sky_horizon,
        ground: venue.ground_mid,
        sun: venue.sun,
    }
}

/// The ground plane tint: the venue's mid ground band.
#[must_use]
pub fn ground_color(sport: Sport, dark: bool) -> &'static str {
    let venue = if dark {
        venues_dark(sport)
    } else {
        venues_light(sport)
    };
    venue.ground_top
}

/// Lane paint for the live participant (`equipment-painted` role).
#[must_use]
pub fn live_paint(dark: bool) -> &'static str {
    canvas(dark).live
}

/// The foam of the wake and the spray (web `COLORS_*.foam`, `renderer.ts`
/// lines 92 and 118; Blender Phase 7).
#[must_use]
pub fn foam(dark: bool) -> &'static str {
    canvas(dark).foam
}

/// Lane paint for a ghost participant.
#[must_use]
pub fn ghost_paint(dark: bool) -> &'static str {
    canvas(dark).ghost
}

/// The venue accent (distance markers, lane furniture).
#[must_use]
pub fn marker(sport: Sport, dark: bool) -> &'static str {
    let venue = if dark {
        venues_dark(sport)
    } else {
        venues_light(sport)
    };
    venue.marker
}

/// Buoy / safety base colour (5c instance caps draw these).
#[must_use]
pub fn safety(sport: Sport, dark: bool) -> &'static str {
    let venue = if dark {
        venues_dark(sport)
    } else {
        venues_light(sport)
    };
    venue.safety
}

/// The key light's position relative to its target, in metres (web
/// `SUN_OFFSETS` in `renderer3d.ts`): a low golden-hour key for RowErg, a
/// higher alpine key for SkiErg and a dusk side-key for the BikeErg
/// velodrome. The scene aims a `DirectionalLight` from this offset at the
/// shadow target, exactly like the web's `sunLight` / `sunLight.target`.
#[must_use]
pub fn sun_offset(sport: Sport) -> [f32; 3] {
    match sport {
        Sport::Rower => [-22.0, 18.0, 14.0],
        Sport::Skierg => [16.0, 28.0, 10.0],
        Sport::Bike => [12.0, 20.0, -10.0],
    }
}

/// Height of the key light's target above the ground plane, in metres (web
/// `SHADOW_TARGET_HEIGHT`).
pub const SHADOW_TARGET_HEIGHT: f32 = 0.55;

/// The sun's elevation above the horizon in degrees, derived from
/// [`sun_offset`] as `asin(y / |offset|)`: the baked SkiErg and BikeErg
/// skies' `sunLatitude` (the web draws its sun disc along the same offset,
/// `renderer3d.ts` `sun.position`).
///
/// The angles are pinned f32 constants, not computed at run time: the skies
/// were baked from the f32 results of the platform's `asinf`/`atan2f`, which
/// are not correctly rounded everywhere, so the same expression gave a value
/// one ULP apart on Windows (MSVC) and on Linux (glibc). The constants are
/// the f32 values the skies were baked with (`assets/replay/authored/
/// MANIFEST.json`, checked by `tests/baked_sky_inputs.rs`); a unit test
/// recomputes each from [`sun_offset`] in f64 and holds it within one f32
/// ULP. The rower's sky is not baked, so its angles are the correctly
/// rounded ones.
#[must_use]
pub fn sun_elevation_degrees(sport: Sport) -> f32 {
    match sport {
        Sport::Rower => 34.616_096,
        Sport::Skierg => 56.025_715,
        Sport::Bike => 52.009_274,
    }
}

/// The sun's azimuth in degrees, the baked SkiErg and BikeErg skies'
/// `sunLongitude`, derived from [`sun_offset`]. Qt's generator (`proceduralskytexturedata.cpp`,
/// Qt 6.11) starts the sun at `(0, 0, -1)`, tilts it by the latitude about
/// X and then turns it by the longitude about Y, so a longitude `b` puts the
/// sun along `(-sin b, ·, -cos b)`; solving for the web offset gives
/// `atan2(-x, -z)`. Pinned like [`sun_elevation_degrees`]: the SkiErg and
/// BikeErg values are each one f32 ULP from the correctly rounded angle,
/// as Linux's `atan2f` returned them when the skies were baked.
#[must_use]
pub fn sun_azimuth_degrees(sport: Sport) -> f32 {
    match sport {
        Sport::Rower => 122.471_19,
        Sport::Skierg => -122.005_38,
        Sport::Bike => -50.194_43,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The web's foam (`renderer.ts` lines 92 and 118): white in the light
    /// theme, `#bcd3dd` in the dark one.
    #[test]
    fn the_foam_is_the_webs() {
        assert_eq!(foam(false), "#ffffff");
        assert_eq!(foam(true), "#bcd3dd");
    }

    #[test]
    fn sky_palettes_follow_the_sport_and_scheme() {
        let light = sky_palette(Sport::Rower, false);
        let dark = sky_palette(Sport::Rower, true);
        assert_eq!(light.zenith, "#4d86a8");
        assert_eq!(dark.zenith, "#071724");
        assert_ne!(light.horizon, dark.horizon);
        assert_eq!(sky_palette(Sport::Bike, false).zenith, "#edf3f4");
        for is_dark in [false, true] {
            for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
                let sky = sky_palette(sport, is_dark);
                for colour in [sky.zenith, sky.horizon, sky.ground, sky.sun] {
                    assert!(colour.starts_with('#') && colour.len() == 7, "{colour}");
                }
            }
        }
    }

    #[test]
    fn the_key_light_offsets_are_the_web_constants() {
        assert_eq!(sun_offset(Sport::Rower), [-22.0, 18.0, 14.0]);
        assert_eq!(sun_offset(Sport::Skierg), [16.0, 28.0, 10.0]);
        assert_eq!(sun_offset(Sport::Bike), [12.0, 20.0, -10.0]);
        assert_eq!(SHADOW_TARGET_HEIGHT, 0.55);
        // asin(18 / sqrt(1004)), asin(28 / sqrt(1140)), asin(20 / sqrt(644)).
        for (sport, expected) in [
            (Sport::Rower, 34.6),
            (Sport::Skierg, 56.0),
            (Sport::Bike, 52.0),
        ] {
            let elevation = sun_elevation_degrees(sport);
            assert!(
                (elevation - expected).abs() < 0.1,
                "{sport:?}: {elevation} vs {expected}"
            );
        }
        // atan2(22, -14), atan2(-16, -10), atan2(-12, 10).
        for (sport, expected) in [
            (Sport::Rower, 122.5),
            (Sport::Skierg, -122.0),
            (Sport::Bike, -50.2),
        ] {
            let azimuth = sun_azimuth_degrees(sport);
            assert!(
                (azimuth - expected).abs() < 0.1,
                "{sport:?}: {azimuth} vs {expected}"
            );
        }
    }

    /// One f32 ULP at `value` (the gap to the next float away from zero).
    fn f32_ulp(value: f32) -> f64 {
        let next = f32::from_bits(value.to_bits() + 1);
        (f64::from(next) - f64::from(value)).abs()
    }

    #[test]
    fn the_pinned_sun_angles_follow_the_offsets() {
        // Each pinned angle lies within one f32 ULP of the angle derived
        // from the web offset in f64 (whose own error, about 1e-16 relative,
        // is far below an f32 ULP). One ULP rather than half: the SkiErg and
        // BikeErg values are faithfully, not correctly, rounded (0.59 and
        // 0.63 ULP from the exact azimuth), because the skies were baked
        // from Linux's `atan2f`.
        for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
            let [x, y, z] = sun_offset(sport).map(f64::from);
            let elevation = (y / (x * x + y * y + z * z).sqrt()).asin().to_degrees();
            let azimuth = (-x).atan2(-z).to_degrees();
            for (what, pinned, exact) in [
                ("elevation", sun_elevation_degrees(sport), elevation),
                ("azimuth", sun_azimuth_degrees(sport), azimuth),
            ] {
                let error = (f64::from(pinned) - exact).abs();
                assert!(
                    error <= f32_ulp(pinned),
                    "{sport:?} {what}: pinned {pinned} is {error:e} from {exact}"
                );
            }
        }
    }

    #[test]
    fn paints_stay_distinct_for_live_and_ghost() {
        for dark in [false, true] {
            assert_ne!(live_paint(dark), ghost_paint(dark));
        }
    }
}
