# SPDX-License-Identifier: GPL-3.0-or-later
"""Girths of variants against the base and against the rower reference.

Reference: Kerr et al. 2007, J Sports Sci 25(1):43-53, Table 1, open-class
male Olympic rowers (n=140), scaled to this athlete's stature (187.6 cm of
their 193.3 cm). Corrected girths have pi x skinfold added back with the
skinfolds noted (an assumption: the paper gives only the sum of 8); arm,
forearm and chest use Table 3's uncorrected girths (mean of BEST and REST,
weighted 99:41).
    python explore/athlete-silhouette/tools/girths_table.py base build suit ...
"""
import json
import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parents[1]
S = 187.6 / 193.3
w = lambda best, rest: (99 * best + 41 * rest) / 140
REF = {  # cm, at 193.3 cm stature
    'chest': w(109.2, 107.5), 'waist': 83.8 + math.pi * 1.2, 'hipsGluteal': 102.4,
    'upperArmMidLeft': w(33.8, 32.9), 'forearmMaxLeft': w(31.2, 30.5),
    'thighMidLeft': 55.8 + math.pi * 1.0, 'calfMaxLeft': 37.3 + math.pi * 0.6,
}
KEYS = ['neck', 'chest', 'chestWidth', 'chestDepth', 'waist', 'waistWidth', 'hipsGluteal', 'hipWidth',
        'upperArmMidLeft', 'forearmMaxLeft', 'thighMidLeft', 'calfMaxLeft', 'bideltoidRest']


def load(name):
    path = HERE / 'notes/inspect-base.json' if name == 'base' else HERE / f'scratch/{name}/inspect.json'
    return json.loads(path.read_text())['girths']


names = sys.argv[1:]
data = {n: load(n) for n in names}
print('| cm | rower ref. | ' + ' | '.join(names) + ' |')
print('|---|---:|' + '---:|' * len(names))
for k in KEYS:
    ref = f'{REF[k] * S:.1f}' if k in REF else ''
    print(f'| {k} | {ref} | ' + ' | '.join(f'{data[n][k] * 100:.1f}' for n in names) + ' |')
