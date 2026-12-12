// SPDX-License-Identifier: GPL-3.0-or-later
//! The BikeErg course layer: the timber track and its markings.
//!
//! The track is the ring between the baked venue's `innerR` (22 m) and
//! `outerR` (34 m). `innerR` is the inside edge of the track in the UCI
//! sense (UCI Regulations Part 3, Arts. 3.6.070 to 3.6.084). The blue band
//! lies inside that edge, on the side of the infield, so the riders' lines
//! keep the full 12 m of timber. The UCI distances are absolute, thus the
//! markings keep their real sizes on a track that is wider than a real one.
//!
//! The build script writes the track as one GLB mesh for each tier
//! ([`track_glb`]), which `balsam` converts, and the lane dashes as one
//! instance table for each tier ([`dash_table`]). The scene reads these
//! files and runs no geometry code.
//!
//! Every mesh lies in the plane `y = 0`, with `+y` up. A point at lap
//! distance `m` on radius `r` is `(r·sin a, 0, r·cos a)`, with
//! `a = m / 1000 · 2π`, as for the riders ([`super::course`]).

use std::f64::consts::TAU;
use std::fmt::Write as _;

use super::course::{COURSE_LOOP_METERS, GHOST_LOOP_RADIUS, LIVE_LOOP_RADIUS};

/// The inside edge of the track (the venue's `innerR`), in metres.
pub const INSIDE_EDGE: f64 = 22.0;
/// The outside edge of the track (the venue's `outerR`), in metres.
pub const OUTSIDE_EDGE: f64 = 34.0;
/// The width of the track, in metres.
pub const TRACK_WIDTH: f64 = OUTSIDE_EDGE - INSIDE_EDGE;
/// The blue band: 10 % of the track width (Art. 3.6.071), inside the
/// inside edge.
pub const BLUE_BAND_WIDTH: f64 = TRACK_WIDTH * 0.1;
/// The width of the longitudinal lines (Art. 3.6.078).
pub const LONGITUDINAL_LINE_WIDTH: f64 = 0.05;
/// The width of the perpendicular lines (Art. 3.6.078).
pub const PERPENDICULAR_LINE_WIDTH: f64 = 0.04;
/// The measuring line: its inside edge is 20 cm from the inside edge of
/// the track (Art. 3.6.079).
pub const MEASURING_LINE: f64 = 0.20;
/// The sprinters' line: its inner edge is 85 cm from the inside edge of
/// the track (Art. 3.6.080).
pub const SPRINTERS_LINE: f64 = 0.85;
/// The stayers' line: its inner edge is one third of the track width or
/// 2.45 m from the inside edge, the larger value (Art. 3.6.081).
pub const STAYERS_LINE: f64 = if TRACK_WIDTH / 3.0 > 2.45 {
    TRACK_WIDTH / 3.0
} else {
    2.45
};
/// The white band of the finish line (Art. 3.6.082).
pub const FINISH_BAND_WIDTH: f64 = 0.72;
/// The light band between the outside edge and the venue's track boards
/// (`environment:bike:track-boards-inner` starts at `outerR + 0.15`).
pub const OUTSIDE_TRIM: f64 = 0.15;
/// The lap distance of the finish line, in metres. The finish line is
/// under the venue's finish gantry, at 2° on the lap.
pub const FINISH_METRES: f64 = COURSE_LOOP_METERS * 2.0 / 360.0;
/// The lap distance of the 200 metre line (Art. 3.6.083).
pub const TWO_HUNDRED_METRES: f64 = FINISH_METRES - 200.0;
/// The lap distance of the first pursuit line (Art. 3.6.084). A circle has
/// no straights, thus the pursuit lines are 50 m of lap before the finish
/// and half a lap from it, as the home straight's midpoint is a little
/// before the finish on a real track.
pub const PURSUIT_METRES: [f64; 2] = [
    FINISH_METRES - 50.0,
    FINISH_METRES - 50.0 + COURSE_LOOP_METERS / 2.0,
];
/// The radius of the lane dashes: halfway between the two riders' lines.
pub const DASH_RADIUS: f64 = (GHOST_LOOP_RADIUS + LIVE_LOOP_RADIUS) / 2.0;
/// The size of one lane dash, across and along the lap, in metres.
pub const DASH_SIZE: [f64; 2] = [0.14, 1.7];
/// The height of the paint on the timber, in metres. The perpendicular
/// lines cross the longitudinal lines; the black finish line lies on its
/// white band.
pub const PAINT_LIFT: [f64; 2] = [0.01, 0.02];
/// The size of one plank texture tile across the track, in metres.
pub const PLANK_TILE: f64 = 1.5;

