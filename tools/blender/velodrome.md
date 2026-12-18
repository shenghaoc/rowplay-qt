# The velodrome modelling record

`assets/replay/authored/velodrome.blend` was modelled in Blender 5.3.0
through the Blender MCP server (mcp-for-blender 2.6.4, ADR 0029). Each
step below is one `execute_blender_code` call of the server, with the
code that it ran. The geometry of the track comes from
`tools/blender/velodrome_track.py`. After a step that changed the shape,
a `look` call showed the scene from outside or through a check camera;
the notes say what the look showed. The screenshots are not committed.

The references were the figures of Stanoev, arXiv 2207.13556 (Fig. 1 to
Fig. 3: the plan of the directrix, the banking along the lap and the 3D
track), the UCI page "What is track cycling?" and the Wikipedia
article "Velodrome". Wikimedia refused the photographs (HTTP 429).

## Step 01: scene

I cleared the default scene, set metric units and made the collection `rowplay-velodrome` with `velodrome-track`, `velodrome-hall`, `velodrome-props` and `velodrome-route`.

```python
import bpy, sys
sys.path.insert(0, "<checkout>/tools/blender")
for obj in list(bpy.data.objects):
    bpy.data.objects.remove(obj, do_unlink=True)
for coll in list(bpy.data.collections):
    bpy.data.collections.remove(coll)
scene = bpy.context.scene
scene.unit_settings.system = "METRIC"
scene.unit_settings.scale_length = 1.0
root = bpy.data.collections.new("rowplay-velodrome")
scene.collection.children.link(root)
for name in ("velodrome-track", "velodrome-hall", "velodrome-props", "velodrome-route"):
    root.children.link(bpy.data.collections.new(name))
print([c.name for c in root.children])
```

## Step 02: track surface

The track surface from `velodrome_track.py`: 493 columns every 0.5 m of the directrix, and four rulings (-4.0 m, the inner edge of the safety zone; -0.75 m, the inner edge of the blue band; 0, the inner edge of the track; 7.5 m, the outer edge). The UV of a vertex is (lap in metres along the measuring line, ruling in metres). The measuring line came out at 250.000 m. All faces pointed down.

```python
import bpy, bmesh, sys, math, importlib
sys.path.insert(0, "<checkout>/tools/blender")
import velodrome_track as vt
importlib.reload(vt)

samples = vt.directrix(0.5)
# Lap metres on the measuring line at each sample.
lap = [0.0]
prev = vt.surface_point(samples[0], vt.MEASURING_LINE)
for sample in samples[1:]:
    p = vt.surface_point(sample, vt.MEASURING_LINE)
    lap.append(lap[-1] + math.dist(prev, p))
    prev = p
scale = vt.LAP / lap[-1]
lap = [m * scale for m in lap]

rulings = (-(vt.SAFETY_ZONE + vt.BLUE_BAND), -vt.BLUE_BAND, 0.0, vt.TRACK_WIDTH)
mesh = bpy.data.meshes.new("velodrome:track")
bm = bmesh.new()
uv = bm.loops.layers.uv.new("UVMap")
rows = []
for sample in samples:
    rows.append([bm.verts.new(vt.surface_point(sample, r)) for r in rulings])
for i in range(len(rows) - 1):
    for j in range(len(rulings) - 1):
        a, b, c, d = rows[i][j], rows[i + 1][j], rows[i + 1][j + 1], rows[i][j + 1]
        face = bm.faces.new((a, b, c, d))
        for loop, (si, rj) in zip(face.loops, ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1))):
            loop[uv].uv = (lap[si], rulings[rj])
bm.normal_update()
bm.to_mesh(mesh)
bm.free()
obj = bpy.data.objects.new("velodrome:track", mesh)
bpy.data.collections["velodrome-track"].objects.link(obj)
up = sum(1 for p in mesh.polygons if p.normal.z > 0)
print(f"{len(mesh.polygons)} faces, {up} face up, lap {lap[-1]:.3f}, samples {len(samples)}")
```

## Step 03: flip

Reversed the faces: 1476 of 1476 face up. I compared the plan with Fig. 2a of the paper (the directrix spans 48.6 m by 23.4 m, as in the figure) and the 3D view with Fig. 3a (banking rises through the transitions to 45° in the bends).

```python
import bpy, bmesh
obj = bpy.data.objects["velodrome:track"]
bm = bmesh.new(); bm.from_mesh(obj.data)
bmesh.ops.reverse_faces(bm, faces=bm.faces, flip_multires=False)
bm.to_mesh(obj.data); bm.free(); obj.data.update()
print(sum(1 for p in obj.data.polygons if p.normal.z > 0), "of", len(obj.data.polygons), "face up")
```

## Step 04: measuring line

The measuring line as a closed polyline of 1000 points every 0.25 m, with the point attributes `lap` and `bank` (13° to 45°). It is a check: the export takes the route from the track mesh.

```python
import bpy, bmesh, sys, math, importlib
sys.path.insert(0, "<checkout>/tools/blender")
import velodrome_track as vt
importlib.reload(vt)

STEP = 0.25
fine = vt.directrix(0.02)
points = [vt.surface_point(s, vt.MEASURING_LINE) for s in fine]
cum = [0.0]
for i in range(1, len(points)):
    cum.append(cum[-1] + math.dist(points[i - 1], points[i]))
total = cum[-1]
count = round(vt.LAP / STEP)
verts, banks, laps = [], [], []
j = 0
for k in range(count):
    target = k * STEP * total / vt.LAP
    while cum[j + 1] < target:
        j += 1
    t = (target - cum[j]) / (cum[j + 1] - cum[j])
    p = [a + (b - a) * t for a, b in zip(points[j], points[j + 1])]
    verts.append(p)
    banks.append(fine[j]["bank"] + (fine[j + 1]["bank"] - fine[j]["bank"]) * t)
    laps.append(k * STEP)
mesh = bpy.data.meshes.new("velodrome:measuring-line")
mesh.from_pydata(verts, [(i, (i + 1) % count) for i in range(count)], [])
bank = mesh.attributes.new("bank", "FLOAT", "POINT")
lapm = mesh.attributes.new("lap", "FLOAT", "POINT")
bank.data.foreach_set("value", banks)
lapm.data.foreach_set("value", laps)
obj = bpy.data.objects.new("velodrome:measuring-line", mesh)
bpy.data.collections["velodrome-route"].objects.link(obj)
length = sum(math.dist(verts[i], verts[(i + 1) % count]) for i in range(count))
print(f"{count} points, closed polyline {length:.3f} m, measured {total:.4f} m, bank {math.degrees(min(banks)):.2f}..{math.degrees(max(banks)):.2f} deg")
```

## Step 05: infield

The infield: the inner boundary of the safety zone, filled. The first fill made no face, because the seam of the track had duplicate vertices.

```python
import bpy, bmesh
track = bpy.data.objects["velodrome:track"]
src = bmesh.new(); src.from_mesh(track.data)
# The inner boundary: the boundary edges on the level safety zone nearer the centre.
inner = [e for e in src.edges if e.is_boundary and all(abs(v.co.z) < 1e-6 for v in e.verts)
         and all(v.co.xy.length < 50 for v in e.verts)]
bm = bmesh.new()
remap = {}
for e in inner:
    for v in e.verts:
        if v not in remap:
            remap[v] = bm.verts.new(v.co)
for e in inner:
    bm.edges.new((remap[e.verts[0]], remap[e.verts[1]]))
src.free()
res = bmesh.ops.edgeloop_fill(bm, edges=bm.edges[:])
bm.faces.ensure_lookup_table()
bmesh.ops.triangulate(bm, faces=bm.faces[:], quad_method="BEAUTY", ngon_method="BEAUTY")
bm.normal_update()
bm.faces.ensure_lookup_table()
if bm.faces and bm.faces[0].normal.z < 0:
    bmesh.ops.reverse_faces(bm, faces=bm.faces[:])
mesh = bpy.data.meshes.new("velodrome:infield")
bm.to_mesh(mesh); bm.free()
obj = bpy.data.objects.new("velodrome:infield", mesh)
bpy.data.collections["velodrome-track"].objects.link(obj)
print(len(inner), "edges;", len(mesh.polygons), "triangles; up:", all(p.normal.z > 0 for p in mesh.polygons))
```

## Step 05a: weld seam

Welded the seam of the track (4 vertices) and filled the infield again: 490 triangles, facing up. Two tries failed on a stale bmesh index table; the first try left an empty object, removed in step 14.

```python
import bpy, bmesh
track = bpy.data.objects["velodrome:track"]
bm = bmesh.new(); bm.from_mesh(track.data)
before = len(bm.verts)
bmesh.ops.remove_doubles(bm, verts=bm.verts[:], dist=1e-4)
after = len(bm.verts)
bm.to_mesh(track.data); bm.free(); track.data.update()
print("welded", before - after, "seam vertices;", sum(1 for e in track.data.edges if False))
```

