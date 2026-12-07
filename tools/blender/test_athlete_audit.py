# SPDX-License-Identifier: GPL-3.0-or-later
"""Independent analytic checks for the athlete's triangle and stretch measures."""
import unittest
import numpy as np
from audit_athlete import JOINT_REGIONS, joint_regions, stretch, triangle_metrics, weighted_quantile


class AthleteAuditTests(unittest.TestCase):
    def test_triangle_jacobian_rigid_scaled_sheared_and_degenerate(self):
        p=np.array([[0.,0,0],[1,0,0],[0,1,0],[2,0,0]])
        tri=np.array([[0,1,2],[0,1,3]])
        for mapping in [np.eye(3),np.diag([2.,.5,1]),np.array([[1,.7,0],[0,1,0],[0,0,1]])]:
            q=p@mapping.T+[12,-7,2]
            small,large,valid=stretch(p,q,tri)
            sv=np.linalg.svd(mapping[:,:2],compute_uv=False)
            np.testing.assert_allclose([small[0],large[0]],sorted(sv),atol=1e-12)
            self.assertEqual(valid.tolist(),[True,False])

    def test_weighted_quantile_follows_the_weight_not_the_count(self):
        values = np.array([3., 1., 2.])
        # Nine tenths of the weight is on the value 1.
        self.assertEqual(weighted_quantile(values, np.array([.05, .9, .05]), .5), 1.)
        self.assertEqual(weighted_quantile(values, np.array([1., 1., 1.]), .5), 2.)
        self.assertEqual(weighted_quantile(values, np.array([1., 1., 8.]), .95), 3.)

    def test_joint_regions_read_the_rest_pose_alone(self):
        centres = {'athlete'+side+part: np.array([x, y, 0.])
                   for side, x in (('Left', -1.), ('Right', 1.))
                   for part, y in (('UpperArm', 4.), ('Forearm', 3.), ('Hand', 2.),
                                   ('UpperLeg', 1.), ('LowerLeg', 0.))}
        centres['athleteNeck'] = np.array([0., 5., 0.])
        radius = {label: r for label, _, r in JOINT_REGIONS}
        rest = np.array([[1., 4., radius['shoulders']-.001],    # inside the right shoulder's sphere
                         [1., 4., radius['shoulders']+.001],    # just outside it: beyond the breadth
                         [-1., 3., 0.], [1., 2., 0.], [-1., 1., 0.], [1., 0., 0.],
                         [0., 2.5, 0.],                         # between the hips and the neck
                         [0., 5.5, 0.], [0., .5, 0.],           # above the neck, below the hips
                         [1.-radius['hips']/2, 1.+radius['hips']/2, 0.]])  # in the slab, inside a hip sphere
        self.assertEqual(joint_regions(rest, centres).tolist(),
                         ['shoulders', '', 'elbows', 'wrists', 'hips', 'knees', 'torso', '', '', 'hips'])

    def test_equilateral_quality_and_area(self):
        p=np.array([[0.,0,0],[1,0,0],[.5,np.sqrt(3)/2,0]])
        area,edges,aspect=triangle_metrics(p,np.array([[0,1,2]]))
        np.testing.assert_allclose(area,np.sqrt(3)/4)
        np.testing.assert_allclose(edges,1)
        np.testing.assert_allclose(aspect,1)


if __name__=='__main__': unittest.main()
