# SPDX-License-Identifier: GPL-3.0-or-later
"""Blender review and style frames for the rowing venue (exploration only).

Builds one scene from a dressing and an environment source (the committed
files or the exploration's scratch copies), adds the far bank's cards from
their instance tables, a water plane, the Direction C sky as a world
gradient and the key light from the app's own sun offset, and renders the
views given as Qt camera poses (position, aim, vertical field of view), the
same numbers the capture harness logs (`XFRAME`).

    blender -b --factory-startup --python-exit-code 1 \
        -P explore/venue/tools/review.py -- \
        --dressing assets/replay/authored/rowing-dressing.blend \
        --environment assets/replay/authored/rowing-environment.blend \
        --cards assets/replay/authored \
        --views explore/venue/notes/views.json --out C:/abs/renders/base \
        --engine cycles --samples 64 --res 1600x900 --tier 3

Qt axes are converted to Blender axes: (x, y, z) -> (x, -z, y).
"""

import argparse
import json
import math
from pathlib import Path
import re
import sys

import bpy
from mathutils import Vector

CLASS_LOOK = {
    # class: (roughness, specular, metallic), as RowingDressing.qml and
    # RowingEnvironment.qml declare them.
    "paint": (0.6, 0.35, 0.0),
    "timber": (0.85, 0.2, 0.0),
    "metal": (0.42, 0.6, 0.45),
    "glass": (0.12, 1.0, 0.0),
    "float": (0.7, 0.2, 0.0),
    "ground": (0.95, 0.2, 0.0),
    "land": (0.95, 0.2, 0.0),
    "far": (1.0, 0.1, 0.0),
    "canopy": (0.85, 0.25, 0.0),
    "reeds": (0.8, 0.25, 0.0),
}
SKY = {
    "light": {"zenith": "#e1e7eb", "horizon": "#ccd0cf", "ground": "#747d7c", "tint": "#ffffff",
              "fog": "#d9dddc", "radiance": 1.15},
    "dark": {"zenith": "#7e96b9", "horizon": "#aeb9cc", "ground": "#424e61", "tint": "#b3bfde",
             "fog": "#c4bdc7", "radiance": 1.15},
}


def srgb(hex_colour):
    out = []
    for i in (1, 3, 5):
        c = int(hex_colour[i:i + 2], 16) / 255
        out.append(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4)
    return out


def qt_to_blender(v):
    return Vector((v[0], -v[2], v[1]))


def append_collection(path, name):
    with bpy.data.libraries.load(str(path), link=False) as (src, dst):
        dst.collections = [name]
    col = bpy.data.collections[name] if name in bpy.data.collections else dst.collections[0]
    bpy.context.scene.collection.children.link(col)
    return col