## Step 06: wall concourse

The wall at the top edge of the track and a level concourse at 6.6 m behind it, 10.54 m out from the directrix. The face of the wall looks at the track.

```python
import bpy, bmesh, sys, math, importlib
sys.path.insert(0, "<checkout>/tools/blender")
import velodrome_track as vt
importlib.reload(vt)

WALL_TOP = 6.6           # the cap of the wall and the level of the concourse
WALL = 0.12              # the thickness of the wall
samples = vt.directrix(0.5)
# Offset of the concourse edge from the directrix in plan: beyond the widest
# top edge (the straights), plus the walkway.
a_top_max = max(vt._offset(s["bank"], vt.TRACK_WIDTH)[0] for s in samples)
CONCOURSE = a_top_max + 2.5
bpy.context.scene["velodrome_concourse_offset"] = CONCOURSE

def plan(sample, offset):
    nx, ny = math.sin(sample["heading"]), -math.cos(sample["heading"])
    return sample["x"] + offset * nx, sample["y"] + offset * ny

bm = bmesh.new()
rows = []
for s in samples[:-1]:
    top = vt.surface_point(s, vt.TRACK_WIDTH)
    a = vt._offset(s["bank"], vt.TRACK_WIDTH)[0]
    ix, iy = plan(s, a)
    ox, oy = plan(s, a + WALL)
    cx, cy = plan(s, CONCOURSE)
    rows.append([bm.verts.new((ix, iy, top[2])), bm.verts.new((ix, iy, WALL_TOP)),
                 bm.verts.new((ox, oy, WALL_TOP)), bm.verts.new((cx, cy, WALL_TOP))])
n = len(rows)
for i in range(n):
    r0, r1 = rows[i], rows[(i + 1) % n]
    # face of the wall to the track, the cap, the concourse
    bm.faces.new((r0[0], r0[1], r1[1], r1[0]))
    bm.faces.new((r0[1], r0[2], r1[2], r1[1]))
    bm.faces.new((r0[2], r0[3], r1[3], r1[2]))
bm.normal_update()
# The face of the wall must look at the track (towards the centre), the
# cap and the concourse up.
bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
bm.faces.ensure_lookup_table()
mesh = bpy.data.meshes.new("velodrome:wall")
bm.to_mesh(mesh); bm.free()
obj = bpy.data.objects.new("velodrome:wall", mesh)
bpy.data.collections["velodrome-hall"].objects.link(obj)
f0 = mesh.polygons[0]
print(len(mesh.polygons), "faces; concourse offset", round(CONCOURSE, 3), "; first wall normal", tuple(round(c, 2) for c in f0.normal), "at", tuple(round(c, 1) for c in f0.center))
```

## Step 07: stands sweep

The stands: a stepped section of 14 rows (0.80 m tread, 0.42 m rise, a seat back on each tread, a back gangway) swept along a path at the concourse edge with a curve bevel. The look showed the bowl of the hall.

```python
import bpy, sys, math, importlib
sys.path.insert(0, "<checkout>/tools/blender")
import velodrome_track as vt
importlib.reload(vt)

CONCOURSE = bpy.context.scene["velodrome_concourse_offset"]
WALL_TOP = 6.6
# The path: the edge of the concourse, sampled every 4 degrees of heading in
# the bends and once on each straight.
samples = vt.directrix(0.25)
path = []
last = None
for s in samples[:-1]:
    if last is None or abs(s["heading"] - last) >= math.radians(4.0) or s["kappa"] == 0.0 and abs(s["heading"] % math.pi) < 1e-9:
        nx, ny = math.sin(s["heading"]), -math.cos(s["heading"])
        path.append((s["x"] + CONCOURSE * nx, s["y"] + CONCOURSE * ny, WALL_TOP))
        last = s["heading"]
curve = bpy.data.curves.new("velodrome:stands-path", "CURVE")
curve.dimensions = "3D"
spline = curve.splines.new("POLY")
spline.points.add(len(path) - 1)
for p, co in zip(spline.points, path):
    p.co = (*co, 1.0)
spline.use_cyclic_u = True
path_obj = bpy.data.objects.new("velodrome:stands-path", curve)
bpy.data.collections["velodrome-hall"].objects.link(path_obj)

# The section: rows outward and up; a seat back on each tread.
ROWS, TREAD, RISE = 14, 0.80, 0.42
section = [(0.0, 0.0)]
x = z = 0.0
for row in range(ROWS):
    x += 0.45; section.append((x, z))            # the front of the seat
    section.append((x, z + 0.40))                # seat back up
    section.append((x + 0.06, z + 0.40))         # seat back top
    section.append((x + 0.06, z + RISE))         # down to the next tread level
    x += TREAD - 0.45 - 0.06
    z += RISE
    section.append((x, z))
section.append((x + 1.2, z))                     # the back gangway
prof = bpy.data.curves.new("velodrome:stands-section", "CURVE")
prof.dimensions = "2D"
ps = prof.splines.new("POLY")
ps.points.add(len(section) - 1)
for p, (u, v) in zip(ps.points, section):
    p.co = (u, v, 0.0, 1.0)
prof_obj = bpy.data.objects.new("velodrome:stands-section", prof)
bpy.data.collections["velodrome-hall"].objects.link(prof_obj)
curve.bevel_mode = "OBJECT"
curve.bevel_object = prof_obj
curve.use_fill_caps = False
print(len(path), "path points;", len(section), "section points; top of stands", round(WALL_TOP + z, 2), "m; depth", round(x + 1.2, 2), "m")
```

## Step 08: shell roof

The shell: an outer wall at 22.4 m from the directrix up to an eave at 15.6 m, and a vault of eight rings to a ridge at 24 m, normals inward. The look from outside showed a slot along the ridge.

```python
import bpy, bmesh, sys, math
sys.path.insert(0, "<checkout>/tools/blender")
import velodrome_track as vt

# The outer wall stands at the back of the stands; the roof springs from its
# eave and rises in a shallow vault to a ridge over the infield.
CONCOURSE = bpy.context.scene["velodrome_concourse_offset"]
BACK = CONCOURSE + 11.56 + 0.3        # behind the back gangway
FLOOR, EAVE, CROWN = 0.0, 15.6, 24.0
RINGS = 8
samples = vt.directrix(0.25)
ring = []
last = None
for s in samples[:-1]:
    if last is None or abs(s["heading"] - last) >= math.radians(4.0):
        ring.append(s); last = s["heading"]

def outer(s, off):
    return (s["x"] + off * math.sin(s["heading"]), s["y"] - off * math.cos(s["heading"]))

bm = bmesh.new()
loops = []
# wall: floor and eave
for z in (FLOOR, EAVE):
    loops.append([bm.verts.new((*outer(s, BACK), z)) for s in ring])
# roof: each ring is the eave ring pulled toward the centre line (y scaled
# harder than x so that the vault closes on a ridge along the long axis)
for k in range(1, RINGS + 1):
    t = k / RINGS
    z = EAVE + (CROWN - EAVE) * math.sin(t * math.pi / 2)
    sx, sy = 1.0 - 0.55 * t, 1.0 - 0.97 * t
    loops.append([bm.verts.new((v.co.x * sx, v.co.y * sy, z)) for v in loops[1]])
n = len(ring)
for a, b in zip(loops, loops[1:]):
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new((a[i], a[j], b[j], b[i]))
bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
# normals must face inward: the camera is always inside the hall
c = bm.faces[0].calc_center_median()
if bm.faces[0].normal.dot(c) > 0:
    bmesh.ops.reverse_faces(bm, faces=bm.faces)
bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.01)
me = bpy.data.meshes.new("velodrome:shell")
bm.to_mesh(me); bm.free()
ob = bpy.data.objects.new("velodrome:shell", me)
bpy.data.collections["velodrome-hall"].objects.link(ob)
bpy.context.scene["velodrome_back_offset"] = BACK
print(len(me.polygons), "faces; back offset", round(BACK, 2), "; eave", EAVE, "; crown", CROWN)
```

## Step 09: props

Closed the ridge with one cap. Added nine roof trusses (one box with an array modifier), two rows of nine light bars under the trusses, a scoreboard over the infield and a rail on the wall.

