# SPDX-License-Identifier: GPL-3.0-or-later
"""The furniture: one mesh for each kind, and where each one stands. The
boards, the marks of the two lines and the buoys take their places from
`rowing_course.py`."""
from kit import *
from stage import look, ground
V = bpy.data.collections["furniture-variants"]; I = Matrix.Identity(4)
p = Part(2)                                                  # a bench of oak slats on cast legs
for k in range(4): p.box(-0.9, 0.9, -0.22 + k * 0.115, -0.125 + k * 0.115, 0.43, 0.465, "cladding", p.jitter("#9a8468", 0.08))
for k in range(3): p.beam((-0.9, 0.28 + 0.03 * k, 0.58 + 0.125 * k), (0.9, 0.28 + 0.03 * k, 0.58 + 0.125 * k), 0.032, 0.1, "cladding", p.jitter("#9a8468", 0.08))
for x in (-0.72, 0.72):
    p.beam((x, -0.22, 0.0), (x, -0.18, 0.43), 0.05, 0.05, "metal", "#2f3437", up=(1, 0, 0)); p.beam((x, 0.26, 0.0), (x, 0.2, 0.43), 0.05, 0.05, "metal", "#2f3437", up=(1, 0, 0)); p.beam((x, 0.22, 0.42), (x, 0.37, 0.9), 0.05, 0.05, "metal", "#2f3437", up=(1, 0, 0)); p.box(x - 0.025, x + 0.025, -0.22, 0.24, 0.39, 0.43, "metal", "#2f3437")
place("bench", p, I, ground=0, collection=V)
p = Part(3)                                                  # a life ring on its post, with a throw line box
p.box(-0.05, 0.05, 0.0, 0.1, -0.2, 1.55, "cladding", "#8c7a62", skip="d"); p.box(-0.32, 0.32, -0.02, 0.0, 0.72, 1.48, "paint", "#b3392c")
n, t = 16, 6
for i in range(n):
    a0, a1 = 2 * math.pi * i / n, 2 * math.pi * (i + 1) / n; white = i % 4 == 0
    for j in range(t):
        b0, b1 = 2 * math.pi * j / t, 2 * math.pi * (j + 1) / t; q = lambda a, b: ((0.25 + 0.055 * math.cos(b)) * math.cos(a), -0.075 + 0.055 * math.sin(b), 1.1 + (0.25 + 0.055 * math.cos(b)) * math.sin(a))
        f = [q(a0, b0), q(a1, b0), q(a1, b1), q(a0, b1)]; am = (a0 + a1) / 2; c = Vector((0.25 * math.cos(am), -0.075, 1.1 + 0.25 * math.sin(am)))
        p.face(f, "paint", "#eeece6" if white else "#d8542c", smooth=True, out=sum((Vector(v) for v in f), Vector()) / 4 - c)
place("life-ring", p, I, ground=0, collection=V)
p = Part(4)                                                  # a flagpole with a plain club flag
p.tube([(0, 0, 0), (0, 0, 0.25)], 0.16, 10, "paint", "#9d9b94"); p.tube([(0, 0, 0.25), (0, 0, 4), (0, 0, 8.0)], [0.055, 0.045, 0.028], 8, "paint", "#e6e5df"); p.tube([(0, 0, 8.0), (0, 0, 8.05), (0, 0, 8.1)], [0.05, 0.06, 0.01], 8, "metal", "#c9b25a")
w = lambda u: 0.11 * u * math.sin(5.0 * u + 0.4); U = [0.03 + 1.5 * k / 7 for k in range(8)]
for a, b in zip(U, U[1:]):
    for z0, z1, c in ((6.75, 7.1, "#2c4f74"), (7.1, 7.45, "#eeece6"), (7.45, 7.8, "#2c4f74")):
        f = [(a, w(a), z0 - 0.12 * a), (b, w(b), z0 - 0.12 * b), (b, w(b), z1 - 0.12 * b), (a, w(a), z1 - 0.12 * a)]; p.face(f, "paint", c, smooth=True, out=(0, -1, 0)); p.face([(x, y + 0.004, z) for x, y, z in f], "paint", c, smooth=True, out=(0, 1, 0))
place("flagpole", p, I, ground=0, collection=V)
p = Part(5)                                                  # a single keel up on two trestles
for y in (-1.6, 1.6):
    for s in (-1, 1):
        p.tube([(s * 0.42, y - 0.3, 0.0), (s * 0.2, y, 0.95), (s * 0.42, y + 0.3, 0.0)], 0.018, 5, "metal", "#8f959a")
    p.tube([(-0.36, y, 1.02), (-0.2, y, 0.92), (0.2, y, 0.92), (0.36, y, 1.02)], 0.02, 5, "float", "#26292b")
rows = []
for t in (0, 0.03, 0.12, 0.28, 0.5, 0.72, 0.88, 0.97, 1):
    k = max(0.05, (1 - abs(2 * t - 1) ** 2.4) ** 0.8); rows.append([(0.145 * k * math.cos(math.pi * j / 6), -4.1 + 8.2 * t, 0.96 + 0.27 * k ** 0.4 * math.sin(math.pi * j / 6)) for j in range(7)])
