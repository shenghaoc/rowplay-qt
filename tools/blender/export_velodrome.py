# SPDX-License-Identifier: GPL-3.0-or-later
"""Exports and examines the BikeErg velodrome.

The source is `assets/replay/authored/velodrome.blend` (ADR 0016, ADR 0029).
It was modelled in Blender through the Blender MCP server; the steps are in
`tools/blender/velodrome.md`. `velodrome_track.py` holds the
geometry of the track (Stanoev, arXiv 2207.13556) that the model was built
from. This script models nothing: `validate` compares the source with its
contract (the track and the measuring line have an identity transform and
no modifier, because the route reads their mesh data), then the script
writes

- `velodrome.glb`: the track (with the coordinates of the surface as its
  UV: u is the lap in metres along the measuring line, v the distance across
  the track from its inner edge), the infield, the wall, the tiers and the
  seats of the bowl, the shell of the hall, the steel, the cases and the
  lamps. One mesh each, no materials (`BikeCourse.qml` declares them and
  the theme gives the colours). Each mesh but the lamps has the baked light
  of the hall as its vertex colour (`velodrome.md`, step 22): a grey
  level, 1.0 where the timber is brightest.
- `velodrome-line.json`: the edges of the track at each column of the
  track mesh, in the axes of the GLB, and the box of the hall (the bounds
  of the shell) for the hall probe. The replay route reads it at build
  time (`rowplay_viewmodel::replay::velodrome`), thus the route and the
  track cannot drift apart.

The collection `rowplay-velodrome` holds `velodrome-track`, `velodrome-hall`,
`velodrome-props`, `velodrome-route`, `velodrome-guides` (the curve that the
bowl follows) and `velodrome-lights` (the spot lights of the bake). The
script exports nothing from the last two.
"""

import hashlib
import json
import math
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

from canonical import bound_attributes, canonicalize_pack
from export_environment import ContractError
import velodrome_track as vt

ROOT = "rowplay-velodrome"
CHILDREN = ("velodrome-track", "velodrome-hall", "velodrome-props", "velodrome-route", "velodrome-guides",
            "velodrome-lights")
# The meshes of the GLB, the objects that make each, and the triangles of
# each (docs/assets.md).
PARTS = {
    "velodrome:track": (("velodrome:track",), 5_200),
    "velodrome:infield": (("velodrome:infield",), 1_600),
    "velodrome:wall": (("velodrome:wall", "velodrome:boards"), 3_600),
    "velodrome:tiers": (("velodrome:tiers",), 17_000),
    "velodrome:seats": (("velodrome:seats",), 12_000),
    "velodrome:shell": (("velodrome:shell",), 2_400),
    "velodrome:steel": (("velodrome:structure", "velodrome:rig", "velodrome:rails", "velodrome:rail"), 17_000),
    "velodrome:cases": (("velodrome:cases", "velodrome:doors"), 400),
    "velodrome:lamps": (("velodrome:lamps",), 400),
}
# The colour attribute of the baked light, and the mesh without it.
LIGHT = "light"
UNLIT = "velodrome:lamps"
# The measuring line is this long, within this tolerance, in metres (UCI
# 3.6.069).
LAP_TOLERANCE = 0.05
# The measuring line lies on the surface within this distance, in metres.
ON_SURFACE = 0.01
# The across-track coordinates of the edges of the track, in metres.
INNER, OUTER = 0.0, vt.TRACK_WIDTH


def _gltf(point):
    """Blender axes (z up) to glTF axes (y up, -z forward), to the micrometre.
    The curvature of the route comes from second differences of these points,
    0.5 m apart. Rounded to 0.1 mm, they change the lean of a rider at
    11 m/s by 0.28 degrees in 0.1 m, and not by 0.11."""
    return [round(point[0], 6), round(point[2], 6), round(-point[1], 6)]


def _is_identity(obj):
    """The world matrix includes the parent, the delta transforms and the
    constraints."""
    m = obj.matrix_world
    return all(abs(m[i][j] - (1.0 if i == j else 0.0)) < 1e-6 for i in range(4) for j in range(4))


def _columns(track):
    """The inner and the outer edge of the track at each column of the
    track mesh, by the lap coordinate (u) of the column, sorted."""
    mesh = track.data
    uv = mesh.uv_layers.active
    if uv is None:
        raise ContractError("velodrome:track has no UV map")
    columns = {}
    for loop in mesh.loops:
        u, v = uv.data[loop.index].uv
        for edge, key in ((INNER, "inner"), (OUTER, "outer")):
            if abs(v - edge) < 1e-4:
                columns.setdefault(round(u, 3), {})[key] = tuple(mesh.vertices[loop.vertex_index].co)
    rows = [(u, c) for u, c in sorted(columns.items()) if len(c) == 2]
    if len(rows) != len(columns):
        raise ContractError("velodrome:track: a column lacks its inner or its outer edge")
    return rows


