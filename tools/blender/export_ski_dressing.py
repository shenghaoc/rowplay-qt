# SPDX-License-Identifier: GPL-3.0-or-later
"""Exports and examines the SkiErg structures and furniture.

The source is `assets/replay/authored/ski-dressing.blend` (ADR 0016). It
follows the contract of the rowing dressing (`export_dressing.py`): one mesh
for each structure and each furniture variant, modelled where it stands, with
vertex colours and one material slot for each material class. This script
models nothing. `validate` compares the source with its contract, with the
SkiErg course (`piste::environment_contract`, and the inner edge `innerR` of
the venue contracts, which `piste.rs` examines) and with the ground of the
SkiErg environment: the snow plain and the terrain and the snowdrifts of
the exported `ski-environment.glb`, which Qt draws. Then the script writes
two runtime outputs:

- `ski-dressing.glb`: the structures (the timing arch, the timing lodge, the
  wax hut, the rescue shelter and the spectator terrace) and the floodlight
  variant, with the `extras` of the rowing dressing.
- `instances/ski-dressing-<variant>.xml`: one Qt instance table for each
  furniture variant, sorted by tier, thus each tier is a prefix of it.
"""

import hashlib
import json
import math
from pathlib import Path

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import export_dressing
from export_dressing import (ContractError, _check_mesh, _sector, _slot_signatures, course_face_below, export,
                             instance_entry, match_classes, primitive_signatures, span_reach, write_extras,
                             write_tables)
from export_ski_environment import glb_triangles

PREFIX = "dressing:ski:"
TIERS = export_dressing.TIERS

# The structures, their kind and their shadow roles at High and Ultra.
STRUCTURES = {
    "timing-arch": ("span", True, True),
    "timing-lodge": ("land", True, True),
    "wax-hut": ("land", True, True),
    "rescue-shelter": ("land", True, True),
    "spectator-terrace": ("land", True, True),
}
VARIANTS = ("floodlight",)

# Budgets (docs/assets.md). Every tier draws the structures.
BUDGET = {
    "structure": 600,
    "structures": 2_000,
    "variant": 120,
    "instances": {"low": 0, "medium": 4, "high": 6, "ultra": 8},
    "drawn": {"low": 0, "medium": 500, "high": 750, "ultra": 1_000},
}
# Nothing stands in the course or at its edges below this height, in metres:
# the beam of the arch clears the skier and the poles.
CLEARANCE = 4.0
# The margin about the course, in metres.
COURSE_MARGIN = 0.3
# The snow plain of the scene (ReplayScene.qml), below the venue's apron.
PLAIN = -0.02
GROUND_BELOW, GROUND_ABOVE = -0.5, 0.45


def _ground_trees(environment):
    """Returns the ground of each tier: a BVH of the terrain triangles and a
    BVH of the drift triangles that `environment` (`ski-environment.glb`)
    holds, in Blender axes.

    Qt draws the triangles of the GLB. The glTF export divides each quad of
    the source along one diagonal, and a BVH of the quads of the source can
    divide a quad that is not flat along the other, and give another height
    (`export_ski_environment.exported_grounds`)."""
    if not environment.is_file():
        raise ContractError(f"{environment} is not there; export the environment first "
                            "(cargo xtask blender ski-environment)")
    grounds = []
    for tier in TIERS:
        parts = []
        for part in ("terrain", "drifts"):
            points = [p for triangle in glb_triangles(environment, f"environment:ski:{part}-{tier}")
                      for p in triangle]
            parts.append(BVHTree.FromPolygons(points, [(i, i + 1, i + 2) for i in range(0, len(points), 3)]))
        grounds.append(parts)
    return grounds


def _ground(grounds, x, y):
    """Returns the lowest and the highest ground at a point over the tiers.
    The ground of a tier is the highest of the snow plain, its terrain and its
    drifts, thus a tier whose terrain is under the plain, or that has no
    drift at the point, has the plain there."""
    heights = []
    for parts in grounds:
        height = PLAIN
        for tree in parts:
            hit = tree.ray_cast(Vector((x, y, 500.0)), Vector((0.0, 0.0, -1.0)))
            if hit[0] is not None:
                height = max(height, hit[0].z)
        heights.append(height)
    return min(heights), max(heights)


