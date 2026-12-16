# SPDX-License-Identifier: GPL-3.0-or-later
"""Makes `rowing-environment.blend` and `rowing-foliage.png` again.

    blender --background assets/replay/authored/rowing-environment.blend \\
        --python-exit-code 1 --python tools/blender/rowing_environment_steps/model.py -- [--image] [--land] [--save]

`--image` renders the foliage image again. It needs `cargo xtask assets
fetch`. `--land` makes the ground
only: the venue stands on it, and the planting needs the footprints of the
venue (`rowing-environment.md` gives the sequence). `--save` writes the file.
"""
import sys
from pathlib import Path

import bpy

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path[:0] = [str(HERE), str(HERE.parent)]
import export_environment  # noqa: E402
import foliage  # noqa: E402
import land  # noqa: E402
import planting  # noqa: E402
import plants  # noqa: E402


def build(arguments):
    authored = ROOT / "assets/replay/authored"
    if "--image" in arguments:
        objects = foliage.make(ROOT / ".cache/cc0")
        foliage.render(objects, authored / "rowing-foliage.png")
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    bpy.data.orphans_purge(do_recursive=True)
    for draw in plants.ALL.values():
        bpy.data.collections["vegetation-variants"].objects.link(draw())
    land.make()
    if "--land" not in arguments:
        planting.plant(export_environment.dressing_footprints(ROOT / "assets/replay"))
    bpy.data.orphans_purge(do_recursive=True)
    if "--save" in arguments:
        bpy.context.preferences.filepaths.save_version = 0
        bpy.ops.wm.save_as_mainfile(filepath=str(authored / "rowing-environment.blend"), compress=True)


if __name__ == "__main__":
    build(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
