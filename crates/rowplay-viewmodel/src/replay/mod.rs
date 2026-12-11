// SPDX-License-Identifier: GPL-3.0-or-later
//! Replay presentation logic (Phase 5): the V3 asset contract reader
//! ([`glb`]), the material-role → theme-key palette resolver ([`materials`]),
//! the venue palette bridge for sky, ground and lanes ([`palette`]) and the
//! equipment anchor table from the asset README ([`anchors`]). Phase 6a adds
//! the baked-venue reader and contract validator ([`venue`]); Blender Phase 2
//! the authored rowing shell's gate against the V3 contract
//! ([`rowing_shell`]); Blender Phase 3 the authored rowing environment's
//! gate ([`environment`]); Blender Phase 4 the authored course dressing's
//! gate ([`dressing`]) and the tier prefixes of the instance tables the
//! course is placed from ([`instance_table`]); Blender Phase 5.4 the athlete's loader
//! ([`athlete`]), which reads its skeleton from the GLB, its clip-free body
//! solver ([`body`], ADR 0022) and the rig's contact targets it closes on
//! ([`pose`]) and what it wears in each sport ([`outfit`], ADR 0026).
//! [`race`] holds the race being replayed: the player, an
//! optional rival, and the rule that both are of one sport (#218).
//!
//! Everything here is Qt-free data and validation: the app crate's `Replay`
//! singleton adapts it to QML, and no hex colour or anchor coordinate is
//! written in QML (Phase 5a spec R3/R4/R5).

pub mod anchors;
pub mod athlete;
pub mod body;
pub mod camera;
pub mod course;
pub mod dressing;
pub mod environment;
pub mod equipment;
pub mod frame;
pub mod glb;
pub mod grip;
pub mod grip_surface;
pub mod hud;
pub mod instance_table;
pub mod materials;
pub mod outfit;
pub mod palette;
pub mod pose;
pub mod race;
pub mod rowing_shell;
pub mod ski_pole;
pub mod stroke_clip;
pub mod tier;
pub mod venue;
pub mod venue_runtime;
pub mod water;
