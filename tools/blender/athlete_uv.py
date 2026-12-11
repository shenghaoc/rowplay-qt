# SPDX-License-Identifier: GPL-3.0-or-later
"""Lay the athlete's skin out in one UV atlas, in the reviewed .blend.

Run once, on the source, and review the result before pinning it::

    blender -b --factory-startup --python-exit-code 1 \
        assets/replay/authored/rowplay-athlete.blend \
        --python tools/blender/athlete_uv.py -- --save

The CC0 base's UVs span a 9 by 4 range of tiles, the two sides of the body
in separate rows, and the head's faces are stretched between rows. One map
on the skin's material needs every skin face inside the unit square. This
tool rewrites the UVs of the faces of `athlete-skin` only:

- **Head.** Unwrapped again (angle based), cut down the back of the neck,
  then relaxed (`uv.minimize_stretch`). Each ear is cut off and unwrapped
  on its own. The hair's faces are another role, so the scalp is the
  island's edge.
- **Pockets.** The skin inside the lips, the nostrils and the eye sockets
  (`find_pockets`: faces most of whose sky is covered within `POCKET_REACH`,
  and the skin they cut off) is hidden, and flattened with the face it
  folds the atlas round the mouth. Each pocket is an island of its own, at
  a lower density, and the head is unwrapped on a copy whose small openings
  are filled, so the lips and the nostrils' rims lie flat.
- **Arms, hands and legs.** The base's own islands of the left side, with
  the cut faces at the hems repaired. Each right face takes the UVs of the
  left face it mirrors, and the right islands are then packed apart from
  the left ones. The two sides do not share texels: without tangents in
  the mesh Qt Quick 3D takes the bitangent as normal x tangent whatever the
  UVs' handedness, so one map cannot serve an island and its mirror image.
- **Scale.** Every island gets the same texel density, times its region's
  weight (`WEIGHTS`): the face and the hands, which the camera comes close
  to, get more than the limbs.
- **Packing.** The head's box takes a corner of the unit square and the
  other islands' boxes go on shelves beside and above it, with `MARGIN`
  between them.

- **Every drawn triangle has its share of area.** Qt Quick 3D builds a
  normal map's tangent from the UVs' derivatives, so a triangle with no
  area in UV draws as noise. A face under `THIN` of its island's density
  is laid out again from a neighbour's mapping, or flat on its own. On the
  head and the hands a face with an edge over `LONG` times its island's
  scale is laid out again too: it reaches over its neighbours' texels, and
  a bake writes its values across them as a line. The limbs' count of such
  faces is printed, for the pass that bakes them.

No vertex, edge, face, weight or shape key changes. The other roles keep
the base's UVs: nothing reads them. Without `--save` the tool prints what it
would do and leaves the file alone. Run it on the source as it was before
this tool's last run (the tool is not idempotent: it reads the base's
islands for the limbs).
"""

from collections import Counter, defaultdict
import math
import sys

SKIN = 'athlete-skin'
# Face sets of the reviewed source (`export_athlete.regional_triangles`).
EAR_SETS = {4, 5}
HEAD_SETS = {2, 3, 4, 5, 7, 8, 17, 22}
HAND_SETS = {9, 10, *range(64, 104)}
ARM_SETS = {11, 12, 20, 21}
TORSO_SETS = {1, 19}
# Texel density of a region relative to the legs'.
WEIGHTS = {'collar': 0.5, 'head': 2.6, 'pocket': 1.0, 'hand': 2.4, 'arm': 0.9, 'leg': 0.7}
# Behind this y, metres, the head's centre line is the back of the neck.
BACK = -0.03
# Passes of `uv.minimize_stretch` over the head's island.
RELAX = 1500
# A pocket is skin the head's surface hides: the lips' inner rim, the
# nostrils, the lids' edges against the eyes. A face is in one when at least
# `POCKET_SHARE` of `POCKET_RAYS` rays from it meet the athlete within
# `POCKET_REACH` metres, and a pocket has at least `POCKET_FACES` faces.
POCKET_RAYS, POCKET_REACH, POCKET_SHARE, POCKET_FACES = 24, 0.012, 0.6, 4
# An opening of the head's surface with a rim shorter than this, metres, is
# filled while the head is unwrapped (an eye, the mouth, a nostril, where an
# ear was cut off); the neck's and the scalp's are longer and stay open.
OPENING = 0.3
GOLDEN = math.pi * (3 - math.sqrt(5))
# Head faces that may be turned over in the atlas (inside the nostrils and
# the ears' folds; 40 are).
FLIPPED = 60
# An island of fewer faces than this is cut faces at a hem; the smallest
# sound island, a knee's, has 160.
CUT_ISLAND = 30
# A face whose UV area is under this share of its anchor's density is flat.
FLAT = 0.1
# The least UV area a triangle of a skin face may have, as a share of its
# island's own density.
THIN = 0.05
# An edge over this many times its island's scale reaches over other faces'
# texels. Checked where detail is baked (`DETAILED`); the limbs' count is
# printed.
LONG = 3.0
DETAILED = ('head', 'hand')
# How far a right limb corner may be from the left side's mirror image,
# metres. The legs are up to 4.8 mm from symmetric, and the hems are cut
# up to 11.6 mm apart on the two sides.
MIRROR = 0.015
# The face, for its own density: the head's skin in front of this y and
# above this z, metres (the chin is at 1.60).
FACE_FRONT, FACE_FLOOR = -0.09, 1.60
# Between islands, as a share of the atlas: 6 texels of a 1024 px map.
MARGIN = 6 / 1024
# The texel density, texels a millimetre on a 1024 px map, that each region
# must reach for the detail baked into it (`athlete_detail.py`).
FLOOR = {'face': 1.0, 'head': 1.1, 'hand': 1.0, 'arm': 0.4, 'leg': 0.3}


