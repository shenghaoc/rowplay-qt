# SPDX-License-Identifier: GPL-3.0-or-later
"""Runs the modelling steps of the rowing venue and writes `rowing-dressing.blend`.

The steps are the record of the modelling session. `rowing-venue.md`
describes each of them. Each step ends with renders of what it makes. Look
at them and correct the step before you go to the next one.

    blender -b --factory-startup --python-exit-code 1 \\
        --python tools/blender/rowing_venue_steps/model.py -- [--look DIR] [--only 01,03]

`--look` writes the renders to DIR. They show the CC0 maps of `.cache/cc0/`
(`cargo xtask assets fetch`). Without it, the steps render nothing. `--only`
runs the given steps and does not write the file. After the last step,
`cargo xtask blender dressing` exports the GLB.
"""

import argparse
import sys
from pathlib import Path

import bpy

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SOURCE = ROOT / "assets/replay/authored/rowing-dressing.blend"


def write():
    """Writes the `.blend` file with only the collection of the venue."""
    keep = set(bpy.data.collections["rowplay-dressing"].all_objects)
    for item in list(bpy.data.objects):
        if item not in keep:
            bpy.data.objects.remove(item, do_unlink=True)
    for material in bpy.data.materials:
        material.node_tree.nodes.clear()
    bpy.context.scene.world = None
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.context.scene.render.filepath = "//"
    bpy.ops.wm.save_as_mainfile(filepath=str(SOURCE), compress=True, copy=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--look", type=Path)
    parser.add_argument("--only")
    arguments = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    sys.dont_write_bytecode = True
    sys.path[:0] = [str(HERE), str(HERE.parent)]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    import stage
    stage.prepare(ROOT, arguments.look and arguments.look.resolve())
    only = arguments.only and arguments.only.split(",")
    for step in sorted(HERE.glob("[0-9][0-9]_*.py")):
        if only and step.stem[:2] not in only:
            continue
        exec(compile(step.read_text(), str(step), "exec"), {"__name__": step.stem})  # noqa: S102
    if not only:
        write()


main()
