# SPDX-License-Identifier: GPL-3.0-or-later
"""The modelling tools of the rowing venue.

A `Part` collects polygons in the frame of its structure: x along the shore
(to the right of a viewer on the water), y away from the water, z up, in
metres. Each polygon has a material class, a colour and texture coordinates
in metres, with v along the boards. `place` puts the structure at its place
on the course and gives each corner its occlusion and its weathering."""
import math, random
import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
import rowing_course

PREFIX = "dressing:row:"
CLASSES = ("paint", "metal", "deck", "cladding", "concrete", "roof", "window", "float", "ground")


def lin(h, k=1.0):
    h = h.lstrip("#")
    c = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return tuple(min(1.0, k * (x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4)) for x in c)


# The boards of the plank maps, in metres of texture space: the pitch and the
# centre of the first board across the grain (u). `stage.MAPS` gives the
# tiles. A solid member takes the face of one board, thus it shows no joint.
# Japanese Cedar Planks: 14 boards on 512 px, the first gap at 1 px.
# Weathered Planks: 9 boards on 512 px, the first gap at 31 px.
BOARDS = {"cladding": (1.13 / 14, 1.13 * (1 + 18.3) / 512),
          "deck": (1.3 * 57.1 / 512, 1.3 * (31 + 28.6) / 512)}
SOLID = 0.3     # a member of timber no wider than this is solid, not boards


def one_board(rng, cls, us):
    """Maps the across-grain coordinates `us` of a solid member into one board."""
    pitch, first = BOARDS[cls]
    centre = first + pitch * rng.randrange(8)
    lo, hi = min(us), max(us)
    span = max(hi - lo, 1e-6)
    return [centre + (u - lo - span / 2) / span * 0.6 * pitch for u in us]


