// SPDX-License-Identifier: GPL-3.0-or-later
//! The facts of the baked SkiErg venue that its GLBs do not contain: the
//! shadow roles and the height changes that the course needs. build.rs
//! writes them into the generated venue QML ([`super::venue_qml`]). Only the
//! caster set of the replay bench is read at run time
//! (`Replay.venueCasters`).

/// The mesh casts the shadow of the key light.
pub(crate) const SHADOW_CASTS: u8 = 1;
/// The mesh receives the shadow of the key light.
pub(crate) const SHADOW_RECEIVES: u8 = 2;

/// The venue meshes that cast a shadow. `#` replaces an index.
const SHADOW_CASTERS: &[&str] = &["environment:skierg:piste-poles"];

/// The casters that are one instanced mesh of many thin posts.
const POST_CASTERS: &[&str] = &["environment:skierg:piste-poles"];

/// A subset of `SHADOW_CASTERS`. The replay bench selects one to measure
/// the cost of the venue casters (CONTRIBUTING.md, "The replay bench").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VenueCasters {
    /// All of `SHADOW_CASTERS`.
    #[default]
    All,
    /// `SHADOW_CASTERS` without the instanced posts. The structures of the
    /// venue are dressing packs, which set their own shadow roles
    /// (ADR 0016), thus this set has no baked mesh.
    Structures,
    /// No venue mesh casts. The athlete and the equipment still cast.
    None,
}

impl VenueCasters {
    /// The names that `ROWPLAY_BENCH_SHADOWS` accepts for `casters`.
    pub const NAMES: [(&'static str, Self); 3] = [
        ("all", Self::All),
        ("structures", Self::Structures),
        ("none", Self::None),
    ];

    fn casts(self, family: &str) -> bool {
        match self {
            Self::All => SHADOW_CASTERS.contains(&family),
            Self::Structures => SHADOW_CASTERS.contains(&family) && !POST_CASTERS.contains(&family),
            Self::None => false,
        }
    }

    /// The level that the generated venue QML compares with
    /// [`venue_caster_rank`]: a mesh casts if the level is at least its rank.
    #[must_use]
    pub const fn level(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Structures => 1,
            Self::All => 2,
        }
    }
}

/// Returns the lowest [`VenueCasters::level`] at which a venue mesh casts:
/// 1 for a structure, 2 for an instanced mesh of posts, `None` for a mesh
/// that never casts.
#[must_use]
pub fn venue_caster_rank(name: &str) -> Option<u8> {
    let family = venue_mesh_family(name);
    if !SHADOW_CASTERS.contains(&family.as_str()) {
        None
    } else if POST_CASTERS.contains(&family.as_str()) {
        Some(2)
    } else {
        Some(1)
    }
}

/// True if a venue mesh receives the shadow of the key light.
#[must_use]
pub fn venue_receives(name: &str) -> bool {
    SHADOW_RECEIVERS.contains(&venue_mesh_family(name).as_str())
}

/// The venue meshes that receive a shadow. `#` replaces an index.
const SHADOW_RECEIVERS: &[&str] = &[
    "environment:skierg:apron",
    "environment:skierg:stadium-field",
    "environment:skierg:start-chute",
    "environment:skierg:start-pad",
    "environment:skierg:valley-shadow-#",
    "environment:skierg:valley-sun-#",
    "environment:skierg:wind-lip-#",
    // The SkiErg infield is hidden: it is not in the GLB.
    "environment:skierg:infield",
];

/// Returns the name with each index (digits after a `-`) replaced by `#`.
fn venue_mesh_family(name: &str) -> String {
    let mut family = String::with_capacity(name.len());
    for (i, part) in name.split('-').enumerate() {
        if i > 0 {
            family.push('-');
        }
        if i > 0 && !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) {
            family.push('#');
        } else {
            family.push_str(part);
        }
    }
    family
}

/// Returns the shadow flags of a venue mesh as a mask of `SHADOW_CASTS`
/// and `SHADOW_RECEIVES`. `casters` selects the meshes that cast.
///
/// A three.js mesh casts and receives no shadow unless flagged. A Qt Quick
/// 3D `Model` does the two by default, thus the scene must set the flags.
#[must_use]
pub fn venue_shadow_flags(name: &str, casters: VenueCasters) -> u8 {
    let family = venue_mesh_family(name);
    let mut flags = 0;
    if casters.casts(&family) {
        flags |= SHADOW_CASTS;
    }
    if SHADOW_RECEIVERS.contains(&family.as_str()) {
        flags |= SHADOW_RECEIVES;
    }
    flags
}

/// Returns the change of the height of a venue mesh, in metres.
///
/// The SkiErg course ([`super::piste`]) lies over the stadium field (0.02) and
/// under the start chute (0.05). The skis stand out of snow at 0.02, thus the
/// scene moves the field and the chute down and keeps the course low.
#[must_use]
pub fn venue_offset_y(name: &str) -> f32 {
    match name {
        "environment:skierg:stadium-field" => -0.02,
        "environment:skierg:start-chute" => -0.035,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        POST_CASTERS, SHADOW_CASTERS, SHADOW_CASTS, SHADOW_RECEIVES, VenueCasters,
        venue_caster_rank, venue_receives, venue_shadow_flags,
    };

    #[test]
    fn each_caster_set_is_a_subset_of_the_casters() {
        for post in POST_CASTERS {
            assert!(SHADOW_CASTERS.contains(post), "{post}");
        }
        let casts = |name, casters| venue_shadow_flags(name, casters) & SHADOW_CASTS != 0;
        for (name, all, structures) in [
            ("environment:skierg:piste-poles", true, false),
            ("environment:skierg:snowbank", false, false),
            ("environment:skierg:stadium-field", false, false),
        ] {
            assert_eq!(casts(name, VenueCasters::All), all, "{name}");
            assert_eq!(casts(name, VenueCasters::Structures), structures, "{name}");
            assert!(!casts(name, VenueCasters::None), "{name}");
        }
    }

    #[test]
    fn an_index_selects_the_family_of_a_mesh() {
        assert_eq!(venue_caster_rank("environment:skierg:piste-poles"), Some(2));
        assert_eq!(venue_caster_rank("environment:skierg:snowbank"), None);
        assert!(venue_receives("environment:skierg:valley-sun-0"));
        assert!(venue_receives("environment:skierg:wind-lip-11"));
        assert!(!venue_receives("environment:skierg:wind-lip-north"));
        assert!(!venue_receives("environment:skierg:piste-poles"));
    }

    #[test]
    fn the_rank_and_the_receivers_match_the_shadow_flags() {
        for name in [
            "environment:skierg:piste-poles",
            "environment:skierg:snowbank",
            "environment:skierg:stadium-field",
            "environment:skierg:start-chute",
            "environment:skierg:valley-shadow-3",
            "environment:skierg:wind-lip-11",
        ] {
            for casters in [
                VenueCasters::All,
                VenueCasters::Structures,
                VenueCasters::None,
            ] {
                let flags = venue_shadow_flags(name, casters);
                let ranked = venue_caster_rank(name).is_some_and(|rank| casters.level() >= rank);
                assert_eq!(flags & SHADOW_CASTS != 0, ranked, "{name} {casters:?}");
                assert_eq!(flags & SHADOW_RECEIVES != 0, venue_receives(name), "{name}");
            }
        }
    }
}
