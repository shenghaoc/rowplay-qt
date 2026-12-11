# SPDX-License-Identifier: GPL-3.0-or-later
"""Helpers for the interactive authoring session (Blender 5, MCP bridge).

Loaded once into the running Blender:

    exec(open('.../author/session.py').read(), bpy.app.driver_namespace.setdefault('author', {}))

Nothing here generates geometry. Each helper wraps the Blender operator an
artist would press (select, Shrink/Fatten with proportional editing, loop
cut, knife project, assign material) and logs what it did, so the session's
log is the record of the edit.
"""
import json

import bmesh
import bpy
import numpy as np
from mathutils import Vector

BODY = 'rowplayAthlete'
RIG = 'rowplay-athlete-root'
FS = '.sculpt_face_set'
# Face sets that never move: the hands (grips), the head and face, the feet
# and shoes (sole contact), the eyes.
HANDS = {9, 10, *range(64, 104)}
HEAD = {2, 3, 4, 5, 7, 8, 17}
FEET = {13, 14, 119, 121}
EYES = {104, 105}
LOG = []


def body():
    return bpy.data.objects[BODY]


def view3d():
    win = bpy.context.window_manager.windows[0]
    area = max((a for a in win.screen.areas if a.type == 'VIEW_3D'), key=lambda a: a.width)
    region = next(r for r in area.regions if r.type == 'WINDOW')
    return win, area, region


def override():
    win, area, region = view3d()
    return bpy.context.temp_override(window=win, area=area, region=region, space_data=area.spaces.active,
                                     active_object=body(), object=body(), selected_objects=[body()],
                                     selected_editable_objects=[body()])


def look(axis='BACK', at=(0, 0, 1.0), distance=2.4, rotation=None):
    """Point the large viewport; `rotation` is a view quaternion (w, x, y, z)."""
    win, area, region = view3d()
    r3 = area.spaces.active.region_3d
    with bpy.context.temp_override(window=win, area=area, region=region):
        if rotation is None:
            bpy.ops.view3d.view_axis(type=axis)
        else:
            r3.view_rotation = rotation
    r3.view_perspective = 'ORTHO'
    r3.view_location = Vector(at)
    r3.view_distance = distance
    redraw()


def redraw():
    win, _, _ = view3d()
    with bpy.context.temp_override(window=win):
        bpy.ops.wm.redraw_timer(type='DRAW_WIN_SWAP', iterations=2)


def mode(name):
    with override():
        if bpy.context.view_layer.objects.active is not body():
            bpy.context.view_layer.objects.active = body()
        body().select_set(True)
        if body().mode != name:
            bpy.ops.object.mode_set(mode=name)


def positions():
    """Vertex positions as they stand (the edit mesh's while in edit mode)."""
    if body().mode == 'EDIT':
        return np.array([v.co[:] for v in edit_bm().verts])
    me = body().data
    out = np.empty(len(me.vertices) * 3)
    me.vertices.foreach_get('co', out)
    return out.reshape(-1, 3)


def edit_bm():
    bm = bmesh.from_edit_mesh(body().data)
    bm.verts.ensure_lookup_table()
    bm.faces.ensure_lookup_table()
    bm.edges.ensure_lookup_table()
    return bm


def hide_frozen(extra=()):
    """Edit mode: hide the faces that must not move (hidden geometry is not
    transformed, proportional editing included)."""
    bm = edit_bm()
    layer = bm.faces.layers.int[FS]
    frozen = HANDS | HEAD | FEET | EYES | set(extra)
    count = 0
    for f in bm.faces:
        if f[layer] in frozen:
            f.hide_set(True)
            count += 1
    bmesh.update_edit_mesh(body().data)
    return count


def select_near(point, radius=0.0):
    """Select the visible vertex nearest `point` (and all within `radius`)."""
    with override():
        bpy.ops.mesh.select_all(action='DESELECT')
    bm = edit_bm()
    target = Vector(point)
    visible = [v for v in bm.verts if not v.hide]
    nearest = min(visible, key=lambda v: (v.co - target).length_squared)
    picked = [nearest] + [v for v in visible if v is not nearest and (v.co - target).length <= radius]
    for v in picked:
        v.select_set(True)
    bm.select_history.clear()
    bm.select_history.add(nearest)
    bm.select_flush_mode()
    bmesh.update_edit_mesh(body().data)
    return nearest.index, [round(c, 4) for c in nearest.co], len(picked)


