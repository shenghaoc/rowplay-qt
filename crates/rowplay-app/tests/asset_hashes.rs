// SPDX-License-Identifier: GPL-3.0-or-later
//! Pins the vendored replay assets (Phase 5a, spec R1.4).
//!
//! Every byte under `assets/replay/` is a byte-for-byte copy of a reviewed
//! upstream artifact; the table below asserts size and SHA-256 per
//! file, and the walk at the end fails on any file the table does not know,
//! so a silent asset swap — or an unreviewed addition — fails CI. Qt-free on
//! purpose: this runs in the default `cargo test`.

use std::path::{Path, PathBuf};

use rowplay_fixtures::sha256_hex;

/// (path relative to `assets/replay/`, byte count, SHA-256).
// One row per reviewed copy: a refresh updates the row from the new file's
// measured size and hash, never the other way round.
#[allow(clippy::unreadable_literal)]
const EXPECTED: &[(&str, u64, &str)] = &[
    (
        "environments/aerial-grass-rock/aerial-grass-rock-diffuse-512.jpg",
        99466,
        "0ba2f50ac5472ea90f9a7110ae8805402592997e0f0c6e5f0ac33c8f3a3e2e34",
    ),
    (
        "environments/aerial-grass-rock/aerial-grass-rock-normal-gl-512.jpg",
        105694,
        "7186ea4554c8a657869af2e5441503126b1060d4008798c2526bf229d58af653",
    ),
    (
        "environments/aerial-grass-rock/aerial-grass-rock-roughness-512.jpg",
        76118,
        "dc7c447546f9b9439b57d1a1ee730f6785c1d6189891ae2d9211949982f4e8fb",
    ),
    (
        "environments/bark-brown-01/bark-brown-01-diffuse-512.jpg",
        123431,
        "3a5c636bf35244e6bf436b5a5da999f29efffa04882c24d42387f80ec9e21049",
    ),
    (
        "environments/bark-brown-01/bark-brown-01-normal-gl-512.jpg",
        140928,
        "572f31a0c68bd0ecd3b1680ae939cb669db901419850525edf0261caf5143170",
    ),
    (
        "environments/bark-brown-01/bark-brown-01-roughness-512.jpg",
        44822,
        "c8392e995cb7040fc022fba4099dcbced67662a3a52ba99c4b7452c627e4b7c0",
    ),
    (
        "environments/brown-planks-03/brown-planks-03-diffuse-512.jpg",
        98228,
        "3b53a63afb2a1ce6ee1fa45e6c7bab5b0241cb5f03f267e8c223b3e7694b66c2",
    ),
    (
        "environments/brown-planks-03/brown-planks-03-normal-gl-512.jpg",
        40437,
        "6ef4b139a08ef9f0bf75e84c0182176d5866fa2e4364c0ba5685b45e16834f37",
    ),
    (
        "environments/brown-planks-03/brown-planks-03-roughness-512.jpg",
        46319,
        "edc3f1996678a5d3ba5a306180ff6b4a0d0364b9cbdcf4e2ef0362cafbf0e3ee",
    ),
    (
        "environments/brushed-concrete-2/brushed-concrete-2-diffuse-512.jpg",
        61922,
        "e0552acd803f63c2e055aac8c096f5a1dddc4668cd3008017bcdc0f46a2e173f",
    ),
    (
        "environments/brushed-concrete-2/brushed-concrete-2-normal-gl-512.jpg",
        68254,
        "18a8e69e29c18478b07ac00cdb4ceada80f3be3a5fdfd4a0b3b05824ba2fd7b4",
    ),
    (
        "environments/brushed-concrete-2/brushed-concrete-2-roughness-512.jpg",
        41777,
        "500e543fa6bf4a14a43233352ff6273b326ab63f0e49b5d0af14edb729e43f55",
    ),
    (
        "environments/cobblestone-floor-03/cobblestone-floor-03-diffuse-512.jpg",
        100997,
        "999a8745fbf6996860e9c64995728c97185032389201931b29ff6f80691ff0e9",
    ),
    (
        "environments/cobblestone-floor-03/cobblestone-floor-03-normal-gl-512.jpg",
        83551,
        "947b46c737dbfe5890e264636ec437be09665a8a227a11c8b8228eec4089c335",
    ),
    (
        "environments/cobblestone-floor-03/cobblestone-floor-03-roughness-512.jpg",
        49569,
        "daeab61257a199ae69efd7ecd278f7555ed5a68ef0ba4f43fa9f7e8c492e7281",
    ),
    (
        "environments/concrete-floor-painted/concrete-floor-painted-diffuse-512.jpg",
        113161,
        "19c89793bd4a07d5f233799a0a372da2faa58b9ecf50d47220e762ba9101dd1e",
    ),
    (
        "environments/concrete-floor-painted/concrete-floor-painted-normal-gl-512.jpg",
        73925,
        "20253d5ec67097b4ee522afd787e926396add5c55a2565bc40fe3917ccecb66a",
    ),
    (
        "environments/concrete-floor-painted/concrete-floor-painted-roughness-512.jpg",
        114214,
        "0ba04433f0a61569d4e1d19eef1e947364ad43280b92ebb0e4c7bf5cd98cc613",
    ),
    (
        "environments/dry-river-pebbles/dry-river-pebbles-diffuse-512.jpg",
        116529,
        "717c0d224a024e72909504dbbe9e26f85914894067b29c909a5241df0b526662",
    ),
    (
        "environments/dry-river-pebbles/dry-river-pebbles-normal-gl-512.jpg",
        146796,
        "a35aeba24d6e3744771053a5e9074d29a89afbee185bfc6917dc87245085db6d",
    ),
    (
        "environments/dry-river-pebbles/dry-river-pebbles-roughness-512.jpg",
        69869,
        "cebf7ff77629c6ea308bfc46358314a515aeb59d076153a58712a87159cd1470",
    ),
    (
        "environments/forest-leaves-04/forest-leaves-04-diffuse-512.jpg",
        146693,
        "0c4a19d3e4f81ac2bd28475d1c0c15e0b951cf68e6b35a72ec48bdd790331b47",
    ),
    (
        "environments/forest-leaves-04/forest-leaves-04-normal-gl-512.jpg",
        173272,
        "d3b4bed87b801470ec1567bb582a618883ce06e6051298db38731a28362c4644",
    ),
    (
        "environments/forest-leaves-04/forest-leaves-04-roughness-512.jpg",
        121895,
        "001bfa94e88d2debe0b3f91c8aa72577a6d4db4e79392ba9d0354b1c86d5b925",
    ),
    (
        "environments/forrest-ground-01/forrest-ground-01-diffuse-512.jpg",
        130009,
        "655b2425d9b18d150c4a7854002e9c71ed1c321f72a8b2f929436ea557af0acb",
    ),
    (
        "environments/forrest-ground-01/forrest-ground-01-normal-gl-512.jpg",
        152007,
        "07b8bb3fa23ceb43b6f5ebdccdb49786f78222ab16a33941597c577b87e25938",
    ),
    (
        "environments/forrest-ground-01/forrest-ground-01-roughness-512.jpg",
        63945,
        "632e6bc9faf39d25afae2af708524e7a30e4daf05eba6eee7f6b66923e79958d",
    ),
    (
        "environments/leafy-grass/leafy-grass-diffuse-512.jpg",
        130499,
        "92cd6d767e9502ab4d8b1aed49b6f40e16d4b9c761020e833681fabe371506d4",
    ),
    (
        "environments/leafy-grass/leafy-grass-normal-gl-512.jpg",
        150504,
        "946fc165aa732befa8bbfe55073c66d1662c2463998bc24cfeb37afd32f8afaa",
    ),
    (
        "environments/leafy-grass/leafy-grass-roughness-512.jpg",
        40551,
        "6cca720bf619d284bedd2dac4be5a6126a3abfa566fc410312efdb9f0392391d",
    ),
    (
        "environments/rock-01/rock-01-diffuse-512.jpg",
        120693,
        "1ee06fb1752c9eab2b21d7e89e7912efd5981b923e72a6e30f5ce4c3e3bc5898",
    ),
    (
        "environments/rock-01/rock-01-normal-gl-512.jpg",
        110358,
        "6025fd703dd261b8edcbb39b21223a850f291b1b8e7564f80d7037b48160b087",
    ),
    (
        "environments/rock-01/rock-01-roughness-512.jpg",
        99142,
        "511ba59e965cdc61ee16d30cfc5b5e19cec2e99986945cc48cad0e14767766d0",
    ),
    (
        "environments/snow-02/snow-diffuse-512.jpg",
        62514,
        "0ae627f87a222d82dfe2f311ef1ba427432fdc58268d4cbcfbbff7764f4f6492",
    ),
    (
        "environments/snow-02/snow-normal-gl-512.jpg",
        156254,
        "5bc9092efa6c2d73cd6b0f04c9ed790b4c3beeed4400938911eb405918a5cc0e",
    ),
    (
        "environments/snow-02/snow-roughness-512.jpg",
        42246,
        "507717de6130d18c2c057ffbc4ae1575a32a5ea26e338deff6827032c4d5399f",
    ),
    (
        "environments/wood-floor/wood-floor-diffuse-512.jpg",
        74574,
        "763103fd5fb60cc18b1f3764bff98fbb666ab0c74512ec90f8f12626f59cb50e",
    ),
    (
        "environments/wood-floor/wood-floor-normal-gl-512.jpg",
        26004,
        "0096fb6be668196d968459efd93cd482e16a6f62fd8b86807346930fb6a58613",
    ),
    (
        "environments/wood-floor/wood-floor-roughness-512.jpg",
        66641,
        "6a639e0d23c6133df3a7906a8aa0ebdadfe9dba0472221dc21d7dc16fe2bcdc4",
    ),
    (
        "rowplay-rigs-v3.glb",
        733864,
        "31418f4808b30fa786830129b0b637fc025b6e5ddbb539d848fc8cab74806925",
    ),
    (
        "venues/procedural/snow-groomed-128.png",
        10630,
        "ec67239ff29c551d3f9386850f2a8d7cf4f9012bc78350111cb63afd6c7eb14a",
    ),
    (
        "venues/procedural/snow-groomed-64.png",
        3044,
        "3aac39a5ee7135b57f587a530d4168d566f716581b71ed9e0dcf81d5c827d067",
    ),
    (
        "venues/procedural/water-sheen-128.png",
        11533,
        "f1698cd276a55ed231439e30586ff2925c364c962a3f74d0f48fc73dc84029bf",
    ),
    (
        "venues/procedural/water-sheen-64.png",
        3494,
        "21f08366a14382e5afb0e9aed968ef7e7bb6ab73758eeec578e3e8d3af8c3b51",
    ),
    (
        "venues/rowplay-venue-bike-high.glb",
        1257000,
        "c9d602511d9e8fcec31e9c3ebf631ae52bf5df57827fde6e5e7f1eca03b637b9",
    ),
    (
        "venues/rowplay-venue-bike-high.json",
        17588,
        "fe5431a2090ea89b1901b8c7b8dedec8463c64f8d54d3f08105d504e7704adf5",
    ),
    (
        "venues/rowplay-venue-bike-low.glb",
        52668,
        "72edcdd4f7920f560f64fa8ea23e73fa71fa3eb7af67a30fb59b13506f6de70f",
    ),
    (
        "venues/rowplay-venue-bike-low.json",
        7370,
        "2881d536a6f81b28d4c463725b3a9f69a609e3ae195079ed1d7f9d3e1f9fdeda",
    ),
    (
        "venues/rowplay-venue-bike-medium.glb",
        435412,
        "8b6b21bce86f5ec9d2d82086645ba522d2c28bf544abd1327ae79a5f737ad490",
    ),
    (
        "venues/rowplay-venue-bike-medium.json",
        10197,
        "e54f0a3f62777d04b0ae05949c881eb57228b8a21ee16419b9151d3dda68d5c3",
    ),
    (
        "venues/rowplay-venue-bike-ultra.glb",
        1452864,
        "a41dae5364675539f9e59c667678c728b3724894d029ad94a9ce661e7bcbe958",
    ),
    (
        "venues/rowplay-venue-bike-ultra.json",
        20603,
        "1fee74c1eb748480dd91a4af656b76c84be32f11dc7207d6cea4172666fea827",
    ),
    (
        "venues/rowplay-venue-rower-high.glb",
        908748,
        "964a81298bb38fe54b6c3898a3db2e0cb92afbbe0b3ce2be3bcea89491abc7bb",
    ),
    (
        "venues/rowplay-venue-rower-high.json",
        91750,
        "128f7d5f8dacd65a232d56b54e5425545771cc28b7fd15bca3c85b364c1ecdd4",
    ),
    (
        "venues/rowplay-venue-rower-low.glb",
        386824,
        "c609412411136b5029c042ad05ba34dabb866daead0696c7f8bba3b862fa11a7",
    ),
    (
        "venues/rowplay-venue-rower-low.json",
        22285,
        "c9b27a7c57e09f042991b30835e96d243b8052a896f1a54aae95e12f0775846a",
    ),
    (
        "venues/rowplay-venue-rower-medium.glb",
        747096,
        "1996bf067bc2a7e9211f936197955f084c8073fa865c8d462be385e46f6adafc",
    ),
    (
        "venues/rowplay-venue-rower-medium.json",
        47293,
        "ecb28ed4301e808af1011d19c82a9b3a95af4ef49c214a578375ee5fb28b3893",
    ),
    (
        "venues/rowplay-venue-rower-ultra.glb",
        1122548,
        "3486eed1b6c637f08816c67759b5c7efb010f4c4fda34d43eeabdf8ae8c75c65",
    ),
    (
        "venues/rowplay-venue-rower-ultra.json",
        135099,
        "f5460a5b80f8f30cfb7340b47acff6356d0799df04a7cc9b6951180a63748e75",
    ),
    (
        "venues/rowplay-venue-skierg-high.glb",
        787976,
        "217fdfa0483f29efd7ab54c54ca4d623782b3d660e337689d81a0261ead75dfb",
    ),
    (
        "venues/rowplay-venue-skierg-high.json",
        111533,
        "76d3906e1e5144afabb3ae34ff42a4f8616d703c5e2e205ea4acc60d57727ee9",
    ),
    (
        "venues/rowplay-venue-skierg-low.glb",
        419116,
        "d3debeead44db6117d0327ee2db799b48c2c794de805f3065d34e35412b255bd",
    ),
    (
        "venues/rowplay-venue-skierg-low.json",
        18021,
        "39de8397cdc7e87b2243038c1f65d3277033ab1cf720b9ad7c8f21520b8ce695",
    ),
    (
        "venues/rowplay-venue-skierg-medium.glb",
        720856,
        "ca61b72400ec87842c90d576f7535cfda15f37996c95d3ef7d737bdf139cea99",
    ),
    (
        "venues/rowplay-venue-skierg-medium.json",
        57729,
        "b60e4e246340be1d404e85981f4e89d58b1aa2ddea9ffd6d79d4068db4580a23",
    ),
    (
        "venues/rowplay-venue-skierg-ultra.glb",
        1104968,
        "dee072effbaf6a0d5800b4562ff11553a0a96e47148a8331f87e223367d746a0",
    ),
    (
        "venues/rowplay-venue-skierg-ultra.json",
        163323,
        "70c9fc4842732e4f254435a92b9ee5bd0c222bf7dcc9e3dd54915e49e56fbb6c",
    ),
];

