# SPDX-License-Identifier: GPL-3.0-or-later
"""The SkiErg reference strokes: one cycle of double poling for each glide.

`export_athlete.py` calls `author(rig, body)` on the source .blend, which has
no animation and does not change. The GLB gets one glTF animation for each
stroke, `SkiErgStroke <meters> m`, with the extras `rowplayStrokeMeters` and
`rowplayPolePivot`. The key table below is the reviewed input (ADR 0016).

The controls are cyclic F-curves on an object that the export does not
include. A control has a key only where a source or a stated authoring choice
gives a value. At each frame the script reads the controls, sets the 19
semantic bones in closed form and keys them. The cycle is one second: frame k
of `SAMPLES` is cycle position k / `SAMPLES`, with the plant at 0 and
pole-off at `SHARE`.

Sources: [S] Stöggl and Holmberg 2016, flat at 24 km/h. [H] Holmberg et al.
2005. [Z] Zhu et al. 2024. `docs/athlete-motion.md` has the full citations.
"""

import math

NAME = 'SkiErgStroke'
CONTROLS = 'rowplay-skierg-controls'
SAMPLES = 120
# stroke_model::SKIERG_POLING_SHARE: the shares of [H] and [Z], weighted by
# their participants.
SHARE = (11 * 0.269 + 5 * 0.26) / 16
# ski_equipment::POLE_LENGTH, grip centre to tip, in metres.
POLE = 1.564610722
# pose::geometry::SKI_CONTACT_Y and SKI_FOOT, in the rig frame (x to the
# side, y up, z forward).
SNOW = 0.055
FOOT = (0.15, 0.055, 0.18)
# The channel radius of the closed fist about the pole handle, in metres
# (hand_grip::HAND_FIST_REFERENCE_GRIP_RADIUS). It is the distance of the
# grip centre from the contact point of the palm, along the palm normal.
GRIP_RADIUS = 0.016
# The pivot range of the pole in each closed hand, in degrees
# (grip::ski_pole_pivot). At 0 the pole is square across the hand. A positive
# value turns the top of the pole to the fingers.
POLE_PIVOT = {'Left': (0.0, 22.21), 'Right': (0.0, 20.69)}
# The highest point of the hands in the recovery, in metres above the eyes.
# This is an authoring choice: "at about eye level or slightly above".
TOP_ABOVE_EYES = 0.03
# The counter-tilt of the head against the inclination of the thorax. This is
# an inference: no source gives the head.
HEAD_COUNTER_TILT = 0.38

DEG = math.pi / 180
# The 19 semantic bones, parents first.
SEMANTIC = tuple('athlete' + n for n in (
    'Hips', 'Spine', 'Chest', 'Neck', 'Head',
    'LeftClavicle', 'LeftUpperArm', 'LeftForearm', 'LeftHand',
    'RightClavicle', 'RightUpperArm', 'RightForearm', 'RightHand',
    'LeftUpperLeg', 'LeftLowerLeg', 'LeftFoot', 'RightUpperLeg', 'RightLowerLeg', 'RightFoot'))
POLING, RECOVERY = 'poling', 'recovery'


def frame_of(phase, fraction):
    position = SHARE * fraction if phase == POLING else SHARE + (1 - SHARE) * fraction
    return position * SAMPLES


# The sourced keys: (phase, fraction of the phase, mean in degrees in the
# published convention, SD). The Rust checks measure a departure in SD.
ELBOW = [(POLING, 0.0, 77, 8), (POLING, 0.30, 57, 8), (POLING, 1.0, 129, 9)]
HIP = [(POLING, 0.0, 126, 13), (POLING, 0.13 / 0.30, 97, 8), (POLING, 1.0, 98, 7),
       (RECOVERY, 0.626, 170, 8)]
KNEE = [(POLING, 0.0, 141, 8), (POLING, 0.5, 125, 6), (POLING, 1.0, 128, 7),
        (RECOVERY, 0.807, 167, 6)]
ANKLE = [(POLING, 0.0, 70, 4), (POLING, 0.11 / 0.30, 65, 3), (POLING, 1.0, 76, 5),
         (RECOVERY, 0.807, 105, 8)]
THORAX = [(POLING, 0.0, 42, 5), (POLING, 1.0, 71, 5)]
POLE_ANGLE = [(POLING, 0.0, 85.72, 2.08), (POLING, 1.0, 25, 1)]
# The tip ahead of the toe at the plant and behind it at pole-off, in metres:
# mean and SD ([S]: 36.5 ± 12.7 cm and 165 ± 13 cm).
TIP_AHEAD = (0.365, 0.127)
TIP_BEHIND = (1.65, 0.13)
SOURCED = {'hip': HIP, 'knee': KNEE, 'ankle': ANKLE, 'thorax': THORAX, 'pole': POLE_ANGLE}

# Authoring defaults with no source, for the grip (rig frame, metres) and the
# pole angle (degrees) out of contact. The contact phase supplies the ends
# (`Stroke.recovery_ends`).
RECOVERY_GRIP_HEIGHT = [(RECOVERY, 0.35, 1.10)]
# The forward keys hold the hands near the shoulders, thus the elbow keeps
# `FREE_ELBOW_FLEXION`. The trunk is upright in mid-recovery and comes
# forward late, thus the hands come forward late also (the key at 0.92).
RECOVERY_GRIP_FORWARD = [(RECOVERY, 0.35, 0.22), (RECOVERY, 0.80, 0.40), (RECOVERY, 0.92, 0.48)]
# The position of the highest point of the hands (`TOP_ABOVE_EYES`), as a
# fraction of the recovery.
RECOVERY_TOP = 0.80
# The pole angle to the ground out of contact, in degrees.
RECOVERY_POLE_ANGLE = [(RECOVERY, 0.35, 35), (RECOVERY, RECOVERY_TOP, 68)]
# The maximum depth of the tip below the snow out of contact, in metres.
# This is the numerical tolerance of the check (0.1 mm), not an allowance.
SNOW_TOLERANCE = 1e-4
# The minimum elbow flexion out of contact, in degrees: the elbow at pole-off
# in Table 3 of [H], 160 ± 10 with the SD included.
FREE_ELBOW_FLEXION = 20.0

