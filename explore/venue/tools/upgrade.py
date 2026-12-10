# SPDX-License-Identifier: GPL-3.0-or-later
"""Upgrade scratch copies of the venue's sources (exploration, not a phase).

    blender -b --factory-startup --python-exit-code 1 -P upgrade.py -- \
        --src assets/replay/authored --out explore/venue/scratch/<variant>/authored \
        --steps remodel,infra,struct-ao,conifer,veg,reeds,edge,ground-ao

Opens the committed `rowing-dressing.blend` and `rowing-environment.blend`,
applies the named steps and saves both under --out, beside a copy of the
committed instance tables and dressing GLB (the exporters read them before
they rewrite them). Nothing under --src is written. Every step is
deterministic: seeded randomness, fixed ray sets.

Dressing steps run first (the environment's ground bake reads the new
structures):

- remodel: the campus buildings and the tower rebuilt (remodel.py);
- infra: the pontoons' and the start jetty's decks, floats, piles and
  ladders detailed (infra.py);
- struct-ao: each structure's point colours darkened by the sky it cannot
  see (itself, the other structures, the terrain, the water);

Environment steps:

- veg: crowns smooth-shaded with normals bent toward the crown's
  ellipsoid, and their colours baked from ambient occlusion, height and
  noise, with a hue per species;
- conifer: the conifer rebuilt as drooping, ragged tiers;
- reeds: the reed clump rebuilt as a dense clump of bent blades and plumes;
- edge: reed beds and shrubs added along the shore;
- ground-ao: the terrain's colours darkened round the structures and under
  the trees shown at Low and Medium.
"""

import argparse
import math
from pathlib import Path
import random
import shutil
import sys
import time

import bmesh
import bpy
from mathutils import Vector, noise
from mathutils.bvhtree import BVHTree

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(ROOT / "tools/blender"))

import vkit  # noqa: E402
from vkit import ENV_PREFIX, DRESS_PREFIX, colours, set_colours, hemisphere, occlusion, lerp, smoothstep  # noqa: E402

TIERS = ("low", "medium", "high", "ultra")
LOG = []


def log(*parts):
    line = " ".join(str(p) for p in parts)
    LOG.append(line)
    print("upgrade:", line, flush=True)


# --------------------------------------------------------------------------
# Vegetation


SPECIES = {
    # variant: (rgb multiplier on the authored albedo, normal bend toward the
    # crown's ellipsoid, brightness lift)
    "tree-broadleaf-a": ((1.00, 1.06, 0.92), 0.6, 1.15),
    "tree-broadleaf-b": ((1.14, 1.08, 0.86), 0.6, 1.12),
    "tree-poplar": ((1.12, 1.24, 0.84), 0.5, 1.10),
    "tree-conifer": ((0.86, 1.00, 1.08), 0.35, 1.05),
    "shrub": ((1.06, 1.10, 0.92), 0.6, 1.10),
}


def is_trunk(c):
    return c[0] > c[1] * 1.02


