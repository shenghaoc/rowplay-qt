# SPDX-License-Identifier: GPL-3.0-or-later
"""Step 5: the swivel with its gate, the handle, the shaft, the sleeve with its collar, and the blade."""
from dimensions import *
T=mat('trim',rough=.4,vc=True); P=mat('paint',rough=.28,coat=1,vc=True); C=bpy.data.materials['carbon']; AL=bpy.data.materials['alloy']; G=mat('grip','#2b2f36',rough=.9)
SY,SZ=-.04,.043        # the shaft axis from the pin, in the frame of the oar
R_S=.027
LIME=lin('#b4c930'); TEAL=lin('#1f8fa8'); BLK=lin('#17191c'); STEEL=lin('#9a9fa4')
# ---- swivel (black plastic) with its gate and screw
def box(o,u,v,n,a,b,r,t0,t1,bev): return plate(rrect(a,b,r,3),t0,t1,(o,u,v,n),bev)
sw=M(); W=.021
barrel=lathe([(-.0805,.0115),(-.0790,.0130),(.0065,.0130),(.0080,.0115)],'y',20)
# the U: back, sill and front post as one section (z,y) swept across the swivel
u=[(.004,-.0775),(.066,-.0775),(.0755,-.0735),(.0790,-.0660),(.0790,-.0060),(.0725,-.0060),(.0725,-.0600),(.0690,-.0655),(.0630,SY-R_S-.0006),(.0245,SY-R_S-.0006),(.0185,SY-R_S+.004),(.0163,-.0580),(.0163,.0010),(.0100,.0060),(.0030,.0060)]
def slab_x(sec,w,bev):
    m=M(); c=(sum(p[0] for p in sec)/len(sec),sum(p[1] for p in sec)/len(sec))
    def ins(d):
        o=[]
        for i in range(len(sec)):
            a,b,e=Vector(sec[i-1]),Vector(sec[i]),Vector(sec[(i+1)%len(sec)]); t=((b-a).normalized()+(e-b).normalized()).normalized(); o.append(b+Vector((-t.y,t.x))*d)
        return o
    m.loft([[(x,q.y,q.x) for q in ins(d)] for x,d in ((-w,bev),(-w+bev,0),(w-bev,0),(w,bev))],close=True,caps=True); return m
sw.add(barrel); sw.add(slab_x(u,W,.0014))
gate=M(); gate.add(box((0,.0005,.0435),(1,0,0),(0,0,-1),(0,1,0),.0075,.0405,.004,-.0032,.0032,.001))
gate.add(lathe([(-.018,.0032),(.012,.0032)],'y',8,(0,0,.0757))); gate.add(lathe([(.0037,.0060),(.0045,.0086),(.0125,.0086),(.0135,.0070)],'y',12,(0,0,.0757)))
gate.add(lathe([(-.0035,.0048),(.0062,.0048)],'y',10,(0,0,.0115)))
n0=len(sw.f); sw.add(gate)
def two(name,m,material,sharp=35,col=None):
    """the right part, and the left part as its mirror image in z (the frame of the left oar has a half turn)"""
    for s in (1,-1):
        o=obj(f'{name}-{"right" if s>0 else "left"}',[(x,y,z*s) for x,y,z in m.v],[f if s>0 else tuple(reversed(f)) for f in m.f],material,sharp,recalc=False)
        bm=bmesh.new(); bm.from_mesh(o.data); bmesh.ops.recalc_face_normals(bm,faces=bm.faces); bm.to_mesh(o.data); bm.free(); finish(o.data,sharp)
        if col: paint(o,lambda c,v,n,s=s:col((c[0],c[1],c[2]*s)))
