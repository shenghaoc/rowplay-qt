# SPDX-License-Identifier: GPL-3.0-or-later
"""Read-only comparison of two athlete sources: what an edit changed and
what it left alone.

    blender -b --factory-startup --python-exit-code 1 \
        --python compare_sources.py -- BEFORE.blend AFTER.blend

Prints one JSON object. Positions are compared on the Basis; a property
listed under `same` is identical in both files (bit for bit where it is
numeric), one under `differs` is not.
"""
import hashlib
import json
import sys

import bpy
import numpy as np

BODY, RIG = 'rowplayAthlete', 'rowplay-athlete-root'


def digest(array):
    return hashlib.sha256(np.ascontiguousarray(array).tobytes()).hexdigest()[:16]


def read(path):
    bpy.ops.wm.open_mainfile(filepath=path)
    body, rig = bpy.data.objects[BODY], bpy.data.objects[RIG]
    me = body.data
    n = len(me.vertices)
    co = np.empty(n * 3, np.float32)
    me.vertices.foreach_get('co', co)
    roles = [m.name for m in me.materials]
    face_sets = np.array([d.value for d in me.attributes['.sculpt_face_set'].data])
    material = np.array([p.material_index for p in me.polygons])
    uv = np.empty(len(me.loops) * 2, np.float32)
    me.uv_layers['UVMap'].data.foreach_get('uv', uv)
    albedo = np.empty(len(me.loops) * 4, np.float32)
    me.attributes['Albedo'].data.foreach_get('color', albedo)
    weights = sorted((v.index, g.group, round(g.weight, 7)) for v in me.vertices for g in v.groups)
    bones = [(b.name, b.parent.name if b.parent else None, tuple(b.head_local), tuple(b.tail_local),
              tuple(tuple(r) for r in b.matrix_local), tuple(b.get('rowplayCorrectiveKey', ())))
             for b in rig.data.bones]
    me.calc_loop_triangles()
    tri_role = np.array([me.polygons[t.polygon_index].material_index for t in me.loop_triangles])
    out = {
        'vertices': n, 'faces': len(me.polygons), 'triangles': len(me.loop_triangles),
        'trianglesByRole': {roles[i]: int((tri_role == i).sum()) for i in range(len(roles))},
        'facesByRole': {roles[i]: int((material == i).sum()) for i in range(len(roles))},
        'positions': digest(co), 'faceVertices': digest(np.array([v for p in me.polygons for v in p.vertices])),
        'faceMaterials': digest(material), 'faceSets': digest(face_sets), 'uv': digest(uv), 'albedo': digest(albedo),
        'smooth': digest(np.array([p.use_smooth for p in me.polygons])),
        'weights': digest(np.array(weights, np.float64)), 'weightCount': len(weights),
        'vertexGroups': [g.name for g in body.vertex_groups],
        'bones': hashlib.sha256(repr(bones).encode()).hexdigest()[:16],
        'shapeKeys': [k.name for k in me.shape_keys.key_blocks],
        'materials': hashlib.sha256(repr([(m.name, tuple(m.diffuse_color), m.roughness, m.metallic,
                                           m.use_backface_culling) for m in me.materials]).encode()).hexdigest()[:16],
        'objects': sorted((o.name, o.type, o.parent.name if o.parent else None,
                           tuple(tuple(r) for r in o.matrix_world)) for o in bpy.data.objects),
        'modifiers': [(m.name, m.type) for m in body.modifiers],
        'bodyProperties': {k: str(body[k]) for k in body.keys()},
        'actions': len(bpy.data.actions), 'images': len(bpy.data.images),
        'units': (bpy.context.scene.unit_settings.system, bpy.context.scene.unit_settings.scale_length),
    }
    return out, co.reshape(-1, 3).copy(), face_sets, material


before_path, after_path = sys.argv[sys.argv.index('--') + 1:][:2]
before, co0, fs0, mat0 = read(before_path)
after, co1, fs1, mat1 = read(after_path)
report = {'same': sorted(k for k in before if before[k] == after[k]),
          'differs': {k: [before[k], after[k]] for k in before if before[k] != after[k]
                      and k not in ('objects', 'bodyProperties')},
          'differsLong': sorted(k for k in ('objects', 'bodyProperties') if before[k] != after[k])}
if len(co0) == len(co1):
    moved = np.linalg.norm(co1 - co0, axis=1)
    report['verticesMoved'] = int((moved > 0).sum())
    report['mostMovedMm'] = round(float(moved.max()) * 1000, 2)
    if len(mat0) == len(mat1):
        report['facesRecoloured'] = int((mat0 != mat1).sum())
else:
    # Old vertices keep their indices when an edit only adds some.
    n = min(len(co0), len(co1))
    moved = np.linalg.norm(co1[:n] - co0[:n], axis=1)
    report['firstVerticesMoved'] = int((moved > 0).sum())
    report['firstVerticesMostMovedMm'] = round(float(moved.max()) * 1000, 2)
print('COMPARE ' + json.dumps(report, indent=1))
