# SPDX-License-Identifier: GPL-3.0-or-later
"""Exploration E6: impostor cards for the far tree lines.

Renders the committed tree variants (rowing-environment.blend's
vegetation-variants: our own modelled meshes, no scans) orthographically into
one RGBA atlas, then scatters cards over the woodland ring (on the terrain)
and the far bank (on its hills) in noise-clustered woods. Each card faces
the basin centre: the camera stays within ~35 m of it, so from r >= 120 m a
card is never seen more than ~17 degrees off its normal.

    blender -b --factory-startup -P explore/surroundings/tools/impostors.py -- \\
        --output explore/surroundings/build/impostors

Writes atlas.png, cards.json (Qt coordinates) and report.json.
"""

import argparse
import json
import math
from pathlib import Path
import random
import sys

import bpy
import numpy as np
from mathutils import Vector, noise
from mathutils.bvhtree import BVHTree

ROOT = Path(__file__).resolve().parents[3]
AUTHORED = ROOT / "assets/replay/authored"
TREES = ["tree-broadleaf-a", "tree-broadleaf-b", "tree-conifer", "tree-poplar"]
PX_PER_M = 22
SEED = 20261203
SUN_OFFSET = (-22.0, 18.0, 14.0)


def load_environment():
    with bpy.data.libraries.load(str(AUTHORED / "rowing-environment.blend"), link=False) as (src, dst):
        dst.collections = ["rowplay-environment"]
    root = dst.collections[0]
    bpy.context.scene.collection.children.link(root)
    return root


def vertex_material():
    mat = bpy.data.materials.new("impostor-vc")
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    bsdf.inputs["Roughness"].default_value = 0.85
    bsdf.inputs["Specular IOR Level"].default_value = 0.25
    col = nt.nodes.new("ShaderNodeVertexColor")
    col.layer_name = "Col"
    nt.links.new(col.outputs["Color"], bsdf.inputs["Base Color"])
    return mat


def render_atlas(out):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 32
    scene.cycles.seed = SEED
    scene.render.film_transparent = True
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.view_settings.view_transform = "Standard"
    world = bpy.data.worlds.new("impostor-sky")
    scene.world = world
    env = world.node_tree.nodes.new("ShaderNodeTexEnvironment")
    env.image = bpy.data.images.load(str(AUTHORED / "overcast.hdr"))
    world.node_tree.links.new(env.outputs["Color"], world.node_tree.nodes["Background"].inputs["Color"])
    sun = bpy.data.lights.new("key", "SUN")
    sun.energy = 0.85 * math.pi
    key = bpy.data.objects.new("key", sun)
    scene.collection.objects.link(key)
    # Light from the front-left and above, as the key does on a card seen
    # from the basin (approximately: the bake is the same for every card).
    key.rotation_euler = (math.radians(50), 0, math.radians(-35))
    mat = vertex_material()
    cam_data = bpy.data.cameras.new("ortho")
    cam_data.type = "ORTHO"
    cam = bpy.data.objects.new("ortho", cam_data)
    scene.collection.objects.link(cam)
    scene.camera = cam
    cells = []
    for name in TREES:
        src = bpy.data.objects[f"environment:row:{name}"]
        obj = bpy.data.objects.new(f"atlas-{name}", src.data)
        scene.collection.objects.link(obj)
        obj.data.materials.clear()
        obj.data.materials.append(mat)
        obj.location = (0, 0, 0)
        for other in scene.objects:
            if other.type == "MESH":
                other.hide_render = other is not obj
        xs = [v.co.x for v in obj.data.vertices]
        zs = [v.co.z for v in obj.data.vertices]
        w = max(xs) - min(xs)
        h = max(zs) - min(zs)
        cx, cz = (max(xs) + min(xs)) / 2, (max(zs) + min(zs)) / 2
        cam_data.ortho_scale = max(w, h)
        scene.render.resolution_x = max(8, round(w * PX_PER_M))
        scene.render.resolution_y = max(8, round(h * PX_PER_M))
        cam_data.sensor_fit = "AUTO"
        # Camera on -Y looking toward +Y (Blender), i.e. the card's front.
        cam.location = (cx, -60.0, cz)
        cam.rotation_euler = (math.pi / 2, 0, 0)
        path = out / f"cell-{name}.png"
        scene.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)
        cells.append({"name": name, "path": path, "w": w, "h": h, "base": min(zs)})
        obj.hide_render = True
    return cells


