# SPDX-License-Identifier: GPL-3.0-or-later
"""Steps 1 and 2: the ground of the course and the hills behind it.

The water is a straight basin with round corners (`rowing_course.py`). Behind
an island on the right is the second channel, where the crews warm up, and
two cuts join it to the basin. The ground is a band of faces along the shore
of the basin. Its rows are at fixed distances from the water, thus the bank,
the road, the lawn and the shores of the second channel have clean edges. Its
columns are near each other only where the shore bends, at the cuts and at
the buildings.

FM (B.2.1) gives the bank: no vertical wall, and a slope of 1:4 to 1:6.
"""
import math

import bpy
from mathutils import Vector, noise

import rowing_course as course

PREFIX = "environment:row:"
CORNER = 30.0                      # the radius of the corners of the basin
X0, X1 = course.FINISH_X - course.COURSE - course.BEHIND, course.FINISH_X + course.BEYOND
LEFT, RIGHT = course.EDGE["left"], -course.EDGE["right"]      # the Blender y of the two shores
# The second channel (Blender y), and the middle of each cut (x).
CHANNEL = (RIGHT - course.ISLAND - course.SECOND_CHANNEL, RIGHT - course.ISLAND)
CUTS = tuple(course.point(d)[0] for d in course.CUTS); CUT_HALF = course.CUT_WIDTH / 2
# The venue on the left bank (x), where the shore is straight.
VENUE = (-215.0, 112.0)
# The height of the ground by its distance from the water.
PROFILE = [(-60, -2.2), (-8, -1.6), (0, 0.0), (4.5, 0.9), (6.5, 1.0), (11, 1.02), (35, 1.35), (60, 1.8), (100, 2.6), (150, 3.6)]
# The rows of the left bank and of the right bank. The right rows have the two
# shores of the second channel.
ROWS = [-8, -2.5, 0, 1.4, 2.8, 4.5, 6.6, 7.4, 10.4, 11.2, 16, 21, 28, 38, 50, 62, 72, 82, 94, 106, 120, 150]
ISLE = [-8, -2.5, 0, 1.4, 2.8, 4.5, 6.6, 7.4, 10.4, 11.2, 18, 32, 48, 60, 67.5, 72, 80, 104, 128, 136, 140.5, 150]
FAR_ROWS = [150, 195, 250, 320, 400, 490, 590, 700, 830]

LAWN = Vector((0.085, 0.142, 0.036))
MEADOW = Vector((0.112, 0.152, 0.050))
WOOD = Vector((0.052, 0.088, 0.026))
BANK = Vector((0.150, 0.118, 0.078))
BED = Vector((0.060, 0.056, 0.042))
ROAD = Vector((0.235, 0.215, 0.180))


def step(a, b, x):
    t = min(max((x - a) / (b - a), 0), 1)
    return t * t * (3 - 2 * t)


def cloud(x, y, size, seed):
    return 0.5 + 0.5 * noise.fractal(Vector((x / size, y / size, seed)), 0.8, 2.1, 3)


def box_distance(x, y, x0, x1, y0, y1, r):
    """The signed distance to a rectangle with round corners, less than 0 inside."""
    qx = abs(x - (x0 + x1) / 2) - (x1 - x0) / 2 + r
    qy = abs(y - (y0 + y1) / 2) - (y1 - y0) / 2 + r
    return math.hypot(max(qx, 0), max(qy, 0)) + min(max(qx, qy), 0) - r


def wild(x, y):
    """The share of a natural shore: 0 along the venue, 1 far from it."""
    at_start = (1 - step(40, 75, abs(x - course.point(0)[0]))) * step(0, 30, y)
    return 1 - max(at_venue(x, y), at_start)


def at_venue(x, y):
    """1 on the level ground of the buildings, 0 away from it."""
    return step(VENUE[0] - 30, VENUE[0], x) * (1 - step(VENUE[1], VENUE[1] + 25, x)) * step(0, 30, y)


def basin(x, y):
    """The distance from the water of the course."""
    return box_distance(x, y, X0, X1, RIGHT, LEFT, CORNER)


def shore(x, y):
    """The distance from the water."""
    channel = box_distance(x, y, CUTS[0] - CUT_HALF, CUTS[1] + CUT_HALF, *CHANNEL, 8)
    cut = min(box_distance(x, y, c - CUT_HALF, c + CUT_HALF, CHANNEL[1] - 20, RIGHT + 10, 4) for c in CUTS)
    wave = 1.1 * noise.noise(Vector((x / 34, y / 34, 4.0))) + 0.5 * noise.noise(Vector((x / 11, y / 11, 9.0)))
    return min(basin(x, y), channel, cut) + 0.8 * wave * wild(x, y)


def height(x, y):
    """The height law of the ground."""
    d = shore(x, y)
    z = PROFILE[-1][1]
    for (a, za), (b, zb) in zip(PROFILE, PROFILE[1:]):
        if d <= b:
            z = za + (zb - za) * max(0.0, (d - a) / (b - a))
            break
    # The buildings stand on level ground.
    level = at_venue(x, y) * (1 - step(46, 80, d))
    if d > 11:
        z += (1.02 + 0.003 * (d - 11) - z) * level
    rough = step(22, 70, d) * (1 - level)
    z += rough * (2.2 * noise.noise(Vector((x / 70, y / 70, 2.0))) + 0.5 * noise.noise(Vector((x / 19, y / 19, 6.0))))
    if d > 150:
        ridge = 0.5 + 0.5 * noise.fractal(Vector((x / 620, y / 420, 12.0)), 0.9, 2.1, 4)
        z += 78 * step(210, 720, d) * (0.18 + 0.82 * ridge) * (1 - 0.45 * step(720, 840, d))
    return z


