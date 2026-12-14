// SPDX-License-Identifier: GPL-3.0-or-later
//! The authored BikeErg bicycle, `assets/replay/authored/bike.glb`.
//!
//! The bicycle is a track bicycle: one fixed gear, drop handlebars, no
//! brakes and no derailleur (UCI regulations, article 1.3.025). The file
//! frame is the frame of the rig: +y is up and +z is to the front.
//!
//! The moving parts are nodes with a translation: the two wheels at their
//! axles, the crankset at the bottom bracket and the two pedals at their
//! axles. The `marker:` nodes have no mesh. [`BikeFit`] reads them. The
//! pose of the athlete and the motion of the parts use the fit, thus the
//! dimensions of the bicycle are only in the file.
//!
//! [`validate_bike`] is the build-time gate.

use glam::{DQuat, DVec3};
use rowplay_core::replay::bike_equipment::{SOLE_OVER_AXLE, shoe_pitch};
use rowplay_core::replay::rig_pose::BikeErgRigPose;
use serde::{Deserialize, Serialize};

use super::athlete::Side;
use super::equipment::axis_angle;
use super::glb::{AssetError, Node, part_triangles, read, validate_accessors};

/// The nodes that the scene moves, each with its parts as children.
pub const BIKE_GROUPS: [&str; 6] = [
    "bike:frame",
    "bike:wheel-front",
    "bike:wheel-rear",
    "bike:crankset",
    "bike:pedal-left",
    "bike:pedal-right",
];

/// The mesh that the hands hold: the tape on the two drops, in the frame of
/// the bicycle.
pub const BIKE_GRIP_NODE: &str = "bike:frame:bar-tape";

/// The triangle budget for the drawn bicycle.
pub const BIKE_TRIANGLE_BUDGET: u64 = 16_000;

/// The UCI limits for a bicycle (m): the length (article 1.3.012), the
/// diameter of a wheel (article 1.3.018) and the width of the handlebar
/// between the centres of the drops (article 1.3.012 and the 350 mm minimum).
const LENGTH_MAX: f64 = 1.85;
const WHEEL_DIAMETER: [f64; 2] = [0.55, 0.70];
const BAR_WIDTH: [f64; 2] = [0.35, 0.50];
/// The crank lengths of track cranksets (m): 165 mm to 175 mm.
const CRANK_LENGTH: [f64; 2] = [0.165, 0.175];
/// The lateral distance of a pedal centre from the centre plane (m): half
/// of the Q factor of a track crankset (136 mm to 145 mm) and the 52 mm to
/// 53 mm from the crank face to the centre of a clipless pedal.
const STANCE: [f64; 2] = [0.120, 0.126];

/// The marker positions of the bicycle, in the frame of the rig (m). The
/// fields are arrays because `build.rs` writes the value as Rust source.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BikeFit {
    /// The centre of the bottom bracket.
    pub bottom_bracket: [f64; 3],
    /// The axles of the front wheel and of the rear wheel.
    pub axles: [[f64; 3]; 2],
    /// The centre of the hand on the left drop and on the right drop.
    pub grips: [[f64; 3]; 2],
    /// A point on the axis of each drop, on the thumb side of the hand.
    pub thumbs: [[f64; 3]; 2],
    /// The centre of the left pedal and of the right pedal, on the pedal
    /// axis, with the left crank down.
    pub pedals: [[f64; 3]; 2],
    /// The top of the saddle below the pelvis.
    pub saddle: [f64; 3],
}

const MARKERS: [&str; 10] = [
    "marker:bottom-bracket",
    "marker:axle-front",
    "marker:axle-rear",
    "marker:grip-left",
    "marker:grip-right",
    "marker:thumb-left",
    "marker:thumb-right",
    "marker:pedal-left",
    "marker:pedal-right",
    "marker:saddle",
];

fn refuse<T>(reason: String) -> Result<T, AssetError> {
    Err(AssetError::Geometry {
        node: "bike".to_owned(),
        reason,
    })
}

impl BikeFit {
    /// Reads the markers of the bicycle.
    ///
    /// # Errors
    /// [`AssetError`] if the file cannot be read, a marker is absent or a
    /// marker is not a root node with a translation only.
    pub fn read(bytes: &[u8]) -> Result<Self, AssetError> {
        let glb = read(bytes)?;
        let nodes = glb.nodes()?;
        Self::from_nodes(&nodes)
    }