def fatten(name, point, mm, size, pick_radius=0.0, falloff='SMOOTH', connected=True):
    """Alt-S (Shrink/Fatten) on the vertex at `point`, proportional editing
    on with `size` metres of (connected) falloff. `mm` > 0 adds volume."""
    before = positions()
    index, at, picked = select_near(point, pick_radius)
    with override():
        bpy.ops.transform.shrink_fatten(
            value=mm / 1000.0, use_even_offset=False, mirror=False,
            use_proportional_edit=True, proportional_edit_falloff=falloff,
            proportional_size=size, use_proportional_connected=connected,
            use_proportional_projected=False)
    bmesh.update_edit_mesh(body().data)
    moved = np.linalg.norm(positions() - before, axis=1)
    entry = {'op': 'shrink_fatten', 'name': name, 'point': list(point), 'vertex': index, 'vertexAt': at,
             'picked': picked, 'mm': mm, 'proportionalSize': size, 'falloff': falloff, 'connected': connected,
             'verticesMoved': int((moved > 1e-6).sum()), 'maxMm': round(float(moved.max()) * 1000, 2)}
    LOG.append(entry)
    return entry


def both(name, point, mm, size, **kw):
    """The same press on the left (as given, x < 0) and on the right."""
    return [fatten(name + 'Left', point, mm, size, **kw),
            fatten(name + 'Right', (-point[0], point[1], point[2]), mm, size, **kw)]


def dump(path):
    with open(path, 'w') as out:
        json.dump(LOG, out, indent=1)
    return len(LOG)


def select_loop(point, across):
    """Alt-click: the edge loop through the visible edge nearest `point`
    that runs most nearly across `across` (a limb's axis)."""
    with override():
        bpy.ops.mesh.select_all(action='DESELECT')
    bm = edit_bm()
    target, axis = Vector(point), Vector(across).normalized()
    near = sorted((e for e in bm.edges if not e.hide),
                  key=lambda e: ((e.verts[0].co + e.verts[1].co) / 2 - target).length_squared)[:12]
    edge = min(near, key=lambda e: abs((e.verts[1].co - e.verts[0].co).normalized().dot(axis)))
    edge.select_set(True)
    bm.select_history.clear()
    bm.select_history.add(edge)
    bmesh.update_edit_mesh(body().data)
    with override():
        bpy.ops.mesh.select_edge_loop_multi()
    bm = edit_bm()
    chosen = [v for v in bm.verts if v.select]
    centre = sum((v.co for v in chosen), Vector()) / len(chosen)
    return edge.index, len(chosen), [round(c, 4) for c in centre]


def fatten_loop(name, point, across, mm, size, falloff='SMOOTH'):
    """Shrink/Fatten on an edge loop round a limb, proportional, connected."""
    before = positions()
    edge, count, centre = select_loop(point, across)
    with override():
        bpy.ops.transform.shrink_fatten(
            value=mm / 1000.0, use_even_offset=False, mirror=False,
            use_proportional_edit=True, proportional_edit_falloff=falloff,
            proportional_size=size, use_proportional_connected=True,
            use_proportional_projected=False)
    bmesh.update_edit_mesh(body().data)
    moved = np.linalg.norm(positions() - before, axis=1)
    entry = {'op': 'shrink_fatten_loop', 'name': name, 'point': list(point), 'edge': edge, 'loopVertices': count,
             'loopCentre': centre, 'mm': mm, 'proportionalSize': size, 'falloff': falloff,
             'verticesMoved': int((moved > 1e-6).sum()), 'maxMm': round(float(moved.max()) * 1000, 2)}
    LOG.append(entry)
    return entry