class Part:
    def __init__(self, seed=1):
        self.v, self.f, self.rng = [], [], random.Random(seed)

    # A face: corners, class, colour, uv for each corner, smooth, weather.
    def face(self, pts, cls, col, uv=None, smooth=False, grain=None, out=None):
        pts = [Vector(p) for p in pts]
        n = Vector((0, 0, 0))
        for a, b in zip(pts, pts[1:] + pts[:1]):
            n += Vector(((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y)))
        if n.length < 1e-10:
            return
        n.normalize()
        if out is not None and n.dot(Vector(out)) < 0:
            pts.reverse(); n = -n
            if uv: uv = list(reversed(uv))
        if uv is None:
            uv = self.planar(pts, n, grain)
        i = len(self.v)
        self.v += pts
        self.f.append((tuple(range(i, i + len(pts))), cls, lin(col) if isinstance(col, str) else col, uv, smooth))

    @staticmethod
    def planar(pts, n, grain=None):
        """v is along `grain`, or up the surface, or along y on a floor."""
        g = Vector(grain) if grain is not None else (Vector((0, 0, 1)) if abs(n.z) < 0.97 else Vector((0, 1, 0)))
        g = g - n * g.dot(n)
        if g.length < 1e-4:
            g = n.orthogonal()
        g.normalize(); s = g.cross(n)
        return [(p.dot(s), p.dot(g)) for p in pts]

    def jitter(self, col, k=0.05):
        c = lin(col) if isinstance(col, str) else col
        j = 1 + self.rng.uniform(-k, k)
        return tuple(min(1.0, x * j) for x in c)

    def box(self, x0, x1, y0, y1, z0, z1, cls, col, skip="", grain=None, shift=None):
        """skip: the sides to omit, from l r f b d u (left right front back down up)."""
        if grain is None:
            d = (x1 - x0, y1 - y0, z1 - z0); grain = [(1, 0, 0), (0, 1, 0), (0, 0, 1)][d.index(max(d))]
        q = lambda *p: p
        sides = {"l": ([q(x0, y0, z0), q(x0, y0, z1), q(x0, y1, z1), q(x0, y1, z0)], (-1, 0, 0)),
                 "r": ([q(x1, y0, z0), q(x1, y1, z0), q(x1, y1, z1), q(x1, y0, z1)], (1, 0, 0)),
                 "f": ([q(x0, y0, z0), q(x1, y0, z0), q(x1, y0, z1), q(x0, y0, z1)], (0, -1, 0)),
                 "b": ([q(x0, y1, z0), q(x0, y1, z1), q(x1, y1, z1), q(x1, y1, z0)], (0, 1, 0)),
                 "d": ([q(x0, y0, z0), q(x0, y1, z0), q(x1, y1, z0), q(x1, y0, z0)], (0, 0, -1)),
                 "u": ([q(x0, y0, z1), q(x1, y0, z1), q(x1, y1, z1), q(x0, y1, z1)], (0, 0, 1))}
        off = shift if shift is not None else (self.rng.uniform(0, 3), self.rng.uniform(0, 3))
        across = sorted(d for d, g in zip((x1 - x0, y1 - y0, z1 - z0), (0, 1, 2)) if Vector(grain)[g] == 0)
        solid = cls in BOARDS and across[-1] <= SOLID
        board = random.Random(self.rng.random()) if solid else None
        for k, (pts, n) in sides.items():
            if k in skip: continue
            uv = self.planar([Vector(p) for p in pts], Vector(n), grain)
            if solid and abs(Vector(n).dot(Vector(grain))) < 0.5:
                state = board.getstate()
                uv = list(zip(one_board(board, cls, [u for u, _ in uv]), [v for _, v in uv]))
                board.setstate(state)
                self.face(pts, cls, col, [(u, v + off[1]) for u, v in uv], out=n)
            else:
                self.face(pts, cls, col, [(u + off[0], v + off[1]) for u, v in uv], out=n)

    def beam(self, a, b, w, h, cls, col, up=(0, 0, 1), ends=True):
        """A straight bar of section w × h between two points."""
        a, b = Vector(a), Vector(b); t = (b - a).normalized(); s = t.cross(Vector(up))
        if s.length < 1e-4: s = t.cross(Vector((1, 0, 0)))
        s.normalize(); u = s.cross(t)
        c = [(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)]
        A = [a + s * i + u * j for i, j in c]; B = [b + s * i + u * j for i, j in c]; m = (a + b) / 2
        o = self.rng.uniform(0, 3)
        solid = cls in BOARDS and max(w, h) <= SOLID
        board = random.Random(self.rng.random()) if solid else None
        for i in range(4):
            k = (i + 1) % 4; p = [A[i], A[k], B[k], B[i]]; out = sum(p, Vector()) / 4 - m
            L = (b - a).length; W = (A[k] - A[i]).length
            u0, u1 = (o, o + W)
            if solid:
                state = board.getstate(); u0, u1 = one_board(board, cls, [0.0, W]); board.setstate(state)
            self.face(p, cls, col, [(u0, o), (u1, o), (u1, o + L), (u0, o + L)], out=out)
        if ends:
            self.face(A, cls, col, out=-t); self.face(B, cls, col, out=t)

    def tube(self, path, r, n, cls, col, caps=True):
        P = [Vector(p) for p in path]; rows = []; ref = None
        for i, p in enumerate(P):
            t = (P[min(i + 1, len(P) - 1)] - P[max(i - 1, 0)]).normalized()
            ref = t.orthogonal() if ref is None else ref - t * ref.dot(t)
            ref.normalize(); s = t.cross(ref); rr = r[i] if isinstance(r, (list, tuple)) else r
            rows.append([p + (ref * math.cos(2 * math.pi * k / n) + s * math.sin(2 * math.pi * k / n)) * rr for k in range(n)])
        run = 0.0
        for a, b, p, q in zip(rows, rows[1:], P, P[1:]):
            L = (q - p).length; rr = (a[0] - p).length
            for k in range(n):
                j = (k + 1) % n; w = 2 * math.pi * rr / n
                f = [a[k], a[j], b[j], b[k]]
                self.face(f, cls, col, [(k * w, run), (k * w + w, run), (k * w + w, run + L), (k * w, run + L)],
                          smooth=True, out=sum(f, Vector()) / 4 - (p + q) / 2)
            run += L
        if caps:
            self.face(rows[0], cls, col, out=P[0] - P[1]); self.face(rows[-1], cls, col, out=P[-1] - P[-2])

    def wall(self, o, u, v, W, H, holes, cls, col, n, reveal=0.14, reveal_cls=None, reveal_col=None, cut=(), top=None, lap=0.0):
        """A wall plane from corner `o` along `u` (W) and `v` (H), with
        rectangular holes (x0, x1, z0, z1) and their reveals. `cut` gives
        more horizontal cuts for the occlusion. `top(x)` trims the top edge
        of a gable. `lap` is the height of a weatherboard: each board leans
        out to its lower edge and covers the one below it."""
        o, u, v, n = Vector(o), Vector(u), Vector(v), Vector(n)
        if lap: cut = [*cut, *[lap * k for k in range(1, int(H / lap) + 1)]]
        xs = sorted({0.0, W, *(h[0] for h in holes), *(h[1] for h in holes)})
        zs = sorted({0.0, H, *(h[2] for h in holes), *(h[3] for h in holes), *[c for c in cut if 0 < c < H]})
        # long cells get cuts, thus the occlusion has places to change
        xs2 = []
        for a, b in zip(xs, xs[1:]):
            k = max(1, round((b - a) / 2.2)); xs2 += [a + (b - a) * i / k for i in range(k)]
        xs2.append(xs[-1])
        for x0, x1 in zip(xs2, xs2[1:]):
            for z0, z1 in zip(zs, zs[1:]):
                cx, cz = (x0 + x1) / 2, (z0 + z1) / 2
                if any(h[0] < cx < h[1] and h[2] < cz < h[3] for h in holes): continue
                c = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
                if top:
                    c = [(x, min(z, top(x))) for x, z in c]
                    if c[2][1] - z0 < 1e-4 and c[3][1] - z0 < 1e-4: continue
                k = self.jitter(col, 0.03) if lap else col
                lean = lambda b: n * (0.022 * (1 - min(1.0, (b % lap if b < z1 - 1e-6 else lap) / lap)) if lap else 0.0)
                self.face([o + u * a + v * b + lean(b) for a, b in c], cls, k, [(a, b) for a, b in c], out=n)
                if lap and lean(z0).length > 0.02:
                    self.face([o + u * c[0][0] + v * z0, o + u * c[1][0] + v * z0, o + u * c[1][0] + v * z0 + n * 0.022, o + u * c[0][0] + v * z0 + n * 0.022], cls, k, out=-v)
        rc, rk = reveal_cls or cls, reveal_col or col
        for x0, x1, z0, z1 in holes:
            q = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]; m = o + u * (x0 + x1) / 2 + v * (z0 + z1) / 2
            for a, b in zip(q, q[1:] + q[:1]):
                p0, p1 = o + u * a[0] + v * a[1], o + u * b[0] + v * b[1]
                f = [p0, p1, p1 - n * reveal, p0 - n * reveal]
                self.face(f, rc, rk, out=m - (p0 + p1) / 2)

    def window(self, o, u, v, n, x0, x1, z0, z1, depth, mull=(), trans=(), frame="#2b2f33", w=0.055, room=0):
        """The frame, the mullions and one pane behind the wall plane. The
        texture coordinates of the pane are metres of the wall, thus the
        window shader draws rooms that continue from pane to pane."""
        o, u, v, n = Vector(o), Vector(u), Vector(v), Vector(n)
        back = o - n * depth
        P = lambda a, b, d=0.0: back + u * a + v * b + n * d
        self.face([P(x0, z0), P(x1, z0), P(x1, z1), P(x0, z1)], "window", "#ffffff",
                  [(x0 + 17 * room, z0), (x1 + 17 * room, z0), (x1 + 17 * room, z1), (x0 + 17 * room, z1)], out=n)
        def bar(a0, a1, b0, b1, d=0.05):
            q = [(a0, b0), (a1, b0), (a1, b1), (a0, b1)]
            self.face([P(a, b, d) for a, b in q], "paint", frame, out=n)
            for (a, b), (c, e) in zip(q, q[1:] + q[:1]):
                f = [P(a, b, d), P(c, e, d), P(c, e), P(a, b)]
                self.face(f, "paint", frame, out=sum(f, Vector()) / 4 - P((a0 + a1) / 2, (b0 + b1) / 2, d / 2))
        bar(x0, x1, z0, z0 + w); bar(x0, x1, z1 - w, z1); bar(x0, x0 + w, z0 + w, z1 - w); bar(x1 - w, x1, z0 + w, z1 - w)
        for m in mull: bar(m - w / 2, m + w / 2, z0 + w, z1 - w)
        for t in trans: bar(x0 + w, x1 - w, t - w / 2, t + w / 2)

    def extrude(self, outline, y0, y1, cls, col, caps=True, smooth=False, grain=(0, 1, 0)):
        """An outline in (x, z) along y."""
        c = Vector((sum(p[0] for p in outline) / len(outline), 0, sum(p[1] for p in outline) / len(outline)))
        for a, b in zip(outline, outline[1:] + outline[:1]):
            f = [(a[0], y0, a[1]), (b[0], y0, b[1]), (b[0], y1, b[1]), (a[0], y1, a[1])]
            d = Vector((b[1] - a[1], 0, -(b[0] - a[0])))
            m = Vector(((a[0] + b[0]) / 2, 0, (a[1] + b[1]) / 2)) - c
            self.face(f, cls, col, smooth=smooth, grain=grain, out=d if d.dot(m) >= 0 else -d)
        if caps:
            self.face([(a, y0, b) for a, b in outline], cls, col, out=(0, -1, 0))
            self.face([(a, y1, b) for a, b in outline], cls, col, out=(0, 1, 0))

    def add(self, other, m=Matrix.Identity(4)):
        i = len(self.v); self.v += [m @ p for p in other.v]
        flip = m.to_3x3().determinant() < 0
        for idx, cls, col, uv, s in other.f:
            t = tuple(k + i for k in idx)
            self.f.append((tuple(reversed(t)), cls, col, list(reversed(uv)), s) if flip else (t, cls, col, uv, s))
        return self


