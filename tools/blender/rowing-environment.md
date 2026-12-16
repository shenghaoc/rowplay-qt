# The modelling steps of `rowing-environment.blend`

The file is the source of the ground along the rowing course, the hills and
the plants (ADR 0016). `export_environment.py` exports it and models nothing.
The scripts in `rowing_environment_steps/` make the ground and the planting
again. The plant meshes are in the file, and the scripts keep them.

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

## The planting

`planting.py` has four tables. Each entry has a place that a person chose:

| Table | Contents |
| --- | --- |
| `BELTS` | The woods, groves, avenues and fields of each bank, by course distance. The gaps show the hills, and the change of the belts shows the speed |
| `VENUE` | The poplars and the lawn trees of the buildings |
| `SHORE` | The trees at the water behind the start and after the finish, where no race is |
| `BEDS` | The beds of reed at the water. They stop at each board |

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
