// SPDX-License-Identifier: GPL-3.0-or-later
//! The BikeErg velodrome: the route of the riders on the track.
//!
//! The velodrome is modelled in Blender (ADR 0016, ADR 0029):
//! `assets/replay/authored/velodrome.blend`. `tools/blender/export_velodrome.py`
//! writes `velodrome.glb`, which `build.rs` converts, and
//! `velodrome-line.json`: the inner and the outer edge of the track at each
//! column of the track mesh. This module compiles the line in, and
//! `build.rs` refuses a line and a GLB that are not one export
//! ([`check_line`]), thus the route and the track cannot drift apart.
//!
//! The track is a 250 m indoor track (UCI Regulations Part 3, Arts. 3.6.067
//! to 3.6.084; Stanoev, arXiv 2207.13556): two straights and two 180° bends
//! joined by transition curves, 7.5 m wide, banked 13° on the straights and
//! 45° in the bends. The surface is ruled across the track: a point at
//! `ruling` metres from the inner edge lies on the straight line from the
//! inner edge to the outer edge. The lap coordinate of a column is the
//! distance along the measuring line, thus the live rider, on that line,
//! moves one metre of the lap for each metre of the workout.
//!
//! The axes are those of the scene (`+y` up). At lap 0 the rider is on the
//! middle of the home straight, at `+z`, and rides toward `+x`, as on the
//! loop of [`super::course`].

use std::sync::OnceLock;

use super::environment::{Environment, validate_pack};
use super::glb::AssetError;

/// The length of the lap on the measuring line, in metres (Art. 3.6.068).
pub const LAP: f64 = 250.0;
/// The width of the track, in metres (Art. 3.6.070; the UCI page of the
/// Shanghai track gives 7.5 m).
pub const TRACK_WIDTH: f64 = 7.5;
/// The blue band: 10 % of the track width (Art. 3.6.071), inside the
/// inner edge.
pub const BLUE_BAND_WIDTH: f64 = TRACK_WIDTH * 0.1;
/// The level safety zone inside the blue band; with the blue band it is
/// 4 m (Art. 3.6.072).
pub const SAFETY_ZONE_WIDTH: f64 = 4.0 - BLUE_BAND_WIDTH;
/// The width of the longitudinal lines (Art. 3.6.078).
pub const LONGITUDINAL_LINE_WIDTH: f64 = 0.05;
/// The width of the lines across the track (Art. 3.6.078).
pub const PERPENDICULAR_LINE_WIDTH: f64 = 0.04;
/// The measuring line: its inner edge is 20 cm from the inner edge of the
/// track (Art. 3.6.079). The lap is measured on it.
pub const MEASURING_LINE: f64 = 0.20;
/// The sprinters' line: its inner edge is 85 cm from the inner edge of the
/// track (Art. 3.6.080).
pub const SPRINTERS_LINE: f64 = 0.85;
/// The stayers' line: its inner edge is one third of the track width or
/// 2.45 m from the inner edge, the larger value (Art. 3.6.081).
pub const STAYERS_LINE: f64 = if TRACK_WIDTH / 3.0 > 2.45 {
    TRACK_WIDTH / 3.0
} else {
    2.45
};
/// The white band under the finish line, along the lap (Art. 3.6.082).
pub const FINISH_BAND_WIDTH: f64 = 0.72;
/// The lap coordinate of the finish line, near the end of the home
/// straight (an estimate: the UCI rules do not fix it).
pub const FINISH_LAP: f64 = 8.0;
/// The lap coordinate of the 200 metre line (Art. 3.6.083).
pub const TWO_HUNDRED_LAP: f64 = FINISH_LAP + LAP - 200.0;
/// The lap coordinates of the pursuit lines, in the middle of the two
/// straights (Art. 3.6.084).
pub const PURSUIT_LAPS: [f64; 2] = [0.0, LAP / 2.0];

/// The across-track coordinate of the live rider: the measuring line.
pub const LIVE_RULING: f64 = MEASURING_LINE;
/// The across-track coordinate of the ghost: the stayers' line, outside
/// the live rider.
pub const GHOST_RULING: f64 = STAYERS_LINE;

/// The meshes of `velodrome.glb`, after the prefix `velodrome:`.
pub const MESHES: [&str; 9] = [
    "track", "infield", "wall", "tiers", "seats", "shell", "steel", "cases", "lamps",
];
/// The mesh without the baked light: the lenses of the floodlights.
pub const UNLIT_MESH: &str = "lamps";
/// The prefix of the meshes.
pub const PREFIX: &str = "velodrome:";