    fn from_nodes(nodes: &[Node]) -> Result<Self, AssetError> {
        let mut at = [[0.0; 3]; 10];
        for (slot, name) in MARKERS.iter().enumerate() {
            let Some(node) = nodes.iter().find(|node| node.name == *name) else {
                return refuse(format!("the marker {name} is absent"));
            };
            let plain = node.parent.is_none()
                && node.mesh.is_none()
                && node.children.is_empty()
                && node.rotation.is_none()
                && node.scale.is_none()
                && !node.matrix;
            if !plain {
                return refuse(format!(
                    "the marker {name} is not a root node with a translation only"
                ));
            }
            at[slot] = node.translation.unwrap_or_default();
        }
        Ok(Self {
            bottom_bracket: at[0],
            axles: [at[1], at[2]],
            grips: [at[3], at[4]],
            thumbs: [at[5], at[6]],
            pedals: [at[7], at[8]],
            saddle: at[9],
        })
    }

    /// Returns the length of the crank (m).
    #[must_use]
    pub fn crank_length(&self) -> f64 {
        let pedal = DVec3::from(self.pedals[1]) - DVec3::from(self.bottom_bracket);
        pedal.y.hypot(pedal.z)
    }

    /// Returns the radius of a wheel at the ground (m): the height of the
    /// axle.
    #[must_use]
    pub fn wheel_radius(&self) -> f64 {
        self.axles[0][1]
    }

    /// Returns the unit axis of the drop of `side`, from the little finger
    /// to the thumb.
    #[must_use]
    pub fn drop_axis(&self, side: Side) -> DVec3 {
        let s = slot(side);
        (DVec3::from(self.thumbs[s]) - DVec3::from(self.grips[s])).normalize_or(DVec3::Z)
    }

    /// Returns the centre of the pedal of `side` on its axle, for a crank
    /// angle. At zero the left pedal is at the bottom, and a positive angle
    /// moves it to the rear.
    #[must_use]
    pub fn pedal_axle(&self, side: Side, crank_angle: f64) -> DVec3 {
        let bottom_bracket = DVec3::from(self.bottom_bracket);
        let rest = DVec3::from(self.pedals[slot(side)]) - bottom_bracket;
        bottom_bracket + axis_angle(DVec3::X, crank_angle) * rest
    }

    /// Returns the position and the rotation of the pedal of `side`. The
    /// cleat locks the pedal to the sole, thus the pedal has the pitch of
    /// the shoe.
    #[must_use]
    pub fn pedal(&self, side: Side, rig: &BikeErgRigPose) -> (DVec3, DQuat) {
        let pitch = rig.body.feet[slot(side)].pitch;
        (
            self.pedal_axle(side, rig.crank_angle),
            axis_angle(DVec3::X, pitch),
        )
    }

    /// Returns the target of the sole of `side`: [`SOLE_OVER_AXLE`] above
    /// the axle, square to the pedal.
    #[must_use]
    pub fn sole(&self, side: Side, rig: &BikeErgRigPose) -> DVec3 {
        let (axle, turn) = self.pedal(side, rig);
        axle + turn * DVec3::new(0.0, SOLE_OVER_AXLE, 0.0)
    }

    /// Returns the rotation of the wheels after `travel` metres.
    #[must_use]
    pub fn wheel_rotation(&self, travel: f64) -> DQuat {
        axis_angle(DVec3::X, travel / self.wheel_radius())
    }
}

const fn slot(side: Side) -> usize {
    match side {
        Side::Left => 0,
        Side::Right => 1,
    }
}

/// Returns the pitch of the shoe of each foot at a crank angle, as the rig
/// pose has it. The function is here for the tests of the fit.
#[must_use]
pub fn shoe_pitches(crank_angle: f64) -> [f64; 2] {
    [
        shoe_pitch(crank_angle + std::f64::consts::PI),
        shoe_pitch(crank_angle),
    ]
}

/// The validated bicycle.
#[derive(Debug, Clone, PartialEq)]
pub struct Bike {
    /// The byte length of the container.
    pub byte_length: usize,
    /// The triangles of each group, in the order of [`BIKE_GROUPS`].
    pub triangles: Vec<(String, u64)>,
    /// The drawn triangles.
    pub rendered_triangles: u64,
    /// The markers.
    pub fit: BikeFit,
    /// The outer radius of each tyre (front, rear) (m).
    pub tyre_radius: [f64; 2],
}

