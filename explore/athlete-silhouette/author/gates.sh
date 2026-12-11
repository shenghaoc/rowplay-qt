#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# The checklist's gates on the tree as it stands; one line per gate.
#   gates.sh OUTDIR
out=$1; mkdir -p "$out"; cd "$(git rev-parse --show-toplevel)"; source .envrc
run() { name=$1; shift; "$@" > "$out/$name.txt" 2>&1; echo "$name exit $?" | tee -a "$out/summary.txt"; }
: > "$out/summary.txt"
git rev-parse HEAD >> "$out/summary.txt"; shasum -a 256 assets/replay/authored/rowplay-athlete.glb >> "$out/summary.txt"
run fmt cargo fmt --all -- --check
run clippy cargo clippy --workspace --all-targets -- -D warnings
run test-qtfree cargo test
run test-xtask-release cargo test --release -p xtask
run test-app cargo test -p rowplay-app
run diff-check git diff --check
