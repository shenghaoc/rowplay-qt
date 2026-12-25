// SPDX-License-Identifier: GPL-3.0-or-later
//! The float constants of `rowplay_core::replay::hull_float` against the
//! hull mesh of the shell.

use glam::DVec3;
use rowplay_core::replay::hull_float as record;
use rowplay_viewmodel::replay::glb::node_triangles;

const SHELL: &[u8] = include_bytes!("../../../assets/replay/authored/rowing-shell.glb");

/// The level float of a hull mesh with the water at the height 0.
#[derive(Debug, Default)]
struct Float {
    displaced: f64,
    buoyancy: [f64; 2],
    waterplane: f64,
    flotation: f64,
    waterplane_moment: f64,
    hull_centre: [f64; 2],
    hull_gyration: f64,
    heave_added: f64,
    pitch_added: f64,
}

/// Measures the mesh. The stern is at +z, thus a distance toward the bow is
/// `−z`.
///
/// The volume and the waterplane are sums over the skin below the water,
/// from the divergence theorem: the field `(0, y, 0)` gives the volume, and
/// a field `(0, f(z), 0)`, which has no divergence, gives the integral of
/// `f` over the waterplane. `seen` is the area of a triangle as seen from
/// above, with its sign.
fn measure(positions: &[DVec3], triangles: &[[u32; 3]]) -> Float {
    let (mut volume, mut volume_z, mut volume_y) = (0.0, 0.0, 0.0);
    let (mut plane, mut plane_z, mut plane_zz) = (0.0, 0.0, 0.0);
    let (mut skin, mut skin_at, mut skin_zz) = (0.0, DVec3::ZERO, 0.0);
    // The points of the waterline on the side +x: (z, half-beam).
    let mut waterline: Vec<(f64, f64)> = Vec::new();
    for corners in triangles {
        let corner = corners.map(|at| positions[at as usize]);
        let area = (corner[1] - corner[0])
            .cross(corner[2] - corner[0])
            .length()
            / 2.0;
        // The integral of the product of two linear functions over a
        // triangle of the area 1, from their values at the corners.
        let product = |f: [f64; 3], g: [f64; 3]| {
            let (sum_f, sum_g): (f64, f64) = (f.iter().sum(), g.iter().sum());
            (sum_f * sum_g + f[0] * g[0] + f[1] * g[1] + f[2] * g[2]) / 12.0
        };
        let (along, up) = (corner.map(|at| at.z), corner.map(|at| at.y));
        skin += area;
        skin_at += area * (corner[0] + corner[1] + corner[2]) / 3.0;
        skin_zz += area * (product(along, along) + product(up, up));
        let mut wet: Vec<DVec3> = Vec::with_capacity(4);
        for k in 0..3 {
            let (from, to) = (corner[k], corner[(k + 1) % 3]);
            if from.y <= 0.0 {
                wet.push(from);
            }
            // A corner on the water is a point of the waterline, as a cut
            // through it would be. The canonical pack rounds a height near
            // zero to 0 (tools/blender/canonical.py).
            if from.y == 0.0 && from.x > 0.0 {
                waterline.push((from.z, from.x));
            }
            if from.y * to.y < 0.0 {
                let cut = from + (to - from) * (-from.y / (to.y - from.y));
                if cut.x > 0.0 {
                    waterline.push((cut.z, cut.x));
                }
                wet.push(cut);
            }
        }
        for k in 1..wet.len().saturating_sub(1) {
            let fan = [wet[0], wet[k], wet[k + 1]];
            let seen = (fan[1] - fan[0]).cross(fan[2] - fan[0]).y / 2.0;
            let (along, depth) = (fan.map(|at| at.z), fan.map(|at| at.y));
            volume += seen * depth.iter().sum::<f64>() / 3.0;
            volume_z += seen * product(along, depth);
            volume_y += seen * product(depth, depth) / 2.0;
            plane += seen;
            plane_z += seen * along.iter().sum::<f64>() / 3.0;
            plane_zz += seen * product(along, along);
        }
    }
    let flotation_z = plane_z / plane;
    let centre = skin_at / skin;
    // The added mass of the sections: (π / 2) · b² for each metre, and its
    // second moment about the centre of flotation.
    // One half-beam for each station: the widest. The half-beam is linear
    // between two stations, thus `b²` and `b² · σ²` are polynomials of the
    // degrees 2 and 4, and three points of Gauss and Legendre give their
    // integrals without an error.
    waterline.sort_by(|a, b| a.0.total_cmp(&b.0));
    waterline.dedup_by(|next, kept| {
        let same = (next.0 - kept.0).abs() < 1e-9;
        if same {
            kept.1 = kept.1.max(next.1);
        }
        same
    });
    let (mut heave_added, mut pitch_added) = (0.0, 0.0);
    let gauss = [
        (0.5 - 0.15_f64.sqrt(), 5.0 / 18.0),
        (0.5, 8.0 / 18.0),
        (0.5 + 0.15_f64.sqrt(), 5.0 / 18.0),
    ];
    for pair in waterline.windows(2) {
        let ((z0, b0), (z1, b1)) = (pair[0], pair[1]);
        for (at, weight) in gauss {
            let (z, b) = (z0 + (z1 - z0) * at, b0 + (b1 - b0) * at);
            let strip = std::f64::consts::FRAC_PI_2 * b * b * weight * (z1 - z0);
            heave_added += strip;
            pitch_added += strip * (z - flotation_z) * (z - flotation_z);
        }
    }
    Float {
        displaced: volume.abs(),
        buoyancy: [-volume_z / volume, volume_y / volume],
        waterplane: plane.abs(),
        flotation: -flotation_z,
        waterplane_moment: (plane_zz / plane - flotation_z * flotation_z) * plane.abs(),
        hull_centre: [-centre.z, centre.y],
        // About the transverse axis through the centre of flotation.
        hull_gyration: skin_zz / skin - 2.0 * centre.z * flotation_z + flotation_z * flotation_z,
        heave_added,
        pitch_added,
    }
}

