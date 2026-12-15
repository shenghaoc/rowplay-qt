# SPDX-License-Identifier: GPL-3.0-or-later
"""Exports and examines the rowing environment.

The source is `assets/replay/authored/rowing-environment.blend` (ADR 0016).
This script models nothing. `validate` compares the source with its contract.
Then the script writes two runtime outputs:

- `rowing-environment.glb`: the terrain, the far bank, the woodland masses
  and the vegetation variants, one mesh each, with vertex colours and no
  materials (`RowingEnvironment.qml` declares the materials). The reeds
  have one morph target, the `wind` shape key (`SHAPE_KEYS`).
- `instances/vegetation-<variant>.xml`: one Qt instance table for each
  variant, sorted by tier, thus each tier is a prefix of it.

Each mesh has an identity transform, because the balsam mesh files do not
keep a node transform. Only the transform channels of an instance set its
position: a parent, a constraint or a delta transform must not move it. The
export converts Blender axes to glTF / Qt axes: (x, y, z) -> (x, z, -y).
"""

import hashlib
import json
import math
from pathlib import Path
import struct

import bpy
from mathutils import Euler, Matrix, Vector
from mathutils.bvhtree import BVHTree

from canonical import bound_attributes, canonicalize_pack
from common import instance_table

LAND = ("environment:row:terrain", "environment:row:far-bank", "environment:row:woodland")
# The ground surfaces: height fields that the camera sees from above. Each
# face of a ground surface points up (`_check_ground`). The far bank and the
# woodland have faces that point down, thus they are not in this list.
GROUND = ("environment:row:terrain",)
# A face of a ground surface with an area at or below this (square metres)
# has no area (`_check_ground`).
DEGENERATE_AREA = 1e-8
VARIANTS = ("tree-broadleaf-a", "tree-broadleaf-b", "tree-conifer", "tree-poplar", "shrub", "reeds")
TIERS = ("low", "medium", "high", "ultra")
# The shape keys of a part, `Basis` first. The `wind` key of the reeds is the
# bent pose: the scene animates its morph weight (RowingEnvironment.qml).
SHAPE_KEYS = {"reeds": ("Basis", "wind")}
PREFIX = "environment:row:"

# Budgets (docs/assets.md). Triangles are counted as drawn: the triangles of
# a variant count one time for each instance shown at that tier.
BUDGET = {
    "terrain": 16_000,
    "far-bank": 8_000,
    "woodland": 6_000,
    "variant": 800,
    "instances": {"low": 100, "medium": 200, "high": 300, "ultra": 400},
    "drawn": {"low": 60_000, "medium": 90_000, "high": 120_000, "ultra": 150_000},
}
# The water ring where the environment must not be. The outer buoy ring is
# at 33.3 m (instances/course.xml), and the oar blades extend to
# approximately 33 m on the live lane.
# The quay touches the gangway of the launch pontoon, at 36.27 m.
SHORE_MIN = 36.2
# The island at the centre of the course (a part of the dressing). Its lawn
# can have plants. Its beach and skirt cannot. No other object stands in the
# basin.
ISLAND_LAWN = 12.4
ISLAND_RADIUS = 16.5
# The structures of the course dressing, read from the node extras of its
# GLB as annular sectors (ranges of radius and loop angle). No plant is in a
# sector.
DRESSING = "authored/rowing-dressing.glb"


class ContractError(ValueError):
    pass


def _srgb(linear):
    """Converts an object colour of Blender (scene-linear) to sRGB for a QML colour string."""
    if linear <= 0.0031308:
        return 12.92 * linear
    return 1.055 * linear ** (1 / 2.4) - 0.055


def _triangles(obj):
    obj.data.calc_loop_triangles()
    return len(obj.data.loop_triangles)


def _is_identity(obj):
    """The world matrix includes delta transforms, constraints and each rotation mode."""
    m = obj.matrix_world
    return all(abs(m[i][j] - (1.0 if i == j else 0.0)) < 1e-6 for i in range(4) for j in range(4))


