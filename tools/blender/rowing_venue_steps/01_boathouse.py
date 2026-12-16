# SPDX-License-Identifier: GPL-3.0-or-later
"""The boathouse. Four boat bays of 6.4 m under four gables.
The FISA manual gives a boathouse unit of 6 m by 21 m with 4 m or more of
height, doors to the water and a level concrete floor."""
from kit import *
from stage import look
AT, FRONT, UPON = 2138.0, 18.0, 0.92   # 138 m after the finish, on the lawn
BAY, N, DEEP = 6.4, 4, 21.0
W = BAY * N; X0 = -W / 2
FLOOR, SLAB, UP, EAVE, RIDGE = 0.30, 4.45, 4.75, 7.05, 9.55
CEDAR, DOOR, CONC, ROOF, STEEL, FRAME, OAK = "#8d6f52", "#2f4f66", "#a9a7a0", "#3c4247", "#8f959a", "#2a2e32", "#9c8566"
p = Part(1)
pitch = (RIDGE - EAVE) / (BAY / 2)

def gable(x):            # the underside of the roof over the front, from the left edge of the building
    t = (x % BAY) if x < W - 1e-6 else BAY
    return EAVE + pitch * min(t, BAY - t) - UP

# --- the ground floor: a concrete frame with one door opening for each bay
holes = [(i * BAY + 0.55, (i + 1) * BAY - 0.55, 0.0, 3.85) for i in range(N)]
p.box(X0, -X0, 0.0, 0.4, 0.1, FLOOR, "concrete", "#8f8d86", skip="bd")
p.wall((X0, 0, FLOOR), (1, 0, 0), (0, 0, 1), W, SLAB - FLOOR, holes, "concrete", CONC, (0, -1, 0), reveal=0.35, cut=(0.4, 3.85))
OPEN = 1
for i in range(N):
    a, b = X0 + holes[i][0], X0 + holes[i][1]; w = (b - a) / 4; y = 0.22; z0, z1 = FLOOR + 0.03, FLOOR + 3.8
    for k in range(4):                                  # bifold doors: four leaves, a top light in each
        x0, x1 = a + k * w + 0.015, a + (k + 1) * w - 0.015
        def leaf(q, flip=1):
            L = x1 - x0
            q.wall((0, 0, 0), (1, 0, 0), (0, 0, 1), L, z1 - z0, [(0.2, L - 0.2, 2.75, 3.45)], "cladding", p.jitter(DOOR, 0.06), (0, -1, 0), reveal=0.04, cut=(0.35,))
            q.window((0, 0, 0), (1, 0, 0), (0, 0, 1), (0, -1, 0), 0.2, L - 0.2, 2.75, 3.45, 0.04, w=0.03, room=i + k)
            q.box(0, L, 0.0, 0.05, 0, z1 - z0, "cladding", DOOR, skip="f")
            for z in (0.12, 2.5, 3.55): q.box(0.0, L, -0.02, 0.0, z, z + 0.14, "cladding", p.jitter(DOOR), skip="b")
        q = Part(i * 10 + k); leaf(q)
        if i == OPEN:
            # Folded in pairs against the jambs, out on the apron.
            side = k < 2; ang = (math.radians(96) if k % 2 == 0 else math.radians(84)) if side else (math.radians(-96) if k % 2 else math.radians(-84))
            off = a + 0.06 + 0.12 * (k % 2) if side else b - 0.06 - 0.12 * ((k + 1) % 2)
            m = Matrix.Translation((off, -0.05, z0)) @ Matrix.Rotation(-ang, 4, "Z")
            if not side: m = Matrix.Translation((off, -0.05 - (x1 - x0), z0)) @ Matrix.Rotation(math.radians(90), 4, "Z")
            p.add(q, m)
        else:
            p.add(q, Matrix.Translation((x0, y, z0)))
    p.box(a, b, 0.05, 0.2, FLOOR + 3.8, FLOOR + 3.85, "metal", STEEL, skip="lr")         # the door track