/// The depths of the haze of the hall, in metres: the track is at most
/// approximately 90 m from the camera and stays clear; the far walls and
/// the roof, up to approximately 165 m away, fade.
pub const FOG_NEAR: f64 = 72.0;
/// See [`FOG_NEAR`].
pub const FOG_FAR: f64 = 165.0;

/// The export of `velodrome.blend` (`export_velodrome.py`).
const LINE_JSON: &str = include_str!("../../../../assets/replay/authored/velodrome-line.json");

/// The two edges of the track at one column of the track mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Column {
    lap: f64,
    inner: [f64; 3],
    outer: [f64; 3],
}

fn columns() -> &'static [Column] {
    static COLUMNS: OnceLock<Vec<Column>> = OnceLock::new();
    COLUMNS
        .get_or_init(|| parse(LINE_JSON).expect("velodrome-line.json is the export of the source"))
}

/// The box of the hall, `(min, max)` in metres: the bounds of the shell
/// (the walls and the roof), from the export. It is the box of the hall
/// probe (`ReplayScene.qml`).
#[must_use]
pub fn hall_box() -> ([f64; 3], [f64; 3]) {
    static HALL: OnceLock<([f64; 3], [f64; 3])> = OnceLock::new();
    *HALL.get_or_init(|| {
        parse_hall(LINE_JSON).expect("velodrome-line.json is the export of the source")
    })
}

fn parse_hall(text: &str) -> Result<([f64; 3], [f64; 3]), String> {
    let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let corner = |key: &str| -> Result<[f64; 3], String> {
        let numbers: Option<Option<Vec<f64>>> = value["hall"][key]
            .as_array()
            .map(|array| array.iter().map(serde_json::Value::as_f64).collect());
        match numbers {
            Some(Some(numbers)) => match numbers.as_slice() {
                &[x, y, z] => Ok([x, y, z]),
                _ => Err(format!("the hall {key} is not three numbers")),
            },
            _ => Err(format!("the hall {key} is not three numbers")),
        }
    };
    Ok((corner("min")?, corner("max")?))
}

/// The distance in metres within which an edge of the line is a vertex of
/// the track mesh, and a face of the box of the hall a face of the box of
/// the shell. The export rounds the line and the box to the millimetre.
const LINE_TOLERANCE: f64 = 1e-3;

/// Examines `velodrome-line.json` against `velodrome.glb`, which one export
/// of `velodrome.blend` writes: the line parses, each edge of each column
/// is a vertex of the track mesh, and the box of the hall is the box of
/// the shell mesh. `build.rs` refuses a GLB and a line that do not agree,
/// thus a build cannot embed a line from another export, or a line that
/// does not parse.
///
/// # Errors
///
/// An [`AssetError`] names the first problem.
pub fn check_line(bytes: &[u8]) -> Result<(), AssetError> {
    check_pair(LINE_JSON, bytes)
}

fn check_pair(line: &str, bytes: &[u8]) -> Result<(), AssetError> {
    let refuse = |node: &str, reason: String| AssetError::Geometry {
        node: node.to_owned(),
        reason,
    };
    let columns = parse(line).map_err(|error| refuse("velodrome-line.json", error))?;
    let (hall_min, hall_max) =
        parse_hall(line).map_err(|error| refuse("velodrome-line.json", error))?;
    let glb = super::glb::read(bytes)?;
    let positions = |name: &str| -> Result<Vec<[f32; 3]>, AssetError> {
        let mesh = glb
            .document
            .meshes()
            .find(|mesh| mesh.name() == Some(name))
            .ok_or_else(|| refuse(name, "is absent".to_owned()))?;
        let mut positions = Vec::new();
        for primitive in mesh.primitives() {
            let read = primitive
                .get(&gltf::Semantic::Positions)
                .and_then(|accessor| super::glb::vec3s(&glb, &accessor))
                .ok_or_else(|| refuse(name, "has no readable positions".to_owned()))?;
            positions.extend(read);
        }
        Ok(positions)
    };
    let track = positions("velodrome:track")?;
    for column in &columns {
        for edge in [column.inner, column.outer] {
            let nearest = track
                .iter()
                .map(|v| {
                    (0..3)
                        .map(|i| (f64::from(v[i]) - edge[i]).powi(2))
                        .sum::<f64>()
                })
                .fold(f64::MAX, f64::min)
                .sqrt();
            if nearest > LINE_TOLERANCE {
                return Err(refuse(
                    "velodrome-line.json",
                    format!(
                        "an edge at lap {} is {nearest:.3} m from the track mesh: \
                         the line and the GLB are not one export",
                        column.lap
                    ),
                ));
            }
        }
    }
    let shell = positions("velodrome:shell")?;
    let mut worst = 0.0f64;
    for axis in 0..3 {
        let values = shell.iter().map(|v| f64::from(v[axis]));
        let low = values.clone().fold(f64::INFINITY, f64::min);
        let high = values.fold(f64::NEG_INFINITY, f64::max);
        worst = worst
            .max((low - hall_min[axis]).abs())
            .max((high - hall_max[axis]).abs());
    }
    if worst > LINE_TOLERANCE {
        return Err(refuse(
            "velodrome-line.json",
            format!(
                "the box of the hall is {worst:.3} m from the box of the shell mesh: \
                 the line and the GLB are not one export"
            ),
        ));
    }
    Ok(())
}

