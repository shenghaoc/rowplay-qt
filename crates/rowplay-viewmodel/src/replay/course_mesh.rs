// SPDX-License-Identifier: GPL-3.0-or-later
//! The flat meshes and instance tables of the course layers
//! ([`super::piste`], [`super::velodrome`]).
//!
//! The build script writes the meshes as one GLB, which `balsam` converts,
//! and the instance tables in the XML that `instancer` reads. The scene reads
//! these files and runs no geometry code.
//!
//! Every mesh lies flat, with `+y` up. A point at lap angle `a` on radius `r`
//! is `(r·sin a, y, r·cos a)`, as for the riders ([`super::course`]).

use std::f64::consts::TAU;
use std::fmt::Write as _;

/// How a texture lies on a course: `u` across the lap, `v` along it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tiling {
    origin: f64,
    tile: f64,
    v_repeats: f64,
}

impl Tiling {
    /// Tiles of `tile` metres from the radius `origin`, square on the radius
    /// `middle`. One lap is a whole number of tiles, thus the seam does not
    /// show.
    #[must_use]
    pub fn new(origin: f64, middle: f64, tile: f64) -> Self {
        Self {
            origin,
            tile,
            v_repeats: (TAU * middle / tile).round(),
        }
    }

    /// The tiles along one lap.
    #[must_use]
    pub fn v_repeats(self) -> f64 {
        self.v_repeats
    }
}

/// The vertices and triangles of one material.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Primitive {
    /// Positions, in metres.
    pub positions: Vec<[f32; 3]>,
    /// The tangents: the direction of `+u`, with the handedness in `w`.
    pub tangents: Vec<[f32; 4]>,
    /// Texture coordinates: `u` across the lap, `v` along it.
    pub uvs: Vec<[f32; 2]>,
    /// Counter-clockwise triangles, seen from `+y`.
    pub indices: Vec<u32>,
}

impl Primitive {
    fn vertex(&mut self, radius: f64, angle: f64, along: f64, lift: f64, tiling: Tiling) -> u32 {
        let index = u32::try_from(self.positions.len()).expect("a small mesh");
        let (sin, cos) = angle.sin_cos();
        let (tx, tz) = (cos, -sin);
        let x = radius * sin + along * tx;
        let z = radius * cos + along * tz;
        self.positions.push([x as f32, lift as f32, z as f32]);
        self.tangents.push([sin as f32, 0.0, cos as f32, 1.0]);
        let u = (radius - tiling.origin) / tiling.tile;
        let v = (angle / TAU + along / (TAU * radius)) * tiling.v_repeats;
        self.uvs.push([u as f32, v as f32]);
        index
    }

    fn quad(&mut self, [a, b, c, d]: [u32; 4]) {
        // a and b on the inner side, c and d on the outer side, b and d
        // ahead on the lap.
        self.indices.extend([a, c, b, c, d, b]);
    }

    /// Adds the ring between the radii of `span`, with `segments` steps
    /// around the lap.
    pub fn ring(&mut self, span: [f64; 2], lift: f64, segments: u16, tiling: Tiling) {
        let mut previous = None;
        for step in 0..=segments {
            let angle = f64::from(step) / f64::from(segments) * TAU;
            let inner = self.vertex(span[0], angle, 0.0, lift, tiling);
            let outer = self.vertex(span[1], angle, 0.0, lift, tiling);
            if let Some((a, c)) = previous {
                self.quad([a, inner, c, outer]);
            }
            previous = Some((inner, outer));
        }
    }

    /// Adds a straight line of `width` metres across the lap at `angle`,
    /// between the radii of `span`.
    pub fn line_across(
        &mut self,
        span: [f64; 2],
        angle: f64,
        width: f64,
        lift: f64,
        tiling: Tiling,
    ) {
        let half = width / 2.0;
        let a = self.vertex(span[0], angle, -half, lift, tiling);
        let b = self.vertex(span[0], angle, half, lift, tiling);
        let c = self.vertex(span[1], angle, -half, lift, tiling);
        let d = self.vertex(span[1], angle, half, lift, tiling);
        self.quad([a, b, c, d]);
    }

    /// A unit square in the plane `y = 0`, centred on the origin, which an
    /// instance table scales and turns.
    #[must_use]
    pub fn unit_square() -> Self {
        let mut square = Self::default();
        for [x, z] in [[-0.5, -0.5], [0.5, -0.5], [-0.5, 0.5], [0.5, 0.5]] {
            square.positions.push([x, 0.0, z]);
            square.tangents.push([1.0, 0.0, 0.0, 1.0]);
            square.uvs.push([x + 0.5, z + 0.5]);
        }
        // a and b on -z, b and d toward +x: the same winding as a ring.
        square.quad([0, 1, 2, 3]);
        square
    }
}

/// One instance on the course.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// The radius, in metres.
    pub radius: f64,
    /// The lap angle, in radians.
    pub angle: f64,
    /// The height, in metres.
    pub lift: f64,
    /// The turn about `+y` after the lap angle, in degrees. At 0 the local
    /// `+x` is the lap's tangent, at -90 it points away from the centre.
    pub turn: f64,
    /// The scale of the source mesh.
    pub scale: [f64; 3],
}