# The clips, one for each glide. A stroke of replay distance `meters` moves
# the tip by `meters × SHARE` in contact. Each clip sets:
# - `tip_ahead`, in metres: the tip ahead of the toe at the plant. This value
#   and the tip behind the toe at pole-off must be in 2 SD of the means of [S].
# - `placed`: sourced keys that are not at their mean, (phase, fraction,
#   value). Each must be in 2 SD of its mean (`docs/athlete-motion.md`).
# - `tip_lateral`, in metres: the distance of the tip from the midline.
# - `pole_middle`: the pole angle between the plant and pole-off, in degrees,
#   (phase, fraction, value). It has no source.
# - `arm`: (phase, fraction, turn, pivot, swivel), in degrees. At each sample
#   each arm must be in each range of `joint_angles`. The replay refuses a
#   clip that is not (`BodySolver::new`, `StrokeRange`).
#   - `turn`: the roll of the hand about the pole, from knuckles forward.
#   - `pivot`: the pivot of the pole in the closed hand, in `POLE_PIVOT`.
#   - `swivel`: the position of the elbow on its circle, as `arm_ik::ArmIk`
#     measures it. 0 is down from the thorax, and 90 is out to the side.
CLIPS = [
    {
        # The shortest glide that the sources permit: the two tips are near
        # 2 SD short.
        'meters': 5.7,
        'tip_ahead': 0.12,
        'placed': {
            'knee': [(POLING, 1.0, 121)],
            'thorax': [(POLING, 0.0, 34)],
            'pole': [(POLING, 0.0, 81.8), (POLING, 1.0, 23.2)],
        },
        'tip_lateral': 0.3,
        'pole_middle': [(POLING, 0.3, 59)],
        'arm': [
            (POLING, 0.0, 30.0, 20.69, 50.0), (POLING, 0.0601, 30.0, 20.69, 50.0),
            (POLING, 0.1202, 25.0, 20.69, 45.0), (POLING, 0.1803, 25.0, 20.69, 50.0),
            (POLING, 0.2404, 35.0, 20.69, 70.0), (POLING, 0.3005, 25.0, 20.69, 60.0),
            (POLING, 0.3606, 30.0, 20.69, 65.0), (POLING, 0.4208, 20.0, 20.69, 55.0),
            (POLING, 0.4809, 0.0, 20.69, 35.0), (POLING, 0.541, -5.0, 20.69, 35.0),
            (POLING, 0.6011, -10.0, 20.69, 30.0), (POLING, 0.6612, -15.0, 20.69, 30.0),
            (POLING, 0.7213, -15.0, 20.69, 30.0), (POLING, 0.7814, -10.0, 20.69, 30.0),
            (POLING, 0.8415, 5.0, 20.69, 30.0), (POLING, 0.9016, 20.0, 20.69, 30.0),
            (POLING, 0.9617, 20.0, 5.2, 30.0), (RECOVERY, 0.0297, 25.0, 0.0, 30.0),
            (RECOVERY, 0.0733, 30.0, 0.0, 30.0), (RECOVERY, 0.1169, 35.0, 0.0, 30.0),
            (RECOVERY, 0.1605, 35.0, 0.0, 30.0), (RECOVERY, 0.2042, 35.0, 0.0, 30.0),
            (RECOVERY, 0.2478, 35.0, 0.0, 30.0), (RECOVERY, 0.2914, 30.0, 10.3, 40.0),
            (RECOVERY, 0.335, 25.0, 20.69, 40.0), (RECOVERY, 0.3786, 10.0, 20.69, 40.0),
            (RECOVERY, 0.4222, 10.0, 20.69, 55.0), (RECOVERY, 0.4658, 10.0, 20.69, 65.0),
            (RECOVERY, 0.5094, 10.0, 20.69, 70.0), (RECOVERY, 0.553, 0.0, 20.69, 65.0),
            (RECOVERY, 0.5966, 15.0, 20.69, 80.0), (RECOVERY, 0.6402, 15.0, 20.69, 80.0),
            (RECOVERY, 0.6838, 15.0, 20.69, 80.0), (RECOVERY, 0.7275, 15.0, 20.69, 80.0),
            (RECOVERY, 0.7711, 35.0, 20.69, 100.0), (RECOVERY, 0.8147, 30.0, 20.69, 90.0),
            (RECOVERY, 0.8583, 25.0, 20.69, 80.0), (RECOVERY, 0.9019, 10.0, 20.69, 50.0),
            (RECOVERY, 0.9455, 20.0, 20.69, 65.0), (RECOVERY, 0.9891, 20.0, 20.69, 45.0),
        ],
    },
    {
        # The same placements as the 5.7 m clip.
        'meters': 6.5,
        'tip_ahead': 0.2,
        'placed': {
            'knee': [(POLING, 1.0, 121)],
            'thorax': [(POLING, 0.0, 34)],
            'pole': [(POLING, 0.0, 81.8), (POLING, 1.0, 23.2)],
        },
        'tip_lateral': 0.3,
        'pole_middle': [(POLING, 0.3, 59)],
        'arm': [
            (POLING, 0.0, 20.0, 20.69, 50.0), (POLING, 0.0601, 20.0, 20.69, 50.0),
            (POLING, 0.1202, 20.0, 20.69, 50.0), (POLING, 0.1803, 30.0, 20.69, 65.0),
            (POLING, 0.2404, 25.0, 20.69, 60.0), (POLING, 0.3005, 15.0, 20.69, 50.0),
            (POLING, 0.3606, 20.0, 20.69, 55.0), (POLING, 0.4208, 15.0, 20.69, 45.0),
            (POLING, 0.4809, -5.0, 20.69, 30.0), (POLING, 0.541, -15.0, 20.69, 25.0),
            (POLING, 0.6011, -20.0, 20.69, 25.0), (POLING, 0.6612, -25.0, 20.69, 25.0),
            (POLING, 0.7213, -25.0, 20.69, 25.0), (POLING, 0.7814, -20.0, 20.69, 25.0),
            (POLING, 0.8415, -10.0, 20.69, 25.0), (POLING, 0.9016, 15.0, 20.69, 25.0),
            (POLING, 0.9617, 20.0, 0.0, 25.0), (RECOVERY, 0.0297, 25.0, 5.2, 25.0),
            (RECOVERY, 0.0733, 25.0, 5.2, 25.0), (RECOVERY, 0.1169, 25.0, 5.2, 25.0),
            (RECOVERY, 0.1605, 25.0, 5.2, 25.0), (RECOVERY, 0.2042, 25.0, 5.2, 25.0),
            (RECOVERY, 0.2478, 25.0, 10.3, 35.0), (RECOVERY, 0.2914, 25.0, 15.5, 35.0),
            (RECOVERY, 0.335, 20.0, 20.69, 35.0), (RECOVERY, 0.3786, 5.0, 20.69, 35.0),
            (RECOVERY, 0.4222, 5.0, 20.69, 45.0), (RECOVERY, 0.4658, 5.0, 20.69, 55.0),
            (RECOVERY, 0.5094, 10.0, 20.69, 65.0), (RECOVERY, 0.553, 10.0, 20.69, 70.0),
            (RECOVERY, 0.5966, 0.0, 20.69, 65.0), (RECOVERY, 0.6402, 5.0, 20.69, 70.0),
            (RECOVERY, 0.6838, 15.0, 20.69, 80.0), (RECOVERY, 0.7275, 20.0, 20.69, 85.0),
            (RECOVERY, 0.7711, 35.0, 20.69, 100.0), (RECOVERY, 0.8147, 25.0, 20.69, 85.0),
            (RECOVERY, 0.8583, 25.0, 20.69, 80.0), (RECOVERY, 0.9019, 25.0, 20.69, 70.0),
            (RECOVERY, 0.9455, 20.0, 20.69, 65.0), (RECOVERY, 0.9891, 25.0, 20.69, 60.0),
        ],
    },
    {
        # The replay distance of a stroke that has no data (`stroke_model`).
        'meters': 8.0,
        'tip_ahead': 0.415,
        'placed': {
            'knee': [(POLING, 1.0, 121)],
            'thorax': [(POLING, 1.0, 76)],
            'pole': [(POLING, 1.0, 26.9)],
        },
        'tip_lateral': 0.3,
        'pole_middle': [(POLING, 0.3, 59)],
        'arm': [
            (POLING, 0.0, 20.0, 20.69, 40.0), (POLING, 0.0601, 20.0, 20.69, 40.0),
            (POLING, 0.1202, 20.0, 20.69, 40.0), (POLING, 0.1803, 20.0, 20.69, 45.0),
            (POLING, 0.2404, 20.0, 20.69, 45.0), (POLING, 0.3005, 20.0, 20.69, 50.0),
            (POLING, 0.3606, 20.0, 20.69, 45.0), (POLING, 0.4208, 20.0, 20.69, 35.0),
            (POLING, 0.4809, 10.0, 20.69, 25.0), (POLING, 0.541, -10.0, 20.69, 10.0),
            (POLING, 0.6011, -20.0, 20.69, 10.0), (POLING, 0.6612, -40.0, 20.69, 50.0),
            (POLING, 0.7213, -50.0, 20.69, 45.0), (POLING, 0.7814, -50.0, 20.69, 45.0),
            (POLING, 0.8415, -30.0, 10.3, 40.0), (POLING, 0.9016, -10.0, 0.0, 20.0),
            (POLING, 0.9617, 10.0, 0.0, 10.0), (RECOVERY, 0.0297, 20.0, 0.0, -5.0),
            (RECOVERY, 0.0733, 20.0, 0.0, 0.0), (RECOVERY, 0.1169, 20.0, 5.2, 0.0),
            (RECOVERY, 0.1605, 20.0, 15.5, 5.0), (RECOVERY, 0.2042, 20.0, 20.69, 25.0),
            (RECOVERY, 0.2478, 15.0, 20.69, 25.0), (RECOVERY, 0.2914, 10.0, 20.69, 25.0),
            (RECOVERY, 0.335, 5.0, 20.69, 25.0), (RECOVERY, 0.3786, 5.0, 20.69, 35.0),
            (RECOVERY, 0.4222, 5.0, 20.69, 40.0), (RECOVERY, 0.4658, 5.0, 20.69, 50.0),
            (RECOVERY, 0.5094, 5.0, 20.69, 55.0), (RECOVERY, 0.553, 10.0, 20.69, 65.0),
            (RECOVERY, 0.5966, 10.0, 20.69, 70.0), (RECOVERY, 0.6402, 10.0, 20.69, 75.0),
            (RECOVERY, 0.6838, 30.0, 20.69, 95.0), (RECOVERY, 0.7275, 35.0, 20.69, 100.0),
            (RECOVERY, 0.7711, 25.0, 20.69, 85.0), (RECOVERY, 0.8147, 20.0, 20.69, 75.0),
            (RECOVERY, 0.8583, 30.0, 20.69, 80.0), (RECOVERY, 0.9019, 15.0, 20.69, 55.0),
            (RECOVERY, 0.9455, 20.0, 20.69, 55.0), (RECOVERY, 0.9891, 15.0, 20.69, 35.0),
        ],
    },
    {
        # The longest glide in 2 SD of the two tips, with a small margin.
        'meters': 9.4,
        'tip_ahead': 0.6,
        'placed': {
            'knee': [(POLING, 1.0, 116)],
            'thorax': [(POLING, 0.0, 51), (POLING, 1.0, 80)],
            'pole': [(POLING, 0.0, 89.8), (POLING, 1.0, 26.9)],
            'hip': [(POLING, 1.0, 111)],
            'ankle': [(POLING, 1.0, 85)],
        },
        'tip_lateral': 0.3,
        'pole_middle': [(POLING, 0.3, 59)],
        'arm': [
            (POLING, 0.0, 20.0, 20.69, 15.0), (POLING, 0.0601, 20.0, 20.69, 15.0),
            (POLING, 0.1202, 20.0, 20.69, 15.0), (POLING, 0.1803, 20.0, 20.69, 20.0),
            (POLING, 0.2404, 20.0, 20.69, 25.0), (POLING, 0.3005, 20.0, 20.69, 35.0),
            (POLING, 0.3606, 25.0, 20.69, 30.0), (POLING, 0.4208, 20.0, 20.69, 15.0),
            (POLING, 0.4809, 15.0, 20.69, 10.0), (POLING, 0.541, -5.0, 20.69, 0.0),
            (POLING, 0.6011, -20.0, 20.69, 0.0), (POLING, 0.6612, -30.0, 20.69, 25.0),
            (POLING, 0.7213, -45.0, 20.69, 40.0), (POLING, 0.7814, -45.0, 20.69, 40.0),
            (POLING, 0.8415, -40.0, 20.69, 40.0), (POLING, 0.9016, -30.0, 5.2, 40.0),
            (POLING, 0.9617, -10.0, 0.0, 40.0), (RECOVERY, 0.0297, 10.0, 0.0, 10.0),
            (RECOVERY, 0.0733, 10.0, 10.3, 10.0), (RECOVERY, 0.1169, 10.0, 15.5, 20.0),
            (RECOVERY, 0.1605, 10.0, 15.5, 25.0), (RECOVERY, 0.2042, 10.0, 20.69, 25.0),
            (RECOVERY, 0.2478, 10.0, 20.69, 25.0), (RECOVERY, 0.2914, 10.0, 20.69, 30.0),
            (RECOVERY, 0.335, 10.0, 20.69, 30.0), (RECOVERY, 0.3786, 10.0, 20.69, 30.0),
            (RECOVERY, 0.4222, 5.0, 20.69, 35.0), (RECOVERY, 0.4658, 5.0, 20.69, 45.0),
            (RECOVERY, 0.5094, 5.0, 20.69, 55.0), (RECOVERY, 0.553, 10.0, 20.69, 65.0),
            (RECOVERY, 0.5966, 30.0, 20.69, 90.0), (RECOVERY, 0.6402, 25.0, 20.69, 85.0),
            (RECOVERY, 0.6838, 30.0, 20.69, 90.0), (RECOVERY, 0.7275, 20.0, 20.69, 75.0),
            (RECOVERY, 0.7711, 30.0, 20.69, 80.0), (RECOVERY, 0.8147, 30.0, 20.69, 70.0),
            (RECOVERY, 0.8583, 20.0, 20.69, 55.0), (RECOVERY, 0.9019, 20.0, 20.69, 55.0),
            (RECOVERY, 0.9455, 20.0, 20.69, 40.0), (RECOVERY, 0.9891, 20.0, 20.69, 20.0),
        ],
    },
]