fn parse(text: &str) -> Result<Vec<Column>, String> {
    let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let point = |item: &serde_json::Value| -> Result<[f64; 3], String> {
        let array = item.as_array().ok_or("a point is not an array")?;
        match array.as_slice() {
            [x, y, z] => Ok([x, y, z].map(|v| v.as_f64().unwrap_or(f64::NAN))),
            _ => Err("a point has not three numbers".to_owned()),
        }
    };
    let mut columns = Vec::new();
    for column in value["columns"].as_array().ok_or("no columns")? {
        columns.push(Column {
            lap: column["lap"].as_f64().ok_or("a column has no lap")?,
            inner: point(&column["inner"])?,
            outer: point(&column["outer"])?,
        });
    }
    let ordered = columns.windows(2).all(|pair| pair[0].lap < pair[1].lap);
    let closed = columns.first().is_some_and(|first| first.lap == 0.0)
        && columns
            .last()
            .is_some_and(|last| (last.lap - LAP).abs() < 1e-3);
    if columns.len() < 16 || !ordered || !closed {
        return Err("the columns do not run in order from 0 to the lap".to_owned());
    }
    if value["trackWidth"].as_f64() != Some(TRACK_WIDTH)
        || value["measuringLine"].as_f64() != Some(MEASURING_LINE)
    {
        return Err("the track width or the measuring line differs from this module".to_owned());
    }
    Ok(columns)
}

/// A point of the route: the position, the direction of travel and the
/// banking.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackPoint {
    /// The position on the surface, in metres.
    pub position: [f64; 3],
    /// The unit direction of travel in the horizontal plane, `(x, z)`.
    pub tangent: [f64; 2],
    /// The banking across the track, in radians. A positive banking rises
    /// to the right of the direction of travel, thus the rider leans to the
    /// left, into the bend.
    pub bank: f64,
}