# --- the open bay: its floor, walls and racks with shells
a, b = X0 + OPEN * BAY + 0.3, X0 + (OPEN + 1) * BAY - 0.3
p.face([(a, 0.3, FLOOR), (b, 0.3, FLOOR), (b, 20.5, FLOOR), (a, 20.5, FLOOR)], "concrete", "#8c8a84", out=(0, 0, 1))
p.face([(a, 0.3, SLAB - 0.1), (b, 0.3, SLAB - 0.1), (b, 20.5, SLAB - 0.1), (a, 20.5, SLAB - 0.1)], "concrete", "#77756f", out=(0, 0, -1))
for x, n in ((a, 1), (b, -1)):
    for y0, y1 in ((0.3, 3), (3, 8), (8, 20.5)):
        p.face([(x, y0, FLOOR), (x, y1, FLOOR), (x, y1, SLAB - 0.1), (x, y0, SLAB - 0.1)], "concrete", "#98968e", out=(n, 0, 0))
p.face([(a, 20.5, FLOOR), (b, 20.5, FLOOR), (b, 20.5, SLAB), (a, 20.5, SLAB)], "concrete", "#6c6a65", out=(0, -1, 0))
for y in (2.2, 6.4, 10.6, 14.8):
    for s in (-1, 1):
        x = (a + b) / 2 + s * 2.15
        p.box(x - 0.04, x + 0.04, y - 0.04, y + 0.04, FLOOR, SLAB - 0.1, "metal", STEEL, skip="du")
        for z in (0.75, 1.65, 2.55, 3.4): p.box(min(x, x - s * 0.75), max(x, x - s * 0.75), y - 0.025, y + 0.025, FLOOR + z, FLOOR + z + 0.05, "metal", STEEL, skip="")
HULLS = ["#e9e9e4", "#f0c63a", "#e9e9e4", "#c8372d", "#e9e9e4", "#2b6ea8", "#e9e9e4", "#e9e9e4"]
def shell(q, cx, cz, y0, L, wid, col, keel_up=True):
    """A racked shell, keel up: an ellipse section that tapers to the ends."""
    rows = []; S = (0, 0.02, 0.1, 0.25, 0.5, 0.75, 0.9, 0.98, 1)
    for t in S:
        k = max(0.03, (1 - (2 * t - 1) ** 2) ** 0.75); r = []
        for j in range(7):
            g = math.pi * j / 6; r.append(Vector((cx + wid / 2 * k * math.cos(g), y0 + L * t, cz + (0.3 * k ** 0.5) * math.sin(g) * (1 if keel_up else -1))))
        rows.append(r)
    for A, B in zip(rows, rows[1:]):
        for j in range(6):
            f = [A[j], A[j + 1], B[j + 1], B[j]]; q.face(f, "paint", col, smooth=True, out=sum(f, Vector()) / 4 - Vector((cx, (A[0].y + B[0].y) / 2, cz)))
        f = [A[0], A[6], B[6], B[0]]; q.face(f, "paint", "#3a3d40", out=(0, 0, -1 if keel_up else 1))
j = 0
for s in (-1, 1):
    for z in (0.8, 1.7, 2.6, 3.45):
        L = (17.2, 13.0, 9.9, 8.1)[(j * 3) % 4]
        shell(p, (a + b) / 2 + s * 1.75, FLOOR + z, 0.9 + (j % 3) * 0.35, L, 0.58 if L > 12 else 0.4, HULLS[j]); j += 1

