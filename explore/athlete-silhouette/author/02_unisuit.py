# SPDX-License-Identifier: GPL-3.0-or-later
"""PR 2, the sleeveless unisuit: the cut made in rowplay-athlete.blend.

Edit mode on `rowplayAthlete`, Basis key active. Each side:

1. Select the torso's and the shoulder's faces (face sets 1 and 20 or 21)
   above 1.22 m on that side.
2. Mesh > Bisect with one plane, nothing cleared or filled. The plane
   passes over the shoulder 0.150 m from the mid-plane at 1.545 m and
   leaves the flank 0.05 m under the armpit's fold, leaning out 8.6 degrees
   from the vertical: a first cut through the fold itself (12.8 degrees)
   showed a notched border at the SkiErg catch. It cuts one closed edge loop: the armhole.
3. Select the fabric and trim faces of that selection outside the plane
   (the sleeve, its hem band and the shoulder cap) and assign them the
   skin material.

The surface is one continuous skin, so the suit has no inside to show: the
armhole is a role border on it. Then, for the loop's new vertices only,
the weights Bisect interpolated are cut to the four largest and
normalised (`limit_new_weights`): the exporter refuses a fifth influence.
"""
from mathutils import Vector

A = bpy.app.driver_namespace['author']
TOP = 0.150       # the strap's outer edge over the shoulder, metres from the mid-plane
TOP_Z = 1.545
NORMAL = (0.989, 0.0, -0.150)
FLOOR = 1.22

for side, sx, arm_set in (('Left', -1.0, 20), ('Right', 1.0, 21)):
    co = Vector((sx * TOP, 0.0, TOP_Z))
    no = Vector((-sx * NORMAL[0], NORMAL[1], NORMAL[2])).normalized()

    def near(f, face_set, role, sx=sx, arm_set=arm_set):
        c = f.calc_center_median()
        return face_set in (1, arm_set) and c.x * sx > 0 and c.z > FLOOR

    def outside(f, face_set, role, co=co, no=no, near=near):
        return (near(f, face_set, role) and role in ('athlete-fabric', 'athlete-trim')
                and (f.calc_center_median() - co).dot(no) < 0)

    A['select_faces'](near)
    A['bisect'](f'armhole{side}', tuple(co), tuple(no))
    A['select_faces'](outside)
    A['assign_role'](f'sleeve{side}ToSkin', 'athlete-skin')
