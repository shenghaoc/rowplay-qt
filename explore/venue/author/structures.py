# SPDX-License-Identifier: GPL-3.0-or-later
"""The campus buildings, the tower's cabin and the wetland hide rebuilt with
architecture (exploration, not a phase).

Called by upgrade.py's `remodel` step inside the open rowing-dressing.blend.
Each building keeps its plan frame (centre, yaw, the side that faces the
water), its footprint and its material classes; its geometry is replaced in
place, so the exporter's contract holds: one mesh per structure at the
identity transform, a point colour `Col`, slots from the class list.

Everything is boxes, prisms and quads in a wall's own coordinates: s along
the wall, d out of it (0 at its face), z up. A building is a plinth, walls
whose openings are left between piers and bands, glass set back in the
openings behind frames and mullions, string courses, balconies with
railings, and roofs with overhangs, fascias, barge boards and gutters. No
bevels: at 35 to 100 m the camera sees silhouettes, tone and the shadow
lines that depth makes, not edges.

Every solid is wound outward as built (Qt culls back faces; a recalculated
normal guesses wrong on a lone quad). Separate boxes that meet at a
T-junction leave hairline cracks in the rasteriser, so each wall strip has
a backing quad behind it and each roof a ceiling under it: a crack shows a
wall-coloured surface, not the dark ground inside the building.
"""

import math

import bpy
from mathutils import Matrix, Vector

import vkit
from vkit import Builder, DRESS_PREFIX

FRAMES = {}


def compute_frames():
    """Each structure's plan frame from the committed geometry, before any
    structure is rebuilt: the minimum-area rectangle round its vertices, its
    yaw, and which local axis points at the basin centre."""
    for obj in bpy.data.collections["structures"].objects:
        pts = [(v.co.x, v.co.y) for v in obj.data.vertices]
        best = None
        for step in range(1800):
            a = math.radians(step * 0.05)
            c, s = math.cos(a), math.sin(a)
            us = [x * c + y * s for x, y in pts]
            vs = [-x * s + y * c for x, y in pts]
            area = (max(us) - min(us)) * (max(vs) - min(vs))
            if best is None or area < best[0]:
                best = (area, a, min(us), max(us), min(vs), max(vs))
        _, a, u0, u1, v0, v1 = best
        c, s = math.cos(a), math.sin(a)
        uc, vc = (u0 + u1) / 2, (v0 + v1) / 2
        cx, cy = uc * c - vc * s, uc * s + vc * c
        dv = cx * s - cy * c
        FRAMES[obj.name] = {"centre": [round(cx, 3), round(cy, 3)], "yaw_deg": round(math.degrees(a), 2),
                            "to_centre_local": [0.0, round(dv, 2)]}


def srgb(hexcode):
    """A colour written as sRGB hex, returned linear (the point colours are)."""
    h = hexcode.lstrip("#")
    out = []
    for k in range(3):
        c = int(h[2 * k:2 * k + 2], 16) / 255.0
        out.append(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4)
    return tuple(out)


# One palette for the whole campus (the clubhouse, boathouse, regatta office,
# the tower's cabin and the hide): one family of weathered timber, off-white
# render and white trim under dark zinc roofs, varied by value, not by hue.
# Under the overcast sky the light is soft and nearly shadowless, so a
# building reads by its values: light walls against dark openings and
# roofs. The saturated colours in the frame belong to the course (the
# orange buoys, the boat, the athlete) and the greens to the plants; a red
# brick, a brown and a sage campus competed with both and read as three
# owners. Nothing but the glass and the roofs goes darker than mid grey,
# so no bay reads as a hole.
PAL = {
    "concrete": srgb("#9c9a93"),
    "concrete-light": srgb("#bdbab2"),
    "boards": srgb("#a9a395"),         # silvered timber, the campus's walls
    "boards-dark": srgb("#8c867a"),    # the same stain, a step darker
    "boards-pale": srgb("#c9c4b7"),
    "render": srgb("#e3dfd5"),
    "render-shade": srgb("#d3cec2"),
    "deck": srgb("#8f7a63"),
    "trim": srgb("#efede7"),
    "roof": srgb("#555c61"),
    "frame": srgb("#5e6366"),
    "door": srgb("#566b68"),           # the club's one accent, on its doors
    "glass": srgb("#2b3c46"),
    "steel": srgb("#c9ccc8"),
    "steel-mid": srgb("#7b8185"),
    "gutter": srgb("#4d5357"),
    "vent": srgb("#3b3f42"),
    "planted": srgb("#6b7a4c"),
}
# The names the builders below were written with, mapped into the palette.
PAL.update({
    "brick": PAL["boards-dark"], "brick-dark": PAL["boards-dark"],
    "cladding-pale": PAL["boards-pale"], "cladding-grey": PAL["boards"],
    "timber-warm": PAL["boards"], "timber-dark": PAL["trim"],
    "sage": PAL["boards"], "roof-zinc": PAL["roof"], "roof-slate": PAL["roof"],
    "frame-bronze": PAL["frame"], "door-green": PAL["door"], "door-grey": PAL["door"],
    "steel-dark": PAL["steel-mid"],
})