def _meets_ground(grounds, x, y, z):
    low, high = _ground(grounds, x, y)
    return high + GROUND_BELOW <= z <= low + GROUND_ABOVE


def _in_course(radius, inner, outer, extent=0.0):
    return radius + extent >= inner - COURSE_MARGIN and radius - extent <= outer + COURSE_MARGIN


def validate(assets, course, environment):
    bpy.context.view_layer.update()
    problems = []
    root = bpy.data.collections.get("rowplay-ski-dressing")
    if root is None:
        raise ContractError("no collection 'rowplay-ski-dressing'")
    names = {c.name for c in root.children}
    expected = {"structures", "furniture-variants", *(f"furniture-{t}" for t in TIERS)}
    if names != expected:
        raise ContractError(f"rowplay-ski-dressing holds {sorted(names)}, expected {sorted(expected)}")
    structures = {o.name: o for o in bpy.data.collections["structures"].objects}
    if set(structures) != {PREFIX + s for s in STRUCTURES}:
        problems.append(f"structures holds {sorted(structures)}, expected {sorted(PREFIX + s for s in STRUCTURES)}")
    variants = {o.name: o for o in bpy.data.collections["furniture-variants"].objects}
    if set(variants) != {PREFIX + v for v in VARIANTS}:
        problems.append(f"furniture-variants holds {sorted(variants)}")
    for obj in [*structures.values(), *variants.values()]:
        _check_mesh(obj, problems)
    if problems:
        raise ContractError("; ".join(problems))

    triangles = {}
    signatures = {}
    for name, obj in [*structures.items(), *variants.items()]:
        obj.data.calc_loop_triangles()
        triangles[name] = len(obj.data.loop_triangles)
        signatures[name] = _slot_signatures(obj)
        limit = BUDGET["structure"] if name in structures else BUDGET["variant"]
        if triangles[name] > limit:
            problems.append(f"{name}: {triangles[name]} triangles over its budget of {limit}")
    total = sum(triangles[n] for n in structures)
    if total > BUDGET["structures"]:
        problems.append(f"the structures draw {total} triangles, over {BUDGET['structures']}")

    venue = json.loads((assets / "venues/rowplay-venue-skierg-ultra.json").read_text(encoding="utf-8"))
    inner, outer = venue["innerR"], course["snowEdge"]
    grounds = _ground_trees(environment)
    footprints = {}
    for name, obj in structures.items():
        kind = STRUCTURES[name[len(PREFIX):]][0]
        coords = [tuple(v.co) for v in obj.data.vertices]
        # No face is in the course below the clearance. A span crosses it above.
        face = course_face_below(obj.data, inner, outer, CLEARANCE, COURSE_MARGIN)
        if face is not None:
            problems.append(f"{name} has a face in the course below {CLEARANCE} m, at r {face[0]:.2f}-{face[1]:.2f} m, "
                            f"{face[2]:.2f} m up")
        if kind == "span":
            (near, far), reaches = span_reach(obj.data, inner, outer, COURSE_MARGIN)
            if not reaches:
                problems.append(f"{name} is a span that does not reach beyond both edges of the course "
                                f"(r {inner - COURSE_MARGIN:.2f} and {outer + COURSE_MARGIN:.2f} m, with the "
                                f"margins): its longest part is at r {near:.2f}-{far:.2f} m")
        # Each base vertex stands on the ground of every tier.
        lowest = min(z for _, _, z in coords)
        for x, y, z in coords:
            if z <= lowest + 0.35 and not _meets_ground(grounds, x, y, z):
                problems.append(f"{name}: its base at {z:.2f} m does not meet the ground at ({x:.1f}, {y:.1f})")
                break
        footprints[name[len(PREFIX):]] = _sector(coords)
    for name, obj in variants.items():
        extent = max(math.hypot(v.co.x, v.co.y) for v in obj.data.vertices)
        if extent > 4.5 or min(v.co.z for v in obj.data.vertices) < -0.5:
            problems.append(f"{name}: a variant is modelled at the origin, within 4.5 m, above -0.5 m")

    seen = {}
    instances = []
    for tier, tier_name in enumerate(TIERS):
        for obj in bpy.data.collections[f"furniture-{tier_name}"].objects:
            if obj.name in seen:
                problems.append(f"{obj.name} is in two tiers")
                continue
            seen[obj.name] = tier
            variant = obj.data.name[len(PREFIX):] if obj.type == "MESH" else None
            if variant not in VARIANTS:
                problems.append(f"{obj.name} is not a linked duplicate of a variant")
                continue
            entry = instance_entry(obj, variant, tier, problems)
            bx, by, bz = obj.location
            extent = max(math.hypot(v.co.x, v.co.y) for v in obj.data.vertices) * obj.scale.x
            if _in_course(math.hypot(bx, by), inner, outer, extent):
                problems.append(f"{obj.name} reaches into the course (r {math.hypot(bx, by):.2f} m)")
            if not _meets_ground(grounds, bx, by, bz):
                problems.append(f"{obj.name} at {bz:.2f} m does not meet the ground")
            for name, structure in structures.items():
                if _near(structure, bx, by, extent + 0.5):
                    problems.append(f"{obj.name} stands in {name}")
            instances.append(entry)
    instanced = {o.name for o in bpy.data.objects if o.type == "MESH" and o.data.name.startswith(PREFIX)
                 and o.data.name[len(PREFIX):] in VARIANTS and o.name not in variants}
    stray = sorted(instanced - set(seen))
    if stray:
        problems.append(f"instances outside every tier: {stray[:5]}")
    instances.sort(key=lambda e: (e["variant"], e["tier"], e["name"]))
    counts = {v: [sum(1 for e in instances if e["variant"] == v and e["tier"] <= t)
                  for t in range(len(TIERS))] for v in VARIANTS}
    shown = {t: sum(c[i] for c in counts.values()) for i, t in enumerate(TIERS)}
    drawn = {t: sum(counts[v][i] * triangles[PREFIX + v] for v in VARIANTS) for i, t in enumerate(TIERS)}
    for t in TIERS:
        if shown[t] > BUDGET["instances"][t]:
            problems.append(f"{t}: {shown[t]} instances over {BUDGET['instances'][t]}")
        if drawn[t] > BUDGET["drawn"][t]:
            problems.append(f"{t}: {drawn[t]} furniture triangles drawn over {BUDGET['drawn'][t]}")
    if problems:
        raise ContractError("ski dressing: " + "; ".join(sorted(set(problems))))
    return {"structures": structures, "variants": variants, "instances": instances, "counts": counts,
            "shown": shown, "drawn": drawn, "triangles": triangles, "signatures": signatures,
            "footprints": footprints}


