// SPDX-License-Identifier: GPL-3.0-or-later
//! The CC0 sources and the material maps that come from them (ADR 0028).
//!
//! `just assets-fetch` and `just assets-materials` run the two parts:
//!
//! - `fetch` downloads each source of `assets/cc0-sources.json` into
//!   `.cache/cc0/`, which Git ignores. A file with a different byte count or
//!   SHA-256 is an error, and the task does not keep it. The task follows a
//!   redirect only to a host or a file server of the site of the source.
//! - `materials` makes the maps of `assets/replay/materials/` from the
//!   cache. Qt Quick 3D loads them from KTX 1 files with stored mip levels
//!   (`assets/replay/materials/README.md`).

use std::io::{Cursor, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use image::{GrayImage, RgbImage};
use serde::Deserialize;
use sha2::{Digest as _, Sha256};
use texpresso::{Algorithm, Format, Params};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// A site that ADR 0028 permits.
struct Site {
    /// The name of the site in `assets/cc0-sources.json`.
    name: &'static str,
    /// The hosts of the page and of the download address of a source.
    hosts: &'static [&'static str],
    /// The file servers of the site. A download address of the site can
    /// redirect to them.
    servers: &'static [&'static str],
}

/// The sites that ADR 0028 permits.
const SITES: [Site; 2] = [
    Site {
        name: "ambientcg.com",
        hosts: &["ambientcg.com"],
        // `https://ambientcg.com/get?file=...` redirects to the file server
        // of ambientCG.
        servers: &["acg-download.struffelproductions.com"],
    },
    Site {
        name: "polyhaven.com",
        hosts: &["polyhaven.com", "dl.polyhaven.org", "api.polyhaven.com"],
        servers: &[],
    },
];

/// The largest number of redirects of one download.
const REDIRECT_LIMIT: usize = 5;

/// The name that the task gives to the sites. The API terms of Poly Haven
/// make a name of the software necessary.
const USER_AGENT: &str = "rowplay-qt";

/// The largest source that the task downloads (bytes).
const SOURCE_LIMIT: u64 = 512 * 1024 * 1024;

const MANIFEST: &str = "assets/cc0-sources.json";
const CACHE: &str = ".cache/cc0";
const MATERIALS: &str = "assets/replay/materials";

/// The CC0 sources and the material maps that come from them (ADR 0028).
#[derive(Parser)]
struct Args {
    #[command(subcommand)]
    part: Part,
}

#[derive(Subcommand)]
enum Part {
    /// Download the pinned CC0 sources into .cache/cc0/ and compare each SHA-256.
    Fetch,
    /// Make assets/replay/materials/ from the fetched sources.
    Materials {
        /// Make only this set, for example `snow005`. Without it, the task
        /// makes each set.
        #[arg(long)]
        set: Option<String>,
    },
}

/// One pinned source of `assets/cc0-sources.json`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    /// The name of the source in this repository.
    id: String,
    /// `ambientcg.com` or `polyhaven.com`.
    site: String,
    /// The identifier of the asset on the site.
    asset: String,
    /// The page of the asset.
    page: String,
    /// The download address, from the site or its API.
    url: String,
    /// The file name in the cache.
    file: String,
    /// The resolution of the download, as the site names it.
    resolution: String,
    /// The SPDX identifier of the licence.
    licence: String,
    bytes: u64,
    sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sources {
    sources: Vec<Source>,
}

/// The source maps of a set, as the site packs them.
enum Maps {
    /// An ambientCG archive: the `id` of the source, and the prefix of its
    /// entries. The entries are `<prefix>_Color.jpg`, `_NormalGL.jpg`,
    /// `_Roughness.jpg`, `_AmbientOcclusion.jpg` and `_Metalness.jpg`.
    Archive {
        source: &'static str,
        prefix: &'static str,
    },
    /// Poly Haven map files, each the `id` of a pinned source: the colour,
    /// the OpenGL normal and the `arm` map, which holds the occlusion in
    /// red, the roughness in green and the metalness in blue.
    Files {
        color: &'static str,
        normal: &'static str,
        arm: &'static str,
    },
}

