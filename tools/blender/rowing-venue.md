# The modelling steps of `rowing-dressing.blend`

The file is the source of the buildings, the landing, the start, the bridge,
the boards and the furniture of the rowing course (ADR 0016). `export_dressing.py`
exports the collection `rowplay-dressing` and models nothing. An agent made
the file in headless Blender 5.3. It looked at renders after each step and
corrected the step. The scripts in `rowing_venue_steps/` are the record of
that session. They put each wall, opening, beam and board with its own
numbers. The references were photographs of rowing venues, which are not in
the repository. No building is a copy of a real one.

```text
cargo xtask assets fetch
blender -b --factory-startup --python-exit-code 1 \
    --python tools/blender/rowing_venue_steps/model.py -- --look DIR
cargo xtask blender dressing
cargo xtask blender environment
```

The second command makes the `.blend` file again and writes the renders to
DIR. `--only 01,03` runs the given steps and writes no `.blend` file.

The land comes first and the plants come last, because the structures stand
on the land and the plants stand around the structures.
[rowing-environment.md](rowing-environment.md) gives the full sequence.

## The frame

The course is straight. `rowing_course.py` is the one definition of its line,
its lanes, its buoys and its water. `kit.bank(distance, out, side, z)` puts a
structure at a course distance, and `out` metres from the water on the
`"left"` or the `"right"` bank. The two banks are not at the same distance from
the centreline (`rowing_course.EDGE`). In the frame of a structure, x is to the right for
a person who looks from the water, y is away from the water and z is up. One
unit is 1 m.

In the axes of the scene, a boat moves to +x and its right is +z. The start
is at x -2,075 m and the finish is at x -75 m. The origin is 75 m after the
finish, in clear water, because the replay still rows its loop of 30 m there.

## The course line

`export_dressing.py` writes the line to `rowing-course-line.json`:

| Key | Contents |
| --- | --- |
| `course` | The length of the course on the boards: 2,000 m |
| `length` | The length of the polyline in the scene: 2,000 m |
| `closed` | `false`: the line has a start and an end |
| `lanes` | The offset of the two boats from the centreline in metres: live -18.75 (lane 2), ghost -31.25 (lane 1) |
| `laneWidth` | 12.5 m |
| `laneOffsets` | The offset of the middle of each of the six lanes, from lane 1: -31.25 to +31.25 |
| `boards` | The distances of the boards: each 250 m from 250 m to 1,750 m |
| `circuit` | The way of a boat that rows on after the finish. `returnOffset`: the offset of the return lane, +46.25 m, the middle of the traffic water. `turnAfter`: the course distance of the centre of the turn after the finish, 2,008 m. `turnBefore`: the course distance that the turn to the race lane reaches, 0 m |
| `points` | Nine points from the start to the finish: the course distance, and the position in metres (glTF axes) |

The centreline is the middle of the six lanes. It is not the middle of the
water. A positive offset is to the right of the direction of travel. The distance
between two points is the difference of their course distances.

A turn is a half circle between a race lane and the return lane. Its radius
is half of their separation: 32.5 m for lane 2 and 38.75 m for lane 1. R4
gives the 15 m of the traffic water "for the crews that go to the start",
and no rule gives the turns. The centre of the turn after the finish is at
2,008 m, because the two turning buoys are 25 m after the line and 20 m from
the centreline: a scull reaches 2.81 m from the hull and a turning buoy has
a radius of 0.55 m, thus lane 2 clears the left buoy only with a centre
before 2,012.9 m and lane 1 only with a centre after 2,002.7 m. The turn to
the race lane reaches the start line and no farther, because the fingers of
the start bridge are behind the line. The boats cross the lines of buoys of
lanes 3 to 6 there. The return lane has room for one boat: the hull is 3.25 m
from the finish flag and from the limit of the open water.

The export stops if a board, a mark, a finger of the start (its distance and
its lane), the aligner's hut, the finish tower or a buoy is not on its place of
the line, or if a mark does not have its own parts. The buoys are points in
world metres, and their object has no transform.
`the_rowing_course_follows_the_rules_of_the_sport` in `asset_hashes.rs`
examines the exported files again with its own numbers.

