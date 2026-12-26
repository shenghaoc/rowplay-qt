// SPDX-License-Identifier: GPL-3.0-or-later
//! Starts a packaged rowplay-qt binary in a clean environment and makes sure
//! that it exits without an error.
//!
//! Each package script runs this check on its output. With
//! `ROWPLAY_EXIT_AFTER_FRAMES`, the deployed binary renders that number of
//! frames and quits. The check fails on a non-zero exit, a timeout, or a
//! failure signature in the output.
//!
//! The environment has only the system directories in `PATH` and no
//! `DYLD_*`, `LD_LIBRARY_PATH`, `QT_*`, `QML*` or `QSG_*` variables. Thus a
//! bundle that uses the Qt install of the build machine fails.
//!
//! ```text
//! cargo run -p rowplay-platform --example launch_check -- BINARY [--platform NAME]
//!     [--frames N] [--timeout SECONDS] [--env KEY=VALUE ...] [--cwd DIR]
//! ```
//!
//! `--env` adds the variables that a platform must have to draw, for example
//! `DISPLAY` for Xvfb or `APPIMAGE_EXTRACT_AND_RUN` on a runner without FUSE.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, ExitCode, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use clap::Parser;

/// Output text that shows an incomplete bundle or a shell that did not load.
const FAILURE_SIGNATURES: &[&str] = &[
    "Library not loaded",                   // macOS dyld: a framework is missing
    "error while loading shared libraries", // glibc ld.so
    "could not be located in the dynamic link library", // Windows loader
    "is not installed",                     // QML: module "X" is not installed
    "is not a type",                        // QML: a module loaded without its plugin
    "QQmlApplicationEngine failed to load component",
    "Could not find the Qt platform plugin",
    "This application failed to start",
    "ReferenceError",
    "TypeError",
];

/// The variables that stay from the environment of the caller. None of them
/// can point the loader to a Qt install.
const KEEP: &[&str] = &[
    "HOME",
    "USER",
    "LOGNAME",
    "LANG",
    "LC_ALL",
    "TMPDIR",
    "TEMP",
    "TMP",
    // Windows: the loader needs SystemRoot; the CRT reads these.
    "SystemRoot",
    "SystemDrive",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "ProgramData",
    "COMSPEC",
    "PATHEXT",
    "windir",
    // Linux window system and session bus (keyring's Secret Service).
    "DISPLAY",
    "XAUTHORITY",
    "WAYLAND_DISPLAY",
    "XDG_RUNTIME_DIR",
    "XDG_SESSION_TYPE",
    "DBUS_SESSION_BUS_ADDRESS",
];

fn system_path() -> String {
    if cfg!(windows) {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        format!(r"{root}\System32;{root}")
    } else {
        "/usr/bin:/bin:/usr/sbin:/sbin".into()
    }
}

/// Launch a packaged binary from a clean environment; require a clean exit.
#[derive(Parser)]
struct Args {
    /// The packaged binary to launch.
    binary: PathBuf,
    /// The Qt platform plugin (`QT_QPA_PLATFORM`), such as `offscreen`.
    #[arg(long, value_name = "NAME")]
    platform: Option<String>,
    /// The number of frames that the shell renders before it quits.
    #[arg(long, value_name = "N", default_value_t = 30)]
    frames: u32,
    /// Seconds to wait for the exit.
    // Keep the timeout short. After a QML load failure the binary does not
    // exit (docs/qt-bridges-notes.md), and only the timeout finds it.
    #[arg(long, value_name = "SECONDS", default_value_t = 60.0)]
    timeout: f64,
    /// A variable to pass through to the binary (repeatable).
    #[arg(long, value_name = "KEY=VALUE", value_parser = key_value)]
    env: Vec<(String, String)>,
    /// The working directory (default: the temporary data directory).
    #[arg(long, value_name = "DIR")]
    cwd: Option<PathBuf>,
}

fn key_value(item: &str) -> std::result::Result<(String, String), String> {
    item.split_once('=')
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .ok_or_else(|| format!("expected KEY=VALUE, got {item:?}"))
}

