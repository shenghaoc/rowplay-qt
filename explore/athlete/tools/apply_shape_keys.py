# SPDX-License-Identifier: GPL-3.0-or-later
"""Add corrective shape keys (from `make_correctives.py`) to a scratch .blend.

    blender -b --factory-startup --python-exit-code 1 SOURCE.blend \
        --python explore/athlete/tools/apply_shape_keys.py -- \
        --correctives build/correctives.json --output scratch/NAME.blend

Vertices are matched by their exact rest position (the exporter's own
identity check). Exploration only: the committed source has no shape keys,
and its exporter rejects them.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

import bpy


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--correctives', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args(sys.argv[sys.argv.index('--') + 1:])
    data = json.loads(args.correctives.read_text())
    body = bpy.data.objects['rowplayAthlete']
    mesh = body.data
    # Coincident source vertices (separate shells meeting at a point) share a
    # key and get the same rest-space delta.
    index = {}
    for v in mesh.vertices:
        index.setdefault('%.9g,%.9g,%.9g' % tuple(v.co), []).append(v.index)
    shared = sum(len(v) for v in index.values() if len(v) > 1)
    if mesh.shape_keys is None:
        body.shape_key_add(name='Basis', from_mix=False)
    report = {}
    for name, shape in sorted(data['shapes'].items()):
        key = body.shape_key_add(name=name, from_mix=False)
        key.value = 0.0
        missing = 0
        for position, delta in shape['deltasByBlenderPosition'].items():
            ids = index.get(position)
            if ids is None:
                missing += 1
                continue
            for i in ids:
                co = mesh.vertices[i].co
                key.data[i].co = (co[0] + delta[0], co[1] + delta[1], co[2] + delta[2])
        if missing:
            raise ValueError(f'{name}: {missing} positions not found in the source')
        report[name] = len(shape['deltasByBlenderPosition'])
    args.output.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=str(args.output.resolve()), compress=False, copy=True)
    print('SHAPE_KEYS ' + json.dumps({'output': str(args.output), 'keys': report, 'coincidentVertices': shared,
                                       'sha256': hashlib.sha256(args.output.read_bytes()).hexdigest()}))


main()