def placed(table, places, what):
    """Returns the keys of `table` as (phase, fraction, value). Each key is at
    its mean or at its placed value, which must be in 2 SD of the mean."""
    keys = []
    used = 0
    for phase, fraction, mean, sd in table:
        value = mean
        placements = [p_value for p_phase, p_fraction, p_value in places
                      if p_phase == phase and abs(p_fraction - fraction) < 1e-9]
        if len(placements) > 1:
            raise ValueError(f'{what} at {phase} {fraction} is placed twice')
        if placements:
            value = placements[0]
            used += 1
        if abs(value - mean) > 2 * sd + 1e-9:
            raise ValueError(f'{what} at {phase} {fraction} is placed at {value}, '
                             f'beyond 2 SD of {mean} ± {sd}')
        keys.append((phase, fraction, value))
    if used != len(places):
        raise ValueError(f'{what}: a placement matches no sourced key')
    return keys


class Clip:
    """The examined settings of one clip, which `author` keys."""

    def __init__(self, settings):
        self.meters = float(settings['meters'])
        self.name = f'{NAME} {self.meters:.1f} m'
        self.glide = self.meters * SHARE
        self.tip_ahead = float(settings['tip_ahead'])
        self.tip_behind = self.glide - self.tip_ahead
        for what, value, (mean, sd) in (('the tip ahead', self.tip_ahead, TIP_AHEAD),
                                        ('the tip behind', self.tip_behind, TIP_BEHIND)):
            if abs(value - mean) > 2 * sd + 1e-9:
                raise ValueError(f'{self.name}: {what} is {value:.4f} m, beyond 2 SD of {mean} ± {sd}')
        places = settings.get('placed', {})
        unknown = set(places) - set(SOURCED)
        if unknown:
            raise ValueError(f'{self.name}: no sourced channel {sorted(unknown)}')
        self.tables = {name: placed(table, [tuple(p) for p in places.get(name, [])], f'{self.name} {name}')
                       for name, table in SOURCED.items()}
        self.tables['pole'] = self.tables['pole'] + [tuple(k) for k in settings['pole_middle']]
        arm = [tuple(k) for k in settings['arm']]
        self.tables['turn'] = [(phase, fraction, turn) for phase, fraction, turn, _, _ in arm]
        self.tables['pivot'] = [(phase, fraction, pivot) for phase, fraction, _, pivot, _ in arm]
        self.tables['swivel'] = [(phase, fraction, swivel) for phase, fraction, _, _, swivel in arm]
        self.tip_lateral = float(settings['tip_lateral'])
        self.recovery_top = float(settings.get('recovery_top', RECOVERY_TOP))
        self.recovery_height = [tuple(k) for k in settings.get('recovery_height', RECOVERY_GRIP_HEIGHT)]
        self.recovery_forward = [tuple(k) for k in settings.get('recovery_forward', RECOVERY_GRIP_FORWARD)]
        self.recovery_pole = [tuple(k) for k in settings.get('recovery_pole', RECOVERY_POLE_ANGLE)]


