// SPDX-License-Identifier: GPL-3.0-or-later
//! Compiles the bridge to `quick_test_main` and links Qt's `QuickTest` module.

fn main() {
    cxx_qt_build::CxxQtBuilder::new()
        .qt_module("QuickTest")
        .file("src/lib.rs")
        .build();
}
