// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared helpers for the integration tests of the app.

/// Parses a binary P6 PPM into `(width, height, rgb bytes)`.
///
/// The gate saves a PPM with each PNG, because this format parses without
/// an image dependency.
pub(crate) fn parse_ppm(bytes: &[u8]) -> (usize, usize, &[u8]) {
    // P6\n<w> <h>\n255\n<rgb...>. Whitespace separates the header fields.
    let mut fields = Vec::new();
    let mut i = 0;
    while fields.len() < 4 && i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        fields.push(std::str::from_utf8(&bytes[start..i]).expect("ascii header"));
    }
    assert_eq!(fields[0], "P6", "expected a binary PPM");
    let width: usize = fields[1].parse().expect("width");
    let height: usize = fields[2].parse().expect("height");
    assert_eq!(fields[3], "255");
    (width, height, &bytes[i + 1..])
}

/// Returns the number of different RGB colours and the share of the most
/// frequent colour, from each `step`-th pixel.
pub(crate) fn colour_diversity(pixels: &[u8], step: usize) -> (usize, f64) {
    use std::collections::HashMap;
    let mut counts: HashMap<[u8; 3], usize> = HashMap::new();
    let mut total = 0usize;
    let mut at = 0usize;
    while at + 3 <= pixels.len() {
        *counts
            .entry([pixels[at], pixels[at + 1], pixels[at + 2]])
            .or_default() += 1;
        total += 1;
        at += 3 * step.max(1);
    }
    let most_common = counts.values().copied().max().unwrap_or(0);
    let share = if total == 0 {
        1.0
    } else {
        most_common as f64 / total as f64
    };
    (counts.len(), share)
}

/// Asserts that a screenshot is not blank and has more than one colour.
pub(crate) fn assert_rendered(width: usize, height: usize, pixels: &[u8], what: &str) {
    assert!(
        width >= 320 && height >= 200,
        "{what}: unexpected size {width}x{height}"
    );
    assert!(
        pixels.len() >= width * height * 3,
        "{what}: truncated pixel buffer"
    );
    let (distinct, top_share) = colour_diversity(pixels, 4);
    assert!(
        distinct >= 64,
        "{what}: only {distinct} distinct colours — the render looks blank"
    );
    assert!(
        top_share < 0.9,
        "{what}: one colour covers {:.0}% of the frame — the scene did not render",
        top_share * 100.0
    );
}

/// The luminance change that a shadow must exceed: the channel delta of the
/// noise bound for 3D captures (CONTRIBUTING.md).
const SHADOW_NOISE_DELTA: f64 = 4.0;

/// Asserts that the shadow of the key light renders, from two grabs of the
/// same frame: `shadowed`, and `unshadowed` with the shadow of the light
/// off.
///
/// The check compares each pixel with the same pixel in `unshadowed`, thus
/// it does not depend on the palette. The shadow must darken at least 1 %
/// of the capture by more than the noise delta, and those pixels must lose
/// more than 5 % of their luminance on average.
#[allow(dead_code)]
pub(crate) fn assert_shadows(
    width: usize,
    height: usize,
    shadowed: &[u8],
    unshadowed: &[u8],
    what: &str,
) {
    let n = width * height;
    assert!(
        shadowed.len() >= n * 3 && unshadowed.len() >= n * 3,
        "{what}: truncated pixel buffer"
    );
    let luma = |pixels: &[u8], i: usize| {
        0.299 * f64::from(pixels[i * 3])
            + 0.587 * f64::from(pixels[i * 3 + 1])
            + 0.114 * f64::from(pixels[i * 3 + 2])
    };
    let (mut darker, mut lost, mut base) = (0usize, 0.0_f64, 0.0_f64);
    for i in 0..n {
        let (with, without) = (luma(shadowed, i), luma(unshadowed, i));
        if without - with > SHADOW_NOISE_DELTA {
            darker += 1;
            lost += without - with;
            base += without;
        }
    }
    let area = darker as f64 / n as f64;
    let margin = if base > 0.0 { lost / base } else { 0.0 };
    // Print the values on a pass also: they are the record for each platform.
    eprintln!(
        "{what}: the key light's shadow darkens {:.2} % of the capture ({darker} px) \
         by {:.2} % (need at least 1 % and more than 5 %)",
        area * 100.0,
        margin * 100.0
    );
    assert!(
        area >= 0.01,
        "{what}: the key light's shadow darkens only {:.2} % of the capture \
         ({darker} px), need at least 1 % — the shadow map did not render",
        area * 100.0
    );
    assert!(
        margin > 0.05,
        "{what}: the shadow takes {:.1} % of the luminance where it falls, \
         need more than 5 %",
        margin * 100.0
    );
}