/// Documentation that ships with the assets but carries no hash pin.
const UNPINNED_DOCS: &[&str] = &["environments/README.md", "venues/README.md"];

/// The application icon set under `assets/icon/` (Phase 9): the web app's
/// icon vendored from rowplay `static/` (MIT) and the two platform icon
/// files derived from it. Same rule as the replay
/// assets: every byte pinned, nothing unlisted.
#[allow(clippy::unreadable_literal)]
const ICON_EXPECTED: &[(&str, u64, &str)] = &[
    (
        "rowplay-icon-512.png",
        11671,
        "d1f7f39db9793d207f776523a3b070179f23c281d17bba8e437be4f7ba9c2f85",
    ),
    (
        "rowplay-icon.svg",
        235,
        "e311af0126c298efe7a58a0baab82275fd5a18b36400163ef4b7ab240bd5e1e1",
    ),
    (
        "rowplay-qt.icns",
        27268,
        "4d3fbb81d605bca9c89cb82e78efd70a7143c9f606fefc5064bb0caaa72cfb14",
    ),
    (
        "rowplay-qt.ico",
        109905,
        "fedf66ddcea7d3de40c0ea8a126e1a0fb10674991e036271d16fbdee88ba9d14",
    ),
];

fn assets_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("replay")
}

const AUTHORED: &[&str] = &[
    "authored/MANIFEST.json",
    "authored/athlete-skin-normal.png",
    "authored/athlete-skin-surface.png",
    "authored/buoy.glb",
    "authored/impostor-tree-broadleaf-a.png",
    "authored/impostor-tree-broadleaf-b.png",
    "authored/impostor-tree-conifer.png",
    "authored/instances/course.xml",
    "authored/instances/dressing-bench.xml",
    "authored/instances/dressing-bollard.xml",
    "authored/instances/dressing-finish-buoy.xml",
    "authored/instances/dressing-flagpole.xml",
    "authored/instances/dressing-life-ring.xml",
    "authored/instances/dressing-trestle-hull.xml",
    "authored/instances/impostor-tree-broadleaf-a.xml",
    "authored/instances/impostor-tree-broadleaf-b.xml",
    "authored/instances/impostor-tree-conifer.xml",
    "authored/instances/vegetation-reeds.xml",
    "authored/instances/vegetation-shrub.xml",
    "authored/instances/vegetation-tree-broadleaf-a.xml",
    "authored/instances/vegetation-tree-broadleaf-b.xml",
    "authored/instances/vegetation-tree-conifer.xml",
    "authored/instances/vegetation-tree-poplar.xml",
    "authored/rowplay-athlete.blend",
    "authored/rowplay-athlete.glb",
    "authored/rowing-dressing.blend",
    "authored/rowing-dressing.glb",
    "authored/rowing-environment.blend",
    "authored/rowing-environment.glb",
    "authored/rowing-shell.glb",
    "authored/ski-pole.glb",
    "authored/sky-bike-dark.hdr",
    "authored/sky-bike-dark.ktx",
    "authored/sky-bike-light.hdr",
    "authored/sky-bike-light.ktx",
    "authored/sky-ski-dark.hdr",
    "authored/sky-ski-dark.ktx",
    "authored/sky-ski-light.hdr",
    "authored/sky-ski-light.ktx",
    "authored/sources/rowplay-human-base-male-v1.4.1.blend",
    "authored/water-normal.png",
];

