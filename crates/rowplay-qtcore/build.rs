// SPDX-License-Identifier: GPL-3.0-or-later
//! Compiles the CXX bridges and links `QtCore`.

fn main() {
    cxx_qt_build::CxxQtBuilder::new()
        .file("src/locale.rs")
        .file("src/messages.rs")
        .file("src/settings.rs")
        .file("src/standard_paths.rs")
        .build();
    println!("cargo::rerun-if-changed=src");
}
