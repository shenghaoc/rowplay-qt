// SPDX-License-Identifier: GPL-3.0-or-later
//! Pins the vendored replay assets.
//!
//! Each file under `assets/replay/` is a byte-for-byte copy of a reviewed
//! upstream artifact. The table gives the size and SHA-256 of each file,
//! and a file that is not in the table fails the test. The test does not
//! use Qt, thus it runs in the default `cargo test`.

use std::path::{Path, PathBuf};

use rowplay_fixtures::sha256_hex;

/// (path relative to `assets/replay/`, byte count, SHA-256).
// On a refresh, write the measured size and hash of the new file to its row.
#[expect(
    clippy::unreadable_literal,
    reason = "measured byte counts, as a refresh writes them"
)]
const EXPECTED: &[(&str, u64, &str)] = &[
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
        "materials/grass004/grass004-color-1k.ktx",
        699172,
        "e5e4b2dc22631b86d4b52a3ca72d8bb6acfcc80f9710e1626f4f43a285504e46",
    ),
    (
        "materials/grass004/grass004-normal-1k.ktx",
        1398236,
        "6745f9d02cd9fb7ddf2f6ffa79b2d82e6e574cc0d7a2bd503ba5b98d64337c2a",
    ),
    (
        "materials/grass004/grass004-orm-1k.ktx",
        699172,
        "9130333b0f32c57739ddbcd9a464a44acc0251bb990fa98f67c652c41b6d8a0d",
    ),
    (
        "materials/leather037/leather037-normal-512.ktx",
        349656,
        "fec3a7b64b2b7bd0daf9ae641d23b886df4a98b89f6d67c195fb1d7a96099b06",
    ),
    (
        "materials/leather037/leather037-orm-512.ktx",
        174880,
        "5706d07ae219e789cd64d96f660064495a867ba060e0c942a5d86d5783e603eb",
    ),
    (
        "materials/rubber004/rubber004-normal-512.ktx",
        349656,
        "f83160ee8e66be202ca19ca1eb0d086f9b25d8648fff0d1fe49d66a919b1a408",
    ),
    (
        "materials/rubber004/rubber004-orm-512.ktx",
        174880,
        "46845c2b6cd9363492da6230f9c74f8f9b8dfab4308aaa7eb24aac131d20fbe9",
    ),
    (
        "materials/snow005/snow005-normal-1k.ktx",
        1398236,
        "884f13ecee29fd97c86540712f1428ed765b0719998a063854e57cecfefc0108",
    ),
    (
        "materials/snow005/snow005-orm-1k.ktx",
        699172,
        "316539354400291344da14fadba5cb93ca7cb5bd5d55743efca8b6769b0e646b",
    ),
    (
        "materials/snow010a/snow010a-normal-1k.ktx",
        1398236,
        "b396682e42afd461e791f9392a0b9f07f30e2f62d7ee61d97d0c057d94b5d1e2",
    ),
    (
        "materials/snow010a/snow010a-orm-1k.ktx",
        699172,
        "cd9f2a99c8728f9b7ebe0664ff9d52d173c4a18bf6e217d71ff87920ad9b7d9c",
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
        "venues/rowplay-venue-bike-high.glb",
        930828,
        "db8e26514aa30face925648dede8512c651287e995298b24f1411ebb9de3c387",
    ),
    (
        "venues/rowplay-venue-bike-high.json",
        14795,
        "7229b6ab54026af485fad54b69a2911f35e2419553cdbdf082143d45f8dd2179",
    ),
    (
        "venues/rowplay-venue-bike-low.glb",
        39292,
        "e7da2ad56abcea4aab69b566d1be837b599098d4dcfb27fd6036e50314bfdc72",
    ),
    (
        "venues/rowplay-venue-bike-low.json",
        6544,
        "8c6c611003bb964adbc7c15208cb7df18b1070f8bfcf2112f2cdf4e2ae6d3675",
    ),
    (
        "venues/rowplay-venue-bike-medium.glb",
        408956,
        "9913191a1d2ee909c579312aef6c47564dfb5c262815438128e801c152cf4a5b",
    ),
    (
        "venues/rowplay-venue-bike-medium.json",
        9372,
        "5ad78157c245ff0bcc8603354c7e0fb5c74b3ae98f5b6e3093da967aa74f6de4",
    ),
    (
        "venues/rowplay-venue-bike-ultra.glb",
        1097624,
        "83569da5332c4b3c2dbb0d8bf9a3b1f1d44dfb3aa08514f4f31172b573f2be24",
    ),
    (
        "venues/rowplay-venue-bike-ultra.json",
        17809,
        "5852a0b70df0559f6b6ae655639b91d0156c66d394758d52712392284e9e9118",
    ),
    (
        "venues/rowplay-venue-skierg-high.glb",
        304592,
        "2674dc93241f4168da97648595ed025e07a8364aa694095890f4c3ef09a3be22",
    ),
    (
        "venues/rowplay-venue-skierg-high.json",
        21205,
        "2bf3ed997c91476caa09f9fe5021acaeed3695845242368b20a79141db264f7e",
    ),
    (
        "venues/rowplay-venue-skierg-low.glb",
        29252,
        "c326dd01a86d7c228379ccdad9ea4bed647da52608b785e5a634e568953d440f",
    ),
    (
        "venues/rowplay-venue-skierg-low.json",
        3775,
        "e94abe6d116dc133b3f2bf91a623306ca0ba4644f1a636df17ac374e512a5777",
    ),
    (
        "venues/rowplay-venue-skierg-medium.glb",
        232528,
        "8f3528b2707dbbdb78ebee2305777cd79bbbc0a99848423864059707f1d0b684",
    ),
    (
        "venues/rowplay-venue-skierg-medium.json",
        14329,
        "6ce101e444fc31a276125f5e897b4e319f91a5f87dbed47bbb65f3ff86a40583",
    ),
    (
        "venues/rowplay-venue-skierg-ultra.glb",
        335204,
        "423b18216b73cf888790e71ddbfeb2c5272a78285355e92f1f90214d7dd27fed",
    ),
    (
        "venues/rowplay-venue-skierg-ultra.json",
        29789,
        "6865e19bb72c956ee5dd2840e08c6c44c8b2532f52cf35e112e913452c21cece",
    ),
];

