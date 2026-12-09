// SPDX-License-Identifier: GPL-3.0-or-later
//! The authored rowing course dressing (Blender Phase 4).
//!
//! `assets/replay/authored/rowing-dressing.glb` carries the course
//! structures (the finish tower, the pontoons, the bridge, the campus
//! buildings, the boardwalk and hide, the distance boards, the island) and
//! the furniture variants, one mesh each, exported from the reviewed
//! `rowing-dressing.blend` by `tools/blender/export_dressing.py`. Each
//! mesh's primitives are split by material class, in the order its glTF
//! `extras` list (`classes`), and the scene passes one material per
//! primitive. Each node's `extras` give its `kind` (`furniture` for a
//! variant) and, for a structure, whether it casts and receives the key
//! light's shadow and its footprint. The furniture is placed from Qt
//! instance tables ([`super::instance_table`]). The app's build script
//! converts the GLB with balsam for the mesh files alone and generates the
//! scene that draws them, so a node transform or a material in the GLB would
//! be dropped without a sound. [`validate_dressing`] is the build-time gate:
//! every node a structure or a variant drawing its own mesh, flat and with
//! no transform, one triangle-list primitive per listed class with
//! positions, normals and vertex colours, no materials, and each mesh's
//! triangles recounted from its accessors against the budgets.

use serde_json::{Map, Value};

use super::glb::{AssetError, chunks, is_identity, parse_nodes, validate_accessors};
use super::rowing_shell::mesh_triangles;

/// The prefix of every dressing mesh name.
pub const DRESSING_PREFIX: &str = "dressing:row:";

/// The material classes a primitive may carry, as the scene names them.
pub const DRESSING_CLASSES: [&str; 6] = ["paint", "timber", "metal", "glass", "float", "ground"];

/// The kinds of structure: how each meets the world
/// (`tools/blender/export_dressing.py`).
pub const STRUCTURE_KINDS: [&str; 4] = ["land", "water", "span", "island"];

/// The kind a furniture variant's node gives.
pub const FURNITURE_KIND: &str = "furniture";

/// Triangles one structure may draw (`tools/blender/export_dressing.py`).
pub const STRUCTURE_BUDGET: u64 = 5_000;
/// Triangles all the structures may draw together.
pub const STRUCTURES_BUDGET: u64 = 30_000;
/// Triangles one furniture variant may draw.
pub const VARIANT_BUDGET: u64 = 600;

/// The attributes the scene's materials read: vertex colours carry the albedo.
const ATTRIBUTES: [&str; 3] = ["POSITION", "NORMAL", "COLOR_0"];

/// One mesh of the pack, as its node and mesh `extras` describe it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DressingMesh {
    /// The name without the prefix.
    pub name: String,
    /// The material class of each primitive, in primitive order.
    pub classes: Vec<String>,
    /// Whether it casts the key light's shadow (structures only).
    pub casts: bool,
    /// Whether it receives the key light's shadow (structures only).
    pub receives: bool,
    /// Its triangles, recounted from the GLB.
    pub triangles: u64,
}

/// The validated dressing pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dressing {
    /// Byte length of the container.
    pub byte_length: usize,
    /// The structures, in node order.
    pub structures: Vec<DressingMesh>,
    /// The furniture variants, in node order.
    pub variants: Vec<DressingMesh>,
}

fn hierarchy(reason: String) -> AssetError {
    AssetError::Hierarchy(reason)
}

/// The classes a mesh's `extras` list, each one the scene has a material for.
fn classes(name: &str, mesh: &Value) -> Result<Vec<String>, AssetError> {
    let listed = mesh
        .get("extras")
        .and_then(|extras| extras.get("classes"))
        .and_then(Value::as_array)
        .filter(|list| !list.is_empty())
        .ok_or_else(|| hierarchy(format!("{name} lists no classes in its extras")))?;
    listed
        .iter()
        .map(|class| {
            class
                .as_str()
                .filter(|class| DRESSING_CLASSES.contains(class))
                .map(str::to_owned)
                .ok_or_else(|| {
                    hierarchy(format!(
                        "{name} names a class the scene has no material for"
                    ))
                })
        })
        .collect()
}