def _check_mesh(obj, problems, shape_keys=()):
    """Examines one exported mesh. `shape_keys` are its shape keys, `Basis` first."""
    if obj.type != "MESH":
        problems.append(f"{obj.name} is not a mesh")
        return
    if obj.data.name != obj.name:
        problems.append(f"{obj.name}: mesh data is named {obj.data.name!r}")
    if not _is_identity(obj) or obj.parent is not None:
        problems.append(f"{obj.name} must be unparented with an identity world transform")
    if obj.modifiers:
        problems.append(f"{obj.name} carries modifiers; apply them in the source")
    colour = obj.data.color_attributes.get("Col")
    if colour is None or colour.domain != "POINT":
        problems.append(f"{obj.name} has no point colour attribute 'Col'")
    keys = obj.data.shape_keys
    names = [k.name for k in keys.key_blocks] if keys else []
    wanted = list(shape_keys)
    if names != wanted:
        problems.append(f"{obj.name} has the shape keys {names}, expected {wanted}")
    elif keys and any(k.value != 0.0 for k in keys.key_blocks[1:]):
        problems.append(f"{obj.name}: set the value of each shape key to 0")


def _check_ground(obj, problems):
    """Examines a ground surface: each face has an area, and its normal
    points up (+Z).

    The winding of a face sets its normal. A face that points down shows
    its back to the camera: the material culls it, or the sky lights it
    from below and it is dark. The vertex colours and the material cannot
    show this fault, thus the export refuses it here. Blender gives a face
    of zero area the normal +Z, thus the area is examined directly."""
    if obj.type != "MESH":
        return
    total = len(obj.data.polygons)
    degenerate = down = level = 0
    for polygon in obj.data.polygons:
        if polygon.area <= DEGENERATE_AREA:
            degenerate += 1
        elif polygon.normal.z < 0.0:
            down += 1
        elif polygon.normal.z == 0.0:
            level += 1
    if degenerate:
        problems.append(f"{obj.name}: {degenerate} of {total} faces have no area; "
                        "remove them or reshape them in the source")
    if down:
        problems.append(f"{obj.name}: {down} of {total} faces point down; "
                        "flip them in the source")
    if level:
        # A flip keeps a Z component of zero, thus a flip cannot repair these faces.
        problems.append(f"{obj.name}: {level} of {total} faces are vertical; "
                        "reshape or remove them in the source (a flip does not repair them)")


def _dressing_footprints(assets):
    """Returns {structure: (r_min, r_max, a_min, a_max)} from the node extras
    of the dressing GLB (`export_dressing.py`).

    The radii are in metres from the basin centre. The angles are in degrees
    about the loop (atan2(x, z), as the course places the boat). A footprint
    that goes above 360 degrees goes across the 0 of the loop."""
    data = (assets / DRESSING).read_bytes()
    size = struct.unpack_from("<I", data, 12)[0]
    found = {}
    for node in json.loads(data[20:20 + size])["nodes"]:
        extras = node.get("extras", {})
        if "footprint" not in extras:
            continue
        name = node["name"].removeprefix("dressing:row:")
        r0, r1, a0, a1 = extras["footprint"]
        if not 0.0 <= r0 <= r1 or not 0.0 <= a0 <= a1 <= 720.0:
            raise ContractError(f"{name}: footprint {extras['footprint']} is not a sector")
        found[name] = (r0, r1, a0, a1)
    if not found:
        raise ContractError(f"{DRESSING} names no structures")
    return found


def _inside(footprint, x, z, margin):
    r0, r1, a0, a1 = footprint
    r, a = math.hypot(x, z), math.degrees(math.atan2(x, z)) % 360.0
    if not r0 - margin <= r <= r1 + margin:
        return False
    if a1 - a0 >= 360.0:
        return True
    slack = math.degrees(margin / max(r, 1.0))
    return any(a0 - slack <= a + turn <= a1 + slack for turn in (0.0, 360.0))


