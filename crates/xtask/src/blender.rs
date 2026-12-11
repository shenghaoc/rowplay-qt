// SPDX-License-Identifier: GPL-3.0-or-later
//! Drive the Blender asset pipeline (`tools/blender/`).
//!
//! `cargo xtask blender <part>` runs Blender in the background with factory
//! startup and `PYTHONHASHSEED=0`, and with `--python-exit-code 1` so a
//! Python exception fails the run. `assets` is the whole pack
//! (`build_all.py`); the other build parts pass `--only <part>`; `athlete`
//! runs `export_athlete.py` twice into staging, requires the repeat to be
//! byte-identical and the replay's athlete and solver validation to accept
//! the staged GLB, and only then replaces the tracked one
//! (`tools/blender/README.md`, "Phase 5.4 modelled athlete"). The reviewed
//! source's SHA-256 is the exporter's review gate, so the athlete part takes
//! it as a required argument and never computes it from the file.
//!
//! The pipeline targets Blender 5: any 5.x release, never a named minor or
//! patch, and never Blender 4 or older. Blender is located through the
//! `BLENDER` environment variable, then `blender` on `PATH`, then the OS's
//! standard install locations (Windows: `Blender Foundation\Blender 5*`
//! under Program Files; macOS:
//! `/Applications/Blender.app/Contents/MacOS/Blender`); a candidate's
//! `--version` must report major 5, and nothing finer is checked.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use rowplay_viewmodel::replay::athlete::read_athlete;
use rowplay_viewmodel::replay::body::BodySolver;
use rowplay_viewmodel::replay::grip_surface::{GripMeshes, GripSurfaces};

use crate::util::{self, Result};

/// `cargo xtask blender`'s arguments.
#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    part: Part,
}

/// The part of the pipeline to run.
#[derive(clap::Subcommand)]
enum Part {
    /// The whole asset pack (`build_all.py`).
    Assets,
    /// The rowing shell.
    Shell,
    /// The ski poles.
    SkiPole,
    /// The water.
    Water,
    /// The environment.
    Environment,
    /// The far bank's tree line.
    Impostors,
    /// The dressing.
    Dressing,
    /// The sport skies.
    SportSkies,
    /// Export the reviewed athlete twice into staging and replace the
    /// tracked GLB only if the repeat is byte-identical and the replay
    /// accepts it.
    Athlete {
        /// The reviewed source's SHA-256 (`MANIFEST.json`'s athlete record
        /// names it). It is a review gate, never computed from the file.
        #[arg(long, value_name = "SHA")]
        source_sha256: String,
    },
}

/// The athlete's export, under `assets/replay/authored/`.
const ATHLETE_GLB: &str = "rowplay-athlete.glb";

pub fn run(args: &Args) -> Result<ExitCode> {
    let only = match &args.part {
        Part::Assets => None,
        Part::Shell => Some("shell"),
        Part::SkiPole => Some("ski-pole"),
        Part::Water => Some("water"),
        Part::Environment => Some("environment"),
        Part::Impostors => Some("impostors"),
        Part::Dressing => Some("dressing"),
        Part::SportSkies => Some("sport-skies"),
        Part::Athlete { source_sha256 } => return athlete(source_sha256),
    };
    let mut command = pipeline(&locate()?, &util::repo_root(), "tools/blender/build_all.py");
    if let Some(only) = only {
        command.args(["--", "--only", only]);
    }
    run_to_end(&mut command)
}

/// Validate and export the reviewed athlete (ADR 0021): two staged exports
/// that must repeat byte for byte, and that the replay accepts, before the
/// tracked GLB under `assets/replay/authored/` is replaced.
fn athlete(sha: &str) -> Result<ExitCode> {
    let root = util::repo_root();
    let blender = locate()?;
    let stages = [
        root.join("build/athlete-export"),
        root.join("build/athlete-repeat"),
    ];
    for stage in &stages {
        if let Err(error) = std::fs::remove_dir_all(stage) {
            if error.kind() != std::io::ErrorKind::NotFound {
                return Err(format!("{}: {error}", stage.display()).into());
            }
        }
        let mut command = pipeline(&blender, &root, "tools/blender/export_athlete.py");
        command
            .args(["--", "--source-sha256", sha, "--output"])
            .arg(stage.join(ATHLETE_GLB));
        // A failed run is the `Err`; the `Ok` code is always success.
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
    // The grips are measured on the equipment the app draws, as `build.rs`
    // measures them.
    let shell = read(&root.join("assets/replay/authored/rowing-shell.glb"))?;
    let pole = read(&root.join("assets/replay/authored/ski-pole.glb"))?;
    let rigs = read(&root.join("assets/replay/rowplay-rigs-v3.glb"))?;
    check_athlete(&staged, &shell, &pole, &rigs)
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

/// The replay's own validation of an exported athlete: it reads, its grips
/// measure on the drawn equipment (`shell`, `pole`, `rigs`), and the body solver
/// takes it, the reference strokes' pivots and joint ranges included.
fn check_athlete(athlete: &[u8], shell: &[u8], pole: &[u8], rigs: &[u8]) -> Result<()> {
    let read = read_athlete(athlete)?;
    let meshes = GripMeshes::read(shell, pole, rigs)?;
    let grips = GripSurfaces::measure(&read, &meshes)?;
    BodySolver::new(&read, grips)?;
    Ok(())
}

/// The invocation every part shares.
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

/// Find a Blender 5 (any 5.x release). A candidate of another major is
/// rejected, and the error names every place looked.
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

/// The OS's standard install locations, newest install first. A location
/// with nothing to try is reported through `looked` instead.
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
        // Shorter-then-lexical puts "Blender 5.9" before "Blender 5.10";
        // reversed, the newest same-prefix install comes first.
        found.sort_by(|a, b| {
            let key = |path: &PathBuf| (path.as_os_str().len(), path.clone());
            key(b).cmp(&key(a))
        });
        return found;
    }
    Vec::new()
}

/// The major release of the Blender at `path`, read from `--version`.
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

    /// The tracked athlete with a full turn added to the first reference
    /// stroke's left pivot at every sample: the same pose, which two exports
    /// would repeat byte for byte, outside the hand's range.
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
        let rigs = tracked("rowplay-rigs-v3.glb");
        check_athlete(
            &tracked("authored/rowplay-athlete.glb"),
            &shell,
            &pole,
            &rigs,
        )
        .expect("the tracked athlete");
        let refused =
            check_athlete(&turned_pivot(), &shell, &pole, &rigs).expect_err("a full turn");
        assert!(refused.to_string().contains("pivot"), "{refused}");
    }
}
