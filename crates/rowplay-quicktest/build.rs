// SPDX-License-Identifier: GPL-3.0-or-later
//! Compiles the bridge to the two C++ functions and links the Qt
//! modules that they use.

use qtbridge_build_utils::qt_build::QtInstallation;

fn main() {
    // `src/qmltypes.h` reads the private headers of QtQml, which CXX-Qt does
    // not add. qtbridge's build finds its own with the same function.
    let private = QtInstallation::default().include_dirs(["Core", "Qml"], true);
    let builder = cxx_qt_build::CxxQtBuilder::new()
        .qt_module("Qml")
        .qt_module("QuickTest")
        .file("src/lib.rs");
    // SAFETY: the callback only adds include directories.
    let builder = unsafe {
        builder.cc_builder(|cc| {
            cc.includes(&private);
        })
    };
    builder.build();
    println!("cargo::rerun-if-changed=src");
}
