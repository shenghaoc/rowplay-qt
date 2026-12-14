// SPDX-License-Identifier: GPL-3.0-or-later
//! The authored SkiErg pole and ski, `assets/replay/authored/ski-pole.glb`.
//!
//! The file has the three leaves of the pole and the ski template. Each
//! leaf has its final size in the frame of its placement:
//!
//! - Shaft and grip: origin at the centre of the hand, +z down the shaft
//!   (`equipment::pole_visual_rotation`). The strap is a part of the grip.
//! - Basket: the same origin, -y down the shaft (`equipment::pole_rotation`).
//!
//! The ski is the template [`SKI_TEMPLATE`]: its base is on y = 0 and +z is
//! to its tip.
//!
//! [`validate_ski_pole`] is the build-time gate. The leaves must have the
//! names, the roles and the slots of the scene. The tip must be at
//! [`POLE_LENGTH`], the strap attachment [`POLE_STRAP_ABOVE_GRIP_CENTRE`]
//! above the hand (thus [`POLE_FIS_LENGTH`] from the tip) and the basket
//! rim [`POLE_BASKET_RISE`] above the tip. The ski must have
//! [`SKI_LENGTH`] and [`SKI_WIDTH`].

use glam::DVec3;
use rowplay_core::replay::ski_equipment::{
    POLE_BASKET_RISE, POLE_FIS_LENGTH, POLE_LENGTH, POLE_STRAP_ABOVE_GRIP_CENTRE, SKI_LENGTH,
    SKI_WIDTH,
};

use super::glb::{
    AssetError, MeshNodeRole, MeshTriangles, V3Library, extra_str, is_identity, node_triangles,
    read, validate_accessors,
};
use super::rowing_shell::mesh_triangles;

/// The leaf slots of the pole: shaft, grip, basket.
pub(crate) const SKI_POLE_LEAVES: [&str; 3] = [
    "equipment:ski:pole-shaft",
    "equipment:ski:pole-grip",
    "equipment:ski:pole-basket",
];

/// The template of the ski.
pub(crate) const SKI_TEMPLATE: &str = "equipment:ski:ski-assembly";
/// The parts of the ski body, which give its length and its width.
const SKI_BODY: [&str; 2] = [
    "equipment:ski:ski-assembly:base",
    "equipment:ski:ski-assembly:top-deck",
];

/// The triangle budget for one pole and one ski.
pub(crate) const SKI_POLE_TRIANGLE_BUDGET: u64 = 2_000;

/// The tolerance between the pole and the solver constants (m). It is much
/// larger than the `float32` precision of the file.
pub const SKI_POLE_AGREEMENT: f64 = 1e-6;

/// The validated pole and its measurements.
#[derive(Debug, Clone, PartialEq)]
pub struct SkiPole {
    /// Byte length of the container.
    pub byte_length: usize,
    /// Triangles for each leaf, in the order of `SKI_POLE_LEAVES`.
    pub triangles: [u64; 3],
    /// The measurements of the pole (m).
    pub measured: PoleMeasure,
}

/// Positions down the shaft from the centre of the hand channel (m).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoleMeasure {
    /// The tip of the shaft.
    pub tip: f64,
    /// The highest attachment of the strap ([`strap_top`]). It is above
    /// the hand, thus it is negative.
    pub strap_top: f64,
    /// The mid-plane of the basket rim.
    pub basket_rim: f64,
    /// The farthest point of any leaf.
    pub farthest: f64,
}

/// Returns the highest attachment of the strap of a grip (m down the
/// shaft, thus negative above the hand).
///
/// The strap is the one connected part of the grip that goes more than
/// 30 mm from the axis.
///
/// # Errors
/// [`AssetError::Geometry`] unless the grip has exactly one such part.
pub fn strap_top(grip: &MeshTriangles) -> Result<f64, AssetError> {
    let count = grip.positions.len();
    let mut parent: Vec<usize> = (0..count).collect();
    fn root(parent: &mut [usize], mut at: usize) -> usize {
        while parent[at] != at {
            parent[at] = parent[parent[at]];
            at = parent[at];
        }
        at
    }
    for triangle in &grip.triangles {
        let first = root(&mut parent, triangle[0] as usize);
        for &corner in &triangle[1..] {
            let other = root(&mut parent, corner as usize);
            parent[other] = first;
        }
    }
    let mut parts = std::collections::BTreeMap::<usize, Vec<DVec3>>::new();
    for (at, &position) in grip.positions.iter().enumerate().take(count) {
        let part = root(&mut parent, at);
        parts.entry(part).or_default().push(position);
    }
    let straps: Vec<f64> = parts
        .values()
        .filter(|points| points.iter().any(|p| p[0].hypot(p[1]) > 0.03))
        .map(|points| points.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min))
        .collect();
    match straps[..] {
        [top] => Ok(top),
        _ => Err(AssetError::Geometry {
            node: SKI_POLE_LEAVES[1].to_owned(),
            reason: format!("the grip has {} straps, not one", straps.len()),
        }),
    }
}

