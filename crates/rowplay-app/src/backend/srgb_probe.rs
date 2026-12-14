// SPDX-License-Identifier: GPL-3.0-or-later
//! The check of the colour decode of `MapMaterial` (ADR 0028).
//!
//! Qt loads a KTX map as linear data, thus `map-surface.frag` decodes the
//! sRGB values of a colour map itself. The gate walk measures that decode
//! in the real renderer: [`write_maps`] writes a set whose colour map is one
//! known texel, `SrgbProbe.qml` draws it through `MapMaterial` beside a
//! `PrincipledMaterial` with the same colour, and [`check`] compares the two
//! halves of the grab. A missing decode, or a second decode by the sampler,
//! moves each channel by 40 or more.
//!
//! The functions here are pure. The walk writes and reads the files.

use std::path::Path;

use crate::backend::capture_check::parse_ppm;

/// The colour of the probe texel, as the five and six bits of BC1. The
/// channels are above the clamp of the shader (0.45 in linear light, an
/// sRGB value of 179).
pub(crate) const TEXEL_565: [u16; 3] = [28, 50, 23];

/// The largest channel difference that passes: the BC1 decode of the GPU
/// and the 8-bit output differ by one or two.
pub(crate) const TOLERANCE: u8 = 3;

/// The 8-bit sRGB colour that a decoder gives for [`TEXEL_565`] (bit
/// replication). `SrgbProbe.qml` gives it to the `PrincipledMaterial`.
#[must_use]
pub(crate) fn texel_srgb() -> [u8; 3] {
    let [r, g, b] = TEXEL_565;
    // The values fit in u8: 5 and 6 bits shifted to 8.
    [
        ((r << 3) | (r >> 2)) as u8,
        ((g << 2) | (g >> 4)) as u8,
        ((b << 3) | (b >> 2)) as u8,
    ]
}

/// A KTX 1 file of one 4 × 4 level of BC1 (`GL_COMPRESSED_RGB_S3TC_DXT1_EXT`)
/// or BC3 (`GL_COMPRESSED_RGBA_S3TC_DXT5_EXT`), the two formats that
/// `cargo xtask assets materials` writes.
fn ktx(bc3: bool, block: &[u8]) -> Vec<u8> {
    let (internal, base): (u32, u32) = if bc3 {
        (0x83F3, 0x1908)
    } else {
        (0x83F0, 0x1907)
    };
    let mut out = vec![
        0xAB, b'K', b'T', b'X', b' ', b'1', b'1', 0xBB, b'\r', b'\n', 0x1A, b'\n',
    ];
    for field in [
        0x0403_0201_u32,
        0,
        1,
        0,
        internal,
        base,
        4,
        4,
        0,
        0,
        1,
        1,
        0,
    ] {
        out.extend(field.to_le_bytes());
    }
    out.extend(u32::try_from(block.len()).expect("one block").to_le_bytes());
    out.extend(block);
    out
}

/// A BC1 block of one colour: both end points are the colour, and each
/// index is 0.
fn bc1_solid(rgb565: u16) -> [u8; 8] {
    let [lo, hi] = rgb565.to_le_bytes();
    [lo, hi, lo, hi, 0, 0, 0, 0]
}

fn pack_565([r, g, b]: [u16; 3]) -> u16 {
    (r << 11) | (g << 5) | b
}

/// Writes the probe set `probe` into `dir/probe/`: the colour map of
/// [`TEXEL_565`], a flat normal map and an occlusion-roughness map of 1.
///
/// # Errors
///
/// An I/O error of a write.
pub(crate) fn write_maps(dir: &Path) -> std::io::Result<()> {
    let set = dir.join("probe");
    std::fs::create_dir_all(&set)?;
    let colour = ktx(false, &bc1_solid(pack_565(TEXEL_565)));
    // BC3: an alpha block of 128 (x = 0) and a colour block whose green is
    // the middle of six bits (y = 0, 32 / 63 ≈ 0.508).
    let mut normal = vec![128, 128, 0, 0, 0, 0, 0, 0];
    normal.extend(bc1_solid(pack_565([16, 32, 16])));
    let normal = ktx(true, &normal);
    let orm = ktx(false, &bc1_solid(0xFFFF));
    std::fs::write(set.join("probe-color-1k.ktx"), colour)?;
    std::fs::write(set.join("probe-normal-1k.ktx"), normal)?;
    std::fs::write(set.join("probe-orm-1k.ktx"), orm)?;
    Ok(())
}

