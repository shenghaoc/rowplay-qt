// SPDX-License-Identifier: GPL-3.0-or-later
//! Gives the test and example binaries the rpath of the Qt frameworks on
//! macOS. Cargo does not pass on the link arguments of `rowplay-qtcore`.

use qtbridge_build_utils::qt_build::QtInstallation;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "macos") {
        let libs = QtInstallation::default()
            .qt_paths
            .query("QT_INSTALL_LIBS")
            .expect("the Qt library directory");
        println!("cargo::rustc-link-arg=-Wl,-rpath,{libs}");
    }
}
