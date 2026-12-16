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
//! `assets/replay/authored/impostor-cards.glb`, with the card of each
//! vegetation variant of the rowing course ([`validate_cards`]), and
//! `assets/replay/authored/impostor-ski-cards.glb`, with one rectangle for
//! each card of the SkiErg ridges ([`validate_ski_cards`]).

use super::glb::{
    AssetError, MeshTriangles, is_identity, node_triangles, read, validate_accessors,
};
use super::rowing_shell::mesh_triangles;
use glam::DVec3;

/// The prefix of every environment mesh name.
pub const ENVIRONMENT_PREFIX: &str = "environment:row:";

/// The land parts.
pub const ENVIRONMENT_LAND: [&str; 2] = ["terrain", "far-bank"];

/// The vegetation variants. The scene draws each one with instancing: as its
/// mesh to its [`reach`], and as a card beyond it. The files of a card are
/// `authored/impostor-<variant>.png` and a mesh of
/// `authored/impostor-cards.glb` ([`card_meshes`]).
pub const ENVIRONMENT_VARIANTS: [&str; 6] = [
    "tree-willow",
    "tree-alder",
    "tree-birch",
    "tree-poplar",
    "shrub",
    "reeds",
];

/// Returns the distance from the camera, in metres, to which the scene draws
/// a vegetation variant as its mesh, for each quality tier. The exporter
/// counts the drawn triangles with the same values (`REACH` in
/// `tools/blender/export_environment.py`).
#[must_use]
pub fn reach(variant: &str) -> [f64; 4] {
    match variant {
        "shrub" => [60.0, 85.0, 100.0, 110.0],
        "reeds" => [60.0, 70.0, 75.0, 80.0],
        _ => [60.0, 90.0, 102.0, 113.0],
    }
}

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
/// the sequence of `variants` ([`ENVIRONMENT_VARIANTS`] or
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
    let pack = validate_pack(bytes, ENVIRONMENT_PREFIX, &names, &ATTRIBUTES)?;
    // A plant shows the foliage image through its UV map.
    validate_pack_meshes(
        bytes,
        ENVIRONMENT_PREFIX,
        &ENVIRONMENT_VARIANTS,
        &["TEXCOORD_0"],
    )?;
    Ok(pack)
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

/// Validates the meshes of the cards of the rowing course
/// (`authored/impostor-cards.glb`).
///
/// A card is two upright rectangles that cross at a right angle on the axis
/// of the trunk, with two sides each. Its foot is at the foot of the plant,
/// thus a card and a mesh use the same instance table. The normals point up,
/// thus the light on a card does not change with its yaw.
///
/// # Errors
/// Returns an error that names the mesh or the node that breaks a rule.
pub fn validate_cards(bytes: &[u8]) -> Result<Cards, AssetError> {
    let names = card_meshes(&ENVIRONMENT_VARIANTS);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let pack = validate_pack(bytes, ENVIRONMENT_PREFIX, &names, &CARD_ATTRIBUTES)?;
    let mut sizes = Vec::with_capacity(names.len());
    for (variant, (name, triangles)) in ENVIRONMENT_VARIANTS.iter().zip(&pack.triangles) {
        let node = format!("{ENVIRONMENT_PREFIX}{name}");
        let geometry = |reason: String| AssetError::Geometry {
            node: node.clone(),
            reason,
        };
        let mesh = node_triangles(bytes, &node)?;
        if *triangles != 8 {
            return Err(geometry(format!(
                "{triangles} triangles; a card is two crossed rectangles with two sides"
            )));
        }
        let [width, height] = crossed_card(&mesh).map_err(|reason| geometry(reason.to_owned()))?;
        sizes.push(((*variant).to_owned(), [width, height]));
    }
    Ok(Cards {
        byte_length: bytes.len(),
        sizes,
    })
}

/// Checks that a card of the rowing course is two upright rectangles that
/// cross on the vertical axis: four triangles in the plane `z = 0` and four
/// in the plane `x = 0`. In each plane the triangles of each winding cover
/// the whole rectangle of the plane once, thus each plane has two sides and
/// no copy of one plane can stand for the other. Returns the width (on x)
/// and the height of the card.
fn crossed_card(mesh: &MeshTriangles) -> Result<[f64; 2], &'static str> {
    const NOT_CROSSED: &str = "is not two rectangles that cross on the vertical axis";
    const SIDES: &str = "has a plane that is not a whole rectangle on each side";
    let mut size = [0.0; 2];
    // The plane z = 0 spans x, and the plane x = 0 spans z.
    for (plane, (across, normal)) in [(0, 2), (2, 0)].into_iter().enumerate() {
        let triangles: Vec<[DVec3; 3]> = mesh
            .triangles
            .iter()
            .map(|triangle| triangle.map(|index| mesh.positions[index as usize]))
            .filter(|corners| corners.iter().all(|p| p[normal].abs() < 1e-6))
            .collect();
        if triangles.len() != 4 {
            return Err(NOT_CROSSED);
        }
        let extent = |axis: usize| {
            let (low, high) = triangles
                .iter()
                .flatten()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), p| {
                    (low.min(p[axis]), high.max(p[axis]))
                });
            high - low
        };
        let (wide, high) = (extent(across), extent(1));
        if wide <= 0.0 || high <= 0.0 {
            return Err(NOT_CROSSED);
        }
        // Each side: its triangles have the area of the rectangle and cover
        // each point of a grid on it, thus they cover it once.
        let low = |axis: usize| {
            triangles
                .iter()
                .flatten()
                .map(|p| p[axis])
                .fold(f64::INFINITY, f64::min)
        };
        let (a0, y0) = (low(across), low(1));
        for front in [true, false] {
            let side: Vec<[[f64; 2]; 3]> = triangles
                .iter()
                .filter(|[a, b, c]| ((*b - *a).cross(*c - *a)[normal] > 0.0) == front)
                .map(|corners| corners.map(|p| [p[across], p[1]]))
                .collect();
            let twice_area: f64 = side.iter().map(|t| cross2(t).abs()).sum();
            if (twice_area - 2.0 * wide * high).abs() > 1e-6 * (wide * high).max(1.0) {
                return Err(SIDES);
            }
            for i in 0..8 {
                for j in 0..8 {
                    let point = [
                        a0 + wide * (f64::from(i) + 0.5) / 8.0,
                        y0 + high * (f64::from(j) + 0.5) / 8.0,
                    ];
                    if !side.iter().any(|t| covers(t, point)) {
                        return Err(SIDES);
                    }
                }
            }
        }
        if plane == 0 {
            size = [wide, high];
        }
    }
    if mesh.triangles.len() != 8 {
        return Err(NOT_CROSSED);
    }
    Ok(size)
}

