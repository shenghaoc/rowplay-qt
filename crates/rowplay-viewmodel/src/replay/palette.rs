// SPDX-License-Identifier: GPL-3.0-or-later
//! The venue palette for the 3D scene.
//!
//! `rowplay_core::replay::theme` contains the venue palettes of each sport.
//! This module selects the entries that the Qt Quick 3D scene uses. QML
//! binds these strings and contains no palette hex literal.

use rowplay_core::models::Sport;
use rowplay_core::replay::theme::{
    COLORS_DARK, COLORS_LIGHT, snow_dark, snow_light, track_dark, track_light, venues_dark,
    venues_light,
};

fn canvas(dark: bool) -> &'static rowplay_core::replay::theme::CanvasColors {
    if dark { &COLORS_DARK } else { &COLORS_LIGHT }
}

/// The four sky inputs. The scene uses no external HDRI (ADR 0004).
///
/// The BikeErg sky is a bake of the Qt procedural sky from these inputs
/// (ADR 0016). `tests/baked_sky_inputs.rs` compares them with the copy in
/// `tools/blender/sport_skies.py`. The SkiErg sky (`ski-sky.frag`) draws
/// the same formula from them at run time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkyPalette {
    /// The `skyTopColor` of the generator.
    pub zenith: &'static str,
    /// The `skyHorizonColor` of the generator.
    pub horizon: &'static str,
    /// The `groundHorizonColor` and `groundBottomColor` of the generator.
    pub ground: &'static str,
    /// The sun colour of the directional key light.
    pub sun: &'static str,
}

/// Returns the sky inputs for a sport palette.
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

/// Returns the sky inputs as JSON for the SkyMaterial of the SkiErg
/// (`SkiSky.qml`): `zenith`, `horizon`, `ground` and `sun`.
#[must_use]
pub fn sky_colors(sport: Sport, dark: bool) -> serde_json::Value {
    let sky = sky_palette(sport, dark);
    serde_json::json!({
        "zenith": sky.zenith,
        "horizon": sky.horizon,
        "ground": sky.ground,
        "sun": sky.sun,
    })
}

/// Returns the tint of the ground plane (`ground_top` of the venue).
#[must_use]
pub fn ground_color(sport: Sport, dark: bool) -> &'static str {
    let venue = if dark {
        venues_dark(sport)
    } else {
        venues_light(sport)
    };
    venue.ground_top
}

/// Returns the lane paint of the live participant (the `equipment-painted`
/// role).
#[must_use]
pub fn live_paint(dark: bool) -> &'static str {
    canvas(dark).live
}

/// Returns the foam colour of the wake and the spray.
#[must_use]
pub fn foam(dark: bool) -> &'static str {
    canvas(dark).foam
}

/// Returns the lane paint of a ghost participant.
#[must_use]
pub fn ghost_paint(dark: bool) -> &'static str {
    canvas(dark).ghost
}

/// Returns the venue accent for the distance markers and the lane furniture.
#[must_use]
pub fn marker(sport: Sport, dark: bool) -> &'static str {
    let venue = if dark {
        venues_dark(sport)
    } else {
        venues_light(sport)
    };
    venue.marker
}

/// Returns the safety colour, which is the base colour of the buoys.
#[must_use]
pub fn safety(sport: Sport, dark: bool) -> &'static str {
    let venue = if dark {
        venues_dark(sport)
    } else {
        venues_light(sport)
    };
    venue.safety
}

/// Returns the paint of the BikeErg track as JSON for `BikeCourse.qml`.
#[must_use]
pub fn track_colors(dark: bool) -> serde_json::Value {
    let track = if dark { track_dark() } else { track_light() };
    serde_json::json!({
        "timber": track.timber,
        "blueBand": track.blue_band,
        "black": track.black,
        "red": track.red,
        "blue": track.blue,
        "white": track.white,
    })
}

/// Returns the paint of the SkiErg course as JSON for `SkiCourse.qml` and
/// `SkiEnvironment.qml`.
#[must_use]
pub fn snow_colors(dark: bool) -> serde_json::Value {
    let snow = if dark { snow_dark() } else { snow_light() };
    serde_json::json!({
        "snow": snow.snow,
        "packed": snow.packed,
        "groove": snow.groove,
        "edge": snow.edge,
        "comb": snow.comb,
        "gate": snow.gate,
        "land": snow.land,
    })
}

