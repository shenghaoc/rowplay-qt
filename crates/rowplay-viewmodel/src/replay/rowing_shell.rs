// SPDX-License-Identifier: GPL-3.0-or-later
//! The authored single scull and its two sculls,
//! `assets/replay/authored/rowing-shell.glb`.
//!
//! The file frame is the frame of the rig: metres, +x to starboard, +y up,
//! +z to the stern, with the origin on the waterline. The groups that the
//! scene moves are root nodes with no transform: the seat, the two oars (the
//! swivel and the grip, from the pin) and the two blades (the shaft, the
//! sleeve and the blade, from a point on the axis of the shaft). The frame
//! of a left group has a half turn about y.
//!
//! [`validate_rowing_shell`] is the build-time gate. The tests of this
//! module measure the drawn parts against the constants of the rig.

use serde_json::Value;

use gltf::mesh::Mode;

use super::glb::{AssetError, Glb, Node, is_identity, read, validate_accessors};

/// The groups of the file and their parts. The scene gives each part its
/// material by its name (`ReplayScene.qml`, `rowingParts`).
pub const ROWING_PARTS: [(&str, &[&str]); 6] = [
    (
        "row:boat",
        &[
            "hull",
            "deck",
            "cockpit-tub",
            "seat-deck",
            "gunwales",
            "foot-stretcher",
            "heel-cups",
            "slide-rails",
            "stretcher-hardware",
            "riggers",
            "oarlocks",
            "fin",
            "fittings",
        ],
    ),
    ("row:seat", &["seat-pad", "seat-carriage", "seat-rollers"]),
    ("row:oar-right", &["swivel", "grip"]),
    ("row:oar-left", &["swivel", "grip"]),
    ("row:blade-right", &["shaft", "sleeve", "blade"]),
    ("row:blade-left", &["shaft", "sleeve", "blade"]),
];

/// The triangle budget for the drawn boat and its two oars.
pub(crate) const ROWING_TRIANGLE_BUDGET: u64 = 60_000;

/// The validated authored rowing pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowingShell {
    /// The byte length of the container.
    pub byte_length: usize,
    /// The triangles of each group, in the order of [`ROWING_PARTS`].
    pub triangles: Vec<(String, u64)>,
    /// The drawn triangles.
    pub rendered_triangles: u64,
}

/// The section law of the hull in the cockpit span.
///
/// The extras of the hull node contain the law (`rowing-shell.md`, "The
/// hull"). The water opening (`rowing-water.frag`) and `cargo xtask hero-fit`
/// use it to get the hull shape without the mesh.
///
/// The section is a superellipse below the water and flares as
/// `height ^ flare` above it. An inset makes the section narrower and lifts
/// its bottom by the same distance.
#[derive(Debug, Clone, PartialEq)]
pub struct HullSections {
    /// The end walls of the cockpit along the hull (m, with z to the stern).
    pub span: [f64; 2],
    /// The half-beam at the sheer: the coefficients of a polynomial, lowest
    /// power first, in the station
    /// `u = (2 z − span₀ − span₁) / (span₁ − span₀)`.
    pub beam: [f64; 6],
    /// The half-width of the design waterline as a share of the half-beam.
    pub waterline_share: f64,
    /// The depth of the keel below the water (m).
    pub draft: f64,
    /// The superellipse exponent of the bottom. A value of 2 gives a
    /// half-ellipse.
    pub fullness: f64,
    /// The height of the sheer above the water (m).
    pub topside: f64,
    /// The flare exponent of the topsides.
    pub flare: f64,
    /// The thickness of the hull skin (m).
    pub skin: f64,
}

impl HullSections {
    /// The key in the extras of the hull node.
    pub const KEY: &'static str = "replayHullSections";
    pub(crate) const HULL: &'static str = "row:boat:hull";

    /// Reads the law from the bytes of the shell.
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

    /// Returns true if the station `z` is in the cockpit span.
    #[must_use]
    pub fn spans(&self, z: f64) -> bool {
        (self.span[0]..=self.span[1]).contains(&z)
    }

