# SPDX-License-Identifier: GPL-3.0-or-later
"""Sets levelOfDetailBias on the athlete Model in balsam's generated component
(called by balsam-lod.cmd after conversion; the tree is not touched).
    python lod_bias.py OUT_DIR BIAS
"""
import sys
from pathlib import Path

out, bias = Path(sys.argv[1]), sys.argv[2]
qml = out / 'Rowplay_athlete.qml'
text = qml.read_bytes().decode('utf-8')
anchor = 'objectName: "rowplayAthlete"\n'
assert text.count(anchor) == 1, 'athlete Model not found once'
indent = text.split(anchor)[0].rsplit('\n', 1)[1]
text = text.replace(anchor, anchor + f'{indent}levelOfDetailBias: {bias}\n')
qml.write_bytes(text.encode('utf-8'))  # keep balsam's LF endings: build.rs matches exact lines
print(f'LODBIAS {bias} {qml}')
