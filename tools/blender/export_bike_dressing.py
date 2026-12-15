# SPDX-License-Identifier: GPL-3.0-or-later
"""Exports and examines the BikeErg structures.

The source is `assets/replay/authored/bike-dressing.blend` (ADR 0016). It
follows the contract of the rowing dressing (`export_dressing.py`): one mesh
for each structure, modelled where it stands, with vertex colours and one
material slot for each material class. It has no furniture variant. This
script models nothing. `validate` compares the source with its contract, with
the track (the `innerR` and `outerR` of the venue contracts, which
`velodrome.rs` examines; a face test and the reach of each span), with the arena floor and with the roof shell of the
venue. Then the script writes `bike-dressing.glb`: the two stands, the finish
gantry, the scoreboard and the roof trusses, with the `extras` of the rowing
dressing.
"""

import hashlib
import json
from pathlib import Path

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from export_dressing import (ContractError, _check_mesh, _sector, _slot_signatures, course_face_below, export,
                             match_classes, primitive_signatures, span_reach, write_extras)

PREFIX = "dressing:bike:"
TIERS = ("low", "medium", "high", "ultra")

# The structures, their kind and their shadow roles at High and Ultra. A
# roof structure hangs under the roof shell of the venue.
STRUCTURES = {
    "stands-east": ("land", True, True),
    "stands-west": ("land", True, True),
    "finish-gantry": ("span", True, True),
    "scoreboard": ("land", True, True),
    "roof-trusses": ("roof", False, False),
}
VARIANTS = ()

# Budgets (docs/assets.md). Every tier draws the structures.
BUDGET = {"structure": 800, "structures": 2_000}
# Nothing stands on the track or at its edges below this height, in metres:
# the gantry clears the riders.
CLEARANCE = 3.5
COURSE_MARGIN = 0.3
# The arena floor of the venue, and the roof shell over it (13.7 m in each
# venue tier). A roof structure ends within ROOF_GAP below the shell and
# stays above ROOF_LOW.
FLOOR = 0.0
ROOF = 13.7
ROOF_GAP = 0.6
ROOF_LOW = 8.0
GROUND_BELOW, GROUND_ABOVE = -0.5, 0.45
# The stands are the ground of the structures on them.
STANDS = ("stands-east", "stands-west")


def _tree(obj):
    mesh = obj.data
    return BVHTree.FromPolygons([tuple(v.co) for v in mesh.vertices], [tuple(p.vertices) for p in mesh.polygons])


def _ground(trees, x, y):
    """Returns the floor or the highest stand under a point."""
    ground = FLOOR
    for tree in trees:
        hit = tree.ray_cast(Vector((x, y, 50.0)), Vector((0.0, 0.0, -1.0)))
        if hit[0] is not None:
            ground = max(ground, hit[0].z)
    return ground