def _at(rows, lap, ruling):
    """The point of the surface at a lap coordinate and a distance across
    the track, from the columns (the surface is ruled across the track)."""
    lap %= vt.LAP
    for (u0, c0), (u1, c1) in zip(rows, rows[1:]):
        if u0 <= lap <= u1:
            t = (lap - u0) / (u1 - u0)
            inner = Vector(c0["inner"]).lerp(Vector(c1["inner"]), t)
            outer = Vector(c0["outer"]).lerp(Vector(c1["outer"]), t)
            return inner.lerp(outer, ruling / vt.TRACK_WIDTH)
    raise ContractError(f"no column holds the lap coordinate {lap:.3f}")


def _triangles(obj):
    mesh = obj.data
    mesh.calc_loop_triangles()
    return len(mesh.loop_triangles)


def validate():
    """Examines the open file against its contract. Returns the columns of
    the track."""
    bpy.context.view_layer.update()
    root = bpy.data.collections.get(ROOT)
    if root is None:
        raise ContractError(f"no collection '{ROOT}'")
    if sorted(c.name for c in root.children) != sorted(CHILDREN):
        raise ContractError(f"{ROOT} holds {sorted(c.name for c in root.children)}, expected {sorted(CHILDREN)}")
    problems = []
    names = {o.name for c in root.children for o in c.objects}
    for part, (sources, _) in PARTS.items():
        problems += [f"no object {name}" for name in sources if name not in names]
        if part != UNLIT:
            problems += [f"{name} has no baked light" for name in sources
                         if name in names and LIGHT not in bpy.data.objects[name].data.color_attributes]
    # The route comes from the mesh data of the track and of the measuring
    # line, the GLB from the evaluated mesh in world space: the two agree
    # only if neither object has a transform or a modifier.
    for name in ("velodrome:track", "velodrome:measuring-line"):
        obj = bpy.data.objects[name]
        if not _is_identity(obj) or obj.parent is not None or obj.modifiers:
            problems.append(f"{name} must be unparented, with an identity world transform and no modifiers: "
                            "the route reads its mesh data")
    track = bpy.data.objects["velodrome:track"]
    rows = _columns(track)
    if rows[0][0] != 0.0 or abs(rows[-1][0] - vt.LAP) > 1e-3:
        problems.append(f"the columns run from {rows[0][0]} to {rows[-1][0]}, not 0 to {vt.LAP}")
    # The faces of the track look up and inward.
    down = sum(1 for p in track.data.polygons if p.normal.z <= 0.0)
    if down:
        problems.append(f"velodrome:track: {down} faces look down")
    # The measuring line: closed, 250 m, on the surface.
    line = bpy.data.objects["velodrome:measuring-line"].data
    points = [v.co.copy() for v in line.vertices]
    length = sum((b - a).length for a, b in zip(points, points[1:] + points[:1]))
    if abs(length - vt.LAP) > LAP_TOLERANCE:
        problems.append(f"the measuring line is {length:.3f} m, not {vt.LAP} m")
    laps = line.attributes["lap"].data
    worst = max((_at(rows, laps[i].value, vt.MEASURING_LINE) - points[i]).length for i in range(0, len(points), 10))
    if worst > ON_SURFACE:
        problems.append(f"the measuring line leaves the surface by {worst:.3f} m")
    # The banking of the bends and of the straights (UCI, Stanoev).
    banks = [math.degrees(math.atan2(c["outer"][2] - c["inner"][2],
                                     math.hypot(c["outer"][0] - c["inner"][0], c["outer"][1] - c["inner"][1])))
             for _, c in rows]
    if not (12.5 <= min(banks) <= 13.5 and 44.5 <= max(banks) <= 45.5):
        problems.append(f"the banking runs from {min(banks):.1f} to {max(banks):.1f} degrees")
    if problems:
        raise ContractError("; ".join(problems))
    return rows