/// Measures the pole, each leaf in its own frame.
///
/// # Errors
/// [`AssetError`] when a leaf cannot be read or the grip has no strap ring.
pub fn measure_pole(bytes: &[u8]) -> Result<PoleMeasure, AssetError> {
    let [shaft, grip, basket] = SKI_POLE_LEAVES.map(|slot| node_triangles(bytes, slot));
    let (shaft, grip, basket) = (shaft?, grip?, basket?);
    let down = |points: &[DVec3], along: fn(&DVec3) -> f64| {
        points.iter().map(along).fold(f64::NEG_INFINITY, f64::max)
    };
    let tip = down(&shaft.positions, |p| p[2]);
    let off = |p: &DVec3| p.x.hypot(p.z);
    let widest = basket
        .positions
        .iter()
        .map(off)
        .fold(f64::NEG_INFINITY, f64::max);
    let rim: Vec<f64> = basket
        .positions
        .iter()
        .filter(|p| widest - off(p) < SKI_POLE_AGREEMENT)
        .map(|p| -p[1])
        .collect();
    let basket_rim = (rim.iter().copied().fold(f64::INFINITY, f64::min)
        + rim.iter().copied().fold(f64::NEG_INFINITY, f64::max))
        / 2.0;
    let farthest = down(&shaft.positions, |p| p[2])
        .max(down(&grip.positions, |p| p[2]))
        .max(down(&basket.positions, |p| -p[1]));
    Ok(PoleMeasure {
        tip,
        strap_top: strap_top(&grip)?,
        basket_rim,
        farthest,
    })
}

/// Validates the pole against the V3 pole leaves, the triangle budget and
/// the solver constants.
///
/// # Errors
/// Returns the violation, with the name of the slot or the node.
pub fn validate_ski_pole(bytes: &[u8], base: &V3Library) -> Result<SkiPole, AssetError> {
    let glb = read(bytes)?;
    let nodes = glb.nodes()?;
    validate_accessors(&glb, &nodes)?;
    let mut triangles = [0; 3];
    let mut roles = Vec::new();
    let mut ski_triangles = 0;
    for node in nodes.iter().filter(|node| node.mesh.is_some()) {
        if extra_str(node, "replayAssetTemplateSlot") == Some(SKI_TEMPLATE) {
            ski_triangles += mesh_triangles(&glb, node.mesh.expect("a mesh node"), &node.name)?;
            continue;
        }
        let slot = extra_str(node, "replayAssetSlot").unwrap_or_default();
        let Some(at) = SKI_POLE_LEAVES.iter().position(|&leaf| leaf == slot) else {
            return Err(AssetError::Hierarchy(format!(
                "mesh {} is not one of the pole's leaves",
                node.description()
            )));
        };
        if node.name != slot
            || extra_str(node, "replayAssetKind") != Some("leaf")
            || node.parent.is_some()
            || !node.children.is_empty()
            || !is_identity(node)
        {
            return Err(AssetError::Leaf {
                slot: slot.to_owned(),
                reason: "must be a root leaf named for its slot, its placement baked".to_owned(),
            });
        }
        triangles[at] = mesh_triangles(&glb, node.mesh.expect("a mesh node"), slot)?;
        roles.push(MeshNodeRole {
            name: node.name.clone(),
            role: extra_str(node, "replayMaterialRole")
                .unwrap_or_default()
                .to_owned(),
            template: None,
            slot: Some(slot.to_owned()),
        });
    }
    let mut expected: Vec<_> = base
        .mesh_roles
        .iter()
        .filter(|role| {
            role.slot
                .as_deref()
                .is_some_and(|slot| SKI_POLE_LEAVES.contains(&slot))
        })
        .collect();
    let mut actual: Vec<_> = roles.iter().collect();
    expected.sort_by(|a, b| a.name.cmp(&b.name));
    actual.sort_by(|a, b| a.name.cmp(&b.name));
    if expected != actual {
        return Err(AssetError::Hierarchy(format!(
            "the pole's leaves drift from the V3 pack's: {actual:?}, expected {expected:?}"
        )));
    }
    let total: u64 = triangles.iter().sum::<u64>() + ski_triangles;
    if total > SKI_POLE_TRIANGLE_BUDGET {
        return Err(AssetError::Geometry {
            node: "ski pole".to_owned(),
            reason: format!("{total} triangles exceeds the {SKI_POLE_TRIANGLE_BUDGET} budget"),
        });
    }

    let measured = measure_pole(bytes)?;
    agree_with_solver(&measured)?;
    agree_with_ski(bytes)?;
    Ok(SkiPole {
        byte_length: bytes.len(),
        triangles,
        measured,
    })
}

