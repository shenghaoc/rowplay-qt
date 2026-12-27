// SPDX-License-Identifier: GPL-3.0-or-later
//! Rewrites the QML that `balsam` writes for a replay asset, so that the
//! generated component declares the values of the asset (build.rs).
//!
//! - [`style_venue`]: a venue variant of the SkiErg. Each `Model` gets its
//!   shadow roles, its height change and its `FileInstancing` table. Each
//!   material gets its light and dark colours, its vertex colours and the
//!   texture bindings of its tier. The facts come from
//!   [`super::venue_runtime`] and the venue contract.
//! - [`bind_model_roles`]: the athlete and the rigs. Each `Model` binds its
//!   shadow roles (and for the athlete its level-of-detail bias) to a
//!   property of the root, which the scene sets on each instance.
//!
//! The input is the indented form that `balsam` writes: one object or
//! property on each line, four spaces for each level, `Type {` and `}` on
//! lines of their own and lists of ids in `[` … `]`. A line in another form
//! is an error, thus a change of `balsam` fails the build and not the scene.

use std::fmt::Write as _;

use super::venue_runtime::{venue_caster_rank, venue_receives};

/// A material of a venue contract, as the generated QML binds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VenueMaterial {
    /// The colour of the light scheme, `#rrggbb`.
    pub light: String,
    /// The colour of the dark scheme, `#rrggbb`.
    pub dark: String,
    /// The mesh's vertex colours multiply the base colour.
    pub vertex_colors: bool,
    /// The texture bindings of the tier: the contract's slot (`map`,
    /// `roughnessMap`, `normalMap`) and the `qrc:` source.
    pub textures: Vec<(String, String)>,
    /// The normal strength, for a material with a `normalMap`.
    pub normal_strength: Option<f64>,
}

/// An instance group of a venue contract.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VenueGroup {
    /// The name of the archetype node.
    pub name: String,
    /// The instance table, relative to the generated component.
    pub table: String,
    /// The number of instances.
    pub instances: usize,
}

/// The facts of one venue variant that [`style_venue`] writes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VenueFacts {
    /// The number of nodes of the contract.
    pub nodes: usize,
    /// The materials, by name.
    pub materials: std::collections::BTreeMap<String, VenueMaterial>,
    /// The instance groups.
    pub groups: Vec<VenueGroup>,
    /// The fog depths of the contract's environment (near, far), in metres.
    pub fog: (f64, f64),
}

/// The venue nodes that the scene does not draw. The terrain of
/// `authored/ski-environment.glb` goes around the SkiErg course, thus it
/// replaces the horizon rings of the baked venue.
pub const REPLACED: [&str; 2] = [
    "environment:skierg:horizon-far",
    "environment:skierg:horizon-mid",
];

/// The root properties that the scene sets on each venue variant.
pub const VENUE_ROOT_PROPERTIES: &str = concat!(
    "    // Set by the scene: the scheme, the venue casters of the bench\n",
    "    // (`VenueCasters::level`) and the normal maps of the tier.\n",
    "    property bool venueDark: false\n",
    "    property int venueCasters: 2\n",
    "    property bool venueNormalMaps: false\n",
);

/// One open object of the input.
struct Frame {
    kind: String,
    indent: usize,
    id: Option<String>,
    name: Option<String>,
    /// The output index after which the extra lines of the object go.
    insert_at: Option<usize>,
    saw_position: bool,
}

/// The lines of an input, with the open objects.
struct Walk<'a> {
    out: Vec<String>,
    stack: Vec<Frame>,
    root_id: Option<String>,
    lines: std::iter::Peekable<std::str::Lines<'a>>,
}

/// One event of [`Walk::next_event`].
enum Event {
    /// A property line of the top object: its key and the whole line.
    Property(String, String),
    /// The top object closes; its frame is already popped.
    Close(Frame),
    /// A line that the walk copied (an object start, a comment, a blank
    /// line, a list).
    Copied,
}

