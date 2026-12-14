# SPDX-License-Identifier: GPL-3.0-or-later
"""Paints the rock of the SkiErg ridges into `ski-environment.blend`.

Run it with Blender 5 on the file, which it saves:

    blender -b --factory-startup --python-exit-code 1 \
        --python tools/blender/ski_environment_steps/paint_rock.py

Snow stays on a slope up to about 50°. Above that it sluffs off in small
amounts, and above 60° it is rare (Avalanche Canada, "slope angle"; Utah
Avalanche Center). Between 35° and 50° the snow is patchy. The wind also
scours the crests. Thus the rock of a vertex is:

- the share of its slope from 35° to 50°, broken by a noise of 40 m, and
- the scour of a convex crest above 60 m, where the vertex is higher than
  the mean of its neighbours.

The script mixes the rock colour into `Col` of the four terrain tiers. It
keeps the snow, the shade of the low sun and the forest that the first
painting gave. It reads the colour of the first painting from the
attribute `ColSnow`, which it writes on its first run. Thus a second run
gives the same file.
"""

import math
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector, noise

SOURCE = Path(__file__).resolve().parents[3] / "assets/replay/authored/ski-environment.blend"
TIERS = ("low", "medium", "high", "ultra")
ROCK = (0.20, 0.20, 0.21)          # wet granite in shade, linear
SLOPE = (35.0, 50.0)               # degrees: patchy snow to bare rock
NOISE_SCALE = 40.0                 # metres
CREST_HEIGHT = 60.0                # metres above the course
CREST_RISE = 4.0                   # metres above the mean of the neighbours for full scour
CREST_SHARE = 0.55


def smoothstep(edge0, edge1, x):
    t = min(max((x - edge0) / (edge1 - edge0), 0.0), 1.0)
    return t * t * (3.0 - 2.0 * t)


def rock(obj):
    mesh = obj.data
    if "ColSnow" not in mesh.color_attributes:
        source = mesh.color_attributes["Col"]
        copy = mesh.color_attributes.new("ColSnow", source.data_type, source.domain)
        for a, b in zip(source.data, copy.data):
            b.color = a.color
    snow = mesh.color_attributes["ColSnow"]
    target = mesh.color_attributes["Col"]
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bm.verts.ensure_lookup_table()
    for vert, base, out in zip(bm.verts, snow.data, target.data):
        slope = math.degrees(math.acos(max(-1.0, min(1.0, vert.normal.z))))
        broken = 0.5 + 0.5 * noise.noise(Vector(vert.co) / NOISE_SCALE, noise_basis="PERLIN_ORIGINAL")
        share = smoothstep(SLOPE[0], SLOPE[1], slope + 12.0 * (broken - 0.5))
        if vert.co.z > CREST_HEIGHT and vert.link_edges:
            mean = sum(e.other_vert(vert).co.z for e in vert.link_edges) / len(vert.link_edges)
            share = max(share, CREST_SHARE * smoothstep(0.0, CREST_RISE, vert.co.z - mean) * broken)
        out.color = tuple(b + (r - b) * share for b, r in zip(base.color[:3], ROCK)) + (1.0,)
    bm.free()
    mesh.color_attributes.active_color = target
    mesh.color_attributes.render_color_index = mesh.color_attributes.active_color_index


def main():
    bpy.ops.wm.open_mainfile(filepath=str(SOURCE))
    for tier in TIERS:
        rock(bpy.data.objects[f"environment:ski:terrain-{tier}"])
    bpy.ops.wm.save_mainfile(filepath=str(SOURCE), compress=True)


main()