def to_rig(v):
    from mathutils import Vector
    return Vector((v[0], v[2], -v[1]))


def from_rig(v):
    from mathutils import Vector
    return Vector((v[0], -v[2], v[1]))


def axes_to_rig():
    from mathutils import Matrix
    return Matrix(((1, 0, 0), (0, 0, 1), (0, -1, 0)))


class Rest:
    """The rest pose of the rig in the rig frame: the world rotation of each
    bone (its local axes as columns) and its head."""

    def __init__(self, rig, body):
        c = axes_to_rig()
        self.rotation = {}
        self.head = {}
        for bone in rig.data.bones:
            self.rotation[bone.name] = c @ bone.matrix_local.to_3x3()
            self.head[bone.name] = c @ bone.head_local
        self.parent = {b.name: b.parent.name if b.parent else None for b in rig.data.bones}
        self.hand = {}
        self.sole = {}
        self.toe = {}
        groups = {g.name: g.index for g in body.vertex_groups}
        from mathutils import Vector
        # The eyes: the centre of the eye meshes (the face sets 104 and 105
        # of the source), in the frame of the head bone.
        sets = body.data.attributes['.sculpt_face_set']
        eye = [c @ body.data.vertices[v].co for f in body.data.polygons
               if sets.data[f.index].value in {104, 105} for v in f.vertices]
        self.eyes = (self.rotation['athleteHead'].transposed()
                     @ (sum(eye, Vector()) / len(eye) - self.head['athleteHead']))
        for side, sign in (('Left', -1.0), ('Right', 1.0)):
            hand = rig.data.bones[f'athlete{side}Hand']
            palm = [float(v) for v in hand['rowplayPalmContact']]
            normal = [float(v) for v in hand['rowplayPalmNormal']]
            curl = [float(v) for v in hand['rowplayCurlAxis']]
            channel = Vector(p + n * GRIP_RADIUS for p, n in zip(palm, normal))
            thumb = Vector(sign * v for v in curl).normalized()
            long = Vector(float(v) for v in hand['rowplayLongAxis'])
            # The strap anchor, as grip::ski_pole_pivot places it: on the
            # channel axis, level with the web between the roots of the
            # thumb and the index finger.
            frame = self.rotation[hand.name].transposed()
            web = sum((frame @ (self.head[f'athlete{side}{digit}Proximal'] - self.head[hand.name])
                       for digit in ('Thumb', 'Index')), Vector()) / 2
            level = (web - channel).dot(thumb)
            self.hand[side] = {
                'long': (long - thumb * long.dot(thumb)).normalized(),
                'thumb': thumb,
                'channel': channel,
                'anchor': channel + thumb * level,
                'level': level,
            }
            foot = f'athlete{side}Foot'
            self.sole[side] = tuple(float(v) for v in rig.data.bones[foot]['rowplaySoleContact'])
            # The toe: the vertex most to the front that has most of its
            # weight on the foot, in the frame of the foot bone.
            index = groups[foot]
            toe = min((v for v in body.data.vertices
                       if sum(g.weight for g in v.groups if g.group == index) > 0.5),
                      key=lambda v: v.co.y)
            self.toe[side] = tuple(self.rotation[foot].transposed()
                                   @ (c @ toe.co - self.head[foot]))

    def offset(self, name):
        parent = self.parent[name]
        return self.rotation[parent].transposed() @ (self.head[name] - self.head[parent])


