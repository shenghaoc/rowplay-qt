// SPDX-License-Identifier: GPL-3.0-or-later
//! The replay assets' glTF reader and the V3 contract (web
//! `renderer3dAssets.ts`).
//!
//! Every `.glb` is read with gltf-rs ([`read`]): the container, the JSON and
//! the glTF 2.0 schema checks are the crate's, so an index out of range or a
//! missing required property is refused before any contract looks at the
//! file. The contracts read the typed document; [`Node`] is the node view
//! they share, and [`dense`] the one bounds-checked read of an accessor's
//! bytes from the embedded binary chunk. [`read`] also refuses a node graph
//! that is not a forest, so every contract walks the one validated graph.
//!
//! [`validate_v3`] validates exactly what `collectReplayAssetTemplateLibrary`
//! validates before the web renderer may hide a fallback: the seven
//! composite template roots with version 3, identity transforms, an exact
//! part count and a role list that matches its meshes; the eighteen V3 leaf
//! slots with known material roles; no nested roots; no skinned meshes inside
//! a template; finite accessor bounds. Every failure names the slot, template
//! or node path that failed (Phase 5a spec R2.3–R2.5): validation is a hard
//! gate, never a warning.

use gltf::accessor::{DataType, Dimensions};
use gltf::buffer::Source;
use gltf::json::validation::Checked;
use gltf::mesh::{Mode, Semantic};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use thiserror::Error;

/// The eleven `replayMaterialRole` values of the V3 pack, web order.
pub const V3_MATERIAL_ROLES: [&str; 11] = [
    "athlete-skin",
    "athlete-fabric",
    "athlete-hair",
    "athlete-footwear",
    "equipment-painted",
    "equipment-dark",
    "equipment-light",
    "equipment-metal",
    "equipment-rubber",
    "equipment-grip",
    "equipment-trim",
];

/// The eighteen V3 leaf slots (web `REQUIRED_REPLAY_ASSET_V3_LEAF_SLOTS`).
pub const V3_LEAF_SLOTS: [&str; 18] = [
    "athlete:torso",
    "athlete:pelvis",
    "athlete:head",
    "athlete:hair",
    "athlete:upper-arm",
    "athlete:forearm",
    "athlete:thigh",
    "athlete:shin",
    "athlete:hand",
    "athlete:elbow",
    "athlete:shoe",
    "athlete:neck",
    "athlete:shoulder",
    "athlete:helmet",
    "equipment:row:blade",
    "equipment:ski:pole-shaft",
    "equipment:ski:pole-grip",
    "equipment:ski:pole-basket",
];

/// The seven composite template roots (web manifest-derived, build-verified).
pub const V3_TEMPLATE_ROOTS: [&str; 7] = [
    "equipment:row:boat-assembly",
    "equipment:row:oar-rig",
    "equipment:row:seat-carriage",
    "equipment:ski:ski-assembly",
    "equipment:bike:wheel-assembly",
    "equipment:bike:frame-assembly",
    "equipment:bike:drivetrain-assembly",
];

/// glTF binary cap. The athlete pack is 4.6 MiB; the bound keeps a hostile or
/// truncated file from allocating ahead of parsing (bounded-scan style).
const MAX_GLB_BYTES: usize = 64 * 1024 * 1024;

/// Transform comparison epsilon (web `isIdentityTemplateRoot`).
const EPSILON: f64 = 1e-6;

/// V3 contract violations, each naming the offending slot or node path.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum AssetError {
    /// The file is not a glTF 2.0 binary, or is truncated / oversized.
    #[error("not a glTF 2.0 binary container: {0}")]
    Container(String),
    /// The JSON chunk is absent or not valid JSON.
    #[error("glTF JSON chunk unreadable: {0}")]
    Json(String),
    /// A composite root is missing, duplicated or nested.
    #[error("replay asset V3 template hierarchy invalid: {0}")]
    Hierarchy(String),
    /// A root's declared metadata contradicts its subtree.
    #[error("replay asset V3 template {template} invalid: {reason}")]
    Template {
        /// The composite template slot that failed.
        template: String,
        /// What failed (version, part count, role mismatch, …).
        reason: String,
    },
    /// A leaf slot is missing, duplicated or carries an unknown role.
    #[error("replay asset V3 leaf slot {slot} invalid: {reason}")]
    Leaf {
        /// The leaf slot id that failed.
        slot: String,
        /// What failed.
        reason: String,
    },
    /// A mesh attribute accessor declares non-finite bounds.
    #[error("replay asset geometry {node} invalid: {reason}")]
    Geometry {
        /// The mesh node whose geometry failed.
        node: String,
        /// What failed.
        reason: String,
    },
}

/// One validated composite template (web `ReplayAssetTemplateManifestEntry`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateManifestEntry {
    /// The template slot, e.g. `equipment:row:boat-assembly`.
    pub template: String,
    /// Mesh nodes in the subtree; equals the declared part count.
    pub part_count: u32,
    /// Sorted, duplicate-free material roles of those meshes.
    pub material_roles: Vec<String>,
}

/// The validated V3 manifest (web `ReplayAssetTemplateManifest`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateManifest {
    /// Always 3 for this reader.
    pub version: u32,
    /// One entry per composite root, sorted by slot name.
    pub templates: Vec<TemplateManifestEntry>,
}

/// A validated leaf slot and its material role.
#[derive(Debug, Clone, PartialEq)]
pub struct LeafSlot {
    /// The slot id, e.g. `athlete:torso`.
    pub slot: String,
    /// Its `replayMaterialRole`.
    pub material_role: String,
    /// The mesh's POSITION accessor bounds (`min`, `max`), metres, in the
    /// leaf's own space — leaf shells are fitted into a target box at
    /// runtime (Studio `attachFittedVisual`), so the scene needs them.
    pub bounds: ([f64; 3], [f64; 3]),
}

/// One mesh node and its resolved role, for the runtime material walker.
///
/// Node names are unique across the pack (the validator's error paths rely on
/// them), so a loaded scene graph can be re-materialled by `objectName`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeshNodeRole {
    /// The glTF node name (unique in the pack).
    pub name: String,
    /// Its `replayMaterialRole`.
    pub role: String,
    /// The composite template the mesh belongs to, if any.
    pub template: Option<String>,
    /// The leaf slot, if this mesh is a leaf.
    pub slot: Option<String>,
}

/// The full validated V3 library (web `ReplayAssetTemplateLibrary`).
#[derive(Debug, Clone, PartialEq)]
pub struct V3Library {
    /// Byte length of the container the manifest was read from.
    pub byte_length: usize,
    /// The composite manifest.
    pub manifest: TemplateManifest,
    /// The eighteen leaf slots with their roles, in web order.
    pub leaves: Vec<LeafSlot>,
    /// Every mesh node with its role, template and slot (pack order).
    pub mesh_roles: Vec<MeshNodeRole>,
}

/// A `.glb` read by gltf-rs: the validated document and its binary chunk.
pub(crate) struct Glb {
    pub(crate) document: gltf::Document,
    pub(crate) blob: Vec<u8>,
}