# --- the balcony: a slab edge, the deck, the posts and the rail
BAL = -2.3
p.box(X0 - 0.35, -X0 + 0.35, BAL, 0, SLAB, UP - 0.06, "concrete", CONC, skip="b", grain=(0, 0, 1))
for k in range(12):
    x0, x1 = X0 - 0.35 + k * (W + 0.7) / 12, X0 - 0.35 + (k + 1) * (W + 0.7) / 12
    for y0, y1 in ((BAL - 0.02, -0.9), (-0.9, 0)):
        p.face([(x0, y0, UP), (x1, y0, UP), (x1, y1, UP), (x0, y1, UP)], "deck", p.jitter("#8b8175"), grain=(1, 0, 0), out=(0, 0, 1))
p.box(X0 - 0.37, -X0 + 0.37, BAL - 0.04, BAL, SLAB + 0.02, UP + 0.02, "cladding", "#6d5743", grain=(1, 0, 0))
for i in range(N + 1):
    x = X0 + i * BAY; x = min(max(x, X0 + 0.15), -X0 - 0.15)
    p.box(x - 0.13, x + 0.13, BAL + 0.1, BAL + 0.36, 0.5, SLAB, "cladding", p.jitter(OAK), skip="du")
    p.box(x - 0.17, x + 0.17, BAL + 0.06, BAL + 0.40, 0.2, 0.52, "concrete", "#98968f", skip="d")
    for s in (-1, 1):                                    # the knee braces
        if X0 < x + s * 0.9 < -X0: p.beam((x + s * 0.1, BAL + 0.23, SLAB - 0.95), (x + s * 0.9, BAL + 0.23, SLAB - 0.05), 0.12, 0.14, "cladding", OAK)
R = [(X0 - 0.3, -0.06, UP), (X0 - 0.3, BAL + 0.06, UP), (-X0 + 0.3, BAL + 0.06, UP), (-X0 + 0.3, -0.06, UP)]
rail(p, R, infill="bars", post=1.6)

# --- the upper floor: cedar boards and a glazed gable in each bay
gz = 2.05
holes = [(i * BAY + 0.85, (i + 1) * BAY - 0.85, 0.05, gz + 0.05) for i in range(N)]
p.wall((X0, 0, UP), (1, 0, 0), (0, 0, 1), W, EAVE - UP, holes, "cladding", CEDAR, (0, -1, 0), reveal=0.2, reveal_col="#57473a", cut=(0.3, 1.9))
for i in range(N):
    xa = X0 + i * BAY; a, b = xa + 0.85 - X0, xa + BAY - 0.85 - X0; w = (b - a) / 4
    p.window((X0, 0, UP), (1, 0, 0), (0, 0, 1), (0, -1, 0), a, b, 0.05, gz + 0.05, 0.2, mull=[a + w * k for k in (1, 2, 3)], frame=FRAME, room=0)
    # The gable over the eaves: boards at the edge, and a glazed triangle.
    c = xa + BAY / 2; g = lambda x: EAVE + pitch * (BAY / 2 - abs(x - c))
    i0, i1 = xa + 0.95, xa + BAY - 0.95; zb = EAVE + 0.12; inset = 0.42
    A, B, C = (i0, zb), (i1, zb), (c, RIDGE - inset * 1.35); o0, o1, o2 = (xa, EAVE), (xa + BAY, EAVE), (c, RIDGE)
    for f in ([o0, o1, B, A], [o1, o2, C, B], [o2, o0, A, C]):
        p.face([(x, 0, z) for x, z in f], "cladding", CEDAR, out=(0, -1, 0))
    for u, v in ((A, B), (B, C), (C, A)):
        f = [(u[0], 0, u[1]), (v[0], 0, v[1]), (v[0], 0.2, v[1]), (u[0], 0.2, u[1])]
        p.face(f, "cladding", "#57473a", out=Vector((c, 0.1, EAVE + 0.8)) - sum((Vector(q) for q in f), Vector()) / 4)
        p.beam((u[0], 0.17, u[1]), (v[0], 0.17, v[1]), 0.06, 0.07, "paint", FRAME, up=(0, 1, 0))
    p.face([(x, 0.2, z) for x, z in (A, B, C)], "window", "#ffffff", [(x - X0, z - UP) for x, z in (A, B, C)], out=(0, -1, 0))
    for dx in (-1.15, 0, 1.15): p.box(c + dx - 0.03, c + dx + 0.03, 0.14, 0.2, zb, (C[1] - abs(dx) * (C[1] - zb) / (c - i0)), "paint", FRAME, skip="bdu")

