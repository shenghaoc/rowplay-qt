# SPDX-License-Identifier: GPL-3.0-or-later
"""The cards of the far plants of the environments.

This script reads `rowing-environment.blend` and writes these files:

- `impostor-<variant>.png` for each vegetation variant: the side view of the
  variant, with the coverage in the alpha channel. numpy rasterises it from
  the mesh without a renderer, thus the same source gives the same bytes.
- `impostor-cards.glb`: the card of each variant, in metres
  (`write_crossed_cards`).

The scene draws each row of `instances/vegetation-<variant>.xml` as the mesh
near the camera and as the card beyond (`environment::REACH`). Thus a card
has no table of its own and stands where its plant stands.

`build_ski` does the same for the SkiErg: it reads `ski-environment.blend`
and draws its conifer variants as cards on the upper slopes of the terrain
(`SKI`), above the trees of the forest. It writes
`impostor-ski-<variant>.png`, `impostor-ski-cards.glb` and
`instances/impostor-ski-<variant>.xml`. The foot of a card is at or
below the ground of each tier that shows it, by at most 0.8 m
(`ski_card_problems`). The ground is the terrain triangles of
`ski-environment.glb`, which must be the export of the source.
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
from export_environment import FOLIAGE, PREFIX, TIERS, VARIANTS, _srgb, export
import export_ski_environment as ski

# A card of the rowing venue starts at 60 m to 150 m, by tier. A 12 m tree at
# 100 m is approximately 110 px tall in an 800 px view and 300 px in a 2160 px
# view. 16 px/m gives it 190 texels.
PX_PER_M = 16
SUPERSAMPLE = 4
MARGIN = 2  # transparent texels around each card, to keep the edge off the clamp
# The shade of a surface, from one that faces the ground to one that faces the sky.
SHADE = (0.55, 1.15)
# The alpha that cuts a variant in the scene, and the gain of its coverage.
LOOK = {"reeds": (0.35, 1.8)}
BUDGET = {"texels": 196_608, "bytes": 262_144}


def card(obj, image, cutoff=0.5, gain=1.0):
    """Returns the side view of the variant, which shows parts of `image`.
    `cutoff` is the alpha that cuts the cards of the variant, and `gain`
    multiplies the coverage, thus a thin crown does not go away at a distance.
    The result is (rgba rows from the top, sRGB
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
    # The plants have cards: the image gives the colour and cuts the card
    # where its alpha is below `cutoff`, as the material does.
    uv = texture = None
    if mesh.uv_layers:
        uv = np.zeros((count, 2))
        for loop, at in zip(mesh.loops, mesh.uv_layers[0].data):
            uv[loop.vertex_index] = at.uv
        source = image
        side = source.size[0]
        texture = np.empty(side * side * 4, dtype=np.float32)
        source.pixels.foreach_get(texture)
        texture = texture.reshape(side, side, 4)
        texture[..., :3] = np.where(texture[..., :3] <= 0.04045, texture[..., :3] / 12.92,
                                    ((texture[..., :3] + 0.055) / 1.055) ** 2.4)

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
    picture = np.zeros((h, w, 3))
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
        tone = wa[..., None] * lit[a] + wb[..., None] * lit[b] + wc[..., None] * lit[c]
        if texture is not None:
            at = wa[..., None] * uv[a] + wb[..., None] * uv[b] + wc[..., None] * uv[c]
            last = texture.shape[0] - 1
            texel = texture[np.clip((at[..., 1] * last).round().astype(int), 0, last),
                            np.clip((at[..., 0] * last).round().astype(int), 0, last)]
            hit &= texel[..., 3] >= cutoff
            tone = tone * texel[..., :3]
        view[hit] = d[hit]
        picture[top:bottom, left:right][hit] = tone[hit]
        covered[top:bottom, left:right] |= hit

    # Reduce to texels: the colour is the mean of the covered samples, and
    # the alpha is their share.
    blocks = covered.reshape(height, SUPERSAMPLE, width, SUPERSAMPLE)
    samples = blocks.sum(axis=(1, 3))
    total = (picture * covered[..., None]).reshape(height, SUPERSAMPLE, width, SUPERSAMPLE, 3).sum(axis=(1, 3))
    rgb = total / np.maximum(samples, 1)[..., None]
    alpha = np.minimum(samples / SUPERSAMPLE ** 2 * gain, 1.0)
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


def write_cards(output, mesh_prefix, file_prefix, variants, image):
    """Writes the cards of one sport to `output`: `<file_prefix><variant>.png`
    for each variant, and `<file_prefix>cards.glb` with one rectangle for
    each variant, named `<mesh_prefix>card-<variant>`.

    A rectangle has the size of its image in metres. It is centred and
    upright, with the image over all of it. In Qt it is in the XY plane and
    faces +Z, as `#Rectangle`.

    Returns (the size in metres and the centre height of each variant, the
    `cards` section of the manifest, the written files, the texels)."""
    sizes, cards, names, texels, objects = {}, {}, [], 0, []
    for variant in variants:
        rgba, metres, centre = card(bpy.data.objects[mesh_prefix + variant], image)
        name = f"{file_prefix}{variant}.png"
        write_png(output / name, rgba)
        names.append(name)
        sizes[variant] = (metres, centre)
        height, width, _ = rgba.shape
        texels += width * height
        cards[variant] = {"pixels": [width, height], "metres": [round(m, 4) for m in metres]}
        name = f"{mesh_prefix}card-{variant}"
        mesh = bpy.data.meshes.new(name)
        x, z = metres[0] / 2.0, metres[1] / 2.0
        # Blender axes: the card is in the XZ plane and faces -Y.
        mesh.from_pydata([(-x, 0.0, -z), (x, 0.0, -z), (x, 0.0, z), (-x, 0.0, z)], [], [(0, 1, 2, 3)])
        uv = mesh.uv_layers.new(name="UVMap")
        for loop, corner in zip(uv.data, ((0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0))):
            loop.uv = corner
        mesh.validate()
        objects.append(bpy.data.objects.new(name, mesh))
    name = f"{file_prefix}cards.glb"
    export(output / name, objects, texcoords=True)
    names.append(name)
    return sizes, cards, names, texels


def _open_foot(rgba, metres, centre):
    """Cuts the foot of the reeds in each column at its own height above the
    water. A card meets the water on one straight line, and the uncut foot
    shows that line as a step."""
    rng = random.Random(7)
    water = rgba.shape[0] - round((centre - metres[1] / 2) * -PX_PER_M)
    cut = 0
    for column in range(rgba.shape[1]):
        if column % 2 == 0:
            cut = rng.choice((0, 2, 4, 6, 8))
        rgba[water - cut:, column, 3] = 0.0


def write_crossed_cards(output, variants):
    """Writes the images and `impostor-cards.glb` of the rowing venue.

    The card of a variant is two upright rectangles that cross at a right
    angle on the axis of the trunk, with the foot at the height of the foot of
    the mesh. Each rectangle has two sides, because Qt turns the normal of a
    face that it draws from behind. All normals point up: a card has the
    shade of the tree in its image, and the light must not change with the yaw.

    Returns (the `cards` section of the manifest, the written files, the
    texels)."""
    foliage = bpy.data.images.load(str(output / FOLIAGE))
    cards, names, texels, objects = {}, [], 0, []
    for variant in variants:
        source = bpy.data.objects[PREFIX + variant]
        rgba, metres, centre = card(source, foliage, *LOOK.get(variant, (0.4, 1.35)))
        if variant == "reeds":
            _open_foot(rgba, metres, centre)
        name = f"impostor-{variant}.png"
        write_png(output / name, rgba)
        names.append(name)
        height, width, _ = rgba.shape
        texels += width * height
        cards[variant] = {"pixels": [width, height], "metres": [round(m, 4) for m in metres], "centre": round(centre, 4)}
        # The image is centred on the bounds of the mesh, not on its trunk.
        xs = [v.co.x for v in source.data.vertices]
        middle = (min(xs) + max(xs)) / 2
        points, faces, uvs = [], [], []
        for across in ((1.0, 0.0), (0.0, 1.0)):
            for side in (1, -1):
                at = len(points)
                for u, v in ((0, 0), (1, 0), (1, 1), (0, 1)):
                    reach = middle + (u - 0.5) * metres[0]
                    points.append((reach * across[0], reach * across[1], centre + (v - 0.5) * metres[1]))
                    uvs.append((u, v))
                faces.append(tuple(at + i for i in ((0, 1, 2, 3) if side > 0 else (3, 2, 1, 0))))
        name = f"{PREFIX}card-{variant}"
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(points, [], faces)
        layer = mesh.uv_layers.new(name="UVMap")
        for loop, at in zip(mesh.loops, layer.data):
            at.uv = uvs[loop.vertex_index]
        mesh.normals_split_custom_set_from_vertices([(0.0, 0.0, 1.0)] * len(points))
        objects.append(bpy.data.objects.new(name, mesh))
    export(output / "impostor-cards.glb", objects, texcoords=True)
    return cards, [*names, "impostor-cards.glb"], texels


def build(source, output):
    """Opens the source and writes the cards.

    Returns (the `impostors` section of the manifest, the written files)."""
    bpy.ops.wm.open_mainfile(filepath=str(source))
    bpy.context.view_layer.update()
    cards, names, texels = write_crossed_cards(output, VARIANTS)
    size = sum((output / name).stat().st_size for name in names)
    problems = []
    if texels > BUDGET["texels"]:
        problems.append(f"{texels} texels over {BUDGET['texels']}")
    if size > BUDGET["bytes"]:
        problems.append(f"{size} bytes over {BUDGET['bytes']}")
    if problems:
        raise ValueError("rowing impostors: " + "; ".join(problems))
    return {
        "source": Path(source).name,
        "sourceSha256": hashlib.sha256(Path(source).read_bytes()).hexdigest(),
        # The cards show parts of the foliage image, thus they are made again
        # when it changes (`asset_hashes.rs` compares it with the pin of the image).
        "foliageSha256": hashlib.sha256((output / FOLIAGE).read_bytes()).hexdigest(),
        "blender": bpy.app.version_string,
        "pixelsPerMetre": PX_PER_M,
        "cards": cards,
        "texels": texels,
        "bytes": size,
        "budget": BUDGET,
    }, names


# The SkiErg ridges. The forest of the environment ends at 138 m
# (ski-environment.blend), and the terrain at 180 m.
SKI = {
    "seed": 20261214,
    "cards": (("spruce", 0.5), ("fir", 0.3), ("young-spruce", 0.2)),
    "ring": (120.0, 260.0),
    "woods": {"tries": 60_000, "scale": 40.0, "threshold": 0.42, "size": (0.85, 1.3),
              "tint": (0.84, 1.04), "warm": 0.03, "slope": 0.7},
    "tierShare": (0.4, 0.3, 0.3, 0.0),
    # The cards that each tier adds. The scatter draws sites until each tier
    # has its count, and `tries` is the limit of the draws.
    "count": (150, 110, 100, 0),
    # The foot of a card is this far below the lowest ground of its tiers.
    "foot": 0.3,
    "budget": {"cards": {"low": 200, "medium": 300, "high": 400, "ultra": 400},
               "texels": 65_536, "bytes": 196_608},
}


def ski_card_problems(entries, sizes, grounds):
    """Examines each card on the ground of each tier that shows it, as
    `ski.validate_forest` examines a tree: the foot of the card is at or
    below the ground, and no deeper than `ski.SINK_MAX`. Returns the faults."""
    problems = []
    for e in entries:
        x, y, z = e["position"]
        (_, height), _ = sizes[e["variant"]]
        foot = y - height * e["scale"] / 2
        for shown in range(e["tier"], len(TIERS)):
            ground = ski._ground(grounds[shown], x, z)
            if not ground - ski.SINK_MAX <= foot <= ground:
                problems.append(f"a {e['variant']} card at ({x}, {z}) has its foot at {foot:.3f} m on the "
                                f"{TIERS[shown]} ground at {ground:.3f} m; the foot is at or below it, by at most "
                                f"{ski.SINK_MAX} m")
    return problems


def ski_scatter(sizes, grounds):
    """Returns the cards on the SkiErg ridges as instance-table entries, in
    Qt axes. `grounds` is the ground of each tier (`ski.exported_grounds`).

    A card has one position for all the tiers that show it. Thus a site is
    used only if the grounds of those tiers are near enough to each other:
    the foot is `SKI["foot"]` below the lowest of them and no deeper than
    `ski.SINK_MAX` below the highest. The scatter draws sites until each
    tier has its count (`SKI["count"]`)."""
    woods = SKI["woods"]
    rng = random.Random(SKI["seed"])
    entries = []
    wanted = list(SKI["count"])
    # The position is written to 1 mm.
    spread = ski.SINK_MAX - SKI["foot"] - 0.002
    for _ in range(woods["tries"]):
        if not any(wanted):
            break
        angle = rng.uniform(0.0, 2.0 * math.pi)
        radius = math.sqrt(rng.uniform(SKI["ring"][0] ** 2, SKI["ring"][1] ** 2))
        pick, size, tint, warm, tier = (rng.random(), rng.uniform(*woods["size"]), rng.uniform(*woods["tint"]),
                                        rng.uniform(-woods["warm"], woods["warm"]), rng.random())
        x, y = radius * math.cos(angle), radius * math.sin(angle)  # Blender axes
        wood = noise.noise(Vector((x / woods["scale"], y / woods["scale"], 5.7))) * 0.5 + 0.5
        if wood < woods["threshold"]:
            continue
        hit, normal, _, _ = grounds[-1].ray_cast(Vector((x, y, 500.0)), Vector((0.0, 0.0, -1.0)))
        if hit is None or hit.z < 2.0 or abs(normal.z) < woods["slope"]:
            continue
        share = 0.0
        for variant, part in SKI["cards"]:
            share += part
            if pick < share:
                break
        level = 0
        while level < len(TIERS) - 1 and tier >= sum(SKI["tierShare"][:level + 1]):
            level += 1
        if not wanted[level]:
            continue
        qx, qz = round(hit.x, 3), round(-hit.y, 3)
        shown = [ski._ground(grounds[tier], qx, qz) for tier in range(level, len(TIERS))]
        if max(shown) - min(shown) > spread:
            continue
        wanted[level] -= 1
        (width, height), centre = sizes[variant]
        entries.append({
            "variant": variant,
            "tier": level,
            "position": [qx, round(min(shown) - SKI["foot"] + height * size / 2, 3), qz],
            "yaw": round(math.degrees(math.atan2(-qx, -qz)) % 360.0, 2),
            # The mesh of the card has the size of the image in metres.
            "scale": round(size, 5),
            "color": "#" + "".join(f"{round(min(1.0, _srgb(c)) * 255):02x}"
                                   for c in (tint + warm, tint, tint - warm)),
        })
    if any(wanted):
        raise ValueError(f"SkiErg impostors: {woods['tries']} draws leave {wanted} cards of the tiers without a site")
    entries.sort(key=lambda e: (e["variant"], e["tier"]))
    return entries


def build_ski(source, output):
    """Opens the SkiErg source and writes its cards and their tables.

    Returns (the `skiImpostors` section of the manifest, the written files)."""
    bpy.ops.wm.open_mainfile(filepath=str(source))
    bpy.context.view_layer.update()
    grounds = ski.exported_grounds(output / "ski-environment.glb")
    sizes, cards, names, texels = write_cards(output, ski.PREFIX, "impostor-ski-", [v for v, _ in SKI["cards"]],
                                              bpy.data.images[ski.BOUGH])
    entries = ski_scatter(sizes, grounds)
    # The tables are written only if each card passes on each of its tiers.
    faults = ski_card_problems(entries, sizes, grounds)
    if faults:
        raise ValueError("SkiErg impostors: " + "; ".join(faults[:10]))
    tables = output / "instances"
    tables.mkdir(exist_ok=True)
    counts = {}
    for variant, _ in SKI["cards"]:
        rows = [e for e in entries if e["variant"] == variant]
        counts[variant] = [sum(1 for e in rows if e["tier"] <= t) for t in range(len(TIERS))]
        name = f"instances/impostor-ski-{variant}.xml"
        (output / name).write_text(instance_table(rows), encoding="utf-8", newline="\n")
        names.append(name)
    shown = {t: sum(c[i] for c in counts.values()) for i, t in enumerate(TIERS)}
    size = sum((output / name).stat().st_size for name in names)
    budget = SKI["budget"]
    problems = [f"{t}: {shown[t]} cards over {budget['cards'][t]}" for t in TIERS if shown[t] > budget["cards"][t]]
    problems += [f"{v} has no Low card; an empty instance table is never drawn" for v, c in counts.items() if not c[0]]
    if texels > budget["texels"]:
        problems.append(f"{texels} texels over {budget['texels']}")
    if size > budget["bytes"]:
        problems.append(f"{size} bytes over {budget['bytes']}")
    if problems:
        raise ValueError("SkiErg impostors: " + "; ".join(problems))
    return {
        "source": Path(source).name,
        "sourceSha256": hashlib.sha256(Path(source).read_bytes()).hexdigest(),
        "blender": bpy.app.version_string,
        "seed": SKI["seed"],
        "pixelsPerMetre": PX_PER_M,
        "ring": list(SKI["ring"]),
        "cards": cards,
        "instances": counts,
        "shown": shown,
        "drawnTriangles": {t: 2 * n for t, n in shown.items()},
        "texels": texels,
        "bytes": size,
        "budget": budget,
    }, names
