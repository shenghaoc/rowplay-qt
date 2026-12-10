// SPDX-License-Identifier: GPL-3.0-or-later
//! Development tasks (`cargo xtask <task>`).
//!
//! Only tasks that no standard tool covers live here, built and checked by
//! the one toolchain every contributor has (`tools/README.md`).

mod blender;
mod hero_fit;
mod launch_check;
mod util;

use std::process::ExitCode;

const USAGE: &str = "\
usage: cargo xtask <task> [args]

tasks:
  launch-check BINARY [...]     launch a packaged binary from a clean environment
  blender PART [...]            run the Blender asset pipeline (tools/blender/)
  hero-fit                      measure the athlete against the single scull

each task's --help (or its source under crates/xtask/src/) has the details";

/// One usage block per task; the details are each task's module docs.
fn task_help(task: &str) -> Option<&'static str> {
    Some(match task {
        "launch-check" => {
            "usage: cargo xtask launch-check BINARY [--platform NAME] [--frames N]\n\
             \x20                               [--timeout SECONDS] [--env KEY=VALUE ...] [--cwd DIR]\n\
             Launch a packaged rowplay-qt binary from a clean environment; require a clean exit."
        }
        "blender" => {
            "usage: cargo xtask blender <assets|shell|water|environment|dressing|sport-skies|athlete>\n\
             \x20                         [--source-sha256 SHA]\n\
             Run the Blender asset pipeline (tools/blender/) with Blender 5, any 5.x release,\n\
             found through BLENDER, `blender` on PATH, then the OS's standard install locations.\n\
             athlete requires --source-sha256: the reviewed source's SHA-256, a review gate\n\
             that is never computed from the file."
        }
        "hero-fit" => {
            "usage: cargo xtask hero-fit
             Pose the athlete at the RowErg's phases and print Blender Phase 6's table
             against the authored shell, from the committed GLBs."
        }
        _ => return None,
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((task, rest)) = args.split_first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if let (Some(help), [flag]) = (task_help(task), rest) {
        if flag == "--help" || flag == "-h" {
            println!("{help}");
            return ExitCode::SUCCESS;
        }
    }
    let result = match task.as_str() {
        "launch-check" => launch_check::run(rest),
        "blender" => blender::run(rest),
        "hero-fit" => hero_fit::run(rest),
        "--help" | "-h" | "help" => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        other => {
            eprintln!("xtask: unknown task {other:?}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("xtask {task}: {error}");
            ExitCode::FAILURE
        }
    }
}
