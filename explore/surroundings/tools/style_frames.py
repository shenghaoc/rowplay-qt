# SPDX-License-Identifier: GPL-3.0-or-later
"""Style frames: the chase camera on the committed set, with the changes this
exploration proposes, rendered in Cycles as a target look.

Builds the scene with tools/blender/review_environment.py (the committed
environment and dressing with the QML-equivalent materials), then changes:
  * the sky: explore/surroundings/tools/sky.py's procedural cloud world;
  * the fog: horizon-matched haze (near 10, far 700, curve 0.6, density 0.75);
  * the water: glossy (roughness 0.07, IOR 1.33) and reflecting the set;
  * the banks: the wet band of shaders/land.frag;
  * the key light: soft shadows (as High/Ultra), plus lit windows at blue hour;
  * the tree lines: real tree variants at the impostor card positions
    (build/impostors/cards.json), plus stronger per-plant tint variation.
Nothing is written outside --output.

    blender -b --factory-startup -P explore/surroundings/tools/style_frames.py -- \\
        --output explore/surroundings/renders/style --frames light:approved,light:lap625,dark:lap875
"""

import argparse
import json
import math
from pathlib import Path
import random
import sys

import bpy

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "tools/blender"))
sys.path.insert(0, str(HERE))
import review_environment as rv  # noqa: E402
import sky as xsky  # noqa: E402

HAZE = {"near": 10.0, "far": 700.0, "curve": 0.6, "density": 0.75}
HORIZON = {"light": "#d8dddc", "dark": "#c2bec9"}
POSITIONS = {"approved": rv.FRAME_METRES, **{f"lap{m:03d}": float(m) for m in range(0, 1000, 125)}}


def hazed(mat, scheme):
    """Qt's depth fog with the haze settings: density * smoothstep^curve."""
    nt = mat.node_tree
    out = next(n for n in nt.nodes if n.type == "OUTPUT_MATERIAL")
    link = out.inputs["Surface"].links[0]
    shader = link.from_socket
    nt.links.remove(link)
    cam = nt.nodes.new("ShaderNodeCameraData")
    ramp = nt.nodes.new("ShaderNodeMapRange")
    ramp.interpolation_type = "SMOOTHSTEP"
    ramp.inputs["From Min"].default_value = HAZE["near"]
    ramp.inputs["From Max"].default_value = HAZE["far"]
    nt.links.new(cam.outputs["View Distance"], ramp.inputs["Value"])
    curve = nt.nodes.new("ShaderNodeMath")
    curve.operation = "POWER"
    curve.inputs[1].default_value = HAZE["curve"]
    nt.links.new(ramp.outputs["Result"], curve.inputs[0])
    amount = nt.nodes.new("ShaderNodeMath")
    amount.operation = "MULTIPLY"
    amount.inputs[1].default_value = HAZE["density"]
    nt.links.new(curve.outputs[0], amount.inputs[0])
    fog = nt.nodes.new("ShaderNodeEmission")
    fog.inputs["Color"].default_value = rv.linear(HORIZON[scheme])
    mix = nt.nodes.new("ShaderNodeMixShader")
    nt.links.new(amount.outputs[0], mix.inputs["Fac"])
    nt.links.new(shader, mix.inputs[1])
    nt.links.new(fog.outputs[0], mix.inputs[2])
    nt.links.new(mix.outputs[0], out.inputs["Surface"])


def wet_band(mat):
    """land.frag's wet band: darker, glossier within 0.45 m of the water."""
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    base_link = bsdf.inputs["Base Color"].links[0]
    colour = base_link.from_socket
    geo = nt.nodes.new("ShaderNodeNewGeometry")
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    nt.links.new(geo.outputs["Position"], sep.inputs[0])
    ramp = nt.nodes.new("ShaderNodeMapRange")
    ramp.interpolation_type = "SMOOTHSTEP"
    ramp.inputs["From Min"].default_value = 0.03
    ramp.inputs["From Max"].default_value = 0.45
    ramp.inputs["To Min"].default_value = 1.0  # wet at the water
    ramp.inputs["To Max"].default_value = 0.0
    nt.links.new(sep.outputs["Z"], ramp.inputs["Value"])
    dark = nt.nodes.new("ShaderNodeMix")
    dark.data_type, dark.blend_type = "RGBA", "MULTIPLY"
    nt.links.new(ramp.outputs["Result"], dark.inputs["Factor"])
    nt.links.new(colour, dark.inputs["A"])
    dark.inputs["B"].default_value = (0.58, 0.58, 0.58, 1.0)
    nt.links.remove(base_link)
    nt.links.new(dark.outputs["Result"], bsdf.inputs["Base Color"])
    rough = nt.nodes.new("ShaderNodeMapRange")
    nt.links.new(ramp.outputs["Result"], rough.inputs["Value"])
    rough.inputs["To Min"].default_value = 0.95
    rough.inputs["To Max"].default_value = 0.45
    nt.links.new(rough.outputs["Result"], bsdf.inputs["Roughness"])