/// The channel change that an instanced draw must exceed: two times the
/// channel delta of the noise bound for 3D captures (CONTRIBUTING.md).
const INSTANCE_NOISE_DELTA: u8 = 8;

/// The minimum number of pixels that the instanced draws of the venue must
/// cover in the SkiErg capture. The Linux recipe of CI (Xvfb, llvmpipe,
/// Medium) measures 161,707 px. The minimum is 8 times the 250 px of the 3D
/// noise bound.
#[allow(dead_code)]
pub(crate) const INSTANCED_DRAW_MIN_PX: usize = 2000;

/// Asserts that the instanced draws of a venue rasterise, from two grabs of
/// the same frame: `drawn`, and `hidden` with each instanced Model hidden.
/// An instancing that QML assigns at run time can be in the object graph
/// and draw nothing (docs/qt-bridges-notes.md). Thus the twins must differ
/// by more than the noise in at least `min_px` pixels.
#[allow(dead_code)]
pub(crate) fn assert_instanced_draws(
    width: usize,
    height: usize,
    drawn: &[u8],
    hidden: &[u8],
    min_px: usize,
    what: &str,
) -> usize {
    let n = width * height;
    assert!(
        drawn.len() >= n * 3 && hidden.len() >= n * 3,
        "{what}: truncated pixel buffer"
    );
    let changed = changed_pixels(n, drawn, hidden);
    eprintln!(
        "{what}: the venue's instanced draws cover {changed} px by more than delta \
         {INSTANCE_NOISE_DELTA} (need at least {min_px})"
    );
    assert!(
        changed >= min_px,
        "{what}: hiding the venue's instanced draws changes only {changed} px by more than \
         delta {INSTANCE_NOISE_DELTA}, need at least {min_px} — the instanced draws did not \
         render"
    );
    changed
}

/// Returns the number of pixels of two grabs that differ by more than
/// `INSTANCE_NOISE_DELTA` in a channel.
#[allow(dead_code)]
fn changed_pixels(n: usize, a: &[u8], b: &[u8]) -> usize {
    (0..n)
        .filter(|&i| (0..3).any(|c| a[i * 3 + c].abs_diff(b[i * 3 + c]) > INSTANCE_NOISE_DELTA))
        .count()
}

/// The minimum number of pixels that the forced shoulder shapes must change:
/// approximately one third of the 376 px measured on the chase view of the
/// SkiErg (Windows, D3D11).
#[allow(dead_code)]
pub(crate) const CORRECTIVE_SHAPES_MIN_PX: usize = 120;

/// The minimum for the chase view of the rower. There the athlete is smaller
/// and draws a coarser level of detail. The measured value is 98 px
/// (Windows, D3D11).
#[allow(dead_code)]
pub(crate) const CORRECTIVE_SHAPES_ROWER_MIN_PX: usize = 40;

/// The maximum number of pixels that the forced shoulder shapes can change
/// outside their screen region.
#[allow(dead_code)]
pub(crate) const CORRECTIVE_SHAPES_MAX_OUTSIDE_PX: usize = 20;

/// Returns the points of the last "gate shapes region `name`:" line in
/// `log`, as fractions of the width and height of the grab.
#[allow(dead_code)]
pub(crate) fn shape_region(log: &str, name: &str) -> Vec<(f64, f64)> {
    let tag = format!("gate shapes region {name}: ");
    let Some(line) = log.lines().rev().find_map(|line| line.split_once(&tag)) else {
        return Vec::new();
    };
    line.1
        .split_whitespace()
        .filter_map(|point| {
            let (x, y) = point.split_once(',')?;
            Some((x.parse().ok()?, y.parse().ok()?))
        })
        .collect()
}

