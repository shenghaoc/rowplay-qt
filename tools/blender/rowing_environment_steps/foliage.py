# SPDX-License-Identifier: GPL-3.0-or-later
"""Step 1: the foliage image of the rowing environment.

Each plant of the bank uses one image of 1,024 x 1,024 texels with alpha,
`rowing-foliage.png`. It has eight cells of 256 x 512 texels. Seven cells
show a branch, or a stand of reeds, made leaf by leaf from the CC0 leaf
photographs of ambientCG. The last cell has two strips of bark.

A branch grows from the bottom of its cell to the top, except the willow:
its shoots hang from the top.
"""
import math
import random
import zipfile
import io
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector

SIDE = 1024
# (column, row from the top) of each cell.
CELLS = {"willow-a": (0, 0), "willow-b": (1, 0), "birch": (2, 0), "poplar": (3, 0),
         "alder": (0, 1), "shrub": (1, 1), "reeds": (2, 1), "bark": (3, 1)}
# A cell is 1 unit wide and 2 units high in the file of the branches.
GUARD = 0.025
# The leaves of each photograph: (x0, x1, y0, y1) as shares of the image,
# y from the top, stem at the bottom. `up` is False where the stem is at the top.
LEAVES = {
    "LeafSet013": [(0.175, 0.275, 0.15, 0.82), (0.315, 0.425, 0.09, 0.88), (0.49, 0.60, 0.10, 0.88), (0.67, 0.79, 0.10, 0.85)],
    "LeafSet001": [(0.055, 0.25, 0.03, 0.47), (0.38, 0.53, 0.13, 0.37), (0.68, 0.87, 0.08, 0.47),
                   (0.06, 0.25, 0.55, 0.94), (0.39, 0.59, 0.54, 0.96), (0.71, 0.90, 0.56, 0.95)],
    "LeafSet004": [(0.10, 0.35, 0.03, 0.50), (0.36, 0.63, 0.03, 0.50), (0.64, 0.92, 0.05, 0.48), (0.66, 0.92, 0.54, 0.97)],
    "LeafSet024": [(0.03, 0.31, 0.0, 0.333), (0.37, 0.63, 0.0, 0.333), (0.70, 0.97, 0.0, 0.333),
                   (0.03, 0.30, 0.333, 0.667), (0.37, 0.63, 0.333, 0.667), (0.70, 0.96, 0.333, 0.667)],
    "Foliage001": [(0.03, 0.10, 0.08, 0.91), (0.14, 0.19, 0.05, 0.91), (0.19, 0.30, 0.06, 0.91), (0.33, 0.38, 0.08, 0.91),
                   (0.40, 0.50, 0.09, 0.91), (0.53, 0.59, 0.10, 0.91), (0.62, 0.71, 0.13, 0.91), (0.72, 0.79, 0.10, 0.91)],
}


def jpeg(cache, archive, name):
    """Loads one entry of a pinned ambientCG archive as an image."""
    with zipfile.ZipFile(cache / f"{archive}_1K-JPG.zip") as z:
        data = z.read(f"{archive}_1K-JPG_{name}.jpg")
    path = Path(bpy.app.tempdir) / f"{archive}_{name}.jpg"
    path.write_bytes(data)
    image = bpy.data.images.load(str(path))
    image.pack()
    image.colorspace_settings.name = "sRGB" if name == "Color" else "Non-Color"
    return image