impl<'a> Walk<'a> {
    fn new(qml: &'a str) -> Self {
        Self {
            out: Vec::new(),
            stack: Vec::new(),
            root_id: None,
            lines: qml.lines().peekable(),
        }
    }

    fn next_event(&mut self) -> Result<Option<Event>, String> {
        let Some(line) = self.lines.next() else {
            return if self.stack.is_empty() {
                Ok(None)
            } else {
                Err("the QML ends inside an object".to_owned())
            };
        };
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with("import ") {
            self.out.push(line.to_owned());
            return Ok(Some(Event::Copied));
        }
        if let Some(kind) = trimmed.strip_suffix(" {") {
            if !kind
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
            {
                return Err(format!("unexpected line: {line}"));
            }
            self.out.push(line.to_owned());
            self.stack.push(Frame {
                kind: kind.to_owned(),
                indent,
                id: None,
                name: None,
                insert_at: None,
                saw_position: false,
            });
            return Ok(Some(Event::Copied));
        }
        if trimmed == "}" {
            let frame = self
                .stack
                .pop()
                .ok_or_else(|| "a `}` outside an object".to_owned())?;
            if frame.indent != indent {
                return Err(format!(
                    "a `}}` at indent {indent} closes {} at {}",
                    frame.kind, frame.indent
                ));
            }
            return Ok(Some(Event::Close(frame)));
        }
        let open = self
            .stack
            .last()
            .ok_or_else(|| format!("a property outside an object: {line}"))?;
        let (key, value) = trimmed
            .split_once(": ")
            .ok_or_else(|| format!("unexpected line: {line}"))?;
        if indent != open.indent + 4 {
            return Err(format!("a property at indent {indent} in {}", open.kind));
        }
        if value == "[" {
            // A list of ids, copied as it is.
            self.out.push(line.to_owned());
            loop {
                let item = self
                    .lines
                    .next()
                    .ok_or_else(|| "the QML ends inside a list".to_owned())?;
                self.out.push(item.to_owned());
                if item.trim() == "]" {
                    break;
                }
            }
            return Ok(Some(Event::Copied));
        }
        if key == "id" {
            if self.stack.len() == 1 {
                self.root_id = Some(value.to_owned());
            }
            self.out.push(line.to_owned());
            let at = self.out.len();
            let top = self.top();
            top.id = Some(value.to_owned());
            top.insert_at = Some(at);
            return Ok(Some(Event::Copied));
        }
        if key == "objectName" {
            let name = value
                .strip_prefix('"')
                .and_then(|value| value.strip_suffix('"'))
                .ok_or_else(|| format!("unexpected objectName: {line}"))?;
            if name.contains(['\\', '"']) {
                return Err(format!("an objectName with an escape: {line}"));
            }
            self.out.push(line.to_owned());
            let at = self.out.len();
            let top = self.top();
            top.name = Some(name.to_owned());
            top.insert_at = Some(at);
            return Ok(Some(Event::Copied));
        }
        Ok(Some(Event::Property(key.to_owned(), line.to_owned())))
    }

    fn top(&mut self) -> &mut Frame {
        self.stack.last_mut().expect("a property has an object")
    }

    /// The extra lines for objects, applied at the end from the last to the
    /// first, so that the indexes stay valid.
    fn finish(self, mut inserts: Vec<(usize, Vec<String>)>) -> String {
        let mut out = self.out;
        inserts.sort_by_key(|(at, _)| *at);
        for (at, lines) in inserts.into_iter().rev() {
            out.splice(at..at, lines);
        }
        let mut text = out.join("\n");
        text.push('\n');
        text
    }
}

/// Formats a number for QML: the shortest form that reads back the same.
fn qml_number(value: f64) -> String {
    let text = format!("{value}");
    if text.contains(['.', 'e']) || text.contains("inf") || text.contains("NaN") {
        text
    } else {
        format!("{text}.0")
    }
}

/// The `f64` that the decimal form of a height change reads as (-0.02, not
/// -0.0199999995).
fn metres(value: f32) -> f64 {
    format!("{value}").parse().expect("a float reads back")
}

