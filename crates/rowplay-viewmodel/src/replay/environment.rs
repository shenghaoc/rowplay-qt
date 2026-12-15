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
//! and tier and one for each conifer variant ([`ski_environment_meshes`]).
//! The forest instance tables give the placements of the conifers.
//!
//! The app build keeps only the mesh files that balsam makes. Thus a node
//! transform or a material in the GLB has no effect.
//! [`validate_environment`] and [`validate_ski_environment`] are the
//! build-time gates for the mesh list, the node rules and the primitive
//! rules.
//!
//! `tools/blender/impostors.py` writes
//! `assets/replay/authored/impostor-cards.glb`, with one rectangle for each
//! card of the tree line of the far bank ([`validate_cards`]), and
//! `assets/replay/authored/impostor-ski-cards.glb`, with one rectangle for
//! each card of the SkiErg ridges ([`validate_ski_cards`]).

use super::glb::{AssetError, is_identity, node_triangles, read, validate_accessors};
use super::rowing_shell::mesh_triangles;

/// The prefix of every environment mesh name.
pub const ENVIRONMENT_PREFIX: &str = "environment:row:";

/// The land parts.
pub const ENVIRONMENT_LAND: [&str; 3] = ["terrain", "far-bank", "woodland"];

/// The tree variants that the tree line of the far bank draws as cards
/// (`tools/blender/impostors.py`). The files are
/// `authored/impostor-<variant>.png` and
/// `authored/instances/impostor-<variant>.xml`, and the meshes are in
/// `authored/impostor-cards.glb` ([`card_meshes`]).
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

/// The conifer variants of the SkiErg forest. The scene draws each one with
/// instancing, from `authored/instances/ski-forest-<variant>.xml`.
pub const SKI_ENVIRONMENT_VARIANTS: [&str; 3] = ["spruce", "fir", "young-spruce"];

/// The variants that the SkiErg ridges draw as cards
/// (`tools/blender/impostors.py`, `build_ski`). The files are
/// `authored/impostor-ski-<variant>.png` and
/// `authored/instances/impostor-ski-<variant>.xml`, and the meshes are in
/// `authored/impostor-ski-cards.glb` ([`card_meshes`]).
pub const SKI_ENVIRONMENT_CARDS: [&str; 3] = SKI_ENVIRONMENT_VARIANTS;

/// The mesh names of a set of cards, with no prefix: `card-<variant>`, in
/// the sequence of `variants` ([`ENVIRONMENT_CARDS`] or
/// [`SKI_ENVIRONMENT_CARDS`]).
#[must_use]
pub fn card_meshes(variants: &[&str]) -> Vec<String> {
    variants
        .iter()
        .map(|variant| format!("card-{variant}"))
        .collect()
}

/// The mesh names of the SkiErg environment, with no prefix:
/// `<part>-<tier>`, the parts in turn for each tier, then the variants.
#[must_use]
pub fn ski_environment_meshes() -> Vec<String> {
    SKI_ENVIRONMENT_TIERS
        .iter()
        .flat_map(|tier| {
            SKI_ENVIRONMENT_PARTS
                .iter()
                .map(move |part| format!("{part}-{tier}"))
        })
        .chain(SKI_ENVIRONMENT_VARIANTS.iter().map(|v| (*v).to_owned()))
        .collect()
}

/// The vertex colours are the albedo.
const ATTRIBUTES: [&str; 3] = ["POSITION", "NORMAL", "COLOR_0"];

/// The image of a card is over all of its rectangle.
const CARD_ATTRIBUTES: [&str; 3] = ["POSITION", "NORMAL", "TEXCOORD_0"];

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
    validate_pack(bytes, ENVIRONMENT_PREFIX, &names, &ATTRIBUTES)
}