# --- the side walls: a concrete base, boards, windows and the door of the stair
for s in (-1, 1):
    o = (X0, DEEP, 0.2) if s < 0 else (-X0, 0, 0.2); u = (0, -1, 0) if s < 0 else (0, 1, 0)
    flip = (lambda a, b: (DEEP - b, DEEP - a)) if s < 0 else (lambda a, b: (a, b))
    p.wall(o, u, (0, 0, 1), DEEP, 1.1, [], "concrete", CONC, (s, 0, 0), cut=(0.4,))
    H = EAVE - 1.3; w = [(*flip(2.2 + k * 4.4, 4.0 + k * 4.4), 3.75, 5.1) for k in range(4)]
    if s > 0: w[0] = (0.9, 1.95, 3.45, 5.4)
    o2 = (o[0] + s * 0.03, o[1], 1.3)
    p.wall(o2, u, (0, 0, 1), DEEP, H, w, "cladding", CEDAR, (s, 0, 0), reveal=0.16, reveal_col="#57473a", cut=(0.5, 3.2))
    for x0, x1, z0, z1 in w: p.window(o2, u, (0, 0, 1), (s, 0, 0), x0, x1, z0, z1, 0.16, mull=[(x0 + x1) / 2] if x1 - x0 > 1.2 else [], frame=FRAME, room=3)
    p.box(min(o2[0], o2[0] + s * 0.06), max(o2[0], o2[0] + s * 0.06), 0, DEEP, 1.24, 1.31, "metal", STEEL, skip="lr" if s > 0 else "lr")
for x0, x1 in ((X0 + k * W / 6, X0 + (k + 1) * W / 6) for k in range(6)):
    p.face([(x0, DEEP, 0.2), (x1, DEEP, 0.2), (x1, DEEP, EAVE), (x0, DEEP, EAVE)], "cladding", CEDAR, out=(0, 1, 0))
for i in range(N):
    xa = X0 + i * BAY; p.face([(xa, DEEP, EAVE), (xa + BAY, DEEP, EAVE), (xa + BAY / 2, DEEP, RIDGE)], "cladding", CEDAR, out=(0, 1, 0))