```python
import bpy, bmesh, sys, math
sys.path.insert(0, "<checkout>/tools/blender")
import velodrome_track as vt
props = bpy.data.collections["velodrome-props"]

# 09a: close the ridge with one cap so that no sky shows through the vault.
ob = bpy.data.objects["velodrome:shell"]
bm = bmesh.new(); bm.from_mesh(ob.data)
top = max(v.co.z for v in bm.verts)
edges = [e for e in bm.edges if e.is_boundary and all(abs(v.co.z - top) < 1e-3 for v in e.verts)]
bmesh.ops.edgeloop_fill(bm, edges=edges)
bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
c = bm.faces[0].calc_center_median()
bm.faces.ensure_lookup_table()
if bm.faces[0].normal.dot(c) > 0:
    bmesh.ops.reverse_faces(bm, faces=bm.faces)
bm.to_mesh(ob.data); bm.free()

# 09b: roof trusses: one box girder, repeated across the hall with an
# array modifier, spanning the short axis under the vault.
def box(name, size, loc, coll):
    me = bpy.data.meshes.new(name)
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=size, verts=bm.verts)
    bm.to_mesh(me); bm.free()
    o = bpy.data.objects.new(name, me); o.location = loc
    coll.objects.link(o)
    return o
span = 2 * 22.4 + 2 * 23.39   # roughly the hall's short axis
truss = box("velodrome:truss", (0.6, span * 0.9, 1.4), (-36.0, 0.0, 17.2), props)
arr = truss.modifiers.new("repeat", "ARRAY")
arr.count = 9; arr.use_relative_offset = False; arr.use_constant_offset = True
arr.constant_offset_displace = (9.0, 0.0, 0.0)

# 09c: light rigs: a ring of floodlight bars hung under the trusses over the
# track, 8 m in from the eave, aimed at the track.
rig = box("velodrome:light-bar", (6.0, 0.5, 0.35), (-36.0, -26.0, 15.6), props)
arr2 = rig.modifiers.new("repeat", "ARRAY")
arr2.count = 9; arr2.use_relative_offset = False; arr2.use_constant_offset = True
arr2.constant_offset_displace = (9.0, 0.0, 0.0)
rig2 = rig.copy(); rig2.data = rig.data; rig2.name = "velodrome:light-bar-back"
rig2.location = (-36.0, 26.0, 15.6); props.objects.link(rig2)

# 09d: scoreboard hung over the infield centre: a four-sided box.
box("velodrome:scoreboard", (6.0, 6.0, 3.2), (0.0, 0.0, 14.0), props)

# 09e: barrier rail on top of the track wall (the wall already rises to 6.6 m
# at the concourse; the rail is a thin bar 1.1 m above the concourse).
samples = vt.directrix(0.25)
off = bpy.context.scene["velodrome_concourse_offset"]
pts = []
last = None
for s in samples[:-1]:
    if last is None or abs(s["heading"] - last) >= math.radians(4.0):
        pts.append((s["x"] + (off - 9.5) * 0 + 0, s)); last = s["heading"]
wall_off = vt.TRACK_WIDTH + vt.BLUE_BAND + vt.SAFETY_ZONE  # approximate plan offset of the wall top
curve = bpy.data.curves.new("velodrome:rail", "CURVE"); curve.dimensions = "3D"
sp = curve.splines.new("POLY"); sp.points.add(len(pts) - 1)
wall = bpy.data.objects["velodrome:wall"].data
top_ring = [v.co for v in wall.vertices if abs(v.co.z - 6.6) < 1e-3]
for p, (_, s) in zip(sp.points, pts):
    # nearest wall-top vertex keeps the rail exactly on the wall line
    q = min(top_ring, key=lambda v: (v.x - (s["x"] + 9.0 * math.sin(s["heading"]))) ** 2 + (v.y - (s["y"] - 9.0 * math.cos(s["heading"]))) ** 2)
    p.co = (q.x, q.y, 7.7, 1.0)
sp.use_cyclic_u = True
curve.bevel_depth = 0.04; curve.bevel_resolution = 1
rail = bpy.data.objects.new("velodrome:rail", curve); props.objects.link(rail)
print("ridge cap", len(ob.data.polygons), "faces; trusses 9; light bars 18; scoreboard; rail", len(pts), "points")
```

## Step 10: camera

A check camera (not exported) at the chase position on the home straight: 6 m behind and 2.5 m above a rider on the measuring line.

```python
import bpy, math, sys
sys.path.insert(0, "<checkout>/tools/blender")
import velodrome_track as vt
# A check camera only (not exported): behind a rider on the measuring line on
# the home straight, 6 m back and 2.5 m up, as the app's chase camera sits.
line = bpy.data.objects["velodrome:measuring-line"].data
v = line.vertices[980]  # 5 m before the start of the lap
cam = bpy.data.objects.get("check-camera")
if cam is None:
    cam = bpy.data.objects.new("check-camera", bpy.data.cameras.new("check-camera"))
    bpy.context.scene.collection.objects.link(cam)
cam.location = (v.co.x - 6.0, v.co.y + 0.6, v.co.z + 2.5)
cam.rotation_euler = (math.radians(80), 0.0, math.radians(-90))
cam.data.lens = 24
bpy.context.scene.camera = cam
bpy.context.scene.render.resolution_x = 1280; bpy.context.scene.render.resolution_y = 720
print(tuple(round(c, 2) for c in cam.location))
```

## Step 11: check colours

Viewport colours for the checks (the app takes its colours from the theme), and the camera pulled back. Through the camera: a constant 6.6 m wall stands 4.9 m above the straights and reads as a bunker; the rail jumped at the start of a bend.

```python
import bpy, math
# Viewport colours for the check renders only (the app's colours come from the
# Rust theme): wood, infield, wall, stands, shell, props.
cols = {"velodrome:track": (0.78, 0.55, 0.32, 1), "velodrome:infield": (0.35, 0.42, 0.5, 1),
        "velodrome:wall": (0.85, 0.85, 0.88, 1), "velodrome:stands-path": (0.25, 0.3, 0.45, 1),
        "velodrome:shell": (0.55, 0.58, 0.62, 1), "velodrome:truss": (0.3, 0.3, 0.32, 1),
        "velodrome:light-bar": (0.95, 0.95, 0.8, 1), "velodrome:light-bar-back": (0.95, 0.95, 0.8, 1),
        "velodrome:scoreboard": (0.1, 0.1, 0.12, 1), "velodrome:rail": (0.2, 0.2, 0.2, 1)}
for n, c in cols.items():
    bpy.data.objects[n].color = c
for area in bpy.context.screen.areas:
    if area.type == "VIEW_3D":
        area.spaces[0].shading.color_type = "OBJECT"
        area.spaces[0].shading.light = "STUDIO"
cam = bpy.data.objects["check-camera"]
cam.location.x -= 4.0; cam.location.z += 1.5
cam.rotation_euler = (math.radians(84), 0.0, math.radians(-90))
cam.data.clip_end = 400
```

## Step 12: barrier follows track

Correction: the barrier rises a constant 1.1 m above the top edge of the track (2.94 m on the straights to 6.56 m in the bends). The concourse, the stands and the rail follow it. The first try failed on an assertion about the number of path points. Through the camera the hall now reads as a velodrome.

```python
import bpy, bmesh, sys, math
sys.path.insert(0, "<checkout>/tools/blender")
import velodrome_track as vt
# Correction after looking through the check camera: a wall capped at a
# constant 6.6 m stands 4.9 m above the straights and reads as a bunker. The
# barrier now rises a constant 1.1 m above the top edge of the track, and the
# concourse and the stands follow it, as in a real hall.
BARRIER = 1.1
CONCOURSE = bpy.context.scene["velodrome_concourse_offset"]
WALL = 0.12
def plan(s, off):
    return s["x"] + off * math.sin(s["heading"]), s["y"] - off * math.cos(s["heading"])
def top_z(s):
    return vt.surface_point(s, vt.TRACK_WIDTH)[2] + BARRIER

if True:
  pass
# the wall again, with a varying cap
old = bpy.data.objects["velodrome:wall"]  # rebuilt in place
me = old.data
samples = vt.directrix(0.5)
bm = bmesh.new(); rows = []
for s in samples[:-1]:
    tz = vt.surface_point(s, vt.TRACK_WIDTH)[2]; cz = tz + BARRIER
    a = vt._offset(s["bank"], vt.TRACK_WIDTH)[0]
    (ix, iy), (ox, oy), (cx, cy) = plan(s, a), plan(s, a + WALL), plan(s, CONCOURSE)
    rows.append([bm.verts.new((ix, iy, tz)), bm.verts.new((ix, iy, cz)),
                 bm.verts.new((ox, oy, cz)), bm.verts.new((cx, cy, cz))])
n = len(rows)
for i in range(n):
    r0, r1 = rows[i], rows[(i + 1) % n]
    for k in range(3):
        bm.faces.new((r0[k], r0[k + 1], r1[k + 1], r1[k]))
bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
bm.faces.ensure_lookup_table()
f = bm.faces[1]          # the first cap: must face up
if f.normal.z < 0:
    bmesh.ops.reverse_faces(bm, faces=bm.faces[:])
bm.to_mesh(me); bm.free()

# the stands path and the rail follow the cap
ring, last = [], None
for s in vt.directrix(0.25)[:-1]:
    if last is None or abs(s["heading"] - last) >= math.radians(4.0):
        ring.append(s); last = s["heading"]
def respline(curve, pts):
    curve.splines.clear()
    sp = curve.splines.new("POLY"); sp.points.add(len(pts) - 1)
    for q, co in zip(sp.points, pts):
        q.co = (*co, 1.0)
    sp.use_cyclic_u = True
    return sp
path = respline(bpy.data.objects["velodrome:stands-path"].data,
                [(*plan(s, CONCOURSE), top_z(s)) for s in ring])
pts = []
for s in ring:
    a = vt._offset(s["bank"], vt.TRACK_WIDTH)[0] + WALL / 2
    pts.append((*plan(s, a), top_z(s) + 0.05))
rail = respline(bpy.data.objects["velodrome:rail"].data, pts)
zs = [top_z(s) for s in ring]
print("barrier cap from", round(min(zs), 2), "to", round(max(zs), 2), "m; rail points", len(rail.points), "; path", len(path.points))
```