def islands(faces, uv):
    """The UV islands among `faces`: lists of faces joined across an edge
    whose two ends have the same UVs in both."""
    def key(loop):
        return (round(loop[uv].uv.x, 6), round(loop[uv].uv.y, 6))
    members, seen, out = set(faces), set(), []
    for face in faces:
        if face in seen:
            continue
        seen.add(face)
        stack, island = [face], []
        while stack:
            f = stack.pop()
            island.append(f)
            for loop in f.loops:
                for other in loop.edge.link_faces:
                    if other in seen or other not in members:
                        continue
                    twin = next(x for x in other.loops if x.edge == loop.edge)
                    if (key(loop), key(loop.link_loop_next)) == (key(twin.link_loop_next), key(twin)):
                        seen.add(other)
                        stack.append(other)
        out.append(island)
    return out


def uv_area(face, uv):
    points = [loop[uv].uv for loop in face.loops]
    return abs(sum(a.x * b.y - b.x * a.y for a, b in zip(points, points[1:] + points[:1]))) / 2


def region_of(face, sets):
    value = face[sets]
    return ('head' if value in HEAD_SETS else 'collar' if value in TORSO_SETS else
            'hand' if value in HAND_SETS else 'arm' if value in ARM_SETS else 'leg')


def find_pockets(bm, shell):
    """The pockets among `shell`'s faces, as lists of faces joined by edges,
    largest first."""
    from mathutils.bvhtree import BVHTree
    tree = BVHTree.FromBMesh(bm)
    rays = []
    for i in range(POCKET_RAYS):
        u = (i + 0.5) / POCKET_RAYS
        r = math.sqrt(u)
        rays.append((r * math.cos(i * GOLDEN), r * math.sin(i * GOLDEN), math.sqrt(1 - u)))
    hidden = set()
    for f in shell:
        n = f.normal
        t = n.orthogonal().normalized()
        b = n.cross(t)
        origin = f.calc_center_median() + n * 5e-4
        met = sum(tree.ray_cast(origin, t * x + b * y + n * z, POCKET_REACH)[0] is not None for x, y, z in rays)
        if met >= POCKET_SHARE * POCKET_RAYS:
            hidden.add(f)
    def joined(faces):
        """`faces` as lists of faces joined across edges, largest first."""
        members, seen, out = set(faces), set(), []
        for face in sorted(members, key=lambda f: f.index):
            if face in seen:
                continue
            seen.add(face)
            stack, island = [face], []
            while stack:
                f = stack.pop()
                island.append(f)
                for e in f.edges:
                    for other in e.link_faces:
                        if other in members and other not in seen:
                            seen.add(other)
                            stack.append(other)
            out.append(sorted(island, key=lambda f: f.index))
        return sorted(out, key=lambda island: (-len(island), island[0].index))
    hidden = {f for island in joined(hidden) if len(island) >= POCKET_FACES for f in island}
    # Skin a pocket cuts off from the head's surface is behind it (the
    # socket behind a lid's edge, the mouth behind the lips' rim) and goes
    # with it. A cut face at a hem is cut off too, but touches no pocket.
    for island in joined(shell - hidden)[1:]:
        if any(other in hidden for f in island for e in f.edges for other in e.link_faces):
            hidden.update(island)
    return joined(hidden)