    /// Returns the half-beam at the sheer at the station `z` (m).
    #[must_use]
    pub fn beam(&self, z: f64) -> f64 {
        let u = (2.0 * z - self.span[0] - self.span[1]) / (self.span[1] - self.span[0]);
        self.beam.iter().rev().fold(0.0, |sum, c| sum * u + c)
    }

    /// Returns the half-width of the hull (m) at the station `z` and the
    /// height `y` above the water, `inset` in from the outer skin. Above the
    /// sheer, it is the width at the sheer.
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

/// The file gives each accessor count, thus each sum of counts has an
/// overflow check.
const TOO_MANY: &str = "more triangles than can be counted";

/// Returns the number of triangles in one mesh. Each primitive must be a
/// triangle list.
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

fn refuse<T>(node: &str, reason: String) -> Result<T, AssetError> {
    Err(AssetError::Geometry {
        node: node.to_owned(),
        reason,
    })
}

/// Validates the boat: its groups, its parts, the section law of its hull
/// and its triangle budget.
///
/// # Errors
/// Returns an error that names the group or the part that breaks a rule.
pub fn validate_rowing_shell(bytes: &[u8]) -> Result<RowingShell, AssetError> {
    let glb = read(bytes)?;
    let nodes = glb.nodes()?;
    validate_accessors(&glb, &nodes)?;

    let mut known = 0;
    let mut rendered = 0_u64;
    let mut triangles = Vec::new();
    for (group, parts) in ROWING_PARTS {
        let Some(root) = nodes.iter().find(|node| node.name == group) else {
            return refuse(group, "the group is absent".to_owned());
        };
        if root.parent.is_some() || root.mesh.is_some() || !is_identity(root) {
            return refuse(
                group,
                "the group is not an empty root node with no transform".to_owned(),
            );
        }
        if root.children.len() != parts.len() {
            return refuse(
                group,
                format!("{} parts, not {}", root.children.len(), parts.len()),
            );
        }
        let mut count = 0_u64;
        for part in parts {
            let name = format!("{group}:{part}");
            let Some(node) = root
                .children
                .iter()
                .map(|&child| &nodes[child])
                .find(|node| node.name == name)
            else {
                return refuse(&name, "the part is absent".to_owned());
            };
            let Some(mesh) = node.mesh.filter(|_| is_identity(node)) else {
                return refuse(&name, "the part is not a mesh in its place".to_owned());
            };
            count = count
                .checked_add(mesh_triangles(&glb, mesh, &name)?)
                .ok_or_else(|| AssetError::Geometry {
                    node: name,
                    reason: TOO_MANY.to_owned(),
                })?;
        }
        known += 1 + parts.len();
        rendered = rendered
            .checked_add(count)
            .ok_or_else(|| AssetError::Geometry {
                node: group.to_owned(),
                reason: TOO_MANY.to_owned(),
            })?;
        triangles.push((group.to_owned(), count));
    }
    if nodes.len() != known {
        return refuse(
            "rowing shell",
            format!("{} nodes, not {known}", nodes.len()),
        );
    }
    if rendered > ROWING_TRIANGLE_BUDGET {
        return refuse(
            "rowing shell",
            format!("{rendered} triangles exceeds the {ROWING_TRIANGLE_BUDGET} budget"),
        );
    }
    HullSections::read(bytes)?;
    Ok(RowingShell {
        byte_length: bytes.len(),
        triangles,
        rendered_triangles: rendered,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::course::AccentCues;
    use crate::replay::pose::geometry::{ROW_GRIP_AFT, ROW_GRIP_DROP, ROW_INBOARD_CONTACT};
    use rowplay_core::models::Sport;
    use rowplay_core::replay::motion_graph::sample_motion_graph;
    use rowplay_core::replay::row_equipment::{
        HULL_LENGTH, HULL_STERN, OARLOCK, SCULL_COLLAR_INSET, SCULL_GRIP_ANCHOR_FROM_END,
        SCULL_GRIP_LENGTH, SCULL_GRIP_RADIUS, SCULL_LEVER, SEAT_DATUM, SEAT_TOP, oarlock,
    };
    use rowplay_core::replay::stroke_model::fallback_stroke_pose;
    use serde_json::json;

    fn shell_bytes() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/replay/authored/rowing-shell.glb");
        std::fs::read(path).expect("rowing shell")
    }

    use crate::replay::glb::json_glb as glb;

    fn synthetic(triangles: u64) -> Value {
        let mut nodes = Vec::new();
        for (group, parts) in ROWING_PARTS {
            let first = nodes.len() + 1;
            nodes.push(json!({
                "name": group,
                "children": (first..first + parts.len()).collect::<Vec<_>>(),
            }));
            for part in parts {
                let name = format!("{group}:{part}");
                let mut node = json!({"name": name, "mesh": 0});
                if name == HullSections::HULL {
                    node["extras"] = json!({HullSections::KEY: {
                        "span": [-0.86, 0.99], "beam": [0.173, 0.0, 0.0, 0.0, 0.0, 0.0],
                        "waterlineShare": 0.8, "draft": 0.084, "fullness": 2.0,
                        "topside": 0.075, "flare": 1.6, "skin": 0.007}});
                }
                nodes.push(node);
            }
        }
        json!({
            "nodes": nodes,
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
            "accessors": [{"count": 3, "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 1.0]},
                          {"count": triangles * 3}],
        })
    }

    #[test]
    fn a_pack_with_the_groups_and_the_parts_validates() {
        let shell = validate_rowing_shell(&glb(&synthetic(1))).expect("valid");
        assert_eq!(shell.rendered_triangles, 26);
    }

    #[test]
    fn a_pack_that_breaks_the_contract_fails_naming_the_node() {
        let rename = |json: &mut Value| json["nodes"][1]["name"] = json!("row:boat:canvas");
        let moved = |json: &mut Value| json["nodes"][0]["translation"] = json!([0.0, 0.1, 0.0]);
        let placed = |json: &mut Value| json["nodes"][1]["translation"] = json!([0.0, 0.1, 0.0]);
        let stray = |json: &mut Value| {
            let nodes = json["nodes"].as_array_mut().expect("nodes");
            nodes.push(json!({"name": "stray", "mesh": 0}));
        };
        let lawless = |json: &mut Value| json["nodes"][1]["extras"] = json!({});
        for (label, mutate, needle) in [
            (
                "renamed part",
                &rename as &dyn Fn(&mut Value),
                "row:boat:hull",
            ),
            ("moved group", &moved, "row:boat"),
            ("moved part", &placed, "row:boat:hull"),
            ("stray mesh", &stray, "33 nodes, not 32"),
            ("no section law", &lawless, "replayHullSections: missing"),
        ] {
            let mut json = synthetic(1);
            mutate(&mut json);
            let error = validate_rowing_shell(&glb(&json)).expect_err(label);
            assert!(error.to_string().contains(needle), "{label}: {error}");
        }
        let error = validate_rowing_shell(&glb(&synthetic(2308))).expect_err("over budget");
        assert!(
            error.to_string().contains("exceeds the 60000 budget"),
            "{error}"
        );
    }

    #[test]
    fn triangle_counts_past_the_integer_are_refused() {
        // Four primitives of one mesh: 4 × (2⁶⁴ − 1) / 3 is more than 2⁶⁴.
        let mut mesh = synthetic(1);
        mesh["accessors"][1] = json!({"count": u64::MAX, "bufferView": 0});
        let refused = |json: &Value| {
            let error = validate_rowing_shell(&glb(json)).expect_err("refused");
            assert!(error.to_string().contains(TOO_MANY), "{error}");
        };
        // One mesh does not overflow, but the parts do.
        refused(&mesh);
        let primitive = mesh["meshes"][0]["primitives"][0].clone();
        mesh["meshes"][0]["primitives"] = json!(vec![primitive; 4]);
        refused(&mesh);
    }

    #[test]
    fn the_authored_shell_honours_its_contract_and_budget() {
        let shell = validate_rowing_shell(&shell_bytes()).expect("authored shell");
        assert!(shell.rendered_triangles <= ROWING_TRIANGLE_BUDGET);
    }

    /// The left groups are the mirror images in z of the right groups.
    #[test]
    fn the_left_oar_mirrors_the_right_oar() {
        for part in [
            "oar-{}:swivel",
            "oar-{}:grip",
            "blade-{}:shaft",
            "blade-{}:sleeve",
            "blade-{}:blade",
        ] {
            let points = |side: &str, sign: f64| {
                let mut points: Vec<[i64; 3]> =
                    positions(&format!("row:{}", part.replace("{}", side)))
                        .iter()
                        .map(|p| [p[0], p[1], p[2] * sign].map(|v| (v * 1e5).round() as i64))
                        .collect();
                points.sort_unstable();
                points.dedup();
                points
            };
            let (right, left) = (points("right", 1.0), points("left", -1.0));
            assert_eq!(right.len(), left.len(), "{part}");
            let apart = right
                .iter()
                .zip(&left)
                .any(|(a, b)| a.iter().zip(b).any(|(a, b)| (a - b).abs() > 2));
            assert!(!apart, "{part}");
        }
    }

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

    /// Each drawn pin is on its animated pivot (`row_equipment::oarlock`) in x and z,
    /// and goes through the swivel. Above the swivel there is only the pin with
    /// its nut.
    #[test]
    fn the_oarlock_pins_stand_on_the_animated_pivots() {
        let pins = positions("row:boat:oarlocks");
        for side in [1.0, -1.0] {
            let pin = oarlock(side);
            let pivot = pin.y;
            let mine: Vec<_> = pins
                .iter()
                .filter(|p| p[0] * side > 0.0 && p[1] > pivot + 0.02)
                .collect();
            let range = |k: usize| {
                let lo = mine.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
                let hi = mine.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max);
                (lo, hi)
            };
            let span = |k: usize| {
                let (lo, hi) = range(k);
                (lo + hi) / 2.0
            };
            assert!((span(0) - pin.x).abs() < 1e-4, "x {}", span(0));
            assert!((span(2) - pin.z).abs() < 1e-4, "z {}", span(2));
            let top = range(1).1;
            assert!(top > pivot + 0.03, "the pin ends at {top}, pivot {pivot}");
        }
    }

    #[test]
    fn the_grip_is_where_the_hands_close() {
        let start = -(ROW_INBOARD_CONTACT + SCULL_GRIP_ANCHOR_FROM_END);
        // The rubber rolls 4 mm over the shaft at its blade end.
        let end = -SCULL_LEVER + SCULL_GRIP_LENGTH + 0.004;
        let grip = positions("row:oar-right:grip");
        let lo = grip.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let hi = grip.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        assert!(
            (lo - start).abs() < 1e-4 && (hi - end).abs() < 1e-4,
            "grip {lo}..{hi}"
        );
        let radius = grip
            .iter()
            .map(|p| (p[1] - ROW_GRIP_DROP).hypot(p[2] - ROW_GRIP_AFT))
            .fold(0.0, f64::max);
        assert!(
            (SCULL_GRIP_RADIUS..=SCULL_GRIP_RADIUS + 0.002).contains(&radius),
            "grip radius {radius}"
        );
    }

    /// The rig that the GLB draws is in the limits of a real single scull
    /// (`docs/hero-fit.md`). The test measures the authored parts, not the
    /// constants.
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
        let pins = positions("row:boat:oarlocks");
        let centre = |side: f64| {
            let mine: Vec<f64> = pins
                .iter()
                .filter(|p| p[0] * side > 0.0 && p[1] > OARLOCK.y + 0.02)
                .map(|p| p[0])
                .collect();
            (mine.iter().copied().fold(f64::INFINITY, f64::min)
                + mine.iter().copied().fold(f64::NEG_INFINITY, f64::max))
                / 2.0
        };
        let span = centre(1.0) - centre(-1.0);
        let pad = positions("row:seat:seat-pad");
        let crest =
            ROW_SEAT_CARRIAGE[1] + pad.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
        // The sitting surface is the bottom of the dish, between the two holes
        // for the sit bones and out of the channel for the tail bone
        // (`row_equipment::SEAT_DATUM`). The lower skin is at 0.1015.
        let datum = ROW_SEAT_CARRIAGE[1]
            + pad
                .iter()
                .filter(|p| {
                    (0.028..=0.09).contains(&p[0].abs())
                        && (-0.15..=-0.08).contains(&p[2])
                        && p[1] > 0.103
                })
                .map(|p| p[1])
                .fold(f64::INFINITY, f64::min);
        // The plain part of the sleeve, between the collar and the ribs.
        let sleeve = positions("row:blade-right:sleeve")
            .iter()
            .filter(|p| (0.0..0.0525).contains(&(p[0] + BLADE_OFFSET[0])))
            .map(|p| p[1])
            .fold(f64::INFINITY, f64::min);
        let sill = OARLOCK.y + BLADE_OFFSET[1] + sleeve;
        let gate = sill - datum;
        let handle_end = extent("row:oar-right:grip", 0).0;
        let inboard = -SCULL_COLLAR_INSET - handle_end;
        let length = BLADE_OFFSET[0] + extent("row:blade-right:blade", 0).1 - handle_end;
        let overlap = 2.0 * inboard - span;
        // The lowest vertex of the heel cups, whose base is in the floor.
        let floor = extent("row:boat:heel-cups", 1).0;
        let heels = datum - floor;
        let freeboard = extent("row:boat:hull", 1).1;
        let report = format!(
            "span {span:.4} gate {gate:.4} inboard {inboard:.4} length {length:.4} \
             overlap {overlap:.4} sitting surface over heels {heels:.4} (crest {:.4}) \
             sitting surface {datum:.4} crest {crest:.4} sill {sill:.4} freeboard {freeboard:.4}",
            crest - floor
        );
        assert!((1.59..=1.60 + 1e-4).contains(&span), "{report}");
        assert!((0.16..=0.18).contains(&gate), "{report}");
        assert!((gate - 0.1670).abs() < 2e-3, "{report}");
        assert!((inboard - 0.88).abs() < 2e-4, "{report}");
        assert!((2.88..=2.90).contains(&length), "{report}");
        assert!((0.12..=0.20).contains(&overlap), "{report}");
        // British Rowing, "Rigging for success": 15 to 20 cm from the seat to
        // the heels (`row_equipment::SEAT_ABOVE_HEELS`).
        assert!((0.15..=0.20).contains(&heels), "{report}");
        assert!((heels - 0.1531).abs() < 5e-4, "{report}");
        assert!((crest - floor - 0.1618).abs() < 1e-4, "{report}");
        // The seat follows from the rig (`row_equipment::SEAT_TOP`,
        // `SEAT_DATUM`), and the swivel is in the 22 to 26 cm of the rigging
        // guides.
        assert!((crest - SEAT_TOP).abs() < 1e-4, "{report}");
        assert!((datum - SEAT_DATUM).abs() < 1.5e-3, "{report}");
        assert!((0.22..=0.26).contains(&sill), "{report}");
        assert!((sill - 0.2584).abs() < 6e-4, "{report}");
        // The top of the hull is the crest of the sheer, forward of the
        // cockpit.
        assert!((freeboard - 0.0825).abs() < 1e-3, "{report}");
    }

    /// The law has the half-beam and the waterline of the Falcon at the widest
    /// station of the cockpit, the skin and the cockpit span of the water
    /// opening.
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
        assert!((law.draft - 0.084).abs() < 1e-3 && (law.topside - 0.075).abs() < 1e-3);
        assert!(
            (law.half_width(0.3, 0.0, 0.007) - (law.half_width(0.3, 0.0, 0.0) - 0.007)).abs()
                < 1e-12
        );
        assert_eq!(law.half_width(0.3, -(law.draft - 0.007), 0.007), 0.0);
        assert!(law.half_width(0.3, -(law.draft - 0.007) + 1e-3, 0.0) > 0.0);
        assert_eq!(
            law.half_width(0.3, 0.2, 0.0),
            law.half_width(0.3, law.topside, 0.0)
        );
        // The reader refuses a hull without the law.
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

    /// The drawn hull agrees with the law in 0.5 mm, and in 0.25 mm at the
    /// waterline. The samples are at heights of ±45 mm, more than the range
    /// of the heave and the roll. The difference is from the chords of the mesh.
    #[test]
    fn the_section_law_is_the_drawn_hull() {
        let law = HullSections::read(&shell_bytes()).expect("the law");
        let hull = positions(HullSections::HULL);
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
            let &[a, b] = half
                .array_windows()
                .find(|[a, b]| (a.0..=b.0).contains(&y))
                .expect("the height lies on the section");
            let t = (y - a.0) / (b.0 - a.0).max(1e-12);
            a.1 + (b.1 - a.1) * t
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

    /// Each tub vertex near the hull, in the cockpit span and above the floor,
    /// is in 0.3 mm of the inset section of the law.
    #[test]
    fn the_cockpit_tub_lies_the_skin_inside_the_hull() {
        let law = HullSections::read(&shell_bytes()).expect("the law");
        let walls: Vec<[f64; 3]> = positions("row:boat:cockpit-tub")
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

    /// The hull centre is on the rig origin. Thus the stern is `HULL_STERN` aft
    /// of the origin, where the wake starts.
    #[test]
    fn the_hull_is_the_7_8_m_shell() {
        let hull = positions("row:boat:hull");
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

    /// The tips and the deck ends of the hull stay above the water through
    /// the stroke, with the heave and the pitch of the float
    /// (`rowplay_core::replay::hull_float`): at 16 to 44 spm and from rest
    /// to 6.5 m/s. The fastest 2,000 m of a single is a mean of 5.1 m/s.
    #[test]
    fn the_ends_stay_above_the_water() {
        let hull = positions("row:boat:hull");
        let lo = hull.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        let hi = hull.iter().map(|p| p[2]).fold(f64::NEG_INFINITY, f64::max);
        let top_within = |z: f64, reach: f64| {
            hull.iter()
                .filter(|p| (p[2] - z).abs() < reach)
                .map(|p| p[1])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        // The bow is at −z, because the athlete looks at the stern (+z).
        let (bow_tip, stern_tip) = (top_within(lo, 5e-4), top_within(hi, 5e-4));
        let (bow_deck, stern_deck) = (top_within(-3.0, 0.05), top_within(3.0, 0.05));
        let report = format!(
            "tips: bow {bow_tip:.4} stern {stern_tip:.4}; \
             deck at 3 m: bow {bow_deck:.4} stern {stern_deck:.4}"
        );
        let mut lowest = [f64::INFINITY; 4];
        for step in 0..200 {
            let phase = f64::from(step) / 200.0 * std::f64::consts::TAU;
            for rate in [16.0, 20.0, 30.0, 40.0, 44.0] {
                for speed in [0.0, 3.0, 5.0, 6.5] {
                    let pose = fallback_stroke_pose(Sport::Rower, phase, rate);
                    let cues =
                        AccentCues::from_graph(&sample_motion_graph(Sport::Rower, &pose), speed);
                    let ends = [
                        (lo, bow_tip),
                        (hi, stern_tip),
                        (-3.0, bow_deck),
                        (3.0, stern_deck),
                    ];
                    for (low, (z, top)) in lowest.iter_mut().zip(ends) {
                        *low = low.min(top + cues.bob - z * cues.pitch);
                    }
                }
            }
        }
        println!("lowest: {lowest:.4?}; {report}");
        let [bow, stern, bow_end, stern_end] = lowest;
        assert!(bow > 0.0 && stern > 0.0, "{lowest:?}; {report}");
        assert!(bow_end > 0.04 && stern_end > 0.04, "{lowest:?}; {report}");
    }
}
