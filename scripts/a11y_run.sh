#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# usage: a11y_run.sh OUTDIR LANGUAGE [probe args...]   (run inside xvfb-run + dbus-run-session)
out=$1; lang=$2; shift 2
mkdir -p "$out/data/config"
printf '{"demoModeEnabled":true,"language":"%s"}\n' "$lang" > "$out/data/config/preferences.json"
/usr/libexec/at-spi-bus-launcher --launch-immediately >"$out/bus.log" 2>&1 &
bus=$!
sleep 1
QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1 ROWPLAY_DATA_DIR="$out/data" QT_QPA_PLATFORM=xcb QSG_RHI_BACKEND=opengl \
  LIBGL_ALWAYS_SOFTWARE=1 LANG=C.UTF-8 /home/user/rowplay-qt/target/debug/rowplay-app >"$out/app.log" 2>&1 &
app=$!
/usr/bin/python3.12 /tmp/claude-0/-home-user-rowplay-qt/607e5450-3481-519d-ae7b-2d241d119c02/scratchpad/bin/${PROBE:-a11y_probe.py} "$out" "$@" > "$out/report.json" 2>"$out/probe.err"
echo "probe exit=$?"
import -window root "$out/screen.png" 2>/dev/null
kill $app; wait $app 2>/dev/null; kill $bus 2>/dev/null