impl Glb {
    /// Mesh `index`, if the document holds it.
    pub(crate) fn mesh(&self, index: usize) -> Option<gltf::Mesh<'_>> {
        self.document.meshes().nth(index)
    }

    /// Every node, in file order, with its parent.
    ///
    /// # Errors
    /// [`AssetError::Json`] if a node's extras are not JSON.
    pub(crate) fn nodes(&self) -> Result<Vec<Node>, AssetError> {
        let json = self.document.as_json();
        let mut nodes = Vec::with_capacity(json.nodes.len());
        for node in self.document.nodes() {
            let raw = &json.nodes[node.index()];
            nodes.push(Node {
                index: node.index(),
                name: node.name().unwrap_or_default().to_owned(),
                children: node.children().map(|child| child.index()).collect(),
                parent: None,
                extras: extras(node.extras())?,
                mesh: node.mesh().map(|mesh| mesh.index()),
                skin: node.skin().map(|skin| skin.index()),
                translation: raw.translation.map(|t| t.map(f64::from)),
                rotation: raw.rotation.map(|r| r.0.map(f64::from)),
                scale: raw.scale.map(|s| s.map(f64::from)),
                matrix: raw.matrix.is_some(),
            });
        }
        for parent in 0..nodes.len() {
            for child in nodes[parent].children.clone() {
                nodes[child].parent = Some(parent);
            }
        }
        Ok(nodes)
    }
}

/// An object's `extras` as a JSON map: empty when absent or not an object.
///
/// # Errors
/// [`AssetError::Json`] if the extras are not JSON.
pub(crate) fn extras(raw: &gltf::json::Extras) -> Result<Map<String, Value>, AssetError> {
    let Some(raw) = raw else {
        return Ok(Map::new());
    };
    let value: Value =
        serde_json::from_str(raw.get()).map_err(|error| AssetError::Json(error.to_string()))?;
    Ok(match value {
        Value::Object(map) => map,
        _ => Map::new(),
    })
}

/// The glTF node fields the contracts read. Transforms widen the file's
/// `float32` values.
#[derive(Debug, Clone)]
pub(crate) struct Node {
    pub(crate) index: usize,
    pub(crate) name: String,
    pub(crate) children: Vec<usize>,
    pub(crate) parent: Option<usize>,
    pub(crate) extras: Map<String, Value>,
    pub(crate) mesh: Option<usize>,
    pub(crate) skin: Option<usize>,
    pub(crate) translation: Option<[f64; 3]>,
    pub(crate) rotation: Option<[f64; 4]>,
    pub(crate) scale: Option<[f64; 3]>,
    /// The node gives its transform as a matrix.
    pub(crate) matrix: bool,
}

impl Node {
    pub(crate) fn description(&self) -> String {
        if self.name.is_empty() {
            format!("node {}", self.index)
        } else {
            self.name.clone()
        }
    }
}

pub(crate) fn extra_str<'a>(node: &'a Node, key: &str) -> Option<&'a str> {
    node.extras.get(key).and_then(Value::as_str)
}

pub(crate) fn template_of(node: &Node) -> Option<&str> {
    extra_str(node, "replayAssetTemplateSlot")
}

/// Reads and validates the V3 contract from `.glb` bytes.
///
/// # Errors
/// Any contract violation, naming the slot, template or node path involved.
pub fn validate_v3(bytes: &[u8]) -> Result<V3Library, AssetError> {
    let glb = read(bytes)?;
    let nodes = glb.nodes()?;
    validate_accessors(&glb, &nodes)?;
    let roots = composite_roots(&nodes)?;
    let (templates, mut mesh_roles) = validate_templates(&nodes, &roots)?;
    let (leaves, leaf_roles) = validate_leaves(&glb, &nodes)?;
    mesh_roles.extend(leaf_roles);
    Ok(V3Library {
        byte_length: bytes.len(),
        manifest: TemplateManifest {
            version: 3,
            templates,
        },
        leaves,
        mesh_roles,
    })
}

/// Reads a glTF 2.0 binary with gltf-rs and validates it against the glTF
/// schema. The size is bounded before anything is parsed.
///
/// # Errors
/// [`AssetError::Container`] for an oversized or malformed container,
/// including a header whose declared length is not the file's,
/// [`AssetError::Json`] for JSON the glTF schema refuses, naming its path.
pub(crate) fn read(bytes: &[u8]) -> Result<Glb, AssetError> {
    if bytes.len() > MAX_GLB_BYTES {
        return Err(AssetError::Container(format!(
            "{} bytes exceeds the {MAX_GLB_BYTES} byte cap",
            bytes.len()
        )));
    }
    // The crate takes the header on trust and slices by the length it
    // declares.
    let declared = bytes
        .get(8..12)
        .and_then(|word| <[u8; 4]>::try_from(word).ok())
        .map(u32::from_le_bytes)
        .ok_or_else(|| AssetError::Container("shorter than the 12-byte header".into()))?;
    if u32::try_from(bytes.len()) != Ok(declared) {
        return Err(AssetError::Container(format!(
            "the header declares {declared} bytes, the file has {}",
            bytes.len()
        )));
    }
    let glb =
        gltf::Glb::from_slice(bytes).map_err(|error| AssetError::Container(error.to_string()))?;
    let root: gltf::json::Root = gltf::json::deserialize::from_slice(&glb.json)
        .map_err(|error| AssetError::Json(error.to_string()))?;
    check_position_indices(&root)?;
    let document = gltf::Document::from_json(root).map_err(|error| match error {
        gltf::Error::Validation(errors) => AssetError::Json(
            errors
                .iter()
                .map(|(path, reason)| format!("{path}: {reason}"))
                .collect::<Vec<_>>()
                .join("; "),
        ),
        other => AssetError::Json(other.to_string()),
    })?;
    check_node_graph(document.as_json())?;
    check_channel_targets(document.as_json())?;
    Ok(Glb {
        document,
        blob: glb
            .bin
            .map(std::borrow::Cow::into_owned)
            .unwrap_or_default(),
    })
}

/// The node graph is a forest, which the schema checks do not look at: no
/// node has two parents, and no chain of parents comes back on itself. The
/// contracts walk it without guards of their own.
///
/// # Errors
/// [`AssetError::Hierarchy`] naming a node that breaks it.
fn check_node_graph(root: &gltf::json::Root) -> Result<(), AssetError> {
    let count = root.nodes.len();
    let mut parents: Vec<Option<usize>> = vec![None; count];
    for (parent, node) in root.nodes.iter().enumerate() {
        for child in node.children.iter().flatten() {
            // The schema checks have bounded every index.
            if parents[child.value()].replace(parent).is_some() {
                return Err(AssetError::Hierarchy(format!(
                    "node {} has two parents",
                    child.value()
                )));
            }
        }
    }
    // Walk up from each node as far as one already known to reach a root. A
    // chain longer than there are nodes has come back on itself.
    let mut rooted = vec![false; count];
    for start in 0..count {
        let mut chain = Vec::new();
        let mut at = Some(start);
        while let Some(index) = at.filter(|&index| !rooted[index]) {
            if chain.len() == count {
                return Err(AssetError::Hierarchy(format!(
                    "the parent chain of node {start} cycles"
                )));
            }
            chain.push(index);
            at = parents[index];
        }
        for index in chain {
            rooted[index] = true;
        }
    }
    Ok(())
}

/// Refuse an animation channel whose target node is out of range or whose
/// path is not one of glTF's. The crate's validation looks at a channel's
/// sampler alone, and its accessors for the target unwrap both (gltf 1.4.1).
fn check_channel_targets(root: &gltf::json::Root) -> Result<(), AssetError> {
    for (animation, entry) in root.animations.iter().enumerate() {
        for (channel, part) in entry.channels.iter().enumerate() {
            let at = |field: &str, reason: &str| {
                Err(AssetError::Json(format!(
                    "animations[{animation}].channels[{channel}].target.{field}: {reason}"
                )))
            };
            if part.target.node.value() >= root.nodes.len() {
                return at("node", "Index out of bounds");
            }
            if matches!(part.target.path, Checked::Invalid) {
                return at("path", "Invalid value");
            }
        }
    }
    Ok(())
}

