# SPDX-License-Identifier: GPL-3.0-or-later
"""The landing of the boathouse: the concrete apron from the bays to the top
of the bank, and three pontoons along the shore.

FM (B.7.5): a pontoon is 4 m by 18 m or more and its edge is 10 cm or less
above the water. FM permits no wall at the water, thus the bank stays a slope
and each pontoon has a gangway. The left bank has 5 m of free water before
the buoys of lane 1 (R4). A pontoon at a right angle to the shore goes into
lanes 1 and 2, where the boats row, thus the pontoons are 4 m wide and lie
along the bank, their outer edge 4.9 m from it."""
from kit import *
from stage import look
DECK, EDGE, FLOAT, STEEL = "#948a7c", "#c9c8c1", "#2e3336", "#9aa0a4"
WIDE, LONG, GAP, APART = 4.0, 24.0, 0.8, 27.0             # the pontoons, the water between them and the bank, their centres
AT, TOP = 2138.0, 1.16                                      # the middle of the boathouse, and the level of the apron
p = Part(2)
def slab(x0, x1, y0, y1, z, col, cls="concrete", e=0.012):
    p.face([(x0 + e, y0 + e, z), (x1 - e, y0 + e, z), (x1 - e, y1 - e, z), (x0 + e, y1 - e, z)], cls, col,
           [(x0, y0), (x1, y0), (x1, y1), (x0, y1)], out=(0, 0, 1))
# The apron: cast bays of 4 m with open joints, and a kerb at the bank.
X0, X1, Y0, Y1 = -18.0, 18.0, 4.8, 18.4; n = 9; ys = [Y0 + 0.5, 8.1, 11.4, 14.8, Y1]
for k in range(n):
    a, b = X0 + (X1 - X0) * k / n, X0 + (X1 - X0) * (k + 1) / n
    for y0, y1 in zip(ys, ys[1:]): slab(a, b, y0, y1, TOP, p.jitter("#a19f98", 0.08))
    slab(a, b, Y0, Y0 + 0.5, TOP + 0.06, p.jitter("#b0aea6", 0.05))
    p.face([(a, Y0, TOP - 0.7), (b, Y0, TOP - 0.7), (b, Y0, TOP + 0.06), (a, Y0, TOP + 0.06)], "concrete", p.jitter("#a3a199"), out=(0, -1, 0))
    p.face([(a, Y0 + 0.5, TOP - 0.02), (b, Y0 + 0.5, TOP - 0.02), (b, Y0 + 0.5, TOP + 0.06), (a, Y0 + 0.5, TOP + 0.06)], "concrete", "#8f8d85", out=(0, 1, 0))
p.face([(X0, Y0, TOP - 0.008), (X1, Y0, TOP - 0.008), (X1, Y1, TOP - 0.008), (X0, Y1, TOP - 0.008)], "concrete", "#4a4843", out=(0, 0, 1))
for s, x in ((-1, X0), (1, X1)):
    p.face([(x, Y0, TOP - 0.7), (x, Y1, TOP - 0.5), (x, Y1, TOP), (x, Y0, TOP + 0.06)], "concrete", "#98968e", out=(s, 0, 0))
for k in range(18): slab(-13 + k * 26 / 18, -13 + (k + 1) * 26 / 18, 14.7, 14.95, TOP + 0.006, "#3c4042", "metal", 0.004)   # the drain along the bays

def cleat(q, x, y, z):
    q.box(x - 0.03, x + 0.03, y - 0.03, y + 0.03, z, z + 0.07, "metal", STEEL, skip="d"); q.beam((x, y - 0.13, z + 0.08), (x, y + 0.13, z + 0.08), 0.035, 0.03, "metal", STEEL, up=(1, 0, 0))
def pile(q, x, y, top, r=0.12):
    q.tube([(x, y, -0.95), (x, y, -0.02), (x, y, 0.12), (x, y, 0.4), (x, y, top)], r, 9, "metal", "#848b90", caps=False)
    q.tube([(x, y, top - 0.01), (x, y, top + 0.02), (x, y, top + 0.1)], [r * 1.1, r * 1.1, 0.01], 9, "metal", "#e4e3dd")
