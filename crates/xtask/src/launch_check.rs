// SPDX-License-Identifier: GPL-3.0-or-later
//! Launch a packaged rowplay-qt binary from a clean environment; require a
//! clean exit.
//!
//! The release bundles carry none of the debug-only gate hooks, so this is
//! the one check every package script runs on its output: start the
//! *deployed* binary with `ROWPLAY_EXIT_AFTER_FRAMES` (the shell renders that
//! many frames and quits — by then every Qt framework, platform plugin and
//! QML module the bundle must carry has been loaded), from an environment
//! stripped of every loader and Qt variable, and fail on a non-zero exit, a
//! timeout, or a loader / QML failure signature on stderr.
//!
//! It is deliberately blunt about the environment: `PATH` is cut to the
//! system directories, and `DYLD_*`, `LD_LIBRARY_PATH`, `QT_*`, `QML*` and
//! `QSG_*` are dropped, so a bundle that only works because the build
//! machine's Qt install is reachable fails here. (A macOS binary whose
//! `LC_RPATH` still points into the Qt install is caught separately by
//! `macos.sh`'s otool scan — dyld does not consult the environment for that.)
//!
//! ```text
//! cargo xtask launch-check BINARY [--platform NAME] [--frames N]
//!                          [--timeout SECONDS] [--env KEY=VALUE ...] [--cwd DIR]
//! ```
//!
//! `--env` passes through the few variables a platform needs to draw at all
//! (`DISPLAY` under Xvfb, `QSG_RHI_BACKEND` / `LIBGL_ALWAYS_SOFTWARE` for
//! Mesa, `APPIMAGE_EXTRACT_AND_RUN` for AppImages on FUSE-less runners).

use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use crate::util::{self, Result};

/// Any of these on stderr means the bundle is incomplete or the shell failed
/// to load, whatever the exit status says.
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

/// Kept from the caller's environment: enough to find the home directory and
/// a window system, nothing that could point the loader at a Qt install.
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

struct Args {
    binary: PathBuf,
    platform: Option<String>,
    frames: u32,
    timeout: f64,
    env: Vec<(String, String)>,
    cwd: Option<PathBuf>,
}

fn parse_args(args: &[String]) -> Result<Args> {
    let mut binary = None;
    let mut parsed = Args {
        binary: PathBuf::new(),
        platform: None,
        frames: 30,
        // A healthy bundle exits in a few seconds even under software GL; a
        // QML load failure never exits at all (docs/qt-bridges-notes.md #16),
        // so the timeout is the assertion that catches it — keep it short.
        timeout: 60.0,
        env: Vec::new(),
        cwd: None,
    };
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let mut value = |name: &str| -> Result<String> {
            iter.next()
                .cloned()
                .ok_or_else(|| format!("{name} expects a value").into())
        };
        match arg.as_str() {
            "--platform" => parsed.platform = Some(value("--platform")?),
            "--frames" => parsed.frames = value("--frames")?.parse()?,
            "--timeout" => parsed.timeout = value("--timeout")?.parse()?,
            "--env" => {
                let item = value("--env")?;
                let (key, val) = item
                    .split_once('=')
                    .ok_or_else(|| format!("--env expects KEY=VALUE, got {item:?}"))?;
                parsed.env.push((key.into(), val.into()));
            }
            "--cwd" => parsed.cwd = Some(PathBuf::from(value("--cwd")?)),
            other if binary.is_none() && !other.starts_with("--") => {
                binary = Some(PathBuf::from(other));
            }
            other => return Err(format!("unexpected argument {other:?}").into()),
        }
    }
    parsed.binary = binary.ok_or("usage: cargo xtask launch-check BINARY [options]")?;
    Ok(parsed)
}

pub fn run(args: &[String]) -> Result<ExitCode> {
    let args = match parse_args(args) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("launch-check: {error}");
            return Ok(ExitCode::from(2));
        }
    };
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
    // Qt on Windows routes qDebug/qWarning to OutputDebugString when stderr
    // is a pipe; the signature scan needs them on stderr everywhere.
    env.insert("QT_FORCE_STDERR_LOGGING".into(), "1".into());
    if let Some(platform) = &args.platform {
        env.insert("QT_QPA_PLATFORM".into(), platform.clone());
    }
    for (key, value) in &args.env {
        env.insert(key.clone(), value.clone());
    }

    // Hermetic: the probe must never touch a real logbook cache.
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
    // Drain both pipes on their own threads so a chatty child never blocks.
    fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<String> {
        let mut pipe = pipe.expect("the pipes were requested above");
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        })
    }
    let (out_reader, err_reader) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let status = util::wait_until(&mut child, started + Duration::from_secs_f64(args.timeout))?;
    let stdout = out_reader.join().expect("a pipe reader never panics");
    let stderr = err_reader.join().expect("a pipe reader never panics");
    let elapsed = started.elapsed().as_secs_f64();

    let Some(status) = status else {
        eprintln!("launch-check: FAIL — no exit after {:.0} s", args.timeout);
        eprintln!("{}", util::tail(&stderr, 4000));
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
            util::describe(status),
            hits.len()
        );
        for line in hits {
            eprintln!("  {line}");
        }
        eprintln!("--- stderr (tail) ---");
        eprintln!("{}", util::tail(&stderr, 4000));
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
    // The stderr tail is worth having in a CI log even on success: a font
    // alias warning is noise, a "Quick 3D is not functional" line under an
    // offscreen platform is expected, anything else is a lead.
    let lines: Vec<&str> = stderr.trim().lines().collect();
    for line in lines.iter().rev().take(6).rev() {
        println!("  | {line}");
    }
    Ok(ExitCode::SUCCESS)
}
