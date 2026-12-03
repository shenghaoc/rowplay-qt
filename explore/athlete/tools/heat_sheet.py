#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Deformation heat-map contact sheets: export posed meshes, then compose.

    python3 heat_sheet.py export CAPTURE --out DIR [--glb G] [--names a,b]
    blender -b --factory-startup --python-exit-code 1 \
        --python explore/athlete/tools/heat_render.py -- --dir DIR
    python3 heat_sheet.py compose --out SHEET.jpg [--glob '*-shoulder.png'] LABEL=DIR [LABEL=DIR ...]

`export` skins the athlete on the CPU with the joint matrices Qt reported for
each chase record (morph weights from the capture's log included), colours
every vertex near a hinge by its thickness ratio (distance to its own bone
segment, posed over rest: blue = thinner, red = thicker, 1.5x at full
colour) and writes one .npz per pose in Blender axes. `compose` lays the
rendered tiles out with one row per variant and one column per pose/view.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / 'tools/blender'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from contact_skin import Glb, matrix, transform  # noqa: E402
from deform_metrics import HINGES, MorphedGlb, morph_weights, rest_joint, segment_distance, skin_all  # noqa: E402

GREY = np.array([0.80, 0.80, 0.80])


def colours(glb, record, world, rest, joints, w):
    inv_rig = np.linalg.inv(matrix(record['rig']))
    posed = transform(world, inv_rig)
    names = [glb.json['nodes'][i]['name'] for i in glb.json['skins'][0]['joints']]
    value = np.zeros(len(posed))
    for joint, (a, b, c) in HINGES.items():
        ia, ib = names.index(a), names.index(b)
        wa = sum(w[:, k] * (joints[:, k] == ia) for k in range(4))
        wb = sum(w[:, k] * (joints[:, k] == ib) for k in range(4))
        ra, rb, rc = (rest_joint(glb, n) for n in (a, b, c))
        near = (wa + wb > 0.5) & (np.linalg.norm(rest - rb, axis=1) < 0.08)
        pa, pb, pc = (transform(matrix(record['nodes'][n])[:3, 3][None], inv_rig)[0] for n in (a, b, c))
        own_a = wa >= wb
        d_rest = np.where(own_a, segment_distance(rest, ra, rb), segment_distance(rest, rb, rc))
        d_pose = np.where(own_a, segment_distance(posed, pa, pb), segment_distance(posed, pb, pc))
        v = np.clip(np.log2(d_pose / np.maximum(d_rest, 1e-4)) / np.log2(1.5), -1, 1)
        value = np.where(near & (np.abs(v) > np.abs(value)), v, value)
    col = np.tile(GREY, (len(posed), 1))
    blue, red = np.array([0.10, 0.25, 0.95]), np.array([0.95, 0.15, 0.10])
    neg, pos = value < 0, value > 0
    col[neg] = GREY + (-value[neg])[:, None] * (blue - GREY)
    col[pos] = GREY + value[pos][:, None] * (red - GREY)
    return posed, col


def export(args):
    np.seterr(all='ignore')
    records = json.loads((args.capture / 'frames.json').read_text())
    log = (args.capture / 'gate.log').read_text() if (args.capture / 'gate.log').exists() else ''
    weights = morph_weights(log)
    base = Glb(args.glb)
    wanted = set(args.names.split(',')) if args.names else None
    args.out.mkdir(parents=True, exist_ok=True)
    for r in records:
        if not r['name'].endswith('-chase') or (wanted and r['name'] not in wanted):
            continue
        glb = MorphedGlb(base, weights.get(r['name'], [])) if weights else base
        world, rest, tris, joints, w = skin_all(glb, r)
        posed, col = colours(glb, r, world, rest, joints, w)
        blender = np.column_stack((posed[:, 0], -posed[:, 2], posed[:, 1]))
        np.savez_compressed(args.out / (r['name'].removesuffix('-chase') + '.npz'),
                            verts=blender.astype(np.float32), faces=tris.astype(np.int32),
                            colours=col.astype(np.float32))
        print('exported', r['name'])


def compose(args):
    from PIL import Image, ImageDraw, ImageFont
    font = ImageFont.load_default(size=26)
    inputs = [i.split('=', 1) for i in args.inputs]
    tiles = sorted(p.name for p in Path(inputs[0][1]).glob(args.glob))
    size = Image.open(Path(inputs[0][1]) / tiles[0]).size
    head = 40
    sheet = Image.new('RGB', (size[0] * len(tiles), (size[1] + head) * len(inputs)), 'white')
    draw = ImageDraw.Draw(sheet)
    for row, (label, d) in enumerate(inputs):
        for col, name in enumerate(tiles):
            y = row * (size[1] + head)
            sheet.paste(Image.open(Path(d) / name).convert('RGB'), (col * size[0], y + head))
            draw.text((col * size[0] + 8, y + 6), f'{label}: {Path(name).stem}', fill='black', font=font)
    scale = min(1.0, args.width / sheet.width)
    sheet = sheet.resize((round(sheet.width * scale), round(sheet.height * scale)), Image.LANCZOS)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(args.out, quality=85)
    print(args.out, sheet.size, args.out.stat().st_size)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest='cmd', required=True)
    e = sub.add_parser('export')
    e.add_argument('capture', type=Path)
    e.add_argument('--out', type=Path, required=True)
    e.add_argument('--glb', type=Path, default=ROOT / 'assets/replay/authored/rowplay-athlete.glb')
    e.add_argument('--names')
    c = sub.add_parser('compose')
    c.add_argument('--out', type=Path, required=True)
    c.add_argument('--width', type=int, default=2400)
    c.add_argument('--glob', default='*.png', help='which tiles of each directory, e.g. *-shoulder.png')
    c.add_argument('inputs', nargs='+')
    args = parser.parse_args()
    export(args) if args.cmd == 'export' else compose(args)


if __name__ == '__main__':
    main()
