#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
S=/tmp/claude-0/-home-user-rowplay-qt/607e5450-3481-519d-ae7b-2d241d119c02/scratchpad
for l in en de ja; do
  PROBE=a11y_labels.py $S/bin/a11y_run.sh $S/a11y/labels-$l $l $l
done
$S/bin/a11y_run.sh $S/a11y/hint-de de --lang de --day 2024-01-14 --select "5000m steady" --button "Replay" --expect "Replay benötigt Schlagdaten"
$S/bin/a11y_run.sh $S/a11y/hint-ja ja --lang ja --day 2024-01-14 --select "5000m steady" --button "リプレイ" --expect "リプレイにはストロークデータが必要です"
echo done
