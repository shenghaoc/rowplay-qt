# SPDX-License-Identifier: GPL-3.0-or-later
"""Straighten the hair/skin material boundary by sliding its vertices.

    blender -b --factory-startup --python-exit-code 1 SOURCE.blend \
        --python explore/athlete/tools/hairline_smooth.py -- --output scratch/NAME.blend \
        [--iterations 20] [--lam 0.5]

The hair cap is a face selection of the base mesh, so its edge follows the
quad grid as a staircase. This moves only the vertices on that edge: each is
smoothed along the boundary chain (1D Laplacian), projected back onto the
original surface, and refused any step that would turn an adjacent face by
more than 60 degrees or shrink it below 20 % of its area. No vertex is added
or removed, weights and colours are untouched, and the triangle count is
unchanged. Exploration only.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import sys

import bmesh
import bpy
from mathutils.bvhtree import BVHTree


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--iterations', type=int, default=20)
    parser.add_argument('--lam', type=float, default=0.5)
    args = parser.parse_args(sys.argv[sys.argv.index('--') + 1:])
    body = bpy.data.objects['rowplayAthlete']
    slots = [s.material.name if s.material else '' for s in body.material_slots]
    hair = slots.index('athlete-hair')
    bm = bmesh.new()
    bm.from_mesh(body.data)
    bm.verts.ensure_lookup_table()
    bm.faces.ensure_lookup_table()
    tree = BVHTree.FromBMesh(bm)
    boundary = [e for e in bm.edges if len(e.link_faces) == 2
                and (e.link_faces[0].material_index == hair) != (e.link_faces[1].material_index == hair)]
    chain = {}
    for e in boundary:
        a, b = e.verts
        chain.setdefault(a.index, set()).add(b.index)
        chain.setdefault(b.index, set()).add(a.index)
    original = {i: bm.verts[i].co.copy() for i in chain}
    faces = {i: list(bm.verts[i].link_faces) for i in chain}
    ref = {f.index: (f.normal.copy(), f.calc_area()) for i in chain for f in faces[i]}

    def deviation():
        # Distance of each boundary vertex from the midpoint of its two chain neighbours.
        out = []
        for i, nb in chain.items():
            if len(nb) == 2:
                p, q = (bm.verts[j].co for j in nb)
                out.append((bm.verts[i].co - (p + q) / 2).length)
        out.sort()
        return {'medianMm': out[len(out) // 2] * 1000, 'p90Mm': out[int(len(out) * .9)] * 1000,
                'maxMm': out[-1] * 1000}

    before = deviation()
    refused = 0
    for _ in range(args.iterations):
        targets = {}
        for i, nb in chain.items():
            if len(nb) != 2:
                continue  # chain ends and junctions stay put
            p, q = (bm.verts[j].co for j in nb)
            v = bm.verts[i].co
            moved = v + args.lam * ((p + q) / 2 - v)
            hit = tree.find_nearest(moved)
            targets[i] = hit[0] if hit[0] is not None else moved
        for i, target in targets.items():
            v = bm.verts[i]
            old = v.co.copy()
            v.co = target
            ok = True
            for f in faces[i]:
                n0, a0 = ref[f.index]
                f.normal_update()
                if f.calc_area() < 0.2 * a0 or f.normal.angle(n0, math.pi) > math.radians(60):
                    ok = False
                    break
            if not ok:
                v.co = old
                for f in faces[i]:
                    f.normal_update()
                refused += 1
    after = deviation()
    shift = sorted((bm.verts[i].co - original[i]).length for i in chain)
    bm.to_mesh(body.data)
    bm.free()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=str(args.output.resolve()), compress=False, copy=True)
    print('HAIRLINE ' + json.dumps({
        'boundaryEdges': len(boundary), 'boundaryVertices': len(chain),
        'junctionsOrEnds': sum(1 for nb in chain.values() if len(nb) != 2),
        'zigzagBefore': before, 'zigzagAfter': after, 'refusedSteps': refused,
        'shiftMedianMm': shift[len(shift) // 2] * 1000, 'shiftMaxMm': shift[-1] * 1000,
        'sha256': hashlib.sha256(args.output.read_bytes()).hexdigest()}))


main()