# --- the roof: profiled sheet, 1.5 m over the balcony, with bargeboards, ridge caps and valley gutters
Y0, Y1, T = -1.6, DEEP + 0.5, 0.2; E = 0.45
for i in range(N):
    xa = X0 + i * BAY; c = xa + BAY / 2
    for s in (-1, 1):
        edge = s * BAY / 2 + (s * E if (i == 0 and s < 0) or (i == N - 1 and s > 0) else 0)
        xe, ze = c + edge, RIDGE - pitch * abs(edge); ys = [Y0, 0.0, 5, 10.5, 16, Y1]
        for y0, y1 in zip(ys, ys[1:]):
            q = [(c, y0, RIDGE + T), (xe, y0, ze + T), (xe, y1, ze + T), (c, y1, RIDGE + T)]
            p.face(q, "roof", ROOF, grain=(s, 0, -pitch), out=(0, 0, 1))
            if y0 < 0 or abs(edge) > BAY / 2: p.face([(x, y, z - T) for x, y, z in q], "cladding", "#a98f70", grain=(0, 1, 0), out=(0, 0, -1))
        for y, n in ((Y0, -1), (Y1, 1)):                   # the bargeboard
            p.beam((c, y, RIDGE + T / 2 + 0.01), (xe, y, ze + T / 2 + 0.01), 0.05, 0.27, "paint", "#2b2f33", up=(0, 0, 1))
        if abs(edge) > BAY / 2:                            # the outer gutter and its pipes
            p.tube([(xe + s * 0.06, Y0, ze + 0.1), (xe + s * 0.06, Y1, ze + 0.1)], 0.075, 6, "metal", "#6f7579")
            for y in (0.35, DEEP - 0.4): p.tube([(xe + s * 0.06, y, ze + 0.05), (-s * X0 + s * 0.1, y, ze - 0.45), (s * W / 2 + s * 0.1, y, 0.25)], 0.045, 6, "metal", "#6f7579")
    p.tube([(c, Y0 - 0.02, RIDGE + T + 0.02), (c, Y1, RIDGE + T + 0.02)], 0.09, 6, "metal", "#50565b")
    if i:                                                  # a valley gutter: its spout and pipe at the front
        p.box(xa - 0.12, xa + 0.12, Y0 - 0.03, Y1, EAVE + T - 0.02, EAVE + T + 0.05, "metal", "#50565b", skip="d")
        p.tube([(xa, Y0 + 0.1, EAVE + 0.15), (xa, -0.07, EAVE - 0.35), (xa, -0.07, UP)], 0.045, 6, "metal", "#6f7579")
    if i in (0, 2):                                        # rooflights
        for y in (5.5, 11.5):
            for dx in (1.0,):
                q = [(c + dx, y, RIDGE - pitch * dx + T + 0.07), (c + dx + 1.2, y, RIDGE - pitch * (dx + 1.2) + T + 0.07)]
                p.face([q[0], q[1], (q[1][0], y + 1.2, q[1][2]), (q[0][0], y + 1.2, q[0][2])], "window", "#ffffff", out=(0, 0, 1))

# --- the stair from the apron to the balcony, at the right end
sx0, sx1 = -X0 + 0.75, -X0 + 1.95; n = 25; y0, y1 = 5.9, -0.6; z0 = 0.28; rise = (UP - z0) / n; go = (y0 - y1) / n
for k in range(n):
    y = y0 - go * (k + 1); z = z0 + rise * (k + 1); p.box(sx0, sx1, y, y + go + 0.03, z - 0.04, z, "metal", "#7d8387", skip="")
for x in (sx0 - 0.03, sx1 + 0.03): p.beam((x, y0 + 0.05, z0 + 0.02), (x, y1, UP - 0.06), 0.05, 0.24, "metal", "#5b6165")
p.box(-X0 + 0.35, sx1 + 0.06, BAL, y1, UP - 0.12, UP, "metal", "#7d8387")
for x in (sx0, sx1): p.box(x - 0.05, x + 0.05, -2.1, -2.0, 0.2, UP - 0.1, "metal", "#5b6165", skip="du")
rail(p, [(sx1 + 0.03, y0, z0), (sx1 + 0.03, y1, UP), (sx1 + 0.03, BAL + 0.06, UP), (-X0 + 0.3, BAL + 0.06, UP)], infill="wires")
rail(p, [(sx0 - 0.03, y0, z0), (sx0 - 0.03, y1 + 1.2, UP - 1.2 * rise / go)], infill="wires")

# --- the lamps on the front
for i in range(N + 1):
    x = min(max(X0 + i * BAY, X0 + 0.28), -X0 - 0.28)
    p.box(x - 0.07, x + 0.07, -0.1, 0, 3.5, 3.85, "metal", "#2b2f33", skip="b")

m = bank(AT, FRONT, z=UPON)
place("boathouse", p, m, ground=UPON + 0.2)
w = lambda x, y, z: m @ Vector((x, y, z))
look("01a", w(-9, -38, 1.6), w(0, 0, 3.4), 28)
look("01b", w(-9, -12, 1.8), w(2, 0, 3.6), 30)
look("01c", w(24, -14, 3), w(8, 2, 4.0), 32)
