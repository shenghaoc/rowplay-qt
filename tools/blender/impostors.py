# SPDX-License-Identifier: GPL-3.0-or-later
"""The tree line of the far bank: cards made from the trees of the environment.

This script reads `rowing-environment.blend` and writes two files for each
tree variant in CARDS:

- `impostor-<variant>.png`: the side view of the variant, with the coverage
  in the alpha channel. numpy rasterises it from the mesh without a
  renderer, thus the same source gives the same bytes.
- `instances/impostor-<variant>.xml`: a seeded scatter of that card on the
  ridge of the far bank, sorted by tier.

Each card faces the centre of the basin. The scene draws the unit
`#Rectangle` of Qt (100 by 100) for each card, thus the scale of a row is the
card size in metres divided by 100. Poplars are not included: at this
distance their columns look like spikes.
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
# The variants that become cards, with their share of the tree line.
CARDS = (("tree-broadleaf-a", 0.39), ("tree-broadleaf-b", 0.39), ("tree-conifer", 0.22))
FAR_BANK = PREFIX + "far-bank"
# A 12 m tree at 270 m is approximately 40 px tall in an 800 px view and
# 110 px in a 2160 px view. 16 px/m gives it 190 texels.
PX_PER_M = 16
SUPERSAMPLE = 4
MARGIN = 2  # transparent texels around each card, to keep the edge off the clamp
# The shade of a surface, from one that faces the ground to one that faces the sky.
SHADE = (0.55, 1.15)
# The ridge, in metres from the centre of the basin.
RING = (240.0, 300.0)
WOODS = {"tries": 2600, "scale": 70.0, "threshold": 0.5, "size": (0.8, 1.35),
         "tint": (0.82, 1.08), "warm": 0.04, "slope": 0.82}
# The share of the cards that each tier adds, Low to Ultra.
TIER_SHARE = (0.5, 0.25, 0.25, 0.0)
BUDGET = {
    "cards": {"low": 500, "medium": 750, "high": 1000, "ultra": 1000},
    "texels": 131_072,
    "bytes": 262_144,
}


def card(obj):
    """Returns the side view of the variant: (rgba rows from the top, sRGB
    with straight alpha, in 0..1; width and height in metres; the height of
    its centre above the ground)."""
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
    # The card has the size of its image, thus a texel is 1 / PX_PER_M metres.
    metres = (width / PX_PER_M, height / PX_PER_M)
    scale = PX_PER_M * SUPERSAMPLE
    # Sample space: x to the right, y down, centred on the mesh bounds.
    sx = (co[:, 0] - (x0 + x1) / 2) * scale + width * SUPERSAMPLE / 2
    sy = ((z0 + z1) / 2 - co[:, 2]) * scale + height * SUPERSAMPLE / 2
    depth = co[:, 1]  # the view is from -Y: a smaller value is nearer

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

    # Reduce to texels: the colour is the mean of the covered samples, and
    # the alpha is their share.
    blocks = covered.reshape(height, SUPERSAMPLE, width, SUPERSAMPLE)
    samples = blocks.sum(axis=(1, 3))
    total = (image * covered[..., None]).reshape(height, SUPERSAMPLE, width, SUPERSAMPLE, 3).sum(axis=(1, 3))
    rgb = total / np.maximum(samples, 1)[..., None]
    alpha = samples / SUPERSAMPLE ** 2
    # Extend the colour into the empty texels. Then a filtered or mipmapped
    # edge blends with foliage, not with black.
    filled = samples > 0
    for _ in range(max(width, height)):
        if filled.all():
            break
        grown = np.zeros_like(rgb)
        near = np.zeros(filled.shape)
        for axis, step in ((0, 1), (0, -1), (1, 1), (1, -1)):
            mask = np.roll(filled, step, axis=axis)
            # np.roll wraps: a texel on one edge is not adjacent to the opposite edge.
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
    # Full 8-bit steps, thus Blender writes the computed values.
    return np.round(rgba * 255.0) / 255.0, metres, (z0 + z1) / 2


def write_png(path, rgba):
    """Writes straight-alpha 8-bit RGBA through the image API of Blender."""
    height, width, _ = rgba.shape
    img = bpy.data.images.new(path.stem, width, height, alpha=True)
    img.alpha_mode = "STRAIGHT"
    img.pixels.foreach_set(rgba[::-1].astype(np.float32).ravel())  # the rows of Blender go from bottom to top
    img.filepath_raw = str(path)
    img.file_format = "PNG"
    img.save()
    bpy.data.images.remove(img)


def scatter(far_bank, sizes):
    """Returns the cards on the ridge as instance-table entries, in Qt axes."""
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
        # Steep ground gets no card. The faces of the far bank are wound for
        # Qt, thus in Blender their normals point down.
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
            # The Rectangle of Qt faces +Z. A turn about +Y points it at the centre.
            "yaw": round(math.degrees(math.atan2(-qx, -qz)) % 360.0, 2),
            "scale": [round(width * size / 100.0, 5), round(height * size / 100.0, 5), 1],
            "color": "#" + "".join(f"{round(min(1.0, _srgb(c)) * 255):02x}"
                                   for c in (tint + warm, tint, tint - warm)),
        })
    entries.sort(key=lambda e: (e["variant"], e["tier"]))
    return entries


def build(source, output):
    """Opens the source and writes the cards and their tables.

    Returns (the `impostors` section of the manifest, the written files)."""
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