/// Validates the authored SkiErg environment pack and counts its triangles.
///
/// # Errors
/// Returns an error that names the mesh or the node that breaks a rule.
pub fn validate_ski_environment(bytes: &[u8]) -> Result<Environment, AssetError> {
    let names = ski_environment_meshes();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let pack = validate_pack(bytes, SKI_ENVIRONMENT_PREFIX, &names, &ATTRIBUTES)?;
    // A conifer has bough cards: the image of the boughs is on its UV map.
    let variants: Vec<&str> = SKI_ENVIRONMENT_VARIANTS.to_vec();
    validate_pack_meshes(bytes, SKI_ENVIRONMENT_PREFIX, &variants, &["TEXCOORD_0"])?;
    Ok(pack)
}

/// Examines the named meshes of a pack for attributes that only they have.
fn validate_pack_meshes(
    bytes: &[u8],
    prefix: &str,
    parts: &[&str],
    attributes: &[&str],
) -> Result<(), AssetError> {
    let glb = read(bytes)?;
    for mesh in glb.document.meshes() {
        let name = mesh.name().unwrap_or_default();
        if !parts
            .iter()
            .any(|part| name.strip_prefix(prefix) == Some(*part))
        {
            continue;
        }
        for primitive in mesh.primitives() {
            if let Some(missing) = attributes.iter().find(|attribute| {
                !primitive
                    .attributes()
                    .any(|(semantic, _)| semantic.to_string() == **attribute)
            }) {
                return Err(AssetError::Geometry {
                    node: name.to_owned(),
                    reason: format!("a primitive has no {missing}"),
                });
            }
        }
    }
    Ok(())
}

/// The validated cards of one sport.
#[derive(Debug, Clone, PartialEq)]
pub struct Cards {
    /// Byte length of the container.
    pub byte_length: usize,
    /// The width and the height of each card in metres, in the sequence of
    /// the card variants of the sport.
    pub sizes: Vec<(String, [f64; 2])>,
}

/// Validates the meshes of the cards of the tree line of the far bank
/// (`authored/impostor-cards.glb`), as [`validate_ski_cards`].
///
/// # Errors
/// Returns an error that names the mesh or the node that breaks a rule.
pub fn validate_cards(bytes: &[u8]) -> Result<Cards, AssetError> {
    validate_card_pack(bytes, ENVIRONMENT_PREFIX, &ENVIRONMENT_CARDS)
}

/// Validates the meshes of the cards of the SkiErg ridges
/// (`authored/impostor-ski-cards.glb`).
///
/// Each card is a rectangle of two triangles in the XY plane. Its centre is
/// the origin and its front is +Z, as the `#Rectangle` of Qt. The rectangle
/// has the size of the image of the card in metres. Thus the instance table
/// gives each card one scale for its three axes.
///
/// # Errors
/// Returns an error that names the mesh or the node that breaks a rule.
pub fn validate_ski_cards(bytes: &[u8]) -> Result<Cards, AssetError> {
    validate_card_pack(bytes, SKI_ENVIRONMENT_PREFIX, &SKI_ENVIRONMENT_CARDS)
}

/// Validates a pack with one rectangle for each card variant.
fn validate_card_pack(bytes: &[u8], prefix: &str, variants: &[&str]) -> Result<Cards, AssetError> {
    let names = card_meshes(variants);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let pack = validate_pack(bytes, prefix, &names, &CARD_ATTRIBUTES)?;
    let mut sizes = Vec::with_capacity(names.len());
    for (variant, (name, triangles)) in variants.iter().zip(&pack.triangles) {
        let node = format!("{prefix}{name}");
        let geometry = |reason: String| AssetError::Geometry {
            node: node.clone(),
            reason,
        };
        let mesh = node_triangles(bytes, &node)?;
        if *triangles != 2 || mesh.positions.len() != 4 {
            return Err(geometry(format!(
                "{triangles} triangles on {} vertices; a card is one rectangle",
                mesh.positions.len()
            )));
        }
        let (width, height) = (
            2.0 * mesh.positions[0].x.abs(),
            2.0 * mesh.positions[0].y.abs(),
        );
        let corners = mesh
            .positions
            .iter()
            .all(|p| p.z == 0.0 && 2.0 * p.x.abs() == width && 2.0 * p.y.abs() == height);
        if !corners || width <= 0.0 || height <= 0.0 {
            return Err(geometry(
                "is not a rectangle in the XY plane with its centre at the origin".to_owned(),
            ));
        }
        let front = mesh.triangles.iter().all(|triangle| {
            let [a, b, c] = triangle.map(|index| mesh.positions[index as usize]);
            (b - a).cross(c - a).z > 0.0
        });
        if !front {
            return Err(geometry("does not face +Z".to_owned()));
        }
        sizes.push(((*variant).to_owned(), [width, height]));
    }
    Ok(Cards {
        byte_length: bytes.len(),
        sizes,
    })
}

