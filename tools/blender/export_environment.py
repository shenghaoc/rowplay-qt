# SPDX-License-Identifier: GPL-3.0-or-later
"""Exports and examines the rowing environment.

The source is `assets/replay/authored/rowing-environment.blend` (ADR 0016).
This script models nothing. `validate` compares the source with its contract.
Then the script writes two runtime outputs:

- `rowing-environment.glb`: the terrain, the far bank and the vegetation
  variants, one mesh each, with vertex colours and no materials
  (`RowingEnvironment.qml` declares the materials). A variant has texture
  coordinates on `rowing-foliage.png`. The reeds have one morph target, the
  `wind` shape key (`SHAPE_KEYS`).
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
import rowing_course

LAND = ("environment:row:terrain", "environment:row:far-bank")
# The ground surfaces: height fields that the camera sees from above. Each
# face of a ground surface points up (`_check_ground`).
GROUND = LAND
# A face of a ground surface with an area at or below this (square metres)
# has no area (`_check_ground`).
DEGENERATE_AREA = 1e-8
VARIANTS = ("tree-willow", "tree-alder", "tree-birch", "tree-poplar", "shrub", "reeds")
# The image of the foliage, which the steps in `rowing_environment_steps/`
# render from CC0 photographs of leaves and bark.
FOLIAGE = "rowing-foliage.png"
# The triangles of a card: two crossed rectangles with two sides each. Each
# variant is a card beyond its reach (`impostors.py`).
CARD_TRIANGLES = 8
TIERS = ("low", "medium", "high", "ultra")
# The distance from the camera, in metres, to which the scene draws a plant as
# its mesh, by tier (`environment::REACH`). Beyond it the plant is a card.
REACH = {"tree": [60, 90, 102, 113], "shrub": [60, 85, 100, 110], "reeds": [60, 70, 75, 80]}
# The shape keys of a part, `Basis` first. The `wind` key of the reeds is the
# bent pose: the scene animates its morph weight (RowingEnvironment.qml).
SHAPE_KEYS = {"reeds": ("Basis", "wind")}
PREFIX = "environment:row:"

# Budgets (docs/assets.md). Triangles are counted as drawn: the triangles of
# a variant count one time for each instance shown at that tier.
BUDGET = {
    "terrain": 16_000,
    "far-bank": 8_000,
    "variant": 1_400,
    "instances": {"low": 2_000, "medium": 4_000, "high": 6_500, "ultra": 6_500},
    "drawn": {"low": 60_000, "medium": 90_000, "high": 120_000, "ultra": 150_000},
    "foliage": {"side": 1_024, "bytes": 1_572_864},
}
# The water that the boats use: metres behind the start, after the finish, and
# to the left and the right of the centreline. The basin is 2.5 m wider
# (`rowing_course.py`), because the shore is not straight.
OPEN = (100.0, 165.0, rowing_course.EDGE["left"] - 2.5, rowing_course.EDGE["right"] - 2.5)
# The structures of the course dressing, read from the node extras of its
# GLB as rectangles on the ground. No plant is in a rectangle.
DRESSING = "authored/rowing-dressing.glb"


class ContractError(ValueError):
    pass


def kind_of(variant):
    """Returns the key of REACH for a variant."""
    return "tree" if variant.startswith("tree-") else variant


def _srgb(linear):
    """Converts an object colour of Blender (scene-linear) to sRGB for a QML colour string."""
    if linear <= 0.0031308:
        return 12.92 * linear
    return 1.055 * linear ** (1 / 2.4) - 0.055


def _triangles(obj):
    obj.data.calc_loop_triangles()
    return len(obj.data.loop_triangles)


def _check_uv(obj, problems):
    """A plant shows parts of the foliage image, thus it has one UV map that
    stays on the image."""
    if obj.type != "MESH":
        return
    if len(obj.data.uv_layers) != 1:
        problems.append(f"{obj.name} has {len(obj.data.uv_layers)} UV maps, expected 1")
    elif any(not 0.0 <= c <= 1.0 for at in obj.data.uv_layers[0].data for c in at.uv):
        problems.append(f"{obj.name} has texture coordinates off the foliage image")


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


def dressing_footprints(assets):
    """Returns {structure: (x_min, x_max, z_min, z_max)} from the node extras
    of the dressing GLB (`export_dressing.py`), in metres and in glTF axes."""
    data = (assets / DRESSING).read_bytes()
    size = struct.unpack_from("<I", data, 12)[0]
    found = {}
    for node in json.loads(data[20:20 + size])["nodes"]:
        extras = node.get("extras", {})
        if "footprint" not in extras:
            continue
        name = node["name"].removeprefix("dressing:row:")
        x0, x1, z0, z1 = extras["footprint"]
        if not (x0 <= x1 and z0 <= z1):
            raise ContractError(f"{name}: footprint {extras['footprint']} is not a rectangle")
        found[name] = (x0, x1, z0, z1)
    if not found:
        raise ContractError(f"{DRESSING} names no structures")
    return found


def in_footprint(footprint, x, z, margin):
    x0, x1, z0, z1 = footprint
    return x0 - margin <= x <= x1 + margin and z0 - margin <= z <= z1 + margin


def in_water(x, offset):
    """Returns true if a point is in the water that the boats use: the lanes
    with the free water and the traffic water, from the start to the end of the basin."""
    distance, _ = rowing_course.where(x, 0.0)
    return (-OPEN[0] < distance < rowing_course.COURSE + OPEN[1]) and -OPEN[2] < offset < OPEN[3]


def _clip(polygon, inside, cut):
    """One step of Sutherland-Hodgman: the part of a polygon where `inside`
    holds. `cut(a, b)` is the point where the edge a-b crosses the border."""
    clipped = []
    for a, b in zip(polygon, polygon[1:] + polygon[:1]):
        if inside(a):
            clipped.append(a)
        if inside(a) != inside(b):
            clipped.append(cut(a, b))
    return clipped


def _area(polygon):
    return abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(polygon, polygon[1:] + polygon[:1]))) / 2


def _dry_in_water(triangle):
    """Returns true if the part of a triangle ((x, y, z) in Blender axes) at
    or above the water meets the water of the boats. The test clips the
    triangle by z >= 0, then clips that part, seen from above, by the
    rectangle of the water; a part with an area meets the water. The
    bounds reject most triangles before the clipping."""
    above = _clip(list(triangle), lambda p: p[2] >= 0.0,
                  lambda a, b: tuple(a[i] + a[2] / (a[2] - b[2]) * (b[i] - a[i]) for i in range(3)))
    if not above:
        return False
    xs, ys = [p[0] for p in above], [p[1] for p in above]
    x0, x1 = rowing_course.point(-OPEN[0])[0], rowing_course.point(rowing_course.COURSE + OPEN[1])[0]
    y0, y1 = -OPEN[3], OPEN[2]
    if not (min(xs) < x1 and max(xs) > x0 and min(ys) < y1 and max(ys) > y0):
        return False
    part = [p[:2] for p in above]
    for axis, edge, keep in ((0, x0, 1), (0, x1, -1), (1, y0, 1), (1, y1, -1)):
        part = _clip(part, lambda p, axis=axis, edge=edge, keep=keep: (p[axis] - edge) * keep > 0.0,
                     lambda a, b, axis=axis, edge=edge: tuple(
                         a[i] + (edge - a[axis]) / (b[axis] - a[axis]) * (b[i] - a[i]) for i in range(2)))
        if not part:
            return False
    return _area(part) > 1e-6


def _terrain_height(bvhs, x, z):
    for bvh in bvhs:
        hit = bvh.ray_cast(Vector((x, -z, 500.0)), Vector((0.0, 0.0, -1.0)))
        if hit[0] is not None:
            return hit[0].z
    return None


def drawn_at(instances, triangles, tier, reach):
    """The most triangles of plants that the chase camera draws at one place
    of the live lane, from the start to the end of today's loop: a plant
    within its reach is a mesh, and a card beyond it. A plant is a mesh on
    one stretch of the lane, thus the sweep visits each end of each stretch
    and finds the peak between any two places."""
    first, last = rowing_course.point(0.0)[0], 30.0
    lane = rowing_course.lane(rowing_course.BOATS["live"])
    cards, ends = 0, {}
    for e in instances:
        if e["tier"] > tier:
            continue
        cards += CARD_TRIANGLES
        x, z, variant = e["position"][0], e["position"][2], e["variant"]
        r = reach[kind_of(variant)][tier]
        if abs(z - lane) > r:
            continue
        half = math.sqrt(r * r - (z - lane) ** 2)
        a, b = max(x - half, first), min(x + half, last)
        if a > b:
            continue
        more = triangles[PREFIX + variant] - CARD_TRIANGLES
        ends.setdefault(a, [0, 0])[0] += more
        ends.setdefault(b, [0, 0])[1] += more
    # A stretch holds its two ends: at a place, its new stretches count before
    # its last ones end.
    most = total = cards
    for place in sorted(ends):
        begin, end = ends[place]
        total += begin
        most = max(most, total)
        total -= end
        most = max(most, total)
    return most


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
        # 1 cm, 0.1 degrees and 0.001: the tables of 2 km are in the Git budget.
        "position": [round(x, 2), round(y, 2), round(z, 2)],
        "yaw": round(yaw, 1), "scale": round(s.x, 3),
        "color": "#" + "".join(f"{round(_srgb(c) * 255):02x}" for c in colour[:3]),
    }
    # The written position must be the position that Blender shows, to 1 cm.
    # A delta transform or a constraint moves the object with no change to
    # the channels read above.
    px, py, pz = entry["position"]
    written = Matrix.LocRotScale(Vector((px, -pz, py)), Euler((0.0, 0.0, math.radians(entry["yaw"]))),
                                 Vector((entry["scale"],) * 3))
    if max(abs(a - b) for row, other in zip(obj.matrix_world, written) for a, b in zip(row, other)) > 1e-2:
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
    for obj in variants.values():
        _check_uv(obj, problems)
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

    # The waterline: no land at or above the water where the boats are, at each
    # point of its surface (the loop triangles come from the counts above).
    for name in LAND:
        vertices = land[name].data.vertices
        wet = sum(1 for tri in land[name].data.loop_triangles
                  if _dry_in_water([tuple(vertices[i].co) for i in tri.vertices]))
        if wet:
            problems.append(f"{name} is at or above the water of the boats in {wet} triangles")
    graph = bpy.context.evaluated_depsgraph_get()
    ground = [BVHTree.FromObject(land[name], graph) for name in LAND]

    footprints = dressing_footprints(assets)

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
            if in_water(x, z):
                problems.append(f"{obj.name} stands in the water of the boats ({x:.1f}, {z:.1f})")
            height = _terrain_height(ground, x, z)
            if height is None or not height - 1.2 <= obj.location.z <= height + 0.1:
                problems.append(f"{obj.name} at {obj.location.z:.2f} m does not stand on the ground ({height})")
            margin = 0.3 if variant == "reeds" else 2.0
            for name, footprint in footprints.items():
                if in_footprint(footprint, x, z, margin):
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
    drawn = {t: drawn_at(instances, triangles, i, REACH) for i, t in enumerate(TIERS)}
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
    """Writes one mesh for each object, with no materials and no instances.
    `texcoords` writes the UV map of each mesh that has one."""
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
    # The image is examined before the GLB is written, thus a refused image
    # leaves the files of the previous export as they were.
    foliage = bpy.data.images.load(str(output / FOLIAGE))
    size = (output / FOLIAGE).stat().st_size
    limit = BUDGET["foliage"]
    if tuple(foliage.size) != (limit["side"],) * 2 or foliage.channels != 4 or size > limit["bytes"]:
        raise ContractError(f"{FOLIAGE}: {tuple(foliage.size)} texels, {size} bytes; the limits are {limit}")
    glb = output / "rowing-environment.glb"
    export(glb, [*plan["land"].values(), *plan["variants"].values()], texcoords=True)
    write_tables(output, plan["instances"])
    return {
        "source": Path(source).name,
        "sourceSha256": hashlib.sha256(Path(source).read_bytes()).hexdigest(),
        "blender": bpy.app.version_string,
        "triangles": {k[len(PREFIX):]: v for k, v in plan["triangles"].items()},
        "instances": plan["counts"],
        "shown": plan["shown"],
        "drawnTriangles": plan["drawn"],
        "foliageBytes": size,
        "reach": REACH,
        "budget": BUDGET,
    }