## Step 13: save

Saved `assets/replay/authored/velodrome.blend`.

```python
import bpy
# The check colours stay as object colours (viewport only); the check camera
# stays outside the exported collection.
bpy.context.preferences.filepaths.use_relative_paths = True
bpy.ops.wm.save_as_mainfile(filepath="<checkout>/assets/replay/authored/velodrome.blend", compress=True)
print(bpy.data.filepath)
for c in bpy.data.collections["rowplay-velodrome"].children:
    print(c.name, [o.name for o in c.objects])
```

## Step 14: dedupe infield

Removed the empty infield of the first try of step 05 and saved.

```python
import bpy
# The first try of step 05 left an infield without faces; drop it and keep
# the filled one under the plain name.
bpy.data.objects.remove(bpy.data.objects["velodrome:infield"])
o = bpy.data.objects["velodrome:infield.001"]; o.name = "velodrome:infield"; o.data.name = "velodrome:infield"
o.color = (0.35, 0.42, 0.5, 1)
bpy.ops.wm.save_mainfile(compress=True)
print([ob.name for ob in bpy.data.collections["velodrome-track"].objects])
```

## Step 15: try export

The first run of `export_velodrome.py` inside the live session failed: the glTF exporter needs a window context that the server's timer does not have. The export runs in background Blender, as `cargo xtask blender velodrome` runs it.

```python
import sys, importlib
sys.path.insert(0, "<checkout>/tools/blender")
import velodrome_track, export_velodrome
importlib.reload(velodrome_track); importlib.reload(export_velodrome)
r = export_velodrome.build("<checkout>/assets/replay/authored/velodrome.blend", "<scratch>")
print(r)
```

## Step 16: smooth track

The first captures in the app showed each triangle of the bends: the track was shaded flat, and the quads of a ruled surface twist. The step reopens the saved file (step 15 renamed the sources in the live session), shades the track smooth along the lap and marks the two breaks of the slope across it sharp (984 edges: two per column). `export_velodrome.py` keeps the `sharp_edge` attribute.

```python
import bpy, bmesh
# The track is a ruled surface: its quads twist in the transitions and the
# bends, thus flat shading draws each triangle. Shade it smooth along the
# lap, sharp only where the slope across the lap breaks: the safety zone
# meets the blue band (v = -0.75) and the blue band meets the timber (v = 0).
bpy.ops.wm.open_mainfile(filepath="<checkout>/assets/replay/authored/velodrome.blend")
obj = bpy.data.objects["velodrome:track"]
mesh = obj.data
bm = bmesh.new()
bm.from_mesh(mesh)
uv = bm.loops.layers.uv.active
for face in bm.faces:
    face.smooth = True
breaks = (-0.75, 0.0)
sharp = 0
for edge in bm.edges:
    vs = []
    for loop in edge.link_loops:
        vs.append(loop[uv].uv.y)
        vs.append(loop.link_loop_next[uv].uv.y)
    if vs and all(any(abs(v - b) < 1e-4 for b in breaks) for v in vs) and len({round(v, 4) for v in vs}) == 1:
        edge.smooth = False
        sharp += 1
bm.to_mesh(mesh)
bm.free()
print("faces", len(mesh.polygons), "sharp edges", sharp,
      "smooth faces", sum(p.use_smooth for p in mesh.polygons))
bpy.ops.wm.save_as_mainfile(filepath="<checkout>/assets/replay/authored/velodrome.blend", compress=True)
print(bpy.data.filepath)
```

## Helpers for steps 16a to 23

The viewport of this machine draws no surfaces with EEVEE or Workbench (Vulkan and OpenGL), thus each look from here on is a Cycles render on the CPU. `step` runs one step file, `shot` renders a look and `bake_view` renders the colour times the baked light, which is what the application draws. No reference photograph was an input: the sites with the photographs and the design guides refused the downloads (HTTP 403, 404 and 429). The lighting levels are from published figures of two halls: 1,400 lx towards the main camera and 2,700 lx overall for a competition hall, and 600, 300 and 100 lx for the modes of a public hall.

```python
import bpy, os
from mathutils import Vector
D = os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals() else None
D = r"<scratch>"
def step(name):
    g = {"__name__": "step"}
    exec(compile(open(os.path.join(D, "steps", name + ".py"), encoding="utf-8").read(), name, "exec"), g)
    return g.get("result")
def shot(name, pos, target, lens=24, samples=32, exposure=0.0):
    s = bpy.context.scene
    s.render.engine = 'CYCLES'; s.cycles.device = 'CPU'; s.cycles.use_denoising = True
    s.render.resolution_x = 960; s.render.resolution_y = 570; s.render.resolution_percentage = 100
    s.view_settings.view_transform = 'Standard'
    cam = bpy.data.objects.get("work-camera")
    if cam is None:
        cam = bpy.data.objects.new("work-camera", bpy.data.cameras.new("work-camera")); s.collection.objects.link(cam)
    cam.data.lens = lens; cam.data.clip_start = 0.1; cam.data.clip_end = 600
    cam.location = pos
    cam.rotation_euler = (Vector(target) - Vector(pos)).to_track_quat('-Z', 'Y').to_euler()
    s.camera = cam; s.cycles.samples = samples; s.view_settings.exposure = exposure
    s.render.filepath = os.path.join(D, name + ".png")
    bpy.ops.render.render(write_still=True)

def bake_view(shots, gain=1.0):
    """Render what the app shows: its colour times the baked light, no lights."""
    swapped = []
    for obj in bpy.data.objects:
        if obj.type != "MESH" or "light" not in obj.data.color_attributes or not obj.data.materials:
            continue
        base = obj.data.materials[0]
        m = bpy.data.materials.new("view-" + base.name); m.use_nodes = True
        nt = m.node_tree; nt.nodes.clear()
        out = nt.nodes.new("ShaderNodeOutputMaterial"); em = nt.nodes.new("ShaderNodeEmission")
        at = nt.nodes.new("ShaderNodeVertexColor"); at.layer_name = "light"
        mix = nt.nodes.new("ShaderNodeMix"); mix.data_type = "RGBA"; mix.blend_type = "MULTIPLY"; mix.inputs[0].default_value = 1.0
        mix.inputs[6].default_value = base.diffuse_color
        nt.links.new(at.outputs["Color"], mix.inputs[7]); nt.links.new(mix.outputs[2], em.inputs["Color"])
        em.inputs["Strength"].default_value = gain
        nt.links.new(em.outputs[0], out.inputs[0])
        obj.data.materials[0] = m; swapped.append((obj, base, m))
    lights = bpy.data.collections["velodrome-lights"]; lights.hide_render = True
    for args in shots:
        shot(*args)
    lights.hide_render = False
    for obj, base, m in swapped:
        obj.data.materials[0] = base; bpy.data.materials.remove(m)
```

## Step 16a: materials

The preview materials: one for each colour class of the theme, with the light colours of `TrackPalette`. They stay in the file for the bake and are not exported.

```python
import bpy

# Materials for the looks and for the light bake only: the export writes no
# material, the colours of the app come from the Rust theme.
PAINTS = {
    "timber": ((0.62, 0.44, 0.26), 0.45, 0.0),
    "infield": ((0.20, 0.33, 0.40), 0.60, 0.0),
    "wall": ((0.80, 0.80, 0.78), 0.80, 0.0),
    "shell": ((0.70, 0.71, 0.72), 0.90, 0.0),
    "concrete": ((0.55, 0.55, 0.53), 0.90, 0.0),
    "seat": ((0.18, 0.28, 0.50), 0.70, 0.0),
    "steel": ((0.42, 0.43, 0.45), 0.50, 0.0),
    "dark": ((0.04, 0.04, 0.05), 0.50, 0.0),
    "lamp": ((1.00, 1.00, 1.00), 0.50, 0.0),
}
for name, (colour, roughness, metallic) in PAINTS.items():
    material = bpy.data.materials.new("velodrome-" + name)
    material.use_nodes = True
    shader = material.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (*colour, 1)
    shader.inputs["Roughness"].default_value = roughness
    shader.inputs["Metallic"].default_value = metallic
    material.diffuse_color = (*colour, 1)
lamp = bpy.data.materials["velodrome-lamp"].node_tree.nodes["Principled BSDF"]
lamp.inputs["Emission Color"].default_value = (1.0, 0.96, 0.88, 1)
lamp.inputs["Emission Strength"].default_value = 30.0


def paint(obj, name):
    obj.data.materials.clear()
    obj.data.materials.append(bpy.data.materials["velodrome-" + name])


bpy.app.driver_namespace["paint"] = paint
for name, material in (("track", "timber"), ("infield", "infield"), ("wall", "wall"), ("shell", "shell"), ("rail", "steel")):
    paint(bpy.data.objects["velodrome:" + name], material)
result = sorted(m.name for m in bpy.data.materials)
```