def rail(p, path, h=1.1, post=1.5, col="#8d9397", infill="bars", cls="metal", r=0.021):
    """A railing along a polyline: posts, a top rail and an infill of bars or wires."""
    P = [Vector(q) for q in path]; up = Vector((0, 0, 1))
    p.tube([q + up * h for q in P], 0.024, 6, cls, col)
    for a, b in zip(P, P[1:]):
        L = (b - a).length; k = max(1, round(L / post))
        for i in range(k + 1):
            if i == 0 and a is not P[0]: continue
            q = a + (b - a) * i / k
            p.box(q.x - r, q.x + r, q.y - r, q.y + r, q.z, q.z + h - 0.02, cls, col, skip="du")
        if infill == "wires":
            for z in (0.15, 0.33, 0.51, 0.69, 0.87):
                p.tube([a + up * z, b + up * z], 0.006, 3, cls, col, caps=False)
        elif infill == "bars":
            p.tube([a + up * 0.1, b + up * 0.1], 0.014, 4, cls, col, caps=False)
            m = max(1, round(L / 0.13)); t = (b - a).normalized() * 0.007; s = Vector((-t.y, t.x, 0))
            for i in range(1, m):
                q = a + (b - a) * i / m
                for e in (-1, 1):                            # a flat bar: one face for each side of the rail
                    f = [q + s * 0.6 * e + t * k + up * z for k, z in ((-1, 0.1), (1, 0.1), (1, h - 0.02), (-1, h - 0.02))]
                    p.face(f, cls, col, out=s * e)


