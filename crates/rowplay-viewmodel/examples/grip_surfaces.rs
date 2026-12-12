// SPDX-License-Identifier: GPL-3.0-or-later
//! Prints the grip surfaces as measured on the drawn equipment
//! (`replay::grip_surface`): for each sport and hand, the shape, the seat
//! radius, the roundness, the radii and the axial extents. Values are in mm,
//! truncated toward zero.

#![warn(clippy::shadow_unrelated)]

use rowplay_core::models::Sport;
use rowplay_core::replay::hand_grip::{GripShape, section_basis};
use rowplay_core::replay::vector::{dot, sub};
use rowplay_viewmodel::replay::athlete::{Side, read_athlete};
use rowplay_viewmodel::replay::body::athlete_hand_frame;
use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};

fn mm(metres: f64) -> String {
    if metres.is_finite() {
        format!("{:.2}", (metres * 100_000.0).trunc() / 100.0)
    } else {
        "inf".to_owned()
    }
}

/// Distance from the axis to the nearest point of an edge (m).
fn edge_distance([a, b]: [[f64; 2]; 2]) -> f64 {
    let along = [b[0] - a[0], b[1] - a[1]];
    let squared = along[0] * along[0] + along[1] * along[1];
    let t = if squared > 0.0 {
        (-(a[0] * along[0] + a[1] * along[1]) / squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a[0] + t * along[0]).hypot(a[1] + t * along[1])
}

/// Distance at which the ray from the axis along `direction` last crosses the
/// outline (m).
fn exit(edges: &[[[f64; 2]; 2]], direction: [f64; 2]) -> Option<f64> {
    let mut far = None;
    for &[a, b] in edges {
        let along = [b[0] - a[0], b[1] - a[1]];
        let denominator = direction[0] * along[1] - direction[1] * along[0];
        if denominator.abs() < 1e-15 {
            continue;
        }
        let t = (a[0] * along[1] - a[1] * along[0]) / denominator;
        let u = (a[0] * direction[1] - a[1] * direction[0]) / denominator;
        if t >= 0.0 && (0.0..=1.0).contains(&u) {
            far = Some(far.map_or(t, |far: f64| far.max(t)));
        }
    }
    far
}

/// Prints a summary of sections: for each tenth station, if the axis is
/// inside the outline, the nearest and farthest outline points, and the exit
/// of the ray toward the palm.
fn print_sections(sections: &[rowplay_core::replay::hand_grip::GripSection], palm: [f64; 2]) {
    let mut outside = 0;
    let mut departs = 0.0_f64;
    for (index, section) in sections.iter().enumerate() {
        // An odd number of crossings of the +x ray means that the axis is inside.
        let crossings = section
            .edges
            .iter()
            .filter(|[a, b]| {
                (a[1] > 0.0) != (b[1] > 0.0) && {
                    let x = a[0] + (0.0 - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
                    x > 0.0
                }
            })
            .count();
        let inside = crossings % 2 == 1;
        let near = section
            .edges
            .iter()
            .map(|&edge| edge_distance(edge))
            .fold(f64::INFINITY, f64::min);
        let far = section
            .edges
            .iter()
            .flat_map(|edge| edge.iter().map(|point| point[0].hypot(point[1])))
            .fold(0.0, f64::max);
        if inside {
            departs = departs.max(0.5 * (far - near));
        } else {
            outside += 1;
        }
        if index % 10 == 0 {
            println!(
                "    a {} axis {} near {} far {} palm {}",
                mm(section.axial),
                if inside { "inside" } else { "outside" },
                mm(near),
                mm(far),
                exit(&section.edges, palm).map_or("-".to_owned(), mm),
            );
        }
    }
    println!(
        "    the axis lies outside the drawn outline at {outside} of {} stations; where it is inside, an outline departs up to {} from round about it",
        sections.len(),
        mm(departs)
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let athlete = read_athlete(include_bytes!(
        "../../../assets/replay/authored/rowplay-athlete.glb"
    ))?;
    let meshes = GripMeshes::read(
        include_bytes!("../../../assets/replay/authored/rowing-shell.glb"),
        include_bytes!("../../../assets/replay/authored/ski-pole.glb"),
        include_bytes!("../../../assets/replay/rowplay-rigs-v3.glb"),
    )?;
    let surfaces = GripSurfaces::measure(&athlete, &meshes)?;
    for sport in [Sport::Rower, Sport::Skierg, Sport::Bike] {
        for side in Side::BOTH {
            let grip = surfaces.grip(sport, side);
            let kind = match &grip.surface.shape {
                GripShape::Cylinder => "cylinder".to_owned(),
                GripShape::Revolution(profile) => format!("revolution, {} stations", profile.len()),
                GripShape::Sections(sections) => format!("sections, {} stations", sections.len()),
            };
            println!(
                "{sport:?} {side:?}: {kind}; seat {} ; round within {} ; radii {} ; extent {}..{} ; drawn {}..{}",
                mm(grip.surface.radius),
                grip.roundness.map_or("-".to_owned(), mm),
                grip.radii.map_or("-".to_owned(), |[low, high]| format!(
                    "{}..{}",
                    mm(low),
                    mm(high)
                )),
                mm(grip.extent[0]),
                mm(grip.extent[1]),
                mm(grip.drawn[0]),
                mm(grip.drawn[1]),
            );
            if side == Side::Right
                && let GripShape::Revolution(profile) = &grip.surface.shape
            {
                for station in profile.iter().step_by(4) {
                    println!("    a {} r {}", mm(station[0]), mm(station[1]));
                }
            }
            if side == Side::Right
                && let GripShape::Sections(sections) = &grip.surface.shape
            {
                // The station of the palm and its direction across the axis,
                // as in `seat_on` of `grip_surface`.
                let frame = athlete_hand_frame(&athlete, side);
                let thumbward = frame.thumbward(side.sign());
                let centre = frame.channel_centre(grip.surface.radius);
                let [first, second] = section_basis(centre, thumbward);
                let palm = sub(frame.palm_contact, centre);
                let axial = dot(palm, thumbward);
                let across = sub(palm, thumbward.map(|value| value * axial));
                let length = dot(across, across).sqrt();
                let direction = [dot(across, first) / length, dot(across, second) / length];
                println!(
                    "    the palm's station {} mm, its direction across the axis [{:.4}, {:.4}]",
                    mm(axial),
                    direction[0],
                    direction[1]
                );
                print_sections(sections, direction);
            }
        }
    }
    Ok(())
}
