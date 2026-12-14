// SPDX-License-Identifier: GPL-3.0-or-later
//! Runs Qt's qmllint over the QML of the application
//! (docs/design-system.md, "qmllint").
//!
//! Build `rowplay-app` first: the replay imports `RowPlay.ReplayAssets`,
//! which `build.rs` generates in its out directory (`replay-balsam/`).
//! Without `--generated`, the task takes the newest `replay-balsam/` of
//! `rowplay-app` below the target directory (`CARGO_TARGET_DIR`, or
//! `target/`). `QMLLINT` names the qmllint binary. The default is the one
//! in `QT_INSTALL_BINS` of qmake (`QMAKE`, or `qmake` on `PATH`).
//!
//! Run 1 fails on a warning (`qml/.qmllint.ini`). Run 2 turns on the
//! compiler category and lists each function and binding that qmlsc cannot
//! compile, with the location of each message. Run 2 is a report and does not fail: the build does not compile
//! QML ahead of time (`rcc --binary` stores the source). With
//! `GITHUB_STEP_SUMMARY` set, the report also goes to the job summary.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::SystemTime;

use serde::Deserialize;

use crate::util::{self, Result};

/// The arguments of `cargo xtask qmllint`.
#[derive(clap::Args)]
pub(crate) struct Args {
    /// The generated RowPlay.ReplayAssets module: replay-balsam/ in the out
    /// directory of the rowplay-app build. The default is the newest one
    /// below the target directory.
    #[arg(long, value_name = "DIR")]
    generated: Option<PathBuf>,
}

/// The directory of the generated module in the out directory of `build.rs`.
const GENERATED: &str = "replay-balsam";

pub(crate) fn run(args: &Args) -> Result<ExitCode> {
    let root = util::repo_root();
    let generated = if let Some(dir) = &args.generated {
        dir.clone()
    } else {
        let target = std::env::var_os("CARGO_TARGET_DIR")
            .filter(|value| !value.is_empty())
            .map_or_else(|| root.join("target"), PathBuf::from);
        find_generated(&target).ok_or_else(|| {
            format!(
                "no generated RowPlay.ReplayAssets ({GENERATED}/qmldir of rowplay-app \
                 below {}): build rowplay-app first, or give --generated",
                target.display()
            )
        })?
    };
    if !generated.join("qmldir").is_file() {
        return Err(format!("{} has no qmldir", generated.display()).into());
    }
    let qmllint = qmllint_binary()?;

    // The module directory must be RowPlay/ReplayAssets on an import path.
    // A copy of the QML files is sufficient, and needs no symbolic link.
    let imports = tempfile::tempdir()?;
    copy_module(&generated, &imports.path().join("RowPlay/ReplayAssets"))?;

    let files = tracked_qml(&root)?;
    let mut common: Vec<OsString> = vec![
        "-I".into(),
        root.join("qml").into(),
        "-I".into(),
        imports.path().into(),
        "--resource".into(),
        root.join("qml/rowplay.qrc").into(),
    ];
    common.extend(files.iter().map(OsString::from));
    let command = || {
        let mut command = Command::new(&qmllint);
        command.current_dir(&root);
        command
    };
    let start = |error: std::io::Error| format!("cannot run {}: {error}", qmllint.display());

    command().arg("--version").status().map_err(start)?;
    println!("qmllint: {} files", files.len());
    let status = command().args(&common).status().map_err(start)?;
    if !status.success() {
        return Err(format!("qmllint exited with {}", util::describe(status)).into());
    }
    println!("qmllint: no warnings");

    // The compiler report. The JSON gives each message of the category.
    let output = command()
        .args([
            "--compiler",
            "warning",
            "--max-warnings",
            "-1",
            "--json",
            "-",
        ])
        .args(&common)
        .output()
        .map_err(start)?;
    let (entries, other) = compiler_entries(&output.stdout, &root).map_err(|error| {
        format!(
            "the compiler run gave no JSON report ({error}): {}",
            util::tail(&String::from_utf8_lossy(&output.stderr), 2000)
        )
    })?;
    let text = report(&entries, other);
    println!("{text}");
    if let Some(summary) = std::env::var_os("GITHUB_STEP_SUMMARY").filter(|v| !v.is_empty()) {
        std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(summary)?
            .write_all(text.as_bytes())?;
    }
    Ok(ExitCode::SUCCESS)
}

