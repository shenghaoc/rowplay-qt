// SPDX-License-Identifier: GPL-3.0-or-later
//! Resolves `RenderQuality` and a sport to plain scene settings for QML.
//! The texture sets agree with `assets/replay/environments/README.md`.

use rowplay_core::models::Sport;
use rowplay_core::replay::quality::{QualityBudgets, RenderQuality};

/// The scene settings for one tier and one sport.
#[derive(Debug, Clone, PartialEq)]
pub struct TierSettings {
    /// `true` if the directional light casts shadows.
    pub shadows: bool,
    /// The shadow map size, or 0 without shadows.
    pub shadow_map_size: u16,
    /// The MSAA sample count.
    pub msaa_samples: u8,
    /// `true` if the scene uses specular anti-aliasing (the rower only).
    pub specular_aa: bool,
    /// The directories of the environment texture sets to load.
    pub texture_sets: Vec<&'static str>,
    /// `true` if the scene binds OpenGL normal maps (Ultra only).
    pub normal_maps: bool,
    /// The entity budgets from `RenderQuality::budgets()`.
    pub budgets: QualityBudgets,
}

/// Returns the scene settings for a quality tier and a sport.
#[must_use]
pub fn tier_settings(quality: RenderQuality, sport: Sport) -> TierSettings {
    let budgets = quality.budgets();
    let (shadows, shadow_map_size, msaa_samples) = match quality {
        RenderQuality::Low => (false, 0, 0),
        RenderQuality::Medium => (false, 0, 2),
        RenderQuality::High => (true, 1024, 4),
        RenderQuality::Ultra => (true, 2048, 4),
    };
    let normal_maps = quality == RenderQuality::Ultra;
    let specular_aa = sport == Sport::Rower;
    let texture_sets = texture_sets_for(quality, sport);
    TierSettings {
        shadows,
        shadow_map_size,
        msaa_samples,
        specular_aa,
        texture_sets,
        normal_maps,
        budgets,
    }
}

fn texture_sets_for(quality: RenderQuality, sport: Sport) -> Vec<&'static str> {
    match quality {
        RenderQuality::Low | RenderQuality::Medium => Vec::new(),
        RenderQuality::High => high_sets(sport),
        RenderQuality::Ultra => ultra_sets(sport),
    }
}

/// Returns the High sets (diffuse and roughness maps).
fn high_sets(sport: Sport) -> Vec<&'static str> {
    match sport {
        Sport::Rower => vec![
            "aerial-grass-rock",
            "forrest-ground-01",
            "dry-river-pebbles",
            "leafy-grass",
            "forest-leaves-04",
            "bark-brown-01",
            "brown-planks-03",
            "cobblestone-floor-03",
        ],
        Sport::Skierg => vec!["snow-02", "rock-01", "bark-brown-01", "forest-leaves-04"],
        Sport::Bike => vec![
            "brushed-concrete-2",
            "concrete-floor-painted",
            "brown-planks-03",
            "wood-floor",
        ],
    }
}

/// Returns the Ultra sets: the High sets with normal maps.
fn ultra_sets(sport: Sport) -> Vec<&'static str> {
    let mut sets = high_sets(sport);
    if sport == Sport::Skierg {
        sets.push("brown-planks-03"); // Ultra-only spectator terrace
    }
    sets
}

