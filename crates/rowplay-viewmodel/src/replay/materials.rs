// SPDX-License-Identifier: GPL-3.0-or-later
//! The replay material roles and their colour sources.
//!
//! The V3 pack has one neutral placeholder material, without the product
//! colours. [`MaterialRole`] has the 11 `replayMaterialRole` values of the
//! pack and four more surface roles of the athlete.
//! Each role gives a `Theme.qml` token key or, for lane paint, the venue
//! palette in [`super::palette`].
//!
//! QML binds `Theme[spec.theme_key]`. Do not write a hex literal for a
//! material colour in `qml/`.

/// A material role of the replay renderer. A role serializes as its id, for
/// example `athlete-skin`, which is the GLB material name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MaterialRole {
    /// V3 `athlete-skin`.
    AthleteSkin,
    /// V3 `athlete-fabric`.
    AthleteFabric,
    /// V3 `athlete-hair`.
    AthleteHair,
    /// V3 `athlete-footwear`.
    AthleteFootwear,
    /// V3 `equipment-painted`, the lane paint of the sport.
    EquipmentPainted,
    /// V3 `equipment-dark`.
    EquipmentDark,
    /// V3 `equipment-light`.
    EquipmentLight,
    /// V3 `equipment-metal`.
    EquipmentMetal,
    /// V3 `equipment-rubber`.
    EquipmentRubber,
    /// V3 `equipment-grip`.
    EquipmentGrip,
    /// V3 `equipment-trim`.
    EquipmentTrim,
    /// Athlete surface `athlete-shorts`.
    AthleteShorts,
    /// Athlete surface `athlete-trim`.
    AthleteTrim,
    /// Athlete surface `athlete-eye`.
    AthleteEye,
    /// Athlete surface `athlete-face-detail`.
    AthleteFaceDetail,
}

/// All the roles: the V3 roles in pack order, then the athlete surfaces.
pub const ALL_ROLES: [MaterialRole; 15] = [
    MaterialRole::AthleteSkin,
    MaterialRole::AthleteFabric,
    MaterialRole::AthleteHair,
    MaterialRole::AthleteFootwear,
    MaterialRole::EquipmentPainted,
    MaterialRole::EquipmentDark,
    MaterialRole::EquipmentLight,
    MaterialRole::EquipmentMetal,
    MaterialRole::EquipmentRubber,
    MaterialRole::EquipmentGrip,
    MaterialRole::EquipmentTrim,
    MaterialRole::AthleteShorts,
    MaterialRole::AthleteTrim,
    MaterialRole::AthleteEye,
    MaterialRole::AthleteFaceDetail,
];

/// The 11 roles that a mesh of the V3 pack can declare.
#[cfg(test)]
const V3_ROLES: [MaterialRole; 11] = [
    MaterialRole::AthleteSkin,
    MaterialRole::AthleteFabric,
    MaterialRole::AthleteHair,
    MaterialRole::AthleteFootwear,
    MaterialRole::EquipmentPainted,
    MaterialRole::EquipmentDark,
    MaterialRole::EquipmentLight,
    MaterialRole::EquipmentMetal,
    MaterialRole::EquipmentRubber,
    MaterialRole::EquipmentGrip,
    MaterialRole::EquipmentTrim,
];

/// The opacity of the ghost equipment and effects. The body of a ghost
/// athlete stays opaque.
pub(crate) const GHOST_EQUIPMENT_OPACITY: f32 = 0.45;

impl MaterialRole {
    /// Parses a `replayMaterialRole` id from a glTF extras string.
    #[must_use]
    pub(crate) fn from_id(id: &str) -> Option<Self> {
        ALL_ROLES.into_iter().find(|role| role.as_id() == id)
    }

