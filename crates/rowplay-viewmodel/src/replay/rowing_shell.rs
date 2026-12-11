// SPDX-License-Identifier: GPL-3.0-or-later
//! The authored single scull and sculls (Blender Phase 2).
//!
//! `assets/replay/authored/rowing-shell.glb` replaces the vendored V3 pack's
//! rowing geometry in the scene, inside the V3 contract: the same three
//! rowing template roots and the blade leaf, under the same node names, the
//! same material roles and the same composite rules. [`validate_rowing_shell`]
//! is the build-time gate: every mesh node's name, role, template and slot
//! must equal the vendored pack's rowing entries, so the material walker, the
//! anchors and the frame bundle apply unchanged, and the pack must stay within
//! its triangle budget as drawn. A drift fails the build naming what moved.

use serde_json::Value;

use gltf::mesh::Mode;

use super::glb::{
    AssetError, Glb, MeshNodeRole, Node, V3Library, declared_roles, extra_str, is_identity, read,
    snapshot, template_error, template_of, validate_accessors,
};

/// The rowing template roots the authored pack carries.
pub const ROWING_TEMPLATES: [&str; 3] = [
    "equipment:row:boat-assembly",
    "equipment:row:oar-rig",
    "equipment:row:seat-carriage",
];

/// The rowing blade leaf slot.
pub const ROWING_BLADE_SLOT: &str = "equipment:row:blade";

/// Triangle budget for the shell and both oars as drawn: the boat and seat
/// once, the oar rig and blade once per side.
pub const ROWING_TRIANGLE_BUDGET: u64 = 60_000;

/// The validated authored rowing pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowingShell {
    /// Byte length of the container.
    pub byte_length: usize,
    /// Triangles per template root and for the blade leaf, sorted by slot.
    pub triangles: Vec<(String, u64)>,
    /// Triangles as drawn: boat and seat once, oar rig and blade twice.
    pub rendered_triangles: u64,
}

/// The hull's section law over the cockpit span, as `shell.py`
/// (`hull_sections`) writes it into the hull node's extras
/// (`replayHullSections`): what the water's opening (`rowing-water.frag`)
/// and `cargo xtask hero-fit` need to know of the hull's shape without its
/// mesh. Along the cockpit the sheer and the keel are flat, so every
/// section is one closed form of the shell's `_section`: the half-beam at
/// the sheer is [`Self::beam`]; under the water the section is a
/// superellipse of exponent `fullness`, `beam × waterline_share` wide at the
/// waterline and `draft` deep; over it the topsides flare as
/// `height ^ flare` to the sheer, `topside` above the water. An inset
/// narrows the section and raises its bottom by the same: the hull is solid
/// from its outer skin to the cockpit's inner skin, `skin` inside it.
///
/// `validate_rowing_shell` refuses a shell without the law, and the tests
/// hold it to the drawn hull.
#[derive(Debug, Clone, PartialEq)]
pub struct HullSections {
    /// The cockpit's end walls along the hull (m, z toward the stern).
    pub span: [f64; 2],
    /// The half-beam at the sheer: a polynomial, lowest power first, in the
    /// normalised station `u = (2 z − span₀ − span₁) / (span₁ − span₀)`.
    pub beam: [f64; 6],
    /// The design waterline's half-width as a share of the half-beam.
    pub waterline_share: f64,
    /// The keel's depth under the water (m).
    pub draft: f64,
    /// The bottom's superellipse exponent (2 a half-ellipse, under 1 hollow).
    pub fullness: f64,
    /// The sheer's height over the water (m).
    pub topside: f64,
    /// The topsides' flare exponent.
    pub flare: f64,
    /// The hull's skin (m): the cockpit's inner skin lies this far inside
    /// the outer.
    pub skin: f64,
}

impl HullSections {
    /// The hull node's extras key.
    pub const KEY: &'static str = "replayHullSections";
    /// The hull's node.
    pub const HULL: &'static str = "equipment:row:boat-assembly:hull";

    /// Reads the law from the shell's bytes.
    pub fn read(bytes: &[u8]) -> Result<Self, AssetError> {
        let glb = read(bytes)?;
        let nodes = glb.nodes()?;
        let hull = nodes
            .iter()
            .find(|node| node.name == Self::HULL)
            .ok_or_else(|| AssetError::Hierarchy(format!("the shell has no {}", Self::HULL)))?;
        Self::parse(hull)
    }

