// SPDX-License-Identifier: GPL-3.0-or-later
//! Prints the course that the SkiErg environment must agree with, as JSON on
//! one line. `just blender` gives it to `tools/blender/build_all.py`.

fn main() {
    println!(
        "{}",
        rowplay_viewmodel::replay::piste::environment_contract()
    );
}
