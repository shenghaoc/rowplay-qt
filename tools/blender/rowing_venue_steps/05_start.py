# SPDX-License-Identifier: GPL-3.0-or-later
"""The start: the bridge with a finger for each lane, the tower of the
starter and the hut of the aligner.

FM (B.3): the bridge is 21 to 22 m behind the start line and 1.5 to 2 m wide
(R4: 2 m or more); a finger is 0.8 to 1 m wide and 16 m or more long, in the
middle of its lane, with its front 0.4 to 0.5 m above the water; the traffic
light is 3 m from the middle of the finger, on the side of the middle of the
course, 0.7 to 1.1 m above the water; the tower is 40 to 50 m behind the line
(R4), on a platform of 6 m by 6 m, with a floor of 9 to 12 m2 at 3 to 5 m; the
hut is on the line, 15 to 40 m from the first lane (R4), with 9 m2 at 1 m or
more above the water."""
from kit import *
from stage import look
DECK, EDGE, FLOAT, STEEL, RED = "#948a7c", "#c9c8c1", "#2e3336", "#9aa0a4", "#b04435"
H = rowing_course.HALF_LANES
LANES = [(n, -rowing_course.lane(n)) for n in range(1, rowing_course.LANE_COUNT + 1)]      # (number, Blender y)
def deck(p, x0, x1, y0, y1, z, n, along="y", low=-0.34):
    """A floating deck: boards, an edge and its floats."""
    for k in range(n):
        if along == "y": q = (x0, x1, y0 + (y1 - y0) * k / n, y0 + (y1 - y0) * (k + 1) / n)
        else: q = (x0 + (x1 - x0) * k / n, x0 + (x1 - x0) * (k + 1) / n, y0, y1)
        p.face([(q[0], q[2], z), (q[1], q[2], z), (q[1], q[3], z), (q[0], q[3], z)], "deck", p.jitter(DECK, 0.09), grain=(1, 0, 0) if along == "y" else (0, 1, 0), out=(0, 0, 1))
    p.box(x0 - 0.05, x1 + 0.05, y0 - 0.05, y1 + 0.05, z - 0.17, z - 0.004, "float", EDGE)
    p.box(x0 + 0.12, x1 - 0.12, y0 + 0.12, y1 - 0.12, low, z - 0.17, "float", FLOAT, skip="u")
def post(p, x, y, top, r=0.1): p.tube([(x, y, -0.9), (x, y, 0.1), (x, y, top)], r, 7, "metal", "#848b90", caps=False); p.tube([(x, y, top), (x, y, top + 0.09)], [r * 1.1, 0.01], 7, "metal", "#e4e3dd")

# --- the bridge with the fingers. The frame is the start line: x along the course, y across it.
p = Part(5); B0, B1, Z = -23.6, -21.5, 0.34; TIP = rowing_course.START_TIP
YL = rowing_course.EDGE["left"] - 2.0
deck(p, B0, B1, -H - 2.0, YL, Z, 48)                         # the bridge, and on to the left bank
p.beam((B0 + 1.05, YL - 0.3, Z + 0.05), (B0 + 1.05, YL + 6.2, 1.06), 1.9, 0.08, "deck", DECK)
for y in [-H - 1.9, *[(k + 0.5 - 3) * 12.5 for k in range(6)], 39.6]: post(p, B0 - 0.2, y, 1.1)
rail(p, [(B0 + 0.08, -H - 1.9, Z), (B0 + 0.08, -1.4, Z)], infill="none", post=3.1, h=1.0); rail(p, [(B0 + 0.08, 1.4, Z), (B0 + 0.08, YL, Z)], infill="none", post=3.1, h=1.0)
for n, y in LANES:
    # The finger slides under the bridge: 16 m from its back to its front.
    deck(p, TIP - 16.0, TIP - 1.5, y - 0.45, y + 0.45, 0.24, 7, along="x")
    # The front stands 0.45 m over the water, thus the stern goes below it.
    p.face([(TIP - 1.5, y - 0.45, 0.24), (TIP - 1.0, y - 0.45, 0.45), (TIP - 1.0, y + 0.45, 0.45), (TIP - 1.5, y + 0.45, 0.24)], "deck", DECK, out=(0, 0, 1)); p.box(TIP - 1.0, TIP, y - 0.45, y + 0.45, 0.40, 0.45, "deck", p.jitter(DECK), grain=(0, 1, 0))
    for s in (-1, 1): p.beam((TIP - 1.55, y + s * 0.43, 0.15), (TIP - 0.98, y + s * 0.43, 0.40), 0.05, 0.08, "metal", STEEL)
    post(p, -15.0, y + 0.6, 0.75, 0.07)
    # The number of the lane: to the crews and to the aligner.
    p.box(B1 - 0.25, B1 - 0.17, y - 0.42, y + 0.42, Z + 0.62, Z + 1.5, "paint", "#ecebe4"); p.box(B1 - 0.24, B1 - 0.18, y - 0.03, y + 0.03, Z, Z + 0.62, "metal", STEEL, skip="du")
    numeral(p, str(n), (B1 - 0.17, y, Z + 1.06), (0, 1, 0), (0, 0, 1), (1, 0, 0), 0.62, 0.12, "paint", "#17191b"); numeral(p, str(n), (B1 - 0.25, y, Z + 1.06), (0, -1, 0), (0, 0, 1), (-1, 0, 0), 0.62, 0.12, "paint", "#17191b")
    # The traffic light, 3 m to the side of the middle of the course.
    t = y - 3.0 if y > 0 else y + 3.0
    p.box(B1 + 0.02, B1 + 0.30, t - 0.26, t + 0.26, 0.48, 1.42, "paint", "#1c1f21"); p.box(B1 - 0.05, B1 + 0.05, t - 0.05, t + 0.05, Z - 0.1, 1.2, "metal", STEEL, skip="du")
    for z, c in ((1.17, "#c4281f"), (0.73, "#1f7a43")): p.tube([(B1 + 0.30, t, z), (B1 + 0.33, t, z)], 0.15, 12, "paint", c)