def scale_loop(name, point, axis, factor, size, falloff='SMOOTH'):
    """S on an edge loop round a limb, constrained to the plane across the
    limb's `axis`, pivot at the loop's centre, proportional and connected:
    the limb's girth there is multiplied by `factor`, its length kept."""
    from mathutils import Matrix
    before = positions()
    edge, count, centre = select_loop(point, axis)
    z = Vector(axis).normalized()
    x = z.orthogonal().normalized()
    y = z.cross(x)
    orient = Matrix((x, y, z)).transposed()
    with override():
        bpy.ops.transform.resize(
            value=(factor, factor, 1.0), orient_type='GLOBAL', orient_matrix=orient,
            orient_matrix_type='GLOBAL', constraint_axis=(True, True, False), center_override=centre,
            mirror=False, use_proportional_edit=True, proportional_edit_falloff=falloff,
            proportional_size=size, use_proportional_connected=True, use_proportional_projected=False)
    bmesh.update_edit_mesh(body().data)
    moved = np.linalg.norm(positions() - before, axis=1)
    entry = {'op': 'resize_loop', 'name': name, 'point': [round(c, 4) for c in point], 'edge': edge,
             'loopVertices': count, 'loopCentre': centre, 'factor': factor, 'proportionalSize': size,
             'falloff': falloff, 'verticesMoved': int((moved > 1e-6).sum()),
             'maxMm': round(float(moved.max()) * 1000, 2)}
    LOG.append(entry)
    return entry


def restore(coords):
    """Put every vertex back at `coords` (edit mode): undo of a trial."""
    bm = edit_bm()
    for v, co in zip(bm.verts, coords):
        v.co = co
    bm.normal_update()
    bmesh.update_edit_mesh(body().data)


def measure():
    """Girths (cm) of the mesh as it stands, by the exploration's plane cuts."""
    import importlib.util
    import pathlib
    spec = importlib.util.spec_from_file_location('sections', str(pathlib.Path(SECTIONS)))
    sections = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(sections)
    was = body().mode
    if was == 'EDIT':
        body().update_from_editmode()
    g = sections.girths(body(), bpy.data.objects[RIG], positions())
    keys = ('neck', 'chest', 'chestWidth', 'chestDepth', 'waist', 'waistWidth', 'hipsGluteal', 'hipWidth',
            'upperArmMidLeft', 'upperArmMidRight', 'forearmMaxLeft', 'thighMidLeft', 'calfMaxLeft', 'bideltoidRest')
    return {k: round(g[k] * 100, 1) for k in keys}


def begin(sections_path):
    """Start a pass on the open file: remember the rest, enter edit mode,
    hide what must not move."""
    global SECTIONS
    SECTIONS = sections_path
    mode('OBJECT')
    rest = positions().copy()
    mode('EDIT')
    hide_frozen()
    LOG.clear()
    return rest


def finish(log_path, save_copy=None):
    """Reveal, deselect, leave edit mode with the Basis active, write the
    log and save (File > Save, or a copy elsewhere for a trial)."""
    mode('EDIT')
    with override():
        bpy.ops.mesh.reveal(select=False)
        bpy.ops.mesh.select_all(action='DESELECT')
    mode('OBJECT')
    body().active_shape_key_index = 0
    for o in bpy.data.objects:
        o.select_set(False)
    dump(log_path)
    if save_copy:
        bpy.ops.wm.save_as_mainfile(filepath=save_copy, compress=True, copy=True)
    else:
        bpy.ops.wm.save_mainfile(compress=True)


def overlaps(coords):
    """Pairs of faces that cross and share no vertex, with the mesh at
    `coords`: a press must add none to the rest's own."""
    from mathutils.bvhtree import BVHTree
    bm = bmesh.new()
    bm.from_mesh(body().data)
    for v, co in zip(bm.verts, coords):
        v.co = co
    tree = BVHTree.FromBMesh(bm, epsilon=0.0)
    bm.faces.ensure_lookup_table()
    pairs = {(i, j) for i, j in tree.overlap(tree)
             if i < j and not set(bm.faces[i].verts) & set(bm.faces[j].verts)}
    centres = {f.index: tuple(round(c, 3) for c in f.calc_center_median()) for f in bm.faces}
    bm.free()
    return pairs, centres


def shot(path, axis='BACK', at=(0, 0, 1.25), distance=1.3, rotation=None):
    """Save the large viewport's picture (scratch only, never committed)."""
    look(axis, at, distance, rotation)
    redraw()
    win, area, region = view3d()
    with bpy.context.temp_override(window=win, area=area, region=region):
        bpy.ops.screen.screenshot_area(filepath=path)
    return path


