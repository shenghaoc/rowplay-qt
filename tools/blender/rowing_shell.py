# SPDX-License-Identifier: GPL-3.0-or-later
"""Exports the single scull and its two sculls from `rowing-shell.blend`.

The `.blend` file is the source of the asset (ADR 0016). An agent modelled
it in a Blender session. `rowing-shell.md` gives the steps and the sources
of the dimensions. This script models nothing. It examines the file, exports
the collection `rowplay-rowing-shell` and examines the exported bytes.

The file frame is the frame of the rig: metres, x to starboard, y up, z to
the stern, with the origin on the waterline. Each group is a root node with
no transform. In the `.blend` file the groups stand in the assembled boat,
and this script moves them to the origin before the export:

- `row:boat`: the hull and all that does not move.
- `row:seat`: the seat, from the origin of its carriage.
- `row:oar-right`, `row:oar-left`: the swivel and the grip, from the pin.
  The app turns the group on the pin.
- `row:blade-right`, `row:blade-left`: the shaft, the sleeve, the collar and
  the blade, from a point on the axis of the shaft. The app rolls the group
  about that axis to feather the blade.

The frame of each left group has a half turn about y. Thus a left part is
the mirror image in z of the right part.
"""

import bpy
from mathutils import Matrix

from canonical import bound_attributes, canonicalize_pack, read_pack

ROOT = "rowplay-rowing-shell"
PARTS = {    # rowing_shell::ROWING_PARTS
    "row:boat": ("hull", "deck", "cockpit-tub", "seat-deck", "gunwales", "foot-stretcher", "heel-cups",
                 "slide-rails", "stretcher-hardware", "riggers", "oarlocks", "fin", "fittings"),
    "row:seat": ("seat-pad", "seat-carriage", "seat-rollers"),
    "row:oar-right": ("swivel", "grip"),
    "row:oar-left": ("swivel", "grip"),
    "row:blade-right": ("shaft", "sleeve", "blade"),
    "row:blade-left": ("shaft", "sleeve", "blade"),
}
HULL_LAW = "replayHullSections"
TRIANGLE_BUDGET = 60_000     # rowing_shell::ROWING_TRIANGLE_BUDGET


def build(source):
    """Opens the source file and moves each group to the origin. Returns the
    triangles for each mesh of the collection.

    The scene gives each part its material, thus the file gets one plain
    material in place of those of the `.blend` file."""
    bpy.ops.wm.open_mainfile(filepath=str(source))
    plain = bpy.data.materials.new("rowplay-neutral")
    counts = {}
    for obj in bpy.data.collections[ROOT].all_objects:
        if obj.type == "MESH":
            obj.data.materials.clear()
            obj.data.materials.append(plain)
            obj.data.calc_loop_triangles()
            counts[obj.name] = len(obj.data.loop_triangles)
        else:
            obj.matrix_world = Matrix.Identity(4)
    bpy.context.view_layer.update()
    return counts


def export(path):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in bpy.data.collections[ROOT].all_objects:
        obj.hide_set(False)
        obj.select_set(True)
    result = bpy.ops.export_scene.gltf(
        filepath=str(path), export_format="GLB", export_yup=True, export_apply=False,
        use_selection=True,
        export_animations=False, export_cameras=False, export_lights=False, export_extras=True,
        export_materials="EXPORT", export_texcoords=False, export_normals=True, export_tangents=False,
        export_vertex_color="NAME", export_vertex_color_name="Color", export_all_vertex_colors=False,
        export_active_vertex_color_when_no_material=False, export_attributes=False,
        export_draco_mesh_compression_enable=False, export_meshopt_compression_enable=False,
        export_use_gltfpack=False)
    if "FINISHED" not in result:
        raise RuntimeError(f"glTF export failed: {result}")
    canonicalize_pack(path)
    bound_attributes(path)


def validate(path):
    """Examines the node contract on the exported file.
    `rowing_shell::validate_rowing_shell` examines it again at the build, and
    the tests of that module examine the dimensions."""
    doc, _ = read_pack(path)
    nodes = {node.get("name"): node for node in doc["nodes"]}
    problems = []
    for group, parts in PARTS.items():
        node = nodes.get(group)
        if node is None or "mesh" in node:
            problems.append(f"{group} must be an empty node")
            continue
        names = {doc["nodes"][child].get("name") for child in node.get("children", [])}
        if names != {f"{group}:{part}" for part in parts}:
            problems.append(f"{group} has the parts {sorted(names)}")
    for name, node in nodes.items():
        if any(key in node for key in ("translation", "rotation", "scale", "matrix")):
            problems.append(f"{name} must bake its placement")
    if HULL_LAW not in nodes.get("row:boat:hull", {}).get("extras", {}):
        problems.append(f"the hull has no {HULL_LAW}")
    if problems:
        raise ValueError("rowing shell: " + "; ".join(problems))