m = midline(0); place("start-bridge", p, m, ground=0.0, wet=True)

# --- the tower of the starter, 45 m behind the line, in the middle
p = Part(51); X = -45.0; F = 4.0
deck(p, X - 3, X + 3, -3, 3, 0.36, 6); deck(p, X + 3, B0, -0.9, 0.9, 0.34, 10, along="x")
for x in (X - 3.15, X + 3.15):
    for y in (-2.6, 2.6): post(p, x, y, 1.1)
for x in (-1.55, 1.55):
    for y in (-1.5, 1.5): p.box(X + x - 0.07, X + x + 0.07, y - 0.07, y + 0.07, 0.36, F + 3.1, "metal", "#4d5559", skip="du")
for s in (-1, 1):
    p.beam((X - 1.55, s * 1.5, 0.5), (X + 1.55, s * 1.5, F - 0.3), 0.04, 0.06, "metal", "#4d5559"); p.beam((X + 1.55, s * 1.5, 0.5), (X - 1.55, s * 1.5, F - 0.3), 0.04, 0.06, "metal", "#4d5559")
    p.beam((X + s * 1.55, -1.5, 0.5), (X + s * 1.55, 1.5, F - 0.3), 0.04, 0.06, "metal", "#4d5559")
p.box(X - 1.7, X + 1.7, -1.65, 1.65, F - 0.18, F - 0.01, "metal", "#4d5559")
for k in range(3): p.face([(X - 1.65 + 1.1 * k, -1.6, F), (X - 0.55 + 1.1 * k, -1.6, F), (X - 0.55 + 1.1 * k, 1.6, F), (X - 1.65 + 1.1 * k, 1.6, F)], "deck", p.jitter(DECK), out=(0, 0, 1))
for o, u, L, n in (((X + 1.62, -1.6, F), (0, 1, 0), 3.2, (1, 0, 0)), ((X + 1.6, 1.62, F), (-1, 0, 0), 3.2, (0, 1, 0)), ((X - 1.6, -1.62, F), (1, 0, 0), 3.2, (0, -1, 0))):
    p.wall(o, u, (0, 0, 1), L, 1.05, [], "cladding", RED, n, cut=(0.3,)); c = Vector(o) - Vector(n) * 0.04; p.wall(c, u, (0, 0, 1), L, 1.05, [], "cladding", "#8f7759", -Vector(n), cut=(0.3,))