def glossy_water():
    mat = bpy.data.materials["water-review"]
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = rv.linear("#33464a")
    bsdf.inputs["Roughness"].default_value = 0.07
    bsdf.inputs["Metallic"].default_value = 0.0
    bsdf.inputs["IOR"].default_value = 1.33
    bsdf.inputs["Specular IOR Level"].default_value = 0.5
    for node in mat.node_tree.nodes:
        if node.type == "NORMAL_MAP":
            node.inputs["Strength"].default_value = 0.22
    for obj in bpy.context.scene.objects:
        obj.visible_glossy = True


def lit_windows(scheme):
    if scheme != "dark":
        return
    bsdf = bpy.data.materials["review-glass"].node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Emission Color"].default_value = (1.0, 0.62, 0.32, 1.0)
    bsdf.inputs["Emission Strength"].default_value = 2.5


def tree_lines(cards_path, scheme):
    data = json.loads(cards_path.read_text())
    canopy = bpy.data.materials["review-canopy"]
    meshes = [bpy.data.objects[f"environment:row:{c['name']}"].data for c in data["cells"]]
    coll = bpy.data.collections.new("style-tree-lines")
    bpy.context.scene.collection.children.link(coll)
    rng = random.Random(7)
    for i, card in enumerate(data["cards"]):
        cell = data["cells"][card["variant"]]
        obj = bpy.data.objects.new(f"tree-line-{i}", meshes[card["variant"]])
        obj.location = rv.gl(card["position"])
        obj.rotation_euler = (0.0, 0.0, rng.uniform(0, 2 * math.pi))
        s = card["h"] / cell["h"]
        obj.scale = (s, s, s)
        r, g, b = card["color"]
        obj.color = (r, g, b, 1.0)
        coll.objects.link(obj)
    for mesh in meshes:  # rv.environment() gave the shared meshes the canopy
        if not mesh.materials:
            mesh.materials.append(canopy)
    return len(data["cards"])


def plant_tints():
    """Wider per-plant tint spread than vegetation.json's near-white colours."""
    rng = random.Random(11)
    for obj in bpy.data.objects:
        if obj.type != "MESH" or not obj.users_collection:
            continue
        if not any(c.name.startswith("vegetation-") and c.name != "vegetation-variants"
                   for c in obj.users_collection):
            continue
        v = rng.uniform(0.78, 1.08)
        warm = rng.uniform(-0.06, 0.08)
        r, g, b, a = obj.color
        obj.color = (min(1, r * (v + warm)), min(1, g * v), min(1, b * (v - warm * 0.8)), a)


def setup_render(samples, width, height):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    try:
        prefs.compute_device_type = "METAL"
        prefs.get_devices()
        for d in prefs.devices:
            d.use = True
        scene.cycles.device = "GPU"
    except Exception as error:  # CPU fallback is still correct, only slower
        print("STYLE gpu unavailable:", error)
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 6
    scene.cycles.glossy_bounces = 3
    scene.cycles.seed = 20261203
    scene.view_settings.view_transform = "AgX"
    scene.render.image_settings.file_format = "PNG"
    scene.render.resolution_x, scene.render.resolution_y = width, height


def build(scheme, cards):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    rv.fogged = hazed
    rig = rv.place_shell(scheme)
    rv.dressing(scheme)
    rv.buoys_and_water(scheme)
    rv.environment(scheme)
    rv.lighting(scheme)
    wet_band(bpy.data.materials["review-land"])
    glossy_water()
    lit_windows(scheme)
    plant_tints()
    n = tree_lines(cards, scheme) if cards.exists() else 0
    scene = bpy.context.scene
    scene.world = xsky.build_world(scheme)
    key = bpy.data.objects["key"]
    key.data.use_shadow = True
    key.data.angle = math.radians(9.0)
    return rig, n


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--frames", default="light:approved,light:lap625,dark:lap875")
    parser.add_argument("--samples", type=int, default=96)
    parser.add_argument("--width", type=int, default=1920)
    parser.add_argument("--height", type=int, default=1080)
    parser.add_argument("--cards", type=Path, default=HERE.parent / "build/impostors/cards.json")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    args.output.mkdir(parents=True, exist_ok=True)
    built = None
    for item in args.frames.split(","):
        scheme, pos = item.split(":")
        if built != scheme:
            rig, n = build(scheme, args.cards)
            setup_render(args.samples, args.width, args.height)
            built = scheme
            print("STYLE built", scheme, "tree-line trees", n)
        metres = POSITIONS[pos]
        rv.place_rig(rig, metres)
        eye, target = rv.chase(metres)
        rv.camera(f"chase-{pos}", eye, target, (args.width, args.height))
        rv.render(args.output / f"style-{scheme}-{pos}.png")
        print("STYLE rendered", scheme, pos)


if __name__ == "__main__":
    main()
