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
        "materials/box_profile_metal_sheet/box_profile_metal_sheet-color-512.ktx",
        174880,
        "5a50c90f40c51a733ad7b49bca91003bbf3dd42eadbb14eda777efbdc0d17720",
    ),
    (
        "materials/box_profile_metal_sheet/box_profile_metal_sheet-normal-512.ktx",
        349656,
        "ecd8f43ba6836b48bbf22693e9c9eef10c8e04fa40b1eb09a0acc6bc948fdb75",
    ),
    (
        "materials/box_profile_metal_sheet/box_profile_metal_sheet-orm-512.ktx",
        174880,
        "8b073dd69c9e88ade7a11500eb0bae96b193a0f8c10488bede88a379d65d8d96",
    ),
    (
        "materials/concrete_floor_painted/concrete_floor_painted-color-512.ktx",
        174880,
        "110f3028ae00ea89e4cd79dd0a11ad3b88fc806fb085b220f42ba54585534607",
    ),
    (
        "materials/concrete_floor_painted/concrete_floor_painted-normal-512.ktx",
        349656,
        "20a76f66ceff79862edd5333b0ffdfd0ba596c92f089e1ee04fadc7c6bfd28c8",
    ),
    (
        "materials/concrete_floor_painted/concrete_floor_painted-orm-512.ktx",
        174880,
        "7bf2a962ef425542ef5e7c6b0ae450b1f0d19cb39b1134a6c782e16d524130b7",
    ),
    (
        "materials/concrete_wall_008/concrete_wall_008-color-512.ktx",
        174880,
        "ed2ed7987c9e7b4fd178e568b0eceac6255283ca91b1f8f4ac00eca61d7567ba",
    ),
    (
        "materials/concrete_wall_008/concrete_wall_008-normal-512.ktx",
        349656,
        "5a6718f947b01eb4a73e02cba1ccf7b283bd1a5d16e8fd7359900a92d97e59e8",
    ),
    (
        "materials/concrete_wall_008/concrete_wall_008-orm-512.ktx",
        174880,
        "467d4ce3487feeda18b2975c21bda33e192c822af35fae25bb588595d243d629",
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
        "materials/grass_path_2/grass_path_2-color-512.ktx",
        174880,
        "883e03b5a5b1f49b08d28cd3cf05463064549683cdd8cbb58a38fd5e451779c5",
    ),
    (
        "materials/grass_path_2/grass_path_2-normal-512.ktx",
        349656,
        "a1518189de8eb9b49548e4eefc7de19069070b062e2931529c457af6b20e10aa",
    ),
    (
        "materials/japanese_cedar_planks/japanese_cedar_planks-color-512.ktx",
        174880,
        "172cead969db595b4cc0dff8c7cc987816c676940003315b7868218839693b91",
    ),
    (
        "materials/japanese_cedar_planks/japanese_cedar_planks-normal-512.ktx",
        349656,
        "f14ec8f06e9508881af2b4774601654a6a83d8b44296b44d01d9be67aa74d3a8",
    ),
    (
        "materials/japanese_cedar_planks/japanese_cedar_planks-orm-512.ktx",
        174880,
        "13fd12462b83a125c5d04833734c4ae278aad743d8132ab98e833a00f96bc363",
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
        "materials/weathered_planks/weathered_planks-color-512.ktx",
        174880,
        "8b44e353a474aea7272ca2a9cc6bf2637fa6a018d8a696c668a9e25ebb6f7c36",
    ),
    (
        "materials/weathered_planks/weathered_planks-normal-512.ktx",
        349656,
        "11295561a8925e08dff2927b342154ffb0bc7018d0221f3251c97fac0df3a3d0",
    ),
    (
        "materials/weathered_planks/weathered_planks-orm-512.ktx",
        174880,
        "ba0742fefda91b6686340ce33fb28d9a8963a77992c0dc71094ab3c071d4fc46",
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
    "authored/bike.blend",
    "authored/bike.glb",
    "authored/buoy-far.glb",
    "authored/buoy.glb",
    "authored/impostor-cards.glb",
    "authored/impostor-ski-cards.glb",
    "authored/impostor-ski-fir.png",
    "authored/impostor-ski-spruce.png",
    "authored/impostor-ski-young-spruce.png",
    "authored/impostor-tree-alder.png",
    "authored/impostor-tree-birch.png",
    "authored/impostor-tree-willow.png",
    "authored/impostor-tree-poplar.png",
    "authored/impostor-reeds.png",
    "authored/impostor-shrub.png",
    "authored/instances/course.xml",
    "authored/instances/dressing-bench.xml",
    "authored/instances/dressing-distance-board-1000.xml",
    "authored/instances/dressing-distance-board-1250.xml",
    "authored/instances/dressing-distance-board-1500.xml",
    "authored/instances/dressing-distance-board-1750.xml",
    "authored/instances/dressing-distance-board-250.xml",
    "authored/instances/dressing-distance-board-500.xml",
    "authored/instances/dressing-distance-board-750.xml",
    "authored/instances/dressing-finish-buoy.xml",
    "authored/instances/dressing-lane-marker.xml",
    "authored/instances/dressing-line-mark.xml",
    "authored/instances/dressing-timing-hut.xml",
    "authored/instances/dressing-turning-buoy.xml",
    "authored/instances/dressing-flagpole.xml",
    "authored/instances/dressing-life-ring.xml",
    "authored/instances/dressing-trestle-hull.xml",
    "authored/instances/impostor-ski-fir.xml",
    "authored/instances/impostor-ski-spruce.xml",
    "authored/instances/impostor-ski-young-spruce.xml",
    "authored/instances/ski-dressing-floodlight.xml",
    "authored/instances/ski-forest-fir.xml",
    "authored/instances/ski-forest-spruce.xml",
    "authored/instances/ski-forest-young-spruce.xml",
    "authored/instances/vegetation-reeds.xml",
    "authored/instances/vegetation-shrub.xml",
    "authored/instances/vegetation-tree-alder.xml",
    "authored/instances/vegetation-tree-birch.xml",
    "authored/instances/vegetation-tree-poplar.xml",
    "authored/instances/vegetation-tree-willow.xml",
    "authored/rowplay-athlete.blend",
    "authored/rowplay-athlete.glb",
    "authored/rowing-course-line.json",
    "authored/rowing-dressing.blend",
    "authored/rowing-dressing.glb",
    "authored/rowing-environment.blend",
    "authored/rowing-environment.glb",
    "authored/rowing-foliage.png",
    "authored/rowing-shell.blend",
    "authored/rowing-shell.glb",
    "authored/ski-bough.png",
    "authored/ski-dressing.blend",
    "authored/ski-dressing.glb",
    "authored/ski-environment.blend",
    "authored/ski-environment.glb",
    "authored/ski-equipment.blend",
    "authored/ski-pole.glb",
    "authored/sources/rowplay-human-base-male-v1.4.1.blend",
    "authored/velodrome-line.json",
    "authored/velodrome.blend",
    "authored/velodrome.glb",
    "authored/water-normal.png",
];