/// The instance table of `placements`, in the XML that Qt's `instancer`
/// reads.
#[must_use]
pub fn instance_table(placements: impl IntoIterator<Item = Placement>) -> String {
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<InstanceTable>\n");
    for placement in placements {
        let (sin, cos) = placement.angle.sin_cos();
        let [x, y, z] = placement.scale;
        writeln!(
            xml,
            "<Instance position=\"{:.6} {} {:.6}\" eulerRotation=\"0 {:.6} 0\" scale=\"{x} {y} {z}\"/>",
            placement.radius * sin,
            placement.lift,
            placement.radius * cos,
            placement.angle.to_degrees() + placement.turn,
        )
        .expect("format an instance");
    }
    xml.push_str("</InstanceTable>\n");
    xml
}

/// One mesh of a GLB: its name, its primitives and the material name of each
/// primitive.
pub type Mesh<'a> = (&'a str, &'a [Primitive], &'a [&'a str]);

/// A GLB that holds each mesh on its own node. All normals are `+y`.
#[must_use]
pub fn glb(meshes: &[Mesh]) -> Vec<u8> {
    use serde_json::{Value, json};

    let mut bin = Vec::<u8>::new();
    let mut views = Vec::new();
    let mut accessors = Vec::new();
    let mut materials: Vec<&str> = Vec::new();
    let mut gltf_meshes = Vec::new();
    let mut push = |buffer: &mut Vec<u8>, bytes: Vec<u8>, target: u32| -> usize {
        while !buffer.len().is_multiple_of(4) {
            buffer.push(0);
        }
        views.push(json!({
            "buffer": 0, "byteOffset": buffer.len(), "byteLength": bytes.len(), "target": target
        }));
        buffer.extend(bytes);
        views.len() - 1
    };
    let floats = |values: &mut dyn Iterator<Item = f32>| -> Vec<u8> {
        values.flat_map(f32::to_le_bytes).collect()
    };
    for (name, primitives, names) in meshes {
        let mut gltf_primitives = Vec::new();
        for (primitive, material) in primitives.iter().zip(names.iter()) {
            let count = primitive.positions.len();
            let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
            for position in &primitive.positions {
                for axis in 0..3 {
                    min[axis] = min[axis].min(position[axis]);
                    max[axis] = max[axis].max(position[axis]);
                }
            }
            let mut attribute = |bytes: Vec<u8>, kind: &str, extra: Value| -> usize {
                let view = push(&mut bin, bytes, 34962);
                let mut accessor = json!({ "bufferView": view, "componentType": 5126, "count": count, "type": kind });
                if let (Value::Object(accessor), Value::Object(extra)) = (&mut accessor, extra) {
                    accessor.extend(extra);
                }
                accessors.push(accessor);
                accessors.len() - 1
            };
            let position = attribute(
                floats(&mut primitive.positions.iter().flatten().copied()),
                "VEC3",
                json!({ "min": min, "max": max }),
            );
            let normal = attribute(
                floats(&mut std::iter::repeat_n([0.0, 1.0, 0.0], count).flatten()),
                "VEC3",
                json!({}),
            );
            let tangent = attribute(
                floats(&mut primitive.tangents.iter().flatten().copied()),
                "VEC4",
                json!({}),
            );
            let uv = attribute(
                floats(&mut primitive.uvs.iter().flatten().copied()),
                "VEC2",
                json!({}),
            );
            let index_view = push(
                &mut bin,
                primitive
                    .indices
                    .iter()
                    .flat_map(|i| i.to_le_bytes())
                    .collect(),
                34963,
            );
            accessors.push(json!({
                "bufferView": index_view, "componentType": 5125,
                "count": primitive.indices.len(), "type": "SCALAR"
            }));
            let indices = accessors.len() - 1;
            let material = materials
                .iter()
                .position(|m| m == material)
                .unwrap_or_else(|| {
                    materials.push(material);
                    materials.len() - 1
                });
            gltf_primitives.push(json!({
                "attributes": { "POSITION": position, "NORMAL": normal, "TANGENT": tangent, "TEXCOORD_0": uv },
                "indices": indices,
                "material": material,
            }));
        }
        gltf_meshes.push(json!({ "name": name, "primitives": gltf_primitives }));
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let nodes: Vec<Value> = meshes
        .iter()
        .enumerate()
        .map(|(index, (name, ..))| json!({ "name": name, "mesh": index }))
        .collect();
    let document = json!({
        "asset": { "version": "2.0", "generator": "rowplay-viewmodel course_mesh" },
        "scene": 0,
        "scenes": [{ "nodes": (0..nodes.len()).collect::<Vec<_>>() }],
        "nodes": nodes,
        "meshes": gltf_meshes,
        "materials": materials.iter().map(|name| json!({ "name": name })).collect::<Vec<_>>(),
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{ "byteLength": bin.len() }],
    });
    let mut text = serde_json::to_vec(&document).expect("serialise the glTF");
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let total = 12 + 8 + text.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend(u32::try_from(total).expect("a small GLB").to_le_bytes());
    out.extend(
        u32::try_from(text.len())
            .expect("a small GLB")
            .to_le_bytes(),
    );
    out.extend(b"JSON");
    out.extend(text);
    out.extend(u32::try_from(bin.len()).expect("a small GLB").to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(bin);
    out
}

/// Panics if a triangle of `primitive` does not face `+y`.
#[cfg(test)]
pub(super) fn assert_faces_up(primitive: &Primitive) {
    for triangle in primitive.indices.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|i| primitive.positions[triangle[i] as usize]);
        let e1 = [b[0] - a[0], b[2] - a[2]];
        let e2 = [c[0] - a[0], c[2] - a[2]];
        // The y of (b − a) × (c − a).
        assert!(e1[1] * e2[0] - e1[0] * e2[1] > 0.0, "a triangle faces down");
    }
}
