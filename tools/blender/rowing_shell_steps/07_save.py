# SPDX-License-Identifier: GPL-3.0-or-later
"""Step 7: the groups of the pack and the hull law."""
from dimensions import *
GROUPS={'row:boat':['hull','deck','cockpit-tub','seat-deck','gunwales','foot-stretcher','heel-cups','slide-rails','stretcher-hardware','riggers','oarlocks','fin','fittings'],
 'row:seat':['seat-pad','seat-carriage','seat-rollers'],
 'row:oar-right':['swivel-right','grip-right'],'row:oar-left':['swivel-left','grip-left'],
 'row:blade-right':['shaft-right','sleeve-right','blade-right'],'row:blade-left':['shaft-left','sleeve-left','blade-left']}
# the clamp feet go into the saxboard moulding
g,f=bpy.data.objects['gunwales'],bpy.data.objects.get('wing-feet')
if f:
    bpy.ops.object.select_all(action='DESELECT'); g.select_set(True); f.select_set(True); bpy.context.view_layer.objects.active=g; bpy.ops.object.join()
col=bpy.data.collections.get('rowplay-rowing-shell') or bpy.data.collections.new('rowplay-rowing-shell')
if col.name not in bpy.context.scene.collection.children: bpy.context.scene.collection.children.link(col)
BO=Vector((1.7435,-.04,.043))
for grp,parts in GROUPS.items():
    e=bpy.data.objects.get(grp) or bpy.data.objects.new(grp,None); e.empty_display_size=.1
    for c in list(e.users_collection): c.objects.unlink(e)
    col.objects.link(e)
    for p in parts:
        o=bpy.data.objects[p]; o.hide_render=False
        for c in list(o.users_collection): c.objects.unlink(o)
        col.objects.link(o); o.parent=e; o.matrix_parent_inverse.identity(); o.matrix_basis.identity()
        o.name=f"{grp}:{p.replace('-right','').replace('-left','')}"; o.data.name=o.name
E=bpy.data.objects; roll=lambda a:Matrix.Rotation(a,4,'X')
E['row:seat'].matrix_world=Matrix.Translation(B((0,SEAT_ORIGIN_Y,CARR_Z+.04)))
E['row:oar-right'].matrix_world=Matrix.Translation(B(pin(1))); E['row:blade-right'].matrix_world=Matrix.Translation(B(pin(1)+BO))@roll(math.pi/2)
E['row:oar-left'].matrix_world=Matrix.Translation(B(pin(-1)))@Matrix.Rotation(math.pi,4,'Z')
E['row:blade-left'].matrix_world=Matrix.Translation(B(pin(-1)+Vector((-BO.x,BO.y,BO.z))))@Matrix.Rotation(math.pi,4,'Z')@roll(-math.pi/2)
E['row:boat:hull']['replayHullSections']=hull_sections()
me=sum(1 for o in col.objects if o.type=='MESH')
look('all-1',(3.6,2.0,-5.4),(0,.1,.2),50,(1600,800))
look('all-2',(-1.6,1.5,3.2),(0,.1,.1),35,(1600,900))
look('all-3',(0,9,0),(0,0,0),50,(1600,1200),ortho=8.2)
result={'tris':tris(),'meshes':me}
