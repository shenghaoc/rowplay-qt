// SPDX-License-Identifier: GPL-3.0-or-later
//! The runtime-error gate's check of its own 3D captures (issue #102).
//!
//! On Intel iris (Mesa 25.2.7, GNOME Wayland, hardware GL) the gate walk's
//! replay grabs came back blank, fully transparent, or showing the previous
//! sport's frame, while every grab logged "saved" and the walk passed. The
//! same walk under llvmpipe captures correctly. Until the cause is known, the
//! walk checks every replay grab right after saving it and refuses one that
//!
//! - is **fully transparent**: the grab's PNG has alpha 0 everywhere, so
//!   nothing was drawn into the grab, not even the shell's opaque background;
//! - is **flat**: one colour covers most of the replay view, so the 3D scene
//!   is missing from it;
//! - shows the **previous sport**: the replay view barely changed since the
//!   last capture taken at another sport, so the scene was not re-rendered
//!   after the switch (the issue's `replay-bike` showed the SkiErg venue and
//!   differed from `replay-ski` by a few bytes, so byte identity alone would
//!   not catch it).
//!
//! The thresholds sit far from what correct captures measure under CI's
//! recipe (Xvfb + llvmpipe; the figures are beside each constant).
//! Everything here is pure: the walk reads the files, this module judges
//! their pixels.

use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Captures refused in this process: a walk that refused one exits non-zero
/// although it ran to the end (`main`).
static REFUSED: AtomicUsize = AtomicUsize::new(0);

/// How many 3D captures this process refused.
#[must_use]
pub fn refused_in_process() -> usize {
    REFUSED.load(Ordering::Relaxed)
}

/// A capture is flat when one colour covers at least this share of the
/// replay view. Correct llvmpipe captures peak at 36 % (the BikeErg's
/// terrace), the issue's blank `replay-row` measured over 99 %, and a scene
/// missing behind the HUD still leaves the window colour on most of the view.
pub const FLAT_SHARE: f64 = 0.6;

/// A capture shows the previous sport when fewer than this share of the
/// replay view's tiles changed since that sport's capture. A real sport
/// switch changed 79–87 % of the tiles under llvmpipe; the HUD's text alone
/// (one language to the next at the compact width, the scene unchanged)
/// changed at most 5 %, and the key light's shadow 1.5 %.
pub const STALE_TILE_SHARE: f64 = 0.2;

/// Tile edge in pixels for the previous-sport comparison.
const TILE: usize = 16;

/// A tile changed when one of its mean channels moved by more than this: twice
/// the 3D capture noise bound's channel delta (CONTRIBUTING.md,
/// "Reading captures"), and a mean over 256 pixels moves far less with noise.
const TILE_DELTA: f32 = 8.0;

/// Every third pixel in each direction is enough to find a dominant colour.
const COLOUR_STEP: usize = 3;

/// A rectangle in pixels, `x1` and `y1` exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
}

impl Rect {
    /// The pixels that fractions of a `width` × `height` capture name, clamped
    /// to it; `None` when nothing of it is left.
    #[must_use]
    pub fn from_fractions(
        width: usize,
        height: usize,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    ) -> Option<Self> {
        let clamp = |value: f64, size: usize| -> usize {
            if value.is_finite() {
                // Both bounds are within 0..=size after the clamp, so the
                // conversion cannot truncate.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let pixels = (value.clamp(0.0, 1.0) * size as f64).round() as usize;
                pixels
            } else {
                0
            }
        };
        let rect = Self {
            x0: clamp(x, width),
            y0: clamp(y, height),
            x1: clamp(x + w, width),
            y1: clamp(y + h, height),
        };
        (rect.x1 > rect.x0 && rect.y1 > rect.y0).then_some(rect)
    }
}

/// An RGB capture, three bytes per pixel, rows top to bottom.
#[derive(Clone, Copy, Debug)]
pub struct Rgb<'a> {
    pub width: usize,
    pub height: usize,
    pub pixels: &'a [u8],
}

impl Rgb<'_> {
    fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.width + x) * 3;
        [self.pixels[i], self.pixels[i + 1], self.pixels[i + 2]]
    }
}

