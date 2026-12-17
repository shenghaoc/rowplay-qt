# SPDX-License-Identifier: GPL-3.0-or-later
"""Runs the modelling steps of the single scull and writes `rowing-shell.blend`.

The steps are the record of the modelling session. `rowing-shell.md`
describes each of them. Each step ends with renders of the part that it
makes. Look at them and correct the step before you go to the next one.

    blender -b --factory-startup --python-exit-code 1 \\
        --python tools/blender/rowing_shell_steps/model.py -- [--look DIR] [--until 04]

`--look` writes the renders to DIR. Without it, the steps render nothing.
`--until` takes the number of a step, stops after that step and does not
write the file. The script refuses a number that no step has before it runs
a step. After the last step, `cargo xtask blender shell` exports the GLB.
"""

import argparse
import sys
from pathlib import Path

import bpy

HERE = Path(__file__).resolve().parent
SOURCE = HERE.parents[2] / "assets/replay/authored/rowing-shell.blend"


def write():
    """Writes the `.blend` file without the light and the cameras."""
    for item in list(bpy.data.objects):
        if item.name == "sun" or item.type == "CAMERA":
            bpy.data.objects.remove(item, do_unlink=True)
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.context.scene.render.filepath = "//"
    bpy.ops.wm.save_as_mainfile(filepath=str(SOURCE), compress=True, copy=True)


def main():
    steps = sorted(HERE.glob("[0-9][0-9]_*.py"))
    parser = argparse.ArgumentParser()
    parser.add_argument("--look", type=Path)
    parser.add_argument("--until", choices=[step.stem[:2] for step in steps])
    arguments = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    sys.dont_write_bytecode = True
    sys.path.insert(0, str(HERE))
    bpy.ops.wm.read_factory_settings(use_empty=True)
    import kit
    kit.LOOK = arguments.look and arguments.look.resolve()
    for step in steps:
        space = {"__name__": step.stem}
        exec(compile(step.read_text(), str(step), "exec"), space)  # noqa: S102
        print(step.stem, space.get("result"))
        if step.stem[:2] == arguments.until:
            return
    write()


main()
