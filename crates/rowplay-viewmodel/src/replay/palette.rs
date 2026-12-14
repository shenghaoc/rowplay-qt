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
/// The SkiErg sky (`ski-sky.frag`) draws the formula of the Qt procedural
/// sky from these inputs at run time (ADR 0016). The BikeErg hall has no
/// sky: its `horizon` is the clear colour behind the open side of the hall
/// and of the hall probe, and its `sun` is the colour of the key light.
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

/// The colours of the authored structures of a venue (`SkiDressing.qml`,
/// `BikeDressing.qml`). The rowing structures have `RowingStyle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DressingPalette {
    /// The tint of the vertex colours. Blue hour makes it cooler and darker.
    pub tint: &'static str,
    /// The emission of the windows and of the screens. Black when the scheme
    /// lights nothing.
    pub glow: &'static str,
    /// The emission of the lamps, the displays and the clocks, which are lit
    /// in both schemes.
    pub lamp: &'static str,
}

/// Returns the colours of the structures of a sport, or `None` for the
/// RowErg, whose structures take their colours from `RowingStyle`.
#[must_use]
pub fn dressing_palette(sport: Sport, dark: bool) -> Option<DressingPalette> {
    let tint = if dark { "#b3bfde" } else { "#ffffff" };
    match sport {
        Sport::Rower => None,
        // Warm windows at blue hour, as the rowing windows.
        Sport::Skierg => Some(DressingPalette {
            tint,
            glow: if dark { "#ffb361" } else { "#000000" },
            lamp: "#fff2d1",
        }),
        // The scoreboard screen glows blue at blue hour.
        Sport::Bike => Some(DressingPalette {
            tint,
            glow: if dark { "#334d73" } else { "#000000" },
            lamp: "#ffd18c",
        }),
    }
}

/// Returns the colours of the structures of the SkiErg and the BikeErg as
/// JSON, by sport (`skierg` and `bike`): `tint`, `glow` and `lamp`, for
/// `SkiDressing.qml` and `BikeDressing.qml`. Each scene reads its own sport,
/// thus a sport change leaves the value of the other scene as it is. The
/// RowErg has no entry.
#[must_use]
pub fn dressing_colors(dark: bool) -> serde_json::Value {
    let entry = |sport| {
        let palette = dressing_palette(sport, dark).expect("a sport with structure colours");
        serde_json::json!({
            "tint": palette.tint,
            "glow": palette.glow,
            "lamp": palette.lamp,
        })
    };
    serde_json::json!({
        "skierg": entry(Sport::Skierg),
        "bike": entry(Sport::Bike),
    })
}

/// Returns the position of the key light from its target, in metres. The
/// scene points a `DirectionalLight` from this offset at the shadow target.
///
/// The BikeErg key light is the light of the hall's roof: it is almost
/// vertical (approximately 80° above the floor), thus the shadow falls
/// below the rider.
#[must_use]
pub fn sun_offset(sport: Sport) -> [f32; 3] {
    match sport {
        Sport::Rower => [-22.0, 18.0, 14.0],
        Sport::Skierg => [16.0, 28.0, 10.0],
        Sport::Bike => [2.0, 20.0, -3.0],
    }
}

/// Returns the colour of the BikeErg hall's haze: a faint warm grey with
/// the luminance of the hall's sky horizon (`VenuePalette::sky_horizon`).
/// It is the colour of the fog and of the open side of the hall.
#[must_use]
pub fn hall_haze(dark: bool) -> &'static str {
    if dark { "#524e48" } else { "#dad4ca" }
}

/// The height of the key-light target above the ground plane, in metres.
pub const SHADOW_TARGET_HEIGHT: f32 = 0.55;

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
    fn the_dressing_colours_follow_the_sport_and_scheme() {
        assert!(dressing_palette(Sport::Rower, false).is_none());
        for dark in [false, true] {
            let json = dressing_colors(dark);
            assert!(
                json.get("rower").is_none(),
                "RowingStyle has the rowing colours"
            );
            for (key, sport) in [("skierg", Sport::Skierg), ("bike", Sport::Bike)] {
                let palette = dressing_palette(sport, dark).expect("structure colours");
                for (name, colour) in [
                    ("tint", palette.tint),
                    ("glow", palette.glow),
                    ("lamp", palette.lamp),
                ] {
                    assert_eq!(json[key][name], colour, "{key} {dark} {name}");
                    assert!(
                        colour.len() == 7
                            && colour.starts_with('#')
                            && colour[1..].bytes().all(|b| b.is_ascii_hexdigit()),
                        "{key} {dark} {name}: {colour}"
                    );
                }
                // The lamps are lit in both schemes. The windows and the
                // screens glow only at blue hour.
                assert_ne!(palette.lamp, "#000000", "{key}");
                assert_eq!(palette.glow == "#000000", !dark, "{key}");
            }
        }
        assert_eq!(dressing_colors(false)["skierg"]["tint"], "#ffffff");
        assert_eq!(dressing_colors(true)["bike"]["tint"], "#b3bfde");
        assert_eq!(dressing_colors(true)["skierg"]["glow"], "#ffb361");
        assert_eq!(dressing_colors(true)["bike"]["glow"], "#334d73");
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
    fn the_outdoor_key_lights_are_the_web_constants() {
        assert_eq!(sun_offset(Sport::Rower), [-22.0, 18.0, 14.0]);
        assert_eq!(sun_offset(Sport::Skierg), [16.0, 28.0, 10.0]);
        assert_eq!(SHADOW_TARGET_HEIGHT, 0.55);
    }

    #[test]
    fn the_hall_key_light_is_almost_vertical() {
        let [x, y, z] = sun_offset(Sport::Bike).map(f64::from);
        let elevation = (y / (x * x + z * z).sqrt()).atan().to_degrees();
        assert!((70.0..=85.0).contains(&elevation), "{elevation}");
    }

    #[test]
    fn the_hall_haze_is_a_warm_grey() {
        for dark in [false, true] {
            let hex = hall_haze(dark);
            let channel = |i: usize| u8::from_str_radix(&hex[1 + 2 * i..3 + 2 * i], 16).unwrap();
            let (r, g, b) = (channel(0), channel(1), channel(2));
            assert!(r >= g && g >= b, "{hex}");
            assert!(r > b && r - b < 24, "{hex}");
        }
    }

    #[test]
    fn paints_stay_distinct_for_live_and_ghost() {
        for dark in [false, true] {
            assert_ne!(live_paint(dark), ghost_paint(dark));
        }
    }
}