/// Returns the tier settings as JSON for the QML scene.
#[must_use]
pub fn tier_settings_json(quality: RenderQuality, sport: Sport) -> serde_json::Value {
    let ts = tier_settings(quality, sport);
    serde_json::json!({
        "shadows": ts.shadows,
        "shadowMapSize": ts.shadow_map_size,
        "msaaSamples": ts.msaa_samples,
        "specularAa": ts.specular_aa,
        "textureSets": ts.texture_sets,
        "normalMaps": ts.normal_maps,
        "buoysPerRing": ts.budgets.buoys_per_ring,
        "laneMarkerCount": ts.budgets.lane_marker_count,
        "wakeCap": ts.budgets.wake_entry_capacity_per_participant,
        "sprayCap": ts.budgets.spray_particle_capacity,
        "sprayPerCatch": ts.budgets.spray_droplets_per_side_per_catch,
        "targetFrameRate": ts.budgets.target_frame_rate,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The counts agree with the README.
    #[test]
    fn texture_set_counts_match_the_readme() {
        assert_eq!(high_sets(Sport::Rower).len(), 8);
        assert_eq!(ultra_sets(Sport::Rower).len(), 8);
        assert_eq!(high_sets(Sport::Skierg).len(), 4);
        assert_eq!(ultra_sets(Sport::Skierg).len(), 5);
        assert_eq!(high_sets(Sport::Bike).len(), 4);
        assert_eq!(ultra_sets(Sport::Bike).len(), 4);
    }

    #[test]
    fn low_and_medium_load_no_textures() {
        for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
            assert!(
                tier_settings(RenderQuality::Low, sport)
                    .texture_sets
                    .is_empty()
            );
            assert!(
                tier_settings(RenderQuality::Medium, sport)
                    .texture_sets
                    .is_empty()
            );
        }
    }

    #[test]
    fn shadows_only_at_high_and_ultra() {
        for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
            assert!(!tier_settings(RenderQuality::Low, sport).shadows);
            assert!(!tier_settings(RenderQuality::Medium, sport).shadows);
            assert!(tier_settings(RenderQuality::High, sport).shadows);
            assert!(tier_settings(RenderQuality::Ultra, sport).shadows);
        }
    }

    #[test]
    fn normal_maps_only_at_ultra() {
        for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
            assert!(!tier_settings(RenderQuality::High, sport).normal_maps);
            assert!(tier_settings(RenderQuality::Ultra, sport).normal_maps);
        }
    }

    #[test]
    fn shadow_map_sizes() {
        let s = tier_settings(RenderQuality::High, Sport::Rower);
        assert_eq!(s.shadow_map_size, 1024);
        let ultra = tier_settings(RenderQuality::Ultra, Sport::Rower);
        assert_eq!(ultra.shadow_map_size, 2048);
    }

    #[test]
    fn msaa_samples_per_tier() {
        assert_eq!(
            tier_settings(RenderQuality::Low, Sport::Rower).msaa_samples,
            0
        );
        assert_eq!(
            tier_settings(RenderQuality::Medium, Sport::Rower).msaa_samples,
            2
        );
        assert_eq!(
            tier_settings(RenderQuality::High, Sport::Rower).msaa_samples,
            4
        );
        assert_eq!(
            tier_settings(RenderQuality::Ultra, Sport::Rower).msaa_samples,
            4
        );
    }

    #[test]
    fn specular_aa_only_for_the_rower_at_every_tier() {
        for quality in [
            RenderQuality::Low,
            RenderQuality::Medium,
            RenderQuality::High,
            RenderQuality::Ultra,
        ] {
            assert!(tier_settings(quality, Sport::Rower).specular_aa);
            assert!(!tier_settings(quality, Sport::Skierg).specular_aa);
            assert!(!tier_settings(quality, Sport::Bike).specular_aa);
        }
    }

    #[test]
    fn every_texture_set_directory_exists() {
        // The test does nothing if the working directory has no assets.
        let assets_dir = std::path::Path::new("assets/replay/environments");
        if !assets_dir.exists() {
            return;
        }
        for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
            for quality in [RenderQuality::High, RenderQuality::Ultra] {
                for set in &tier_settings(quality, sport).texture_sets {
                    assert!(
                        assets_dir.join(set).is_dir(),
                        "texture set directory {set} does not exist under {}/",
                        assets_dir.display()
                    );
                }
            }
        }
    }

    #[test]
    fn tier_json_carries_all_fields() {
        let j = tier_settings_json(RenderQuality::High, Sport::Rower);
        assert_eq!(j["shadows"], true);
        assert_eq!(j["shadowMapSize"], 1024);
        assert_eq!(j["msaaSamples"], 4);
        assert_eq!(j["specularAa"], true);
        assert_eq!(j["textureSets"].as_array().unwrap().len(), 8);
        assert_eq!(j["normalMaps"], false);
        assert_eq!(j["buoysPerRing"], 22);
    }
}