/// Documentation in the asset tree that has no hash pin.
const UNPINNED_DOCS: &[&str] = &[
    "environments/README.md",
    "materials/README.md",
    "venues/README.md",
];

/// The application icon set under `assets/icon/`: the source icon and the
/// two platform icon files made from it (ASSET_PROVENANCE.md).
#[expect(
    clippy::unreadable_literal,
    reason = "measured byte counts, as a refresh writes them"
)]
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
    "authored/bike-dressing.blend",
    "authored/bike-dressing.glb",
    "authored/bike.blend",
    "authored/bike.glb",
    "authored/buoy.glb",
    "authored/impostor-cards.glb",
    "authored/impostor-ski-cards.glb",
    "authored/impostor-ski-fir.png",
    "authored/impostor-ski-spruce.png",
    "authored/impostor-ski-young-spruce.png",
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
    "authored/instances/impostor-ski-fir.xml",
    "authored/instances/impostor-ski-spruce.xml",
    "authored/instances/impostor-ski-young-spruce.xml",
    "authored/instances/impostor-tree-broadleaf-a.xml",
    "authored/instances/impostor-tree-broadleaf-b.xml",
    "authored/instances/impostor-tree-conifer.xml",
    "authored/instances/ski-dressing-floodlight.xml",
    "authored/instances/ski-forest-fir.xml",
    "authored/instances/ski-forest-spruce.xml",
    "authored/instances/ski-forest-young-spruce.xml",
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
    "authored/ski-bough.png",
    "authored/ski-dressing.blend",
    "authored/ski-dressing.glb",
    "authored/ski-environment.blend",
    "authored/ski-environment.glb",
    "authored/ski-equipment.blend",
    "authored/ski-pole.glb",
    "authored/sources/rowplay-human-base-male-v1.4.1.blend",
    "authored/water-normal.png",
];

