// SPDX-License-Identifier: GPL-3.0-or-later
//! The facts of the baked venues that the scene needs at run time: the shadow
//! roles, which the vendored GLBs do not contain, and the height changes that
//! the course layers need. The scene reads them through
//! `Replay.venueShadowFlags` and `Replay.venueOffsetY`.

/// The mesh casts the shadow of the key light.
pub(crate) const SHADOW_CASTS: u8 = 1;
/// The mesh receives the shadow of the key light.
pub(crate) const SHADOW_RECEIVES: u8 = 2;

/// The venue meshes that cast a shadow. `#` replaces an index.
const SHADOW_CASTERS: &[&str] = &[
    "environment:bike:finish-gantry-deck",
    "environment:bike:finish-gantry-leg-#",
    "environment:bike:rail-posts",
    "environment:rower:course-bridge-deck",
    "environment:rower:course-bridge-leg-#",
    "environment:rower:distance-posts",
    "environment:rower:finish-tower-cabin",
    "environment:rower:finish-tower-glazing",
    "environment:rower:finish-tower-mast",
    "environment:rower:finish-tower-shaft",
    "environment:rower:finish-tower-wing",
    "environment:rower:wetland-boardwalk-posts",
    "environment:skierg:piste-poles",
    "environment:skierg:timing-arch-deck",
    "environment:skierg:timing-arch-leg-#",
];

/// The casters that are one instanced mesh of many thin posts.
const POST_CASTERS: &[&str] = &[
    "environment:bike:rail-posts",
    "environment:rower:distance-posts",
    "environment:rower:wetland-boardwalk-posts",
    "environment:skierg:piste-poles",
];

/// A subset of `SHADOW_CASTERS`. The replay bench selects one to measure
/// the cost of the venue casters (CONTRIBUTING.md, "The replay bench").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VenueCasters {
    /// All of `SHADOW_CASTERS`.
    #[default]
    All,
    /// `SHADOW_CASTERS` without the instanced posts.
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
}

/// The venue meshes that receive a shadow. `#` replaces an index.
const SHADOW_RECEIVERS: &[&str] = &[
    "environment:bike:ad-band",
    "environment:bike:apron",
    "environment:bike:arena-wall-bay-#",
    "environment:bike:infield",
    "environment:bike:infield-floor",
    "environment:bike:stands-tier-#-sector-#",
    "environment:bike:track-boards-inner",
    "environment:bike:track-boards-outer",
    "environment:rower:apron",
    "environment:rower:bank-terrace-#",
    "environment:rower:campus-path",
    "environment:rower:earth-bank-#",
    "environment:rower:grass-bank-#",
    "environment:rower:island-core",
    "environment:rower:island-lawn",
    "environment:rower:mist-band-#",
    "environment:rower:reflection-band-#",
    "environment:rower:vista-shingle",
    "environment:rower:vista-wet-edge",
    "environment:rower:water-ripple-#",
    "environment:rower:waterline-#",
    "environment:rower:wet-edge-#",
    "environment:rower:wetland-boardwalk-deck",
    "environment:skierg:apron",
    "environment:skierg:snowbank",
    "environment:skierg:stadium-field",
    "environment:skierg:start-chute",
    "environment:skierg:start-pad",
    "environment:skierg:terrace-step-#",
    "environment:skierg:valley-shadow-#",
    "environment:skierg:valley-sun-#",
    "environment:skierg:wind-lip-#",
    // Only the bike infield is in a GLB. The other infields are hidden.
    "environment:rower:infield",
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
    use super::{POST_CASTERS, SHADOW_CASTERS, SHADOW_CASTS, VenueCasters, venue_shadow_flags};

    #[test]
    fn each_caster_set_is_a_subset_of_the_casters() {
        for post in POST_CASTERS {
            assert!(SHADOW_CASTERS.contains(post), "{post}");
        }
        let casts = |name, casters| venue_shadow_flags(name, casters) & SHADOW_CASTS != 0;
        for (name, all, structures) in [
            ("environment:skierg:timing-arch-leg-2", true, true),
            ("environment:skierg:piste-poles", true, false),
            ("environment:skierg:snowbank", false, false),
        ] {
            assert_eq!(casts(name, VenueCasters::All), all, "{name}");
            assert_eq!(casts(name, VenueCasters::Structures), structures, "{name}");
            assert!(!casts(name, VenueCasters::None), "{name}");
        }
    }
}
