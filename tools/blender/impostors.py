# SPDX-License-Identifier: GPL-3.0-or-later
"""The far bank's tree line: cards drawn from the environment's own trees.

The far bank's ridge is 240 to 300 m from the basin's centre, where a tree is
a silhouette a few dozen pixels tall. This script reads the reviewed
`rowing-environment.blend` and writes, for each tree variant in CARDS:

- `impostor-<variant>.png`: the variant seen from the side, its vertex
  colours shaded by how far each surface faces the sky, with the coverage in
  the alpha channel. It is rasterised here, in numpy, from the mesh: no
  renderer is involved, so the same source gives the same bytes;
- `instances/impostor-<variant>.xml`: a seeded scatter of that card over the
  ridge in noise-clustered woods, standing on the far bank's surface, sorted
  by tier like the vegetation's tables.

Each card faces the basin's centre. The camera stays over the course, within
about 40 m of it, so it never sees a card more than about 10 degrees off its
normal. The
scene draws Qt's unit `#Rectangle` (100 by 100) once per card: a row's scale
is the card's size in metres over 100, and its position is the card's centre.

Poplars are left out: at this distance their columns read as spikes above the
canopy.
"""

import hashlib
import math
from pathlib import Path
import random

import bpy
import numpy as np
from mathutils import Vector, noise
from mathutils.bvhtree import BVHTree

from common import instance_table
from export_environment import PREFIX, TIERS, _srgb

SEED = 20261210
# The variants drawn as cards, with their share of the tree line.
CARDS = (("tree-broadleaf-a", 0.39), ("tree-broadleaf-b", 0.39), ("tree-conifer", 0.22))
FAR_BANK = PREFIX + "far-bank"
# A tree 12 m tall at 270 m is about 40 px tall in a 800 px view and 110 px
# in a 2160 px one; 16 px/m gives it 190 texels.
PX_PER_M = 16
SUPERSAMPLE = 4
MARGIN = 2  # transparent texels round each card, so its edge never clamps
# How a surface's shade runs from one facing the ground to one facing the sky.
SHADE = (0.55, 1.15)
# The ridge, in metres from the basin's centre.
RING = (240.0, 300.0)
WOODS = {"tries": 2600, "scale": 70.0, "threshold": 0.5, "size": (0.8, 1.35),
         "tint": (0.82, 1.08), "warm": 0.04, "slope": 0.82}
# The share of the cards each tier adds, Low to Ultra.
TIER_SHARE = (0.5, 0.25, 0.25, 0.0)
BUDGET = {
    "cards": {"low": 500, "medium": 750, "high": 1000, "ultra": 1000},
    "texels": 131_072,
    "bytes": 262_144,
}