def roles():
    return [slot.material.name for slot in body().material_slots]


def select_faces(test):
    """Face select mode: select the visible faces `test(face, face_set, role)` accepts."""
    with override():
        bpy.ops.mesh.select_mode(type='FACE')
        bpy.ops.mesh.select_all(action='DESELECT')
    bm = edit_bm()
    layer, names = bm.faces.layers.int[FS], roles()
    count = 0
    for f in bm.faces:
        if not f.hide and test(f, f[layer], names[f.material_index]):
            f.select_set(True)
            count += 1
    bm.select_flush_mode()
    bmesh.update_edit_mesh(body().data)
    return count


def bisect(name, plane_co, plane_no):
    """Mesh > Bisect on the selected faces: one planar cut, nothing cleared
    or filled. Returns the new edge loop's size."""
    bm = edit_bm()
    before = (len(bm.verts), len(bm.edges), len(bm.faces))
    with override():
        bpy.ops.mesh.bisect(plane_co=plane_co, plane_no=plane_no, use_fill=False, clear_inner=False,
                            clear_outer=False, threshold=0.0001)
    bmesh.update_edit_mesh(body().data)
    bm = edit_bm()
    cut = [e for e in bm.edges if e.select]
    entry = {'op': 'bisect', 'name': name, 'planeCo': list(plane_co), 'planeNo': list(plane_no),
             'newVertices': len(bm.verts) - before[0], 'newEdges': len(bm.edges) - before[1],
             'newFaces': len(bm.faces) - before[2], 'cutEdges': len(cut)}
    LOG.append(entry)
    return entry


def assign_role(name, role):
    """Material slot > Assign on the selected faces."""
    b = body()
    b.active_material_index = roles().index(role)
    bm = edit_bm()
    count = sum(1 for f in bm.faces if f.select)
    with override():
        bpy.ops.object.material_slot_assign()
    bmesh.update_edit_mesh(b.data)
    entry = {'op': 'material_slot_assign', 'name': name, 'role': role, 'faces': count}
    LOG.append(entry)
    return entry


def limit_new_weights(first_new):
    """Object mode. A cut's new vertices (index `first_new` on) carry
    weights interpolated from an edge's two ends, up to eight bones: keep
    each one's four largest, normalised. No older vertex is touched."""
    b = body()
    changed = 0
    for v in b.data.vertices[first_new:]:
        held = sorted(((g.weight, g.group) for g in v.groups), reverse=True)
        keep, drop = held[:4], held[4:]
        total = sum(w for w, _ in keep)
        for _, group in drop:
            b.vertex_groups[group].remove([v.index])
        for w, group in keep:
            b.vertex_groups[group].add([v.index], w / total, 'REPLACE')
        changed += bool(drop) or abs(total - 1.0) > 1e-7
    entry = {'op': 'limit_new_weights', 'firstNew': first_new, 'newVertices': len(b.data.vertices) - first_new,
             'changed': changed}
    LOG.append(entry)
    return entry


def spline(points, spacing=0.004):
    """A smooth polyline through `points` (Catmull-Rom), resampled every
    `spacing` metres: the drawn line a cut follows."""
    p = np.array(points, dtype=float)
    q = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    fine = []
    for i in range(len(p) - 1):
        a, b, c, d = q[i], q[i + 1], q[i + 2], q[i + 3]
        for t in np.linspace(0, 1, 40, endpoint=False):
            fine.append(0.5 * ((2 * b) + (-a + c) * t + (2 * a - 5 * b + 4 * c - d) * t * t
                               + (-a + 3 * b - 3 * c + d) * t ** 3))
    fine.append(p[-1])
    fine = np.array(fine)
    s = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(fine, axis=0), axis=1))])
    n = max(2, int(round(s[-1] / spacing)) + 1)
    at = np.linspace(0, s[-1], n)
    return np.stack([np.interp(at, s, fine[:, k]) for k in range(fine.shape[1])], axis=1)


