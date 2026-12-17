# SPDX-License-Identifier: GPL-3.0-or-later
"""Step 3: the cockpit tub, the seat deck, the saxboards and the tracks."""
from dimensions import *
P=bpy.data.materials['paint']; C=mat('carbon','#1b1e22',rough=.33,coat=.8)
AL=mat('alloy','#aeb3b8',rough=.3,metal=1); RB=mat('rubber','#17191b',rough=.85); T=mat('trim',rough=.4,vc=True)
# ---- tub: the inner skin, the floor and a wall at each end
rows=[]
zs=[lerp(COCKPIT_BOW,COCKPIT_STERN,i/30) for i in range(31)]
for z in zs:
    top=sheer(z)-.004; xf=inner(z,floor_y(.2)+.006)
    wall=[(inner(z,y),y,z) for y in [lerp(top,floor_y(xf)+.004,i/7) for i in range(8)]]
    fl=[(x,floor_y(x),z) for x in [lerp(wall[-1][0],-wall[-1][0],i/12) for i in range(1,12)]]
    rows.append(wall+fl+[(-x,y,z) for x,y,_ in reversed(wall)])
m=M(); R=m.loft(rows)
for r,row in ((R[0],rows[0]),(R[-1],rows[-1])):
    z=row[0][2]; n=len(row); up=m.ring([(row[0][0]*(1-2*i/(n-1)),deck_y(row[0][0]*(1-2*i/(n-1)),z)-.001,z) for i in range(n)])
    m.f+=[(r[i],r[i+1],up[i+1],up[i]) for i in range(n-1)]
tub=obj('cockpit-tub',m.v,m.f,C,sharp=40); orient(tub,lambda c:(-c[0],.1-c[1],(.06-c[2])*.2))
# ---- seat deck: a raised moulding below the tracks, rounded into the floor at its stern end
sd=M(); rows=[]
for z,y in [(COCKPIT_BOW+.002,RAIL_BASE)]+[(lerp(-.80,.205,i/10),RAIL_BASE) for i in range(11)]+[(.230,RAIL_BASE-.003),(.245,RAIL_BASE-.012),(.253,RAIL_BASE-.026),(.255,FLOOR_Y+.001)]:
    w=inner(z,max(y,FLOOR_Y+.006))+.0006
    rows.append([(w*s,y-(.012 if abs(s)<.34 else 0)*(1 if y>-.01 else 0),z) for s in (-1,-.9,-.36,-.335,-.15,.15,.335,.36,.9,1)])
sd.loft(rows); o=obj('seat-deck',sd.v,sd.f,C,sharp=30); orient(o,lambda c:(0,1,.1))
# ---- saxboards and coaming: one carbon moulding around the opening
def rim(side):
    pts=[]
    for z in [TIP_S-.09*(1-i/7)**1.7 for i in range(0,8)][::-1]+[lerp(TIP_S-.09,TIP_B+.36,i/20) for i in range(1,21)]+[TIP_B+.36*((12-i)/12)**1.7 for i in range(1,13)]:
        pts.append((side*opening(z),z))
    return pts
half=[p for p in rim(1)]
loop=half[:]  # stern corner -> bow tip
stern=[(half[0][0]*0,TIP_S)]
def raise_(z):      # lip above the deck: the saxboard 10 mm, the splash coaming up to 38 mm at the bow tip
    return .010+.030*smooth((-.755-z)/.085)+.004*smooth((z-.90)/.07)
def out(z):         # shoulder outside the hull (Falcon: 427.5 mm across the gunwales)
    return .0407*smooth((z+.80)/.26)*smooth((.955-z)/.24)
rows=[]
for i,(x,z) in enumerate(half):
    a=Vector(half[max(i-1,0)]); b=Vector(half[min(i+1,len(half)-1)])
    t=(b-a).normalized(); n=Vector((-t.y,t.x));
    if i==len(half)-1: n=Vector((0,-1))
    if i==0: n=Vector((0,1))
    if n.x<-1e-6 or (abs(n.x)<1e-6 and (n.y>0)!=(z>0)): n=-n
    h=raise_(z); e=out(z); base=deck_y(min(x+.006,beam(z)),z); b_=beam(z); sh=sheer(z)
    ox=x+n.x*.011; oz=z+n.y*.011
    lean=.012*smooth((-.755-z)/.085)
    ring=[(x,base-.030,z),(x,base+h-.004,z),(x+n.x*(.0025+lean),base+h-.0006,z+n.y*(.0025+lean)),(x+n.x*(.006+lean),base+h,z+n.y*(.006+lean))]
    e2=b_+max(e,.0005)
    A=[(lerp(x+.006,e2,.5),sh+h,z),(e2-.007,sh+h,z),(e2-.002,sh+h-.0025,z),(e2,sh+h-.007,z),(e2-.004,sh+h-.014,z),(b_+.001,sh-.022,z)]
    q=[(.0085+lean,h-.001),(.010+lean,h-.004),(.011+lean*.7,h*.5),(.0115+lean*.4,h*.3),(.012,.0),(.0125,-.002)]
    L=[(x+n.x*a_,(deck_y(min(x+n.x*a_,beam(z)),z+n.y*a_))+b2,z+n.y*a_) for a_,b2 in q]
    w=smooth(e/.030)
    ring+=[tuple(lerp(l[k],a_[k],w) for k in range(3)) for l,a_ in zip(L,A)]
    rows.append(ring)
g=M(); g.loft(rows,close=True); k=M(); k.add(g,mirror=True)
# close the stern lip across the centre
s0=rows[0]; strip=[[ (p[0]*c,p[1],p[2]) for p in s0] for c in (1,.5,0)]
q=M(); q.loft(strip,close=True); k.add(q,mirror=True)
gun=obj('gunwales',k.v,k.f,C,sharp=45,weld=4e-4)
bm=bmesh.new(); bm.from_mesh(gun.data); bmesh.ops.recalc_face_normals(bm,faces=bm.faces); bm.to_mesh(gun.data); bm.free(); finish(gun.data,45)
# ---- tracks: an aluminium channel 13 mm high for each wheel line, with end stops
reach=WHEEL_DZ+WHEEL_R+.010; z0=CARR_Z+TRAVEL[0]+SEAT_Z-reach; z1=CARR_Z+TRAVEL[2]+SEAT_Z+reach
sec=[(-.012,0),(-.012,.0025),(-.0075,.003),(-.0065,.0105),(-.0052,.013),(.0052,.013),(.0065,.0105),(.0075,.003),(.012,.0025),(.012,0)]
r=M(); r.loft([[(RAIL_X+a,RAIL_BASE+b,z) for a,b in sec] for z in (z0,z0+.002,z1-.002,z1)],close=True,caps=True)
for z in (z0+.004,z1-.004): r.add(plate(rrect(.009,.004,.002,2),0,.019,((RAIL_X,RAIL_BASE,z),(1,0,0),(0,0,-1),(0,1,0)),.0015))
k=M(); k.add(r,mirror=True); obj('slide-rails',k.v,k.f,AL,sharp=30)
look('cock-1',(.75,1.05,1.5),(0,0,.05),35)
look('cock-2',(.9,.75,-1.6),(0,.02,-.55),40)
result={'tris':tris()}