class Wall:
    """A wall's coordinates in a building frame: origin `o` (local x, y),
    unit direction `s` along it and `n` out of it, both in the plan."""

    def __init__(self, b, frame, o, s, n):
        self.b, self.frame = b, frame
        self.o = Vector((o[0], o[1], 0.0))
        self.s = Vector((s[0], s[1], 0.0))
        self.n = Vector((n[0], n[1], 0.0))

    def p(self, s, d, z):
        return self.o + self.s * s + self.n * d + Vector((0, 0, z))

    def box(self, s0, s1, d0, d1, z0, z1, slot, colour, skip=()):
        """A box from (s0, d0, z0) to (s1, d1, z1); skip names faces of the
        box in wall terms: 'back' (d0), 'front' (d1), 'bottom', 'top', 'left'
        (s0), 'right' (s1)."""
        P = [self.p(s0, d0, z0), self.p(s1, d0, z0), self.p(s1, d1, z0), self.p(s0, d1, z0),
             self.p(s0, d0, z1), self.p(s1, d0, z1), self.p(s1, d1, z1), self.p(s0, d1, z1)]
        faces = {"bottom": (0, 3, 2, 1), "top": (4, 5, 6, 7), "back": (0, 1, 5, 4),
                 "right": (1, 2, 6, 5), "front": (2, 3, 7, 6), "left": (3, 0, 4, 7)}
        return self.b.solid([tuple(p) for p in P], [f for k, f in faces.items() if k not in skip],
                            slot, colour, self.frame)

    def quad(self, s0, s1, d, z0, z1, slot, colour):
        P = [self.p(s0, d, z0), self.p(s1, d, z0), self.p(s1, d, z1), self.p(s0, d, z1)]
        # Wound to face out of the wall (+n): Qt culls back faces.
        return self.b.solid([tuple(p) for p in P], [(0, 3, 2, 1)], slot, colour, self.frame)

    def opening_wall(self, s0, s1, z0, z1, t, openings, slot, colour, reveal=0.16,
                     glass=None, frame_c=None, mullions=None, sill=None):
        """A wall strip from s0 to s1 and z0 to z1, `t` thick (back at d=-t),
        with rectangular openings [(a0, a1, b0, b1, kind)], kind 'window' or
        ('door', colour). Openings in one strip share b0 and b1 or not:
        each is cut by piers left and right and bands above and below."""
        openings = sorted(openings, key=lambda o: o[0])
        # Columns between openings, full height.
        edges = [s0] + [x for o in openings for x in (o[0], o[1])] + [s1]
        for i in range(0, len(edges), 2):
            a, b_ = edges[i], edges[i + 1]
            if b_ - a > 1e-4:
                self.box(a, b_, -t, 0.0, z0, z1, slot, colour, skip=("back",))
        for (a0, a1, b0, b1, kind) in openings:
            if b0 - z0 > 1e-4:
                self.box(a0, a1, -t, 0.0, z0, b0, slot, colour, skip=("back", "left", "right"))
            if z1 - b1 > 1e-4:
                self.box(a0, a1, -t, 0.0, b1, z1, slot, colour, skip=("back", "left", "right"))
            if kind == "window":
                self.window(a0, a1, b0, b1, reveal, glass or PAL["glass"], frame_c or PAL["frame"],
                            mullions, sill)
            else:
                self.door(a0, a1, b0, b1, reveal, kind[1], frame_c or PAL["frame"], kind[2] if len(kind) > 2 else 0)
        # A backing behind the strip: where a band meets a pier (a T-junction
        # across separate boxes) the rasteriser leaves hairline cracks, and
        # they must show this, not the dark ground inside the building.
        self.quad(s0, s1, -t - 0.01, z0, z1, slot, tuple(c * 0.8 for c in colour))

    def window(self, a0, a1, b0, b1, reveal, glass, frame_c, mullions=None, sill=None):
        d = -reveal
        self.quad(a0, a1, d - 0.02, b0, b1, "glass", glass)
        f = 0.07
        # The frame: four members proud of the glass.
        self.box(a0, a1, d - 0.02, d + 0.05, b0, b0 + f, "metal", frame_c, skip=("back",))
        self.box(a0, a1, d - 0.02, d + 0.05, b1 - f, b1, "metal", frame_c, skip=("back",))
        self.box(a0, a0 + f, d - 0.02, d + 0.05, b0 + f, b1 - f, "metal", frame_c, skip=("back", "top", "bottom"))
        self.box(a1 - f, a1, d - 0.02, d + 0.05, b0 + f, b1 - f, "metal", frame_c, skip=("back", "top", "bottom"))
        cols, rows = mullions or (max(1, round((a1 - a0) / 1.2)), 1)
        m = 0.05
        for k in range(1, cols):
            x = a0 + (a1 - a0) * k / cols
            self.box(x - m / 2, x + m / 2, d - 0.02, d + 0.04, b0 + f, b1 - f, "metal", frame_c,
                     skip=("back", "top", "bottom"))
        for k in range(1, rows):
            z = b0 + (b1 - b0) * k / rows
            self.box(a0 + f, a1 - f, d - 0.02, d + 0.04, z - m / 2, z + m / 2, "metal", frame_c,
                     skip=("back", "left", "right"))
        if sill:
            self.box(a0 - 0.05, a1 + 0.05, -0.04, 0.06, b0 - 0.06, b0, "paint", sill, skip=("back",))

    def door(self, a0, a1, b0, b1, reveal, colour, frame_c, leaves=0):
        d = -reveal
        self.quad(a0, a1, d, b0, b1, "paint", colour)
        f = 0.08
        self.box(a0, a1, d, d + 0.06, b1 - f, b1, "metal", frame_c, skip=("back",))
        self.box(a0, a0 + f, d, d + 0.06, b0, b1 - f, "metal", frame_c, skip=("back", "top"))
        self.box(a1 - f, a1, d, d + 0.06, b0, b1 - f, "metal", frame_c, skip=("back", "top"))
        for k in range(1, leaves):
            x = a0 + (a1 - a0) * k / leaves
            self.box(x - 0.03, x + 0.03, d, d + 0.04, b0, b1 - f, "metal", frame_c, skip=("back", "top"))

    def railing(self, s0, s1, d, z0, height, slot, colour, spacing=1.5, rails=2, post=0.06):
        n = max(1, round((s1 - s0) / spacing))
        for k in range(n + 1):
            x = s0 + (s1 - s0) * k / n
            self.box(x - post / 2, x + post / 2, d - post / 2, d + post / 2, z0, z0 + height, slot, colour,
                     skip=("bottom",))
        self.box(s0 - post / 2, s1 + post / 2, d - 0.05, d + 0.05, z0 + height, z0 + height + 0.05, slot, colour)
        for k in range(1, rails + 1):
            z = z0 + height * k / (rails + 1)
            self.box(s0, s1, d - 0.015, d + 0.015, z - 0.015, z + 0.015, slot, colour, skip=("left", "right"))


def ceiling(b, frame, u0, u1, v0, v1, z, colour, slot="paint"):
    """An upward quad inside the walls under a roof: roof cracks show it."""
    b.solid([(u0, v0, z), (u1, v0, z), (u1, v1, z), (u0, v1, z)], [(0, 1, 2, 3)], slot, colour, frame)


def frame_of(name):
    fr = FRAMES[DRESS_PREFIX + name]
    cx, cy = fr["centre"]
    yaw = math.radians(fr["yaw_deg"])
    if fr["to_centre_local"][1] < 0:
        yaw += math.pi
    return vkit.Frame(cx, cy, 0.0, yaw)


