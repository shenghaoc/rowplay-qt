// SPDX-License-Identifier: GPL-3.0-or-later
//! The build script of the crates that link `rowplay-qtcore`. It gives their
//! test and example binaries the rpath of the Qt frameworks on macOS, because
//! Cargo does not pass on the link arguments of a dependency.

use qtbridge_build_utils::qt_build::QtInstallation;

fn main() {
    println!("cargo::rerun-if-changed=../rowplay-qtcore/rpath.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "macos") {
        let libs = QtInstallation::default()
            .qt_paths
            .query("QT_INSTALL_LIBS")
            .expect("the Qt library directory");
        println!("cargo::rustc-link-arg=-Wl,-rpath,{libs}");
    }
}
