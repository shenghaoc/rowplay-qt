// SPDX-License-Identifier: GPL-3.0-or-later
//! Runs the Blender asset pipeline. `tools/blender/README.md` gives the
//! parts, the Blender search order and the flags of each run.
//!
//! The parts other than `assets` and `athlete` use `--only <part>`. The
//! `--version` output of a candidate Blender must give major 5.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use rowplay_viewmodel::replay::athlete::read_athlete;
use rowplay_viewmodel::replay::body::BodySolver;
use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};

use crate::util::{self, Result};

/// The arguments of `cargo xtask blender`.
#[derive(clap::Args)]
pub(crate) struct Args {
    #[command(subcommand)]
    part: Part,
}

/// The part of the pipeline to run.
#[derive(clap::Subcommand)]
enum Part {
    /// The whole asset pack (`build_all.py`).
    Assets,
    /// The buoys of the rowing lanes.
    Buoys,
    /// The rowing shell.
    Shell,
    /// The ski poles.
    SkiPole,
    /// The BikeErg bicycle.
    Bike,
    /// The water.
    Water,
    /// The rowing environment.
    Environment,
    /// The cards of the far trees of the rowing environment.
    Impostors,
    /// The dressing.
    Dressing,
    /// The SkiErg environment.
    SkiEnvironment,
    /// The cards of the SkiErg ridges.
    SkiImpostors,
    /// The SkiErg structures and floodlights.
    SkiDressing,
    /// The BikeErg velodrome.
    Velodrome,
    /// Export the reviewed athlete two times to staging. Replace the tracked
    /// GLB only if the two exports are identical and the replay accepts it.
    Athlete {
        /// The SHA-256 of the reviewed source (the athlete record of
        /// `MANIFEST.json` names it). It is a review gate: the task does not
        /// compute it from the file.
        #[arg(long, value_name = "SHA")]
        source_sha256: String,
    },
}

/// The file name of the athlete export in `assets/replay/authored/`.
const ATHLETE_GLB: &str = "rowplay-athlete.glb";

pub(crate) fn run(args: &Args) -> Result<ExitCode> {
    let only = match &args.part {
        Part::Assets => None,
        Part::Buoys => Some("buoys"),
        Part::Shell => Some("shell"),
        Part::SkiPole => Some("ski-pole"),
        Part::Bike => Some("bike"),
        Part::Water => Some("water"),
        Part::Environment => Some("environment"),
        Part::Impostors => Some("impostors"),
        Part::Dressing => Some("dressing"),
        Part::SkiEnvironment => Some("ski-environment"),
        Part::SkiImpostors => Some("ski-impostors"),
        Part::SkiDressing => Some("ski-dressing"),
        Part::Velodrome => Some("velodrome"),
        Part::Athlete { source_sha256 } => return athlete(source_sha256),
    };
    let mut command = pipeline(&locate()?, &util::repo_root(), "tools/blender/build_all.py");
    // The exporters of the SkiErg environment and dressing examine them
    // against the course.
    let course = rowplay_viewmodel::replay::piste::environment_contract().to_string();
    command.args(["--", "--ski-course", &course]);
    if let Some(only) = only {
        command.args(["--only", only]);
    }
    run_to_end(&mut command)
}

/// Validates and exports the reviewed athlete (ADR 0021).
fn athlete(sha: &str) -> Result<ExitCode> {
    let root = util::repo_root();
    let blender = locate()?;
    let stages = [
        root.join("build/athlete-export"),
        root.join("build/athlete-repeat"),
    ];
    for stage in &stages {
        if let Err(error) = std::fs::remove_dir_all(stage)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(format!("{}: {error}", stage.display()).into());
        }
        let mut command = pipeline(&blender, &root, "tools/blender/export_athlete.py");
        command
            .args(["--", "--source-sha256", sha, "--output"])
            .arg(stage.join(ATHLETE_GLB));
        // A failed run gives the `Err`. The `Ok` code is always success.
        let _ = run_to_end(&mut command)?;
    }
    let read =
        |path: &Path| std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()));
    let staged = read(&stages[0].join(ATHLETE_GLB))?;
    if staged != read(&stages[1].join(ATHLETE_GLB))? {
        return Err(format!(
            "{ATHLETE_GLB}: the repeat export differs from the first; the tracked GLB              was not replaced"
        )
        .into());
    }
    // Measure the grips as `build.rs` does.
    let shell = read(&root.join("assets/replay/authored/rowing-shell.glb"))?;
    let pole = read(&root.join("assets/replay/authored/ski-pole.glb"))?;
    let bike = read(&root.join("assets/replay/authored/bike.glb"))?;
    check_athlete(&staged, &shell, &pole, &bike)
        .map_err(|error| format!("{ATHLETE_GLB}: {error}; the tracked GLB was not replaced"))?;
    std::fs::copy(
        stages[0].join(ATHLETE_GLB),
        root.join("assets/replay/authored").join(ATHLETE_GLB),
    )
    .map_err(|error| format!("{ATHLETE_GLB}: {error}"))?;
    println!(
        "repeat export byte-identical and accepted by the replay; replaced \
         assets/replay/authored/{ATHLETE_GLB}"
    );
    Ok(ExitCode::SUCCESS)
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

