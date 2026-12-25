# SPDX-License-Identifier: GPL-3.0-or-later
"""Exports and examines the SkiErg environment.

The source is `assets/replay/authored/ski-environment.blend` (ADR 0016).
This script models nothing. `validate` compares the source with its contract.
Then the script writes `ski-environment.glb`: the terrain (the foothills and
the range beyond the trees) and the snowdrifts at the course, one mesh of
each for each quality tier, with vertex colours and no materials
(`SkiEnvironment.qml` declares the materials), and `ski-bough.png`, the
image of the boughs of the conifers.

The collection `rowplay-ski-environment` holds one collection `ski-<tier>`
for each tier, with the meshes `environment:ski:terrain-<tier>` and
`environment:ski:drifts-<tier>`. The rules of a mesh and the axes of the
export are those of `export_environment.py`.

`ski-tree-variants` holds the conifer variants, and `ski-forest-<tier>`
holds the trees that the tier adds, as linked duplicates of a variant. A
variant is a trunk and bough cards with the UV map `UVMap` on the image
`ski-bough` of the file. `ski-bough-source` holds the boughs that the image
shows: twigs of the Poly Haven model `fir_tree_01` (CC0) with snow on them
(`ski-environment.md` gives the steps). The
script writes the variants to the GLB and the trees to
`instances/ski-forest-<variant>.xml`. `validate_forest` examines each tree
on the terrain triangles of the exported GLB (`exported_grounds`), not on
the quads of the source. A tree keeps 1 m from the structures of the venue
files and from the structures and the floodlights of the SkiErg dressing,
read from the exported `ski-dressing.glb` and its floodlight table, each at
the tiers that show it.

The course comes from `rowplay_viewmodel::replay::piste`
(`environment_contract`). `cargo xtask blender` gives it to `build_all.py`
as `--ski-course`, thus this script has no copy of the course dimensions.
"""

import hashlib
import json
import math
from pathlib import Path
import re
import shutil
import struct
import tempfile

import bpy
from mathutils import Matrix, Quaternion, Vector
from mathutils.bvhtree import BVHTree

from canonical import POSITION_GRID, grid
from common import instance_table
from export_environment import (TIERS, ContractError, _check_ground, _check_mesh, _triangles,
                                export, instance_entry)

PARTS = ("terrain", "drifts")
BOUGH = "ski-bough"
VARIANTS = ("spruce", "fir", "young-spruce")
PREFIX = "environment:ski:"

# The triangles of each part at each tier (docs/assets.md).
BUDGET = {
    "terrain": {"low": 1_200, "medium": 3_200, "high": 7_000, "ultra": 12_000},
    "drifts": {"low": 500, "medium": 1_200, "high": 2_400, "ultra": 4_000},
    "variant": 600,
    "instances": {"low": 60, "medium": 140, "high": 220, "ultra": 300},
    "drawn": {"low": 30_000, "medium": 70_000, "high": 110_000, "ultra": 150_000},
    # The image of the boughs: its side in texels and its file in bytes.
    "bough": {"side": 1024, "bytes": 1_048_576},
}
# The drifts lie in this band outside the snow edge of the course, in metres.
DRIFT_BAND = 6.0
# No drift or land is above the snow nearer than this to a gate, in metres.
GATE_CLEARANCE = 0.5
# The open edges of a mesh are at or below this height, in metres. The apron
# of the venue is at 0, and the snow plain of the scene is at -0.02
# (ReplayScene.qml). Thus the scene shows no edge.
EDGE_MAX = -0.03
# The snow plain of the scene (ReplayScene.qml), beyond the terrain.
PLAIN = -0.02
# A tree stands with its base at or below the ground, and no deeper than this.
SINK_MAX = 0.8
# A tree is this far outside the drift band of the course, in metres.
FOREST_CLEARANCE = 8.0
# A tree is this far from the footprint of a structure of the venue or of the
# SkiErg dressing, in metres.
STRUCTURE_CLEARANCE = 1.0
# The SkiErg dressing that the forest keeps away from (`export_ski_dressing.py`
# writes them): the GLB, whose meshes are the structures and the floodlight,
# and the table of the floodlight placements, with the tier that shows each.
DRESSING_GLB = "ski-dressing.glb"
DRESSING_FLOODLIGHT = "instances/ski-dressing-floodlight.xml"
DRESSING_PREFIX = "dressing:ski:"
# A venue node lower than this, in metres, is a mark on the snow.
FLAT = 0.05
# The venue files of each tier (assets/replay/venues). The instance groups
# of the venue are read from the contract, the other nodes from the GLB.
VENUE = "venues/rowplay-venue-skierg-{tier}"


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


