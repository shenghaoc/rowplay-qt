// SPDX-License-Identifier: GPL-3.0-or-later
//! The backend of the stack smoke test.
//!
//! A QML `FrameAnimation` calls the `tick(dt)` slot one time for each frame
//! and reads the results as plain properties.

use qtbridge::QmlElement;
use qtbridge::qobject;
use rowplay_core::demo::mock_workouts;
use rowplay_core::formatting::fmt_pace;
use rowplay_qtcore::Locale;

/// The singleton that QML sees as `Smoke` in the `RowPlay` module.
pub(crate) struct SmokeBackend {
    elapsed: f64,
    frames: u64,
    sphere_y: f64,
    cube_angle: f64,
    status: String,
    screenshot_path: String,
    exit_after_frames: i32,
}

impl Default for SmokeBackend {
    fn default() -> Self {
        let workouts = mock_workouts();
        let status = match workouts.first() {
            Some(latest) => format!(
                "core: {} demo workouts, latest {} {} at {}",
                workouts.len(),
                latest.sport.display_name(),
                latest.workout_type.as_deref().unwrap_or("workout"),
                fmt_pace(latest.pace, &Locale::c())
            ),
            None => "core: no demo workouts".to_owned(),
        };
        SmokeBackend {
            elapsed: 0.0,
            frames: 0,
            sphere_y: 60.0,
            cube_angle: 0.0,
            status,
            screenshot_path: std::env::var("ROWPLAY_SMOKE_SCREENSHOT").unwrap_or_default(),
            exit_after_frames: std::env::var("ROWPLAY_SMOKE_EXIT_AFTER_FRAMES")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
        }
    }
}

#[qobject(NoQmlElement)]
impl SmokeBackend {
    qproperty!("elapsed", Member = elapsed, Notify = frame_changed);
    qproperty!("frames", Member = frames, Notify = frame_changed);
    qproperty!("sphereY", Member = sphere_y, Notify = frame_changed);
    qproperty!("cubeAngle", Member = cube_angle, Notify = frame_changed);
    qproperty!("status", Member = status, Constant);
    qproperty!("screenshotPath", Member = screenshot_path, Constant);
    qproperty!("exitAfterFrames", Member = exit_after_frames, Constant);

    /// Emitted one time for each tick, after all frame properties change.
    #[qsignal(qml_name = "frameChanged")]
    fn frame_changed(&mut self);

    /// Moves the scene forward by `dt` seconds.
    #[qslot]
    fn tick(&mut self, dt: f64) {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, 0.1)
        } else {
            0.0
        };
        self.elapsed += dt;
        self.frames += 1;
        self.sphere_y = 60.0 + 25.0 * (self.elapsed * 2.0).sin();
        self.cube_angle = (self.elapsed * 45.0) % 360.0;
        self.frame_changed();
    }
}

// qtbridge makes the module URI from the Cargo package name (`rowplay_app`).
// This manual `QmlElement` keeps the QML name `RowPlay`.
impl QmlElement for SmokeBackend {
    const URI: &str = "RowPlay";
    const ELEMENT_NAME: &str = "Smoke";
    const MAJOR_VERSION: u8 = 1;
    const MINOR_VERSION: u8 = 0;
    const IS_SINGLETON: bool = true;
}