def unwrap_shell(body, keep):
    """Unwrap the faces `keep` (indices) of `body` on a copy whose small
    openings are filled, so the eyes, the mouth and the nostrils do not
    pinch the face around them. Returns the UV of each (face, vertex)."""
    import bpy
    import bmesh
    copy = body.copy()
    copy.data = body.data.copy()
    bpy.context.scene.collection.objects.link(copy)
    copy.shape_key_clear()
    bm = bmesh.new()
    bm.from_mesh(copy.data)
    face_of = bm.faces.layers.int.new('rowplayFace')
    vertex_of = bm.verts.layers.int.new('rowplayVertex')
    for f in bm.faces:
        f[face_of] = f.index
    for v in bm.verts:
        v[vertex_of] = v.index
    wanted = set(keep)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.index not in wanted], context='FACES')
    # The openings: sets of rim edges joined at vertices.
    rim = [e for e in bm.edges if len(e.link_faces) == 1]
    left, openings = set(rim), []
    while left:
        stack, opening = [left.pop()], []
        while stack:
            e = stack.pop()
            opening.append(e)
            for v in e.verts:
                for other in v.link_edges:
                    if other in left:
                        left.discard(other)
                        stack.append(other)
        openings.append(opening)
    for o in sorted(openings, key=lambda o: sum(e.calc_length() for e in o)):
        points = [v.co for e in o for v in e.verts]
        centre = sum(points, type(points[0])()) / len(points)
        print('athlete_uv: opening, rim', round(sum(e.calc_length() for e in o), 3), 'm at',
              [round(c, 3) for c in centre])
    small = [e for o in openings if sum(e.calc_length() for e in o) < OPENING for e in o]
    filled = bmesh.ops.holes_fill(bm, edges=small, sides=0)['faces']
    for f in filled:
        f[face_of] = -1
    bmesh.ops.triangulate(bm, faces=filled)
    # Cut down the back of the neck, beside the faces that straddle the
    # centre line (the neck has no edge loop on it).
    cut = 0
    for e in bm.edges:
        e.seam = False
        if len(e.link_faces) == 2:
            side = [f.calc_center_median().x < -1e-4 for f in e.link_faces]
            if side[0] != side[1] and sum(v.co.y for v in e.verts) / 2 > BACK:
                e.seam = True
                cut += 1
    if not cut:
        raise ValueError('the neck has no line to cut')
    bm.to_mesh(copy.data)
    bm.free()
    for o in bpy.context.view_layer.objects:
        o.select_set(False)
    bpy.context.view_layer.objects.active = copy
    copy.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.uv.unwrap(method='ANGLE_BASED', margin=0.001)
    bpy.ops.uv.select_all(action='SELECT')
    bpy.ops.uv.minimize_stretch(fill_holes=False, blend=0.0, iterations=RELAX)
    bpy.ops.object.mode_set(mode='OBJECT')
    mesh = copy.data
    faces = mesh.attributes['rowplayFace'].data
    vertices = mesh.attributes['rowplayVertex'].data
    uv = mesh.uv_layers.active.data
    laid = {}
    for p in mesh.polygons:
        if faces[p.index].value >= 0:
            for i in p.loop_indices:
                laid[faces[p.index].value, vertices[mesh.loops[i].vertex_index].value] = tuple(uv[i].uv)
    bpy.data.objects.remove(copy)
    bpy.data.meshes.remove(mesh)
    return laid