/// Twice the signed area of a triangle in a plane.
fn cross2([a, b, c]: &[[f64; 2]; 3]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Whether a triangle in a plane covers a point, its edges included.
fn covers(triangle: &[[f64; 2]; 3], point: [f64; 2]) -> bool {
    let [a, b, c] = *triangle;
    let sides = [
        cross2(&[a, b, point]),
        cross2(&[b, c, point]),
        cross2(&[c, a, point]),
    ];
    let tolerance = 1e-9 * cross2(triangle).abs().max(1e-9);
    sides.iter().all(|s| *s >= -tolerance) || sides.iter().all(|s| *s <= tolerance)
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
                "attributes": {"POSITION": 0, "NORMAL": 1, "COLOR_0": 2, "TEXCOORD_0": 2},
                "indices": 3 + index,
            }]}));
            nodes.push(json!({"name": name, "mesh": index}));
        }
        json!({"nodes": nodes, "meshes": meshes, "accessors": accessors})
    }

    #[test]
    fn a_flat_pack_of_the_expected_meshes_validates_and_is_recounted() {
        let environment = validate_environment(&glb(&synthetic())).expect("valid");
        assert_eq!(environment.triangles.len(), 8);
        assert_eq!(environment.triangles[0], ("terrain".to_owned(), 1));
        assert_eq!(environment.triangles[7], ("reeds".to_owned(), 8));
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
        let shared = |json: &mut Value| json["nodes"][7]["mesh"] = json!(6);
        let nested = |json: &mut Value| json["nodes"][0]["children"] = json!([1]);
        let no_colour = |json: &mut Value| {
            json["meshes"][5]["primitives"][0]["attributes"]
                .as_object_mut()
                .expect("attributes")
                .remove("COLOR_0");
        };
        let no_image = |json: &mut Value| {
            json["meshes"][5]["primitives"][0]["attributes"]
                .as_object_mut()
                .expect("attributes")
                .remove("TEXCOORD_0");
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
            ("no texture coordinates", &no_image, "no TEXCOORD_0"),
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
        assert_eq!(names, ENVIRONMENT_VARIANTS);
        // Each rectangle has the aspect of its image, not of a square.
        assert!(cards.sizes.iter().all(|(_, [w, h])| *w > 1.0 && h != w));
        // The cards of one sport are not the cards of the other.
        let error = validate_ski_cards(&bytes).expect_err("rowing cards");
        assert!(error.to_string().contains("expected"), "{error}");
    }

    /// A card of two crossed rectangles, 2 m wide and 3 m high, each with a
    /// front and a back of two triangles.
    fn crossed(planes: [usize; 2]) -> MeshTriangles {
        let mut positions = Vec::new();
        let mut triangles = Vec::new();
        for across in planes {
            let corner = |a: f64, y: f64| {
                let mut p = DVec3::new(0.0, y, 0.0);
                p[across] = a;
                p
            };
            let base = positions.len() as u32;
            positions.extend([
                corner(-1.0, 0.0),
                corner(1.0, 0.0),
                corner(1.0, 3.0),
                corner(-1.0, 3.0),
            ]);
            for [a, b, c] in [[0, 1, 2], [0, 2, 3], [0, 2, 1], [0, 3, 2]] {
                triangles.push([base + a, base + b, base + c]);
            }
        }
        MeshTriangles {
            positions,
            triangles,
        }
    }

    #[test]
    fn a_card_needs_both_planes_whole_on_both_sides() {
        assert_eq!(crossed_card(&crossed([0, 2])), Ok([2.0, 3.0]));
        // Two copies of one plane: eight triangles, both sides, but nothing
        // on the other plane.
        assert!(crossed_card(&crossed([0, 0])).is_err());
        assert!(crossed_card(&crossed([2, 2])).is_err());
        // One side of a plane covers half of its rectangle twice.
        let mut half = crossed([0, 2]);
        half.triangles[1] = half.triangles[0];
        assert!(crossed_card(&half).is_err());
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
