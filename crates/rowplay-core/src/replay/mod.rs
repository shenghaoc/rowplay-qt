// SPDX-License-Identifier: GPL-3.0-or-later
//! The replay domain. Sources: `docs/source-map.md`.
//!
//! The code has no Qt dependency and no side effects. The caller
//! supplies the ticks for playback, and the parsers read byte slices.
//! The geometry uses the types of `glam` (`DVec3`, `DQuat`, `DMat4`).
//! `vector` has the quaternion functions that `glam` does not give.

pub mod arm_ik;
pub mod bike_equipment;
pub mod comparability;
pub mod engine;
pub mod hand_grip;
pub mod hull_float;
pub mod joint_angles;
pub mod monotone_curve;
pub mod motion;
pub mod motion_graph;
#[cfg(test)]
pub(crate) mod property;
pub mod quality;
pub mod race_gap;
pub mod race_result;
pub mod rests;
pub mod rig_pose;
pub mod rivals;
pub mod row_equipment;
pub mod rower_centre;
pub mod scene;
pub mod ski_equipment;
pub mod stroke_model;
pub mod surge;
#[cfg(test)]
mod test_logs;
pub mod theme;
pub mod travel;
pub mod vector;
pub mod wrist;

pub use engine::{Frame, ReplaySpeed, ReplayState, sample_at};
pub use hull_float::{HullFloat, rower_hull_float};
pub use monotone_curve::{CurvePoint, MonotoneCurve};
pub use motion::{PerfGovernor, damp_factor};
pub use motion_graph::{ReplayMotionGraph, sample_motion_graph};
pub use quality::{QualityBudgets, RenderQuality};
pub use race_gap::{
    ghost_distance, ghost_frame, race_gap_metres, race_gap_seconds, workout_duration,
};
pub use race_result::{RaceOutcome, race_result};
pub use rivals::{ParsedTrace, constant_pace_strokes, parse_rival_file};
pub use scene::Scene;
pub use stroke_model::{
    StrokePose, StrokeTimeline, build_stroke_timeline, catch_transitions, fallback_stroke_pose,
    reduced_motion, stroke_pose_at,
};
pub use surge::Surge;
pub use travel::Travel;