class Spray:
    """One cell: leaf rectangles and twigs in the XY plane, with Z as the depth."""

    def __init__(self, cache, seed):
        self.cache, self.rng = cache, random.Random(seed)
        self.parts, self.materials = [], {}

    def material(self, key, build):
        if key not in self.materials:
            m = bpy.data.materials.new(key); m.use_nodes = True
            t = m.node_tree; t.nodes.clear()
            out = t.nodes.new("ShaderNodeOutputMaterial"); emit = t.nodes.new("ShaderNodeEmission")
            colour = t.nodes.new("ShaderNodeVertexColor"); colour.layer_name = "Col"
            build(t, emit, colour.outputs[0], out); self.materials[key] = m
        return self.materials[key]

    def leaf_material(self, source, saturation=1.0, tint=(1, 1, 1)):
        def build(t, emit, colour, out):
            def node(kind):
                n = t.nodes.new("ShaderNodeTexImage"); n.image = jpeg(self.cache, source, kind); return n.outputs[0]
            hue = t.nodes.new("ShaderNodeHueSaturation"); hue.inputs["Saturation"].default_value = saturation
            t.links.new(node("Color"), hue.inputs["Color"])
            mix = t.nodes.new("ShaderNodeMix"); mix.data_type = "RGBA"; mix.blend_type = "MULTIPLY"; mix.inputs[0].default_value = 1
            t.links.new(hue.outputs[0], mix.inputs[6]); t.links.new(colour, mix.inputs[7])
            t.links.new(mix.outputs[2], emit.inputs[0])
            clear = t.nodes.new("ShaderNodeBsdfTransparent"); cut = t.nodes.new("ShaderNodeMixShader")
            t.links.new(node("Opacity"), cut.inputs[0]); t.links.new(clear.outputs[0], cut.inputs[1])
            t.links.new(emit.outputs[0], cut.inputs[2]); t.links.new(cut.outputs[0], out.inputs[0])
        return self.material(source, build)

    def twig_material(self):
        def build(t, emit, colour, out):
            t.links.new(colour, emit.inputs[0]); t.links.new(emit.outputs[0], out.inputs[0])
        return self.material("twig", build)

    def quad(self, corners, uvs, colour, material):
        self.parts.append((corners, uvs, colour, material))

    def leaf(self, source, at, angle, length, depth, shade=1.0, saturation=1.0, squeeze=1.0, warm=0.0, tint=(1, 1, 1)):
        """Puts one leaf with its stem at `at`. `angle` is the direction of its
        tip in radians from +Y, clockwise."""
        x0, x1, y0, y1 = self.rng.choice(LEAVES[source])
        aspect = 0.5 if source == "LeafSet013" else 1.0  # the photograph is 1,024 x 512
        width = length * (x1 - x0) / ((y1 - y0) * aspect) * squeeze
        d = Vector((math.sin(angle), math.cos(angle))); n = Vector((d.y, -d.x)); p = Vector(at)
        if self.rng.random() < 0.5: n.negate()
        corners = [(*(p - n * width / 2), depth), (*(p + n * width / 2), depth),
                   (*(p + n * width / 2 + d * length), depth), (*(p - n * width / 2 + d * length), depth)]
        uv = [(x0, 1 - y1), (x1, 1 - y1), (x1, 1 - y0), (x0, 1 - y0)]
        j = shade * self.rng.uniform(0.86, 1.12)
        self.quad(corners, uv, (j * tint[0] * (1 + warm), j * tint[1], j * tint[2] * (1 - warm)), self.leaf_material(source, saturation))

    def twig(self, points, width, colour, depth):
        for i, (a, b) in enumerate(zip(points, points[1:])):
            a, b = Vector(a), Vector(b); d = (b - a).normalized(); n = Vector((d.y, -d.x))
            w0 = width * (1 - 0.8 * i / len(points)); w1 = width * (1 - 0.8 * (i + 1) / len(points))
            self.quad([(*(a - n * w0), depth), (*(a + n * w0), depth), (*(b + n * w1), depth), (*(b - n * w1), depth)],
                      [(0, 0)] * 4, colour, self.twig_material())

    def build(self, name, cell):
        mesh = bpy.data.meshes.new(name); verts, faces, mats = [], [], []
        order = list(self.materials.values())
        for corners, _, _, m in self.parts:
            faces.append(tuple(range(len(verts), len(verts) + 4))); verts += corners; mats.append(order.index(m))
        mesh.from_pydata(verts, [], faces)
        uv = mesh.uv_layers.new(name="UVMap"); col = mesh.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
        for i, (_, uvs, colour, _) in enumerate(self.parts):
            for k in range(4):
                uv.data[4 * i + k].uv = uvs[k]; col.data[4 * i + k].color = (*colour, 1)
        for m in order: mesh.materials.append(m)
        mesh.polygons.foreach_set("material_index", mats)
        obj = bpy.data.objects.new(name, mesh); obj.location = (cell[0], -2 * cell[1] - 2, 0)
        return obj


def bend(start, angle, length, curve, steps=12):
    """A shoot: points along an arc. `curve` is the turn over its length."""
    points, p = [Vector(start)], Vector(start)
    for i in range(steps):
        a = angle + curve * (i + 0.5) / steps
        p = p + Vector((math.sin(a), math.cos(a))) * length / steps; points.append(p)
    return points


def at(points, t):
    f = min(t * (len(points) - 1), len(points) - 1.001); i = int(f)
    a, b = points[i], points[i + 1]; d = b - a
    return a.lerp(b, f - i), math.atan2(d.x, d.y)