/// Returns `Qt.vector3d(x, y + dy, z)` for a `position` value of `balsam`.
fn moved_position(value: &str, dy: f64) -> Result<String, String> {
    let inner = value
        .strip_prefix("Qt.vector3d(")
        .and_then(|value| value.strip_suffix(')'))
        .ok_or_else(|| format!("unexpected position: {value}"))?;
    let parts = inner
        .split(", ")
        .map(|part| part.parse::<f64>().map_err(|e| format!("{part}: {e}")))
        .collect::<Result<Vec<_>, _>>()?;
    let [x, y, z] = parts[..] else {
        return Err(format!("unexpected position: {value}"));
    };
    Ok(format!(
        "Qt.vector3d({}, {}, {})",
        qml_number(x),
        qml_number(y + dy),
        qml_number(z)
    ))
}

/// The Qt property of a texture slot of the contract (three.js names).
fn texture_property(slot: &str) -> Result<&'static str, String> {
    match slot {
        "map" => Ok("baseColorMap"),
        "roughnessMap" => Ok("roughnessMap"),
        "normalMap" => Ok("normalMap"),
        _ => Err(format!("an unknown texture slot {slot}")),
    }
}

/// The QML of a venue variant: `balsam`'s component with the facts of the
/// variant written in. `offset_y` gives the height change of a mesh by name
/// ([`super::venue_runtime::venue_offset_y`]).
///
/// The root gets [`VENUE_ROOT_PROPERTIES`] and these constants, which the
/// scene logs and the gate checks:
///
/// - `venueNodes`, `venueMaterialCount`: the node count that the build
///   gives and the material count of the contract.
/// - `venueTextureBindings`, `venueNormalBindings`: the texture bindings of
///   the materials, without and only the normal maps.
/// - `venueGroups`: for each instance group, its model, its table and its
///   instance count.
/// - `venueMaterials`: each material with its light and dark colours.
/// - `venueFogNear`, `venueFogFar`.
///
/// # Errors
///
/// A line in an unknown form, a material of `balsam` that the contract does
/// not name or that two objects have, a property that this function also
/// sets or an instance group without a `Model`.
pub fn style_venue(
    qml: &str,
    facts: &VenueFacts,
    offset_y: impl Fn(&str) -> f32,
) -> Result<String, String> {
    let mut walk = Walk::new(qml);
    let mut inserts: Vec<(usize, Vec<String>)> = Vec::new();
    let mut root_insert = None;
    let mut textures: Vec<String> = Vec::new();
    let mut grouped: Vec<(String, String)> = Vec::new();
    // Each styled material: its id and its name.
    let mut styled: Vec<(String, String)> = Vec::new();
    let mut bindings = (0_usize, 0_usize);
    while let Some(event) = walk.next_event()? {
        match event {
            Event::Copied => {}
            Event::Property(key, line) => {
                let frame = walk.top();
                let dy = frame
                    .name
                    .as_deref()
                    .map_or(0.0, |name| metres(offset_y(name)));
                match (frame.kind.as_str(), key.as_str()) {
                    // balsam's colour of the GLB; the contract's replaces it.
                    ("PrincipledMaterial", "baseColor") => {}
                    ("Model", "castsShadows" | "receivesShadows" | "instancing")
                    | (
                        "PrincipledMaterial",
                        "vertexColorsEnabled"
                        | "baseColorMap"
                        | "roughnessMap"
                        | "normalMap"
                        | "normalStrength",
                    ) => {
                        return Err(format!("balsam sets {key}, which the build sets: {line}"));
                    }
                    ("Model", "position") if dy != 0.0 => {
                        frame.saw_position = true;
                        let value = line.trim_start()["position: ".len()..].to_owned();
                        let indent = " ".repeat(frame.indent + 4);
                        walk.out
                            .push(format!("{indent}position: {}", moved_position(&value, dy)?));
                    }
                    _ => walk.out.push(line),
                }
            }
            Event::Close(frame) => {
                let inner = " ".repeat(frame.indent + 4);
                let id = frame.id.clone();
                let at = frame
                    .insert_at
                    .ok_or_else(|| format!("{} has no id", frame.kind))?;
                let mut lines = Vec::new();
                if walk.stack.is_empty() {
                    root_insert = Some(at);
                } else if frame.kind == "PrincipledMaterial" {
                    let name = frame
                        .name
                        .ok_or_else(|| "a material without a name".to_owned())?;
                    let spec = facts
                        .materials
                        .get(&name)
                        .ok_or_else(|| format!("the contract has no material {name}"))?;
                    if styled.iter().any(|(_, known)| *known == name) {
                        return Err(format!("two materials have the name {name}"));
                    }
                    styled.push((
                        id.clone().ok_or_else(|| format!("{name} has no id"))?,
                        name.clone(),
                    ));
                    let root = walk.root_id.as_deref().unwrap_or("root");
                    lines.push(format!(
                        "{inner}baseColor: {root}.venueDark ? \"{}\" : \"{}\"",
                        spec.dark, spec.light
                    ));
                    if spec.vertex_colors {
                        lines.push(format!("{inner}vertexColorsEnabled: true"));
                    }
                    for (slot, source) in &spec.textures {
                        let property = texture_property(slot)?;
                        let index = textures.iter().position(|known| known == source);
                        let index = index.unwrap_or_else(|| {
                            textures.push(source.clone());
                            textures.len() - 1
                        });
                        if property == "normalMap" {
                            bindings.1 += 1;
                            lines.push(format!(
                                "{inner}normalMap: {}.venueNormalMaps ? venueTexture{index} : null",
                                walk.root_id.as_deref().unwrap_or("root")
                            ));
                        } else {
                            bindings.0 += 1;
                            lines.push(format!("{inner}{property}: venueTexture{index}"));
                        }
                    }
                    if let Some(strength) = spec.normal_strength {
                        lines.push(format!("{inner}normalStrength: {}", qml_number(strength)));
                    }
                } else if frame.kind == "Model" {
                    let name = frame.name.unwrap_or_default();
                    let root = walk.root_id.as_deref().unwrap_or("root");
                    lines.push(match venue_caster_rank(&name) {
                        Some(rank) => {
                            format!("{inner}castsShadows: {root}.venueCasters >= {rank}")
                        }
                        None => format!("{inner}castsShadows: false"),
                    });
                    lines.push(format!("{inner}receivesShadows: {}", venue_receives(&name)));
                    if let Some(index) = facts.groups.iter().position(|g| g.name == name) {
                        // The archetype is at identity, because the baker
                        // multiplied the group transform into the records.
                        lines.push(format!("{inner}instancing: venueGroup{index}"));
                        grouped.push((
                            name.clone(),
                            id.clone().ok_or_else(|| format!("{name} has no id"))?,
                        ));
                    }
                    if REPLACED.contains(&name.as_str()) {
                        lines.push(format!("{inner}visible: false"));
                    }
                    let dy = metres(offset_y(&name));
                    if dy != 0.0 && !frame.saw_position {
                        lines.push(format!("{inner}y: {}", qml_number(dy)));
                    }
                }
                if !lines.is_empty() {
                    inserts.push((at, lines));
                }
                // The closing line.
                walk.out.push(format!("{}}}", " ".repeat(frame.indent)));
            }
        }
    }
    for group in &facts.groups {
        if !grouped.iter().any(|(name, _)| *name == group.name) {
            return Err(format!("the instance group {} has no Model", group.name));
        }
    }
    let unused: Vec<_> = facts
        .materials
        .keys()
        .filter(|name| !styled.iter().any(|(_, known)| known == *name))
        .collect();
    if !unused.is_empty() {
        return Err(format!("balsam wrote no material for {unused:?}"));
    }
    let root_at = root_insert.ok_or_else(|| "no root object".to_owned())?;
    let mut root = String::from(VENUE_ROOT_PROPERTIES);
    writeln!(
        root,
        "    readonly property int venueNodes: {}\n    readonly property int venueMaterialCount: {}",
        facts.nodes,
        facts.materials.len()
    )
    .expect("format");
    writeln!(
        root,
        "    readonly property int venueTextureBindings: {}\n    readonly property int venueNormalBindings: {}",
        bindings.0, bindings.1
    )
    .expect("format");
    root.push_str("    // Each instance group's model, table and instance count.\n");
    root.push_str("    readonly property var venueGroups: ({\n");
    for (index, group) in facts.groups.iter().enumerate() {
        let id = &grouped
            .iter()
            .find(|(name, _)| *name == group.name)
            .expect("checked above")
            .1;
        writeln!(
            root,
            "        {:?}: {{ model: {id}, instancing: venueGroup{index}, instances: {} }},",
            group.name, group.instances
        )
        .expect("format");
    }
    root.push_str("    })\n");
    root.push_str("    // Each material with the colours of the two schemes.\n");
    root.push_str("    readonly property var venueMaterials: [\n");
    for (id, name) in &styled {
        let spec = &facts.materials[name];
        writeln!(
            root,
            "        {{ material: {id}, light: {:?}, dark: {:?} }},",
            spec.light, spec.dark
        )
        .expect("format");
    }
    root.push_str("    ]\n");
    root.push_str("    // The fog depths of the environment, in metres.\n");
    writeln!(
        root,
        "    readonly property real venueFogNear: {}\n    readonly property real venueFogFar: {}",
        qml_number(facts.fog.0),
        qml_number(facts.fog.1)
    )
    .expect("format");
    for (index, group) in facts.groups.iter().enumerate() {
        writeln!(
            root,
            "    FileInstancing {{ id: venueGroup{index}; source: {:?} }}",
            group.table
        )
        .expect("format");
    }
    for (index, source) in textures.iter().enumerate() {
        writeln!(
            root,
            "    Texture {{ id: venueTexture{index}; source: {source:?}; tilingModeHorizontal: Texture.Repeat; tilingModeVertical: Texture.Repeat }}"
        )
        .expect("format");
    }
    inserts.push((
        root_at,
        root.trim_end().lines().map(str::to_owned).collect(),
    ));
    Ok(walk.finish(inserts))
}