/// The materials of the track mesh, in the order of its primitives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    /// The bare timber.
    Timber,
    /// The sky-blue band.
    BlueBand,
    /// The measuring line and the finish line.
    Black,
    /// The sprinters' line and the pursuit lines.
    Red,
    /// The stayers' line and the lane dashes.
    Blue,
    /// The finish band, the 200 metre line and the outside trim.
    White,
}

impl Paint {
    /// Every paint, in the order of the mesh's primitives.
    pub const ALL: [Paint; 6] = [
        Paint::Timber,
        Paint::BlueBand,
        Paint::Black,
        Paint::Red,
        Paint::Blue,
        Paint::White,
    ];

    /// The material name in the GLB.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Paint::Timber => "timber",
            Paint::BlueBand => "blue-band",
            Paint::Black => "black",
            Paint::Red => "red",
            Paint::Blue => "blue",
            Paint::White => "white",
        }
    }
}

/// One ring of the track, from `inner` to `outer` metres from the centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strip {
    /// The material.
    pub paint: Paint,
    /// The inner radius, in metres.
    pub inner: f64,
    /// The outer radius, in metres.
    pub outer: f64,
}

/// The rings of the track, from the infield out. They touch and do not
/// overlap, thus the longitudinal lines are flush with the timber.
#[must_use]
pub fn strips() -> Vec<Strip> {
    let line = |paint, offset: f64| Strip {
        paint,
        inner: INSIDE_EDGE + offset,
        outer: INSIDE_EDGE + offset + LONGITUDINAL_LINE_WIDTH,
    };
    let lines = [
        line(Paint::Black, MEASURING_LINE),
        line(Paint::Red, SPRINTERS_LINE),
        line(Paint::Blue, STAYERS_LINE),
    ];
    let mut strips = vec![Strip {
        paint: Paint::BlueBand,
        inner: INSIDE_EDGE - BLUE_BAND_WIDTH,
        outer: INSIDE_EDGE,
    }];
    let mut edge = INSIDE_EDGE;
    for painted in lines {
        strips.push(Strip {
            paint: Paint::Timber,
            inner: edge,
            outer: painted.inner,
        });
        strips.push(painted);
        edge = painted.outer;
    }
    strips.push(Strip {
        paint: Paint::Timber,
        inner: edge,
        outer: OUTSIDE_EDGE,
    });
    strips.push(Strip {
        paint: Paint::White,
        inner: OUTSIDE_EDGE,
        outer: OUTSIDE_EDGE + OUTSIDE_TRIM,
    });
    strips
}

/// One line across the track.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    /// The material.
    pub paint: Paint,
    /// The lap distance of the line's centre, in metres.
    pub metres: f64,
    /// The inner and outer radius, in metres.
    pub span: [f64; 2],
    /// The width along the lap, in metres.
    pub width: f64,
    /// The height above the timber, in metres.
    pub lift: f64,
}

/// The lines across the track (Arts. 3.6.082 to 3.6.084).
#[must_use]
pub fn marks() -> Vec<Mark> {
    let across = [INSIDE_EDGE, OUTSIDE_EDGE];
    let mut marks = vec![
        Mark {
            paint: Paint::White,
            metres: FINISH_METRES,
            span: across,
            width: FINISH_BAND_WIDTH,
            lift: PAINT_LIFT[0],
        },
        Mark {
            paint: Paint::Black,
            metres: FINISH_METRES,
            span: across,
            width: PERPENDICULAR_LINE_WIDTH,
            lift: PAINT_LIFT[1],
        },
        Mark {
            paint: Paint::White,
            metres: TWO_HUNDRED_METRES,
            span: across,
            width: PERPENDICULAR_LINE_WIDTH,
            lift: PAINT_LIFT[0],
        },
    ];
    // Half the track width, from the inside edge.
    for metres in PURSUIT_METRES {
        marks.push(Mark {
            paint: Paint::Red,
            metres,
            span: [INSIDE_EDGE, INSIDE_EDGE + TRACK_WIDTH / 2.0],
            width: PERPENDICULAR_LINE_WIDTH,
            lift: PAINT_LIFT[0],
        });
    }
    marks
}