/// Refuse a primitive whose `POSITION` names no accessor. The crate's
/// validation of a primitive indexes the accessors with it before anything
/// has checked it (gltf-json 1.4.1, the latest release,
/// `mesh::primitive_validate_hook`), and panics.
fn check_position_indices(root: &gltf::json::Root) -> Result<(), AssetError> {
    let position = Checked::Valid(Semantic::Positions);
    for (mesh, entry) in root.meshes.iter().enumerate() {
        for (primitive, part) in entry.primitives.iter().enumerate() {
            if let Some(index) = part.attributes.get(&position)
                && index.value() >= root.accessors.len()
            {
                return Err(AssetError::Json(format!(
                    "meshes[{mesh}].primitives[{primitive}].attributes[\"POSITION\"]: \
                     Index out of bounds"
                )));
            }
        }
    }
    Ok(())
}

fn vec3(value: Option<&Value>) -> Option<[f64; 3]> {
    let list = value?.as_array()?;
    if list.len() != 3 {
        return None;
    }
    Some([list[0].as_f64()?, list[1].as_f64()?, list[2].as_f64()?])
}

/// Finite-bounds check over every mesh attribute accessor (web
/// `cloneFiniteGeometry`); the exporter writes min/max for each attribute.
pub(crate) fn validate_accessors(glb: &Glb, nodes: &[Node]) -> Result<(), AssetError> {
    for mesh in glb.document.meshes() {
        let owner = nodes
            .iter()
            .find(|node| node.mesh == Some(mesh.index()))
            .map_or_else(|| format!("mesh {}", mesh.index()), Node::description);
        for primitive in mesh.primitives() {
            for (semantic, accessor) in primitive.attributes() {
                let finite = [accessor.min(), accessor.max()].iter().all(|bound| {
                    bound
                        .as_ref()
                        .and_then(Value::as_array)
                        .is_some_and(|values| {
                            values
                                .iter()
                                .all(|value| value.as_f64().is_some_and(f64::is_finite))
                        })
                });
                if !finite {
                    return Err(AssetError::Geometry {
                        node: owner.clone(),
                        reason: format!("attribute {} has non-finite bounds", semantic.to_string()),
                    });
                }
            }
        }
    }
    Ok(())
}

/// The POSITION bounds of a node's mesh (first primitive), already checked
/// finite by [`validate_accessors`].
fn mesh_bounds(glb: &Glb, node: &Node) -> Result<([f64; 3], [f64; 3]), AssetError> {
    let position = node
        .mesh
        .and_then(|mesh| glb.mesh(mesh))
        .and_then(|mesh| mesh.primitives().next())
        .and_then(|primitive| primitive.get(&gltf::Semantic::Positions));
    let read = |bound: Option<Value>| vec3(bound.as_ref());
    match position.map(|accessor| (read(accessor.min()), read(accessor.max()))) {
        Some((Some(min), Some(max))) => Ok((min, max)),
        _ => Err(AssetError::Geometry {
            node: node.description(),
            reason: "leaf mesh has no POSITION bounds".to_owned(),
        }),
    }
}

/// The composite roots: exactly the seven known slots, once each, un-nested.
fn composite_roots(nodes: &[Node]) -> Result<Vec<usize>, AssetError> {
    let mut roots: Vec<usize> = Vec::new();
    for node in nodes {
        if extra_str(node, "replayAssetKind") != Some("composite") {
            continue;
        }
        let Some(template) = template_of(node) else {
            return Err(AssetError::Hierarchy(format!(
                "composite {} has no replayAssetTemplateSlot",
                node.description()
            )));
        };
        if !V3_TEMPLATE_ROOTS.contains(&template) {
            return Err(AssetError::Hierarchy(format!(
                "unknown composite template slot {template} on {}",
                node.description()
            )));
        }
        if roots
            .iter()
            .any(|&existing| template_of(&nodes[existing]) == Some(template))
        {
            return Err(AssetError::Hierarchy(format!(
                "duplicate replay asset V3 template: {template}"
            )));
        }
        roots.push(node.index);
    }
    for &root in &roots {
        let mut parent = nodes[root].parent;
        while let Some(index) = parent {
            if roots.contains(&index) {
                return Err(AssetError::Hierarchy(format!(
                    "replay asset V3 templates cannot be nested: {}",
                    template_of(&nodes[root]).unwrap_or_default()
                )));
            }
            parent = nodes[index].parent;
        }
    }
    for expected in V3_TEMPLATE_ROOTS {
        if !roots
            .iter()
            .any(|&root| template_of(&nodes[root]) == Some(expected))
        {
            return Err(AssetError::Hierarchy(format!(
                "replay asset V3 pack is missing composite template {expected}"
            )));
        }
    }
    Ok(roots)
}

/// The web's `isIdentityTemplateRoot`: absent or unit translation, rotation
/// and scale on every composite root.
pub(crate) fn is_identity(node: &Node) -> bool {
    let translation_ok = node
        .translation
        .is_none_or(|t| t.iter().all(|c| c.abs() < EPSILON));
    let rotation_ok = node
        .rotation
        .is_none_or(|r| r[0..3].iter().all(|c| c.abs() < EPSILON) && (r[3] - 1.0).abs() < EPSILON);
    let scale_ok = node
        .scale
        .is_none_or(|s| s.iter().all(|c| (c - 1.0).abs() < EPSILON));
    translation_ok && rotation_ok && scale_ok
}

pub(crate) fn template_error(template: &str, reason: impl Into<String>) -> AssetError {
    AssetError::Template {
        template: template.to_owned(),
        reason: reason.into(),
    }
}

/// Declared role list of a root (web `readDeclaredRoles`).
pub(crate) fn declared_roles(node: &Node, template: &str) -> Result<Vec<String>, AssetError> {
    let Some(list) = node
        .extras
        .get("replayMaterialRoles")
        .and_then(Value::as_array)
    else {
        return Err(template_error(
            template,
            "has invalid declared material roles",
        ));
    };
    let roles: Vec<String> = list
        .iter()
        .filter_map(Value::as_str)
        .map(ToOwned::to_owned)
        .collect();
    if roles.len() != list.len() || roles.is_empty() {
        return Err(template_error(
            template,
            "has invalid declared material roles",
        ));
    }
    for role in &roles {
        if !V3_MATERIAL_ROLES.contains(&role.as_str()) {
            return Err(template_error(
                template,
                format!("declares unknown material role {role}"),
            ));
        }
    }
    let mut sorted = roles.clone();
    sorted.sort();
    if sorted.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(template_error(
            template,
            "has duplicate declared material roles",
        ));
    }
    Ok(sorted)
}

