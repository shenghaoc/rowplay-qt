# SPDX-License-Identifier: GPL-3.0-or-later
"""Paints the graphic of the ski on its top deck, in `ski-equipment.blend`.

Run it with Blender 5 on the file, which it saves:

    blender -b --factory-startup --python-exit-code 1 \
        --python tools/blender/ski_equipment_steps/paint_ski.py

The colour attribute `Col` of the top deck multiplies the paint of the
athlete in the scene: 1 is the paint and a low value is a dark lacquer. A
racing classic ski has a painted top with dark shoulders, and a dark tip and
tail. The graphic has no letters and no maker's mark. The script adds no
vertex: a section of the deck has four vertices across, two on the
shoulders and two on the flat top. Running it again gives the same file.
"""

from pathlib import Path

import bpy

SOURCE = Path(__file__).resolve().parents[3] / "assets/replay/authored/ski-equipment.blend"
DECKS = ("equipment:ski:ski-assembly:top-deck", "equipment:ski:ski:top")
PAINT = 1.0
DARK = 0.16
# The flat top is narrower than this half width (m); the shoulders are wider.
TOP_HALF_WIDTH = 0.012
# The tail and the tip, as shares of the length from the tail. The colour
# changes over one section (34.5 mm), thus the edge of a band is soft.
TAIL_END = 0.07
TIP_START = 0.88


def shade(share, half_width):
    if half_width >= TOP_HALF_WIDTH:
        return DARK
    if share < TAIL_END or share > TIP_START:
        return DARK
    return PAINT


def paint(obj):
    mesh = obj.data
    ys = [v.co.y for v in mesh.vertices]
    low, high = min(ys), max(ys)
    if "Col" in mesh.color_attributes:
        mesh.color_attributes.remove(mesh.color_attributes["Col"])
    colours = mesh.color_attributes.new("Col", "BYTE_COLOR", "POINT")
    for vertex, value in zip(mesh.vertices, colours.data):
        level = shade((vertex.co.y - low) / (high - low), abs(vertex.co.x))
        value.color = (level, level, level, 1.0)
    mesh.color_attributes.active_color = colours
    mesh.color_attributes.render_color_index = mesh.color_attributes.active_color_index


def main():
    bpy.ops.wm.open_mainfile(filepath=str(SOURCE))
    for name in DECKS:
        paint(bpy.data.objects[name])
    bpy.ops.wm.save_mainfile(filepath=str(SOURCE), compress=True)


main()
