# SPDX-License-Identifier: GPL-3.0-or-later
"""Triangle, stretch and region measures for the athlete's deformation checks.

A library for `athlete_skin.py`. Distances are metres. No clinical
anthropometry or anatomical correctness is inferred from these numbers.
"""
import numpy as np


def stats(values):
    v = np.asarray(values).ravel()
    v = v[np.isfinite(v)]
    if not len(v): return {'count':0}
    return dict(zip(['min','p01','p05','median','p95','p99','max'],
                    map(float,np.quantile(v,[0,.01,.05,.5,.95,.99,1]))),count=len(v))


def triangle_metrics(p, t):
    v = p[t]
    cross = np.cross(v[:,1]-v[:,0],v[:,2]-v[:,0])
    area = np.linalg.norm(cross,axis=1)/2
    lengths = np.array([np.linalg.norm(v[:,i]-v[:,(i+1)%3],axis=1) for i in range(3)]).T
    # Equilateral=1; tends to infinity for a sliver. No arbitrary quality score.
    aspect = lengths.max(1)**2 / np.maximum(4/np.sqrt(3)*area,1e-30)
    return area, lengths, aspect


def stretch(rest, posed, triangles):
    """Singular values of the triangle's in-plane rest -> posed linear map."""
    r,p = rest[triangles],posed[triangles]
    e1,e2 = r[:,1]-r[:,0],r[:,2]-r[:,0]
    l1 = np.linalg.norm(e1,axis=1)
    u = e1/np.maximum(l1[:,None],1e-30)
    x = np.sum(e2*u,axis=1)
    y = np.linalg.norm(e2-x[:,None]*u,axis=1)
    a = (p[:,1]-p[:,0])/np.maximum(l1[:,None],1e-30)
    b = ((p[:,2]-p[:,0])-x[:,None]*a)/np.maximum(y[:,None],1e-30)
    aa,ab,bb = np.sum(a*a,axis=1),np.sum(a*b,axis=1),np.sum(b*b,axis=1)
    disc = np.sqrt(np.maximum((aa-bb)**2+4*ab*ab,0))
    small = np.sqrt(np.maximum((aa+bb-disc)/2,0))
    large = np.sqrt(np.maximum((aa+bb+disc)/2,0))
    valid = (l1>1e-10)&(y>1e-10)
    return small,large,valid


def region(name):
    if any(s in name for s in ['Index','Middle','Ring','Pinky','Thumb']): return 'digits'
    for suffix,label in [('Clavicle','shoulders'),('UpperArm','upper_arms'),('Forearm','forearms'),
                         ('Hand','palms'),('Fingers','palms'),('UpperLeg','thighs'),('LowerLeg','shins'),
                         ('Foot','feet'),('Head','head'),('Neck','neck'),('Chest','chest'),
                         ('Spine','torso'),('Hips','pelvis')]:
        if name.endswith(suffix): return label
    raise ValueError(name)