/// Reads the binary P6 PPM that the gate saves beside each PNG (Qt writes
/// `P6\n<w> <h>\n255\n` and no comments); `None` for anything else or a
/// truncated pixel buffer.
#[must_use]
pub fn parse_ppm(bytes: &[u8]) -> Option<Rgb<'_>> {
    let mut fields = [0usize; 3];
    let mut at = 2;
    if bytes.get(..2) != Some(b"P6") {
        return None;
    }
    for field in &mut fields {
        while bytes.get(at)?.is_ascii_whitespace() {
            at += 1;
        }
        let start = at;
        while bytes.get(at)?.is_ascii_digit() {
            at += 1;
        }
        *field = std::str::from_utf8(&bytes[start..at]).ok()?.parse().ok()?;
    }
    // Exactly one whitespace byte separates the header from the pixels.
    if !bytes.get(at)?.is_ascii_whitespace() {
        return None;
    }
    let [width, height, maxval] = fields;
    let pixels = bytes.get(at + 1..)?;
    (maxval == 255 && width > 0 && height > 0 && pixels.len() >= width * height * 3).then(|| Rgb {
        width,
        height,
        pixels: &pixels[..width * height * 3],
    })
}

/// The most common colour in `rect` and the share of the sampled pixels it
/// covers.
#[must_use]
pub fn dominant_colour(image: &Rgb<'_>, rect: Rect) -> ([u8; 3], f64) {
    let mut counts: std::collections::HashMap<[u8; 3], usize> = std::collections::HashMap::new();
    let mut total = 0usize;
    for y in (rect.y0..rect.y1).step_by(COLOUR_STEP) {
        for x in (rect.x0..rect.x1).step_by(COLOUR_STEP) {
            *counts.entry(image.at(x, y)).or_default() += 1;
            total += 1;
        }
    }
    let (colour, count) = counts
        .into_iter()
        .max_by_key(|&(colour, count)| (count, colour))
        .unwrap_or(([0; 3], 0));
    (colour, count as f64 / total.max(1) as f64)
}

/// The mean colour of every whole `TILE` × `TILE` tile in `rect`, row by row.
#[must_use]
pub fn tile_means(image: &Rgb<'_>, rect: Rect) -> Vec<[f32; 3]> {
    let columns = (rect.x1 - rect.x0) / TILE;
    let rows = (rect.y1 - rect.y0) / TILE;
    let mut means = Vec::with_capacity(columns * rows);
    for row in 0..rows {
        for column in 0..columns {
            let mut sum = [0u32; 3];
            for y in 0..TILE {
                for x in 0..TILE {
                    let pixel = image.at(rect.x0 + column * TILE + x, rect.y0 + row * TILE + y);
                    for channel in 0..3 {
                        sum[channel] += u32::from(pixel[channel]);
                    }
                }
            }
            // At most 256 × 255 per channel: exact in an f32.
            #[allow(clippy::cast_precision_loss)]
            means.push(sum.map(|channel| channel as f32 / (TILE * TILE) as f32));
        }
    }
    means
}

/// The share of tiles whose mean moved by more than `TILE_DELTA` in a
/// channel; `None` when the two grids differ in size.
#[must_use]
pub fn changed_tile_share(before: &[[f32; 3]], after: &[[f32; 3]]) -> Option<f64> {
    if before.len() != after.len() || before.is_empty() {
        return None;
    }
    let changed = before
        .iter()
        .zip(after)
        .filter(|(a, b)| (0..3).any(|channel| (a[channel] - b[channel]).abs() > TILE_DELTA))
        .count();
    Some(changed as f64 / before.len() as f64)
}

/// Issue #102's statistics of a whole capture, which the walk logs for every
/// replay grab so that a run on any machine records them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    /// Share of the pixels whose luminance is over 250.
    pub bright: f64,
    /// Luminance at the 5th, 50th and 95th percentiles.
    pub luminance: [u8; 3],
    /// Distinct RGB colours.
    pub colours: usize,
}

impl std::fmt::Display for Stats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [p5, p50, p95] = self.luminance;
        write!(
            f,
            "whole capture: L > 250 on {:.2} %, L p5/p50/p95 {p5}/{p50}/{p95}, {} colours",
            self.bright * 100.0,
            self.colours
        )
    }
}

/// The statistics of a whole capture: Rec. 601 luminance
/// (0.299 R + 0.587 G + 0.114 B), its percentiles from a 256-bin histogram,
/// and every distinct colour counted in a 2^24-bit set.
#[must_use]
pub fn stats(image: &Rgb<'_>) -> Stats {
    let mut histogram = [0usize; 256];
    let mut seen = vec![0u64; (1 << 24) / 64];
    for pixel in image.pixels.as_chunks::<3>().0 {
        let [r, g, b] = pixel.map(u32::from);
        // At most 255 after the division: the weights sum to 1000.
        histogram[((299 * r + 587 * g + 114 * b + 500) / 1000) as usize] += 1;
        let colour = (r << 16 | g << 8 | b) as usize;
        seen[colour / 64] |= 1 << (colour % 64);
    }
    let total = image.width * image.height;
    let percentile = |share: f64| -> u8 {
        let mut below = 0usize;
        for (level, count) in histogram.iter().enumerate() {
            below += count;
            if below as f64 >= share * total as f64 {
                return u8::try_from(level).unwrap_or(u8::MAX);
            }
        }
        u8::MAX
    };
    Stats {
        bright: histogram[251..].iter().sum::<usize>() as f64 / total.max(1) as f64,
        luminance: [percentile(0.05), percentile(0.5), percentile(0.95)],
        colours: seen.iter().map(|word| word.count_ones() as usize).sum(),
    }
}

