#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# The Phase 5 deformation table (thin / stretched / folded skin within 8 cm
# of each joint, at the judged phases of all three sports) for the base and
# for variants, with the repository's own test and its ROWPLAY_ATHLETE_GLB
# hook. A separate target directory keeps it off the app builds' lock.
#   explore/athlete-silhouette/tools/deform.sh base build lean ...
set -euo pipefail
X=explore/athlete-silhouette
export CARGO_TARGET_DIR=$X/build/target
for name in "$@"; do
    if [ "$name" = base ]; then unset ROWPLAY_ATHLETE_GLB; else export ROWPLAY_ATHLETE_GLB=$(pwd -W)/$X/scratch/$name/rowplay-athlete.glb; fi
    cargo test -q --release -p rowplay-viewmodel --test athlete_deformation -- --ignored --nocapture \
        print_the_deformation_table 2>/dev/null | grep -E "^\||^joints|^(Left|Right)" > $X/notes/deform-$name.txt
    echo "$name: $(wc -l < $X/notes/deform-$name.txt) lines"
done