/// A box 4 m long, 0.4 m wide and 0.3 m deep, open at the top, with 0.1 m
/// under the water and its centre 1 m toward the stern.
fn open_box() -> (Vec<DVec3>, Vec<[u32; 3]>) {
    let corner = |x: f64, y: f64, z: f64| DVec3::new(x, y, z);
    let (x, lo, hi, z0, z1) = (0.2, -0.1, 0.2, -1.0, 3.0);
    let positions = vec![
        corner(-x, lo, z0),
        corner(x, lo, z0),
        corner(x, lo, z1),
        corner(-x, lo, z1),
        corner(-x, hi, z0),
        corner(x, hi, z0),
        corner(x, hi, z1),
        corner(-x, hi, z1),
    ];
    let quads = [
        [0, 1, 2, 3],
        [0, 4, 5, 1],
        [1, 5, 6, 2],
        [2, 6, 7, 3],
        [3, 7, 4, 0],
    ];
    let triangles = quads
        .iter()
        .flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
        .collect();
    (positions, triangles)
}

/// The measures of a box are those of the manual calculation.
#[test]
fn a_box_has_the_float_of_the_manual_calculation() {
    let (positions, triangles) = open_box();
    let float = measure(&positions, &triangles);
    let near = |value: f64, expected: f64| (value - expected).abs() < 1e-9;
    assert!(near(float.displaced, 4.0 * 0.4 * 0.1), "{float:?}");
    assert!(near(float.buoyancy[0], -1.0) && near(float.buoyancy[1], -0.05));
    assert!(near(float.waterplane, 1.6) && near(float.flotation, -1.0));
    // b · l³ / 12.
    assert!(
        near(float.waterplane_moment, 0.4 * 64.0 / 12.0),
        "{float:?}"
    );
    // (π / 2) · 0.2² for each of 4 m, and its second moment l² / 12.
    let strip = std::f64::consts::FRAC_PI_2 * 0.04;
    assert!(near(float.heave_added, strip * 4.0), "{float:?}");
    assert!(near(float.pitch_added, strip * 64.0 / 12.0), "{float:?}");
}

/// The constants of `hull_float` are the measures of the hull mesh, to
/// their last digit. A change of the hull prints the new values.
#[test]
fn the_float_constants_are_the_hull_mesh() {
    let mesh = node_triangles(SHELL, "row:boat:hull").expect("the hull");
    let float = measure(&mesh.positions, &mesh.triangles);
    println!("{float:#?}");
    let pairs = [
        (float.displaced, record::DISPLACED, 1e-6),
        (float.buoyancy[0], record::BUOYANCY[0], 1e-5),
        (float.buoyancy[1], record::BUOYANCY[1], 1e-5),
        (float.waterplane, record::WATERPLANE, 1e-5),
        (float.flotation, record::FLOTATION, 1e-5),
        (float.waterplane_moment, record::WATERPLANE_MOMENT, 1e-5),
        (float.hull_centre[0], record::HULL_CENTRE[0], 1e-5),
        (float.hull_centre[1], record::HULL_CENTRE[1], 1e-5),
        (float.hull_gyration, record::HULL_GYRATION, 1e-4),
        (float.heave_added, record::HEAVE_ADDED, 1e-5),
        (float.pitch_added, record::PITCH_ADDED, 1e-5),
    ];
    for (at, (measured, recorded, step)) in pairs.into_iter().enumerate() {
        assert!(
            (measured - recorded).abs() <= 0.5 * step + 1e-12,
            "constant {at}: the mesh has {measured}, the record {recorded}"
        );
    }
    // The float carries the load of `docs/hero-fit.md`: 14 kg of boat and
    // 88.8 kg of athlete.
    assert!((float.displaced * record::WATER - 102.8).abs() < 0.5);
}