/// Returns the position of the key light from its target, in metres. The
/// scene points a `DirectionalLight` from this offset at the shadow target.
#[must_use]
pub fn sun_offset(sport: Sport) -> [f32; 3] {
    match sport {
        Sport::Rower => [-22.0, 18.0, 14.0],
        Sport::Skierg => [16.0, 28.0, 10.0],
        Sport::Bike => [12.0, 20.0, -10.0],
    }
}

/// The height of the key-light target above the ground plane, in metres.
pub const SHADOW_TARGET_HEIGHT: f32 = 0.55;

/// Returns the elevation of the sun above the horizon in degrees:
/// `asin(y / |offset|)` of [`sun_offset`]. It is the `sunLatitude` of the
/// baked BikeErg skies.
///
/// The angles are f32 constants. Do not calculate them at runtime: `asinf`
/// and `atan2f` give results 1 ULP apart on Windows (MSVC) and Linux
/// (glibc). `tests/baked_sky_inputs.rs` compares them with the sky bake
/// (`assets/replay/authored/MANIFEST.json`).
#[must_use]
pub fn sun_elevation_degrees(sport: Sport) -> f32 {
    match sport {
        Sport::Rower => 34.616_096,
        Sport::Skierg => 56.025_715,
        Sport::Bike => 52.009_274,
    }
}

/// Returns the azimuth of the sun in degrees: `atan2(-x, -z)` of
/// [`sun_offset`]. It is the `sunLongitude` of the baked BikeErg skies, and
/// a constant, as in [`sun_elevation_degrees`].
///
/// The Qt generator (`proceduralskytexturedata.cpp`) starts the sun at
/// `(0, 0, -1)`, tilts it by the latitude about X and then turns it by the
/// longitude about Y.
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

    #[test]
    fn the_track_paint_is_the_webs() {
        let light = track_colors(false);
        let dark = track_colors(true);
        for (key, light_value, dark_value) in [
            ("timber", "#dbc09a", "#e6cfa8"),
            ("blueBand", "#7db6cc", "#2c5a6e"),
            ("black", "#1d1d1f", "#2a2a2c"),
            ("red", "#c63f38", "#e9685e"),
            ("blue", "#2f7298", "#5fa4c4"),
            ("white", "#f4f2eb", "#dfe7e8"),
        ] {
            assert_eq!(light[key], light_value, "{key}");
            assert_eq!(dark[key], dark_value, "{key}");
        }
    }

    #[test]
    fn the_snow_paint_is_the_webs() {
        let light = snow_colors(false);
        let dark = snow_colors(true);
        for (key, light_value, dark_value) in [
            ("snow", "#c7d6e2", "#849daa"),
            ("packed", "#acc1ce", "#748d9a"),
            ("groove", "#8eafbd", "#607f8e"),
            ("edge", "#b6ccd8", "#7893a2"),
            ("comb", "#7898a7", "#556e7b"),
            ("gate", "#6d5ef5", "#7c6cf0"),
        ] {
            assert_eq!(light[key], light_value, "{key}");
            assert_eq!(dark[key], dark_value, "{key}");
        }
    }

    #[test]
    fn the_foam_is_the_webs() {
        assert_eq!(foam(false), "#ffffff");
        assert_eq!(foam(true), "#bcd3dd");
    }

    #[test]
    fn the_ski_sky_colours_are_the_palette() {
        for dark in [false, true] {
            let sky = sky_palette(Sport::Skierg, dark);
            let json = sky_colors(Sport::Skierg, dark);
            assert_eq!(json["zenith"], sky.zenith);
            assert_eq!(json["horizon"], sky.horizon);
            assert_eq!(json["ground"], sky.ground);
            assert_eq!(json["sun"], sky.sun);
        }
        assert_eq!(sky_colors(Sport::Skierg, false)["horizon"], "#dcecf5");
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

    /// Returns 1 f32 ULP at `value`.
    fn f32_ulp(value: f32) -> f64 {
        let next = f32::from_bits(value.to_bits() + 1);
        (f64::from(next) - f64::from(value)).abs()
    }

    #[test]
    fn the_pinned_sun_angles_follow_the_offsets() {
        // The limit is 1 ULP and not 0.5 ULP, because the sky bake used the
        // Linux `atan2f`.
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
