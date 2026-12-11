# SPDX-License-Identifier: GPL-3.0-or-later
"""PR 1, the rower's build: the presses made in rowplay-athlete.blend.

Edit mode on `rowplayAthlete`, Basis key active, the hands, head, feet and
eyes hidden (`hide_frozen`). Every press is Shrink/Fatten (Alt-S) with
proportional editing, connected, smooth falloff, on the vertex nearest the
named point. The upper arm is its mid edge loop scaled (S) across the bone:
Shrink/Fatten there folds the sleeve hem's ridge over itself. Points are in the
rest pose, metres, Blender axes (-y front, +y back, z up), given for the
left side (x < 0); the mesh is not mirror-symmetric (up to 12 mm), so the
right side gets its own press at the mirrored point.

Aim (REPORT.md, Kerr et al. 2007): redistribute, not add. Wider latissimus
and trapezius for a V-taper from behind, a leaner upper arm, hips and front.
No press on the legs below the hip: the report's quadriceps and
gastrocnemius fields made the knee worse. No press on the glutes or under the pelvis: a
3 mm press on the upper glute took 1 mm off the seat contact at the finish, so
the seat keeps its glute volume and the hips lose theirs at the side.
"""
A = bpy.app.driver_namespace['author']
both, fatten, scale_loop = A['both'], A['fatten'], A['scale_loop']

# The back: a V-taper.
# The latissimus presses stop short of the arm: a press that reaches the
# inner arm through the armpit folds the sleeve hem's close loops.
both('latissimus', (-0.150, 0.082, 1.27), 11, 0.10)
both('latissimusUpper', (-0.165, 0.085, 1.32), 6, 0.05)
both('trapeziusUpper', (-0.095, 0.035, 1.565), 8, 0.07)
both('trapeziusMiddle', (-0.075, 0.100, 1.46), 5, 0.08)
both('deltoidPosterior', (-0.215, 0.080, 1.45), 5, 0.06)
both('deltoidLateral', (-0.250, 0.020, 1.445), 5, 0.06)
both('erectorSpinaeLow', (-0.040, 0.105, 1.10), 4, 0.07)
both('erectorSpinaeHigh', (-0.040, 0.105, 1.24), 4, 0.07)

# Leaner: the upper arm by its mid loop, the flanks, the hip's side, the front.
for side, sx in (('Left', 1), ('Right', -1)):
    bone = bpy.data.objects['rowplay-athlete-root'].data.bones[f'athlete{side}UpperArm']
    mid = bone.head_local.lerp(bone.tail_local, 0.5)
    scale_loop(f'upperArm{side}', tuple(mid), tuple(bone.tail_local - bone.head_local), 0.92, 0.08)
both('flank', (-0.165, 0.000, 1.13), -3, 0.07)
both('hipSide', (-0.192, -0.050, 0.925), -5, 0.09)
both('chestFront', (-0.075, -0.100, 1.37), -5, 0.09)
fatten('belly', (0.000, -0.110, 1.10), -5, 0.11)