    fn parse(hull: &Node) -> Result<Self, AssetError> {
        let bad = |reason: String| AssetError::Geometry {
            node: Self::HULL.to_owned(),
            reason: format!("{}: {reason}", Self::KEY),
        };
        let fields = hull
            .extras
            .get(Self::KEY)
            .and_then(Value::as_object)
            .ok_or_else(|| bad("missing".to_owned()))?;
        let number = |key: &str| {
            fields
                .get(key)
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite())
                .ok_or_else(|| bad(format!("{key} is not a finite number")))
        };
        let list = |key: &str, count: usize| -> Result<Vec<f64>, AssetError> {
            let values: Vec<f64> = fields
                .get(key)
                .and_then(Value::as_array)
                .ok_or_else(|| bad(format!("{key} is not a list")))?
                .iter()
                .map(|v| v.as_f64().filter(|v| v.is_finite()))
                .collect::<Option<_>>()
                .ok_or_else(|| bad(format!("{key} holds a value that is not a finite number")))?;
            if values.len() != count {
                return Err(bad(format!(
                    "{key} has {} values, not {count}",
                    values.len()
                )));
            }
            Ok(values)
        };
        let span = list("span", 2)?;
        let beam = list("beam", 6)?;
        let law = Self {
            span: [span[0], span[1]],
            beam: beam.try_into().expect("six coefficients"),
            waterline_share: number("waterlineShare")?,
            draft: number("draft")?,
            fullness: number("fullness")?,
            topside: number("topside")?,
            flare: number("flare")?,
            skin: number("skin")?,
        };
        let sane = law.span[0] < law.span[1]
            && law.draft > 0.0
            && law.topside > 0.0
            && law.fullness > 0.0
            && law.flare > 0.0
            && law.waterline_share > 0.0
            && law.waterline_share <= 1.0
            && law.skin >= 0.0
            && law.skin < law.draft;
        if !sane {
            return Err(bad(format!("{law:?} is not a hull")));
        }
        Ok(law)
    }

    /// Whether station `z` lies in the cockpit span.
    #[must_use]
    pub fn spans(&self, z: f64) -> bool {
        (self.span[0]..=self.span[1]).contains(&z)
    }

    /// The half-beam at the sheer at station `z` (m).
    #[must_use]
    pub fn beam(&self, z: f64) -> f64 {
        let u = (2.0 * z - self.span[0] - self.span[1]) / (self.span[1] - self.span[0]);
        self.beam.iter().rev().fold(0.0, |sum, c| sum * u + c)
    }

    /// The hull's half-width at station `z` and height `y` over the water,
    /// `inset` inside its outer skin (m): 0 at and under the inset bottom,
    /// the sheer's width above the sheer.
    #[must_use]
    pub fn half_width(&self, z: f64, y: f64, inset: f64) -> f64 {
        let beam = self.beam(z);
        let share = self.waterline_share;
        if y <= 0.0 {
            let depth = self.draft - inset;
            if depth <= 0.0 || -y >= depth {
                return 0.0;
            }
            return (beam * share - inset).max(0.0)
                * (1.0 - (-y / depth).powf(self.fullness))
                    .max(0.0)
                    .powf(1.0 / self.fullness);
        }
        let t = (y / self.topside).min(1.0);
        (beam * (share + (1.0 - share) * t.powf(self.flare)) - inset).max(0.0)
    }
}

fn is_rowing(role: &MeshNodeRole) -> bool {
    role.template
        .as_deref()
        .is_some_and(|template| ROWING_TEMPLATES.contains(&template))
        || role.slot.as_deref() == Some(ROWING_BLADE_SLOT)
}

/// An accessor's count is the file's word, so every sum of counts is checked.
const TOO_MANY: &str = "more triangles than can be counted";

/// Triangles in one mesh (every primitive must be a triangle list).
pub(crate) fn mesh_triangles(glb: &Glb, mesh: usize, owner: &str) -> Result<u64, AssetError> {
    let geometry = |reason: String| AssetError::Geometry {
        node: owner.to_owned(),
        reason,
    };
    let mesh = glb
        .mesh(mesh)
        .ok_or_else(|| geometry("mesh has no primitives".to_owned()))?;
    let mut total = 0;
    for primitive in mesh.primitives() {
        if primitive.mode() != Mode::Triangles {
            return Err(geometry("primitive is not a triangle list".to_owned()));
        }
        let count = primitive
            .indices()
            .or_else(|| primitive.get(&gltf::Semantic::Positions))
            .ok_or_else(|| geometry("primitive has no indices or positions".to_owned()))?
            .count() as u64;
        if !count.is_multiple_of(3) {
            return Err(geometry(format!("{count} indices is not whole triangles")));
        }
        total = u64::checked_add(total, count / 3).ok_or_else(|| geometry(TOO_MANY.to_owned()))?;
    }
    Ok(total)
}