/// The plain-Git budget of the authored pack (ADR 0011, ADR 0016). The
/// triangle limit of the complete athlete (75,000) is independent of it.
const AUTHORED_PACK_BUDGET: u64 = 26 * 1024 * 1024;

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
    // The buoy near the camera, and the same buoy for the far distance.
    assert!(manifest["buoyTriangles"]["buoy"].as_u64().unwrap() <= 150);
    assert!(manifest["buoyTriangles"]["buoy-far"].as_u64().unwrap() <= 20);
    assert!(manifest["textureMax"].as_u64().unwrap() <= 1024);
    // `build.rs` counts the shell and the two oars again from the GLB
    // (`rowing_shell::validate_rowing_shell`).
    let shell = &manifest["shell"];
    assert_eq!(shell["budget"].as_u64(), Some(60_000));
    assert!(shell["triangles"]["total"].as_u64().unwrap() <= 60_000);
    // The three leaves of one pole and one ski (`ski_pole::validate_ski_pole`).
    let pole = &manifest["skiPole"];
    assert_eq!(pole["budget"].as_u64(), Some(2_000));
    assert!(pole["triangles"]["total"].as_u64().unwrap() <= 2_000);
    // The frame, the crankset, the two wheels and the two pedals
    // (`bike::validate_bike`).
    let bike = &manifest["bike"];
    assert_eq!(bike["budget"].as_u64(), Some(16_000));
    assert!(bike["triangles"]["total"].as_u64().unwrap() <= 16_000);
    // `the_rowing_course_follows_the_rules_of_the_sport` examines the buoys.
    assert_eq!(
        manifest["buoyInstances"].as_u64(),
        Some(table("course").len() as u64)
    );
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
    for part in ["terrain", "far-bank"] {
        assert!(
            triangles[part].as_u64().unwrap() <= budget[part].as_u64().unwrap(),
            "{part} over budget"
        );
    }
    for variant in VARIANTS {
        assert!(triangles[variant].as_u64().unwrap() <= budget["variant"].as_u64().unwrap());
    }
    assert_eq!(triangles.len(), 2 + VARIANTS.len());
    for (key, limit) in [("terrain", 16_000), ("far-bank", 8_000), ("variant", 1_400)] {
        assert_eq!(
            budget[key].as_u64(),
            Some(limit),
            "the {key} budget moved; update docs/assets.md"
        );
    }
    for (key, limits) in [
        ("instances", [2_000, 4_000, 6_500, 6_500]),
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

    // One image for all of the plants.
    let foliage = std::fs::read(dir.join("rowing-foliage.png")).unwrap();
    let side = |at: usize| u32::from_be_bytes(foliage[at..at + 4].try_into().unwrap());
    assert_eq!((side(16), side(20)), (1_024, 1_024));
    assert_eq!((foliage[24], foliage[25]), (8, 6), "8-bit RGBA");
    let bytes = foliage.len() as u64;
    assert_eq!(environment["foliageBytes"].as_u64(), Some(bytes));
    assert_eq!(budget["foliage"]["side"].as_u64(), Some(1_024));
    assert_eq!(budget["foliage"]["bytes"].as_u64(), Some(1_572_864));
    assert!(bytes <= 1_572_864);

    // The scene and the exporter use the same reach.
    for (kind, variant) in [
        ("tree", "tree-willow"),
        ("shrub", "shrub"),
        ("reeds", "reeds"),
    ] {
        let reach: Vec<f64> = environment["reach"][kind]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_f64().unwrap())
            .collect();
        assert_eq!(
            reach,
            rowplay_viewmodel::replay::environment::reach(variant)
        );
    }

    // One table for each variant, in tier order: each tier is a prefix.
    let footprints = footprints();
    let mut plants = Vec::new();
    let tiers = ["low", "medium", "high", "ultra"];
    let mut shown = [0_u64; 4];
    let mut drawn = [0_u64; 4];
    for variant in VARIANTS {
        let name = format!("vegetation-{variant}");
        for plant in table(&name) {
            let [x, _, z] = plant.position;
            // The water goes to 42.5 m on the left and to 52.5 m on the
            // right, and the bends of the shore are 2.5 m or less. The 60 m
            // on each side of the racing lanes have no tree (FM,
            // rowing-venue.md).
            let racing = (-2075.0..=-75.0).contains(&x);
            let clear = if variant.starts_with("tree-") && racing {
                90.0
            } else if z < 0.0 {
                40.0
            } else {
                50.0
            };
            assert!(
                z.abs() >= clear || !(-2175.0..=90.0).contains(&x),
                "{variant} at ({x:.1}, {z:.1})"
            );
            for (name, [x0, x1, z0, z1]) in &footprints {
                assert!(
                    !((*x0..=*x1).contains(&x) && (*z0..=*z1).contains(&z)),
                    "{variant} at ({x:.1}, {z:.1}) stands in the {name}"
                );
            }
            plants.push((variant, plant.tier.unwrap(), x, z));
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
        }
    }
    // The triangles that the chase camera draws at the worst place of the live
    // lane, from the start to the end of the loop: a plant is its mesh in its
    // reach and a card of 8 triangles beyond. A plant is a mesh on one
    // stretch of the lane, thus the sweep visits each end of each stretch.
    for (i, most) in drawn.iter_mut().enumerate() {
        let (first, last, lane) = (-2075.0_f64, 30.0_f64, -18.75_f64);
        let mut total = 0_i64;
        let mut ends: Vec<(f64, i64, i64)> = Vec::new();
        for (variant, tier, px, pz) in &plants {
            if *tier > i {
                continue;
            }
            total += 8;
            let reach = rowplay_viewmodel::replay::environment::reach(variant)[i];
            let across = pz - lane;
            if across.abs() > reach {
                continue;
            }
            let half = (reach * reach - across * across).sqrt();
            let (a, b) = ((px - half).max(first), (px + half).min(last));
            if a > b {
                continue;
            }
            let more = triangles[*variant].as_i64().unwrap() - 8;
            ends.push((a, more, 0));
            ends.push((b, 0, more));
        }
        ends.sort_by(|a, b| a.0.total_cmp(&b.0));
        // At one place the new stretches count before the last ones end.
        let mut peak = total;
        for group in ends.chunk_by(|a, b| a.0 == b.0) {
            total += group.iter().map(|e| e.1).sum::<i64>();
            peak = peak.max(total);
            total -= group.iter().map(|e| e.2).sum::<i64>();
            peak = peak.max(total);
        }
        *most = u64::try_from(peak).unwrap();
    }
    for (i, tier) in tiers.iter().enumerate() {
        assert_eq!(environment["shown"][tier].as_u64(), Some(shown[i]));
        assert_eq!(environment["drawnTriangles"][tier].as_u64(), Some(drawn[i]));
        assert!(shown[i] <= budget["instances"][tier].as_u64().unwrap());
        assert!(drawn[i] <= budget["drawn"][tier].as_u64().unwrap());
    }
}

