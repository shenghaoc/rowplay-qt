# SPDX-License-Identifier: GPL-3.0-or-later
"""Step 3: the planting along the course.

Each entry has a bank, a first and a last course distance in metres, and a
kind. The distance from the water is d. FM (B.2.1) asks for trees on the two
sides along the full course, with approximately 60 m between them and the
racing lanes. `TREE_LINE` is that distance from the water of each bank: the
left bank is 5 m from the lanes and the right bank is 15 m from them. On the
right, the first rows stand on the island and the others stand behind the
second channel. After the finish and behind the start there is no race, thus
willows and alders stand at the water there.

The woods have gaps. A closed wall of trees along 2 km hides the hills and
shows no speed.
"""
import math
import random

import bpy
from mathutils import Vector, noise
from mathutils.bvhtree import BVHTree

import land
import rowing_course as course

PREFIX = "environment:row:"
TIERS = ("low", "medium", "high", "ultra")
LEFT, RIGHT = 1, -1                  # the sign of the Blender y of the bank
EDGE = {LEFT: course.EDGE["left"], RIGHT: course.EDGE["right"]}        # from the centreline to the water
TREE_LINE = {LEFT: 60.0 - course.FREE_WATER, RIGHT: 60.0 - course.TRAFFIC}
# The mesh of each role.
WATER, MIXED, SLIM, POPLAR = "tree-willow", "tree-alder", "tree-birch", "tree-poplar"
CROWN = {WATER: 5.2, MIXED: 3.7, SLIM: 2.8, POPLAR: 1.8}

# The belts: (bank, first, last, kind). "avenue" is a row of poplars, "wood"
# a closed wood with an edge of shrubs, "grove" loose groups, "field" a tree
# now and then.
BELTS = [
    (LEFT, -300, -60, "wood"), (LEFT, -60, 60, "field"), (LEFT, 60, 330, "grove"), (LEFT, 330, 640, "avenue"), (LEFT, 640, 720, "field"),
    (LEFT, 720, 1080, "wood"), (LEFT, 1080, 1290, "grove"), (LEFT, 1290, 1560, "avenue"), (LEFT, 1560, 1640, "field"), (LEFT, 1640, 1850, "grove"),
    (RIGHT, -300, 180, "wood"), (RIGHT, 180, 290, "field"), (RIGHT, 290, 560, "grove"), (RIGHT, 560, 900, "wood"), (RIGHT, 900, 1010, "field"),
    (RIGHT, 1010, 1300, "avenue"), (RIGHT, 1300, 1480, "grove"), (RIGHT, 1480, 1830, "wood"), (RIGHT, 1830, 1940, "field"), (RIGHT, 1940, 2290, "wood"),
]
# The venue: (kind, course distance, d, scale). A row of poplars behind the
# buildings, and trees on the lawns between them.
VENUE = [
    *((POPLAR, 1862 + 13.5 * k, 62 + 1.5 * math.sin(k * 2.1), 0.84 + 0.1 * math.sin(k * 1.7)) for k in range(24)),
    (MIXED, 1866, 57, 0.95), (WATER, 1849, 55, 0.9), (MIXED, 1878, 56, 1.05), (MIXED, 2078, 31, 0.95), (SLIM, 2084, 38, 0.9), (MIXED, 2100, 33, 0.9), (SLIM, 2094, 41, 1.0),
    (WATER, 2168, 12, 1.0), (MIXED, 2173, 24, 1.05), (WATER, 2182, 9, 0.85), (MIXED, 2166, 38, 1.1), (SLIM, 2179, 34, 1.1), (MIXED, 2020, 36, 1.0),
]
# The trees at the water beyond the finish and behind the start: (kind, x, y, scale).
SHORE = [
    (WATER, 110, -70, 1.0), (MIXED, 124, -62, 0.9), (WATER, 136, -40, 1.05), (MIXED, 133, -26, 0.85), (MIXED, 146, -34, 1.1), (SLIM, 150, -14, 1.0), (WATER, 134, -6, 0.8),
    (WATER, 134, 22, 0.95), (MIXED, 139, 10, 0.9), (SLIM, 148, 30, 1.1), (MIXED, 133, 40, 1.0), (MIXED, 152, 44, 1.15), (WATER, 96, -70, 0.95), (MIXED, 42, -71, 1.0), (SLIM, 34, -74, 1.0),
    (WATER, 22, -70, 1.05), (MIXED, 6, -72, 0.9), (MIXED, -16, -70, 1.1), (WATER, -44, -71, 0.95),
    (WATER, -2216, 24, 1.0), (MIXED, -2220, 8, 0.95), (MIXED, -2214, -12, 1.05), (WATER, -2216, -30, 0.9), (SLIM, -2225, -2, 1.1), (MIXED, -2204, -50, 1.0), (WATER, -2202, 48, 1.0),
    (WATER, -2178, 53, 1.0), (MIXED, -2160, 58, 0.9), (WATER, -2142, 52, 0.95), (MIXED, -2184, -66, 1.0), (WATER, -2126, -70, 1.05), (SLIM, -2118, -72, 1.0), (MIXED, -2124, 58, 1.0),
]
# The beds of reed at the water: (bank, first, last). FM: reeds of a low
# height absorb the waves.
BEDS = [(LEFT, -100, -62), (LEFT, 70, 236), (LEFT, 264, 486), (LEFT, 760, 985), (LEFT, 1140, 1238), (LEFT, 1262, 1330), (LEFT, 1520, 1735),
        (RIGHT, -62, -35), (RIGHT, 40, 235), (RIGHT, 265, 420), (RIGHT, 610, 735), (RIGHT, 765, 985), (RIGHT, 1015, 1120), (RIGHT, 1330, 1485), (RIGHT, 1515, 1735), (RIGHT, 1765, 1960), (RIGHT, 2050, 2128)]