/// One set of material maps.
struct MaterialSet {
    /// The directory and the file prefix of the set.
    name: &'static str,
    /// The source maps.
    maps: Maps,
    /// The archive has an ambient occlusion map. Without one, the
    /// occlusion is 1. [`Maps::Files`] always has one.
    occlusion: bool,
    /// The archive has a metalness map. Without one, the metalness is 0.
    /// [`Maps::Files`] always has one.
    metalness: bool,
    /// Write the colour map. A surface that keeps its own colour does not
    /// use it.
    color_map: bool,
    /// Write the occlusion and roughness map. The second set of a surface
    /// (`MapMaterial.soilSet`) does not use it.
    orm_map: bool,
    /// The edge of the maps of the archive in pixels.
    size: u32,
    /// The edge of the largest level written, and its name in a file name.
    /// A smaller edge than `size` drops the top levels of the chain, thus
    /// the file is the mip tail of the full set.
    keep: u32,
    label: &'static str,
}

impl MaterialSet {
    const fn new(name: &'static str, source: &'static str, prefix: &'static str) -> Self {
        Self {
            name,
            maps: Maps::Archive { source, prefix },
            occlusion: true,
            metalness: false,
            color_map: true,
            orm_map: true,
            size: 1024,
            keep: 1024,
            label: "1k",
        }
    }
}

/// A Poly Haven set of the rowing venue: its colour, normal and packed maps
/// at 1K, kept from 512 px down. The structures keep the colours of their
/// mesh, and the colour map gives the boards and the stains.
const fn venue_set(
    name: &'static str,
    color: &'static str,
    normal: &'static str,
    arm: &'static str,
) -> MaterialSet {
    MaterialSet {
        maps: Maps::Files { color, normal, arm },
        keep: 512,
        label: "512",
        ..MaterialSet::new(name, "", "")
    }
}

const SETS: [MaterialSet; 11] = [
    MaterialSet::new("grass004", "ambientcg-grass004-1k", "Grass004_1K-JPG"),
    // The earth of the rowing bank.
    MaterialSet {
        maps: Maps::Files {
            color: "polyhaven-grass-path-2-diff-1k",
            normal: "polyhaven-grass-path-2-nor-gl-1k",
            arm: "polyhaven-grass-path-2-arm-1k",
        },
        orm_map: false,
        keep: 512,
        label: "512",
        ..MaterialSet::new("grass_path_2", "", "")
    },
    // The velodrome infield. The scheme gives the colour; the maps give the
    // worn paint.
    MaterialSet {
        maps: Maps::Files {
            color: "polyhaven-concrete-floor-painted-diff-1k",
            normal: "polyhaven-concrete-floor-painted-nor-gl-1k",
            arm: "polyhaven-concrete-floor-painted-arm-1k",
        },
        // A texel of 512 px over the tile of 3 m is 6 mm. From about 5 m out
        // a pixel of the chase camera is larger than that, thus a level of
        // 1,024 px would show only on the nearest metres of the infield.
        keep: 512,
        label: "512",
        ..MaterialSet::new("concrete_floor_painted", "", "")
    },
    // The snow keeps the colours of the scheme.
    MaterialSet {
        color_map: false,
        ..MaterialSet::new("snow010a", "ambientcg-snow010a-1k", "Snow010A_1K-JPG")
    },
    // The bicycle keeps the colours of the scheme and of the rider.
    MaterialSet {
        color_map: false,
        occlusion: false,
        metalness: false,
        keep: 512,
        label: "512",
        ..MaterialSet::new("leather037", "ambientcg-leather037-1k", "Leather037_1K-JPG")
    },
    MaterialSet {
        color_map: false,
        occlusion: false,
        metalness: false,
        keep: 512,
        label: "512",
        ..MaterialSet::new("rubber004", "ambientcg-rubber004-1k", "Rubber004_1K-JPG")
    },
    MaterialSet {
        color_map: false,
        occlusion: false,
        ..MaterialSet::new("snow005", "ambientcg-snow005-1k", "Snow005_1K-JPG")
    },
    venue_set(
        "weathered_planks",
        "polyhaven-weathered-planks-diff-1k",
        "polyhaven-weathered-planks-nor-gl-1k",
        "polyhaven-weathered-planks-arm-1k",
    ),
    venue_set(
        "japanese_cedar_planks",
        "polyhaven-japanese-cedar-planks-diff-1k",
        "polyhaven-japanese-cedar-planks-nor-gl-1k",
        "polyhaven-japanese-cedar-planks-arm-1k",
    ),
    venue_set(
        "box_profile_metal_sheet",
        "polyhaven-box-profile-metal-sheet-diff-1k",
        "polyhaven-box-profile-metal-sheet-nor-gl-1k",
        "polyhaven-box-profile-metal-sheet-arm-1k",
    ),
    venue_set(
        "concrete_wall_008",
        "polyhaven-concrete-wall-008-diff-1k",
        "polyhaven-concrete-wall-008-nor-gl-1k",
        "polyhaven-concrete-wall-008-arm-1k",
    ),
];