def rotation_x(angle):
    from mathutils import Matrix
    return Matrix.Rotation(angle, 3, 'X')


def rotation_about(axis, angle):
    from mathutils import Matrix
    return Matrix.Rotation(angle, 3, axis)


def frame(primary, secondary):
    """Returns the orthonormal frame with these columns: primary, secondary
    made perpendicular to it, and their cross product."""
    from mathutils import Matrix
    x = primary.normalized()
    y = (secondary - x * secondary.dot(x)).normalized()
    return Matrix((x, y, x.cross(y))).transposed()


def two_bone(root, target, upper, lower, bend):
    """Returns the middle joint of a two-bone chain from `root` to `target`,
    bent to `bend` (a unit vector across the chain), and the distance of the
    target out of the reach of the chain (0 if in reach)."""
    along = target - root
    distance = along.length
    short = max(0.0, distance - (upper + lower) + 1e-6)
    distance = min(distance, upper + lower - 1e-6)
    axis = along.normalized()
    bend = (bend - axis * bend.dot(axis)).normalized()
    cosine = (upper * upper + distance * distance - lower * lower) / (2 * upper * distance)
    sine = math.sqrt(max(0.0, 1 - cosine * cosine))
    return root + axis * (upper * cosine) + bend * (upper * sine), short


class Controls:
    def __init__(self, curves):
        self.curves = curves

    def __call__(self, name, frame_number):
        return self.curves[name].evaluate(frame_number)


def key_controls(holder, tables, linear=()):
    """Keys each table on `holder` as cyclic F-curves with automatic clamped
    handles, or as straight lines for the tables in `linear`. Returns the
    F-curves by name."""
    import bpy
    from bpy_extras import anim_utils
    for name, keys in tables.items():
        holder[name] = 0.0
        times = sorted((frame_of(phase, fraction), value) for phase, fraction, value in keys)
        # The first key of the cycle again one period later, to close the curve.
        times.append((times[0][0] + SAMPLES, times[0][1]))
        for time, value in times:
            holder[name] = float(value)
            holder.keyframe_insert(data_path=f'["{name}"]', frame=time)
    action = holder.animation_data.action
    bag = anim_utils.action_get_channelbag_for_slot(action, holder.animation_data.action_slot)
    curves = {}
    for name in tables:
        curve = bag.fcurves.find(f'["{name}"]')
        for point in curve.keyframe_points:
            if name in linear:
                point.interpolation = 'LINEAR'
            else:
                point.interpolation = 'BEZIER'
                point.handle_left_type = point.handle_right_type = 'AUTO_CLAMPED'
        curve.modifiers.new('CYCLES')
        curve.update()
        curves[name] = curve
    bpy.context.view_layer.update()
    return curves