/// Waits for `child` until `deadline`. Returns `Some(status)` on exit. On a
/// timeout, kills the child and returns `None`.
fn wait_until(child: &mut Child, deadline: Instant) -> std::io::Result<Option<ExitStatus>> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Returns the last `limit` bytes of `text`, cut on a character boundary.
fn tail(text: &str, limit: usize) -> &str {
    let mut start = text.len().saturating_sub(limit);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

/// Returns the exit code of `status`, or the reason why there is none.
fn describe(status: ExitStatus) -> String {
    status
        .code()
        .map_or_else(|| format!("{status}"), |code| code.to_string())
}

fn main() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let args = Args::parse();
    if !args.binary.exists() {
        eprintln!("launch-check: {} does not exist", args.binary.display());
        return Ok(ExitCode::from(2));
    }

    let mut env: BTreeMap<String, String> = KEEP
        .iter()
        .filter_map(|key| std::env::var(key).ok().map(|value| ((*key).into(), value)))
        .collect();
    env.insert("PATH".into(), system_path());
    env.insert("ROWPLAY_EXIT_AFTER_FRAMES".into(), args.frames.to_string());
    // On Windows, Qt sends qDebug and qWarning to OutputDebugString when
    // stderr is a pipe. The signature scan must have them on stderr.
    env.insert("QT_FORCE_STDERR_LOGGING".into(), "1".into());
    if let Some(platform) = &args.platform {
        env.insert("QT_QPA_PLATFORM".into(), platform.clone());
    }
    for (key, value) in &args.env {
        env.insert(key.clone(), value.clone());
    }

    // The check must not touch a real logbook cache.
    let temp = tempfile::Builder::new()
        .prefix("rowplay-launch-")
        .tempdir()?;
    env.insert("ROWPLAY_DATA_DIR".into(), temp.path().display().to_string());

    let started = Instant::now();
    let mut child = Command::new(args.binary.canonicalize()?)
        .current_dir(args.cwd.as_deref().unwrap_or(temp.path()))
        .env_clear()
        .envs(&env)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // One thread reads each pipe, thus a full pipe cannot block the child.
    fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<String> {
        let mut pipe = pipe.expect("the pipes were requested above");
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        })
    }
    let (out_reader, err_reader) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let status = wait_until(&mut child, started + Duration::from_secs_f64(args.timeout))?;
    let stdout = out_reader.join().expect("a pipe reader never panics");
    let stderr = err_reader.join().expect("a pipe reader never panics");
    let elapsed = started.elapsed().as_secs_f64();

    let Some(status) = status else {
        eprintln!("launch-check: FAIL — no exit after {:.0} s", args.timeout);
        eprintln!("{}", tail(&stderr, 4000));
        return Ok(ExitCode::FAILURE);
    };

    let output = format!("{stdout}{stderr}");
    let hits: Vec<&str> = output
        .lines()
        .filter(|line| FAILURE_SIGNATURES.iter().any(|sig| line.contains(sig)))
        .collect();
    if !status.success() || !hits.is_empty() {
        eprintln!(
            "launch-check: FAIL — exit {} after {elapsed:.1} s, {} failure signature(s)",
            describe(status),
            hits.len()
        );
        for line in hits {
            eprintln!("  {line}");
        }
        eprintln!("--- stderr (tail) ---");
        eprintln!("{}", tail(&stderr, 4000));
        return Ok(ExitCode::FAILURE);
    }
    let name = args
        .binary
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let platform = env.get("QT_QPA_PLATFORM").map_or("default", String::as_str);
    println!(
        "launch-check: ok — {name} rendered {} frames and exited 0 in {elapsed:.1} s (platform {platform})",
        args.frames
    );
    // A "Quick 3D is not functional" line is usual on an offscreen platform.
    let lines: Vec<&str> = stderr.trim().lines().collect();
    for line in lines.iter().rev().take(6).rev() {
        println!("  | {line}");
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::Args;
    use clap::CommandFactory as _;

    #[test]
    fn the_command_line_is_well_formed() {
        Args::command().debug_assert();
    }
}
