# SPDX-License-Identifier: GPL-3.0-or-later
"""Each structure's plan frame: the minimum-area rectangle round its
vertices (centre, yaw of its long side, length, depth), the base and top
heights, and which side faces the basin centre.

blender -b --factory-startup --python-exit-code 1 rowing-dressing.blend -P frames.py -- OUT.json
"""
import json
import math
import sys

import bpy

out = sys.argv[sys.argv.index("--") + 1]
result = {}
for obj in bpy.data.collections["structures"].objects:
    pts = [(v.co.x, v.co.y) for v in obj.data.vertices]
    zs = [v.co.z for v in obj.data.vertices]
    best = None
    for step in range(1800):
        a = math.radians(step * 0.05)
        c, s = math.cos(a), math.sin(a)
        us = [x * c + y * s for x, y in pts]
        vs = [-x * s + y * c for x, y in pts]
        area = (max(us) - min(us)) * (max(vs) - min(vs))
        if best is None or area < best[0]:
            best = (area, a, min(us), max(us), min(vs), max(vs))
    _, a, u0, u1, v0, v1 = best
    c, s = math.cos(a), math.sin(a)
    uc, vc = (u0 + u1) / 2, (v0 + v1) / 2
    cx, cy = uc * c - vc * s, uc * s + vc * c
    # Which local axis points at the basin centre (0, 0)?
    to_c = (-cx, -cy)
    du = to_c[0] * c + to_c[1] * s
    dv = -to_c[0] * s + to_c[1] * c
    result[obj.name] = {
        "centre": [round(cx, 3), round(cy, 3)], "yaw_deg": round(math.degrees(a), 2),
        "u_len": round(u1 - u0, 3), "v_len": round(v1 - v0, 3),
        "z": [round(min(zs), 3), round(max(zs), 3)],
        "radius": round(math.hypot(cx, cy), 2),
        "to_centre_local": [round(du, 2), round(dv, 2)],
    }
json.dump(result, open(out, "w"), indent=1)
for k, v in result.items():
    print(k, v)