/// The plain-Git budget of the authored pack (ADR 0011, ADR 0016). The
/// triangle limit of the complete athlete (75,000) is independent of it.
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
    // `build.rs` counts the shell and the two oars again from the GLB
    // (`rowing_shell::validate_rowing_shell`).
    let shell = &manifest["shell"];
    assert_eq!(shell["budget"].as_u64(), Some(60_000));
    assert!(shell["triangles"]["rendered"].as_u64().unwrap() <= 60_000);
    // The three leaves of one pole and one ski (`ski_pole::validate_ski_pole`).
    let pole = &manifest["skiPole"];
    assert_eq!(pole["budget"].as_u64(), Some(2_000));
    assert!(pole["triangles"]["total"].as_u64().unwrap() <= 2_000);
    // The frame, the crankset, the two wheels and the two pedals
    // (`bike::validate_bike`).
    let bike = &manifest["bike"];
    assert_eq!(bike["budget"].as_u64(), Some(16_000));
    assert!(bike["triangles"]["total"].as_u64().unwrap() <= 16_000);
    // `tools/blender/build_all.py` writes one buoy on each line.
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
    /// The tier, if the table has tiers.
    tier: Option<usize>,
    position: [f64; 3],
    /// The uniform scale.
    scale: f64,
}

/// Returns the text of one authored instance table
/// (`assets/replay/authored/instances/`).
fn table_text(name: &str) -> String {
    let path = assets_dir()
        .join("authored")
        .join("instances")
        .join(format!("{name}.xml"));
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// Returns the instances of an authored table, one for each line.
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

/// Returns the number of instances that each tier shows. The table is in
/// tier order, and `instanceCountOverride` of the scene draws a prefix.
fn tier_counts(name: &str) -> [u64; 4] {
    rowplay_viewmodel::replay::instance_table::tier_counts(&table_text(name))
        .unwrap_or_else(|error| panic!("{name}: {error}"))
        .map(|count| count as u64)
}

/// `tools/blender/export_ski_environment.py` exports the SkiErg environment
/// from the committed `.blend`. This test compares the manifest with the
/// source, the triangle counts of the GLB, the budgets and the instance
/// tables of the forest.
#[test]
fn the_ski_environment_matches_its_source_and_budgets() {
    use rowplay_viewmodel::replay::environment::{
        SKI_ENVIRONMENT_VARIANTS, validate_ski_environment,
    };
    // (part, the limit at Low, Medium, High and Ultra)
    const BUDGET: [(&str, [u64; 4]); 2] = [
        ("terrain", [1_200, 3_200, 7_000, 12_000]),
        ("drifts", [500, 1_200, 2_400, 4_000]),
    ];
    let dir = assets_dir().join("authored");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("MANIFEST.json")).unwrap()).unwrap();
    let environment = &manifest["skiEnvironment"];
    assert_eq!(
        environment["source"].as_str(),
        Some("ski-environment.blend")
    );
    let blend = std::fs::read(dir.join("ski-environment.blend")).unwrap();
    assert_eq!(
        environment["sourceSha256"].as_str(),
        Some(sha256_hex(&blend).as_str()),
        "ski-environment.blend changed without a re-export (cargo xtask blender ski-environment)"
    );
    let triangles = environment["triangles"].as_object().unwrap();
    // Compare the counts of the exporter with the accessors of the GLB.
    let recount =
        validate_ski_environment(&std::fs::read(dir.join("ski-environment.glb")).unwrap())
            .expect("the environment GLB honours its contract");
    assert_eq!(triangles.len(), recount.triangles.len());
    for (name, count) in &recount.triangles {
        assert_eq!(
            triangles[name.as_str()].as_u64(),
            Some(*count),
            "{name}: the manifest's triangle count is not the GLB's"
        );
    }
    for (part, limits) in BUDGET {
        let mut lighter = 0;
        for (tier, limit) in ["low", "medium", "high", "ultra"].into_iter().zip(limits) {
            assert_eq!(
                environment["budget"][part][tier].as_u64(),
                Some(limit),
                "{part} {tier}: the budget of the exporter"
            );
            let count = triangles[format!("{part}-{tier}").as_str()]
                .as_u64()
                .unwrap();
            assert!(count <= limit, "{part} {tier}: {count} over {limit}");
            assert!(count > lighter, "{part} {tier}: a lower tier is lighter");
            lighter = count;
        }
    }

    // The forest: one table for each conifer variant, in tier order.
    let budget = &environment["budget"];
    assert_eq!(
        budget["variant"].as_u64(),
        Some(600),
        "the variant budget moved; update docs/assets.md"
    );
    for (key, limits) in [
        ("instances", [60, 140, 220, 300]),
        ("drawn", [30_000, 70_000, 110_000, 150_000]),
    ] {
        let pinned: serde_json::Map<String, serde_json::Value> = ["low", "medium", "high", "ultra"]
            .into_iter()
            .zip(limits)
            .map(|(tier, limit)| (tier.to_owned(), serde_json::Value::from(limit)))
            .collect();
        assert_eq!(
            budget[key].as_object(),
            Some(&pinned),
            "the {key} budgets moved; update docs/assets.md"
        );
    }
    // The trees stand outside the drift band of the course and 8 m more
    // (`export_ski_environment.py`).
    let course = &environment["course"];
    let floor = course["snowEdge"].as_f64().unwrap() + 6.0 + 8.0;
    let mut shown = [0_u64; 4];
    let mut drawn = [0_u64; 4];
    for variant in SKI_ENVIRONMENT_VARIANTS {
        let triangles_of = triangles[variant].as_u64().unwrap();
        assert!(triangles_of <= 600, "{variant} over its budget");
        let name = format!("ski-forest-{variant}");
        for tree in table(&name) {
            let radius = tree.position[0].hypot(tree.position[2]);
            assert!(radius >= floor, "{variant} at r {radius:.2} m");
            assert!((0.3..=2.0).contains(&tree.scale));
        }
        let counts = tier_counts(&name);
        assert!(
            counts[0] > 0,
            "{variant} has no Low tree: an empty instance table is not drawn"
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
            drawn[i] += count * triangles_of;
        }
    }
    for (i, tier) in ["low", "medium", "high", "ultra"].iter().enumerate() {
        assert_eq!(environment["shown"][tier].as_u64(), Some(shown[i]));
        assert_eq!(environment["drawnTriangles"][tier].as_u64(), Some(drawn[i]));
        assert!(shown[i] <= budget["instances"][tier].as_u64().unwrap());
        assert!(drawn[i] <= budget["drawn"][tier].as_u64().unwrap());
    }
}

