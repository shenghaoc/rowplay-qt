# SPDX-License-Identifier: GPL-3.0-or-later
"""The modelling tools: lofts, sweeps, plates, lathes, corner colours and the look renders."""
import bpy, bmesh, math, os, sys
from mathutils import Vector, Matrix
from hull_lines import *
LOOK=None      # the folder of the renders, from model.py
def B(p): return (p[0], -p[2], p[1])
def lin(h):
    h=h.lstrip('#'); c=[int(h[i:i+2],16)/255 for i in (0,2,4)]
    return tuple(x/12.92 if x<=.04045 else ((x+.055)/1.055)**2.4 for x in c)+(1.0,)
def mat(name,color=None,rough=.4,metal=0,coat=0,vc=False):
    m=bpy.data.materials.get(name) or bpy.data.materials.new(name)
    m.use_nodes=True; nt=m.node_tree; b=nt.nodes.get('Principled BSDF')
    if color: b.inputs['Base Color'].default_value=lin(color)
    b.inputs['Roughness'].default_value=rough; b.inputs['Metallic'].default_value=metal; b.inputs['Coat Weight'].default_value=coat
    b.inputs['Coat Roughness'].default_value=.05
    if vc:
        a=nt.nodes.get('vc') or nt.nodes.new('ShaderNodeVertexColor'); a.name='vc'; a.layer_name='Color'
        nt.links.new(a.outputs['Color'],b.inputs['Base Color'])
    return m
def obj(name, verts, faces, material, sharp=35, parent=None, weld=1e-6, recalc=True):
    old=bpy.data.objects.get(name)
    if old: bpy.data.objects.remove(old,do_unlink=True)
    me=bpy.data.meshes.new(name); me.from_pydata([B(v) for v in verts],[],faces)
    bm=bmesh.new(); bm.from_mesh(me)
    if weld: bmesh.ops.remove_doubles(bm,verts=bm.verts,dist=weld)
    if recalc: bmesh.ops.recalc_face_normals(bm,faces=bm.faces)
    bm.to_mesh(me); bm.free()
    finish(me,sharp); me.materials.append(material)
    o=bpy.data.objects.new(name,me); bpy.context.scene.collection.objects.link(o)
    return o
def finish(me,sharp=35):
    for p in me.polygons: p.use_smooth=True
    me.set_sharp_from_angle(angle=math.radians(sharp))
class M:
    def __init__(s): s.v=[]; s.f=[]
    def ring(s,pts):
        i=len(s.v); s.v+= [tuple(p) for p in pts]; return list(range(i,i+len(pts)))
    def loft(s,rows,close=False,caps=False,loop=False):
        R=[s.ring(r) for r in rows]; n=len(R[0])
        pairs=list(zip(R,R[1:]))+([(R[-1],R[0])] if loop else [])
        for a,b in pairs:
            for j in range(n if close else n-1):
                k=(j+1)%n; s.f.append((a[j],a[k],b[k],b[j]))
        if caps: s.f.append(tuple(reversed(R[0]))); s.f.append(tuple(R[-1]))
        return R
    def add(s,o,mirror=False):
        b=len(s.v); s.v+=o.v; s.f+=[tuple(i+b for i in f) for f in o.f]
        if mirror:
            b=len(s.v); s.v+=[(-x,y,z) for x,y,z in o.v]; s.f+=[tuple(i+b for i in reversed(f)) for f in o.f]
        return s
def frames(path, up=(0,1,0)):
    """tangent, side, up for each point; `up` is a fixed reference"""
    out=[]; n=len(path); P=[Vector(p) for p in path]
    for i in range(n):
        t=(P[min(i+1,n-1)]-P[max(i-1,0)]).normalized()
        s=t.cross(Vector(up)).normalized(); u=s.cross(t).normalized(); out.append((P[i],t,s,u))
    return out
def catmull(pts, per):
    P=[Vector(p) for p in pts]; P=[2*P[0]-P[1]]+P+[2*P[-1]-P[-2]]; out=[]
    for i in range(1,len(P)-2):
        a,b,c,d=P[i-1:i+3]
        for k in range(per):
            t=k/per; out.append(.5*((2*b)+(c-a)*t+(2*a-5*b+4*c-d)*t*t+(3*b-a-3*c+d)*t**3))
    out.append(P[-2]); return out
def sweep(path, section, up=(0,1,0), caps=True):
    """section(i/(n-1)) -> [(side,up)]"""
    m=M(); F=frames(path,up); n=len(F)
    m.loft([[p+s*a+u*b for a,b in section(i/(n-1))] for i,(p,t,s,u) in enumerate(F)],close=True,caps=caps); return m
def oval(a,b,n=16,p=2.0):
    r=[]
    for i in range(n):
        t=2*math.pi*i/n; c,s=math.cos(t),math.sin(t)
        r.append((a*math.copysign(abs(c)**(2/p),c), b*math.copysign(abs(s)**(2/p),s)))
    return r
def lathe(profile,axis,n=24,at=(0,0,0)):
    """profile (along,radius); axis 'x','y','z'"""
    m=M(); rows=[]
    for s,r in profile:
        row=[]
        for i in range(n):
            t=2*math.pi*i/n; c,d=r*math.cos(t),r*math.sin(t)
            q={'x':(s,c,d),'y':(c,s,d),'z':(c,d,s)}[axis]; row.append(tuple(q[k]+at[k] for k in range(3)))
        rows.append(row)
    m.loft(rows,close=True,caps=True); return m