/// Validates the bicycle: its groups, its parts, its markers, its triangle
/// budget and its dimensions.
///
/// # Errors
/// Returns an error that names the node or the dimension that breaks a rule.
pub fn validate_bike(bytes: &[u8]) -> Result<Bike, AssetError> {
    let glb = read(bytes)?;
    let nodes = glb.nodes()?;
    validate_accessors(&glb, &nodes)?;
    let fit = BikeFit::from_nodes(&nodes)?;

    let mut triangles = Vec::new();
    for group in BIKE_GROUPS {
        let Some(node) = nodes.iter().find(|node| node.name == group) else {
            return refuse(format!("the group {group} is absent"));
        };
        if node.parent.is_some()
            || node.mesh.is_some()
            || node.rotation.is_some()
            || node.scale.is_some()
            || node.matrix
        {
            return refuse(format!(
                "{group} is not an empty root node with a translation only"
            ));
        }
        let mut count = 0u64;
        for &child in &node.children {
            let part = &nodes[child];
            if !part.name.starts_with(&format!("{group}:")) || !part.children.is_empty() {
                return refuse(format!("{} is not a part of {group}", part.description()));
            }
            count += part_triangles(bytes, &part.name)?.triangles.len() as u64;
        }
        if count == 0 {
            return refuse(format!("{group} has no part"));
        }
        triangles.push((group.to_owned(), count));
    }
    let stray = nodes.iter().find(|node| {
        node.mesh.is_some()
            && !node
                .parent
                .is_some_and(|parent| BIKE_GROUPS.contains(&nodes[parent].name.as_str()))
    });
    if let Some(node) = stray {
        return refuse(format!("{} belongs to no group", node.description()));
    }
    let rendered: u64 = triangles.iter().map(|(_, count)| count).sum();
    if rendered > BIKE_TRIANGLE_BUDGET {
        return refuse(format!(
            "{rendered} triangles exceed the {BIKE_TRIANGLE_BUDGET} budget"
        ));
    }

    // The moving groups are at their markers.
    let group_at = |name: &str| {
        nodes
            .iter()
            .find(|node| node.name == name)
            .and_then(|node| node.translation)
            .unwrap_or_default()
    };
    for (group, marker) in [
        ("bike:wheel-front", fit.axles[0]),
        ("bike:wheel-rear", fit.axles[1]),
        ("bike:crankset", fit.bottom_bracket),
        ("bike:pedal-left", fit.pedals[0]),
        ("bike:pedal-right", fit.pedals[1]),
    ] {
        if group_at(group) != marker {
            return refuse(format!("{group} is not at its marker"));
        }
    }
    let tyre = |wheel: &str| -> Result<f64, AssetError> {
        Ok(part_triangles(bytes, &format!("{wheel}:tyre"))?
            .positions
            .iter()
            .map(|p| p.y.hypot(p.z))
            .fold(0.0, f64::max))
    };
    let tyre_radius = [tyre("bike:wheel-front")?, tyre("bike:wheel-rear")?];
    let bike = Bike {
        byte_length: bytes.len(),
        triangles,
        rendered_triangles: rendered,
        fit,
        tyre_radius,
    };
    dimensions(&bike)?;
    Ok(bike)
}

