// SPDX-License-Identifier: GPL-3.0-or-later
//! The outfit of the athlete in each sport (ADR 0026).
//!
//! An outfit region is a GLB material and primitive of the athlete mesh,
//! with the name [`OutfitRegion::as_id`]. It has no material at run time.
//! The scene draws it with the material of the role that
//! [`OutfitRegion::role`] gives for the sport.

use rowplay_core::models::Sport;

use super::materials::MaterialRole;

/// A part of the athlete surface whose material role changes with the sport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

/// The outfit regions, in the order of the athlete material slots after
/// the eight roles.
pub const OUTFIT_REGIONS: [OutfitRegion; 8] = [
    OutfitRegion::UpperSleeve,
    OutfitRegion::LowerSleeve,
    OutfitRegion::Hand,
    OutfitRegion::ThighHem,
    OutfitRegion::Thigh,
    OutfitRegion::LowerLeg,
    OutfitRegion::HeadbandBrow,
    OutfitRegion::HeadbandHair,
];

impl OutfitRegion {
    /// Returns the GLB material name of the region.
    #[must_use]
    pub const fn as_id(self) -> &'static str {
        match self {
            Self::UpperSleeve => "athlete-region-upper-sleeve",
            Self::LowerSleeve => "athlete-region-lower-sleeve",
            Self::Hand => "athlete-region-hand",
            Self::ThighHem => "athlete-region-thigh-hem",
            Self::Thigh => "athlete-region-thigh",
            Self::LowerLeg => "athlete-region-lower-leg",
            Self::HeadbandBrow => "athlete-region-headband-brow",
            Self::HeadbandHair => "athlete-region-headband-hair",
        }
    }

    /// Returns the region that a GLB material name names, if any.
    #[must_use]
    pub(crate) fn from_id(id: &str) -> Option<Self> {
        OUTFIT_REGIONS
            .into_iter()
            .find(|region| region.as_id() == id)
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
        for region in OUTFIT_REGIONS {
            assert_eq!(OutfitRegion::from_id(region.as_id()), Some(region));
            assert!(MaterialRole::from_id(region.as_id()).is_none());
            for sport in Sport::ALL {
                assert!(MATERIAL_ROLES.contains(&region.role(sport)), "{region:?}");
            }
        }
    }

    #[test]
    fn the_three_outfits() {
        use MaterialRole::{AthleteFabric, AthleteHair, AthleteShorts, AthleteSkin, AthleteTrim};
        let worn = |sport| OUTFIT_REGIONS.map(|region| region.role(sport));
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
