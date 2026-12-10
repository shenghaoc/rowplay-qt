# SPDX-License-Identifier: GPL-3.0-or-later
"""The surroundings stack's layer 5 (#265), as authored: rebuild the campus buildings,
the tower's cabin and the hide, detail the pontoons and the start jetty, and
bake ambient occlusion into every structure's point colours, in the open
rowing-dressing.blend; save it in place, uncompressed as committed.

Kept as the record of how the committed source was changed; the .blend,
not this script, is the source (ADR 0016).

blender -b --factory-startup --python-exit-code 1 rowing-dressing.blend -P author_dressing.py -- ENV_BLEND
"""
import sys
from pathlib import Path

import bpy

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import vkit  # noqa: E402
from vkit import DRESS_PREFIX, ENV_PREFIX, colours, set_colours, hemisphere, occlusion, lerp  # noqa: E402
import structures  # noqa: E402
import infra  # noqa: E402

ENV = Path(sys.argv[sys.argv.index("--") + 1])
AO_INSET, AO_REACH, AO_STRENGTH = 0.45, 4.0, 0.7
# Structures and their kind, as export_dressing.STRUCTURES lists them.
NAMES = [o.name[len(DRESS_PREFIX):] for o in bpy.data.collections["structures"].objects]


def log(*parts):
    print("author:", *parts, flush=True)


def struct_ao():
    """Each structure's colours darkened by the sky it cannot see: itself,
    the other structures, the terrain and, for what floats or spans, the
    water. A box's vertices are its corners, so the sky is sampled 0.45 m
    into each face that meets a corner, with that face's normal, and
    averaged: a corner under a roof would otherwise darken a whole wall.
    Glass is left as it is (it is the scheme's lit window)."""
    names = [n for n in NAMES if n != "island"]
    objs = {n: bpy.data.objects[DRESS_PREFIX + n] for n in names}
    terrain = vkit.append_objects(ENV, [ENV_PREFIX + "terrain"])
    t_bvh = vkit.bvh_of(terrain)
    s_bvh = vkit.bvh_of(list(objs.values()))
    dirs = hemisphere(40)
    floating = {"start-jetty", "launch-pontoon", "coaching-pontoon", "course-bridge"}
    for name, obj in objs.items():
        mesh = obj.data
        cols = colours(mesh)
        glass = {i for i, s in enumerate(obj.material_slots) if s.material and s.material.name == "glass"}
        faces_of = [[] for _ in mesh.vertices]
        for poly in mesh.polygons:
            for vi in poly.vertices:
                faces_of[vi].append(poly)
        planes = [(0.0, 0.55)] if name in floating else []
        new = []
        for i, v in enumerate(mesh.vertices):
            c = cols[i]
            polys = [p for p in faces_of[i] if p.material_index not in glass]
            if not polys:
                new.append(c)
                continue
            total = 0.0
            for poly in polys:
                d = poly.center - v.co
                inset = min(1.0, AO_INSET / d.length) if d.length > 1e-6 else 0.0
                total += occlusion(v.co + d * inset, poly.normal, dirs, AO_REACH,
                                   occluders=[(s_bvh, 0.0), (t_bvh, 0.3)], planes=planes)
            f = lerp(1.0, total / len(polys), AO_STRENGTH)
            new.append([c[0] * f, c[1] * f, c[2] * f, 1.0])
        set_colours(mesh, new)
    for obj in terrain:
        bpy.data.objects.remove(obj, do_unlink=True)
    log(f"struct-ao: {len(objs)} structures")


structures.compute_frames()
structures.run(None, log)
infra.run(None, log)
struct_ao()
for o in bpy.data.collections["structures"].objects:
    log(o.name, len(o.data.polygons), [m.name for m in o.data.materials])
bpy.ops.wm.save_mainfile(compress=False)
log("saved", bpy.data.filepath)
