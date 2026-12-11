#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Trial of a scratch source: correctives derived again, exported through the
# committed exporter into scratch, deformation table against a base table.
#   trial.sh SCRATCH.blend BASE_DEFORM.txt
set -euo pipefail
blend=$1; base=$2; dir=$(dirname "$blend"); here=$(cd "$(dirname "$0")" && pwd)
root=$(git rev-parse --show-toplevel)
B=/Applications/Blender.app/Contents/MacOS/Blender
"$B" -b --factory-startup --python-exit-code 1 "$blend" --python "$root/tools/blender/athlete_correctives.py" 2>&1 | grep -E "^CORRECTIVES|Error|Traceback" || true
rm -f "$blend"1
PYTHONHASHSEED=0 "$B" -b --factory-startup --python-exit-code 1 --python "$here/export_variant.py" -- "$blend" "$dir/rowplay-athlete.glb" > "$dir/export.log" 2>&1 || { tail -5 "$dir/export.log"; exit 1; }
ls -l "$dir/rowplay-athlete.glb" | awk '{print "GLB", $5}'
( cd "$root" && ROWPLAY_ATHLETE_GLB="$dir/rowplay-athlete.glb" cargo test --release -p rowplay-viewmodel --test athlete_deformation -- --ignored --nocapture print_the_deformation_table > "$dir/deform.txt" 2>&1 )
/usr/bin/python3 "$here/deform_diff.py" "$base" "$dir/deform.txt"
