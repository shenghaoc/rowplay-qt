// SPDX-License-Identifier: GPL-3.0-or-later
//! `rowplay-geometry`: the 3D replay in numbers. Sources:
//! `docs/source-map.md`.
//!
//! - The machines: [`Sport`], and one [`Stroke`] of a log.
//! - The motion of an athlete: [`stroke_model`], [`motion_graph`],
//!   [`surge`], [`hull_float`] and [`rig_pose`].
//! - The athlete: [`athlete`] reads the skeleton from the GLB, and [`body`]
//!   solves the pose, with no clip (ADR 0022). [`hand_grip`], [`grip`] and
//!   [`grip_surface`] close the hands.
//! - The equipment: [`rowing_shell`], [`ski_pole`], [`bike`] and the
//!   [`anchors`] table of the asset README.
//! - The surroundings: [`course`], [`route`], [`venue`], [`environment`],
//!   [`dressing`], [`velodrome`] and [`piste`].
//! - The asset contract: [`glb`], [`materials`] and [`instance_table`].
//!
//! The crate has data, validation and pure functions only. A parser reads a
//! byte slice. The geometry uses the types of `glam`, and [`vector`] has the
//! quaternion functions that `glam` does not give.
//!
//! The build script of `rowplay-app` uses this crate to validate the assets
//! and to make the tables and the QML of the scene. Thus the crate depends on
//! no other crate of the workspace.

#![forbid(unsafe_code)]
#![warn(clippy::shadow_unrelated)]

mod workout;

pub mod anchors;
pub mod arm_ik;
pub mod athlete;
pub mod bike;
pub mod bike_equipment;
pub mod body;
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
pub mod hand_grip;
pub mod hull_float;
pub mod instance_table;
pub mod joint_angles;
pub mod materials;
pub mod monotone_curve;
pub mod motion;
pub mod motion_graph;
pub mod outfit;
pub mod piste;
pub mod pose;
pub mod quality;
pub mod rig_pose;
pub mod route;
pub mod row_equipment;
pub mod rower_centre;
pub mod rowing_shell;
pub mod ski_equipment;
pub mod ski_pole;
pub mod stroke_clip;
pub mod stroke_model;
pub mod surge;
pub mod vector;
pub mod velodrome;
pub mod venue;
pub mod venue_qml;
pub mod venue_runtime;
pub mod wrist;

pub use workout::{Sport, Stroke, logged_line};
