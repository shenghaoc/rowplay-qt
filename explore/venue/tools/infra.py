# SPDX-License-Identifier: GPL-3.0-or-later
"""The pontoons and the start jetty, detailed where the water meets them
(exploration; upgrade.py's `infra` step, inside rowing-dressing.blend).

For each floating structure: the single deck slab becomes boards laid across
it with gaps and a seeded tone per board; the float block becomes a grey
float above a dark algae band at the waterline and a darker green body
below; each mooring pile becomes galvanised steel above a wet, dark foot;
and a steel ladder goes down the water side. Everything else on the
structure (cleats, gangway, fenders, the launch) is kept as it is.
"""

import math
import random

import bmesh
import bpy
from mathutils import Vector

import remodel
from remodel import PAL, Wall, frame_of, srgb
from vkit import Builder, DRESS_PREFIX

TARGETS = ("launch-pontoon", "start-jetty", "coaching-pontoon")
GAP = 0.004  # half the gap between boards, m
TONES = {
    "algae": srgb("#3b4434"),
    "float-wet": srgb("#2e3633"),
    "float-top": srgb("#7d7f7b"),
    "pile-steel": srgb("#8d9296"),
    "pile-wet": srgb("#2f3430"),
    "deck": srgb("#8b6a4b"),
    "deck-edge": srgb("#5a4532"),
    "ladder": srgb("#b9bdbf"),
}


def loose_parts(bm):
    seen, parts = set(), []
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
        parts.append(group)
    return parts


def bounds(group, inv):
    pts = [inv @ v.co for v in {v for g in group for v in g.verts}]
    return ([min(p[k] for p in pts) for k in range(3)], [max(p[k] for p in pts) for k in range(3)])