/// Returns the qmllint binary: `QMLLINT`, or the one in `QT_INSTALL_BINS` of
/// qmake (`QMAKE`, or `qmake` on `PATH`), as `build.rs` finds its Qt tools.
fn qmllint_binary() -> Result<PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    if let Some(qmllint) = set("QMLLINT") {
        return Ok(qmllint.into());
    }
    let qmake = set("QMAKE").unwrap_or_else(|| "qmake".into());
    let shown = Path::new(&qmake).display().to_string();
    let output = Command::new(&qmake)
        .args(["-query", "QT_INSTALL_BINS"])
        .output()
        .map_err(|error| {
            format!("cannot run {shown} ({error}): put qmake on PATH, or set QMAKE or QMLLINT")
        })?;
    let bins = String::from_utf8(output.stdout)?;
    let bins = bins.trim();
    if !output.status.success() || bins.is_empty() {
        return Err(format!("{shown} -query QT_INSTALL_BINS gave no directory").into());
    }
    Ok(Path::new(bins).join(format!("qmllint{}", std::env::consts::EXE_SUFFIX)))
}

/// Returns each tracked `.qml` file below `qml/`, from the repository root.
fn tracked_qml(root: &Path) -> Result<Vec<String>> {
    let output = Command::new("git")
        .current_dir(root)
        .args(["ls-files", "-z", "--", "qml/*.qml"])
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if !output.status.success() {
        return Err(format!("git ls-files exited with {}", util::describe(output.status)).into());
    }
    let files: Vec<String> = String::from_utf8(output.stdout)?
        .split('\0')
        .filter(|file| !file.is_empty())
        .map(str::to_owned)
        .collect();
    if files.is_empty() {
        return Err("git lists no qml/*.qml file".into());
    }
    Ok(files)
}

/// Returns the newest `replay-balsam/` of a `rowplay-app` build below
/// `target`. Cargo puts the out directory of a build script at
/// `build/rowplay-app-<hash>/out` or at `build/rowplay-app/<hash>/out`, in
/// `<target>/<profile>` or `<target>/<triple>/<profile>`.
#[must_use]
fn find_generated(target: &Path) -> Option<PathBuf> {
    let mut build_dirs = Vec::new();
    collect_build_dirs(target, 3, &mut build_dirs);
    let mut newest: Option<(SystemTime, PathBuf)> = None;
    for package in build_dirs.iter().flat_map(|dir| subdirs(dir)) {
        let is_app = package
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with("rowplay-app"));
        if !is_app {
            continue;
        }
        for base in std::iter::once(package.clone()).chain(subdirs(&package)) {
            let generated = base.join("out").join(GENERATED);
            let Ok(modified) = generated
                .join("qmldir")
                .metadata()
                .and_then(|m| m.modified())
            else {
                continue;
            };
            if newest.as_ref().is_none_or(|(time, _)| modified > *time) {
                newest = Some((modified, generated));
            }
        }
    }
    newest.map(|(_, generated)| generated)
}

/// Collects each directory with the name `build`, at most `depth` levels
/// below `dir`.
fn collect_build_dirs(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }
    for sub in subdirs(dir) {
        if sub.file_name().is_some_and(|name| name == "build") {
            found.push(sub);
        } else {
            collect_build_dirs(&sub, depth - 1, found);
        }
    }
}

/// Returns the directories in `dir`. A directory that cannot be read has
/// none.
fn subdirs(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir())
        .collect()
}

/// Copies the files of a QML module that qmllint reads (`qmldir`, `.qml` and
/// `.qmltypes`) from `from` to `to`. The meshes and the textures stay.
fn copy_module(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let path = entry?.path();
        let Some(name) = path.file_name() else {
            continue;
        };
        if path.is_dir() {
            copy_module(&path, &to.join(name))?;
        } else if name == "qmldir"
            || path
                .extension()
                .is_some_and(|ext| ext == "qml" || ext == "qmltypes")
        {
            std::fs::copy(&path, to.join(name))?;
        }
    }
    Ok(())
}

/// The JSON report of qmllint (`--json`).
#[derive(Deserialize)]
struct Report {
    files: Vec<FileReport>,
}

#[derive(Deserialize)]
struct FileReport {
    filename: String,
    #[serde(default)]
    warnings: Vec<Warning>,
}