def _glb_json(path):
    data = Path(path).read_bytes()
    size = struct.unpack_from("<I", data, 12)[0]
    return json.loads(data[20:20 + size])


def glb_triangles(path, name):
    """Returns the triangles of a mesh of a GLB, each as three points in
    Blender axes. The components are the 32-bit floats of the file."""
    data = Path(path).read_bytes()
    size = struct.unpack_from("<I", data, 12)[0]
    doc = json.loads(data[20:20 + size])
    binary = 20 + size + 8

    def read(accessor, code, width):
        a = doc["accessors"][accessor]
        view = doc["bufferViews"][a["bufferView"]]
        start = binary + view.get("byteOffset", 0) + a.get("byteOffset", 0)
        values = struct.unpack_from(f"<{a['count'] * width}{code}", data, start)
        return [values[i:i + width] for i in range(0, len(values), width)]

    mesh = next((m for m in doc["meshes"] if m.get("name") == name), None)
    if mesh is None:
        raise ContractError(f"{Path(path).name} has no mesh {name}")
    triangles = []
    for primitive in mesh["primitives"]:
        if primitive.get("mode", 4) != 4 or "indices" not in primitive:
            raise ContractError(f"{name} of {Path(path).name} is not an indexed triangle list")
        # glTF is Y-up: (x, y, z) there is (x, -z, y) in Blender.
        points = [(x, -z, y) for x, y, z in read(primitive["attributes"]["POSITION"], "f", 3)]
        code = {5121: "B", 5123: "H", 5125: "I"}[doc["accessors"][primitive["indices"]]["componentType"]]
        indices = [i for (i,) in read(primitive["indices"], code, 1)]
        triangles += [tuple(points[i] for i in indices[at:at + 3]) for at in range(0, len(indices), 3)]
    return triangles


def exported_grounds(glb):
    """Returns the ground of each tier as a BVH of the terrain triangles
    that `glb` holds, in Blender axes.

    The scene draws these triangles. The glTF export divides each quad of
    the source along one diagonal, and `BVHTree.FromPolygons` can divide a
    quad that is not flat along the other diagonal. Thus a BVH of the quads
    gives a different height between the two diagonals. `glb` must be the
    export of the open file: the triangles of each terrain are compared
    with the triangles of its mesh (`loop_triangles`), and a difference is a
    ContractError."""
    grounds = []
    for tier in TIERS:
        name = f"{PREFIX}terrain-{tier}"
        triangles = glb_triangles(glb, name)
        # From the mesh data: a collection of a tier can be hidden in the file.
        mesh = bpy.data.objects[name].data
        mesh.calc_loop_triangles()
        # The canonical pack rounds each coordinate to its grid (canonical.py).
        single = [tuple(grid(c, POSITION_GRID) for c in struct.unpack("<3f", struct.pack("<3f", *v.co)))
                  for v in mesh.vertices]
        source = sorted(tuple(sorted(single[i] for i in t.vertices)) for t in mesh.loop_triangles)
        if sorted(tuple(sorted(t)) for t in triangles) != source:
            raise ContractError(f"the triangles of {name} in {Path(glb).name} are not the triangles of the open "
                                "file; export the environment again (cargo xtask blender ski-environment)")
        points = [p for t in triangles for p in t]
        grounds.append(BVHTree.FromPolygons(points, [(i, i + 1, i + 2) for i in range(0, len(points), 3)]))
    return grounds