/// `tools/blender/export_environment.py` exports the environment from the
/// committed `.blend`. This test compares the manifest with the source, the
/// triangle counts of the GLB, the budgets and the instance tables.
#[test]
fn the_environment_matches_its_source_and_budgets() {
    use rowplay_viewmodel::replay::environment::{
        ENVIRONMENT_VARIANTS as VARIANTS, validate_environment,
    };
    let dir = assets_dir().join("authored");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("MANIFEST.json")).unwrap()).unwrap();
    let environment = &manifest["environment"];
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
    // Compare the counts of the exporter with the accessors of the GLB.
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
            "the {key} budget moved; update docs/assets.md"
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
            "the {key} budgets moved; update docs/assets.md"
        );
    }

    // One table for each variant, in tier order: each tier is a prefix.
    let tiers = ["low", "medium", "high", "ultra"];
    let mut shown = [0_u64; 4];
    let mut drawn = [0_u64; 4];
    for variant in VARIANTS {
        let name = format!("vegetation-{variant}");
        for plant in table(&name) {
            let radius = plant.position[0].hypot(plant.position[2]);
            // Keep clear of the course: the outer buoy ring is at 33.3 m and
            // the quay starts at 36.2 m. Only reeds are in the shallows.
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

/// The tree line of the far bank (`tools/blender/impostors.py`): one card
/// image, one rectangle and one instance table for each tree variant. This
/// test compares the manifest with the source, the image sizes, the
/// rectangles, the table rows and the budgets.
#[test]
fn the_tree_line_cards_match_their_source_and_budgets() {
    use rowplay_viewmodel::replay::environment::{ENVIRONMENT_CARDS, validate_cards};
    check_cards(&CardSet {
        section: "impostors",
        source: "rowing-environment.blend",
        task: "impostors",
        prefix: "impostor-",
        meshes: "impostor-cards.glb",
        validate: validate_cards,
        variants: &ENVIRONMENT_CARDS,
        ring: [240.0, 300.0],
        cards: [500, 750, 1000, 1000],
        texels: 131_072,
        bytes: 262_144,
    });
}

/// The cards of the SkiErg ridges (`impostors.py`, `build_ski`), as the
/// tree line of the far bank.
#[test]
fn the_ski_ridge_cards_match_their_source_and_budgets() {
    use rowplay_viewmodel::replay::environment::{SKI_ENVIRONMENT_CARDS, validate_ski_cards};
    check_cards(&CardSet {
        section: "skiImpostors",
        source: "ski-environment.blend",
        task: "ski-impostors",
        prefix: "impostor-ski-",
        meshes: "impostor-ski-cards.glb",
        validate: validate_ski_cards,
        variants: &SKI_ENVIRONMENT_CARDS,
        ring: [120.0, 260.0],
        cards: [200, 300, 400, 400],
        texels: 65_536,
        bytes: 196_608,
    });
}

/// The pinned contract of one set of cards.
struct CardSet<'a> {
    /// The section of the manifest.
    section: &'a str,
    /// The source file in `authored/`.
    source: &'a str,
    /// The part of `cargo xtask blender` that writes the cards.
    task: &'a str,
    /// The prefix of the image and table names.
    prefix: &'a str,
    /// The GLB with one rectangle for each card, of the size of its image in
    /// metres. Thus each row of a table has one scale for its three axes.
    meshes: &'a str,
    /// The contract of the GLB.
    validate: fn(
        &[u8],
    ) -> Result<
        rowplay_viewmodel::replay::environment::Cards,
        rowplay_viewmodel::replay::glb::AssetError,
    >,
    variants: &'a [&'a str],
    /// The radii of the ring of the cards, in metres.
    ring: [f64; 2],
    /// The card budget of each tier.
    cards: [u64; 4],
    texels: u64,
    bytes: u64,
}

