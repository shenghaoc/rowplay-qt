# SPDX-License-Identifier: GPL-3.0-or-later
"""Table of changed pixels (delta > 4) per capture from dirdiff outputs.
    python explore/athlete-silhouette/tools/difftable.py light build lean ...
"""
import json
import sys
from pathlib import Path

B = Path(__file__).resolve().parents[1] / 'build'
scheme, names = sys.argv[1], sys.argv[2:]
d = {n: json.loads((B / f'diff-{n}-{scheme}.json').read_text()) for n in names}
keys = [k for k in d[names[0]] if not k.startswith('step')]
print('| capture | ' + ' | '.join(names) + ' |')
print('|---|' + '---:|' * len(names))
tot = {n: [0, 0] for n in names}
for k in keys:
    print(f'| {k} | ' + ' | '.join(str(d[n][k]['px']) for n in names) + ' |')
    for n in names:
        tot[n][0 if ('closeup' in k or 'blades' in k) else 1] += d[n][k]['px']
print('| sum, chase (12) | ' + ' | '.join(str(tot[n][1]) for n in names) + ' |')
print('| sum, close-ups and blade twins | ' + ' | '.join(str(tot[n][0]) for n in names) + ' |')