/// The vertices and triangles of one material.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Primitive {
    /// Positions, in metres.
    pub positions: Vec<[f32; 3]>,
    /// The tangents: the direction of `+u`, with the handedness in `w`.
    pub tangents: Vec<[f32; 4]>,
    /// Texture coordinates: `u` across the track, `v` along the lap.
    pub uvs: Vec<[f32; 2]>,
    /// Counter-clockwise triangles, seen from `+y`.
    pub indices: Vec<u32>,
}

impl Primitive {
    fn vertex(&mut self, radius: f64, angle: f64, along: f64, lift: f64, v_repeats: f64) -> u32 {
        let index = u32::try_from(self.positions.len()).expect("a small mesh");
        let (sin, cos) = angle.sin_cos();
        let (tx, tz) = (cos, -sin);
        let x = radius * sin + along * tx;
        let z = radius * cos + along * tz;
        self.positions.push([x as f32, lift as f32, z as f32]);
        self.tangents.push([sin as f32, 0.0, cos as f32, 1.0]);
        // The plank texture: its boards run along `v`.
        let u = (radius - INSIDE_EDGE) / PLANK_TILE;
        let v = (angle / TAU + along / (TAU * radius)) * v_repeats;
        self.uvs.push([u as f32, v as f32]);
        index
    }

    fn quad(&mut self, [a, b, c, d]: [u32; 4]) {
        // a and b on the inner side, c and d on the outer side, b and d
        // ahead on the lap.
        self.indices.extend([a, c, b, c, d, b]);
    }
}

/// The plank tiles along one lap: square tiles on the middle of the track.
fn v_repeats() -> f64 {
    (TAU * (INSIDE_EDGE + OUTSIDE_EDGE) / 2.0 / PLANK_TILE).round()
}

/// The track mesh with `segments` steps around the lap: one primitive for
/// each [`Paint`], in [`Paint::ALL`] order.
#[must_use]
pub fn track_mesh(segments: u16) -> Vec<Primitive> {
    let v_repeats = v_repeats();
    let mut primitives = vec![Primitive::default(); Paint::ALL.len()];
    let slot = |paint: Paint| {
        Paint::ALL
            .iter()
            .position(|p| *p == paint)
            .expect("a paint")
    };
    for strip in strips() {
        let primitive = &mut primitives[slot(strip.paint)];
        let mut previous = None;
        for step in 0..=segments {
            let angle = f64::from(step) / f64::from(segments) * TAU;
            let inner = primitive.vertex(strip.inner, angle, 0.0, 0.0, v_repeats);
            let outer = primitive.vertex(strip.outer, angle, 0.0, 0.0, v_repeats);
            if let Some((a, c)) = previous {
                primitive.quad([a, inner, c, outer]);
            }
            previous = Some((inner, outer));
        }
    }
    for mark in marks() {
        let primitive = &mut primitives[slot(mark.paint)];
        let angle = mark.metres / COURSE_LOOP_METERS * TAU;
        let half = mark.width / 2.0;
        let [inner, outer] = mark.span;
        let a = primitive.vertex(inner, angle, -half, mark.lift, v_repeats);
        let b = primitive.vertex(inner, angle, half, mark.lift, v_repeats);
        let c = primitive.vertex(outer, angle, -half, mark.lift, v_repeats);
        let d = primitive.vertex(outer, angle, half, mark.lift, v_repeats);
        primitive.quad([a, b, c, d]);
    }
    primitives
}

