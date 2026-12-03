# SPDX-License-Identifier: GPL-3.0-or-later
"""Corrective-shape drivers, one definition for the CPU and the QML probe.

Exploration only. Two kinds:

- `angle` (elbow, knee): the included angle at the hinge from three joint
  positions; the weight ramps linearly from 0 at REST_DEG to 1 at the angle
  of the pose the shape was derived at, and is held at 1 beyond it.
- `rotation` (shoulder, wrist): the angle between the child's local
  rotation in its parent's frame and the key pose's; the weight is 1 at the
  key and falls linearly to 0 at the bind pose's distance from the key. The
  included angle cannot drive a ball joint: an arm raised overhead and an
  arm at rest make about the same angle with the clavicle line. The rig puts
  the forearm's roll at the wrist (up to 67 degrees of twist on the BikeErg),
  which the included angle cannot see either.

`variants.py` writes the same arithmetic in JavaScript (`QML_DRIVERS`); the
native capture logs the weights it used (`EXPLORE_MORPH`), so the two can be
compared frame by frame.
"""
import numpy as np

from contact_skin import matrix

REST_DEG = 175.0
# Semantic joint-node indices of ReplayScene.qml's `jointNodes`.
NODE_INDEX = {
    'v4Hips': 0, 'v4Spine': 1, 'v4Chest': 2, 'v4Neck': 3, 'v4Head': 4,
    'v4LeftClavicle': 5, 'v4LeftUpperArm': 6, 'v4LeftForearm': 7, 'v4LeftHand': 8,
    'v4RightClavicle': 9, 'v4RightUpperArm': 10, 'v4RightForearm': 11, 'v4RightHand': 12,
    'v4LeftUpperLeg': 13, 'v4LeftLowerLeg': 14, 'v4LeftFoot': 15,
    'v4RightUpperLeg': 16, 'v4RightLowerLeg': 17, 'v4RightFoot': 18,
}


def orthonormal(m):
    u, _, vt = np.linalg.svd(np.asarray(m)[:3, :3])
    r = u @ vt
    if np.linalg.det(r) < 0:
        u[:, -1] *= -1
        r = u @ vt
    return r


def rotation_between_deg(r1, r2):
    return float(np.degrees(np.arccos(np.clip((np.trace(r1.T @ r2) - 1) / 2, -1, 1))))


def included_angle_deg(record, a, b, c):
    pa, pb, pc = (matrix(record['nodes'][n])[:3, 3] for n in (a, b, c))
    u, v = pa - pb, pc - pb
    return float(np.degrees(np.arccos(np.clip(u @ v / np.linalg.norm(u) / np.linalg.norm(v), -1, 1))))


def local_axes(record, parent, child):
    """Columns: the child's local axes in its parent's frame (Qt's matrices)."""
    return orthonormal(matrix(record['nodes'][parent])).T @ orthonormal(matrix(record['nodes'][child]))


def spec(joint, bones, record, bind):
    """The driver of a shape derived at `record`; `bind` maps joint -> bind world matrix."""
    if 'Shoulder' in joint or 'Wrist' in joint:
        parent, child = bones[0], bones[1]
        key = local_axes(record, parent, child)
        rest = orthonormal(bind[parent]).T @ orthonormal(bind[child])
        return {'kind': 'rotation', 'parent': parent, 'child': child,
                'nodes': [NODE_INDEX[parent], NODE_INDEX[child]],
                'keyAxes': key.T.tolist(),  # keyAxes[i] = local axis i
                'restKeyDeg': rotation_between_deg(rest, key)}
    return {'kind': 'angle', 'bones': list(bones), 'nodes': [NODE_INDEX[b] for b in bones],
            'keyDeg': included_angle_deg(record, *bones), 'restDeg': REST_DEG}


def weight(driver, record):
    if driver['kind'] == 'rotation':
        theta = rotation_between_deg(local_axes(record, driver['parent'], driver['child']),
                                     np.array(driver['keyAxes']).T)
        return float(np.clip(1 - theta / driver['restKeyDeg'], 0, 1))
    angle = included_angle_deg(record, *driver['bones'])
    return float(np.clip((driver['restDeg'] - angle) / (driver['restDeg'] - driver['keyDeg']), 0, 1))