def look_material(name, cls, tint, water_band=False):
    rough, spec, metal = CLASS_LOOK[cls]
    mat = bpy.data.materials.new(f"review-{name}")
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    bsdf = nodes["Principled BSDF"]
    attr = nodes.new("ShaderNodeAttribute")
    attr.attribute_name = "Col"
    obj = nodes.new("ShaderNodeObjectInfo")
    mul = nodes.new("ShaderNodeMix")
    mul.data_type = "RGBA"
    mul.blend_type = "MULTIPLY"
    mul.inputs["Factor"].default_value = 1.0
    links.new(attr.outputs["Color"], mul.inputs["A"])
    links.new(obj.outputs["Color"], mul.inputs["B"])
    tint_node = nodes.new("ShaderNodeMix")
    tint_node.data_type = "RGBA"
    tint_node.blend_type = "MULTIPLY"
    tint_node.inputs["Factor"].default_value = 1.0
    links.new(mul.outputs["Result"], tint_node.inputs["A"])
    tint_node.inputs["B"].default_value = (*srgb(tint), 1.0)
    colour = tint_node.outputs["Result"]
    if water_band:
        # RowingLandMaterial: below 0.45 m above the water the land is 0.6
        # of its colour, roughness 0.45, specular 0.5.
        geo = nodes.new("ShaderNodeNewGeometry")
        sep = nodes.new("ShaderNodeSeparateXYZ")
        links.new(geo.outputs["Position"], sep.inputs["Vector"])
        band = nodes.new("ShaderNodeMapRange")
        band.inputs["From Min"].default_value = 0.0
        band.inputs["From Max"].default_value = 0.45
        band.inputs["To Min"].default_value = 1.0
        band.inputs["To Max"].default_value = 0.0
        links.new(sep.outputs["Z"], band.inputs["Value"])
        dark = nodes.new("ShaderNodeMix")
        dark.data_type = "RGBA"
        dark.blend_type = "MULTIPLY"
        links.new(band.outputs["Result"], dark.inputs["Factor"])
        links.new(colour, dark.inputs["A"])
        dark.inputs["B"].default_value = (0.6, 0.6, 0.6, 1.0)
        colour = dark.outputs["Result"]
        r = nodes.new("ShaderNodeMapRange")
        r.inputs["To Min"].default_value = rough
        r.inputs["To Max"].default_value = 0.45
        links.new(band.outputs["Result"], r.inputs["Value"])
        links.new(r.outputs["Result"], bsdf.inputs["Roughness"])
    else:
        bsdf.inputs["Roughness"].default_value = rough
    links.new(colour, bsdf.inputs["Base Color"])
    bsdf.inputs["Specular IOR Level"].default_value = spec
    bsdf.inputs["Metallic"].default_value = metal
    return mat


def card_material(path, tint):
    mat = bpy.data.materials.new(f"review-card-{path.stem}")
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    bsdf = nodes["Principled BSDF"]
    tex = nodes.new("ShaderNodeTexImage")
    tex.image = bpy.data.images.load(str(path))
    tex.interpolation = "Linear"
    tex.extension = "CLIP"
    mul = nodes.new("ShaderNodeMix")
    mul.data_type = "RGBA"
    mul.blend_type = "MULTIPLY"
    mul.inputs["Factor"].default_value = 1.0
    links.new(tex.outputs["Color"], mul.inputs["A"])
    mul.inputs["B"].default_value = (*srgb(tint), 1.0)
    links.new(mul.outputs["Result"], bsdf.inputs["Base Color"])
    clip = nodes.new("ShaderNodeMath")
    clip.operation = "GREATER_THAN"
    clip.inputs[1].default_value = 0.5
    links.new(tex.outputs["Alpha"], clip.inputs[0])
    links.new(clip.outputs["Value"], bsdf.inputs["Alpha"])
    bsdf.inputs["Roughness"].default_value = 0.85
    bsdf.inputs["Specular IOR Level"].default_value = 0.25
    return mat


def add_cards(folder, tint):
    """The far bank's cards: Qt's 100-unit #Rectangle per row, scaled."""
    row = re.compile(r'position="([^"]+)" scale="([^"]+)" eulerRotation="([^"]+)"[^>]*?(?:tier="(\d)")?')
    for xml in sorted((folder / "instances").glob("impostor-*.xml")):
        variant = xml.stem[len("impostor-"):]
        png = folder / f"impostor-{variant}.png"
        mat = card_material(png, tint)
        mesh = bpy.data.meshes.new(f"card-{variant}")
        mesh.from_pydata([(-50, 0, -50), (50, 0, -50), (50, 0, 50), (-50, 0, 50)], [], [(0, 1, 2, 3)])
        uv = mesh.uv_layers.new()
        for loop, value in zip(mesh.loops, [(0, 0), (1, 0), (1, 1), (0, 1)]):
            uv.data[loop.index].uv = value
        mesh.materials.append(mat)
        for line in xml.read_text(encoding="utf-8").splitlines():
            if "<Instance " not in line:
                continue
            pos = [float(v) for v in re.search(r'position="([^"]+)"', line).group(1).split()]
            scale = [float(v) for v in re.search(r'scale="([^"]+)"', line).group(1).split()]
            rot = [float(v) for v in re.search(r'eulerRotation="([^"]+)"', line).group(1).split()]
            obj = bpy.data.objects.new(f"card-{variant}", mesh)
            obj.location = qt_to_blender(pos)
            # Qt's Rectangle lies in its XY plane facing +Z; turned by Y.
            obj.rotation_euler = (0, 0, math.radians(rot[1]))
            obj.scale = (scale[0], 1, scale[1])
            bpy.context.scene.collection.objects.link(obj)


