# SPDX-License-Identifier: GPL-3.0-or-later
"""Each named structure's loose parts in its own plan frame (frames.json):
local bounds (u along the front, v toward the basin, z up), slot, colour.

blender -b --factory-startup --python-exit-code 1 rowing-dressing.blend -P local_parts.py -- frames.json OUT.json NAME...
"""
import json
import math
import sys

import bmesh
import bpy

args = sys.argv[sys.argv.index("--") + 1:]
frames = json.load(open(args[0]))
out, names = args[1], args[2:]
result = {}
for name in names:
    fr = frames[name]
    cx, cy = fr["centre"]
    a = math.radians(fr["yaw_deg"])
    c, s = math.cos(a), math.sin(a)
    # Make +v point at the basin centre.
    flip = 1.0 if fr["to_centre_local"][1] >= 0 else -1.0
    obj = bpy.data.objects[name]
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    col = bm.verts.layers.float_color.get("Col")
    seen, parts = set(), []
    for f in bm.faces:
        if f.index in seen:
            continue
        stack, group = [f], []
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
        loc = []
        for v in verts:
            dx, dy = v.co.x - cx, v.co.y - cy
            u = (dx * c + dy * s) * flip
            w = (-dx * s + dy * c) * flip
            loc.append((u, w, v.co.z))
        lo = [round(min(p[k] for p in loc), 3) for k in range(3)]
        hi = [round(max(p[k] for p in loc), 3) for k in range(3)]
        slot = obj.material_slots[group[0].material_index].material.name
        colour = [round(x, 3) for x in next(iter(verts))[col][:3]] if col else None
        parts.append({"lo": lo, "hi": hi, "slot": slot, "col": colour, "tris": sum(len(g.verts) - 2 for g in group)})
    parts.sort(key=lambda p: (p["lo"][2], p["lo"][0], p["lo"][1]))
    result[name] = {"frame": fr, "flip": flip, "parts": parts}
    bm.free()
json.dump(result, open(out, "w"), indent=1)
for name, r in result.items():
    print("==", name, r["frame"]["yaw_deg"], "flip", r["flip"])
    for p in r["parts"]:
        print("  ", p["lo"], p["hi"], p["slot"], p["col"], p["tris"])