two('swivel',sw,T,30,lambda c: STEEL if c[1]>-.0028 and c[2]>.012 and abs(c[0])<.0115 and c[1]>-.0033 and (c[1]>.0005 or abs(c[0])<.0076) and c[2]>.018 else BLK)
# ---- grip: foam with a rounded end and a ring at the shaft
E0=-.9015; gl=.30
pr=[(E0,.0),(E0,.0182),(E0+.0009,.0200),(E0+.0028,.0212),(E0+.0055,.0216)]+[(lerp(E0+.012,E0+gl,i/14),.0216+(.0233-.0216)*math.sin(math.pi*min(i/14,1))**.5) for i in range(1,15)]+[(E0+gl+.002,.0205),(E0+gl+.004,.0178)]
g=lathe(pr[1:],'x',22,(0,SY,SZ)); two('grip',g,G,40)
# ==== the blade group: origin on the shaft axis, BX outboard of the pin
BX=2.89-.9015-.245
def X(x): return x-BX
shaft=[(E0+gl-.01,.0165),(-.30,.0176),(-.10,.0188),(.20,.0188),(.70,.0180),(1.20,.0166),(BX-.26,.0150)]
rows=[(X(lerp(shaft[0][0],shaft[-1][0],i/16)),interp(shaft,lerp(shaft[0][0],shaft[-1][0],i/16))) for i in range(17)]
two('shaft',lathe(rows,'x',18),C,40)
# the sleeve: a D, its flat on the back face of the swivel; the collar clamps inboard of the swivel.
# The blade is authored flat (feathered): the face that is on the swivel at the square is +y there.
def D(r,flat,n=26):
    o=[]
    for i in range(n):
        a=2*math.pi*i/n; y,z=r*math.cos(a),r*math.sin(a)
        o.append((max(y,-flat),z))
    return o
sl=M(); L0,L1=-.115,.135
prof=[(L0,.0195),(L0+.003,.0215),(L0+.030,.0245),(L0+.036,.0268)]+[(L1-.036,.0268),(L1-.030,.0245),(L1-.003,.0212),(L1,.0193)]
sl.loft([[(X(x),a,b) for a,b in D(r,min(r,.0232))] for x,r in prof],close=True,caps=True)
for i in range(5): # grip ribs either side of the swivel
    for x in (-.072+.006*i,.052+.006*i): sl.add(lathe([(X(x),.0266),(X(x+.0008),.0281),(X(x+.0024),.0281),(X(x+.0032),.0266)],'x',20))
n1=len(sl.f)
co=M(); c0,c1=-.0215-.024,-.0215
co.add(lathe([(X(c0),.0262),(X(c0+.001),.0330),(X(c0+.004),.0365),(X(c1-.006),.0365),(X(c1-.003),.0430),(X(c1-.001),.0440),(X(c1),.0425),(X(c1),.0262)],'x',28))
co.add(plate(rrect(.0085,.0060,.003,2),-.0105,.0105,((X(c0+.010),.0385,0),(1,0,0),(0,1,0),(0,0,1)),.001))
sl.add(co)
two('sleeve',sl,T,32,lambda c: TEAL if X(c0)-1e-4<=c[0]<=X(c1)+1e-4 and math.hypot(c[1],c[2])>.0268 else LIME)
# ---- the blade: a smooth-faced hatchet, 460 mm long, 215 mm at the widest and 165 mm at the tip
OUT=[(-.215,-.0165,.0165),(-.185,-.021,.0225),(-.150,-.029,.040),(-.110,-.0355,.070),(-.065,-.041,.106),(-.015,-.0445,.137),(.035,-.0465,.157),(.085,-.0475,.1665),(.130,-.0475,.1675),(.175,-.0465,.1620),(.210,-.0445,.1500),(.230,-.0415,.1370),(.240,-.0355,.1250),(.245,-.0240,.1080)]
TOP=[(x,a) for x,a,b in OUT]; BOT=[(x,b) for x,a,b in OUT]
XS=[-.215,-.200,-.185,-.165,-.140,-.110,-.080,-.050,-.020,.010,.040,.070,.100,.130,.155,.180,.200,.215,.2265,.235,.2405,.2438,.245]
NV=16; up=[];dn=[]
for x in XS:
    t0,b0=interp(TOP,x),interp(BOT,x); zc,h=(t0+b0)/2,(b0-t0)/2; t=(x+.215)/.46; a=[];b=[]
    for j in range(NV+1):
        v=.5-.5*math.cos(math.pi*j/NV); z=lerp(t0,b0,v)
        y=.019*((z-zc)/.107)**2*smooth(t*2.2)+.046*t*t
        e=min(v,1-v)*2; rib=max(0,1-(z/.024)**2)*max(0,1-t/.62)**1.3
        th=.0030*min(1,(e*14)**.5)                      # 3 mm laminate, thinned at the edge
        a.append((x,y+th/2+.0135*max(0,1-(z/.0185)**2)**.5*max(0,1-t/.16)**1.2,z)); b.append((x,y-th/2-.0140*rib,z))
    up.append(a); dn.append(b)
