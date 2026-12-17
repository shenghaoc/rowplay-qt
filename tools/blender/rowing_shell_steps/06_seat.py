# SPDX-License-Identifier: GPL-3.0-or-later
"""Step 6: the seat, the foot stretcher with its heel cups, and the deck fittings."""
from dimensions import *
T=mat('trim',rough=.4,vc=True); C=bpy.data.materials['carbon']; AL=bpy.data.materials['alloy']; G=mat('grip','#2b2f36',rough=.9); RB=mat('rubber','#17191b',rough=.85); P=bpy.data.materials['paint']
BLK=lin('#17191c'); NYL=lin('#d9dbd8'); STEEL=lin('#9a9fa4')
# ---- the seat top: a carbon shell with two sit-bone holes, a notch at the tail and thigh reliefs. In the frame of the carriage.
def outline(a):
    c,s=math.cos(a),math.sin(a); w=.150*math.copysign(abs(c)**.72,c); d=.124*math.copysign(abs(s)**.80,s)
    if s>0: w*=1-.10*s*s; d-=.020*max(0,1-abs(w)/.050)*0+.016*max(0,(abs(w)-.045)/.105)*s   # the front: a tongue between the thighs
    else: d+=.030*max(0,1-(w/.034)**2)            # the tail notch, for the coccyx
    return w,d
HX,HZ,HR=.056,-.030,.0215
def top(x,z):
    r=math.hypot(x/.150,z/.124)
    y=SEAT_TOP-.0078*(1-min(r,1)**2)               # a dish
    y-=.0022*math.exp(-((abs(x)-HX)**2+(z-HZ)**2)/.0013)
    y-=.014*smooth((z-.070)/.054)                  # the front rolls down below the thighs
    y-=.006*smooth((abs(z)-.0)/.1)*max(0,1-(x/.026)**2)*(1 if z<0 else .4)
    h=math.hypot(abs(x)-HX,z-HZ)
    return y
NA,NR=56,9; m=M(); rows=[]
for k in range(NR+1):
    f=1-(k/NR)*.96; row=[]
    for i in range(NA):
        w,d=outline(2*math.pi*i/NA); x,z=w*f,d*f; row.append((x,top(x,z),z+SEAT_Z))
    rows.append(row)
edge=[]
for dy,ins in ((-.0115,.955),(-.0100,.985),(-.0050,1.0),(-.0015,.997)):
    edge.append([(outline(2*math.pi*i/NA)[0]*ins,top(outline(2*math.pi*i/NA)[0],outline(2*math.pi*i/NA)[1])+dy,outline(2*math.pi*i/NA)[1]*ins+SEAT_Z) for i in range(NA)])
bot=[[(outline(2*math.pi*i/NA)[0]*f,.1015-.000*f if f<.8 else min(.1015,top(*outline(2*math.pi*i/NA))-.0115),outline(2*math.pi*i/NA)[1]*f+SEAT_Z) for i in range(NA)] for f in (.04,.7,.93)]
m.loft(bot+edge+rows,close=True,caps=True)
pad=obj('seat-pad',m.v,m.f,G,40)
# holes: cut through with two cylinders
for s in (1,-1):
    bpy.ops.mesh.primitive_cylinder_add(vertices=24,radius=HR,depth=.08,location=B((s*HX,.11,HZ+SEAT_Z))); c=bpy.context.object
    md=pad.modifiers.new('b','BOOLEAN'); md.operation='DIFFERENCE'; md.object=c; md.solver='EXACT'
    bpy.context.view_layer.objects.active=pad; bpy.ops.object.modifier_apply(modifier='b'); bpy.data.objects.remove(c,do_unlink=True)
finish(pad.data,40)
# ---- undercarriage: two alloy side plates, two axles, four nylon wheels between guides
WY=RAIL_TOP+.016; a=M()
for x in (RAIL_X-.0135,):
    sec=[(-.100,.0990),(.100,.0990),(.100,.0920),(.094,.0250),(.086,.0190),(.070,.0190),(.060,.0300),(.048,.0760),(.036,.0840),(-.036,.0840),(-.048,.0760),(-.060,.0300),(-.070,.0190),(-.086,.0190),(-.094,.0250),(-.100,.0920)]
    pl=M(); pl.loft([[(x+d,y,z+SEAT_Z) for z,y in sec] for d in (-.0015,.0015)],close=True,caps=True); a.add(pl,mirror=True)
for dz in (-WHEEL_DZ,WHEEL_DZ):
    a.add(lathe([(-RAIL_X-.012,.0038),(RAIL_X+.012,.0038)],'x',10,(0,WY,SEAT_Z+dz)))
    f=M(); f.add(plate(rrect(.018,.013,.003,2),.0965,.1010,((RAIL_X,0,SEAT_Z+dz),(1,0,0),(0,0,-1),(0,1,0)),.001)); a.add(f,mirror=True)
obj('seat-carriage',a.v,a.f,AL,30)
w=M()
for dz in (-WHEEL_DZ,WHEEL_DZ):
    q=lathe([(RAIL_X-.0078,.0075),(RAIL_X-.0078,.0145),(RAIL_X-.0066,WHEEL_R),(RAIL_X+.0066,WHEEL_R),(RAIL_X+.0078,.0145),(RAIL_X+.0078,.0075)],'x',20,(0,WY,SEAT_Z+dz)); w.add(q,mirror=True)