def _venue_footprints(assets, tier):
    """Returns the footprints of the structures of the venue of a tier, as
    (x0, z0, x1, z1) in Qt axes: the box of each mesh node and of each
    instance of a group. A node whose box holds the centre (the ground, the
    horizon rings) or that is flat (a mark on the snow) is not a structure."""
    stem = assets / VENUE.format(tier=tier)
    doc = _glb_json(stem.with_suffix(".glb"))
    groups = json.loads(stem.with_suffix(".json").read_text(encoding="utf-8"))["instancing"]

    def local(node):
        t, r, s = node.get("translation", (0, 0, 0)), node.get("rotation", (0, 0, 0, 1)), node.get("scale", (1, 1, 1))
        return Matrix.LocRotScale(Vector(t), Quaternion((r[3], r[0], r[1], r[2])), Vector(s))

    def box(mesh, matrix):
        lo, hi = [math.inf] * 3, [-math.inf] * 3
        for primitive in doc["meshes"][mesh]["primitives"]:
            a = doc["accessors"][primitive["attributes"]["POSITION"]]
            lo = [min(u, v) for u, v in zip(lo, a["min"])]
            hi = [max(u, v) for u, v in zip(hi, a["max"])]
        corners = [matrix @ Vector((x, y, z)) for x in (lo[0], hi[0]) for y in (lo[1], hi[1]) for z in (lo[2], hi[2])]
        if max(c.y for c in corners) - min(c.y for c in corners) < FLAT:
            return None
        return (min(c.x for c in corners), min(c.z for c in corners),
                max(c.x for c in corners), max(c.z for c in corners))

    found = []
    parents = {c: i for i, n in enumerate(doc["nodes"]) for c in n.get("children", [])}
    for index, node in enumerate(doc["nodes"]):
        if "mesh" not in node:
            continue
        name = node.get("name", "")
        if name in groups:
            for row in groups[name]:
                q, s = row.get("q", (0, 0, 0, 1)), row.get("s", (1, 1, 1))
                found.append((name, box(node["mesh"], Matrix.LocRotScale(
                    Vector(row["p"]), Quaternion((q[3], q[0], q[1], q[2])), Vector(s)))))
            continue
        matrix, at = local(node), index
        while at in parents:
            at = parents[at]
            matrix = local(doc["nodes"][at]) @ matrix
        found.append((name, box(node["mesh"], matrix)))
    return [(name, b) for name, b in found if b and not (b[0] <= 0.0 <= b[2] and b[1] <= 0.0 <= b[3])]


def _dressing_shapes(authored):
    """Returns the structures and the floodlights of the SkiErg dressing as
    (name, first tier, triangles in plan), the plan in Blender axes (x, y).

    The structures come from the triangles of the exported
    `ski-dressing.glb`, shown at every tier. Each floodlight is the mesh of
    the variant, placed by a row of its table (`yaw` about +Z, `scale`),
    shown from the tier of the row. The dressing exporter reads the ground
    of `ski-environment.glb`, and this check reads the dressing: export the
    dressing first when a structure or a floodlight moves, then the
    environment."""
    glb, table = Path(authored) / DRESSING_GLB, Path(authored) / DRESSING_FLOODLIGHT
    if not glb.is_file() or not table.is_file():
        raise ContractError(f"the forest keeps away from the SkiErg dressing: {glb.name} and {table.name} "
                            f"are missing (cargo xtask blender ski-dressing)")
    doc = _glb_json(glb)
    shapes = []
    for mesh in doc["meshes"]:
        name = mesh.get("name", "")
        triangles = [tuple((x, y) for x, y, _ in t) for t in glb_triangles(glb, name)]
        if name == DRESSING_PREFIX + "floodlight":
            for row in re.finditer(r"<Instance ([^>]*)/>", table.read_text(encoding="utf-8")):
                a = dict(re.findall(r'(\w+)="([^"]*)"', row.group(1)))
                px, _, pz = (float(v) for v in a["position"].split())
                yaw = math.radians(float(a["eulerRotation"].split()[1]))
                scale = float(a["scale"].split()[0])
                c, d = math.cos(yaw) * scale, math.sin(yaw) * scale
                placed = [tuple((px + c * x - d * y, -pz + d * x + c * y) for x, y in t) for t in triangles]
                shapes.append((f"floodlight at ({px:g}, {pz:g})", int(a.get("tier", 0)), placed))
        else:
            shapes.append((name, 0, triangles))
    return shapes


def _plan_distance(triangles, x, y):
    """The distance in plan from a point to the nearest of `triangles`, 0
    inside one."""
    best = math.inf
    for a, b, c in triangles:
        inside = []
        for (ax, ay), (bx, by) in ((a, b), (b, c), (c, a)):
            ex, ey = bx - ax, by - ay
            length = ex * ex + ey * ey
            t = 0.0 if length == 0.0 else max(0.0, min(1.0, ((x - ax) * ex + (y - ay) * ey) / length))
            best = min(best, math.hypot(x - ax - t * ex, y - ay - t * ey))
            inside.append(ex * (y - ay) - ey * (x - ax))
        if all(v >= 0.0 for v in inside) or all(v <= 0.0 for v in inside):
            return 0.0
    return best