def plate(outline, t0, t1, frame, bevel=.0, seg=2):
    """outline [(u,v)] extruded along n from t0 to t1; frame=(origin,u,v,n)"""
    o,u,v,n=[Vector(q) for q in frame]; m=M()
    cu=sum(p[0] for p in outline)/len(outline); cv=sum(p[1] for p in outline)/len(outline)
    def off(d):
        # inset the outline by d along the vertex normals
        N=len(outline); r=[]
        for i in range(N):
            a,b,c=Vector(outline[i-1]),Vector(outline[i]),Vector(outline[(i+1)%N])
            e=((b-a).normalized()+(c-b).normalized()); e.normalize(); nn=Vector((-e.y,e.x))
            r.append(b+nn*d)
        return r
    area=sum(outline[i-1][0]*outline[i][1]-outline[i][0]*outline[i-1][1] for i in range(len(outline)))
    sgn=1 if area>0 else -1
    rows=[]
    if bevel:
        for k in range(seg+1):
            a=math.pi/2*k/seg; rows.append((off(sgn*bevel*(1-math.sin(a))),t0+(bevel*(1-math.cos(a)))*(1 if t1>t0 else -1)))
        for k in range(seg+1):
            a=math.pi/2*k/seg; rows.append((off(sgn*bevel*(1-math.cos(a))),t1-(bevel*(1-math.sin(a)))*(1 if t1>t0 else -1)))
    else: rows=[(outline,t0),(outline,t1)]
    m.loft([[o+u*p[0]+v*p[1]+n*t for p in r] for r,t in rows],close=True,caps=True); return m
def rrect(a,b,r,k=4):
    out=[]
    for cx,cy,s in ((a-r,-b+r,-90),(a-r,b-r,0),(-a+r,b-r,90),(-a+r,-b+r,180)):
        for i in range(k+1):
            t=math.radians(s+90*i/k); out.append((cx+r*math.cos(t),cy+r*math.sin(t)))
    return out
def paint(o,fn):
    """corner colours from fn(centre of face in rig frame, vertex position)"""
    me=o.data; a=me.color_attributes.get('Color') or me.color_attributes.new('Color','FLOAT_COLOR','CORNER')
    me.color_attributes.active_color=a
    R=lambda p:(p[0],p[2],-p[1])
    for p in me.polygons:
        c=R(p.center); n=R(p.normal)
        for li in p.loop_indices:
            a.data[li].color=fn(c,R(me.vertices[me.loops[li].vertex_index].co),n)
def stage():
    sc=bpy.context.scene
    if bpy.data.objects.get('sun'): return
    for o in list(sc.objects): bpy.data.objects.remove(o,do_unlink=True)
    sc.render.engine='CYCLES'; sc.cycles.samples=24; sc.cycles.use_denoising=True
    try:
        pr=bpy.context.preferences.addons['cycles'].preferences; pr.compute_device_type='METAL'; pr.get_devices()
        for d in pr.devices: d.use=True
        sc.cycles.device='GPU'
    except Exception as e: print('gpu',e)
    w=sc.world or bpy.data.worlds.new('w'); sc.world=w; w.use_nodes=True; nt=w.node_tree; bg=nt.nodes['Background']
    tc=nt.nodes.new('ShaderNodeTexCoord'); sep=nt.nodes.new('ShaderNodeSeparateXYZ'); rp=nt.nodes.new('ShaderNodeValToRGB')
    nt.links.new(tc.outputs['Generated'],sep.inputs[0]); nt.links.new(sep.outputs['Z'],rp.inputs[0]); nt.links.new(rp.outputs[0],bg.inputs[0])
    e=rp.color_ramp.elements; e[0].position=0; e[0].color=lin('#5d7476'); e[1].position=1; e[1].color=lin('#6f9fd0')
    x=e.new(.02); x.color=lin('#4c5c4a'); x=e.new(.12); x.color=lin('#e6edf2')
    bg.inputs[1].default_value=.9
    s=bpy.data.objects.new('sun',bpy.data.lights.new('sun','SUN')); s.data.energy=3.5; s.data.angle=.02; s.rotation_euler=(.7,.25,.5); sc.collection.objects.link(s)
    sc.view_settings.view_transform='AgX'
def look(name,eye,target,lens=50,size=(1200,760),ortho=None):
    if LOOK is None: return
    sc=bpy.context.scene; c=bpy.data.cameras.new('c'); o=bpy.data.objects.new('c',c); sc.collection.objects.link(o)
    o.location=B(eye); d=Vector(B(target))-o.location
    o.rotation_euler=(0,0,math.pi/2) if abs(d.normalized().z)>.999 else d.to_track_quat('-Z','Y').to_euler()
    c.lens=lens; c.clip_start=.02
    if ortho: c.type='ORTHO'; c.ortho_scale=ortho
    sc.camera=o; sc.render.resolution_x,sc.render.resolution_y=size; sc.render.image_settings.file_format='JPEG'
    sc.render.filepath=f'{LOOK}/{name}.jpg'; bpy.ops.render.render(write_still=True); bpy.data.objects.remove(o,do_unlink=True)
def tris():
    n=0
    for o in bpy.context.scene.objects:
        if o.type=='MESH': o.data.calc_loop_triangles(); n+=len(o.data.loop_triangles)
    return n
PRE=None