def gable_roof(b, frame, u0, u1, v0, v1, z_eave, pitch_deg, overhang, verge, thick, roof_c, slot="metal",
               fascia_c=None, gutter_c=None):
    """A gable roof whose ridge runs along u, over the walls' plan u0..u1 x
    v0..v1 with eaves at z_eave; overhangs past the walls at the eaves (v)
    and the verges (u). Returns the ridge height."""
    half = (v1 - v0) / 2
    vm = (v0 + v1) / 2
    rise = half * math.tan(math.radians(pitch_deg))
    zr = z_eave + rise
    slope = rise / half
    ve0, ve1 = v0 - overhang, v1 + overhang
    ze = z_eave - overhang * slope
    U0, U1 = u0 - verge, u1 + verge
    # Two slabs: profiles in (v, z), extruded along u.
    for sign in (-1, 1):
        ve = ve0 if sign < 0 else ve1
        prof = [(ve, ze), (vm, zr), (vm, zr + thick), (ve, ze + thick)]
        if sign > 0:
            prof = prof[::-1]
        pts = [(U0, v, z) for v, z in prof] + [(U1, v, z) for v, z in prof]
        faces = [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (0, 3, 2, 1), (4, 5, 6, 7)]
        b.solid(pts, faces, slot, roof_c, frame)
    # The gable triangles fill the end walls up to the slabs (walls' colour
    # is set by the caller, which builds the gable ends itself).
    if fascia_c:
        fh, ft = 0.28, 0.05
        for ve, sgn in ((ve0, -1), (ve1, 1)):
            vv = ve + sgn * ft
            lo, hi = (ve, vv) if sgn > 0 else (vv, ve)
            b.box((U0, lo, ze - fh + thick * 0.5), (U1, hi, ze + thick), "paint", fascia_c, frame)
        # Barge boards: along each verge, following the slope.
        for uu in (U0 - 0.04, U1):
            for sign in (-1, 1):
                ve = ve0 if sign < 0 else ve1
                prof = [(ve, ze - fh + thick), (vm, zr - fh + thick), (vm, zr + thick + 0.02), (ve, ze + thick + 0.02)]
                if sign > 0:
                    prof = prof[::-1]
                pts = [(uu, v, z) for v, z in prof] + [(uu + 0.04, v, z) for v, z in prof]
                faces = [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (0, 3, 2, 1), (4, 5, 6, 7)]
                b.solid(pts, faces, "paint", fascia_c, frame)
    if gutter_c:
        g = 0.13
        for ve, sgn in ((ve0, -1), (ve1, 1)):
            lo = ve - g if sgn < 0 else ve
            hi = ve if sgn < 0 else ve + g
            b.box((U0, lo - 0.05 * sgn, ze - fh - g * 0.6 + thick * 0.5),
                  (U1, hi - 0.05 * sgn, ze - fh + thick * 0.5 + 0.02), "metal", gutter_c, frame)
    return zr, ze


def gable_end(b, frame, u, sign, v0, v1, z_eave, zr, colour, slot="paint", thick=0.25):
    """The triangle of an end wall at u (outward sign), up to the roof."""
    vm = (v0 + v1) / 2
    u_out = u
    u_in = u - sign * thick
    prof = [(v0, z_eave), (v1, z_eave), (vm, zr)]
    if sign < 0:
        pts = [(u_out, v, z) for v, z in prof] + [(u_in, v, z) for v, z in prof]
    else:
        pts = [(u_in, v, z) for v, z in prof] + [(u_out, v, z) for v, z in prof]
    faces = [(0, 1, 4, 3), (1, 2, 5, 4), (2, 0, 3, 5), (0, 2, 1), (3, 4, 5)]
    b.solid(pts, faces, slot, colour, frame)


def downpipe(b, frame, u, v, z0, z1, colour):
    b.box((u - 0.05, v - 0.05, z0), (u + 0.05, v + 0.05, z1), "metal", colour, frame)


# --------------------------------------------------------------------------


