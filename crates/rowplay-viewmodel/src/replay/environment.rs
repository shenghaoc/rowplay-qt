// SPDX-License-Identifier: GPL-3.0-or-later
//! The authored environments.
//!
//! `tools/blender/export_environment.py` exports
//! `assets/replay/authored/rowing-environment.glb`, with one mesh for each
//! land part and each vegetation variant. The vegetation instance tables
//! give the placements and QML gives the materials.
//!
//! `tools/blender/export_ski_environment.py` exports
//! `assets/replay/authored/ski-environment.glb`, with one mesh for each part
//! and tier ([`ski_environment_meshes`]).
//!
//! The app build keeps only the mesh files that balsam makes. Thus a node
//! transform or a material in the GLB has no effect.
//! [`validate_environment`] and [`validate_ski_environment`] are the
//! build-time gates for the mesh list, the node rules and the primitive
//! rules.

use super::glb::{AssetError, is_identity, read, validate_accessors};
use super::rowing_shell::mesh_triangles;

/// The prefix of every environment mesh name.
pub const ENVIRONMENT_PREFIX: &str = "environment:row:";

/// The land parts.
pub const ENVIRONMENT_LAND: [&str; 3] = ["terrain", "far-bank", "woodland"];

/// The tree variants that the tree line of the far bank draws as cards
/// (`tools/blender/impostors.py`). The files are
/// `authored/impostor-<variant>.png` and
/// `authored/instances/impostor-<variant>.xml`.
pub const ENVIRONMENT_CARDS: [&str; 3] = ["tree-broadleaf-a", "tree-broadleaf-b", "tree-conifer"];

/// The vegetation variants. The scene draws each one with instancing.
pub const ENVIRONMENT_VARIANTS: [&str; 6] = [
    "tree-broadleaf-a",
    "tree-broadleaf-b",
    "tree-conifer",
    "tree-poplar",
    "shrub",
    "reeds",
];

/// The prefix of every mesh name of the SkiErg environment.
pub const SKI_ENVIRONMENT_PREFIX: &str = "environment:ski:";

/// The parts of the SkiErg environment: the foothills and the range, and the
/// snowdrifts at the course. Each part has one mesh for each quality tier.
pub const SKI_ENVIRONMENT_PARTS: [&str; 2] = ["terrain", "drifts"];

/// The quality tiers of a part of the SkiErg environment.
pub const SKI_ENVIRONMENT_TIERS: [&str; 4] = ["low", "medium", "high", "ultra"];

/// The mesh names of the SkiErg environment, with no prefix:
/// `<part>-<tier>`, the parts in turn for each tier.
#[must_use]
pub fn ski_environment_meshes() -> Vec<String> {
    SKI_ENVIRONMENT_TIERS
        .iter()
        .flat_map(|tier| {
            SKI_ENVIRONMENT_PARTS
                .iter()
                .map(move |part| format!("{part}-{tier}"))
        })
        .collect()
}

/// The vertex colours are the albedo.
const ATTRIBUTES: [&str; 3] = ["POSITION", "NORMAL", "COLOR_0"];

/// The validated environment pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environment {
    /// Byte length of the container.
    pub byte_length: usize,
    /// The triangles of each mesh, with no prefix. The rowing environment
    /// has [`ENVIRONMENT_LAND`], then [`ENVIRONMENT_VARIANTS`]. The SkiErg
    /// environment has [`ski_environment_meshes`].
    pub triangles: Vec<(String, u64)>,
}

/// Validates the authored rowing environment pack and counts its triangles.
///
/// # Errors
/// Returns an error that names the mesh or the node that breaks a rule.
pub fn validate_environment(bytes: &[u8]) -> Result<Environment, AssetError> {
    let names: Vec<&str> = ENVIRONMENT_LAND
        .iter()
        .chain(&ENVIRONMENT_VARIANTS)
        .copied()
        .collect();
    validate_pack(bytes, ENVIRONMENT_PREFIX, &names)
}

/// Validates the authored SkiErg environment pack and counts its triangles.
///
/// # Errors
/// Returns an error that names the mesh or the node that breaks a rule.
pub fn validate_ski_environment(bytes: &[u8]) -> Result<Environment, AssetError> {
    let names = ski_environment_meshes();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    validate_pack(bytes, SKI_ENVIRONMENT_PREFIX, &names)
}

