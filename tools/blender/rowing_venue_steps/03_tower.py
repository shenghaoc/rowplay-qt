# SPDX-License-Identifier: GPL-3.0-or-later
"""The finish tower. The FISA manual gives a plan of 50 to 60 m2 without the
stair, the long side parallel to the course, two or three levels, and an
enclosed place for the photo-finish cameras on the roof."""
from kit import *
from stage import look
AT, FRONT, UPON = rowing_course.COURSE, 30.0 - rowing_course.FREE_WATER, 0.82   # on the finish line, 30 m from the lanes (R4)
p = Part(3)
W, D = 9.6, 5.6; X = W / 2
DARK, PALE, CONC, STEEL, FRAME = "#4a4d4b", "#b79a76", "#a5a39c", "#8f959a", "#24282b"
Z = [0.25, 3.35, 6.45, 9.55]                   # floors of levels 1 to 3, and the roof
OUT = [0.0, 0.35, 0.95]                        # each level stands farther over the water
# Level 1: cast concrete, with the door and the store of the regatta control.
h1 = [(0.7, 1.75, 0.0, 2.2), (3.0, 8.6, 1.0, 2.3)]
p.box(-X - 0.25, X + 0.25, -0.5, D + 0.4, 0.05, 0.25, "concrete", "#989690", skip="d")
def box_level(z0, z1, y0, y1, fr, side, cls, col, reveal, x=X):
    p.wall((-x, y0, z0), (1, 0, 0), (0, 0, 1), 2 * x, z1 - z0, fr, cls, col, (0, -1, 0), reveal=reveal, reveal_col=PALE if cls == "cladding" else None, cut=(0.35, z1 - z0 - 0.3))
    for s in (-1, 1):
        L = y1 - y0; o = (s * x, y1 if s < 0 else y0, z0); u = (0, s, 0); h = [(L - b, L - a, c, d) if s < 0 else (a, b, c, d) for a, b, c, d in side[s]]
        p.wall(o, u, (0, 0, 1), L, z1 - z0, h, cls, col, (s, 0, 0), reveal=reveal, reveal_col=PALE if cls == "cladding" else None, cut=(0.35, z1 - z0 - 0.3))
        for a, b, c, d in h: p.window(o, u, (0, 0, 1), (s, 0, 0), a, b, c, d, reveal, mull=[(a + b) / 2] if b - a > 1.5 else [], frame=FRAME, room=5 + s)
    p.wall((x, y1, z0), (-1, 0, 0), (0, 0, 1), 2 * x, z1 - z0, [(1.0, 2.0, 0.02, 2.15)], cls, col, (0, 1, 0), reveal=reveal, cut=(0.35,))
    p.box(x - 2.0, x - 1.0, y1 - reveal - 0.05, y1 - reveal, z0 + 0.02, z0 + 2.15, "paint", "#39464c", skip="fd")
box_level(Z[0], Z[1] - 0.12, 0, D, h1, {-1: [(1.2, 2.0, 1.3, 2.2)], 1: [(1.2, 2.0, 1.3, 2.2), (3.2, 4.0, 1.3, 2.2)]}, "concrete", CONC, 0.22)
p.box(-X + 0.7, -X + 1.75, 0.2, 0.26, Z[0], Z[0] + 2.2, "paint", "#b3402f", skip="bd")
p.box(-X + 0.82, -X + 1.63, 0.17, 0.2, Z[0] + 0.95, Z[0] + 2.05, "window", "#ffffff", skip="bdlru")
p.window((-X, 0, Z[0]), (1, 0, 0), (0, 0, 1), (0, -1, 0), 3.0, 8.6, 1.0, 2.3, 0.22, mull=[3 + 1.4 * k for k in (1, 2, 3)], frame=FRAME, room=1)
# Levels 2 and 3: stained boards, a ribbon window on the water and on both ends.
for lv in (1, 2):
    z0, z1 = Z[lv], Z[lv + 1] - 0.14; y0 = -OUT[lv]; x = X + (0.0 if lv == 1 else 0.3); w = 2 * x
    ribbon = [(0.35, w - 0.35, 0.78, 2.5)]
    box_level(z0, z1, y0, D, ribbon, {s: [(0.35, 3.6, 0.78, 2.5)] for s in (-1, 1)}, "cladding", DARK, 0.28, x)
    p.window((-x, y0, z0), (1, 0, 0), (0, 0, 1), (0, -1, 0), *ribbon[0][:2], 0.78, 2.5, 0.28, mull=[0.35 + (w - 0.7) * k / 7 for k in range(1, 7)], frame=FRAME, room=lv * 2)
    # The floor edge and the shadow joint below it.
    p.box(-x - 0.03, x + 0.03, y0 - 0.03, D + 0.03, z0 - 0.14, z0, "metal", "#6a7074", skip="")
    for k in range(5):                                      # the joists that carry the overhang
        xx = -X + 0.3 + (W - 0.6) * k / 4; p.box(xx - 0.06, xx + 0.06, y0 + 0.05, 0.3, z0 - 0.36, z0 - 0.14, "metal", "#5b6165", skip="u")
    # A sunshade of slats over the ribbon window.
    for k in range(4): p.box(-x, x, y0 - 0.12 - 0.13 * k, y0 - 0.06 - 0.13 * k, z0 + 2.56, z0 + 2.6, "cladding", p.jitter(PALE), skip="b" if k == 0 else "")
    for k in range(5):
        xx = -x + 0.1 + (2 * x - 0.2) * k / 4; p.box(xx - 0.02, xx + 0.02, y0 - 0.6, y0, z0 + 2.6, z0 + 2.66, "metal", STEEL, skip="b")