def boathouse():
    """Boat bays below, a clubroom with a balcony over the water above, a
    pitched zinc roof: brick below, pale boards above, white trim."""
    fr = frame_of("boathouse")
    b = Builder(["paint", "timber", "metal", "glass"])
    u0, u1, v0, v1 = -8.0, 8.0, -6.3, 1.7
    g, fl, ff, eave = 0.24, 0.62, 3.95, 6.7
    # Apron and plinth.
    b.box((-8.3, 1.7, g - 0.001), (8.3, 6.7, 0.36), "paint", PAL["concrete-light"], fr, skip=("-z",))
    b.box((u0 - 0.12, v0 - 0.12, g - 0.06), (u1 + 0.12, v1 + 0.12, fl), "paint", PAL["concrete"], fr, skip=("-z",))
    front = Wall(b, fr, (0.0, v1), (1.0, 0.0), (0.0, 1.0))
    back = Wall(b, fr, (0.0, v0), (-1.0, 0.0), (0.0, -1.0))
    left = Wall(b, fr, (u0, 0.0), (0.0, 1.0), (-1.0, 0.0))     # s runs v0 -> v1 along +v
    right = Wall(b, fr, (u1, 0.0), (0.0, -1.0), (1.0, 0.0))
    t = 0.3
    # Ground floor: three bays in brick.
    bays = []
    w = 3.9
    gaps = (u1 - u0 - 3 * w) / 4
    x = u0 + gaps
    for _ in range(3):
        bays.append((x, x + w, fl, 3.35, ("door", PAL["door-green"], 3)))
        x += w + gaps
    front.opening_wall(u0, u1, fl, ff - 0.25, t, bays, "timber", PAL["brick"], reveal=0.28,
                       frame_c=PAL["trim"])
    back.opening_wall(-u1, -u0, fl, ff - 0.25, t,
                      [(-5.5, -4.3, 1.5, 2.6, "window"), (4.3, 5.5, 1.5, 2.6, "window")],
                      "timber", PAL["brick"], frame_c=PAL["trim"], sill=PAL["concrete-light"])
    for wall in (left, right):
        wall.opening_wall(v0 if wall is left else -v1, v1 if wall is left else -v0, fl, ff - 0.25, t,
                          [], "timber", PAL["brick"])
    # A string course at the first floor, and the balcony over the bays.
    b.box((u0 - 0.08, v0 - 0.08, ff - 0.25), (u1 + 0.08, v1 + 0.08, ff), "paint", PAL["trim"], fr)
    b.box((u0 + 0.4, v1, ff - 0.22), (u1 - 0.4, v1 + 1.9, ff - 0.02), "paint", PAL["concrete-light"], fr)
    for x in (u0 + 0.9, 0.0, u1 - 0.9):
        b.box((x - 0.12, v1 + 0.02, ff - 0.75), (x + 0.12, v1 + 1.6, ff - 0.22), "metal", PAL["steel-dark"], fr,
              skip=("-y",))
    bal = Wall(b, fr, (0.0, v1 + 1.9), (1.0, 0.0), (0.0, 1.0))
    bal.railing(u0 + 0.45, u1 - 0.45, -0.06, ff - 0.02, 1.05, "metal", PAL["steel"], spacing=1.25, rails=3)
    for uu, sgn in ((u0 + 0.45, 1), (u1 - 0.45, -1)):
        side = Wall(b, fr, (uu, v1), (0.0, 1.0), (-sgn, 0.0))
        side.railing(0.0, 1.84, 0.0, ff - 0.02, 1.05, "metal", PAL["steel"], spacing=0.92, rails=3)
    # First floor: pale boards, a glazed front onto the balcony.
    up = []
    w = 2.3
    gaps = (u1 - u0 - 5 * w) / 6
    x = u0 + gaps
    for _ in range(5):
        up.append((x, x + w, ff + 0.25, eave - 0.45, "window"))
        x += w + gaps
    front.opening_wall(u0, u1, ff, eave, t, up, "paint", PAL["cladding-pale"], reveal=0.18,
                       frame_c=PAL["frame"], mullions=(2, 2))
    back.opening_wall(-u1, -u0, ff, eave, t,
                      [(-6.2, -4.6, ff + 0.9, ff + 2.0, "window"), (-1.5, 1.5, ff + 0.9, ff + 2.0, "window"),
                       (4.6, 6.2, ff + 0.9, ff + 2.0, "window")],
                      "paint", PAL["cladding-pale"], frame_c=PAL["frame"], sill=PAL["trim"])
    left.opening_wall(v0, v1, ff, eave, t, [(-3.2, -1.0, ff + 0.8, ff + 2.2, "window")], "paint",
                      PAL["cladding-pale"], frame_c=PAL["frame"], sill=PAL["trim"])
    right.opening_wall(-v1, -v0, ff, eave, t, [(1.0, 3.2, ff + 0.8, ff + 2.2, "window")], "paint",
                       PAL["cladding-pale"], frame_c=PAL["frame"], sill=PAL["trim"])
    # Board lines: a shadow line every 0.3 m on the pale walls' piers is
    # what weatherboarding reads as from the water; here, three bands.
    for z in (ff + 0.12, eave - 0.2):
        b.box((u0 - 0.03, v0 - 0.03, z - 0.04), (u1 + 0.03, v1 + 0.03, z), "paint", PAL["trim"], fr)
    # Corner boards.
    for uu in (u0, u1):
        for vv in (v0, v1):
            b.box((uu - 0.06, vv - 0.06, ff), (uu + 0.06, vv + 0.06, eave), "paint", PAL["trim"], fr)
    ceiling(b, fr, u0 + t + 0.01, u1 - t - 0.01, v0 + t + 0.01, v1 - t - 0.01, eave - 0.02, PAL["cladding-grey"])
    # The roof.
    zr, ze = gable_roof(b, fr, u0, u1, v0, v1, eave, 32.0, 0.6, 0.45, 0.16, PAL["roof-zinc"], "metal",
                        fascia_c=PAL["trim"], gutter_c=PAL["gutter"])
    for uu, sgn in ((u0, -1), (u1, 1)):
        gable_end(b, fr, uu, sgn, v0, v1, eave, zr - 0.05, PAL["cladding-grey"])
        # A louvred vent in each gable.
        vm = (v0 + v1) / 2
        b.box((uu + sgn * 0.02 - 0.06, vm - 0.5, eave + 0.55), (uu + sgn * 0.02 + 0.06, vm + 0.5, eave + 1.2),
              "paint", PAL["vent"], fr)
    for uu in (u0 - 0.3, u1 + 0.3):
        for vv in (v0 - 0.62, v1 + 0.62):
            downpipe(b, fr, uu, vv, fl, ze - 0.3, PAL["gutter"])
    return b, ["paint", "timber", "metal", "glass"]


