// SPDX-License-Identifier: GPL-3.0-or-later
//! The outfit of the athlete in each sport (ADR 0026).
//!
//! An outfit region is a GLB material and primitive of the athlete mesh,
//! with the name that its `&'static str` conversion gives. It has no
//! material at run time. The scene draws it with the material of the role that
//! [`OutfitRegion::role`] gives for the sport.

use rowplay_core::models::Sport;

use super::materials::MaterialRole;
use strum::VariantArray as _;

/// A part of the athlete surface whose material role changes with the sport.
/// `<&str>::from` gives the GLB material name, for example
/// `athlete-region-upper-sleeve`. `VARIANTS` has the regions in the order of
/// the athlete material slots after the eight roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, strum::IntoStaticStr, strum::VariantArray)]
#[strum(serialize_all = "kebab-case", prefix = "athlete-region-")]
pub enum OutfitRegion {
    /// From the armhole to the hem of the short sleeve at mid-biceps.
    UpperSleeve,
    /// From the hem of the short sleeve to the wrist.
    LowerSleeve,
    /// The hand, from the wrist.
    Hand,
    /// The band of the leg hem of the rowing suit, at mid-thigh.
    ThighHem,
    /// From the leg hem of the rowing suit to above the knee.
    Thigh,
    /// From above the knee to the shoe.
    LowerLeg,
    /// The part of the headband on the brow and the temples.
    HeadbandBrow,
    /// The part of the headband on the hair.
    HeadbandHair,
}

impl OutfitRegion {
    /// Returns the region that a GLB material name names, if any.
    #[must_use]
    pub(crate) fn from_id(id: &str) -> Option<Self> {
        Self::VARIANTS
            .iter()
            .copied()
            .find(|region| <&str>::from(region) == id)
    }

    /// Returns the material role that draws the region in `sport`.
    #[must_use]
    pub const fn role(self, sport: Sport) -> MaterialRole {
        use MaterialRole::{AthleteFabric, AthleteHair, AthleteShorts, AthleteSkin, AthleteTrim};
        match (self, sport) {
            (Self::UpperSleeve, Sport::Skierg | Sport::Bike)
            | (Self::LowerSleeve, Sport::Skierg) => AthleteFabric,
            (Self::Hand | Self::LowerLeg, Sport::Skierg)
            | (Self::ThighHem | Self::Thigh, Sport::Skierg | Sport::Bike) => AthleteShorts,
            (Self::HeadbandBrow | Self::HeadbandHair, Sport::Skierg)
            | (Self::ThighHem, Sport::Rower) => AthleteTrim,
            (Self::HeadbandHair, Sport::Rower | Sport::Bike) => AthleteHair,
            (
                Self::UpperSleeve | Self::LowerSleeve | Self::Hand | Self::Thigh | Self::LowerLeg,
                Sport::Rower,
            )
            | (Self::LowerSleeve | Self::Hand | Self::LowerLeg, Sport::Bike)
            | (Self::HeadbandBrow, Sport::Rower | Sport::Bike) => AthleteSkin,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::athlete::MATERIAL_ROLES;
    use super::*;

    #[test]
    fn every_region_takes_an_athlete_role_in_every_sport() {
        for &region in OutfitRegion::VARIANTS {
            assert_eq!(OutfitRegion::from_id(<&str>::from(region)), Some(region));
            assert!(<&str>::from(region).parse::<MaterialRole>().ok().is_none());
            for &sport in Sport::VARIANTS {
                assert!(MATERIAL_ROLES.contains(&region.role(sport)), "{region:?}");
            }
        }
    }

    #[test]
    fn the_three_outfits() {
        use MaterialRole::{AthleteFabric, AthleteHair, AthleteShorts, AthleteSkin, AthleteTrim};
        let worn = |sport| {
            OutfitRegion::VARIANTS
                .iter()
                .map(|region| region.role(sport))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            worn(Sport::Rower),
            [
                AthleteSkin,
                AthleteSkin,
                AthleteSkin,
                AthleteTrim,
                AthleteSkin,
                AthleteSkin,
                AthleteSkin,
                AthleteHair
            ]
        );
        assert_eq!(
            worn(Sport::Skierg),
            [
                AthleteFabric,
                AthleteFabric,
                AthleteShorts,
                AthleteShorts,
                AthleteShorts,
                AthleteShorts,
                AthleteTrim,
                AthleteTrim
            ]
        );
        assert_eq!(
            worn(Sport::Bike),
            [
                AthleteFabric,
                AthleteSkin,
                AthleteSkin,
                AthleteShorts,
                AthleteShorts,
                AthleteSkin,
                AthleteSkin,
                AthleteHair
            ]
        );
    }
}