/// Validates a pack that has one flat node and one mesh for each name, and
/// the vertex `attributes` in each primitive.
pub(crate) fn validate_pack(
    bytes: &[u8],
    prefix: &str,
    parts: &[&str],
    attributes: &[&str],
) -> Result<Environment, AssetError> {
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
            if let Some(missing) = attributes.iter().find(|attribute| {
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
    fn the_authored_tree_line_cards_are_upright_rectangles() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/replay/authored/impostor-cards.glb");
        let bytes = std::fs::read(path).expect("card GLB");
        let cards = validate_cards(&bytes).expect("valid");
        let names: Vec<&str> = cards.sizes.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ENVIRONMENT_CARDS);
        // Each rectangle has the aspect of its image, not of a square.
        assert!(cards.sizes.iter().all(|(_, [w, h])| *w > 1.0 && h != w));
        // The cards of one sport are not the cards of the other.
        let error = validate_ski_cards(&bytes).expect_err("rowing cards");
        assert!(error.to_string().contains("expected"), "{error}");
    }

    #[test]
    fn the_authored_ski_cards_are_upright_rectangles() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/replay/authored/impostor-ski-cards.glb");
        let bytes = std::fs::read(path).expect("card GLB");
        let cards = validate_ski_cards(&bytes).expect("valid");
        let names: Vec<&str> = cards.sizes.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, SKI_ENVIRONMENT_CARDS);
        // A conifer is taller than it is wide.
        assert!(cards.sizes.iter().all(|(_, [w, h])| *w > 1.0 && h > w));
        // The vertex colours of the environment are not a card attribute.
        let error = validate_pack(
            &bytes,
            SKI_ENVIRONMENT_PREFIX,
            &["card-spruce", "card-fir", "card-young-spruce"],
            &ATTRIBUTES,
        )
        .expect_err("no vertex colours");
        assert!(error.to_string().contains("no COLOR_0"), "{error}");
    }

    #[test]
    fn a_ski_pack_with_a_missing_mesh_fails() {
        let names = ski_environment_meshes();
        let bounds = json!({"count": 3, "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 1.0]});
        let accessors = vec![bounds.clone(), bounds.clone(), bounds, json!({"count": 3})];
        let mesh = |name: &String| {
            json!({"name": format!("{SKI_ENVIRONMENT_PREFIX}{name}"), "primitives": [{
                "attributes": {"POSITION": 0, "NORMAL": 1, "COLOR_0": 2, "TEXCOORD_0": 2},
                "indices": 3,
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
            11
        );
        let error = validate_ski_environment(&pack(&names[..10])).expect_err("no young spruce");
        assert!(error.to_string().contains("expected"), "{error}");
        let mut no_tier = names.clone();
        assert_eq!(no_tier.remove(7), "drifts-ultra");
        let missing_tier = validate_ski_environment(&pack(&no_tier)).expect_err("no drifts-ultra");
        assert!(
            missing_tier.to_string().contains("expected"),
            "{missing_tier}"
        );
    }
}