def clubhouse():
    """Rendered walls, a glazed front under a deep cantilevered canopy over
    the terrace, a timber-clad lounge on the roof."""
    fr = frame_of("clubhouse")
    b = Builder(["paint", "timber", "metal", "glass"])
    u0, u1, v0, v1 = -6.0, 6.0, -4.91, 2.09
    g, fl, top = 0.25, 0.55, 3.9
    b.box((u0 - 0.2, v0 - 0.2, g - 0.06), (u1 + 0.2, v1 + 0.01, fl), "paint", PAL["concrete"], fr, skip=("-z",))
    # The terrace: a timber deck on a low plinth, steps down to the lawn.
    b.box((-6.2, v1, 0.3), (6.2, 5.29, 0.47), "paint", PAL["concrete"], fr, skip=("-z",))
    b.box((-6.15, v1, 0.47), (6.15, 5.24, 0.55), "timber", PAL["deck"], fr, skip=("-z",))
    for k, (dv, dz) in enumerate(((0.35, 0.42), (0.7, 0.32))):
        b.box((-1.6, 5.24 + dv - 0.35, 0.2), (1.6, 5.24 + dv, dz), "paint", PAL["concrete-light"], fr, skip=("-z",))
    rail = Wall(b, fr, (0.0, 5.18), (1.0, 0.0), (0.0, 1.0))
    # Open steel rails, not glass: glass panels read as heavy dark slabs
    # from the water, and the glass class glows as a lit window at night.
    rail.railing(-6.1, -1.75, 0.0, 0.55, 1.0, "metal", PAL["steel-dark"], spacing=1.45, rails=3)
    rail.railing(1.75, 6.1, 0.0, 0.55, 1.0, "metal", PAL["steel-dark"], spacing=1.45, rails=3)
    t = 0.3
    front = Wall(b, fr, (0.0, v1), (1.0, 0.0), (0.0, 1.0))
    back = Wall(b, fr, (0.0, v0), (-1.0, 0.0), (0.0, -1.0))
    left = Wall(b, fr, (u0, 0.0), (0.0, 1.0), (-1.0, 0.0))
    right = Wall(b, fr, (u1, 0.0), (0.0, -1.0), (1.0, 0.0))
    # Full-height glazing in seven bays between slim piers.
    bays = []
    w = 1.5
    gap = (u1 - u0 - 7 * w) / 8
    x = u0 + gap
    for i in range(7):
        # The middle bay is the glazed door: glass like its neighbours (a
        # door quad is paint, and would stay dark among lit windows).
        kind = "window"
        bays.append((x, x + w, fl + 0.05, top - 0.35, kind))
        x += w + gap
    front.opening_wall(u0, u1, fl, top, t, bays, "paint", PAL["render"], reveal=0.12,
                       frame_c=PAL["frame-bronze"], mullions=(1, 2))
    back.opening_wall(-u1, -u0, fl, top, t,
                      [(-4.0, -2.6, 1.6, 2.9, "window"), (2.6, 4.0, 1.6, 2.9, "window")],
                      "paint", PAL["render"], frame_c=PAL["frame-bronze"], sill=PAL["concrete-light"])
    # The ends: render, with a full-height panel of timber boards.
    left.opening_wall(v0, v1, fl, top, t, [(-1.0, 1.4, 1.1, 3.2, "window")], "paint", PAL["render"],
                      frame_c=PAL["frame-bronze"], sill=PAL["concrete-light"])
    right.opening_wall(-v1, -v0, fl, top, t, [], "paint", PAL["render"])
    right.box(-v1 + 0.6, -v0 - 2.2, 0.0, 0.05, fl + 0.1, top - 0.1, "timber", PAL["timber-warm"])
    # The canopy: a thin roof slab cantilevered over the terrace, edged in
    # a deep dark fascia, on slim steel columns.
    reach = 4.6
    b.box((u0 - 0.6, v0 - 0.6, top), (u1 + 0.6, reach, top + 0.22), "paint", PAL["render-shade"], fr)
    b.box((u0 - 0.62, v0 - 0.62, top - 0.18), (u1 + 0.62, v0 - 0.56, top + 0.36), "timber", PAL["timber-dark"], fr)
    b.box((u0 - 0.62, reach - 0.06, top - 0.18), (u1 + 0.62, reach + 0.02, top + 0.36), "timber",
          PAL["timber-dark"], fr)
    b.box((u0 - 0.62, v0 - 0.56, top - 0.18), (u0 - 0.56, reach - 0.06, top + 0.36), "timber", PAL["timber-dark"], fr)
    b.box((u1 + 0.56, v0 - 0.56, top - 0.18), (u1 + 0.62, reach - 0.06, top + 0.36), "timber", PAL["timber-dark"], fr)
    for x in (-5.4, -1.8, 1.8, 5.4):
        b.box((x - 0.07, reach - 0.55, 0.55), (x + 0.07, reach - 0.41, top), "metal", PAL["steel-dark"], fr,
              skip=("-z", "+z"))
    # The roof lounge: timber boards, a band of glass toward the water.
    lu0, lu1, lv0, lv1 = -4.6, 1.6, -3.9, 0.3
    lz0, lz1 = top + 0.22, top + 2.9
    lf = Wall(b, fr, (0.0, lv1), (1.0, 0.0), (0.0, 1.0))
    lb = Wall(b, fr, (0.0, lv0), (-1.0, 0.0), (0.0, -1.0))
    ll = Wall(b, fr, (lu0, 0.0), (0.0, 1.0), (-1.0, 0.0))
    lr = Wall(b, fr, (lu1, 0.0), (0.0, -1.0), (1.0, 0.0))
    lf.opening_wall(lu0, lu1, lz0, lz1, 0.25, [(lu0 + 0.5, lu1 - 0.5, lz0 + 0.7, lz1 - 0.35, "window")],
                    "timber", PAL["timber-warm"], frame_c=PAL["frame-bronze"], mullions=(4, 1))
    lb.opening_wall(-lu1, -lu0, lz0, lz1, 0.25, [], "timber", PAL["timber-warm"])
    ll.opening_wall(lv0, lv1, lz0, lz1, 0.25, [(-1.6, -0.2, lz0 + 0.8, lz1 - 0.4, "window")], "timber",
                    PAL["timber-warm"], frame_c=PAL["frame-bronze"])
    lr.opening_wall(-lv1, -lv0, lz0, lz1, 0.25, [], "timber", PAL["timber-warm"])
    b.box((lu0 - 0.45, lv0 - 0.45, lz1), (lu1 + 0.45, lv1 + 0.7, lz1 + 0.18), "paint", PAL["render-shade"], fr)
    b.box((lu0 - 0.47, lv0 - 0.47, lz1 - 0.1), (lu1 + 0.47, lv1 + 0.72, lz1 - 0.02), "paint", PAL["trim"], fr)
    # A railing round the rest of the roof (the lounge's terrace).
    roof = Wall(b, fr, (0.0, reach - 0.25), (1.0, 0.0), (0.0, 1.0))
    roof.railing(u0 - 0.3, u1 + 0.3, 0.0, top + 0.22, 1.0, "metal", PAL["steel"], spacing=1.6, rails=2)
    return b, ["paint", "timber", "metal", "glass"]


