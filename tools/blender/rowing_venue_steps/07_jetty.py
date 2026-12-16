# SPDX-License-Identifier: GPL-3.0-or-later
"""The jetty of the umpires with a launch, and the boardwalk of the reeds:
boards on timber piles, with a rail on the water side and a shelter. FM
(B.4.3) puts the pontoon of the umpires near the finish tower, beyond the
line, 6 to 12 m long."""
from kit import *
from stage import look, ground
DECK, PILE, RAIL, STEEL = "#8d8375", "#75664f", "#94816a", "#9aa0a4"
def pile(p, x, y, top, z0=-0.9, r=0.115):
    zs = [z for z in (z0, -0.02, 0.11, 0.38) if z < top - 0.1] + [top]
    p.tube([(x, y, z) for z in zs], r, 8, "cladding", p.jitter(PILE, 0.12), caps=False); p.tube([(x, y, top - 0.005), (x, y, top + 0.05)], [r, r * 0.55], 8, "cladding", "#9b8f7c")
def boards(p, pts_l, pts_r, z, n_each=1, col=DECK):
    for a, b, c, d, za, zb in zip(pts_l, pts_l[1:], pts_r, pts_r[1:], z, z[1:]):
        p.face([(*a, za), (*b, zb), (*d, zb), (*c, za)], "deck", p.jitter(col, 0.1), grain=(c[0] - a[0], c[1] - a[1], 0), out=(0, 0, 1))
        for s, t in ((a, b), (c, d)):
            o = (Vector(s) + Vector(t)) / 2 - (Vector(a) + Vector(d)) / 2
            p.face([(*s, za), (*t, zb), (*t, zb - 0.22), (*s, za - 0.22)], "cladding", "#6d5f4d", grain=(t[0] - s[0], t[1] - s[1], 0), out=(*o, 0))

# --- the jetty: a head of 12 m along the shore, and a walkway to the bank
m = bank(rowing_course.COURSE + 24.0, 0); Z = 0.48; p = Part(8)
P = lambda a, r: (0.6 * a, r - 38.9)                          # (a place on the head, a distance from the water)
A = [-10 + 20 * k / 11 for k in range(12)]
boards(p, [P(a, 34.05) for a in A], [P(a, 35.75) for a in A], [Z] * 12)
for a in (-9.8, -4.9, 0.0, 4.9, 9.8):
    x, y = P(a, 33.97); pile(p, x, y, Z + (0.85 if a in (-9.8, 0.0, 9.8) else 0.06)); x, y = P(a, 35.83); pile(p, x, y, Z + 0.85)
    p.beam((*P(a, 33.97), Z - 0.3), (*P(a, 35.83), Z - 0.3), 0.09, 0.18, "cladding", "#6d5f4d")
for a, b in ((-9.8, -4.9), (-4.9, -2.0), (2.0, 4.9), (4.9, 9.8)):       # the rail on the land side
    for h in (0.45, 0.78): p.beam((*P(a, 35.83), Z + h), (*P(b, 35.83), Z + h), 0.045, 0.10, "cladding", p.jitter(RAIL), up=(0, 0, 1))
for a in (-2.0, 2.0): x, y = P(a, 35.83); pile(p, x, y, Z + 0.85)
ys = [-3.2, -1.8, -0.4, 1.0, 2.4, 3.8, 5.0]; zw = []
for y in ys: q = m @ Vector((0, y, 0)); zw.append(max(Z, (ground(q.x, q.y) or 0) + 0.06))
boards(p, [(-0.8, y) for y in ys], [(0.8, y) for y in ys], zw)
for x in (-0.86, 0.86):
    for y, z in zip(ys[1:5], zw[1:5]): pile(p, x, y, z + 0.9)
    p.beam((x, ys[1], zw[1] + 0.8), (x, ys[4], zw[4] + 0.8), 0.045, 0.1, "cladding", RAIL)
x, y = P(7.0, 34.0)                                         # the ladder
for s in (-0.2, 0.2): p.tube([(x + s, y - 0.12, -0.5), (x + s, y - 0.12, Z + 0.75), (x + s, y + 0.2, Z + 0.75), (x + s, y + 0.2, Z)], 0.02, 5, "metal", STEEL)
for k in range(4): p.beam((x - 0.2, y - 0.12, -0.3 + 0.25 * k), (x + 0.2, y - 0.12, -0.3 + 0.25 * k), 0.03, 0.03, "metal", STEEL)
for a in (-8, -3, 3): x, y = P(a, 34.25); p.box(x - 0.03, x + 0.03, y - 0.03, y + 0.03, Z, Z + 0.1, "metal", STEEL, skip="d"); p.beam((x - 0.14, y, Z + 0.11), (x + 0.14, y, Z + 0.11), 0.04, 0.035, "metal", STEEL)
# The launch, moored at the end of the head: a hull of seven sections, 6.2 m,
# with a console, a windscreen, a bow rail, a rub rail and an outboard.
b = Part(80); rows = []
for t, w, k, g in ((0, 0.78, -0.10, 0.52), (0.15, 0.82, -0.16, 0.52), (0.4, 0.84, -0.19, 0.54), (0.62, 0.76, -0.19, 0.58), (0.8, 0.54, -0.13, 0.65), (0.92, 0.28, 0.02, 0.72), (1.0, 0.04, 0.32, 0.80)):
    x = -3.1 + 6.2 * t; rows.append([(x, s * w * c, k + (g - k) * h) for s, c, h in ((-1, 1, 1), (-1, 0.97, 0.45), (-1, 0.72, 0.16), (0, 0, 0), (1, 0.72, 0.16), (1, 0.97, 0.45), (1, 1, 1))])