/// Walks one composite subtree (web `snapshotTemplateNode`), collecting mesh
/// roles and enforcing the per-node contract. Parents come before their
/// children, and siblings in their file order. The walk keeps its own stack,
/// so a deep chain of nodes cannot overflow the thread's.
pub(crate) fn snapshot(
    nodes: &[Node],
    root: usize,
    template: &str,
    roles: &mut Vec<String>,
    mesh_roles: &mut Vec<MeshNodeRole>,
) -> Result<u32, AssetError> {
    let mut mesh_count = 0;
    let mut waiting = vec![root];
    while let Some(index) = waiting.pop() {
        let node = &nodes[index];
        let description = || format!("{template}/{}", node.description());
        if let Some(other) = template_of(node)
            && other != template
        {
            return Err(template_error(
                template,
                format!("has a child assigned to {other} ({})", node.description()),
            ));
        }
        if node.mesh.is_some() {
            if node.skin.is_some() {
                return Err(template_error(
                    template,
                    format!("uses an unsupported skinned mesh: {}", description()),
                ));
            }
            let Some(role) = extra_str(node, "replayMaterialRole") else {
                return Err(template_error(
                    template,
                    format!("has an invalid material role: {}", description()),
                ));
            };
            if !V3_MATERIAL_ROLES.contains(&role) {
                return Err(template_error(
                    template,
                    format!("has an invalid material role {role}: {}", description()),
                ));
            }
            roles.push(role.to_owned());
            mesh_roles.push(MeshNodeRole {
                name: node.name.clone(),
                role: role.to_owned(),
                template: Some(template.to_owned()),
                slot: None,
            });
            mesh_count += 1;
        }
        waiting.extend(node.children.iter().rev());
    }
    Ok(mesh_count)
}

fn validate_templates(
    nodes: &[Node],
    roots: &[usize],
) -> Result<(Vec<TemplateManifestEntry>, Vec<MeshNodeRole>), AssetError> {
    let mut entries = Vec::new();
    let mut mesh_roles = Vec::new();
    for &root in roots {
        let template = template_of(&nodes[root]).expect("checked by composite_roots");
        if nodes[root]
            .extras
            .get("replayAssetVersion")
            .and_then(Value::as_u64)
            != Some(3)
        {
            return Err(template_error(template, "has an invalid version"));
        }
        if !is_identity(&nodes[root]) {
            return Err(template_error(
                template,
                "root must have identity transforms",
            ));
        }
        let declared_part_count = nodes[root]
            .extras
            .get("replayAssetPartCount")
            .and_then(Value::as_u64)
            .filter(|count| *count > 0)
            .ok_or_else(|| template_error(template, "has an invalid part count"))?;
        let declared = declared_roles(&nodes[root], template)?;
        let mut actual = Vec::new();
        let mesh_count = u64::from(snapshot(
            nodes,
            root,
            template,
            &mut actual,
            &mut mesh_roles,
        )?);
        if mesh_count != declared_part_count {
            return Err(template_error(
                template,
                format!("part count {declared_part_count} does not match meshes ({mesh_count})"),
            ));
        }
        actual.sort();
        actual.dedup();
        if actual != declared {
            return Err(template_error(
                template,
                "material roles do not match meshes",
            ));
        }
        entries.push(TemplateManifestEntry {
            template: template.to_owned(),
            part_count: u32::try_from(mesh_count).expect("bounded by part count"),
            material_roles: declared,
        });
    }
    entries.sort_by(|left, right| left.template.cmp(&right.template));
    Ok((entries, mesh_roles))
}

/// The eighteen leaf slots, once each, each with a known role (web
/// `collectLegacyGeometries` over `REQUIRED_REPLAY_ASSET_V3_LEAF_SLOTS`).
fn validate_leaves(
    glb: &Glb,
    nodes: &[Node],
) -> Result<(Vec<LeafSlot>, Vec<MeshNodeRole>), AssetError> {
    let mut found: Vec<LeafSlot> = Vec::new();
    let mut mesh_roles: Vec<MeshNodeRole> = Vec::new();
    for node in nodes {
        let Some(slot) = extra_str(node, "replayAssetSlot") else {
            continue;
        };
        if !V3_LEAF_SLOTS.contains(&slot) {
            continue;
        }
        if node.mesh.is_none() {
            continue;
        }
        if found.iter().any(|leaf| leaf.slot == slot) {
            return Err(AssetError::Leaf {
                slot: slot.to_owned(),
                reason: format!("appears twice ({})", node.description()),
            });
        }
        let Some(role) = extra_str(node, "replayMaterialRole") else {
            return Err(AssetError::Leaf {
                slot: slot.to_owned(),
                reason: format!("mesh {} has no material role", node.description()),
            });
        };
        if !V3_MATERIAL_ROLES.contains(&role) {
            return Err(AssetError::Leaf {
                slot: slot.to_owned(),
                reason: format!("mesh {} has unknown role {role}", node.description()),
            });
        }
        found.push(LeafSlot {
            slot: slot.to_owned(),
            material_role: role.to_owned(),
            bounds: mesh_bounds(glb, node)?,
        });
        mesh_roles.push(MeshNodeRole {
            name: node.name.clone(),
            role: role.to_owned(),
            template: None,
            slot: Some(slot.to_owned()),
        });
    }
    for expected in V3_LEAF_SLOTS {
        if !found.iter().any(|leaf| leaf.slot == expected) {
            return Err(AssetError::Leaf {
                slot: expected.to_owned(),
                reason: "leaf slot is missing from the pack".to_owned(),
            });
        }
    }
    found.sort_by(|left, right| {
        V3_LEAF_SLOTS
            .iter()
            .position(|slot| *slot == left.slot.as_str())
            .cmp(
                &V3_LEAF_SLOTS
                    .iter()
                    .position(|slot| *slot == right.slot.as_str()),
            )
    });
    mesh_roles.sort_by(|left, right| left.name.cmp(&right.name));
    Ok((found, mesh_roles))
}

/// One mesh node's triangles as the file stores them, in the node's own
/// coordinates: its positions and its triangle list, every primitive's
/// joined.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeshTriangles {
    /// Vertex positions (m).
    pub positions: Vec<[f64; 3]>,
    /// Triangles as indices into [`MeshTriangles::positions`].
    pub triangles: Vec<[u32; 3]>,
}