/// Why the gate refuses a 3D capture, with the measurement that decided it.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    /// Every sampled pixel of the PNG has alpha 0.
    Transparent,
    /// One colour covers `share` of the replay view.
    Flat { colour: [u8; 3], share: f64 },
    /// The replay view changed in only `changed` of its tiles since
    /// `previous`, the last capture at another sport; `identical` when the
    /// two captures are the same bytes.
    PreviousSport {
        previous: String,
        identical: bool,
        changed: f64,
    },
    /// The check could not measure the capture; `why` names the file or
    /// the measure that failed.
    Unreadable { why: &'static str },
}

impl Refusal {
    /// The refusal and its likely cause, for the walk's log.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::Transparent => {
                "fully transparent (alpha 0 in every sampled pixel): nothing was drawn \
                 into the grab, not even the shell's opaque background, so the grab read back a \
                 texture that its render pass never filled (issue #102: hardware GL on Intel iris; \
                 software GL, LIBGL_ALWAYS_SOFTWARE=1, captures correctly)"
                    .to_owned()
            }
            Self::Flat { colour, share } => format!(
                "flat: one colour (#{:02x}{:02x}{:02x}) covers {:.1} % of the replay view, so the 3D \
                 scene is missing from the grab: the View3D's texture was empty or not yet drawn \
                 when the grab composited it (issue #102 on hardware GL), or nothing draws Quick 3D \
                 here (the offscreen platform or QT_QUICK_BACKEND=software; \
                 docs/qt-bridges-notes.md #17)",
                colour[0],
                colour[1],
                colour[2],
                share * 100.0
            ),
            Self::PreviousSport {
                previous,
                identical,
                changed,
            } => {
                let mut text = String::from("shows the previous sport's frame: ");
                if *identical {
                    let _ = write!(text, "byte-identical to {previous}");
                } else {
                    let _ = write!(
                        text,
                        "only {:.1} % of the replay view's {TILE} px tiles changed since {previous}",
                        changed * 100.0
                    );
                }
                text.push_str(
                    ", so the scene was not re-rendered after the sport switch or the grab read a \
                     stale buffer (issue #102: replay-bike showed the SkiErg venue on hardware GL)",
                );
                text
            }
            Self::Unreadable { why } => format!(
                "could not be checked: {why}, so nothing shows that the 3D scene is in the grab"
            ),
        }
    }
}

/// Logs `refusal` of the capture `name` and counts it, so the walk exits
/// with status 3 at its end.
#[must_use]
pub fn refuse(name: &str, refusal: &Refusal) -> String {
    REFUSED.fetch_add(1, Ordering::Relaxed);
    format!("REFUSED {name}: {}", refusal.message())
}

/// The last 3D capture, which the next capture at another sport is compared
/// with.
struct Seen {
    name: String,
    sport: i32,
    width: usize,
    height: usize,
    rect: Rect,
    pixels: Vec<u8>,
    tiles: Vec<[f32; 3]>,
}

/// One walk's 3D capture checks, which remember the previous capture.
#[derive(Default)]
pub struct CaptureCheck {
    previous: Option<Seen>,
}

