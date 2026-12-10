# SPDX-License-Identifier: GPL-3.0-or-later
"""Dump each named mesh's loose parts: bounds, slot, colour, triangles.

blender -b --factory-startup --python-exit-code 1 FILE.blend -P parts.py -- OUT.json NAME [NAME...]
"""
import json
import math
import sys

import bmesh
import bpy

args = sys.argv[sys.argv.index("--") + 1:]
out, names = args[0], args[1:]
result = {}
for name in names:
    obj = bpy.data.objects[name]
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    col = bm.verts.layers.float_color.get("Col")
    seen = set()
    parts = []
    for f in bm.faces:
        if f.index in seen:
            continue
        stack = [f]
        group = []
        seen.add(f.index)
        while stack:
            g = stack.pop()
            group.append(g)
            for e in g.edges:
                for h in e.link_faces:
                    if h.index not in seen:
                        seen.add(h.index)
                        stack.append(h)
        verts = {v for g in group for v in g.verts}
        xs = [v.co.x for v in verts]; ys = [v.co.y for v in verts]; zs = [v.co.z for v in verts]
        slots = sorted({obj.material_slots[g.material_index].material.name for g in group})
        cols = sorted({tuple(round(c, 3) for c in v[col][:3]) for v in verts}) if col else []
        tris = sum(len(g.verts) - 2 for g in group)
        parts.append({"min": [round(min(xs), 3), round(min(ys), 3), round(min(zs), 3)],
                      "max": [round(max(xs), 3), round(max(ys), 3), round(max(zs), 3)],
                      "slots": slots, "colours": cols[:4], "tris": tris, "verts": len(verts)})
    parts.sort(key=lambda p: (p["min"][2], p["min"][0]))
    result[name] = parts
    bm.free()
json.dump(result, open(out, "w"), indent=1)
print("wrote", out)