/// Returns the Blender command that all parts share.
fn pipeline(blender: &Path, root: &Path, script: &str) -> Command {
    let mut command = Command::new(blender);
    command.current_dir(root).env("PYTHONHASHSEED", "0").args([
        "-b",
        "--factory-startup",
        "--python-exit-code",
        "1",
        "-P",
        script,
    ]);
    command
}

fn run_to_end(command: &mut Command) -> Result<ExitCode> {
    let status = command
        .status()
        .map_err(|error| format!("could not run {}: {error}", command.get_program().display()))?;
    if status.success() {
        Ok(ExitCode::SUCCESS)
    } else {
        Err(format!("Blender exited with {}", util::describe(status)).into())
    }
}

/// Finds a Blender 5. The error gives each location examined.
fn locate() -> Result<PathBuf> {
    if let Some(explicit) = std::env::var_os("BLENDER") {
        let explicit = PathBuf::from(explicit);
        return match major_of(&explicit) {
            Ok(5) => Ok(explicit),
            Ok(major) => Err(format!(
                "BLENDER points at Blender {major} ({}); Blender 5 is required \
                 (any 5.x release)",
                explicit.display()
            )
            .into()),
            Err(error) => Err(format!("BLENDER ({}): {error}", explicit.display()).into()),
        };
    }
    let mut looked = vec!["the BLENDER environment variable (unset)".to_owned()];
    let on_path = PathBuf::from("blender");
    match major_of(&on_path) {
        Ok(5) => return Ok(on_path),
        Ok(major) => looked.push(format!("`blender` on PATH (Blender {major})")),
        Err(_) => looked.push("`blender` on PATH (not found)".to_owned()),
    }
    for candidate in standard_locations(&mut looked) {
        match major_of(&candidate) {
            Ok(5) => return Ok(candidate),
            Ok(major) => looked.push(format!("{} (Blender {major})", candidate.display())),
            Err(error) => looked.push(format!("{} ({error})", candidate.display())),
        }
    }
    Err(format!(
        "no Blender 5 found (any 5.x release; blender.org has builds): looked at {}",
        looked.join(", ")
    )
    .into())
}

/// Returns the standard install locations, newest install first. `looked`
/// records a location without a candidate.
fn standard_locations(looked: &mut Vec<String>) -> Vec<PathBuf> {
    if cfg!(target_os = "macos") {
        return vec![PathBuf::from(
            "/Applications/Blender.app/Contents/MacOS/Blender",
        )];
    }
    if cfg!(target_os = "windows") {
        let program_files = std::env::var_os("ProgramFiles")
            .map_or_else(|| PathBuf::from(r"C:\Program Files"), PathBuf::from);
        let foundation = program_files.join("Blender Foundation");
        let mut found = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&foundation) {
            for entry in entries.flatten() {
                if entry.file_name().to_string_lossy().starts_with("Blender 5") {
                    let exe = entry.path().join("blender.exe");
                    if exe.is_file() {
                        found.push(exe);
                    }
                }
            }
        }
        if found.is_empty() {
            looked.push(format!(
                "{} (no Blender 5 install)",
                foundation.join("Blender 5*").display()
            ));
        }
        // Sort by length, then by text, to put "Blender 5.9" before
        // "Blender 5.10". The reverse puts the newest install first.
        found.sort_by(|a, b| {
            let key = |path: &PathBuf| (path.as_os_str().len(), path.clone());
            key(b).cmp(&key(a))
        });
        return found;
    }
    Vec::new()
}

/// Returns the major release of the Blender at `path`.
fn major_of(path: &Path) -> Result<u32> {
    let output = Command::new(path)
        .arg("--version")
        .output()
        .map_err(|error| format!("could not run --version: {error}"))?;
    if !output.status.success() {
        return Err(format!("--version exited with {}", util::describe(output.status)).into());
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|line| line.strip_prefix("Blender "))
        .and_then(|rest| rest.split('.').next())
        .and_then(|major| major.trim().parse().ok())
        .ok_or_else(|| "no `Blender <release>` line in its --version output".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracked(path: &str) -> Vec<u8> {
        std::fs::read(util::repo_root().join("assets/replay").join(path)).expect("a tracked GLB")
    }

    /// Returns the tracked athlete with a full turn added to the left pivot
    /// of the first reference stroke. The pose is the same, but the pivot is
    /// out of the range of the hand.
    fn turned_pivot() -> Vec<u8> {
        let glb = tracked("authored/rowplay-athlete.glb");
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
        let shell = tracked("authored/rowing-shell.glb");
        let pole = tracked("authored/ski-pole.glb");
        let bike = tracked("authored/bike.glb");
        check_athlete(
            &tracked("authored/rowplay-athlete.glb"),
            &shell,
            &pole,
            &bike,
        )
        .expect("the tracked athlete");
        let refused =
            check_athlete(&turned_pivot(), &shell, &pole, &bike).expect_err("a full turn");
        assert!(refused.to_string().contains("pivot"), "{refused}");
    }
}