for A, B in zip(rows, rows[1:]):
    for j in range(6): f = [A[j], A[j + 1], B[j + 1], B[j]]; p.face(f, "paint", "#ecebe5" if 1 <= j <= 4 else "#2c4f74", smooth=True, out=sum((Vector(v) for v in f), Vector()) / 4 - Vector((0, (A[0][1] + B[0][1]) / 2, 0.96)))
    p.face([A[0], A[6], B[6], B[0]], "paint", "#d9d8d1", out=(0, 0, -1))
for s in (-1, 1): p.tube([(s * 0.13, -0.3, 1.0), (s * 0.78, 0.1, 0.9), (s * 0.13, 0.5, 1.0)], 0.016, 5, "metal", "#5d6367")
place("trestle-hull", p, I, ground=0, collection=V)
p = Part(6)                                                  # a finish buoy with a red flag
prof = [(-0.18, 0.12), (-0.08, 0.24), (0.06, 0.28), (0.2, 0.24), (0.3, 0.12), (0.34, 0.05)]
p.tube([(0, 0, z) for z, r in prof], [r for z, r in prof], 12, "paint", "#eeece6"); p.tube([(0, 0, 0.32), (0, 0, 1.5)], 0.014, 5, "metal", "#8f959a")
for k in range(4):
    a, b = 0.46 * k / 4, 0.46 * (k + 1) / 4; y = lambda u: 0.05 * math.sin(9 * u) * u / 0.46; f = [(a, y(a), 1.15), (b, y(b), 1.13), (b, y(b), 1.46), (a, y(a), 1.48)]
    p.face(f, "paint", "#c4301f", smooth=True, out=(0, -1, 0)); p.face([(x, v + 0.003, z) for x, v, z in f], "paint", "#c4301f", smooth=True, out=(0, 1, 0))
place("finish-buoy", p, I, ground=None, collection=V)

# The seven boards. R4: 2 m by 1 m or more, on the two banks.
for metres in rowing_course.BOARDS:
    text = f"{metres:.0f}"; p = Part(int(text)); z, Wd, Ht = 1.15, 3.0, 1.5
    for x in (-1.1, 1.1): p.tube([(x, 0.1, -0.45), (x, 0.1, z + Ht + 0.12)], 0.065, 7, "paint", "#8a7a63")
    p.box(-Wd / 2, Wd / 2, -0.02, 0.02, z, z + Ht, "paint", "#ecebe4")
    for x0, x1, z0, z1 in ((-Wd / 2, Wd / 2, z, z + 0.06), (-Wd / 2, Wd / 2, z + Ht - 0.06, z + Ht), (-Wd / 2, -Wd / 2 + 0.06, z, z + Ht), (Wd / 2 - 0.06, Wd / 2, z, z + Ht)): p.box(x0, x1, -0.032, 0.032, z0, z1, "paint", "#b3392c")
    for s in (-1, 1): numeral(p, text, (0, s * 0.02, z + Ht / 2), (-s, 0, 0), (0, 0, 1), (0, s, 0), 0.96 if len(text) < 4 else 0.84, 0.17, "paint", "#17191b")
    place("distance-board-" + text, p, I, ground=0, collection=V)
p = Part(7)                                                  # the sight mark of a line. R4: half black and half yellow
for x in (-0.55, 0.55): p.box(x - 0.05, x + 0.05, 0.03, 0.12, -0.4, 2.7, "metal", "#8f959a", skip="d")
p.box(-0.75, -0.004, -0.03, 0.03, 0.7, 2.7, "paint", "#151617"); p.box(0.0, 0.75, -0.03, 0.03, 0.7, 2.7, "paint", "#e7c21d")
place("line-mark", p, I, ground=0, collection=V)
def float_ball(p, r, col, sink=0.25):                        # a round buoy that floats with a part of it under the water
    z = r * (1 - 2 * sink); rings = [(math.sin(math.pi * k / 6) * r, z - math.cos(math.pi * k / 6) * r) for k in range(7)]
    p.tube([(0, 0, b) for _, b in rings], [max(a, 0.004) for a, _ in rings], 8, "paint", col)
