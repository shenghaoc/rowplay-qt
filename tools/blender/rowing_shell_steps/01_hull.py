# SPDX-License-Identifier: GPL-3.0-or-later
"""Step 1: the hull skin from the station table and the section law."""
from kit import *
stage()
WHITE=lin('#e8eae9'); NAVY=lin('#1f4a86');
P=mat('paint',rough=.28,coat=1,vc=True)
# stations: close at the ends and at the cockpit
def zs_(n=96):
    return [-HALF_LENGTH*math.cos(math.pi*i/n)*(1-.12*math.sin(math.pi*i/n)**2) if False else lerp(-HALF_LENGTH,HALF_LENGTH,.5-.5*math.cos(math.pi*i/n)) for i in range(1,n)]
zs=sorted(set(round(z,4) for z in zs_(100)))
SS=[i/26 for i in range(14)]+[.5+.5*t for t in (.10,.22,.36,.50,.64,.76,.88,1.0)]
rows=[]
for z in zs:
    h=[section_point(z,s) for s in SS]
    rows.append([(-x,y,z) for x,y in reversed(h[1:])]+[(x,y,z) for x,y in h])
m=M(); R=m.loft(rows)
for r,z in ((R[0],-HALF_LENGTH),(R[-1],HALF_LENGTH)):
    a=len(m.v); m.v.append((0,(sheer(z)+keel(z))/2,z))
    m.f+=[(r[j],r[j+1],a) for j in range(len(r)-1)]
hull=obj('hull',m.v,m.f,P,sharp=50)
# an open mesh: outward normals by test
import bmesh
bm=bmesh.new(); bm.from_mesh(hull.data); bm.faces.ensure_lookup_table()
s=sum(f.normal.x*f.calc_center_median().x*f.calc_area() for f in bm.faces)
if s<0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
bm.to_mesh(hull.data); bm.free()
paint(hull,lambda c,v,n:WHITE)
look('hull-1',(3.2,1.3,-6.5),(0,0,-1.2),50)
look('hull-2',(6,0.25,0),(0,0,0),50,(1600,420),ortho=8.2)
result={'tris':tris(),'draft':DRAFT}
