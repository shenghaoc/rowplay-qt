// SPDX-License-Identifier: GPL-3.0-or-later
//! Reads a venue pack and validates it against its contract (ADR 0020).
//!
//! Each sport and quality tier has one vendored `.glb` and one contract
//! JSON. The runtime depends on these rules:
//!
//! - Each node and material name has the `environment:<sport>:` prefix.
//! - The GLB embeds no images. The runtime binds the vendored textures.
//! - The POSITION bounds are finite and the world extent is plausible.
//! - The names agree with the inventory of the contract.
//!
//! `build.rs` runs the validator on each vendored pair. The reader does
//! not use Qt.

use std::collections::BTreeSet;

use serde::Deserialize;
use serde_json::Value;
use thiserror::Error;

use super::glb;

/// The maximum world extent (m), to catch a unit error or an axis error.
/// The largest venue radius is approximately 158 m (the SkiErg massif).
const MAX_VENUE_RADIUS: f64 = 200.0;

/// A violation of the venue contract.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum VenueError {
    /// The GLB container or the JSON chunk is not readable.
    #[error("venue container invalid: {0}")]
    Container(String),
    /// The contract JSON is missing or malformed.
    #[error("venue contract invalid: {0}")]
    Contract(String),
    /// A node has no name or an incorrect prefix or structure.
    #[error("venue node {node} invalid: {reason}")]
    Node {
        /// The node name or index.
        node: String,
        /// The cause of the failure.
        reason: String,
    },
    /// A material has no name, a duplicate name or no contract entry.
    #[error("venue material {material} invalid: {reason}")]
    Material {
        /// The material name or index.
        material: String,
        /// The cause of the failure.
        reason: String,
    },
    /// A geometry accessor has no finite bounds.
    #[error("venue geometry {node} invalid: {reason}")]
    Geometry {
        /// The mesh node.
        node: String,
        /// The cause of the failure.
        reason: String,
    },
    /// The contract inventory does not agree with the GLB.
    #[error("venue inventory mismatch: {0}")]
    Inventory(String),
    /// A bound is larger than the plausible venue extent.
    #[error("venue bounds implausible: {0}")]
    Bounds(String),
    /// The GLB embeds an image.
    #[error("venue embeds {0} image(s); textures must be rebound at runtime")]
    EmbeddedImage(usize),
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ContractFile {
    format: u32,
    seed: u64,
    sport: String,
    quality: String,
    inner_r: f64,
    outer_r: f64,
    materials: serde_json::Map<String, Value>,
    #[serde(default)]
    instancing: serde_json::Map<String, Value>,
    #[serde(default)]
    hidden: Vec<String>,
    #[serde(default)]
    inventory: Option<ContractInventory>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct ContractInventory {
    nodes: u64,
    meshes: u64,
    instanced_meshes: u64,
    instances: u64,
    materials: u64,
}

/// The validated data of one venue GLB.
#[derive(Debug, Clone, PartialEq)]
pub struct VenuePackage {
    /// The sport (`rower` | `skierg` | `bike`).
    pub sport: String,
    /// The quality tier (`low` | `medium` | `high` | `ultra`).
    pub quality: String,
    /// The bake seed, which must equal `SEED`.
    pub seed: u64,
    /// glTF node names, in document order.
    pub nodes: Vec<String>,
    /// Material names, in document order.
    pub materials: Vec<String>,
    /// The instance group nodes (contract `instancing` keys).
    pub instance_groups: Vec<String>,
    /// The number of instance transforms in all groups.
    pub instances: u64,
    /// The hidden meshes. They are not in the GLB.
    pub hidden: Vec<String>,
    /// The world-space `(min, max)` of all POSITION accessors.
    pub bounds: ([f64; 3], [f64; 3]),
    /// The number of meshes in the document.
    pub mesh_count: u64,
    /// The box of a hall in world space, `(min, max)` in metres, or `None`
    /// for a venue with no walls. It is centred on the track. Its half width
    /// is the largest horizontal distance of the wall bays from the centre,
    /// and it goes from the base of the walls to the roof shell. It is the
    /// box of the BikeErg hall probe.
    pub hall_box: Option<([f64; 3], [f64; 3])>,
}

/// Reads and validates one venue `.glb` against its contract JSON.
///
/// # Errors
/// Returns the violation, with the name of the file, node or material.
pub fn validate_venue(glb_bytes: &[u8], contract_json: &str) -> Result<VenuePackage, VenueError> {
    let contract: ContractFile = serde_json::from_str(contract_json)
        .map_err(|error| VenueError::Contract(error.to_string()))?;
    if contract.format != 1 {
        return Err(VenueError::Contract(format!(
            "unsupported format {}",
            contract.format
        )));
    }

    let glb = glb::read(glb_bytes).map_err(|error| VenueError::Container(error.to_string()))?;

    let images = glb.document.images().len();
    if images != 0 {
        return Err(VenueError::EmbeddedImage(images));
    }

    let prefix = format!("environment:{}:", contract.sport);
    let root_name = format!("venue-{}-{}", contract.sport, contract.quality);

    let mut nodes = Vec::with_capacity(glb.document.nodes().len());
    for (index, node) in glb.document.nodes().enumerate() {
        let name = node
            .name()
            .filter(|name| !name.is_empty())
            .ok_or_else(|| VenueError::Node {
                node: format!("node {index}"),
                reason: "unnamed".to_owned(),
            })?;
        if name != root_name && !name.starts_with(&prefix) {
            return Err(VenueError::Node {
                node: name.to_owned(),
                reason: format!("does not start with `{prefix}` and is not the root `{root_name}`"),
            });
        }
        nodes.push(name.to_owned());
    }

    let mut materials = Vec::with_capacity(glb.document.materials().len());
    for (index, material) in glb.document.materials().enumerate() {
        let name = material
            .name()
            .filter(|name| !name.is_empty())
            .ok_or_else(|| VenueError::Material {
                material: format!("material {index}"),
                reason: "unnamed".to_owned(),
            })?;
        if !contract.materials.contains_key(name) {
            return Err(VenueError::Material {
                material: name.to_owned(),
                reason: "not present in the contract".to_owned(),
            });
        }
        if name.ends_with(".001") {
            return Err(VenueError::Material {
                material: name.to_owned(),
                reason: "Blender duplicate suffix survived the bake".to_owned(),
            });
        }
        materials.push(name.to_owned());
    }
    let unique: BTreeSet<&String> = materials.iter().collect();
    if unique.len() != materials.len() {
        return Err(VenueError::Material {
            material: "<duplicate>".to_owned(),
            reason: "two materials share a name".to_owned(),
        });
    }

    // A contract material that is not in the GLB can never bind.
    for name in contract.materials.keys() {
        if !materials.contains(name) {
            return Err(VenueError::Material {
                material: name.clone(),
                reason: "in the contract but not in the GLB".to_owned(),
            });
        }
    }

    let node_set: BTreeSet<&String> = nodes.iter().collect();
    let mut instance_groups = Vec::with_capacity(contract.instancing.len());
    for (group, list) in &contract.instancing {
        if !node_set.contains(group) {
            return Err(VenueError::Node {
                node: group.clone(),
                reason: "instance group has no matching archetype node".to_owned(),
            });
        }
        if list.as_array().is_none_or(Vec::is_empty) {
            return Err(VenueError::Node {
                node: group.clone(),
                reason: "instance group is empty".to_owned(),
            });
        }
        instance_groups.push(group.clone());
    }

    let bounds = position_bounds(&glb, &nodes)?;
    for axis in 0..3 {
        if bounds.0[axis].abs() > MAX_VENUE_RADIUS || bounds.1[axis].abs() > MAX_VENUE_RADIUS {
            return Err(VenueError::Bounds(format!(
                "axis {axis} spans [{}, {}], outside ±{MAX_VENUE_RADIUS} m",
                bounds.0[axis], bounds.1[axis]
            )));
        }
    }
    if !bounds.0[0].is_finite() || !bounds.1[0].is_finite() {
        return Err(VenueError::Bounds("non-finite extent".to_owned()));
    }
    if contract.outer_r <= contract.inner_r {
        return Err(VenueError::Contract(format!(
            "outer radius {} must exceed inner radius {}",
            contract.outer_r, contract.inner_r
        )));
    }

    let mesh_count = glb.document.meshes().len() as u64;

    if let Some(inventory) = &contract.inventory {
        let actual = ContractInventory {
            nodes: nodes.len() as u64,
            meshes: mesh_count,
            instanced_meshes: instance_groups.len() as u64,
            instances: contract
                .instancing
                .values()
                .filter_map(Value::as_array)
                .map(|list| list.len() as u64)
                .sum(),
            materials: materials.len() as u64,
        };
        if actual != *inventory {
            return Err(VenueError::Inventory(format!(
                "GLB has nodes={} meshes={} instancedMeshes={} instances={} materials={}, \
                 contract declares nodes={} meshes={} instancedMeshes={} instances={} materials={}",
                actual.nodes,
                actual.meshes,
                actual.instanced_meshes,
                actual.instances,
                actual.materials,
                inventory.nodes,
                inventory.meshes,
                inventory.instanced_meshes,
                inventory.instances,
                inventory.materials,
            )));
        }
    }

    Ok(VenuePackage {
        sport: contract.sport,
        quality: contract.quality,
        seed: contract.seed,
        nodes,
        materials,
        instance_groups,
        instances: contract
            .instancing
            .values()
            .filter_map(Value::as_array)
            .map(|list| list.len() as u64)
            .sum(),
        hidden: contract.hidden,
        bounds,
        mesh_count,
        hall_box: hall_box(&glb.document),
    })
}

/// Returns the union of the POSITION bounds of all mesh primitives.
fn position_bounds(glb: &glb::Glb, nodes: &[String]) -> Result<([f64; 3], [f64; 3]), VenueError> {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut found = false;
    for mesh in glb.document.meshes() {
        let mesh_index = mesh.index();
        for primitive in mesh.primitives() {
            let Some(accessor) = primitive.get(&gltf::Semantic::Positions) else {
                return Err(VenueError::Geometry {
                    node: format!("mesh {mesh_index}"),
                    reason: "primitive has no POSITION".to_owned(),
                });
            };
            if accessor.dimensions() != gltf::accessor::Dimensions::Vec3 {
                return Err(VenueError::Geometry {
                    node: format!("mesh {mesh_index}"),
                    reason: "POSITION accessor is not VEC3".to_owned(),
                });
            }
            let read = |key: &str, bound: Option<Value>| -> Result<[f64; 3], VenueError> {
                let list = bound
                    .as_ref()
                    .and_then(Value::as_array)
                    .filter(|list| list.len() == 3)
                    .ok_or_else(|| VenueError::Geometry {
                        node: format!("mesh {mesh_index}"),
                        reason: format!("POSITION accessor has no finite {key}"),
                    })?;
                let mut out = [0.0; 3];
                for (index, value) in list.iter().enumerate() {
                    let value = value
                        .as_f64()
                        .filter(|value| value.is_finite())
                        .ok_or_else(|| VenueError::Geometry {
                            node: format!("mesh {mesh_index}"),
                            reason: format!("POSITION {key}[{index}] is not finite"),
                        })?;
                    out[index] = value;
                }
                Ok(out)
            };
            let mesh_min = read("min", accessor.min())?;
            let mesh_max = read("max", accessor.max())?;
            for axis in 0..3 {
                min[axis] = min[axis].min(mesh_min[axis]);
                max[axis] = max[axis].max(mesh_max[axis]);
            }
            found = true;
        }
    }
    if !found {
        return Err(VenueError::Geometry {
            node: nodes.first().cloned().unwrap_or_default(),
            reason: "no mesh bounds".to_owned(),
        });
    }
    Ok((min, max))
}

/// The name of the wall bays and of the roof shell of a hall.
const HALL_WALL: &str = ":arena-wall-bay-";
const HALL_ROOF: &str = ":roof-shell";

/// A column-major 4x4 matrix, as glTF gives it.
type Matrix = [[f64; 4]; 4];

fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [[0.0; 4]; 4];
    for (column, out_column) in out.iter_mut().enumerate() {
        for (row, value) in out_column.iter_mut().enumerate() {
            *value = (0..4).map(|k| a[k][row] * b[column][k]).sum();
        }
    }
    out
}