/// The footprints of the structures of the rowing venue, from the node extras
/// of the dressing GLB: (name, [x0, x1, z0, z1]) in metres.
fn footprints() -> Vec<(String, [f64; 4])> {
    let bytes = std::fs::read(assets_dir().join("authored/rowing-dressing.glb")).unwrap();
    let size = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let glb: serde_json::Value = serde_json::from_slice(&bytes[20..20 + size]).unwrap();
    glb["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|node| {
            let footprint = node["extras"]["footprint"].as_array()?;
            Some((
                node["name"].as_str()?.to_owned(),
                [0, 1, 2, 3].map(|i| footprint[i].as_f64().unwrap()),
            ))
        })
        .collect()
}

/// The far plants of the rowing course (`tools/blender/impostors.py`): one
/// image and one card for each vegetation variant. A card uses the instance
/// table of its variant. This test compares the manifest with the source, the
/// image sizes, the cards and the budgets.
#[test]
fn the_plant_cards_match_their_source_and_budgets() {
    use rowplay_viewmodel::replay::environment::{ENVIRONMENT_VARIANTS, validate_cards};
    let dir = assets_dir().join("authored");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("MANIFEST.json")).unwrap()).unwrap();
    let impostors = &manifest["impostors"];
    let blend = std::fs::read(dir.join("rowing-environment.blend")).unwrap();
    assert_eq!(
        impostors["sourceSha256"].as_str(),
        Some(sha256_hex(&blend).as_str()),
        "rowing-environment.blend changed without new cards (cargo xtask blender impostors)"
    );
    let foliage = std::fs::read(dir.join("rowing-foliage.png")).unwrap();
    assert_eq!(
        impostors["foliageSha256"].as_str(),
        Some(sha256_hex(&foliage).as_str()),
        "rowing-foliage.png changed without new cards (cargo xtask blender impostors)"
    );
    assert_eq!(impostors["budget"]["texels"].as_u64(), Some(196_608));
    assert_eq!(impostors["budget"]["bytes"].as_u64(), Some(262_144));
    let glb = std::fs::read(dir.join("impostor-cards.glb")).unwrap();
    let cards = validate_cards(&glb).expect("the cards honour their contract");
    let (mut texels, mut bytes) = (0, glb.len() as u64);
    for (variant, size) in &cards.sizes {
        let png = std::fs::read(dir.join(format!("impostor-{variant}.png"))).unwrap();
        let field = |at: usize| u64::from(u32::from_be_bytes(png[at..at + 4].try_into().unwrap()));
        let (width, height) = (field(16), field(20));
        assert_eq!((png[24], png[25]), (8, 6), "{variant}: 8-bit RGBA");
        let card = &impostors["cards"][variant];
        assert_eq!(card["pixels"][0].as_u64(), Some(width));
        assert_eq!(card["pixels"][1].as_u64(), Some(height));
        for (axis, metres) in size.iter().enumerate() {
            let image = card["metres"][axis].as_f64().unwrap();
            assert!(
                (metres - image).abs() < 1e-3,
                "{variant}: the card is the image"
            );
        }
        texels += width * height;
        bytes += png.len() as u64;
    }
    assert_eq!(cards.sizes.len(), ENVIRONMENT_VARIANTS.len());
    assert_eq!(impostors["texels"].as_u64(), Some(texels));
    assert_eq!(impostors["bytes"].as_u64(), Some(bytes));
    assert!(texels <= 196_608 && bytes <= 262_144);
}

