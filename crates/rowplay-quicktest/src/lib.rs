// SPDX-License-Identifier: GPL-3.0-or-later
//! Runs Qt Quick Test from a Rust test binary, through Qt's
//! `quick_test_main`.
//!
//! [`main`] is the `main` of a `harness = false` test target. Each
//! `tst_*.qml` file of a folder is one test. A test runs its file in a new
//! process of the test binary, on that process's main thread:
//! `quick_test_main` makes the one `QGuiApplication` of the process, and
//! macOS lets only the main thread start it.
//!
//! Qt Test's command-line options (`-functions`, `TestCase::function`,
//! `-o file,junitxml`, `-platform offscreen` and the others) go in the
//! `QUICK_TEST_ARGS` environment variable, separated by spaces: the test
//! binary's own command line is libtest's.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use libtest_mimic::{Arguments, Failed, Trial};

#[cxx::bridge(namespace = "rowplay")]
mod ffi {
    unsafe extern "C++" {
        include!("rowplay-quicktest/src/quick_test.h");

        /// Calls `quick_test_main` with `args` as its command line.
        fn quick_test_main(args: &[String], name: &str) -> i32;

        include!("rowplay-quicktest/src/qmltypes.h");

        /// Returns the `Module` of a `.qmltypes` file with each registered
        /// singleton of the QML module `uri`.
        fn qmltypes(uri: &str) -> String;
    }
}

/// Returns the `Module { … }` of a `.qmltypes` file: the members of each
/// singleton that this process registered in the QML module `uri`, from
/// its `QMetaObject`. It makes no instance of a singleton.
#[must_use]
pub fn qmltypes(uri: &str) -> String {
    ffi::qmltypes(uri)
}

/// The variable that gives the new process the file it runs.
const CHILD_INPUT: &str = "ROWPLAY_QUICK_TEST_INPUT";

/// Runs the `tst_*.qml` files of `folder` as tests, with libtest's command
/// line (test name filters, `--exact`, `--list`, `--test-threads`).
///
/// Each test has the name of its file without `.qml`. The new process of a
/// test has the environment variables of `env` too. In that process,
/// `set_up` runs before Qt Quick Test: it registers the QML types and the
/// resources. Qt Test's report goes to the output of the test.
///
/// # Panics
///
/// When `folder` cannot be read.
pub fn main(folder: &Path, env: &[(&str, &str)], set_up: impl FnOnce()) -> ExitCode {
    if let Some(input) = std::env::var_os(CHILD_INPUT) {
        set_up();
        let code = quick_test_main(Path::new(&input));
        return ExitCode::from(u8::try_from(code.clamp(0, 255)).unwrap_or(1));
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .unwrap_or_else(|error| panic!("read {}: {error}", folder.display()))
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            path.extension().is_some_and(|extension| extension == "qml")
                && path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("tst_"))
        })
        .collect();
    files.sort();
    let env: Vec<(String, String)> = env
        .iter()
        .map(|&(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
    let tests = files
        .into_iter()
        .map(|file| {
            let name = file
                .file_stem()
                .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
            let env = env.clone();
            Trial::test(name, move || run_in_new_process(&file, &env))
        })
        .collect();
    libtest_mimic::run(&Arguments::from_args(), tests).exit_code()
}

/// Runs one file in a new process of the test binary and prints its
/// output.
fn run_in_new_process(input: &Path, env: &[(String, String)]) -> Result<(), Failed> {
    let binary = std::env::current_exe().map_err(|error| error.to_string())?;
    let output = Command::new(binary)
        .envs(env.iter().map(|(name, value)| (name, value)))
        .env(CHILD_INPUT, input)
        .output()
        .map_err(|error| format!("the test binary did not start: {error}"))?;
    print!("{}", String::from_utf8_lossy(&output.stdout));
    eprint!("{}", String::from_utf8_lossy(&output.stderr));
    if output.status.success() {
        Ok(())
    } else {
        Err(format!("Qt Quick Test failed: {}", input.display()).into())
    }
}

/// Calls `quick_test_main` for `input`, with the options of
/// `QUICK_TEST_ARGS`, and returns Qt Test's exit code.
fn quick_test_main(input: &Path) -> i32 {
    let name = input
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    let program = std::env::args().next().unwrap_or_else(|| name.clone());
    let mut args = vec![program, "-input".to_owned(), input.display().to_string()];
    if let Ok(extra) = std::env::var("QUICK_TEST_ARGS") {
        args.extend(extra.split_whitespace().map(str::to_owned));
    }
    ffi::quick_test_main(&args, &name)
}