def bank(distance, out, side="left", z=0.0):
    """The matrix of a structure on a bank (`rowing_course.py`).

    `distance` is along the course and `out` is from the straight waterline
    to the front of the structure, in metres. The left bank has the buildings:
    the sun of the scene lights it, and the chase camera looks to it."""
    sign = -1 if side == "left" else 1
    x, y, _ = rowing_course.point(distance, sign * (rowing_course.EDGE[side] + out))
    m = Matrix.Translation((x, y, z))
    return m if side == "left" else m @ Matrix.Rotation(math.pi, 4, "Z")


def midline(distance, z=0.0):
    """The matrix of a structure that crosses the lanes: the frame of `bank`
    for the left bank, with its origin on the centreline."""
    return bank(distance, -rowing_course.EDGE["left"], z=z)


def fib(n):
    g = math.pi * (3 - math.sqrt(5)); r = []
    for i in range(n):
        z = math.sqrt((i + 0.5) / n); s = math.sqrt(1 - z * z); r.append((s * math.cos(g * i), s * math.sin(g * i), z))
    return r


RAYS = fib(40)


def occlusion(tree, p, n, ground, reach=3.5):
    """The open share of the sky over a point, or None inside a solid."""
    t = n.orthogonal().normalized(); b = n.cross(t); hit = 0.0; inside = 0
    for x, y, z in RAYS:
        d = t * x + b * y + n * z
        s = reach
        q = tree.ray_cast(p, d, reach)
        if q[0] is not None:
            s = q[3]; inside += q[1].dot(d) > 0
        if ground is not None and d.z < -1e-3: s = min(s, max(0.0, (p.z - ground) / -d.z))
        if s < reach: hit += (1 - s / reach) * (0.6 if q[0] is None else 1.0)
    return None if inside > 0.25 * len(RAYS) else 1 - hit / len(RAYS)