def _distance_to_axis(polygon):
    """Returns the horizontal distance from the origin to a convex polygon of (x, y)."""
    edges = list(zip(polygon, polygon[1:] + polygon[:1]))
    crosses = [p[0] * q[1] - q[0] * p[1] for p, q in edges]
    # Two times the signed area. A polygon that is a point or a segment
    # cannot contain the centre, and the signs do not show that.
    if abs(sum(crosses)) > 1e-12 and (min(crosses) >= 0.0 or max(crosses) <= 0.0):
        return 0.0

    def to_segment(p, q):
        dx, dy = q[0] - p[0], q[1] - p[1]
        length2 = dx * dx + dy * dy
        t = 0.0 if length2 == 0.0 else max(0.0, min(1.0, -(p[0] * dx + p[1] * dy) / length2))
        return math.hypot(p[0] + t * dx, p[1] + t * dy)

    return min(to_segment(p, q) for p, q in edges)


def _above_within(triangle, level, radius, centre=(0.0, 0.0)):
    """Returns true if a point of a triangle ((x, y, z) in Blender axes) is
    at or above `level`, z >= level, and nearer than `radius` to `centre`,
    which is the centre of the course unless given.

    The test clips the triangle by z >= level. A test of the vertices only
    does not find an edge that comes above the level between two vertices."""
    clipped = []
    points = [(p[0] - centre[0], p[1] - centre[1], p[2] - level) for p in triangle]
    for a, b in zip(points, points[1:] + points[:1]):
        if a[2] >= 0.0:
            clipped.append((a[0], a[1]))
        if (a[2] >= 0.0) != (b[2] >= 0.0):
            t = a[2] / (a[2] - b[2])
            clipped.append((a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])))
    return bool(clipped) and _distance_to_axis(clipped) < radius


def _terrain_height(bvh, x, z):
    hit = bvh.ray_cast(Vector((x, -z, 500.0)), Vector((0.0, 0.0, -1.0)))
    return None if hit[0] is None else hit[0].z


def instance_entry(obj, variant, tier, problems):
    """Examines one linked duplicate of a variant and returns its row of the
    instance table, in Qt axes: an unparented, unmodified object, turned
    about +Z only, with a uniform scale in 0.3-2.0 and an opaque tint."""
    if obj.parent is not None or obj.modifiers:
        problems.append(f"{obj.name} must be unparented and unmodified")
    rx, ry, _ = obj.rotation_euler
    if abs(rx) > 1e-6 or abs(ry) > 1e-6 or obj.rotation_mode != "XYZ":
        problems.append(f"{obj.name} is turned about more than +Z")
    s = obj.scale
    if max(s) - min(s) > 1e-6 or not 0.3 <= s.x <= 2.0:
        problems.append(f"{obj.name} scale {tuple(s)} is not uniform in 0.3-2.0")
    colour = obj.color
    if abs(colour[3] - 1.0) > 1e-6 or not all(0.0 <= c <= 1.0 for c in colour[:3]):
        problems.append(f"{obj.name} tint {tuple(colour)} is not an opaque colour")
    x, y, z = obj.location.x, obj.location.z, -obj.location.y
    yaw = math.degrees(obj.rotation_euler.z) % 360.0
    entry = {
        "variant": variant, "tier": tier, "name": obj.name,
        "position": [round(x, 4), round(y, 4), round(z, 4)],
        "yaw": round(yaw, 3), "scale": round(s.x, 4),
        "color": "#" + "".join(f"{round(_srgb(c) * 255):02x}" for c in colour[:3]),
    }
    # The written position must be the position that Blender shows, to 1 mm.
    # A delta transform or a constraint moves the object with no change to
    # the channels read above.
    px, py, pz = entry["position"]
    written = Matrix.LocRotScale(Vector((px, -pz, py)), Euler((0.0, 0.0, math.radians(entry["yaw"]))),
                                 Vector((entry["scale"],) * 3))
    if max(abs(a - b) for row, other in zip(obj.matrix_world, written) for a, b in zip(row, other)) > 1e-3:
        problems.append(f"{obj.name}: its world transform differs from its location, rotation and scale")
    return entry


