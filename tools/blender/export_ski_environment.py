# SPDX-License-Identifier: GPL-3.0-or-later
"""Exports and examines the SkiErg environment.

The source is `assets/replay/authored/ski-environment.blend` (ADR 0016).
This script models nothing. `validate` compares the source with its contract.
Then the script writes `ski-environment.glb`: the terrain (the foothills and
the range beyond the trees) and the snowdrifts at the course, one mesh of
each for each quality tier, with vertex colours and no materials
(`SkiEnvironment.qml` declares the material).

The collection `rowplay-ski-environment` holds one collection `ski-<tier>`
for each tier, with the meshes `environment:ski:terrain-<tier>` and
`environment:ski:drifts-<tier>`. The rules of a mesh and the axes of the
export are those of `export_environment.py`.

The course comes from `rowplay_viewmodel::replay::piste`
(`environment_contract`). `cargo xtask blender` gives it to `build_all.py`
as `--ski-course`, thus this script has no copy of the course dimensions.
"""

import hashlib
import math
from pathlib import Path

import bpy

from export_environment import (TIERS, ContractError, _above_within, _check_ground, _check_mesh, _triangles,
                                export)

PARTS = ("terrain", "drifts")
PREFIX = "environment:ski:"

# The triangles of each part at each tier (docs/assets.md).
BUDGET = {
    "terrain": {"low": 1_200, "medium": 3_200, "high": 7_000, "ultra": 12_000},
    "drifts": {"low": 500, "medium": 1_200, "high": 2_400, "ultra": 4_000},
}
# The drifts lie in this band outside the snow edge of the course, in metres.
DRIFT_BAND = 6.0
# No drift or land is above the snow nearer than this to a gate, in metres.
GATE_CLEARANCE = 0.5
# The open edges of a mesh are at or below this height, in metres. The apron
# of the venue is at 0, and the snow plain of the scene is at -0.02
# (ReplayScene.qml). Thus the scene shows no edge.
EDGE_MAX = -0.03


def _open_edge_vertices(mesh):
    """Returns the vertices of the edges that have one face."""
    faces = {}
    for polygon in mesh.polygons:
        for key in polygon.edge_keys:
            faces[key] = faces.get(key, 0) + 1
    return {index for key, count in faces.items() if count == 1 for index in key}


def _gate_centres(course, tier):
    """Returns the centre of each gate of a tier as (x, y) in Blender axes."""
    radius = course["gateRadius"]
    return [(radius * math.sin(math.radians(angle)), -radius * math.cos(math.radians(angle)))
            for angle in course["gates"][tier]]


def validate(course):
    """Examines the open file against its contract and the course. Returns
    the meshes and their triangle counts."""
    bpy.context.view_layer.update()
    root = bpy.data.collections.get("rowplay-ski-environment")
    if root is None:
        raise ContractError("no collection 'rowplay-ski-environment'")
    names = {c.name for c in root.children}
    expected = {f"ski-{tier}" for tier in TIERS}
    if names != expected:
        raise ContractError(f"rowplay-ski-environment holds {sorted(names)}, expected {sorted(expected)}")

    problems = []
    meshes = {}
    for tier in TIERS:
        found = {o.name: o for o in bpy.data.collections[f"ski-{tier}"].objects}
        wanted = [f"{PREFIX}{part}-{tier}" for part in PARTS]
        if sorted(found) != sorted(wanted):
            problems.append(f"ski-{tier} holds {sorted(found)}, expected {sorted(wanted)}")
            continue
        for name in wanted:
            _check_mesh(found[name], problems)
            # The terrain and the drifts are ground surfaces.
            _check_ground(found[name], problems)
            meshes[name] = found[name]
    if problems:
        raise ContractError("; ".join(problems))

    snow_edge, snow_lift = course["snowEdge"], course["snowLift"]
    # The horizontal reach of a gate from its centre, with the clearance.
    gate_reach = math.hypot(course["gateSize"][0], course["gateSize"][2]) / 2.0 + GATE_CLEARANCE
    triangles = {}
    for tier in TIERS:
        gates = _gate_centres(course, tier)
        for part in PARTS:
            name = f"{PREFIX}{part}-{tier}"
            mesh = meshes[name].data
            triangles[name] = _triangles(meshes[name])
            if triangles[name] > BUDGET[part][tier]:
                problems.append(f"{name}: {triangles[name]} triangles over its budget of {BUDGET[part][tier]}")
            high = [index for index in _open_edge_vertices(mesh) if mesh.vertices[index].co.z > EDGE_MAX]
            if high:
                problems.append(f"{name}: {len(high)} open-edge vertices are above {EDGE_MAX} m")
            # The course and its gates: no surface comes through the snow of
            # the course, and none stands at a gate.
            on_course = at_gate = 0
            for tri in mesh.loop_triangles:
                points = [tuple(mesh.vertices[i].co) for i in tri.vertices]
                on_course += _above_within(points, snow_lift, snow_edge)
                at_gate += any(_above_within(points, snow_lift, gate_reach, gate) for gate in gates)
            if on_course:
                problems.append(f"{name} is at or above the snow ({snow_lift} m) inside the snow edge "
                                f"({snow_edge} m) in {on_course} triangles")
            if at_gate:
                problems.append(f"{name} is above the snow nearer than {GATE_CLEARANCE} m to a gate "
                                f"in {at_gate} triangles")
            if part == "drifts":
                radii = [math.hypot(v.co.x, v.co.y) for v in mesh.vertices]
                if min(radii) < snow_edge or max(radii) > snow_edge + DRIFT_BAND:
                    problems.append(f"{name} spans {min(radii):.2f}-{max(radii):.2f} m, outside the band of "
                                    f"{DRIFT_BAND} m at the snow edge ({snow_edge} m)")
    if problems:
        raise ContractError("ski environment: " + "; ".join(problems))
    return {"meshes": meshes, "triangles": triangles}


def build(source, output, course):
    """Opens the source, examines it against `course` and writes the GLB.

    Returns the `skiEnvironment` section of the manifest."""
    bpy.ops.wm.open_mainfile(filepath=str(source))
    plan = validate(course)
    export(output / "ski-environment.glb", plan["meshes"].values())
    return {
        "source": Path(source).name,
        "sourceSha256": hashlib.sha256(Path(source).read_bytes()).hexdigest(),
        "blender": bpy.app.version_string,
        "triangles": {name[len(PREFIX):]: count for name, count in plan["triangles"].items()},
        "budget": BUDGET,
        "course": course,
    }