def _outside(footprint, x, z, margin):
    x0, z0, x1, z1 = footprint
    return math.hypot(max(x0 - x, 0.0, x - x1), max(z0 - z, 0.0, z - z1)) >= margin


def _ground(bvh, x, z):
    """The height of the ground at a point (Qt axes): the terrain or the plain."""
    hit = bvh.ray_cast(Vector((x, -z, 500.0)), Vector((0.0, 0.0, -1.0)))
    return PLAIN if hit[0] is None else max(PLAIN, hit[0].z)


def validate_variants(problems):
    """Examines the conifer variants. Returns the objects and their triangle
    counts, or None."""
    variants = {o.name: o for o in bpy.data.collections["ski-tree-variants"].objects}
    if set(variants) != {PREFIX + v for v in VARIANTS}:
        problems.append(f"ski-tree-variants holds {sorted(variants)}, expected {[PREFIX + v for v in VARIANTS]}")
        return None
    triangles = {}
    for name, obj in variants.items():
        _check_mesh(obj, problems)
        if obj.type == "MESH":
            if [layer.name for layer in obj.data.uv_layers] != ["UVMap"]:
                problems.append(f"{name} has the UV maps {[layer.name for layer in obj.data.uv_layers]}, "
                                "expected ['UVMap']")
            triangles[name] = _triangles(obj)
            if triangles[name] > BUDGET["variant"]:
                problems.append(f"{name}: {triangles[name]} triangles over its budget of {BUDGET['variant']}")
    return None if problems else {"variants": variants, "triangles": triangles}


def validate_forest(assets, authored, course, variants, triangles, grounds):
    """Examines the forest on `grounds`, the ground of each tier from the
    exported GLB (`exported_grounds`). Returns the plan of the forest."""
    problems = []
    footprints = [_venue_footprints(assets, tier) for tier in TIERS]
    dressing = _dressing_shapes(authored)
    forest_min = course["snowEdge"] + DRIFT_BAND + FOREST_CLEARANCE
    seen = {}
    instances = []
    for tier, tier_name in enumerate(TIERS):
        for obj in bpy.data.collections[f"ski-forest-{tier_name}"].objects:
            if obj.name in seen:
                problems.append(f"{obj.name} is in two tiers")
                continue
            seen[obj.name] = tier
            variant = obj.data.name[len(PREFIX):] if obj.type == "MESH" else None
            if variant not in VARIANTS:
                problems.append(f"{obj.name} is not a linked duplicate of a variant")
                continue
            entry = instance_entry(obj, variant, tier, problems)
            x, base, z = obj.location.x, obj.location.z, -obj.location.y
            if math.hypot(x, z) < forest_min:
                problems.append(f"{obj.name} is nearer than {forest_min} m to the course (r {math.hypot(x, z):.2f} m)")
            for shown in range(tier, len(TIERS)):
                ground = _ground(grounds[shown], x, z)
                if not ground - SINK_MAX <= base <= ground:
                    problems.append(f"{obj.name} stands at {base:.2f} m on the {TIERS[shown]} ground at "
                                    f"{ground:.2f} m; its base is at or below it, by at most {SINK_MAX} m")
                for name, footprint in footprints[shown]:
                    if not _outside(footprint, x, z, STRUCTURE_CLEARANCE):
                        problems.append(f"{obj.name} stands in {name} of the {TIERS[shown]} venue")
                for name, first, plan in dressing:
                    if first <= shown and _plan_distance(plan, x, -z) < STRUCTURE_CLEARANCE:
                        problems.append(f"{obj.name} is nearer than {STRUCTURE_CLEARANCE} m to {name} of the "
                                        f"SkiErg dressing at {TIERS[shown]}")
            instances.append(entry)
    instanced = {o.name for o in bpy.data.objects if o.type == "MESH" and o.data.name.startswith(PREFIX)
                 and o.data.name[len(PREFIX):] in VARIANTS and o.name not in variants}
    stray = sorted(instanced - set(seen))
    if stray:
        problems.append(f"trees outside every tier: {stray[:5]}")
    instances.sort(key=lambda e: (e["variant"], e["tier"], e["name"]))
    counts = {v: [sum(1 for e in instances if e["variant"] == v and e["tier"] <= t)
                  for t in range(len(TIERS))] for v in VARIANTS}
    for variant, per_tier in counts.items():
        if per_tier[0] == 0:
            problems.append(f"{variant} has no Low tree; an empty instance table is never drawn")
    shown = {t: sum(c[i] for c in counts.values()) for i, t in enumerate(TIERS)}
    drawn = {t: sum(counts[v][i] * triangles[PREFIX + v] for v in VARIANTS) for i, t in enumerate(TIERS)}
    for t in TIERS:
        if shown[t] > BUDGET["instances"][t]:
            problems.append(f"{t}: {shown[t]} trees over {BUDGET['instances'][t]}")
        if drawn[t] > BUDGET["drawn"][t]:
            problems.append(f"{t}: {drawn[t]} tree triangles drawn over {BUDGET['drawn'][t]}")
    if problems:
        raise ContractError("ski forest: " + "; ".join(problems))
    return {"instances": instances, "counts": counts, "shown": shown, "drawn": drawn}