for A_, B_ in zip(rows, rows[1:]):
    for j in range(6):
        f = [A_[j], A_[j + 1], B_[j + 1], B_[j]]; c = sum((Vector(v) for v in f), Vector()) / 4
        b.face(f, "paint", "#d9dad5" if j not in (0, 5) else "#2c4f74", smooth=False, out=(c.x * 0, c.y, (c.z - 0.5)))
        gz = lambda v: (v[0] * 0.97, v[1] * 0.86, max(v[2] + 0.02, 0.06)); b.face([gz(v) for v in f], "paint", "#8f9494", out=(0, -c.y, 0.5 - c.z))
    for j in (0, 6): b.beam(A_[j], B_[j], 0.07, 0.05, "float", "#2b2e30", ends=False)
b.face([rows[0][j] for j in range(7)], "paint", "#d9dad5", out=(-1, 0, 0)); b.face([(v[0] + 0.05, v[1] * 0.93, max(v[2], 0.06)) for v in rows[0]], "paint", "#8f9494", out=(1, 0, 0))
b.box(-1.7, -1.35, -0.76, 0.76, 0.34, 0.39, "cladding", RAIL); b.box(0.7, 1.0, -0.62, 0.62, 0.36, 0.41, "cladding", RAIL)
b.box(-0.45, -0.05, 0.1, 0.62, 0.06, 0.82, "paint", "#d9dad5", skip="d"); b.box(-0.1, 0.0, 0.1, 0.62, 0.82, 1.12, "paint", "#39464c", skip="d"); b.box(-1.05, -0.65, 0.12, 0.6, 0.06, 0.5, "paint", "#33383b", skip="d")
b.box(-3.48, -3.06, -0.15, 0.15, 0.56, 0.92, "paint", "#1d2022"); b.box(-3.32, -3.12, -0.06, 0.06, -0.4, 0.58, "paint", "#2a2e30"); b.box(-3.16, -3.0, -0.1, 0.1, 0.32, 0.6, "metal", STEEL)
for x in (-1.2, 1.6): b.box(x - 0.09, x + 0.09, -0.04, 0.04, 0.0, 0.62, "paint", "#39464c", skip="d")
b.tube([(-0.2, -0.58, 0.72), (1.9, -0.55, 0.74), (2.75, 0.0, 0.86), (1.9, 0.55, 0.74), (-0.2, 0.58, 0.72)], 0.014, 5, "metal", STEEL)
for x, y in ((-0.2, -0.58), (-0.2, 0.58), (1.0, -0.57), (1.0, 0.57), (1.9, -0.55), (1.9, 0.55)): b.tube([(x, y, 0.5), (x, y, 0.73)], 0.012, 5, "metal", STEEL)
b.face([(0.0, 0.1, 1.12), (0.0, 0.62, 1.12), (0.12, 0.62, 1.42), (0.12, 0.1, 1.42)], "metal", "#4d5d66", out=(1, 0, 0.3)); b.face([(0.0, 0.62, 1.12), (0.0, 0.1, 1.12), (0.12, 0.1, 1.42), (0.12, 0.62, 1.42)], "metal", "#4d5d66", out=(-1, 0, -0.3))
b.box(-0.6, -0.15, -0.45, 0.45, 0.06, 0.48, "paint", "#d9dad5", skip="d"); b.box(-0.6, -0.5, -0.45, 0.45, 0.48, 0.9, "paint", "#33383b", skip="d")
for x, y in ((-2.3, 0.72), (1.2, 0.6)):
    for s in (-1, 1): b.box(x - 0.08, x + 0.08, s * y - 0.02, s * y + 0.02, 0.5, 0.54, "metal", STEEL)
p.add(b, Matrix.Translation((*P(-17.4, 35.1), 0)) @ Matrix.Rotation(math.radians(180), 4, "Z"))
p.tube([(*P(-13.0, 35.0), 0.55), (*P(-11.4, 34.9), 0.4), (*P(-9.8, 34.6), Z + 0.12)], 0.012, 4, "float", "#c9b98a")
place("jetty", p, m, ground=0.0, wet=True)
w = lambda a, r, z: m @ Vector((*P(a, r), z))
look("07a", w(-24, 27.5, 1.8), w(-6, 36, 0.5), 28)