/// Whether a node's `extras` describe a structure (its shadow roles, and a
/// footprint of four finite numbers) or a furniture variant.
fn described(name: &str, extras: &Map<String, Value>) -> Result<Option<(bool, bool)>, AssetError> {
    match extras.get("kind").and_then(Value::as_str) {
        Some(FURNITURE_KIND) => Ok(None),
        Some(kind) if STRUCTURE_KINDS.contains(&kind) => {
            let flag = |key: &str| {
                extras
                    .get(key)
                    .and_then(Value::as_bool)
                    .ok_or_else(|| hierarchy(format!("structure {name} gives no {key} flag")))
            };
            let footprint = extras
                .get("footprint")
                .and_then(Value::as_array)
                .filter(|values| {
                    values.len() == 4
                        && values
                            .iter()
                            .all(|v| v.as_f64().is_some_and(f64::is_finite))
                });
            if footprint.is_none() {
                return Err(hierarchy(format!(
                    "structure {name} gives no footprint of four numbers"
                )));
            }
            Ok(Some((flag("casts")?, flag("receives")?)))
        }
        _ => Err(hierarchy(format!(
            "{name} gives no kind among {STRUCTURE_KINDS:?} or {FURNITURE_KIND:?}"
        ))),
    }
}

/// Validates the authored dressing pack and recounts its triangles.
///
/// # Errors
/// Any contract violation, naming the mesh or node involved.
pub fn validate_dressing(bytes: &[u8]) -> Result<Dressing, AssetError> {
    let (json, _) = chunks(bytes)?;
    let nodes = parse_nodes(&json)?;
    validate_accessors(&json, &nodes)?;
    if json
        .get("materials")
        .and_then(Value::as_array)
        .is_some_and(|materials| !materials.is_empty())
    {
        return Err(hierarchy(
            "the dressing carries materials; the scene declares them".to_owned(),
        ));
    }
    let empty = Vec::new();
    let meshes = json
        .get("meshes")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let raw_nodes = json
        .get("nodes")
        .and_then(Value::as_array)
        .unwrap_or(&empty);

    let mut drawn = vec![0_usize; meshes.len()];
    let mut structures = Vec::new();
    let mut variants = Vec::new();
    let mut total = 0;
    for (node, raw) in nodes.iter().zip(raw_nodes) {
        let Some(mesh) = node.mesh.filter(|&mesh| mesh < meshes.len()) else {
            return Err(hierarchy(format!(
                "{} draws no dressing mesh",
                node.description()
            )));
        };
        if node.parent.is_some() || !node.children.is_empty() {
            return Err(hierarchy(format!(
                "{} is nested; the dressing's nodes are flat",
                node.description()
            )));
        }
        if !is_identity(node) || raw.get("matrix").is_some() {
            return Err(AssetError::Geometry {
                node: node.description(),
                reason: "carries a transform, which balsam's mesh files drop; \
                         model it where it stands in the source"
                    .to_owned(),
            });
        }
        drawn[mesh] += 1;
        let full = meshes[mesh]
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let Some(name) = full.strip_prefix(DRESSING_PREFIX) else {
            return Err(hierarchy(format!(
                "mesh {full:?} is not named {DRESSING_PREFIX}…"
            )));
        };
        if node.name != full {
            return Err(hierarchy(format!(
                "{} draws {full}; a node is named like its mesh",
                node.description()
            )));
        }
        let shadows = described(full, &node.extras)?;
        let classes = classes(full, &meshes[mesh])?;
        let primitives = meshes[mesh]
            .get("primitives")
            .and_then(Value::as_array)
            .unwrap_or(&empty);
        if primitives.len() != classes.len() {
            return Err(AssetError::Geometry {
                node: full.to_owned(),
                reason: format!(
                    "{} primitives for the {} classes its extras list",
                    primitives.len(),
                    classes.len()
                ),
            });
        }
        for primitive in primitives {
            if let Some(missing) = ATTRIBUTES
                .iter()
                .find(|attribute| primitive["attributes"].get(**attribute).is_none())
            {
                return Err(AssetError::Geometry {
                    node: full.to_owned(),
                    reason: format!("a primitive has no {missing}"),
                });
            }
        }
        let triangles = mesh_triangles(&json, mesh, full)?;
        let budget = if shadows.is_some() {
            STRUCTURE_BUDGET
        } else {
            VARIANT_BUDGET
        };
        if triangles > budget {
            return Err(AssetError::Geometry {
                node: full.to_owned(),
                reason: format!("{triangles} triangles over its budget of {budget}"),
            });
        }
        let (casts, receives) = shadows.unwrap_or_default();
        let entry = DressingMesh {
            name: name.to_owned(),
            classes,
            casts,
            receives,
            triangles,
        };
        if shadows.is_some() {
            total += triangles;
            structures.push(entry);
        } else {
            variants.push(entry);
        }
    }
    if let Some(mesh) = drawn.iter().position(|&count| count != 1) {
        return Err(hierarchy(format!(
            "mesh {mesh} is drawn by {} nodes, not one",
            drawn[mesh]
        )));
    }
    if structures.is_empty() || variants.is_empty() {
        return Err(hierarchy(
            "the dressing holds no structure or no furniture variant".to_owned(),
        ));
    }
    if total > STRUCTURES_BUDGET {
        return Err(hierarchy(format!(
            "the structures draw {total} triangles, over {STRUCTURES_BUDGET}"
        )));
    }
    Ok(Dressing {
        byte_length: bytes.len(),
        structures,
        variants,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    fn glb(json: &Value) -> Vec<u8> {
        let mut body = serde_json::to_vec(json).expect("json");
        body.resize(body.len().div_ceil(4) * 4, b' ');
        let mut out = Vec::new();
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&u32::try_from(20 + body.len()).expect("len").to_le_bytes());
        out.extend_from_slice(&u32::try_from(body.len()).expect("len").to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&body);
        out
    }

    /// Two structures and one variant; mesh `i` has `i + 1` triangles per
    /// primitive, the tower two primitives.
    fn synthetic() -> Value {
        let bounds = json!({"count": 3, "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 1.0]});
        let mut accessors = vec![bounds.clone(), bounds.clone(), bounds];
        let mut meshes = Vec::new();
        let mut nodes = Vec::new();
        let footprint = json!([30.0, 42.0, 48.0, 57.0]);
        for (index, (name, classes, extras)) in [
            (
                "finish-tower",
                json!(["paint", "metal"]),
                json!({"kind": "land", "casts": true, "receives": true, "footprint": footprint}),
            ),
            (
                "island",
                json!(["ground"]),
                json!({"kind": "island", "casts": false, "receives": true,
                       "footprint": [0.0, 16.5, 0.0, 360.0]}),
            ),
            ("bollard", json!(["metal"]), json!({"kind": "furniture"})),
        ]
        .into_iter()
        .enumerate()
        {
            let mut list = Vec::new();
            for _ in 0..classes.as_array().expect("classes").len() {
                accessors.push(json!({"count": 3 * (index + 1)}));
                list.push(json!({
                    "attributes": {"POSITION": 0, "NORMAL": 1, "COLOR_0": 2},
                    "indices": accessors.len() - 1,
                }));
            }
            let full = format!("{DRESSING_PREFIX}{name}");
            meshes.push(json!({"name": full, "primitives": list, "extras": {"classes": classes}}));
            nodes.push(json!({"name": full, "mesh": index, "extras": extras}));
        }
        json!({"nodes": nodes, "meshes": meshes, "accessors": accessors})
    }

    #[test]
    fn a_flat_pack_with_its_extras_validates_and_is_recounted() {
        let dressing = validate_dressing(&glb(&synthetic())).expect("valid");
        assert_eq!(dressing.structures.len(), 2);
        assert_eq!(dressing.variants.len(), 1);
        assert_eq!(dressing.structures[0].name, "finish-tower");
        assert_eq!(dressing.structures[0].classes, ["paint", "metal"]);
        assert_eq!(dressing.structures[0].triangles, 2);
        assert!(dressing.structures[0].casts && dressing.structures[0].receives);
        assert_eq!(dressing.structures[1].triangles, 2);
        assert!(!dressing.structures[1].casts);
        assert_eq!(dressing.variants[0].triangles, 3);
    }

    #[test]
    fn drift_from_the_contract_fails_naming_it() {
        let moved = |json: &mut Value| json["nodes"][1]["translation"] = json!([0.0, 0.5, 0.0]);
        let matrix = |json: &mut Value| {
            json["nodes"][0]["matrix"] = json!([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0.2, 0, 1]);
        };
        let renamed = |json: &mut Value| json["meshes"][2]["name"] = json!("dressing:post");
        let misnamed = |json: &mut Value| json["nodes"][2]["name"] = json!("dressing:row:post");
        let undrawn = |json: &mut Value| {
            json["nodes"].as_array_mut().expect("nodes").pop();
        };
        let nested = |json: &mut Value| json["nodes"][0]["children"] = json!([1]);
        let no_colour = |json: &mut Value| {
            json["meshes"][1]["primitives"][0]["attributes"]
                .as_object_mut()
                .expect("attributes")
                .remove("COLOR_0");
        };
        let material = |json: &mut Value| json["materials"] = json!([{"name": "paint"}]);
        let fewer_classes =
            |json: &mut Value| json["meshes"][0]["extras"]["classes"] = json!(["paint"]);
        let unknown_class =
            |json: &mut Value| json["meshes"][1]["extras"]["classes"] = json!(["chrome"]);
        let no_classes = |json: &mut Value| {
            json["meshes"][2]
                .as_object_mut()
                .expect("mesh")
                .remove("extras");
        };
        let no_kind = |json: &mut Value| json["nodes"][2]["extras"] = json!({});
        let no_flag = |json: &mut Value| {
            json["nodes"][0]["extras"]
                .as_object_mut()
                .expect("extras")
                .remove("casts");
        };
        let no_footprint = |json: &mut Value| json["nodes"][1]["extras"]["footprint"] = json!([1]);
        let lines = |json: &mut Value| json["meshes"][2]["primitives"][0]["mode"] = json!(1);
        for (label, mutate, needle) in [
            (
                "moved node",
                &moved as &dyn Fn(&mut Value),
                "carries a transform",
            ),
            ("matrix node", &matrix, "carries a transform"),
            ("renamed mesh", &renamed, "is not named"),
            ("misnamed node", &misnamed, "named like its mesh"),
            ("undrawn mesh", &undrawn, "drawn by 0 nodes"),
            ("nested node", &nested, "nested"),
            ("no vertex colour", &no_colour, "no COLOR_0"),
            ("material", &material, "carries materials"),
            (
                "fewer classes",
                &fewer_classes,
                "primitives for the 1 classes",
            ),
            ("unknown class", &unknown_class, "no material for"),
            ("no classes", &no_classes, "lists no classes"),
            ("no kind", &no_kind, "gives no kind"),
            ("no shadow flag", &no_flag, "no casts flag"),
            ("bad footprint", &no_footprint, "no footprint"),
            ("line primitive", &lines, "not a triangle list"),
        ] {
            let mut json = synthetic();
            mutate(&mut json);
            let error = validate_dressing(&glb(&json)).expect_err(label);
            assert!(error.to_string().contains(needle), "{label}: {error}");
        }
        let mut truncated = glb(&synthetic());
        truncated.truncate(30);
        let error = validate_dressing(&truncated).expect_err("truncated");
        assert!(matches!(error, AssetError::Container(_)), "{error}");
    }

    #[test]
    fn the_authored_dressing_honours_the_contract() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/replay/authored");
        let bytes = std::fs::read(dir.join("rowing-dressing.glb")).expect("dressing GLB");
        let dressing = validate_dressing(&bytes).expect("valid");
        assert!(dressing.structures.iter().any(|s| s.name == "finish-tower"));
        assert!(dressing.variants.iter().any(|v| v.name == "finish-buoy"));
        assert!(
            dressing
                .structures
                .iter()
                .chain(&dressing.variants)
                .all(|mesh| mesh.triangles > 0)
        );
    }
}
