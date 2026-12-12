# SPDX-License-Identifier: GPL-3.0-or-later
"""Generates the SkiErg pole at its length.

This script is the source of the asset (ADR 0016). The pole has the three
pole leaves of the V3 rig pack (shaft, grip, basket) with their node names
and material roles, which build.rs examines. Each leaf has its final size in
the frame where the replay puts it. The shaft and the grip are in the pole
frame: the origin is at the centre of the hand channel, and +z is down the
shaft. The basket is in the pole placement frame: the same origin, and -y is
down the shaft.

A number with the name of a Rust constant must match that constant. The grip
is the grip leaf of the V3 pack, copied point for point with its strap ring,
thus the measured hand contact applies to it.
"""

import math
from pathlib import Path
import struct

import bpy

from canonical import bound_attributes, canonicalize_pack
from shell import Mesh, blender_object, read_pack, revolve, to_blender

ROOT = Path(__file__).resolve().parents[2]
V3_PACK = ROOT / "assets/replay/rowplay-rigs-v3.glb"

# ---- Contract (rowplay-core replay::ski_equipment, pose::geometry) ----------

ATHLETE_STATURE = 1.875_996_112_823         # ski_equipment::ATHLETE_STATURE
POLE_STATURE_SHARE = 0.83                   # ski_equipment::POLE_STATURE_SHARE (FIS)
POLE_STRAP_BELOW_GRIP_CENTRE = 0.007_533_948  # ski_equipment::POLE_STRAP_BELOW_GRIP_CENTRE
POLE_FIS_LENGTH = POLE_STATURE_SHARE * ATHLETE_STATURE
POLE_LENGTH = POLE_FIS_LENGTH + POLE_STRAP_BELOW_GRIP_CENTRE  # tip to the channel centre
POLE_BASKET_RISE = 0.026                    # ski_equipment::POLE_BASKET_RISE

# The fit of the V3 grip leaf: a box 2 * 0.016 m wide and 0.15 m long, with
# its centre 0.042 m down the shaft.
GRIP_FIT_SIZE = (0.032, 0.032, 0.15)
GRIP_FIT_CENTRE = (0.0, 0.0, 0.042)

SHAFT_RADIUS = 0.009     # an 18 mm shaft
FERRULE = 0.035          # the length of the ferrule above the tip
BASKET_RADIUS = 0.028    # a 56 mm basket
SEGMENTS = 16

LEAVES = (
    ("equipment:ski:pole-shaft", "equipment-light"),
    ("equipment:ski:pole-grip", "equipment-grip"),
    ("equipment:ski:pole-basket", "equipment-painted"),
)
TRIANGLE_BUDGET = 2_000  # the three leaves of one pole (the scene draws four poles)


def shaft():
    """Returns the shaft from inside the grip to the tip, along +z: a straight
    tube, a ferrule with a taper on its last 35 mm, and a point at the tip."""
    profile = [(0.0, 0.0), (0.0, SHAFT_RADIUS), (POLE_LENGTH - FERRULE, SHAFT_RADIUS),
               (POLE_LENGTH - FERRULE + 0.004, 0.0065), (POLE_LENGTH - 0.006, 0.0045),
               (POLE_LENGTH, 0.0)]
    return revolve(profile, SEGMENTS, lambda s: (0.0, 0.0, s), (1, 0, 0), (0, 1, 0), "z")


def basket():
    """Returns a round basket along -y. The mid-plane of its rim is the basket
    point of the solver, `POLE_BASKET_RISE` up the shaft from the tip."""
    at = POLE_LENGTH - POLE_BASKET_RISE
    profile = [(at - 0.012, 0.0), (at - 0.012, 0.0105), (at - 0.004, 0.012),
               (at - 0.002, BASKET_RADIUS), (at + 0.002, BASKET_RADIUS),
               (at + 0.004, 0.012), (at + 0.008, 0.0105), (at + 0.008, 0.0)]
    return revolve(profile, SEGMENTS, lambda s: (0.0, -s, 0.0), (0, 0, 1), (1, 0, 0), "y")


def v3_grip():
    """Returns the grip leaf of the V3 pack, with each axis scaled to the fit
    box and centred on it, and the triangles as stored."""
    doc, binary = read_pack(V3_PACK)
    node = next(n for n in doc["nodes"] if n.get("name") == "equipment:ski:pole-grip")
    mesh = Mesh()
    for primitive in doc["meshes"][node["mesh"]]["primitives"]:
        acc = doc["accessors"][primitive["attributes"]["POSITION"]]
        view = doc["bufferViews"][acc["bufferView"]]
        start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
        values = struct.unpack_from(f"<{acc['count'] * 3}f", binary, start)
        base = len(mesh.verts)
        mesh.verts += [values[i:i + 3] for i in range(0, len(values), 3)]
        acc = doc["accessors"][primitive["indices"]]
        view = doc["bufferViews"][acc["bufferView"]]
        start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
        kind = {5121: "B", 5123: "H", 5125: "I"}[acc["componentType"]]
        index = struct.unpack_from(f"<{acc['count']}{kind}", binary, start)
        mesh.faces += [tuple(base + i for i in index[k:k + 3]) for k in range(0, len(index), 3)]
    lo = [min(p[k] for p in mesh.verts) for k in range(3)]
    hi = [max(p[k] for p in mesh.verts) for k in range(3)]
    scale = [GRIP_FIT_SIZE[k] / (hi[k] - lo[k]) for k in range(3)]
    offset = [GRIP_FIT_CENTRE[k] - (lo[k] + hi[k]) / 2 * scale[k] for k in range(3)]
    mesh.verts = [tuple(p[k] * scale[k] + offset[k] for k in range(3)) for p in mesh.verts]
    return mesh