p = Part(8); float_ball(p, 0.20, "#e8742a"); place("lane-marker", p, I, ground=None, collection=V)      # FM: 40 cm across
p = Part(9); float_ball(p, 0.55, "#e8742a", 0.2); p.tube([(0, 0, 0.84), (0, 0, 0.98)], [0.09, 0.06], 8, "metal", "#8f959a"); place("turning-buoy", p, I, ground=None, collection=V)
p = Part(10); W, D, F = 3.0, 2.6, 0.5; CED = "#8d6f52"       # the hut of the intermediate times, each 500 m (R4)
p.box(-W / 2 - 0.2, W / 2 + 0.2, -0.7, D, -0.3, F, "concrete", "#a09e97", skip="d")
p.wall((-W / 2, 0, F), (1, 0, 0), (0, 0, 1), W, 2.3, [(0.3, 2.7, 0.9, 2.0)], "cladding", CED, (0, -1, 0), reveal=0.1); p.window((-W / 2, 0, F), (1, 0, 0), (0, 0, 1), (0, -1, 0), 0.3, 2.7, 0.9, 2.0, 0.1, mull=[1.5], frame="#2a2e32", room=3)
p.box(-W / 2, W / 2, 0, D, F, F + 2.3, "cladding", CED, skip="fdu", grain=(0, 0, 1)); p.box(-W / 2 - 0.3, W / 2 + 0.3, -0.6, D + 0.2, F + 2.3, F + 2.42, "metal", "#474d50")
place("timing-hut", p, I, ground=0, collection=V)

# Where they stand: kind, course distance, distance from the water, bank, turn
# from "faces the water", and the first tier. A part that floats has a
# negative distance from the water: its offset is from the line of the lanes.
TIERS = ("low", "medium", "high", "ultra"); C = rowing_course.COURSE; E = rowing_course.TRAFFIC; MID = {side: -edge for side, edge in rowing_course.EDGE.items()}        # the centreline, as a distance from the water
AFLOAT = {"finish-buoy", "lane-marker", "turning-buoy"}
SPOTS = [("finish-buoy", C, 5.5 - E, "right", 0, 0),          # R4: 5 m or more outside the lanes. The left flag is on the bank (03_tower.py)
         *[(f"distance-board-{b:.0f}", b, 3.4, side, 0, 0) for b in rowing_course.BOARDS for side in ("left", "right")],
         ("line-mark", 0.0, 4.6, "right", 0, 0), ("line-mark", C, 4.6, "right", 0, 0),
         *[("timing-hut", d, 5.2, "left", 0, 0) for d in (500.0, 1000.0, 1500.0)],
         # The traffic water on the right: 15 m for the crews that go to the start (R4). Its line of buoys is 2.5 m from lane 6.
         *[("lane-marker", 25.0 + 50.0 * k, 2.5 - E, "right", 0, (0, 2, 1, 2)[k % 4]) for k in range(40)],
         ("turning-buoy", C + 25, MID["left"] + 20, "left", 0, 0), ("turning-buoy", C + 25, MID["right"] + 20, "right", 0, 0),       # FM: 20 to 30 m beyond the line
         ("turning-buoy", -60.0, 2.5 - E, "right", 0, 0), ("turning-buoy", -30.0, 2.5 - E, "right", 0, 0),    # FM: the gate to the start, 30 m apart
         ("turning-buoy", -100.0, MID["left"] + 12, "left", 0, 1), ("turning-buoy", -100.0, MID["right"] + 12, "right", 0, 1),
         ("flagpole", C + 12, 10.5, "left", 0, 1), ("flagpole", C + 16, 10.5, "left", 0, 1), ("flagpole", C + 20, 10.5, "left", 0, 2), ("flagpole", C + 64, 12.0, "left", 0, 1), ("flagpole", C + 68, 12.0, "left", 0, 2),
         ("life-ring", C + 126, 4.0, "left", 0, 1), ("life-ring", C + 150, 4.0, "left", 0, 1), ("life-ring", 1176.0, 6.6, "left", 0, 2), ("life-ring", -20.0, 5.6, "left", 0, 2),
         ("trestle-hull", C + 119.0, 13.5, "left", -24, 1), ("trestle-hull", C + 115.5, 14.2, "left", -24, 1), ("trestle-hull", C + 157.0, 14.0, "left", 20, 2), ("trestle-hull", C + 112.0, 14.6, "left", -26, 3),
         *[("bench", s, 5.4, "left", 0, t) for s, t in ((C + 34, 1), (C + 57, 2), (C + 76, 1), (C + 81, 2), (C + 92, 2), (C + 98, 3), (1742, 1), (1748, 2), (1250, 2), (1020, 2), (640, 3), (246, 3))]]
for i, (kind, s, out, side, turn, tier) in enumerate(SPOTS):
    m = bank(s, out, side); q = m.translation; g = 0.0 if kind in AFLOAT else ground(q.x, q.y)
    if 2120 < s < 2156 and 4.8 < out < 18.4 and kind not in AFLOAT: g = 1.16        # on the apron
    o = bpy.data.objects.new(f"{kind}.{i:03d}", bpy.data.meshes[PREFIX + kind]); bpy.data.collections[f"furniture-{TIERS[tier]}"].objects.link(o)
    o.location = (q.x, q.y, g); o.rotation_euler.z = math.radians(((0 if side == "left" else 180) + turn) % 360)
w = lambda s, o, z: Vector((rowing_course.point(s)[0], -o, z))
look("09a", w(1985, 12, 2.0), w(2000, 47, 1.2), 34); look("09b", w(2098, -20, 1.9), w(2146, -54, 1.6), 30); look("09c", w(478, -24, 1.8), w(501, -47, 1.8), 34)