class Stroke:
    def __init__(self, rest, clip):
        self.rest = rest
        self.clip = clip
        self.tip_lateral = clip.tip_lateral

    def legs(self, at):
        """Returns the sagittal chain from the sources at `at`: the shank,
        thigh, pelvis and thorax from the vertical (forward positive,
        radians), and the rise of the heel."""
        ankle = 90 - at('ankle')
        shank = max(ankle, 0.0) * DEG
        heel = max(-ankle, 0.0) * DEG
        thigh = shank - (180 - at('knee')) * DEG
        pelvis = thigh + (180 - at('hip')) * DEG
        return shank, thigh, pelvis, heel

    def pose(self, at, frame_number):
        """Returns the world rotation of each semantic bone (rig frame), the
        head of the hips, and the authoring report."""
        position = frame_number / SAMPLES % 1.0
        poling = position < SHARE
        world, head, report, thorax = self.trunk(at, position)
        for side, sign in (('Left', -1.0), ('Right', 1.0)):
            self.arm(at, world, head, side, sign, position, poling, thorax, report)
        return world, head, report

    def trunk(self, at, position):
        """Poses the legs, pelvis, spine, neck and head. The arms hang from
        these."""
        from mathutils import Vector
        rest = self.rest
        poling = position < SHARE
        shank, thigh, pelvis_tilt, heel = self.legs(at)
        if poling:
            thorax = at('thorax') * DEG
        else:
            thorax = pelvis_tilt + at('spine') * DEG
        world = {}
        turn = {
            'athleteHips': rotation_x(pelvis_tilt),
            'athleteSpine': rotation_x((pelvis_tilt + thorax) / 2),
            'athleteChest': rotation_x(thorax),
            'athleteNeck': rotation_x(thorax),
            'athleteHead': rotation_x(thorax * (1 - HEAD_COUNTER_TILT)),
        }
        for name, r in turn.items():
            world[name] = r @ rest.rotation[name]
        # The pelvis position comes from the feet.
        ankles = {}
        lift = Vector((0.0, 0.0, 0.0))
        for side, sign in (('Left', -1.0), ('Right', 1.0)):
            foot = f'athlete{side}Foot'
            world[foot] = rotation_x(heel) @ rest.rotation[foot]
            target = Vector((sign * FOOT[0], FOOT[1], FOOT[2]))
            ankle = target - world[foot] @ Vector(rest.sole[side])
            ankles[side] = ankle
            upper, lower = (f'athlete{side}UpperLeg', f'athlete{side}LowerLeg')
            femur = (rest.head[lower] - rest.head[upper]).length
            shin = (rest.head[foot] - rest.head[lower]).length
            hip = rest.rotation['athleteHips'].transposed() @ (rest.head[upper] - rest.head['athleteHips'])
            hip = world['athleteHips'] @ hip
            across = ankle.x - hip.x
            total = femur + shin
            def sagittal(segment):
                lateral = across * segment / total
                return math.sqrt(max(0.0, segment * segment - lateral * lateral))
            want_y = ankle.y + sagittal(shin) * math.cos(shank) + sagittal(femur) * math.cos(thigh)
            want_z = ankle.z + sagittal(shin) * math.sin(shank) + sagittal(femur) * math.sin(thigh)
            lift += Vector((0.0, want_y - hip.y, want_z - hip.z)) / 2
        head = {'athleteHips': lift}

        def place(name):
            parent = rest.parent[name]
            head[name] = head[parent] + world[parent] @ rest.offset(name)

        for name in ('athleteSpine', 'athleteChest', 'athleteNeck', 'athleteHead'):
            place(name)
        report = {}
        for side, sign in (('Left', -1.0), ('Right', 1.0)):
            upper, lower, foot = (f'athlete{side}UpperLeg', f'athlete{side}LowerLeg', f'athlete{side}Foot')
            place(upper)
            knee, short = two_bone(head[upper], ankles[side],
                                   rest.offset(lower).length, rest.offset(foot).length,
                                   Vector((0.0, 0.0, 1.0)))
            self.aim(world, upper, lower, foot, head[upper], knee, ankles[side])
            head[lower] = knee
            head[foot] = ankles[side]
            report[f'{side} leg short'] = short
        report['eyes'] = (head['athleteHead'] + world['athleteHead'] @ rest.eyes).y
        return world, head, report, thorax

    def aim(self, world, upper, lower, terminal, root, middle, end):
        """Turns a two-bone chain from its rest onto root–middle–end and
        keeps the plane of the bend."""
        rest = self.rest
        r0, m0, e0 = rest.head[upper], rest.head[lower], rest.head[terminal]
        normal0 = (m0 - r0).cross(e0 - m0)
        normal = (middle - root).cross(end - middle)
        if normal.length < 1e-9:
            normal = normal0
        world[upper] = frame(middle - root, normal) @ frame(m0 - r0, normal0).transposed() @ rest.rotation[upper]
        world[lower] = frame(end - middle, normal) @ frame(e0 - m0, normal0).transposed() @ rest.rotation[lower]

    def grip_at(self, at, position, sign):
        """Returns the grip, and the pole direction from the grip to the tip,
        in the rig frame at `position`."""
        from mathutils import Vector
        rest = self.rest
        side = 'Right' if sign > 0 else 'Left'
        if position < SHARE:
            fraction = position / SHARE
            toe = self.plant_toe(side)
            behind = self.clip.glide * fraction
            tip = Vector((sign * self.tip_lateral, SNOW, toe.z + self.clip.tip_ahead - behind))
            angle = at('pole') * DEG
        else:
            grip = Vector((sign * self.tip_lateral, at('recoveryHeight'), at('recoveryForward')))
            angle = at('recoveryPole') * DEG
            return grip, -Vector((0.0, math.sin(angle), math.cos(angle))), angle
        up = Vector((0.0, math.sin(angle), math.cos(angle)))
        return tip + up * POLE, -up, angle

    def plant_toe(self, side):
        from mathutils import Vector
        rest = self.rest
        sign = 1.0 if side == 'Right' else -1.0
        foot = f'athlete{side}Foot'
        target = Vector((sign * FOOT[0], FOOT[1], FOOT[2]))
        rotation = rest.rotation[foot]
        return target - rotation @ Vector(rest.sole[side]) + rotation @ Vector(rest.toe[side])

    def arm(self, at, world, head, side, sign, position, poling, thorax, report):
        from mathutils import Vector, Matrix
        rest = self.rest
        clavicle, upper, lower, hand = (f'athlete{side}{part}' for part in
                                        ('Clavicle', 'UpperArm', 'Forearm', 'Hand'))
        grip, pole, angle = self.grip_at(at, position, sign)
        report[f'{side} pole angle'] = angle / DEG
        report[f'{side} grip'] = tuple(grip)
        # `turn` rolls the hand about the pole. `pivot` turns the pole in the
        # closed hand, about the strap anchor in the plane of the palm.
        held = rest.hand[side]
        up = -pole
        forward = Vector((0.0, 0.0, 1.0))
        across = rotation_about(up, sign * at('turn') * DEG) @ (forward - up * forward.dot(up)).normalized()
        pivot = at('pivot') * DEG
        thumb = up * math.cos(pivot) - across * math.sin(pivot)
        distal = up * math.sin(pivot) + across * math.cos(pivot)
        world[hand] = frame(thumb, distal) @ frame(held['thumb'], held['long']).transposed()
        wrist = grip + up * held['level'] - world[hand] @ held['anchor']
        report[f'{side} pivot'] = pivot
        # The clavicle rises by a third of the humerothoracic elevation of
        # the arm.
        world[clavicle] = rotation_x(thorax) @ rest.rotation[clavicle]
        head[clavicle] = head['athleteChest'] + world['athleteChest'] @ rest.offset(clavicle)
        down = rotation_x(thorax) @ Vector((0.0, -1.0, 0.0))
        shoulder = head[clavicle] + world[clavicle] @ rest.offset(upper)
        elbow, _ = self.elbow(at, head, shoulder, wrist, side, sign)
        elevation = (elbow - shoulder).angle(down)
        rest_elevation = (rest.head[lower] - rest.head[upper]).angle(Vector((0.0, -1.0, 0.0)))
        upward = (elevation - rest_elevation) / 3
        report[f'{side} clavicle'] = upward / DEG
        world[clavicle] = (rotation_x(thorax) @ rotation_about(Vector((0.0, 0.0, 1.0)), sign * upward)
                           @ rest.rotation[clavicle])
        shoulder = head[clavicle] + world[clavicle] @ rest.offset(upper)
        head[upper] = shoulder
        elbow, short = self.elbow(at, head, shoulder, wrist, side, sign)
        report[f'{side} arm short'] = short
        self.aim(world, upper, lower, hand, shoulder, elbow, wrist)
        # The forearm takes the twist of the hand about its own axis.
        hinged = world[lower]
        rest_local = rest.rotation[lower].transposed() @ rest.rotation[hand]
        relative = (hinged.transposed() @ world[hand] @ rest_local.transposed()).to_quaternion()
        twist = 2 * math.atan2(relative.y, relative.w)
        world[lower] = hinged @ Matrix.Rotation(twist, 3, 'Y')
        head[lower] = elbow
        head[hand] = wrist
        report[f'{side} elbow'] = (shoulder - elbow).angle(wrist - elbow) / DEG
        report[f'{side} hand height'] = (wrist + world[hand] @ held['anchor']).y
        # Read the arm and the pole back by forward kinematics from the keyed
        # rotations, as the replay reads the clip.
        reached_elbow = shoulder + world[upper] @ rest.offset(lower)
        reached_wrist = reached_elbow + world[lower] @ rest.offset(hand)
        report[f'{side} flexion'] = 180 - (shoulder - reached_elbow).angle(reached_wrist - reached_elbow) / DEG
        report[f'{side} reach margin'] = (rest.offset(lower).length + rest.offset(hand).length
                                          - (reached_wrist - shoulder).length)
        report[f'{side} tip height'] = (grip + (reached_wrist - wrist) + pole * POLE).y

    def elbow(self, at, head, shoulder, wrist, side, sign):
        """Returns the elbow on its circle about the shoulder–wrist line at
        the `swivel` control, measured as `arm_ik::ArmIk` measures it."""
        rest = self.rest
        upper, lower, hand = (f'athlete{side}{part}' for part in ('UpperArm', 'Forearm', 'Hand'))
        axis = (wrist - shoulder).normalized()
        thorax_down = -(head['athleteNeck'] - head['athleteChest']).normalized()
        u = (thorax_down - axis * thorax_down.dot(axis)).normalized()
        # The out direction of ISB, cross(down, axis) in the ISB coordinates
        # of the arm. The map to them is a reflection for a right arm.
        v = -sign * u.cross(axis)
        s = at('swivel') * DEG
        return two_bone(shoulder, wrist, rest.offset(lower).length, rest.offset(hand).length,
                        u * math.cos(s) + v * math.sin(s))

    def recovery_ends(self, at):
        """Returns the height and forward position of the grip and the pole
        angle at pole-off and at the plant, from the contact phase."""
        ends = {}
        for name, position in (('off', SHARE - 1e-9), ('plant', 0.0)):
            grip, _, angle = self.grip_at(at, position, 1.0)
            ends[name] = (grip.y, grip.z, angle / DEG)
        return ends