# The roof terrace: a slab, its edge, the rail and the camera cabin.
zr = Z[3]; xr = X + 0.45; yr = -OUT[2] - 0.15
p.box(-xr, xr, yr, D + 0.15, zr - 0.14, zr + 0.08, "metal", "#5b6165")
for k in range(6):
    a, b = -xr + 0.1 + (2 * xr - 0.2) * k / 6, -xr + 0.1 + (2 * xr - 0.2) * (k + 1) / 6
    p.face([(a, yr + 0.1, zr + 0.085), (b, yr + 0.1, zr + 0.085), (b, D, zr + 0.085), (a, D, zr + 0.085)], "deck", p.jitter("#8d857a"), grain=(1, 0, 0), out=(0, 0, 1))
rail(p, [(-xr + 0.1, D + 0.05, zr + 0.08), (-xr + 0.1, yr + 0.1, zr + 0.08), (xr - 0.1, yr + 0.1, zr + 0.08), (xr - 0.1, D + 0.05, zr + 0.08), (-xr + 1.6, D + 0.05, zr + 0.08)], infill="wires", post=1.3)
cx0, cx1, cy0, cy1, cz = -1.7, 1.7, -0.5, 2.1, zr + 0.08
p.wall((cx0, cy0, cz), (1, 0, 0), (0, 0, 1), 3.4, 2.35, [(0.3, 3.1, 0.85, 1.95)], "cladding", PALE, (0, -1, 0), reveal=0.12, cut=(0.3,))
p.window((cx0, cy0, cz), (1, 0, 0), (0, 0, 1), (0, -1, 0), 0.3, 3.1, 0.85, 1.95, 0.12, mull=[1.23, 2.17], frame=FRAME, room=8)
p.box(cx0, cx1, cy0, cy1, cz, cz + 2.35, "cladding", PALE, skip="fdu", grain=(0, 0, 1))
p.box(cx0 - 0.35, cx1 + 0.35, cy0 - 0.6, cy1 + 0.25, cz + 2.35, cz + 2.5, "metal", "#4a5054")
# The photo-finish cameras on a bracket that looks down the line, the wire, and the mast.
for x in (-0.35, 0.35):
    p.beam((x, yr + 0.05, zr + 1.2), (x, yr - 0.55, zr + 1.2), 0.05, 0.05, "metal", STEEL)
    p.box(x - 0.09, x + 0.09, yr - 0.85, yr - 0.4, zr + 1.24, zr + 1.44, "paint", "#d8d8d4"); p.tube([(x, yr - 0.85, zr + 1.33), (x, yr - 0.97, zr + 1.31)], 0.055, 8, "paint", "#17191b")