def pontoon(x):
    """Four floating modules of 6 m by 4 m along the bank. The pontoon is drawn
    along y, then turned along the bank; its guide piles are between it and
    the bank."""
    q = Part(round(x) + 70); z, h, y1 = 0.10, WIDE / 2, LONG / 2; y0 = -y1
    for m in range(4):
        a, b = y0 + LONG * m / 4 + 0.03, y0 + LONG * (m + 1) / 4 - 0.03
        for k in range(5):                                   # the boards go across the pontoon
            c, d = a + (b - a) * k / 5, a + (b - a) * (k + 1) / 5
            q.face([(-h, c, z), (h, c, z), (h, d, z), (-h, d, z)], "deck", q.jitter(DECK, 0.09), grain=(1, 0, 0), out=(0, 0, 1))
        for s in (-1, 1):
            q.box(min(s * h, s * (h + 0.07)), max(s * h, s * (h + 0.07)), a, b, z - 0.17, z + 0.012, "float", EDGE)
            for k in range(2): c = a + (b - a) * (k + 0.5) / 2; q.box(min(s * (h - 0.15), s * (h - 1.15)), max(s * (h - 0.15), s * (h - 1.15)), c - 1.15, c + 1.15, -0.34, z - 0.05, "float", FLOAT, skip="u")
        if m: q.box(-h, h, a - 0.1, a + 0.04, z, z + 0.016, "metal", STEEL, skip="d")
        for s in (-1, 1): cleat(q, s * (h - 0.16), (a + b) / 2, z)
    q.box(-h - 0.07, h + 0.07, y0 - 0.05, y0 + 0.03, z - 0.17, z + 0.012, "float", EDGE); q.box(-h - 0.07, h + 0.07, y1 - 0.03, y1 + 0.05, z - 0.17, z + 0.012, "float", EDGE)
    for y in (y0 + 0.8, 0.0, y1 - 0.8):                      # the guide piles, on the side of the bank
        pile(q, h + 0.24, y, 1.5); q.box(h + 0.02, h + 0.42, y - 0.19, y + 0.19, 0.03, 0.09, "metal", STEEL)
    p.add(q, Matrix.Translation((x, -(GAP + h), 0)) @ Matrix.Rotation(math.pi / 2, 4, "Z"))
def gangway(x):
    """The gangway, 2.4 m wide, from the apron to the deck of a pontoon: two
    trusses and the deck between them."""
    q = Part(round(x) + 90); z = 0.10
    g0, g1 = (-GAP - 1.1, z + 0.05), (Y0 + 0.1, TOP + 0.05)
    P = lambda t: (g0[0] + (g1[0] - g0[0]) * t, g0[1] + (g1[1] - g0[1]) * t)
    for k in range(6):
        (ya, za), (yb, zb) = P(k / 6), P((k + 1) / 6); q.face([(-1.2, ya, za), (1.2, ya, za), (1.2, yb, zb), (-1.2, yb, zb)], "deck", q.jitter(DECK), grain=(1, 0, 0), out=(0, 0, 1))
        for s in (-1, 1): q.beam((s * 1.24, ya, za + (0.98 if k % 2 else 0)), (s * 1.24, yb, zb + (0 if k % 2 else 0.98)), 0.04, 0.04, "metal", STEEL)
    for s in (-1, 1):
        for d in (-0.06, 0.98): q.beam((s * 1.24, g0[0], g0[1] + d), (s * 1.24, g1[0], g1[1] + d), 0.06, 0.12 if d < 0 else 0.06, "metal", STEEL)
        for y, zz in (g0, g1): q.beam((s * 1.24, y, zz - 0.06), (s * 1.24, y, zz + 0.98), 0.05, 0.05, "metal", STEEL, up=(0, 1, 0))
    p.add(q, Matrix.Translation((x, 0, 0)))
for k in (-1, 0, 1): pontoon(k * APART); gangway(k * 16.5)            # the outer gangways land on the inner ends of their pontoons
m = bank(AT, 0.0); place("landing", p, m, ground=0.0, wet=True)
w = lambda x, y, z: m @ Vector((x, y, z))
look("02a", w(-30, -44, 2.2), w(-2, 4, 2.4), 26); look("02b", w(14, -34, 1.7), w(20, -6, 0.6), 28)
