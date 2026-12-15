// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the venue contract. The vendored pairs must validate, and each
//! class of defect must fail with the name of the file, node or material.
//!
//! The vendored test depends on the repository layout
//! (`CARGO_MANIFEST_DIR`). The `build.rs` of the app crate runs the same
//! validator at build time.

#![warn(clippy::shadow_unrelated)]

use rowplay_viewmodel::replay::venue::{VenueError, validate_venue};

use std::path::PathBuf;

fn venue_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("replay")
        .join("venues")
}

use std::path::Path;

/// The rower has no baked venue: the authored rowing assets replace all of
/// it (`assets/replay/venues/README.md`).
const SPORTS: [&str; 2] = ["skierg", "bike"];
const TIERS: [&str; 4] = ["low", "medium", "high", "ultra"];

#[test]
fn every_vendored_venue_validates_against_its_contract() {
    let dir = venue_dir();
    for sport in SPORTS {
        for tier in TIERS {
            let stem = format!("rowplay-venue-{sport}-{tier}");
            let glb = std::fs::read(dir.join(format!("{stem}.glb"))).unwrap_or_else(|error| {
                panic!(
                    "vendored venue missing: {stem}.glb ({error}); the venues are vendored under assets/replay/venues (ADR 0020)"
                )
            });
            let contract = std::fs::read_to_string(dir.join(format!("{stem}.json")))
                .unwrap_or_else(|error| panic!("vendored contract missing: {stem}.json ({error})"));
            let package =
                validate_venue(&glb, &contract).unwrap_or_else(|error| panic!("{stem}: {error}"));
            assert_eq!(package.sport, sport, "{stem}: sport");
            assert_eq!(package.quality, tier, "{stem}: tier");
            assert_eq!(package.seed, 20_260_913, "{stem}: bake seed");
            assert!(!package.nodes.is_empty(), "{stem}: venue has no nodes");
            // The trees were the only groups of the SkiErg Low venue, and
            // ski-environment.blend replaces them.
            assert_eq!(
                package.instance_groups.is_empty(),
                stem == "rowplay-venue-skierg-low",
                "{stem}: the instance groups of the venue"
            );
            assert!(
                package
                    .nodes
                    .iter()
                    .any(|name| name == &format!("venue-{sport}-{tier}")),
                "{stem}: root node missing"
            );
            // The venue must have vertical relief.
            let height = package.bounds.1[1] - package.bounds.0[1];
            assert!(
                height > 1.0,
                "{stem}: venue has no vertical relief ({height} m)"
            );
        }
    }
}

/// The box of the BikeErg hall: 123 m square between the wall bays and
/// from the floor to the roof shell at 13.7 m. The other venues have no
/// hall.
#[test]
fn the_bike_hall_box_is_the_walls_to_the_roof() {
    let dir = venue_dir();
    for sport in ["skierg", "bike"] {
        for tier in TIERS {
            let stem = format!("rowplay-venue-{sport}-{tier}");
            let glb = std::fs::read(dir.join(format!("{stem}.glb"))).expect("vendored GLB");
            let contract = std::fs::read_to_string(dir.join(format!("{stem}.json")))
                .expect("vendored contract");
            let package = validate_venue(&glb, &contract).expect("valid venue");
            let Some((min, max)) = package.hall_box else {
                assert_ne!(sport, "bike", "{stem}: no hall box");
                continue;
            };
            assert_eq!(sport, "bike", "{stem}: a hall box");
            for (axis, low, high) in [(0, -61.5, 61.5), (1, 0.0, 13.7), (2, -61.5, 61.5)] {
                assert!(
                    (min[axis] - low).abs() < 0.05 && (max[axis] - high).abs() < 0.05,
                    "{stem}: axis {axis} spans [{}, {}]",
                    min[axis],
                    max[axis]
                );
            }
        }
    }
}