def pack(cells, out):
    imgs = []
    for c in cells:
        img = bpy.data.images.load(str(c["path"]))
        w, h = img.size
        px = np.empty(w * h * 4, dtype=np.float32)
        img.pixels.foreach_get(px)
        imgs.append(px.reshape(h, w, 4)[::-1])  # row 0 = top
    height = max(i.shape[0] for i in imgs)
    width = sum(i.shape[1] + 4 for i in imgs)
    atlas = np.zeros((height, width, 4), dtype=np.float32)
    x = 0
    for c, img in zip(cells, imgs):
        h, w = img.shape[:2]
        atlas[height - h:, x:x + w] = img  # bottom-aligned
        c.update(u0=x / width, u1=(x + w) / width, v0=0.0, v1=h / height)
        x += w + 4
    # Bleed colour into transparent texels so mipmaps do not darken edges.
    rgb, a = atlas[..., :3], atlas[..., 3:]
    filled = a[..., 0] > 0.5
    for _ in range(12):
        shifted = [np.roll(rgb, s, axis=ax) for ax in (0, 1) for s in (-1, 1)]
        masks = [np.roll(filled, s, axis=ax) for ax in (0, 1) for s in (-1, 1)]
        acc = sum(np.where(m[..., None], v, 0) for v, m in zip(shifted, masks))
        cnt = sum(m.astype(np.float32) for m in masks)[..., None]
        grow = (~filled) & (cnt[..., 0] > 0)
        rgb[grow] = (acc / np.maximum(cnt, 1))[grow]
        filled = filled | grow
    img = bpy.data.images.new("atlas", width, height, alpha=True)
    img.pixels.foreach_set(atlas[::-1].ravel())
    img.filepath_raw = str(out / "atlas.png")
    img.file_format = "PNG"
    img.save()
    return width, height


def scatter(root, cells, poplar=0.08):
    deps = bpy.context.evaluated_depsgraph_get()
    terrain = BVHTree.FromObject(bpy.data.objects["environment:row:terrain"], deps)
    far = BVHTree.FromObject(bpy.data.objects["environment:row:far-bank"], deps)
    rng = random.Random(SEED)
    cards = []
    # The far bank is a ridge band near r 236-300 with a steep skirt beyond
    # (vertical rays hit it only there), and its faces are wound for Qt, so
    # its normals point down in Blender: the slope test uses |normal.z|.
    rings = [("woodland", terrain, 112.0, 200.0, 1600, 0.52),
             ("far", far, 238.0, 300.0, 5000, 0.50)]
    for ring, tree, r0, r1, tries, threshold in rings:
        for _ in range(tries):
            a = rng.uniform(0, 2 * math.pi)
            r = math.sqrt(rng.uniform(r0 * r0, r1 * r1))
            x, y = r * math.cos(a), r * math.sin(a)  # Blender x, y
            wood = noise.noise(Vector((x / 70.0, y / 70.0, 3.1))) * 0.5 + 0.5
            if wood < threshold:
                continue
            loc, normal, _, _ = tree.ray_cast(Vector((x, y, 400.0)), Vector((0, 0, -1)))
            if loc is None or loc.z < 0.3:
                continue
            if abs(normal.z) < 0.82:  # steep slopes stay open
                continue
            pick = rng.random()
            # Conifers 22 %, poplars `poplar` (tall columns read as odd
            # spikes above the canopy when they are frequent), broadleaf the rest.
            rest = 0.22 + poplar
            idx = 2 if pick < 0.22 else 3 if pick < rest else (0 if pick < rest + (1 - rest) / 2 else 1)
            c = cells[idx]
            s = rng.uniform(0.8, 1.35)
            tint = rng.uniform(0.82, 1.08)
            warm = rng.uniform(-0.04, 0.04)
            p = loc
            cards.append({"ring": ring, "variant": idx,
                          "position": [round(p.x, 3), round(p.z - 0.4, 3), round(-p.y, 3)],
                          "yaw": round(math.degrees(math.atan2(-p.x, p.y)), 2),
                          "w": round(c["w"] * s, 3), "h": round(c["h"] * s, 3),
                          "color": [round(min(1, tint + warm), 3), round(min(1, tint), 3),
                                    round(min(1, tint - warm), 3)]})
    return cards


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--poplar", type=float, default=0.08, help="share of poplar cards")
    parser.add_argument("--scatter-only", action="store_true",
                        help="keep the rendered atlas and cells in --output; only re-scatter")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    args.output.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    root = load_environment()
    if args.scatter_only:
        old = json.loads((args.output / "cards.json").read_text())
        cells, (width, height) = old["cells"], old["atlas"]
    else:
        cells = render_atlas(args.output)
        width, height = pack(cells, args.output)
    cards = scatter(root, cells, args.poplar)
    for c in cells:
        c["path"] = str(c["path"])
    (args.output / "cards.json").write_text(json.dumps({"atlas": [width, height], "cells": cells,
                                                         "cards": cards}, indent=0))
    counts = {}
    for card in cards:
        counts[card["ring"]] = counts.get(card["ring"], 0) + 1
    print("IMPOSTORS", json.dumps({"atlas": [width, height], "cards": counts,
                                   "cells": [(c["name"], round(c["w"], 2), round(c["h"], 2)) for c in cells]}))


main()
