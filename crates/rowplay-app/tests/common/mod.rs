// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared helpers for the app's integration tests (not a test crate itself).

/// Parses a binary P6 PPM into `(width, height, rgb bytes)`.
///
/// The gate's `grabScreen` saves a PPM twin next to every PNG exactly because
/// this format parses without an image dependency.
pub fn parse_ppm(bytes: &[u8]) -> (usize, usize, &[u8]) {
    // P6\n<w> <h>\n255\n<rgb...> — header fields separated by any whitespace.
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

/// Distinct RGB colours plus the share of the most common one, sampled every
/// `step`-th pixel to bound the set size.
pub fn colour_diversity(pixels: &[u8], step: usize) -> (usize, f64) {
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

/// Asserts a rendered screenshot is neither blank nor single-coloured.
pub fn assert_rendered(width: usize, height: usize, pixels: &[u8], what: &str) {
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

/// A luminance change a shadow must exceed: the 3D capture noise bound's
/// channel delta (CONTRIBUTING.md, "Reading captures").
const SHADOW_NOISE_DELTA: f64 = 4.0;

/// Asserts that the key light's shadow renders, from two grabs of the same
/// frame: `shadowed` as the tier sets the light, and `unshadowed` with the
/// light's shadow off.
///
/// Every pixel is compared with itself unshadowed, the local ground or
/// surface under it, so the check measures the shadow's relative contrast
/// and does not depend on the scheme's palette. The shadow must darken at
/// least 1 % of the capture by more than the noise delta, and those pixels
/// must lose more than 5 % of their luminance on average: a shadow map that
/// fails renders the twins alike.
///
/// It replaced a check that compared the capture's centre with its right
/// edge in the Medium captures, which have no shadows at all (the tier rules
/// cast them at High and Ultra only). Once the replay hid the sidebar the
/// centre sampled the athlete and hull, so it compared their albedo with the
/// water's: the light scheme passed and the dark one, whose water is about
/// as dark as the athlete, failed at 4.9 % (Metal).
#[allow(dead_code)]
pub fn assert_shadows(width: usize, height: usize, shadowed: &[u8], unshadowed: &[u8], what: &str) {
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
    // Printed on a pass too: the figures per platform are the check's record
    // (docs/qt-bridges-notes.md, "Three gate assertions").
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

/// A channel change an instanced draw must exceed: twice the 3D capture
/// noise bound's channel delta (CONTRIBUTING.md, "Reading captures").
const INSTANCE_NOISE_DELTA: u8 = 8;

/// The pixels the venue's instanced draws must cover in the SkiErg capture.
/// Measured under CI's Linux recipe (Xvfb, llvmpipe, Medium): 161,707 px
/// (#121, 2026-12-02). The floor is eight times the 3D noise bound's 250 px
/// and far below the measurement, so a camera or venue retune does not trip
/// it, while a twin pair whose instanced draws rendered nothing differs by
/// noise only.
#[allow(dead_code)]
pub const INSTANCED_DRAW_MIN_PX: usize = 2000;

/// Asserts that a venue's instanced draws rasterise, from two grabs of the
/// same frame: `drawn` as the walk left the venue, and `hidden` with every
/// instanced Model of the shown variant hidden (#121). The inventory proves the
/// object graph; an instancing assigned at run time can be intact there
/// and still draw nothing (docs/qt-bridges-notes.md, the dynamic-content
/// rule), so the twins must differ by more than the noise in at least
/// `min_px` pixels.
#[allow(dead_code)]
pub fn assert_instanced_draws(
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
    // Printed on a pass too, like the shadow check's figures.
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

/// The pixels of two grabs that differ by more than `INSTANCE_NOISE_DELTA`
/// in a channel.
#[allow(dead_code)]
fn changed_pixels(n: usize, a: &[u8], b: &[u8]) -> usize {
    (0..n)
        .filter(|&i| (0..3).any(|c| a[i * 3 + c].abs_diff(b[i * 3 + c]) > INSTANCE_NOISE_DELTA))
        .count()
}

/// The fewest pixels the forced shoulder shapes must change: about a third
/// of the 376 px measured on the SkiErg's chase view (Windows, D3D11,
/// 2026-12-10), at a delta under which identical frames differ in none.
#[allow(dead_code)]
pub const CORRECTIVE_SHAPES_MIN_PX: usize = 120;

/// The same floor on the rower's chase view, where the athlete is smaller
/// and draws a coarser level of detail: well under the 98 px measured
/// (Windows, D3D11, 2026-12-12).
#[allow(dead_code)]
pub const CORRECTIVE_SHAPES_ROWER_MIN_PX: usize = 40;

/// The most pixels the forced shoulder shapes may change away from where
/// they are on screen.
#[allow(dead_code)]
pub const CORRECTIVE_SHAPES_MAX_OUTSIDE_PX: usize = 20;

/// The points of the last "gate shapes region `name`:" line in `log`, as
/// fractions of the grab's width and height.
#[allow(dead_code)]
pub fn shape_region(log: &str, name: &str) -> Vec<(f64, f64)> {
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

/// Asserts that Qt draws the athlete's two shoulder shapes, from two grabs
/// of the same frame: `rest` as the walk posed
/// the athlete, and `forced` with the two shoulder shapes' weights forced
/// (ADR 0025). Those are the model's seventh and eighth shapes and move
/// only the upper sleeves, a primitive past the first, so twins that do not
/// differ mean Qt no longer drives it from the list's seventh and eighth
/// entries. It shows nothing about the other six shapes or primitives.
///
/// `region` holds where the shapes' vertices are on screen
/// (`gateShapeRegion`). The change must be there: weights that reach other
/// shapes move pixels too, at the elbows or the knees.
#[allow(dead_code)]
pub fn assert_corrective_shapes_draw(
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
    // A disc of the margin about each point: 6 px at a 1200 px width, more
    // than the points' 4 px spacing.
    let radius = (width / 200).max(6);
    let mut near = vec![false; n];
    for &(x, y) in region {
        // A point off the grab saturates to its edge.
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

/// The app's gate progress lives in its captured stdout/stderr, invisible in
/// a CI log; a failing capture assertion must carry the relevant lines so
/// the run is diagnosable without a re-push.
// Only the gate test calls this, but common/ compiles into the smoke test
// binary too, where it would be dead code.
#[allow(dead_code)]
pub fn gate_log_lines(combined: &str) -> String {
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

/// The 3D viewport bounds within a full-window capture.
///
/// The sidebar occupies the left ~27% and the toolbar/transport bars the top
/// and bottom, so the Quick 3D viewport is the right ~two-thirds of the
/// middle.
#[allow(dead_code)]
pub fn viewport_bounds(width: usize, height: usize) -> (usize, usize, usize, usize) {
    (
        (width as f64 * 0.30) as usize,
        (height as f64 * 0.12) as usize,
        (width as f64 * 0.95) as usize,
        (height as f64 * 0.90) as usize,
    )
}

/// Asserts the 3D viewport region itself rendered something.
///
/// [`assert_rendered`] samples the whole window, so a black Quick 3D viewport
/// still passes on the strength of the sidebar and chrome. That masks a
/// capture path returning no scene at all: on macOS/Metal `grabToImage` yields
/// a black viewport while the live window renders correctly, so a phase-shot
/// baseline silently becomes black frames. Sampling the viewport region makes
/// a blank 3D area a failure on any platform.
#[allow(dead_code)]
pub fn assert_viewport_rendered(width: usize, height: usize, pixels: &[u8], what: &str) {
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