BROWN = (0.05, 0.035, 0.02)


def willow(s, shoots):
    """Pendulous shoots with narrow leaves that hang nearly parallel to them."""
    for k in range(shoots):
        r = s.rng; x = 0.14 + 0.72 * (k + r.uniform(0.1, 0.9)) / shoots; depth = r.random()
        length = r.uniform(1.0, 1.9) * (1 - 0.45 * abs(x - 0.5))
        top = 1.97 - 0.34 * r.random() ** 1.5; length = min(length, top - 0.06); stem = bend((x, top), math.pi + r.uniform(-0.08, 0.08), length, r.uniform(-0.12, 0.12))
        shade = 0.55 + 0.55 * depth
        s.twig(stem, 0.005, tuple(c * shade * 2.2 for c in (0.07, 0.065, 0.02)), depth)
        count = int(length * 46)
        for i in range(count):
            p, a = at(stem, (i + 0.5) / count); side = 1 if i % 2 else -1
            s.leaf("LeafSet013", p, a + side * r.uniform(0.25, 0.75), r.uniform(0.085, 0.135), depth + 0.01 * r.random(),
                   shade, saturation=0.72, squeeze=0.9, tint=(0.80, 0.98, 1.15))


def branch(s, source, twigs, reach, leaves, size, angle, curl, saturation, tint, squeeze=1.0, spread=(0.35, 0.95)):
    """A branch that grows up its cell: a leader, side twigs and shoots on
    them, each with leaves in turn on the two sides and one at the tip."""
    r = s.rng
    main = bend((0.5, 0.02), 0.0, 1.78, r.uniform(-0.15, 0.15), 20)
    s.twig(main, 0.011, BROWN, 0.45)
    rows = [(main, 1.7, 0.5, 0.3)]
    for k in range(twigs):
        t = 0.06 + 0.90 * (k + 0.5) / twigs; p, a = at(main, t); side = 1 if k % 2 else -1
        length = reach * (math.sin(math.pi * (0.16 + 0.74 * t)) ** 0.7) * r.uniform(0.75, 1.1)
        depth = r.random(); turn = -side * curl * r.uniform(0.5, 1.3)
        twig = bend(p, a + side * r.uniform(*angle), length, turn)
        bark = tuple(c * (0.6 + 0.6 * depth) for c in BROWN)
        s.twig(twig, 0.0045, bark, depth); rows.append((twig, length, depth, 0.15))
        for j in range(3):
            q, b = at(twig, 0.25 + 0.22 * j + r.uniform(-0.05, 0.05)); way = 1 if j % 2 else -1
            part = length * r.uniform(0.3, 0.5); shoot = bend(q, b + way * r.uniform(0.5, 0.9), part, turn * 0.5)
            near = min(max(depth + r.uniform(-0.3, 0.3), 0), 1); s.twig(shoot, 0.003, bark, near); rows.append((shoot, part, near, 0.1))
    for points, length, depth, bare in rows:
        count = max(3, int(length * leaves)); shade = 0.42 + 0.68 * depth
        for i in range(count):
            t = bare + (1 - bare) * (i + 0.7) / count; p, a = at(points, t); side = 1 if i % 2 else -1
            s.leaf(source, p, a + side * r.uniform(*spread), r.uniform(*size) * (1 - 0.25 * t), depth + 0.02 * r.random(),
                   shade, saturation, squeeze, tint=tint)
        p, a = at(points, 1.0); s.leaf(source, p, a, size[0], depth + 0.02, shade, saturation, squeeze, tint=tint)