def author(rig, body):
    """Builds one action for each clip of `CLIPS` on `rig`, each on its own
    NLA track, for a cycle on frames 0 to `SAMPLES`. Returns the name of each
    clip with its extras."""
    import bpy
    scene = bpy.context.scene
    scene.render.fps = SAMPLES
    scene.render.fps_base = 1.0
    scene.frame_start = 0
    scene.frame_end = SAMPLES
    rest = Rest(rig, body)
    rig.animation_data_create()
    extras = {}
    for settings in CLIPS:
        clip = Clip(settings)
        if clip.name in extras:
            raise ValueError(f'two clips are named {clip.name}')
        reports = author_clip(rig, Stroke(rest, clip), clip)
        extras[clip.name] = {
            'rowplayStrokeMeters': clip.meters,
            'rowplayPolePivot': pivots(reports),
        }
    rig.animation_data.action = None
    return extras


def author_clip(rig, stroke, clip):
    """Keys `clip` on `rig` as an action on its own NLA track. Returns the
    authoring reports, one for each frame."""
    import bpy
    from mathutils import Matrix
    holder = bpy.data.objects.new(CONTROLS, None)
    bpy.context.scene.collection.objects.link(holder)
    at = Controls(key_controls(holder, clip.tables, linear=('pole',)))
    # The recovery curves end where the contact phase ends. The spine
    # flexion goes from its value at pole-off to its value at the plant.
    point = lambda f: (lambda name: at(name, f))
    ends = stroke.recovery_ends(lambda name: at(name, SHARE * SAMPLES))
    starts = stroke.recovery_ends(lambda name: at(name, 0.0))
    def spine(f):
        _, _, pelvis, _ = stroke.legs(point(f))
        return at('thorax', f) - pelvis / DEG
    curves = dict(at.curves)
    curves.update(key_controls(holder, {
        'spine': [(POLING, 1.0, spine(SHARE * SAMPLES)), (POLING, 0.0, spine(0.0))]}))
    at = Controls(curves)
    # The top of the hands: the eye height there, from the trunk only.
    top = frame_of(RECOVERY, clip.recovery_top)
    _, _, trunk, _ = stroke.trunk(point(top), top / SAMPLES)
    tables = {
        'recoveryHeight': [(POLING, 1.0, ends['off'][0])] + clip.recovery_height
        + [(RECOVERY, clip.recovery_top, trunk['eyes'] + TOP_ABOVE_EYES), (POLING, 0.0, starts['plant'][0])],
        'recoveryForward': [(POLING, 1.0, ends['off'][1])] + clip.recovery_forward + [(POLING, 0.0, starts['plant'][1])],
        'recoveryPole': [(POLING, 1.0, ends['off'][2])] + clip.recovery_pole + [(POLING, 0.0, starts['plant'][2])],
    }
    curves = dict(at.curves)
    curves.update(key_controls(holder, tables))
    at = Controls(curves)
    action = bpy.data.actions.new(clip.name)
    rig.animation_data.action = action
    c = axes_to_rig()
    names = list(SEMANTIC)
    previous = {}
    reports = []
    for k in range(SAMPLES + 1):
        world, head, report = stroke.pose(point(k), k)
        reports.append(report)
        posed = {}
        for name in names:
            m = (c.transposed() @ world[name]).to_4x4()
            m.translation = c.transposed() @ head[name]
            posed[name] = m
        for name in names:
            bone = rig.data.bones[name]
            pose_bone = rig.pose.bones[name]
            if bone.parent is None:
                basis = bone.matrix_local.inverted() @ posed[name]
            else:
                parent = posed[bone.parent.name]
                local = bone.parent.matrix_local.inverted() @ bone.matrix_local
                basis = local.inverted() @ parent.inverted() @ posed[name]
            pose_bone.rotation_mode = 'QUATERNION'
            q = basis.to_quaternion()
            # Keep one hemisphere from frame to frame, thus the samples
            # interpolate along the shorter arc.
            if name in previous and q.dot(previous[name]) < 0:
                q.negate()
            previous[name] = q
            pose_bone.rotation_quaternion = q
            pose_bone.keyframe_insert('rotation_quaternion', frame=k)
            if bone.parent is None:
                pose_bone.location = basis.translation
                pose_bone.keyframe_insert('location', frame=k)
    failures = free_phase_failures(clip, reports)
    if failures:
        raise ValueError(f'{clip.name} out of contact: ' + '; '.join(failures))
    controls = holder.animation_data.action
    bpy.data.objects.remove(holder)
    bpy.data.actions.remove(controls)
    track = rig.animation_data.nla_tracks.new()
    track.name = clip.name
    track.strips.new(clip.name, 0, action)
    rig.animation_data.action = None
    return reports


def free_phase_failures(clip, reports):
    """Returns the failures of the samples out of contact, as the replay reads
    them: an elbow with less flexion than `FREE_ELBOW_FLEXION`, or a tip
    below the snow by more than `SNOW_TOLERANCE`."""
    failures = []
    for k, report in enumerate(reports):
        if (k / SAMPLES) % 1.0 < SHARE:
            continue
        for side in ('Left', 'Right'):
            flexion = report[f'{side} flexion']
            if flexion < FREE_ELBOW_FLEXION:
                failures.append(f'sample {k}: the {side} elbow is flexed {flexion:.3f} degrees, '
                                f'under {FREE_ELBOW_FLEXION}')
            under = SNOW - report[f'{side} tip height']
            if under > SNOW_TOLERANCE:
                failures.append(f'sample {k}: the {side} tip is {under * 1e3:.4f} mm under the snow')
    return failures


def pivots(reports):
    """Returns the pivot of the pole in each hand at each sample, in radians.
    The GLB has it with the animation (`rowplayPolePivot` in its extras)."""
    return {side.lower(): [report[f'{side} pivot'] for report in reports]
            for side in ('Left', 'Right')}
