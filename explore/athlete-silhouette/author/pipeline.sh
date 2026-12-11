#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# After File > Save in Blender: derive the correctives again, export through
# `cargo xtask blender athlete`, re-pin, then measure (source comparison,
# hero-fit, deformation, captures in both schemes against the base's).
#   pipeline.sh NAME PREVIOUS_SOURCE.blend SCRATCH
set -euo pipefail
name=$1; prev=$2; S=$3; here=$(cd "$(dirname "$0")" && pwd)
root=$(git rev-parse --show-toplevel); cd "$root"; source .envrc
B=/Applications/Blender.app/Contents/MacOS/Blender; A=assets/replay/authored
old=$(/usr/bin/python3 -c "import json;print(json.load(open('$A/MANIFEST.json'))['files']['rowplay-athlete.blend']['sha256'])")
mkdir -p "$S/$name" "$S/src" "$S/bin"
"$B" -b --factory-startup --python-exit-code 1 $A/rowplay-athlete.blend --python tools/blender/athlete_correctives.py > "$S/$name/correctives.log" 2>&1 || { tail -5 "$S/$name/correctives.log"; exit 1; }
grep -E "^CORRECTIVES" "$S/$name/correctives.log"
rm -f $A/rowplay-athlete.blend1
sha=$(shasum -a 256 $A/rowplay-athlete.blend | cut -d' ' -f1)
cargo xtask blender athlete --source-sha256 "$sha" > "$S/$name/export.log" 2>&1 || { grep -E "ContractError|Error" "$S/$name/export.log" | tail -5; exit 1; }
tail -1 "$S/$name/export.log"
/usr/bin/python3 "$here/pin.py" "$root" "$old"
cp $A/rowplay-athlete.blend "$S/src/$name.blend"; cp $A/rowplay-athlete.glb "$S/src/$name.glb"
"$B" -b --factory-startup --python-exit-code 1 --python "$here/compare_sources.py" -- "$prev" "$S/src/$name.blend" 2>&1 | sed -n '/^COMPARE/,/^}/p' > "$S/$name/compare.json"
grep -A12 '"differs"' "$S/$name/compare.json" | head -40
cargo xtask hero-fit > "$S/$name/hero-fit.txt" 2>&1; echo "hero-fit exit $?"
diff <(grep -E "^\| " "$S/base/hero-fit.txt") <(grep -E "^\| " "$S/$name/hero-fit.txt") || true
cargo test --release -p rowplay-viewmodel --test athlete_deformation -- --ignored --nocapture print_the_deformation_table > "$S/$name/deform.txt" 2>&1
/usr/bin/python3 "$here/deform_diff.py" "$S/base/deform.txt" "$S/$name/deform.txt"
cargo build -p rowplay-app 2>&1 | tail -1
cp target/debug/rowplay-app "$S/bin/$name-debug"
for scheme in light dark; do
  "$here/cap_mac.sh" "$S/bin/$name-debug" "$S/cap/$name-$scheme" $scheme
  /usr/bin/python3 "$here/capdiff.py" "$S/cap/base-$scheme" "$S/cap/$name-$scheme" 4 | tail -1
done