def own_plane(face, uv, at, scale, triangles):
    """Lay `face` out flat about `at`, `scale` UV units a metre. A quad is
    unfolded about the edge its two `triangles` share (the exporter's own
    split), so a twisted one still gives each triangle its area."""
    from mathutils import Vector
    if len(triangles) == 2:
        first, second = ([loop.vert for loop in t] for t in triangles)
        a, c = [v for v in first if v in second]
        b = next(v for v in first if v not in (a, c))
        d = next(v for v in second if v not in (a, c))
        axis = (c.co - a.co).normalized()

        def flat(v, side):
            along = (v.co - a.co).dot(axis)
            return Vector((along, side * ((v.co - a.co) - axis * along).length))
        placed = {a: Vector((0, 0)), c: flat(c, 0), b: flat(b, 1), d: flat(d, -1)}
    else:
        origin = face.calc_center_median()
        e1 = (face.loops[1].vert.co - face.loops[0].vert.co).normalized()
        e2 = face.normal.cross(e1)
        placed = {loop.vert: Vector(((loop.vert.co - origin).dot(e1), (loop.vert.co - origin).dot(e2)))
                  for loop in face.loops}
    middle = sum(placed.values(), Vector((0, 0))) / len(placed)
    for loop in face.loops:
        loop[uv].uv = at + (placed[loop.vert] - middle) * scale


def continue_face(anchor, uv):
    """The affine mapping from space to UV that fits `anchor`'s corners, for
    points in or near its plane."""
    import numpy as np
    origin = anchor.calc_center_median()
    normal = anchor.normal
    e1 = (anchor.loops[1].vert.co - anchor.loops[0].vert.co).normalized()
    e2 = normal.cross(e1)
    rows = np.array([[(l.vert.co - origin).dot(e1), (l.vert.co - origin).dot(e2), 1.0] for l in anchor.loops])
    fit = np.linalg.lstsq(rows, np.array([l[uv].uv[:] for l in anchor.loops]), rcond=None)[0]

    def at(point):
        from mathutils import Vector
        d = point - origin
        return Vector(np.array([d.dot(e1), d.dot(e2), 1.0]) @ fit)
    return at


def repair_cut_faces(left, uv, patch):
    """Give the cut faces at the hems UVs that continue their neighbours'.

    The rebuild cut the base's quads at the sleeves, the shorts, the collar
    and the hairline. A cut face often meets the rest of the skin at a
    vertex only, so it is a UV island of its own: on the limbs with the UVs
    the rebuild left stretched across the tiles, on the head as a scrap the
    unwrap laid out apart. Each corner
    of such a face takes its vertex's UV from a sound face beside it. `left` is the head and the left limbs: the
    right limbs take the left's UVs. A face is only joined to faces of its
    own `patch`: an ear's stay on that ear. Returns how many faces it
    changed.
    """
    from mathutils import Vector
    bad = {f for island in islands(left, uv) if len(island) < CUT_ISLAND for f in island}
    members = set(left)
    count = len(bad)
    while bad:
        # Faces beside sound ones first; a repaired face is then sound.
        ready = [f for f in sorted(bad, key=lambda f: f.index)
                 if any(o in members and o not in bad and patch(o) == patch(f)
                        for v in f.verts for o in v.link_faces)]
        if not ready:
            raise ValueError('a cut face has no sound neighbour')
        for face in ready:
            sound = [f for v in face.verts for f in v.link_faces
                     if f in members and f not in bad and patch(f) == patch(face)]
            # One sound face anchors the cut face; a corner takes the UV
            # its vertex has nearest that face's. A vertex no sound face
            # has, or has only across a seam, is laid out where the anchor's
            # own mapping from space to UV puts it: the face is a few
            # millimetres of hem, so it continues the anchor.
            centre = face.calc_center_median()
            anchor = min(sound, key=lambda f: ((f.calc_center_median() - centre).length, f.index))
            middle = sum((loop[uv].uv for loop in anchor.loops), Vector((0, 0))) / len(anchor.loops)
            reach = 4 * max((loop[uv].uv - middle).length for loop in anchor.loops)
            continued = continue_face(anchor, uv)
            known = defaultdict(list)
            for f in sound:
                for loop in f.loops:
                    known[loop.vert].append(loop[uv].uv.copy())
            for loop in face.loops:
                near = min(known.get(loop.vert, []), key=lambda u: (u - middle).length, default=None)
                if near is None or (near - middle).length > reach:
                    near = continued(loop.vert.co)
                loop[uv].uv = near
            # Qt builds the tangent from the UVs' derivatives, so a face
            # needs an area in UV: one the corners above left with none is
            # laid out whole by the anchor's mapping.
            if uv_area(face, uv) < FLAT * uv_area(anchor, uv) / anchor.calc_area() * face.calc_area():
                for loop in face.loops:
                    loop[uv].uv = continued(loop.vert.co)
        bad -= set(ready)
    return count