#[derive(Deserialize)]
struct Warning {
    id: Option<String>,
    line: Option<u32>,
    column: Option<u32>,
    message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Function,
    Binding,
}

/// One compiler message: the function or binding that qmlsc cannot compile,
/// and the location of the expression that it refuses. The order is the
/// order of the report: by file, then by source location.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    file: String,
    line: u32,
    column: u32,
    kind: Kind,
    name: String,
}

/// Returns the entries of the compiler category in the JSON of qmllint, and
/// the number of compiler messages that name no function or binding. Two
/// messages are one entry only if the file, the location, the kind and the
/// name agree.
fn compiler_entries(json: &[u8], root: &Path) -> Result<(BTreeSet<Entry>, usize)> {
    let parsed: Report = serde_json::from_slice(json)?;
    let mut entries = BTreeSet::new();
    let mut other = 0;
    for file in parsed.files {
        let name = relative(&file.filename, root);
        for warning in file.warnings {
            if warning.id.as_deref() != Some("compiler") {
                continue;
            }
            match subject(&warning.message) {
                Some((kind, subject)) => {
                    entries.insert(Entry {
                        file: name.clone(),
                        line: warning.line.unwrap_or(0),
                        column: warning.column.unwrap_or(0),
                        kind,
                        name: subject,
                    });
                }
                None => other += 1,
            }
        }
    }
    Ok((entries, other))
}