fn check_cards(contract: &CardSet<'_>) {
    let dir = assets_dir().join("authored");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("MANIFEST.json")).unwrap()).unwrap();
    let impostors = &manifest[contract.section];
    assert_eq!(impostors["source"].as_str(), Some(contract.source));
    let blend = std::fs::read(dir.join(contract.source)).unwrap();
    assert_eq!(
        impostors["sourceSha256"].as_str(),
        Some(sha256_hex(&blend).as_str()),
        "{} changed without new cards (cargo xtask blender {})",
        contract.source,
        contract.task
    );
    let budget = &impostors["budget"];
    let pinned: serde_json::Map<String, serde_json::Value> = ["low", "medium", "high", "ultra"]
        .into_iter()
        .zip(contract.cards)
        .map(|(tier, limit)| (tier.to_owned(), serde_json::Value::from(limit)))
        .collect();
    assert_eq!(budget["cards"].as_object(), Some(&pinned));
    assert_eq!(budget["texels"].as_u64(), Some(contract.texels));
    assert_eq!(budget["bytes"].as_u64(), Some(contract.bytes));
    let ring: Vec<f64> = impostors["ring"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_f64().unwrap())
        .collect();
    assert_eq!(ring, contract.ring);
    assert_eq!(
        impostors["cards"].as_object().unwrap().len(),
        contract.variants.len()
    );

    let (mut texels, mut bytes) = (0_u64, 0_u64);
    let mut shown = [0_u64; 4];
    let glb = std::fs::read(dir.join(contract.meshes)).unwrap();
    bytes += glb.len() as u64;
    let rectangles = (contract.validate)(&glb)
        .unwrap_or_else(|error| panic!("{}: {error}", contract.meshes))
        .sizes;
    for variant in contract.variants {
        let name = format!("{}{variant}", contract.prefix);
        let png = std::fs::read(dir.join(format!("{name}.png"))).unwrap();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n") && &png[12..16] == b"IHDR");
        let field = |at: usize| u64::from(u32::from_be_bytes(png[at..at + 4].try_into().unwrap()));
        let (width, height) = (field(16), field(20));
        assert_eq!((png[24], png[25]), (8, 6), "{variant}: 8-bit RGBA");
        let card = &impostors["cards"][variant];
        assert_eq!(card["pixels"][0].as_u64(), Some(width));
        assert_eq!(card["pixels"][1].as_u64(), Some(height));
        texels += width * height;
        bytes += png.len() as u64;

        // Each card is on the ring, points to the centre and has the size of
        // its image at one scale.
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
                "{name}: a card turned {off:.3} degrees from the centre"
            );
            // The rectangle of the card has the size of the image, thus the
            // scale is the size of the card on its three axes.
            let scale = numbers(line, "scale");
            assert!(
                scale.len() == 3
                    && scale[0] == scale[1]
                    && scale[1] == scale[2]
                    && (0.8..=1.35).contains(&scale[0]),
                "{name}: a card scaled {scale:?}"
            );
        }
        let (_, size) = rectangles
            .iter()
            .find(|(card, _)| card == variant)
            .unwrap_or_else(|| panic!("{name}: no rectangle"));
        assert_eq!(size.to_vec(), metres, "{name}: the rectangle is the image");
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