/// Examines the dimensions of the bicycle. A value that is not finite
/// fails, because a NaN is in no range.
fn dimensions(bike: &Bike) -> Result<(), AssetError> {
    let fit = &bike.fit;
    let within = |value: f64, [low, high]: [f64; 2]| value >= low - 1e-6 && value <= high + 1e-6;
    // A NaN is not small.
    let small = |value: f64, limit: f64| value.abs() < limit;
    let [front, rear] = fit.axles.map(DVec3::from);
    for (axle, radius) in [(front, bike.tyre_radius[0]), (rear, bike.tyre_radius[1])] {
        if axle.x != 0.0 || !small(axle.y - radius, 1e-5) {
            return refuse(format!(
                "a tyre of radius {radius} m does not stand on the ground from its axle at {axle}"
            ));
        }
        if !within(2.0 * radius, WHEEL_DIAMETER) {
            return refuse(format!(
                "a wheel of radius {radius} m is outside the UCI limits"
            ));
        }
    }
    let length = (front.z - rear.z) + bike.tyre_radius[0] + bike.tyre_radius[1];
    if !(front.z > rear.z && length <= LENGTH_MAX) {
        return refuse(format!("the bicycle is {length} m long"));
    }
    let crank = fit.crank_length();
    if !within(crank, CRANK_LENGTH) {
        return refuse(format!("the crank is {crank} m long"));
    }
    let bottom_bracket = DVec3::from(fit.bottom_bracket);
    let [left, right] = fit.pedals.map(|pedal| DVec3::from(pedal) - bottom_bracket);
    if !((left + right).length() < 1e-6 && left.y < 0.0 && left.z.abs() < 1e-6) {
        return refuse(format!(
            "the pedals at {left} and {right} are not opposite, with the left pedal down"
        ));
    }
    if !within(right.x, STANCE) {
        return refuse(format!("a pedal is {} m from the centre plane", right.x));
    }
    let [left_grip, right_grip] = fit.grips.map(DVec3::from);
    if !(small(
        (left_grip - right_grip * DVec3::new(-1.0, 1.0, 1.0)).length(),
        1e-6,
    ) && within(2.0 * right_grip.x, BAR_WIDTH))
    {
        return refuse(format!(
            "the drops at {left_grip} and {right_grip} are not a UCI handlebar"
        ));
    }
    for side in Side::BOTH {
        let s = slot(side);
        let span = (DVec3::from(fit.thumbs[s]) - DVec3::from(fit.grips[s])).length();
        if span.is_nan() || span <= 0.01 {
            return refuse("a thumb marker is on its grip marker".to_owned());
        }
    }
    if !(fit.saddle[0] == 0.0
        && fit.saddle[1] > bottom_bracket.y
        && fit.saddle[2] < bottom_bracket.z)
    {
        return refuse("the saddle is not above and behind the bottom bracket".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn asset(path: &str) -> Vec<u8> {
        let full = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/replay")
            .join(path);
        std::fs::read(&full).unwrap_or_else(|error| panic!("read {}: {error}", full.display()))
    }

    fn bike() -> Bike {
        validate_bike(&asset("authored/bike.glb")).expect("the bike")
    }

    #[test]
    fn the_drawn_bike_is_a_track_bicycle() {
        let bike = bike();
        assert!(bike.rendered_triangles <= BIKE_TRIANGLE_BUDGET);
        let groups: Vec<_> = bike
            .triangles
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(groups, BIKE_GROUPS);
        // A 165 mm crank, a stance of 240 mm and a 700C wheel with a 23 mm
        // tyre.
        assert!((bike.fit.crank_length() - 0.165).abs() < 1e-6, "{bike:?}");
        assert!((bike.fit.pedals[1][0] - 0.120_15).abs() < 1e-6);
        assert!((bike.fit.wheel_radius() - 0.335).abs() < 1e-6);
        // The bicycle has no brake, no lever and no derailleur.
        let glb = read(&asset("authored/bike.glb")).expect("glb");
        for node in glb.nodes().expect("nodes") {
            for word in ["brake", "lever", "hood", "derailleur", "cassette"] {
                assert!(!node.name.contains(word), "{}", node.name);
            }
        }
    }

    #[test]
    fn the_pedals_turn_with_the_crank_and_pitch_with_the_shoes() {
        let fit = bike().fit;
        let bottom_bracket = DVec3::from(fit.bottom_bracket);
        let radius = fit.crank_length();
        for step in 0..72 {
            let angle = f64::from(step) * std::f64::consts::TAU / 72.0;
            let left = fit.pedal_axle(Side::Left, angle) - bottom_bracket;
            let right = fit.pedal_axle(Side::Right, angle) - bottom_bracket;
            assert!((left.y + radius * angle.cos()).abs() < 1e-6);
            assert!((left.z + radius * angle.sin()).abs() < 1e-6);
            assert!((left.y + right.y).abs() < 1e-6 && (left.z + right.z).abs() < 1e-6);
            assert!((left.x + right.x).abs() < 1e-6);
        }
        // At the top of the stroke the toe is down.
        let [left, right] = shoe_pitches(0.0);
        assert!(right > 0.3 && left.abs() < 0.02, "{left} {right}");
    }

    #[test]
    fn a_bike_outside_its_dimensions_is_refused() {
        let good = bike();
        assert!(dimensions(&good).is_ok());
        type Change = fn(&mut Bike);
        let cases: [(&str, Change); 6] = [
            ("does not stand on the ground", |b| {
                b.tyre_radius[0] -= 0.013;
            }),
            ("does not stand on the ground", |b| {
                b.tyre_radius[1] = f64::NAN;
            }),
            ("the crank is", |b| b.fit.pedals[1][1] += 0.03),
            ("from the centre plane", |b| {
                b.fit.pedals[0][0] -= 0.03;
                b.fit.pedals[1][0] += 0.03;
            }),
            ("not a UCI handlebar", |b| b.fit.grips[1][0] += 0.2),
            ("the saddle is not", |b| b.fit.saddle[2] = 0.3),
        ];
        for (needle, change) in cases {
            let mut bike = good.clone();
            change(&mut bike);
            let error = dimensions(&bike).expect_err("refused");
            assert!(error.to_string().contains(needle), "{error}");
        }
    }

    #[test]
    fn another_pack_is_refused() {
        let error = validate_bike(&asset("authored/ski-pole.glb")).expect_err("refused");
        assert!(error.to_string().contains("marker"), "{error}");
    }
}