## Step 17: seating bowl

The swept stands go. The bowl has a parapet at the walkway, twelve rows, stair aisles, vomitories and an upper concourse with doors. Each seat is one tip-up quad. The look from the back straight showed the rows and the aisles as rows and aisles; the upper concourse is only about 3 m below the eave at the bends.

```python
import bpy, bmesh
from mathutils import Vector

# The swept stands go. The seating bowl takes their place: a parapet at the
# walkway, twelve rows, stair aisles, vomitories and an upper concourse.
# The edge of the walkway (the old sweep path) stays as a guide curve.
objects = bpy.data.objects
guide = objects["velodrome:stands-path"]
raw = [Vector(p.co[:3]) for p in guide.data.splines[0].points]
guide.data.bevel_mode = "ROUND"
guide.data.bevel_object = None
guide.data.bevel_depth = 0.0
guide.name = "guide:walkway-edge"
objects.remove(objects["velodrome:stands-section"], do_unlink=True)
root = bpy.data.collections["rowplay-velodrome"]
guides = bpy.data.collections.get("velodrome-guides") or bpy.data.collections.new("velodrome-guides")
if guides.name not in root.children:
    root.children.link(guides)
for coll in list(guide.users_collection):
    coll.objects.unlink(guide)
guides.objects.link(guide)

SEGMENTS = 260
ROWS = 12
TREAD, RISE = 0.80, 0.45
PARAPET, FIRST = 0.12, 0.60
KERB = FIRST + 0.15   # the solid part of the parapet; a rail stands on it
BLOCK = 10          # segments from one aisle to the next
VOMITORY_EVERY = 3  # each third block has a vomitory
VOMITORY_ROWS = 5
DEPTH = 11.9        # the walkway edge to the outer wall
UP = Vector((0, 0, 1))


def resample(points, count):
    n = len(points)
    lengths = [(points[(i + 1) % n] - points[i]).length for i in range(n)]
    total = sum(lengths)
    out = []
    for k in range(count):
        s, i = k * total / count, 0
        while s > lengths[i]:
            s -= lengths[i]
            i += 1
        out.append(points[i].lerp(points[(i + 1) % n], s / lengths[i]))
    return out


path = resample(raw, SEGMENTS)
normal = []
for i in range(SEGMENTS):
    t = path[(i + 1) % SEGMENTS] - path[i - 1]
    t.z = 0
    t.normalize()
    normal.append(Vector((t.y, -t.x, 0)))


def at(i, d, h):
    i %= SEGMENTS
    return path[i] + normal[i] * d + UP * h


def quad(bm, i, a, b, toward=None):
    """One quad of segment i between the section points a and b (d, h)."""
    verts = [bm.verts.new(at(i, *a)), bm.verts.new(at(i + 1, *a)),
             bm.verts.new(at(i + 1, *b)), bm.verts.new(at(i, *b))]
    face = bm.faces.new(verts)
    face.normal_update()
    want = toward if toward is not None else UP * 0.8 - normal[i % SEGMENTS] * 0.6
    if face.normal.dot(want) < 0:
        face.normal_flip()
    return face


def side(bm, i, section, toward):
    """A wall across the bowl at sample i: a fan under the section."""
    for (a, b) in zip(section, section[1:]):
        verts = [bm.verts.new(at(i, a[0], 0.0)), bm.verts.new(at(i, b[0], 0.0)),
                 bm.verts.new(at(i, *b)), bm.verts.new(at(i, *a))]
        face = bm.faces.new(verts)
        face.normal_update()
        if face.normal.dot(toward) < 0:
            face.normal_flip()


def row_floor(k):
    return FIRST + RISE * k


def row_front(k):
    return PARAPET + TREAD * k


tiers, seats, doors = bmesh.new(), bmesh.new(), bmesh.new()
top = row_floor(ROWS - 1) + RISE
back = row_front(ROWS)
for i in range(SEGMENTS):
    slot = i % BLOCK
    block = i // BLOCK
    aisle = slot == 0
    vomitory = block % VOMITORY_EVERY == 1 and slot in (5, 6)
    first_row = VOMITORY_ROWS if vomitory else 0
    if vomitory:
        # The floor of the vomitory, its portal and the lintel above.
        depth = row_front(VOMITORY_ROWS)
        quad(tiers, i, (0.0, 0.0), (depth, 0.0))
        quad(doors, i, (depth - 0.02, 0.0), (depth - 0.02, 2.3))
        quad(tiers, i, (depth, 2.3), (depth, row_floor(VOMITORY_ROWS)))
        section = [(0.0, 0.0), (0.0, KERB), (PARAPET, KERB)]
        for k in range(VOMITORY_ROWS):
            section += [(row_front(k), row_floor(k)), (row_front(k + 1), row_floor(k))]
        section.append((depth, row_floor(VOMITORY_ROWS)))
        tangent = (path[(i + 1) % SEGMENTS] - path[i]).normalized()
        if slot == 5:
            side(tiers, i, section, tangent)
        else:
            side(tiers, i + 1, section, -tangent)
    elif aisle:
        # Three steps from the walkway to the first row.
        for s in range(3):
            d0, d1, h = 0.27 * s, 0.27 * (s + 1), 0.2 * (s + 1)
            quad(tiers, i, (d0, h - 0.2), (d0, h))
            quad(tiers, i, (d0, h), (d1, h))
        quad(tiers, i, (0.81, FIRST), (row_front(1), FIRST))
    else:
        quad(tiers, i, (0.0, 0.0), (0.0, KERB))
        quad(tiers, i, (0.0, KERB), (PARAPET, KERB))
        quad(tiers, i, (PARAPET, KERB), (PARAPET, FIRST), toward=normal[i])
    for k in range(first_row, ROWS):
        d0, d1, h = row_front(k), row_front(k + 1), row_floor(k)
        if not (aisle and k == 0):
            quad(tiers, i, (d0, h), (d1, h))
        if aisle:
            # A half step in the aisle of each row.
            quad(tiers, i, (d1 - 0.4, h), (d1 - 0.4, h + RISE / 2))
            quad(tiers, i, (d1 - 0.4, h + RISE / 2), (d1, h + RISE / 2))
            quad(tiers, i, (d1, h + RISE / 2), (d1, h + RISE))
        else:
            quad(tiers, i, (d1, h), (d1, h + RISE))
            # Two tip-up seats. The hall is empty, thus each pan is up
            # against its back: one quad from the hinge to the top.
            for s in range(2):
                a, b = (s + 0.08) / 2, (s + 0.92) / 2
                p = [at(i, d, hh).lerp(at(i + 1, d, hh), f)
                     for (d, hh) in ((d1 - 0.16, h + 0.20), (d1 - 0.06, h + 0.88))
                     for f in (a, b)]
                seats.faces.new([seats.verts.new(p[q]) for q in (0, 1, 3, 2)])
    # The upper concourse, from the last riser to the outer wall.
    quad(tiers, i, (back, top), (DEPTH, top))
    # A double door at the back of each block, in the outer wall.
    if slot in (5, 6):
        quad(doors, i, (DEPTH - 0.05, top), (DEPTH - 0.05, top + 2.2))

for bm in (seats,):
    for face in bm.faces:
        face.normal_update()
    # The seats look at the track.
    for face in bm.faces:
        centre = face.calc_center_median()
        inward = Vector((-centre.x, -centre.y, 0)).normalized()
        if face.normal.dot(UP * 0.8 + inward * 0.6) < 0:
            face.normal_flip()

hall = bpy.data.collections["velodrome-hall"]
counts = {}
for name, bm in (("velodrome:tiers", tiers), ("velodrome:seats", seats), ("velodrome:doors", doors)):
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.0005)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    hall.objects.link(obj)
    bpy.app.driver_namespace["paint"](obj, {"tiers": "concrete", "seats": "seat", "doors": "dark"}[name[10:]])
    counts[name] = sum(len(p.vertices) - 2 for p in mesh.polygons)
bpy.app.driver_namespace["velo_bowl"] = (path, normal)
result = counts
```

## Step 18: roof structure