/// Validates the authored rowing pack against the vendored V3 library's
/// rowing entries and the triangle budget.
///
/// # Errors
/// Any contract violation, naming the template, slot or node involved.
pub fn validate_rowing_shell(bytes: &[u8], base: &V3Library) -> Result<RowingShell, AssetError> {
    let glb = read(bytes)?;
    let nodes = glb.nodes()?;
    validate_accessors(&glb, &nodes)?;

    let mut roots = Vec::new();
    for node in &nodes {
        if extra_str(node, "replayAssetKind") != Some("composite") {
            continue;
        }
        let template = template_of(node).unwrap_or_default();
        if !ROWING_TEMPLATES.contains(&template) {
            return Err(AssetError::Hierarchy(format!(
                "the rowing shell carries a non-rowing composite {} ({template})",
                node.description()
            )));
        }
        if roots
            .iter()
            .any(|&root: &usize| template_of(&nodes[root]) == Some(template))
        {
            return Err(AssetError::Hierarchy(format!(
                "duplicate rowing template {template}"
            )));
        }
        let mut parent = node.parent;
        while let Some(index) = parent {
            if extra_str(&nodes[index], "replayAssetKind") == Some("composite") {
                return Err(AssetError::Hierarchy(format!(
                    "rowing templates cannot be nested: {template}"
                )));
            }
            parent = nodes[index].parent;
        }
        roots.push(node.index);
    }

    let mut mesh_roles = Vec::new();
    let mut triangles = Vec::new();
    for template in ROWING_TEMPLATES {
        let Some(&root) = roots
            .iter()
            .find(|&&root| template_of(&nodes[root]) == Some(template))
        else {
            return Err(AssetError::Hierarchy(format!(
                "the rowing shell is missing {template}"
            )));
        };
        let node = &nodes[root];
        if node
            .extras
            .get("replayAssetVersion")
            .and_then(Value::as_u64)
            != Some(3)
        {
            return Err(template_error(template, "has an invalid version"));
        }
        if !is_identity(node) {
            return Err(template_error(
                template,
                "root must have identity transforms",
            ));
        }
        let declared = declared_roles(node, template)?;
        let part_count = node
            .extras
            .get("replayAssetPartCount")
            .and_then(Value::as_u64)
            .ok_or_else(|| template_error(template, "has an invalid part count"))?;
        let mut roles = Vec::new();
        let before = mesh_roles.len();
        let meshes = u64::from(snapshot(
            &nodes,
            root,
            template,
            &mut roles,
            &mut mesh_roles,
        )?);
        if meshes != part_count {
            return Err(template_error(
                template,
                format!("part count {part_count} does not match meshes ({meshes})"),
            ));
        }
        roles.sort();
        roles.dedup();
        if roles != declared {
            return Err(template_error(
                template,
                "material roles do not match meshes",
            ));
        }
        let mut total = 0;
        for role in &mesh_roles[before..] {
            let mesh_node = nodes
                .iter()
                .find(|candidate| candidate.name == role.name)
                .expect("snapshot names come from the node list");
            let part = mesh_triangles(&glb, mesh_node.mesh.expect("a mesh part"), &role.name)?;
            total = u64::checked_add(total, part).ok_or_else(|| AssetError::Geometry {
                node: role.name.clone(),
                reason: TOO_MANY.to_owned(),
            })?;
        }
        triangles.push((template.to_owned(), total));
    }

    let leaves: Vec<_> = nodes
        .iter()
        .filter(|node| node.mesh.is_some() && extra_str(node, "replayAssetSlot").is_some())
        .collect();
    let blade = match leaves.as_slice() {
        [leaf] if extra_str(leaf, "replayAssetSlot") == Some(ROWING_BLADE_SLOT) => *leaf,
        _ => {
            return Err(AssetError::Leaf {
                slot: ROWING_BLADE_SLOT.to_owned(),
                reason: format!(
                    "the rowing shell must carry exactly this leaf, found {}",
                    leaves.len()
                ),
            });
        }
    };
    let blade_role = extra_str(blade, "replayMaterialRole").unwrap_or_default();
    mesh_roles.push(MeshNodeRole {
        name: blade.name.clone(),
        role: blade_role.to_owned(),
        template: None,
        slot: Some(ROWING_BLADE_SLOT.to_owned()),
    });
    let blade_triangles = mesh_triangles(&glb, blade.mesh.expect("leaf mesh"), &blade.name)?;
    triangles.push((ROWING_BLADE_SLOT.to_owned(), blade_triangles));

    let stray = nodes
        .iter()
        .find(|node| node.mesh.is_some() && !mesh_roles.iter().any(|role| role.name == node.name));
    if let Some(node) = stray {
        return Err(AssetError::Hierarchy(format!(
            "mesh {} belongs to no rowing template or slot",
            node.description()
        )));
    }

    // The contract the scene maps materials and anchors onto: exactly the
    // vendored pack's rowing names, roles, templates and slots.
    let mut expected: Vec<_> = base
        .mesh_roles
        .iter()
        .filter(|role| is_rowing(role))
        .collect();
    let mut actual: Vec<_> = mesh_roles.iter().collect();
    expected.sort_by(|a, b| a.name.cmp(&b.name));
    actual.sort_by(|a, b| a.name.cmp(&b.name));
    if expected != actual {
        let missing: Vec<_> = expected
            .iter()
            .filter(|role| !actual.contains(role))
            .map(|role| format!("{} ({})", role.name, role.role))
            .collect();
        let extra: Vec<_> = actual
            .iter()
            .filter(|role| !expected.contains(role))
            .map(|role| format!("{} ({})", role.name, role.role))
            .collect();
        return Err(AssetError::Hierarchy(format!(
            "the rowing shell's names and roles drift from the V3 pack: missing [{}], unexpected [{}]",
            missing.join(", "),
            extra.join(", ")
        )));
    }

    triangles.sort();
    let count = |slot: &str| {
        triangles
            .iter()
            .find(|(name, _)| name == slot)
            .map_or(0, |(_, count)| *count)
    };
    let rendered = count("equipment:row:oar-rig")
        .checked_add(count(ROWING_BLADE_SLOT))
        .and_then(|oar| oar.checked_mul(2))
        .and_then(|oars| oars.checked_add(count("equipment:row:boat-assembly")))
        .and_then(|sum| sum.checked_add(count("equipment:row:seat-carriage")))
        .ok_or_else(|| AssetError::Geometry {
            node: "rowing shell".to_owned(),
            reason: TOO_MANY.to_owned(),
        })?;
    if rendered > ROWING_TRIANGLE_BUDGET {
        return Err(AssetError::Geometry {
            node: "rowing shell".to_owned(),
            reason: format!(
                "{rendered} triangles as drawn exceeds the {ROWING_TRIANGLE_BUDGET} budget"
            ),
        });
    }
    // The hull carries its section law for the water's opening and hero-fit.
    let hull = nodes
        .iter()
        .find(|node| node.name == HullSections::HULL)
        .ok_or_else(|| AssetError::Hierarchy(format!("the shell has no {}", HullSections::HULL)))?;
    HullSections::parse(hull)?;
    Ok(RowingShell {
        byte_length: bytes.len(),
        triangles,
        rendered_triangles: rendered,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::anchors::OARLOCK_PIVOT;
    use crate::replay::glb::validate_v3;
    use crate::replay::pose::geometry::{ROW_GRIP_DROP, ROW_INBOARD_CONTACT};
    use rowplay_core::replay::row_equipment::{
        HULL_LENGTH, HULL_STERN, SCULL_GRIP_ANCHOR_FROM_END, SCULL_GRIP_LENGTH, SCULL_GRIP_RADIUS,
        SEAT_DATUM, SEAT_TOP,
    };
    use serde_json::json;
    use std::path::PathBuf;

    fn assets() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("replay")
    }

    fn base() -> V3Library {
        validate_v3(&std::fs::read(assets().join("rowplay-rigs-v3.glb")).expect("V3 pack"))
            .expect("V3 pack validates")
    }

    fn shell_bytes() -> Vec<u8> {
        std::fs::read(assets().join("authored").join("rowing-shell.glb")).expect("rowing shell")
    }

    fn glb(json: &Value) -> Vec<u8> {
        let mut body =
            serde_json::to_vec(&crate::replay::glb::schema_complete(json)).expect("json");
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

    /// A synthetic pack with the V3 pack's own rowing names and roles.
    fn synthetic(base: &V3Library, triangles: u64) -> Value {
        let mut nodes = Vec::new();
        for template in ROWING_TEMPLATES {
            let parts: Vec<_> = base
                .mesh_roles
                .iter()
                .filter(|role| role.template.as_deref() == Some(template))
                .collect();
            let first = nodes.len() + 1;
            let mut roles: Vec<_> = parts.iter().map(|p| p.role.clone()).collect();
            roles.sort();
            roles.dedup();
            nodes.push(json!({
                "name": template,
                "children": (first..first + parts.len()).collect::<Vec<_>>(),
                "extras": {"replayAssetKind": "composite", "replayAssetTemplateSlot": template,
                           "replayAssetVersion": 3, "replayAssetPartCount": parts.len(),
                           "replayMaterialRoles": roles},
            }));
            for part in parts {
                let mut extras = json!({
                    "replayAssetTemplateSlot": template, "replayMaterialRole": part.role});
                if part.name == HullSections::HULL {
                    // The section law the hull carries (any sane one).
                    extras[HullSections::KEY] = json!({
                        "span": [-0.86, 0.99], "beam": [0.173, 0.0, 0.0, 0.0, 0.0, 0.0],
                        "waterlineShare": 0.8, "draft": 0.147, "fullness": 0.92,
                        "topside": 0.0755, "flare": 1.6, "skin": 0.007});
                }
                nodes.push(json!({"name": part.name, "mesh": 0, "extras": extras}));
            }
        }
        nodes.push(json!({"name": ROWING_BLADE_SLOT, "mesh": 0, "extras": {
            "replayAssetSlot": ROWING_BLADE_SLOT, "replayAssetKind": "leaf",
            "replayMaterialRole": "equipment-painted"}}));
        json!({
            "nodes": nodes,
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
            "accessors": [{"count": 3, "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 1.0]},
                          {"count": triangles * 3}],
        })
    }

    #[test]
    fn a_pack_with_the_v3_rowing_names_and_roles_validates() {
        let base = base();
        let shell = validate_rowing_shell(&glb(&synthetic(&base, 1)), &base).expect("valid");
        // 18 boat and seat parts once, 5 oar parts and the blade twice.
        assert_eq!(shell.rendered_triangles, 18 + 2 * 6);
    }

    #[test]
    fn drift_from_the_v3_contract_fails_naming_it() {
        let base = base();
        let rename = |json: &mut Value| {
            json["nodes"][1]["name"] = json!("equipment:row:boat-assembly:canvas");
        };
        let recolour = |json: &mut Value| {
            json["nodes"][1]["extras"]["replayMaterialRole"] = json!("equipment-light");
        };
        let no_blade = |json: &mut Value| {
            json["nodes"].as_array_mut().expect("nodes").pop();
        };
        let ski = |json: &mut Value| {
            json["nodes"][0]["extras"]["replayAssetTemplateSlot"] =
                json!("equipment:ski:ski-assembly");
        };
        let moved = |json: &mut Value| {
            json["nodes"][0]["translation"] = json!([0.0, 0.1, 0.0]);
        };
        for (label, mutate, needle) in [
            (
                "renamed part",
                &rename as &dyn Fn(&mut Value),
                "drift from the V3 pack",
            ),
            ("changed role", &recolour, "drift from the V3 pack"),
            ("missing blade", &no_blade, "equipment:row:blade"),
            ("foreign template", &ski, "non-rowing composite"),
            ("moved root", &moved, "identity transforms"),
        ] {
            let mut json = synthetic(&base, 1);
            mutate(&mut json);
            let error = validate_rowing_shell(&glb(&json), &base).expect_err(label);
            assert!(error.to_string().contains(needle), "{label}: {error}");
        }
        let error =
            validate_rowing_shell(&glb(&synthetic(&base, 2001)), &base).expect_err("over budget");
        assert!(
            error.to_string().contains("exceeds the 60000 budget"),
            "{error}"
        );
    }

    /// Index counts of 2⁶⁴ − 1 are refused where they would overflow a mesh's
    /// sum, and where two oars' would overflow the total as drawn.
    #[test]
    fn triangle_counts_past_the_integer_are_refused() {
        let base = base();
        let refused = |json: &Value| {
            let error = validate_rowing_shell(&glb(json), &base).expect_err("refused");
            assert!(error.to_string().contains(TOO_MANY), "{error}");
        };
        let huge = json!({"count": u64::MAX, "bufferView": 0});
        // Four primitives of one mesh: 4 × (2⁶⁴ − 1) / 3 is past 2⁶⁴.
        let mut mesh = synthetic(&base, 1);
        mesh["accessors"][1] = huge.clone();
        let primitive = mesh["meshes"][0]["primitives"][0].clone();
        mesh["meshes"][0]["primitives"] = json!(vec![primitive; 4]);
        refused(&mesh);
        // One oar part and the blade, each (2⁶⁴ − 1) / 3: each sums, and two
        // of each oar do not.
        let mut drawn = synthetic(&base, 1);
        drawn["accessors"]
            .as_array_mut()
            .expect("accessors")
            .push(huge);
        let mut big = drawn["meshes"][0].clone();
        big["primitives"][0]["indices"] = json!(2);
        drawn["meshes"].as_array_mut().expect("meshes").push(big);
        let nodes = drawn["nodes"].as_array_mut().expect("nodes");
        let oar = nodes
            .iter()
            .position(|node| {
                node["extras"]["replayAssetTemplateSlot"] == "equipment:row:oar-rig"
                    && node.get("mesh").is_some()
            })
            .expect("an oar part");
        nodes[oar]["mesh"] = json!(1);
        nodes.last_mut().expect("the blade")["mesh"] = json!(1);
        refused(&drawn);
    }

    #[test]
    fn the_authored_shell_honours_the_v3_rowing_contract_and_budget() {
        let shell = validate_rowing_shell(&shell_bytes(), &base()).expect("authored shell");
        assert!(shell.rendered_triangles <= ROWING_TRIANGLE_BUDGET);
        assert_eq!(shell.triangles.len(), 4);
    }

    /// POSITION values of one named mesh node (the pipeline's canonical
    /// layout: one embedded buffer, tightly packed float views).
    fn positions(name: &str) -> Vec<[f64; 3]> {
        let bytes = shell_bytes();
        let glb = crate::replay::glb::read(&bytes).expect("container");
        let mesh = glb
            .document
            .nodes()
            .find(|node| node.name() == Some(name))
            .and_then(|node| node.mesh())
            .unwrap_or_else(|| panic!("{name}"));
        let mut out = Vec::new();
        for primitive in mesh.primitives() {
            let accessor = primitive.get(&gltf::Semantic::Positions).expect("pos");
            let values = crate::replay::glb::dense(&glb, &accessor)
                .expect("dense")
                .floats()
                .expect("f32");
            out.extend(
                values
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|xyz| xyz.map(f64::from)),
            );
        }
        out
    }

    /// Each drawn pin stands on its animated pivot (`OARLOCK_PIVOT`):
    /// centred on it across and along, and running from 0.122 under it to
    /// 0.038 over it (`shell.py` `PIN_BASE_Y`, `PIN_TOP_Y`), so the pin's
    /// height follows Rust's pivot wherever the rig puts it.
    #[test]
    fn the_oarlock_pins_stand_on_the_animated_pivots() {
        let pins = positions("equipment:row:boat-assembly:oarlocks");
        for side in [1.0, -1.0] {
            let mine: Vec<_> = pins.iter().filter(|p| p[0] * side > 0.0).collect();
            let range = |k: usize| {
                let lo = mine.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
                let hi = mine.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max);
                (lo, hi)
            };
            let span = |k: usize| {
                let (lo, hi) = range(k);
                (lo + hi) / 2.0
            };
            assert!(
                (span(0) - side * f64::from(OARLOCK_PIVOT[0])).abs() < 1e-4,
                "x {}",
                span(0)
            );
            assert!(
                (span(2) - f64::from(OARLOCK_PIVOT[2])).abs() < 1e-4,
                "z {}",
                span(2)
            );
            let (base, top) = range(1);
            let pivot = f64::from(OARLOCK_PIVOT[1]);
            assert!(
                (pivot - base - 0.122).abs() < 1e-4 && (top - pivot - 0.038).abs() < 1e-4,
                "pin {base}..{top} about the pivot {pivot}"
            );
        }
    }

    #[test]
    fn the_grip_is_where_the_hands_close() {
        // Hand contact 0.828 inboard, 0.04 from the thumb end, on a 0.32 m grip.
        let start = -(ROW_INBOARD_CONTACT + SCULL_GRIP_ANCHOR_FROM_END);
        let end = start + SCULL_GRIP_LENGTH;
        let grip = positions("equipment:row:oar-rig:grip");
        let lo = grip.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let hi = grip.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        assert!(
            (lo - start).abs() < 1e-4 && (hi - end).abs() < 1e-4,
            "grip {lo}..{hi}"
        );
        let radius = grip
            .iter()
            .map(|p| (p[1] - ROW_GRIP_DROP).hypot(p[2]))
            .fold(0.0, f64::max);
        assert!(
            (SCULL_GRIP_RADIUS..=SCULL_GRIP_RADIUS + 0.0006).contains(&radius),
            "grip radius {radius}"
        );
    }

    /// The rig as the GLB draws it sits inside the real single-scull bounds
    /// (owner decision 2026-12-08; `docs/blender-phase6-references.md`,
    /// "Rig bounds"), measured from the authored parts rather than the
    /// constants: the span between the pins' centres, the gate height from
    /// the seat pad's top (on the carriage's anchor) to the sleeve's bottom
    /// (on the pivot), the inboard from the handle cap's end to the collar's
    /// blade side, the oar from the cap's end to the blade's tip (on the
    /// blade leaf's origin) and the overlap `2 · inboard − span`. The cockpit
    /// too ("Cockpit bounds"): the seat's top above the heel cups' floor and
    /// above the water (y = 0), the swivel's sill above the water, and the
    /// freeboard at the cockpit, judged from the abeam references (no
    /// published bound).
    #[test]
    fn the_rig_the_shell_draws_follows_real_single_sculls() {
        use crate::replay::anchors::ROW_SEAT_CARRIAGE;
        use crate::replay::equipment::BLADE_OFFSET;
        let extent = |name: &str, k: usize| {
            let points = positions(name);
            let lo = points.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
            let hi = points
                .iter()
                .map(|p| p[k])
                .fold(f64::NEG_INFINITY, f64::max);
            (lo, hi)
        };
        let pins = positions("equipment:row:boat-assembly:oarlocks");
        let centre = |side: f64| {
            let mine: Vec<f64> = pins
                .iter()
                .filter(|p| p[0] * side > 0.0)
                .map(|p| p[0])
                .collect();
            (mine.iter().copied().fold(f64::INFINITY, f64::min)
                + mine.iter().copied().fold(f64::NEG_INFINITY, f64::max))
                / 2.0
        };
        let span = centre(1.0) - centre(-1.0);
        let pad = positions("equipment:row:seat-carriage:seat-pad");
        let crest =
            ROW_SEAT_CARRIAGE[1] + pad.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
        // The sitting surface: the pad's flat top under the sitting bones,
        // ahead of the seat's origin and outside the relief channel (|x| over
        // 0.028), 10 mm under the crest behind them (row_equipment::SEAT_DATUM).
        let datum = ROW_SEAT_CARRIAGE[1]
            + pad
                .iter()
                .filter(|p| p[2] >= 0.0 && p[0].abs() >= 0.028)
                .map(|p| p[1])
                .fold(f64::NEG_INFINITY, f64::max);
        let sill = f64::from(OARLOCK_PIVOT[1]) + extent("equipment:row:oar-rig:blade-sleeve", 1).0;
        let gate = sill - datum;
        let handle_end = extent("equipment:row:oar-rig:handle-cap", 0).0;
        let inboard = extent("equipment:row:oar-rig:collar", 0).1 - handle_end;
        let length = BLADE_OFFSET[0] + extent("equipment:row:blade", 0).1 - handle_end;
        let overlap = 2.0 * inboard - span;
        // The heel cups' lowest vertex: their base is sunk 1.2 mm into the
        // floor the heels rest on (`shell.py` `heel_cups`), which lies 0.155
        // under the crest (row_equipment::SEAT_ABOVE_HEELS).
        let floor = extent("equipment:row:boat-assembly:heel-cups", 1).0;
        let heels = datum - floor;
        let freeboard = extent("equipment:row:boat-assembly:hull", 1).1;
        let report = format!(
            "span {span:.4} gate {gate:.4} inboard {inboard:.4} length {length:.4} \
             overlap {overlap:.4} sitting surface over heels {heels:.4} (crest {:.4}) \
             sitting surface {datum:.4} crest {crest:.4} sill {sill:.4} freeboard {freeboard:.4}",
            crest - floor
        );
        assert!((1.59..=1.60 + 1e-4).contains(&span), "{report}");
        assert!((0.16..=0.18).contains(&gate), "{report}");
        assert!((gate - 0.17).abs() < 1e-4, "{report}");
        assert!((0.88 - 1e-4..=0.90).contains(&inboard), "{report}");
        assert!((2.88..=2.90).contains(&length), "{report}");
        assert!((0.12..=0.20).contains(&overlap), "{report}");
        // The sitting surface stands 0.145 over the heel cups' floor and
        // 0.146 over the cups' lowest vertex, under the sculling ergonomics'
        // 0.15–0.18 (the crest 0.155 and 0.156): a recorded mismatch, the
        // floor already at the hull's inner skin (row_equipment::
        // SEAT_ABOVE_HEELS).
        assert!((heels - 0.1462).abs() < 1e-4, "{report}");
        assert!((crest - floor - 0.1562).abs() < 1e-4, "{report}");
        // Where the hull floats (row_equipment::SEAT_TOP, SEAT_DATUM); the
        // sitting surface is over Intermediate Rigging's 5 cm above the water
        // and the sill over its 22 cm: recorded mismatches, tracked in #259.
        assert!((crest - SEAT_TOP).abs() < 1e-4, "{report}");
        assert!((datum - SEAT_DATUM).abs() < 1e-4, "{report}");
        assert!((sill - 0.2755).abs() < 1e-4, "{report}");
        // The hull's top: the sheer's crest toward the bow, where it eases
        // from the cockpit's 0.0755 (where the hull floats) to Phase 2's
        // ends. It follows from the float and is not fitted.
        assert!((freeboard - 0.0828).abs() < 1e-3, "{report}");
    }

    /// The law the hull carries (`HullSections`): Falcon's half-beam
    /// 0.173 and waterline 0.2755 at the cockpit's widest, the 7 mm skin,
    /// and the cockpit span the water opens over.
    #[test]
    fn the_hull_carries_its_section_law() {
        let law = HullSections::read(&shell_bytes()).expect("the law");
        assert_eq!(law.span, [-0.86, 0.99]);
        assert!((law.beam(0.3) - 0.173).abs() < 1e-4, "{}", law.beam(0.3));
        assert!(
            (2.0 * law.half_width(0.3, 0.0, 0.0) - 0.2755).abs() < 2e-4,
            "{}",
            2.0 * law.half_width(0.3, 0.0, 0.0)
        );
        assert!((law.skin - 0.007).abs() < 1e-12);
        assert!((law.draft - 0.147).abs() < 1e-3 && (law.topside - 0.0755).abs() < 1e-3);
        // Inset: narrower by the inset, the bottom raised by it.
        assert!(
            (law.half_width(0.3, 0.0, 0.007) - (law.half_width(0.3, 0.0, 0.0) - 0.007)).abs()
                < 1e-12
        );
        assert_eq!(law.half_width(0.3, -(law.draft - 0.007), 0.007), 0.0);
        assert!(law.half_width(0.3, -(law.draft - 0.007) + 1e-3, 0.0) > 0.0);
        // Above the sheer the width stays the sheer's.
        assert_eq!(
            law.half_width(0.3, 0.2, 0.0),
            law.half_width(0.3, law.topside, 0.0)
        );
        // A hull without the law is refused, by name.
        let bare = json!({
            "asset": {"version": "2.0"},
            "scene": 0,
            "scenes": [{"nodes": [0]}],
            "nodes": [{"name": HullSections::HULL}],
        });
        let missing = HullSections::read(&glb(&bare))
            .expect_err("refused")
            .to_string();
        assert!(missing.contains("replayHullSections: missing"), "{missing}");
        let mut lawless = bare.clone();
        lawless["nodes"][0]["extras"] = json!({HullSections::KEY: {"span": [0.0, 1.0], "beam": [0.1, 0.0, 0.0, 0.0, 0.0, 0.0], "waterlineShare": 0.8, "draft": -0.1, "fullness": 1.0, "topside": 0.1, "flare": 1.0, "skin": 0.007}});
        let insane = HullSections::read(&glb(&lawless))
            .expect_err("refused")
            .to_string();
        assert!(insane.contains("is not a hull"), "{insane}");
    }

    /// The hull the GLB draws, measured at stations along the cockpit and at
    /// heights the bob and roll reach (±45 mm; the bob is ±19.4 mm, the roll
    /// adds about 14 mm at the gunwales), is the law's hull within 0.5 mm,
    /// and within 0.25 mm at the waterline. The mesh's own chords (131
    /// stations, 23 points a half-section) are the difference. A law 1 mm
    /// off the drawn beam fails it.
    #[test]
    fn the_section_law_is_the_drawn_hull() {
        let law = HullSections::read(&shell_bytes()).expect("the law");
        let hull = positions(HullSections::HULL);
        // The starboard half of each station, its points sorted by height.
        let mut stations: Vec<(f64, Vec<(f64, f64)>)> = Vec::new();
        let mut sorted: Vec<[f64; 3]> = hull.iter().filter(|p| p[0] >= -1e-9).copied().collect();
        sorted.sort_by(|a, b| a[2].total_cmp(&b[2]));
        for p in sorted {
            match stations.last_mut() {
                Some((z, half)) if (p[2] - *z).abs() < 5e-4 => half.push((p[1], p[0])),
                _ => stations.push((p[2], vec![(p[1], p[0])])),
            }
        }
        for (_, half) in &mut stations {
            half.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        let drawn_at_station = |half: &[(f64, f64)], y: f64| -> f64 {
            let pair = half
                .windows(2)
                .find(|w| (w[0].0..=w[1].0).contains(&y))
                .expect("the height lies on the section");
            let t = (y - pair[0].0) / (pair[1].0 - pair[0].0).max(1e-12);
            pair[0].1 + (pair[1].1 - pair[0].1) * t
        };
        let drawn = |z: f64, y: f64| -> f64 {
            let i = stations.partition_point(|(station, _)| *station < z);
            let (a, b) = (&stations[i - 1], &stations[i]);
            let t = (z - a.0) / (b.0 - a.0);
            let (wa, wb) = (drawn_at_station(&a.1, y), drawn_at_station(&b.1, y));
            wa + (wb - wa) * t
        };
        let check = |candidate: &HullSections| -> (f64, f64) {
            let mut worst = (0.0_f64, 0.0_f64);
            for i in 0..=36 {
                let z = -0.85 + f64::from(i) * 0.05;
                for j in 0..=18 {
                    let y = -0.045 + f64::from(j) * 0.005;
                    let error = (candidate.half_width(z, y, 0.0) - drawn(z, y)).abs();
                    worst.0 = worst.0.max(error);
                    if j == 9 {
                        worst.1 = worst.1.max(error);
                    }
                }
            }
            worst
        };
        let (worst, at_waterline) = check(&law);
        assert!(worst < 5e-4, "law off the drawn hull by {worst}");
        assert!(
            at_waterline < 2.5e-4,
            "law off the drawn waterline by {at_waterline}"
        );
        let mut drifted = law.clone();
        drifted.beam[0] += 1e-3;
        assert!(check(&drifted).0 > 5e-4, "a 1 mm drift must fail");
    }

    /// The cockpit tub's walls lie `skin` inside the hull's outer skin, as the
    /// law says: every tub vertex near the hull is on the law's inset section
    /// within 0.3 mm, over the cockpit span above the floor.
    #[test]
    fn the_cockpit_tub_lies_the_skin_inside_the_hull() {
        let law = HullSections::read(&shell_bytes()).expect("the law");
        let walls: Vec<[f64; 3]> = positions("equipment:row:boat-assembly:cockpit-tub")
            .into_iter()
            .filter(|p| {
                (law.span[0] + 0.01..=law.span[1] - 0.01).contains(&p[2])
                    && p[1] > -0.03
                    && p[1] < law.topside - 1e-3
                    && law.half_width(p[2], p[1], 0.0) - p[0].abs() < 0.02
            })
            .collect();
        assert!(walls.len() > 100, "{} wall vertices", walls.len());
        let worst = walls
            .iter()
            .map(|p| (law.half_width(p[2], p[1], law.skin) - p[0].abs()).abs())
            .fold(0.0, f64::max);
        assert!(
            worst < 3e-4,
            "the tub's walls are off the inner skin by {worst}"
        );
    }

    /// Falcon's 7.8 m (`row_equipment::HULL_LENGTH`), centred on the rig's
    /// origin, so the stern is `HULL_STERN` astern of it: the wake starts
    /// there (Blender Phase 7).
    #[test]
    fn the_hull_is_the_7_8_m_shell() {
        let hull = positions("equipment:row:boat-assembly:hull");
        let lo = hull.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        let hi = hull.iter().map(|p| p[2]).fold(f64::NEG_INFINITY, f64::max);
        assert!(
            (hi - lo - HULL_LENGTH).abs() < 0.002,
            "hull length {}",
            hi - lo
        );
        assert!(
            (hi - HULL_STERN).abs() < 0.002 && (lo + HULL_STERN).abs() < 0.002,
            "hull from {lo} to {hi}, not centred on the rig's origin"
        );
    }

    /// The hull floats where its volume carries its load (`shell.py`,
    /// "Hull"); its ends keep Phase 2's sheer and stems on that water. Its
    /// tips and deck ends must clear the water at the rower's largest bob (`shell.py` `BOB`, 0.0194, measured over the
    /// replay's motion). Each tip is the single apex vertex at the hull's
    /// end, lower than the ring just inboard of it: 0.027 (bow, toward −z)
    /// and 0.023 (stern), 7.6 and 3.6 mm above the bob. In the abeam references the
    /// hull's visible height near the frame's edges is about a third of its
    /// height at the cockpit: 12 px of 30–35 in Ruder-EM 2016 79, 13–19 px of
    /// 50–60 in Ruder-EM 2016 81 (`docs/blender-phase6-references.md`,
    /// "Cockpit bounds").
    #[test]
    fn the_ends_stay_above_the_water() {
        const BOB: f64 = 0.0194;
        let hull = positions("equipment:row:boat-assembly:hull");
        let lo = hull.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        let hi = hull.iter().map(|p| p[2]).fold(f64::NEG_INFINITY, f64::max);
        let top_within = |z: f64, reach: f64| {
            hull.iter()
                .filter(|p| (p[2] - z).abs() < reach)
                .map(|p| p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        // The bow is toward −z: the athlete faces the stern (+z).
        let (bow_tip, stern_tip) = (top_within(lo, 5e-4), top_within(hi, 5e-4));
        let (bow_deck, stern_deck) = (top_within(-3.0, 0.05), top_within(3.0, 0.05));
        let report = format!(
            "tips: bow {bow_tip:.4} stern {stern_tip:.4}; \
             deck at 3 m: bow {bow_deck:.4} stern {stern_deck:.4}"
        );
        for top in [bow_tip, stern_tip] {
            assert!(top > BOB, "{report}");
        }
        for top in [bow_deck, stern_deck] {
            assert!(top - BOB > 0.04, "{report}");
        }
    }
}