/// Returns [`VenuePackage::hall_box`].
fn hall_box(document: &gltf::Document) -> Option<([f64; 3], [f64; 3])> {
    // The world-space box of each mesh node whose name contains `part`.
    fn visit(node: &gltf::Node, parent: &Matrix, part: &str, bounds: &mut ([f64; 3], [f64; 3])) {
        let local = node
            .transform()
            .matrix()
            .map(|column| column.map(f64::from));
        let world = multiply(parent, &local);
        if let Some(mesh) = node
            .mesh()
            .filter(|_| node.name().is_some_and(|name| name.contains(part)))
        {
            for primitive in mesh.primitives() {
                let corners = primitive.bounding_box();
                for corner in 0..8 {
                    let point = [0, 1, 2].map(|axis| {
                        f64::from(if corner >> axis & 1 == 0 {
                            corners.min[axis]
                        } else {
                            corners.max[axis]
                        })
                    });
                    for axis in 0..3 {
                        let value =
                            world[3][axis] + (0..3).map(|k| world[k][axis] * point[k]).sum::<f64>();
                        bounds.0[axis] = bounds.0[axis].min(value);
                        bounds.1[axis] = bounds.1[axis].max(value);
                    }
                }
            }
        }
        for child in node.children() {
            visit(&child, &world, part, bounds);
        }
    }
    let extent = |part: &str| {
        let identity = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let mut bounds = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for scene in document.scenes() {
            for node in scene.nodes() {
                visit(&node, &identity, part, &mut bounds);
            }
        }
        bounds.0[0].is_finite().then_some(bounds)
    };
    let walls = extent(HALL_WALL)?;
    let roof = extent(HALL_ROOF)?;
    let half = [walls.0[0], walls.1[0], walls.0[2], walls.1[2]]
        .into_iter()
        .map(f64::abs)
        .fold(0.0, f64::max);
    Some(([-half, walls.0[1], -half], [half, roof.1[1], half]))
}
