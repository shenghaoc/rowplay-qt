# SPDX-License-Identifier: GPL-3.0-or-later
"""The clubhouse: one storey under a low roof that runs out over a veranda,
with a clock gable, on a terrace on posts over the bank."""
from kit import *
from stage import look, ground
AT, FRONT, UPON = 2046.0, 20.0, 0.35
p = Part(4)
W, D = 15.6, 8.6; X = W / 2; F = 1.25; H = 2.95; VER = 2.7
WHITE, TRIM, GREEN, CONC, ROOF, OAK = "#d5d2c8", "#eceae3", "#3d5a4c", "#a09e97", "#474d50", "#a38c6c"
# The base and the walls. The doors fold, thus they are glass to the floor.
p.box(-X, X, 0, D, 0.7, F, "concrete", CONC, skip="du")
fr = [(0.9, 2.5, 0.85, 2.35), (3.5, 6.6, 0.03, 2.35), (7.0, 8.6, 0.03, 2.35), (9.0, 12.1, 0.03, 2.35), (13.1, 14.7, 0.85, 2.35)]
p.wall((-X, 0, F), (1, 0, 0), (0, 0, 1), W, H, fr, "paint", WHITE, (0, -1, 0), lap=0.2, reveal=0.15, reveal_cls="paint", reveal_col=TRIM, cut=(0.4, 2.6))
for i, (a, b, c, d) in enumerate(fr):
    n = {0: 2, 1: 4, 2: 2, 3: 4, 4: 2}[i]
    p.window((-X, 0, F), (1, 0, 0), (0, 0, 1), (0, -1, 0), a, b, c, d, 0.13, mull=[a + (b - a) * k / n for k in range(1, n)], trans=[d - 0.5], frame=GREEN, w=0.06)
    for x in (a - 0.11, b): p.box(-X + x, -X + x + 0.11, -0.03, 0, F + c, F + d + 0.12, "paint", TRIM, skip="b")
    p.box(-X + a - 0.14, -X + b + 0.14, -0.04, 0, F + d, F + d + 0.13, "paint", TRIM, skip="b")
    if c > 0.5: p.box(-X + a - 0.14, -X + b + 0.14, -0.09, 0, F + c - 0.07, F + c, "paint", TRIM, skip="b")
rise = 0.52; mid = D / 2; RZ = F + H + rise * mid
for s in (-1, 1):
    h = [(1.0, 2.4, 0.9, 2.3), (D - 2.4, D - 1.0, 0.9, 2.3)]; o = (s * X, D if s < 0 else 0, F); u = (0, s, 0)
    p.wall(o, u, (0, 0, 1), D, H, h, "paint", WHITE, (s, 0, 0), lap=0.2, reveal=0.12, reveal_cls="paint", reveal_col=TRIM, cut=(0.4,))
    for a, b, c, d in h:
        p.window(o, u, (0, 0, 1), (s, 0, 0), a, b, c, d, 0.1, mull=[(a + b) / 2], trans=[d - 0.45], frame=GREEN)
    p.face([(s * X, 0, F + H), (s * X, D, F + H), (s * X, mid, RZ)], "paint", WHITE, out=(s, 0, 0))
    p.tube([(s * (X + 0.01), mid, RZ - 0.75), (s * (X + 0.05), mid, RZ - 0.75)], 0.32, 12, "paint", GREEN)
for k in range(4): p.face([(-X + W * k / 4, D, 0.7), (-X + W * (k + 1) / 4, D, 0.7), (-X + W * (k + 1) / 4, D, F + H), (-X + W * k / 4, D, F + H)], "paint", WHITE, out=(0, 1, 0))
# The terrace: boards, its edge, piers, steps and a rail with two openings.
for k in range(10):
    a, b = -X - 0.4 + (W + 0.8) * k / 10, -X - 0.4 + (W + 0.8) * (k + 1) / 10
    for y0, y1 in ((-VER - 1.2, -1.6), (-1.6, 0)): p.face([(a, y0, F), (b, y0, F), (b, y1, F), (a, y1, F)], "deck", p.jitter("#93887a"), grain=(1, 0, 0), out=(0, 0, 1))