/// Returns `file` from the repository root, with `/` separators.
#[must_use]
fn relative(file: &str, root: &Path) -> String {
    let path = Path::new(file);
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Returns the function or the binding that a compiler message names. qmllint
/// gives it only in the text of the message: "Could not compile function
/// f: …", "Could not compile binding for p: …" or "Could not determine
/// signature of …".
#[must_use]
fn subject(message: &str) -> Option<(Kind, String)> {
    let rest = message
        .strip_prefix("Could not compile ")
        .or_else(|| message.strip_prefix("Could not determine signature of "))?;
    let (kind, rest) = if let Some(rest) = rest.strip_prefix("function ") {
        (Kind::Function, rest)
    } else {
        (Kind::Binding, rest.strip_prefix("binding for ")?)
    };
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    Some((
        kind,
        if name.is_empty() {
            "(anonymous)".to_owned()
        } else {
            name
        },
    ))
}

/// Returns the compiler report as Markdown. qmllint gives one message or
/// more for each function or binding, each at the expression that qmlsc
/// refuses. Thus the report counts messages, and gives each location below
/// the name of its function or binding.
#[must_use]
fn report(entries: &BTreeSet<Entry>, other: usize) -> String {
    let mut files: Vec<&str> = entries.iter().map(|entry| entry.file.as_str()).collect();
    files.dedup();
    let mut out = String::from(
        "## qmllint compiler report\n\n\
         QML that qmlsc cannot compile to C++ (not a failure; the build does not use qmlsc). \
         qmllint gives one message or more for each function or binding. Each message has \
         its line and column.\n\n",
    );
    let _ = writeln!(
        out,
        "{} messages in {} files.\n",
        entries.len(),
        files.len()
    );
    for file in files {
        // The names in the order of their first message, each with its
        // locations.
        let of = |kind: Kind| -> String {
            let mut names: Vec<(&str, Vec<String>)> = Vec::new();
            for entry in entries {
                if entry.file != file || entry.kind != kind {
                    continue;
                }
                let at = format!("{}:{}", entry.line, entry.column);
                match names.iter_mut().find(|(name, _)| *name == entry.name) {
                    Some((_, locations)) => locations.push(at),
                    None => names.push((&entry.name, vec![at])),
                }
            }
            names
                .iter()
                .map(|(name, locations)| format!("`{name}` ({})", locations.join(", ")))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let count = entries.iter().filter(|entry| entry.file == file).count();
        let _ = writeln!(out, "- `{file}`: {count} messages");
        for (label, list) in [
            ("functions", of(Kind::Function)),
            ("bindings", of(Kind::Binding)),
        ] {
            if !list.is_empty() {
                let _ = writeln!(out, "  - {label}: {list}");
            }
        }
    }
    if other > 0 {
        let _ = writeln!(
            out,
            "\n{other} more compiler messages name no function or binding."
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{GENERATED, Kind, compiler_entries, copy_module, find_generated, report, subject};

    #[test]
    fn a_message_names_its_function_or_binding() {
        assert_eq!(
            subject("Could not compile binding for text: Cannot access value"),
            Some((Kind::Binding, "text".to_owned()))
        );
        assert_eq!(
            subject("Could not compile function applyFrame: Functions without type annotations"),
            Some((Kind::Function, "applyFrame".to_owned()))
        );
        assert_eq!(
            subject("Could not determine signature of function : x"),
            Some((Kind::Function, "(anonymous)".to_owned()))
        );
        assert_eq!(subject("Cannot resolve the type of x"), None);
    }

    /// Two bindings with the same name in one file are two entries, each with
    /// its location. The same message two times is one entry. Another category is not in the report.
    #[test]
    fn the_report_keeps_each_location() {
        let root = Path::new("/repo");
        let json = br#"{"files": [
            {"filename": "/repo/qml/RowPlay/B.qml", "warnings": [
                {"id": "compiler", "line": 7, "column": 5, "message": "Could not compile function f: x"}]},
            {"filename": "/repo/qml/RowPlay/A.qml", "warnings": [
                {"id": "compiler", "line": 30, "column": 9, "message": "Could not compile binding for text: x"},
                {"id": "compiler", "line": 12, "column": 9, "message": "Could not compile binding for text: x"},
                {"id": "compiler", "line": 12, "column": 9, "message": "Could not compile binding for text: x"},
                {"id": "compiler", "line": 2, "column": 1, "message": "Another compiler message"},
                {"id": "unqualified", "line": 3, "column": 1, "message": "Could not compile function g: x"}]},
            {"filename": "/repo/qml/RowPlay/C.qml", "success": true}],
            "revision": 4}"#;
        let (entries, other) = compiler_entries(json, root).expect("the JSON parses");
        assert_eq!(entries.len(), 3);
        assert_eq!(other, 1);
        let text = report(&entries, other);
        assert!(text.contains("3 messages in 2 files."), "{text}");
        assert!(
            text.contains(
                "- `qml/RowPlay/A.qml`: 2 messages\n  \
                 - bindings: `text` (12:9, 30:9)\n\
                 - `qml/RowPlay/B.qml`: 1 messages\n  \
                 - functions: `f` (7:5)\n"
            ),
            "{text}"
        );
        assert!(text.contains("1 more compiler messages"), "{text}");
    }

    /// Both out-directory layouts of Cargo are found, with or without a
    /// target triple. A package with another name is not.
    #[test]
    fn the_generated_module_is_found_in_each_layout() {
        for layout in [
            "debug/build/rowplay-app-0123abcd/out",
            "debug/build/rowplay-app/0123abcd/out",
            "x86_64-unknown-linux-gnu/release/build/rowplay-app/0123abcd/out",
        ] {
            let target = tempfile::tempdir().expect("a temporary directory");
            let generated = target.path().join(layout).join(GENERATED);
            std::fs::create_dir_all(&generated).expect("create the layout");
            let other = target
                .path()
                .join("debug/build/rowplay-core-1/out")
                .join(GENERATED);
            std::fs::create_dir_all(&other).expect("create the other package");
            std::fs::write(other.join("qmldir"), "").expect("write");
            assert_eq!(find_generated(target.path()), None, "{layout}: no qmldir");
            std::fs::write(generated.join("qmldir"), "module RowPlay.ReplayAssets\n")
                .expect("write");
            assert_eq!(find_generated(target.path()), Some(generated), "{layout}");
        }
    }

    #[test]
    fn the_module_copy_has_only_the_qml_files() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let from = dir.path().join("from");
        std::fs::create_dir_all(from.join("meshes")).expect("create");
        for file in [
            "qmldir",
            "Single.qml",
            "meshes/hull.mesh",
            "plugins.qmltypes",
        ] {
            std::fs::write(from.join(file), "").expect("write");
        }
        let to = dir.path().join("RowPlay/ReplayAssets");
        copy_module(&from, &to).expect("copy");
        assert!(to.join("qmldir").is_file());
        assert!(to.join("Single.qml").is_file());
        assert!(to.join("plugins.qmltypes").is_file());
        assert!(!to.join("meshes/hull.mesh").exists());
    }
}
