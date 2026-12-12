// SPDX-License-Identifier: GPL-3.0-or-later
//! The replay domain. Sources: `docs/source-map.md`.
//!
//! The code has no Qt dependency and no side effects. The caller
//! supplies the ticks for playback, and the parsers read byte slices.
//! `vector` computes the vector and quaternion operations with `glam`.

pub mod arm_ik;
pub mod bike_equipment;
pub mod bike_saddle;
pub mod comparability;
pub mod engine;
pub mod hand_grip;
pub mod joint_angles;
pub mod motion;
pub mod motion_graph;
pub mod quality;
pub mod race_gap;
pub mod race_result;
pub mod rig_pose;
pub mod rivals;
pub mod row_equipment;
pub mod ski_equipment;
pub mod stroke_model;
pub mod theme;
pub mod two_bone;
pub mod vector;
pub mod wrist;

pub use comparability::{ComparabilityAxis, ComparableContext, are_comparable, classify_axis};
pub use engine::{Frame, ReplaySpeed, ReplayState, sample_at, sample_index_at};
pub use motion::{
    PerfGovernor, catch_events, clamp_dt, damp_factor, stroke_surge, warp_stroke_phase,
    warp_stroke_phase_rate,
};
pub use motion_graph::{ReplayMotionGraph, sample_motion_graph};
pub use quality::{QualityBudgets, RenderQuality, RendererKind};
pub use race_gap::{
    absolute_time, finish_delta_sec, ghost_dist_at_player_finish, ghost_distance, ghost_elapsed_at,
    ghost_frame, player_dist_at_ghost_finish, race_gap_metres, race_gap_seconds, relative_duration,
};
pub use race_result::{RaceOutcome, RaceResult, race_result, time_crossing_target};
pub use rivals::{
    ParsedTrace, RivalParseError, constant_pace_ghost, constant_pace_strokes, parse_rival_file,
};
pub use stroke_model::{
    StrokePose, StrokeTimeline, StrokeTimelineEntry, build_stroke_timeline, catch_transitions,
    fallback_stroke_pose, reduced_motion, stroke_pose_at,
};
