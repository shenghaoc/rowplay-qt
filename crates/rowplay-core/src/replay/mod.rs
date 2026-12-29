// SPDX-License-Identifier: GPL-3.0-or-later
//! The replay domain: the clock, the race and the travel of an athlete along
//! the course. Sources: `docs/source-map.md`. `rowplay-geometry` has the
//! motion of the athlete and the equipment.
//!
//! The code has no side effects. The caller supplies the ticks
//! for playback, and the parsers read byte slices.

pub mod comparability;
pub mod engine;
#[cfg(test)]
pub(crate) mod property;
pub mod race_gap;
pub mod race_result;
pub mod rests;
pub mod rivals;
pub mod scene;
#[cfg(test)]
mod test_logs;
pub mod theme;
pub mod travel;

pub use engine::{Frame, ReplaySpeed, ReplayState, sample_at};
pub use race_gap::{
    ghost_distance, ghost_frame, race_gap_metres, race_gap_seconds, workout_duration,
};
pub use race_result::{RaceOutcome, race_result};
pub use rivals::{ParsedTrace, constant_pace_strokes, parse_rival_file};
pub use scene::Scene;
pub use travel::Travel;
