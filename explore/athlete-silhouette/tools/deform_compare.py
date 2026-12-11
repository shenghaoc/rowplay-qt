# SPDX-License-Identifier: GPL-3.0-or-later
"""Compare deformation tables (tools/deform.sh output): for each joint and
phase, the worse of the two sides, thin / stretched / folded %, base first.
Prints only rows where some variant differs from the base by 0.5 points.
    python explore/athlete-silhouette/tools/deform_compare.py base build lean ...
"""
import re
import sys
from pathlib import Path

NOTES = Path(__file__).resolve().parents[1] / 'notes'


def parse(name):
    rows, current = {}, None
    for line in (NOTES / f'deform-{name}.txt').read_text(encoding='utf-8').splitlines():
        m = re.match(r'(Left|Right) (\w+):', line)
        if m:
            current = m.group(2)
            continue
        m = re.match(r'\| (.+?) \| (-?\d+)° \| ([\d.]+) / ([\d.]+) / ([\d.]+) \|', line)
        if m and current:
            key = (current, m.group(1))
            vals = tuple(float(m.group(i)) for i in (3, 4, 5))
            old = rows.get(key, (0, 0, 0))
            rows[key] = tuple(max(a, b) for a, b in zip(old, vals))
    return rows


names = sys.argv[1:]
data = {n: parse(n) for n in names}
base = data[names[0]]
print('| joint, phase | ' + ' | '.join(names) + ' |')
print('|---|' + '---:|' * len(names))
worst = {n: [0, 0, 0] for n in names}
for key in base:
    cells = [data[n].get(key, (float('nan'),) * 3) for n in names]
    for n, c in zip(names, cells):
        worst[n] = [max(a, b) for a, b in zip(worst[n], c)]
    if any(max(abs(a - b) for a, b in zip(c, base[key])) >= 0.5 for c in cells[1:]):
        print(f'| {key[0]}, {key[1]} | ' + ' | '.join('{:.1f} / {:.1f} / {:.1f}'.format(*c) for c in cells) + ' |')
print('| worst over all | ' + ' | '.join('{:.1f} / {:.1f} / {:.1f}'.format(*worst[n]) for n in names) + ' |')