p.tube([(0, yr - 1.1, 0.5), (0, yr - 1.1, zr + 1.9)], 0.006, 4, "metal", "#2a2c2e")
p.beam((0, yr, zr + 0.9), (0, yr - 1.1, zr + 1.9), 0.04, 0.04, "metal", STEEL)
p.tube([(3.9, 4.9, zr), (3.9, 4.9, zr + 4.6)], [0.05, 0.025], 6, "metal", "#c9ccce")
for z in (3.2, 3.9): p.beam((3.5, 4.9, zr + z), (4.3, 4.9, zr + z), 0.025, 0.025, "metal", "#c9ccce")
# The finish mark: a black and yellow board below the cameras (the manual:
# the yellow half is on the side of the start).
p.box(-0.5, 0.0, -0.06, 0.0, 2.60, 2.97, "paint", "#e7c21d", skip="b"); p.box(0.0, 0.5, -0.06, 0.0, 2.60, 2.97, "paint", "#151617", skip="b")
# The stair at the back: two flights for each storey, on four posts.
sx0, sx1 = -X + 0.4, X - 0.4; ya, yb, yc = D + 0.35, D + 1.35, D + 2.35
for lv in range(3):
    z0, z1 = Z[lv] if lv else 0.25, Z[lv + 1]; mid = (z0 + z1) / 2; n = 9; L = 2.5; x1 = -X + 1.6 + L
    for k in range(n):                                       # the flight away from the door, then back
        a = x1 - L + L * k / n; b = a + L / n + 0.03; z = z0 + (mid - z0) * (k + 1) / n
        p.box(a, b, yb + 0.04, yc, z - 0.035, z, "metal", "#7d8387", skip="")
        a = x1 - L * (k + 1) / n; z = mid + (z1 - mid) * (k + 1) / n
        p.box(a, a + L / n + 0.03, ya, yb - 0.04, z - 0.035, z, "metal", "#7d8387", skip="")
    for y in (yb + 0.02, yc + 0.02): p.beam((x1 - L, y, z0 + 0.05), (x1, y, mid + 0.02), 0.04, 0.2, "metal", "#5b6165")
    for y in (ya - 0.02, yb - 0.02): p.beam((x1, y, mid + 0.02), (x1 - L, y, z1 - 0.02), 0.04, 0.2, "metal", "#5b6165")
    p.box(x1, x1 + 1.1, ya - 0.04, yc + 0.04, mid - 0.06, mid, "metal", "#7d8387")
    p.box(x1 - L - 1.2, x1 - L, ya - 0.04, yc + 0.04, z1 - 0.06, z1, "metal", "#7d8387")
    p.box(x1 - L, X - 0.6, D, D + 0.36, z1 - 0.06, z1, "metal", "#7d8387")
    rail(p, [(x1 - L, yc + 0.02, z0 + 0.1), (x1, yc + 0.02, mid), (x1 + 1.08, yc + 0.02, mid), (x1 + 1.08, ya, mid)], infill="wires", post=1.25)
    rail(p, [(x1 - L - 1.18, ya, z1), (x1 - L - 1.18, yc + 0.02, z1), (x1 - L, yc + 0.02, z1)], infill="wires", post=1.2)
for x in (-X + 0.45, -X + 5.15):
    for y in (ya, yc): p.box(x - 0.05, x + 0.05, y - 0.05, y + 0.05, 0.1, Z[3], "metal", "#5b6165", skip="du")
# The flag of the finish line. R4 puts a flag 5 m outside the lanes at each
# side and permits one of them on the bank. The free water is 5 m wide, thus
# this one is on the bank. No plant stands between it and the judges.
fy = 1.2 - FRONT; p.tube([(0, fy, -0.9), (0, fy, 1.9)], 0.03, 7, "paint", "#eeece6")
for a, b in ((0.03, 0.4), (0.4, 0.8)):
    f = [(a, fy, 1.3), (b, fy + 0.05, 1.28), (b, fy + 0.05, 1.82), (a, fy, 1.86)]; p.face(f, "paint", "#c4301f", out=(0, -1, 0)); p.face([(x, y + 0.004, z) for x, y, z in f], "paint", "#c4301f", out=(0, 1, 0))
m = bank(AT, FRONT, z=UPON); place("finish-tower", p, m, ground=UPON + 0.2)
w = lambda x, y, z: m @ Vector((x, y, z))
look("03a", w(-9, -13, 2.2), w(0, 0, 5.4), 24)
look("03b", w(12, 13, 4), w(0, 3, 5.2), 28)
