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
    AssetError, Glb, MeshNodeRole, V3Library, declared_roles, extra_str, is_identity, read,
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
        SCULL_GRIP_ANCHOR_FROM_END, SCULL_GRIP_LENGTH, SCULL_GRIP_RADIUS,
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
                nodes.push(json!({"name": part.name, "mesh": 0, "extras": {
                    "replayAssetTemplateSlot": template, "replayMaterialRole": part.role}}));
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
        let seat_top = ROW_SEAT_CARRIAGE[1] + extent("equipment:row:seat-carriage:seat-pad", 1).1;
        let sill = f64::from(OARLOCK_PIVOT[1]) + extent("equipment:row:oar-rig:blade-sleeve", 1).0;
        let gate = sill - seat_top;
        let handle_end = extent("equipment:row:oar-rig:handle-cap", 0).0;
        let inboard = extent("equipment:row:oar-rig:collar", 0).1 - handle_end;
        let length = BLADE_OFFSET[0] + extent("equipment:row:blade", 0).1 - handle_end;
        let overlap = 2.0 * inboard - span;
        let heels = seat_top - extent("equipment:row:boat-assembly:heel-cups", 1).0;
        let freeboard = extent("equipment:row:boat-assembly:hull", 1).1;
        let report = format!(
            "span {span:.4} gate {gate:.4} inboard {inboard:.4} length {length:.4} \
             overlap {overlap:.4} seat over heels {heels:.4} seat {seat_top:.4} \
             sill {sill:.4} freeboard {freeboard:.4}"
        );
        assert!((1.59..=1.60 + 1e-4).contains(&span), "{report}");
        assert!((0.16..=0.18).contains(&gate), "{report}");
        assert!((0.88 - 1e-4..=0.90).contains(&inboard), "{report}");
        assert!((2.88..=2.90).contains(&length), "{report}");
        assert!((0.12..=0.20).contains(&overlap), "{report}");
        assert!((0.15..=0.18).contains(&heels), "{report}");
        assert!((0.04..=0.06).contains(&seat_top), "{report}");
        assert!((0.21..=0.23).contains(&sill), "{report}");
        assert!((0.10..=0.16).contains(&freeboard), "{report}");
    }

    #[test]
    fn the_hull_is_the_7_8_m_shell() {
        let hull = positions("equipment:row:boat-assembly:hull");
        let lo = hull.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        let hi = hull.iter().map(|p| p[2]).fold(f64::NEG_INFINITY, f64::max);
        assert!((hi - lo - 7.8).abs() < 0.002, "hull length {}", hi - lo);
    }

    /// The cockpit fit sank the hull 0.174 into the water (`shell.py`
    /// `HULL_SINK`). Its tips and deck ends must still clear the water at the
    /// rower's largest bob (`shell.py` `BOB`, 0.0194, measured over the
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