rail(p, [(X - 1.6, 1.6, F), (X - 1.6, 0.4, F)], infill="wires", post=1.2)
p.box(X - 2.1, X + 2.3, -2.1, 2.1, F + 3.1, F + 3.24, "metal", "#3f464a"); p.box(X - 2.05, X + 2.25, -2.05, 2.05, F + 3.05, F + 3.1, "cladding", "#b19875", skip="u", grain=(1, 0, 0))
p.box(X + 0.9, X + 1.4, -0.5, 0.5, F, F + 1.12, "cladding", "#8f7759", skip="d")                       # the table of the starter
for y in (-1.05, 1.05): p.box(X + 1.66, X + 1.86, y - 0.2, y + 0.2, F + 2.6, F + 3.0, "paint", "#24282a")
p.tube([(X + 1.66, 0, F + 0.52), (X + 1.74, 0, F + 0.52)], 0.46, 18, "paint", "#f2f0e8"); p.tube([(X + 1.66, 0, F + 0.52), (X + 1.72, 0, F + 0.52)], 0.5, 18, "paint", "#24282a")
for a, L in ((math.radians(300), 0.24), (math.radians(60), 0.36)): p.beam((X + 1.75, 0, F + 0.52), (X + 1.75, L * math.sin(a), F + 0.52 + L * math.cos(a)), 0.03, 0.004, "paint", "#1b1d1f", up=(1, 0, 0))
n = 18                                                          # the ladder stair at the back
for k in range(n): z = 0.36 + (F - 0.36) * (k + 1) / n; x = X - 1.75 - 2.2 * (1 - (k + 1) / n) * 0.55; p.box(x - 0.13, x + 0.13, -1.3, -0.5, z - 0.035, z, "metal", "#7d8387")
for y in (-1.33, -0.47): p.beam((X - 1.75 - 1.21, y, 0.4), (X - 1.72, y, F), 0.04, 0.16, "metal", "#4d5559"); p.tube([(X - 2.96, y, 1.3), (X - 1.72, y, F + 0.95)], 0.02, 5, "metal", STEEL)
place("start-tower", p, m, ground=0.0, wet=True)

# --- the hut of the aligner, on the line of the start, on the left bank
p = Part(52); W, D, F, Hh = 3.4, 3.2, 0.42, 2.5; CED, FR = "#8d6f52", "#2a2e32"
p.box(-W / 2 - 0.3, W / 2 + 0.3, -0.9, D + 0.1, 0.0, F, "concrete", "#a09e97", skip="d")
p.wall((-W / 2, 0, F), (1, 0, 0), (0, 0, 1), W, Hh, [(0.2, 3.2, 0.85, 2.15)], "cladding", CED, (0, -1, 0), reveal=0.12, cut=(0.3,)); p.window((-W / 2, 0, F), (1, 0, 0), (0, 0, 1), (0, -1, 0), 0.2, 3.2, 0.85, 2.15, 0.12, mull=[1.2, 2.2], frame=FR, room=2)
for s in (-1, 1):
    o = (s * W / 2, D if s < 0 else 0, F); u = (0, s, 0); h = (D - 1.7, D - 0.3) if s < 0 else (0.3, 1.7)
    p.wall(o, u, (0, 0, 1), D, Hh, [(*h, 0.85, 2.15)], "cladding", CED, (s, 0, 0), reveal=0.12, cut=(0.3,)); p.window(o, u, (0, 0, 1), (s, 0, 0), *h, 0.85, 2.15, 0.12, frame=FR, room=4 + s)
p.wall((W / 2, D, F), (-1, 0, 0), (0, 0, 1), W, Hh, [(1.2, 2.2, 0.02, 2.1)], "cladding", CED, (0, 1, 0), cut=(0.3,)); p.box(-0.5, 0.5, D - 0.16, D - 0.1, F + 0.02, F + 2.1, "paint", "#2f4f66", skip="f")
q = [(-W / 2 - 0.4, -0.8, F + Hh + 0.32), (W / 2 + 0.4, -0.8, F + Hh + 0.32), (W / 2 + 0.4, D + 0.4, F + Hh), (-W / 2 - 0.4, D + 0.4, F + Hh)]
p.face([(a, b, c + 0.12) for a, b, c in q], "roof", "#474d50", grain=(0, 1, 0), out=(0, 0, 1)); p.face(q, "cladding", "#b19875", out=(0, 0, -1))
for a, b in zip(q, q[1:] + q[:1]): p.beam((a[0], a[1], a[2] + 0.06), (b[0], b[1], b[2] + 0.06), 0.03, 0.16, "paint", FR)
p.tube([(0, -0.82, F), (0, -0.82, F + Hh + 0.3)], 0.006, 4, "metal", "#2a2c2e")                            # the wire of the start line
p.box(-0.12, 0.12, -0.1, 0.12, F + 2.2, F + 2.4, "paint", "#17191b")
m2 = bank(0, 20.0 - rowing_course.FREE_WATER, z=0.87); place("aligner-hut", p, m2, ground=1.07)
w = lambda s, o, z: Vector((rowing_course.point(s)[0], -o, z))
look("05a", w(14, 14, 2.6), w(-24, -4, 1.4), 26); look("05b", w(-32, 22, 2.4), w(-8, -8, 0.8), 28); look("05c", w(6, -24, 1.8), w(-3, -58, 2.0), 30)