def reeds(s):
    """A stand of common reed: stems with blades that arch, and plumes."""
    r = s.rng
    for k in range(38):
        depth = r.random(); x = r.uniform(0.28, 0.72); shade = 0.5 + 0.6 * depth; height = r.uniform(1.15, 1.8)
        lean = (x - 0.5) * 0.35 + r.uniform(-0.05, 0.05); dead = r.random() < 0.12
        stem = bend((x, 0.01), lean, height, r.uniform(-0.1, 0.1))
        tan = (0.30, 0.23, 0.10) if dead else (0.12, 0.15, 0.04)
        s.twig(stem, 0.0055, tuple(c * shade for c in tan), depth)
        for i in range(r.randint(6, 9)):
            t = 0.40 + 0.58 * (i + r.random()) / 9; p, a = at(stem, min(t, 0.99)); side = 1 if i % 2 else -1
            s.leaf("Foliage001", p, a + side * r.uniform(0.2, 0.7), r.uniform(0.28, 0.5), depth + 0.02 * r.random(), shade,
                   saturation=0.55 if dead else 0.72, squeeze=1.25, warm=0.25 if dead else 0.05,
                   tint=(2.1, 1.7, 1.2) if dead else (1.25, 1.55, 1.0))
        if height > 1.45 and r.random() < 0.45:
            # The plume: short strokes that lean to one side.
            tip, a = stem[-1], lean
            for j in range(46):
                u = j / 46; q = tip + Vector((math.sin(a), math.cos(a))) * (0.16 * u - 0.03)
                turn = a + r.choice((-1, 1)) * r.uniform(0.15, 0.6); reach = 0.055 * (1 - 0.6 * u)
                c = r.uniform(0.8, 1.2) * shade
                s.twig([q, q + Vector((math.sin(turn), math.cos(turn))) * reach], 0.0045,
                       (0.20 * c, 0.135 * c, 0.085 * c), depth + 0.03)


def bark(s, cache):
    """Two strips that repeat up a trunk: furrowed bark, and birch."""
    def photo(path, gain, name, bw):
        def build(t, emit, colour, out):
            n = t.nodes.new("ShaderNodeTexImage"); n.image = path
            hue = t.nodes.new("ShaderNodeHueSaturation"); hue.inputs["Saturation"].default_value = bw; hue.inputs["Value"].default_value = gain
            t.links.new(n.outputs[0], hue.inputs["Color"]); t.links.new(hue.outputs[0], emit.inputs[0]); t.links.new(emit.outputs[0], out.inputs[0])
        return s.material(name, build)
    willow_bark = bpy.data.images.load(str(cache / "bark_willow_02_diff_1k.jpg")); willow_bark.pack()
    dark = photo(willow_bark, 0.85, "bark-dark", 0.8)
    pale = photo(jpeg(cache, "Bark005", "Color"), 3.4, "bark-pale", 0.12)
    s.quad([(0, 0, 0), (0.5, 0, 0), (0.5, 2, 0), (0, 2, 0)], [(0, 0), (0.5, 0), (0.5, 2), (0, 2)], (1, 1, 1), dark)
    s.quad([(0.5, 0, 0), (1, 0, 0), (1, 2, 0), (0.5, 2, 0)], [(0, 0), (0.5, 0), (0.5, 2), (0, 2)], (1, 1, 1), pale)
    r = s.rng
    # The lenticels and the black scars of silver birch.
    for _ in range(130):
        w, h = r.uniform(0.02, 0.10), r.uniform(0.003, 0.009); x, y = r.uniform(0.5, 1 - w), r.uniform(0.02, 1.96)
        s.quad([(x, y, 0.1), (x + w, y, 0.1), (x + w * 0.9, y + h, 0.1), (x + w * 0.1, y + h, 0.1)], [(0, 0)] * 4, (0.05, 0.045, 0.04), s.twig_material())
    for _ in range(13):
        w, h = r.uniform(0.07, 0.17), r.uniform(0.04, 0.12); x, y = r.uniform(0.5, 1 - w), r.uniform(0.05, 1.8)
        for j in range(9):
            u = (j + 0.5) / 9; half = w / 2 * math.sqrt(1 - (2 * u - 1) ** 2) * r.uniform(0.8, 1.15); cx = x + w / 2
            s.quad([(max(cx - half, 0.5), y + h * j / 9, 0.2), (min(cx + half, 1), y + h * j / 9, 0.2), (min(cx + half, 1), y + h * (j + 1) / 9, 0.2), (max(cx - half, 0.5), y + h * (j + 1) / 9, 0.2)],
                   [(0, 0)] * 4, (0.028, 0.025, 0.022), s.twig_material())


