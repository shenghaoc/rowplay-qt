#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# explore/athlete-silhouette/tools/img.py through headless Blender (its PNG loader, its numpy).
# Relative .png paths are made absolute: Blender resolves them elsewhere.
B="${BLENDER:-/c/Program Files/Blender Foundation/Blender 5.3/blender.exe}"
HERE="$(cd "$(dirname "$0")" && pwd -W)"
CWD="$(pwd -W)"
args=()
for a in "$@"; do
    case "$a" in
        /*|[A-Za-z]:*) args+=("$a") ;;
        *.png) args+=("$CWD/$a") ;;
        *) args+=("$a") ;;
    esac
done
"$B" -b --factory-startup --python-exit-code 1 -P "$HERE/img.py" -- "${args[@]}" 2>&1 \
    | grep -vE '^(Blender |Read |Blender quit|$)|^Color management'
exit "${PIPESTATUS[0]}"
