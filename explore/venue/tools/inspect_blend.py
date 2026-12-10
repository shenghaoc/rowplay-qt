# SPDX-License-Identifier: GPL-3.0-or-later
"""Dump a .blend's collections, meshes, attributes and materials as JSON.

    blender -b --factory-startup --python-exit-code 1 FILE.blend \
        -P explore/venue/tools/inspect_blend.py -- OUT.json
"""
import json
import os
import sys

import bpy

out_path = sys.argv[sys.argv.index("--") + 1]
# The source's path relative to the worktree root (this file is
# explore/venue/tools/), so the inventory names no home directory.
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
out = {"blender": bpy.app.version_string,
       "file": os.path.relpath(bpy.data.filepath, ROOT).replace(os.sep, "/"),
       "collections": {}, "objects": {}}


def walk(col):
    out["collections"][col.name] = {
        "children": [c.name for c in col.children],
        "objects": len(col.objects),
    }
    for child in col.children:
        walk(child)


for col in bpy.context.scene.collection.children:
    walk(col)
for obj in bpy.data.objects:
    entry = {"type": obj.type, "data": obj.data.name if obj.data else None,
             "collections": [c.name for c in obj.users_collection],
             "location": [round(v, 3) for v in obj.location],
             "rotation_z": round(obj.rotation_euler.z, 4),
             "scale": round(obj.scale.x, 4),
             "color": [round(v, 3) for v in obj.color]}
    if obj.type == "MESH" and obj.data.users and obj.data.name == obj.name:
        me = obj.data
        entry.update({
            "triangles": sum(len(p.vertices) - 2 for p in me.polygons),
            "vertices": len(me.vertices),
            "attributes": [(a.name, a.domain, a.data_type) for a in me.attributes
                           if not a.name.startswith(".")],
            "slots": [s.material.name if s.material else None for s in obj.material_slots],
            "dimensions": [round(v, 2) for v in obj.dimensions],
        })
    out["objects"][obj.name] = entry
out["materials"] = [m.name for m in bpy.data.materials]
with open(out_path, "w", encoding="utf-8") as f:
    json.dump(out, f, indent=1)
