# SPDX-License-Identifier: GPL-3.0-or-later
"""Independent analytic checks for the athlete's triangle and stretch measures."""
import unittest
import numpy as np
from audit_athlete import stretch, triangle_metrics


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

    def test_equilateral_quality_and_area(self):
        p=np.array([[0.,0,0],[1,0,0],[.5,np.sqrt(3)/2,0]])
        area,edges,aspect=triangle_metrics(p,np.array([[0,1,2]]))
        np.testing.assert_allclose(area,np.sqrt(3)/4)
        np.testing.assert_allclose(edges,1)
        np.testing.assert_allclose(aspect,1)


if __name__=='__main__': unittest.main()