impl CaptureCheck {
    /// Judges the capture `name` taken at `sport`, whose replay view is
    /// `rect`; `transparent` says whether its PNG has alpha 0 everywhere.
    /// Returns the log line: the measurements on a pass, the refusal and its
    /// likely cause otherwise.
    pub fn assess(
        &mut self,
        name: &str,
        sport: i32,
        image: &Rgb<'_>,
        rect: Rect,
        transparent: bool,
    ) -> String {
        let whole = stats(image);
        let (colour, share) = dominant_colour(image, rect);
        let tiles = tile_means(image, rect);
        let mut change = None;
        let refusal = if transparent {
            Some(Refusal::Transparent)
        } else if share >= FLAT_SHARE {
            Some(Refusal::Flat { colour, share })
        } else {
            self.previous
                .as_ref()
                .filter(|seen| seen.sport != sport)
                .and_then(|seen| {
                    let identical = seen.width == image.width
                        && seen.height == image.height
                        && seen.pixels == image.pixels;
                    let changed = if seen.rect == rect && seen.width == image.width {
                        changed_tile_share(&seen.tiles, &tiles)
                    } else {
                        None
                    };
                    change = changed.map(|changed| (seen.name.clone(), changed));
                    (identical || changed.is_some_and(|changed| changed < STALE_TILE_SHARE)).then(
                        || Refusal::PreviousSport {
                            previous: seen.name.clone(),
                            identical,
                            changed: changed.unwrap_or(0.0),
                        },
                    )
                })
        };
        self.previous = Some(Seen {
            name: name.to_owned(),
            sport,
            width: image.width,
            height: image.height,
            rect,
            pixels: image.pixels.to_vec(),
            tiles,
        });
        if let Some(refusal) = refusal {
            return format!("{}; {whole}", refuse(name, &refusal));
        }
        let mut line = format!(
            "{name} ok: opaque, the top colour covers {:.1} % of the replay view",
            share * 100.0
        );
        if let Some((previous, changed)) = change {
            let _ = write!(
                line,
                ", {:.1} % of its tiles changed since {previous}",
                changed * 100.0
            );
        }
        let _ = write!(line, "; {whole}");
        line
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CaptureCheck, Rect, Rgb, changed_tile_share, dominant_colour, parse_ppm, stats, tile_means,
    };

    const W: usize = 64;
    const H: usize = 48;

    /// A W × H capture: `paint(x, y)` gives each pixel.
    fn capture(paint: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
        let mut pixels = Vec::with_capacity(W * H * 3);
        for y in 0..H {
            for x in 0..W {
                pixels.extend_from_slice(&paint(x, y));
            }
        }
        pixels
    }

    /// A scene: a smooth gradient that differs per `sport`.
    fn scene(sport: u8) -> Vec<u8> {
        capture(|x, y| {
            [
                (x * 4) as u8,
                (y * 5) as u8,
                sport.wrapping_mul(90).wrapping_add((x + y) as u8),
            ]
        })
    }

