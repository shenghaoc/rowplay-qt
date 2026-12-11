// SPDX-License-Identifier: GPL-3.0-or-later
//! The authored SkiErg pole (Blender Phase 6).
//!
//! `assets/replay/authored/ski-pole.glb` replaces the vendored V3 pack's
//! three pole leaves in the scene, under their node names and material
//! roles. Each leaf is drawn at its size in the frame the replay places it
//! in, so the scene fits nothing at run time:
//!
//! - the shaft and the grip in the pole's frame: the origin at the centre of
//!   the hand's channel, where the solver holds the pole, and +z down the
//!   shaft (`equipment::pole_visual_rotation` turns +z onto the shaft);
//! - the basket in the pole's placement frame: the same origin, and -y down
//!   the shaft (`equipment::pole_rotation`).
//!
//! [`validate_ski_pole`] is the build-time gate. Every mesh node's name,
//! role and slot must equal the vendored pack's pole leaves, and the drawn
//! pole must agree with the solver: its tip at [`POLE_LENGTH`] down the
//! shaft, the top of its strap ring at [`POLE_STRAP_BELOW_GRIP_CENTRE`], so
//! that the tip lies [`POLE_FIS_LENGTH`] from the strap as FIS measures a
//! pole, and the mid-plane of its basket's rim at [`POLE_BASKET_RISE`] above
//! the tip. A drift fails the build naming what moved.

use rowplay_core::replay::ski_equipment::{
    POLE_BASKET_RISE, POLE_FIS_LENGTH, POLE_LENGTH, POLE_STRAP_BELOW_GRIP_CENTRE,
};

use super::glb::{
    AssetError, MeshNodeRole, MeshTriangles, V3Library, extra_str, is_identity, node_triangles,
    read, validate_accessors,
};
use super::rowing_shell::mesh_triangles;

/// The pole's leaf slots: shaft, grip and basket, in the frame's order.
pub const SKI_POLE_LEAVES: [&str; 3] = [
    "equipment:ski:pole-shaft",
    "equipment:ski:pole-grip",
    "equipment:ski:pole-basket",
];

/// Triangle budget for one pole (the scene draws four: two a participant).
pub const SKI_POLE_TRIANGLE_BUDGET: u64 = 2_000;

/// How closely the drawn pole must agree with the solver's constants (m):
/// a micrometre, far under what the eye or the hand's 2 mm contact
/// acceptance can see, and far over the file's `float32` storage.
pub const SKI_POLE_AGREEMENT: f64 = 1e-6;

/// The validated, measured authored pole.
#[derive(Debug, Clone, PartialEq)]
pub struct SkiPole {
    /// Byte length of the container.
    pub byte_length: usize,
    /// Triangles per leaf, in [`SKI_POLE_LEAVES`]' order.
    pub triangles: [u64; 3],
    /// The measured pole, down the shaft from the channel centre (m).
    pub measured: PoleMeasure,
}

/// Where the drawn pole's parts lie down the shaft from the hand's channel
/// centre (m).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoleMeasure {
    /// The shaft's far end: the tip.
    pub tip: f64,
    /// The top of the strap ring: the grip's one ring below the channel
    /// centre ([`strap_top`]).
    pub strap_top: f64,
    /// The mid-plane of the basket's rim, its widest ring.
    pub basket_rim: f64,
    /// The farthest point of any leaf.
    pub farthest: f64,
}

/// The top of the strap ring of a grip drawn in the pole's frame (m down
/// the shaft): the one connected part past the channel centre that goes
/// round the axis without reaching it (the grip's body and cap reach the
/// axis; its guard ring lies above the channel centre). Its highest point
/// is its least distance down the shaft.
///
/// # Errors
/// [`AssetError::Geometry`] unless the grip has exactly one such ring.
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
    let mut parts = std::collections::BTreeMap::<usize, Vec<[f64; 3]>>::new();
    for (at, &position) in grip.positions.iter().enumerate().take(count) {
        let part = root(&mut parent, at);
        parts.entry(part).or_default().push(position);
    }
    let rings: Vec<f64> = parts
        .values()
        .filter(|points| {
            let off_axis = points
                .iter()
                .map(|p| p[0].hypot(p[1]))
                .fold(f64::INFINITY, f64::min);
            off_axis > 0.005 && points.iter().all(|p| p[2] > 0.0)
        })
        .map(|points| points.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min))
        .collect();
    match rings[..] {
        [top] => Ok(top),
        _ => Err(AssetError::Geometry {
            node: SKI_POLE_LEAVES[1].to_owned(),
            reason: format!(
                "the grip has {} rings below the channel centre, not one strap ring",
                rings.len()
            ),
        }),
    }
}

