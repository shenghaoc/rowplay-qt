# SPDX-License-Identifier: GPL-3.0-or-later
"""Run with Blender's Python to test the SkiErg grip pose tool.

blender -b --python-exit-code 1 --python tools/blender/test_ski_grip_pose_blender.py
Ordinary unittest discovery skips this class when mathutils is unavailable.
"""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).parent))
import ski_grip_pose as grip

try:
    import bpy
    from mathutils import Euler
    HAS_BLENDER = True
except ImportError:
    HAS_BLENDER = False


@unittest.skipUnless(HAS_BLENDER, 'requires Blender; run the documented Blender command')
class SkiGripPoseTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.seed = json.loads(grip.SEED.read_text())
        cls.source_sha = grip.sha(grip.SOURCE)

    def setUp(self):
        self.rig = grip.open_source()

    def tearDown(self):
        self.assertEqual(grip.sha(grip.SOURCE), self.source_sha, 'a test changed the .blend')

    def expected(self, pose):
        """The hand in its pole's frame, from the seed's numbers alone."""
        worlds = grip.seed_worlds(self.seed, self.seed['poses'][pose]['locals'])
        out = {}
        for side in grip.SIDES:
            pole = self.seed['poses'][pose]['poles'][side]
            hand = worlds[self.seed['joints'].index(grip.hand_bone(side))]
            relative = grip.pole_matrix(pole['grip'], pole['up']).inverted() @ hand
            rotation = relative.to_quaternion().normalized()
            if rotation.w < 0:
                rotation.negate()
            out[side] = ([rotation.x, rotation.y, rotation.z, rotation.w], list(relative.translation))
        return out

    def assert_near(self, have, want, tolerance, message):
        for a, b in zip(have, want):
            self.assertLess(abs(a - b), tolerance, message)

    def test_the_solvers_pose_round_trips(self):
        """Seed pose -> a pose action -> the export's numbers.

        The action is made in memory the way `seed` makes it, so the test
        holds after the owner has posed the committed actions. Tolerance:
        2e-5 (a pose is stored in single precision and written to six
        decimals).
        """
        for pose in grip.POSES:
            grip.apply_seed_pose(self.rig, self.seed, pose)
            action = bpy.data.actions.new('round-trip-' + pose)
            grip.key_pose(self.rig, action)
            grip.show_action(self.rig, action)
            poles = {side: grip.pole_matrix(p['grip'], p['up'])
                     for side, p in self.seed['poses'][pose]['poles'].items()}
            record = grip.pose_record(self.rig, poles)
            for side, (rotation, wrist) in self.expected(pose).items():
                self.assert_near(record[side]['handInPole'], rotation, 2e-5, f'{pose} {side} rotation')
                self.assert_near(record[side]['wristInPole'], wrist, 2e-5, f'{pose} {side} wrist')
                self.assertEqual(len(record[side]['digits']), 16)

    def test_the_round_trip_notices_a_turned_hand(self):
        pose = 'plant'
        grip.apply_seed_pose(self.rig, self.seed, pose)
        bone = self.rig.pose.bones[grip.hand_bone('left')]
        bone.rotation_quaternion.rotate(Euler((0.2, 0, 0)))
        action = bpy.data.actions.new('turned')
        grip.key_pose(self.rig, action)
        grip.show_action(self.rig, action)
        poles = {side: grip.pole_matrix(p['grip'], p['up'])
                 for side, p in self.seed['poses'][pose]['poles'].items()}
        record = grip.pose_record(self.rig, poles)
        rotation, _ = self.expected(pose)['left']
        self.assertGreater(max(abs(a - b) for a, b in zip(record['left']['handInPole'], rotation)), 0.05)
        right, _ = self.expected(pose)['right']
        self.assert_near(record['right']['handInPole'], right, 2e-5, 'the other hand')

    def test_the_source_holds_the_actions_and_pole_references(self):
        self.assertEqual({a.name for a in bpy.data.actions}, set(grip.ACTIONS))
        self.assertEqual({o.name for o in bpy.data.objects if o.type == 'EMPTY'}, set(grip.EMPTIES))
        for action in bpy.data.actions:
            self.assertTrue(action.use_fake_user)

    def test_the_poles_and_shoulders_are_the_solvers(self):
        for pose in grip.POSES:
            grip.show_action(self.rig, bpy.data.actions[grip.action_name(pose)])
            self.assertEqual(grip.fixed_parts_moved(self.rig, self.seed, pose), [])

    def test_a_moved_shoulder_is_reported(self):
        grip.show_action(self.rig, bpy.data.actions[grip.action_name('plant')])
        self.rig.pose.bones['v4LeftUpperArm'].parent.rotation_quaternion.rotate(Euler((0.3, 0, 0.3)))
        bpy.context.view_layer.update()
        self.assertIn('v4LeftUpperArm', grip.fixed_parts_moved(self.rig, self.seed, 'plant'))

    def test_the_committed_export_is_what_the_source_holds(self):
        self.assertEqual(json.loads(grip.OUTPUT.read_text()), grip.export_document(self.rig, self.seed))


if __name__ == '__main__':
    unittest.main(argv=[sys.argv[0]], exit=True)
