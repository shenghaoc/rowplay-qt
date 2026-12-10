// SPDX-License-Identifier: GPL-3.0-or-later
//! Self-test for `common::assert_viewport_rendered`: a frame that is black in
//! the 3D viewport but colourful in the sidebar passed the old whole-window
//! check, which is exactly how a black phase-shot baseline went unnoticed
//! (docs/qt-bridges-notes.md #17).

// Test binaries each include the shared module but use different subsets.
#[allow(dead_code)]
mod common;

#[test]
fn black_viewport_fails_and_a_rendered_one_passes() {
    let (w, h) = (1200usize, 800usize);
    let mut frame = vec![0u8; w * h * 3];
    // Sidebar band: colourful, so the whole-window check is satisfied.
    for y in 0..h {
        for x in 0..(w * 3 / 10) {
            let at = (y * w + x) * 3;
            let v = ((x * 7 + y * 13) % 256) as u8;
            frame[at] = v;
            frame[at + 1] = 255 - v;
            frame[at + 2] = v / 2;
        }
    }
    // The blind spot: whole-window passes, viewport check must fail.
    common::assert_rendered(w, h, &frame, "sidebar-only");
    let caught = std::panic::catch_unwind(|| {
        common::assert_viewport_rendered(w, h, &frame, "sidebar-only");
    });
    assert!(caught.is_err(), "a black viewport must fail the check");

    // A genuinely rendered viewport passes.
    let (x0, y0, x1, y1) = common::viewport_bounds(w, h);
    for y in y0..y1 {
        for x in x0..x1 {
            let at = (y * w + x) * 3;
            frame[at] = ((x * 3 + y) % 200) as u8;
            frame[at + 1] = ((x + y * 3) % 220) as u8;
            frame[at + 2] = 180;
        }
    }
    common::assert_viewport_rendered(w, h, &frame, "rendered");
}

/// Self-test for `common::assert_shadows`: identical twins (a shadow map
/// that rendered nothing), a shadow too small to see and one too faint to
/// matter must fail; a real shadow passes in a light and in a dark scene,
/// because it is measured against the same pixels unshadowed.
#[test]
fn shadow_twins_fail_without_a_shadow_and_pass_with_one() {
    let (w, h) = (400usize, 200usize);
    let fails = |with: &[u8], without: &[u8]| {
        std::panic::catch_unwind(|| common::assert_shadows(w, h, with, without, "twins")).is_err()
    };
    // `share` of the rows, from the top, keep `kept` of their luminance.
    let shade = |ground: u8, share: f64, kept: f64| {
        let mut frame = vec![ground; w * h * 3];
        for y in 0..(h as f64 * share) as usize {
            for value in &mut frame[y * w * 3..(y + 1) * w * 3] {
                *value = (f64::from(ground) * kept) as u8;
            }
        }
        frame
    };
    for ground in [200u8, 60] {
        let unshadowed = shade(ground, 0.0, 1.0);
        assert!(fails(&unshadowed, &unshadowed), "identical twins must fail");
        assert!(
            fails(&shade(ground, 0.005, 0.5), &unshadowed),
            "a shadow over 0.5 % of the capture must fail"
        );
        common::assert_shadows(w, h, &shade(ground, 0.2, 0.8), &unshadowed, "shadow");
    }
    // Darker by more than the noise delta, but by only 3.5 %: too faint.
    let unshadowed = shade(200, 0.0, 1.0);
    assert!(
        fails(&shade(200, 0.2, 0.965), &unshadowed),
        "a 3.5 % shadow must fail"
    );
}

/// Self-test for `common::assert_instanced_draws` (#121): identical twins
/// (instanced draws that drew nothing) and differences inside the noise
/// delta must fail; a block of drawn instances passes.
#[test]
fn instanced_draw_twins_fail_without_draws_and_pass_with_them() {
    let (w, h) = (400usize, 200usize);
    let min = 2000;
    let fails = |drawn: &[u8], hidden: &[u8]| {
        std::panic::catch_unwind(|| {
            common::assert_instanced_draws(w, h, drawn, hidden, min, "twins");
        })
        .is_err()
    };
    let hidden = vec![200u8; w * h * 3];
    assert!(fails(&hidden, &hidden), "identical twins must fail");
    // Every pixel off by the 3D noise bound's delta: still noise.
    let noisy: Vec<u8> = hidden.iter().map(|v| v - 4).collect();
    assert!(fails(&noisy, &hidden), "a noise-level difference must fail");
    // `rows` full rows of a dark instanced draw over the snow.
    let drawn = |rows: usize| {
        let mut frame = hidden.clone();
        for value in &mut frame[..rows * w * 3] {
            *value = 40;
        }
        frame
    };
    assert!(fails(&drawn(4), &hidden), "1,600 px is under the minimum");
    assert_eq!(
        common::assert_instanced_draws(w, h, &drawn(10), &hidden, min, "drawn"),
        4000
    );
}

/// Self-test for `common::assert_corrective_shapes_draw` (ADR 0025):
/// identical twins (Qt drew no shape), a change under the minimum and a
/// change away from the shapes (weights on other shapes) must fail; a moved
/// shoulder passes.
#[test]
fn corrective_shape_twins_fail_unless_the_change_is_where_the_shapes_are() {
    let (w, h) = (400usize, 200usize);
    let min = common::CORRECTIVE_SHAPES_MIN_PX;
    let most = common::CORRECTIVE_SHAPES_MAX_OUTSIDE_PX;
    let rest = vec![200u8; w * h * 3];
    // The shapes are on the left half's first rows: points every 4 px.
    let region: Vec<(f64, f64)> = (0..50)
        .flat_map(|x| (0..5).map(move |y| (f64::from(x) / 100.0, f64::from(y) / 50.0)))
        .collect();
    // `px` pixels of the first row changed, and `away` of the last.
    let moved = |px: usize, away: usize| {
        let mut frame = rest.clone();
        for value in &mut frame[..px * 3] {
            *value = 60;
        }
        let end = frame.len();
        for value in &mut frame[end - away * 3..] {
            *value = 60;
        }
        frame
    };
    let fails = |forced: &[u8]| {
        std::panic::catch_unwind(|| {
            common::assert_corrective_shapes_draw(w, h, &rest, forced, &region, min, "twins");
        })
        .is_err()
    };
    assert!(fails(&rest), "identical twins must fail");
    assert!(
        fails(&moved(min - 1, 0)),
        "one pixel under the minimum fails"
    );
    assert!(
        fails(&moved(0, min)),
        "a change elsewhere is not the shapes'"
    );
    assert!(
        fails(&moved(min, most + 1)),
        "the shapes and others moving together fail"
    );
    assert_eq!(
        common::assert_corrective_shapes_draw(
            w,
            h,
            &rest,
            &moved(min, most),
            &region,
            min,
            "moved"
        ),
        min
    );
    assert_eq!(
        common::shape_region("x gate shapes region a: 0.50000,0.25000 0.1,0.2", "a"),
        [(0.5, 0.25), (0.1, 0.2)]
    );
}