/// The lane dash: a unit square in the plane `y = 0`, centred on the
/// origin, which the instance table scales and turns.
#[must_use]
pub fn dash_mesh() -> Primitive {
    let mut dash = Primitive::default();
    for [x, z] in [[-0.5, -0.5], [0.5, -0.5], [-0.5, 0.5], [0.5, 0.5]] {
        dash.positions.push([x, 0.0, z]);
        dash.tangents.push([1.0, 0.0, 0.0, 1.0]);
        dash.uvs.push([x + 0.5, z + 0.5]);
    }
    // a and b on -z, b and d toward +x: the same winding as the track.
    dash.quad([0, 1, 2, 3]);
    dash
}

/// The instance table of `count` lane dashes, evenly spaced on
/// [`DASH_RADIUS`], in the XML that Qt's `instancer` reads.
#[must_use]
pub fn dash_table(count: u16) -> String {
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<InstanceTable>\n");
    for index in 0..count {
        let angle = f64::from(index) / f64::from(count) * TAU;
        let (sin, cos) = angle.sin_cos();
        // A turn of θ about +y takes +z to (sin θ, 0, cos θ): the lap's
        // tangent is a quarter turn past the radius.
        writeln!(
            xml,
            "<Instance position=\"{:.6} {} {:.6}\" eulerRotation=\"0 {:.6} 0\" scale=\"{} 1 {}\"/>",
            DASH_RADIUS * sin,
            PAINT_LIFT[0],
            DASH_RADIUS * cos,
            angle.to_degrees() + 90.0,
            DASH_SIZE[0],
            DASH_SIZE[1],
        )
        .expect("format an instance");
    }
    xml.push_str("</InstanceTable>\n");
    xml
}

