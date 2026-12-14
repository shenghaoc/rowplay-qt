// SPDX-License-Identifier: GPL-3.0-or-later
//! The SkiErg course layer: the snow ring, the two packed lanes with their
//! grooves, the comb marks and the gates.
//!
//! No rulebook gives these, thus the layout is the web's
//! (`addSkierCourseDetails`). The ring lies between the baked venue's
//! `innerR` (22 m) and `outerR` (34 m). Each rider has a packed lane with one
//! pair of grooves. The lanes touch the snow and do not overlap each other,
//! thus they need no transparency.
//!
//! The build script writes the course as one GLB mesh for each tier
//! ([`course_glb`]), which `balsam` converts, and the comb marks and the gates
//! as instance tables for each tier ([`comb_table`], [`gate_table`]) of Qt's
//! `#Cube`.
//!
//! The authored environment (`ski-environment.blend`) stands around the
//! course. Its exporter examines it against [`environment_contract`].

use std::f64::consts::TAU;

use rowplay_core::replay::quality::RenderQuality;

use super::course::{GHOST_LOOP_RADIUS, LIVE_LOOP_RADIUS};
use super::course_mesh::{Mesh, Placement, Primitive, Tiling, glb, instance_table};

/// The inside edge of the course (the venue's `innerR`), in metres.
pub const INSIDE_EDGE: f64 = 22.0;
/// The outside edge of the course (the venue's `outerR`), in metres.
pub const OUTSIDE_EDGE: f64 = 34.0;
/// The snow goes to this radius, where the venue's apron starts.
pub const APRON_EDGE: f64 = 34.2;
/// The width of one edge line, in metres.
pub const EDGE_WIDTH: f64 = 0.07;
/// The width of one packed lane, in metres.
pub const LANE_WIDTH: f64 = 0.38;
/// The distance from a rider's line to each groove's centre, in metres.
pub const GROOVE_OFFSET: f64 = rowplay_core::replay::ski_equipment::TRACK_SPACING / 2.0;
/// The width of one groove, in metres.
pub const GROOVE_WIDTH: f64 = 0.052;
/// The height of the snow, in metres. The venue's surfaces and the course
/// layer from below: the stadium field (0), this snow, the start chute
/// (0.015), the lanes, the comb marks, the floodlight pools (0.045). The scene
/// moves the field and the chute to these heights
/// ([`super::venue_runtime::venue_offset_y`]).
pub const SNOW_LIFT: f64 = 0.010;
/// The height of the lanes and the edge lines, in metres. The skis have their
/// base 1 mm above this height (`anchors::SKI_ANCHOR`).
pub const LANE_LIFT: f64 = 0.020;
/// The height of the comb marks, in metres.
pub const COMB_LIFT: f64 = 0.024;
/// The size of one UV tile across the course, in metres. The scene puts no
/// map on the course.
pub const SNOW_TILE: f64 = 3.0;
/// The length of one comb mark across the course, and its width, in metres.
pub const COMB_SIZE: [f64; 2] = [OUTSIDE_EDGE - INSIDE_EDGE - 1.88 + 0.044, 0.044];
/// The size of one gate: along the lap, up and across the lap, in metres.
pub const GATE_SIZE: [f64; 3] = [0.55, 0.07, 0.18];
/// The radius of the gates.
pub const GATE_RADIUS: f64 = OUTSIDE_EDGE - 0.48;
/// The two course sectors that hold the gates, as `(start, span)` in degrees
/// of lap angle. The gates go into the two sectors in turn.
pub const GATE_SECTORS: [(f64, f64); 2] = [(-18.0, 44.0), (174.0, 46.0)];
/// The edge of Qt's `#Cube`, in metres at a scale of 1.
const CUBE_EDGE: f64 = 100.0;

/// The materials of the course mesh, in the order of its primitives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    /// The groomed snow.
    Snow,
    /// The packed snow of a lane.
    Packed,
    /// The grooves.
    Groove,
    /// The two edge lines.
    Edge,
}

impl Paint {
    /// Every paint, in the order of the mesh's primitives.
    pub const ALL: [Paint; 4] = [Paint::Snow, Paint::Packed, Paint::Groove, Paint::Edge];

    /// The material name in the GLB.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Paint::Snow => "snow",
            Paint::Packed => "packed",
            Paint::Groove => "groove",
            Paint::Edge => "edge",
        }
    }
}

/// One ring of the course, from `inner` to `outer` metres from the centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strip {
    /// The material.
    pub paint: Paint,
    /// The inner radius, in metres.
    pub inner: f64,
    /// The outer radius, in metres.
    pub outer: f64,
    /// The height, in metres.
    pub lift: f64,
}