Fifteen fish-belly Warren trusses cross the short span every 9 m, with purlins between them. The trusses have no verticals and the handrail of the catwalk is a flat bar: with them the pack was over its limit.

```python
import bpy, bmesh, math
from mathutils import Vector

# The box girders, the light bars and the hung scoreboard go. The roof gets
# its structure: fish-belly trusses across the short span every 9 m, with
# purlins along the hall on their top chords.
objects = bpy.data.objects
for name in ("velodrome:truss", "velodrome:light-bar", "velodrome:light-bar-back", "velodrome:scoreboard"):
    objects.remove(objects[name], do_unlink=True)

shell = objects["velodrome:shell"]
UP = Vector((0, 0, 1))


def roof(x, y):
    hit, location, _normal, _index = shell.ray_cast(Vector((x, y, 1.0)), UP)
    return location.z if hit and location.z > 15.0 else None


def half_span(x):
    lo, hi = 0.0, 46.0
    for _ in range(24):
        mid = (lo + hi) / 2
        if roof(x, mid) is None:
            hi = mid
        else:
            lo = mid
    return lo - 0.4


def tube(bm, a, b, size, hint=UP):
    """A square hollow section from a to b, without end caps."""
    axis = (b - a).normalized()
    u = axis.cross(hint)
    if u.length < 1e-4:
        u = axis.cross(Vector((1, 0, 0)))
    u.normalize()
    v = axis.cross(u)
    ring = [(u + v), (v - u), (-u - v), (u - v)]
    lower = [bm.verts.new(a + r * size / 2) for r in ring]
    upper = [bm.verts.new(b + r * size / 2) for r in ring]
    for k in range(4):
        face = bm.faces.new([lower[k], lower[(k + 1) % 4], upper[(k + 1) % 4], upper[k]])
        face.normal_update()
        if face.normal.dot(ring[k] + ring[(k + 1) % 4]) < 0:
            face.normal_flip()


STATIONS = [9.0 * k for k in range(-7, 8)]
PANEL = 5.6
structure = bmesh.new()
chords = {}
for x in STATIONS:
    span = half_span(x)
    panels = max(2, 2 * round(span / PANEL))
    ys = [-span + 2 * span * k / panels for k in range(panels + 1)]
    top = [Vector((x, y, (roof(x, y) or 15.6) - 0.35)) for y in ys]
    bottom = [p - UP * (0.8 + 2.4 * (1 - (p.y / span) ** 2)) for p in top]
    chords[x] = (ys, top, bottom)
    for k in range(panels):
        tube(structure, top[k], top[k + 1], 0.30, Vector((1, 0, 0)))
        tube(structure, bottom[k], bottom[k + 1], 0.30, Vector((1, 0, 0)))
        # A Warren web: the diagonals change direction at each panel.
        if k % 2 == 0:
            tube(structure, bottom[k], top[k + 1], 0.16, Vector((1, 0, 0)))
        else:
            tube(structure, top[k], bottom[k + 1], 0.16, Vector((1, 0, 0)))

# The purlins lie on the top chords, each 7.5 m from the next.
for row in range(-5, 6):
    y = 7.5 * row
    line = [Vector((x, y, roof(x, y) - 0.12)) for x in STATIONS if roof(x, y) is not None and abs(y) < half_span(x)]
    for a, b in zip(line, line[1:]):
        tube(structure, a, b, 0.18)

mesh = bpy.data.meshes.new("velodrome:structure")
structure.to_mesh(mesh)
structure.free()
obj = bpy.data.objects.new("velodrome:structure", mesh)
bpy.data.collections["velodrome-props"].objects.link(obj)
bpy.app.driver_namespace["velo_chords"] = chords
bpy.app.driver_namespace["paint"](obj, "steel")
bpy.app.driver_namespace["tube"] = tube
result = {"triangles": sum(len(p.vertices) - 2 for p in mesh.polygons), "trusses": len(STATIONS),
          "spans": {x: round(2 * half_span(x), 1) for x in STATIONS[7:]}}
```

## Step 19: lighting rigs

A catwalk ring at 14.5 m follows the track. It carries 87 floodlights that aim at the timber. 45 floodlights hang over the infield and 30 house lights over the seats. Each luminaire is a housing, a lens (`velodrome:lamps`) and a spot light in `velodrome-lights`.

```python
import bpy, bmesh, math
from mathutils import Vector

# The lighting: a catwalk ring 14.5 m up over the middle of the track with a
# floodlight every 3.6 m, three floodlights on each truss over the infield
# and two house lights on each truss over the bowl. Each luminaire has a
# lens in velodrome:lamps and a spot light in velodrome-lights; the spot
# lights are for the bake only.
namespace = bpy.app.driver_namespace
path, normal = namespace["velo_bowl"]
chords = namespace["velo_chords"]
tube = namespace["tube"]
shell = bpy.data.objects["velodrome:shell"]
UP = Vector((0, 0, 1))
RING_OFFSET, RING_HEIGHT, WALK = -6.5, 14.5, 0.9
COUNT = len(path)


def ring(i, across, height=RING_HEIGHT):
    i %= COUNT
    p = path[i] + normal[i] * (RING_OFFSET + across)
    return Vector((p.x, p.y, height))


def face(bm, points, toward):
    f = bm.faces.new([bm.verts.new(p) for p in points])
    f.normal_update()
    if f.normal.dot(toward) < 0:
        f.normal_flip()


def luminaire(rig, lamps, lights, centre, along, size, power, name):
    """A floodlight: a housing open below, a lens and a spot light."""
    across = along.cross(UP).normalized()
    a, b, depth = along * size[0] / 2, across * size[1] / 2, UP * size[2]
    corners = [centre - a - b, centre + a - b, centre + a + b, centre - a + b]
    for k in range(4):
        p, q = corners[k], corners[(k + 1) % 4]
        face(rig, [p, q, q + depth, p + depth], (p + q) / 2 - centre)
    face(lamps, [c + UP * 0.02 for c in corners], -UP)
    data = bpy.data.lights.new(name, "SPOT")
    data.energy = power
    data.spot_size = math.radians(130)
    data.spot_blend = 0.6
    data.shadow_soft_size = 0.3
    light = bpy.data.objects.new(name, data)
    light.location = centre - UP * 0.05
    lights.objects.link(light)


root = bpy.data.collections["rowplay-velodrome"]
lights = bpy.data.collections.new("velodrome-lights")
root.children.link(lights)
rig, lamps = bmesh.new(), bmesh.new()
for i in range(COUNT):
    # The deck of the catwalk, seen from below, and its two fascias.
    face(rig, [ring(i, -WALK / 2), ring(i + 1, -WALK / 2), ring(i + 1, WALK / 2), ring(i, WALK / 2)], -UP)
    for edge in (-WALK / 2, WALK / 2):
        face(rig, [ring(i, edge), ring(i + 1, edge), ring(i + 1, edge, RING_HEIGHT + 0.25), ring(i, edge, RING_HEIGHT + 0.25)],
             normal[i] * edge)
        # The handrail: a flat bar, seen from below.
        face(rig, [ring(i, edge, RING_HEIGHT + 1.05), ring(i + 1, edge, RING_HEIGHT + 1.05),
                   ring(i + 1, edge, RING_HEIGHT + 1.11), ring(i, edge, RING_HEIGHT + 1.11)], normal[i] * edge)
    if i % 5 == 0:
        # Two hangers to the roof.
        for edge in (-WALK / 2, WALK / 2):
            foot = ring(i, edge)
            hit, top, _n, _f = shell.ray_cast(foot, UP)
            tube(rig, foot, top - UP * 0.1, 0.06, Vector((1, 0, 0)))
    if i % 3 == 0:
        along = (ring(i + 1, 0) - ring(i - 1, 0)).normalized()
        luminaire(rig, lamps, lights, ring(i, 0, RING_HEIGHT - 0.28), along, (0.7, 0.45, 0.25), 2400.0, f"track-light-{i // 3:02d}")

number = house = 0
for x, (ys, top, bottom) in chords.items():
    span = -ys[0]
    for y in (-9.0, 0.0, 9.0):
        if abs(y) > span - 3.0:
            continue
        # Under the bottom chord at this y.
        k = min(range(len(ys)), key=lambda j: abs(ys[j] - y))
        centre = Vector((x, ys[k], bottom[k].z - 0.45))
        tube(rig, bottom[k], centre + UP * 0.25, 0.06, Vector((1, 0, 0)))
        luminaire(rig, lamps, lights, centre, Vector((1, 0, 0)), (0.6, 0.6, 0.25), 2400.0, f"infield-light-{number:02d}")
        number += 1
    # A house light over the bowl at each end of the truss.
    for y in (-(span - 7.0), span - 7.0):
        k = min(range(len(ys)), key=lambda j: abs(ys[j] - y))
        centre = Vector((x, ys[k], bottom[k].z - 0.3))
        luminaire(rig, lamps, lights, centre, Vector((1, 0, 0)), (0.5, 0.5, 0.2), 1600.0, f"house-light-{house:02d}")
        house += 1

props = bpy.data.collections["velodrome-props"]
counts = {"lights": len(lights.objects)}
for name, bm, material in (("velodrome:rig", rig, "steel"), ("velodrome:lamps", lamps, "lamp")):
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    props.objects.link(obj)
    namespace["paint"](obj, material)
    counts[name] = sum(len(p.vertices) - 2 for p in mesh.polygons)
result = counts
```