/// `tools/blender/export_dressing.py` exports the course dressing from the
/// committed `.blend`. This test compares the manifest with the source, the
/// triangle counts of the GLB, the budgets and the instance tables.
#[test]
fn the_dressing_matches_its_source_and_budgets() {
    use rowplay_viewmodel::replay::dressing::{
        DRESSING_CLASSES, DRESSING_PREFIX, STRUCTURE_BUDGET, STRUCTURES_BUDGET, VARIANT_BUDGET,
        validate_dressing,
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
            "the {key} budgets moved; update docs/assets.md"
        );
    }

    // The extras of the GLB name the classes and roles of the meshes.
    let recount = validate_dressing(
        &std::fs::read(dir.join("rowing-dressing.glb")).unwrap(),
        DRESSING_PREFIX,
    )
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

    // One table for each variant, in tier order for `instanceCountOverride`.
    // The instances are clear of the lanes. The buoys are on the water, and
    // all others are on the ground or a deck.
    let tiers = ["low", "medium", "high", "ultra"];
    let mut shown = [0_u64; 4];
    let mut drawn = [0_u64; 4];
    for variant in &recount.variants {
        let name = format!("dressing-{}", variant.name);
        for instance in table(&name) {
            let radius = instance.position[0].hypot(instance.position[2]);
            // The lane band (`tools/blender/export_dressing.py`): the buoy
            // rings at 23.1 m and 33.3 m, the blades to approximately 33 m.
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
        // Low can have no furniture. A binding in the generated scene hides
        // a variant that has no instance at a tier.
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

/// `tools/blender/export_ski_dressing.py` exports the SkiErg structures and
/// floodlights from the committed `.blend`. This test compares the manifest
/// with the source, the triangle counts of the GLB, the budgets
/// (docs/assets.md) and the instance table.
#[test]
fn the_ski_dressing_matches_its_source_and_budgets() {
    use rowplay_viewmodel::replay::dressing::{SKI_DRESSING_PREFIX, validate_dressing};
    use rowplay_viewmodel::replay::piste::{APRON_EDGE, INSIDE_EDGE};
    let dir = assets_dir().join("authored");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("MANIFEST.json")).unwrap()).unwrap();
    let dressing = &manifest["skiDressing"];
    assert_eq!(dressing["source"].as_str(), Some("ski-dressing.blend"));
    let blend = std::fs::read(dir.join("ski-dressing.blend")).unwrap();
    assert_eq!(
        dressing["sourceSha256"].as_str(),
        Some(sha256_hex(&blend).as_str()),
        "ski-dressing.blend changed without a re-export (cargo xtask blender ski-dressing)"
    );
    // The exporter examined the structures against this course.
    assert_eq!(dressing["course"]["innerR"].as_f64(), Some(INSIDE_EDGE));
    assert_eq!(dressing["course"]["snowEdge"].as_f64(), Some(APRON_EDGE));
    let budget = &dressing["budget"];
    assert_eq!(budget["structure"].as_u64(), Some(600));
    assert_eq!(budget["structures"].as_u64(), Some(2_000));
    assert_eq!(budget["variant"].as_u64(), Some(120));
    for (key, limits) in [("instances", [0, 4, 6, 8]), ("drawn", [0, 500, 750, 1_000])] {
        for (tier, limit) in ["low", "medium", "high", "ultra"].into_iter().zip(limits) {
            assert_eq!(
                budget[key][tier].as_u64(),
                Some(limit),
                "the {key} budget at {tier} moved; update docs/assets.md"
            );
        }
    }

    let recount = validate_dressing(
        &std::fs::read(dir.join("ski-dressing.glb")).unwrap(),
        SKI_DRESSING_PREFIX,
    )
    .expect("the ski dressing GLB honours its contract");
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
    }
    // The limits of docs/assets.md, on the triangles of the GLB: the manifest
    // can agree with a GLB that is over them.
    for structure in &recount.structures {
        assert!(
            structure.triangles <= 600,
            "{}: {} triangles, over 600 for each SkiErg structure (docs/assets.md)",
            structure.name,
            structure.triangles
        );
    }
    for variant in &recount.variants {
        assert!(
            variant.triangles <= 120,
            "{}: {} triangles, over 120 for each SkiErg furniture variant (docs/assets.md)",
            variant.name,
            variant.triangles
        );
    }
    let structure_total: u64 = recount.structures.iter().map(|s| s.triangles).sum();
    assert!(
        structure_total <= 2_000,
        "the SkiErg structures have {structure_total} triangles, over 2,000 (docs/assets.md)"
    );

    let tiers = ["low", "medium", "high", "ultra"];
    let mut shown = [0_u64; 4];
    let mut drawn = [0_u64; 4];
    for variant in &recount.variants {
        let name = format!("ski-dressing-{}", variant.name);
        for instance in table(&name) {
            // Clear of the course, its margin and the reach of a variant.
            let radius = instance.position[0].hypot(instance.position[2]);
            assert!(
                !(INSIDE_EDGE - 5.0..=APRON_EDGE + 5.0).contains(&radius),
                "{} at r {radius:.2} m",
                variant.name
            );
        }
        let counts = tier_counts(&name);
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

/// `tools/blender/export_bike_dressing.py` exports the BikeErg structures
/// from the committed `.blend`. This test compares the manifest with the
/// source, the triangle counts of the GLB, the budgets (docs/assets.md) and
/// the track that the exporter examined.
#[test]
fn the_bike_dressing_matches_its_source_and_budgets() {
    use rowplay_viewmodel::replay::dressing::{BIKE_DRESSING_PREFIX, validate_dressing};
    use rowplay_viewmodel::replay::velodrome::{INSIDE_EDGE, OUTSIDE_EDGE};
    let dir = assets_dir().join("authored");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("MANIFEST.json")).unwrap()).unwrap();
    let dressing = &manifest["bikeDressing"];
    assert_eq!(dressing["source"].as_str(), Some("bike-dressing.blend"));
    let blend = std::fs::read(dir.join("bike-dressing.blend")).unwrap();
    assert_eq!(
        dressing["sourceSha256"].as_str(),
        Some(sha256_hex(&blend).as_str()),
        "bike-dressing.blend changed without a re-export (cargo xtask blender bike-dressing)"
    );
    assert_eq!(dressing["track"]["innerR"].as_f64(), Some(INSIDE_EDGE));
    assert_eq!(dressing["track"]["outerR"].as_f64(), Some(OUTSIDE_EDGE));
    let budget = &dressing["budget"];
    assert_eq!(budget["structure"].as_u64(), Some(800));
    assert_eq!(budget["structures"].as_u64(), Some(2_000));

    let recount = validate_dressing(
        &std::fs::read(dir.join("bike-dressing.glb")).unwrap(),
        BIKE_DRESSING_PREFIX,
    )
    .expect("the bike dressing GLB honours its contract");
    assert!(recount.variants.is_empty(), "the BikeErg has no furniture");
    let triangles = dressing["triangles"].as_object().unwrap();
    assert_eq!(triangles.len(), recount.structures.len());
    for mesh in &recount.structures {
        assert_eq!(
            triangles[&mesh.name].as_u64(),
            Some(mesh.triangles),
            "{}: the manifest's triangle count is not the GLB's",
            mesh.name
        );
        assert!(mesh.triangles <= 800, "{}", mesh.name);
    }
    let total: u64 = recount.structures.iter().map(|s| s.triangles).sum();
    assert!(total <= 2_000);
}

