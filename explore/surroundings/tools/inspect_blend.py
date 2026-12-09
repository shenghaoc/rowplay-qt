# SPDX-License-Identifier: GPL-3.0-or-later
"""Inventory a committed .blend (exploration aid): collections, meshes,
triangles, bounds and radial extents in the replay's ground plane."""
import sys, math, json
import bpy

out = {}
for coll in bpy.data.collections:
    objs = [o for o in coll.objects]
    out.setdefault("collections", {})[coll.name] = {
        "objects": len(objs), "children": [c.name for c in coll.children]}
meshes = {}
for obj in bpy.data.objects:
    if obj.type != "MESH":
        continue
    me = obj.data
    me.calc_loop_triangles()
    key = me.name
    if key in meshes:
        meshes[key]["users"] += 1
        continue
    mw = obj.matrix_world
    radii = [math.hypot((mw @ v.co).x, (mw @ v.co).y) for v in me.vertices]
    zs = [(mw @ v.co).z for v in me.vertices]
    meshes[key] = {"object": obj.name, "tris": len(me.loop_triangles), "verts": len(me.vertices),
                   "r_min": round(min(radii), 1) if radii else None,
                   "r_max": round(max(radii), 1) if radii else None,
                   "z_min": round(min(zs), 2) if zs else None, "z_max": round(max(zs), 2) if zs else None,
                   "attrs": [a.name for a in me.attributes if not a.name.startswith('.')],
                   "materials": [m.name if m else None for m in me.materials], "users": 1}
out["meshes"] = meshes
print("INSPECT " + json.dumps(out, indent=1))