/// The authored pack's plain-Git budget (ADR 0011). Blender Phase 3 raised it
/// from 4 to 6 MiB for the environment's `.blend` source and its outputs,
/// and Blender Phase 4 to 8 MiB for the dressing's (`docs/blender-audit.md`,
/// "Phase 3" and "Phase 4"). The baked SkiErg and BikeErg skies raised it to
/// 13 MiB for their four probes and HDRs (issue #67, ADR 0016). Phase 5.4
/// adds the exact CC0 snapshot, the modelled athlete and its outputs: about
/// 6.0 MB, for a 20 MiB pack bound. The independent complete-athlete triangle
/// ceiling remains 75,000.
const AUTHORED_PACK_BUDGET: u64 = 20 * 1024 * 1024;

#[test]
fn authored_assets_match_manifest_and_budgets() {
    let dir = assets_dir().join("authored");
    let manifest: serde_json::Value = serde_json::from_slice(
        &std::fs::read(dir.join("MANIFEST.json")).expect("authored manifest"),
    )
    .expect("manifest JSON");
    let files = manifest["files"].as_object().expect("file pins");
    assert_eq!(files.len(), AUTHORED.len() - 1);
    let mut total = 0;
    for (name, pin) in files {
        assert!(AUTHORED.contains(&format!("authored/{name}").as_str()));
        let bytes = std::fs::read(dir.join(name)).expect("authored asset");
        assert_eq!(bytes.len() as u64, pin["bytes"].as_u64().unwrap(), "{name}");
        assert_eq!(
            sha256_hex(&bytes),
            pin["sha256"].as_str().unwrap(),
            "{name}"
        );
        total += bytes.len() as u64;
    }
    assert!(
        total <= AUTHORED_PACK_BUDGET,
        "authored pack exceeds {AUTHORED_PACK_BUDGET} bytes"
    );
    assert!(manifest["buoyTriangles"].as_u64().unwrap() <= 5000);
    assert!(manifest["textureMax"].as_u64().unwrap() <= 1024);
    // Blender Phase 2: the shell and both oars as drawn (build.rs recounts
    // them from the GLB itself through rowing_shell::validate_rowing_shell).
    let shell = &manifest["shell"];
    assert_eq!(shell["budget"].as_u64(), Some(60_000));
    assert!(shell["triangles"]["rendered"].as_u64().unwrap() <= 60_000);
    // Blender Phase 6: one pole's three leaves (build.rs recounts them
    // through ski_pole::validate_ski_pole).
    let pole = &manifest["skiPole"];
    assert_eq!(pole["budget"].as_u64(), Some(2_000));
    assert!(pole["triangles"]["total"].as_u64().unwrap() <= 2_000);
    // tools/blender/build_all.py writes Qt's instance table, one buoy per
    // line, so a moved buoy is a one-line diff.
    let course = table("course");
    assert_eq!(course.len(), 256);
    assert_eq!(
        manifest["buoyInstances"].as_u64(),
        Some(course.len() as u64)
    );
    for buoy in course {
        assert_eq!(buoy.tier, None);
        assert_eq!(buoy.position[1], 0.0);
        let radius = buoy.position[0].hypot(buoy.position[2]);
        assert!((radius - 23.1).abs() < 1e-5 || (radius - 33.3).abs() < 1e-5);
    }
}

