# SPDX-License-Identifier: GPL-3.0-or-later
"""The stand for the spectators before the finish line. FM (B.12): parallel to
the lanes, 15 to 20 m from the water, and it does not close the view of the
finish tower to the course."""
from kit import *
from stage import look, ground
p = Part(12); L, N, RISE, GO = 54.0, 9, 0.42, 0.82; X = L / 2
CONC, SEAT, STEEL, ROOF, OAK = "#a5a39c", "#35566f", "#8f959a", "#d9d8d1", "#b79a76"
BASE = 1.15; BAYS = 9; B = L / BAYS
# The front wall, the steps and the seats: a bench of boards on each step, with aisles.
p.wall((-X, 0, 0), (1, 0, 0), (0, 0, 1), L, BASE, [], "concrete", CONC, (0, -1, 0), cut=(0.35,))
for k in range(N):
    y, z = GO * k, BASE + RISE * k
    for b in range(BAYS):
        a = -X + b * B
        p.face([(a, y, z), (a + B, y, z), (a + B, y + GO, z), (a, y + GO, z)], "concrete", p.jitter("#9a9890", 0.04), out=(0, 0, 1))
        if k: p.face([(a, y, z - RISE), (a + B, y, z - RISE), (a + B, y, z), (a, y, z)], "concrete", "#8f8d85", out=(0, -1, 0))
        x0, x1 = a + 0.6, a + B - 0.6
        p.box(x0, x1, y + 0.36, y + 0.74, z + 0.36, z + 0.42, "paint", p.jitter(SEAT, 0.12), skip="b"); p.box(x0, x1, y + 0.72, y + 0.76, z + 0.42, z + 0.74, "paint", p.jitter(SEAT, 0.12), skip="d")
D = GO * N; TOP = BASE + RISE * (N - 1)
rail(p, [(-X, 0.04, BASE), (X, 0.04, BASE)], infill="wires", post=2.0)
# The back wall, the gable ends and the doors below the steps.
p.wall((X, D, 0), (-1, 0, 0), (0, 0, 1), L, TOP + 1.1, [(B * k + 2.0, B * k + 4.0, 0.0, 2.4) for k in (1, 4, 7)], "cladding", "#8d6f52", (0, 1, 0), cut=(0.5, TOP))
for s in (-1, 1):
    for k in range(N):
        y, z = GO * k, BASE + RISE * k; p.face([(s * X, y, 0), (s * X, y + GO, 0), (s * X, y + GO, z), (s * X, y, z)], "concrete", CONC, out=(s, 0, 0))
    rail(p, [(s * (X - 0.05), 0.04, BASE), (s * (X - 0.05), D, TOP + RISE)], infill="wires", post=1.5)
# The roof: raking columns behind the last row, beams to the front and a thin deck.
zb, zf = TOP + 3.2, TOP + 3.9; y0, y1 = -0.8, D + 1.2
for k in range(BAYS + 1):
    x = -X + k * B; x = min(max(x, -X + 0.15), X - 0.15)
    p.beam((x, D - 0.15, TOP + 0.02), (x, D + 0.25, zb), 0.16, 0.28, "metal", "#4d5559", up=(1, 0, 0)); p.beam((x, D + 0.95, 0.0), (x, D + 0.95, zb - 0.1), 0.14, 0.14, "metal", "#4d5559", up=(1, 0, 0))
    p.beam((x, y1, zb - 0.1), (x, y0, zf - 0.12), 0.12, 0.30, "metal", "#4d5559"); p.beam((x, D + 0.1, zb - 1.2), (x, D - 2.6, zb + 0.1), 0.09, 0.09, "metal", "#4d5559")
for b in range(BAYS):
    a, c = -X - (0.5 if b == 0 else 0) + b * B, -X + (b + 1) * B + (0.5 if b == BAYS - 1 else 0)
    q = [(a, y0, zf), (c, y0, zf), (c, y1, zb), (a, y1, zb)]
    p.face([(x, y, z + 0.1) for x, y, z in q], "roof", "#5b6266", grain=(0, 1, 0), out=(0, 0, 1)); p.face(q, "cladding", OAK, grain=(1, 0, 0), out=(0, 0, -1))
p.box(-X - 0.5, X + 0.5, y0 - 0.06, y0, zf - 0.1, zf + 0.22, "paint", ROOF); p.box(-X - 0.5, X + 0.5, y1, y1 + 0.05, zb - 0.08, zb + 0.18, "paint", "#4d5559")
for s in (-1, 1): p.beam((s * (X + 0.5), y0, zf + 0.06), (s * (X + 0.5), y1, zb + 0.06), 0.05, 0.3, "paint", ROOF)
m = bank(1945.0, 17.0, z=1.06); place("grandstand", p, m, ground=1.2)
w = lambda x, y, z: m @ Vector((x, y, z))
look("08a", w(-34, -34, 1.2), w(4, 2, 3.0), 30); look("08b", w(38, -16, 1.4), w(6, 3, 3.4), 28)