def knife_project(name, line_yz, view='RIGHT', at=(0, -0.04, 1.78), distance=0.6):
    """Mesh > Knife Project, cut through, of a line drawn in the side view
    (y, z) on the visible faces. The line is a temporary wire object, removed
    after the cut. Both sides of the body get the same cut."""
    bm = edit_bm()
    before = (len(bm.verts), len(bm.edges), len(bm.faces))
    mesh = bpy.data.meshes.new('cutter')
    mesh.from_pydata([(0.4, float(y), float(z)) for y, z in line_yz], [(i, i + 1) for i in range(len(line_yz) - 1)], [])
    cutter = bpy.data.objects.new('cutter', mesh)
    bpy.context.scene.collection.objects.link(cutter)
    look(view, at, distance)
    win, area, region = view3d()
    b = body()
    cutter.select_set(True)
    with bpy.context.temp_override(window=win, area=area, region=region, space_data=area.spaces.active,
                                   active_object=b, object=b, edit_object=b,
                                   selected_objects=[cutter, b], selected_editable_objects=[cutter, b]):
        bpy.ops.mesh.knife_project(cut_through=True)
    bmesh.update_edit_mesh(b.data)
    cutter.select_set(False)
    bpy.data.objects.remove(cutter)
    bpy.data.meshes.remove(mesh)
    bm = edit_bm()
    entry = {'op': 'knife_project', 'name': name, 'view': view, 'cutThrough': True,
             'lineYZ': [[round(float(y), 5), round(float(z), 5)] for y, z in line_yz],
             'newVertices': len(bm.verts) - before[0], 'newEdges': len(bm.edges) - before[1],
             'newFaces': len(bm.faces) - before[2]}
    LOG.append(entry)
    return entry


def inside_yz(polygon):
    """A test for a point's (y, z) inside the closed polygon (even-odd)."""
    poly = np.array(polygon, dtype=float)

    def test(co):
        y, z = co[1], co[2]
        a, b = poly, np.roll(poly, -1, axis=0)
        cross = ((a[:, 1] > z) != (b[:, 1] > z)) & (y < (b[:, 0] - a[:, 0]) * (z - a[:, 1]) / (b[:, 1] - a[:, 1] + 1e-30) + a[:, 0])
        return bool(cross.sum() % 2)
    return test


def smooth(name, factor=0.5, repeat=1):
    """Mesh > Vertices > Smooth on the selected vertices."""
    bm = edit_bm()
    count = sum(1 for v in bm.verts if v.select)
    with override():
        bpy.ops.mesh.vertices_smooth(factor=factor, repeat=repeat)
    bmesh.update_edit_mesh(body().data)
    entry = {'op': 'vertices_smooth', 'name': name, 'vertices': count, 'factor': factor, 'repeat': repeat}
    LOG.append(entry)
    return entry


def hide_faces(test):
    """Edit mode: reveal all, then hide the faces `test(face, face_set, role)` accepts."""
    with override():
        bpy.ops.mesh.reveal(select=False)
    count = select_faces(test)
    with override():
        bpy.ops.mesh.hide(unselected=False)
    return count


def delete_loose(name):
    """Mesh > Clean Up > Delete Loose (vertices only): the points a knife
    cut leaves that belong to no face."""
    bm = edit_bm()
    before = len(bm.verts)
    with override():
        bpy.ops.mesh.select_mode(type='VERT')
        bpy.ops.mesh.select_all(action='SELECT')
        bpy.ops.mesh.delete_loose(use_verts=True, use_edges=False, use_faces=False)
        bpy.ops.mesh.select_all(action='DESELECT')
    bmesh.update_edit_mesh(body().data)
    entry = {'op': 'delete_loose', 'name': name, 'vertices': before - len(edit_bm().verts)}
    LOG.append(entry)
    return entry