def validate(assets):
    # The world matrices of the file, with deltas and constraints included.
    bpy.context.view_layer.update()
    problems = []
    root = bpy.data.collections.get("rowplay-environment")
    if root is None:
        raise ContractError("no collection 'rowplay-environment'")
    names = {c.name for c in root.children}
    expected = {"land", "vegetation-variants", *(f"vegetation-{t}" for t in TIERS)}
    if names != expected:
        raise ContractError(f"rowplay-environment holds {sorted(names)}, expected {sorted(expected)}")
    land = {o.name: o for o in bpy.data.collections["land"].objects}
    if set(land) != set(LAND):
        problems.append(f"land holds {sorted(land)}, expected {sorted(LAND)}")
    variants = {o.name: o for o in bpy.data.collections["vegetation-variants"].objects}
    if set(variants) != {PREFIX + v for v in VARIANTS}:
        problems.append(f"vegetation-variants holds {sorted(variants)}")
    for obj in [*land.values(), *variants.values()]:
        _check_mesh(obj, problems, SHAPE_KEYS.get(obj.name[len(PREFIX):], ()))
    for name in GROUND:
        if name in land:
            _check_ground(land[name], problems)
    # A part that is not a mesh is a problem and has no triangles to count.
    triangles = {name: _triangles(obj) for name, obj in [*land.items(), *variants.items()]
                 if obj.type == "MESH"}
    for name, count in triangles.items():
        part = name[len(PREFIX):]
        limit = BUDGET.get(part, BUDGET["variant"])
        if count > limit:
            problems.append(f"{name}: {count} triangles over its budget of {limit}")
    if problems:
        raise ContractError("; ".join(problems))

    # The waterline: no land at or above the water in SHORE_MIN, at each
    # point of its surface (the loop triangles come from the counts above).
    for name in LAND:
        vertices = land[name].data.vertices
        wet = sum(1 for tri in land[name].data.loop_triangles
                  if _above_within([tuple(vertices[i].co) for i in tri.vertices], 0.0, SHORE_MIN))
        if wet:
            problems.append(f"{name} is at or above the water inside {SHORE_MIN} m in {wet} triangles")
    terrain = land[LAND[0]]
    bvh = BVHTree.FromObject(terrain, bpy.context.evaluated_depsgraph_get())

    footprints = _dressing_footprints(assets)

    seen = {}
    instances = []
    for tier, tier_name in enumerate(TIERS):
        for obj in bpy.data.collections[f"vegetation-{tier_name}"].objects:
            if obj.name in seen:
                problems.append(f"{obj.name} is in two tiers")
                continue
            seen[obj.name] = tier
            variant = obj.data.name[len(PREFIX):] if obj.type == "MESH" else None
            if variant not in VARIANTS:
                problems.append(f"{obj.name} is not a linked duplicate of a variant")
                continue
            entry = instance_entry(obj, variant, tier, problems)
            x, z = obj.location.x, -obj.location.y
            radius = math.hypot(x, z)
            on_island = radius <= ISLAND_LAWN
            if radius < (35.0 if variant == "reeds" else SHORE_MIN + 2.0) and not on_island:
                problems.append(f"{obj.name} stands in the course water (r {radius:.2f} m)")
            margin = 0.3 if variant == "reeds" else 2.0
            for name, footprint in footprints.items():
                if name == "island":
                    continue
                if _inside(footprint, x, z, margin):
                    problems.append(f"{obj.name} stands in the {name}")
            instances.append(entry)
    instanced = {o.name for o in bpy.data.objects if o.type == "MESH" and o.data.name.startswith(PREFIX)
                 and o.data.name[len(PREFIX):] in VARIANTS and o.name not in variants}
    stray = sorted(instanced - set(seen))
    if stray:
        problems.append(f"instances outside every tier: {stray[:5]}")
    instances.sort(key=lambda e: (e["variant"], e["tier"], e["name"]))
    counts = {v: [sum(1 for e in instances if e["variant"] == v and e["tier"] <= t)
                  for t in range(len(TIERS))] for v in VARIANTS}
    for variant, per_tier in counts.items():
        if per_tier[0] == 0:
            problems.append(f"{variant} has no Low instance; an empty instance table is never drawn")
    shown = {t: sum(c[i] for c in counts.values()) for i, t in enumerate(TIERS)}
    drawn = {t: sum(counts[v][i] * triangles[PREFIX + v] for v in VARIANTS) for i, t in enumerate(TIERS)}
    for t in TIERS:
        if shown[t] > BUDGET["instances"][t]:
            problems.append(f"{t}: {shown[t]} instances over {BUDGET['instances'][t]}")
        if drawn[t] > BUDGET["drawn"][t]:
            problems.append(f"{t}: {drawn[t]} vegetation triangles drawn over {BUDGET['drawn'][t]}")
    if problems:
        raise ContractError("rowing environment: " + "; ".join(problems))
    return {"land": land, "variants": variants, "instances": instances, "counts": counts,
            "shown": shown, "drawn": drawn, "triangles": triangles}


