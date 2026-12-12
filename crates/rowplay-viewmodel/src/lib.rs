// SPDX-License-Identifier: GPL-3.0-or-later
//! `rowplay-viewmodel`: the UI logic layer of rowplay-qt, without Qt.
//!
//! This crate is between the Qt shell (`rowplay-app`) and the domain layers.
//! It filters, sorts, tiles, builds chart series and formats display strings,
//! thus plain `cargo test` covers that logic. The qtbridge objects in the app
//! crate are thin adapters. Rust formats all numbers and dates through
//! `rowplay-core::formatting` and [`dates`]. QML does not format metrics.

#![forbid(unsafe_code)]
#![warn(clippy::shadow_unrelated)]

pub mod dashboard;
pub mod dates;
pub mod detail;
pub mod library;
pub mod live;
pub mod nav;
pub mod replay;
pub mod role;
pub mod settings;
pub mod strokes;
