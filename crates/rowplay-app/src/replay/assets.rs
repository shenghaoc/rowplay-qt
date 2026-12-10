// SPDX-License-Identifier: GPL-3.0-or-later
//! Replay asset metadata (Phase 5a spec R2).
//!
//! The scene instantiates `balsam`-generated QML components from the
//! generated `RowPlay.ReplayAssets` module (bundled by `build.rs`), because a
//! `RuntimeLoader` scene is not addressable from QML — no `objectName` on the
//! imported nodes and no traversable `children` list — so neither the
//! material-role walk nor Phase 5b joint posing could reach it
//! (docs/qt-bridges-notes.md). `balsam`'s components name every node and
//! every `Joint` of the athlete's skin with its glTF bone names.
//!
//! The V3 pack and the athlete are embedded with `include_bytes!`, the same
//! bytes `build.rs` checks, and read once at first use by the readers in
//! `rowplay_viewmodel::replay`. The grip surfaces are the table `build.rs`
//! writes, since their measurement takes too long for start-up. Development
//! (`ROWPLAY_REPLAY_ASSETS`, or the repository assets in debug builds)
//! re-validates the on-disk pack at startup so an edited asset fails loudly
//! with its slot name instead of rendering wrong.

use std::sync::LazyLock;

use rowplay_viewmodel::replay::athlete::{Athlete, ShapeVertex, read_athlete, shape_vertices};
use rowplay_viewmodel::replay::glb::{self, V3Library};
use rowplay_viewmodel::replay::grip_surface::GripSurfaces;

static LIBRARY: LazyLock<V3Library> = LazyLock::new(|| {
    glb::validate_v3(include_bytes!(
        "../../../../assets/replay/rowplay-rigs-v3.glb"
    ))
    .expect("build.rs checked the V3 pack")
});

const ATHLETE_GLB: &[u8] = include_bytes!("../../../../assets/replay/authored/rowplay-athlete.glb");

static ATHLETE: LazyLock<Athlete> =
    LazyLock::new(|| read_athlete(ATHLETE_GLB).expect("build.rs read the athlete"));

#[allow(clippy::unreadable_literal, clippy::approx_constant)]
static GRIP_SURFACES: LazyLock<GripSurfaces> = LazyLock::new(|| {
    use rowplay_core::replay::hand_grip::{GripSection, GripShape, GripSurface};
    use rowplay_viewmodel::replay::grip_surface::MeasuredGrip;
    include!(concat!(env!("OUT_DIR"), "/replay_grip_surfaces.rs"))
});

/// `balsam`: the generated-component path (the only shipped mode).
pub const ASSET_MODE: &str = "balsam";

/// The bundled V3 pack's metadata: its templates, mesh roles and leaves.
#[must_use]
pub fn library() -> &'static V3Library {
    &LIBRARY
}

/// A leaf slot's mesh bounds (`min`, `max`), for the runtime shell fits.
#[must_use]
pub fn leaf_bounds(slot: &str) -> Option<([f64; 3], [f64; 3])> {
    LIBRARY
        .leaves
        .iter()
        .find(|leaf| leaf.slot == slot)
        .map(|leaf| leaf.bounds)
}

/// Every node name the loaded scene must contain (roots + leaves).
#[must_use]
pub fn scene_names() -> Vec<String> {
    let mut names: Vec<String> = LIBRARY
        .manifest
        .templates
        .iter()
        .map(|template| &template.template)
        .chain(LIBRARY.mesh_roles.iter().map(|entry| &entry.name))
        .cloned()
        .collect();
    names.sort();
    names.dedup();
    names
}

/// The athlete: its skin joints, rest hierarchy, roles and measured
/// constants, read from its GLB.
#[must_use]
pub fn embedded_athlete() -> &'static Athlete {
    &ATHLETE
}

/// The athlete's vertices that the corrective shapes `shapes` move
/// (`athlete::shape_vertices`), for the capture gate's probe.
#[must_use]
pub fn athlete_shape_vertices(shapes: std::ops::Range<usize>) -> Vec<ShapeVertex> {
    shape_vertices(ATHLETE_GLB, shapes).expect("build.rs read the athlete")
}

/// The grip closure's surfaces, measured by `build.rs` on the drawn
/// equipment in the athlete's closure frames
/// (`grip_surface::GripSurfaces::measure`).
#[must_use]
pub fn embedded_grip_surfaces() -> &'static GripSurfaces {
    &GRIP_SURFACES
}

/// The development asset directory, when an on-disk pack should be
/// re-validated at startup (the scene itself always loads the balsam bundle).
#[must_use]
pub fn dev_assets_dir() -> Option<std::path::PathBuf> {
    let configured = std::env::var("ROWPLAY_REPLAY_ASSETS").ok();
    let fallback = cfg!(debug_assertions).then(|| {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("replay")
            .to_string_lossy()
            .into_owned()
    });
    configured
        .or(fallback)
        .map(std::path::PathBuf::from)
        .filter(|dir| dir.join("rowplay-rigs-v3.glb").is_file())
}

/// Re-validates an on-disk pack (development path, spec R2.4).
///
/// # Errors
/// The named contract violation from [`glb::validate_v3`].
pub fn validate_on_disk(
    dev_dir: &std::path::Path,
    file: &str,
) -> Result<V3Library, glb::AssetError> {
    let bytes = std::fs::read(dev_dir.join(file))
        .map_err(|error| glb::AssetError::Container(error.to_string()))?;
    glb::validate_v3(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rowplay_viewmodel::replay::grip_surface::GripMeshes;

    fn asset(path: &str) -> Vec<u8> {
        let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/replay")
            .join(path);
        std::fs::read(&full).unwrap_or_else(|error| panic!("read {}: {error}", full.display()))
    }

    /// The table `build.rs` wrote compiles back to the measurement, floats
    /// included (`{:?}` writes the shortest form that reads back exactly).
    #[test]
    fn the_written_grip_surfaces_are_the_measurement() {
        let meshes = GripMeshes::read(
            &asset("authored/rowing-shell.glb"),
            &asset("rowplay-rigs-v3.glb"),
        )
        .expect("the drawn grips");
        assert_eq!(
            embedded_grip_surfaces(),
            &GripSurfaces::measure(embedded_athlete(), &meshes).expect("measured")
        );
    }
}