def regatta_office():
    """Two storeys of painted boards with white trim, a balcony on posts
    toward the course, an outside stair, a hipped slate roof."""
    fr = frame_of("regatta-office")
    b = Builder(["paint", "timber", "metal", "glass"])
    u0, u1, v0, v1 = -3.25, 3.25, -3.11, 1.89
    g, fl, ff, eave = 0.24, 0.55, 3.75, 6.55
    b.box((u0 - 0.15, v0 - 0.15, g - 0.06), (u1 + 0.15, v1 + 0.15, fl), "paint", PAL["concrete"], fr, skip=("-z",))
    t = 0.25
    front = Wall(b, fr, (0.0, v1), (1.0, 0.0), (0.0, 1.0))
    back = Wall(b, fr, (0.0, v0), (-1.0, 0.0), (0.0, -1.0))
    left = Wall(b, fr, (u0, 0.0), (0.0, 1.0), (-1.0, 0.0))
    right = Wall(b, fr, (u1, 0.0), (0.0, -1.0), (1.0, 0.0))
    wall_c = PAL["sage"]
    front.opening_wall(u0, u1, fl, ff, t,
                       [(-2.6, -1.0, 1.35, 2.75, "window"), (-0.45, 0.65, fl, 2.75, ("door", PAL["door-grey"], 1)),
                        (1.2, 2.6, 1.35, 2.75, "window")],
                       "paint", wall_c, frame_c=PAL["trim"], mullions=(2, 2), sill=PAL["trim"])
    front.opening_wall(u0, u1, ff, eave, t,
                       [(-2.75, -1.0, ff + 0.6, eave - 0.45, "window"), (-0.8, 0.8, ff + 0.6, eave - 0.45, "window"),
                        (1.0, 2.75, ff + 0.6, eave - 0.45, "window")],
                       "paint", wall_c, frame_c=PAL["trim"], mullions=(2, 2))
    for wall, a, c in ((back, -u1, -u0), (left, v0, v1), (right, -v1, -v0)):
        win = [((a + c) / 2 - 0.6, (a + c) / 2 + 0.6, 1.4, 2.6, "window")]
        wall.opening_wall(a, c, fl, ff, t, win, "paint", wall_c, frame_c=PAL["trim"], mullions=(1, 2), sill=PAL["trim"])
        win = [((a + c) / 2 - 0.6, (a + c) / 2 + 0.6, ff + 0.8, ff + 2.1, "window")]
        wall.opening_wall(a, c, ff, eave, t, win, "paint", wall_c, frame_c=PAL["trim"], mullions=(1, 2), sill=PAL["trim"])
    # Weatherboard laps: a thin board edge every 0.3 m, whose underside the
    # sky cannot see (the AO bake darkens it into a shadow line).
    z = fl + 0.3
    while z < eave - 0.1:
        if not ff - 0.15 < z < ff + 0.15:
            for wall, a, c in ((front, u0, u1), (back, -u1, -u0), (left, v0, v1), (right, -v1, -v0)):
                wall.box(a, c, 0.0, 0.025, z - 0.03, z, "paint", wall_c, skip=("back", "left", "right", "top"))
        z += 0.3
    # Corner boards, a band at the first floor.
    for uu in (u0, u1):
        for vv in (v0, v1):
            b.box((uu - 0.08, vv - 0.08, fl), (uu + 0.08, vv + 0.08, eave), "paint", PAL["trim"], fr)
    b.box((u0 - 0.06, v0 - 0.06, ff - 0.12), (u1 + 0.06, v1 + 0.06, ff + 0.08), "paint", PAL["trim"], fr)
    # The balcony toward the course, on two posts.
    dv = 1.7
    b.box((u0, v1, ff - 0.2), (u1, v1 + dv, ff), "timber", PAL["deck"], fr)
    for uu in (u0 + 0.12, u1 - 0.12):
        b.box((uu - 0.09, v1 + dv - 0.2, fl), (uu + 0.09, v1 + dv - 0.02, ff - 0.2), "paint", PAL["trim"], fr,
              skip=("-z",))
    bal = Wall(b, fr, (0.0, v1 + dv - 0.05), (1.0, 0.0), (0.0, 1.0))
    bal.railing(u0 + 0.05, u1 - 0.05, 0.0, ff, 1.0, "paint", PAL["trim"], spacing=0.8, rails=1)
    for uu, sgn in ((u0 + 0.05, 1), (u1 - 0.05, -1)):
        side = Wall(b, fr, (uu, v1), (0.0, 1.0), (-sgn, 0.0))
        side.railing(0.0, dv - 0.05, 0.0, ff, 1.0, "paint", PAL["trim"], spacing=0.8, rails=1)
    # An outside stair up the right-hand end to the balcony.
    steps = 13
    rise = (ff - fl) / steps
    run = 0.27
    for k in range(steps):
        vv = v1 + dv - 0.9 - (steps - 1 - k) * run
        z0 = fl + k * rise
        b.box((u1 + 0.05, vv - run, z0), (u1 + 1.05, vv, z0 + rise), "timber", PAL["deck"], fr,
              skip=("-z",) if k == 0 else ())
    stair = Wall(b, fr, (u1 + 1.05, 0.0), (0.0, 1.0), (1.0, 0.0))
    v_top = v1 + dv - 0.9
    v_bot = v_top - steps * run
    # The stair's handrail: posts at its foot and head.
    for vv, zz in ((v_bot, fl), (v_top, ff)):
        stair.box(vv - 0.04, vv + 0.04, -0.04, 0.04, zz, zz + 1.0, "paint", PAL["trim"])
    ceiling(b, fr, u0 + t + 0.01, u1 - t - 0.01, v0 + t + 0.01, v1 - t - 0.01, eave - 0.02, PAL["cladding-grey"])
    # The roof: hipped, slate, white fascia, gutters.
    o, ze = 0.5, eave
    E = [(u0 - o, v0 - o), (u1 + o, v0 - o), (u1 + o, v1 + o), (u0 - o, v1 + o)]
    zr = ze + (v1 - v0 + 2 * o) / 2 * math.tan(math.radians(27))
    r0 = ((u0 + u1) / 2 - ((u1 - u0) - (v1 - v0)) / 2, (v0 + v1) / 2)
    r1 = ((u0 + u1) / 2 + ((u1 - u0) - (v1 - v0)) / 2, (v0 + v1) / 2)
    pts = [(x, y, ze) for x, y in E] + [(r0[0], r0[1], zr), (r1[0], r1[1], zr)]
    faces = [(0, 1, 5, 4), (1, 2, 5), (2, 3, 4, 5), (3, 0, 4), (0, 3, 2, 1)]
    b.solid(pts, faces, "paint", PAL["roof-slate"], fr)
    th = 0.22
    for (x0, y0), (x1, y1) in zip(E, E[1:] + E[:1]):
        lo = (min(x0, x1) - 0.03, min(y0, y1) - 0.03, ze - th)
        hi = (max(x0, x1) + 0.03, max(y0, y1) + 0.03, ze + 0.01)
        b.box(lo, hi, "paint", PAL["trim"], fr, skip=("+z",))
    for uu in (u0 - o + 0.1, u1 + o - 0.1):
        downpipe(b, fr, uu, v0 - o + 0.1, fl, ze - th, PAL["gutter"])
    # A small mast on the ridge for the course's flags.
    mx = (r0[0] + r1[0]) / 2
    b.box((mx - 0.04, r0[1] - 0.04, zr), (mx + 0.04, r0[1] + 0.04, zr + 2.2), "metal", PAL["steel"], fr)
    return b, ["paint", "timber", "metal", "glass"]


