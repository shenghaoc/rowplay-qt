# SPDX-License-Identifier: GPL-3.0-or-later
"""PR 3, hair and hems: the edits made in rowplay-athlete.blend.

The session ran these steps one at a time through the MCP bridge, with a
look at the viewport between them; `03_hair_hems.log.json` is what each
operator reported. Edit mode on `rowplayAthlete`, Basis key active.

This file is the record of a hand session, not a generator. Knife Project
cuts by what the viewport shows, so a second run leaves other gaps (one
did: 261 new vertices where the session's cut made 187), and the vertex
numbers under GAPS are this session's. The committed source is the
session's result.

Hair. Before, the hair was a coarse cap (383 quads) hanging over the fine
head mesh with a lip up to 30 mm deep, and its border was that lip's
stepped edge.

1. Hide all but the head's skin and hair (face set 17). Mesh > Knife
   Project, cut through, from the right side view, of one drawn line:
   level over the forehead just under the old border, a sideburn point in
   front of the ear, over the ear and down behind it to a nape line 0.03 m
   lower than before. It cuts the same line on both sides.
2. Knife Project left four gaps (4 to 17 mm). Each is closed with Vertex >
   Connect Vertex Path between its two ends. The loop is then closed: 191
   edges.
3. The faces above the loop (the old cap and the 178 skin faces between it
   and the loop) are assigned the hair material.
4. Vertices > Smooth (0.5, eight times) on the cap's two lowest rows and
   the vertices between them and the loop: the lip is gone. The loop's
   vertices are not selected and do not move.
5. With all but the hair hidden: Shrink/Fatten 5 mm on the hair's vertices
   15 mm or more from the loop and at or below 1.855 m, proportional
   editing 15 mm, smooth falloff. The loop and the crown's top do not
   move: the athlete's height is unchanged.
6. Vertices > Smooth (0.5, three times) on the hair's vertices off the
   loop and below 1.874 m, to round the ridge step 5 leaves.

Collar. Before, the trim was a band at the sides and the back only, with a
torn border, and the fabric met the skin in steps at the front. The mesh
has closed edge rings round the base of the neck, 8 mm apart. No cut:

7. The second ring (the one through the edge 6257: 0.111 m from the
   mid-plane at the sides) is the neckline. The fabric and trim faces
   inside it are assigned the skin material.
8. The two face rings outside it (to the ring through the edge 759) are
   assigned the trim material: one band, 16 mm wide, all the way round.
9. The old trim faces outside that band are assigned the fabric material.

The waist's and the legs' hems are single rows of faces already and are
not touched.

Last: Clean Up > Delete Loose removes three points the knife left that
belong to no face. Knife Project gives no weights to the 106 vertices it
made inside a face, and the corrective tool refused the file for it; each
takes the mean of its weighted neighbours' weights (`fill_new_weights`:
the head's and the neck's, 0.91 to 0.99 and the rest), and the new
vertices are then held to four influences (`limit_new_weights`). The cut
also left 25 face corners of the white albedo at 1.0000001, which the
exporter refuses; they are set back to 1 (the log's `clamp_albedo`). One
triangle of the cut was a sliver (two of the loop's vertices 0.05 mm
apart), which the exporter also refuses: Merge by Distance, 0.2 mm, on the
cut's new vertices merges two. The cut's 107 faces of more than four
vertices are triangulated by hand (Face > Triangulate, Beauty): left to
the exporter, one of them gave a sliver it refuses.
"""
import bmesh
import numpy as np

A = bpy.app.driver_namespace['author']
N0 = len(A['body']().data.vertices)

# The hairline in the side view, (y, z) in metres: front to back.
HAIRLINE = [(-0.200, 1.788), (-0.150, 1.789), (-0.128, 1.792), (-0.110, 1.795), (-0.097, 1.792),
            (-0.088, 1.778), (-0.082, 1.762), (-0.077, 1.752), (-0.071, 1.760), (-0.066, 1.770),
            (-0.055, 1.775), (-0.035, 1.775), (-0.020, 1.771), (-0.010, 1.760), (-0.002, 1.747),
            (0.010, 1.738), (0.030, 1.734), (0.100, 1.733)]
GAPS = [(24523, 24545), (24577, 24540), (24587, 24664), (24632, 24671)]
NECKLINE_EDGES = (36404, 6257, 36290, 759)   # the rings round the neck, inside to outside


def select_verts(ids):
    with A['override']():
        bpy.ops.mesh.select_mode(type='VERT')
        bpy.ops.mesh.select_all(action='DESELECT')
    bm = A['edit_bm']()
    for i in ids:
        bm.verts[i].select_set(True)
    bm.select_flush_mode()
    bmesh.update_edit_mesh(A['body']().data)


def ring(edge):
    with A['override']():
        bpy.ops.mesh.select_mode(type='EDGE')
        bpy.ops.mesh.select_all(action='DESELECT')
    bm = A['edit_bm']()
    bm.edges[edge].select_set(True)
    bmesh.update_edit_mesh(A['body']().data)
    with A['override']():
        bpy.ops.mesh.select_edge_loop_multi()
    return {e.index for e in A['edit_bm']().edges if e.select}


def reach(seeds, barrier):
    """The faces joined to `seeds` without crossing an edge of `barrier`."""
    bm = A['edit_bm']()
    seen, stack = set(seeds), list(seeds)
    while stack:
        for e in bm.faces[stack.pop()].edges:
            if e.index not in barrier:
                for g in e.link_faces:
                    if not g.hide and g.index not in seen:
                        seen.add(g.index)
                        stack.append(g.index)
    return seen