def make(cache):
    """Returns the objects of the cells. They are 4 units wide and 4 high."""
    objects = []
    def cell(name, seed, draw):
        s = Spray(cache, seed); draw(s); objects.append(s.build("foliage-" + name, CELLS[name]))
    cell("willow-a", 11, lambda s: willow(s, 17))
    cell("willow-b", 12, lambda s: willow(s, 12))
    cell("birch", 23, lambda s: branch(s, "LeafSet001", 19, 0.41, 36, (0.055, 0.085), (0.5, 1.0), -1.2, 0.95, (1.05, 1.3, 0.95)))
    cell("poplar", 24, lambda s: branch(s, "LeafSet004", 19, 0.46, 30, (0.075, 0.11), (0.25, 0.55), 0.25, 0.80, (0.85, 0.95, 1.15)))
    cell("alder", 25, lambda s: branch(s, "LeafSet024", 18, 0.46, 24, (0.08, 0.12), (0.65, 1.1), 0.4, 0.84, (0.62, 0.63, 0.45)))
    cell("shrub", 26, lambda s: branch(s, "LeafSet001", 20, 0.46, 34, (0.065, 0.10), (0.35, 0.8), 0.3, 0.75, (0.95, 1.15, 1.1), squeeze=0.75))
    cell("reeds", 27, reeds)
    cell("bark", 28, lambda s: bark(s, cache))
    return objects


def render(objects, path):
    """Renders each cell alone, thus no branch comes into the next cell, and
    writes the image with a full colour under the clear texels."""
    scene = bpy.data.scenes.new("foliage")
    camera = bpy.data.objects.new("foliage-camera", bpy.data.cameras.new("foliage-camera")); scene.collection.objects.link(camera)
    camera.data.type = "ORTHO"; camera.data.ortho_scale = 2; scene.camera = camera
    scene.render.engine = "CYCLES"; scene.cycles.device = "CPU"; scene.cycles.samples = 64; scene.cycles.use_denoising = False
    scene.cycles.transparent_max_bounces = 128; scene.cycles.seed = 1; scene.cycles.filter_width = 1.0
    scene.render.resolution_x, scene.render.resolution_y = 256, 512; scene.render.film_transparent = True
    scene.view_settings.view_transform = "Standard"; scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.file_format = "PNG"; cell = Path(bpy.app.tempdir) / "cell.png"; scene.render.filepath = str(cell)
    sheet = np.zeros((SIDE, SIDE, 4), np.float32)
    for o in objects:
        col, row = CELLS[o.name.removeprefix("foliage-")]
        scene.collection.objects.link(o); camera.location = (col + 0.5, -2 * row - 1, 10)
        bpy.ops.render.render(write_still=True, scene=scene.name); scene.collection.objects.unlink(o)
        image = bpy.data.images.load(str(cell)); px = np.empty(256 * 512 * 4, np.float32); image.pixels.foreach_get(px)
        bpy.data.images.remove(image); sheet[(1 - row) * 512:(2 - row) * 512, col * 256:(col + 1) * 256] = px.reshape(512, 256, 4)
    bpy.data.objects.remove(camera); bpy.data.scenes.remove(scene)
    finish(sheet, path)


def finish(px, path):
    rgb, alpha = px[..., :3].copy(), px[..., 3]
    # Keep each cell apart from the next one in the first mip levels.
    edge = round(GUARD * 256)
    for c, (col, row) in CELLS.items():
        if c == "bark": continue
        y, x = (1 - row) * 512, col * 256; cell = alpha[y:y + 512, x:x + 256]
        cell[:, :edge] = cell[:, -edge:] = 0; cell[:2] = cell[-2:] = 0
        # Push the colour of the leaves out, one cell at a time.
        c_rgb = rgb[y:y + 512, x:x + 256]; weight = (cell > 0.3).astype(np.float32); levels = [(c_rgb * weight[..., None], weight)]
        while min(levels[-1][1].shape) > 1:
            v, w = levels[-1]; h, n = w.shape
            levels.append((v.reshape(h // 2, 2, n // 2, 2, 3).sum((1, 3)), w.reshape(h // 2, 2, n // 2, 2).sum((1, 3))))
        fill = levels[-1][0] / np.maximum(levels[-1][1], 1e-6)[..., None]
        for v, w in levels[-2::-1]:
            fill = np.where(w[..., None] > 0, v / np.maximum(w, 1e-6)[..., None], fill.repeat(2, 0).repeat(2, 1))
        rgb[y:y + 512, x:x + 256] = fill
        # A mip level is the mean of the alpha, thus it loses narrow leaves.
        cell[:] = np.clip(cell * 1.5, 0, 1)
    px[..., :3] = rgb; image = bpy.data.images.new("rowing-foliage", SIDE, SIDE, alpha=True); image.alpha_mode = "STRAIGHT"; image.pixels.foreach_set(px.ravel()); image.filepath_raw = str(path); image.file_format = "PNG"; image.save()
    bpy.data.images.remove(image)
