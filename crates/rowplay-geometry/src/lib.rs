// SPDX-License-Identifier: GPL-3.0-or-later
//! `rowplay-geometry`: the maths of the 3D replay. Sources:
//! `docs/source-map.md`.
//!
//! - The machines: [`Sport`], and one [`Stroke`] of a log.
//! - The motion of an athlete: [`stroke_model`], [`motion_graph`],
//!   [`surge`], [`hull_float`] and [`rig_pose`].
//! - The arms and the hands: [`arm_ik`], [`joint_angles`], [`wrist`] and
//!   [`hand_grip`].
//! - The equipment: [`row_equipment`], [`ski_equipment`] and
//!   [`bike_equipment`].
//! - The budgets of each quality tier: [`quality`].
//!
//! The crate has data and pure functions only. The geometry uses the types of
//! `glam`, and [`vector`] has the quaternion functions that `glam` does not
//! give. The crate depends on no other crate of the workspace.

#![forbid(unsafe_code)]
#![warn(clippy::shadow_unrelated)]

mod workout;

pub mod arm_ik;
pub mod bike_equipment;
pub mod hand_grip;
pub mod hull_float;
pub mod joint_angles;
pub mod monotone_curve;
pub mod motion;
pub mod motion_graph;
pub mod quality;
pub mod rig_pose;
pub mod row_equipment;
pub mod rower_centre;
pub mod ski_equipment;
pub mod stroke_model;
pub mod surge;
pub mod vector;
pub mod wrist;

pub use workout::{Sport, Stroke, logged_line};