def leaf(slot, role, mesh, material, weld=True):
    if weld:
        obj = blender_object(slot, mesh, sharp_angle=50.0)
    else:
        # The grip keeps its stored triangles with no weld, and smooth
        # shading keeps its vertices shared in the export. Thus the strap
        # ring stays a connected part of its own.
        data = bpy.data.meshes.new(slot)
        data.from_pydata([to_blender(v) for v in mesh.verts], [], mesh.faces)
        data.update(calc_edges=True)
        for polygon in data.polygons:
            polygon.use_smooth = True
        obj = bpy.data.objects.new(slot, data)
        bpy.context.scene.collection.objects.link(obj)
    obj.data.materials.append(material)
    obj["replayAssetSlot"] = slot
    obj["replayAssetKind"] = "leaf"
    obj["replayMaterialRole"] = role
    obj.data.calc_loop_triangles()
    return len(obj.data.loop_triangles)


def build(material):
    """Creates the three leaves. Returns the triangles for each slot."""
    makers = {"equipment:ski:pole-shaft": (shaft, True),
              "equipment:ski:pole-grip": (v3_grip, False),
              "equipment:ski:pole-basket": (basket, True)}
    counts = {}
    for slot, role in LEAVES:
        make, weld = makers[slot]
        counts[slot] = leaf(slot, role, make(), material, weld)
    return counts


def export(path):
    result = bpy.ops.export_scene.gltf(
        filepath=str(path), export_format="GLB", export_yup=True, export_apply=False,
        export_animations=False, export_cameras=False, export_lights=False, export_extras=True,
        export_materials="EXPORT", export_texcoords=False, export_normals=True, export_tangents=False,
        export_vertex_color="NONE", export_attributes=False,
        export_draco_mesh_compression_enable=False, export_meshopt_compression_enable=False,
        export_use_gltfpack=False)
    if "FINISHED" not in result:
        raise RuntimeError(f"glTF export failed: {result}")
    canonicalize_pack(path)
    bound_attributes(path)


# ---- Validation (reads the exported bytes, not the Blender scene) --------------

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
        out = []
        for primitive in doc["meshes"][node["mesh"]]["primitives"]:
            acc = doc["accessors"][primitive["attributes"]["POSITION"]]
            view = doc["bufferViews"][acc["bufferView"]]
            start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
            values = struct.unpack_from(f"<{acc['count'] * 3}f", binary, start)
            out += [values[i:i + 3] for i in range(0, len(values), 3)]
        points[slot] = out
    if problems:
        raise ValueError("ski pole: " + "; ".join(problems))
    # Down the shaft: +z for the shaft and grip, -y for the basket.
    tip = max(p[2] for p in points["equipment:ski:pole-shaft"])
    if abs(tip - POLE_LENGTH) > 1e-6:
        problems.append(f"the shaft ends {tip:.6f} m down, not at the tip {POLE_LENGTH:.6f}")
    rim = [p for p in points["equipment:ski:pole-basket"]
           if math.hypot(p[0], p[2]) > BASKET_RADIUS - 1e-6]
    mid = -(min(p[1] for p in rim) + max(p[1] for p in rim)) / 2
    if abs(mid - (POLE_LENGTH - POLE_BASKET_RISE)) > 1e-6:
        problems.append(f"the basket's rim is {POLE_LENGTH - mid:.6f} m above the tip")
    if -min(p[1] for p in points["equipment:ski:pole-basket"]) > POLE_LENGTH:
        problems.append("the basket reaches past the tip")
    strap = [p for p in points["equipment:ski:pole-grip"]
             if p[2] > 0.0 and 0.009 < math.hypot(p[0], p[1]) < 0.0146]
    top = min(p[2] for p in strap)
    if abs(top - POLE_STRAP_BELOW_GRIP_CENTRE) > 1e-6:
        problems.append(f"the strap ring's top is {top:.6f} m down, "
                        f"not {POLE_STRAP_BELOW_GRIP_CENTRE}")
    if abs((tip - top) - POLE_FIS_LENGTH) > 1e-6:
        problems.append(f"tip to strap {tip - top:.6f} m, not 83 % of stature {POLE_FIS_LENGTH:.6f}")
    if problems:
        raise ValueError("ski pole: " + "; ".join(problems))
