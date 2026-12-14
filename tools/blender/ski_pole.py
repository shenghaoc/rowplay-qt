# SPDX-License-Identifier: GPL-3.0-or-later
"""Exports the SkiErg pole and ski from `ski-equipment.blend`.

The `.blend` file is the source of the asset (ADR 0016). A person or an
agent modelled it in a Blender session. `ski-equipment.md` gives the steps
and the sources of the dimensions. This script models nothing. It examines
the file, exports the collection `export` and examines the exported bytes.

The pole has three leaves. The shaft and the grip are in the pole frame:
the origin is at the centre of the hand, and +z is down the shaft. The strap
is a part of the grip. The basket is in the pole placement frame: the same
origin, and -y is down the shaft. The ski is the template
`equipment:ski:ski-assembly`: its origin is on the snow below the toe bar of
the binding, and +z is to the tip.

A number with the name of a Rust constant must match that constant.
"""

import math
import struct

import bpy

from canonical import bound_attributes, canonicalize_pack
from shell import read_pack

# ---- Contract (rowplay-core replay::ski_equipment) --------------------------

ATHLETE_STATURE = 1.875_996_112_823       # ski_equipment::ATHLETE_STATURE
POLE_STATURE_SHARE = 0.85                 # ski_equipment::POLE_STATURE_SHARE
POLE_STRAP_ABOVE_GRIP_CENTRE = 0.029_985_974  # ski_equipment::POLE_STRAP_ABOVE_GRIP_CENTRE
POLE_FIS_LENGTH = POLE_STATURE_SHARE * ATHLETE_STATURE
POLE_LENGTH = POLE_FIS_LENGTH - POLE_STRAP_ABOVE_GRIP_CENTRE  # the tip to the centre of the hand
POLE_BASKET_RISE = 0.026                  # ski_equipment::POLE_BASKET_RISE
SKI_LENGTH = 2.07                         # ski_equipment::SKI_LENGTH
SKI_WIDTH = (0.041, 0.044)                # ski_equipment::SKI_WIDTH: the minimum and the maximum

EXPORT = "export"
LEAVES = (
    ("equipment:ski:pole-shaft", "equipment-light"),
    ("equipment:ski:pole-grip", "equipment-grip"),
    ("equipment:ski:pole-basket", "equipment-painted"),
)
SKI = "equipment:ski:ski-assembly"
SKI_PARTS = (
    ("base", "equipment-dark"),
    ("top-deck", "equipment-painted"),
    ("binding-plate", "equipment-dark"),
    ("binding-toe", "equipment-metal"),
    ("binding-heel", "equipment-trim"),
)
TRIANGLE_BUDGET = 2_000   # the three leaves of one pole and one ski (the scene draws four of each)


def build(source):
    """Opens the source file. Returns the triangles for each mesh of the
    collection `export`."""
    bpy.ops.wm.open_mainfile(filepath=str(source))
    counts = {}
    for obj in bpy.data.collections[EXPORT].all_objects:
        if obj.type == "MESH":
            obj.data.calc_loop_triangles()
            counts[obj.name] = len(obj.data.loop_triangles)
    return counts


def export(path):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in bpy.data.collections[EXPORT].all_objects:
        obj.hide_set(False)
        obj.select_set(True)
    result = bpy.ops.export_scene.gltf(
        filepath=str(path), export_format="GLB", export_yup=True, export_apply=False,
        use_selection=True,
        export_animations=False, export_cameras=False, export_lights=False, export_extras=True,
        export_materials="EXPORT", export_texcoords=False, export_normals=True, export_tangents=False,
        # The top deck has the colours of its graphic (`Col`). The other
        # parts have none.
        export_vertex_color="NAME", export_vertex_color_name="Col", export_all_vertex_colors=False,
        export_attributes=False,
        export_draco_mesh_compression_enable=False, export_meshopt_compression_enable=False,
        export_use_gltfpack=False)
    if "FINISHED" not in result:
        raise RuntimeError(f"glTF export failed: {result}")
    canonicalize_pack(path)
    bound_attributes(path)


# ---- Validation (reads the exported bytes, not the Blender scene) --------------

def _points(doc, binary, node):
    out = []
    for primitive in doc["meshes"][node["mesh"]]["primitives"]:
        acc = doc["accessors"][primitive["attributes"]["POSITION"]]
        view = doc["bufferViews"][acc["bufferView"]]
        start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
        values = struct.unpack_from(f"<{acc['count'] * 3}f", binary, start)
        out += [values[i:i + 3] for i in range(0, len(values), 3)]
    return out


def validate(path):
    """Examines the contract of the solver on the exported file."""
    doc, binary = read_pack(path)
    nodes = {node.get("name"): node for node in doc["nodes"]}
    problems = []
    points = {}
    for slot, role in LEAVES:
        node = nodes.get(slot)
        if node is None:
            problems.append(f"missing {slot}")
            continue
        extras = node.get("extras", {})
        if (extras.get("replayAssetSlot"), extras.get("replayAssetKind"),
                extras.get("replayMaterialRole")) != (slot, "leaf", role):
            problems.append(f"{slot} extras {extras}")
        if any(k in node for k in ("translation", "rotation", "scale", "matrix", "children")):
            problems.append(f"{slot} must bake its placement")
        points[slot] = _points(doc, binary, node)
    for part, role in SKI_PARTS:
        node = nodes.get(f"{SKI}:{part}")
        if node is None:
            problems.append(f"missing {SKI}:{part}")
        elif node.get("extras", {}).get("replayMaterialRole") != role:
            problems.append(f"{SKI}:{part} has no role {role}")
        else:
            points[part] = _points(doc, binary, node)
    if problems:
        raise ValueError("ski equipment: " + "; ".join(problems))
    # Down the shaft: +z for the shaft and grip, -y for the basket.
    tip = max(p[2] for p in points["equipment:ski:pole-shaft"])
    if abs(tip - POLE_LENGTH) > 1e-6:
        problems.append(f"the shaft ends {tip:.6f} m down, not at the tip {POLE_LENGTH:.6f}")
    basket = points["equipment:ski:pole-basket"]
    if -min(p[1] for p in basket) > POLE_LENGTH:
        problems.append("the basket reaches past the tip")
    # `ski_pole::validate_ski_pole` measures the strap attachment at the build.
    # The ski: +z to the tip, y up, the base on y = 0.
    body = points["base"] + points["top-deck"]
    length = max(p[2] for p in body) - min(p[2] for p in body)
    if abs(length - SKI_LENGTH) > 1e-4:
        problems.append(f"the ski is {length:.4f} m long, not {SKI_LENGTH}")
    width = 2 * max(abs(p[0]) for p in body)
    if abs(width - SKI_WIDTH[1]) > 1e-4:
        problems.append(f"the ski is {width:.4f} m wide, not {SKI_WIDTH[1]}")
    if abs(min(p[1] for p in body)) > 1e-6:
        problems.append("the base of the ski is not on y = 0")
    if problems:
        raise ValueError("ski equipment: " + "; ".join(problems))
