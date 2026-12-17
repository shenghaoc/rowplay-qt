# SPDX-License-Identifier: GPL-3.0-or-later
"""Step 2: the decks, the paint lines and the fin."""
from dimensions import *
P=bpy.data.materials['paint']; C=mat('carbon','#1b1e22',rough=.33,coat=.8)
Z=zgrid(); N=9; side=[]
for z in Z:
    b=beam(z)+.0008; w=opening(z); side.append([(lerp(b,w,(j/N)**.9),z) for j in range(N+1)])
m=M(); m.loft([[(x,deck_y(x,z),z) for x,z in r] for r in side])
k=M(); k.add(m,mirror=True)
deck=obj('deck',k.v,k.f,P,sharp=50,weld=2e-5); orient(deck,lambda c:(0,1,0))
# ---- livery. Bow end navy, raked, then a white gap and a sky pinstripe. Stern end: the same.
def rake(z0,s): return ((0,0.07,z0),(0,-s*.9,1.0))
bowZ=[-1.62,-1.585,-1.555]; stZ=[1.74,1.705,1.675]
hull=bpy.data.objects['hull']
cut(hull.data,[rake(z,1) for z in bowZ]+[rake(z,-1) for z in stZ]+[((0,.046,0),(0,1,0)),((0,.058,0),(0,1,0))])
def f(c,z0,s): return (c[2]-z0)-s*.9*(c[1]-.07)
def hullcol(c,v,n):
    b=[f(c,z,1) for z in bowZ]; s=[f(c,z,-1) for z in stZ]
    if b[0]<0 or s[0]>0: return NAVY
    if 0<b[1] and b[2]<0 or s[1]<0 and s[2]>0: return SKY
    if b[2]>0 and s[2]<0 and .046<c[1]<.058: return NAVY
    return WHITE
paint(hull,hullcol)
# deck spear: a navy blade along the crown, wide at the cockpit end, closing at each tip
def spear(z0,z1,w0,w1):   # line x = w(z)
    d=Vector((w1-w0,0,z1-z0)); return [((s*w0,0,z0),(s*d.z,0,-d.x)) for s in (1,-1)]
cut(deck.data,spear(-1.15,-3.8,.052,.004)+spear(1.25,3.8,.052,.004)+[((0,0,-1.10),(a,0,1)) for a in (2.6,-2.6)]+[((0,0,1.20),(a,0,1)) for a in (2.6,-2.6)])
def deckcol(c,v,n):
    if c[2]+2.6*abs(c[0])<-1.10: w=lerp(.052,.004,(c[2]+1.15)/(-2.65))
    elif c[2]-2.6*abs(c[0])>1.20: w=lerp(.052,.004,(c[2]-1.25)/2.55)
    else: return WHITE
    return NAVY if abs(c[0])<w else WHITE
paint(deck,deckcol)
# fin: a thin swept plate below the stern
root=keel(2.05)+.015; rows=[]
for y,a,b in ((root,1.92,2.20),(keel(2.05)-.05,1.985,2.205),(keel(2.05)-.105,2.06,2.21)):
    o=[]
    for i in range(20):
        t=2*math.pi*i/20; u=(1-math.cos(t))/2; o.append((math.copysign(.0035*abs(math.sin(t))**.7,math.sin(t)),y,lerp(a,b,u)))
    rows.append(o)
m=M(); m.loft(rows,close=True,caps=True); obj('fin',m.v,m.f,C)
look('deck-1',(1.5,1.5,-2.6),(0,0.02,-.5),40)
look('deck-2',(5.2,1.9,-5.6),(0,0,.0),50,(1600,700))
look('deck-3',(1.2,1.2,2.6),(0,0.02,.7),40)
result={'tris':tris()}
