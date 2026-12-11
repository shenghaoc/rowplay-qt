#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Build one variant: steps -> scratch .blend -> correctives derived again ->
# GLB through the committed exporter -> girths.
#   explore/athlete-silhouette/tools/make.sh NAME build,suit [--scale 1]
set -euo pipefail
source "$(dirname "$0")/blender.sh"
name=$1; steps=$2; shift 2
S="$X/scratch/$name"
mkdir -p "$(cygpath -u "$S")"
bl "$W/assets/replay/authored/rowplay-athlete.blend" --python "$X/tools/variant.py" -- "$S/athlete.blend" --steps "$steps" "$@" | grep -E "VARIANT|^(build|suit|hair|shoes) |Error|Traceback" || true
bl "$S/athlete.blend" --python "$W/tools/blender/athlete_correctives.py" | grep -E "CORRECTIVE|Error|Traceback"
bl --python "$X/tools/export_variant.py" -- "$S/athlete.blend" "$S/rowplay-athlete.glb" > "$(cygpath -u "$S")/export.log"
grep -E "^Traceback|^Error:|RuntimeError|AssertionError" "$(cygpath -u "$S")/export.log" && exit 1 || true
python "$(cygpath -u "$X")/tools/summary.py" "$(cygpath -u "$S")/export.log"
ls -l "$(cygpath -u "$S")/rowplay-athlete.glb" | awk '{print "GLB", $5, "bytes"}'
bl "$S/athlete.blend" --python "$X/tools/inspect_blend.py" -- "$S/inspect.json" > /dev/null