/// One placed instance of an authored table.
struct Placed {
    /// Its tier, when the table is tiered.
    tier: Option<usize>,
    position: [f64; 3],
    /// Its uniform scale.
    scale: f64,
}

/// One authored instance table (`assets/replay/authored/instances/`), as
/// the exporters write it.
fn table_text(name: &str) -> String {
    let path = assets_dir()
        .join("authored")
        .join("instances")
        .join(format!("{name}.xml"));
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The instances of an authored table, one per line.
fn table(name: &str) -> Vec<Placed> {
    let text = table_text(name);
    let attribute = |line: &str, key: &str| -> Option<Vec<f64>> {
        let (_, rest) = line.split_once(&format!(" {key}=\""))?;
        let (value, _) = rest.split_once('"')?;
        Some(
            value
                .split(' ')
                .map(|n| n.parse().expect("a number"))
                .collect(),
        )
    };
    let instances: Vec<Placed> = text
        .lines()
        .filter(|line| line.contains("<Instance "))
        .map(|line| {
            let p = attribute(line, "position").expect("a position");
            let s = attribute(line, "scale").unwrap_or_else(|| vec![1.0; 3]);
            assert!(
                s.iter().all(|v| *v == s[0]),
                "{name}: a scale that is not uniform"
            );
            Placed {
                tier: attribute(line, "tier").map(|tier| tier[0] as usize),
                position: [p[0], p[1], p[2]],
                scale: s[0],
            }
        })
        .collect();
    assert_eq!(
        text.lines().count(),
        instances.len() + 3,
        "{name}: one instance per line"
    );
    instances
}

/// The instances each tier shows, from a tiered table sorted by tier (the
/// scene's instanceCountOverride draws a prefix of it).
fn tier_counts(name: &str) -> [u64; 4] {
    rowplay_viewmodel::replay::instance_table::tier_counts(&table_text(name))
        .unwrap_or_else(|error| panic!("{name}: {error}"))
        .map(|count| count as u64)
}

/// Blender Phase 3: the environment is exported from the committed `.blend`
/// (`tools/blender/export_environment.py`). The manifest records which source
/// the GLB and the instance tables came from, and their budgets; the triangle
/// counts are recounted from the GLB, every budget is pinned here, and the
/// instance tables keep the invariants the scene relies on.
#[test]
fn the_environment_matches_its_source_and_budgets() {
    use rowplay_viewmodel::replay::environment::{
        ENVIRONMENT_VARIANTS as VARIANTS, validate_environment,
    };
    let dir = assets_dir().join("authored");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("MANIFEST.json")).unwrap()).unwrap();
    let environment = &manifest["environment"];
    // The outputs were exported from exactly the committed source.
    assert_eq!(
        environment["source"].as_str(),
        Some("rowing-environment.blend")
    );
    let blend = std::fs::read(dir.join("rowing-environment.blend")).unwrap();
    assert_eq!(
        environment["sourceSha256"].as_str(),
        Some(sha256_hex(&blend).as_str()),
        "rowing-environment.blend changed without a re-export (cargo xtask blender environment)"
    );
    let budget = &environment["budget"];
    let triangles = environment["triangles"].as_object().unwrap();
    // The exporter's counts, checked against the GLB's own accessors.
    let recount = validate_environment(&std::fs::read(dir.join("rowing-environment.glb")).unwrap())
        .expect("the environment GLB honours its contract");
    assert_eq!(triangles.len(), recount.triangles.len());
    for (part, count) in &recount.triangles {
        assert_eq!(
            triangles[part.as_str()].as_u64(),
            Some(*count),
            "{part}: the manifest's triangle count is not the GLB's"
        );
    }
    for part in ["terrain", "far-bank", "woodland"] {
        assert!(
            triangles[part].as_u64().unwrap() <= budget[part].as_u64().unwrap(),
            "{part} over budget"
        );
    }
    for variant in VARIANTS {
        assert!(triangles[variant].as_u64().unwrap() <= budget["variant"].as_u64().unwrap());
    }
    assert_eq!(triangles.len(), 3 + VARIANTS.len());
    for (key, limit) in [
        ("terrain", 16_000),
        ("far-bank", 8_000),
        ("woodland", 6_000),
        ("variant", 800),
    ] {
        assert_eq!(
            budget[key].as_u64(),
            Some(limit),
            "the {key} budget moved; update docs/blender-audit.md"
        );
    }
    for (key, limits) in [
        ("instances", [100, 200, 300, 400]),
        ("drawn", [60_000, 90_000, 120_000, 150_000]),
    ] {
        let pinned: serde_json::Map<String, serde_json::Value> = ["low", "medium", "high", "ultra"]
            .into_iter()
            .zip(limits)
            .map(|(tier, limit)| (tier.to_owned(), serde_json::Value::from(limit)))
            .collect();
        assert_eq!(
            budget[key].as_object(),
            Some(&pinned),
            "the {key} budgets moved; update docs/blender-audit.md"
        );
    }

    // One table per variant, one instance per line, so a moved tree is a
    // one-line diff, and sorted by tier, so each tier is a prefix of it.
    let tiers = ["low", "medium", "high", "ultra"];
    let mut shown = [0_u64; 4];
    let mut drawn = [0_u64; 4];
    for variant in VARIANTS {
        let name = format!("vegetation-{variant}");
        for plant in table(&name) {
            let radius = plant.position[0].hypot(plant.position[2]);
            // Clear of the course: the outer buoy ring is at 33.3 m and the
            // quay at 36.2 m or beyond; only reeds stand in the shallows, and
            // the island's lawn (Blender Phase 4, inside 12.4 m) has its trees.
            let floor = if variant == "reeds" { 35.0 } else { 38.2 };
            assert!(
                radius >= floor || radius <= 12.4,
                "{variant} at r {radius:.2} m"
            );
            assert!((0.3..=2.0).contains(&plant.scale));
        }
        let counts = tier_counts(&name);
        assert!(
            counts[0] > 0,
            "{variant} has no Low instance: an empty instance table is not drawn"
        );
        let recorded: Vec<u64> = environment["instances"][variant]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_u64().unwrap())
            .collect();
        assert_eq!(recorded, counts, "{variant} tier counts");
        for (i, count) in counts.iter().enumerate() {
            shown[i] += count;
            drawn[i] += count * triangles[variant].as_u64().unwrap();
        }
    }
    for (i, tier) in tiers.iter().enumerate() {
        assert_eq!(environment["shown"][tier].as_u64(), Some(shown[i]));
        assert_eq!(environment["drawnTriangles"][tier].as_u64(), Some(drawn[i]));
        assert!(shown[i] <= budget["instances"][tier].as_u64().unwrap());
        assert!(drawn[i] <= budget["drawn"][tier].as_u64().unwrap());
    }
}