def place(name, part, m, ground=0.2, wet=False, collection=None, ao=0.85, flat=False):
    """Makes the object: places it, welds it, and writes the corner colours."""
    V = [m @ p for p in part.v]
    key = {}; idx = []; verts = []
    for p in V:
        k = tuple(round(c, 4) for c in p)
        if k not in key: key[k] = len(verts); verts.append(p)
        idx.append(key[k])
    flip = m.to_3x3().determinant() < 0
    faces, meta = [], []
    for f, cls, col, uv, s in part.f:
        t = [idx[i] for i in f]
        if len(set(t)) != len(t):
            keep = [i for i, q in enumerate(t) if q not in t[:i]]
            if len(keep) < 3: continue
            t = [t[i] for i in keep]; uv = [uv[i] for i in keep]
        if flip: t.reverse(); uv = list(reversed(uv))
        faces.append(t); meta.append((cls, col, uv, s))
    full = PREFIX + name
    for d in (bpy.data.objects, bpy.data.meshes):
        if full in d: d.remove(d[full])
    me = bpy.data.meshes.new(full); me.from_pydata(verts, [], faces); me.update()
    if len(me.polygons) != len(faces): raise ValueError(f"{full}: lost faces")
    used = [c for c in CLASSES if any(q[0] == c for q in meta)]
    for c in used: me.materials.append(bpy.data.materials[c])
    tree = BVHTree.FromPolygons(verts, faces)
    uvl = me.uv_layers.new(name="UVMap"); ca = me.color_attributes.new("Col", "FLOAT_COLOR", "CORNER"); cache = {}
    for poly, (cls, col, uv, s) in zip(me.polygons, meta):
        poly.material_index = used.index(cls); poly.use_smooth = s
        n = poly.normal.copy(); c = poly.center
        for j, li in enumerate(poly.loop_indices):
            vi = me.loops[li].vertex_index; p = me.vertices[vi].co
            uvl.data[li].uv = uv[j]
            k = (vi, round(n.x, 1), round(n.y, 1), round(n.z, 1))
            if k not in cache:
                # A trim can cover a corner, thus the sample moves inward.
                for step in (0.06, 0.15, 0.3, 0.5, None):
                    open_ = 1.0 if step is None else occlusion(tree, p + (c - p) * step + n * 0.012, n, ground)
                    if open_ is not None: break
                cache[k] = open_
            a = 1.0 if flat or cls == "window" else 1 - ao * (1 - cache[k])
            w = [a, a, a]
            h = p.z - (0.0 if wet else (ground or 0.0))
            if cls in ("concrete", "cladding", "deck") and not wet and abs(n.z) < 0.5:      # splash from the ground
                d = max(0.0, 1 - h / 0.5) * 0.28; w = [x * (1 - d) for x in w]
            if wet and cls in ("concrete", "deck", "float", "paint", "metal"):
                # Algae to 0.06 m above the water, then a damp band.
                g = max(0.0, min(1.0, (0.10 - p.z) / 0.08)); d = max(0.0, min(1.0, (0.35 - p.z) / 0.3)) if abs(n.z) < 0.7 else 0.0
                w = [w[0] * (1 - 0.4 * d), w[1] * (1 - 0.36 * d), w[2] * (1 - 0.4 * d)]
                if abs(n.z) < 0.7: col2 = [x * (1 - g) + y * g for x, y in zip(col, (0.030, 0.036, 0.020))]
                else: col2 = col
            else: col2 = col
            ca.data[li].color = (*[min(1.0, x * y) for x, y in zip(col2, w)], 1.0)
    # An edge between two smooth faces of nearly one direction stays smooth.
    me.set_sharp_from_angle(angle=math.radians(50))
    o = bpy.data.objects.new(full, me)
    (collection or bpy.data.collections["structures"]).objects.link(o)
    me.calc_loop_triangles()
    print(f"{name}: {len(me.loop_triangles)} triangles, {used}")
    return o