/// The mean colour of the middle half of `[x0, x1) × [0, height)`.
fn mean(image: &image::RgbImage, x0: u32, x1: u32) -> [f64; 3] {
    let (width, height) = (x1 - x0, image.height());
    let mut sum = [0.0; 3];
    let mut count: f64 = 0.0;
    for y in height / 4..height * 3 / 4 {
        for x in x0 + width / 4..x0 + width * 3 / 4 {
            let pixel = image.get_pixel(x, y).0;
            for (total, channel) in sum.iter_mut().zip(pixel) {
                *total += f64::from(channel);
            }
            count += 1.0;
        }
    }
    sum.map(|total| total / count.max(1.0))
}

/// Compares the two halves of the grab `ppm`: `MapMaterial` on the left,
/// `PrincipledMaterial` on the right. Returns the log line, which starts with
/// "ok" or "FAILED".
#[must_use]
pub(crate) fn check(ppm: &[u8]) -> String {
    let Some(image) = parse_ppm(ppm) else {
        return "FAILED: the grab is not a P6 PPM".to_owned();
    };
    let half = image.width() / 2;
    if half < 8 || image.height() < 8 {
        return format!("FAILED: the grab is {}x{}", image.width(), image.height());
    }
    let map = mean(&image, 0, half);
    let principled = mean(&image, half, half * 2);
    let delta = map
        .iter()
        .zip(principled)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max);
    // A black half is no measurement: the scene did not draw.
    let lit = principled.iter().all(|&channel| channel > 40.0);
    let verdict = if lit && delta <= f64::from(TOLERANCE) {
        "ok"
    } else {
        "FAILED"
    };
    let texel = texel_srgb();
    format!(
        "{verdict}: texel sRGB {texel:?}, MapMaterial ({:.1}, {:.1}, {:.1}), \
         PrincipledMaterial ({:.1}, {:.1}, {:.1}), largest difference {delta:.1} (limit {TOLERANCE})",
        map[0], map[1], map[2], principled[0], principled[1], principled[2]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ppm(left: [u8; 3], right: [u8; 3]) -> Vec<u8> {
        let mut out = b"P6\n16 8\n255\n".to_vec();
        for _ in 0..8 {
            for x in 0..16 {
                out.extend(if x < 8 { left } else { right });
            }
        }
        out
    }

    #[test]
    fn the_texel_is_above_the_clamp_of_the_shader() {
        // 0.45 in linear light is an sRGB value of 179.
        assert_eq!(texel_srgb(), [231, 203, 189]);
        assert!(texel_srgb().iter().all(|&channel| channel > 179));
    }

    #[test]
    fn equal_halves_pass_and_a_double_decode_fails() {
        assert!(check(&ppm([150, 120, 110], [151, 120, 109])).starts_with("ok"));
        // A second decode darkens each channel by 40 or more.
        assert!(check(&ppm([110, 80, 70], [150, 120, 110])).starts_with("FAILED"));
        assert!(check(&ppm([0, 0, 0], [0, 0, 0])).starts_with("FAILED"));
        assert!(check(b"P5\n1 1\n255\n\0").starts_with("FAILED"));
    }

    #[test]
    fn the_maps_are_ktx_1_of_one_block() {
        let dir = std::env::temp_dir().join(format!("rowplay-srgb-probe-{}", std::process::id()));
        write_maps(&dir).expect("write");
        let colour = std::fs::read(dir.join("probe/probe-color-1k.ktx")).expect("colour");
        // The header, the size of the level and one BC1 block.
        assert_eq!(colour.len(), 64 + 4 + 8);
        assert_eq!(&colour[28..32], &0x83F0_u32.to_le_bytes());
        let normal = std::fs::read(dir.join("probe/probe-normal-1k.ktx")).expect("normal");
        assert_eq!(normal.len(), 64 + 4 + 16);
        std::fs::remove_dir_all(dir).expect("clean");
    }
}