/// The triangles of the mesh node named `name` (glTF triangle-list
/// primitives, `float32` positions, unsigned indices, dense and tightly
/// packed). The node and every ancestor must carry no transform: the
/// positions are returned as stored, so a transform the reader does not
/// apply is refused rather than ignored.
///
/// # Errors
/// [`AssetError::Container`] / [`AssetError::Json`] for an unreadable file,
/// [`AssetError::Geometry`] naming the node for anything else.
pub fn node_triangles(bytes: &[u8], name: &str) -> Result<MeshTriangles, AssetError> {
    let glb = read(bytes)?;
    let nodes = glb.nodes()?;
    let fail = |reason: String| AssetError::Geometry {
        node: name.to_owned(),
        reason,
    };
    let node = nodes
        .iter()
        .find(|node| node.name == name)
        .ok_or_else(|| fail("no node has this name".to_owned()))?;
    let mut at = Some(node.index);
    while let Some(index) = at {
        if nodes[index].matrix || !is_identity(&nodes[index]) {
            return Err(fail(format!(
                "{} carries a transform the reader does not apply",
                nodes[index].description()
            )));
        }
        at = nodes[index].parent;
    }
    let mesh = node
        .mesh
        .and_then(|mesh| glb.mesh(mesh))
        .ok_or_else(|| fail("has no mesh".to_owned()))?;
    let mut out = MeshTriangles {
        positions: Vec::new(),
        triangles: Vec::new(),
    };
    for primitive in mesh.primitives() {
        if primitive.mode() != Mode::Triangles {
            return Err(fail("a primitive is not a triangle list".to_owned()));
        }
        let position = primitive
            .get(&gltf::Semantic::Positions)
            .ok_or_else(|| fail("a primitive has no positions".to_owned()))?;
        let positions = dense(&glb, &position).map_err(|error| fail(error.to_string()))?;
        if positions.data_type != DataType::F32 || positions.dimensions != Dimensions::Vec3 {
            return Err(fail("positions are not float32 triples".to_owned()));
        }
        let base = u32::try_from(out.positions.len())
            .map_err(|_| fail("too many positions".to_owned()))?;
        out.positions
            .extend(positions.bytes.as_chunks::<12>().0.iter().map(|xyz| {
                let read = |offset: usize| {
                    f64::from(f32::from_le_bytes([
                        xyz[offset],
                        xyz[offset + 1],
                        xyz[offset + 2],
                        xyz[offset + 3],
                    ]))
                };
                [read(0), read(4), read(8)]
            }));
        let count = positions.count;
        let indices: Vec<u32> = match primitive.indices() {
            None => (0..u32::try_from(count).map_err(|_| fail("too many positions".to_owned()))?)
                .collect(),
            Some(accessor) => {
                let read = dense(&glb, &accessor).map_err(|error| fail(error.to_string()))?;
                if read.dimensions != Dimensions::Scalar {
                    return Err(fail("indices are not scalars".to_owned()));
                }
                read.unsigned()
                    .ok_or_else(|| fail("indices are not unsigned integers".to_owned()))?
            }
        };
        if !indices.len().is_multiple_of(3) {
            return Err(fail(format!(
                "{} indices is not whole triangles",
                indices.len()
            )));
        }
        if indices.iter().any(|&index| index as usize >= count) {
            return Err(fail(
                "an index is past the primitive's positions".to_owned(),
            ));
        }
        out.triangles.extend(
            indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|triangle| triangle.map(|index| index + base)),
        );
    }
    Ok(out)
}

/// A dense accessor's bytes, as [`dense`] reads them.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Dense<'a> {
    /// The elements' bytes, tightly packed.
    pub(crate) bytes: &'a [u8],
    /// The number of elements.
    pub(crate) count: usize,
    /// The component type.
    pub(crate) data_type: DataType,
    /// The element type.
    pub(crate) dimensions: Dimensions,
}

impl Dense<'_> {
    /// Components per element.
    pub(crate) fn width(&self) -> usize {
        self.dimensions.multiplicity()
    }

    /// The components as `float32`, if that is their type.
    pub(crate) fn floats(&self) -> Option<Vec<f32>> {
        (self.data_type == DataType::F32).then(|| {
            self.bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect()
        })
    }

    /// The components as unsigned integers, if that is their type.
    pub(crate) fn unsigned(&self) -> Option<Vec<u32>> {
        match self.data_type {
            DataType::U8 => Some(self.bytes.iter().map(|&b| u32::from(b)).collect()),
            DataType::U16 => Some(
                self.bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| u32::from(u16::from_le_bytes(*b)))
                    .collect(),
            ),
            DataType::U32 => Some(
                self.bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| u32::from_le_bytes(*b))
                    .collect(),
            ),
            _ => None,
        }
    }
}

/// Why an accessor's bytes cannot be read as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub(crate) enum DenseError {
    /// The accessor is sparse.
    #[error("accessor {0} is sparse")]
    Sparse(usize),
    /// The accessor has no buffer view.
    #[error("accessor {0} has no buffer view")]
    NoView(usize),
    /// The view reads a buffer other than the embedded binary chunk.
    #[error("accessor {0} reads a buffer other than the embedded binary chunk")]
    External(usize),
    /// The view interleaves or pads its elements.
    #[error("accessor {0} is not tightly packed")]
    Strided(usize),
    /// The view runs past the end of the binary chunk.
    #[error("accessor {0}'s view overruns the binary chunk")]
    ViewOverrun(usize),
    /// The elements run past the end of the view.
    #[error("accessor {0} overruns its view")]
    Overrun(usize),
}

/// A dense accessor's bytes: no sparse substitution, from the embedded
/// binary chunk (buffer 0, the one buffer with no URI), tightly packed, the
/// elements inside the view and the view inside the chunk. The schema
/// checks do not compare a view with the chunk's real length, so this
/// read does.
///
/// # Errors
/// The [`DenseError`] that names what cannot be read.
pub(crate) fn dense<'a>(
    glb: &'a Glb,
    accessor: &gltf::Accessor<'_>,
) -> Result<Dense<'a>, DenseError> {
    let at = accessor.index();
    if accessor.sparse().is_some() {
        return Err(DenseError::Sparse(at));
    }
    let view = accessor.view().ok_or(DenseError::NoView(at))?;
    let buffer = view.buffer();
    if buffer.index() != 0 || !matches!(buffer.source(), Source::Bin) {
        return Err(DenseError::External(at));
    }
    let element = accessor.size();
    if view.stride().is_some_and(|stride| stride != element) {
        return Err(DenseError::Strided(at));
    }
    let view_bytes = view
        .offset()
        .checked_add(view.length())
        .and_then(|end| glb.blob.get(view.offset()..end))
        .ok_or(DenseError::ViewOverrun(at))?;
    let bytes = accessor
        .count()
        .checked_mul(element)
        .and_then(|length| accessor.offset().checked_add(length))
        .and_then(|end| view_bytes.get(accessor.offset()..end))
        .ok_or(DenseError::Overrun(at))?;
    Ok(Dense {
        bytes,
        count: accessor.count(),
        data_type: accessor.data_type(),
        dimensions: accessor.dimensions(),
    })
}

/// A `float32` `VEC3` accessor read whole: its view's elements, or zeros
/// without a view, with its sparse substitutions applied. Blender writes
/// morph targets this way. Every offset, count and index is checked against
/// the binary chunk, and the sparse indices must strictly increase, as glTF
/// asks. The caller has bounded the accessor's count.
///
/// `None` if the accessor is of another type or reaches past what it may.
pub(crate) fn vec3s(glb: &Glb, accessor: &gltf::Accessor<'_>) -> Option<Vec<[f32; 3]>> {
    if accessor.data_type() != DataType::F32 || accessor.dimensions() != Dimensions::Vec3 {
        return None;
    }
    // `length` bytes from `offset` of a tightly packed view of the chunk.
    let bytes = |view: gltf::buffer::View<'_>, offset: usize, length: usize| {
        let buffer = view.buffer();
        if buffer.index() != 0
            || !matches!(buffer.source(), Source::Bin)
            || view.stride().is_some_and(|stride| stride != 12)
        {
            return None;
        }
        glb.blob
            .get(view.offset()..view.offset().checked_add(view.length())?)?
            .get(offset..offset.checked_add(length)?)
    };
    let triples = |elements: &[u8]| {
        let floats = elements.as_chunks::<4>().0.iter();
        let floats: Vec<f32> = floats.map(|b| f32::from_le_bytes(*b)).collect();
        floats.as_chunks::<3>().0.to_vec()
    };
    let count = accessor.count();
    let mut values = match accessor.view() {
        Some(view) => triples(bytes(view, accessor.offset(), count.checked_mul(12)?)?),
        None => vec![[0.0; 3]; count],
    };
    if let Some(sparse) = accessor.sparse() {
        let (indices, moved) = (sparse.indices(), sparse.values());
        let width = indices.index_type().size();
        let at = bytes(
            indices.view(),
            indices.offset(),
            sparse.count().checked_mul(width)?,
        )?;
        let moved = bytes(
            moved.view(),
            moved.offset(),
            sparse.count().checked_mul(12)?,
        )?;
        let mut next = 0;
        for (index, value) in at.chunks_exact(width).zip(triples(moved)) {
            let index = index.iter().rev().fold(0, |n, &b| n << 8 | usize::from(b));
            if index < next {
                return None;
            }
            next = index + 1;
            *values.get_mut(index)? = value;
        }
    }
    Some(values)
}

