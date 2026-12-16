# SPDX-License-Identifier: GPL-3.0-or-later
"""The footbridge to the island, over the cut beyond the finish: a cambered steel truss
in two spans of 18 m, on three pairs of columns. FM (B.2.1) puts a bridge
beyond the finish line and gives 25 m or more of width below it."""
from kit import *
from stage import look, ground
AT = rowing_course.CUTS[1]        # over the cut to the second channel
RED, STEEL, DECK, CONC = "#8c2f28", "#8f959a", "#93897b", "#9d9b94"
p = Part(7); m = bank(AT, 15.0, "right") @ Matrix.Rotation(math.pi / 2, 4, "Z")        # y is along the course, across the cut
Y0, Y1, N = -18.0, 18.0, 16; HW = 1.05
def soffit(y): t = (2 * (y - Y0) / (Y1 - Y0) - 1); return 3.30 + 1.0 * (1 - t * t)
ys = [Y0 + (Y1 - Y0) * k / N for k in range(N + 1)]
for s in (-1, 1):
    x = s * HW
    for a, b in zip(ys, ys[1:]):
        p.beam((x, a, soffit(a) + 0.09), (x, b, soffit(b) + 0.09), 0.14, 0.18, "paint", RED, ends=a == Y0 or b == Y1)
        p.beam((x, a, soffit(a) + 1.42), (x, b, soffit(b) + 1.42), 0.12, 0.12, "paint", RED, ends=a == Y0 or b == Y1)
        p.beam((x - s * 0.1, a, soffit(a) + 1.12), (x - s * 0.1, b, soffit(b) + 1.12), 0.05, 0.09, "deck", "#a38a68", ends=False)
    for k, y in enumerate(ys):
        p.beam((x, y, soffit(y) + 0.16), (x, y, soffit(y) + 1.38), 0.07, 0.07, "paint", RED, up=(0, 1, 0), ends=False)
        if k < N:                                         # the diagonals fall to the middle of the span
            a, b = (y, ys[k + 1]) if k < N / 2 else (ys[k + 1], y)
            p.beam((x, a, soffit(a) + 1.38), (x, b, soffit(b) + 0.16), 0.045, 0.06, "paint", RED, ends=False)
            for h in (0.48, 0.66, 0.84, 1.0): p.tube([(x - s * 0.05, y, soffit(y) + h), (x - s * 0.05, ys[k + 1], soffit(ys[k + 1]) + h)], 0.007, 3, "metal", STEEL, caps=False)
for a, b in zip(ys, ys[1:]):
    q = [(-HW + 0.07, a, soffit(a) + 0.24), (HW - 0.07, a, soffit(a) + 0.24), (HW - 0.07, b, soffit(b) + 0.24), (-HW + 0.07, b, soffit(b) + 0.24)]
    p.face(q, "deck", p.jitter(DECK), grain=(1, 0, 0), out=(0, 0, 1)); p.face([(x, y, z - 0.06) for x, y, z in q], "deck", "#6b5c4b", grain=(1, 0, 0), out=(0, 0, -1))
for k, y in enumerate(ys):
    p.box(-HW, HW, y - 0.05, y + 0.05, soffit(y) + 0.02, soffit(y) + 0.17, "paint", RED, skip="lr")
    if k < N: p.beam((-HW, y, soffit(y) + 0.06), (HW, ys[k + 1], soffit(ys[k + 1]) + 0.06), 0.03, 0.03, "paint", RED, ends=False)
TOP = soffit(Y0) + 0.24
# The columns: raked pairs on concrete piers, tied by a cross.
for y, s in ((Y0 + 0.25, -1), (0.0, 1), (Y1 - 0.25, 1)):
    for x in (-1, 1): p.tube([(x * 1.45, y, 0.5), (x * HW, y, soffit(y) + 0.02)], 0.11, 10, "paint", RED)
    p.beam((-1.35, y, 1.2), (1.12, y, 3.0), 0.05, 0.05, "paint", RED); p.beam((1.35, y, 1.2), (-1.12, y, 3.0), 0.05, 0.05, "paint", RED)
    o = [(-1.75, -0.42), (1.75, -0.42), (2.2, 0.0), (1.75, 0.42), (-1.75, 0.42), (-2.2, 0.0)]      # cutwaters at the ends
    zs = (-0.9, -0.03, 0.12, 0.42, 0.5)
    for z0, z1 in zip(zs, zs[1:]):
        g = 0.94 if z1 == 0.5 else 1.0
        for (a, b), (c, d) in zip(o, o[1:] + o[:1]): p.face([(a, y + b, z0), (c, y + d, z0), (c * g, y + d * g, z1), (a * g, y + b * g, z1)], "concrete", CONC, out=(a + c, b + d, 0))
    p.face([(a * 0.94, y + b * 0.94, 0.5) for a, b in o], "concrete", "#a9a7a0", out=(0, 0, 1))
# The stairs: two flights and a landing at each end.
def stairs(y, d, z1):
    go, n1 = 0.29, 11; z = TOP; total = round((TOP - z1) / 0.172); r = (TOP - z1) / total; y = y + d * 0.0
    p.box(-HW, HW, min(y, y + d * 0.5), max(y, y + d * 0.5), TOP - 0.07, TOP, "deck", DECK, grain=(1, 0, 0)); y += d * 0.5
    k = 0; marks = [(y - d * 0.5, TOP), (y, TOP)]
    for n in (n1, total - n1):
        a = y; za = z
        for i in range(n):
            z -= r; y0, y1 = y, y + d * go; y = y1
            p.box(-HW + 0.06, HW - 0.06, min(y0, y1) - 0.02, max(y0, y1), z - 0.045, z, "deck", p.jitter(DECK), grain=(1, 0, 0))
        for s in (-1, 1): p.beam((s * HW, a, za - 0.1), (s * HW, y, z - 0.02), 0.06, 0.26, "paint", RED)
        marks.append((y, z))
        if n == n1:
            p.box(-HW, HW, min(y, y + d * 1.1), max(y, y + d * 1.1), z - 0.07, z, "deck", DECK, grain=(1, 0, 0)); p.box(-HW, HW, min(y, y + d * 1.1), max(y, y + d * 1.1), z - 0.2, z - 0.07, "paint", RED)
            for s in (-1, 1):
                for yy in (y + d * 0.15, y + d * 0.95): p.box(s * HW - 0.05, s * HW + 0.05, yy - 0.05, yy + 0.05, max(-0.3, (ground(*(m @ Vector((0, yy, 0))).xy) or -0.1) - 0.2), z - 0.15, "paint", RED, skip="du")
            y += d * 1.1; marks.append((y, z))
    for s in (-1, 1): rail(p, [(s * HW, a, b) for a, b in marks], infill="wires", post=1.45, col=RED, cls="paint", h=1.1)
    p.box(-1.3, 1.3, min(y - d * 0.35, y + d * 0.9), max(y - d * 0.35, y + d * 0.9), z - 0.35, z, "concrete", CONC)
    print("  a stair ends at %.2f, %.2f m" % (y, z))
w = lambda x, y, z: m @ Vector((x, y, z))
for y, d in ((Y0, -1), (Y1, 1)):
    foot = w(0, y + d * 7.0, 0); stairs(y, d, ground(foot.x, foot.y) + 0.04)
place("course-bridge", p, m, ground=0.0, wet=True)
look("06a", w(-44, -10, 2.0), w(0, 1, 2.6), 30); look("06b", w(-12, -6, 2.0), w(0, 4, 3.4), 24)