/// The far bank's tree line (`tools/blender/impostors.py`): one card image
/// and one instance table per tree variant, made from the committed
/// environment source. The manifest records that source and the budgets;
/// the images' sizes, the tables' rows and every budget are checked here.
#[test]
fn the_tree_line_cards_match_their_source_and_budgets() {
    use rowplay_viewmodel::replay::environment::ENVIRONMENT_CARDS as CARDS;
    let dir = assets_dir().join("authored");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("MANIFEST.json")).unwrap()).unwrap();
    let impostors = &manifest["impostors"];
    assert_eq!(
        impostors["source"].as_str(),
        Some("rowing-environment.blend")
    );
    let blend = std::fs::read(dir.join("rowing-environment.blend")).unwrap();
    assert_eq!(
        impostors["sourceSha256"].as_str(),
        Some(sha256_hex(&blend).as_str()),
        "rowing-environment.blend changed without new cards (cargo xtask blender impostors)"
    );
    let budget = &impostors["budget"];
    let pinned: serde_json::Map<String, serde_json::Value> = ["low", "medium", "high", "ultra"]
        .into_iter()
        .zip([500, 750, 1000, 1000])
        .map(|(tier, limit)| (tier.to_owned(), serde_json::Value::from(limit)))
        .collect();
    assert_eq!(budget["cards"].as_object(), Some(&pinned));
    assert_eq!(budget["texels"].as_u64(), Some(131_072));
    assert_eq!(budget["bytes"].as_u64(), Some(262_144));
    let ring: Vec<f64> = impostors["ring"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_f64().unwrap())
        .collect();
    assert_eq!(ring, [240.0, 300.0]);
    assert_eq!(impostors["cards"].as_object().unwrap().len(), CARDS.len());

    let (mut texels, mut bytes) = (0_u64, 0_u64);
    let mut shown = [0_u64; 4];
    for variant in CARDS {
        // The image: an 8-bit RGBA PNG of the size the manifest records.
        let png = std::fs::read(dir.join(format!("impostor-{variant}.png"))).unwrap();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n") && &png[12..16] == b"IHDR");
        let field = |at: usize| u64::from(u32::from_be_bytes(png[at..at + 4].try_into().unwrap()));
        let (width, height) = (field(16), field(20));
        assert_eq!((png[24], png[25]), (8, 6), "{variant}: 8-bit RGBA");
        let card = &impostors["cards"][variant];
        assert_eq!(card["pixels"][0].as_u64(), Some(width));
        assert_eq!(card["pixels"][1].as_u64(), Some(height));
        texels += width * height;
        bytes += png.len() as u64;

        // The table: every card on the ridge, facing the basin's centre, as
        // large as its image at one scale.
        let name = format!("impostor-{variant}");
        let text = table_text(&name);
        bytes += text.len() as u64;
        let rows: Vec<&str> = text
            .lines()
            .filter(|line| line.contains("<Instance "))
            .collect();
        assert_eq!(
            text.lines().count(),
            rows.len() + 3,
            "{name}: one card per line"
        );
        let numbers = |line: &str, key: &str| -> Vec<f64> {
            let (_, rest) = line.split_once(&format!(" {key}=\"")).expect(key);
            let (value, _) = rest.split_once('"').unwrap();
            value.split(' ').map(|n| n.parse().unwrap()).collect()
        };
        let metres: Vec<f64> = card["metres"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m.as_f64().unwrap())
            .collect();
        for line in rows {
            let position = numbers(line, "position");
            let radius = position[0].hypot(position[2]);
            assert!(
                (ring[0]..=ring[1]).contains(&radius),
                "{name}: a card at r {radius:.1} m"
            );
            let rotation = numbers(line, "eulerRotation");
            let facing = (-position[0])
                .atan2(-position[2])
                .to_degrees()
                .rem_euclid(360.0);
            let off = (rotation[1] - facing + 180.0).rem_euclid(360.0) - 180.0;
            assert!(
                rotation[0] == 0.0 && rotation[2] == 0.0 && off.abs() < 0.02,
                "{name}: a card turned {off:.3} degrees from the basin's centre"
            );
            // Qt's Rectangle is 100 units: the scale is the size in metres
            // over 100, the same factor on both axes (to the table's rounding).
            let scale = numbers(line, "scale");
            let size = (scale[0] * 100.0 / metres[0], scale[1] * 100.0 / metres[1]);
            assert!(
                scale[2] == 1.0 && (0.8..=1.35).contains(&size.0) && (size.0 - size.1).abs() < 1e-3,
                "{name}: a card scaled {size:?}"
            );
        }
        let counts = tier_counts(&name);
        assert!(counts[0] > 0, "{variant} has no Low card");
        let recorded: Vec<u64> = impostors["instances"][variant]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_u64().unwrap())
            .collect();
        assert_eq!(recorded, counts, "{variant} tier counts");
        for (i, count) in counts.iter().enumerate() {
            shown[i] += count;
        }
    }
    for (i, tier) in ["low", "medium", "high", "ultra"].iter().enumerate() {
        assert_eq!(impostors["shown"][tier].as_u64(), Some(shown[i]));
        // Two triangles a card.
        assert_eq!(
            impostors["drawnTriangles"][tier].as_u64(),
            Some(2 * shown[i])
        );
        assert!(shown[i] <= budget["cards"][tier].as_u64().unwrap());
    }
    assert_eq!(impostors["texels"].as_u64(), Some(texels));
    assert!(texels <= budget["texels"].as_u64().unwrap());
    assert_eq!(impostors["bytes"].as_u64(), Some(bytes));
    assert!(bytes <= budget["bytes"].as_u64().unwrap());
}