/// A test fixture's glTF JSON with what the glTF schema requires and the
/// fixture leaves out, keeping what it gives: the `asset` version; each
/// accessor's count (1), component and element types (`float32` triples
/// where it gives three-number bounds, unsigned 32-bit scalars otherwise);
/// and, for an accessor with no buffer view, a view of its own size in one
/// added buffer. The fixtures' readers count elements and read bounds; none
/// reads these views' bytes.
#[cfg(test)]
pub(crate) fn schema_complete(json: &Value) -> Value {
    let mut json = json.clone();
    if json.get("asset").is_none() {
        json["asset"] = serde_json::json!({"version": "2.0"});
    }
    let mut views = Vec::new();
    let buffer = json
        .get("buffers")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let first_view = json
        .get("bufferViews")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let mut length = 0;
    if let Some(accessors) = json.get_mut("accessors").and_then(Value::as_array_mut) {
        for accessor in accessors {
            let triple = accessor
                .get("min")
                .and_then(Value::as_array)
                .is_some_and(|min| min.len() == 3);
            let (component, kind, size) = if triple {
                (5126, "VEC3", 12)
            } else {
                (5125, "SCALAR", 4)
            };
            if accessor.get("count").is_none() {
                accessor["count"] = 1.into();
            }
            if accessor.get("componentType").is_none() {
                accessor["componentType"] = component.into();
            }
            if accessor.get("type").is_none() {
                accessor["type"] = kind.into();
            }
            if accessor.get("bufferView").is_none() {
                let bytes = accessor["count"].as_u64().unwrap_or(1) * size;
                accessor["bufferView"] = (first_view + views.len()).into();
                views.push(serde_json::json!({
                    "buffer": buffer, "byteOffset": length, "byteLength": bytes,
                }));
                length += bytes;
            }
        }
    }
    if !views.is_empty() {
        if json.get("bufferViews").is_none() {
            json["bufferViews"] = serde_json::json!([]);
        }
        if json.get("buffers").is_none() {
            json["buffers"] = serde_json::json!([]);
        }
        json["bufferViews"]
            .as_array_mut()
            .expect("views")
            .extend(views);
        json["buffers"]
            .as_array_mut()
            .expect("buffers")
            .push(serde_json::json!({"byteLength": length}));
    }
    json
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a minimal glTF 2.0 binary around one JSON object.
    fn glb(json: &Value) -> Vec<u8> {
        let json_bytes = serde_json::to_vec(&schema_complete(json)).expect("json");
        let mut chunk = Vec::new();
        chunk.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        chunk.extend_from_slice(b"JSON");
        chunk.extend_from_slice(&json_bytes);
        let mut out = Vec::new();
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&((12 + chunk.len()) as u32).to_le_bytes());
        out.extend_from_slice(&chunk);
        out
    }

    fn mesh_node(name: &str, slot: Option<&str>, role: Option<&str>) -> Value {
        let mut extras = Map::new();
        if let Some(slot) = slot {
            extras.insert("replayAssetSlot".into(), Value::String(slot.to_owned()));
            extras.insert("replayAssetKind".into(), Value::String("leaf".into()));
        }
        if let Some(role) = role {
            extras.insert("replayMaterialRole".into(), Value::String(role.to_owned()));
        }
        serde_json::json!({
            "name": name,
            "mesh": 0,
            "extras": extras,
        })
    }

    fn composite(template: &str, part_count: u64, roles: &[&str], children: &[usize]) -> Value {
        serde_json::json!({
            "name": template,
            "children": children,
            "extras": {
                "replayAssetKind": "composite",
                "replayAssetTemplateSlot": template,
                "replayAssetVersion": 3,
                "replayAssetPartCount": part_count,
                "replayMaterialRoles": roles,
            },
        })
    }

    /// A pack with all seven roots (one mesh part each) and all leaves.
    fn valid_pack() -> Value {
        let mut nodes = Vec::new();
        for template in V3_TEMPLATE_ROOTS {
            let part = nodes.len() + 7;
            nodes.push(composite(template, 1, &["equipment-metal"], &[part]));
        }
        for template in V3_TEMPLATE_ROOTS {
            nodes.push(mesh_node(
                &format!("{template}-part"),
                None,
                Some("equipment-metal"),
            ));
        }
        for (slot, role) in V3_LEAF_SLOTS.iter().zip(leaf_roles()) {
            nodes.push(mesh_node(&format!("leaf-{slot}"), Some(slot), Some(role)));
        }
        serde_json::json!({
            "nodes": nodes,
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
            "accessors": [{"min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 1.0]}],
        })
    }

    fn leaf_roles() -> [&'static str; 18] {
        [
            "athlete-fabric",
            "athlete-fabric",
            "athlete-skin",
            "athlete-hair",
            "athlete-skin",
            "athlete-skin",
            "athlete-fabric",
            "athlete-fabric",
            "athlete-skin",
            "athlete-skin",
            "athlete-footwear",
            "athlete-skin",
            "athlete-fabric",
            "equipment-painted",
            "equipment-painted",
            "equipment-metal",
            "equipment-rubber",
            "equipment-painted",
        ]
    }

    #[test]
    fn a_valid_pack_validates() {
        let library = validate_v3(&glb(&valid_pack())).expect("valid pack");
        assert_eq!(library.manifest.version, 3);
        assert_eq!(library.manifest.templates.len(), 7);
        assert_eq!(library.leaves.len(), 18);
        assert_eq!(
            library.manifest.templates[0].template,
            "equipment:bike:drivetrain-assembly"
        );
    }

    #[test]
    fn the_vendored_rig_pack_validates() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("replay")
            .join("rowplay-rigs-v3.glb");
        let bytes = std::fs::read(&path).expect("vendored V3 pack");
        let library = validate_v3(&bytes).expect("vendored pack honours the V3 contract");
        assert_eq!(library.byte_length, 733_864);
        assert_eq!(library.manifest.templates.len(), 7);
        let boat = library
            .manifest
            .templates
            .iter()
            .find(|entry| entry.template == "equipment:row:boat-assembly")
            .expect("boat assembly");
        assert!(boat.part_count > 0);
        assert_eq!(library.leaves.len(), 18);
    }

    fn break_pack(mutate: impl FnOnce(&mut Vec<Value>)) -> Vec<u8> {
        let mut json = valid_pack();
        let nodes = json["nodes"].as_array_mut().expect("nodes");
        mutate(nodes);
        glb(&json)
    }

    #[test]
    fn failures_name_the_offending_slot() {
        // Missing root: drop the ski assembly composite.
        let bytes = break_pack(|nodes| {
            let at = nodes
                .iter()
                .position(|node| node["name"] == "equipment:ski:ski-assembly")
                .expect("ski root");
            nodes.remove(at);
        });
        let error = validate_v3(&bytes).expect_err("missing root");
        assert!(
            error.to_string().contains("equipment:ski:ski-assembly"),
            "{error}"
        );

        // Part count mismatch names the template.
        let part_count = break_pack(|nodes| {
            nodes[0]["extras"]["replayAssetPartCount"] = serde_json::json!(9);
        });
        let part_count_error = validate_v3(&part_count).expect_err("part count");
        assert!(
            part_count_error
                .to_string()
                .contains("equipment:row:boat-assembly"),
            "{part_count_error}"
        );
        assert!(
            part_count_error.to_string().contains("part count"),
            "{part_count_error}"
        );

        // Role mismatch names the template.
        let roles = break_pack(|nodes| {
            nodes[0]["extras"]["replayMaterialRoles"] = serde_json::json!(["equipment-rubber"]);
        });
        let roles_error = validate_v3(&roles).expect_err("role mismatch");
        assert!(
            roles_error
                .to_string()
                .contains("material roles do not match"),
            "{roles_error}"
        );

        // Non-identity root names the template.
        let moved_root = break_pack(|nodes| {
            nodes[1]["translation"] = serde_json::json!([0.0, 0.5, 0.0]);
        });
        let root_error = validate_v3(&moved_root).expect_err("identity");
        assert!(
            root_error.to_string().contains("identity transforms"),
            "{root_error}"
        );

        // Bad version names the template.
        let old_version = break_pack(|nodes| {
            nodes[2]["extras"]["replayAssetVersion"] = serde_json::json!(2);
        });
        let version_error = validate_v3(&old_version).expect_err("version");
        assert!(
            version_error.to_string().contains("invalid version"),
            "{version_error}"
        );

        // A part assigned to another template names both.
        let cross_template = break_pack(|nodes| {
            nodes[8]["extras"]["replayAssetTemplateSlot"] =
                serde_json::json!("equipment:ski:ski-assembly");
        });
        let cross_template_error = validate_v3(&cross_template).expect_err("cross template child");
        assert!(
            cross_template_error
                .to_string()
                .contains("child assigned to"),
            "{cross_template_error}"
        );

        // Missing leaf names the slot.
        let missing_leaf = break_pack(|nodes| {
            let at = nodes
                .iter()
                .position(|node| node["name"] == "leaf-athlete:helmet")
                .expect("helmet leaf");
            nodes.remove(at);
        });
        let missing_leaf_error = validate_v3(&missing_leaf).expect_err("missing leaf");
        assert!(
            missing_leaf_error.to_string().contains("athlete:helmet"),
            "{missing_leaf_error}"
        );

        // Non-finite POSITION bounds are refused by the glTF schema, which
        // requires three numbers, naming the path.
        let mut json = valid_pack();
        json["accessors"][0]["max"] = serde_json::json!([1.0, f64::NAN, 1.0]);
        let bounds_error = validate_v3(&glb(&json)).expect_err("non-finite");
        assert!(
            matches!(&bounds_error, AssetError::Json(reason)
                if reason.contains("attributes[\"POSITION\"].max")),
            "{bounds_error}"
        );
        // Another attribute's non-finite bounds name the mesh node.
        let mut normal = valid_pack();
        normal["meshes"][0]["primitives"][0]["attributes"]["NORMAL"] = serde_json::json!(1);
        normal["accessors"]
            .as_array_mut()
            .expect("accessors")
            .push(serde_json::json!({"min": [0.0, 0.0, 0.0], "max": [1.0, f64::NAN, 1.0]}));
        let normal_error = validate_v3(&glb(&normal)).expect_err("non-finite");
        assert!(
            normal_error.to_string().contains("non-finite bounds"),
            "{normal_error}"
        );
    }

    #[test]
    fn containers_are_bounded_and_typed() {
        assert!(matches!(
            validate_v3(b"not gltf at all"),
            Err(AssetError::Container(_))
        ));
        let mut json = valid_pack();
        json["nodes"] = serde_json::json!([]);
        let error = validate_v3(&glb(&json)).expect_err("no composites");
        assert!(matches!(error, AssetError::Hierarchy(_)), "{error}");
    }

    /// A header cut short, or one declaring another length than the
    /// file's, is refused before the crate slices by it.
    #[test]
    fn a_header_that_does_not_fit_the_file_is_refused() {
        let whole = glb(&valid_pack());
        let mut longer = whole.clone();
        longer.push(0);
        for bytes in [
            &whole[..0],
            &whole[..4],
            &whole[..11],
            &whole[..20],
            &longer,
        ] {
            let error = read(bytes).err().expect("refused");
            assert!(matches!(error, AssetError::Container(_)), "{error}");
        }
        assert!(read(&whole).is_ok());
    }

    /// Two parents, a node its own child, and two nodes each the other's
    /// are all refused by the one read every contract starts from.
    #[test]
    fn a_node_graph_that_is_not_a_forest_is_refused() {
        let two_parents = break_pack(|nodes| nodes[0]["children"] = serde_json::json!([7, 8]));
        let own_child = break_pack(|nodes| nodes[7]["children"] = serde_json::json!([7]));
        let cycle = break_pack(|nodes| {
            nodes[7]["children"] = serde_json::json!([8]);
            nodes[8]["children"] = serde_json::json!([7]);
            nodes[0]["children"] = serde_json::json!([]);
            nodes[1]["children"] = serde_json::json!([]);
        });
        // Under the first composite root, its part and a new node take each
        // other: a walk down from the root would never end.
        let below = break_pack(|nodes| {
            let new = nodes.len();
            nodes.push(serde_json::json!({"children": [7]}));
            nodes[7]["children"] = serde_json::json!([new]);
        });
        // Two new nodes take each other, and one takes the first composite
        // root: a walk up from the root would never end.
        let above = break_pack(|nodes| {
            let new = nodes.len();
            nodes.push(serde_json::json!({"children": [new + 1, 0]}));
            nodes.push(serde_json::json!({"children": [new]}));
        });
        let base = validate_v3(&glb(&valid_pack())).expect("valid pack");
        for (bytes, needle) in [
            (two_parents, "two parents"),
            (own_child, "two parents"),
            (cycle, "cycles"),
            (below, "two parents"),
            (above, "cycles"),
        ] {
            let refused = |error: Option<AssetError>| {
                let error = error.expect("refused");
                assert!(
                    matches!(&error, AssetError::Hierarchy(reason) if reason.contains(needle)),
                    "{error}"
                );
            };
            refused(read(&bytes).err());
            refused(validate_v3(&bytes).err());
            refused(super::super::rowing_shell::validate_rowing_shell(&bytes, &base).err());
            refused(node_triangles(&bytes, "leaf-athlete:torso").err());
        }
        // A node that is only its own child, under no other parent.
        let alone = glb(&serde_json::json!({"nodes": [{"name": "a", "children": [0]}]}));
        let error = read(&alone).err().expect("refused");
        assert!(error.to_string().contains("cycles"), "{error}");
    }

    /// A hundred thousand nodes in a line under a template root are walked
    /// without recursion.
    #[test]
    fn a_deep_chain_of_nodes_does_not_overflow_the_stack() {
        let bytes = break_pack(|nodes| {
            let first = nodes.len();
            let last = first + 100_000;
            for index in first..last {
                nodes.push(serde_json::json!({"children": [index + 1]}));
            }
            nodes.push(serde_json::json!({}));
            nodes[7]["children"] = serde_json::json!([first]);
        });
        let library = validate_v3(&bytes).expect("a deep tree is still a tree");
        assert_eq!(library.manifest.templates.len(), 7);
    }

    /// A channel aimed past the nodes, or at a path glTF does not have, is an
    /// error naming it, not a panic in the crate's accessors.
    #[test]
    fn a_channel_target_the_crate_would_unwrap_is_refused() {
        let pack = |node: u64, path: &str| {
            glb(&serde_json::json!({
                "nodes": [{"name": "a"}],
                "accessors": [{"min": [0.0], "max": [1.0]}],
                "animations": [{
                    "channels": [{"sampler": 0, "target": {"node": node, "path": path}}],
                    "samplers": [{"input": 0, "output": 0}],
                }],
            }))
        };
        for (bytes, field) in [
            (pack(1, "rotation"), "target.node"),
            (pack(0, "wobble"), "target.path"),
        ] {
            let error = read(&bytes).err().expect("refused");
            assert!(
                matches!(&error, AssetError::Json(reason) if reason.contains(field)),
                "{error}"
            );
        }
        assert!(read(&pack(0, "rotation")).is_ok());
    }

    /// A `POSITION` index past the accessors is an error naming its path,
    /// not a panic in the crate's validation.
    #[test]
    fn a_position_index_past_the_accessors_is_refused() {
        let (mut json, bin) = triangle_pack();
        json["meshes"][0]["primitives"][1]["attributes"]["POSITION"] = serde_json::json!(4);
        let error = read(&glb_with_bin(&json, &bin)).err().expect("refused");
        assert!(
            matches!(&error, AssetError::Json(reason)
                if reason.contains("meshes[0].primitives[1].attributes[\"POSITION\"]")),
            "{error}"
        );
    }

    /// A glTF binary with a JSON chunk and a binary chunk.
    fn glb_with_bin(json: &Value, bin: &[u8]) -> Vec<u8> {
        let mut json_bytes = serde_json::to_vec(&schema_complete(json)).expect("json");
        while !json_bytes.len().is_multiple_of(4) {
            json_bytes.push(b' ');
        }
        let mut bin = bin.to_vec();
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&((12 + 8 + json_bytes.len() + 8 + bin.len()) as u32).to_le_bytes());
        out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&json_bytes);
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
        out
    }

    /// Two triangles of one primitive (`u16` indices) and one of another
    /// (`u8` indices), under a parent node.
    fn triangle_pack() -> (Value, Vec<u8>) {
        let mut bin = Vec::new();
        for value in [
            0.0_f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0,
        ] {
            bin.extend_from_slice(&value.to_le_bytes());
        }
        for index in [0_u16, 1, 2, 2, 1, 3] {
            bin.extend_from_slice(&index.to_le_bytes());
        }
        for value in [0.0_f32, 0.0, 2.0, 1.0, 0.0, 2.0, 0.0, 1.0, 2.0] {
            bin.extend_from_slice(&value.to_le_bytes());
        }
        bin.extend_from_slice(&[0, 1, 2]);
        let json = serde_json::json!({
            "asset": {"version": "2.0"},
            "nodes": [
                {"name": "parent", "children": [1]},
                {"name": "grip", "mesh": 0},
            ],
            "meshes": [{"primitives": [
                {"attributes": {"POSITION": 0}, "indices": 1},
                {"attributes": {"POSITION": 2}, "indices": 3, "mode": 4},
            ]}],
            "bufferViews": [
                {"buffer": 0, "byteOffset": 0, "byteLength": 48},
                {"buffer": 0, "byteOffset": 48, "byteLength": 12},
                {"buffer": 0, "byteOffset": 60, "byteLength": 36},
                {"buffer": 0, "byteOffset": 96, "byteLength": 3},
            ],
            "accessors": [
                {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
                 "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 0.0]},
                {"bufferView": 1, "componentType": 5123, "count": 6, "type": "SCALAR"},
                {"bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC3",
                 "min": [0.0, 0.0, 2.0], "max": [1.0, 1.0, 2.0]},
                {"bufferView": 3, "componentType": 5121, "count": 3, "type": "SCALAR"},
            ],
            "buffers": [{"byteLength": 100}],
        });
        (json, bin)
    }

    #[test]
    fn a_node_reads_as_its_triangles() {
        let (json, bin) = triangle_pack();
        let mesh = node_triangles(&glb_with_bin(&json, &bin), "grip").expect("triangles");
        assert_eq!(mesh.positions.len(), 7);
        assert_eq!(mesh.positions[3], [1.0, 1.0, 0.0]);
        assert_eq!(mesh.positions[6], [0.0, 1.0, 2.0]);
        // The second primitive's indices follow the first's positions.
        assert_eq!(mesh.triangles, vec![[0, 1, 2], [2, 1, 3], [4, 5, 6]]);
    }

    #[test]
    fn a_node_the_reader_cannot_take_as_stored_is_refused() {
        let (json, bin) = triangle_pack();
        let refused = |stored_json: &Value, stored_bin: &[u8]| {
            node_triangles(&glb_with_bin(stored_json, stored_bin), "grip")
                .expect_err("refused")
                .to_string()
        };
        let mut moved = json.clone();
        moved["nodes"][0]["translation"] = serde_json::json!([0.0, 1.0, 0.0]);
        assert!(
            refused(&moved, &bin).contains("transform"),
            "{}",
            refused(&moved, &bin)
        );
        let mut matrix = json.clone();
        matrix["nodes"][1]["matrix"] =
            serde_json::json!([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
        assert!(refused(&matrix, &bin).contains("transform"));
        let mut strip = json.clone();
        strip["meshes"][0]["primitives"][1]["mode"] = serde_json::json!(5);
        assert!(refused(&strip, &bin).contains("not a triangle list"));
        let mut past = bin.clone();
        past[48] = 9;
        assert!(refused(&json, &past).contains("past the primitive's positions"));
        let mut short = json.clone();
        short["accessors"][0]["count"] = serde_json::json!(40);
        assert!(
            refused(&short, &bin).contains("accessor 0"),
            "{}",
            refused(&short, &bin)
        );
        // A parent chain that cycles is refused, not walked for ever.
        let mut cycle = json.clone();
        cycle["nodes"][1]["children"] = serde_json::json!([0]);
        let error = node_triangles(&glb_with_bin(&cycle, &bin), "grip").expect_err("cycle");
        assert!(
            matches!(&error, AssetError::Hierarchy(reason) if reason.contains("cycles")),
            "{error}"
        );
        // Only the embedded binary chunk is read: a view of another buffer,
        // or a buffer 0 that names a file, is refused before it is sliced.
        let mut other = json.clone();
        other["buffers"]
            .as_array_mut()
            .expect("buffers")
            .push(serde_json::json!({"byteLength": 100, "uri": "other.bin"}));
        other["bufferViews"][0]["buffer"] = serde_json::json!(1);
        assert!(
            refused(&other, &bin).contains("accessor 0 reads a buffer other than"),
            "{}",
            refused(&other, &bin)
        );
        let mut external = json.clone();
        external["buffers"][0]["uri"] = serde_json::json!("grip.bin");
        assert!(refused(&external, &bin).contains("other than the embedded"));
        // A view that names no buffer is refused by the glTF schema.
        let mut unnamed = json.clone();
        unnamed["bufferViews"][2]
            .as_object_mut()
            .expect("view")
            .remove("buffer");
        let unnamed_error =
            node_triangles(&glb_with_bin(&unnamed, &bin), "grip").expect_err("unnamed");
        assert!(
            matches!(&unnamed_error, AssetError::Json(reason)
                if reason.contains("missing field `buffer`")),
            "{unnamed_error}"
        );
        assert!(
            node_triangles(&glb_with_bin(&json, &bin), "handle")
                .expect_err("no such node")
                .to_string()
                .contains("no node has this name")
        );
    }
}