def plant(footprints):
    """Puts each plant on the ground. `footprints` are the rectangles of the structures."""
    r = random.Random(20261217); count = {}; taken = []
    meshes = {o.name[len(PREFIX):]: o.data for o in bpy.data.collections["vegetation-variants"].objects}
    bpy.context.view_layer.update(); graph = bpy.context.evaluated_depsgraph_get()
    trees = [BVHTree.FromObject(bpy.data.objects[PREFIX + name], graph) for name in ("terrain", "far-bank")]
    start = course.point(0)[0]

    def ground(x, y, reach):
        low = 1e9
        for dx, dy in ((0, 0), (reach, 0), (-reach, 0), (0, reach), (0, -reach)):
            hit = next((h for t in trees if (h := t.ray_cast(Vector((x + dx, y + dy, 500)), Vector((0, 0, -1)))[0])), None)
            if hit is None: return None
            low = min(low, hit.z)
        return low

    def clear(x, y, margin):
        return not any(x0 - margin <= x <= x1 + margin and z0 - margin <= -y <= z1 + margin for x0, x1, z0, z1 in footprints.values())

    def put(kind, x, y, scale, tier, tint=(0.94, 1.0), reach=0.3, yaw=None, sink=0.03):
        z = ground(x, y, reach)
        if z is None: return
        n = count[kind] = count.get(kind, 0) + 1
        o = bpy.data.objects.new(f"{kind}-{n:04d}", meshes[kind]); o.location = (x, y, z - sink)
        o.rotation_euler = (0, 0, r.uniform(0, 6.283) if yaw is None else yaw); o.scale = (scale,) * 3
        k = r.uniform(*tint); w = r.uniform(-0.05, 0.05); o.color = (min(k * (1 + w), 1), min(k, 1), min(k * (1 - w), 1), 1)
        bpy.data.collections["vegetation-" + TIERS[tier]].objects.link(o)

    def tree(kind, x, y, scale, tier, apart=0.62):
        own = CROWN[kind] * scale * apart
        if any((x - a) ** 2 + (y - b) ** 2 < (own + c) ** 2 for a, b, c in taken[-260:]): return False
        if not clear(x, y, CROWN[kind] * scale + 0.4) or land.shore(x, y) < 4.5: return False
        taken.append((x, y, own)); put(kind, x, y, scale, tier, (0.84, 1.0)); return True

    tier_of = lambda: r.choices((0, 1, 2), (0.5, 0.25, 0.25))[0]
    for kind, s, d, scale in VENUE: tree(kind, start + s, EDGE[LEFT] + d, scale, 0 if len(taken) % 3 else 1)
    for kind, x, y, scale in SHORE: tree(kind, x, y, scale, 0 if len(taken) % 3 else 1, 0.4)
    for bank, first, last, kind in BELTS:
        # On the right, a row that does not fit on the island goes behind the second channel.
        over = course.ISLAND - 9.0 if bank == RIGHT else 1e9; line = TREE_LINE[bank]
        at = lambda s, d: (start + s, bank * (EDGE[bank] + (d if d <= over else d + course.SECOND_CHANNEL + 18.0))); seed = first * 0.01 + bank
        if kind == "avenue":
            s = first + 8
            while s < last - 4:
                tree(POPLAR, *at(s, line + 3 + r.uniform(-0.3, 0.3)), r.uniform(0.82, 1.0), 0 if round(s / 13) % 2 else 1)
                s += 13.0 + r.uniform(-0.5, 0.5)
        pace, rows, keep = {"avenue": (34, (41, 63), 0.6), "wood": (7.2, (3, 10, 18, 27, 38, 51), 0.93), "grove": (11, (4, 14, 26, 41), 0.5), "field": (40, (9, 43), 0.6)}[kind]
        for row, d0 in enumerate(rows):
            s = first + r.uniform(0, pace)
            while s < last:
                d = line + d0 + r.uniform(-3.4, 3.4) + (5 * math.sin(s / 41 + seed) if kind == "wood" else 0)
                group = 0.5 + 0.5 * noise.noise(Vector((s / 33, row * 0.7, seed)))
                if (group < keep if kind != "grove" else group > keep):
                    species = r.choices((MIXED, WATER, SLIM), (0.46, 0.30, 0.24) if row else (0.5, 0.36, 0.14))[0]
                    tree(species, *at(s, max(d, line)), r.uniform(0.82, 1.18) * (0.9 if row == 0 else 1.06), tier_of())
                s += pace * r.uniform(0.75, 1.3)
        # The edge of the wood: shrubs, which hide the trunks.
        if kind in ("wood", "grove"):
            s = first
            while s < last:
                if noise.noise(Vector((s / 24, 3.0, seed))) > (-0.25 if kind == "wood" else 0.1):
                    x, y = at(s, line - 2.5 + r.uniform(-2.5, 2))
                    if clear(x, y, 2.5) and land.shore(x, y) > 3: put("shrub", x, y, r.uniform(0.6, 1.15), tier_of(), (0.84, 1.0), 0.7)
                s += r.uniform(5, 10)
    # The woods of the hills, behind the land of the course.
    for _ in range(5200):
        x, y = r.uniform(land.X0 - 640, land.X1 + 640), r.uniform(-700, 700); d = land.shore(x, y)
        if not 120 < d < 620 or r.random() > 0.35 + 0.65 * land.step(700, 130, d): continue
        if noise.noise(Vector((x / 130, y / 130, 3.1))) < 0.16: continue
        tree(r.choices((MIXED, WATER, SLIM), (0.44, 0.34, 0.22))[0], x, y, r.uniform(0.95, 1.4), tier_of(), 0.75)
    # Shrubs at the water where no boats race.
    for kind, x, y, scale in SHORE:
        for _ in range(2):
            a, b = x + r.uniform(-6, 6), y + r.uniform(-6, 6)
            if land.shore(a, b) > 2.2 and clear(a, b, 2.5): put("shrub", a, b, r.uniform(0.5, 1.0), tier_of(), (0.84, 1.0), 0.7)
    marks = [start + b for b in course.BOARDS]
    for bank, first, last in BEDS:
        for row in range(3):
            s = first + r.uniform(0, 2)
            while s < last:
                x = start + s; y0 = bank * EDGE[bank]; gap = noise.noise(Vector((s / 17, row * 0.35, first * 0.1)))
                # The row follows the true waterline.
                # The bed is wide in its middle and goes to nothing at its ends,
                # and its edge has small bays.
                bay = 0.7 * noise.noise(Vector((s / 6.5, 9.0, first * 0.1))); full = gap + 0.3 - 0.45 * max(0, 1 - min(s - first, last - s) / 14)
                o = next((k * 0.2 for k in range(-18, 19) if land.shore(x, y0 + bank * k * 0.2) > -0.5 - 0.7 * row + bay), None)
                if o is None: s += 2; continue           # a cut
                y = y0 + bank * max(o + r.uniform(-0.3, 0.3), -2.35)        # clear of the free water
                if full > 0.22 * row and clear(x, y, 0.8) and min(abs(x - m) for m in marks) > 3.4:
                    put("reeds", x, y, r.uniform(0.62, 0.98) * min(1, 0.72 + 0.9 * max(full - 0.22 * row, 0)), (0, 1, 1, 2)[count.get("reeds", 0) % 4], (0.82, 1.0), 0.1, (math.pi if bank > 0 else 0) + r.uniform(-0.4, 0.4))
                s += r.uniform(1.7, 2.8) + 0.5 * row
    # Tussocks of sedge on the bank between the beds: the reed mesh, small.
    for bank in (LEFT, RIGHT):
        s = -105.0
        while s < 2150:
            s += r.uniform(3.5, 11); x = start + s; d = r.choice((0.5, 0.9, 1.6, 2.6, 4.2)); y = bank * (EDGE[bank] + d + r.uniform(-0.3, 0.3))
            if bank == LEFT and land.at_venue(x, y) > 0.3 or not clear(x, y, 0.8) or noise.noise(Vector((s / 29, bank, 5.0))) < -0.05: continue
            if min(abs(x - m) for m in marks) < 4 or land.shore(x, y) < 0.2: continue
            put("reeds", x, y, r.uniform(0.3, 0.46), r.choice((1, 2, 2)), (0.8, 0.95), 0.1, None, 0.0)
    print("planted", count)