/// The tile of the water normal is the tile that the scene repeats.
/// `RowingWater.qml` draws a plane of 6000 m and repeats the texture
/// `scaleU` times.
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
    // The PNG header: width at offset 16, height at offset 20.
    let png = std::fs::read(dir.join("water-normal.png")).unwrap();
    let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
    assert_eq!((u64::from(width), u64::from(height)), (size, size));
}

/// The baked look of the athlete (`tools/blender/athlete_look.py`) uses the
/// skin, hair and eye colours of the light scheme. If `Theme.qml` changes
/// one, export the athlete again.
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
        // `replaySkin: dark ? "#…" : "#…"`: the second colour is for the light
        // scheme.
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

/// ADR 0002: original common assets are MIT. ADR 0021 permits only the
/// reviewed CC0 base and three CC0 + MIT derivatives. Each file must have
/// its approved row, and each row a file.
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
            // The athlete, and the boughs from the Poly Haven twig and bark
            // maps.
            "authored/rowplay-athlete.blend"
            | "authored/rowplay-athlete.glb"
            | "authored/ski-environment.blend"
            | "authored/ski-bough.png"
            | "authored/impostor-ski-fir.png"
            | "authored/impostor-ski-spruce.png"
            | "authored/impostor-ski-young-spruce.png" => "MIT AND CC0-1.0",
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
    // The ceilings for assets in plain Git, without LFS (ADR 0011). If the
    // tree reaches one of them, make a new decision.
    const TOTAL_CEILING_BYTES: u64 = 100 * 1024 * 1024;
    const FILE_CEILING_BYTES: u64 = 50 * 1024 * 1024;
    let sizes = AUTHORED
        .iter()
        .map(|rel| {
            let size = std::fs::metadata(assets_dir().join(rel)).unwrap().len();
            (*rel, size)
        })
        .chain(EXPECTED.iter().map(|(rel, size, _)| (*rel, *size)));
    let mut total = 0;
    for (rel, size) in sizes {
        total += size;
        assert!(
            size <= FILE_CEILING_BYTES,
            "{rel} has {size} B, more than the file ceiling of ADR 0011 \
             ({FILE_CEILING_BYTES} B); write a new ADR before you add it"
        );
    }
    assert!(
        total <= TOTAL_CEILING_BYTES,
        "assets/replay has {total} B, more than the total ceiling of ADR 0011 \
         ({TOTAL_CEILING_BYTES} B); write a new ADR (Git LFS or separate \
         packs) before you add more"
    );
}