def tower_cabin(obj):
    """The finish tower keeps its lattice, stair and gallery; its cabin is
    rebuilt: timber panels below, glass raked out toward the course on slim
    mullions, a white band, and a roof whose deep overhang shades the glass,
    edged in a white fascia with a dark top."""
    import bmesh
    fr = frame_of("finish-tower")
    inv = fr.matrix.inverted()
    mesh = obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    slots = [m.name for m in mesh.materials]
    # Remove the old cabin: every loose part inside its volume, and the roof.
    cab = (-2.1, 1.32, -3.86, -1.04, 6.33, 8.89)
    roof = (-2.36, 1.57, -4.11, -0.79, 8.73, 8.89)
    seen, doomed = set(), []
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
        pts = [inv @ v.co for v in {v for g in group for v in g.verts}]
        lo = [min(p[k] for p in pts) for k in range(3)]
        hi = [max(p[k] for p in pts) for k in range(3)]
        for box in (cab, roof):
            if (lo[0] >= box[0] and hi[0] <= box[1] and lo[1] >= box[2] and hi[1] <= box[3]
                    and lo[2] >= box[4] and hi[2] <= box[5]):
                doomed.extend(group)
                break
    bmesh.ops.delete(bm, geom=list({f for f in doomed}), context="FACES")
    b = Builder(slots)
    b.bm.free()
    b.bm = bm
    b.col = bm.verts.layers.float_color.get("Col")
    u0, u1, v0, v1 = -2.09, 1.31, -3.85, -1.05
    z0, zg, zt, zb = 6.34, 7.15, 8.32, 8.6
    # Panels: timber boards below the glass, all round.
    walls = [Wall(b, fr, (0.0, v1), (1.0, 0.0), (0.0, 1.0)), Wall(b, fr, (0.0, v0), (-1.0, 0.0), (0.0, -1.0)),
             Wall(b, fr, (u0, 0.0), (0.0, 1.0), (-1.0, 0.0)), Wall(b, fr, (u1, 0.0), (0.0, -1.0), (1.0, 0.0))]
    spans = [(u0, u1), (-u1, -u0), (v0, v1), (-v1, -v0)]
    for wall, (a, c) in zip(walls, spans):
        wall.box(a, c, -0.12, 0.0, z0, zg, "timber", PAL["timber-warm"], skip=("back",))
        wall.box(a - 0.02, c + 0.02, -0.12, 0.03, zg - 0.06, zg, "paint", PAL["trim"], skip=("back",))
    # The glass: raked out 0.32 m at the top on the course side, upright
    # elsewhere, on slim dark mullions.
    rake = 0.32
    P = lambda u, v, z: tuple(fr @ (u, v, z))
    fg = b.solid([P(u0, v1, zg), P(u1, v1, zg), P(u1, v1 + rake, zt), P(u0, v1 + rake, zt)],
                 [(0, 3, 2, 1)], "glass", PAL["glass"])
    for k in range(5):
        u = u0 + (u1 - u0) * k / 4
        b.solid([P(u - 0.04, v1, zg), P(u + 0.04, v1, zg), P(u + 0.04, v1 + rake, zt), P(u - 0.04, v1 + rake, zt),
                 P(u - 0.04, v1 + 0.06, zg), P(u + 0.04, v1 + 0.06, zg), P(u + 0.04, v1 + rake + 0.06, zt),
                 P(u - 0.04, v1 + rake + 0.06, zt)],
                [(4, 7, 6, 5), (1, 5, 6, 2), (0, 3, 7, 4)], "metal", PAL["frame"])
    # The raked sides: a glass trapezoid each end.
    for uu, sgn in ((u0, -1), (u1, 1)):
        pts = [P(uu, v0 + 0.25, zg), P(uu, v1, zg), P(uu, v1 + rake, zt), P(uu, v0 + 0.25, zt)]
        b.solid(pts if sgn > 0 else pts[::-1], [(0, 1, 2, 3)], "glass", PAL["glass"])
        wall = walls[2] if sgn < 0 else walls[3]
        lo_s, hi_s = (v0, v0 + 0.25) if sgn < 0 else (-v0 - 0.25, -v0)
        wall.box(lo_s, hi_s, -0.12, 0.0, zg, zt, "paint", PAL["trim"], skip=("back",))
        for k in range(1, 3):
            v = v0 + 0.25 + (v1 - v0 - 0.25) * k / 3
            s = v if sgn < 0 else -v
            wall.box(s - 0.035, s + 0.035, -0.02, 0.04, zg, zt, "metal", PAL["frame"], skip=("back",))
    walls[1].opening_wall(-u1, -u0, zg, zt, 0.12, [(-u1 + 0.5, -u0 - 0.5, zg + 0.1, zt - 0.1, "window")],
                          "paint", PAL["trim"], frame_c=PAL["frame"], mullions=(3, 1))
    # The band and the roof: a deep overhang, most of all over the glass.
    b.box((u0 - 0.05, v0 - 0.05, zt), (u1 + 0.05, v1 + rake + 0.05, zb), "paint", PAL["trim"], fr)
    o = 0.45
    b.box((u0 - o, v0 - o, zb), (u1 + o, v1 + rake + 0.75, zb + 0.12), "paint", PAL["roof-slate"], fr)
    b.box((u0 - o - 0.03, v0 - o - 0.03, zb - 0.16), (u1 + o + 0.03, v1 + rake + 0.78, zb + 0.06), "paint",
          PAL["trim"], fr, skip=("+z",))
    return b


def run_tower(log):
    import bmesh
    obj = bpy.data.objects[DRESS_PREFIX + "finish-tower"]
    before = len(obj.data.polygons)
    b = tower_cabin(obj)
    bmesh.ops.triangulate(b.bm, faces=b.bm.faces)
    b.bm.to_mesh(obj.data)
    b.bm.free()
    obj.data.update()
    log(f"remodel finish-tower cabin: {before} -> {len(obj.data.polygons)} triangles")


def convex(b, frame, pts, slot, colour):
    """The convex hull of `pts` as one solid, wound outward."""
    import bmesh
    tmp = bmesh.new()
    for q in pts:
        tmp.verts.new(q)
    res = bmesh.ops.convex_hull(tmp, input=list(tmp.verts))
    unused = [g for g in res["geom_interior"] + res["geom_unused"] if isinstance(g, bmesh.types.BMVert)]
    if unused:
        bmesh.ops.delete(tmp, geom=unused, context="VERTS")
    bmesh.ops.recalc_face_normals(tmp, faces=tmp.faces)
    tmp.verts.index_update()
    P = [tuple(v.co) for v in tmp.verts]
    F = [tuple(v.index for v in f.verts) for f in tmp.faces]
    tmp.free()
    return b.solid(P, F, slot, colour, frame)