def hair_faces():
    bm, roles = A['edit_bm'](), A['roles']()
    return {f.index for f in bm.faces if roles[f.material_index] == 'athlete-hair'}


def hair_vertices():
    bm = A['edit_bm']()
    return {v.index for i in hair_faces() for v in bm.faces[i].verts}


# 1. The hairline.
A['mode']('EDIT')
A['hide_faces'](lambda f, face_set, role: face_set != 17)
with A['override']():
    bpy.ops.mesh.select_all(action='DESELECT')
cap = hair_vertices()
line = A['spline'](HAIRLINE, 0.004)
A['knife_project']('hairline', line)

# 2. Its gaps.
for a, b in GAPS:
    select_verts([a, b])
    with A['override']():
        bpy.ops.mesh.vert_connect_path()
first_joined = max(max(pair) for pair in GAPS) + 1


def on_line(co, L=np.array(line)):
    p, a, b = np.array([co[1], co[2]]), L[:-1], L[1:]
    t = np.clip(((p - a) * (b - a)).sum(1) / ((b - a) ** 2).sum(1), 0, 1)
    return np.linalg.norm(a + (b - a) * t[:, None] - p, axis=1).min() < 2e-4


bm = A['edit_bm']()
loop_vertices = {v.index for v in bm.verts if not v.hide and (on_line(v.co) or v.index >= first_joined)}
loop = {e.index for e in bm.edges if not e.hide and all(v.index in loop_vertices for v in e.verts)}

# 3. Above it is hair.
above = reach(hair_faces(), loop)
A['select_faces'](lambda f, face_set, role: f.index in above)
A['assign_role']('scalpToHair', 'athlete-hair')

# 4. The lip.
bm = A['edit_bm']()
band = hair_vertices() - loop_vertices - cap
row = {i for i in cap if any(e.other_vert(bm.verts[i]).index in band | loop_vertices for e in bm.verts[i].link_edges)}
rows = row | {e.other_vert(bm.verts[i]).index for i in row for e in bm.verts[i].link_edges
              if e.other_vert(bm.verts[i]).index in cap}
select_verts(band | rows)
A['smooth']('lipAndBand', factor=0.5, repeat=8)

# 5. Volume.
A['hide_faces'](lambda f, face_set, role: role != 'athlete-hair')
P = A['positions']()
on_loop = P[sorted(loop_vertices)]
select_verts([i for i in hair_vertices() - loop_vertices
              if np.linalg.norm(on_loop - P[i], axis=1).min() >= 0.015 and P[i][2] <= 1.855])
with A['override']():
    bpy.ops.transform.shrink_fatten(value=0.005, use_even_offset=False, mirror=False, use_proportional_edit=True,
                                    proportional_edit_falloff='SMOOTH', proportional_size=0.015,
                                    use_proportional_connected=False, use_proportional_projected=False)
bmesh.update_edit_mesh(A['body']().data)

# 6. Round it.
P = A['positions']()
select_verts([i for i in hair_vertices() - loop_vertices if P[i][2] < 1.874])
A['smooth']('hairRound', factor=0.5, repeat=3)

# 7 to 9. The collar, on the rings the mesh has.
with A['override']():
    bpy.ops.mesh.reveal(select=False)
    bpy.ops.mesh.select_all(action='DESELECT')
rings = [ring(e) for e in NECKLINE_EDGES]
seed = [next(iter(hair_faces()))]
inside = [reach(seed, r) for r in rings]
neck, band = inside[1], inside[3] - inside[1]
A['select_faces'](lambda f, face_set, role: f.index in neck and role in ('athlete-fabric', 'athlete-trim'))
A['assign_role']('insideNecklineToSkin', 'athlete-skin')
A['select_faces'](lambda f, face_set, role: f.index in band)
A['assign_role']('collarBandToTrim', 'athlete-trim')
A['select_faces'](lambda f, face_set, role: role == 'athlete-trim' and f.calc_center_median().z > 1.45
                  and f.index not in band)
A['assign_role']('oldCollarToFabric', 'athlete-fabric')

with A['override']():
    bpy.ops.mesh.reveal(select=False)
    bpy.ops.mesh.select_all(action='DESELECT')
A['delete_loose']('knifeLeftovers')
A['mode']('OBJECT')
A['fill_new_weights'](N0)
A['limit_new_weights'](N0)

albedo = A['body']().data.color_attributes['Albedo']
colors = np.empty(len(albedo.data) * 4, dtype=np.float32)
albedo.data.foreach_get('color', colors)
albedo.data.foreach_set('color', np.minimum(colors, 1.0))

A['mode']('EDIT')
select_verts(range(N0, len(A['edit_bm']().verts)))
with A['override']():
    bpy.ops.mesh.remove_doubles(threshold=0.0002, use_unselected=False)
    bpy.ops.mesh.select_all(action='DESELECT')
A['select_faces'](lambda f, face_set, role: len(f.verts) > 4 and any(v.index >= N0 for v in f.verts))
with A['override']():
    bpy.ops.mesh.quads_convert_to_tris(quad_method='BEAUTY', ngon_method='BEAUTY')
    bpy.ops.mesh.select_all(action='DESELECT')
A['mode']('OBJECT')