/// The CC0 material maps (ADR 0028). Each map has a CC0-1.0 row that names a
/// pinned source, and the directory keeps its limit of ADR 0011.
#[test]
fn the_cc0_material_maps_have_their_rows_and_their_limit() {
    const MATERIALS_LIMIT_BYTES: u64 = 32 * 1024 * 1024;
    let root = assets_dir().join("../..");
    let provenance =
        std::fs::read_to_string(root.join("ASSET_PROVENANCE.md")).expect("ASSET_PROVENANCE.md");
    let sources: serde_json::Value = serde_json::from_slice(
        &std::fs::read(root.join("assets/cc0-sources.json")).expect("cc0-sources.json"),
    )
    .expect("the source pins");
    let sources = sources["sources"].as_array().expect("sources");
    let maps: Vec<_> = EXPECTED
        .iter()
        .filter(|(rel, ..)| rel.starts_with("materials/"))
        .collect();
    assert!(!maps.is_empty(), "no material map is pinned");
    for (rel, _, digest) in &maps {
        let start = format!("| `assets/replay/{rel}` |");
        let row = provenance
            .lines()
            .find(|line| line.starts_with(&start))
            .unwrap_or_else(|| panic!("assets/replay/{rel} has no row in ASSET_PROVENANCE.md"));
        let cells: Vec<&str> = row.split('|').map(str::trim).collect();
        assert_eq!(cells[2], "CC0-1.0", "{rel}: ADR 0028 licence");
        let source = cells[3].trim_matches('`');
        assert!(
            sources.iter().any(|pin| pin["id"] == source),
            "{rel}: {source} is not a source of assets/cc0-sources.json"
        );
        assert!(
            row.contains(digest),
            "{rel}: the row has a different SHA-256"
        );
    }
    for pin in sources {
        let digest = pin["sha256"].as_str().expect("sha256");
        assert!(
            provenance.contains(digest),
            "{} has no row in ASSET_PROVENANCE.md",
            pin["id"]
        );
    }
    let total: u64 = maps.iter().map(|(_, size, _)| size).sum();
    assert!(
        total <= MATERIALS_LIMIT_BYTES,
        "assets/replay/materials has {total} B, more than its limit of ADR 0011 \
         ({MATERIALS_LIMIT_BYTES} B)"
    );
}

/// Each file of the icon set must be in the table, or it is in no package
/// and can disagree with ASSET_PROVENANCE.md.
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
