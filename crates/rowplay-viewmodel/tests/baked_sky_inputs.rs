// SPDX-License-Identifier: GPL-3.0-or-later
//! The baked SkiErg and BikeErg skies (issue #67, ADR 0016) were generated
//! from this crate's palette: `tools/blender/sport_skies.py` holds the
//! inputs Qt's `ProceduralSkyTextureData` would take at run time, and
//! `tools/blender/build_all.py` records them in the authored pack's
//! `MANIFEST.json`. This test fails when the palette and the recorded inputs
//! disagree, which means the committed skies are stale: regenerate them with
//! `cargo xtask blender sport-skies` (tools/blender/README.md).

#![warn(clippy::shadow_unrelated)]

use std::path::Path;

use rowplay_core::models::Sport;
use rowplay_viewmodel::replay::palette;

#[test]
fn the_baked_sport_skies_match_the_palette() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/replay/authored/MANIFEST.json");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("authored manifest"))
            .expect("manifest JSON");
    let skies = manifest["sportSkies"]["skies"]
        .as_object()
        .expect("sportSkies.skies");
    let mut seen = Vec::new();
    for (name, sky) in skies {
        let sport = match sky["sport"].as_str() {
            Some("ski") => Sport::Skierg,
            Some("bike") => Sport::Bike,
            other => panic!("{name}: unexpected sport {other:?}"),
        };
        let dark = match sky["scheme"].as_str() {
            Some("light") => false,
            Some("dark") => true,
            other => panic!("{name}: unexpected scheme {other:?}"),
        };
        let tag = if sport == Sport::Skierg {
            "ski"
        } else {
            "bike"
        };
        let scheme = if dark { "dark" } else { "light" };
        assert_eq!(name, &format!("sky-{tag}-{scheme}"), "file name");
        let colors = palette::sky_palette(sport, dark);
        assert_eq!(sky["skyTop"].as_str(), Some(colors.zenith), "{name} skyTop");
        assert_eq!(
            sky["skyHorizon"].as_str(),
            Some(colors.horizon),
            "{name} skyHorizon"
        );
        assert_eq!(sky["ground"].as_str(), Some(colors.ground), "{name} ground");
        assert_eq!(sky["sun"].as_str(), Some(colors.sun), "{name} sun");
        // The replay handed Qt these as f32; the manifest records each
        // f32's shortest decimal, which reads back to the same f32.
        #[allow(clippy::cast_possible_truncation)]
        let latitude = sky["sunLatitude"].as_f64().expect("sunLatitude") as f32;
        #[allow(clippy::cast_possible_truncation)]
        let longitude = sky["sunLongitude"].as_f64().expect("sunLongitude") as f32;
        assert_eq!(
            latitude.to_bits(),
            palette::sun_elevation_degrees(sport).to_bits(),
            "{name} sunLatitude"
        );
        assert_eq!(
            longitude.to_bits(),
            palette::sun_azimuth_degrees(sport).to_bits(),
            "{name} sunLongitude"
        );
        seen.push(name.clone());
    }
    seen.sort();
    assert_eq!(
        seen,
        [
            "sky-bike-dark",
            "sky-bike-light",
            "sky-ski-dark",
            "sky-ski-light"
        ],
        "one baked sky per sport and scheme besides the rower's"
    );
}
