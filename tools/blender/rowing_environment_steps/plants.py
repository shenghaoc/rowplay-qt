# SPDX-License-Identifier: GPL-3.0-or-later
"""Steps 2 to 4: the trees, the shrub and the reeds.

A tree is a trunk and its limbs, which are tubes with bark, and cards that
each show one branch of the foliage image. A crown is a set of clumps: each
limb carries one or more. The cards of a clump stand on its surface and face
out, thus the crown is closed from each side and the sky shows between the
clumps.

The normals of the cards point out of the crown and up, thus the sky and
the sun light the crown as one volume and not as flat cards. The vertex
colours darken the inside and the base of the crown.
"""
import math
import random

import bpy
from mathutils import Vector

import foliage

PREFIX = "environment:row:"
UP = Vector((0, 0, 1))


def cell(name, half=None):
    """Returns the rectangle of a cell in texture coordinates, with a guard."""
    col, row = foliage.CELLS[name]
    u0, u1, v0, v1 = col / 4, (col + 1) / 4, (1 - row) / 2, (2 - row) / 2
    if half is not None: u0, u1 = u0 + half / 8, u0 + (half + 1) / 8
    g = 3 / foliage.SIDE
    return u0 + g, u1 - g, v0 + g / 3, v1 - g / 3


class Plant:
    def __init__(self, seed, centre, radius, shade=(0.42, 1.0)):
        self.rng = random.Random(seed); self.v, self.n, self.c, self.uv, self.f = [], [], [], [], []
        # The crown is an ellipsoid: it gives the normals and the shade.
        self.centre, self.radius, self.shade = Vector(centre), Vector(radius), shade
        self.clump_at = None

    def vertex(self, p, n, c, uv):
        self.v.append(tuple(p)); self.n.append(tuple(n)); self.c.append((*c, 1)); self.uv.append(uv); return len(self.v) - 1

    def tube(self, points, r0, r1, sides, half, colour=(1, 1, 1), flare=0.0, power=1.0, until=None):
        """A trunk or a limb. The strip of bark goes up and down in turn."""
        u0, u1, v0, v1 = cell("bark", half); rows = []; travel = 0
        side = Vector((1, 0, 0)) if abs((points[1] - points[0]).normalized().x) < 0.8 else Vector((0, 1, 0))
        for i, p in enumerate(points):
            t = i / (len(points) - 1); d = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
            x = (side - d * side.dot(d)).normalized(); y = d.cross(x); r = r1 + (r0 - r1) * (1 - t) ** power
            if i == 0: r *= 1 + flare
            if i: travel += (p - points[i - 1]).length / 2.4
            w = travel % 2; w = w if w <= 1 else 2 - w
            s = self.occlusion(p) if t > 0 else 0.6; row = []
            for k in range(sides + 1):
                a = 2 * math.pi * k / sides; out = x * math.cos(a) + y * math.sin(a); m = r * (1 + (flare * 0.5 * math.cos(3 * a) if i == 0 else 0))
                row.append(self.vertex(p + out * m, out, tuple(c * s for c in colour), (u0 + (u1 - u0) * k / sides, v0 + (v1 - v0) * w)))
            rows.append(row)
        for a, b in zip(rows, rows[1:]):
            for k in range(sides): self.f.append((a[k], a[k + 1], b[k + 1], b[k]))

    def depth(self, p):
        q = p - self.centre; return Vector((q.x / self.radius.x, q.y / self.radius.y, q.z / self.radius.z))

    def occlusion(self, p):
        q = self.depth(p); inside = min(q.length, 1.0) ** 1.6; low = min(max(0.5 + 0.5 * q.z, 0), 1)
        if self.clump_at is not None:
            c = (p - self.clump_at) / self.clump_size; low = 0.45 * low + 0.55 * min(max(0.55 + 0.6 * c.z, 0), 1)
        return self.shade[0] + (self.shade[1] - self.shade[0]) * inside * (0.5 + 0.5 * low)

    def normal(self, p, lift):
        q = p - self.centre; q = Vector((q.x / self.radius.x ** 2, q.y / self.radius.y ** 2, q.z / self.radius.z ** 2))
        q = q.normalized() if q.length > 1e-6 else UP
        if self.clump_at is not None:
            # A clump is round of its own, as well as a part of the crown.
            c = p - self.clump_at; q = q * 0.75 + (c.normalized() if c.length > 1e-6 else UP) * 0.8
        return (q + UP * lift).normalized()

    def card(self, name, path, width, across, lift=0.45, tint=(1, 1, 1), hang=False, front=None):
        """One branch: the strip of the card follows `path`, and `across` is the
        direction of its width. `hang` puts the top of the cell at the start."""
        u0, u1, v0, v1 = cell(name)
        if self.rng.random() < 0.5: u0, u1 = u1, u0
        lengths = [0.0]
        for a, b in zip(path, path[1:]): lengths.append(lengths[-1] + (b - a).length)
        rows, middle = [], path[len(path) // 2]
        for p, s in zip(path, lengths):
            t = s / lengths[-1]; v = v1 + (v0 - v1) * t if hang else v0 + (v1 - v0) * t
            n = self.normal(p.lerp(middle, 0.3), lift); row = []
            for side, u in ((-1, u0), (1, u1)):
                q = p + across * side * width / 2; o = self.occlusion(q)
                row.append(self.vertex(q, n, tuple(c * o for c in tint), (u, v)))
            rows.append(row)
        # The front of the card looks out of the crown, or to `front`. The
        # material turns the normal at the back of a card, thus the back is dark.
        face = across.cross(path[-1] - path[0]); flip = face.dot(front or self.normal(middle, 0.2)) < 0
        for a, b in zip(rows, rows[1:]):
            q = (a[0], a[1], b[1], b[0]); self.f.append(q[::-1] if flip else q)

    def spray(self, name, p, d, length, width, droop, tint, lift=0.45, roll=None):
        """A card that grows from `p` in the direction `d` and bends down by `droop`."""
        d = d.normalized(); path = [p, p + d * length * 0.5]
        path.append(path[1] + (d - UP * droop).normalized() * length * 0.5)
        out = self.normal(p + d * length * 0.5, 0.3); across = d.cross(out)
        across = across.normalized() if across.length > 0.1 else d.cross(Vector((0.3, 1, 0.2))).normalized()
        a = self.rng.uniform(-0.7, 0.7) if roll is None else roll
        across = (across * math.cos(a) + d.cross(across) * math.sin(a)).normalized()
        self.card(name, path, width, across, lift, tint)

    def clump(self, name, at, size, count, length, width, tint, rise=0.8, out=0.5, droop=0.3, flat=1.0, floor=-0.55, lift=0.4, hue=(1, 1, 1), edge=None):
        """Cards on the surface of a ball of radius `size` at `at`. A card grows
        up the ball (`rise`) and away from it (`out`). With `edge`, a card that
        would reach out of the crown (its ellipsoid times `edge`), and further
        out than its base, is shortened. Thus no single card stands out of the
        outline."""
        self.clump_at, self.clump_size, r = Vector(at), size, self.rng; start = r.uniform(0, 360)
        for i in range(count):
            z = 1 - (1 - floor) * (i + 0.5) / count; e = math.degrees(math.asin(max(min(z, 1), -1))); a = start + i * 137.5 + r.uniform(-18, 18)
            d = polar(a, e); up = UP - d * d.z
            up = up.normalized() if up.length > 0.15 else polar(r.uniform(0, 360), 0)
            swing = r.uniform(-0.6, 0.6); up = (up * math.cos(swing) + d.cross(up) * math.sin(swing)).normalized()
            g = (up * rise + d * out).normalized(); long = length * r.uniform(0.85, 1.15)
            q = self.clump_at + Vector((d.x, d.y, d.z * flat)) * size * r.uniform(0.6, 0.8) - g * long * 0.45
            across = g.cross(d).normalized(); w = width * r.uniform(0.9, 1.1)
            tip = (g - UP * droop + d * 0.15).normalized()
            for _ in range(8 if edge else 1):
                path = [q, q + g * long * 0.5]; path.append(path[1] + tip * long * 0.5)
                if not edge or self.depth(path[-1]).length <= max(edge, self.depth(q).length): break
                long *= 0.85
            self.card(name, path, w, across, lift, tones(r, tint, hue))
        self.clump_at = None

    def build(self, name):
        mesh = bpy.data.meshes.new(PREFIX + name); mesh.from_pydata(self.v, [], self.f)
        uv = mesh.uv_layers.new(name="UVMap")
        for loop in mesh.loops: uv.data[loop.index].uv = self.uv[loop.vertex_index]
        col = mesh.color_attributes.new("Col", "FLOAT_COLOR", "POINT"); col.data.foreach_set("color", [x for c in self.c for x in c])
        mesh.shade_smooth(); mesh.normals_split_custom_set_from_vertices(self.n)
        return bpy.data.objects.new(PREFIX + name, mesh)


def polar(a, e, r=1.0):
    """A direction from the azimuth and the elevation in degrees."""
    a, e = math.radians(a), math.radians(e); return Vector((math.cos(a) * math.cos(e), math.sin(a) * math.cos(e), math.sin(e))) * r


def limb(start, azimuth, elevation, length, turn, steps=4, sway=0):
    """The points of a limb. `turn` is the change of elevation over its length."""
    points = [Vector(start)]
    for i in range(steps):
        t = (i + 0.5) / steps; points.append(points[-1] + polar(azimuth + sway * t, elevation + turn * t, length / steps))
    return points


def along(points, t):
    f = min(max(t, 0) * (len(points) - 1), len(points) - 1.0001); i = int(f)
    return points[i].lerp(points[i + 1], f - i), (points[i + 1] - points[i]).normalized()


def tones(r, light, hue=(1, 1, 1), warm=0.08):
    k = r.uniform(*light); w = r.uniform(-warm, warm); return (k * (1 + w) * hue[0], k * hue[1], k * (1 - w) * hue[2])


def reach(p, start, end, r0, half=0, colour=(1, 1, 1), arch=0.25, steps=3, sides=5):
    """A limb from the trunk to a clump. It starts steep and arches over."""
    start, end = Vector(start), Vector(end); flat = Vector((end.x - start.x, end.y - start.y, 0)).length
    points = [start.lerp(end, i / steps) + UP * arch * flat * math.sin(math.pi * i / steps) for i in range(steps + 1)]
    p.tube(points, r0, r0 * 0.25, sides, half, colour)


def willow():
    """White willow at the water: a short trunk that divides low, a broad domed
    crown, and curtains of hanging shoots at its edge. 11 m high, 11 m wide."""
    p = Plant(31, (0, 0, 5.4), (5.2, 5.2, 5.4), (0.36, 1.0)); r = p.rng
    trunk = [Vector(q) for q in ((0, 0, -0.4), (0.04, 0.02, 0.5), (0.16, 0.06, 1.4), (0.22, -0.02, 2.2))]
    p.tube(trunk, 0.44, 0.34, 8, 0, flare=0.45); fork = trunk[-1]; leaf, hue = (1.0, 1.3), (1.06, 1.14, 0.78)
    rim = [(3.2, 5.0, 5.6, 1.7), (2.9, 62, 5.1, 1.55), (3.3, 118, 5.8, 1.75), (3.0, 178, 5.2, 1.6), (3.3, 236, 5.6, 1.7), (3.0, 300, 5.3, 1.65)]
    for i, (d, a, z, size) in enumerate(rim):
        at = polar(a, 0, d) + UP * z; reach(p, fork - UP * 0.3, at, 0.17)
        p.clump("shrub", at, size, 15, 2.1, 1.8, leaf, rise=0.75, out=0.35, droop=0.7, flat=0.9, floor=-0.35, hue=hue)
        for j in range(7):
            side = -66 + 132 * j / 6 + r.uniform(-7, 7); out = polar(a + side, 0)
            q = at + out * size * r.uniform(0.45, 0.95) + UP * r.uniform(-0.9, 0.5); drop = min(q.z - r.uniform(0.5, 2.0), r.uniform(3.0, 4.6))
            path = [q, q + out * 0.35 - UP * drop * 0.12, q + out * 0.6 - UP * drop * 0.5, q + out * 0.62 - UP * drop]
            turned = r.uniform(-0.5, 0.5); across = (Vector((-out.y, out.x, 0)) * math.cos(turned) + out * math.sin(turned)).normalized()
            p.card(r.choice(("willow-a", "willow-b")), path, r.uniform(1.4, 1.9), across, 0.5, tones(r, (0.85, 1.12)), hang=True)
    for d, a, z, size in ((1.7, 30, 7.2, 2.1), (1.8, 150, 7.0, 2.1), (1.7, 268, 7.3, 2.1), (0.3, 80, 8.7, 1.9)):
        at = polar(a, 0, d) + UP * z; reach(p, fork, at, 0.16, arch=0.1)
        p.clump("shrub", at, size, 20, 2.1, 1.85, leaf, rise=0.9, out=0.25, droop=0.45, floor=-0.5, hue=hue)
        for j in range(5 if d > 1 else 0):
            out = polar(a - 70 + 35 * j + r.uniform(-8, 8), 0); q = at + out * size * 0.8 + UP * r.uniform(-0.6, 0.4); drop = r.uniform(2.2, 3.2)
            p.card("willow-b", [q, q + out * 0.35 - UP * drop * 0.12, q + out * 0.6 - UP * drop * 0.5, q + out * 0.62 - UP * drop], 1.6, Vector((-out.y, out.x, 0)), 0.5, tones(r, (0.85, 1.12)), hang=True)
    return p.build("tree-willow")


def alder():
    """Common alder: one straight trunk, level branches, a dense dark crown,
    egg-shaped with a round top. 12 m high, 7.5 m wide."""
    p = Plant(32, (0, 0, 6.8), (3.2, 3.2, 6.0), (0.34, 1.0)); r = p.rng
    trunk = [Vector(q) for q in ((0, 0, -0.4), (0.02, 0, 1.0), (-0.06, 0.05, 4.0), (0.08, 0.04, 7.5), (0.02, -0.05, 10.6))]
    p.tube(trunk, 0.24, 0.04, 7, 0, flare=0.35)
    # (height, azimuth, distance from the trunk, size of the clump)
    # The crown is widest below its middle and has a round top.
    for h, a, d, size in ((2.9, 20, 1.5, 1.2), (3.5, 138, 2.0, 1.45), (3.0, 262, 1.8, 1.3), (4.9, 70, 2.3, 1.55), (5.5, 188, 2.2, 1.6), (4.8, 310, 2.4, 1.5),
                          (7.0, 10, 1.9, 1.6), (7.6, 130, 2.0, 1.5), (6.9, 245, 2.0, 1.65), (9.0, 75, 1.3, 1.5), (9.5, 200, 1.2, 1.45), (8.8, 318, 1.5, 1.5)):
        at = polar(a, 0, d) + UP * h; base, _ = along(trunk, (h - 0.3) / 11.0); reach(p, base, at, 0.06, arch=0.05, steps=2, sides=4)
        p.clump("alder", at, size, 13, 1.95, 1.45, (0.82, 1.12), rise=0.6, out=0.65, droop=0.35, edge=1.0)
    p.clump("alder", (0.15, 0, 10.6), 1.45, 13, 1.9, 1.45, (0.95, 1.15), rise=0.6, out=0.6, droop=0.3, floor=-0.5, edge=1.0)
    return p.build("tree-alder")


def birch():
    """Silver birch: a thin white trunk, rising branches with tips that hang, an
    open light crown. 14 m high, 5.5 m wide."""
    p = Plant(33, (0, 0, 8.4), (2.8, 2.8, 5.9), (0.50, 1.0)); r = p.rng
    trunk = [Vector(q) for q in ((0, 0, -0.4), (0.05, 0.02, 1.2), (0.16, -0.04, 4.2), (0.02, 0.10, 7.8), (0.14, 0.02, 12.0))]
    p.tube(trunk, 0.17, 0.02, 7, 1, flare=0.3)
    for h, a, d, size in ((4.3, 10, 1.6, 1.05), (5.3, 128, 1.75, 1.2), (4.7, 248, 1.65, 1.1), (6.6, 62, 1.7, 1.25), (7.3, 190, 1.7, 1.25), (6.2, 312, 1.65, 1.2),
                          (8.6, 118, 1.35, 1.2), (9.3, 245, 1.3, 1.15), (8.2, 2, 1.45, 1.2), (10.6, 50, 0.85, 1.1), (11.0, 178, 0.75, 1.05), (10.1, 300, 0.95, 1.1)):
        at = polar(a, 0, d) + UP * h; base, _ = along(trunk, (h - 1.0) / 12.4); reach(p, base, at, 0.045, 1, (0.6, 0.55, 0.52), 0.15, 2, 4)
        p.clump("birch", at, size, 13, 2.1, 1.45, (0.95, 1.28), rise=0.4, out=0.6, droop=1.3, floor=-0.6)
    p.clump("birch", (0.12, 0, 12.4), 0.95, 11, 1.8, 1.2, (1.0, 1.25), rise=1.0, out=0.35, droop=0.3, floor=-0.8)
    return p.build("tree-birch")


def poplar():
    """Lombardy poplar: a column of steep branches from the ground up. 18.5 m
    high, 3.6 m wide."""
    p = Plant(34, (0, 0, 9.4), (1.8, 1.8, 9.2), (0.34, 1.0)); r = p.rng
    trunk = [Vector(q) for q in ((0, 0, -0.4), (0, 0.02, 1.2), (0.06, 0, 6), (-0.04, 0.04, 11), (0.02, 0, 16.4))]
    p.tube(trunk, 0.33, 0.03, 7, 0, flare=0.4)
    for i in range(34):
        s = i / 33; h = 0.9 + 14.6 * s; a = i * 137.5 + r.uniform(-15, 15); width = math.sin(math.pi * (0.2 + 0.7 * s)) ** 0.7
        for way in (0, 90, 180, 270):
            d = polar(a + way + r.uniform(-14, 14), 0); g = (UP + d * 0.16).normalized(); q = Vector((0, 0, h + r.uniform(-0.5, 0.5))) + d * (0.2 + 0.85 * width * r.uniform(0.7, 1.05))
            long = r.uniform(2.3, 3.0) * (1 - 0.15 * s); turned = r.uniform(-0.5, 0.5); across = Vector((-d.y, d.x, 0)) * math.cos(turned) + d * math.sin(turned)
            p.card("poplar", [q, q + g * long * 0.5, q + (g * 2 - d * 0.12) * long * 0.5], r.uniform(1.35, 1.7), across, 0.3, tones(r, (0.8, 1.18)))
    for a in (0, 90): p.spray("poplar", Vector((0, 0, 15.7)), polar(a, 88), 2.8, 1.3, 0, tones(r, (1.0, 1.15)), 0.3, roll=a / 57.3)
    return p.build("tree-poplar")


def shrub():
    """A grey willow shrub: many stems from the ground, wider than high. 2.7 m
    high, 4 m wide."""
    p = Plant(35, (0, 0, 0.8), (2.0, 2.0, 1.9), (0.34, 1.0)); r = p.rng
    for x, y, z, size in ((-0.75, 0.1, 0.75, 1.0), (0.65, 0.45, 0.9, 1.1), (0.3, -0.7, 0.7, 0.95), (-0.1, 0.1, 1.35, 1.0)):
        p.clump("shrub", (x, y, z), size, 14, 1.7, 1.15, (0.85, 1.15), rise=0.9, out=0.45, droop=0.15, floor=-0.35, lift=0.5)
    return p.build("shrub")


def reeds():
    """A stand of common reed, 2.6 m long and 1.5 m deep. The key `wind` bends
    it to +X. The front is -Y: the planting turns it to the lake.

    The cards are narrow, stand at all angles and are never in a row. Thus
    each one enters the water at its own place, and the edge of the bed is a
    group of stems and not a step. The stand is high at the back and low at
    the water. A card has two sides with one normal that points up, because
    Qt makes the back of a face dark."""
    p = Plant(36, (0, 0, 0.6), (1.5, 1.0, 1.9), (0.5, 1.05)); r = p.rng; spots = []
    while len(spots) < 22:
        x, y = r.uniform(-1.3, 1.3), r.uniform(-0.75, 0.75)
        if (x / 1.35) ** 2 + (y / 0.8) ** 2 < 1 and all((x - a) ** 2 + (y - b) ** 2 > 0.28 ** 2 for a, b in spots): spots.append((x, y))
    u0, u1, _, _ = cell("reeds")
    for x, y in spots:
        back = (y + 0.75) / 1.5; h = (1.35 + 0.95 * back) * r.uniform(0.82, 1.1) * (1 - 0.1 * abs(x)); a = r.uniform(0, math.pi)
        across = Vector((math.cos(a), math.sin(a), 0)); lean = Vector((x * 0.14 + r.uniform(-0.12, 0.12), y * 0.16 + r.uniform(-0.12, 0.12), 0)); b = Vector((x, y, -0.35))
        first = len(p.f); p.card("reeds", [b, b + lean * 0.5 + UP * h * 0.55, b + lean * 1.5 + UP * h], r.uniform(0.62, 0.85), across, 2.2, tones(r, (0.85, 1.2)))
        # One half of the image for each card: seven stems and not fourteen.
        for k in range(len(p.uv) - 6, len(p.uv)):
            u, v = p.uv[k]; half = (u0 + u1) / 2; p.uv[k] = (u0 + (u - u0) * 0.5 if x > y else half + (u - u0) * 0.5, v)
        # The back has its own vertices: a glTF export drops a face that uses
        # the vertices of a different face.
        for rows in (p.v, p.n, p.c, p.uv): rows += rows[-6:]
        p.f += [tuple(i + 6 for i in q[::-1]) for q in p.f[first:]]
    obj = p.build("reeds"); obj.shape_key_add(name="Basis"); key = obj.shape_key_add(name="wind")
    for v in key.data:
        t = max(v.co.z + 0.2, 0) / 2.3; v.co.x += 0.42 * t * t; v.co.z -= 0.06 * t * t
    key.value = 0
    return obj


ALL = {"tree-willow": willow, "tree-alder": alder, "tree-birch": birch, "tree-poplar": poplar, "shrub": shrub, "reeds": reeds}