# --- the boardwalk: one curve through the reeds, with a bay for the shelter
p = Part(9); Z = 0.52; n = 33; START, LENGTH = 1180.0, 34.0
X0 = rowing_course.point(START)[0]
def out(t):                                                  # its distance from the water: it leaves the bank, goes over the reeds and returns
    e = max(0.0, 1 - min(t, 1 - t) * 5.5); return -1.5 + 0.55 * math.sin(t * 9.0 + 0.5) * (1 - e) + 6.6 * e * e
Q = lambda t, d: (X0 + LENGTH * t, rowing_course.EDGE["left"] + out(t) + d); T = [k / n for k in range(n + 1)]
zs = []
for t in T:
    g = ground(*Q(t, 0)) or 0; zs.append(max(Z, g + 0.08))
boards(p, [Q(t, -0.75) for t in T], [Q(t, 0.75) for t in T], zs)
for k in range(1, n):
    if k % 2: continue
    for d in (-0.82, 0.82): x, y = Q(T[k], d); pile(p, x, y, zs[k] + (0.98 if d < 0 else 0.1), z0=-0.9, r=0.085)
    p.beam((*Q(T[k], -0.8), zs[k] - 0.26), (*Q(T[k], 0.8), zs[k] - 0.26), 0.08, 0.14, "cladding", "#6d5f4d")
    if k + 2 < n:
        for h, hh in ((0.92, 0.11), (0.5, 0.09)): p.beam((*Q(T[k], -0.82), zs[k] + h), (*Q(T[k + 2], -0.82), zs[k + 2] + h), 0.045, hh, "cladding", p.jitter(RAIL))
# The shelter: a deck behind the walk, three board walls with a viewing slot, a bench and a roof.
s = Part(90); z = Z; w0, d0 = 4.2, 2.3
for k in range(4): s.face([(-w0 / 2 + k * w0 / 4, 0, z), (-w0 / 2 + (k + 1) * w0 / 4, 0, z), (-w0 / 2 + (k + 1) * w0 / 4, d0, z), (-w0 / 2 + k * w0 / 4, d0, z)], "deck", s.jitter(DECK), grain=(1, 0, 0), out=(0, 0, 1))
for x in (-w0 / 2, 0, w0 / 2):
    for y in (0.05, d0): s.box(x - 0.06, x + 0.06, y - 0.06, y + 0.06, -0.6, z + (2.25 if y < 1 else 2.62), "cladding", RAIL, skip="du")
BD = "#85735c"
s.wall((-w0 / 2, d0, z), (1, 0, 0), (0, 0, 1), w0, 2.5, [], "cladding", BD, (0, -1, 0), cut=(0.4,)); s.wall((w0 / 2, d0 + 0.04, z - 0.2), (-1, 0, 0), (0, 0, 1), w0, 2.75, [], "cladding", BD, (0, 1, 0), cut=(0.6,))
for q in (-1, 1):
    x = q * w0 / 2
    for e in (0, q * 0.04): s.wall((x + e, 0.05, z - (0.2 if e else 0)), (0, 1, 0), (0, 0, 1), d0 - 0.05, 2.3, [(0.5, 1.7, 1.1, 1.5)], "cladding", BD, (q if e else -q, 0, 0), reveal=0.02, cut=(0.4,))
s.box(-w0 / 2 + 0.1, w0 / 2 - 0.1, d0 - 0.5, d0 - 0.08, z + 0.42, z + 0.47, "cladding", RAIL)
for x in (-1.6, 0, 1.6): s.box(x - 0.04, x + 0.04, d0 - 0.45, d0 - 0.1, z, z + 0.42, "cladding", RAIL, skip="du")
a, b = (-0.5, z + 2.22), (d0 + 0.35, z + 2.75)
for k in range(3):
    x0, x1 = -w0 / 2 - 0.35 + k * (w0 + 0.7) / 3, -w0 / 2 - 0.35 + (k + 1) * (w0 + 0.7) / 3
    s.face([(x0, a[0], a[1] + 0.08), (x1, a[0], a[1] + 0.08), (x1, b[0], b[1] + 0.08), (x0, b[0], b[1] + 0.08)], "roof", "#565b54", grain=(0, 1, 0.2), out=(0, 0, 1)); s.face([(x0, a[0], a[1]), (x1, a[0], a[1]), (x1, b[0], b[1]), (x0, b[0], b[1])], "cladding", RAIL, out=(0, 0, -1))
s.box(-w0 / 2 - 0.35, w0 / 2 + 0.35, a[0] - 0.03, a[0], a[1] - 0.05, a[1] + 0.1, "cladding", "#6d5f4d")
for q in (-1, 1): s.beam((q * (w0 / 2 + 0.36), a[0], a[1] + 0.03), (q * (w0 / 2 + 0.36), b[0], b[1] + 0.03), 0.03, 0.14, "cladding", "#6d5f4d")
t = 0.60; p.add(s, Matrix.Translation((*Q(t, 0.75), 0)))
place("wetland-boardwalk", p, Matrix.Identity(4), ground=0.05, wet=False)
look("07c", (X0 - 8, 30, 1.9), (X0 + 18, 43, 1.2), 28)