m=M(); U=m.loft(up); Dn=m.loft([list(reversed(r)) for r in dn])
for i in range(len(XS)-1):
    m.f.append((U[i][0],U[i+1][0],Dn[i+1][-1],Dn[i][-1])); m.f.append((U[i+1][-1],U[i][-1],Dn[i][0],Dn[i+1][0]))
tip=U[-1]+Dn[-1]; m.f+= [(U[-1][j],U[-1][j+1],Dn[-1][NV-j-1],Dn[-1][NV-j]) for j in range(NV)]
loop=[m.v[i] for i in U[0]]+[m.v[i] for i in Dn[0]]; n=len(loop); rows=[]
for k in range(8):
    t=k/7; w=smooth(t); x=lerp(-.285,-.215,t); r=.0163; row=[]
    for (lx,ly,lz) in loop:
        a=math.atan2(ly,lz); row.append((x,lerp(r*math.sin(a),ly,w),lerp(r*math.cos(a),lz,w)))
    rows.append(row)
q=M(); q.loft(rows,close=True); q.f.append(tuple(range(n))); m.add(q)
for s in (1,-1):
    o=obj('blade-'+('right' if s>0 else 'left'),[(x,y,z*s) for x,y,z in m.v],m.f,P,50,weld=2e-5)
    L=lambda d:((.095+d,0,0),(1,0,-.42*s))
    cut(o.data,[L(0),L(.012),L(.030)]); finish(o.data,50)
    def col(c,v,n,s=s):
        d=(c[0]-.095)-.42*c[2]*s; return NAVY if d>.030 else WHITE if d>.012 else SKY if d>0 else WHITE
    paint(o,col)
# ---- pose the right oar to look at it
def show(yaw,roll,name,eye,tgt,lens=55):
    Mx=Matrix.Translation(B(pin(1)))@Matrix.Rotation(yaw,4,'Z')
    tmp=[]
    for n in ('swivel','grip'):
        o=bpy.data.objects[n+'-right']; o.matrix_world=Mx
    for n in ('shaft','sleeve','blade'):
        o=bpy.data.objects.get(n+'-right')
        if o: o.matrix_world=Mx@Matrix.Translation(B((BX,SY,SZ)))@Matrix.Rotation(roll,4,'X')
    for n in ('swivel','grip','shaft','sleeve','blade'):
        o=bpy.data.objects.get(n+'-left')
        if o: o.hide_render=True
    look(name,eye,tgt,lens)
show(0,math.pi/2,'oar-1',(1.10,.55,.62),(.79,.31,.25))
show(0,math.pi/2,'oar-3',(2.95,.55,1.15),(2.45,.27,.28))
show(0,0,'oar-4',(2.9,.85,.9),(2.45,.30,.30))
show(0,math.pi/2,'oar-5',(3.2,.6,-.6),(2.45,.27,.28))
result={'tris':tris(),'blade':len(bpy.data.objects['blade-right'].data.polygons)}