/// The roles of the models of an asset that the scene sets on each instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelRoles {
    /// The root gets `shadowCasts` and `shadowReceives` (both `true`, Qt's
    /// default), and each `Model` binds `castsShadows` and
    /// `receivesShadows` to them.
    pub shadows: bool,
    /// The root gets `lodBias` (1, Qt's default), and each `Model` binds
    /// `levelOfDetailBias` to it.
    pub lod_bias: bool,
}

/// Binds the shadow roles and the level-of-detail bias of each `Model` of a
/// `balsam` component to properties of its root.
///
/// # Errors
///
/// A line in an unknown form, or a `Model` that already sets one of the
/// properties.
pub fn bind_model_roles(qml: &str, roles: ModelRoles) -> Result<String, String> {
    let mut walk = Walk::new(qml);
    let mut inserts: Vec<(usize, Vec<String>)> = Vec::new();
    let mut root_insert = None;
    let mut models = 0;
    while let Some(event) = walk.next_event()? {
        match event {
            Event::Copied => {}
            Event::Property(key, line) => {
                let frame = walk.top();
                if frame.kind == "Model"
                    && matches!(
                        key.as_str(),
                        "castsShadows" | "receivesShadows" | "levelOfDetailBias"
                    )
                {
                    return Err(format!("balsam sets {key}, which the build sets: {line}"));
                }
                walk.out.push(line);
            }
            Event::Close(frame) => {
                let at = frame
                    .insert_at
                    .ok_or_else(|| format!("{} has no id", frame.kind))?;
                if walk.stack.is_empty() {
                    root_insert = Some(at);
                } else if frame.kind == "Model" {
                    models += 1;
                    let inner = " ".repeat(frame.indent + 4);
                    let root = walk.root_id.as_deref().unwrap_or("root");
                    let mut lines = Vec::new();
                    if roles.shadows {
                        lines.push(format!("{inner}castsShadows: {root}.shadowCasts"));
                        lines.push(format!("{inner}receivesShadows: {root}.shadowReceives"));
                    }
                    if roles.lod_bias {
                        lines.push(format!("{inner}levelOfDetailBias: {root}.lodBias"));
                    }
                    inserts.push((at, lines));
                }
                walk.out.push(format!("{}}}", " ".repeat(frame.indent)));
            }
        }
    }
    if models == 0 {
        return Err("the component has no Model".to_owned());
    }
    let mut root = Vec::new();
    if roles.shadows {
        root.push("    // Set by the scene on each instance (build.rs).".to_owned());
        root.push("    property bool shadowCasts: true".to_owned());
        root.push("    property bool shadowReceives: true".to_owned());
    }
    if roles.lod_bias {
        root.push("    property real lodBias: 1.0".to_owned());
    }
    inserts.push((
        root_insert.ok_or_else(|| "no root object".to_owned())?,
        root,
    ));
    Ok(walk.finish(inserts))
}