fn lerp(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// The edges of the track at a lap coordinate.
fn edges(lap: f64) -> ([f64; 3], [f64; 3]) {
    let columns = columns();
    let lap = lap.rem_euclid(LAP);
    let index = columns
        .partition_point(|column| column.lap <= lap)
        .clamp(1, columns.len() - 1);
    let (a, b) = (columns[index - 1], columns[index]);
    let t = ((lap - a.lap) / (b.lap - a.lap)).clamp(0.0, 1.0);
    (lerp(a.inner, b.inner, t), lerp(a.outer, b.outer, t))
}

/// The distance between two lap coordinates along the lap, the shorter way
/// around: at most half of [`LAP`]. A non-finite coordinate gives infinity.
#[must_use]
pub fn lap_gap(a: f64, b: f64) -> f64 {
    let difference = a - b;
    if !difference.is_finite() {
        return f64::INFINITY;
    }
    let forward = difference.rem_euclid(LAP);
    forward.min(LAP - forward)
}

/// The point of the surface at `lap` metres along the measuring line and
/// `ruling` metres from the inner edge of the track. A non-finite lap gives
/// the start.
#[must_use]
pub fn point(lap: f64, ruling: f64) -> TrackPoint {
    let lap = if lap.is_finite() { lap } else { 0.0 };
    let at = |at_lap: f64| {
        let (inner, outer) = edges(at_lap);
        lerp(inner, outer, ruling / TRACK_WIDTH)
    };
    let position = at(lap);
    let (behind, ahead) = (at(lap - 0.25), at(lap + 0.25));
    let (dx, dz) = (ahead[0] - behind[0], ahead[2] - behind[2]);
    let length = dx.hypot(dz).max(1e-9);
    let (inner, outer) = edges(lap);
    let across = (outer[0] - inner[0]).hypot(outer[2] - inner[2]);
    TrackPoint {
        position,
        tangent: [dx / length, dz / length],
        bank: (outer[1] - inner[1]).atan2(across),
    }
}

/// Examines `velodrome.glb`: one flat node for each of [`MESHES`], no
/// materials, texture coordinates on the track (the shader paints the
/// lines from them), and the baked light as the vertex colour of each mesh
/// but [`UNLIT_MESH`].
///
/// # Errors
///
/// An [`AssetError`] names the first problem.
pub fn validate(bytes: &[u8]) -> Result<Environment, AssetError> {
    let environment = validate_pack(bytes, PREFIX, &MESHES, &["POSITION", "NORMAL"])?;
    let glb = super::glb::read(bytes)?;
    let track = glb
        .document
        .meshes()
        .find(|mesh| mesh.name() == Some("velodrome:track"))
        .expect("validate_pack found the track");
    if track.primitives().any(|primitive| {
        !primitive
            .attributes()
            .any(|(semantic, _)| semantic == gltf::Semantic::TexCoords(0))
    }) {
        return Err(AssetError::Geometry {
            node: "velodrome:track".to_owned(),
            reason: "has no texture coordinates; the paint needs them".to_owned(),
        });
    }
    for mesh in glb.document.meshes() {
        let name = mesh.name().unwrap_or_default();
        let lit = mesh.primitives().all(|primitive| {
            primitive
                .attributes()
                .any(|(semantic, _)| semantic == gltf::Semantic::Colors(0))
        });
        if lit == (name == format!("{PREFIX}{UNLIT_MESH}")) {
            return Err(AssetError::Geometry {
                node: name.to_owned(),
                reason: if lit {
                    "has a vertex colour; the lamps are not in the bake".to_owned()
                } else {
                    "has no vertex colour; the hall has no light without it".to_owned()
                },
            });
        }
    }
    Ok(environment)
}

/// The lines of the track for `VelodromeTrack.qml`, in metres: across the
/// track from its inner edge, and along the lap. Also the box and the haze
/// of the hall and the emission of its floodlights.
#[must_use]
pub fn paint_json() -> serde_json::Value {
    serde_json::json!({
        "lap": LAP,
        "width": TRACK_WIDTH,
        "blueBand": BLUE_BAND_WIDTH,
        "line": LONGITUDINAL_LINE_WIDTH,
        "across": PERPENDICULAR_LINE_WIDTH,
        "measuring": MEASURING_LINE,
        "sprinters": SPRINTERS_LINE,
        "stayers": STAYERS_LINE,
        "finish": FINISH_LAP,
        "finishBand": FINISH_BAND_WIDTH,
        "twoHundred": TWO_HUNDRED_LAP,
        "pursuit": PURSUIT_LAPS,
        "hallMin": hall_box().0,
        "hallMax": hall_box().1,
        "fogNear": FOG_NEAR,
        "fogFar": FOG_FAR,
        "lampEmission": super::hall::lamp_emission(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn length(ruling: f64) -> f64 {
        let steps = 5_000;
        let mut total = 0.0;
        let mut last = point(0.0, ruling).position;
        for step in 1..=steps {
            let now = point(LAP * f64::from(step) / f64::from(steps), ruling).position;
            total += (0..3)
                .map(|i| (now[i] - last[i]).powi(2))
                .sum::<f64>()
                .sqrt();
            last = now;
        }
        total
    }

    #[test]
    fn the_measuring_line_is_one_lap_long() {
        // Art. 3.6.069: the lap is measured on the measuring line.
        assert!(
            (length(MEASURING_LINE) - LAP).abs() < 0.1,
            "{}",
            length(MEASURING_LINE)
        );
        assert!(length(STAYERS_LINE) > length(SPRINTERS_LINE));
    }

    #[test]
    fn the_lap_gap_takes_the_shorter_way_around() {
        assert_eq!(lap_gap(10.0, 40.0), 30.0);
        assert_eq!(lap_gap(40.0, 10.0), 30.0);
        // 230 m apart in workout metres is 20 m around the lap.
        assert_eq!(lap_gap(240.0, 10.0), 20.0);
        // Whole laps apart is together.
        assert_eq!(lap_gap(3.0 * LAP + 5.0, 5.0), 0.0);
        // The far side of the lap is half of it.
        assert_eq!(lap_gap(0.0, LAP / 2.0), LAP / 2.0);
        assert_eq!(lap_gap(f64::NAN, 5.0), f64::INFINITY);
        assert_eq!(lap_gap(f64::INFINITY, 5.0), f64::INFINITY);
    }

    #[test]
    fn the_lap_closes_and_starts_on_the_home_straight() {
        let start = point(0.0, LIVE_RULING);
        let end = point(LAP, LIVE_RULING);
        for i in 0..3 {
            assert!((start.position[i] - end.position[i]).abs() < 1e-6);
        }
        // +z of the centre, riding toward +x.
        assert!(start.position[2] > 20.0 && start.position[0].abs() < 1e-6);
        assert!((start.tangent[0] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_banking_is_that_of_a_250_m_track() {
        let banks: Vec<f64> = (0..250)
            .map(|lap| point(f64::from(lap), LIVE_RULING).bank.to_degrees())
            .collect();
        let (low, high) = banks
            .iter()
            .fold((f64::MAX, f64::MIN), |(l, h), &b| (l.min(b), h.max(b)));
        assert!((12.5..=13.5).contains(&low), "{low}");
        assert!((44.5..=45.5).contains(&high), "{high}");
        // The middle of each straight and of each bend.
        assert!((point(0.0, LIVE_RULING).bank.to_degrees() - 13.0).abs() < 0.5);
        assert!((point(LAP / 4.0, LIVE_RULING).bank.to_degrees() - 45.0).abs() < 0.5);
    }

    #[test]
    fn the_route_is_a_stadium_and_not_a_circle() {
        // The middle of a straight is nearer to the centre than the middle
        // of a bend.
        let straight = point(0.0, LIVE_RULING).position;
        let bend = point(LAP / 4.0, LIVE_RULING).position;
        let radius = |p: [f64; 3]| p[0].hypot(p[2]);
        assert!(radius(bend) - radius(straight) > 15.0);
        // The rider goes up the banking in the bend.
        assert!(bend[1] > straight[1] + 0.05);
    }

    #[test]
    fn a_wider_line_is_higher_on_the_banking() {
        let lap = LAP / 4.0;
        let (low, high) = (point(lap, LIVE_RULING), point(lap, GHOST_RULING));
        let rise = high.position[1] - low.position[1];
        assert!((rise - (GHOST_RULING - LIVE_RULING) * low.bank.sin()).abs() < 0.01);
    }

    #[test]
    fn the_hall_box_holds_the_track_and_the_roof() {
        let (min, max) = hall_box();
        assert!(min[1].abs() < 0.01, "the floor: {}", min[1]);
        assert!(max[1] > 15.0, "the roof: {}", max[1]);
        for column in columns() {
            for edge in [column.inner, column.outer] {
                assert!((0..3).all(|axis| edge[axis] > min[axis] && edge[axis] < max[axis]));
            }
        }
    }

    #[test]
    fn the_exported_glb_meets_its_contract() {
        let bytes = include_bytes!("../../../../assets/replay/authored/velodrome.glb");
        let environment = validate(bytes).expect("velodrome.glb");
        let total: u64 = environment.triangles.iter().map(|(_, count)| count).sum();
        assert!(total <= 60_000, "{total}");
    }

    #[test]
    fn the_line_lies_on_the_track_of_the_glb() {
        // Each edge of each column is a vertex of the track mesh, and the
        // box of the hall is the box of the shell mesh.
        let bytes = include_bytes!("../../../../assets/replay/authored/velodrome.glb");
        check_line(bytes).expect("the line and the GLB are one export");
    }

    #[test]
    fn a_line_from_another_export_is_refused() {
        let bytes = include_bytes!("../../../../assets/replay/authored/velodrome.glb");
        // One edge 2 cm off the mesh, or the box of the hall 2 cm off the
        // shell.
        let mut edge: serde_json::Value = serde_json::from_str(LINE_JSON).unwrap();
        let y = edge["columns"][7]["outer"][1].as_f64().unwrap();
        edge["columns"][7]["outer"][1] = serde_json::json!(y + 0.02);
        let off_mesh = check_pair(&edge.to_string(), bytes).unwrap_err();
        assert!(
            off_mesh.to_string().contains("from the track mesh"),
            "{off_mesh}"
        );
        let mut hall: serde_json::Value = serde_json::from_str(LINE_JSON).unwrap();
        let roof = hall["hall"]["max"][1].as_f64().unwrap();
        hall["hall"]["max"][1] = serde_json::json!(roof + 0.02);
        let off_shell = check_pair(&hall.to_string(), bytes).unwrap_err();
        assert!(
            off_shell.to_string().contains("box of the shell"),
            "{off_shell}"
        );
        // A line that does not parse, and a GLB without the track.
        assert!(check_pair("{\"columns\": [", bytes).is_err());
        let bike = include_bytes!("../../../../assets/replay/authored/bike.glb");
        assert!(check_line(bike).is_err());
    }

    #[test]
    fn a_broken_line_is_refused() {
        assert!(parse("{\"columns\": []}").is_err());
        let reversed = LINE_JSON.replace("\"lap\":0.0,", "\"lap\":300.0,");
        assert!(parse(&reversed).is_err());
    }
}
