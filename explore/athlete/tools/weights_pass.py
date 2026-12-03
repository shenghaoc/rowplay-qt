# SPDX-License-Identifier: GPL-3.0-or-later
"""Weights-only pass at hinge joints, on a scratch copy of the athlete.

    blender -b --factory-startup --python-exit-code 1 SOURCE.blend \
        --python explore/athlete/tools/weights_pass.py -- \
        --mode smooth|sharpen --output scratch/NAME.blend [--radius 0.12] [--iterations 12] \
        [--joints LeftElbow,RightElbow,LeftKnee,RightKnee,LeftShoulder,RightShoulder,LeftWrist,RightWrist]

For each chosen joint (default: the elbows and knees) it changes only how the
two bones share their combined weight (s = w_lower / (w_upper + w_lower), the
clavicle and upper arm at a shoulder, the forearm and hand at a wrist); every other group
and each vertex's total are unchanged, so the weights stay normalised and the
influence count stays the same or grows by one. `smooth` widens the blend
(Laplacian smoothing of s inside the joint radius), `sharpen` narrows it
(s pushed towards 0 or 1 around its 0.5 crossing). Coincident vertices get
identical weights, so seams cannot open. Exploration only: no rig, no
helpers, no new joints.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

import bpy
from mathutils import Vector

HINGES = {
    'LeftElbow': ('v4LeftUpperArm', 'v4LeftForearm'),
    'RightElbow': ('v4RightUpperArm', 'v4RightForearm'),
    'LeftKnee': ('v4LeftUpperLeg', 'v4LeftLowerLeg'),
    'RightKnee': ('v4RightUpperLeg', 'v4RightLowerLeg'),
    'LeftShoulder': ('v4LeftClavicle', 'v4LeftUpperArm'),
    'RightShoulder': ('v4RightClavicle', 'v4RightUpperArm'),
    'LeftWrist': ('v4LeftForearm', 'v4LeftHand'),
    'RightWrist': ('v4RightForearm', 'v4RightHand'),
}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--mode', choices=['smooth', 'sharpen'], required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--radius', type=float, default=0.12)
    parser.add_argument('--iterations', type=int, default=12)
    parser.add_argument('--gain', type=float, default=2.5, help='sharpen slope at s = 0.5')
    parser.add_argument('--joints', default='LeftElbow,RightElbow,LeftKnee,RightKnee')
    args = parser.parse_args(sys.argv[sys.argv.index('--') + 1:])
    body = bpy.data.objects['rowplayAthlete']
    rig = next(m.object for m in body.modifiers if m.type == 'ARMATURE')
    mesh = body.data
    to_body = body.matrix_world.inverted() @ rig.matrix_world
    groups = {g.name: g.index for g in body.vertex_groups}
    n = len(mesh.vertices)
    weights = [None] * n
    for v in mesh.vertices:
        weights[v.index] = {g.group: g.weight for g in v.groups if g.weight > 0}
    neighbours = [[] for _ in range(n)]
    for e in mesh.edges:
        a, b = e.vertices
        neighbours[a].append(b)
        neighbours[b].append(a)
    coincident = {}
    for v in mesh.vertices:
        coincident.setdefault(tuple(round(c, 6) for c in v.co), []).append(v.index)
    report = {}
    for joint in args.joints.split(','):
        upper, lower = HINGES[joint]
        gu, gl = groups[upper], groups[lower]
        centre = to_body @ rig.data.bones[lower].head_local
        region = [v.index for v in mesh.vertices
                  if (v.co - centre).length < args.radius
                  and weights[v.index].get(gu, 0) + weights[v.index].get(gl, 0) > 1e-6]
        inside = set(region)
        pair = {i: weights[i].get(gu, 0) + weights[i].get(gl, 0) for i in region}
        share = {i: weights[i].get(gl, 0) / pair[i] for i in region}
        before = dict(share)
        if args.mode == 'smooth':
            for _ in range(args.iterations):
                nxt = {}
                for i in region:
                    nb = [share[j] if j in inside else
                          (weights[j].get(gl, 0) / max(weights[j].get(gu, 0) + weights[j].get(gl, 0), 1e-9)
                           if weights[j].get(gu, 0) + weights[j].get(gl, 0) > 1e-6 else share[i])
                          for j in neighbours[i]]
                    # Radial falloff: full smoothing at the joint, none at the radius.
                    r = (mesh.vertices[i].co - centre).length / args.radius
                    k = 0.5 * (1 - r * r) ** 2
                    nxt[i] = share[i] + k * ((sum(nb) / len(nb) if nb else share[i]) - share[i])
                share = nxt
        else:
            for i in region:
                r = (mesh.vertices[i].co - centre).length / args.radius
                blend = (1 - r * r) ** 2
                sharp = min(1.0, max(0.0, 0.5 + args.gain * (share[i] - 0.5)))
                share[i] = share[i] + blend * (sharp - share[i])
        # Coincident vertices share one value.
        for ids in coincident.values():
            hit = [i for i in ids if i in inside]
            if len(hit) > 1:
                mean = sum(share[i] for i in hit) / len(hit)
                for i in hit:
                    share[i] = mean
        changed = 0
        for i in region:
            s = min(1.0, max(0.0, share[i]))
            wu, wl = pair[i] * (1 - s), pair[i] * s
            if abs(s - before[i]) > 1e-6:
                changed += 1
            for g, w in ((gu, wu), (gl, wl)):
                vg = body.vertex_groups[g]
                if w > 1e-6:
                    vg.add([i], w, 'REPLACE')
                elif g in weights[i]:
                    vg.remove([i])
        counts = [sum(1 for g in mesh.vertices[i].groups if g.weight > 0) for i in region]
        report[joint] = {'regionVertices': len(region), 'changed': changed,
                         'maxInfluences': max(counts) if counts else 0,
                         'meanAbsShareChange': sum(abs(min(1, max(0, share[i])) - before[i]) for i in region)
                         / max(len(region), 1)}
    over = sum(1 for v in mesh.vertices if sum(1 for g in v.groups if g.weight > 0) > 4)
    if over:
        raise ValueError(f'{over} vertices now carry more than four influences')
    args.output.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=str(args.output.resolve()), compress=False, copy=True)
    print('WEIGHTS_RESULT ' + json.dumps({'mode': args.mode, 'radius': args.radius, 'iterations': args.iterations,
                                          'gain': args.gain, 'joints': report,
                                          'source': Path(bpy.data.filepath).name,
                                          'sha256': hashlib.sha256(args.output.read_bytes()).hexdigest()}))


main()