/// Blender Phase 4: the course dressing is exported from the committed
/// `.blend` (`tools/blender/export_dressing.py`). The manifest records which
/// source the GLB and the instance tables came from, and their budgets; the
/// triangle counts are recounted from the GLB, every budget is pinned here,
/// and the instance tables keep the invariants the scene relies on.
#[test]
fn the_dressing_matches_its_source_and_budgets() {
    use rowplay_viewmodel::replay::dressing::{
        DRESSING_CLASSES, STRUCTURE_BUDGET, STRUCTURES_BUDGET, VARIANT_BUDGET, validate_dressing,
    };
    let dir = assets_dir().join("authored");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("MANIFEST.json")).unwrap()).unwrap();
    let dressing = &manifest["dressing"];
    assert_eq!(dressing["source"].as_str(), Some("rowing-dressing.blend"));
    let blend = std::fs::read(dir.join("rowing-dressing.blend")).unwrap();
    assert_eq!(
        dressing["sourceSha256"].as_str(),
        Some(sha256_hex(&blend).as_str()),
        "rowing-dressing.blend changed without a re-export (cargo xtask blender dressing)"
    );
    let budget = &dressing["budget"];
    assert_eq!(budget["structure"].as_u64(), Some(STRUCTURE_BUDGET));
    assert_eq!(budget["structures"].as_u64(), Some(STRUCTURES_BUDGET));
    assert_eq!(budget["variant"].as_u64(), Some(VARIANT_BUDGET));
    for (key, limits) in [
        ("instances", [10, 40, 80, 120]),
        ("drawn", [4_000, 10_000, 20_000, 30_000]),
    ] {
        let pinned: serde_json::Map<String, serde_json::Value> = ["low", "medium", "high", "ultra"]
            .into_iter()
            .zip(limits)
            .map(|(tier, limit)| (tier.to_owned(), serde_json::Value::from(limit)))
            .collect();
        assert_eq!(
            budget[key].as_object(),
            Some(&pinned),
            "the {key} budgets moved; update docs/blender-audit.md"
        );
    }

    // The GLB's extras name the meshes' classes and roles; its counts are
    // checked against the manifest's.
    let recount = validate_dressing(&std::fs::read(dir.join("rowing-dressing.glb")).unwrap())
        .expect("the dressing GLB honours its contract");
    let triangles = dressing["triangles"].as_object().unwrap();
    assert_eq!(
        triangles.len(),
        recount.structures.len() + recount.variants.len()
    );
    for mesh in recount.structures.iter().chain(&recount.variants) {
        assert_eq!(
            triangles[&mesh.name].as_u64(),
            Some(mesh.triangles),
            "{}: the manifest's triangle count is not the GLB's",
            mesh.name
        );
        assert!(
            mesh.classes
                .iter()
                .all(|class| DRESSING_CLASSES.contains(&class.as_str()))
        );
    }
    let structure_total: u64 = recount.structures.iter().map(|s| s.triangles).sum();
    assert!(structure_total <= STRUCTURES_BUDGET);

    // Instances: one table per variant, one per line, sorted by tier (the
    // scene's instanceCountOverride relies on it), clear of the lanes, the
    // buoys on the water and everything else on the ground or a deck.
    let tiers = ["low", "medium", "high", "ultra"];
    let mut shown = [0_u64; 4];
    let mut drawn = [0_u64; 4];
    for variant in &recount.variants {
        let name = format!("dressing-{}", variant.name);
        for instance in table(&name) {
            let radius = instance.position[0].hypot(instance.position[2]);
            // The lane band (tools/blender/export_dressing.py): the buoy
            // rings at 23.1 and 33.3 m, the blades to about 33 m.
            assert!(
                !(22.8..=33.6).contains(&radius),
                "{} at r {radius:.2} m",
                variant.name
            );
            assert!((0.5..=2.0).contains(&instance.scale));
            if variant.name == "finish-buoy" {
                assert_eq!(instance.position[1], 0.0, "a finish buoy floats at 0 m");
            }
        }
        let counts = tier_counts(&name);
        // Furniture may be absent at Low; a variant with no instance at a
        // tier is hidden by a binding in the generated scene.
        assert!(
            counts[3] > 0,
            "{} has no instance at any tier",
            variant.name
        );
        let recorded: Vec<u64> = dressing["instances"][&variant.name]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_u64().unwrap())
            .collect();
        assert_eq!(recorded, counts, "{} tier counts", variant.name);
        for (i, count) in counts.iter().enumerate() {
            shown[i] += count;
            drawn[i] += count * variant.triangles;
        }
    }
    for (i, tier) in tiers.iter().enumerate() {
        assert_eq!(dressing["shown"][tier].as_u64(), Some(shown[i]));
        assert_eq!(dressing["drawnTriangles"][tier].as_u64(), Some(drawn[i]));
        assert!(shown[i] <= budget["instances"][tier].as_u64().unwrap());
        assert!(drawn[i] <= budget["drawn"][tier].as_u64().unwrap());
    }
}

