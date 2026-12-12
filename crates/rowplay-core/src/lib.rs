// SPDX-License-Identifier: GPL-3.0-or-later
//! `rowplay-core` is the domain layer of rowplay-qt. It has no Qt dependency.
//!
//! Sources: `docs/source-map.md`.
//!
//! Invariants:
//! - The crate has no Qt types and no file or network I/O. A parser reads a
//!   byte slice or a string.
//! - A parser limits the length of its input before the scan.
//! - User data goes through [`privacy::redact`] before it goes to a log.

#![forbid(unsafe_code)]
#![warn(clippy::shadow_unrelated)]

pub mod analytics;
pub mod concept2;
pub mod datetime;
pub mod demo;
pub mod formatting;
pub mod models;
pub mod num;
pub mod pace_input;
pub mod performance_predictor;
pub mod personal_bests;
pub mod privacy;
pub mod replay;
pub mod workout_query;
pub mod workout_tag;

pub use models::{
    DistanceUnit, HeartRateDetail, LoggingMetadata, Split, SplitIntervalType, Sport, Stroke,
    WeightClass, Workout, WorkoutDetail, WorkoutTargets,
};
