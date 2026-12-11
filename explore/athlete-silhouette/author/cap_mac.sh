#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Run a built rowplay-app natively (cocoa, Metal) through the stock `captures`
# gate profile with phase shots and close-ups, in one scheme.
#   cap_mac.sh BINARY OUTDIR light|dark [bench]
set -euo pipefail
bin=$1; out=$2; scheme=$3; mode=${4:-captures}
root=$(git rev-parse --show-toplevel)
mkdir -p "$out"
export ROWPLAY_SMOKE_GATE=1 ROWPLAY_SYNC_MOCK=1 ROWPLAY_FORCE_COLOR_SCHEME=$scheme ROWPLAY_DATA_DIR="$out/data"
export QT_QPA_PLATFORM=cocoa QSG_RHI_BACKEND=metal QT_FORCE_STDERR_LOGGING=1
export QT_MESSAGE_PATTERN='[%{time process}] %{message}'
export ROWPLAY_GATE_KEYS_QML="file://$root/crates/rowplay-app/tests/qml/GateKeys.qml"
if [ "$mode" = bench ]; then
  export ROWPLAY_GATE_PROFILE=quick ROWPLAY_REPLAY_BENCH=1 QSG_NO_VSYNC=1
else
  export ROWPLAY_GATE_PROFILE=captures ROWPLAY_PHASE_SHOTS=1 ROWPLAY_PHASE_CLOSEUPS=1 ROWPLAY_SMOKE_SCREENSHOT_DIR="$out"
fi
start=$(date +%s)
set +e
( cd "$root" && "$bin" > "$out/gate.log" 2>&1 )
code=$?
set -e
rm -f "$out"/*.ppm
echo "exit=$code seconds=$(( $(date +%s) - start )) pngs=$(ls "$out"/*.png 2>/dev/null | wc -l | tr -d ' ') refused=$(grep -c REFUSED "$out/gate.log" || true) never_settled=$(grep -c 'never settled' "$out/gate.log" || true)"