def detail(name, log):
    obj = bpy.data.objects[DRESS_PREFIX + name]
    mesh = obj.data
    fr = frame_of(name)
    inv = fr.matrix.inverted()
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bm.faces.ensure_lookup_table()
    slots = [m.name for m in mesh.materials]
    deck = floats = None
    piles = []
    for group in loose_parts(bm):
        slot = slots[group[0].material_index]
        lo, hi = bounds(group, inv)
        area = (hi[0] - lo[0]) * (hi[1] - lo[1])
        if slot == "timber" and area > 4.0 and hi[2] - lo[2] < 0.08 and lo[2] > 0.05:
            deck = (group, lo, hi)
        elif slot == "float" and area > 4.0 and lo[2] < -0.15:
            floats = (group, lo, hi)
        elif slot == "metal" and lo[2] < -0.2 and hi[2] > 0.9 and hi[0] - lo[0] < 0.3 and hi[1] - lo[1] < 0.3:
            piles.append((group, lo, hi))
    # A pile is two parts (its side and its bottom cap) with the same plan;
    # its top cap is a third. Keep one record per pile.
    plan = {}
    for group, lo, hi in piles:
        key = (round((lo[0] + hi[0]) / 2, 2), round((lo[1] + hi[1]) / 2, 2))
        plan.setdefault(key, (lo, hi))
    doomed = set()
    for item in [deck, floats] + piles:
        if item:
            doomed.update(item[0])
    # The caps that sit on the piles' tops (flat, same plan, z = top).
    for group in loose_parts(bm):
        if group[0] in doomed:
            continue
        lo, hi = bounds(group, inv)
        key = (round((lo[0] + hi[0]) / 2, 2), round((lo[1] + hi[1]) / 2, 2))
        if slots[group[0].material_index] == "metal" and key in plan and hi[2] - lo[2] < 1e-3:
            doomed.update(group)
    bmesh.ops.delete(bm, geom=list(doomed), context="FACES")
    b = Builder(slots)
    b.bm.free()
    b.bm = bm
    b.col = bm.verts.layers.float_color.get("Col")
    rng = random.Random(sum(map(ord, name)))
    added = []
    if deck:
        _, lo, hi = deck
        # Boards across the short side, 14 cm with 1.2 cm gaps.
        long_u = (hi[0] - lo[0]) >= (hi[1] - lo[1])
        length = (hi[0] - lo[0]) if long_u else (hi[1] - lo[1])
        n = int(length / 0.152)
        pitch = length / n
        z0, z1 = lo[2], hi[2]
        for k in range(n):
            a = (lo[0] if long_u else lo[1]) + k * pitch
            tone = rng.uniform(0.82, 1.14)
            warm = rng.uniform(-0.05, 0.05)
            c = tuple(TONES["deck"][j] * tone * (1 + warm * (1 if j == 0 else -0.5 if j == 2 else 0)) for j in range(3))
            if long_u:
                b.box((a + GAP, lo[1], z0), (a + pitch - GAP, hi[1], z1), "timber", c, fr, skip=("-z",))
            else:
                b.box((lo[0], a + GAP, z0), (hi[0], a + pitch - GAP, z1), "timber", c, fr, skip=("-z",))
        added.append(f"{n} boards")
    if floats:
        _, lo, hi = floats
        x0, y0, x1, y1 = lo[0], lo[1], hi[0], hi[1]
        b.box((x0, y0, lo[2]), (x1, y1, -0.03), "float", TONES["float-wet"], fr, skip=("-z",))
        b.box((x0 - 0.005, y0 - 0.005, -0.03), (x1 + 0.005, y1 + 0.005, 0.035), "float", TONES["algae"], fr,
              skip=("-z", "+z"))
        b.box((x0, y0, 0.035), (x1, y1, hi[2]), "float", TONES["float-top"], fr, skip=("-z",))
        added.append("float in three bands")
    for (cx, cy), (lo, hi) in plan.items():
        r = max(hi[0] - lo[0], hi[1] - lo[1]) / 2
        sides = 8
        ring = lambda z: [(cx + r * math.cos(2 * math.pi * (k + 0.5) / sides),
                           cy + r * math.sin(2 * math.pi * (k + 0.5) / sides), z) for k in range(sides)]
        for z0, z1, tone in ((lo[2], 0.32, TONES["pile-wet"]), (0.32, hi[2], TONES["pile-steel"])):
            pts = ring(z0) + ring(z1)
            faces = [(k, (k + 1) % sides, sides + (k + 1) % sides, sides + k) for k in range(sides)]
            if z1 == hi[2]:
                faces.append(tuple(range(sides, 2 * sides)))
            b.solid(pts, faces, "metal", tone, fr)
        added.append("pile")
    if deck:
        # A ladder down the water side, near one end.
        _, lo, hi = deck
        # Where the ladder goes: on the water side, unless that side is the
        # lane band's edge (the launch pontoon), then on the far end.
        w = None
        if name == "coaching-pontoon":
            u = lo[0] + (hi[0] - lo[0]) * 0.72
            w = Wall(b, fr, (0.0, hi[1] + 0.08), (1.0, 0.0), (0.0, 1.0))
        elif name == "launch-pontoon":
            u = hi[1] - 0.55
            w = Wall(b, fr, (lo[0] - 0.08, 0.0), (0.0, 1.0), (-1.0, 0.0))
        if w is not None:
            # A swimming ladder: two rails down into the water (no deeper
            # than the floats may reach), rungs below the deck, and grab
            # handles that arch back over the edge.
            top = hi[2] + 0.6
            for s in (u - 0.22, u + 0.22):
                w.box(s - 0.022, s + 0.022, -0.022, 0.022, -0.55, top, "metal", TONES["ladder"])
                w.box(s - 0.022, s + 0.022, -0.42, 0.022, top - 0.044, top, "metal", TONES["ladder"],
                      skip=("front",))
                w.box(s - 0.022, s + 0.022, -0.42, -0.376, hi[2], top - 0.044, "metal", TONES["ladder"],
                      skip=("bottom",))
            for z in (-0.46, -0.2, 0.06):
                w.box(u - 0.2, u + 0.2, -0.015, 0.015, z - 0.015, z + 0.015, "metal", TONES["ladder"],
                      skip=("left", "right"))
            added.append("ladder")
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()
    log(f"infra {name}: {len(mesh.polygons)} triangles ({', '.join(added)})")


def run(ctx, log):
    for name in TARGETS:
        detail(name, log)
