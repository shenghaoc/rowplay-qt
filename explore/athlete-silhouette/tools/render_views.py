# SPDX-License-Identifier: GPL-3.0-or-later
"""Orthographic review renders of an athlete .blend (Workbench, studio
light, material colours): front, side, back and three-quarter back, plus a
flat-black silhouette of each. For looking only, never evidence.

    blender -b --factory-startup --python-exit-code 1 SOURCE.blend \
        --python explore/athlete-silhouette/tools/render_views.py -- OUTDIR [--pose NAME]
"""
import math
import sys
from pathlib import Path

import bpy
from mathutils import Euler, Vector

args = sys.argv[sys.argv.index('--') + 1:]
out = Path(args[0])
out.mkdir(parents=True, exist_ok=True)
scene = bpy.context.scene
scene.render.engine = 'CYCLES'
scene.cycles.samples = 24
scene.cycles.use_denoising = False
scene.render.resolution_x, scene.render.resolution_y = 600, 1000
scene.render.film_transparent = True  # alpha is the silhouette
prefs = bpy.context.preferences.addons['cycles'].preferences
try:
    prefs.compute_device_type = 'CUDA'
    prefs.get_devices()
    for d in prefs.devices:
        d.use = d.type == 'CUDA'
    scene.cycles.device = 'GPU'
except Exception:
    pass
world = bpy.data.worlds.new('w')
world.color = (0.8, 0.8, 0.8)
scene.world = world
sun = bpy.data.objects.new('sun', bpy.data.lights.new('sun', 'SUN'))
sun.data.energy = 3
sun.rotation_euler = (math.radians(40), 0, math.radians(30))
scene.collection.objects.link(sun)
body = bpy.data.objects['rowplayAthlete']
colours = {
    'athlete-skin': (0.62, 0.45, 0.36, 1), 'athlete-fabric': (0.12, 0.25, 0.55, 1),
    'athlete-shorts': (0.08, 0.08, 0.1, 1), 'athlete-footwear': (0.85, 0.85, 0.85, 1),
    'athlete-hair': (0.12, 0.08, 0.05, 1), 'athlete-trim': (0.9, 0.9, 0.9, 1),
    'athlete-eye': (0.9, 0.9, 0.9, 1), 'athlete-face-detail': (0.5, 0.3, 0.3, 1)}
for i, m in enumerate(body.data.materials):
    flat = bpy.data.materials.new(m.name + '-review')
    flat.use_nodes = True
    bsdf = flat.node_tree.nodes['Principled BSDF']
    bsdf.inputs['Base Color'].default_value = colours[m.name]
    bsdf.inputs['Roughness'].default_value = 0.6
    body.data.materials[i] = flat
cam_data = bpy.data.cameras.new('cam')
cam_data.type = 'ORTHO'
cam_data.ortho_scale = 2.0
cam = bpy.data.objects.new('cam', cam_data)
scene.collection.objects.link(cam)
scene.camera = cam
centre = Vector((0, 0, 0.95))
views = {'front': (0, -1), 'side': (1, 0), 'back': (0, 1), 'back34': (0.7, 0.7)}
for name, (x, y) in views.items():
    direction = Vector((x, y, 0)).normalized()
    cam.location = centre + direction * 5
    cam.rotation_euler = (centre - cam.location).to_track_quat('-Z', 'Y').to_euler()
    scene.render.filepath = str(out / f'{name}.png')
    bpy.ops.render.render(write_still=True)
