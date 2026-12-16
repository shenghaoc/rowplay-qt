// SPDX-License-Identifier: GPL-3.0-or-later
//! The replay presentation logic.
//!
//! - [`glb`]: the glTF reader and the V3 asset contract.
//! - [`materials`]: the material roles and their theme keys.
//! - [`palette`]: the venue palette for the sky, the ground and the lanes.
//! - [`anchors`]: the equipment anchor table from the asset README.
//! - [`venue`]: the reader and the contract of the baked venue.
//! - [`rowing_shell`]: the gate for the authored rowing shell.
//! - [`environment`]: the gate for the authored rowing environment.
//! - [`dressing`]: the gate for the authored course dressing.
//! - [`instance_table`]: the tier prefixes of the course instance tables.
//! - [`athlete`]: the athlete loader, which reads the skeleton from the GLB.
//! - [`body`]: the athlete body solver, which uses no clip (ADR 0022).
//! - [`pose`]: the contact targets of the rig for the body solver.
//! - [`race`]: the player, an optional rival and the same-sport rule.
//! - [`route`]: the line that the athletes follow, read by arc length.
//! - [`course`]: the route, the scale and the lanes of each sport.
//!
//! This module has data and validation only, with no Qt. The `Replay`
//! singleton of the app crate adapts it to QML. Do not write a hex colour or
//! an anchor coordinate in QML.

pub mod anchors;
pub mod athlete;
pub mod bike;
pub mod body;
pub mod camera;
pub mod course;
pub mod course_mesh;
pub mod dressing;
pub mod environment;
pub mod equipment;
pub mod frame;
pub mod glb;
pub mod grip;
pub mod grip_surface;
pub mod hall;
pub mod hand_flesh;
pub mod hud;
pub mod instance_table;
pub mod materials;
pub mod outfit;
pub mod palette;
pub mod piste;
pub mod pose;
pub mod race;
pub mod route;
pub mod rowing_shell;
pub mod ski_pole;
pub mod stroke_clip;
pub mod tier;
pub mod velodrome;
pub mod venue;
pub mod venue_qml;
pub mod venue_runtime;
pub mod water;
