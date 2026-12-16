# The modelling steps of `rowing-environment.blend`

The file is the source of the ground along the rowing course, the hills and
the plants (ADR 0016). `export_environment.py` exports it and models nothing.
The scripts in `rowing_environment_steps/` make the ground, the plants and
the planting again. An agent made each step in headless Blender 5.3, looked
at renders and at captures of the application, and corrected the step. The
references were photographs of white willows, common alders, silver birches,
Lombardy poplars and reed beds, which are not in the repository.

## The sequence

```text
B="blender -b --python-exit-code 1"
ENV=assets/replay/authored/rowing-environment.blend
STEPS=tools/blender/rowing_environment_steps
$B $ENV --python $STEPS/model.py -- --land --save
$B --factory-startup --python tools/blender/rowing_venue_steps/model.py
cargo xtask blender dressing
$B $ENV --python $STEPS/model.py -- --save
cargo xtask blender environment
cargo xtask blender impostors
```

The structures stand on the land, thus the land is first. The planting reads
the footprints of the structures from `rowing-dressing.glb`, thus it is after
the dressing. If no structure changed, do the last three commands only.

`rowing-foliage.png` is an input of the plants. To make it again, run
`cargo xtask assets fetch` and add `--image` to the fourth command.

## The ground

`land.py` makes two meshes: the `terrain`, from the bed of the water to 150 m
from the shore, and the `far-bank`, from there to 830 m. The ground is a band
of faces along the shore. Its rows are at fixed distances from the water, thus
the bank, the road and the lawn have clean edges along 2 km. The columns are
near each other only where the shore bends, at the cuts and at the buildings. The right
bank has its own rows (`ISLE`), which follow the two shores of the second
channel.

- The bank rises at 1:5 to 0.9 m. FM asks for 1:4 to 1:6 and no wall.
- A road of 3 m to 4 m is behind the bank on the two sides.
- The ground of the buildings is level (`at_venue`).
- The hills rise to approximately 80 m.
- An island of 72 m is between the course and the second channel of 64 m. Two
  cuts of 28 m join the waters.

The colour of the mesh selects the map (`RowingLandMaterial.qml`): the green
gets the grass, and each other colour gets the earth of the bank. The grass
map at 1/29 and at 1/83 of its scale gives the lawn its light and dark
patches. Without them, the lawn looked like a carpet.

## The plants

`foliage.py` makes the image. Each branch is made leaf by leaf from the CC0
leaf photographs of ambientCG and rendered alone. The colour of the leaves
continues below the clear texels, thus the mip levels have no dark edge.
`plants.py` makes the meshes.

| Plant | Height | Width | Form |
| --- | ---: | ---: | --- |
| White willow | 11 m | 11 m | A short trunk that divides low, a broad dome and curtains of hanging shoots |
| Common alder | 12 m | 7.5 m | One straight trunk and a dense crown with a round top |
| Silver birch | 14 m | 5.5 m | Pale bark, thin limbs and an open crown |
| Lombardy poplar | 18.5 m | 3.6 m | A narrow column |

A crown is groups of cards on the surface of balls. Each card faces away from
its ball, because Qt makes the back of a card dark. The normals of the cards
come from the crown, thus the light goes across the crown and not across each
card.

The reeds are 22 narrow cards in a stand. The cards stand at all angles and
are never in a row, thus the edge of a bed is a group of stems and not a
step. Each card has two sides with one normal that points up.

## The planting

`planting.py` has four tables. Each entry has a place that a person chose:

| Table | Contents |
| --- | --- |
| `BELTS` | The woods, groves, avenues and fields of each bank, by course distance. The gaps show the hills, and the change of the belts shows the speed |
| `VENUE` | The poplars and the lawn trees of the buildings |
| `SHORE` | The trees at the water behind the start and after the finish, where no race is |
| `BEDS` | The beds of reed at the water. They stop at each board. A bed has three rows, is wide in its middle and thin at its ends, and its edge has small bays. Tussocks stand between the beds |

FM asks for trees on the two sides along the full course, with approximately
60 m between them and the lanes. `TREE_LINE` is 55 m from the left water and
45 m from the right water, thus 60 m from the lanes. On the right, the first
rows stand on the island and the others stand behind the second channel.

A seeded generator puts the plants of a belt on the ground. Each plant has a
tier. The trees that hold the shape of a belt are in the Low tier.

## The far plants

A plant is its mesh near the camera and a card of eight triangles beyond its
reach. `REACH` in `export_environment.py` gives the reach of each tier, and
the scene uses the same numbers (`replay::environment::reach`). The mesh and
the card use one instance table, thus they have one place and one size.
`impostors.py` draws the cards from the meshes.
The foot of the reed card is cut at a different height in each column, because
a card meets the water on one straight line.

## The shadows of the plants

The plants cast no shadow at any tier, by decision:

- Low and Medium draw no shadow map (ADR 0016).
- High and Ultra draw one key-light map to `shadowMapFar`, 60 m from the
  camera (`ReplayScene.qml`). No tree stands nearer than 60 m to the lanes
  (`docs/assets.md`), thus from the chase camera the shadow of a tree falls
  outside the map.
- The cost would be the leaf cards a second time in the shadow pass, with
  their alpha test: up to 113,130 triangles at High and 146,770 at Ultra,
  the most drawn at one place (`docs/assets.md`). That doubles the vertex
  work of the vegetation for a shadow that the chase camera does not see.
- The occlusion in the vertex colours darkens the inside and the foot of
  each crown at all tiers.

## The edge of a crown

A card of the alder that would reach out of the ellipsoid of the crown, and
further out than its base, is shortened (`edge` of `Plant.clump`). Before,
35 vertices stood more than 1.25 times the radius out, the furthest 1.47
times; they read as single leaves on stalks at the edge of the crown. Now
the furthest is 1.21 times, with the same 924 triangles.

## What is not good

- A hill has no woods of its own, and its trees are few and far between.
- The birch is the weakest tree: its crown is a stack of tufts from the side.
- The trees do not move in the wind. Only the reeds do.
- At the change from a mesh to a card, the crown changes its light a little.
- The lawn and the reeds are for 20 m and more, the distance of the live lane. A
  camera on the bank would show the cards.
