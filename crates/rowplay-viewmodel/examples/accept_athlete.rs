// SPDX-License-Identifier: GPL-3.0-or-later
//! Replaces the tracked athlete GLB with a new export (ADR 0021):
//! `accept_athlete EXPORT REPEAT`. `just blender-athlete` makes the two
//! exports and runs it.
//!
//! It replaces the file only if the two exports have the same bytes and the
//! replay accepts the athlete.

use std::path::{Path, PathBuf};

use rowplay_viewmodel::replay::athlete::read_athlete;
use rowplay_viewmodel::replay::body::BodySolver;
use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Returns the path of a tracked file of the authored pack.
fn authored(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/replay/authored")
        .join(name)
}

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()).into())
}

fn main() -> Result<()> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [export, repeat] = args.as_slice() else {
        return Err("usage: accept_athlete EXPORT REPEAT".into());
    };
    let staged = read(export)?;
    if staged != read(repeat)? {
        return Err(
            "the repeat export differs from the first; the tracked GLB was not replaced".into(),
        );
    }
    // Measure the grips as `build.rs` does.
    check_athlete(
        &staged,
        &read(&authored("rowing-shell.glb"))?,
        &read(&authored("ski-pole.glb"))?,
        &read(&authored("bike.glb"))?,
    )
    .map_err(|error| format!("{error}; the tracked GLB was not replaced"))?;
    let tracked = authored("rowplay-athlete.glb");
    std::fs::write(&tracked, &staged).map_err(|error| format!("{}: {error}", tracked.display()))?;
    println!(
        "repeat export byte-identical and accepted by the replay; replaced \
         assets/replay/authored/rowplay-athlete.glb"
    );
    Ok(())
}

/// Validates an exported athlete as the replay does: the read, the grip
/// measurement on the equipment and the body solver, which examines the
/// pivots of the reference strokes and the joint ranges.
fn check_athlete(athlete: &[u8], shell: &[u8], pole: &[u8], bike: &[u8]) -> Result<()> {
    let read = read_athlete(athlete)?;
    let meshes = GripMeshes::read(shell, pole, bike, athlete)?;
    let grips = GripSurfaces::measure(&read, &meshes)?;
    BodySolver::new(&read, grips)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracked(name: &str) -> Vec<u8> {
        read(&authored(name)).expect("a tracked GLB")
    }

    /// Returns the tracked athlete with a full turn added to the left pivot
    /// of the first reference stroke. The pose is the same, but the pivot is
    /// out of the range of the hand.
    fn turned_pivot() -> Vec<u8> {
        let glb = tracked("rowplay-athlete.glb");
        let length = u32::from_le_bytes(glb[12..16].try_into().expect("a chunk length")) as usize;
        let mut json: serde_json::Value =
            serde_json::from_slice(&glb[20..20 + length]).expect("the JSON chunk");
        let pivots = json["animations"][0]["extras"]["rowplayPolePivot"]["left"]
            .as_array_mut()
            .expect("the left pivots");
        for pivot in pivots {
            let turned = pivot.as_f64().expect("a pivot") + std::f64::consts::TAU;
            *pivot = serde_json::json!(turned);
        }
        let mut text = serde_json::to_vec(&json).expect("JSON");
        text.resize(text.len().next_multiple_of(4), b' ');
        let rest = &glb[20 + length..];
        let size = |bytes: usize| u32::try_from(bytes).expect("a size").to_le_bytes();
        let mut out = glb[..8].to_vec();
        out.extend(size(20 + text.len() + rest.len()));
        out.extend(size(text.len()));
        out.extend(b"JSON");
        out.extend(text);
        out.extend(rest);
        out
    }

    #[test]
    fn the_export_check_is_the_replays_own_validation() {
        let shell = tracked("rowing-shell.glb");
        let pole = tracked("ski-pole.glb");
        let bike = tracked("bike.glb");
        check_athlete(&tracked("rowplay-athlete.glb"), &shell, &pole, &bike)
            .expect("the tracked athlete");
        let refused =
            check_athlete(&turned_pivot(), &shell, &pole, &bike).expect_err("a full turn");
        assert!(refused.to_string().contains("pivot"), "{refused}");
    }
}
