# SPDX-License-Identifier: GPL-3.0-or-later
"""Render the posed heat-map meshes from `heat_sheet.py export` (Workbench).

    blender -b --factory-startup --python-exit-code 1 \
        --python explore/athlete/tools/heat_render.py -- --dir DIR [--size 720] \
        [--views right,front] [--scale METRES]

Each .npz becomes orthographic tiles, shaded flat-lit from its vertex colours:
by default the athlete's right side (camera on the rig's +x; the athlete's
left is -x) and a three-quarter front view from the left, framed on the posed
mesh's own bounds. With --scale, every tile is framed on the npz's `focus`
point (a joint, from likeforlike.py) at that fixed width, so variants of one
pose line up. Output: DIR/<pose>-<view>.png.
"""
import argparse
from pathlib import Path
import sys

import bpy
import numpy as np
from mathutils import Vector

# Camera directions in Blender axes (x = the rig's x, -y forward, +z up).
VIEWS = {'right': Vector((1.0, 0.0, 0.08)), 'front': Vector((-0.55, -1.0, 0.25)),
         'left': Vector((-1.0, 0.0, 0.08)), 'shoulder': Vector((-0.8, -0.55, 0.6))}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--dir', type=Path, required=True)
    parser.add_argument('--size', type=int, default=720)
    parser.add_argument('--views', default='right,front')
    parser.add_argument('--scale', type=float, help='fixed ortho width around the npz focus point')
    args = parser.parse_args(sys.argv[sys.argv.index('--') + 1:])
    scene = bpy.context.scene
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    scene.render.engine = 'BLENDER_WORKBENCH'
    scene.render.resolution_x = scene.render.resolution_y = args.size
    scene.render.film_transparent = False
    scene.display.shading.light = 'STUDIO'
    scene.display.shading.color_type = 'VERTEX'
    scene.display.shading.show_cavity = False
    scene.view_settings.view_transform = 'Standard'
    world = bpy.data.worlds.new('w') if scene.world is None else scene.world
    scene.world = world
    cam_data = bpy.data.cameras.new('cam')
    cam_data.type = 'ORTHO'
    cam = bpy.data.objects.new('cam', cam_data)
    scene.collection.objects.link(cam)
    scene.camera = cam
    for path in sorted(args.dir.glob('*.npz')):
        data = np.load(path)
        verts, faces, cols = data['verts'], data['faces'], data['colours']
        mesh = bpy.data.meshes.new(path.stem)
        mesh.from_pydata(verts.tolist(), [], faces.tolist())
        attr = mesh.color_attributes.new('heat', 'FLOAT_COLOR', 'POINT')
        rgba = np.column_stack((cols, np.ones(len(cols)))).astype(np.float32)
        attr.data.foreach_set('color', rgba.ravel())
        mesh.color_attributes.active_color = attr
        mesh.shade_smooth()
        obj = bpy.data.objects.new(path.stem, mesh)
        scene.collection.objects.link(obj)
        lo, hi = verts.min(axis=0), verts.max(axis=0)
        centre = Vector(((lo + hi) / 2).tolist())
        extent = float(np.max(hi - lo))
        width = extent * 1.08
        if args.scale:
            centre, width = Vector(data['focus'].tolist()), args.scale
        for view in args.views.split(','):
            d = VIEWS[view].normalized()
            cam.location = centre + d * (extent * 3)
            cam.rotation_euler = (-d).to_track_quat('-Z', 'Y').to_euler()
            cam_data.ortho_scale = width
            cam_data.clip_end = extent * 10
            scene.render.filepath = str(args.dir / f'{path.stem}-{view}.png')
            bpy.ops.render.render(write_still=True)
        bpy.data.objects.remove(obj)
        bpy.data.meshes.remove(mesh)
        print('rendered', path.stem)


main()