The replay does not read the file yet. It rows its loop (`course.rs`) in the
water after the finish.

## The dimensions

FM is the FISA Manual for rowing championships, V1.1, July 2010
([PDF](https://www.godeidrettsanlegg.no/sites/default/files/bilder/Veileder%20FISA%20Manual.pdf)).
R4 is Appendix R4 (2025) of the World Rowing rules, regatta courses
([PDF](https://d2cx26qpfwuhvu.cloudfront.net/worldrowing/wp-content/uploads/2025/01/14163958/Appendix-R4-2025-Regatta-Courses-Quadrennial-Congress-20250113.pdf)).

### The water and the lanes

The course is the standard course of R4: "at least 95 m wide", as 15 m, six
lanes of 12.5 m and 5 m. It is not a championship course. R4 recommends 150 m
for that, and then the boats are 69 m from each bank and look lost. The two boats have the two lanes
next to the near bank: the ghost is 11.25 m from the water's edge and the live boat is
23.75 m from it. The chase camera sees this bank, thus the bank and its line
of buoys give the scale.

| Part | Model | Source |
| --- | --- | --- |
| Course | 2,000 m, straight | R4 |
| Lanes | Six of 12.5 m, 75 m | R4: six or more, each 12.5 m to 15 m |
| Free water at the left bank | 5 m | R4: 5 m |
| Water for the crews that row to the start | 15 m, at the right bank. Buoys 2.5 m from lane 6 separate it from the lanes | R4: 15 m |
| Water, width | 95 m: the sum of the three rows above | R4: 95 m or more for the standard course |
| Warm-up and cool-down | A second channel, 64 m wide, parallel to the course, behind an island of 72 m | FM: 64 m, with an island between |
| Cuts between the course and the second channel | Two of 28 m: 80 m behind the start and 145 m after the finish | FM: 25 to 50 m at the bridge |
| Water after the finish | 200 m | R4: 200 m is ideal |
| Water behind the start | 130 m, for the start tower and the cut | FM: 22 m or more |
| Lane buoys | 15 cm, seven lines, each 5 m to 100 m and then each 10 m | R4, FM |
| Lane buoys, colour | Red in the first 100 m, in the last 250 m and at each 250 m. White in the other places | R4: a different colour there |
| Start line and finish line | No lane buoy | R4 |
| Bank | A slope of 1:5 to 0.9 m above the water, and no wall | FM: 1:4 to 1:6, no vertical wall |
| Trees along the lanes | 60 m from the lanes: 55 m from the left water and 45 m from the right water | FM: approximately 60 m |

### The start

| Part | Model | Source |
| --- | --- | --- |
| Start bridge | 21.5 m behind the line, 2.1 m wide | FM: 21 to 22 m. R4: 2 m or more |
| Fingers | One for each lane, 0.9 m wide, the front 0.45 m above the water | FM: 0.8 to 1 m, and 0.4 to 0.5 m |
| Finger, length | 16 m: 13.75 m in front of the bridge, and the rest under it | FM: 16 m or more |
| Traffic light | 3 m from the finger, the centre at 0.95 m | FM: 3 m, and 0.7 to 1.1 m |
| Start tower | 45 m behind the line, on a float of 6 m by 6 m, with a floor of 10.6 m² at 4 m | R4: 40 to 50 m, 3 to 6 m. FM: 9 to 12 m² |
| Aligner's hut | On the line, 20 m from the first lane, 10.9 m², on the bank | R4: 15 to 40 m. FM: approximately 9 m², 1 m or more above the water |

### The finish and the venue

| Part | Model | Source |
| --- | --- | --- |
| Finish tower | On the line, 30 m from the first lane, three levels | R4 |
| Finish tower, plan | 9.6 m by 5.6 m, 54 m² | FM: 50 to 60 m², the long side parallel to the course |
| Finish tower, cameras | A cabin on the roof | FM: the camera enclosure is on the roof |
| Photo-finish wire | 1.1 m in front of the tower | R4: 100 cm in front of the cameras |
| Finish mark | Half black and half yellow, yellow to the start | R4 |
| Finish flags | Right: on a buoy, 5.5 m outside the lanes. Left: on the bank, 6.2 m outside the lanes | R4: 5 m or more, and a flag can stand on the bank |
| Turning buoys | 20 m to 30 m after the finish | R4 |
| Distance board | 3 m by 1.5 m, on the two banks at each 250 m | R4: 2 m by 1 m or more |
| Timing huts | At each 500 m | R4 |
| Boathouse bay | 6.4 m by 21 m, four bays | FM: 6 m by 19 m or more, 6 m by 21 m recommended |
| Landing | Three pontoons of 4 m by 24 m along the bank, 0.8 m from it, 0.10 m above the water; their outer edge is 4.9 m from the bank, inside the 5 m of free water before lane 1 | FM: 4 m by 18 m or more, 10 cm or less. R4: 5 m of free water at the bank opposite the traffic lane. A pontoon at a right angle to the bank would go into lanes 1 and 2 |
| Umpires' jetty | After the finish, with a head of 12 m and a launch of 6.2 m | FM: 6 to 12 m |
| Stand | 54 m long, 17 m from the water, before the finish | FM: 15 to 20 m from the water, and no object hides the finish tower |
| Footbridge | To the island, over the cut after the finish | FM: after the finish, above 25 to 50 m of water. The cut is 28 m wide |

## The steps

| Step | What it makes |
| --- | --- |
| `01_boathouse.py` | Four gabled bays of concrete and cedar, a balcony on timber posts with braces, folding doors, one open bay with racked shells and an outside stair |
| `02_landing.py` | The concrete apron with its joints and its kerb, and three pontoons along the bank with guide piles, cleats and gangways |
| `03_tower.py` | The finish tower: a rendered base, two storeys of dark boards with ribbon windows and sun slats, a roof terrace, the camera cabin, the wire and the finish mark |
| `04_clubhouse.py` | A white clubhouse of lapped weatherboards with a veranda, a clock gable and a terrace on piers |
| `05_start.py` | The start bridge with six fingers, their numbers and their lights, the start tower on its float and the aligner's hut |
| `06_bridge.py` | The cambered truss bridge of two spans over the cut, with two stairs |
| `07_jetty.py` | The umpires' jetty with a ladder and a moored launch (a console with a windscreen, a bow rail, a rub rail, cleats and an outboard), and the boardwalk through the reeds with its shelter |
| `08_stand.py` | The stand: concrete steps with rows of seats, a back wall and a roof on raking columns |
| `09_furniture.py` | The furniture meshes at the origin, and their placements by tier. The boards, the marks and the buoys get their places from `rowing_course.py` |

`kit.py` has the operations: a wall with openings and reveals, a window, a
beam, a tube and a railing. `kit.place` joins the vertices and writes two
attributes:

- `Col`, on the face corners: the colour of the part, times the open share
  of the sky from rays in Blender. Near the ground it is darker from splash.
  At the waterline it has a band of algae and a wet band.
- `UVMap`, in metres, with v along the boards. A pane has the metres of its
  wall, thus the rooms of the window shader continue from pane to pane.

## The material classes

| Class | Material in the scene |
| --- | --- |
| `paint`, `metal`, `float` | A principled material with the vertex colour |
| `deck` | `weathered_planks` (CC0) |
| `cladding` | `japanese_cedar_planks` (CC0) |
| `concrete` | `concrete_wall_008` (CC0) |
| `roof` | `box_profile_metal_sheet` (CC0) |
| `window` | `RowingWindowMaterial.qml`: a room behind each pane, with no texture and no geometry |

The maps give the grain only. The vertex colour is the paint or the stain.
A post, a beam, a rail or a slat no wider than 0.3 m is solid timber: its
faces take the texture of one board of the map (`kit.BOARDS`), thus it
shows no joint between boards. The deck map has a tile of 1.3 m: boards of
145 mm and rows of nails 0.52 m apart, as deck boards of 140 mm on joists
at 406 mm to 610 mm (IRC 2021, Table R507.7).