# The numerals are our own strokes on a 4 × 7 grid, with mitred corners.
STROKES = {
    "0": [[(0, 1), (0, 6), (1, 7), (3, 7), (4, 6), (4, 1), (3, 0), (1, 0), (0, 1)]],
    "1": [[(1, 5.6), (2.4, 7), (2.4, 0)]],
    "2": [[(0, 5.6), (0, 6), (1, 7), (3, 7), (4, 6), (4, 4.6), (0, 0.4), (0, 0), (4, 0)]],
    "3": [[(0, 6), (1, 7), (3, 7), (4, 6), (4, 4.6), (3, 3.7), (1.4, 3.7)], [(3, 3.7), (4, 2.8), (4, 1), (3, 0), (1, 0), (0, 1)]],
    "4": [[(3, 0), (3, 7), (0, 2), (4.4, 2)]],
    "5": [[(4, 7), (0.4, 7), (0.2, 4), (3, 4.2), (4, 3.2), (4, 1), (3, 0), (1, 0), (0, 1)]],
    "6": [[(3.8, 7), (2.6, 7), (0, 3.6), (0, 1), (1, 0), (3, 0), (4, 1), (4, 3), (3, 4), (1, 4), (0.1, 3)]],
    "7": [[(0, 7), (4, 7), (1.4, 0)]],
    "8": [[(1, 3.7), (0, 4.7), (0, 6), (1, 7), (3, 7), (4, 6), (4, 4.7), (3, 3.7), (1, 3.7), (0, 2.8), (0, 1), (1, 0), (3, 0), (4, 1), (4, 2.8), (3, 3.7)]],
}


def numeral(p, text, o, u, v, n, height, weight, cls, col):
    o, u, v, n = Vector(o), Vector(u), Vector(v), Vector(n); s = height / 7; adv = 5.8 * s
    total = adv * len(text) - 1.8 * s
    for i, ch in enumerate(text):
        x0 = -total / 2 + i * adv
        for line in STROKES[ch]:
            L = [Vector((a * s + x0, b * s - height / 2)) for a, b in line]; left = []; right = []
            closed = line[0] == line[-1]
            for k, q in enumerate(L):
                a = L[k - 1] if k else (L[-2] if closed else None); b = L[k + 1] if k + 1 < len(L) else (L[1] if closed else None)
                d1 = (q - a).normalized() if a is not None else (b - q).normalized()
                d2 = (b - q).normalized() if b is not None else d1
                t = (d1 + d2).normalized(); m = Vector((-t.y, t.x)) / max(0.5, t.dot(d1)) * weight / 2
                left.append(q + m); right.append(q - m)
            for k in range(len(L) - 1):
                f = [left[k], right[k], right[k + 1], left[k + 1]]
                p.face([o + u * q.x + v * q.y + n * 0.004 for q in f], cls, col, out=n)