/// The hidden infield underlay is in the contract and not in the GLB.
#[test]
fn hidden_meshes_are_recorded_not_shipped() {
    let dir = venue_dir();
    let stem = "rowplay-venue-skierg-low";
    let glb = std::fs::read(dir.join(format!("{stem}.glb"))).unwrap();
    let contract = std::fs::read_to_string(dir.join(format!("{stem}.json"))).unwrap();
    let package = validate_venue(&glb, &contract).unwrap();
    assert!(
        package.hidden.iter().any(|name| name.ends_with(":infield")),
        "{stem}: the hidden generic infield should be recorded"
    );
    assert!(
        !package.nodes.iter().any(|name| name.ends_with(":infield")),
        "{stem}: the hidden infield must not be in the GLB"
    );
}

#[test]
fn tiers_grow_monotonically() {
    let dir = venue_dir();
    for sport in SPORTS {
        let mut previous = 0;
        for tier in TIERS {
            let stem = format!("rowplay-venue-{sport}-{tier}");
            let glb = std::fs::read(dir.join(format!("{stem}.glb"))).unwrap();
            let contract = std::fs::read_to_string(dir.join(format!("{stem}.json"))).unwrap();
            let package = validate_venue(&glb, &contract).unwrap();
            let count = package.mesh_count;
            assert!(
                count >= previous,
                "{sport}: {tier} has fewer meshes ({count}) than the tier below ({previous})"
            );
            previous = count;
        }
    }
}

// --- Synthesised defects -------------------------------------------------

fn minimal_contract(sport: &str, quality: &str) -> String {
    format!(
        r#"{{"format":1,"seed":20260913,"sport":"{sport}","quality":"{quality}","innerR":22.0,"outerR":34.0,"materials":{{}},"instancing":{{}},"hidden":[]}}"#
    )
}

/// Puts a glTF JSON string in a minimal GLB container. The fixture JSON
/// is schema-valid glTF with a 12-byte buffer that nothing reads.
fn glb_from_json(json: &str) -> Vec<u8> {
    let json_bytes = json.as_bytes();
    let padded = (json_bytes.len() + 3) & !3;
    let total = 12 + 8 + padded;
    let mut bytes = Vec::with_capacity(total);
    bytes.extend_from_slice(b"glTF");
    bytes.extend_from_slice(&2u32.to_le_bytes());
    bytes.extend_from_slice(&(total as u32).to_le_bytes());
    bytes.extend_from_slice(&(padded as u32).to_le_bytes());
    bytes.extend_from_slice(b"JSON");
    bytes.extend_from_slice(json_bytes);
    bytes.resize(total, b' ');
    bytes
}

fn minimal_glb(node_name: &str, material_name: Option<&str>) -> Vec<u8> {
    let material = material_name.map_or(String::new(), |name| {
        format!(r#","materials":[{{"name":"{name}"}}]"#)
    });
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"nodes":[{{"name":"{node_name}"}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}}}]}}],"bufferViews":[{{"buffer":0,"byteLength":12}}],"buffers":[{{"byteLength":12}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":1,"type":"VEC3","min":[-1.0,-1.0,-1.0],"max":[1.0,1.0,1.0]}}]{material}}}"#
    );
    glb_from_json(&json)
}

#[test]
fn unnamed_node_fails() {
    let json = r#"{"asset":{"version":"2.0"},"nodes":[{"name":""}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"bufferViews":[{"buffer":0,"byteLength":12}],"buffers":[{"byteLength":12}],"accessors":[{"bufferView":0,"componentType":5126,"count":1,"type":"VEC3","min":[-1.0,-1.0,-1.0],"max":[1.0,1.0,1.0]}]}"#;
    let error =
        validate_venue(&glb_from_json(json), &minimal_contract("rower", "low")).unwrap_err();
    assert!(
        matches!(error, VenueError::Node { .. }),
        "expected a node error, got {error}"
    );
}

