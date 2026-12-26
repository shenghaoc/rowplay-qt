// SPDX-License-Identifier: GPL-3.0-or-later
//! Runs Qt's qmllint over the QML of the application
//! (docs/design-system.md, "qmllint").
//!
//! The replay imports `RowPlay.ReplayAssets`, which `build.rs` generates in
//! its out directory (`replay-balsam/`). `QMLLINT` names the qmllint binary.
//! The default is the one in `QT_INSTALL_BINS` of qmake (`QMAKE`, or `qmake`
//! on `PATH`).
//!
//! Run 1 fails on a warning (`qml/.qmllint.ini`). Run 2 turns on the
//! compiler category and lists each function and binding that qmlsc cannot
//! compile, with the location of each message. Run 2 is a report and does
//! not fail: the build does not compile QML ahead of time (`rcc --binary`
//! stores the source). The report goes to stdout (`--nocapture`), and with
//! `GITHUB_STEP_SUMMARY` set also to the job summary.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use serde::Deserialize;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The generated `RowPlay.ReplayAssets` module of this build of the app.
const GENERATED: &str = concat!(env!("OUT_DIR"), "/replay-balsam");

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

#[test]
fn the_qml_has_no_warnings() -> Result<()> {
    // Not `canonicalize`: on Windows it gives a `\\?\` path.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the repository root is 2 levels up");
    let qmllint = qmllint_binary()?;

    // The module directory must be RowPlay/ReplayAssets on an import path.
    // A copy of the QML files is sufficient, and needs no symbolic link.
    let imports = tempfile::tempdir()?;
    copy_module(
        Path::new(GENERATED),
        &imports.path().join("RowPlay/ReplayAssets"),
    )?;

    let files = tracked_qml(root)?;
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
        command.current_dir(root);
        command
    };
    let start = |error: std::io::Error| format!("cannot run {}: {error}", qmllint.display());

    command().arg("--version").status().map_err(start)?;
    println!("qmllint: {} files", files.len());
    let status = command().args(&common).status().map_err(start)?;
    if !status.success() {
        return Err(format!("qmllint exited with {}", describe(status)).into());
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
    let (entries, other) = compiler_entries(&output.stdout, root).map_err(|error| {
        format!(
            "the compiler run gave no JSON report ({error}): {}",
            tail(&String::from_utf8_lossy(&output.stderr), 2000)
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
    Ok(())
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
        return Err(format!("git ls-files exited with {}", describe(output.status)).into());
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

    use super::{Kind, compiler_entries, copy_module, report, subject};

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
