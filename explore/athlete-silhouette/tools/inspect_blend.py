# SPDX-License-Identifier: GPL-3.0-or-later
"""Inspect an athlete .blend: per-role and per-face-set counts, bone heads,
and girths (perimeter of horizontal/limb-normal sections) at landmarks.

    blender -b --factory-startup --python-exit-code 1 SOURCE.blend \
        --python explore/athlete-silhouette/tools/inspect_blend.py -- OUT.json
"""
import json
import sys
from collections import Counter
from pathlib import Path

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sections  # noqa: E402

out = Path(sys.argv[sys.argv.index('--') + 1])
body = bpy.data.objects['rowplayAthlete']
rig = bpy.data.objects['rowplay-athlete-root']
me = body.data
me.calc_loop_triangles()
fs = me.attributes['.sculpt_face_set']
roles = [m.name for m in me.materials]
tri_role = Counter()
tri_fs = Counter()
role_fs = {}
for f in me.polygons:
    n = len(f.vertices) - 2
    r = roles[f.material_index]
    tri_role[r] += n
    v = fs.data[f.index].value
    tri_fs[v] += n
    role_fs.setdefault(r, Counter())[v] += n
bones = {b.name: {'head': list(b.head_local), 'tail': list(b.tail_local),
                  'parent': b.parent.name if b.parent else None}
         for b in rig.data.bones}
report = {
    'vertices': len(me.vertices), 'triangles': len(me.loop_triangles),
    'trianglesByRole': dict(tri_role),
    'trianglesByFaceSet': dict(sorted(tri_fs.items())),
    'faceSetsByRole': {r: dict(sorted(c.items())) for r, c in role_fs.items()},
    'shapeKeys': [k.name for k in me.shape_keys.key_blocks] if me.shape_keys else [],
    'vertexGroups': len(body.vertex_groups),
    'bones': bones,
    'girths': sections.girths(body, rig),
    'bounds': {'min': np.min([v.co[:] for v in me.vertices], axis=0).tolist(),
               'max': np.max([v.co[:] for v in me.vertices], axis=0).tolist()},
}
out.parent.mkdir(parents=True, exist_ok=True)
out.write_text(json.dumps(report, indent=1))
print(json.dumps({k: report[k] for k in ('vertices', 'triangles', 'trianglesByRole', 'girths')}, indent=1))