/// The rings of the course, from the infield out: the snow, then the lines on
/// it.
#[must_use]
pub fn strips() -> Vec<Strip> {
    let strip = |paint, inner, outer| Strip {
        paint,
        inner,
        outer,
        lift: LANE_LIFT,
    };
    let edge = |radius: f64| {
        strip(
            Paint::Edge,
            radius - EDGE_WIDTH / 2.0,
            radius + EDGE_WIDTH / 2.0,
        )
    };
    let mut strips = vec![
        Strip {
            paint: Paint::Snow,
            inner: INSIDE_EDGE,
            outer: APRON_EDGE,
            lift: SNOW_LIFT,
        },
        edge(INSIDE_EDGE),
    ];
    for rider in [GHOST_LOOP_RADIUS, LIVE_LOOP_RADIUS] {
        let mut from = rider - LANE_WIDTH / 2.0;
        for groove in [rider - GROOVE_OFFSET, rider + GROOVE_OFFSET] {
            let (inner, outer) = (groove - GROOVE_WIDTH / 2.0, groove + GROOVE_WIDTH / 2.0);
            strips.push(strip(Paint::Packed, from, inner));
            strips.push(strip(Paint::Groove, inner, outer));
            from = outer;
        }
        strips.push(strip(Paint::Packed, from, rider + LANE_WIDTH / 2.0));
    }
    strips.push(edge(OUTSIDE_EDGE));
    strips
}

/// The course mesh with `segments` steps around the lap: one primitive for
/// each [`Paint`], in [`Paint::ALL`] order.
#[must_use]
pub fn course_mesh(segments: u16) -> Vec<Primitive> {
    let tiling = Tiling::new(INSIDE_EDGE, (INSIDE_EDGE + OUTSIDE_EDGE) / 2.0, SNOW_TILE);
    let mut primitives = vec![Primitive::default(); Paint::ALL.len()];
    for strip in strips() {
        let slot = Paint::ALL
            .iter()
            .position(|p| *p == strip.paint)
            .expect("a paint");
        primitives[slot].ring([strip.inner, strip.outer], strip.lift, segments, tiling);
    }
    primitives
}

/// The course GLB: one mesh for each `(name, segments)` entry.
#[must_use]
pub fn course_glb(tiers: &[(&str, u16)]) -> Vec<u8> {
    let names = Paint::ALL.map(Paint::name);
    let courses: Vec<(&str, Vec<Primitive>)> = tiers
        .iter()
        .map(|(name, segments)| (*name, course_mesh(*segments)))
        .collect();
    let meshes: Vec<Mesh> = courses
        .iter()
        .map(|(name, primitives)| (*name, primitives.as_slice(), names.as_slice()))
        .collect();
    glb(&meshes)
}

/// The instance table of `count` comb marks, evenly spaced on the middle of
/// the course, across the lap.
#[must_use]
pub fn comb_table(count: u16) -> String {
    let [length, width] = COMB_SIZE;
    instance_table((0..count).map(|index| Placement {
        radius: (INSIDE_EDGE + OUTSIDE_EDGE) / 2.0,
        angle: f64::from(index) / f64::from(count) * TAU,
        lift: COMB_LIFT,
        // The long side is `x`, which a quarter turn points at the centre.
        turn: -90.0,
        // A comb mark is paint, thus it has almost no height.
        scale: [length / CUBE_EDGE, 0.001 / CUBE_EDGE, width / CUBE_EDGE],
    }))
}

/// The lap angles of `count` gates, in degrees.
#[must_use]
pub fn gate_angles(count: u16) -> Vec<f64> {
    (0..count)
        .map(|index| {
            let (start, span) = GATE_SECTORS[usize::from(index % 2)];
            start + (f64::from(index) + 0.5) / f64::from(count) * span
        })
        .collect()
}

/// The instance table of `count` gates on [`GATE_RADIUS`], standing on the
/// snow.
#[must_use]
pub fn gate_table(count: u16) -> String {
    let [along, up, across] = GATE_SIZE;
    instance_table(gate_angles(count).into_iter().map(|degrees| Placement {
        radius: GATE_RADIUS,
        angle: degrees.to_radians(),
        lift: SNOW_LIFT + up / 2.0,
        turn: 0.0,
        scale: [along / CUBE_EDGE, up / CUBE_EDGE, across / CUBE_EDGE],
    }))
}