p.box(-X - 0.42, X + 0.42, -VER - 1.23, -VER - 1.2, F - 0.26, F + 0.01, "cladding", "#7a6650", grain=(1, 0, 0))
for s in (-1, 1): p.box(min(s * (X + 0.4), s * (X + 0.43)), max(s * (X + 0.4), s * (X + 0.43)), -VER - 1.2, 0, F - 0.26, F + 0.01, "cladding", "#7a6650", grain=(0, 1, 0))
for k in range(7):
    x = -X + 0.1 + (W - 0.2) * k / 6
    for y in (-VER - 1.0, -1.4):
        g = ground(*(bank(AT, FRONT) @ Vector((x, y, 0))).xy) - UPON
        p.box(x - 0.12, x + 0.12, y - 0.12, y + 0.12, g - 0.2, F - 0.02, "concrete", "#8d8b84", skip="du")
p.face([(-X, -0.4, F - 0.3), (X, -0.4, F - 0.3), (X, -VER - 1.1, F - 0.3), (-X, -VER - 1.1, F - 0.3)], "cladding", "#453a30", out=(0, 0, -1))
for k in range(4): p.box(-1.7, 1.7, -VER - 1.23 - 0.32 * (k + 1), -VER - 1.21 - 0.32 * k, F - 0.17 * (k + 1) - 0.05, F - 0.17 * (k + 1), "deck", p.jitter("#93887a"), grain=(1, 0, 0))
for s in (-1, 1):
    p.beam((s * 1.72, -VER - 1.2, F - 0.14), (s * 1.72, -VER - 2.5, F - 0.8), 0.06, 0.28, "cladding", "#7a6650")
    rail(p, [(s * 1.75, -VER - 1.14, F), (s * (X + 0.34), -VER - 1.14, F), (s * (X + 0.34), -0.1, F)], infill="bars", post=1.9, h=1.0, col="#d9d7cf", cls="paint", r=0.035)
# The posts of the veranda and their brackets.
for k in range(7):
    x = -X + 0.25 + (W - 0.5) * k / 6; y = -VER + 0.1
    p.box(x - 0.075, x + 0.075, y - 0.075, y + 0.075, F, F + 2.42, "paint", TRIM, skip="du")
    for s in (-1, 1):
        if abs(x + s * 0.6) < X: p.beam((x + s * 0.06, y, F + 1.85), (x + s * 0.55, y, F + 2.38), 0.06, 0.07, "paint", TRIM)
p.box(-X - 0.1, X + 0.1, -VER + 0.02, -VER + 0.18, F + 2.4, F + 2.6, "paint", TRIM)
# The roof: the main slopes and the lower slope of the veranda.
EX, T = 0.65, 0.12
def slope(y0, z0, y1, z1, n=6, x0=-X - EX, x1=X + EX):
    for k in range(n):
        a, b = x0 + (x1 - x0) * k / n, x0 + (x1 - x0) * (k + 1) / n
        q = [(a, y0, z0), (b, y0, z0), (b, y1, z1), (a, y1, z1)]
        p.face([(x, y, z + T) for x, y, z in q], "roof", ROOF, grain=(0, y1 - y0, z1 - z0), out=(0, 0, 1)); p.face(q, "paint", "#c9c6bb", out=(0, 0, -1))
    for x in (x0, x1): p.beam((x, y0, z0 + T / 2), (x, y1, z1 + T / 2), 0.04, T + 0.1, "paint", TRIM)