#[cfg(test)]
mod tests {
    use super::{ModelRoles, VenueFacts, VenueGroup, VenueMaterial, bind_model_roles, style_venue};

    /// The form that `balsam` 6.12 writes (shortened).
    const BALSAM: &str = r##"import QtQuick
import QtQuick3D

Node {
    id: root
    objectName: "Root"

    // Resources
    PrincipledMaterial {
        id: apron_material
        objectName: "environment:skierg:apron-material"
        baseColor: "#ff55724b"
        roughness: 0.94
    }
    PrincipledMaterial {
        id: snow_material
        objectName: "environment:skierg:snow"
        baseColor: "#ffffffff"
        roughness: 0.8
    }

    // Nodes:
    Node {
        id: venue
        objectName: "venue-skierg-low"
        Model {
            id: apron
            objectName: "environment:skierg:apron"
            position: Qt.vector3d(0, -0.005, 0)
            source: "meshes/mesh_24_mesh.mesh"
            materials: [
                apron_material
            ]
        }
        Model {
            id: field
            objectName: "environment:skierg:stadium-field"
            source: "meshes/mesh_1_mesh.mesh"
            materials: [
                snow_material
            ]
        }
        Model {
            id: poles
            objectName: "environment:skierg:piste-poles"
            position: Qt.vector3d(1, 2, 3)
            source: "meshes/mesh_2_mesh.mesh"
            materials: [
                snow_material
            ]
        }
    }

    // Animations:
}
"##;

