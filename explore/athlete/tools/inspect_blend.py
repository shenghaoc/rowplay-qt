# SPDX-License-Identifier: GPL-3.0-or-later
"""Print the structure of an athlete .blend copy (objects, mesh, groups, bones)."""
import bpy, sys, json
from collections import Counter

out = {}
for ob in bpy.data.objects:
    row = {'type': ob.type, 'parent': ob.parent.name if ob.parent else None,
           'modifiers': [(m.type, m.name) for m in ob.modifiers]}
    if ob.type == 'MESH':
        me = ob.data
        me.calc_loop_triangles()
        row.update(verts=len(me.vertices), polys=len(me.polygons), tris=len(me.loop_triangles),
                   materials=[m.name if m else None for m in me.materials],
                   shape_keys=[k.name for k in me.shape_keys.key_blocks] if me.shape_keys else [],
                   vgroups=len(ob.vertex_groups), uv_layers=[u.name for u in me.uv_layers],
                   color_attrs=[(a.name, a.domain, a.data_type) for a in me.color_attributes],
                   attrs=[(a.name, a.domain, a.data_type) for a in me.attributes if not a.name.startswith('.')])
        mats = Counter(p.material_index for p in me.polygons)
        row['polys_per_material'] = {me.materials[i].name: c for i, c in sorted(mats.items())}
    if ob.type == 'ARMATURE':
        row['bones'] = len(ob.data.bones)
        row['deform_bones'] = sum(1 for b in ob.data.bones if b.use_deform)
        row['actions'] = [a.name for a in bpy.data.actions]
    out[ob.name] = row
print('BLEND_INSPECT ' + json.dumps(out, indent=1))