/// Asserts that Qt draws the two shoulder shapes of the athlete (ADR 0025),
/// from two grabs of the same frame: `rest`, and `forced` with the weights
/// of the two shapes forced. They are shapes 7 and 8 of the model and move
/// only the upper sleeves, which are not the first primitive. The check
/// shows nothing about the other shapes or primitives.
///
/// `region` holds the screen positions of the shape vertices
/// (`gateShapeRegion`). The change must be there, because weights that
/// reach other shapes move pixels at the elbows or the knees.
#[allow(dead_code)]
pub(crate) fn assert_corrective_shapes_draw(
    width: usize,
    height: usize,
    rest: &[u8],
    forced: &[u8],
    region: &[(f64, f64)],
    min_px: usize,
    what: &str,
) -> usize {
    let n = width * height;
    assert!(
        rest.len() >= n * 3 && forced.len() >= n * 3,
        "{what}: truncated pixel buffer"
    );
    assert!(
        !region.is_empty(),
        "{what}: no region was logged for the shapes"
    );
    // A disc around each point: 6 px at a width of 1200 px, more than the
    // 4 px spacing of the points.
    let radius = (width / 200).max(6);
    let mut near = vec![false; n];
    for &(x, y) in region {
        // A point outside the grab saturates to its edge.
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let (cx, cy) = ((x * width as f64) as usize, (y * height as f64) as usize);
        for py in cy.saturating_sub(radius)..(cy + radius + 1).min(height) {
            for px in cx.saturating_sub(radius)..(cx + radius + 1).min(width) {
                let (dx, dy) = (px.abs_diff(cx), py.abs_diff(cy));
                if dx * dx + dy * dy <= radius * radius {
                    near[py * width + px] = true;
                }
            }
        }
    }
    let differs = |i: usize| {
        (0..3).any(|c| rest[i * 3 + c].abs_diff(forced[i * 3 + c]) > INSTANCE_NOISE_DELTA)
    };
    let outside = (0..n).filter(|&i| !near[i] && differs(i)).count();
    let changed = changed_pixels(n, rest, forced) - outside;
    eprintln!(
        "{what}: the forced shoulder shapes change {changed} px by more than delta \
         {INSTANCE_NOISE_DELTA} where they are on screen (need at least {min_px}) and \
         {outside} px elsewhere (at most {CORRECTIVE_SHAPES_MAX_OUTSIDE_PX})"
    );
    assert!(
        outside <= CORRECTIVE_SHAPES_MAX_OUTSIDE_PX,
        "{what}: forcing the shoulder shapes changes {outside} px away from them — the \
         weights reach other shapes"
    );
    assert!(
        changed >= min_px,
        "{what}: forcing the shoulder shapes changes only {changed} px by more than delta \
         {INSTANCE_NOISE_DELTA} where they are, need at least {min_px} — Qt did not draw the \
         model's last shapes there"
    );
    changed
}

/// Returns the gate lines of the app output. A CI log does not show that
/// output, thus a failed capture assertion must include them.
// The smoke test binary also compiles `common/` and does not call this.
#[allow(dead_code)]
pub(crate) fn gate_log_lines(combined: &str) -> String {
    combined
        .lines()
        .filter(|line| {
            line.contains("gate ")
                || line.contains("replay scene rules")
                || line.contains("replay equipment")
                || line.contains("replay textures")
                || line.contains("replay venue")
                || line.contains("gate screenshot")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Returns the bounds of the 3D viewport in a full-window capture.
///
/// The sidebar fills approximately the left 27 %, and the toolbar and
/// transport bars fill the top and bottom.
#[allow(dead_code)]
pub(crate) fn viewport_bounds(width: usize, height: usize) -> (usize, usize, usize, usize) {
    (
        (width as f64 * 0.30) as usize,
        (height as f64 * 0.12) as usize,
        (width as f64 * 0.95) as usize,
        (height as f64 * 0.90) as usize,
    )
}

/// Asserts that the 3D viewport region rendered.
///
/// [`assert_rendered`] samples the full window, thus a black Quick 3D
/// viewport passes because of the sidebar. On macOS with Metal,
/// `grabToImage` gives a black viewport while the live window renders.
#[allow(dead_code)]
pub(crate) fn assert_viewport_rendered(width: usize, height: usize, pixels: &[u8], what: &str) {
    let (x0, y0, x1, y1) = viewport_bounds(width, height);
    assert!(
        x1 > x0 && y1 > y0 && x1 <= width && y1 <= height,
        "{what}: bad viewport bounds"
    );
    let mut samples: Vec<[u8; 3]> = Vec::new();
    for y in (y0..y1).step_by(7) {
        for x in (x0..x1).step_by(7) {
            let at = (y * width + x) * 3;
            samples.push([pixels[at], pixels[at + 1], pixels[at + 2]]);
        }
    }
    let mut set = std::collections::BTreeSet::new();
    for sample in &samples {
        set.insert(*sample);
    }
    let distinct = set.len();
    let mut sum = [0u32; 3];
    for sample in &samples {
        for (channel, value) in sample.iter().enumerate() {
            sum[channel] += u32::from(*value);
        }
    }
    let n = samples.len() as u32;
    let mean = [sum[0] / n, sum[1] / n, sum[2] / n];
    let luminance = (mean[0] * 3 + mean[1] * 6 + mean[2]) / 10;
    assert!(
        distinct >= 16,
        "{what}: the 3D viewport has only {distinct} distinct colours (mean RGB {mean:?}) — \
         it did not render (the sidebar alone satisfies the whole-window check)"
    );
    assert!(
        luminance >= 8,
        "{what}: the 3D viewport is essentially black (mean RGB {mean:?}) — it did not render"
    );
}