def card(obj):
    """The variant from the side: (rgba rows from the top, sRGB with straight
    alpha, in 0..1; width and height in metres; the height of its centre
    above the ground)."""
    mesh = obj.data
    mesh.calc_loop_triangles()
    count = len(mesh.vertices)
    co = np.empty(count * 3)
    mesh.vertices.foreach_get("co", co)
    co = co.reshape(count, 3)
    normal = np.empty(count * 3)
    mesh.vertices.foreach_get("normal", normal)
    normal = normal.reshape(count, 3)
    colour = np.empty(count * 4)
    mesh.color_attributes["Col"].data.foreach_get("color", colour)
    colour = colour.reshape(count, 4)[:, :3]
    shade = SHADE[0] + (SHADE[1] - SHADE[0]) * (0.5 + 0.5 * normal[:, 2])
    lit = np.clip(colour * shade[:, None], 0.0, 1.0)

    x0, x1 = co[:, 0].min(), co[:, 0].max()
    z0, z1 = co[:, 2].min(), co[:, 2].max()
    width = math.ceil((x1 - x0) * PX_PER_M) + 2 * MARGIN
    height = math.ceil((z1 - z0) * PX_PER_M) + 2 * MARGIN
    # The card's size is its image's, so a texel is 1 / PX_PER_M metres.
    metres = (width / PX_PER_M, height / PX_PER_M)
    scale = PX_PER_M * SUPERSAMPLE
    # Sample space: x to the right, y down, centred on the mesh's bounds.
    sx = (co[:, 0] - (x0 + x1) / 2) * scale + width * SUPERSAMPLE / 2
    sy = ((z0 + z1) / 2 - co[:, 2]) * scale + height * SUPERSAMPLE / 2
    depth = co[:, 1]  # seen from -Y: the smaller, the nearer

    w, h = width * SUPERSAMPLE, height * SUPERSAMPLE
    nearest = np.full((h, w), np.inf)
    image = np.zeros((h, w, 3))
    covered = np.zeros((h, w), dtype=bool)
    triangles = np.empty(len(mesh.loop_triangles) * 3, dtype=np.int32)
    mesh.loop_triangles.foreach_get("vertices", triangles)
    for a, b, c in triangles.reshape(-1, 3):
        ax, ay, bx, by, cx, cy = sx[a], sy[a], sx[b], sy[b], sx[c], sy[c]
        area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay)
        if abs(area) < 1e-9:
            continue
        left, right = max(int(math.floor(min(ax, bx, cx))), 0), min(int(math.ceil(max(ax, bx, cx))), w)
        top, bottom = max(int(math.floor(min(ay, by, cy))), 0), min(int(math.ceil(max(ay, by, cy))), h)
        if left >= right or top >= bottom:
            continue
        py, px = np.mgrid[top:bottom, left:right] + 0.5
        wa = ((bx - px) * (cy - py) - (cx - px) * (by - py)) / area
        wb = ((cx - px) * (ay - py) - (ax - px) * (cy - py)) / area
        wc = 1.0 - wa - wb
        d = wa * depth[a] + wb * depth[b] + wc * depth[c]
        view = nearest[top:bottom, left:right]
        hit = (wa >= 0) & (wb >= 0) & (wc >= 0) & (d < view)
        view[hit] = d[hit]
        tone = wa[..., None] * lit[a] + wb[..., None] * lit[b] + wc[..., None] * lit[c]
        image[top:bottom, left:right][hit] = tone[hit]
        covered[top:bottom, left:right] |= hit

    # Down to texels: the colour is the mean of the covered samples, the
    # alpha the share of them.
    blocks = covered.reshape(height, SUPERSAMPLE, width, SUPERSAMPLE)
    samples = blocks.sum(axis=(1, 3))
    total = (image * covered[..., None]).reshape(height, SUPERSAMPLE, width, SUPERSAMPLE, 3).sum(axis=(1, 3))
    rgb = total / np.maximum(samples, 1)[..., None]
    alpha = samples / SUPERSAMPLE ** 2
    # Carry the colour out into the empty texels, so a filtered or mipmapped
    # edge blends with foliage, never with black.
    filled = samples > 0
    for _ in range(max(width, height)):
        if filled.all():
            break
        grown = np.zeros_like(rgb)
        near = np.zeros(filled.shape)
        for axis, step in ((0, 1), (0, -1), (1, 1), (1, -1)):
            mask = np.roll(filled, step, axis=axis)
            # np.roll wraps: a texel on one edge is no neighbour of the other.
            edge = [slice(None), slice(None)]
            edge[axis] = 0 if step == 1 else -1
            mask[tuple(edge)] = False
            grown += np.where(mask[..., None], np.roll(rgb, step, axis=axis), 0.0)
            near += mask
        grow = ~filled & (near > 0)
        rgb[grow] = grown[grow] / near[grow][:, None]
        filled |= grow
    encoded = np.where(rgb <= 0.0031308, 12.92 * rgb, 1.055 * np.maximum(rgb, 1e-12) ** (1 / 2.4) - 0.055)
    rgba = np.concatenate((encoded, alpha[..., None]), axis=-1)
    # Whole 8-bit steps, so what Blender writes is what was computed.
    return np.round(rgba * 255.0) / 255.0, metres, (z0 + z1) / 2


def write_png(path, rgba):
    """Straight-alpha 8-bit RGBA through Blender's image API."""
    height, width, _ = rgba.shape
    img = bpy.data.images.new(path.stem, width, height, alpha=True)
    img.alpha_mode = "STRAIGHT"
    img.pixels.foreach_set(rgba[::-1].astype(np.float32).ravel())  # Blender's rows run bottom to top
    img.filepath_raw = str(path)
    img.file_format = "PNG"
    img.save()
    bpy.data.images.remove(img)