/// The facts of the course that the authored SkiErg environment must agree
/// with: the snow edge and its height, and the gates of each tier.
/// `cargo xtask blender` gives them to
/// `tools/blender/export_ski_environment.py`, which records them in the
/// `skiEnvironment` section of `MANIFEST.json`.
#[must_use]
pub fn environment_contract() -> serde_json::Value {
    let gates = |quality: RenderQuality| gate_angles(quality.budgets().snow_gate_count);
    serde_json::json!({
        "snowEdge": APRON_EDGE,
        "snowLift": SNOW_LIFT,
        "gateRadius": GATE_RADIUS,
        "gateSize": GATE_SIZE,
        "gates": {
            "low": gates(RenderQuality::Low),
            "medium": gates(RenderQuality::Medium),
            "high": gates(RenderQuality::High),
            "ultra": gates(RenderQuality::Ultra),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::super::course_mesh::assert_faces_up;
    use super::super::venue_runtime::venue_offset_y;
    use super::*;

    #[test]
    fn each_rider_has_a_packed_lane_with_two_grooves() {
        let strips = strips();
        for rider in [GHOST_LOOP_RADIUS, LIVE_LOOP_RADIUS] {
            let lane: Vec<_> = strips
                .iter()
                .filter(|s| (s.inner - rider).abs() < 1.0 && s.lift == LANE_LIFT)
                .collect();
            assert!((lane[0].inner - (rider - LANE_WIDTH / 2.0)).abs() < 1e-12);
            assert!((lane[lane.len() - 1].outer - (rider + LANE_WIDTH / 2.0)).abs() < 1e-12);
            // Packed, groove, packed, groove, packed: no gap and no overlap.
            for pair in lane.windows(2) {
                assert!((pair[0].outer - pair[1].inner).abs() < 1e-12);
            }
            let grooves: Vec<_> = lane
                .iter()
                .filter(|s| s.paint == Paint::Groove)
                .map(|s| (s.inner + s.outer) / 2.0 - rider)
                .collect();
            assert_eq!(grooves.len(), 2);
            assert!((grooves[0] + GROOVE_OFFSET).abs() < 1e-12);
            assert!((grooves[1] - GROOVE_OFFSET).abs() < 1e-12);
        }
    }

    #[test]
    fn the_course_faces_up() {
        let primitives = course_mesh(48);
        assert_eq!(primitives.len(), Paint::ALL.len());
        for primitive in &primitives {
            assert!(!primitive.indices.is_empty());
            assert_faces_up(primitive);
        }
    }

    #[test]
    fn the_gates_go_into_the_two_sectors_in_turn() {
        let angles = gate_angles(4);
        for (index, angle) in angles.iter().enumerate() {
            let (start, span) = GATE_SECTORS[index % 2];
            assert!(*angle > start && *angle < start + span, "{angle}");
        }
        assert!((angles[0] - (-18.0 + 44.0 / 8.0)).abs() < 1e-12);
        assert_eq!(gate_table(10).matches("<Instance ").count(), 10);
        assert_eq!(comb_table(36).matches("<Instance ").count(), 36);
    }

    /// The venue's surfaces and the course lie in this order, from below.
    #[test]
    fn the_venue_surfaces_and_the_course_do_not_cross() {
        let moved = |name: &str, lift: f64| lift + f64::from(venue_offset_y(name));
        let field = moved("environment:skierg:stadium-field", 0.02);
        let chute = moved("environment:skierg:start-chute", 0.05);
        let heights = [field, SNOW_LIFT, chute, LANE_LIFT, COMB_LIFT, 0.045];
        assert!(heights.is_sorted_by(|a, b| a + 1e-4 < *b), "{heights:?}");
    }

    /// The exporter examined the committed environment against this course.
    /// If this test fails, run `cargo xtask blender ski-environment`.
    #[test]
    fn the_authored_environment_agrees_with_the_course() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/replay/authored/MANIFEST.json");
        let text = std::fs::read_to_string(&path).expect("read the authored manifest");
        let manifest: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(manifest["skiEnvironment"]["course"], environment_contract());
    }

    /// The venue contracts place the course where this module draws it.
    #[test]
    fn the_venue_radii_agree() {
        let venues =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/replay/venues");
        for tier in ["low", "medium", "high", "ultra"] {
            let path = venues.join(format!("rowplay-venue-skierg-{tier}.json"));
            let text = std::fs::read_to_string(&path).expect("read the ski venue contract");
            let contract: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(contract["innerR"].as_f64(), Some(INSIDE_EDGE), "{tier}");
            assert_eq!(contract["outerR"].as_f64(), Some(OUTSIDE_EDGE), "{tier}");
        }
    }
}
