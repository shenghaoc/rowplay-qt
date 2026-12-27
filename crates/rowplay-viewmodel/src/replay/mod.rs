// SPDX-License-Identifier: GPL-3.0-or-later
//! The replay presentation logic.
//!
//! - [`palette`]: the venue palette for the sky, the ground and the lanes.
//! - [`camera`]: the camera of each view.
//! - [`hud`]: the text of the overlay.
//! - [`race`]: the player, an optional rival and the same-sport rule.
//! - [`tier`]: the Qt settings of each quality tier.
//! - [`water`]: the timing of the water effects.
//!
//! `rowplay-geometry` has the motion, the equipment and the courses.
//!
//! This module has data and validation only. The `Replay`
//! singleton of the app crate adapts it to QML. Do not write a hex colour or
//! an anchor coordinate in QML.

pub mod camera;
pub mod hud;
pub mod palette;
pub mod race;
pub mod tier;
pub mod water;
