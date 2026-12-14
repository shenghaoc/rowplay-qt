# SPDX-License-Identifier: GPL-3.0-or-later
"""Exports the BikeErg track bicycle from `bike.blend`.

The `.blend` file is the source of the asset (ADR 0016). A person or an
agent modelled it in a Blender session. `bike.md` gives the steps and the
sources of the dimensions. This script models nothing. It examines the
file, exports the collection `rowplay-bike` and examines the exported
bytes.

The file frame is the frame of the bicycle: the origin is on the ground
below the rider, +y is up and +z is to the front. The moving parts are
nodes: the two wheels at their axles, the crankset at the bottom bracket
and the two pedals at their axles. The `marker:` nodes have no mesh. The
pose of the athlete and the motion of the parts use their positions
(`replay::bike`).
"""

import bpy

from canonical import bound_attributes, canonicalize_pack
from shell import read_pack

ROOT = "rowplay-bike"
MOVING = ("bike:frame", "bike:wheel-front", "bike:wheel-rear", "bike:crankset",
          "bike:pedal-left", "bike:pedal-right")
MARKERS = ("marker:bottom-bracket", "marker:axle-front", "marker:axle-rear",
           "marker:grip-left", "marker:grip-right", "marker:thumb-left", "marker:thumb-right",
           "marker:pedal-left",
           "marker:pedal-right", "marker:saddle")
TRIANGLE_BUDGET = 16_000   # bike::BIKE_TRIANGLE_BUDGET


def build(source):
    """Opens the source file. Returns the triangles for each mesh of the
    collection `rowplay-bike`."""
    bpy.ops.wm.open_mainfile(filepath=str(source))
    counts = {}
    for obj in bpy.data.collections[ROOT].all_objects:
        if obj.type == "MESH":
            obj.data.calc_loop_triangles()
            counts[obj.name] = len(obj.data.loop_triangles)
    return counts


def export(path):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in bpy.data.collections[ROOT].all_objects:
        obj.hide_set(False)
        obj.select_set(True)
    result = bpy.ops.export_scene.gltf(
        filepath=str(path), export_format="GLB", export_yup=True, export_apply=False,
        use_selection=True,
        export_animations=False, export_cameras=False, export_lights=False, export_extras=False,
        export_materials="EXPORT", export_texcoords=False, export_normals=True, export_tangents=False,
        export_vertex_color="NONE", export_attributes=False,
        export_draco_mesh_compression_enable=False, export_meshopt_compression_enable=False,
        export_use_gltfpack=False)
    if "FINISHED" not in result:
        raise RuntimeError(f"glTF export failed: {result}")
    canonicalize_pack(path)
    bound_attributes(path)


def validate(path):
    """Examines the node contract on the exported file. `bike::validate_bike`
    examines the dimensions at the build."""
    doc, _ = read_pack(path)
    nodes = {node.get("name"): node for node in doc["nodes"]}
    problems = [f"missing {name}" for name in MOVING + MARKERS if name not in nodes]
    for name in MARKERS:
        node = nodes.get(name, {})
        if "mesh" in node or "children" in node:
            problems.append(f"{name} must be an empty node")
        if "rotation" in node or "scale" in node:
            problems.append(f"{name} must have a translation only")
    for name in MOVING:
        node = nodes.get(name, {})
        if "mesh" in node or "rotation" in node or "scale" in node:
            problems.append(f"{name} must be an empty node with a translation only")
        for child in node.get("children", []):
            part = doc["nodes"][child]
            if not part.get("name", "").startswith(name + ":") or "mesh" not in part:
                problems.append(f"{part.get('name')} is not a part of {name}")
            if any(key in part for key in ("translation", "rotation", "scale", "matrix")):
                problems.append(f"{part.get('name')} must bake its placement")
    if problems:
        raise ValueError("bike: " + "; ".join(problems))