    fn rgb(pixels: &[u8]) -> Rgb<'_> {
        Rgb {
            width: W,
            height: H,
            pixels,
        }
    }

    const VIEW: Rect = Rect {
        x0: 0,
        y0: 0,
        x1: W,
        y1: H,
    };

    #[test]
    fn parses_qt_ppm_and_refuses_anything_else() {
        let mut file = b"P6\n2 1\n255\n".to_vec();
        file.extend_from_slice(&[1, 2, 3, 4, 5, 6]);
        let image = parse_ppm(&file).expect("a valid PPM");
        assert_eq!((image.width, image.height), (2, 1));
        assert_eq!(image.pixels, &[1, 2, 3, 4, 5, 6]);
        assert!(parse_ppm(&file[..file.len() - 1]).is_none(), "truncated");
        assert!(parse_ppm(b"P5\n2 1\n255\n\0\0").is_none(), "grey map");
        assert!(
            parse_ppm(b"P6\n1 1\n65535\n\0\0\0\0\0\0").is_none(),
            "16-bit"
        );
    }

    #[test]
    fn fractions_clamp_to_the_capture() {
        assert_eq!(
            Rect::from_fractions(100, 50, 0.1, 0.2, 0.5, 2.0),
            Some(Rect {
                x0: 10,
                y0: 10,
                x1: 60,
                y1: 50
            })
        );
        assert_eq!(Rect::from_fractions(100, 50, 0.5, 0.5, 0.0, 0.5), None);
        // A view whose geometry QML could not give is not checked.
        assert_eq!(Rect::from_fractions(100, 50, f64::NAN, 0.0, 1.0, 1.0), None);
    }

    #[test]
    fn the_issue_statistics_of_a_capture() {
        // Three quarters white, one quarter in 16 greys from black.
        let pixels = capture(|x, y| {
            if x < W / 4 {
                [((y % 16) * 16) as u8; 3]
            } else {
                [255; 3]
            }
        });
        let measured = stats(&rgb(&pixels));
        assert!((measured.bright - 0.75).abs() < 1e-9, "{measured:?}");
        assert_eq!(measured.colours, 17);
        // 48 px per grey of 3072: the 5th percentile (154 px) is the fourth grey.
        assert_eq!(measured.luminance, [48, 255, 255]);
        assert_eq!(
            measured.to_string(),
            "whole capture: L > 250 on 75.00 %, L p5/p50/p95 48/255/255, 17 colours"
        );
    }

    #[test]
    fn the_dominant_colour_and_its_share() {
        // The left quarter is red, the rest white.
        let pixels = capture(|x, _| if x < W / 4 { [255, 0, 0] } else { [255; 3] });
        let (colour, share) = dominant_colour(&rgb(&pixels), VIEW);
        assert_eq!(colour, [255; 3]);
        assert!((share - 0.75).abs() < 0.05, "{share}");
    }

    #[test]
    fn tile_changes_ignore_noise_and_count_real_changes() {
        let before = scene(0);
        // The capture noise bound's delta on every pixel moves no tile.
        let noisy: Vec<u8> = before.iter().map(|value| value.saturating_add(4)).collect();
        let a = tile_means(&rgb(&before), VIEW);
        assert_eq!(a.len(), (W / 16) * (H / 16));
        assert_eq!(
            changed_tile_share(&a, &tile_means(&rgb(&noisy), VIEW)),
            Some(0.0)
        );
        assert_eq!(
            changed_tile_share(&a, &tile_means(&rgb(&scene(1)), VIEW)),
            Some(1.0)
        );
        assert_eq!(changed_tile_share(&a, &a[1..]), None);
    }

    #[test]
    fn a_correct_walk_passes_and_records_its_measurements() {
        let mut check = CaptureCheck::default();
        let (row, ski) = (scene(0), scene(1));
        let first = check.assess("replay-row", 0, &rgb(&row), VIEW, false);
        assert!(first.starts_with("replay-row ok: opaque"), "{first}");
        let second = check.assess("replay-ski", 1, &rgb(&ski), VIEW, false);
        assert!(
            second.contains("100.0 % of its tiles changed since replay-row"),
            "{second}"
        );
        // The same sport twice is not compared: a seek may barely move the scene.
        assert!(
            check
                .assess("phase-ski-catch", 1, &rgb(&ski), VIEW, false)
                .contains(" ok: ")
        );
    }

    #[test]
    fn refuses_a_transparent_grab() {
        let mut check = CaptureCheck::default();
        let black = capture(|_, _| [0; 3]);
        let line = check.assess("replay-ghost", 0, &rgb(&black), VIEW, true);
        assert!(
            line.starts_with("REFUSED replay-ghost: fully transparent"),
            "{line}"
        );
    }

    #[test]
    fn refuses_a_flat_view_even_under_a_hud() {
        let mut check = CaptureCheck::default();
        // The window colour, and a HUD strip across the bottom third.
        let blank = capture(|x, y| {
            if y > H * 2 / 3 {
                [(x * 3) as u8, 40, 40]
            } else {
                [246; 3]
            }
        });
        let line = check.assess("replay-row", 0, &rgb(&blank), VIEW, false);
        assert!(
            line.starts_with("REFUSED replay-row: flat: one colour (#f6f6f6)"),
            "{line}"
        );
    }

    #[test]
    fn refuses_the_previous_sport_whether_identical_or_relabelled() {
        let mut check = CaptureCheck::default();
        let ski = scene(1);
        check.assess("replay-ski", 1, &rgb(&ski), VIEW, false);
        let identical = check.assess("replay-bike", 2, &rgb(&ski), VIEW, false);
        assert!(
            identical.contains("byte-identical to replay-ski"),
            "{identical}"
        );
        // The previous sport's scene under new HUD text: one tile of twelve.
        let mut relabelled = ski.clone();
        for y in 0..8 {
            for x in 0..8 {
                relabelled[(y * W + x) * 3] = 255;
            }
        }
        let line = check.assess("replay-ghost", 0, &rgb(&relabelled), VIEW, false);
        assert!(
            line.contains("only 8.3 % of the replay view's 16 px tiles changed since replay-bike"),
            "{line}"
        );
    }

    #[test]
    fn captures_of_another_size_are_not_compared() {
        let mut check = CaptureCheck::default();
        let row = scene(0);
        check.assess("replay-row", 0, &rgb(&row), VIEW, false);
        // The compact window: the left half of the same scene.
        let narrow: Vec<u8> = row
            .chunks(W * 3)
            .flat_map(|line| line[..W / 2 * 3].iter().copied())
            .collect();
        let image = Rgb {
            width: W / 2,
            height: H,
            pixels: &narrow,
        };
        let line = check.assess(
            "replay-compact",
            2,
            &image,
            Rect { x1: W / 2, ..VIEW },
            false,
        );
        assert!(
            !line.contains("REFUSED") && !line.contains("since"),
            "{line}"
        );
    }
}
