// SPDX-License-Identifier: GPL-3.0-or-later
//! The replay-entry trace (`ROWPLAY_REPLAY_TRACE=1`).
//!
//! The trace logs timestamps from the Replay press to the first frames of
//! the replay route. Each line on stderr is
//! `rowplay-trace <ms> <event> [key=value …]`. `<ms>` counts from [`start`]
//! on one monotonic clock for Rust and QML.
//!
//! All builds read the variable, because the trace measures the build that
//! users run. It logs sports, tiers, counts and timings, and no user data.

use std::sync::OnceLock;
use std::time::Instant;

use rowplay_core::models::Sport;

static ORIGIN: OnceLock<Instant> = OnceLock::new();
static ENABLED: OnceLock<bool> = OnceLock::new();

/// Sets the clock origin of the trace. The first call wins.
pub(crate) fn start() {
    ORIGIN.get_or_init(Instant::now);
    if enabled() {
        let profile = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        };
        mark(
            "trace.start",
            &format!(
                "profile={profile} version={} os={}",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS
            ),
        );
    }
}

/// Returns true if `ROWPLAY_REPLAY_TRACE` is set and is not empty or `0`.
pub(crate) fn enabled() -> bool {
    *ENABLED.get_or_init(|| {
        std::env::var_os("ROWPLAY_REPLAY_TRACE")
            .is_some_and(|value| !value.is_empty() && value != "0")
    })
}

/// Returns the milliseconds from [`start`].
fn now_ms() -> f64 {
    ORIGIN.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

/// Writes one trace line when the trace is on. `detail` holds `key=value`
/// pairs, or is empty.
pub(crate) fn mark(event: &str, detail: &str) {
    if !enabled() {
        return;
    }
    let ms = now_ms();
    if detail.is_empty() {
        eprintln!("rowplay-trace {ms:.3} {event}");
    } else {
        eprintln!("rowplay-trace {ms:.3} {event} {detail}");
    }
}

/// Returns the short name of the sport for a trace line.
#[must_use]
pub(crate) fn sport_tag(sport: Sport) -> &'static str {
    match sport {
        Sport::Rower => "row",
        Sport::Skierg => "ski",
        Sport::Bike => "bike",
    }
}
