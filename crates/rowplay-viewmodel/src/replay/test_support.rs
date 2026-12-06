// SPDX-License-Identifier: GPL-3.0-or-later
//! Fixture readers shared by the replay modules' parity tests.

use rowplay_core::replay::stroke_model::StrokePose;

/// Rebuild a [`StrokePose`] from a fixture's pose echo (the same
/// field-for-field reconstruction core's parity harness uses).
pub(crate) fn stroke_pose_from_echo(echo: &serde_json::Value) -> StrokePose {
    let f = |key: &str| {
        echo[key]
            .as_f64()
            .unwrap_or_else(|| panic!("pose.{key} missing"))
    };
    StrokePose {
        index: echo["index"].as_u64().expect("pose.index") as usize,
        phase: f("phase"),
        warped_phase: f("warpedPhase"),
        cycle_frac: f("cycleFrac"),
        drive_frac: f("driveFrac"),
        drive: echo["drive"].as_bool().expect("pose.drive"),
        drive_progress: f("driveProgress"),
        recovery_progress: f("recoveryProgress"),
        stroke_seconds: f("strokeSeconds"),
        stroke_meters: f("strokeMeters"),
        rate: f("rate"),
        watts: f("watts"),
        intensity: f("intensity"),
        amplitude: f("amplitude"),
        fatigue: f("fatigue"),
        real: echo["real"].as_bool().expect("pose.real"),
    }
}