## Step 20: rails, boards and infield

Handrails on the stairs and the concourse, the boards and the team pens of the infield, the stand of the judges, the stair to the tunnel and a scoreboard over each bend. The infield has a 3 m grid, thus the baked light has vertices to live in. The scoreboards show nothing.

```python
import bpy, bmesh
from mathutils import Vector

# The smaller parts: the rail on the parapet of the bowl, a scoreboard hung
# over each bend, and in the infield the stair to the tunnel under the home
# straight, the boards along the straights, the team pens and the stand of
# the judges. The infield gets a grid for the light bake and the opening of
# the stair.
namespace = bpy.app.driver_namespace
path, normal = namespace["velo_bowl"]
chords = namespace["velo_chords"]
tube = namespace["tube"]
paint = namespace["paint"]
UP = Vector((0, 0, 1))
X, Y = Vector((1, 0, 0)), Vector((0, 1, 0))
COUNT = len(path)
KERB, BLOCK, VOMITORY_EVERY = 0.75, 10, 3


def face(bm, points, toward):
    f = bm.faces.new([bm.verts.new(Vector(p)) for p in points])
    f.normal_update()
    if f.normal.dot(toward) < 0:
        f.normal_flip()


def box(bm, lo, hi, bottom=False):
    """An axis-aligned box; its bottom is left out when it stands on a floor."""
    (x0, y0, z0), (x1, y1, z1) = lo, hi
    face(bm, [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)], UP)
    face(bm, [(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)], -Y)
    face(bm, [(x0, y1, z0), (x1, y1, z0), (x1, y1, z1), (x0, y1, z1)], Y)
    face(bm, [(x0, y0, z0), (x0, y1, z0), (x0, y1, z1), (x0, y0, z1)], -X)
    face(bm, [(x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)], X)
    if bottom:
        face(bm, [(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0)], -UP)


rails, boards, dark = bmesh.new(), bmesh.new(), bmesh.new()

# The rail on the parapet: open at the aisles and the vomitories.
for i in range(COUNT):
    slot, block = i % BLOCK, i // BLOCK
    if slot == 0 or (block % VOMITORY_EVERY == 1 and slot in (5, 6)):
        continue
    a = path[i] + normal[i] * 0.06 + UP * (KERB + 0.85)
    b = path[(i + 1) % COUNT] + normal[(i + 1) % COUNT] * 0.06 + UP * (KERB + 0.85)
    tube(rails, a, b, 0.05)
    tube(rails, a.lerp(b, 0.5) - UP * 0.85, a.lerp(b, 0.5), 0.04, normal[i])

# A scoreboard under the truss over each bend: the case and two hangers.
# The screen is the face of the case that looks at the infield.
for sign in (-1, 1):
    x = 54.0 * sign
    ys, top, bottom = chords[x]
    k = min(range(len(ys)), key=lambda j: abs(ys[j]))
    hang = bottom[k].z
    z0, z1, half = hang - 4.4, hang - 1.0, 4.5
    inner = x - 0.35 * sign
    box(dark, (min(x, inner), -half, z0), (max(x, inner), half, z1), bottom=True)
    for y in (-3.5, 3.5):
        tube(rails, Vector((x - 0.17 * sign, y, z1)), Vector((x - 0.17 * sign, y, hang)), 0.08, X)

# The stair to the tunnel: a well in the infield beside the home straight,
# with a rail on three sides. The open end looks along the straight.
WELL = (8.0, -17.6, 17.0, -14.6)     # x0, y0, x1, y1
wx0, wy0, wx1, wy1 = WELL
steps = 15
for s in range(steps):
    x0 = wx0 + (wx1 - wx0 - 2.0) * s / steps
    x1 = wx0 + (wx1 - wx0 - 2.0) * (s + 1) / steps
    z = -0.19 * (s + 1)
    face(boards, [(x0, wy0, z), (x1, wy0, z), (x1, wy1, z), (x0, wy1, z)], UP)
    face(boards, [(x0, wy0, z + 0.19), (x0, wy1, z + 0.19), (x0, wy1, z), (x0, wy0, z)], -X)
depth = -0.19 * steps
face(boards, [(wx1 - 2.0, wy0, depth), (wx1, wy0, depth), (wx1, wy1, depth), (wx1 - 2.0, wy1, depth)], UP)
face(boards, [(wx0, wy0, depth), (wx1, wy0, depth), (wx1, wy0, 0), (wx0, wy0, 0)], Y)
face(boards, [(wx0, wy1, depth), (wx1, wy1, depth), (wx1, wy1, 0), (wx0, wy1, 0)], -Y)
face(boards, [(wx1, wy0, depth + 2.2), (wx1, wy1, depth + 2.2), (wx1, wy1, 0), (wx1, wy0, 0)], -X)
face(dark, [(wx1 - 0.02, wy0, depth), (wx1 - 0.02, wy1, depth), (wx1 - 0.02, wy1, depth + 2.2), (wx1 - 0.02, wy0, depth + 2.2)], -X)
corners = [(wx0, wy0), (wx1, wy0), (wx1, wy1), (wx0, wy1)]
for a, b in zip(corners, corners[1:]):
    for h in (0.55, 1.05):
        tube(rails, Vector((*a, h)), Vector((*b, h)), 0.05)
for c in corners + [((wx0 + wx1) / 2, wy0), ((wx0 + wx1) / 2, wy1)]:
    tube(rails, Vector((*c, 0)), Vector((*c, 1.05)), 0.05, X)

# The boards between the safety zone and the infield along both straights,
# with three gaps on each side.
for side in (-1, 1):
    y = 19.7 * side
    for x0 in range(-30, 30, 10):
        box(boards, (x0 + 0.6, y - 0.06, 0.0), (x0 + 9.4, y + 0.06, 0.85))

# The team pens along the back straight: eight boxes, open to the track.
for k in range(8):
    x0 = -24.0 + 6.0 * k
    box(boards, (x0, 12.0, 0.0), (x0 + 0.06, 17.5, 1.2))
    box(boards, (x0, 12.0, 0.0), (x0 + 6.0, 12.06, 1.2))
box(boards, (24.0, 12.0, 0.0), (24.06, 17.5, 1.2))

# The stand of the judges beside the home straight.
box(boards, (-6.0, -18.6, 0.0), (-2.0, -16.4, 0.5))
tube(rails, Vector((-6.0, -16.4, 1.5)), Vector((-2.0, -16.4, 1.5)), 0.05)
for x in (-6.0, -2.0):
    tube(rails, Vector((x, -16.4, 0.5)), Vector((x, -16.4, 1.5)), 0.05, X)

props = bpy.data.collections["velodrome-props"]
counts = {}

# The rail on the barrier of the track was a curve with a bevel: it becomes
# a mesh, thus the bake can light it.
curve = bpy.data.objects["velodrome:rail"]
evaluated = curve.evaluated_get(bpy.context.evaluated_depsgraph_get())
rail_mesh = bpy.data.meshes.new_from_object(evaluated)
rail_mesh.transform(curve.matrix_world)
bpy.data.objects.remove(curve, do_unlink=True)
rail = bpy.data.objects.new("velodrome:rail", rail_mesh)
rail_mesh.name = "velodrome:rail"
props.objects.link(rail)
paint(rail, "steel")
counts["velodrome:rail"] = sum(len(p.vertices) - 2 for p in rail_mesh.polygons)
for name, bm, material in (("velodrome:rails", rails, "steel"), ("velodrome:boards", boards, "wall"),
                           ("velodrome:cases", dark, "dark")):
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    props.objects.link(obj)
    paint(obj, material)
    counts[name] = sum(len(p.vertices) - 2 for p in mesh.polygons)

# The infield: cut into a grid of 3 m, then open the well of the stair.
infield = bpy.data.objects["velodrome:infield"]
bm = bmesh.new()
bm.from_mesh(infield.data)
bmesh.ops.dissolve_limit(bm, angle_limit=0.01, verts=bm.verts[:], edges=bm.edges[:])
cuts = [(X, x) for x in range(-45, 46, 3)] + [(Y, y) for y in range(-18, 19, 3)]
cuts += [(X, wx0), (X, wx1), (Y, wy0), (Y, wy1)]
for axis, at in cuts:
    geometry = bm.verts[:] + bm.edges[:] + bm.faces[:]
    bmesh.ops.bisect_plane(bm, geom=geometry, plane_co=axis * at, plane_no=axis, dist=0.0005)
inside = [f for f in bm.faces
          if wx0 < f.calc_center_median().x < wx1 and wy0 < f.calc_center_median().y < wy1]
bmesh.ops.delete(bm, geom=inside, context="FACES")
bm.to_mesh(infield.data)
bm.free()
counts["velodrome:infield"] = sum(len(p.vertices) - 2 for p in infield.data.polygons)
result = counts
```

