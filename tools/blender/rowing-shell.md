# The modelling steps of `rowing-shell.blend`

The file is the source of the single scull and its two oars (ADR 0016).
`rowing_shell.py` exports the collection `rowplay-rowing-shell` and models
nothing. An agent made the file in a Blender 5.3 session and looked at
renders after each step. The scripts in `rowing_shell_steps/` are the record
of that session. They place each station, section and path with its own
numbers. The references were photographs of racing singles, which are not in
the repository.

```text
blender -b --factory-startup --python-exit-code 1 \
    --python tools/blender/rowing_shell_steps/model.py -- --look DIR
cargo xtask blender shell
```

The first command makes the `.blend` file again and writes the renders to
DIR. `--until 04` stops after step 4. The second command exports the GLB and
renews `MANIFEST.json`. Run `cargo xtask hero-fit` after each change.

## The frame

The frame is that of the rig: metres, x to starboard, y up from the
waterline, z to the stern. Blender shows it as `(x, -z, y)`. The athlete
faces the stern. Thus the hand at +x is the **left** hand of the sculler, and
a joint with "Right" in its name in the code is at +x.

## The dimensions

| Part | Value | Source |
| --- | --- | --- |
| Hull | 7.8 m long, 0.346 m at the sheer, 0.2755 m at the waterline, an elliptic bottom, 0.159 m deep at the cockpit | Falcon 7.8 m moulds (`docs/hero-fit.md`); the semicircular section of a racing shell ([Wikipedia](https://en.wikipedia.org/wiki/Racing_shell)). Falcon is 0.2225 m deep (#259) |
| Span, pin to pin | 1.60 m | British Rowing: 159–160 cm |
| Gate height | 0.168 m as the mean of the two | British Rowing's rigging table, men's single: 16–18 cm |
| Gate difference | 10 mm, starboard higher | [Concept2](https://www.concept2.com/support/oars/rigging): the left oarlock of the sculler is 1 cm higher. Club rigging policies: the bow-side gate 0.5–1.5 cm higher |
| Seat | The sitting surface 0.15 m above the heels and 0.09 m above the water | British Rowing, "Rigging for success": 15–20 cm from the seat to the heels |
| Swivel | The sill 0.258 m above the water | The rigging guides (Croker, via rowperfect.co.uk): 22–26 cm |
| Pin, fore and aft | 0.267 m to the stern of the origin | Fitted to the finish angle: with the published blade entry the finish is at Holt's mean, 43.5° (`docs/hero-fit.md`) |
| Pin diameter | 13 mm | [Concept2](https://www.concept2.com/product/436) |
| Oar | 2.89 m long, 0.88 m inboard | British Rowing: 288–290 cm, 88–90 cm |
| Blade | 0.46 m long, 0.215 m at the widest, 0.165 m at the tip | [Concept2 Smoothie2](https://www.concept2.com.au/oars/sculls/blades) |
| Blade area, projected | 753 cm² | Measured on the mesh, with its neck. Concept2 publishes no area |
| Tracks | 0.165 m apart, 0.74 m long | Carl Douglas (`docs/hero-fit.md`). The length follows the travel of the seat |
| Footboard | 42° from the horizontal, shoes 13 cm apart | World Rowing (`docs/hero-fit.md`) |

## The steps

1. **Hull** (`01_hull.py`). Set the stations of `hull_lines.py`. Each section
   is a superellipse below the waterline and flares to the sheer. The ends
   have their own plan form. Find the waterline where the displaced volume
   carries 102.8 kg.
2. **Decks and fin** (`02_deck.py`). Put a crowned deck on each end. Paint
   the navy ends, the sky pinstripe and the deck spear as vertex colours.
   Add the fin below the stern.
3. **Cockpit** (`03_cockpit.py`). Make the tub, the seat deck, the saxboards
   with their coaming, and the two tracks.
4. **Rigger** (`04_rig.py`). Sweep one aluminium wing over the saxboards and
   aft to the pins. Add the boss, the C-bracket that holds the top of the
   pin, the pin and the height washers. Starboard has more washers below its
   swivel and port has more above it, which sets the two gate heights.
5. **Oar** (`05_oar.py`). Make the swivel with its gate and screw, the foam
   handle, the tapered carbon shaft, the D-shaped sleeve with its collar, and
   the hatchet blade.
6. **Seat and stretcher** (`06_seat.py`). Make the seat with its two sit-bone
   holes, its undercarriage and four wheels. Make the footboard, the heel
   cups, the rack and the keel strut. Add the hatch ports, the bow ball and
   the bow-number clip.
7. **Groups** (`07_save.py`). Put the parts into the groups of the pack and
   write the hull law (`replayHullSections`) on the hull.

## What is not good

- The shoes are the feet of the athlete mesh. The stretcher has no shoe of
  its own, and the edge of the sole is rough where it meets the footboard.
  A shoe of the shell is rigid, but the heels lift 58 mm off the floor at
  the catch while the soles stay on the footboard (`cargo xtask hero-fit`).
  A shoe that bends with the foot needs a skinned mesh, thus it belongs to
  the athlete (#259).
- The carbon is a plain dark material. It has no weave. The bicycle has no
  carbon set either. A tow of 3K carbon is about 2 mm wide, less than a
  pixel at the chase camera.
- The hull is 0.159 m deep at the cockpit, not the 0.2225 m of Falcon
  (#259). The bottom is an ellipse, as the semicircular section of a
  racing shell, and floats at a draft of 0.084 m with the athlete. The
  full depth would put the sheer 0.04 m above the seat, and the hips and
  the thighs of the athlete into the gunwales.
- The hull has no seams, no maker plate and no wear.