    fn facts() -> VenueFacts {
        let mut facts = VenueFacts {
            nodes: 4,
            groups: vec![VenueGroup {
                name: "environment:skierg:piste-poles".to_owned(),
                table: "instances/0.xml".to_owned(),
                instances: 12,
            }],
            fog: (95.0, 260.5),
            ..VenueFacts::default()
        };
        facts.materials.insert(
            "environment:skierg:apron-material".to_owned(),
            VenueMaterial {
                light: "#5a6751".to_owned(),
                dark: "#3d4b45".to_owned(),
                ..VenueMaterial::default()
            },
        );
        facts.materials.insert(
            "environment:skierg:snow".to_owned(),
            VenueMaterial {
                light: "#ffffff".to_owned(),
                dark: "#c0c8d0".to_owned(),
                vertex_colors: true,
                textures: vec![
                    ("map".to_owned(), "qrc:/a.png".to_owned()),
                    ("normalMap".to_owned(), "qrc:/n.png".to_owned()),
                ],
                normal_strength: Some(0.3),
            },
        );
        facts
    }

    fn offset(name: &str) -> f32 {
        if name == "environment:skierg:stadium-field" {
            -0.02
        } else {
            0.0
        }
    }

    #[test]
    fn the_venue_declares_its_facts() {
        let qml = style_venue(BALSAM, &facts(), offset).expect("styled");
        for expected in [
            "    property int venueCasters: 2\n",
            "    readonly property int venueNodes: 4\n    readonly property int venueMaterialCount: 2\n",
            "    readonly property int venueTextureBindings: 1\n",
            "    readonly property int venueNormalBindings: 1\n",
            "        \"environment:skierg:piste-poles\": { model: poles, instancing: venueGroup0, instances: 12 },\n",
            "        { material: apron_material, light: \"#5a6751\", dark: \"#3d4b45\" },\n        { material: snow_material, light: \"#ffffff\", dark: \"#c0c8d0\" },\n",
            "    readonly property real venueFogNear: 95.0\n    readonly property real venueFogFar: 260.5\n",
            "    FileInstancing { id: venueGroup0; source: \"instances/0.xml\" }\n",
            "    Texture { id: venueTexture0; source: \"qrc:/a.png\";",
            // A material keeps the roughness of the GLB.
            "        objectName: \"environment:skierg:apron-material\"\n        baseColor: root.venueDark ? \"#3d4b45\" : \"#5a6751\"\n        roughness: 0.94\n    }\n",
            "        objectName: \"environment:skierg:snow\"\n        baseColor: root.venueDark ? \"#c0c8d0\" : \"#ffffff\"\n        vertexColorsEnabled: true\n        baseColorMap: venueTexture0\n        normalMap: root.venueNormalMaps ? venueTexture1 : null\n        normalStrength: 0.3\n        roughness: 0.8\n    }\n",
            "    Texture { id: venueTexture1; source: \"qrc:/n.png\";",
            "            id: apron\n            objectName: \"environment:skierg:apron\"\n            castsShadows: false\n            receivesShadows: true\n            position: Qt.vector3d(0, -0.005, 0)\n",
            "            objectName: \"environment:skierg:stadium-field\"\n            castsShadows: false\n            receivesShadows: true\n            y: -0.02\n            source:",
            "            objectName: \"environment:skierg:piste-poles\"\n            castsShadows: root.venueCasters >= 2\n            receivesShadows: false\n            instancing: venueGroup0\n",
        ] {
            assert!(qml.contains(expected), "missing {expected:?} in\n{qml}");
        }
        for gone in ["#ff55724b", "#ffffffff", "visible", "venueHall"] {
            assert!(!qml.contains(gone), "{gone} stays:\n{qml}");
        }
    }