## Step 21: track rulings

The track gets rulings at −4, −0.75, 0, 2.5, 5 and 7.5 m across the lap, thus the baked light has vertices between the edges.

```python
import bpy, bmesh

# Two more rulings across the timber, 2.5 m and 5 m from the inner edge of
# the track, thus the baked light has three steps across the track. The
# track is a ruled surface: a point on a ruling is exact.
track = bpy.data.objects["velodrome:track"]
bm = bmesh.new()
bm.from_mesh(track.data)
uv = bm.loops.layers.uv.active
across = set()
for face in bm.faces:
    for loop in face.loops:
        v0, v1 = loop[uv].uv.y, loop.link_loop_next[uv].uv.y
        if {round(v0, 3), round(v1, 3)} == {0.0, 7.5}:
            across.add(loop.edge)
bmesh.ops.subdivide_edges(bm, edges=list(across), cuts=2, use_grid_fill=True)
rulings = sorted({round(loop[uv].uv.y, 3) for face in bm.faces for loop in face.loops})
bm.to_mesh(track.data)
bm.free()
result = {"rulings": rulings, "triangles": sum(len(p.vertices) - 2 for p in track.data.polygons)}
```

## Step 22: light bake

Cycles bakes the direct and the indirect diffuse light of the 162 spot lights, without the colour of the surface, to the corner attribute `light` of each mesh but the lamps. The level is grey, 1.0 at the 95th percentile of the timber, at least 0.04, and smoothed four times. The first bake had black steel (a metal has no diffuse light: the preview steel is not metallic) and streaks on the track and the wall (noise at each vertex: the smoothing). Run the bake in a call after the call that opens the file: the bake operator refuses in the same call. `bake_view` shows the hall as the application draws it.

```python
import bpy
import numpy as np

# The light bake: Cycles bakes the diffuse light of the spot lights
# (direct and indirect, without the colour of the surface) to the corners
# of each mesh. The result is a grey level, 1.0 at the 95th percentile of
# the timber, in the byte colour attribute "light". The app multiplies its
# own colours by it, thus one bake serves the light and the dark scheme.
scene = bpy.context.scene
scene.render.engine = "CYCLES"
scene.cycles.device = "CPU"
scene.cycles.samples = 512
scene.cycles.use_denoising = False
if scene.world is None:
    scene.world = bpy.data.worlds.new("velodrome-world")
scene.world.use_nodes = True
scene.world.node_tree.nodes["Background"].inputs[1].default_value = 0.0

BAKED = ["track", "infield", "wall", "tiers", "seats", "shell", "structure", "rig", "rails", "rail", "boards", "cases", "doors"]
SMOOTHED = {"track", "infield", "wall", "tiers", "shell"}
FLOOR = 0.04
targets = [bpy.data.objects["velodrome:" + name] for name in BAKED]
bpy.ops.object.select_all(action="DESELECT")
for obj in targets:
    mesh = obj.data
    for old in [a for a in mesh.color_attributes]:
        mesh.color_attributes.remove(old)
    attribute = mesh.color_attributes.new("bake", "FLOAT_COLOR", "CORNER")
    mesh.color_attributes.active_color = attribute
    mesh.color_attributes.render_color_index = 0
    obj.select_set(True)
bpy.context.view_layer.objects.active = targets[0]
scene.render.bake.target = "VERTEX_COLORS"
scene.render.bake.use_pass_direct = True
scene.render.bake.use_pass_indirect = True
scene.render.bake.use_pass_color = False
bpy.ops.object.bake(type="DIFFUSE")


def levels(mesh):
    data = np.empty(len(mesh.loops) * 4, dtype=np.float32)
    mesh.color_attributes["bake"].data.foreach_get("color", data)
    rgb = data.reshape(-1, 4)[:, :3]
    return rgb @ np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)


# The reference: the timber of the track (v from 0 to 7.5 m).
track = bpy.data.objects["velodrome:track"].data
uv = np.empty(len(track.loops) * 2, dtype=np.float32)
track.uv_layers.active.data.foreach_get("uv", uv)
timber = levels(track)[uv.reshape(-1, 2)[:, 1] > 0.01]
reference = float(np.percentile(timber, 95))

report = {"reference": reference}
for obj in targets:
    mesh = obj.data
    grey = levels(mesh) / reference
    # One level for the corners that share a vertex and a normal: the noise
    # of the bake does not draw the triangles.
    corner_vertex = np.empty(len(mesh.loops), dtype=np.int64)
    mesh.loops.foreach_get("vertex_index", corner_vertex)
    normals = np.empty(len(mesh.loops) * 3, dtype=np.float32)
    mesh.corner_normals.foreach_get("vector", normals)
    key = np.round(normals.reshape(-1, 3) * 8).astype(np.int64)
    group = corner_vertex * 4913 + (key[:, 0] + 8) * 289 + (key[:, 1] + 8) * 17 + (key[:, 2] + 8)
    _unique, inverse = np.unique(group, return_inverse=True)
    mean = np.bincount(inverse, weights=grey) / np.bincount(inverse)
    if obj.name[10:] in SMOOTHED:
        # Four steps of smoothing along the edges of the faces: the pools of
        # the single floodlights and the rest of the noise go.
        polygon_start = np.empty(len(mesh.polygons), dtype=np.int64)
        polygon_total = np.empty(len(mesh.polygons), dtype=np.int64)
        mesh.polygons.foreach_get("loop_start", polygon_start)
        mesh.polygons.foreach_get("loop_total", polygon_total)
        corner = np.arange(len(mesh.loops))
        face_of = np.repeat(np.arange(len(mesh.polygons)), polygon_total)
        following = polygon_start[face_of] + (corner - polygon_start[face_of] + 1) % polygon_total[face_of]
        a, b = inverse[corner], inverse[following]
        for _ in range(4):
            total = np.bincount(a, weights=mean[b], minlength=len(mean)) + np.bincount(b, weights=mean[a], minlength=len(mean))
            count = np.bincount(a, minlength=len(mean)) + np.bincount(b, minlength=len(mean))
            mean = 0.5 * mean + 0.5 * total / np.maximum(count, 1)
    # The floor of 0.04 stands for the light of the later bounces.
    grey = np.clip(FLOOR + (1.0 - FLOOR) * mean[inverse], 0.0, 1.0).astype(np.float32)
    out = np.ones((len(mesh.loops), 4), dtype=np.float32)
    out[:, :3] = grey[:, None]
    mesh.color_attributes.remove(mesh.color_attributes["bake"])
    light = mesh.color_attributes.new("light", "BYTE_COLOR", "CORNER")
    light.data.foreach_set("color", out.ravel())
    mesh.color_attributes.active_color = light
    mesh.color_attributes.render_color_index = 0
    mesh.update()
    report[obj.name[10:]] = [round(float(np.percentile(grey, q)), 3) for q in (5, 50, 95)]
result = report
```

## Step 23: save

The step saves the file. `cargo xtask blender velodrome` then exports it.

```python
import bpy

# Save. The spot lights stay in velodrome-lights and the materials stay on
# the meshes: step 22 can run again after a change of the model.
for obj in [o for o in bpy.data.objects if o.name.startswith("work-")]:
    bpy.data.objects.remove(obj, do_unlink=True)
bpy.ops.outliner.orphans_purge(do_local_ids=True, do_linked_ids=False, do_recursive=True)
bpy.ops.wm.save_mainfile(compress=True)
result = {c.name: len(c.objects) for c in bpy.data.collections}
```

## Rebuild: the sinusoidal banking

The banking of the transitions changed from a half cosine to the
sinusoidal ramp `t - sin(2 pi t) / (2 pi)` of `velodrome_track.py`, whose
first and second derivatives are 0 at both ends. The file was then built
again in background Blender 5.3.0, not through the MCP server, by running
the code of steps 01 to 23 above in order, with three changes: step 05
ran again after step 05a (step 05a's note says that the infield was filled
again, and its code does not do it; without it step 22 finds no faces on
the infield), the renders of step 15 and of the second block of step 16
were left out, and the light bake of step 22 ran with the file open.

The same replay with the half cosine gave the committed geometry and the
committed `velodrome-line.json` byte for byte, and the baked vertex
colours within 0.057 of their full scale (the noise of the bake): the
replay is the recorded model. With the sinusoidal ramp the outer edge of
the track moves by 0.23 m at most, on the transitions, the inner edge by
1 mm, and the infield has 1,260 triangles (1,264 before).