def frame():
    """The columns: (a point of the shore, its outward direction, the share of the right rows)."""
    cols = []

    def run(x0, x1, pace):
        x = x0
        while x < x1 - 1e-6:
            yield x
            x += min(pace(x), x1 - x)
    xa, xb, yl, yr = X0 + CORNER, X1 - CORNER, LEFT - CORNER, RIGHT + CORNER
    at_cut = lambda x: min(abs(x - c) for c in CUTS)
    near = lambda x: 8.0 if VENUE[0] - 30 < x < VENUE[1] + 10 else 22.0
    cols += [((x, LEFT), (0, 1), 0) for x in run(xa, xb, near)]                                     # the left bank
    arc = lambda cx, cy, a0, right: [((cx + CORNER * math.cos(a), cy + CORNER * math.sin(a)), (math.cos(a), math.sin(a)), right)
                                     for a in (math.radians(a0 - 90 * k / 8) for k in range(8))]
    cols += arc(xb, yl, 90, 0)
    cols += [((X1, y), (1, 0), 0) for y in (12, 5, -2, -9, -16)]
    cols += arc(xb, yr, 0, 0)
    # The right bank: its columns follow the edges of the two cuts.
    edges = sorted(c + s * (CUT_HALF + e) for c in CUTS for s in (-1, 1) for e in (-14, -8, -3, 0, 2.5, 4.5, 8, 14))
    xs = sorted({round(x, 2) for x in [*edges, *run(xa, xb, lambda x: 22.0)] if xa <= x <= xb and (x in edges or at_cut(x) > CUT_HALF + 20)}, reverse=True)
    cols += [((x, RIGHT), (0, -1), 1) for x in xs]
    cols += arc(xa, yr, 270, 0)
    cols += [((X0, y), (-1, 0), 0) for y in (-16, -9, -2, 5, 12)]
    cols += arc(xa, yl, 180, 0)
    return cols


def band(name, rows, colour):
    """Makes one band of faces around the basin."""
    cols = frame(); n = len(cols); points = []
    for left, right in zip(rows, ISLE if rows is ROWS else rows):
        for (x, y), (nx, ny), share in cols:
            d = left + (right - left) * share
            px, py = x + nx * d, y + ny * d
            points.append((px, py, height(px, py)))
    faces = []
    for j in range(len(rows) - 1):
        for i in range(n):
            a, b = j * n + i, j * n + (i + 1) % n
            faces.append((a, a + n, b + n, b))
    full = PREFIX + name
    for data in (bpy.data.objects, bpy.data.meshes):
        if full in data:
            data.remove(data[full])
    mesh = bpy.data.meshes.new(full)
    mesh.from_pydata(points, [], faces)
    if mesh.polygons[0].normal.z < 0:
        mesh.flip_normals()
    mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    attribute = mesh.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
    for vertex, c in zip(mesh.vertices, attribute.data):
        c.color = (*colour(*vertex.co), 1)
    obj = bpy.data.objects.new(full, mesh)
    bpy.data.collections["land"].objects.link(obj)
    return obj


def ground_colour(x, y, z):
    """The paint of the ground. A green gets the grass map (`RowingLandMaterial.qml`)."""
    d = shore(x, y)
    venue = at_venue(x, y)
    mown = max(venue * (1 - step(70, 90, d)), 1 - step(14, 20, d))
    dry = step(0.42, 0.68, cloud(x, y, 31, 1.7)) * (1 - 0.85 * mown)
    c = LAWN.lerp(MEADOW, dry) * (0.90 + 0.22 * cloud(x, y, 13, 8.1))
    c = c.lerp(WOOD, 0.6 * step(40, 75, d) * step(0.40, 0.6, cloud(x, y, 60, 5.2)) * (1 - venue))
    # The road for the umpires and the cameras, 3 m wide, on each bank. At
    # the venue it goes behind the tower and the stand.
    at = 8.9 if venue < 0.5 else None
    if at is not None and abs(basin(x, y) - at) < 1.9 and d > 6 and x < X1 - CORNER + 10:
        c = ROAD * (0.9 + 0.2 * cloud(x, y, 9, 3.0))
    worn = 1 - step(0.10, 0.42, z)
    c = c.lerp(BANK * (0.82 + 0.36 * cloud(x, y, 6, 2.2)), worn)
    return c.lerp(BED, 1 - step(-0.30, -0.02, z))


def hill_colour(x, y, z):
    field = step(0.48, 0.60, cloud(x, y, 190, 9.3))
    return WOOD.lerp(MEADOW, field) * (0.85 + 0.3 * cloud(x, y, 60, 3.3))


def make():
    band("terrain", ROWS, ground_colour)
    band("far-bank", FAR_ROWS, hill_colour)