/// Blender Phase 3: the water normal's tile is the one the scene repeats.
/// `RowingWater.qml` draws Qt's 100-unit Rectangle scaled by 60 (6000 m) and
/// repeats the texture `scaleU` times, so one tile is 6000 / scaleU metres.
#[test]
fn the_water_tile_matches_the_scene() {
    let dir = assets_dir().join("authored");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("MANIFEST.json")).unwrap()).unwrap();
    let water = &manifest["water"];
    let tile = water["tile"].as_f64().unwrap();
    let size = water["size"].as_u64().unwrap();
    assert!(size <= manifest["textureMax"].as_u64().unwrap());
    let qml =
        std::fs::read_to_string(assets_dir().join("../../qml/RowPlay/Replay/RowingWater.qml"))
            .unwrap();
    let number = |needle: &str| -> f64 {
        let start = qml.find(needle).unwrap_or_else(|| panic!("{needle} moved")) + needle.len();
        qml[start..]
            .split(|c: char| !(c.is_ascii_digit() || c == '.'))
            .find(|s| !s.is_empty())
            .unwrap()
            .parse()
            .unwrap()
    };
    assert!(qml.contains("scale: Qt.vector3d(60, 60, 1)"));
    let (u, v) = (number("scaleU:"), number("scaleV:"));
    assert!((u - v).abs() < f64::EPSILON);
    assert!(
        (6000.0 / u - tile).abs() < 1e-9,
        "RowingWater repeats a {} m tile, the generator draws {tile} m",
        6000.0 / u
    );
    // The PNG's own header: width and height at offsets 16 and 20.
    let png = std::fs::read(dir.join("water-normal.png")).unwrap();
    let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
    assert_eq!((u64::from(width), u64::from(height)), (size, size));
}

/// The skin's detail maps (`tools/blender/athlete_detail.py`) are what the
/// manifest's athlete record says: two square PNGs of its size, 8 bits a
/// channel and without alpha. The GLB stays image-free (the athlete's
/// reader refuses images) and `build.rs` binds the maps; `athlete_uv.py`
/// refuses an atlas that leaves the unit square.
#[test]
fn the_athlete_skin_maps_fit_the_atlas() {
    let dir = assets_dir().join("authored");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("MANIFEST.json")).unwrap()).unwrap();
    let detail = &manifest["athlete"]["skinDetail"];
    let size = detail["size"].as_u64().unwrap();
    for key in ["normal", "surface"] {
        let png = std::fs::read(dir.join(detail[key].as_str().unwrap())).unwrap();
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
        assert_eq!((u64::from(width), u64::from(height)), (size, size), "{key}");
        // Bit depth 8, colour type 2 (RGB): no alpha, no 16-bit channel.
        assert_eq!((png[24], png[25]), (8, 2), "{key}");
    }
}

/// The athlete's baked look (`tools/blender/athlete_look.py`) takes its
/// brow, hairline and iris ratios against the light scheme's skin, hair and
/// eye colours. The manifest records the colours the export used; when
/// `Theme.qml` moves one, the athlete is exported again and looked at.
#[test]
fn the_athlete_look_was_baked_against_the_light_palette() {
    let manifest: serde_json::Value = serde_json::from_slice(
        &std::fs::read(assets_dir().join("authored/MANIFEST.json")).unwrap(),
    )
    .unwrap();
    let theme = std::fs::read_to_string(assets_dir().join("../../qml/RowPlay/Theme.qml")).unwrap();
    for (key, property) in [
        ("skin", "replaySkin"),
        ("hair", "replayHair"),
        ("eye", "replayEye"),
    ] {
        let baked = manifest["athlete"]["look"][key].as_str().unwrap();
        // `readonly property color replaySkin: dark ? "#…" : "#…"`: the
        // light scheme's colour is the second.
        let line = theme
            .lines()
            .find(|line| line.contains(&format!("property color {property}:")))
            .unwrap_or_else(|| panic!("{property} moved"));
        let light = line.split('"').nth(3).unwrap();
        assert_eq!(baked, light, "{property} changed: export the athlete again");
    }
    let look =
        std::fs::read_to_string(assets_dir().join("../../tools/blender/athlete_look.py")).unwrap();
    for key in ["skin", "hair", "eye"] {
        let baked = manifest["athlete"]["look"][key].as_str().unwrap();
        assert!(
            look.contains(&format!("'{key}': '{baked}'")),
            "athlete_look.py's PALETTE is not the manifest's {key}"
        );
    }
}

