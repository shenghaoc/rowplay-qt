// SPDX-License-Identifier: GPL-3.0-or-later
//! Development tasks (`cargo xtask <task>`).
//!
//! This crate has only the tasks that no standard tool does. See
//! `tools/README.md`. `clap` reads the command line: `cargo xtask --help`
//! lists the tasks, and the `--help` of each task gives its arguments. A
//! usage error exits with code 2.

mod assets;
mod blender;
mod hero_fit;
mod launch_check;
mod qmllint;
mod qmltypes;
mod util;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "cargo xtask",
    bin_name = "cargo xtask",
    about = "Development tasks for this repository",
    after_help = "Each task's source under crates/xtask/src/ has the details."
)]
struct Cli {
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Launch a packaged binary from a clean environment; require a clean exit.
    LaunchCheck(launch_check::Args),
    /// Fetch the pinned CC0 sources, or make the material maps from them.
    Assets(assets::Args),
    /// Run the Blender asset pipeline (tools/blender/).
    Blender(blender::Args),
    /// Measure the athlete against the single scull. Pose it at the phases of
    /// the RowErg and print the hero-fit table (docs/hero-fit.md) from the
    /// committed GLB files.
    HeroFit,
    /// Write qml/RowPlay/backend.qmltypes, the members of the Rust QML
    /// singletons, for qmllint.
    Qmltypes(qmltypes::Args),
    /// Run Qt's qmllint over qml/, after a build of rowplay-app. A warning
    /// fails it. A second run reports what the QML compiler cannot compile.
    Qmllint(qmllint::Args),
}

impl Task {
    #[must_use]
    fn name(&self) -> &'static str {
        match self {
            Self::LaunchCheck(_) => "launch-check",
            Self::Assets(_) => "assets",
            Self::Blender(_) => "blender",
            Self::HeroFit => "hero-fit",
            Self::Qmltypes(_) => "qmltypes",
            Self::Qmllint(_) => "qmllint",
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let name = cli.task.name();
    let result = match cli.task {
        Task::LaunchCheck(args) => launch_check::run(&args),
        Task::Assets(args) => assets::run(&args),
        Task::Blender(args) => blender::run(&args),
        Task::HeroFit => hero_fit::run(),
        Task::Qmltypes(args) => qmltypes::run(&args),
        Task::Qmllint(args) => qmllint::run(&args),
    };
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("xtask {name}: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::CommandFactory as _;

    #[test]
    fn the_command_line_is_well_formed() {
        Cli::command().debug_assert();
    }
}
