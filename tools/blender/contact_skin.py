# SPDX-License-Identifier: GPL-3.0-or-later
"""Skin the athlete on the CPU from a palette captured from the native Qt frame.

A library for `athlete_skin.py`. Requires numpy, and Pillow to read the
native grabs (`native_view`). No Blender,
retargeting, or pose reconstruction: GLB POSITION/JOINTS_0/WEIGHTS_0/
inverseBindMatrices and Qt's final joint world matrices drive linear blend
skinning. It also holds the equipment surfaces and the exact point/triangle
distances. Geometry is evaluated in rig metres.
"""
import hashlib
import json
from pathlib import Path
import struct

import numpy as np

ROOT =Path(__file__).resolve().parents[2]


class Glb:
    def __init__(self, path):
        data = path.read_bytes()
        size = struct.unpack_from('<I', data, 12)[0]
        self.json = json.loads(data[20:20+size])
        self.bin = data[28+size:]
        self.sha256 = hashlib.sha256(data).hexdigest()

    def accessor(self, index):
        a = self.json['accessors'][index]
        v = self.json['bufferViews'][a['bufferView']]
        dtype = {5126:'<f4', 5125:'<u4', 5123:'<u2', 5121:'u1'}[a['componentType']]
        count = {'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4,'MAT4':16}[a['type']]
        stride = v.get('byteStride', np.dtype(dtype).itemsize*count)
        return np.ndarray((a['count'],count),dtype=dtype,buffer=self.bin,
                          offset=v.get('byteOffset',0)+a.get('byteOffset',0),
                          strides=(stride,np.dtype(dtype).itemsize)).copy()


def matrix(basis):
    b = np.asarray(basis)
    m = np.eye(4)
    m[:3,3] = b[0]
    m[:3,:3] = (b[1:]-b[0]).T
    return m


def transform(points, m):
    return points @ m[:3,:3].T + m[:3,3]


def project(points, record):
    p = transform(points, np.linalg.inv(matrix(record['camera'])))
    w,h = record['viewport']
    f = h/(2*np.tan(np.deg2rad(record['fov'])/2))
    return np.column_stack((w/2-f*p[:,0]/p[:,2], h/2+f*p[:,1]/p[:,2])), -p[:,2]


def skin(glb, record):
    j = glb.json
    primitive = j['meshes'][0]['primitives'][0]
    a = primitive['attributes']
    positions = glb.accessor(a['POSITION']).astype(float)
    joints = glb.accessor(a['JOINTS_0']).astype(int)
    weights = glb.accessor(a['WEIGHTS_0']).astype(float)
    names = [j['nodes'][i]['name'] for i in j['skins'][0]['joints']]
    inverse = glb.accessor(j['skins'][0]['inverseBindMatrices']).reshape(-1,4,4).transpose(0,2,1)
    palette = np.array([matrix(record['nodes'][name]) for name in names]) @ inverse
    hom = np.column_stack((positions, np.ones(len(positions))))
    posed = np.zeros((len(positions),4))
    for k in range(4):
        posed += weights[:,k,None] * np.einsum('nij,nj->ni',palette[joints[:,k]],hom)
    triangles = glb.accessor(primitive['indices']).reshape(-1,3)
    # Dominant region is assigned from aggregate skin influence, not proximity
    # to the grip. This must not cherry-pick the one fingertip that touches.
    labels = []
    for name in names:
        side = next((s for s in ['Left','Right'] if name.startswith('athlete'+s)), '')
        digit = next((d for d in ['Index','Middle','Ring','Pinky','Thumb'] if d in name), '')
        labels.append(side+digit if digit else side+'Palm' if name.endswith(('Hand','Fingers')) else 'other')
    groups = {}
    for label in sorted(set(labels)-{'other'}):
        group = np.array([x==label for x in labels])
        groups[label] = np.sum(weights*group[joints],axis=1)
    label_order = list(groups)
    scores = np.array(list(groups.values()))
    winner = np.argmax(scores,axis=0)
    masks = {label:(winner==i)&(scores[i]>=0.5) for i,label in enumerate(label_order)}
    return posed[:,:3], triangles, masks, positions, weights


def cylinder_sdf(points, origin, axis, radius, half_length):
    rel = points-origin
    along = rel@axis
    radial = np.linalg.norm(rel-along[:,None]*axis,axis=1)
    d = np.column_stack((radial-radius,np.abs(along)-half_length))
    return np.minimum(np.maximum(d[:,0],d[:,1]),0)+np.linalg.norm(np.maximum(d,0),axis=1), radial, along


def equipment(record, side):
    inv_rig = np.linalg.inv(matrix(record['rig']))
    sport = record['sport']
    if sport == 0:
        nodes = record['mirrored'] if side=='Left' else record['equipment']
        m = inv_rig @ matrix(nodes['equipment:row:oar-rig:grip'])
        centre = transform(np.array([[-0.66,-0.04,0]]),m)[0]
        axis = m[:3,0]/np.linalg.norm(m[:3,0])
        return centre,axis,0.023,0.16
    if sport == 1:
        m=inv_rig@matrix(record['poleGrips'][side.lower()])
        bounds=np.array([[-.813014,-.9084468,-.5],[.813014,.82844675,.82]])
        centre=transform(bounds.mean(axis=0)[None],m)[0]
        # Which authored component was stretched to the 150 mm grip length?
        lengths=np.linalg.norm(m[:3,:3],axis=0)*(bounds[1]-bounds[0])
        long=int(np.argmax(lengths));axis=m[:3,long]/np.linalg.norm(m[:3,long])
        return centre,axis,.016,.075
    # Web handlebar anchor and hood axis. The analytic cylinder is a contact
    # proxy; actual V3 hood triangles are measured separately.
    return np.array([-.2 if side=='Left' else .2,.84,.51]), np.array([0,np.sin(.24),np.cos(.24)]),.018,.0525


def mesh_surface(glb, record, side):
    sport=record['sport']
    slot=['equipment:row:oar-rig:grip','equipment:ski:pole-grip','equipment:bike:frame-assembly:brake-hoods'][sport]
    node=next(n for n in glb.json['nodes'] if n.get('name')==slot)
    primitive=glb.json['meshes'][node['mesh']]['primitives'][0]
    vertices=glb.accessor(primitive['attributes']['POSITION']).astype(float)
    triangles=glb.accessor(primitive['indices']).reshape(-1,3)
    if sport==1:
        basis=record['poleGrips'][side.lower()]
    else:
        nodes=record['mirrored'] if sport==0 and side=='Left' else record['equipment']
        basis=nodes[slot]
    m=np.linalg.inv(matrix(record['rig']))@matrix(basis)
    vertices=transform(vertices,m)
    if sport==2:
        mask=vertices[:,0]<0 if side=='Left' else vertices[:,0]>0
        triangles=triangles[np.all(mask[triangles],axis=1)]
    return vertices[triangles]


def paired_distance_squared(points, triangles):
    a,b,c=triangles.transpose(1,0,2)
    ab=b-a;ac=c-a;ap=points-a
    normal=np.cross(ab,ac);nn=np.sum(normal*normal,axis=1)
    height=np.sum(ap*normal,axis=1)
    d00=np.sum(ab*ab,axis=1);d01=np.sum(ab*ac,axis=1);d11=np.sum(ac*ac,axis=1)
    d20=np.sum(ap*ab,axis=1);d21=np.sum(ap*ac,axis=1)
    denom=d00*d11-d01*d01
    safe=np.maximum(denom,1e-30)
    u=(d11*d20-d01*d21)/safe;v=(d00*d21-d01*d20)/safe
    best=np.where((denom>1e-24)&(u>=0)&(v>=0)&(u+v<=1),height*height/np.maximum(nn,1e-30),np.inf)
    for start,end in [(a,b),(b,c),(c,a)]:
        edge=end-start;rel=points-start
        t=np.clip(np.sum(rel*edge,axis=1)/np.maximum(np.sum(edge*edge,axis=1),1e-30),0,1)
        delta=rel-t[:,None]*edge
        best=np.minimum(best,np.sum(delta*delta,axis=1))
    return best


def surface_distance(points, triangles):
    """Exact point/triangle distances, pruning by conservative AABB bounds.

    A nearest-centroid triangle gives an upper bound. Every triangle whose
    bounding box could beat it is evaluated, including triangle interiors.
    No equipment vertex-only approximation or fixed nearest-k shortcut.
    """
    lo=triangles.min(axis=1);hi=triangles.max(axis=1);centres=triangles.mean(axis=1)
    result=[]
    for chunk in np.array_split(points,max(1,(len(points)+255)//256)):
        ds=np.sum((chunk[:,None,:]-centres)**2,axis=2)
        initial=np.argmin(ds,axis=1)
        best=paired_distance_squared(chunk,triangles[initial])
        delta=np.maximum(np.maximum(lo-chunk[:,None,:],chunk[:,None,:]-hi),0)
        lower=np.sum(delta*delta,axis=2)
        pi,ti=np.where(lower<=best[:,None]+1e-20)
        distance=paired_distance_squared(chunk[pi],triangles[ti])
        np.minimum.at(best,pi,distance)
        result.extend(np.sqrt(best))
    return np.array(result)


def sampled_surface(vertices, triangles, mask, spacing=.001):
    tri = triangles[np.all(mask[triangles],axis=1)]
    if not len(tri): raise ValueError('empty hand region')
    edges=np.array([np.linalg.norm(vertices[tri[:,i]]-vertices[tri[:,(i+1)%3]],axis=1) for i in range(3)])
    # Every subtriangle edge <= 1 mm. Distance is 1-Lipschitz, so the
    # sampled minimum bounds the true surface minimum within 1 mm.
    divisions=np.maximum(1,np.ceil(edges.max(axis=0)/spacing).astype(int))
    batches=[]
    for n in np.unique(divisions):
        bary=np.array([(i/n,k/n,1-(i+k)/n) for i in range(n+1) for k in range(n+1-i)])
        batches.append(np.einsum('ki,tij->tkj',bary,vertices[tri[divisions==n]]).reshape(-1,3))
    return np.concatenate(batches),edges.ravel(),tri


def native_view(record, output):
    """Crop the held root grab, never race it with another async View3D grab."""
    from PIL import Image
    root_path=output/(record['name']+'.png')
    if root_path.exists():
        im=Image.open(root_path).convert('RGBA')
        # The viewport is recorded in points; the grab is in device pixels
        # (2x on a Retina display). A record without the ratio is 1x.
        scale=record.get('devicePixelRatio',1)
        w,h=(v*scale for v in record['viewport'])
        # A capture with no recorded origin is a full-screen replay under its top bar.
        x,y=(v*scale for v in record['viewportOrigin']) if 'viewportOrigin' in record else (0,im.height-h)
        return im.crop((round(x),round(y),round(x+w),round(y+h)))
    return None