    #[test]
    fn a_venue_without_its_facts_fails() {
        let mut missing = facts();
        missing.materials.remove("environment:skierg:snow");
        assert!(style_venue(BALSAM, &missing, offset).is_err());
        let mut group = facts();
        group.groups[0].name = "environment:skierg:none".to_owned();
        assert!(style_venue(BALSAM, &group, offset).is_err());
        let mut extra = facts();
        extra.materials.insert(
            "environment:skierg:unused".to_owned(),
            VenueMaterial::default(),
        );
        assert!(style_venue(BALSAM, &extra, offset).is_err());
        let set = BALSAM.replace(
            "            source: \"meshes/mesh_1_mesh.mesh\"\n",
            "            source: \"meshes/mesh_1_mesh.mesh\"\n            castsShadows: true\n",
        );
        assert!(style_venue(&set, &facts(), offset).is_err());
        let twice = BALSAM.replace(
            "environment:skierg:apron-material",
            "environment:skierg:snow",
        );
        assert!(style_venue(&twice, &facts(), offset).is_err());
        assert!(style_venue("Node {\n    id: root\n", &facts(), offset).is_err());
    }

    #[test]
    fn each_model_binds_the_roles_of_the_root() {
        let qml = bind_model_roles(
            BALSAM,
            ModelRoles {
                shadows: true,
                lod_bias: true,
            },
        )
        .expect("bound");
        assert!(qml.contains(
            "    objectName: \"Root\"\n    // Set by the scene on each instance (build.rs).\n    property bool shadowCasts: true\n    property bool shadowReceives: true\n    property real lodBias: 1.0\n"
        ));
        assert_eq!(
            qml.matches("castsShadows: root.shadowCasts\n").count(),
            3,
            "{qml}"
        );
        assert_eq!(qml.matches("levelOfDetailBias: root.lodBias\n").count(), 3);
        assert_eq!(
            qml.matches("receivesShadows: root.shadowReceives\n")
                .count(),
            3
        );
    }
}
