# SPDX-License-Identifier: GPL-3.0-or-later
"""The dimensions that more than one step uses. `rowing-shell.md` gives the sources."""
from kit import *
TIP_B, TIP_S = -0.850, 0.975      # ends of the cockpit opening
def opening(z):
    """half-width of the cockpit opening at deck level"""
    W=beam(z)-SKIN
    if z<=TIP_B or z>=TIP_S: return 0.0
    u=min((z-TIP_B)/0.36,1); w=W*(1-(1-u)**2.3)**.62
    v=min((TIP_S-z)/0.09,1); return w*(1-(1-v)**3.2)**.42
def zgrid():
    a=[lerp(-HALF_LENGTH+.012,TIP_B,1-(1-i/34)**1.25 if i<34 else 1) for i in range(35)]
    u=[TIP_B+.36*(i/13)**1.9 for i in range(1,14)]
    mid=[lerp(TIP_B+.36,TIP_S-.09,i/22) for i in range(1,23)]
    v=[TIP_S-.09*(1-i/9)**1.9 for i in range(1,10)]
    c=[lerp(TIP_S,HALF_LENGTH-.012,(i/34)**1.2) for i in range(1,35)]
    return a+u+mid+v+c
def cut(me,planes):
    bm=bmesh.new(); bm.from_mesh(me)
    for co,no in planes:
        bmesh.ops.bisect_plane(bm,geom=bm.verts[:]+bm.edges[:]+bm.faces[:],plane_co=B(co),plane_no=B(no),dist=1e-5)
    bm.to_mesh(me); bm.free()
def orient(o,fn):
    """flip an open skin when its normals disagree with fn(centre)"""
    R=lambda p:Vector((p[0],p[2],-p[1])); me=o.data
    s=sum(R(p.normal).dot(Vector(fn(R(p.center))))*p.area for p in me.polygons)
    if s<0: me.flip_normals()
WHITE=lin('#e8eae9'); NAVY=lin('#1b4486'); SKY=lin('#5fa8d8'); BLACK=lin('#1d2024')
SEAT_TOP_Y=.10; SEAT_TOP=.118; SEAT_ORIGIN_Y=SEAT_TOP_Y-SEAT_TOP; CARR_Z=-.14; SEAT_Z=-.09; TRAVEL=(-.178,.091,.357)    # rig_pose::ROW_SEAT_CATCH and ROW_SEAT_TRAVEL
FLOOR_Y=SEAT_TOP_Y-.16; RAIL_X=.0825; RAIL_TOP=.015; RAIL_BASE=SEAT_ORIGIN_Y+RAIL_TOP-.013
WHEEL_R,WHEEL_DZ=.0155,.078
PITCH=math.radians(42); TOUCH=(FLOOR_Y+.0168-.0016/math.cos(PITCH),.6094)
def sole(along,x=0,out=0):
    """a point on the plane of the soles: `along` from the heel point up the board, `out` toward the feet"""
    u=Vector((0,math.sin(PITCH),math.cos(PITCH))); n=Vector((0,math.cos(PITCH),-math.sin(PITCH)))
    o=Vector((0,TOUCH[0]+math.tan(PITCH)*(.605-TOUCH[1]),.605)); return o+u*along+n*out+Vector((x,0,0))
BU=Vector((0,math.sin(PITCH),math.cos(PITCH))); BN=Vector((0,math.cos(PITCH),-math.sin(PITCH)))
def floor_y(x): return FLOOR_Y-.0006+.2*x*x
def inner(z,y): return section_at_height(z,y,SKIN)
BARE=lin('#15181b')
PIN=Vector((.80,.325,.267))     # row_equipment::OARLOCK, the mean of the two pins
GATE=.010                        # row_equipment::GATE_DIFFERENCE: the starboard gate is higher
def pin(side): return Vector((side*PIN.x,PIN.y+side*GATE/2,PIN.z))
