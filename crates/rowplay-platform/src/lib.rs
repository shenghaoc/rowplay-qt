// SPDX-License-Identifier: GPL-3.0-or-later
//! Non-UI services for rowplay-qt.
//!
//! Each external boundary is a trait with a production implementation and an
//! in-memory mock. The crate does not depend on tokio.
//!
//! | Boundary | Trait | Production | Test / demo |
//! | --- | --- | --- | --- |
//! | Concept2 token | [`token_store::TokenStore`] | [`token_store::KeyringTokenStore`] (OS keychain) | [`token_store::InMemoryTokenStore`] |
//! | Workout cache | [`workout_cache::WorkoutCache`] | [`workout_cache::SqliteWorkoutCache`], or [`workout_cache::FallbackWorkoutCache`] if it does not open | [`workout_cache::InMemoryWorkoutCache`], [`workout_cache::FailingWorkoutCache`] |
//! | Concept2 API | [`concept2::Concept2Client`] | [`concept2::Concept2HttpClient`] (`ureq` + rustls) | [`concept2::MockConcept2Client`] |
//! | Preferences | [`preferences::PreferencesStore`] | [`preferences::SettingsPreferencesStore`] (`QSettings`) | [`preferences::InMemoryPreferencesStore`] |
//! | Sync | [`sync::WorkoutSyncCoordinator`] | synchronous, cancellable | [`concept2::MockConcept2Client`] + in-memory cache |
//! | Live poll | [`live::poll_recent`] | page 1 only, cancellable | scripted client + in-memory cache |
//! | Sign-out | [`account::AccountWriters`] | empties the cache, then removes the token | in-memory cache and token store |
//! | Paths | — | [`paths`] (`QStandardPaths`) | — |
//!
//! The privacy invariants are in `docs/architecture.md`.

#![forbid(unsafe_code)]

pub mod account;
pub mod concept2;
pub mod library;
pub mod live;
pub mod logging;
pub mod paths;
pub mod preferences;
pub mod sync;
pub mod token_store;
pub mod workout_cache;