/// A GLB that holds one mesh for each `(name, primitives, materials)`
/// entry, each on its own node. All normals are `+y`.
#[must_use]
pub fn glb(meshes: &[(&str, &[Primitive], &[&str])]) -> Vec<u8> {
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
        "asset": { "version": "2.0", "generator": "rowplay-viewmodel velodrome" },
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

/// The track GLB: one mesh for each `(name, segments)` entry, and the lane
/// dash as `dash`.
#[must_use]
pub fn track_glb(tiers: &[(&str, u16)]) -> Vec<u8> {
    let names = Paint::ALL.map(Paint::name);
    let tracks: Vec<(&str, Vec<Primitive>)> = tiers
        .iter()
        .map(|(name, segments)| (*name, track_mesh(*segments)))
        .collect();
    let dash = [dash_mesh()];
    let blue = [Paint::Blue.name()];
    let mut meshes: Vec<(&str, &[Primitive], &[&str])> = tracks
        .iter()
        .map(|(name, primitives)| (*name, primitives.as_slice(), names.as_slice()))
        .collect();
    meshes.push(("dash", &dash, &blue));
    glb(&meshes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_uci_distances_hold_on_this_track() {
        assert!((TRACK_WIDTH - 12.0).abs() < 1e-12);
        assert!((BLUE_BAND_WIDTH - 1.2).abs() < 1e-12);
        // One third of 12 m is more than 2.45 m: the stayers' line lies on
        // the comparison rider's line.
        assert!((STAYERS_LINE - 4.0).abs() < 1e-12);
        assert!((INSIDE_EDGE + STAYERS_LINE - GHOST_LOOP_RADIUS).abs() < 1e-12);
        let strips = strips();
        let line = |paint| {
            strips
                .iter()
                .find(|strip| strip.paint == paint)
                .map(|strip| (strip.inner - INSIDE_EDGE, strip.outer - strip.inner))
                .expect("a line")
        };
        for (paint, offset) in [
            (Paint::Black, MEASURING_LINE),
            (Paint::Red, SPRINTERS_LINE),
            (Paint::Blue, STAYERS_LINE),
        ] {
            let (inner, width) = line(paint);
            assert!((inner - offset).abs() < 1e-12, "{paint:?}");
            assert!((width - LONGITUDINAL_LINE_WIDTH).abs() < 1e-12, "{paint:?}");
        }
    }

    #[test]
    fn the_strips_tile_the_ring_without_overlap() {
        let strips = strips();
        for pair in strips.windows(2) {
            assert!((pair[0].outer - pair[1].inner).abs() < 1e-12);
            assert!(pair[0].inner < pair[0].outer);
        }
        assert!((strips[0].inner - (INSIDE_EDGE - BLUE_BAND_WIDTH)).abs() < 1e-12);
        assert!((strips[strips.len() - 1].outer - (OUTSIDE_EDGE + OUTSIDE_TRIM)).abs() < 1e-12);
    }

    #[test]
    fn the_marks_sit_where_the_rules_put_them() {
        let marks = marks();
        let finish: Vec<_> = marks.iter().filter(|m| m.metres == FINISH_METRES).collect();
        assert_eq!(finish.len(), 2);
        assert!(
            finish
                .iter()
                .any(|m| m.paint == Paint::White && m.width == 0.72)
        );
        assert!(
            finish
                .iter()
                .any(|m| m.paint == Paint::Black && m.width == 0.04)
        );
        assert!((FINISH_METRES - TWO_HUNDRED_METRES - 200.0).abs() < 1e-12);
        let pursuit: Vec<_> = marks.iter().filter(|m| m.paint == Paint::Red).collect();
        assert_eq!(pursuit.len(), 2);
        assert!((pursuit[1].metres - pursuit[0].metres - 500.0).abs() < 1e-12);
        for mark in pursuit {
            assert!((mark.span[1] - mark.span[0] - TRACK_WIDTH / 2.0).abs() < 1e-12);
        }
    }

    #[test]
    fn the_track_faces_up_and_its_planks_follow_the_lap() {
        let primitives = track_mesh(48);
        assert_eq!(primitives.len(), Paint::ALL.len());
        for primitive in primitives.iter().chain([&dash_mesh()]) {
            for triangle in primitive.indices.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|i| primitive.positions[triangle[i] as usize]);
                let e1 = [b[0] - a[0], b[2] - a[2]];
                let e2 = [c[0] - a[0], c[2] - a[2]];
                // The y of (b − a) × (c − a).
                assert!(e1[1] * e2[0] - e1[0] * e2[1] > 0.0, "a triangle faces down");
            }
        }
        // Along one radius, v is constant and u grows outward.
        let timber = &primitives[0];
        assert!((timber.uvs[0][1] - timber.uvs[1][1]).abs() < 1e-6);
        assert!(timber.uvs[1][0] > timber.uvs[0][0]);
        // One lap is a whole number of tiles, thus the seam is invisible.
        let last = timber.uvs[2 * 48];
        assert!((last[1] - v_repeats() as f32).abs() < 1e-3);
    }

    #[test]
    fn the_dash_table_spaces_its_dashes_evenly() {
        let table = dash_table(18);
        assert_eq!(table.matches("<Instance ").count(), 18);
        assert!(table.contains(&format!("position=\"0.000000 0.01 {DASH_RADIUS:.6}\"")));
        assert!(table.contains("eulerRotation=\"0 90.000000 0\""));
    }

    #[test]
    fn the_glb_is_well_formed() {
        let bytes = track_glb(&[("track-low", 48)]);
        assert_eq!(&bytes[0..4], b"glTF");
        let total = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        assert_eq!(total, bytes.len());
        let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let document: serde_json::Value = serde_json::from_slice(&bytes[20..20 + length]).unwrap();
        assert_eq!(
            document["meshes"][0]["primitives"]
                .as_array()
                .unwrap()
                .len(),
            6
        );
        assert_eq!(document["meshes"][1]["name"], "dash");
        assert_eq!(document["materials"].as_array().unwrap().len(), 6);
    }

    /// The venue contracts place the track where this module draws it.
    #[test]
    fn the_venue_radii_agree() {
        let venues =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/replay/venues");
        for tier in ["low", "medium", "high", "ultra"] {
            let path = venues.join(format!("rowplay-venue-bike-{tier}.json"));
            let text = std::fs::read_to_string(&path).expect("read the bike venue contract");
            let contract: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(contract["innerR"].as_f64(), Some(INSIDE_EDGE), "{tier}");
            assert_eq!(contract["outerR"].as_f64(), Some(OUTSIDE_EDGE), "{tier}");
        }
    }
}