/// Compares the drawn ski with [`SKI_LENGTH`] and [`SKI_WIDTH`]. The base
/// must be on y = 0.
fn agree_with_ski(bytes: &[u8]) -> Result<(), AssetError> {
    let mut points = Vec::new();
    for part in SKI_BODY {
        points.extend(node_triangles(bytes, part)?.positions);
    }
    let span = |axis: usize| {
        let low = points.iter().map(|p| p[axis]).fold(f64::INFINITY, f64::min);
        let high = points
            .iter()
            .map(|p| p[axis])
            .fold(f64::NEG_INFINITY, f64::max);
        (low, high)
    };
    let (length, width, base) = (span(2), span(0), span(1).0);
    let checks = [
        ("length", length.1 - length.0, SKI_LENGTH),
        ("width", width.1 - width.0, SKI_WIDTH[1]),
        ("base height", base, 0.0),
    ];
    for (what, drawn, contract) in checks {
        if !drawn.is_finite() || (drawn - contract).abs() >= 1e-4 {
            return Err(AssetError::Geometry {
                node: SKI_TEMPLATE.to_owned(),
                reason: format!("the {what} of the ski is {drawn} m, not {contract} m"),
            });
        }
    }
    Ok(())
}

/// Compares the measurements with the solver to [`SKI_POLE_AGREEMENT`].
/// A measurement that is not finite fails first, because a NaN fails no
/// `>` test.
fn agree_with_solver(measured: &PoleMeasure) -> Result<(), AssetError> {
    let checks = [
        ("the tip", measured.tip, POLE_LENGTH),
        (
            "the strap attachment",
            measured.strap_top,
            -POLE_STRAP_ABOVE_GRIP_CENTRE,
        ),
        (
            "the basket's rim",
            measured.basket_rim,
            POLE_LENGTH - POLE_BASKET_RISE,
        ),
        ("the farthest point", measured.farthest, POLE_LENGTH),
        (
            "the tip's distance from the strap",
            measured.tip - measured.strap_top,
            POLE_FIS_LENGTH,
        ),
    ];
    for (what, drawn, solver) in checks {
        if !drawn.is_finite() {
            return Err(AssetError::Geometry {
                node: "ski pole".to_owned(),
                reason: format!("{what} is not a finite measurement: {drawn}"),
            });
        }
        if (drawn - solver).abs() > SKI_POLE_AGREEMENT {
            return Err(AssetError::Geometry {
                node: "ski pole".to_owned(),
                reason: format!(
                    "{what} is drawn {drawn} m down the shaft; the solver has {solver} m"
                ),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::glb::validate_v3;
    use std::path::PathBuf;

    fn asset(path: &str) -> Vec<u8> {
        let full = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/replay")
            .join(path);
        std::fs::read(&full).unwrap_or_else(|error| panic!("read {}: {error}", full.display()))
    }

    #[test]
    fn the_drawn_pole_is_the_solvers_pole() {
        let base = validate_v3(&asset("rowplay-rigs-v3.glb")).expect("V3 pack");
        let pole = validate_ski_pole(&asset("authored/ski-pole.glb"), &base).expect("the pole");
        let m = pole.measured;
        // 1.595 m from tip to strap (85 % of 1.876 m) less 30 mm from the
        // strap to the centre of the hand.
        assert!((m.tip - 1.564_610_722).abs() < 1e-6, "{m:?}");
        assert!((m.tip - m.strap_top - 0.85 * 1.875_996_112_823).abs() < 1e-6);
        assert!((m.tip - m.basket_rim - 0.026).abs() < 1e-6, "{m:?}");
        assert!(m.farthest <= m.tip + 1e-6, "{m:?}");
        assert!(pole.triangles.iter().sum::<u64>() <= SKI_POLE_TRIANGLE_BUDGET);
    }

    #[test]
    fn a_measurement_that_is_not_finite_is_refused() {
        let base = validate_v3(&asset("rowplay-rigs-v3.glb")).expect("V3 pack");
        let pole = validate_ski_pole(&asset("authored/ski-pole.glb"), &base).expect("the pole");
        assert!(agree_with_solver(&pole.measured).is_ok());
        for value in [f64::NAN, f64::INFINITY] {
            let mut measured = pole.measured;
            measured.basket_rim = value;
            let error = agree_with_solver(&measured).expect_err("refused");
            assert!(error.to_string().contains("not a finite"), "{error}");
        }
    }

    #[test]
    fn a_pole_two_micrometres_off_the_solvers_is_refused() {
        let base = validate_v3(&asset("rowplay-rigs-v3.glb")).expect("V3 pack");
        let pole = validate_ski_pole(&asset("authored/ski-pole.glb"), &base).expect("the pole");
        for off in [-2e-6, 2e-6] {
            let mut measured = pole.measured;
            measured.tip += off;
            let error = agree_with_solver(&measured).expect_err("refused");
            let text = error.to_string();
            assert!(
                text.contains("the tip is drawn") && text.contains("the solver has"),
                "{text}"
            );
        }
    }

    /// The V3 pack contains the leaves of all sports, thus it is not a pole.
    #[test]
    fn a_pack_with_other_leaves_is_refused() {
        let pack = asset("rowplay-rigs-v3.glb");
        let base = validate_v3(&pack).expect("V3 pack");
        assert!(matches!(
            validate_ski_pole(&pack, &base),
            Err(AssetError::Hierarchy(_))
        ));
    }
}