o=obj('seat-rollers',w.v,w.f,T,30); paint(o,lambda c,v,n:NYL)
Mx=Matrix.Translation(B((0,SEAT_ORIGIN_Y,CARR_Z+.04)))
for n in ('seat-pad','seat-carriage','seat-rollers'): bpy.data.objects[n].matrix_world=Mx
# ==== stretcher
F0,F1=.075,.330
def hw(margin=.004):
    return min(inner(p.z,p.y) for p in [sole(a,0,d) for a in (F0,F1) for d in (0,-.012)])-margin
W=hw(); mid=(F0+F1)/2; H=(F1-F0)/2
# one plate with a notch between the shoes at the top and at the bottom, and a hole below each forefoot strap
ol=[]
R=.026
def arc(cx,cy,r,a0,a1,k=4): return [(cx+r*math.cos(math.radians(lerp(a0,a1,i/k))),cy+r*math.sin(math.radians(lerp(a0,a1,i/k)))) for i in range(k+1)]
ol+=arc(W-R,-H+R,R,-90,0)+arc(W-R,H-R,R,0,90)+arc(.030+.010,H-.010,.010,90,180)[::1]+arc(0,H-.075,.030,0,-180,6)+arc(-.040,H-.010,.010,0,90)+arc(-W+R,H-R,R,90,180)+arc(-W+R,-H+R,R,180,270)
pl=plate([(x,y) for x,y in ol],-.010,0,(sole(mid),(1,0,0),BU,BN),.002)
obj('foot-stretcher',pl.v,pl.f,C,30)
# heel cups: the shape that the heels rest in (measured by hero-fit)
hx,hz=.065,.566; rows=[]
for h,r in ((-.002,.040),(.020,.040),(.0255,.0385),(.027,.0365),(.0255,.0340),(.022,.033),(-.002,.033)):
    row=[]
    for i in range(17):
        x=hx+r*math.cos(math.pi*i/16); y=floor_y(hx)+h; z=hz-.9*r*math.sin(math.pi*i/16); row.append((min(x,inner(z,y)-.001-(.040-r)/2),y,z))
    rows.append(row)
c=M(); Rr=c.loft(rows,loop=True); c.f.append(tuple(r[0] for r in Rr)); c.f.append(tuple(reversed([r[-1] for r in Rr])))
k=M(); k.add(c,mirror=True); obj('heel-cups',k.v,k.f,RB,35)
# hardware: the top bar with its wing nuts, a rack on each side of the hull, the keel strut
h=M(); bar=sole(.292,0,-.022); rb=inner(bar.z,bar.y)-.010
h.add(lathe([(-rb,.0085),(rb,.0085)],'x',14,(0,bar.y,bar.z)))
s=M(); s.add(lathe([(rb-.016,.0085),(rb-.015,.0135),(rb-.004,.0135),(rb-.003,.0120)],'x',10,(0,bar.y,bar.z)))
s.add(plate(rrect(.012,.016,.004,2),-.020,-.009,(sole(.292,.065),(1,0,0),BU,BN),.0015))
pz=[lerp(.66,.94,i/10) for i in range(11)]
rk=M(); rk.loft([[(inner(z,y)-d,y,z) for d,y in ((.0005,.052),(.005,.052),(.005,.030),(.0005,.030))] for z in pz],close=True,caps=True); s.add(rk)
h.add(s,mirror=True)
foot=Vector((0,FLOOR_Y+.004,.93)); a0=sole(.16,0,-.014)
h.add(sweep([a0,(a0+foot)/2,foot],lambda t:oval(.010,.006,12,3)))
h.add(plate(rrect(.016,.045,.005,2),0,.006,((0,FLOOR_Y,.93),(1,0,0),(0,0,-1),(0,1,0)),.0015))
obj('stretcher-hardware',h.v,h.f,AL,35)
# ==== deck fittings: two hatch ports, the bow ball, the bow-number clip
f=M()
def port(z):
    y=deck_y(0,z); e=1e-3; slope=(deck_y(0,z+e)-deck_y(0,z-e))/(2*e); n=Vector((0,1,-slope)).normalized(); v=Vector((1,0,0)); u=n.cross(v)
    q=lathe([(-.004,.066),(.0035,.066),(.0050,.0640),(.0050,.0560),(.0030,.0550),(.0030,.0530),(.0048,.0520),(.0060,.0300),(.0060,.0150)],'y',32)
    q.v=[tuple(Vector((0,y-.001,z))+v*p[0]+n*p[1]+u*p[2]) for p in q.v]; return q
for z in (1.085,): f.add(port(z))
n1=len(f.v)
tz=-HALF_LENGTH; ty=(sheer(tz)+keel(tz))/2+.004
f.add(lathe([(-.020*math.cos(math.pi*i/10)-.010,max(.020*math.sin(math.pi*i/10),.0004)) for i in range(11)],'z',16,(0,ty,tz)))
o=obj('fittings',f.v,f.f,T,40); paint(o,lambda c,v,n: lin('#f1f2f0') if c[2]<-3 else lin('#23272c'))
look('seat-1',(.62,.62,.62),(0,.06,-.15),45)
look('seat-2',(.55,.75,1.45),(0,0,.62),45)
look('seat-3',(.35,.35,-4.5),(0,.05,-3.7),50)
result={'tris':tris(),'board':W}