/// Measures the drawn pole: each leaf in its own frame (module docs).
///
/// # Errors
/// [`AssetError`] when a leaf cannot be read or the grip has no strap ring.
pub fn measure_pole(bytes: &[u8]) -> Result<PoleMeasure, AssetError> {
    let [shaft, grip, basket] = SKI_POLE_LEAVES.map(|slot| node_triangles(bytes, slot));
    let (shaft, grip, basket) = (shaft?, grip?, basket?);
    let down = |points: &[[f64; 3]], along: fn(&[f64; 3]) -> f64| {
        points.iter().map(along).fold(f64::NEG_INFINITY, f64::max)
    };
    let tip = down(&shaft.positions, |p| p[2]);
    // The basket's rim: its points at its greatest distance off the shaft.
    let off = |p: &[f64; 3]| p[0].hypot(p[2]);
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

/// Validates the authored pole against the vendored V3 library's pole
/// leaves, its triangle budget and the solver's constants.
///
/// # Errors
/// Any contract violation, naming the slot or node involved.
pub fn validate_ski_pole(bytes: &[u8], base: &V3Library) -> Result<SkiPole, AssetError> {
    let glb = read(bytes)?;
    let nodes = glb.nodes()?;
    validate_accessors(&glb, &nodes)?;
    let mut triangles = [0; 3];
    let mut roles = Vec::new();
    for node in nodes.iter().filter(|node| node.mesh.is_some()) {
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
    let total: u64 = triangles.iter().sum();
    if total > SKI_POLE_TRIANGLE_BUDGET {
        return Err(AssetError::Geometry {
            node: "ski pole".to_owned(),
            reason: format!("{total} triangles exceeds the {SKI_POLE_TRIANGLE_BUDGET} budget"),
        });
    }

    let measured = measure_pole(bytes)?;
    agree_with_solver(&measured)?;
    Ok(SkiPole {
        byte_length: bytes.len(),
        triangles,
        measured,
    })
}

/// The drawn pole's tip, strap top, basket and farthest point against the
/// solver's, each within [`SKI_POLE_AGREEMENT`]. A measurement that is not
/// finite (a NaN read from the buffer) is refused before any comparison: a
/// NaN fails no `>` test, so it would otherwise pass unseen.
fn agree_with_solver(measured: &PoleMeasure) -> Result<(), AssetError> {
    let checks = [
        ("the tip", measured.tip, POLE_LENGTH),
        (
            "the strap ring's top",
            measured.strap_top,
            POLE_STRAP_BELOW_GRIP_CENTRE,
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

    /// The drawn pole and the solver agree to a micrometre: the tip at the
    /// solver's length from the channel centre, the strap ring's top where
    /// FIS's length ends, and the basket where the solver puts it.
    #[test]
    fn the_drawn_pole_is_the_solvers_pole() {
        let base = validate_v3(&asset("rowplay-rigs-v3.glb")).expect("V3 pack");
        let pole = validate_ski_pole(&asset("authored/ski-pole.glb"), &base).expect("the pole");
        let m = pole.measured;
        // 1.557 m from the tip to the strap (83 % of 1.876 m), and the
        // strap 7.53 mm under the channel centre: 1.5646 m in all.
        assert!((m.tip - 1.564_610_722).abs() < 1e-6, "{m:?}");
        assert!((m.tip - m.strap_top - 0.83 * 1.875_996_112_823).abs() < 1e-6);
        assert!((m.tip - m.basket_rim - 0.026).abs() < 1e-6, "{m:?}");
        assert!(m.farthest <= m.tip + 1e-6, "{m:?}");
        assert!(pole.triangles.iter().sum::<u64>() <= SKI_POLE_TRIANGLE_BUDGET);
    }

    /// A NaN or an infinite measurement is refused by name, before any
    /// comparison with the solver.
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

    /// A drawn pole 2 µm off the solver's, either way, is refused: the
    /// agreement is a micrometre, and the refusal names the part and both
    /// figures.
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

    /// The V3 pack is not a pole: it carries every leaf of every sport.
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