def validate(course):
    """Examines the meshes of the open file against their contract and the
    course. Returns the meshes, the variants and their triangle counts.
    `validate_forest` examines the placements, after the export."""
    bpy.context.view_layer.update()
    root = bpy.data.collections.get("rowplay-ski-environment")
    if root is None:
        raise ContractError("no collection 'rowplay-ski-environment'")
    names = {c.name for c in root.children}
    expected = {*(f"ski-{tier}" for tier in TIERS), "ski-tree-variants", *(f"ski-forest-{tier}" for tier in TIERS)}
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
    variants = validate_variants(problems)
    bough = bpy.data.images.get(BOUGH)
    side = BUDGET["bough"]["side"]
    if bough is None or tuple(bough.size) != (side, side) or bough.channels != 4:
        problems.append(f"no image {BOUGH!r} of {side} x {side} texels with alpha")
    if problems:
        raise ContractError("ski environment: " + "; ".join(problems))
    return {"meshes": meshes, "triangles": {**triangles, **variants["triangles"]},
            "variants": variants["variants"]}


def write_bough(path):
    """Writes the image of the boughs as 8-bit PNG with straight alpha.
    Returns its size in bytes."""
    source = bpy.data.images[BOUGH]
    side = source.size[0]
    pixels = [0.0] * (side * side * 4)
    source.pixels.foreach_get(pixels)
    image = bpy.data.images.new(path.stem + "-export", side, side, alpha=True)
    image.alpha_mode = "STRAIGHT"
    # Full 8-bit steps, thus Blender writes the stored values.
    image.pixels.foreach_set([round(min(1.0, max(0.0, v)) * 255.0) / 255.0 for v in pixels])
    image.filepath_raw = str(path)
    image.file_format = "PNG"
    image.save()
    bpy.data.images.remove(image)
    size = path.stat().st_size
    if size > BUDGET["bough"]["bytes"]:
        raise ContractError(f"{path.name}: {size} bytes over {BUDGET['bough']['bytes']}")
    return size


def build(source, output, course):
    """Opens the source, examines it against `course` and writes the GLB and
    the instance tables.

    Returns the `skiEnvironment` section of the manifest."""
    assets = Path(source).resolve().parents[1]
    bpy.ops.wm.open_mainfile(filepath=str(source))
    plan = validate(course)
    # The forest is examined on the triangles of the export. The GLB goes to
    # the output only if the forest passes.
    with tempfile.TemporaryDirectory() as staging:
        glb = Path(staging) / "ski-environment.glb"
        # The terrain and the drifts have no UV map, thus only the variants get TEXCOORD_0.
        export(glb, [*plan["meshes"].values(), *plan["variants"].values()], texcoords=True)
        forest = validate_forest(assets, output, course, plan["variants"], plan["triangles"], exported_grounds(glb))
        shutil.copyfile(glb, output / "ski-environment.glb")
    bough = write_bough(output / f"{BOUGH}.png")
    tables = output / "instances"
    tables.mkdir(exist_ok=True)
    for variant in VARIANTS:
        rows = [e for e in forest["instances"] if e["variant"] == variant]
        (tables / f"ski-forest-{variant}.xml").write_text(instance_table(rows), encoding="utf-8", newline="\n")
    triangles = plan["triangles"]
    return {
        "source": Path(source).name,
        "sourceSha256": hashlib.sha256(Path(source).read_bytes()).hexdigest(),
        "blender": bpy.app.version_string,
        "triangles": {name[len(PREFIX):]: count for name, count in triangles.items()},
        "instances": forest["counts"],
        "shown": forest["shown"],
        "drawnTriangles": forest["drawn"],
        "boughBytes": bough,
        "budget": BUDGET,
        "course": course,
    }