def export(glb, objects, texcoords=False):
    """Writes one mesh for each object, with no materials and no instances."""
    scene = bpy.context.scene
    staging = bpy.data.collections.new("export")
    scene.collection.children.link(staging)
    for obj in objects:
        staging.objects.link(obj)
    layer = bpy.context.view_layer.layer_collection.children[staging.name]
    bpy.context.view_layer.active_layer_collection = layer
    bpy.ops.export_scene.gltf(
        filepath=str(glb), export_format="GLB", export_yup=True,
        use_active_collection=True, use_active_collection_with_nested=False,
        export_materials="NONE", export_vertex_color="NAME", export_vertex_color_name="Col",
        export_all_vertex_colors=False, export_texcoords=texcoords, export_normals=True,
        export_tangents=False, export_extras=False, export_apply=False,
        export_morph=True, export_morph_normal=True, export_morph_tangent=False,
        export_animations=False, export_cameras=False, export_lights=False,
        export_draco_mesh_compression_enable=False, export_meshopt_compression_enable=False,
        export_use_gltfpack=False,
    )
    bpy.data.collections.remove(staging)
    canonicalize_pack(glb, morph_targets=True)
    bound_attributes(glb)


def write_tables(output, instances):
    tables = output / "instances"
    tables.mkdir(exist_ok=True)
    for variant in VARIANTS:
        rows = [e for e in instances if e["variant"] == variant]
        (tables / f"vegetation-{variant}.xml").write_text(instance_table(rows), encoding="utf-8", newline="\n")


def build(source, output):
    """Opens the source, examines it, and writes the GLB and the instance tables.

    Returns the `environment` section of the manifest."""

    assets = Path(source).resolve().parents[1]
    bpy.ops.wm.open_mainfile(filepath=str(source))
    plan = validate(assets)
    glb = output / "rowing-environment.glb"
    export(glb, [*plan["land"].values(), *plan["variants"].values()])
    write_tables(output, plan["instances"])
    return {
        "source": Path(source).name,
        "sourceSha256": hashlib.sha256(Path(source).read_bytes()).hexdigest(),
        "blender": bpy.app.version_string,
        "triangles": {k[len(PREFIX):]: v for k, v in plan["triangles"].items()},
        "instances": plan["counts"],
        "shown": plan["shown"],
        "drawnTriangles": plan["drawn"],
        "budget": BUDGET,
    }
