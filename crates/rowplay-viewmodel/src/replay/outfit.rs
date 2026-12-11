// SPDX-License-Identifier: GPL-3.0-or-later
//! What the athlete wears in each sport (ADR 0026).
//!
//! The athlete is one mesh. Its eight material roles ([`super::athlete::MATERIAL_ROLES`])
//! are drawn the same in every sport. The parts a garment covers in one
//! sport and leaves bare in another are its outfit regions: each is one more
//! GLB material and primitive, named by [`OutfitRegion::as_id`], and has no
//! material of its own at run time. It is drawn with the material of the
//! role [`OutfitRegion::role`] gives for the sport, so it takes that role's
//! colour, its authored PBR values and its ghost opacity.
//!
//! - RowErg: a sleeveless suit that ends at mid-thigh.
//! - SkiErg: a cross-country race suit with long sleeves and full-length
//!   legs, thin gloves and a headband.
//! - BikeErg: a short-sleeved jersey and bib shorts that end above the knee.

use rowplay_core::models::Sport;

use super::materials::MaterialRole;

/// A part of the athlete's surface whose material role depends on the sport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutfitRegion {
    /// From the armhole to the short sleeve's hem at mid-biceps.
    UpperSleeve,
    /// From the short sleeve's hem to the wrist.
    LowerSleeve,
    /// The hand, from the wrist.
    Hand,
    /// The rowing suit's leg hem band at mid-thigh.
    ThighHem,
    /// From the rowing suit's leg hem to the bib shorts' hem above the knee.
    Thigh,
    /// From above the knee to the shoe.
    LowerLeg,
    /// The headband's part on the brow and temples.
    HeadbandBrow,
    /// The headband's part on the hair.
    HeadbandHair,
}

/// Every outfit region, in the order of the athlete's material slots after
/// its eight roles.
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
    /// The region's GLB material name.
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

    /// The region a GLB material name gives, if it names one.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        OUTFIT_REGIONS
            .into_iter()
            .find(|region| region.as_id() == id)
    }

    /// The material role the region is drawn with in `sport`.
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
        // Sleeveless, to mid-thigh.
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
        // Long sleeves, full-length legs, gloves and a headband.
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
        // Short sleeves, to above the knee.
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