/// ADR 0002: original common assets are MIT. ADR 0021 permits exactly the
/// reviewed CC0 base and three CC0 + MIT derivatives. Every file needs its
/// approved row, and no row may name a file the pack does not have.
#[test]
fn every_authored_asset_has_its_approved_provenance_row() {
    let provenance = std::fs::read_to_string(assets_dir().join("../../ASSET_PROVENANCE.md"))
        .expect("read ASSET_PROVENANCE.md");
    let mut rows = std::collections::BTreeMap::new();
    for line in provenance.lines() {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        if let Some(path) = cells.get(1).and_then(|cell| {
            cell.strip_prefix("`assets/replay/")
                .and_then(|rest| rest.strip_suffix('`'))
                .filter(|rel| rel.starts_with("authored/"))
        }) {
            let licence = cells.get(2).copied().unwrap_or_default().to_owned();
            assert!(
                rows.insert(path.to_owned(), licence).is_none(),
                "{path} has two provenance rows"
            );
        }
    }
    for rel in AUTHORED {
        let licence = rows
            .get(*rel)
            .unwrap_or_else(|| panic!("assets/replay/{rel} has no row in ASSET_PROVENANCE.md"));
        let expected = match *rel {
            "authored/sources/rowplay-human-base-male-v1.4.1.blend" => "CC0-1.0",
            "authored/rowplay-athlete.blend" | "authored/rowplay-athlete.glb" => "MIT AND CC0-1.0",
            _ => "MIT",
        };
        assert_eq!(
            licence, expected,
            "assets/replay/{rel}: ADR 0002/0021 licence"
        );
    }
    let listed: Vec<_> = rows
        .keys()
        .filter(|rel| !AUTHORED.contains(&rel.as_str()))
        .collect();
    assert!(
        listed.is_empty(),
        "provenance rows for missing files: {listed:?}"
    );
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).expect("read assets/replay") {
        let path = entry.expect("dir entry").path();
        let rel = format!(
            "{prefix}{}",
            path.file_name().expect("file name").to_string_lossy()
        );
        if path.is_dir() {
            walk(&path, &format!("{rel}/"), out);
        } else {
            out.push(rel);
        }
    }
}

#[test]
fn vendored_assets_match_the_reviewed_hashes() {
    let dir = assets_dir();
    for (rel, size, digest) in EXPECTED {
        let path = dir.join(rel);
        let bytes = std::fs::read(&path)
            .unwrap_or_else(|error| panic!("vendored asset missing: {rel} ({error})"));
        assert_eq!(
            bytes.len() as u64,
            *size,
            "{rel}: byte count changed; re-copy the file from its pinned source              and re-pin this row (ASSET_PROVENANCE.md)"
        );
        assert_eq!(
            sha256_hex(&bytes),
            *digest,
            "{rel}: SHA-256 changed; a silent asset swap is a review event"
        );
    }
}

#[test]
fn no_unpinned_file_under_assets_replay() {
    let mut present = Vec::new();
    walk(&assets_dir(), "", &mut present);
    present.sort();
    let mut unknown: Vec<&String> = present
        .iter()
        .filter(|rel| {
            !EXPECTED.iter().any(|&(known, _, _)| known == rel.as_str())
                && !UNPINNED_DOCS.contains(&rel.as_str())
                && !AUTHORED.contains(&rel.as_str())
        })
        .collect();
    unknown.sort();
    assert!(
        unknown.is_empty(),
        "unpinned files under assets/replay: {unknown:?}; add them to the \
         expectation table and ASSET_PROVENANCE.md, or delete them"
    );
    assert_eq!(
        present.len(),
        EXPECTED.len() + UNPINNED_DOCS.len() + AUTHORED.len(),
        "asset inventory drift"
    );
    // ADR 0009 set a 50 MB tripwire when the next asset family's size was
    // unknown. Phase 6a measured the baked venues (ADR 0011): the whole
    // `assets/replay/` tree is ~18.3 MiB, two orders of magnitude below
    // GitHub's per-file limits, so assets stay in plain Git (no LFS) and the
    // total ceiling is raised to 100 MB. The next doubling is again a
    // decision point.
    const LFS_TRIPWIRE_BYTES: u64 = 100 * 1024 * 1024;
    let mut total = 0;
    for rel in AUTHORED {
        total += std::fs::metadata(assets_dir().join(rel)).unwrap().len();
    }
    for (rel, size, _) in EXPECTED {
        total += size;
        assert!(
            *size <= LFS_TRIPWIRE_BYTES,
            "{rel} is over the per-file tripwire ({size} B); ADR 0011 (which \
             raised ADR 0009's ceiling) must be revisited before vendoring a \
             file this large"
        );
    }
    assert!(
        total <= LFS_TRIPWIRE_BYTES,
        "assets/replay totals {total} B, over the ADR 0011 plain-Git \
         tripwire ({LFS_TRIPWIRE_BYTES} B); write a follow-up ADR (Git LFS \
         or split packs) before vendoring more"
    );
}

/// The icon set is pinned like the replay assets and, like them, admits no
/// unlisted file: a stray export in `assets/icon/` would otherwise ship in
/// nobody's package and drift from ASSET_PROVENANCE.md unnoticed.
#[test]
fn icon_assets_match_their_pins_and_nothing_else_is_present() {
    let dir = assets_dir().parent().expect("assets/").join("icon");
    for (rel, size, sha) in ICON_EXPECTED {
        let path = dir.join(rel);
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        assert_eq!(bytes.len() as u64, *size, "{rel}: size");
        assert_eq!(sha256_hex(&bytes), *sha, "{rel}: SHA-256");
    }
    let mut present = Vec::new();
    walk(&dir, "", &mut present);
    present.sort();
    let unknown: Vec<&String> = present
        .iter()
        .filter(|rel| {
            !ICON_EXPECTED
                .iter()
                .any(|&(known, _, _)| known == rel.as_str())
        })
        .collect();
    assert!(
        unknown.is_empty(),
        "unpinned files under assets/icon: {unknown:?}; add them to ICON_EXPECTED and \
         ASSET_PROVENANCE.md, or delete them"
    );
    assert_eq!(present.len(), ICON_EXPECTED.len(), "icon inventory drift");
}