def wetland_hide():
    """A bird hide on short piers: board-and-batten timber walls, a long
    viewing slot toward the water under propped flaps, a door to the
    boardwalk, and a mono-pitch roof with a planted top."""
    fr = frame_of("wetland-hide")
    b = Builder(["paint", "timber"], alias={"glass": "paint", "metal": "timber"})
    u0, u1, v0, v1 = -1.45, 1.35, -2.7, 2.7
    # The hide in the campus's silvered timber, a step darker than the club
    # (it sits in the reeds), its battens lighter than its boards so their
    # lines hold at 40 m.
    body, batten, trim = srgb("#8f877a"), srgb("#a8a091"), srgb("#625b50")
    floor_z, top = 0.58, 2.9
    # The piers, as before (the land contract reads the base), and a floor.
    for uu in (-1.15, 1.05):
        for vv in (-2.4, 0.0, 2.4):
            b.box((uu - 0.08, vv - 0.08, 0.131), (uu + 0.08, vv + 0.08, 0.481), "timber", srgb("#4e4840"), fr,
                  skip=("-z",))
    b.box((u0 - 0.1, v0 - 0.1, 0.481), (u1 + 0.1, v1 + 0.1, floor_z), "timber", srgb("#6e665a"), fr)
    t = 0.12
    front = Wall(b, fr, (u1, 0.0), (0.0, -1.0), (1.0, 0.0))    # s = -v
    back = Wall(b, fr, (u0, 0.0), (0.0, 1.0), (-1.0, 0.0))     # s = v
    side_p = Wall(b, fr, (0.0, v1), (1.0, 0.0), (0.0, 1.0))    # s = u
    side_n = Wall(b, fr, (0.0, v0), (-1.0, 0.0), (0.0, -1.0))  # s = -u
    slot_z0, slot_z1 = 1.45, 1.85
    front.opening_wall(v0, v1, floor_z, top, t, [(-1.9, 1.9, slot_z0, slot_z1, "window")], "timber", body,
                       reveal=0.1, glass=srgb("#262826"), frame_c=trim, mullions=(5, 1))
    back.opening_wall(v0, v1, floor_z, top, t, [(-2.05, -1.15, floor_z, 2.45, ("door", PAL["door"], 0))],
                      "timber", body, reveal=0.08, frame_c=trim)
    side_p.opening_wall(u0, u1, floor_z, top, t, [], "timber", body)
    side_n.opening_wall(-u1, -u0, floor_z, top, t, [], "timber", body)
    # Battens every 0.4 m, kept off the slot and the door.
    def battens(wall, s0, s1, gaps):
        n = int((s1 - s0) / 0.4)
        for k in range(1, n):
            x = s0 + (s1 - s0) * k / n
            spans = [(floor_z, top)]
            for g0, g1, z0, z1 in gaps:
                if g0 - 0.03 <= x <= g1 + 0.03:
                    spans = [(a, c) for a, c in ((floor_z, z0), (z1, top)) if c - a > 0.05]
            for a, c in spans:
                wall.box(x - 0.025, x + 0.025, 0.0, 0.025, a, c, "timber", batten, skip=("back",))
    battens(front, v0, v1, [(-1.9, 1.9, slot_z0 - 0.08, slot_z1 + 0.08)])
    battens(back, v0, v1, [(-2.05, -1.15, floor_z, 2.53)])
    battens(side_p, u0, u1, [])
    battens(side_n, -u1, -u0, [])
    # Corner boards.
    for uu in (u0, u1):
        for vv in (v0, v1):
            b.box((uu - 0.05, vv - 0.05, floor_z), (uu + 0.05, vv + 0.05, top), "timber", trim, fr)
    # The flaps over the slot, propped out and up.
    flap = []
    for vv in (-1.95, 1.95):
        flap += [(u1 + 0.02, vv, slot_z1 + 0.06), (u1 + 0.05, vv, slot_z1 + 0.03),
                 (u1 + 0.4, vv, slot_z1 + 0.34), (u1 + 0.37, vv, slot_z1 + 0.37)]
    convex(b, fr, flap, "timber", batten)
    # The mono-pitch roof: high over the slot, down to the back; a dark
    # fascia edge and a planted top.
    ub, uf = u0 - 0.35, u1 + 0.6
    zb, zf = top, top + 0.42
    slope = lambda u: zb + (zf - zb) * (u - ub) / (uf - ub)
    vb0, vb1 = v0 - 0.35, v1 + 0.35
    slab = [(ub, vb0, zb), (uf, vb0, zf), (ub, vb1, zb), (uf, vb1, zf)]
    convex(b, fr, slab + [(x, y, z + 0.16) for x, y, z in slab], "timber", trim)
    green = [(ub + 0.06, vb0 + 0.06, zb + 0.16), (uf - 0.06, vb0 + 0.06, zf + 0.16),
             (ub + 0.06, vb1 - 0.06, zb + 0.16), (uf - 0.06, vb1 - 0.06, zf + 0.16)]
    convex(b, fr, green + [(x, y, z + 0.07) for x, y, z in green], "paint", PAL["planted"])
    # The wall tops under the slope: a wedge along each side, and the front
    # wall carried up to the roof.
    for vv, sgn in ((v1, 1), (v0, -1)):
        w0, w1 = vv - sgn * t, vv
        wedge = [(u0, w0, top), (u1, w0, top), (u1, w0, slope(u1)), (u0, w0, slope(u0)),
                 (u0, w1, top), (u1, w1, top), (u1, w1, slope(u1)), (u0, w1, slope(u0))]
        convex(b, fr, wedge, "timber", body)
    front.box(v0, v1, -t, 0.0, top, slope(u1) + 0.02, "timber", body, skip=("back",))
    back.box(v0, v1, -t, 0.0, top, slope(u0) + 0.02, "timber", body, skip=("back",))
    return b, ["paint", "timber"]


BUILDERS = {"boathouse": boathouse, "clubhouse": clubhouse, "regatta-office": regatta_office,
            "wetland-hide": wetland_hide}


def run(ctx, log):
    for name, make in BUILDERS.items():
        obj = bpy.data.objects[DRESS_PREFIX + name]
        before = len(obj.data.polygons)
        builder, slots = make()
        # Slots in use only: the exporter refuses an unused slot.
        used = sorted({f.material_index for f in builder.bm.faces})
        if len(used) != len(slots):
            remap = {old: new for new, old in enumerate(used)}
            for f in builder.bm.faces:
                f.material_index = remap[f.material_index]
            slots = [slots[i] for i in used]
        import bmesh
        bmesh.ops.triangulate(builder.bm, faces=builder.bm.faces)
        vkit.replace_geometry(obj, builder, slots)
        log(f"remodel {name}: {before} -> {len(obj.data.polygons)} triangles, slots {slots}")
    run_tower(log)