    /// Returns the id, as the packs write it.
    #[must_use]
    pub const fn as_id(self) -> &'static str {
        match self {
            Self::AthleteSkin => "athlete-skin",
            Self::AthleteFabric => "athlete-fabric",
            Self::AthleteHair => "athlete-hair",
            Self::AthleteFootwear => "athlete-footwear",
            Self::EquipmentPainted => "equipment-painted",
            Self::EquipmentDark => "equipment-dark",
            Self::EquipmentLight => "equipment-light",
            Self::EquipmentMetal => "equipment-metal",
            Self::EquipmentRubber => "equipment-rubber",
            Self::EquipmentGrip => "equipment-grip",
            Self::EquipmentTrim => "equipment-trim",
            Self::AthleteShorts => "athlete-shorts",
            Self::AthleteTrim => "athlete-trim",
            Self::AthleteEye => "athlete-eye",
            Self::AthleteFaceDetail => "athlete-face-detail",
        }
    }

    /// Returns true if a mesh of the V3 rig pack can declare this role.
    #[must_use]
    pub(crate) const fn is_v3(self) -> bool {
        matches!(
            self,
            Self::AthleteSkin
                | Self::AthleteFabric
                | Self::AthleteHair
                | Self::AthleteFootwear
                | Self::EquipmentPainted
                | Self::EquipmentDark
                | Self::EquipmentLight
                | Self::EquipmentMetal
                | Self::EquipmentRubber
                | Self::EquipmentGrip
                | Self::EquipmentTrim
        )
    }

    /// Returns the material parameters of this role.
    #[must_use]
    pub const fn spec(self) -> RoleSpec {
        match self {
            Self::AthleteSkin => RoleSpec {
                theme_key: Some("replaySkin"),
                venue: false,
                metalness: 0.0,
                roughness: 0.55,
            },
            Self::AthleteFabric => RoleSpec {
                theme_key: Some("replayFabric"),
                venue: false,
                metalness: 0.0,
                roughness: 0.8,
            },
            Self::AthleteHair => RoleSpec {
                theme_key: Some("replayHair"),
                venue: false,
                metalness: 0.0,
                roughness: 0.45,
            },
            Self::AthleteFootwear => RoleSpec {
                theme_key: Some("replayFootwear"),
                venue: false,
                metalness: 0.0,
                roughness: 0.6,
            },
            Self::AthleteShorts => RoleSpec {
                theme_key: Some("replayShorts"),
                venue: false,
                metalness: 0.0,
                roughness: 0.8,
            },
            Self::AthleteTrim => RoleSpec {
                theme_key: Some("replayTrim"),
                venue: false,
                metalness: 0.1,
                roughness: 0.4,
            },
            Self::AthleteEye => RoleSpec {
                theme_key: Some("replayEye"),
                venue: false,
                metalness: 0.0,
                roughness: 0.15,
            },
            Self::AthleteFaceDetail => RoleSpec {
                theme_key: Some("replayFaceDetail"),
                venue: false,
                metalness: 0.0,
                roughness: 0.6,
            },
            Self::EquipmentPainted => RoleSpec {
                theme_key: None,
                venue: true,
                metalness: 0.05,
                roughness: 0.35,
            },
            Self::EquipmentDark => RoleSpec {
                theme_key: Some("replayEquipmentDark"),
                venue: false,
                metalness: 0.2,
                roughness: 0.5,
            },
            Self::EquipmentLight => RoleSpec {
                theme_key: Some("replayEquipmentLight"),
                venue: false,
                metalness: 0.1,
                roughness: 0.4,
            },
            Self::EquipmentMetal => RoleSpec {
                theme_key: Some("replayEquipmentMetal"),
                venue: false,
                metalness: 0.9,
                roughness: 0.25,
            },
            Self::EquipmentRubber => RoleSpec {
                theme_key: Some("replayEquipmentRubber"),
                venue: false,
                metalness: 0.0,
                roughness: 0.9,
            },
            Self::EquipmentGrip => RoleSpec {
                theme_key: Some("replayEquipmentGrip"),
                venue: false,
                metalness: 0.0,
                roughness: 0.85,
            },
            Self::EquipmentTrim => RoleSpec {
                theme_key: Some("replayEquipmentTrim"),
                venue: false,
                metalness: 0.3,
                roughness: 0.4,
            },
        }
    }
}

/// The material parameters of one role.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoleSpec {
    /// The `Theme.qml` colour property. `None` if the colour is the lane
    /// paint from [`super::palette`].
    pub theme_key: Option<&'static str>,
    /// True for the lane paint, which uses the venue colour of the sport.
    pub venue: bool,
    /// The metalness, 0 to 1.
    pub metalness: f32,
    /// The roughness, 0 to 1.
    pub roughness: f32,
}

impl RoleSpec {
    /// Returns the opacity of this role on a ghost.
    #[must_use]
    pub fn ghost_opacity(self, role: MaterialRole) -> f32 {
        if role.is_v3()
            && !matches!(
                role,
                MaterialRole::AthleteSkin
                    | MaterialRole::AthleteFabric
                    | MaterialRole::AthleteHair
                    | MaterialRole::AthleteFootwear
            )
        {
            GHOST_EQUIPMENT_OPACITY
        } else {
            1.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::glb;

    #[test]
    fn ids_round_trip_and_match_the_v3_pack_order() {
        for (role, id) in V3_ROLES.iter().zip(glb::V3_MATERIAL_ROLES) {
            assert_eq!(role.as_id(), id);
            assert_eq!(MaterialRole::from_id(id), Some(*role));
        }
        assert_eq!(ALL_ROLES.len(), 15);
        assert!(MaterialRole::from_id("athlete-shorts").is_some());
        assert!(MaterialRole::from_id("nope").is_none());
    }

    #[test]
    fn every_role_resolves_to_a_theme_key_or_the_venue_palette() {
        for role in ALL_ROLES {
            let spec = role.spec();
            assert!(
                spec.theme_key.is_some() ^ spec.venue,
                "{role:?} must resolve to exactly one colour source"
            );
            assert!((0.0..=1.0).contains(&spec.metalness));
            assert!((0.0..=1.0).contains(&spec.roughness));
        }
    }

    #[test]
    fn theme_keys_exist_in_theme_qml() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("qml")
            .join("RowPlay")
            .join("Theme.qml");
        let theme = std::fs::read_to_string(&path).expect("Theme.qml");
        for role in ALL_ROLES {
            let Some(key) = role.spec().theme_key else {
                continue;
            };
            assert!(
                theme.contains(&format!("property color {key}:")),
                "Theme.qml is missing the replay material token {key} (role {role:?})"
            );
        }
    }

    #[test]
    fn ghosts_keep_the_athlete_opaque() {
        for role in ALL_ROLES {
            let opacity = role.spec().ghost_opacity(role);
            if matches!(
                role,
                MaterialRole::AthleteSkin
                    | MaterialRole::AthleteFabric
                    | MaterialRole::AthleteHair
                    | MaterialRole::AthleteFootwear
                    | MaterialRole::AthleteShorts
                    | MaterialRole::AthleteTrim
                    | MaterialRole::AthleteEye
                    | MaterialRole::AthleteFaceDetail
            ) {
                assert_eq!(opacity, 1.0, "{role:?} skin stays opaque as a ghost");
            } else {
                assert_eq!(opacity, GHOST_EQUIPMENT_OPACITY, "{role:?}");
            }
        }
    }

    #[test]
    fn a_role_serialises_as_its_id() {
        for role in ALL_ROLES {
            let json = serde_json::to_string(&role).expect("serialise");
            assert_eq!(json, format!("\"{}\"", role.as_id()));
            assert_eq!(serde_json::from_str::<MaterialRole>(&json).ok(), Some(role));
        }
    }
}