/// The cards of the SkiErg ridges (`impostors.py`, `build_ski`): one image,
/// one rectangle and one instance table for each variant.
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
        ("instances", [40, 80, 100, 120]),
        ("drawn", [6_000, 10_000, 20_000, 30_000]),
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
            let [x, y, z] = instance.position;
            // The lanes have nothing but their own buoys.
            assert!(
                z.abs() > 37.5 || x > -75.0 || x < -2075.0,
                "{} at ({x:.2}, {z:.2})",
                variant.name
            );
            // The loop that the replay still rows is open water.
            assert!(x.hypot(z) > 40.0, "{} in the loop", variant.name);
            assert!((0.5..=2.0).contains(&instance.scale));
            if ["finish-buoy", "lane-marker", "turning-buoy"].contains(&variant.name.as_str()) {
                assert_eq!(y, 0.0, "{} floats at 0 m", variant.name);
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

/// `tools/blender/export_dressing.py` writes the centreline of the rowing
/// course and the tables of its buoys, boards and marks. This test examines
/// them against the rules of World Rowing (`tools/blender/rowing-venue.md`)
/// with its own numbers, and against each other.
#[test]
fn the_rowing_course_follows_the_rules_of_the_sport() {
    let dir = assets_dir().join("authored");
    let line: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("rowing-course-line.json")).unwrap())
            .unwrap();
    let list = |key: &str| -> Vec<f64> {
        line[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect()
    };
    // 2,000 m at the true scale: the distance between two points is their
    // difference in course distance.
    assert_eq!(line["course"].as_f64(), Some(2000.0));
    assert_eq!(line["length"].as_f64(), Some(2000.0));
    assert_eq!(line["closed"].as_bool(), Some(false));
    let points: Vec<(f64, [f64; 3])> = line["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|point| {
            let position = [0, 1, 2].map(|axis| point["position"][axis].as_f64().unwrap());
            (point["course"].as_f64().unwrap(), position)
        })
        .collect();
    let start = points[0].1;
    assert_eq!(
        (points[0].0, points[points.len() - 1].0),
        (0.0, 2000.0),
        "from the start to the finish"
    );
    for (course, [x, y, z]) in &points {
        assert!((x - start[0] - course).abs() < 1e-6, "{course} m at x {x}");
        assert_eq!((*y, *z), (0.0, 0.0));
    }

    // Six lanes of 12.5 m, and the two boats in the lanes at the near bank.
    let lanes = list("laneOffsets");
    assert_eq!(lanes.len(), 6);
    assert!(lanes.windows(2).all(|pair| pair[1] - pair[0] == 12.5));
    assert_eq!(lanes[0], -lanes[5]);
    let (live, ghost) = (
        line["lanes"]["live"].as_f64().unwrap(),
        line["lanes"]["ghost"].as_f64().unwrap(),
    );
    assert_eq!((ghost, live), (lanes[0], lanes[1]));

    // The buoys: seven lines, one each 5 m to 100 m and each 10 m after it,
    // and none on the start line and the finish line.
    let buoys = table("course");
    for row in 0..7 {
        let offset = -37.5 + 12.5 * f64::from(row);
        let mut distances: Vec<f64> = buoys
            .iter()
            .filter(|buoy| buoy.position[2] == offset)
            .map(|buoy| buoy.position[0] - start[0])
            .collect();
        distances.sort_by(f64::total_cmp);
        let expected: Vec<f64> = (1..=20)
            .map(|k| f64::from(k) * 5.0)
            .chain((11..200).map(|k| f64::from(k) * 10.0))
            .collect();
        assert_eq!(distances, expected, "the line of buoys at {offset} m");
    }
    assert_eq!(buoys.len(), 7 * 209);
    assert!(buoys.iter().all(|buoy| buoy.position[1] == 0.0));

    // A board on each bank at each 250 m, but not at the start and the finish.
    let boards = list("boards");
    assert_eq!(
        boards,
        [250.0, 500.0, 750.0, 1000.0, 1250.0, 1500.0, 1750.0]
    );
    let on_line = |name: &str, distance: f64| {
        let placed = table(name);
        for part in &placed {
            let at = part.position[0] - start[0];
            assert!((at - distance).abs() < 0.1, "{name} at {at} m");
        }
        let left = placed.iter().filter(|p| p.position[2] < 0.0).count();
        assert_eq!((placed.len(), left), (2, 1), "{name}: one on each side");
    };
    for board in boards {
        on_line(&format!("dressing-distance-board-{board:.0}"), board);
    }
    // The left flag of the finish line is on the bank (the finish tower).
    let flags = table("dressing-finish-buoy");
    assert_eq!(flags.len(), 1);
    assert!((flags[0].position[0] - start[0] - 2000.0).abs() < 0.1);
    assert!(
        (42.5..52.5).contains(&flags[0].position[2]),
        "5 m or more outside lane 6"
    );
    // The finish line passes through the tower, and the start line through
    // the hut of the aligner.
    let footprints = footprints();
    for (name, x) in [
        ("finish-tower", start[0] + 2000.0),
        ("aligner-hut", start[0]),
    ] {
        let (_, [x0, x1, ..]) = footprints
            .iter()
            .find(|(full, _)| full.ends_with(name))
            .unwrap();
        assert!(*x0 < x && x < *x1, "{name}");
    }

    // The circuit of a boat that rows on after the finish: the race lane, a
    // half circle, the return lane in the traffic water, and a half circle
    // to the race lane. The radius is half of the separation of the lanes.
    let circuit = &line["circuit"];
    let back = circuit["returnOffset"].as_f64().unwrap();
    let after = circuit["turnAfter"].as_f64().unwrap();
    let before = circuit["turnBefore"].as_f64().unwrap();
    // The traffic water is from its line of buoys, 2.5 m from lane 6, to
    // the bank, 15 m from lane 6 (R4). The return lane is its middle.
    let markers = table("dressing-lane-marker");
    assert!(markers.iter().all(|m| m.position[2] == 40.0));
    assert_eq!(back, (40.0 + 52.5) / 2.0);
    // A scull reaches 2.81 m from the hull to the tip of its blade (the
    // oarlock at 0.80 m and 2.01 m of outboard).
    const REACH: f64 = 2.81;
    // The radius of a turning buoy and of a lane marker
    // (`rowing_venue_steps/09_furniture.py`).
    let afloat: Vec<(f64, f64, f64)> = table("dressing-turning-buoy")
        .iter()
        .map(|b| (b.position[0] - start[0], b.position[2], 0.55))
        .chain(
            markers
                .iter()
                .map(|m| (m.position[0] - start[0], m.position[2], 0.20)),
        )
        .collect();
    assert_eq!(afloat.len(), 6 + 40);
    // The distance from the hull to a point, on the whole circuit.
    let hull_to = |lane: f64, x: f64, z: f64| {
        let radius = (back - lane) / 2.0;
        let middle = lane + radius;
        let (first, last) = (before + radius, after);
        if x > last {
            ((x - last).hypot(z - middle) - radius).abs()
        } else if x < first {
            ((x - first).hypot(z - middle) - radius).abs()
        } else {
            (z - lane).abs().min((z - back).abs())
        }
    };
    for (lane, radius) in [(live, 32.5), (ghost, 38.75)] {
        assert_eq!((back - lane) / 2.0, radius);
        for (x, z, size) in &afloat {
            let room = hull_to(lane, *x, *z) - REACH - size;
            assert!(room > 0.0, "lane {lane}: {room} m at {x} m, {z} m");
        }
        // The finish flag on its buoy: the blade passes it. No size of
        // that buoy is in the sources, thus the limit is the pole.
        let flag = hull_to(lane, flags[0].position[0] - start[0], flags[0].position[2]);
        assert!(flag > REACH, "the finish flag is {flag} m from the hull");
        // The fingers of the start bridge end 7.75 m behind the start
        // line, and the turn reaches that line.
        assert!(before - REACH > -7.75);
        // The turn after the finish stays in the open water of
        // `export_dressing.py`, which ends 112 m after the line.
        assert!(after + radius + REACH < 2112.0);
    }
    assert!(after >= 2000.0, "the boats cross the finish line straight");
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
            // The athlete, the boughs from the Poly Haven twig and bark maps,
            // and the rowing plants from the ambientCG leaf photographs.
            "authored/rowplay-athlete.blend"
            | "authored/rowplay-athlete.glb"
            | "authored/ski-environment.blend"
            | "authored/ski-bough.png"
            | "authored/rowing-foliage.png"
            | "authored/impostor-reeds.png"
            | "authored/impostor-shrub.png"
            | "authored/impostor-tree-alder.png"
            | "authored/impostor-tree-birch.png"
            | "authored/impostor-tree-poplar.png"
            | "authored/impostor-tree-willow.png"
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

/// The velodrome record of the manifest: the source has not changed since
/// the export, and the meshes keep to the budget (docs/assets.md).
#[test]
fn the_velodrome_export_matches_its_source() {
    let dir = assets_dir().join("authored");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("MANIFEST.json")).unwrap()).unwrap();
    let velodrome = &manifest["velodrome"];
    assert_eq!(velodrome["source"].as_str(), Some("velodrome.blend"));
    let blend = std::fs::read(dir.join("velodrome.blend")).unwrap();
    assert_eq!(
        velodrome["sourceSha256"].as_str(),
        Some(sha256_hex(&blend).as_str()),
        "velodrome.blend changed without a re-export (cargo xtask blender velodrome)"
    );
    let total: u64 = velodrome["triangles"]
        .as_object()
        .unwrap()
        .values()
        .map(|count| count.as_u64().unwrap())
        .sum();
    assert!(total <= 60_000, "the velodrome has {total} triangles");
}
