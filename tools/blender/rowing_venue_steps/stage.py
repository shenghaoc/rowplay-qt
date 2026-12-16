# SPDX-License-Identifier: GPL-3.0-or-later
"""The stage of the modelling session: the collections, the material classes,
and the terrain, the water and the light of the look renders."""
import math
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree
import kit
import rowing_course

LOOK = None
TERRAIN = None
MAPS = {"deck": ("weathered_planks", 1.3, (0.0823, 0.0580, 0.0445)),
        "cladding": ("japanese_cedar_planks", 1.13, (0.4228, 0.1244, 0.0040)),
        "concrete": ("concrete_wall_008", 2.71, (0.2665, 0.2370, 0.1619)),
        "roof": ("box_profile_metal_sheet", 2.0, (0.1450, 0.0192, 0.0088))}
PLAIN = {"paint": (0.5, 0), "metal": (0.4, 0.8), "window": (0.08, 0), "float": (0.7, 0), "ground": (0.95, 0)}


def material(root, cls):
    """The look of a class: the vertex colour, times the luminance of its CC0 map."""
    m = bpy.data.materials.new(cls); m.use_nodes = True
    if LOOK is None: return
    t = m.node_tree; b = t.nodes["Principled BSDF"]; link = t.links.new
    c = t.nodes.new("ShaderNodeVertexColor"); c.layer_name = "Col"; out = c.outputs[0]
    if cls in MAPS:
        name, tile, mean = MAPS[cls]
        uv = t.nodes.new("ShaderNodeUVMap"); s = t.nodes.new("ShaderNodeVectorMath"); s.operation = "SCALE"
        s.inputs["Scale"].default_value = 1 / tile; link(uv.outputs[0], s.inputs[0])
        def image(kind, space):
            n = t.nodes.new("ShaderNodeTexImage"); n.image = bpy.data.images.load(str(root / f".cache/cc0/{name}_{kind}_1k.jpg"))
            n.image.colorspace_settings.name = space; link(s.outputs[0], n.inputs[0]); return n.outputs[0]
        bw = t.nodes.new("ShaderNodeRGBToBW"); link(image("diff", "sRGB"), bw.inputs[0])
        k = t.nodes.new("ShaderNodeMath"); k.operation = "DIVIDE"; link(bw.outputs[0], k.inputs[0])
        k.inputs[1].default_value = 0.2126 * mean[0] + 0.7152 * mean[1] + 0.0722 * mean[2]
        x = t.nodes.new("ShaderNodeVectorMath"); x.operation = "SCALE"; link(out, x.inputs[0]); link(k.outputs[0], x.inputs["Scale"])
        out = x.outputs[0]
        sep = t.nodes.new("ShaderNodeSeparateColor"); link(image("arm", "Non-Color"), sep.inputs[0]); link(sep.outputs[1], b.inputs["Roughness"])
        nm = t.nodes.new("ShaderNodeNormalMap"); link(image("nor_gl", "Non-Color"), nm.inputs["Color"]); link(nm.outputs[0], b.inputs["Normal"])
        b.inputs["Metallic"].default_value = 0.3 if cls == "roof" else 0
    else:
        b.inputs["Roughness"].default_value, b.inputs["Metallic"].default_value = PLAIN[cls]
        if cls == "window": b.inputs["Base Color"].default_value = (0.02, 0.026, 0.03, 1); return
    link(out, b.inputs["Base Color"])


def course_line():
    """The centreline of the course, from the start to the finish, with the
    course distance of each point. It is data and has no faces."""
    points = rowing_course.polyline(); name = kit.PREFIX + "centreline"
    me = bpy.data.meshes.new(name)
    me.from_pydata([p for _, p in points], [(i, i + 1) for i in range(len(points) - 1)], [])
    me.attributes.new("course", "FLOAT", "POINT").data.foreach_set("value", [d for d, _ in points])
    bpy.data.collections["course-line"].objects.link(bpy.data.objects.new(name, me))


def course_buoys():
    """The buoys of the lanes, one vertex for each. `red` marks the second colour."""
    rows = rowing_course.buoys(); name = kit.PREFIX + "buoys"
    me = bpy.data.meshes.new(name); me.from_pydata([(x, -z, y) for x, y, z in (row["position"] for row in rows)], [], [])
    me.attributes.new("red", "INT", "POINT").data.foreach_set("value", [int(row["color"] == rowing_course.RED) for row in rows])
    bpy.data.collections["course-line"].objects.link(bpy.data.objects.new(name, me))


