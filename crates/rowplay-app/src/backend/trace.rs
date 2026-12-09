// SPDX-License-Identifier: GPL-3.0-or-later
//! The replay-entry trace (`ROWPLAY_REPLAY_TRACE=1`, issue #67).
//!
//! Timestamped log points on the path from the Replay press to the replay
//! route's first presented frames: the press, the route switch, the workout
//! load, the scene's setup, material validation and rule walk, the venue
//! walk, the sky rebuild, the window's frames after the press, and the
//! window and scene-graph events a window re-creation would show.
//!
//! Every line is `rowplay-trace <ms> <event> [key=value …]` on stderr, `<ms>`
//! measured from [`start`] (the top of `main`) on one monotonic clock, so
//! the Rust and QML log points order and subtract exactly. Qt's own
//! per-frame timings (`QSG_RENDER_TIMING`, `QT_QUICK3D_DUMP_RENDERTIMES`)
//! carry Qt's message pattern instead and are read for their durations, not
//! their stamps. The entry gate profile drives the measurement; these lines
//! are its output.
//!
//! Read in every build, unlike the gate hooks: the point is to time the
//! build users run, and the trace changes nothing but stderr. It logs no
//! user data, only sports, tiers, counts and timings, never a workout id.

use std::sync::OnceLock;
use std::time::Instant;

use rowplay_core::models::Sport;

static ORIGIN: OnceLock<Instant> = OnceLock::new();
static ENABLED: OnceLock<bool> = OnceLock::new();

/// Sets the trace's clock origin; the first call wins. `main` calls it
/// before anything else, so every stamp counts from process start-up.
pub fn start() {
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

/// Whether `ROWPLAY_REPLAY_TRACE` is set to anything but empty or `0`.
pub fn enabled() -> bool {
    *ENABLED.get_or_init(|| {
        std::env::var_os("ROWPLAY_REPLAY_TRACE")
            .is_some_and(|value| !value.is_empty() && value != "0")
    })
}

/// Milliseconds since [`start`].
fn now_ms() -> f64 {
    ORIGIN.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

/// One trace line, when the trace is on. `detail` is space-separated
/// `key=value` pairs (or empty).
pub fn mark(event: &str, detail: &str) {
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

/// The sport's short name in a trace line, as the scene's logs name it.
#[must_use]
pub fn sport_tag(sport: Sport) -> &'static str {
    match sport {
        Sport::Rower => "row",
        Sport::Skierg => "ski",
        Sport::Bike => "bike",
    }
}
