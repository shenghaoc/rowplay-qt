# SPDX-License-Identifier: GPL-3.0-or-later
"""Step 4: the wing rigger, the pins and the height washers."""
from dimensions import *
AL=mat('alloy','#aeb3b8',rough=.3,metal=1); T=mat('trim',rough=.4,vc=True); C=bpy.data.materials['carbon']
PX,PY,PZ=PIN; DROP=.0110      # the boss goes down with the gate
# ---- the wing: one aluminium aerofoil over the saxboards, swept aft and up to the pins
half=catmull([(0,.1015,-.700),(.09,.1015,-.700),(.185,.102,-.690),(.285,.120,-.620),(.44,.163,-.430),(.60,.208,-.170),(.725,.240,.070),(.790,.2535,.205),(PX,.2555,.237)],5)
for q in half: w=smooth((q.z+.66)/.90); q.z+=(PZ-.237)*w; q.y-=DROP*w
path=[Vector((-p.x,p.y,p.z)) for p in reversed(half[1:])]+half
def foil(t):
    s=abs(2*t-1); c=lerp(.052,.021,smooth((s-.25)/.72)); h=lerp(.0125,.0095,smooth(s))
    out=[]
    for i in range(20):      # a rounded leading edge and a thin trailing edge
        a=2*math.pi*i/20; x=math.cos(a); k=math.sin(a)*(1-.45*(1-x)/2*1.0)
        out.append((x*c, math.copysign(abs(k)**.85,k)*h))
    return out
w=sweep(path,foil); k=M(); k.add(w)
# the boss on the pin, and the C-bracket that holds the top of the pin, on the bow side
st=M()
st.add(lathe([(.2305,.0150),(.2320,.0185),(.2530,.0185),(.2550,.0165)],'y',24,(PX,0,PZ)))
c=catmull([(PX-.004,.2390,PZ-.014),(PX-.006,.2400,PZ-.040),(PX-.007,.255,PZ-.0535),(PX-.007,.289,PZ-.0555),(PX-.007,.334,PZ-.0555),(PX-.007,.3695,PZ-.0530),(PX-.006,.3815,PZ-.040),(PX-.004,.3825,PZ-.014),(PX,.3825,PZ+.010)],5)
st.add(sweep(c,lambda t:[(b,a) for a,b in oval(.0115,.0042,14,3.2)],up=(1,0,0)))
k.add(st,mirror=True); obj('riggers',k.v,k.f,AL,sharp=38)
# ---- pins, height washers and nuts. The washers below and above the swivel set the height of each gate
k=M()
for side in (1,-1):
    y=pin(side).y; p=M(); low,high=y-.0806,y+.0081      # the two faces of the swivel
    p.add(lathe([(.225,.0065),(.393,.0065),(.394,.0055)],'y',16,(PX,0,PZ)))
    for y0,y1 in ((.2552,low),(high,.3825-.0042)):
        n=max(round((y1-y0)/.0033),1) if y1-y0>.001 else 0
        for i in range(n):
            h=(y1-y0)/n; p.add(lathe([(y0+i*h+.0002,.013),(y0+(i+1)*h-.0002,.013)],'y',20,(PX,0,PZ)))
    for y0,y1 in ((.2225,.2302),(.3875,.3950)): p.add(lathe([(y0,.0098),(y0+.001,.011),(y1-.001,.011),(y1,.0098)],'y',6,(PX,0,PZ)))
    if side<0: p.v=[(-x,y,z) for x,y,z in p.v]; p.f=[tuple(reversed(f)) for f in p.f]
    k.add(p)
p=M()
# saddle bolts of the wing: two on each saxboard
for x in (.158,.186):
    for dz in (-.018,.018): p.add(lathe([(.1105,.0075),(.1165,.0075),(.1172,.0062)],'y',6,(x,0,-.692+dz+ (x-.158)*.35)))
k.add(p,mirror=True); obj('oarlocks',k.v,k.f,AL,sharp=30)
# clamp feet between the wing and the saxboard
f=M(); f.add(plate(rrect(.022,.046,.010,3),.0835,.0935,((.172,0,-.690),(1,0,0),(0,0,-1),(0,1,0)),.002))
k=M(); k.add(f,mirror=True); obj('wing-feet',k.v,k.f,C)
look('rig-1',(2.1,.95,1.5),(.25,.12,-.2),45)
look('rig-2',(1.12,.50,.62),(.79,.31,.22),60)
look('rig-3',(0.0,.75,-3.2),(0,.12,0),50,(1500,560))
result={'tris':tris()}
