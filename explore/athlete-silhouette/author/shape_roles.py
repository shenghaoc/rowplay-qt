# SPDX-License-Identifier: GPL-3.0-or-later
"""Which roles each corrective shape moves (vertices with an offset, by the
roles of the faces round them). Read-only.
    blender -b --factory-startup SOURCE.blend --python shape_roles.py"""
import bpy, json
import numpy as np
body = bpy.data.objects['rowplayAthlete']; me = body.data
roles = [m.name[8:] for m in me.materials]
vr = [set() for _ in me.vertices]
for p in me.polygons:
    for v in p.vertices:
        vr[v].add(roles[p.material_index])
basis = np.array([d.co[:] for d in me.shape_keys.key_blocks[0].data])
out = {}
for key in me.shape_keys.key_blocks[1:]:
    d = np.linalg.norm(np.array([x.co[:] for x in key.data]) - basis, axis=1)
    moved = np.where(d > 0)[0]
    count = {}
    for i in moved:
        for r in vr[i]:
            count[r] = count.get(r, 0) + 1
    out[key.name] = {'moved': int(len(moved)), 'mostMm': round(float(d.max()) * 1000, 2), **count}
print('SHAPES ' + json.dumps(out))