#[test]
fn wrong_prefix_fails() {
    let glb = minimal_glb("environment:skierg:thing", None);
    let error = validate_venue(&glb, &minimal_contract("rower", "low")).unwrap_err();
    assert!(
        matches!(error, VenueError::Node { ref node, .. } if node == "environment:skierg:thing"),
        "expected a prefix error naming the node, got {error}"
    );
}

#[test]
fn unnamed_material_fails() {
    let glb = minimal_glb("environment:rower:thing", Some(""));
    let error = validate_venue(&glb, &minimal_contract("rower", "low")).unwrap_err();
    assert!(
        matches!(error, VenueError::Material { .. }),
        "expected a material error, got {error}"
    );
}

#[test]
fn material_missing_from_contract_fails() {
    let glb = minimal_glb(
        "environment:rower:thing",
        Some("environment:rower:grass-material"),
    );
    let error = validate_venue(&glb, &minimal_contract("rower", "low")).unwrap_err();
    assert!(
        matches!(error, VenueError::Material { ref material, .. } if material == "environment:rower:grass-material"),
        "expected a material error naming it, got {error}"
    );
}

#[test]
fn contract_material_missing_from_glb_fails() {
    let glb = minimal_glb("environment:rower:thing", None);
    let contract = minimal_contract("rower", "low").replace(
        r#""materials":{}"#,
        r#""materials":{"environment:rower:ghost-material":{}}"#,
    );
    let error = validate_venue(&glb, &contract).unwrap_err();
    assert!(
        matches!(error, VenueError::Material { ref material, .. } if material == "environment:rower:ghost-material"),
        "expected an orphan-contract-material error, got {error}"
    );
}

#[test]
fn embedded_images_fail() {
    let base = r#"{"asset":{"version":"2.0"},"nodes":[{"name":"environment:rower:thing"}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"bufferViews":[{"buffer":0,"byteLength":12}],"buffers":[{"byteLength":12}],"accessors":[{"bufferView":0,"componentType":5126,"count":1,"type":"VEC3","min":[-1.0,-1.0,-1.0],"max":[1.0,1.0,1.0]}]}"#;
    let with_image = base.replace(
        r#""nodes""#,
        r#""images":[{"uri":"data:image/png;base64,AA=="}],"nodes""#,
    );
    let error = validate_venue(
        &glb_from_json(&with_image),
        &minimal_contract("rower", "low"),
    )
    .unwrap_err();
    assert!(
        matches!(error, VenueError::EmbeddedImage(1)),
        "expected an embedded-image error, got {error}"
    );
}

#[test]
fn out_of_range_bounds_fail() {
    let base = r#"{"asset":{"version":"2.0"},"nodes":[{"name":"environment:rower:thing"}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"bufferViews":[{"buffer":0,"byteLength":12}],"buffers":[{"byteLength":12}],"accessors":[{"bufferView":0,"componentType":5126,"count":1,"type":"VEC3","min":[-1.0,-1.0,-1.0],"max":[1.0,1.0,999.0]}]}"#;
    let error =
        validate_venue(&glb_from_json(base), &minimal_contract("rower", "low")).unwrap_err();
    assert!(
        matches!(error, VenueError::Bounds(_)),
        "expected a bounds error, got {error}"
    );
}

#[test]
fn inventory_mismatch_fails() {
    let glb = minimal_glb("environment:rower:thing", None);
    let contract = minimal_contract("rower", "low").replace(
        r#""hidden":[]"#,
        r#""hidden":[],"inventory":{"nodes":99,"meshes":1,"instancedMeshes":0,"instances":0,"materials":0}"#,
    );
    let error = validate_venue(&glb, &contract).unwrap_err();
    assert!(
        matches!(error, VenueError::Inventory(_)),
        "expected an inventory error, got {error}"
    );
}

#[test]
fn unreadable_container_fails() {
    let error = validate_venue(b"not a glb", &minimal_contract("rower", "low")).unwrap_err();
    assert!(
        matches!(error, VenueError::Container(_)),
        "expected a container error, got {error}"
    );
}