def _evaluated_mesh(name, sources):
    """One mesh object from the evaluated sources (modifiers and transforms
    applied), with no UV map but the track's and no attribute but the baked
    light."""
    depsgraph = bpy.context.evaluated_depsgraph_get()
    bm = bmesh.new()
    for obj in sources:
        evaluated = obj.evaluated_get(depsgraph)
        mesh = evaluated.to_mesh()
        mesh.transform(obj.matrix_world)
        bm.from_mesh(mesh)
        evaluated.to_mesh_clear()
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    out = bpy.data.meshes.new(name)
    bm.to_mesh(out)
    bm.free()
    if name != "velodrome:track":
        while out.uv_layers:
            out.uv_layers.remove(out.uv_layers[0])
    for attribute in [a.name for a in out.attributes if a.name not in ("position", ".edge_verts", ".corner_vert",
                                                                       ".corner_edge", "sharp_face", "sharp_edge", "UVMap",
                                                                       LIGHT)]:
        if not attribute.startswith("."):
            out.attributes.remove(out.attributes[attribute])
    if LIGHT in out.color_attributes:
        out.color_attributes.active_color = out.color_attributes[LIGHT]
        out.color_attributes.render_color_index = out.color_attributes.find(LIGHT)
    return bpy.data.objects.new(name, out)


def _hall_box(shell):
    """The box of the hall in glTF axes: the bounds of the shell (the walls
    and the roof), as (min, max). The hall probe of the replay uses it."""
    co = [v.co for v in shell.data.vertices]
    lo = [min(c[i] for c in co) for i in range(3)]
    hi = [max(c[i] for c in co) for i in range(3)]
    return ([round(lo[0], 3), round(lo[2], 3), round(-hi[1], 3)],
            [round(hi[0], 3), round(hi[2], 3), round(-lo[1], 3)])


def export(glb):
    """Writes the GLB. Returns the triangles of each mesh and the box of the
    hall."""
    scene = bpy.context.scene
    staging = bpy.data.collections.new("export")
    scene.collection.children.link(staging)
    counts = {}
    problems = []
    # The meshes of the GLB take the names of their sources: the sources
    # step aside (the file is not saved).
    sources = {name: [bpy.data.objects[n] for n in names] for name, (names, _) in PARTS.items()}
    for objects in sources.values():
        for obj in objects:
            obj.name = "source:" + obj.name
            obj.data.name = "source:" + obj.data.name
    for name, (_, budget) in PARTS.items():
        obj = _evaluated_mesh(name, sources[name])
        staging.objects.link(obj)
        counts[name] = _triangles(obj)
        if name == "velodrome:shell":
            hall = _hall_box(obj)
        if counts[name] > budget:
            problems.append(f"{name}: {counts[name]} triangles, more than {budget}")
    if problems:
        raise ContractError("; ".join(problems))
    layer = bpy.context.view_layer.layer_collection.children[staging.name]
    bpy.context.view_layer.active_layer_collection = layer
    bpy.ops.export_scene.gltf(
        filepath=str(glb), export_format="GLB", export_yup=True,
        use_active_collection=True, use_active_collection_with_nested=False,
        export_materials="NONE", export_vertex_color="ACTIVE", export_active_vertex_color_when_no_material=True,
        export_texcoords=True, export_normals=True,
        export_tangents=False, export_extras=False, export_apply=False,
        export_morph=False, export_animations=False, export_cameras=False, export_lights=False,
        export_draco_mesh_compression_enable=False, export_meshopt_compression_enable=False,
        export_use_gltfpack=False,
    )
    for obj in list(staging.objects):
        bpy.data.meshes.remove(obj.data)
    bpy.data.collections.remove(staging)
    canonicalize_pack(glb)
    bound_attributes(glb)
    return counts, hall


def write_line(path, rows, hall):
    """Writes the edges of the track at each column and the box of the
    hall, in glTF axes."""
    record = {
        "lap": vt.LAP,
        "trackWidth": vt.TRACK_WIDTH,
        "measuringLine": vt.MEASURING_LINE,
        "sprintersLine": vt.SPRINTERS_LINE,
        "stayersLine": vt.STAYERS_LINE,
        "hall": {"min": hall[0], "max": hall[1]},
        "columns": [{"lap": round(u, 3), "inner": _gltf(c["inner"]), "outer": _gltf(c["outer"])} for u, c in rows],
    }
    path.write_text(json.dumps(record, separators=(",", ":")) + "\n", encoding="utf-8", newline="\n")


def build(source, output):
    """Opens the source, examines it, and writes the GLB and the line.

    Returns the `velodrome` section of the manifest."""
    bpy.ops.wm.open_mainfile(filepath=str(source))
    rows = validate()
    counts, hall = export(Path(output) / "velodrome.glb")
    write_line(Path(output) / "velodrome-line.json", rows, hall)
    return {
        "blender": bpy.app.version_string,
        "source": Path(source).name,
        "sourceSha256": hashlib.sha256(Path(source).read_bytes()).hexdigest(),
        "triangles": counts,
        "columns": len(rows),
    }
