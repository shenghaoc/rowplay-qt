// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless stack smoke test. It starts the app, renders the Quick 3D scene
//! for some frames and examines the content of the screenshot.
//!
//! Qt Quick 3D must have a real RHI backend. Thus the test runs only with
//! `ROWPLAY_QT_SMOKE=1` and a platform that can create an OpenGL context.
//! For example, on Linux:
//!
//! ```sh
//! QT_QPA_PLATFORM=xcb QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 \
//!   ROWPLAY_QT_SMOKE=1 xvfb-run -a cargo test -p rowplay-app
//! ```
//!
//! Without `ROWPLAY_QT_SMOKE` the test passes and prints a skip message.

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Command;

mod common;
use common::parse_ppm;

#[test]
fn renders_the_smoke_scene_headlessly() {
    if std::env::var_os("ROWPLAY_QT_SMOKE").is_none() {
        eprintln!(
            "skipping: set ROWPLAY_QT_SMOKE=1 (and a GL-capable QT_QPA_PLATFORM) to run the screenshot test"
        );
        return;
    }
    let out_dir = std::env::var_os("ROWPLAY_SMOKE_ARTIFACT_DIR").map_or_else(
        || std::env::temp_dir().join(format!("rowplay-smoke-{}", std::process::id())),
        PathBuf::from,
    );
    std::fs::create_dir_all(&out_dir).expect("create artifact dir");
    let png = out_dir.join("smoke.png");
    let ppm = out_dir.join("smoke.ppm");
    let _ = std::fs::remove_file(&png);
    let _ = std::fs::remove_file(&ppm);

    // Hermetic, as the gate is: the app opens its log file at start-up, and
    // that file must not go to the log folder of the developer.
    let data_dir = std::env::temp_dir().join(format!("rowplay-smoke-data-{}", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_rowplay-app"))
        .env("ROWPLAY_SMOKE_SCREENSHOT", &png)
        .env("ROWPLAY_SMOKE_EXIT_AFTER_FRAMES", "24")
        .env("ROWPLAY_DATA_DIR", &data_dir)
        .status()
        .expect("launch rowplay-app");
    let _ = std::fs::remove_dir_all(&data_dir);
    assert!(status.success(), "rowplay-app exited with {status}");

    let png_bytes = std::fs::read(&png).expect("screenshot PNG written");
    assert!(png_bytes.starts_with(b"\x89PNG"), "not a PNG");
    assert!(
        png_bytes.len() > 4096,
        "PNG suspiciously small: {} bytes",
        png_bytes.len()
    );

    let ppm_bytes = std::fs::read(&ppm).expect("screenshot PPM written");
    let (width, height, pixels) = parse_ppm(&ppm_bytes);
    common::assert_rendered(width, height, &pixels, "smoke");
    assert!(
        width >= 320 && height >= 200,
        "unexpected size {width}x{height}"
    );
    assert!(pixels.len() >= width * height * 3);
    let colours: HashSet<[u8; 3]> = pixels
        .as_chunks::<3>()
        .0
        .iter()
        .map(|p| [p[0], p[1], p[2]])
        .collect();
    assert!(
        colours.len() >= 256,
        "only {} distinct colours: the 3D scene did not render",
        colours.len()
    );
    // The top rows show the sky. It must be blue, not the flat clear colour
    // of the software fallback.
    let top = &pixels[(width * 8 + width / 2) * 3..][..3];
    assert!(top[2] > top[0], "top-centre pixel {top:?} is not sky blue");
    eprintln!(
        "smoke screenshot {width}x{height} with {} colours at {}",
        colours.len(),
        png.display()
    );
}