slope(0, F + H, mid, RZ); slope(D + 0.5, F + H - 0.5 * rise, mid, RZ); yv = -VER - 0.45; zv = F + 2.55; slope(yv, zv, 0.05, F + H + 0.02)
for y, z in ((yv - 0.05, zv + 0.06), (D + 0.55, F + H - 0.26)): p.tube([(-X - EX, y, z), (X + EX, y, z)], 0.065, 6, "metal", "#d5d4ce")
for s in (-1, 1): p.tube([(s * (X - 0.1), yv - 0.05, zv), (s * (X - 0.1), -VER + 0.0, zv - 0.25), (s * (X - 0.1), -VER + 0.0, F)], 0.04, 6, "metal", "#d5d4ce")
p.tube([(-X - EX, mid, RZ + T + 0.02), (X + EX, mid, RZ + T + 0.02)], 0.08, 6, "metal", "#5b6266")
# The clock gable.
g = 1.9; zg = RZ - 0.25; yg = -0.02 - 0.0; zb = F + H + 0.1
top = zb + 0.15 + g * 0.8
p.face([(-g, yg, zb - 0.1), (g, yg, zb - 0.1), (g, yg, zb + 0.15), (0, yg, top), (-g, yg, zb + 0.15)], "paint", WHITE, out=(0, -1, 0))
back = (top - (F + H)) / rise
for s in (-1, 1):
    e = g + 0.35; z0 = zb + 0.15 - 0.35 * 0.8; yb = max(0.0, (z0 - F - H) / rise)
    q = [(0, yg - 0.4, top + T), (s * e, yg - 0.4, z0 + T), (s * e, yb, z0 + T), (0, back, top + T)]
    p.face(q, "roof", ROOF, grain=(s, 0, -0.8), out=(0, 0, 1)); p.face([(x, y, z - T + 0.02) for x, y, z in q], "paint", "#c9c6bb", out=(0, 0, -1))
    p.beam((0, yg - 0.4, top + T / 2), (s * e, yg - 0.4, z0 + T / 2), 0.04, 0.22, "paint", TRIM)
zc = zb + 0.72; p.tube([(0, yg, zc), (0, yg - 0.07, zc)], 0.46, 20, "paint", GREEN); p.tube([(0, yg - 0.06, zc), (0, yg - 0.085, zc)], 0.39, 20, "paint", "#f2f0e8")
for k in range(12):
    a = math.pi * k / 6; p.beam((0.30 * math.sin(a), yg - 0.09, zc + 0.30 * math.cos(a)), (0.36 * math.sin(a), yg - 0.09, zc + 0.36 * math.cos(a)), 0.025, 0.004, "paint", "#1b1d1f", up=(0, 1, 0))
for a, L in ((math.radians(305), 0.2), (math.radians(50), 0.3)): p.beam((0, yg - 0.095, zc), (L * math.sin(a), yg - 0.095, zc + L * math.cos(a)), 0.028, 0.004, "paint", "#1b1d1f", up=(0, 1, 0))
# The chimney, and two tables with benches on the terrace.
p.box(X - 3.4, X - 2.6, mid + 0.6, mid + 1.3, RZ - 1.0, RZ + 0.9, "concrete", "#9a6f5a", skip="d"); p.box(X - 3.47, X - 2.53, mid + 0.53, mid + 1.37, RZ + 0.9, RZ + 1.0, "concrete", "#8d8b84")
for x in (-5.4, 5.2):
    y = -VER - 0.1 + 0.9
    p.box(x - 0.9, x + 0.9, y - 0.38, y + 0.38, F + 0.70, F + 0.74, "cladding", OAK)
    for dy in (-0.68, 0.68): p.box(x - 0.9, x + 0.9, y + dy - 0.14, y + dy + 0.14, F + 0.42, F + 0.46, "cladding", OAK)
    for dx in (-0.65, 0.65):
        p.box(x + dx - 0.04, x + dx + 0.04, y - 0.7, y + 0.7, F + 0.34, F + 0.42, "cladding", OAK)
        for s in (-1, 1): p.beam((x + dx, y + s * 0.5, F), (x + dx, y + s * 0.2, F + 0.7), 0.07, 0.05, "cladding", OAK, up=(1, 0, 0))
m = bank(AT, FRONT, z=UPON); place("clubhouse", p, m, ground=1.15)
w = lambda x, y, z: m @ Vector((x, y, z))
look("04a", w(-6, -14, 2.0), w(0, 0, 3.0), 28)
look("04b", w(4.5, -8.5, 2.6), w(-1, 0, 3.2), 30)