fn main() -> ExitCode {
    match run(&Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// Returns the repository root, 2 levels above this crate.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the repository root is 2 levels up")
        .to_path_buf()
}

fn run(args: &Args) -> Result<()> {
    let root = repo_root();
    let sources = read_sources(&root)?;
    match args.part {
        Part::Fetch => fetch(&root, &sources)?,
        Part::Materials { ref set } => materials(&root, &sources, set.as_deref())?,
    }
    Ok(())
}

fn read_sources(root: &Path) -> Result<Vec<Source>> {
    let path = root.join(MANIFEST);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let sources: Sources = serde_json::from_str(&text).map_err(|e| format!("{MANIFEST}: {e}"))?;
    for source in &sources.sources {
        check_source(source)?;
    }
    Ok(sources.sources)
}

/// Refuses a source that ADR 0028 does not permit.
fn check_source(source: &Source) -> Result<()> {
    let refuse = |reason: String| Err(format!("{MANIFEST}: {}: {reason}", source.id).into());
    let Some(site) = SITES.iter().find(|site| site.name == source.site) else {
        return refuse(format!("{} is not a permitted site", source.site));
    };
    for address in [&source.url, &source.page] {
        let host = address
            .strip_prefix("https://")
            .and_then(|rest| rest.split(['/', '?', '#']).next());
        if !host.is_some_and(|host| site.hosts.contains(&host)) {
            return refuse(format!(
                "{address} is not an https address of {}",
                source.site
            ));
        }
    }
    if source.licence != "CC0-1.0" {
        return refuse(format!("the licence {} is not CC0-1.0", source.licence));
    }
    let plain = |name: &str| {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            && !name.starts_with('.')
    };
    if !plain(&source.file) || !plain(&source.id) || source.asset.is_empty() {
        return refuse("the id, the asset or the file name is not plain".to_owned());
    }
    if source.resolution.is_empty() || source.bytes == 0 || source.bytes > SOURCE_LIMIT {
        return refuse("the resolution or the byte count is not valid".to_owned());
    }
    if source.sha256.len() != 64 || !source.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return refuse("the SHA-256 is not 64 hexadecimal digits".to_owned());
    }
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// Compares `bytes` with the pin of `source`.
fn verify(source: &Source, bytes: &[u8]) -> Result<()> {
    let digest = sha256_hex(bytes);
    if bytes.len() as u64 != source.bytes || !digest.eq_ignore_ascii_case(&source.sha256) {
        return Err(format!(
            "{}: {} has {} bytes and SHA-256 {digest}; the pin is {} bytes and {}",
            source.id,
            source.file,
            bytes.len(),
            source.bytes,
            source.sha256
        )
        .into());
    }
    Ok(())
}

fn fetch(root: &Path, sources: &[Source]) -> Result<()> {
    let cache = root.join(CACHE);
    std::fs::create_dir_all(&cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    // The task follows each redirect itself, to examine its host.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .build()
        .into();
    for source in sources {
        let path = cache.join(&source.file);
        if let Ok(bytes) = std::fs::read(&path) {
            verify(source, &bytes)?;
            println!("{}: in the cache", source.id);
            continue;
        }
        let bytes = download(&agent, source)?;
        verify(source, &bytes)?;
        keep(&path, &bytes)?;
        println!("{}: {} bytes, SHA-256 correct", source.id, bytes.len());
    }
    Ok(())
}

/// Downloads `source`. A redirect must go to an https address on a host or a
/// file server of the site of the source (ADR 0028).
fn download(agent: &ureq::Agent, source: &Source) -> Result<Vec<u8>> {
    let mut address = source.url.clone();
    for _ in 0..=REDIRECT_LIMIT {
        println!("{}: {address}", source.id);
        let mut response = agent
            .get(&address)
            .header("User-Agent", USER_AGENT)
            .call()
            .map_err(|e| format!("{address}: {e}"))?;
        if response.status().is_redirection() {
            let location = response
                .headers()
                .get("location")
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| format!("{address}: a redirect without a location"))?;
            address = redirect_target(source, &address, location)?;
            continue;
        }
        let mut bytes = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take(SOURCE_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("{address}: {e}"))?;
        return Ok(bytes);
    }
    Err(format!("{}: more than {REDIRECT_LIMIT} redirects", source.url).into())
}

/// Returns the address of a redirect from `address` to `location`. Refuses
/// an address that is not https, or that is not on a host or a file server
/// of the site of `source`.
fn redirect_target(source: &Source, address: &str, location: &str) -> Result<String> {
    let target = url::Url::parse(address)
        .and_then(|base| base.join(location))
        .map_err(|e| format!("{address}: the redirect to {location}: {e}"))?;
    let site = SITES
        .iter()
        .find(|site| site.name == source.site)
        .ok_or_else(|| format!("{} is not a permitted site", source.site))?;
    let permitted = target.scheme() == "https"
        && target.username().is_empty()
        && target.password().is_none()
        && target.port().is_none()
        && target
            .host_str()
            .is_some_and(|host| site.hosts.contains(&host) || site.servers.contains(&host));
    if !permitted {
        return Err(format!(
            "{}: {address} redirects to {target}, which is not an https address of {}. \
             Add a file server of the site to SITES only after you examine it (ADR 0028)",
            source.id, source.site
        )
        .into());
    }
    Ok(target.into())
}

/// Writes `bytes` to `path` through a temporary file in the same directory.
/// Thus an interrupted write leaves no short file at `path`. The temporary
/// file is deleted when a step fails.
fn keep(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().unwrap_or(path);
    let mut file =
        tempfile::NamedTempFile::new_in(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    file.write_all(bytes)
        .and_then(|()| file.as_file().sync_all())
        .map_err(|e| format!("{}: {e}", file.path().display()))?;
    file.persist(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(())
}

/// Reads a source from the cache and compares it with its pin.
fn cached(root: &Path, sources: &[Source], id: &str) -> Result<Vec<u8>> {
    let source = sources
        .iter()
        .find(|source| source.id == id)
        .ok_or_else(|| format!("{MANIFEST} has no source {id}"))?;
    let path: PathBuf = root.join(CACHE).join(&source.file);
    let bytes = std::fs::read(&path)
        .map_err(|e| format!("{}: {e}; run `just assets-fetch`", path.display()))?;
    verify(source, &bytes)?;
    Ok(bytes)
}

fn materials(root: &Path, sources: &[Source], only: Option<&str>) -> Result<()> {
    if let Some(name) = only
        && !SETS.iter().any(|set| set.name == name)
    {
        return Err(format!("{name} is not a material set").into());
    }
    for set in SETS
        .iter()
        .filter(|set| only.is_none_or(|name| set.name == name))
    {
        let decode = |name: &str, bytes: &[u8]| -> Result<image::DynamicImage> {
            let map = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg)?;
            if map.width() != set.size || map.height() != set.size {
                return Err(format!("{name} is not {} px square", set.size).into());
            }
            Ok(map)
        };
        let flat = |value: u8| GrayImage::from_pixel(set.size, set.size, image::Luma([value]));
        let (color, normal, occlusion, roughness, metalness) = match set.maps {
            Maps::Archive { source, prefix } => {
                let archive = cached(root, sources, source)?;
                let mut archive = zip::ZipArchive::new(Cursor::new(archive))?;
                let mut map = |kind: &str| -> Result<image::DynamicImage> {
                    let name = format!("{prefix}_{kind}.jpg");
                    let mut bytes = Vec::new();
                    archive.by_name(&name)?.read_to_end(&mut bytes)?;
                    decode(&name, &bytes)
                };
                let color = map("Color")?.to_rgb8();
                let normal = map("NormalGL")?.to_rgb8();
                let occlusion = if set.occlusion {
                    map("AmbientOcclusion")?.to_luma8()
                } else {
                    flat(255)
                };
                let roughness = map("Roughness")?.to_luma8();
                let metalness = if set.metalness {
                    map("Metalness")?.to_luma8()
                } else {
                    flat(0)
                };
                (color, normal, occlusion, roughness, metalness)
            }
            Maps::Files { color, normal, arm } => {
                let file = |id: &str| -> Result<image::DynamicImage> {
                    decode(id, &cached(root, sources, id)?)
                };
                let arm = file(arm)?.to_rgb8();
                let channel = |index: usize| {
                    GrayImage::from_fn(set.size, set.size, |x, y| {
                        image::Luma([arm.get_pixel(x, y).0[index]])
                    })
                };
                (
                    file(color)?.to_rgb8(),
                    file(normal)?.to_rgb8(),
                    channel(0),
                    channel(1),
                    channel(2),
                )
            }
        };

        // MapMaterial.qml divides the maps by these means, thus a map
        // changes the detail and not the brightness of the surface.
        let mean = mean_linear(&color);
        let shade: f64 = occlusion.pixels().map(|p| f64::from(p.0[0])).sum::<f64>()
            / (255.0 * f64::from(set.size) * f64::from(set.size));
        println!(
            "{}: the mean linear colour is ({:.4}, {:.4}, {:.4}), the mean occlusion is {shade:.4}",
            set.name, mean[0], mean[1], mean[2]
        );

        let dir = root.join(MATERIALS).join(set.name);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        // The levels above `keep` are not written.
        let skip = (set.size / set.keep).trailing_zeros() as usize;
        let maps = [
            ("color", ktx(Format::Bc1, &color_levels(&color)[skip..])),
            ("normal", ktx(Format::Bc3, &normal_levels(&normal)[skip..])),
            (
                "orm",
                ktx(
                    Format::Bc1,
                    &orm_levels(&occlusion, &roughness, &metalness)[skip..],
                ),
            ),
        ];
        for (map, bytes) in maps {
            if (map == "color" && !set.color_map) || (map == "orm" && !set.orm_map) {
                continue;
            }
            let name = format!("{}-{map}-{}.ktx", set.name, set.label);
            std::fs::write(dir.join(&name), &bytes).map_err(|e| format!("{name}: {e}"))?;
            println!(
                "{MATERIALS}/{}/{name}: {} bytes, SHA-256 {}",
                set.name,
                bytes.len(),
                sha256_hex(&bytes)
            );
        }
    }
    Ok(())
}

/// One mip level: RGBA, 8 bits for each channel.
struct Level {
    size: u32,
    rgba: Vec<u8>,
}

fn srgb_to_linear(value: u8) -> f32 {
    let c = f32::from(value) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> u8 {
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Returns the mean of the colour map in linear light. The shader divides
/// the map by it, thus the map changes the detail and not the colour of the
/// surface.
fn mean_linear(color: &RgbImage) -> [f32; 3] {
    let mut sum = [0.0_f64; 3];
    for pixel in color.pixels() {
        for (total, value) in sum.iter_mut().zip(pixel.0) {
            *total += f64::from(srgb_to_linear(value));
        }
    }
    let count = f64::from(color.width()) * f64::from(color.height());
    sum.map(|total| (total / count) as f32)
}

/// Halves a square map of 3 `f32` channels with a 2 by 2 box.
fn halve(size: u32, values: &[[f32; 3]]) -> Vec<[f32; 3]> {
    let half = size / 2;
    let at = |x: u32, y: u32| values[(y * size + x) as usize];
    let mut out = Vec::with_capacity((half * half) as usize);
    for y in 0..half {
        for x in 0..half {
            let quad = [
                at(2 * x, 2 * y),
                at(2 * x + 1, 2 * y),
                at(2 * x, 2 * y + 1),
                at(2 * x + 1, 2 * y + 1),
            ];
            out.push([0, 1, 2].map(|c| quad.iter().map(|texel| texel[c]).sum::<f32>() / 4.0));
        }
    }
    out
}

/// Makes the levels of a map down to 1 px. `store` converts the values of
/// one texel to RGBA bytes.
fn levels(size: u32, mut values: Vec<[f32; 3]>, store: impl Fn([f32; 3]) -> [u8; 4]) -> Vec<Level> {
    assert!(size.is_power_of_two(), "the map edge is a power of two");
    let mut out = Vec::new();
    let mut edge = size;
    loop {
        out.push(Level {
            size: edge,
            rgba: values.iter().flat_map(|&texel| store(texel)).collect(),
        });
        if edge == 1 {
            return out;
        }
        values = halve(edge, &values);
        edge /= 2;
    }
}

/// The colour map. The levels are means in linear light. The file holds
/// sRGB values, and the shader decodes them, because Qt loads a KTX map as
/// linear data.
fn color_levels(color: &RgbImage) -> Vec<Level> {
    let values = color.pixels().map(|p| p.0.map(srgb_to_linear)).collect();
    levels(color.width(), values, |texel| {
        let [r, g, b] = texel.map(linear_to_srgb);
        [r, g, b, 255]
    })
}

/// The OpenGL normal map in the layout of DXT5nm: x in alpha and y in
/// green. The two channels of BC3 with the best precision hold the two
/// components, and the shader computes z.
fn normal_levels(normal: &RgbImage) -> Vec<Level> {
    let values = normal
        .pixels()
        .map(|p| p.0.map(|v| f32::from(v) / 127.5 - 1.0))
        .collect();
    levels(normal.width(), values, |texel| {
        let length = texel.iter().map(|c| c * c).sum::<f32>().sqrt().max(1e-6);
        let pack = |c: f32| ((c / length * 0.5 + 0.5) * 255.0).round() as u8;
        [255, pack(texel[1]), 0, pack(texel[0])]
    })
}

/// Occlusion in red, roughness in green and no metal in blue.
fn orm_levels(occlusion: &GrayImage, roughness: &GrayImage, metalness: &GrayImage) -> Vec<Level> {
    let values = occlusion
        .pixels()
        .zip(roughness.pixels())
        .zip(metalness.pixels())
        .map(|((o, r), m)| [f32::from(o.0[0]), f32::from(r.0[0]), f32::from(m.0[0])])
        .collect();
    levels(occlusion.width(), values, |texel| {
        let [o, r, m] = texel.map(|c| c.round() as u8);
        [o, r, m, 255]
    })
}

/// Writes a KTX 1 file with one level for each entry of `levels`.
///
/// Qt 6.12.1 loads only BC1 without alpha (`GL_COMPRESSED_RGB_S3TC_DXT1_EXT`)
/// and BC3 (`GL_COMPRESSED_RGBA_S3TC_DXT5_EXT`) on Direct3D, Vulkan and
/// OpenGL. Qt Quick 3D stops the process on the sRGB formats and on BC4,
/// BC5, BC7 and ETC2.
fn ktx(format: Format, levels: &[Level]) -> Vec<u8> {
    const GL_RGB: u32 = 0x1907;
    const GL_RGBA: u32 = 0x1908;
    let (internal, base) = match format {
        Format::Bc1 => (0x83F0_u32, GL_RGB),
        Format::Bc3 => (0x83F3, GL_RGBA),
        _ => unreachable!("Qt loads only BC1 and BC3"),
    };
    let params = Params {
        algorithm: Algorithm::ClusterFit,
        ..Params::default()
    };
    let mut out = vec![
        0xAB, b'K', b'T', b'X', b' ', b'1', b'1', 0xBB, b'\r', b'\n', 0x1A, b'\n',
    ];
    let size = levels[0].size;
    let count = u32::try_from(levels.len()).expect("level count");
    // Endianness, glType, glTypeSize, glFormat, glInternalFormat,
    // glBaseInternalFormat, width, height, depth, array elements, faces,
    // levels, key-value bytes.
    for field in [
        0x0403_0201,
        0,
        1,
        0,
        internal,
        base,
        size,
        size,
        0,
        0,
        1,
        count,
        0,
    ] {
        out.extend(field.to_le_bytes());
    }
    for level in levels {
        // A level below one block fills one block with its edge texels.
        let edge = level.size.max(4);
        let mut padded = vec![0_u8; (edge * edge * 4) as usize];
        for y in 0..edge {
            for x in 0..edge {
                let from =
                    ((y.min(level.size - 1) * level.size + x.min(level.size - 1)) * 4) as usize;
                let to = ((y * edge + x) * 4) as usize;
                padded[to..to + 4].copy_from_slice(&level.rgba[from..from + 4]);
            }
        }
        let (width, height) = (edge as usize, edge as usize);
        let mut blocks = vec![0_u8; format.compressed_size(width, height)];
        format.compress(&padded, width, height, params, &mut blocks);
        out.extend(
            u32::try_from(blocks.len())
                .expect("level bytes")
                .to_le_bytes(),
        );
        out.extend(&blocks);
        // BC blocks are 8 or 16 bytes, thus each level ends on 4 bytes.
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source() -> Source {
        Source {
            id: "ambientcg-grass004-1k".to_owned(),
            site: "ambientcg.com".to_owned(),
            asset: "Grass004".to_owned(),
            page: "https://ambientcg.com/a/Grass004".to_owned(),
            url: "https://ambientcg.com/get?file=Grass004_1K-JPG.zip".to_owned(),
            file: "Grass004_1K-JPG.zip".to_owned(),
            resolution: "1K".to_owned(),
            licence: "CC0-1.0".to_owned(),
            bytes: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".to_owned(),
        }
    }

    #[test]
    fn the_committed_manifest_obeys_the_policy() {
        let sources = read_sources(&repo_root()).expect("the manifest");
        let pinned = |id: &str| sources.iter().any(|source| source.id == id);
        for set in &SETS {
            match set.maps {
                Maps::Archive { source, .. } => assert!(pinned(source), "{source}"),
                Maps::Files { color, normal, arm } => {
                    for id in [color, normal, arm] {
                        assert!(pinned(id), "{id}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_source_off_the_two_sites_is_refused() {
        type Change = fn(&mut Source);
        let cases: [(&str, Change); 6] = [
            ("not a permitted site", |s| {
                s.site = "example.com".to_owned();
            }),
            ("not an https address", |s| {
                s.url = "https://example.com/Grass004.zip".to_owned();
            }),
            ("not an https address", |s| {
                s.url = "http://ambientcg.com/get?file=Grass004_1K-JPG.zip".to_owned();
            }),
            ("not an https address", |s| {
                s.page = "https://ambientcg.com.example.com/a".to_owned();
            }),
            ("is not CC0-1.0", |s| s.licence = "CC-BY-4.0".to_owned()),
            ("not plain", |s| s.file = "../Grass004.zip".to_owned()),
        ];
        check_source(&source()).expect("the pinned form");
        for (needle, change) in cases {
            let mut changed = source();
            change(&mut changed);
            let error = check_source(&changed).expect_err("refused").to_string();
            assert!(error.contains(needle), "{error}");
        }
    }

    #[test]
    fn a_download_with_different_bytes_is_refused() {
        verify(&source(), b"abc").expect("the pinned bytes");
        let error = verify(&source(), b"abd").expect_err("refused").to_string();
        assert!(error.contains("the pin is 3 bytes"), "{error}");
        assert!(verify(&source(), b"abcd").is_err());
    }

    #[test]
    fn a_redirect_goes_only_to_a_host_of_the_site() {
        let from = "https://ambientcg.com/get?file=Grass004_1K-JPG.zip";
        for (location, to) in [
            (
                "https://acg-download.struffelproductions.com/file/Grass004_1K-JPG.zip",
                "https://acg-download.struffelproductions.com/file/Grass004_1K-JPG.zip",
            ),
            (
                "/get?file=Grass004_1K-JPG.zip&r=1",
                "https://ambientcg.com/get?file=Grass004_1K-JPG.zip&r=1",
            ),
        ] {
            let target = redirect_target(&source(), from, location).expect(location);
            assert_eq!(target, to);
        }
        for location in [
            "http://acg-download.struffelproductions.com/file/Grass004_1K-JPG.zip",
            "https://example.com/Grass004_1K-JPG.zip",
            "//example.com/Grass004_1K-JPG.zip",
            "https://ambientcg.com.example.com/Grass004_1K-JPG.zip",
            "https://user@ambientcg.com/Grass004_1K-JPG.zip",
            "https://ambientcg.com:8443/Grass004_1K-JPG.zip",
            // A host of the other site.
            "https://dl.polyhaven.org/Grass004_1K-JPG.zip",
        ] {
            let error = redirect_target(&source(), from, location)
                .expect_err(location)
                .to_string();
            assert!(
                error.contains("is not an https address of ambientcg.com"),
                "{error}"
            );
        }
    }

    #[test]
    fn a_kept_file_has_all_its_bytes_and_no_temporary_file_stays() {
        let dir = tempfile::tempdir().expect("a directory");
        let path = dir.path().join("Grass004_1K-JPG.zip");
        keep(&path, b"abc").expect("kept");
        keep(&path, b"abcd").expect("replaced");
        assert_eq!(std::fs::read(&path).expect("the file"), b"abcd");
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .expect("the directory")
            .map(|entry| entry.expect("an entry").file_name())
            .collect();
        assert_eq!(names, ["Grass004_1K-JPG.zip"]);
    }

    #[test]
    fn a_ktx_file_has_each_level_down_to_one_texel() {
        let color = RgbImage::from_pixel(16, 16, image::Rgb([188, 128, 64]));
        let file = ktx(Format::Bc1, &color_levels(&color));
        assert_eq!(&file[1..7], b"KTX 11");
        let field = |index: usize| {
            u32::from_le_bytes(
                file[12 + 4 * index..16 + 4 * index]
                    .try_into()
                    .expect("4 bytes"),
            )
        };
        assert_eq!(
            (field(4), field(6), field(7), field(11)),
            (0x83F0, 16, 16, 5)
        );
        // 16 px is 16 blocks, 8 px is 4 blocks, and 4, 2 and 1 px are 1 block.
        assert_eq!(file.len(), 64 + 5 * 4 + (16 + 4 + 1 + 1 + 1) * 8);
        // A flat map keeps its colour in each level.
        let mut texels = [0_u8; 64];
        Format::Bc1.decompress(&file[file.len() - 8..], 4, 4, &mut texels);
        assert!(texels[0].abs_diff(188) <= 4 && texels[1].abs_diff(128) <= 2);
    }

    #[test]
    fn a_normal_keeps_x_in_alpha_and_y_in_green() {
        let normal = RgbImage::from_pixel(4, 4, image::Rgb([191, 64, 221]));
        let level = &normal_levels(&normal)[0];
        let [r, g, b, a] = level.rgba[..4].try_into().expect("4 bytes");
        assert_eq!((r, b), (255, 0));
        assert!(a > 180 && g < 80, "x {a}, y {g}");
    }
}
