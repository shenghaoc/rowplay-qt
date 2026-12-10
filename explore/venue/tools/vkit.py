# SPDX-License-Identifier: GPL-3.0-or-later
"""Helpers for the venue exploration's upgrade scripts (run inside Blender).

Deterministic throughout: no random state but seeded `random.Random`, and
ambient occlusion from a fixed Fibonacci set of ray directions, so the same
inputs give the same colours.
"""

import math

import bmesh
import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

GOLDEN = math.pi * (3.0 - math.sqrt(5.0))
ENV_PREFIX = "environment:row:"
DRESS_PREFIX = "dressing:row:"


def hemisphere(count):
    """Cosine-weighted unit directions about +Z, on a Fibonacci spiral."""
    out = []
    for i in range(count):
        u = (i + 0.5) / count
        r = math.sqrt(u)
        phi = i * GOLDEN
        out.append(Vector((r * math.cos(phi), r * math.sin(phi), math.sqrt(max(0.0, 1.0 - u)))))
    return out


def basis(n):
    n = n.normalized()
    a = Vector((1.0, 0.0, 0.0)) if abs(n.x) < 0.9 else Vector((0.0, 1.0, 0.0))
    t = n.cross(a).normalized()
    return t, n.cross(t), n


def occlusion(point, normal, dirs, distance, occluders=(), planes=(), bias=0.03):
    """Visible share of the hemisphere about `normal` (cosine weighted).

    `occluders` are (BVHTree, weight) pairs and `planes` (height, weight)
    pairs for horizontal planes z = height met from above: a ray that meets
    one within `distance` counts the least weight it met (0 for a solid that
    blocks the sky, more for ground or water that bounces some light back);
    one that meets nothing counts 1."""
    t, b, n = basis(normal)
    origin = point + n * bias
    total = 0.0
    for d in dirs:
        w = t * d.x + b * d.y + n * d.z
        weight = 1.0
        for bvh, solid_weight in occluders:
            if solid_weight < weight and bvh is not None and bvh.ray_cast(origin, w, distance)[0] is not None:
                weight = solid_weight
        if w.z < -1e-6:
            for plane, plane_weight in planes:
                s = (plane - origin.z) / w.z
                if 0.0 < s < distance:
                    weight = min(weight, plane_weight)
        total += weight
    return total / len(dirs)


def colours(mesh, name="Col"):
    attr = mesh.color_attributes[name]
    flat = [0.0] * (len(attr.data) * 4)
    attr.data.foreach_get("color", flat)
    return [list(flat[i:i + 4]) for i in range(0, len(flat), 4)]


def set_colours(mesh, values, name="Col"):
    attr = mesh.color_attributes[name]
    flat = [c for v in values for c in v]
    attr.data.foreach_set("color", flat)


def world_triangles(objects, depsgraph=None):
    """(vertices, triangles) of the objects' evaluated meshes in world space."""
    depsgraph = depsgraph or bpy.context.evaluated_depsgraph_get()
    verts, tris = [], []
    for obj in objects:
        ev = obj.evaluated_get(depsgraph)
        mesh = ev.to_mesh()
        mesh.calc_loop_triangles()
        m = obj.matrix_world
        base = len(verts)
        verts.extend(m @ v.co for v in mesh.vertices)
        tris.extend(tuple(base + i for i in t.vertices) for t in mesh.loop_triangles)
        ev.to_mesh_clear()
    return verts, tris


def bvh_of(objects):
    verts, tris = world_triangles(objects)
    return BVHTree.FromPolygons(verts, tris, all_triangles=True) if tris else None


def mesh_bvh(mesh, matrix=None):
    mesh.calc_loop_triangles()
    m = matrix or Matrix.Identity(4)
    verts = [m @ v.co for v in mesh.vertices]
    tris = [tuple(t.vertices) for t in mesh.loop_triangles]
    return BVHTree.FromPolygons(verts, tris, all_triangles=True)


def append_objects(blend, names):
    """Append the named objects from another .blend; returns them (unlinked
    from any scene collection, so they render nowhere and export nowhere)."""
    with bpy.data.libraries.load(str(blend), link=False) as (src, dst):
        dst.objects = [n for n in src.objects if n in names]
    return [o for o in dst.objects if o is not None]