def fill_new_weights(first_new):
    """Object mode. Knife Project gives no weights to the vertices it makes
    inside a face. Each one takes the mean of the weights of the weighted
    vertices it shares an edge with (repeated until none is left), then
    `limit_new_weights` applies. No older vertex is touched."""
    b = body()
    me = b.data
    links = {}
    for e in me.edges:
        a, c = e.vertices
        links.setdefault(a, []).append(c)
        links.setdefault(c, []).append(a)
    todo = [v.index for v in me.vertices[first_new:] if not v.groups]
    filled, rounds = len(todo), 0
    while todo:
        rounds += 1
        ready = {}
        for i in todo:
            near = [me.vertices[j] for j in links.get(i, []) if me.vertices[j].groups]
            if near:
                mean = {}
                for v in near:
                    for g in v.groups:
                        mean[g.group] = mean.get(g.group, 0.0) + g.weight / len(near)
                ready[i] = mean
        if not ready:
            raise RuntimeError(f'{len(todo)} new vertices have no weighted neighbour')
        for i, mean in ready.items():
            for group, w in mean.items():
                b.vertex_groups[group].add([i], w, 'REPLACE')
        todo = [i for i in todo if i not in ready]
    entry = {'op': 'fill_new_weights', 'firstNew': first_new, 'filled': filled, 'rounds': rounds}
    LOG.append(entry)
    return entry

def add_region(name, like_role):
    """Material slot > New, with a copy of `like_role`'s material named
    `name`: a region of the outfit, drawn as that role where no sport
    dresses it."""
    b = body()
    source = bpy.data.materials[like_role]
    material = bpy.data.materials.get(name) or source.copy()
    material.name = name
    with override():
        bpy.ops.object.material_slot_add()
    b.material_slots[len(b.material_slots) - 1].material = material
    LOG.append({'op': 'material_slot_add', 'name': name, 'copyOf': like_role})


def joints():
    rig = body().find_armature()
    return {bone.name: rig.matrix_world @ bone.head_local for bone in rig.data.bones}


def edge_loop(name, point, axis, near=0.09):
    """Edge select mode: Select > Select Loops > Edge Loops on the visible
    edge that lies across `axis` nearest to `point` along it. Returns the
    loop's edge indices."""
    point, axis = Vector(point), Vector(axis).normalized()
    with override():
        bpy.ops.mesh.select_mode(type='EDGE')
        bpy.ops.mesh.select_all(action='DESELECT')
    bm = edit_bm()
    best = None
    for e in bm.edges:
        if e.hide:
            continue
        middle = (e.verts[0].co + e.verts[1].co) / 2
        if (middle - point).length > near:
            continue
        along = (e.verts[1].co - e.verts[0].co).normalized()
        if abs(along.dot(axis)) < 0.3:
            score = abs((middle - point).dot(axis))
            if best is None or score < best[0]:
                best = (score, e)
    best[1].select_set(True)
    bm.select_history.clear()
    bm.select_history.add(best[1])
    bmesh.update_edit_mesh(body().data)
    with override():
        bpy.ops.mesh.select_edge_loop_multi()
    bm = edit_bm()
    loop = [e for e in bm.edges if e.select]
    ends = {}
    for e in loop:
        for v in e.verts:
            ends[v] = ends.get(v, 0) + 1
    offsets = [(v.co - point).dot(axis) for v in ends]
    entry = {'op': 'select_edge_loop_multi', 'name': name, 'edge': best[1].index, 'edges': len(loop),
             'closed': all(n == 2 for n in ends.values()),
             'alongMm': [round(min(offsets) * 1000, 1), round(max(offsets) * 1000, 1)]}
    LOG.append(entry)
    return {e.index for e in loop}, entry


def selected_edges():
    return {e.index for e in edit_bm().edges if e.select}


def grow_faces(seed, barriers, allowed):
    """Face select mode: from the visible face nearest to `seed`, Select
    Linked with the `barriers` edges as delimiters, among the faces
    `allowed(face, face_set, role)` accepts. Leaves them selected."""
    seed = Vector(seed)
    with override():
        bpy.ops.mesh.select_mode(type='FACE')
        bpy.ops.mesh.select_all(action='DESELECT')
    bm = edit_bm()
    layer, names = bm.faces.layers.int[FS], roles()
    ok = lambda f: not f.hide and allowed(f, f[layer], names[f.material_index])
    start = min((f for f in bm.faces if ok(f)), key=lambda f: (f.calc_center_median() - seed).length)
    seen, stack = {start}, [start]
    while stack:
        face = stack.pop()
        for e in face.edges:
            if e.index in barriers:
                continue
            for other in e.link_faces:
                if other not in seen and ok(other):
                    seen.add(other)
                    stack.append(other)
    for f in seen:
        f.select_set(True)
    bm.select_flush_mode()
    bmesh.update_edit_mesh(body().data)
    return len(seen)