def build_world(scheme):
    sky = SKY[scheme]
    world = bpy.data.worlds.new("review-sky")
    bpy.context.scene.world = world
    world.use_nodes = True
    nodes, links = world.node_tree.nodes, world.node_tree.links
    bg = nodes["Background"]
    coord = nodes.new("ShaderNodeTexCoord")
    sep = nodes.new("ShaderNodeSeparateXYZ")
    links.new(coord.outputs["Generated"], sep.inputs["Vector"])
    ramp = nodes.new("ShaderNodeValToRGB")
    # z from -1 to 1 mapped to 0..1: ground below, horizon at 0.5, zenith up.
    m = nodes.new("ShaderNodeMapRange")
    m.inputs["From Min"].default_value = -1.0
    m.inputs["From Max"].default_value = 1.0
    links.new(sep.outputs["Z"], m.inputs["Value"])
    links.new(m.outputs["Result"], ramp.inputs["Fac"])
    els = ramp.color_ramp.elements
    els[0].position = 0.40
    els[0].color = (*srgb(sky["ground"]), 1)
    els[1].position = 0.75
    els[1].color = (*srgb(sky["zenith"]), 1)
    mid = els.new(0.5)
    mid.color = (*srgb(sky["horizon"]), 1)
    links.new(ramp.outputs["Color"], bg.inputs["Color"])
    bg.inputs["Strength"].default_value = sky["radiance"]


def add_water():
    mesh = bpy.data.meshes.new("review-water")
    n = 96
    verts = [(0, 0, 0)] + [(1500 * math.cos(2 * math.pi * i / n), 1500 * math.sin(2 * math.pi * i / n), 0)
                           for i in range(n)]
    faces = [(0, 1 + i, 1 + (i + 1) % n) for i in range(n)]
    mesh.from_pydata(verts, [], faces)
    mat = bpy.data.materials.new("review-water")
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*srgb("#33464a"), 1)
    bsdf.inputs["Roughness"].default_value = 0.07
    bsdf.inputs["IOR"].default_value = 1.33
    mesh.materials.append(mat)
    obj = bpy.data.objects.new("review-water", mesh)
    bpy.context.scene.collection.objects.link(obj)


