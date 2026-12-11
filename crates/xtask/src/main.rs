// SPDX-License-Identifier: GPL-3.0-or-later
//! Development tasks (`cargo xtask <task>`).
//!
//! Only tasks that no standard tool covers live here, built and checked by
//! the one toolchain every contributor has (`tools/README.md`). `clap` reads
//! the command line: `cargo xtask --help` lists the tasks and each task's
//! `--help` its arguments; a usage error exits 2.

mod blender;
mod hero_fit;
mod launch_check;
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
    /// Run the Blender asset pipeline (tools/blender/).
    Blender(blender::Args),
    /// Measure the athlete against the single scull: pose it at the RowErg's
    /// phases and print Blender Phase 6's table against the authored shell,
    /// from the committed GLBs.
    HeroFit,
}

impl Task {
    #[must_use]
    fn name(&self) -> &'static str {
        match self {
            Self::LaunchCheck(_) => "launch-check",
            Self::Blender(_) => "blender",
            Self::HeroFit => "hero-fit",
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let name = cli.task.name();
    let result = match cli.task {
        Task::LaunchCheck(args) => launch_check::run(&args),
        Task::Blender(args) => blender::run(&args),
        Task::HeroFit => hero_fit::run(),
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
