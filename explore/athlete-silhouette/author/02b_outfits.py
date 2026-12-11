# SPDX-License-Identifier: GPL-3.0-or-later
"""PR 2, the outfit regions: the edit made in rowplay-athlete.blend after
the armhole cut (`02_unisuit.py`), for an outfit per sport (ADR 0026).

Edit mode on `rowplayAthlete`, Basis key active, everything revealed.

1. Eight new material slots after the eight roles, one per outfit region,
   each with a copy of the material of the role the region has in the
   rowing suit (`add_region`). The file as saved is the rower.
2. Each arm: Mesh > Bisect on the arm's faces (face set 20 or 21), one
   plane across the upper arm at 0.55 of its length. It cuts one closed
   edge loop of 48 edges, the short sleeve's hem. The mesh's own rings
   round the upper arm lean up to 55 mm along it, so none is a hem.
3. Each wrist and each thigh: no cut. The mesh has a closed ring of quads
   at the wrist joint (44 edges) and one 0.16 of the thigh's length above
   the knee joint (36 edges, within 10 mm of a plane); Select > Select
   Loops > Edge Loops on one of its edges (`edge_loop`).
4. The regions are assigned by Select Linked between those loops
   (`grow_faces`), on the skin faces of each side:
   the hand from the wrist ring; the lower sleeve between the wrist ring
   and the sleeve loop; the upper sleeve from the sleeve loop to the
   armhole; the lower leg below the knee ring, to the shoe; the thigh
   from the knee ring up to the suit's leg hem. The hem's row of trim
   faces is the thigh hem.
5. The headband: Mesh > Bisect twice on the head's faces (face sets 17, 2
   and 3: not the ears), two parallel planes 40 mm apart that fall 1 in 10
   to the back, the lower through the brow 1.790 m up at the front. That
   is over the ears' tops. The faces between them are the headband: its
   part on the skin one region, its part on the hair the other.
6. For the new vertices, the weights Bisect interpolated are held to four
   influences (`limit_new_weights`: none needed it).

Nothing moves: every vertex the file had is where it was, and each new one
is on an edge it had.
"""
from mathutils import Vector

A = bpy.app.driver_namespace['author']
SLEEVE = 0.55        # of the upper arm, from the shoulder joint
KNEE = 0.84          # of the thigh, from the hip joint
BROW = Vector((0.0, -0.15, 1.79))
SLOPE = Vector((0.0, 0.1, 1.0)).normalized()
BAND = 0.040
HEAD = (17, 2, 3)
REGION = 'athlete-region-'

FIRST_NEW = len(A['edit_bm']().verts)
for region, role in (('upper-sleeve', 'skin'), ('lower-sleeve', 'skin'), ('hand', 'skin'),
                     ('thigh-hem', 'trim'), ('thigh', 'skin'), ('lower-leg', 'skin'),
                     ('headband-brow', 'skin'), ('headband-hair', 'hair')):
    A['add_region'](REGION + region, 'athlete-' + role)

joint = A['joints']()
for side, sx, arm_set in (('Left', -1.0, 20), ('Right', 1.0, 21)):
    shoulder, elbow = joint[f'athlete{side}UpperArm'], joint[f'athlete{side}Forearm']
    co, no = shoulder.lerp(elbow, SLEEVE), (elbow - shoulder).normalized()
    A['select_faces'](lambda f, face_set, role, co=co, no=no, arm_set=arm_set:
                      face_set == arm_set and abs((f.calc_center_median() - co).dot(no)) < 0.06)
    A['bisect'](f'shortSleeve{side}', tuple(co), tuple(no))

for side, sx in (('Left', -1.0), ('Right', 1.0)):
    shoulder, elbow, wrist = (joint[f'athlete{side}{part}'] for part in ('UpperArm', 'Forearm', 'Hand'))
    hip, knee, ankle = (joint[f'athlete{side}{part}'] for part in ('UpperLeg', 'LowerLeg', 'Foot'))
    wrist_ring, _ = A['edge_loop'](f'wrist{side}', wrist, wrist - elbow)
    knee_ring, _ = A['edge_loop'](f'aboveKnee{side}', hip.lerp(knee, KNEE), knee - hip)
    sleeve_loop = {e.index for e in A['edit_bm']().edges
                   if min(v.index for v in e.verts) >= FIRST_NEW and e.verts[0].co.x * sx > 0}

    def skin(f, face_set, role, sx=sx):
        return role == 'athlete-skin' and f.calc_center_median().x * sx > 0

    for name, seed, barriers in (
            ('hand', wrist.lerp(joint[f'athlete{side}Fingers'], 0.5), wrist_ring),
            ('lower-sleeve', elbow.lerp(wrist, 0.5), wrist_ring | sleeve_loop),
            ('upper-sleeve', shoulder.lerp(elbow, 0.3), sleeve_loop),
            ('lower-leg', knee.lerp(ankle, 0.5), knee_ring),
            ('thigh', hip.lerp(knee, 0.7), knee_ring)):
        A['grow_faces'](seed, barriers, skin)
        A['assign_role'](f'{name}{side}', REGION + name)
    A['select_faces'](lambda f, face_set, role, sx=sx: role == 'athlete-trim'
                      and f.calc_center_median().x * sx > 0 and 0.6 < f.calc_center_median().z < 0.95)
    A['assign_role'](f'thigh-hem{side}', REGION + 'thigh-hem')

for name, offset in (('headbandLower', 0.0), ('headbandUpper', BAND)):
    co = BROW + SLOPE * offset
    A['select_faces'](lambda f, face_set, role, co=co:
                      face_set in HEAD and abs((f.calc_center_median() - co).dot(SLOPE)) < 0.03)
    A['bisect'](name, tuple(co), tuple(SLOPE))


def band(f, face_set, role):
    return face_set in HEAD and 0 < (f.calc_center_median() - BROW).dot(SLOPE) < BAND


for part, role in (('brow', 'athlete-skin'), ('hair', 'athlete-hair')):
    A['select_faces'](lambda f, face_set, r, role=role: band(f, face_set, r) and r == role)
    A['assign_role'](f'headband-{part}', REGION + 'headband-' + part)

A['mode']('OBJECT')
A['limit_new_weights'](FIRST_NEW)