def shade_plant(variant):
    obj = bpy.data.objects[ENV_PREFIX + variant]
    mesh = obj.data
    tint, bend, lift = SPECIES[variant]
    cols = colours(mesh)
    trunk = [is_trunk(c) for c in cols]
    pts = [v.co.copy() for v in mesh.vertices]
    geo = [v.normal.copy() for v in mesh.vertices]
    crown = [i for i, t in enumerate(trunk) if not t]
    lo = Vector((min(pts[i].x for i in crown), min(pts[i].y for i in crown), min(pts[i].z for i in crown)))
    hi = Vector((max(pts[i].x for i in crown), max(pts[i].y for i in crown), max(pts[i].z for i in crown)))
    centre = (lo + hi) / 2
    radii = Vector((max((hi.x - lo.x) / 2, 0.4), max((hi.y - lo.y) / 2, 0.4), max((hi.z - lo.z) / 2, 0.4)))
    outward = sum((geo[i].dot(pts[i] - centre) for i in crown)) / len(crown)
    normals = []
    for i, p in enumerate(pts):
        if trunk[i]:
            normals.append(geo[i])
            continue
        d = p - centre
        ell = Vector((d.x / radii.x ** 2, d.y / radii.y ** 2, d.z / radii.z ** 2)).normalized()
        normals.append((geo[i] * (1.0 - bend) + ell * bend).normalized())
    bvh = vkit.mesh_bvh(mesh)
    dirs = hemisphere(64)
    reach = max(radii) * 1.6
    seed = Vector((len(variant) * 3.1, 1.7, 0.3))
    new = []
    for i, p in enumerate(pts):
        c = cols[i]
        if trunk[i]:
            a = occlusion(p, geo[i], dirs, reach, occluders=[(bvh, 0.0)], planes=[(0.0, 0.4)])
            f = lerp(0.6, 1.1, a)
            new.append([c[0] * f, c[1] * f, c[2] * f, 1.0])
            continue
        a = occlusion(p, normals[i], dirs, reach, occluders=[(bvh, 0.0)], planes=[(0.0, 0.45)])
        h = (p.z - lo.z) / max(hi.z - lo.z, 1e-6)
        shade = lerp(0.40, 1.22, a ** 1.15)
        grad = lerp(0.80, 1.12, smoothstep(0.0, 1.0, h))
        var = 1.0 + 0.11 * noise.noise(p * 0.32 + seed)
        f = shade * grad * var * lift
        warm = max(-0.5, min(0.5, (a - 0.55) * 1.1 + (h - 0.5) * 0.5))
        new.append([c[0] * tint[0] * f * (1.0 + 0.28 * warm),
                    c[1] * tint[1] * f * (1.0 + 0.06 * warm),
                    c[2] * tint[2] * f * (1.0 - 0.32 * warm), 1.0])
    mesh.shade_smooth()
    mesh.normals_split_custom_set_from_vertices(normals)
    set_colours(mesh, new)
    mesh.update()
    log(f"veg {variant}: {len(crown)} crown vertices, outward {outward:+.2f}, "
        f"mean AO factor {sum(sum(n[:3]) / max(sum(c[:3]), 1e-9) for n, c in zip(new, cols)) / len(new):.2f}")


def step_veg(ctx):
    for variant in SPECIES:
        if variant == "tree-conifer" and "conifer" in ctx.steps:
            continue  # rebuilt and shaded by its own step
        shade_plant(variant)