def mirror_left(limbs, uv):
    """Give each right limb face the UVs of the left side, mirrored.

    The base lays both sides out alike, but the source's right side lost
    that: its corners carry its islands' UVs in another order. The sides are
    also up to 4.8 mm from symmetric, so vertices cannot be paired. Each
    right face goes to the left island nearest all its mirrored corners, and
    each corner takes the UV of the nearest point of that island. Returns the farthest a corner was from the
    island it took its UV from, metres.
    """
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree
    from mathutils.geometry import barycentric_transform
    left = [f for f in limbs if f.calc_center_median().x < 0]
    trees = []
    for island in sorted(islands(left, uv), key=lambda island: min(f.index for f in island)):
        points, triangles, corners = [], [], []
        for f in island:
            loops = list(f.loops)
            for k in range(1, len(loops) - 1):
                fan = (loops[0], loops[k], loops[k + 1])
                triangles.append(tuple(range(len(points), len(points) + 3)))
                points += [loop.vert.co.copy() for loop in fan]
                corners.append([loop[uv].uv.copy() for loop in fan])
        trees.append((BVHTree.FromPolygons(points, triangles), points, triangles, corners))

    def flip(p):
        return Vector((-p.x, p.y, p.z))
    worst = 0.0
    for f in limbs:
        if f.calc_center_median().x < 0:
            continue
        images = [flip(loop.vert.co) for loop in f.loops]
        tree, points, triangles, corners = min(
            trees, key=lambda t: max(t[0].find_nearest(p)[3] for p in images))
        for loop, image in zip(f.loops, images):
            location, _, index, distance = tree.find_nearest(image)
            worst = max(worst, distance)
            a, b, c = (points[i] for i in triangles[index])
            ua, ub, uc = (u.to_3d() for u in corners[index])
            loop[uv].uv = barycentric_transform(location, a, b, c, ua, ub, uc).to_2d()
    if worst > MIRROR:
        raise ValueError(f'a right limb corner is {worst} m from the left side, mirrored')
    return worst


def box(loops, uv):
    xs = [loop[uv].uv.x for loop in loops]
    ys = [loop[uv].uv.y for loop in loops]
    return min(xs), min(ys), max(xs), max(ys)


def shelves(sizes, scale):
    """Places for boxes of `sizes` (width, height), scaled, in the unit
    square; None when they do not fit. The largest box takes the lower left
    corner. The others go tallest first on shelves, first beside it and then
    above it.
    """
    order = sorted(range(len(sizes)), key=lambda i: (-sizes[i][1], -sizes[i][0], i))
    first = max(order, key=lambda i: (sizes[i][0] * sizes[i][1], -i))
    places = [None] * len(sizes)
    places[first] = (MARGIN, MARGIN)
    fw, fh = sizes[first][0] * scale + MARGIN, sizes[first][1] * scale + MARGIN
    if fw + MARGIN > 1 or fh + MARGIN > 1:
        return None
    # (left, bottom, top) of the two areas left over.
    areas = [(fw, 0.0, fh), (0.0, fh, 1.0)]
    left, y, top = areas.pop(0)
    x, shelf = left + MARGIN, 0.0
    y += MARGIN
    for i in order:
        if i == first:
            continue
        w, h = sizes[i][0] * scale, sizes[i][1] * scale
        while True:
            if x + w + MARGIN > 1:
                x, y, shelf = left + MARGIN, y + shelf + MARGIN, 0.0
            if x + w + MARGIN <= 1 and y + h + MARGIN <= top:
                break
            if not areas:
                return None
            left, y, top = areas.pop(0)
            x, shelf = left + MARGIN, 0.0
            y += MARGIN
        places[i] = (x, y)
        x += w + MARGIN
        shelf = max(shelf, h)
    return places