def lerp(a, b, t):
    return a + (b - a) * t


def smoothstep(e0, e1, x):
    t = max(0.0, min(1.0, (x - e0) / (e1 - e0)))
    return t * t * (3.0 - 2.0 * t)


class Frame:
    """A plan frame: origin, yaw (radians, of local +X about world +Z) and a
    base height. Local +Y is the building's front when it faces the water."""

    def __init__(self, x, y, z, yaw):
        self.matrix = Matrix.Translation((x, y, z)) @ Matrix.Rotation(yaw, 4, "Z")

    def __matmul__(self, p):
        return self.matrix @ Vector(p)


class Builder:
    """Accumulates boxes and other solids into one bmesh, per material slot,
    with a point colour per solid (each solid has its own vertices, so a
    point colour is that solid's colour)."""

    def __init__(self, slots, alias=None):
        self.bm = bmesh.new()
        self.col = self.bm.verts.layers.float_color.new("Col")
        self.slots = list(slots)
        # A structure without a class a helper asks for draws it in another
        # (the hide has no glass or metal: its slot is paint, its frames timber).
        self.alias = dict(alias or {})

    def _slot(self, name):
        return self.slots.index(self.alias.get(name, name))

    def solid(self, points, faces, slot, colour, frame=None, smooth=False):
        m = frame.matrix if frame is not None else Matrix.Identity(4)
        verts = [self.bm.verts.new(m @ Vector(p)) for p in points]
        for v in verts:
            v[self.col] = (*colour[:3], 1.0)
        out = []
        for f in faces:
            face = self.bm.faces.new([verts[i] for i in f])
            face.material_index = self._slot(slot)
            face.smooth = smooth
            out.append(face)
        return verts, out

    def box(self, lo, hi, slot, colour, frame=None, skip=()):
        """Axis-aligned in the frame; `skip` names faces to leave out
        ('-x', '+x', '-y', '+y', '-z', '+z')."""
        (x0, y0, z0), (x1, y1, z1) = lo, hi
        pts = [(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0),
               (x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]
        faces = {"-z": (0, 3, 2, 1), "+z": (4, 5, 6, 7), "-y": (0, 1, 5, 4),
                 "+x": (1, 2, 6, 5), "+y": (2, 3, 7, 6), "-x": (3, 0, 4, 7)}
        return self.solid(pts, [f for k, f in faces.items() if k not in skip], slot, colour, frame)

    def prism(self, profile, y0, y1, slot, colour, frame=None, caps=True):
        """A profile in the frame's XZ plane, extruded from y0 to y1.
        `profile` runs counter-clockwise seen from -Y."""
        n = len(profile)
        pts = [(x, y0, z) for x, z in profile] + [(x, y1, z) for x, z in profile]
        faces = [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
        if caps:
            faces.append(tuple(range(n))[::-1])
            faces.append(tuple(range(n, 2 * n)))
        # Winding: with the profile counter-clockwise seen from -Y, the side
        # faces above point outward.
        return self.solid(pts, faces, slot, colour, frame)

    def to_mesh(self, mesh):
        # Every solid is wound outward as built; recalculating would guess
        # at the lone quads (glass, doors), and Qt culls back faces.
        self.bm.to_mesh(mesh)
        self.bm.free()


def replace_geometry(obj, builder, slots):
    """Write a builder's geometry into an object's mesh, in place (instances
    sharing the mesh follow), with exactly `slots` as its material slots."""
    mesh = obj.data
    for attr in [a for a in mesh.attributes if a.name not in ("position",)]:
        if not attr.is_internal and not attr.is_required:
            try:
                mesh.attributes.remove(attr)
            except RuntimeError:
                pass
    # The materials first: to_mesh clamps each face's index to the mesh's
    # material count, and would write every face into slot 0.
    mats = [bpy.data.materials[s] for s in slots]
    mesh.materials.clear()
    for m in mats:
        mesh.materials.append(m)
    builder.to_mesh(mesh)
    mesh.update()