def step_conifer(ctx):
    """A spruce: nine ragged, drooping tiers on a tapered trunk."""
    obj = bpy.data.objects[ENV_PREFIX + "tree-conifer"]
    old = colours(obj.data)
    dark = min((c for c in old if not is_trunk(c)), key=lambda c: c[1])
    light = max((c for c in old if not is_trunk(c)), key=lambda c: c[1])
    bark = next(c for c in old if is_trunk(c))
    rng = random.Random(20261211)
    bm = bmesh.new()
    col = bm.verts.layers.float_color.new("Col")

    def vert(p, c):
        v = bm.verts.new(p)
        v[col] = (*c[:3], 1.0)
        return v

    # The trunk: a tapered hexagonal prism, open at the top (inside the crown).
    sides = 6
    ring0 = [vert((0.24 * math.cos(2 * math.pi * k / sides), 0.24 * math.sin(2 * math.pi * k / sides), -0.3), bark)
             for k in range(sides)]
    ring1 = [vert((0.10 * math.cos(2 * math.pi * k / sides), 0.10 * math.sin(2 * math.pi * k / sides), 9.0), bark)
             for k in range(sides)]
    for k in range(sides):
        bm.faces.new((ring0[k], ring0[(k + 1) % sides], ring1[(k + 1) % sides], ring1[k]))
    tiers = 9
    segs = 11
    z_base, z_top = 1.1, 14.2
    for t in range(tiers):
        u = t / (tiers - 1)
        z0 = lerp(z_base, z_top - 2.2, u ** 0.92)
        height = lerp(3.0, 2.2, u)
        radius = lerp(2.75, 0.75, u ** 0.85)
        droop = lerp(0.55, 0.2, u)
        turn = rng.uniform(0, 2 * math.pi)
        apex = vert((rng.uniform(-0.08, 0.08), rng.uniform(-0.08, 0.08), z0 + height), light)
        mids, rims = [], []
        for s in range(segs):
            a = turn + 2 * math.pi * s / segs
            rr = radius * rng.uniform(0.78, 1.18)
            # A ragged rim: every other point reaches out and droops further.
            reach = 1.0 if s % 2 == 0 else rng.uniform(0.72, 0.9)
            r = rr * reach
            mids.append(vert((0.55 * r * math.cos(a), 0.55 * r * math.sin(a),
                              z0 + height * 0.42 + rng.uniform(-0.1, 0.1)), light))
            rims.append(vert((r * math.cos(a), r * math.sin(a), z0 - droop * reach + rng.uniform(-0.12, 0.08)), dark))
        under = vert((0.0, 0.0, z0 + 0.55), dark)
        for s in range(segs):
            n = (s + 1) % segs
            bm.faces.new((apex, mids[s], mids[n]))
            bm.faces.new((mids[s], rims[s], rims[n], mids[n]))
            bm.faces.new((under, rims[n], rims[s]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    mesh = obj.data
    slots = [m for m in mesh.materials]
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.clear()
    for m in slots:
        mesh.materials.append(m)
    mesh.update()
    log(f"conifer rebuilt: {len(mesh.polygons)} triangles")
    shade_plant("tree-conifer")


def step_reeds(ctx):
    """A dense reed clump: bent blades from the water up, and a few plumes."""
    obj = bpy.data.objects[ENV_PREFIX + "reeds"]
    old = colours(obj.data)
    base_c = min(old, key=lambda c: c[1])
    tip_c = max(old, key=lambda c: c[1])
    plume_c = (0.26, 0.2, 0.15)
    rng = random.Random(20261212)
    bm = bmesh.new()
    col = bm.verts.layers.float_color.new("Col")
    normals = {}

    def vert(p, c, n):
        v = bm.verts.new(p)
        v[col] = (*c[:3], 1.0)
        normals[v] = n
        return v

    blades = 46
    for b in range(blades):
        # Clustered round a few stools, as reed beds grow from rhizomes.
        stool = b % 4
        sa = stool * math.pi / 2 + 0.6
        cx, cy = 0.22 * math.cos(sa), 0.22 * math.sin(sa)
        r = 0.2 * math.sqrt(rng.random())
        a = rng.uniform(0, 2 * math.pi)
        x, y = cx + r * math.cos(a), cy + r * math.sin(a)
        out = Vector((x, y, 0.0)).normalized() if (x or y) else Vector((1, 0, 0))
        lean = rng.uniform(0.08, 0.32)
        height = rng.uniform(1.15, 2.35)
        width = rng.uniform(0.022, 0.04)
        side = Vector((-out.y, out.x, 0.0)) * (width / 2)
        green = rng.uniform(0.0, 1.0)
        b_col = [lerp(base_c[k], base_c[k] * 1.25, green) for k in range(3)]
        t_col = [lerp(tip_c[k], tip_c[k] * 0.8 + base_c[k] * 0.4, green) for k in range(3)]
        m_col = [lerp(b_col[k], t_col[k], 0.55) for k in range(3)]
        n = (out * 0.45 + Vector((0, 0, 0.9))).normalized()
        base = Vector((x, y, -0.5))
        mid = base + out * (lean * 0.35 * height) + Vector((0, 0, 0.58 * height + 0.5))
        tip = base + out * (lean * height) + Vector((0, 0, height + 0.5))
        b0, b1 = vert(base - side, b_col, n), vert(base + side, b_col, n)
        m0, m1 = vert(mid - side * 0.7, m_col, n), vert(mid + side * 0.7, m_col, n)
        tv = vert(tip, t_col, n)
        bm.faces.new((b0, b1, m1, m0))
        bm.faces.new((m0, m1, tv))
        if b % 5 == 0:
            # A plume: a narrow diamond hanging off the tip.
            p0 = tip + Vector((0, 0, -0.02))
            p1 = tip + out * 0.07 + Vector((0, 0, -0.18)) + side * 3.0
            p2 = tip + out * 0.12 + Vector((0, 0, -0.34))
            p3 = tip + out * 0.07 + Vector((0, 0, -0.18)) - side * 3.0
            vs = [vert(p, plume_c, n) for p in (p0, p1, p2, p3)]
            bm.faces.new((vs[0], vs[1], vs[2]))
            bm.faces.new((vs[0], vs[2], vs[3]))
    bmesh.ops.triangulate(bm, faces=bm.faces)
    order = [normals[v] for v in bm.verts]
    mesh = obj.data
    slots = [m for m in mesh.materials]
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.clear()
    for m in slots:
        mesh.materials.append(m)
    mesh.shade_smooth()
    mesh.normals_split_custom_set_from_vertices(order)
    mesh.update()
    log(f"reeds rebuilt: {len(mesh.polygons)} triangles")


def footprints_from(dressing_blend):
    """The dressing's structure sectors, as export_dressing computes them,
    read from the (possibly remodelled) dressing source."""
    import export_dressing
    objs = vkit.append_objects(dressing_blend, [DRESS_PREFIX + n for n in export_dressing.STRUCTURES])
    out = {}
    for obj in objs:
        name = obj.name[len(DRESS_PREFIX):]
        coords = [tuple(obj.matrix_world @ v.co) for v in obj.data.vertices]
        kind = export_dressing.STRUCTURES[name][0]
        out[name] = [0.0, export_dressing.ISLAND_RADIUS, 0.0, 360.0] if kind == "island" else export_dressing._sector(coords)
    for obj in objs:
        bpy.data.objects.remove(obj, do_unlink=True)
    return out


def step_edge(ctx):
    """Reed beds at the waterline and shrubs behind them, round the shore
    where nothing is built and no boat is launched."""
    import export_dressing
    terrain = bpy.data.objects[ENV_PREFIX + "terrain"]
    bvh = BVHTree.FromObject(terrain, bpy.context.evaluated_depsgraph_get())
    footprints = footprints_from(ctx.out / "rowing-dressing.blend")
    # Sectors kept open (degrees round the loop, atan2(x, z)): the campus
    # front and launch, the tower, the bridge's landings, the coaching
    # pontoon's approach.
    keep_open = [(8.0, 60.0), (138.0, 158.0), (258.0, 278.0)]
    reeds_mesh = bpy.data.meshes[ENV_PREFIX + "reeds"]
    shrub_mesh = bpy.data.meshes[ENV_PREFIX + "shrub"]
    rng = random.Random(20261213)

    def ground(x, y):
        hit = bvh.ray_cast(Vector((x, y, 500.0)), Vector((0.0, 0.0, -1.0)))
        return None if hit[0] is None else hit[0].z

    def shore(a):
        for k in range(160):
            r = 35.6 + k * 0.2
            z = ground(r * math.sin(a), -r * math.cos(a))
            if z is not None and z > -0.12:
                return r
        return None

    def clear(x, y, margin):
        qx, qz = x, -y
        return not any(export_dressing.inside_sector(fp, qx, qz, margin)
                       for name, fp in footprints.items() if name != "island")

    def is_open(adeg):
        return any(a0 <= adeg <= a1 for a0, a1 in keep_open)

    existing = [o for t in TIERS for o in bpy.data.collections[f"vegetation-{t}"].objects]
    taken = [(o.location.x, o.location.y) for o in existing]
    reeds, shrubs = [], []
    step = 1.6
    adeg = 0.0
    while adeg < 360.0:
        a = math.radians(adeg)
        bed = noise.noise(Vector((math.cos(a) * 2.6, math.sin(a) * 2.6, 4.2)))
        rs = shore(a)
        if rs is not None and not is_open(adeg):
            if bed > 0.05:
                for _ in range(1 if bed < 0.3 else 2):
                    r = rs + rng.uniform(-0.6, 0.7)
                    aa = a + rng.uniform(-0.012, 0.012)
                    x, y = r * math.sin(aa), -r * math.cos(aa)
                    z = ground(x, y)
                    if z is None or not -0.45 <= z <= 0.3 or r < 35.4 or not clear(x, y, 1.2):
                        continue
                    if any((x - tx) ** 2 + (y - ty) ** 2 < 0.8 ** 2 for tx, ty in taken):
                        continue
                    reeds.append((x, y, z, rng.uniform(0, 2 * math.pi), rng.uniform(0.8, 1.15)))
                    taken.append((x, y))
            if bed < -0.12 and rng.random() < 0.55:
                r = max(rs + rng.uniform(2.2, 5.0), 38.6)
                aa = a + rng.uniform(-0.02, 0.02)
                x, y = r * math.sin(aa), -r * math.cos(aa)
                z = ground(x, y)
                if z is not None and z > 0.05 and clear(x, y, 3.0) and \
                        not any((x - tx) ** 2 + (y - ty) ** 2 < 3.0 ** 2 for tx, ty in taken):
                    shrubs.append((x, y, z, rng.uniform(0, 2 * math.pi), rng.uniform(0.55, 0.85)))
                    taken.append((x, y))
        adeg += step
    # Each tier adds its share; the budgets cap the totals.
    quotas = {"reeds": (8, 14, 18, 20), "shrub": (6, 8, 12, 14)}
    added = {}
    for variant, mesh, rows in (("reeds", reeds_mesh, reeds), ("shrub", shrub_mesh, shrubs)):
        rng.shuffle(rows)
        k = 0
        added[variant] = []
        for tier, quota in enumerate(quotas[variant]):
            for _ in range(quota):
                if k >= len(rows):
                    break
                x, y, z, yaw, s = rows[k]
                k += 1
                obj = bpy.data.objects.new(f"{variant}.edge{k:03d}.{tier}", mesh)
                obj.location = (round(x, 4), round(y, 4), round(z, 4))
                obj.rotation_euler = (0.0, 0.0, round(yaw, 4))
                obj.scale = (round(s, 4),) * 3
                g = rng.uniform(0.9, 1.0)
                obj.color = (min(1.0, g * rng.uniform(0.97, 1.03)), g, g * rng.uniform(0.94, 1.0), 1.0)
                bpy.data.collections[f"vegetation-{TIERS[tier]}"].objects.link(obj)
                added[variant].append(tier)
    log(f"edge: {len(reeds)} reed and {len(shrubs)} shrub places found; added "
        + ", ".join(f"{v} per tier {[t.count(i) for i in range(4)]}" for v, t in added.items()))


def step_ground_ao(ctx):
    """The terrain darkened where structures and trees hide its sky."""
    import export_dressing
    terrain = bpy.data.objects[ENV_PREFIX + "terrain"]
    mesh = terrain.data
    structs = vkit.append_objects(ctx.out / "rowing-dressing.blend",
                                  [DRESS_PREFIX + n for n in export_dressing.STRUCTURES if n != "island"])
    s_bvh = vkit.bvh_of(structs)
    plants = [o for t in TIERS[:2] for o in bpy.data.collections[f"vegetation-{t}"].objects
              if not o.data.name.endswith("reeds")]
    p_bvh = vkit.bvh_of(plants)
    cols = colours(mesh)
    flip = -1.0 if sum(v.normal.z for v in mesh.vertices) < 0 else 1.0
    dirs = hemisphere(40)
    new = []
    touched = 0
    for i, v in enumerate(mesh.vertices):
        p = v.co
        r = math.hypot(p.x, p.y)
        c = cols[i]
        if not 33.0 <= r <= 180.0:
            new.append(c)
            continue
        a = occlusion(p, v.normal * flip, dirs, 12.0, occluders=[(s_bvh, 0.12), (p_bvh, 0.3)])
        f = lerp(1.0, a, 0.9)
        if f < 0.995:
            touched += 1
        new.append([c[0] * f, c[1] * f, c[2] * f, 1.0])
    set_colours(mesh, new)
    for obj in structs:
        bpy.data.objects.remove(obj, do_unlink=True)
    log(f"ground-ao: {touched} terrain vertices darkened")


def step_struct_ao(ctx):
    """Each structure's colours darkened by the sky it cannot see.

    A structure is boxes whose vertices are only their corners, so the sky
    is sampled a little way into each face that meets a corner (with that
    face's normal), not at the corner itself, and averaged over those
    faces: a corner tucked under a roof would otherwise darken a whole
    wall."""
    import export_dressing
    names = [n for n in export_dressing.STRUCTURES if n != "island"]
    objs = {n: bpy.data.objects[DRESS_PREFIX + n] for n in names}
    terrain = vkit.append_objects(ctx.src / "rowing-environment.blend", [ENV_PREFIX + "terrain"])
    t_bvh = vkit.bvh_of(terrain)
    s_bvh = vkit.bvh_of(list(objs.values()))
    dirs = hemisphere(40)
    for name, obj in objs.items():
        mesh = obj.data
        cols = colours(mesh)
        glass = {i for i, s in enumerate(obj.material_slots) if s.material and s.material.name == "glass"}
        faces_of = [[] for _ in mesh.vertices]
        for poly in mesh.polygons:
            for vi in poly.vertices:
                faces_of[vi].append(poly)
        water = export_dressing.STRUCTURES[name][0] in ("water", "span")
        planes = [(0.0, 0.55)] if water else []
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
    log(f"struct-ao: {len(objs)} structures baked (inset {AO_INSET} m, reach {AO_REACH} m, strength {AO_STRENGTH})")


AO_INSET, AO_REACH, AO_STRENGTH = 0.45, 4.0, 0.7


def step_remodel(ctx):
    import remodel
    remodel.run(ctx, log)


def step_infra(ctx):
    import infra
    infra.run(ctx, log)


DRESSING_STEPS = {"remodel": step_remodel, "infra": step_infra, "struct-ao": step_struct_ao}
ENVIRONMENT_STEPS = {"veg": step_veg, "conifer": step_conifer, "reeds": step_reeds,
                     "edge": step_edge, "ground-ao": step_ground_ao}
ORDER = ["remodel", "infra", "struct-ao", "conifer", "veg", "reeds", "edge", "ground-ao"]


class Context:
    pass


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    parser = argparse.ArgumentParser()
    parser.add_argument("--src", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--steps", default="")
    args = parser.parse_args(argv)
    ctx = Context()
    ctx.src, ctx.out = args.src.resolve(), args.out.resolve()
    ctx.steps = [s for s in args.steps.split(",") if s]
    unknown = [s for s in ctx.steps if s not in ORDER]
    if unknown:
        raise SystemExit(f"unknown steps {unknown}")
    if ctx.out == ctx.src or ROOT / "assets" in ctx.out.parents:
        raise SystemExit("refusing to write into the committed assets")
    ctx.out.mkdir(parents=True, exist_ok=True)
    (ctx.out / "instances").mkdir(exist_ok=True)
    for f in (ctx.src / "instances").glob("*.xml"):
        shutil.copy2(f, ctx.out / "instances" / f.name)
    for name in ("rowing-dressing.glb", "rowing-environment.glb", "impostor-tree-broadleaf-a.png",
                 "impostor-tree-broadleaf-b.png", "impostor-tree-conifer.png"):
        shutil.copy2(ctx.src / name, ctx.out / name)
    t0 = time.time()
    bpy.ops.wm.open_mainfile(filepath=str(ctx.src / "rowing-dressing.blend"))
    for step in ORDER:
        if step in ctx.steps and step in DRESSING_STEPS:
            DRESSING_STEPS[step](ctx)
    bpy.ops.wm.save_as_mainfile(filepath=str(ctx.out / "rowing-dressing.blend"), compress=False)
    bpy.ops.wm.open_mainfile(filepath=str(ctx.src / "rowing-environment.blend"))
    for step in ORDER:
        if step in ctx.steps and step in ENVIRONMENT_STEPS:
            ENVIRONMENT_STEPS[step](ctx)
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.wm.save_as_mainfile(filepath=str(ctx.out / "rowing-environment.blend"), compress=False)
    log(f"done in {time.time() - t0:.1f} s: steps {ctx.steps}")
    (ctx.out / "upgrade.log").write_text("\n".join(LOG) + "\n", encoding="utf-8")


main()