/// Validates a pack that has one flat node and one mesh for each name.
fn validate_pack(bytes: &[u8], prefix: &str, parts: &[&str]) -> Result<Environment, AssetError> {
    let glb = read(bytes)?;
    let nodes = glb.nodes()?;
    validate_accessors(&glb, &nodes)?;
    if glb.document.materials().next().is_some() {
        return Err(AssetError::Hierarchy(
            "the environment carries materials; the scene declares them".to_owned(),
        ));
    }

    let meshes: Vec<gltf::Mesh<'_>> = glb.document.meshes().collect();
    let names: Vec<&str> = meshes
        .iter()
        .map(|mesh| mesh.name().unwrap_or_default())
        .collect();
    let expected: Vec<String> = parts.iter().map(|name| format!("{prefix}{name}")).collect();
    let mut found = names.clone();
    found.sort_unstable();
    let mut wanted: Vec<&str> = expected.iter().map(String::as_str).collect();
    wanted.sort_unstable();
    if found != wanted {
        return Err(AssetError::Hierarchy(format!(
            "the environment holds the meshes {found:?}, expected {wanted:?}"
        )));
    }

    let mut drawn = vec![0_usize; meshes.len()];
    for node in &nodes {
        let Some(mesh) = node.mesh.filter(|&mesh| mesh < meshes.len()) else {
            return Err(AssetError::Hierarchy(format!(
                "{} draws no environment mesh",
                node.description()
            )));
        };
        if node.parent.is_some() || !node.children.is_empty() {
            return Err(AssetError::Hierarchy(format!(
                "{} is nested; the environment's nodes are flat",
                node.description()
            )));
        }
        if !is_identity(node) || node.matrix {
            return Err(AssetError::Geometry {
                node: node.description(),
                reason: "carries a transform, which balsam's mesh files drop; \
                         apply it in the source"
                    .to_owned(),
            });
        }
        drawn[mesh] += 1;
    }

    let mut triangles = Vec::with_capacity(expected.len());
    for name in &expected {
        let mesh = names
            .iter()
            .position(|candidate| candidate == name)
            .expect("the mesh names were checked");
        if drawn[mesh] != 1 {
            return Err(AssetError::Hierarchy(format!(
                "{name} is drawn by {} nodes, not one",
                drawn[mesh]
            )));
        }
        for primitive in meshes[mesh].primitives() {
            if let Some(missing) = ATTRIBUTES.iter().find(|attribute| {
                !primitive
                    .attributes()
                    .any(|(semantic, _)| semantic.to_string() == **attribute)
            }) {
                return Err(AssetError::Geometry {
                    node: name.clone(),
                    reason: format!("a primitive has no {missing}"),
                });
            }
        }
        let count = mesh_triangles(&glb, mesh, name)?;
        triangles.push((name[prefix.len()..].to_owned(), count));
    }
    Ok(Environment {
        byte_length: bytes.len(),
        triangles,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::path::PathBuf;

    use crate::replay::glb::json_glb as glb;

    /// Mesh `i` has `i + 1` triangles.
    fn synthetic() -> Value {
        let names: Vec<String> = ENVIRONMENT_LAND
            .iter()
            .chain(&ENVIRONMENT_VARIANTS)
            .map(|name| format!("{ENVIRONMENT_PREFIX}{name}"))
            .collect();
        let bounds = json!({"count": 3, "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 1.0]});
        let mut accessors = vec![bounds.clone(), bounds.clone(), bounds];
        let mut meshes = Vec::new();
        let mut nodes = Vec::new();
        for (index, name) in names.iter().enumerate() {
            accessors.push(json!({"count": 3 * (index + 1)}));
            meshes.push(json!({"name": name, "primitives": [{
                "attributes": {"POSITION": 0, "NORMAL": 1, "COLOR_0": 2},
                "indices": 3 + index,
            }]}));
            nodes.push(json!({"name": name, "mesh": index}));
        }
        json!({"nodes": nodes, "meshes": meshes, "accessors": accessors})
    }

    #[test]
    fn a_flat_pack_of_the_expected_meshes_validates_and_is_recounted() {
        let environment = validate_environment(&glb(&synthetic())).expect("valid");
        assert_eq!(environment.triangles.len(), 9);
        assert_eq!(environment.triangles[0], ("terrain".to_owned(), 1));
        assert_eq!(environment.triangles[8], ("reeds".to_owned(), 9));
    }

    #[test]
    fn drift_from_the_contract_fails_naming_it() {
        let moved = |json: &mut Value| json["nodes"][1]["translation"] = json!([0.0, 0.5, 0.0]);
        let turned =
            |json: &mut Value| json["nodes"][2]["rotation"] = json!([0.0, 0.1, 0.0, 0.995]);
        let matrix = |json: &mut Value| {
            json["nodes"][0]["matrix"] = json!([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0.2, 0, 1]);
        };
        let renamed = |json: &mut Value| json["meshes"][3]["name"] = json!("environment:row:tree");
        let missing = |json: &mut Value| {
            json["nodes"].as_array_mut().expect("nodes").pop();
        };
        let shared = |json: &mut Value| json["nodes"][8]["mesh"] = json!(7);
        let nested = |json: &mut Value| json["nodes"][0]["children"] = json!([1]);
        let no_colour = |json: &mut Value| {
            json["meshes"][5]["primitives"][0]["attributes"]
                .as_object_mut()
                .expect("attributes")
                .remove("COLOR_0");
        };
        let lines = |json: &mut Value| json["meshes"][4]["primitives"][0]["mode"] = json!(1);
        let material = |json: &mut Value| json["materials"] = json!([{"name": "grass"}]);
        for (label, mutate, needle) in [
            (
                "moved node",
                &moved as &dyn Fn(&mut Value),
                "carries a transform",
            ),
            ("turned node", &turned, "carries a transform"),
            ("matrix node", &matrix, "carries a transform"),
            ("renamed mesh", &renamed, "expected"),
            ("undrawn mesh", &missing, "drawn by 0 nodes"),
            ("shared mesh", &shared, "drawn by 2 nodes"),
            ("nested node", &nested, "nested"),
            ("no vertex colour", &no_colour, "no COLOR_0"),
            ("line primitive", &lines, "not a triangle list"),
            ("material", &material, "carries materials"),
        ] {
            let mut json = synthetic();
            mutate(&mut json);
            let error = validate_environment(&glb(&json)).expect_err(label);
            assert!(error.to_string().contains(needle), "{label}: {error}");
        }
        let mut truncated = glb(&synthetic());
        truncated.truncate(30);
        let error = validate_environment(&truncated).expect_err("truncated");
        assert!(matches!(error, AssetError::Container(_)), "{error}");
    }

    #[test]
    fn the_authored_environment_honours_the_contract() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/replay/authored/rowing-environment.glb");
        let environment =
            validate_environment(&std::fs::read(path).expect("environment GLB")).expect("valid");
        let names: Vec<&str> = environment
            .triangles
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        let expected: Vec<&str> = ENVIRONMENT_LAND
            .iter()
            .chain(&ENVIRONMENT_VARIANTS)
            .copied()
            .collect();
        assert_eq!(names, expected);
        assert!(environment.triangles.iter().all(|(_, count)| *count > 0));
    }

    #[test]
    fn the_authored_ski_environment_honours_the_contract() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/replay/authored/ski-environment.glb");
        let environment = validate_ski_environment(&std::fs::read(path).expect("environment GLB"))
            .expect("valid");
        let names: Vec<&str> = environment
            .triangles
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(names, ski_environment_meshes());
        assert!(environment.triangles.iter().all(|(_, count)| *count > 0));
    }

    #[test]
    fn a_ski_pack_with_a_missing_tier_fails() {
        let names = ski_environment_meshes();
        let bounds = json!({"count": 3, "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 1.0]});
        let accessors = vec![bounds.clone(), bounds.clone(), bounds, json!({"count": 3})];
        let mesh = |name: &String| {
            json!({"name": format!("{SKI_ENVIRONMENT_PREFIX}{name}"), "primitives": [{
                "attributes": {"POSITION": 0, "NORMAL": 1, "COLOR_0": 2}, "indices": 3,
            }]})
        };
        let pack = |held: &[String]| {
            let meshes: Vec<Value> = held.iter().map(mesh).collect();
            let nodes: Vec<Value> = (0..held.len()).map(|i| json!({"mesh": i})).collect();
            glb(&json!({"nodes": nodes, "meshes": meshes, "accessors": accessors}))
        };
        assert_eq!(
            validate_ski_environment(&pack(&names))
                .expect("valid")
                .triangles
                .len(),
            8
        );
        let error = validate_ski_environment(&pack(&names[..7])).expect_err("no drifts-ultra");
        assert!(error.to_string().contains("expected"), "{error}");
    }
}