def main():
    argv = sys.argv[sys.argv.index("--") + 1:]
    p = argparse.ArgumentParser()
    p.add_argument("--dressing", required=True)
    p.add_argument("--environment", required=True)
    p.add_argument("--cards", default="")
    p.add_argument("--views", required=True)
    p.add_argument("--only", default="")
    p.add_argument("--out", required=True)
    p.add_argument("--engine", default="eevee")
    p.add_argument("--samples", type=int, default=32)
    p.add_argument("--res", default="1600x900")
    p.add_argument("--tier", type=int, default=3)
    p.add_argument("--scheme", default="light")
    p.add_argument("--gpu", action="store_true")
    args = p.parse_args(argv)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    sky = SKY[args.scheme]
    tiers = ["low", "medium", "high", "ultra"]
    dressing = append_collection(Path(args.dressing).resolve(), "rowplay-dressing")
    environment = append_collection(Path(args.environment).resolve(), "rowplay-environment")
    for col_name in ["furniture-variants", "vegetation-variants"] + \
            [f"furniture-{t}" for t in tiers[args.tier + 1:]] + [f"vegetation-{t}" for t in tiers[args.tier + 1:]]:
        col = bpy.data.collections.get(col_name)
        if col:
            col.hide_render = True
    land_parts = {"environment:row:terrain": "land", "environment:row:far-bank": "far",
                  "environment:row:woodland": "canopy"}
    cache = {}
    for obj in scene.objects:
        if obj.type != "MESH":
            continue
        name = obj.data.name
        if name.startswith("environment:row:"):
            cls = land_parts.get(name, "reeds" if name.endswith("reeds") else "canopy")
            key = (cls, cls == "land")
            if key not in cache:
                cache[key] = look_material(cls, cls, sky["tint"], water_band=cls == "land")
            obj.data.materials.clear()
            obj.data.materials.append(cache[key])
        elif name.startswith("dressing:row:"):
            for slot in obj.material_slots:
                cls = slot.material.name.split(".")[0] if slot.material else "paint"
                if cls not in CLASS_LOOK:
                    cls = "paint"
                key = (cls, cls == "ground")
                if key not in cache:
                    cache[key] = look_material(cls, cls, sky["tint"], water_band=cls == "ground")
                slot.material = cache[key]
    if args.cards:
        add_cards(Path(args.cards).resolve(), sky["tint"])
    add_water()
    build_world(args.scheme)
    views = json.loads(Path(args.views).read_text(encoding="utf-8"))
    if args.only:
        keep = set(args.only.split(","))
        views = [v for v in views if v["name"] in keep]
    sun_qt = Vector(views[0].get("sun", [30, 40, -20]))
    target_qt = Vector((0, views[0].get("sunTarget", 0), 0))
    direction = qt_to_blender(target_qt - sun_qt).normalized()
    light = bpy.data.lights.new("review-key", "SUN")
    light.energy = 2.2 if args.scheme == "light" else 1.0
    light.angle = math.radians(12)
    light.color = srgb("#f3f1ea" if args.scheme == "light" else "#bbcde5")
    key = bpy.data.objects.new("review-key", light)
    key.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(key)
    w, h = (int(v) for v in args.res.split("x"))
    scene.render.resolution_x, scene.render.resolution_y = w, h
    scene.render.resolution_percentage = 100
    scene.view_settings.view_transform = "AgX"
    if args.engine == "cycles":
        scene.render.engine = "CYCLES"
        scene.cycles.samples = args.samples
        scene.cycles.use_denoising = True
        if args.gpu:
            prefs = bpy.context.preferences.addons["cycles"].preferences
            for kind in ("OPTIX", "CUDA"):
                try:
                    prefs.compute_device_type = kind
                    prefs.get_devices()
                    if any(d.type == kind for d in prefs.devices):
                        for d in prefs.devices:
                            d.use = d.type == kind
                        scene.cycles.device = "GPU"
                        break
                except TypeError:
                    continue
    else:
        scene.render.engine = "BLENDER_EEVEE"
        scene.eevee.taa_render_samples = args.samples
    scene.render.film_transparent = False
    out = Path(args.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    cam_data = bpy.data.cameras.new("review-camera")
    cam = bpy.data.objects.new("review-camera", cam_data)
    scene.collection.objects.link(cam)
    scene.camera = cam
    cam_data.clip_start = 0.1
    cam_data.clip_end = 3000
    cam_data.sensor_fit = "VERTICAL"
    for view in views:
        position = qt_to_blender(view["camera"])
        aim = qt_to_blender(view["aim"])
        cam.location = position
        cam.rotation_euler = (aim - position).to_track_quat("-Z", "Y").to_euler()
        cam_data.angle_y = math.radians(view["fov"])
        scene.render.filepath = str(out / f"{view['name']}.png")
        if view is views[0]:
            dg = bpy.context.evaluated_depsgraph_get()
            print("DEPSGRAPH objects", len([o for o in dg.objects]), "camera", tuple(cam.location), tuple(cam.rotation_euler))
        bpy.ops.render.render(write_still=True)
        print("RENDERED", view["name"])


main()