def scatter(far_bank, sizes):
    """The cards on the ridge: instance-table entries, Qt axes."""
    surface = BVHTree.FromObject(far_bank, bpy.context.evaluated_depsgraph_get())
    rng = random.Random(SEED)
    entries = []
    for _ in range(WOODS["tries"]):
        angle = rng.uniform(0.0, 2.0 * math.pi)
        radius = math.sqrt(rng.uniform(RING[0] ** 2, RING[1] ** 2))
        pick, size, tint, warm, tier = (rng.random(), rng.uniform(*WOODS["size"]), rng.uniform(*WOODS["tint"]),
                                        rng.uniform(-WOODS["warm"], WOODS["warm"]), rng.random())
        x, y = radius * math.cos(angle), radius * math.sin(angle)  # Blender axes
        wood = noise.noise(Vector((x / WOODS["scale"], y / WOODS["scale"], 3.1))) * 0.5 + 0.5
        if wood < WOODS["threshold"]:
            continue
        hit, normal, _, _ = surface.ray_cast(Vector((x, y, 500.0)), Vector((0.0, 0.0, -1.0)))
        # Steep ground stays open. The far bank's faces are wound for Qt, so
        # in Blender its normals point down.
        if hit is None or hit.z < 0.3 or abs(normal.z) < WOODS["slope"]:
            continue
        share = 0.0
        for variant, part in CARDS:
            share += part
            if pick < share:
                break
        (width, height), centre = sizes[variant]
        level = 0
        while level < len(TIERS) - 1 and tier >= sum(TIER_SHARE[:level + 1]):
            level += 1
        qx, qz = hit.x, -hit.y
        entries.append({
            "variant": variant,
            "tier": level,
            "position": [round(qx, 3), round(hit.z + centre * size, 3), round(qz, 3)],
            # Qt's Rectangle faces +Z; turned about +Y to face the centre.
            "yaw": round(math.degrees(math.atan2(-qx, -qz)) % 360.0, 2),
            "scale": [round(width * size / 100.0, 5), round(height * size / 100.0, 5), 1],
            "color": "#" + "".join(f"{round(min(1.0, _srgb(c)) * 255):02x}"
                                   for c in (tint + warm, tint, tint - warm)),
        })
    entries.sort(key=lambda e: (e["variant"], e["tier"]))
    return entries


def build(source, output):
    """Open the source, write the cards and their tables.

    Returns (the manifest's `impostors` section, the files written)."""
    bpy.ops.wm.open_mainfile(filepath=str(source))
    bpy.context.view_layer.update()
    sizes, cards, names, texels = {}, {}, [], 0
    for variant, _ in CARDS:
        rgba, metres, centre = card(bpy.data.objects[PREFIX + variant])
        name = f"impostor-{variant}.png"
        write_png(output / name, rgba)
        names.append(name)
        sizes[variant] = (metres, centre)
        height, width, _ = rgba.shape
        texels += width * height
        cards[variant] = {"pixels": [width, height], "metres": [round(m, 4) for m in metres]}
    entries = scatter(bpy.data.objects[FAR_BANK], sizes)
    tables = output / "instances"
    tables.mkdir(exist_ok=True)
    counts = {}
    for variant, _ in CARDS:
        rows = [e for e in entries if e["variant"] == variant]
        counts[variant] = [sum(1 for e in rows if e["tier"] <= t) for t in range(len(TIERS))]
        name = f"instances/impostor-{variant}.xml"
        (output / name).write_text(instance_table(rows), encoding="utf-8", newline="\n")
        names.append(name)
    shown = {t: sum(c[i] for c in counts.values()) for i, t in enumerate(TIERS)}
    size = sum((output / name).stat().st_size for name in names)
    problems = [f"{t}: {shown[t]} cards over {BUDGET['cards'][t]}" for t in TIERS if shown[t] > BUDGET["cards"][t]]
    problems += [f"{v} has no Low card; an empty instance table is never drawn" for v, c in counts.items() if not c[0]]
    if texels > BUDGET["texels"]:
        problems.append(f"{texels} texels over {BUDGET['texels']}")
    if size > BUDGET["bytes"]:
        problems.append(f"{size} bytes over {BUDGET['bytes']}")
    if problems:
        raise ValueError("far-bank impostors: " + "; ".join(problems))
    return {
        "source": Path(source).name,
        "sourceSha256": hashlib.sha256(Path(source).read_bytes()).hexdigest(),
        "blender": bpy.app.version_string,
        "seed": SEED,
        "pixelsPerMetre": PX_PER_M,
        "ring": list(RING),
        "cards": cards,
        "instances": counts,
        "shown": shown,
        "drawnTriangles": {t: 2 * n for t, n in shown.items()},
        "texels": texels,
        "bytes": size,
        "budget": BUDGET,
    }, names