def prepare(root, look_dir):
    global LOOK
    LOOK = look_dir
    s = bpy.context.scene; s.unit_settings.system = "METRIC"
    top = bpy.data.collections.new("rowplay-dressing"); s.collection.children.link(top)
    for n in ("structures", "furniture-variants", *(f"furniture-{t}" for t in ("low", "medium", "high", "ultra"))):
        top.children.link(bpy.data.collections.new(n))
    top.children.link(bpy.data.collections.new("course-line"))
    course_line(); course_buoys()
    for cls in kit.CLASSES: material(root, cls)
    global TERRAIN
    with bpy.data.libraries.load(str(root / "assets/replay/authored/rowing-environment.blend")) as (_, d):
        d.objects = ["environment:row:terrain", "environment:row:far-bank"]
    s.collection.objects.link(d.objects[0]); bpy.context.view_layer.update()
    TERRAIN = BVHTree.FromObject(d.objects[0], bpy.context.evaluated_depsgraph_get()); s.collection.objects.unlink(d.objects[0])
    if LOOK is None: return
    LOOK.mkdir(parents=True, exist_ok=True)
    for o in d.objects:
        s.collection.objects.link(o)
        g = bpy.data.materials.new("look-ground"); g.use_nodes = True
        g.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.09, 0.13, 0.04, 1)
        g.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 1
        o.data.materials.clear(); o.data.materials.append(g)
    bpy.ops.mesh.primitive_plane_add(size=6000); w = bpy.context.object; w.name = "look-water"
    g = bpy.data.materials.new("look-water"); g.use_nodes = True; b = g.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (0.02, 0.045, 0.05, 1); b.inputs["Roughness"].default_value = 0.06
    n = g.node_tree.nodes.new("ShaderNodeTexNoise"); n.inputs["Scale"].default_value = 2500; bp = g.node_tree.nodes.new("ShaderNodeBump")
    bp.inputs["Strength"].default_value = 0.08; g.node_tree.links.new(n.outputs[0], bp.inputs["Height"]); g.node_tree.links.new(bp.outputs[0], b.inputs["Normal"])
    w.data.materials.append(g)
    world = bpy.data.worlds.new("look"); s.world = world; world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.62, 0.70, 0.78, 1); world.node_tree.nodes["Background"].inputs[1].default_value = 0.9
    sun = bpy.data.objects.new("look-sun", bpy.data.lights.new("look-sun", "SUN")); s.collection.objects.link(sun)
    sun.data.energy = 2.2; sun.data.angle = 0.08; sun.rotation_euler = (math.radians(50), 0, math.radians(-20))
    s.render.engine = "CYCLES"; s.cycles.samples = 24; s.cycles.use_denoising = True; s.view_settings.view_transform = "AgX"
    p = bpy.context.preferences.addons["cycles"].preferences
    try:
        p.compute_device_type = "METAL"; p.get_devices()
        for d in p.devices: d.use = True
        s.cycles.device = "GPU"
    except TypeError: pass


def look(name, eye, target, lens=35, size=(1300, 760)):
    """Renders from `eye` to `target`, in world metres (Blender axes)."""
    if LOOK is None: return
    s = bpy.context.scene; c = bpy.data.cameras.new("c"); o = bpy.data.objects.new("c", c); s.collection.objects.link(o)
    o.location = Vector(eye); o.rotation_euler = (Vector(target) - o.location).to_track_quat("-Z", "Y").to_euler()
    c.lens = lens; c.clip_start = 0.05; c.clip_end = 4000; s.camera = o
    s.render.resolution_x, s.render.resolution_y = size; s.render.image_settings.file_format = "JPEG"
    s.render.filepath = f"{LOOK}/{name}.jpg"; bpy.ops.render.render(write_still=True); bpy.data.objects.remove(o, do_unlink=True)


def ground(x, y):
    """The height of the land at a point, or None over the open water."""
    hit = TERRAIN.ray_cast(Vector((x, y, 500)), Vector((0, 0, -1)))[0]
    return None if hit is None else hit.z