def _near(obj, x, y, margin):
    """Returns true if the point is within `margin` of the plan bounds of a mesh."""
    xs = [v.co.x for v in obj.data.vertices]
    ys = [v.co.y for v in obj.data.vertices]
    return min(xs) - margin <= x <= max(xs) + margin and min(ys) - margin <= y <= max(ys) + margin


def build(source, output, course):
    """Opens the source, examines it against `course`, and writes the GLB and
    the instance tables. Returns the `skiDressing` section of the manifest."""
    assets = Path(source).resolve().parents[1]
    bpy.ops.wm.open_mainfile(filepath=str(source))
    plan = validate(assets, course, Path(output) / "ski-environment.glb")
    glb = output / "ski-dressing.glb"
    export(glb, plan)
    primitives = primitive_signatures(glb)
    classes = {}
    for name, slots in plan["signatures"].items():
        if name not in primitives:
            raise ContractError(f"the GLB lost {name}")
        classes[name] = match_classes(slots, primitives[name])
    write_extras(glb, plan, classes, prefix=PREFIX, structures=STRUCTURES, variants=VARIANTS)
    write_tables(output, plan["instances"], variants=VARIANTS, stem="ski-dressing")
    return {
        "source": Path(source).name,
        "sourceSha256": hashlib.sha256(Path(source).read_bytes()).hexdigest(),
        "blender": bpy.app.version_string,
        "triangles": {k[len(PREFIX):]: v for k, v in plan["triangles"].items()},
        "instances": plan["counts"],
        "shown": plan["shown"],
        "drawnTriangles": plan["drawn"],
        "budget": BUDGET,
        "course": {"innerR": json.loads((assets / "venues/rowplay-venue-skierg-ultra.json")
                                        .read_text(encoding="utf-8"))["innerR"],
                   "snowEdge": course["snowEdge"]},
    }
