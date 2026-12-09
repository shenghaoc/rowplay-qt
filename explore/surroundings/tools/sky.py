# SPDX-License-Identifier: GPL-3.0-or-later
"""Exploration sky: the authored gradient plus procedural cloud structure.

Blender world nodes only (noise textures on a cloud plane, an elevation
gradient and a broad glow toward the key light's azimuth); no image input.
Renders an equirectangular linear HDR at --width x width/2 and saves the same
pixels as a float32 .npy for tools/skybox.py.

    blender -b --factory-startup -P explore/surroundings/tools/sky.py -- \\
        --output explore/surroundings/build/sky --scheme light --width 4096

The scheme palettes start from tools/blender/build_all.py's sky() ramp
(ground / horizon / zenith, strength 1.15) so the mean radiance, and with it
the scene's exposure, stays close to the committed probes.
"""

import argparse
import math
from pathlib import Path
import sys

import bpy
import numpy as np

SEED = 20261203
# The web's key light offset (review_environment.SUN_OFFSET), Qt (x, y, z).
SUN_OFFSET = (-22.0, 18.0, 14.0)


def linear(hex_colour):
    values = [int(hex_colour[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    return tuple(v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4 for v in values)


class Graph:
    """Small helper over a node tree: every call returns an output socket."""

    def __init__(self, tree):
        self.nodes, self.links = tree.nodes, tree.links

    def node(self, kind, **props):
        n = self.nodes.new(kind)
        for k, v in props.items():
            setattr(n, k, v)
        return n

    def link(self, a, b):
        self.links.new(a, b)

    def math(self, op, a, b=None, c=None, clamp=False):
        n = self.node("ShaderNodeMath", operation=op, use_clamp=clamp)
        for i, v in enumerate((a, b, c)):
            if v is None:
                continue
            if isinstance(v, (int, float)):
                n.inputs[i].default_value = v
            else:
                self.link(v, n.inputs[i])
        return n.outputs[0]

    def smooth(self, value, lo, hi):
        n = self.node("ShaderNodeMapRange", interpolation_type="SMOOTHSTEP", clamp=True)
        self.link(value, n.inputs["Value"])
        n.inputs["From Min"].default_value = lo
        n.inputs["From Max"].default_value = hi
        return n.outputs["Result"]

    def mix(self, factor, a, b):
        n = self.node("ShaderNodeMix", data_type="RGBA", blend_type="MIX", clamp_factor=True)
        if isinstance(factor, (int, float)):
            n.inputs["Factor"].default_value = factor
        else:
            self.link(factor, n.inputs["Factor"])
        for socket, v in ((n.inputs["A"], a), (n.inputs["B"], b)):
            if isinstance(v, tuple):
                socket.default_value = v + (1.0,) if len(v) == 3 else v
            else:
                self.link(v, socket)
        return n.outputs["Result"]

    def scale(self, colour, value):
        n = self.node("ShaderNodeMix", data_type="RGBA", blend_type="MULTIPLY", clamp_factor=True)
        n.inputs["Factor"].default_value = 1.0
        self.link(colour, n.inputs["A"])
        if isinstance(value, (int, float)):
            n.inputs["B"].default_value = (value, value, value, 1.0)
        else:
            comb = self.node("ShaderNodeCombineColor")
            for i in range(3):
                self.link(value, comb.inputs[i])
            self.link(comb.outputs[0], n.inputs["B"])
        return n.outputs["Result"]

    def noise(self, vector, scale, detail, roughness, distortion=0.0, w=0.0):
        n = self.node("ShaderNodeTexNoise", noise_dimensions="4D")
        self.link(vector, n.inputs["Vector"])
        n.inputs["W"].default_value = w
        n.inputs["Scale"].default_value = scale
        n.inputs["Detail"].default_value = detail
        n.inputs["Roughness"].default_value = roughness
        n.inputs["Distortion"].default_value = distortion
        return n.outputs["Fac"]


def build_world(scheme):
    world = bpy.data.worlds.new(f"explore-sky-{scheme}")
    world.use_nodes = True
    g = Graph(world.node_tree)
    coord = g.node("ShaderNodeTexCoord")
    sep = g.node("ShaderNodeSeparateXYZ")
    g.link(coord.outputs["Normal"], sep.inputs[0])
    dx, dy, dz = sep.outputs[0], sep.outputs[1], sep.outputs[2]
    if scheme == "debug":
        # Direction-coded: R, G, B = 0.5 + 0.5 * Blender x, y, z.
        comb = g.node("ShaderNodeCombineColor")
        for i, d in enumerate((dx, dy, dz)):
            g.link(g.math("MULTIPLY_ADD", d, 0.5, 0.5), comb.inputs[i])
        g.link(comb.outputs[0], world.node_tree.nodes["Background"].inputs["Color"])
        return world

    # Cloud plane: horizontal position in units of the cloud height,
    # flattened toward the horizon (the offset bounds the blow-up there).
    inv = g.math("DIVIDE", 1.0, g.math("ADD", g.math("MAXIMUM", dz, 0.0), 0.09))
    plane = g.node("ShaderNodeCombineXYZ")
    g.link(g.math("MULTIPLY", dx, inv), plane.inputs[0])
    g.link(g.math("MULTIPLY", dy, inv), plane.inputs[1])
    p = plane.outputs[0]

    # Direction to the key light (Qt -> Blender: (x, -z, y)), azimuth only.
    sx, sy = SUN_OFFSET[0], -SUN_OFFSET[2]
    norm = math.hypot(sx, sy)
    sx, sy = sx / norm, sy / norm
    horiz = g.math("SQRT", g.math("MAXIMUM", g.math("SUBTRACT", 1.0, g.math("MULTIPLY", dz, dz)), 1e-6))
    cos_az = g.math("DIVIDE", g.math("ADD", g.math("MULTIPLY", dx, sx), g.math("MULTIPLY", dy, sy)), horiz)
    toward = g.math("MULTIPLY", g.math("ADD", cos_az, 1.0), 0.5)  # 1 toward the key, 0 away

    above = g.smooth(dz, -0.02, 0.01)       # sky vs ground
    near_horizon = g.smooth(dz, 0.0, 0.22)  # clouds dissolve into haze below ~13 degrees

    if scheme == "light":
        ground, horizon, zenith = linear("#747d7c"), linear("#ccd0cf"), linear("#e1e7eb")
        # Elevation gradient as committed (ramp over z in [-1, 1]).
        base = g.mix(g.smooth(dz, 0.0, 1.0), horizon, zenith)
        # Stratocumulus overcast: thick bases darker, thin parts brighter.
        n1 = g.noise(p, 1.1, 7.0, 0.58, 0.35, w=SEED % 97)
        n2 = g.noise(p, 0.28, 2.0, 0.5, 0.0, w=SEED % 89 + 0.5)
        dens = g.smooth(g.math("ADD", n1, g.math("MULTIPLY", g.math("SUBTRACT", n2, 0.5), 0.6)), 0.34, 0.66)
        thick = g.scale(base, 0.80)
        thin = g.scale(base, 1.12)
        clouds = g.mix(dens, thin, thick)
        # A broad diffuse brightening where the sun sits behind the deck.
        glow = g.math("POWER", toward, 6.0)
        clouds = g.mix(g.math("MULTIPLY", glow, 0.18), clouds, g.scale(base, 1.25))
        sky = g.mix(near_horizon, base, clouds)
        ground_col = ground
    else:
        ground, horizon, zenith = linear("#424e61"), linear("#aeb9cc"), linear("#7e96b9")
        warm = linear("#e3b49a")      # afterglow toward the key's azimuth
        rose = linear("#b8a9c2")      # belt of Venus, away from it
        shadow = linear("#8d9ab3")    # earth shadow under the belt
        elev = g.smooth(dz, 0.0, 0.85)
        base = g.mix(elev, horizon, zenith)
        # Afterglow: low and toward the key light.
        glow = g.math("MULTIPLY", g.math("POWER", toward, 3.0), g.math("SUBTRACT", 1.0, g.smooth(dz, 0.0, 0.32)))
        base = g.mix(g.math("MULTIPLY", glow, 0.85), base, warm)
        # Belt of Venus and the earth shadow, away from it.
        away = g.math("POWER", g.math("SUBTRACT", 1.0, toward), 2.0)
        belt = g.math("MULTIPLY", g.math("MULTIPLY", g.smooth(dz, 0.05, 0.16),
                                         g.math("SUBTRACT", 1.0, g.smooth(dz, 0.2, 0.42))), away)
        base = g.mix(g.math("MULTIPLY", belt, 0.55), base, rose)
        low = g.math("MULTIPLY", g.math("SUBTRACT", 1.0, g.smooth(dz, 0.0, 0.07)), away)
        base = g.mix(g.math("MULTIPLY", low, 0.6), base, shadow)
        # Sparse, stretched high cloud: lit warm toward the key, slate away.
        stretch = g.node("ShaderNodeVectorMath", operation="MULTIPLY")
        g.link(p, stretch.inputs[0])
        stretch.inputs[1].default_value = (0.55, 1.9, 1.0)
        n1 = g.noise(stretch.outputs[0], 0.9, 6.0, 0.62, 0.25, w=SEED % 83)
        dens = g.math("MULTIPLY", g.smooth(n1, 0.52, 0.74), 0.85)
        lit = g.mix(toward, linear("#5e6a86"), linear("#d6a7a0"))
        clouds = g.mix(dens, base, lit)
        sky = g.mix(near_horizon, base, clouds)
        ground_col = ground
    ground_grad = g.mix(g.smooth(dz, -1.0, 0.0), ground_col, horizon)
    final = g.mix(above, ground_grad, sky)
    bg = world.node_tree.nodes["Background"]
    g.link(final, bg.inputs["Color"])
    bg.inputs["Strength"].default_value = 1.15
    return world


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--scheme", choices=("light", "dark", "debug"), default="light")
    parser.add_argument("--width", type=int, default=4096)
    parser.add_argument("--samples", type=int, default=16)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    args.output.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = args.samples
    scene.cycles.seed = SEED
    scene.cycles.use_denoising = False
    scene.render.resolution_x = args.width
    scene.render.resolution_y = args.width // 2
    scene.render.resolution_percentage = 100
    scene.world = build_world(args.scheme)
    cam_data = bpy.data.cameras.new("equirectangular")
    cam_data.type = "PANO"
    cam_data.panorama_type = "EQUIRECTANGULAR"
    cam = bpy.data.objects.new("equirectangular", cam_data)
    scene.collection.objects.link(cam)
    cam.rotation_euler = (math.pi / 2, 0, 0)  # as build_all.sky()
    scene.camera = cam
    scene.render.image_settings.file_format = "HDR"
    name = {"light": "overcast", "dark": "blue-hour", "debug": "debug"}[args.scheme]
    hdr = args.output / f"{name}-clouds.hdr"
    scene.render.filepath = str(hdr)
    bpy.ops.render.render(write_still=True)
    img = bpy.data.images.load(str(hdr))
    w, h = img.size
    pixels = np.empty(w * h * 4, dtype=np.float32)
    img.pixels.foreach_get(pixels)
    # Blender stores rows bottom-up, and this panorama's top image row is the
    # nadir (checked with --scheme debug), so the stored order already puts
    # the zenith in row 0 of the .npy.
    rgb = pixels.reshape(h, w, 4)[:, :, :3].copy()
    np.save(args.output / f"{name}-clouds.npy", rgb)
    if args.scheme == "debug":
        print("DEBUG centre", rgb[h // 2, w // 2].round(3).tolist(), "quarter", rgb[h // 2, w // 4].round(3).tolist(),
              "top", rgb[0, w // 2].round(3).tolist())
        return
    # Mean radiance over the upper hemisphere (solid-angle weighted) against
    # the committed source, so the exposure change is known.
    committed = bpy.data.images.load(str(Path(__file__).resolve().parents[3]
                                          / "assets/replay/authored" / f"{name}.hdr"))
    cw, ch = committed.size
    cpix = np.empty(cw * ch * 4, dtype=np.float32)
    committed.pixels.foreach_get(cpix)
    crgb = cpix.reshape(ch, cw, 4)[:, :, :3]

    def upper_mean(a):
        rows = a.shape[0]
        lat = (0.5 - (np.arange(rows) + 0.5) / rows) * math.pi
        weight = np.cos(lat) * (lat > 0)
        return (a.mean(axis=1) * weight[:, None]).sum(axis=0) / weight.sum()

    print("SKYMEAN", name, "new", upper_mean(rgb).round(4).tolist(),
          "committed", upper_mean(crgb).round(4).tolist())


if __name__ == "__main__":
    main()
