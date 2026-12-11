# SPDX-License-Identifier: GPL-3.0-or-later
"""Median of render-thread frameTime and wall frame time per sport and tier,
for each binary over its repeated runs (build/bench/<i>-<name>/result.json).
    python explore/athlete-silhouette/tools/benchtable.py base lod025 all2
"""
import json
import re
import statistics
import sys
from pathlib import Path

B = Path(__file__).resolve().parents[1] / 'build' / 'bench'
LINE = re.compile(r'replay bench (\S+): .*median=([\d.]+)ms p95=([\d.]+)ms \| wall median=([\d.]+)ms')
names = sys.argv[1:]
runs = {n: [] for n in names}
for d in sorted(B.iterdir()):
    name = d.name.split('-', 1)[1]
    if name in runs:
        runs[name].append({m[1]: (float(m[2]), float(m[4]))
                           for m in map(LINE.search, json.loads((d / 'result.json').read_text())['bench']) if m})
labels = list(runs[names[0]][0])
print('| sport-tier | ' + ' | '.join(f'{n} render / wall ms' for n in names) + ' |')
print('|---|' + '---:|' * len(names))
for label in labels:
    cells = []
    for n in names:
        r = [run[label][0] for run in runs[n]]
        w = [run[label][1] for run in runs[n]]
        cells.append(f'{statistics.mean(r):.2f} ({"/".join(f"{x:.2f}" for x in r)}) / {statistics.mean(w):.2f}')
    print(f'| {label} | ' + ' | '.join(cells) + ' |')