def main():
    import bpy
    import bmesh
    from mathutils import Vector
    save = '--save' in sys.argv
    body = bpy.data.objects['rowplayAthlete']
    mesh = body.data
    before = ([v.co.copy() for v in mesh.vertices], [tuple(p.vertices) for p in mesh.polygons])
    bpy.context.view_layer.objects.active = body
    body.select_set(True)
    bpy.context.scene.tool_settings.use_uv_select_sync = True
    bpy.ops.object.mode_set(mode='EDIT')
    roles = [m.name for m in mesh.materials]

    def layers():
        bm = bmesh.from_edit_mesh(mesh)
        uv = bm.loops.layers.uv.verify()
        sets = bm.faces.layers.int['.sculpt_face_set']
        skin = [f for f in bm.faces if roles[f.material_index] == SKIN]
        return bm, uv, sets, skin

    def select(bm, faces):
        chosen = set(faces)
        for f in bm.faces:
            f.select = f in chosen
        bm.select_flush_mode()
        bmesh.update_edit_mesh(mesh)

    # The head without its ears and its pockets, unwrapped on a copy.
    bm, uv, sets, skin = layers()
    head = [f for f in skin if region_of(f, sets) == 'head']
    shell = {f for f in head if f[sets] not in EAR_SETS}
    pocket_islands = find_pockets(bm, shell)
    pocket_indices = [[f.index for f in island] for island in pocket_islands]
    for island in pocket_islands:
        centre = sum((f.calc_center_median() for f in island), Vector()) / len(island)
        print('athlete_uv: pocket of', len(island), 'faces at', [round(c, 3) for c in centre])
    shell -= {f for island in pocket_islands for f in island}
    keep = sorted(f.index for f in shell)
    bpy.ops.object.mode_set(mode='OBJECT')
    laid = unwrap_shell(body, keep)
    bpy.context.view_layer.objects.active = body
    body.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT')
    bm, uv, sets, skin = layers()
    bm.faces.ensure_lookup_table()
    for index in keep:
        for loop in bm.faces[index].loops:
            loop[uv].uv = Vector(laid[index, loop.vert.index]) + Vector((10, 0))
    bmesh.update_edit_mesh(mesh)
    # Each pocket is unwrapped alone, as each ear is below.
    for k, indices in enumerate(pocket_indices):
        bm, uv, sets, skin = layers()
        bm.faces.ensure_lookup_table()
        select(bm, [bm.faces[i] for i in indices])
        bpy.ops.uv.unwrap(method='ANGLE_BASED', margin=0.001)
        bm, uv, sets, skin = layers()
        bm.faces.ensure_lookup_table()
        # A face the unwrap could not solve (the pocket folds onto itself
        # there) is laid out flat, an island of its own: it is hidden.
        faces = [bm.faces[i] for i in indices]
        density = sum(uv_area(f, uv) for f in faces) / sum(f.calc_area() for f in faces)
        if density < 1e-12:
            raise ValueError(f'pocket {k} did not unwrap')
        loose = [f for f in faces if uv_area(f, uv) < FLAT * density * f.calc_area()]
        split = defaultdict(list)
        for corners in bm.calc_loop_triangles():
            split[corners[0].face].append(corners)
        for j, face in enumerate(loose):
            own_plane(face, uv, Vector((1 + 0.5 * j, 0)), math.sqrt(density), split[face])
        for i in indices:
            for loop in bm.faces[i].loops:
                loop[uv].uv.x += 30 + 2 * k
    for k, ear_set in enumerate(sorted(EAR_SETS)):
        bm, uv, sets, skin = layers()
        ear = [f for f in skin if f[sets] == ear_set]
        select(bm, ear)
        bpy.ops.uv.unwrap(method='ANGLE_BASED', margin=0.001)
        bm, uv, sets, skin = layers()
        for f in skin:
            if f[sets] == ear_set:
                for loop in f.loops:
                    loop[uv].uv.x += 20 + 2 * k
    bm, uv, sets, skin = layers()
    bm.faces.ensure_lookup_table()
    pockets = {bm.faces[i] for indices in pocket_indices for i in indices}
    head = [f for f in skin if region_of(f, sets) == 'head' and f not in pockets]

    def region(f):
        return 'pocket' if f in pockets else region_of(f, sets)

    limbs = [f for f in skin if region_of(f, sets) != 'head']
    left = [f for f in skin if f in set(head) or (f not in pockets and f.calc_center_median().x < 0)]
    repaired = repair_cut_faces([f for f in left if region_of(f, sets) != 'collar'], uv,
                                lambda f: f[sets] if f[sets] in EAR_SETS else 0)
    # The right limbs take the left's UVs, as islands of their own.
    mirrored = mirror_left(limbs, uv)
    for f in limbs:
        if f.calc_center_median().x >= 0:
            for loop in f.loops:
                loop[uv].uv.x += 50
    packed = skin

    # One box and one scale an island; a limb's holds both sides.
    groups, group_of, scraps = [], {}, []
    for island in islands(packed, uv):
        if len(island) < CUT_ISLAND and region(island[0]) not in ('collar', 'pocket'):
            scraps.append(island)
            continue
        groups.append({'faces': list(island)})
        group_of.update((f, groups[-1]) for f in island)
    # A repaired face lies beside its neighbours in UV but may share no
    # whole edge with them: it moves with the island it was laid out by, the
    # one of the faces at its vertices whose UVs are nearest its own.
    def middle(faces):
        points = [loop[uv].uv for f in faces for loop in f.loops]
        return sum(points, Vector((0, 0))) / len(points)
    while scraps:
        waiting = []
        for island in scraps:
            beside = {o for f in island for v in f.verts for o in v.link_faces if o in group_of}
            if not beside:
                waiting.append(island)
                continue
            at = middle(island)
            owner = group_of[min(beside, key=lambda o: ((middle([o]) - at).length, o.index))]
            owner['faces'] += island
            group_of.update((f, owner) for f in island)
        if len(waiting) == len(scraps):
            raise ValueError('a repaired face is beside no island')
        scraps = waiting
    flipped = 0
    for group in groups:
        faces = group['faces']
        area = sum(f.calc_area() for f in faces)
        flat = sum(uv_area(f, uv) for f in faces)
        if flat < 1e-12:
            raise ValueError('a skin island has no UV area')
        group['region'] = region(faces[0])
        scale = WEIGHTS[group['region']] * math.sqrt(area / flat)
        loops = [loop for f in faces for loop in f.loops]
        x0, y0, x1, y1 = box(loops, uv)
        # Upright boxes pack tighter on shelves: turn a wide one a quarter.
        turn = (x1 - x0) > (y1 - y0) * 1.3
        for loop in loops:
            u, v = (loop[uv].uv.x - x0) * scale, (loop[uv].uv.y - y0) * scale
            loop[uv].uv = (-v, u) if turn else (u, v)
        x0, y0, x1, y1 = box(loops, uv)
        for loop in loops:
            loop[uv].uv -= Vector((x0, y0))
        group['loops'], group['size'] = loops, (x1 - x0, y1 - y0)
    sizes = [g['size'] for g in groups]
    # The largest scale that fits: fitting is not monotonic in the scale,
    # so every step down from a scale too large is tried.
    low, places = 4.0, None
    while not places and low > 1e-3:
        low *= 0.995
        places = shelves(sizes, low)
    if not places:
        raise ValueError('the islands do not fit the atlas')
    for group, (x, y) in zip(groups, places):
        for loop in group['loops']:
            loop[uv].uv = Vector((x, y)) + loop[uv].uv * low
    # A face the unwrap, the relaxing or the mirror left with no area in UV
    # (a sliver, or a hem face past the edge of the island it mirrors) is
    # laid out by a neighbour that has one.
    # The exporter draws a face as these triangles, and Qt takes the
    # derivatives in each: every one needs its share of area.
    triangles = defaultdict(list)
    for corners in bm.calc_loop_triangles():
        triangles[corners[0].face].append(corners)
    for group in groups:
        group['density'] = (sum(uv_area(f, uv) for f in group['faces'])
                            / sum(f.calc_area() for f in group['faces']))

    def is_thin(f):
        for a, b, c in triangles[f]:
            area = (b.vert.co - a.vert.co).cross(c.vert.co - a.vert.co).length / 2
            flat = abs((b[uv].uv - a[uv].uv).cross(c[uv].uv - a[uv].uv)) / 2
            if area > 1e-9 and flat < THIN * group_of[f]['density'] * area:
                return True
        return False

    def is_long(f):
        # An edge drawn `LONG` times its island's scale: the face reaches
        # over its neighbours' texels, and the bake writes its own values
        # in a line across them.
        scale = math.sqrt(group_of[f]['density'])
        return any((loop[uv].uv - loop.link_loop_next[uv].uv).length
                   > LONG * scale * max(loop.edge.calc_length(), 1e-4) for loop in f.loops)
    long_faces = {f for f in skin if is_long(f)}
    print('athlete_uv: faces with an edge over', LONG, 'times their island\'s scale:',
          dict(sorted(Counter(region(f) for f in long_faces).items())))
    thin = {f for f in skin if is_thin(f)} | {f for f in long_faces if region(f) in DETAILED}
    relaid = len(thin)
    while thin:
        ready = {}
        for f in sorted(thin, key=lambda f: f.index):
            beside = [o for v in f.verts for o in v.link_faces
                      if o in group_of and o not in thin and group_of[o] is group_of[f]]
            if beside:
                centre = f.calc_center_median()
                ready[f] = min(beside, key=lambda o: ((o.calc_center_median() - centre).length, o.index))
            elif all(o in thin for o in group_of[f]['faces']):
                # An island of nothing else (a pocket's loose face).
                ready[f] = None
        if not ready:
            raise ValueError(f'{len(thin)} skin faces have no area in the atlas and no neighbour that has: '
                             + str([(f.index, region(f), len(group_of[f]['faces'])) for f in thin]))
        for f, anchor in ready.items():
            at = sum((loop[uv].uv for loop in f.loops), Vector((0, 0))) / len(f.loops)
            scale = math.sqrt(group_of[f]['density'])
            if anchor:
                shared = [loop[uv].uv.copy() for loop in anchor.loops if loop.vert in f.verts]
                continued = continue_face(anchor, uv)
                for loop in f.loops:
                    loop[uv].uv = continued(loop.vert.co)
                scale = math.sqrt(uv_area(anchor, uv) / anchor.calc_area())
                if f in long_faces:
                    # Where its neighbour holds the corners they share, not
                    # the middle of the reach it had.
                    at = sum(shared, Vector((0, 0))) / len(shared)
            if not anchor or is_thin(f) or is_long(f):
                # Alone, or edge-on to its neighbour: laid out flat, at the
                # neighbour's scale, about the place it had.
                own_plane(f, uv, at, scale, triangles[f])
        if any(is_thin(f) for f in ready):
            raise ValueError(f'{len(thin)} skin faces stay without an area in the atlas')
        thin -= set(ready)
    # The right limbs mirror the left ones, so only the head is counted.
    for f in head:
        points = [loop[uv].uv for loop in f.loops]
        flipped += sum(a.x * b.y - b.x * a.y for a, b in zip(points, points[1:] + points[:1])) < -1e-12
    density = defaultdict(lambda: [0.0, 0.0])
    low_uv, high_uv = [1.0, 1.0], [0.0, 0.0]
    for f in skin:
        regions = [region(f)]
        centre = f.calc_center_median()
        if regions[0] == 'head' and centre.y < FACE_FRONT and centre.z > FACE_FLOOR:
            regions.append('face')
        for name in regions:
            density[name][0] += f.calc_area()
            density[name][1] += uv_area(f, uv)
        for loop in f.loops:
            for k in (0, 1):
                low_uv[k] = min(low_uv[k], loop[uv].uv[k])
                high_uv[k] = max(high_uv[k], loop[uv].uv[k])
    if min(low_uv) < 0 or max(high_uv) > 1:
        raise ValueError(f'the atlas leaves the unit square: {low_uv} to {high_uv}')
    report = {name: math.sqrt(flat / area) * 1024 / 1000 for name, (area, flat) in density.items()}
    print('athlete_uv: texels per millimetre at 1024 px:',
          {k: round(v, 3) for k, v in sorted(report.items())})
    print('athlete_uv: cut faces repaired', repaired, 'mirror distance', mirrored, 'laid out again', relaid)
    print('athlete_uv: boxes', len(groups), 'faces turned over', flipped,
          'of', len(head), 'bounds', low_uv, high_uv)
    for name, floor in FLOOR.items():
        if report[name] < floor:
            raise ValueError(f'{name}: {report[name]:.3f} texels/mm is under {floor}')
    if flipped > FLIPPED:
        raise ValueError(f'{flipped} head faces are turned over in the atlas')
    # Qt Quick 3D builds a normal map's tangent from the UVs' derivatives: a
    # face with no area in UV has none, and draws as a spike of noise.
    thin = [f.index for f in skin if is_thin(f)]
    print('athlete_uv: faces with a triangle under', THIN, 'of its island\'s density:', len(thin))
    if thin:
        raise ValueError(f'{len(thin)} skin faces have no area in the atlas: {thin[:8]}')
    bmesh.update_edit_mesh(mesh)
    bpy.ops.object.mode_set(mode='OBJECT')
    after = ([v.co.copy() for v in mesh.vertices], [tuple(p.vertices) for p in mesh.polygons])
    if before != after:
        raise ValueError('the atlas changed the mesh')
    if save:
        bpy.ops.wm.save_mainfile()
        print('athlete_uv: saved', bpy.data.filepath)


if __name__ == '__main__':
    main()