def validate(assets):
    bpy.context.view_layer.update()
    problems = []
    root = bpy.data.collections.get("rowplay-bike-dressing")
    if root is None:
        raise ContractError("no collection 'rowplay-bike-dressing'")
    names = {c.name for c in root.children}
    expected = {"structures", "furniture-variants", *(f"furniture-{t}" for t in TIERS)}
    if names != expected:
        raise ContractError(f"rowplay-bike-dressing holds {sorted(names)}, expected {sorted(expected)}")
    structures = {o.name: o for o in bpy.data.collections["structures"].objects}
    if set(structures) != {PREFIX + s for s in STRUCTURES}:
        problems.append(f"structures holds {sorted(structures)}, expected {sorted(PREFIX + s for s in STRUCTURES)}")
    for name in ("furniture-variants", *(f"furniture-{t}" for t in TIERS)):
        if bpy.data.collections[name].objects:
            problems.append(f"{name} is not empty; the BikeErg dressing has no furniture")
    for obj in structures.values():
        _check_mesh(obj, problems)
    if problems:
        raise ContractError("; ".join(problems))

    triangles = {}
    signatures = {}
    for name, obj in structures.items():
        obj.data.calc_loop_triangles()
        triangles[name] = len(obj.data.loop_triangles)
        signatures[name] = _slot_signatures(obj)
        if triangles[name] > BUDGET["structure"]:
            problems.append(f"{name}: {triangles[name]} triangles over its budget of {BUDGET['structure']}")
    total = sum(triangles.values())
    if total > BUDGET["structures"]:
        problems.append(f"the structures draw {total} triangles, over {BUDGET['structures']}")

    venue = json.loads((assets / "venues/rowplay-venue-bike-ultra.json").read_text(encoding="utf-8"))
    inner, outer = venue["innerR"], venue["outerR"]
    stands = {PREFIX + s: _tree(structures[PREFIX + s]) for s in STANDS}
    footprints = {}
    for name, obj in structures.items():
        kind = STRUCTURES[name[len(PREFIX):]][0]
        coords = [tuple(v.co) for v in obj.data.vertices]
        low = course_face_below(obj.data, inner, outer, CLEARANCE, COURSE_MARGIN)
        if low is not None:
            near, far, height = low
            problems.append(f"{name} has a face on the track below {CLEARANCE} m, at r {near:.2f}-{far:.2f} m, "
                            f"{height:.2f} m up")
        if kind in ("span", "roof"):
            (near, far), spans = span_reach(obj.data, inner, outer, COURSE_MARGIN)
            if not spans:
                problems.append(f"{name} is a {kind} that does not reach beyond both edges of the track "
                                f"(r {inner - COURSE_MARGIN:.2f} and {outer + COURSE_MARGIN:.2f} m, with the "
                                f"margins): its longest part is at r {near:.2f}-{far:.2f} m")
        lowest = min(z for _, _, z in coords)
        highest = max(z for _, _, z in coords)
        if kind == "roof":
            if lowest < ROOF_LOW or not ROOF - ROOF_GAP <= highest <= ROOF:
                problems.append(f"{name} spans {lowest:.2f}-{highest:.2f} m; a roof structure stays above "
                                f"{ROOF_LOW} m and ends within {ROOF_GAP} m below the roof shell ({ROOF} m)")
        else:
            # Each base vertex stands on the floor or on a stand.
            trees = [tree for other, tree in stands.items() if other != name]
            for x, y, z in coords:
                if z > lowest + 0.35:
                    continue
                ground = _ground(trees, x, y)
                if not ground + GROUND_BELOW <= z <= ground + GROUND_ABOVE:
                    problems.append(f"{name}: its base at {z:.2f} m does not meet the ground at {ground:.2f} m "
                                    f"({x:.1f}, {y:.1f})")
                    break
        footprints[name[len(PREFIX):]] = _sector(coords)
    if problems:
        raise ContractError("bike dressing: " + "; ".join(sorted(set(problems))))
    return {"structures": structures, "variants": {}, "triangles": triangles, "signatures": signatures,
            "footprints": footprints, "track": [inner, outer]}


def build(source, output):
    """Opens the source, examines it and writes the GLB. Returns the
    `bikeDressing` section of the manifest."""
    assets = Path(source).resolve().parents[1]
    bpy.ops.wm.open_mainfile(filepath=str(source))
    plan = validate(assets)
    glb = output / "bike-dressing.glb"
    export(glb, plan)
    primitives = primitive_signatures(glb)
    classes = {}
    for name, slots in plan["signatures"].items():
        if name not in primitives:
            raise ContractError(f"the GLB lost {name}")
        classes[name] = match_classes(slots, primitives[name])
    write_extras(glb, plan, classes, prefix=PREFIX, structures=STRUCTURES, variants=VARIANTS)
    return {
        "source": Path(source).name,
        "sourceSha256": hashlib.sha256(Path(source).read_bytes()).hexdigest(),
        "blender": bpy.app.version_string,
        "triangles": {k[len(PREFIX):]: v for k, v in plan["triangles"].items()},
        "budget": BUDGET,
        "track": {"innerR": plan["track"][0], "outerR": plan["track"][1]},
    }
