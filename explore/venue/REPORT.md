# Venue exploration: a rowing venue that looks crafted, not generic

Exploration, not a phase. Local branch `explore/venue`, cut from the head
of the surroundings stack's layer 4 (#252, `ab8e293`). Nothing here touches
the roadmap, specs, ADRs, `MANIFEST.json`, gates or committed assets: every
variant is a scratch copy of the two venue sources, exported by the
repository's own exporters, swapped into a build in memory and restored
(see [README.md](README.md) for the commands). Captures, renders and the
scratch packs stay git-ignored; this report describes them.

What counts is what Qt draws: Qt 6.12.1, Direct3D 11 on an Intel UHD 630,
the View3D at 1600×900, light scheme unless stated. Blender 5.3.0 (Cycles,
headless) made the style frames. Pixel statistics came first, judgement by
eye second.

## 1. Summary

- **What makes the venue look generic is missing parts and missing light,
  not missing texture.** From the chase camera the campus is 40–100 m
  away, 3–8 cm a pixel. The buildings are white boxes with flush dark
  rectangles, nothing sits on the ground at Low and Medium (no shadows
  there), the crowns are faceted blobs of one colour, and the lawn meets
  the water in a clean line.
- **What it takes**: model the parts at the camera's scale (10–50 cm:
  reveals, frames, piers, balconies, eaves, boards), give each part a
  colour in the point colours the exporter already writes, and bake light
  into those colours (ambient occlusion in the structures and the
  crowns). No texture, UVs, new material, exporter change or new Qt
  feature is needed.
- **Prototyped and shown** (sections 4–6): the five buildings rebuilt, the
  three pontoons detailed, the crowns shaded, the conifer rebuilt as a
  spruce, reed beds along the shore, the ambient-occlusion bakes, and wind
  sway as a `CustomMaterial`. Every variant came out of the repository's
  own exporters within every budget, and was captured natively in Qt
  6.12.1 (Direct3D 11) at Low, Medium and Ultra, light and dark, beside
  Cycles style frames.
- **What it costs**: +6,370 triangles over the structures (each under
  2,300; 15,186 of the 30,000 allowed) and five draw calls; +26,700
  environment triangles drawn at Ultra (116,390 of 150,000) and no draw
  call; +1.3 MB of pack (2.99 MB of the 20 MiB left). Frame time on this
  laptop's UHD 630: +0.6 ms at Low and +3.3 ms at Ultra (9–13 %), half each for the structures and the vegetation.
- **Recommended, in order** (section 11): the campus buildings, the
  structure bake, the reed beds, the crown shading and spruce, the
  pontoons. Wind sway not now: it costs +3.3 ms at High and +4.5 ms at Ultra, as much as everything else together, and the material is the cost, not its clock, and its reeds draw darker
  than the stock material for a reason not found. Not recommended:
  alpha-tested leaf cards (no alpha-to-coverage in Qt 6.12), trim sheets
  or baked textures (below a pixel at these distances, with under 3 MB of
  pack left), bevels and mesh LODs.
- **Not right yet**: the clubhouse's ground floor reads nearly black, the
  hide is too dark, and three palettes compete on the campus. The ground
  bake shows nothing measurable from the chase camera.

## 2. Where the venue reads as generic

Read from the base captures (all nine lap positions at Low, Medium and
Ultra, light and dark) and from Cycles review frames at each structure:

- **The campus is white boxes.** The boathouse is a white box with three
  dark slabs for bay doors; the clubhouse and the regatta office are white
  boxes with dark rectangles flush in the walls; nothing has a reveal, a
  sill, a frame, a roof overhang or a plinth. The surroundings report
  already called the flat white walls the campus's main weakness.
- **Nothing sits on the ground at Low and Medium.** Those tiers draw no
  shadows (`tier_settings`: shadows only at High and Ultra), and nothing
  else darkens the lawn under a building, a tree or a bench.
- **The tower's cabin and the wetland hide are generic boxes**; the hide is
  one brown box with a dark slot.
- **The pontoons and the start jetty are slabs**: one flat deck colour on a
  dark float, round piles of one grey.
- **The trees are faceted blobs of one colour per variant.** The conifer is
  a stack of cones (132 triangles); no crown is darker underneath or
  inside than on top.
- **The lawn meets the water in a clean line** along most of the course:
  66 reed clumps of 16 triangles at Ultra, 16 at Low.

The chase camera sees the venue from mid to far distance: its vertical
field of view is 40°, so a pixel at 900 px is 4.0 cm wide at 50 m. The
campus is 40–100 m away at every lap position that shows it (66–79 m at
lap 875, 44–57 m at the approved shot), the tower 35–68 m, the hide
12–75 m. What reads from there is silhouette, value structure (light walls
against dark openings and roofs, contact darkness at the base) and parts
at 10–50 cm scale (windows, bays, balconies, eaves, boards), not texture at
1–5 cm scale. Every choice below follows from that.

## 3. Method

- **Baseline.** Every capture, render and measurement here was taken
  against `ab8e293`, the head of #252 before the stack was rebased; this
  branch has since been rebased onto the rebased stack's layer 4
  (`surroundings/04-water-reflection`), which was not re-measured.
- **Variants.** `tools/upgrade.py` opens the committed
  `rowing-dressing.blend` and `rowing-environment.blend`, applies named
  steps and saves scratch copies under `scratch/<variant>/authored`;
  `tools/export_variant.py` runs the repository's exporters
  (`export_dressing`, `export_environment`, `impostors`) on them, so every
  contract and budget the exporters police held for every variant (the
  lane band, the waterline, slot use, triangle and instance budgets, the
  impostor budgets). Every step is deterministic (seeded randomness,
  fixed ray sets).
- **Qt.** `tools/vcap.py build` swaps a variant's GLBs, instance tables
  and impostor cards (and, for sway, QML and shaders) into the tree,
  builds `rowplay-app` in release with debug assertions, keeps the binary
  and restores the tree (checked clean after every build).
  `vcap.py run` drives the captures gate profile in a native window,
  grabs the View3D alone at the approved shot and every eighth of the lap,
  per tier, and times playback windows with the replay bench's own
  instrument.
- **Timing.** Five binaries (the committed pack, the structures alone, the
  final pack and two sway builds) in a balanced order over four rounds
  (A B C D E, E D C B A, A B C D E, E D C B A), each a fresh process, vsync
  off, tiers 0–3 at laps 875 (facing the campus) and 500 (the far side).
  Each tier is settled by a grab first, so its upload is not timed; each
  window is 120 warm-up frames then 300 frames. Per window: the median of
  the View3D's `renderStats.frameTime` ("render") and of the wall-clock
  frame delta ("wall"). Reported (`tools/timing.py`): per binary the mean
  of its four rounds; per pair the mean of the four per-round
  differences, in which a steady drift of the machine cancels, with their
  range.
- **Blender style frames.** `tools/review.py` renders the chase camera and
  a review camera at each structure in Cycles (GPU, 32 samples) with the
  venue's own sun and sky, the plant tables placed as Qt places them, and
  the point colours as the base colour.

## 4. What was built

### 4.1 Buildings (`tools/remodel.py`)

Each building keeps its plan frame (centre, yaw, the side facing the
water), its footprint and its material classes, and its mesh is rebuilt
in place, so the dressing exporter's contract holds unchanged: one mesh
per structure, a point colour per solid, slots from the class list. The
kit is boxes, prisms and quads in each wall's own coordinates: walls left
between piers and bands around their openings, glass set back in reveals
behind frames and mullions, sills, string courses, plinths, balconies
with railings, and roofs with overhangs, fascias, barge boards, gutters
and downpipes. Colours are a palette per building chosen as sRGB and
stored linear.

- **Boathouse**: three brick boat bays with dark steel doors under a
  concrete lintel band, a pale weatherboarded clubroom above with a
  balcony across the water front, a zinc gable roof with white barge
  boards, gutters and downpipes.
- **Clubhouse**: rendered walls, seven tall glazed bays on the water side
  between slim piers, a deep cantilevered canopy over a timber terrace on
  a plinth with steps and open steel rails, and a timber-clad roof lounge
  with a band of glass toward the water.
- **Regatta office**: two storeys of sage weatherboards with white trim
  and window frames, a balcony on posts toward the course, an outside
  stair, a hipped slate roof.
- **Judges' tower cabin**: the steel frame kept; the box cabin replaced by
  timber panels under raked glazing with mullions, glazed trapezoid ends,
  a white band and a slate roof with an overhang and a white fascia.
- **Wetland hide**: dark board-and-batten timber on the old piers, a long
  viewing slot toward the water under propped flaps, a door to the
  boardwalk and a mono-pitch roof with a planted top.

Two rasteriser lessons, both visible in Qt and not in Cycles: separate
boxes meeting at a T-junction leave hairline cracks, which showed the
dark, AO-baked ground inside a building as dotted lines along every band
(fixed by a backing quad behind each wall strip and a ceiling under each
roof); and Blender's normal recalculation guesses wrong on lone quads
(glass, doors), which Qt then culls (fixed by building every solid wound
outward and never recalculating).

### 4.2 Infrastructure (`tools/infra.py`)

The launch pontoon, the start jetty and the coaching pontoon:

- the deck slab becomes boards laid across it (0.152 m pitch, 8 mm gaps)
  with a seeded tone (×0.82–1.14) and warmth (±5 %) per board;
- the float becomes three bands: a dark wet body below the waterline, a
  dark green algae band across it (−0.03 to +0.035 m) and a grey top;
- round piles become octagonal galvanised steel with a cap, dark and wet
  up to 0.32 m;
- a swimming ladder (rails, three rungs, grab handles arching back over
  the deck) goes down the water side of the coaching pontoon and the far
  end of the launch pontoon.

Two exporter contracts shaped this: a floating structure's lowest point
must sit between −0.6 and −0.2 m (the ladder rails stop at −0.55 m), and
nothing solid may enter the lane band below the bridge clearance (the
launch pontoon's ladder moved to its landward end).

### 4.3 Vegetation (`tools/upgrade.py`)

- **Crown shading** (`veg`): each crown smooth-shaded, its normals bent
  toward the crown's ellipsoid (35–60 % per species), and its point
  colours baked from ambient occlusion within the crown (64 rays), a
  height gradient, a little noise and a hue per species, warmer where the
  crown is open and high. Trunks get their own AO. No triangle is added.
- **Conifer** (`conifer`): rebuilt as a spruce, nine ragged, drooping tiers
  on a tapered trunk (132 → 408 triangles), then shaded as above.
- **Reeds** (`reeds`): the clump rebuilt as 46 bent blades round four
  stools with a plume on every fifth (16 → 158 triangles), blade normals
  leaning out and up.
- **Shore edge** (`edge`): reed clumps placed along the shore where a
  noise field says a bed grows, outside the open sectors (the campus
  front and launch, the tower, the bridge landings, the coaching
  approach) and clear of every structure's footprint: +8, +22, +40 and
  +60 clumps at Low, Medium, High and Ultra; five shrubs behind them where
  the field is low.
- The far band's impostor cards were regenerated from the new crowns by
  the repository's `impostors.py`, so the tree line beyond 240 m shades
  like the trees in front of it.

### 4.4 Ambient-occlusion bakes (`tools/upgrade.py`)

- **Structures** (`struct-ao`): each structure's point colours darkened by
  the sky it cannot see (40 rays, 4 m reach, strength 0.7), against
  itself, the other structures, the terrain and, for the floating ones,
  the water. A box's vertices are only its corners, so each corner samples
  0.45 m into each face that meets it and averages: a corner under a roof
  would otherwise darken a whole wall. Glass is left as it is.
- **Ground** (`ground-ao`): the terrain's point colours (33–180 m from the
  centre) darkened by the sky hidden by the structures and by the trees
  shown at Low and Medium, 40 rays, 12 m reach. Only those trees: a tree
  drawn at High alone would otherwise leave a dark patch on the lawn at
  Low with nothing standing in it.

Both are baked into colours the meshes already carry, so they cost
nothing at run time. They were meant to ground the structures at Low and
Medium, which draw no shadows; section 5 finds the structure bake doing
that work and the ground bake almost invisible from the chase camera.

### 4.5 Wind sway (`patches/sway.py`, `patches/files/rowing-sway.*`)

A shaded `CustomMaterial` for the instanced plants. The vertex shader bends
each instance along a world wind direction by the square of its height
above its base, with a gust envelope and a per-instance phase taken from
`INSTANCE_MODEL_MATRIX`'s translation, and flutters the crowns along their
normals above 1.5 m; reed blades bend more and get a per-blade phase. The
fragment shader reproduces the canopy and reed `PrincipledMaterial`s:
tint, roughness, specular. A `FrameAnimation` drives `windTime`.

### 4.6 Left as they were

Ranked out by payoff, not by difficulty:

- **The footbridge** (a steel truss with railings and piers, 1,236
  triangles) and **the boardwalk** (posts, rails and planks, 1,708)
  already read as built things at every distance the camera sees them.
- **Distance boards, the finish line's buoys and the tower's camera
  boom** are signs and small parts: their silhouettes are their design.
- **The furniture** (benches, bins, bollards, the hull on its trestle,
  life rings, flagpoles) is drawn only from Medium up and reads at the
  launch area; it still floats at Medium (section 5).
- **The quay and the shore path** are terrain, coloured by the terrain's
  points.
- **More plant variants**: not tried. Every variant is a draw call and,
  for trees, a card set in the impostor budget (103,724 of 131,072 texels
  used); the instance budget is nearly spent at Ultra (368 of 400 after
  the reed beds), so variety is cheaper from per-instance colour and
  scale, which the tables already carry.

## 5. Qt captures, before and after

Native captures of the View3D alone (no HUD), the committed pack against
the final one, at the approved shot and every eighth of the lap: light at
Low, Medium and Ultra (27 each), dark at Ultra (9 each). Kept locally
under `captures/base-light`, `captures/final-light`, `captures/dark/base`
and `captures/final-dark`, with comparison sheets and crops in
`captures/final-light/cmp/`.

- **Campus (approved shot, laps 000, 750, 875).** The white boxes are now
  buildings at every tier: the boathouse reads as brick bays under a pale
  clubroom with a balcony and a grey gable, the clubhouse as a dark
  canopy over glazed bays with a timber lounge on top, the regatta office
  as a sage, white-trimmed two-storey house with a balcony and a hipped
  roof, the tower's cabin as timber under glass. At 66–79 m (lap 875) the
  bays, the balcony rails, the eaves and the window grid all resolve; the
  brick's piers and the doors' panels hold at Low too.
- **Dark scheme.** The biggest single gain at night: the glass class is
  the scheme's lit window, so every window and glazed bay the remodel
  added glows, in rows, and reflects in the water (the clubroom's row,
  the clubhouse's bays and lounge, the tower's raked glass). The
  committed campus shows two lit bands.
- **Shoreline (every lap position).** Reed beds now break the
  lawn-to-water line along the far shore, under the bridge and round the
  wetland; at Ultra the bed at lap 125 fills the right of the frame. At Low
  the edge gets 8 extra clumps, so the shore still reads mostly clean
  there.
- **Trees.** The crowns read as volumes, with warm, light tops over
  darker undersides, and the species separate in hue; the conifers read
  as tiered spruces, and the far band's cards match them. At Medium,
  which draws no shadows, the bake is all of that gradient. At Ultra the
  undersides were already in the crowns' own shadow: a diff map of the
  approved shot (threshold 8) marks the upper crowns and leaves the lower
  ones, and over the tree band at lap 500 (x 0–1200, y 120–240) the mean
  luminance moves from 167.76 to 170.15 and its spread from 39.26 to
  37.46.
- **Infrastructure (approved shot, laps 000, 125).** The launch pontoon's
  deck reads as warm boards with uneven tones, its piles as steel with
  dark wet feet, and its ladder as a light steel frame at the landward
  end; the floats show a dark waterline. Past 40 m it all averages back
  to a warm deck.
- **Hide (laps 625, 750).** A stained board-and-batten hut with a
  planted roof and a propped flap; darker than the committed hide, and
  its battens show only within about 50 m.
- **Low and Medium grounding.** The plinths and the structure bake's
  darker wall bottoms sit the buildings down. The ground bake, looked for
  where it should show, does not: row by row under the boathouse at
  lap 875 (Low, x 760–1000) the lawn matches the committed capture from
  the third row below the plinth on (156.2 against 156.7 at row 310), and
  round the tower's footing at the approved shot (3× zoom) nothing
  changed. The terrain is fine enough there (edges 0.7–5.2 m between the
  10th and 90th percentiles at 34–90 m from the centre, median 1.1 m);
  the darkest ground lies under the plinths, and the lawn the camera sees
  on the campus's water side is beyond most of the bake's reach. The one
  dark patch a Low diff map finds on the lawn at lap 500 is a new shrub
  (luminance 141 → 88 over it), not the bake. The props (benches, bins,
  the hull on its trestle) are unchanged and still float at Medium.
- **Nothing else changed.** The same diff map marks only the venue: the
  crowns, the tower, the regatta office, the reeds, the pontoons and
  their reflections. The athlete, the boat, the buoys and the open water
  are the same pixels.

## 6. Blender style frames

Cycles, 32 samples, 800×450, the venue's sun and sky, under
`renders/base-review` and `renders/final-review` (sheets
`style-buildings.png` and `style-infra.png` there). The review cameras
stand on the water side, 12–30 m from each structure's centre (12–14 m
for the pontoons and the jetty, 26–30 m for the buildings), mostly closer
than the chase camera gets, so they show what the geometry carries rather
than what Qt resolves:

- the boathouse's three brick bays with steel doors under a concrete
  lintel, the clubroom's balcony and the zinc gable with barge boards;
- the clubhouse's canopy and fascia over the glazed bays, the open
  terrace rails and the timber lounge;
- the regatta office's boards, frames, balcony on posts, outside stair
  and hipped roof;
- the tower cabin's raked glazing over timber panels;
- the hide's battens, slot and planted roof at 18 m;
- the pontoons' boards and ladders, the wet piles;
- the reed beds in the shallows and their reflections, and the shaded
  crowns behind them (chase frames at the approved shot and laps 125,
  500 and 875; sheet `style-chase.png`).

Judged by eye, three things are not right yet:

- **The clubhouse's ground floor is the darkest mass on the campus.** Dark
  glass between dark brown piers under a dark brown fascia reads nearly
  black from the water; a light fascia and lighter piers would separate
  the canopy from the glass and keep the pavilion from reading as a hole.
- **The hide is too dark** (section 9), and so is its reflection.
- **Three palettes side by side** (red brick, brown timber, sage boards)
  read as three owners rather than one club; the shared white trim ties
  them only partly. A real change would pick one material family for the
  campus and vary it.

Cycles and Qt agree on everything else but the T-junction cracks
(section 4.1), which only the rasteriser shows.

## 7. Measurements

### 7.1 Structures: triangles and draw calls

Counted from the GLBs (index counts and primitives); the committed pack
against the final one. Every structure's material classes are kept, but a
class a structure did not use before becomes a primitive of its own.

| Structure | Triangles | Primitives (draw calls) |
| --- | ---: | ---: |
| boathouse | 132 → 1,750 | 1 → 4 |
| clubhouse | 456 → 1,312 | 3 → 4 |
| regatta office | 192 → 1,796 | 3 → 4 |
| judges' tower | 2,184 → 2,274 | 4 |
| wetland hide | 120 → 812 | 2 |
| launch pontoon | 252 → 868 | 3 |
| start jetty | 280 → 688 | 4 |
| coaching pontoon | 828 → 1,314 | 5 |
| all structures | 8,816 → 15,186 | |
| dressing GLB (with props) | 9,884 → 16,254 | 48 → 53 |

Budgets (the dressing exporter's): 5,000 a structure (largest: the tower,
2,274) and 30,000 for all of them (15,186). The props and their instance
tables are unchanged, so the furniture drawn per tier is as committed
(288, 1,488, 2,764 and 3,432 triangles).

### 7.2 Vegetation: triangles, instances, impostors

| | Committed | Final | Budget |
| --- | ---: | ---: | ---: |
| conifer variant, triangles | 132 | 408 | 800 |
| reed clump, triangles | 16 | 158 | 800 |
| shrubs shown (Low/Med/High/Ultra) | 33/65/99/132 | 38/70/104/137 | |
| reed clumps shown | 16/33/50/66 | 24/55/90/126 | |
| instances shown, all variants | 76/152/228/303 | 89/179/273/368 | 100/200/300/400 |
| environment triangles drawn | 22,727/45,170/67,522/89,690 | 29,419/58,144/87,134/116,390 | 60k/90k/120k/150k |
| impostor cards shown | 438/654/887/887 | unchanged | 500/750/1,000/1,000 |
| impostor texels | 101,902 | 103,724 | 131,072 |
| impostor bytes | 170,439 | 179,722 | 262,144 |

At Ultra the extra 26,700 drawn triangles are the reeds (+18,852), the
conifers (+6,348) and the shrubs (+1,500). The conifer's card grew from
85×234 to 92×236 pixels; the broadleaf cards kept their sizes and changed
only their shading. Draw calls are unchanged: one per variant, as before.

### 7.3 Pack bytes (ADR 0011)

The authored pack is every file `MANIFEST.json` lists; its budget is
20 MiB (20,971,520 bytes), checked by `build_all.py` and
`asset_hashes.rs`.

| | Bytes | Change |
| --- | ---: | ---: |
| committed pack | 16,679,668 | |
| structures alone (`scratch/struct`) | 17,787,202 | +1,107,534 |
| final (`scratch/remodel`) | 17,979,174 | +1,299,506 |
| headroom left under 20 MiB | 2,992,346 | |

The structures' share is the dressing source (+571,702, an uncompressed
`.blend` as the committed one is) and its GLB (+527,576: every box carries
its own vertices for its flat normals, about 80 bytes a triangle). The
vegetation's is the environment source (+160,098, beyond the 8,256 that
re-saving it untouched in Blender 5.3 added), its GLB (+14,244), the three
impostor cards (+9,271) and three instance tables (+8,359). The repository's 100 MB
ceiling is not in play.

### 7.4 Frame time

`captures/timing3`, four balanced rounds (section 3), Intel UHD 630,
Direct3D 11, View3D 1600×900, vsync off. `timing.py` found no disturbed
window: no frame over 100 ms, no 95th percentile far above its median, no
other rowplay window open. Round 1 was run twice: its first attempt
wedged in one Ultra window for an hour (unexplained; set aside as
`captures/timing3-swayf-r1-wedged`), and rounds 1–3 were re-run whole.

Render median (the View3D's `renderStats.frameTime`), mean of the four
rounds, ms:

| Tier | Position | committed | structures | final | sway | sway, no clock |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Low | lap 875 | 6.76 | 7.11 | 7.39 | 7.50 | 7.46 |
| Low | lap 500 | 6.25 | 6.48 | 6.84 | 6.97 | 6.91 |
| Medium | lap 875 | 10.44 | 11.14 | 11.86 | 12.11 | 11.93 |
| Medium | lap 500 | 9.68 | 10.14 | 10.83 | 11.27 | 11.14 |
| High | lap 875 | 23.24 | 25.32 | 26.64 | 30.26 | 30.11 |
| High | lap 500 | 21.44 | 22.06 | 23.25 | 26.30 | 26.43 |
| Ultra | lap 875 | 27.63 | 29.98 | 31.62 | 36.19 | 35.92 |
| Ultra | lap 500 | 25.84 | 26.77 | 28.39 | 32.91 | 32.63 |

Cost, the mean of the four per-round differences over both positions, ms
(render; wall-clock in brackets):

| Tier | structures | vegetation (structures → final) | all (committed → final) | sway over final | sway without its clock |
| --- | ---: | ---: | ---: | ---: | ---: |
| Low | +0.29 (+0.20) | +0.32 (+0.16) | +0.61 (+0.36) | +0.12 (+0.16) | +0.06 (−0.03) |
| Medium | +0.59 (+0.44) | +0.70 (+0.63) | +1.29 (+1.07) | +0.34 (+0.70) | +0.19 (+0.22) |
| High | +1.35 (+1.61) | +1.25 (+0.93) | +2.60 (+2.54) | +3.34 (+3.94) | +3.33 (+3.23) |
| Ultra | +1.64 (+1.93) | +1.63 (+1.52) | +3.27 (+3.45) | +4.54 (+5.46) | +4.27 (+4.30) |

- Everything here costs about 9 % at Low and 12–13 % at Medium, High
  and Ultra, committed → final: +0.6 ms on 6.5 ms, +3.3 ms on 26.7 ms. The structures
  and the vegetation cost about the same. Per round the differences
  vary (base → final at Ultra, lap 875: +1.8 to +8.2 ms), but all eight
  of them per tier, positions together, are positive.
- **Sway costs as much as everything else together, and only where
  shadows are drawn**: +0.1–0.3 ms at Low and Medium, +3.3 and +4.5 ms at
  High and Ultra. The build without its clock (no `FrameAnimation`, wind
  time held at 0) costs nearly the same, so the cost is the material, not
  the per-frame property change: the likeliest reading is the custom
  vertex shader in the shadow pass (Qt runs it there too), which a
  `PrincipledMaterial` plant does not pay. Not confirmed by a split of the
  passes.
- The laptop was much faster in this run than in the first one (the
  committed pack at Ultra: about 27 ms against about 38 ms), which is why
  only same-run differences are reported, never across runs.

## 8. What worked

- **Parts at the camera's scale, and nothing smaller.** Reveals, frames,
  mullions, piers, sills, plinths, balcony rails, overhangs, fascias and
  gutters (10–50 cm) resolve at 40–100 m at every tier, Low included, for
  under 2,300 triangles a building. A small kit of boxes, prisms and quads
  set out in each wall's own coordinates (`tools/vkit.py`, 211 lines)
  built all five buildings (`tools/remodel.py`, 726 lines).
- **Point colours as the material.** The exporter already writes
  `COLOR_0`, and the dressing materials already multiply it in, so a
  colour per part (brick, boards, render, trim, steel, glass) gave every
  building its materials with no UVs, no texture, no new material and no
  bytes beyond the vertices.
- **Light baked into the points.** Ambient occlusion in the structures
  (sampled into the faces at each corner) and in the crowns, with a height
  gradient: depth and volume for nothing at run time, and most of what
  Low and Medium get in place of shadows.
- **The glass class as the lit window.** Every window modelled as glass
  glows in the dark scheme with no work of its own (section 5).
- **The repository's exporters as the referee.** Exporting scratch copies
  with `export_dressing`, `export_environment` and `impostors.py` kept
  every contract and budget in force on the prototypes, and two of them
  shaped the pontoons (section 4.2). The export is deterministic:
  re-saving and re-exporting the committed environment source untouched
  (the structures-only variant) reproduced its GLB's binary chunk byte for
  byte, only the generator string differing (Blender 5.3 against 5.2),
  and the three impostor cards exactly, so every byte a variant changes
  is the variant's own.
- **One script from the committed sources to a variant.** `upgrade.py`
  runs all eight steps in under 30 s and `export_variant.py` exports the
  result, so every capture and figure here can be rebuilt headless from
  the commit this branch was cut from (README).
- **A balanced order for timing.** On a laptop whose frame times drift by
  as much as the effects measured, reversing every other round is what
  made the per-pair costs usable (sections 7.4 and 9).

## 9. What did not work, or is not settled

- **The first timing run.** Three binaries alternated A B C A B C, which
  is fair only if the machine holds steady. It did not: the same base
  binary ran 1.8–2.3 ms slower at Low and 4.3–5.0 ms slower at High in its
  second round than in its first, as large as the effects measured, so
  every later binary carried more drift. Section 7.4's figures come from a
  run in a balanced order (section 3), which cancels a steady drift; the
  first run is kept only as the warning.
- **A second bench on the same GPU.** The first balanced attempt ran into
  another session's rowplay benchmark on this machine's iGPU, from
  11:06. Each window of mine that overlapped it lost 90–125 of its 300
  frames to stalls over 100 ms, with wall-clock 95th percentiles of
  180–520 ms against about 40 ms. Its opening run was disturbed too,
  before that bench started, probably by my own image tools running
  headless Blender beside it. The attempt is set aside
  (`captures/timing2-overlap`). `vcap.py` now waits for a minute with no
  other rowplay window open before each run and records any that opens
  during one, and `timing.py` lists such runs with the other disturbed
  windows; nothing else ran during the timing that section 7.4 reports.
- **Writing `NORMAL` in the sway fragment shader.** With culling off, the
  reed blades drawn by the sway material at zero amplitude differ from the
  reed `PrincipledMaterial` on 0.39 % of the View3D at lap 875, all on
  blades and all darker; the culled canopy matches its
  `PrincipledMaterial` exactly, instance colours included. The
  `CustomMaterial` docs say a shaded material's `NORMAL` is already
  "adjusted for double-sidedness" when culling is off, and that it is
  writable. Flipping it for back faces (`!gl_FrontFacing`), or for front
  faces, each changed every blade instead (3.3–3.7 % of the View3D), so the
  shader leaves `NORMAL` alone and the difference stays, unexplained.
- **The hide's first colours.** Read in Cycles, the rebuilt hide is
  darker than the old one (dark-stained boards, then the AO bake); it
  reads as a hide, but its battens barely separate from the boards. A
  lighter board colour would keep the battens' lines at 40 m and beyond.
- **The woodland band does not sway.** It is one land mesh, not an
  instanced variant, so the sway patch leaves it on the canopy
  `PrincipledMaterial`. A non-instanced sway material would have
  `MODEL_MATRIX` instead of `INSTANCE_MODEL_MATRIX`; untested.

## 10. Infeasible in Qt 6.12, or not worth it here

- **Alpha-tested leaf cards.** Qt 6.12's materials offer
  `alphaMode: Mask` with a cutoff and nothing like alpha-to-coverage, in
  `PrincipledMaterial` and `CustomMaterial` alike, so a cut-out leaf edge
  gets no MSAA at any tier. At the chase camera's distances a leaf card
  is a few pixels: cut-out crowns would crawl as the camera moves, and
  every card layer adds overdraw on an iGPU that already spends 21–32 ms
  a frame at High and Ultra (section 7.4). The far band's impostors are cut-out cards
  too, but beyond 240 m, where they barely move. Solid crowns with baked
  shading read as volumes at these distances (4.3); leaf cards are not
  recommended.
- **Trim sheets and baked textures on the structures.** The dressing
  exporter writes no `TEXCOORD_0`, and the dressing materials take no
  maps: every structure is coloured by its points. A trim sheet needs UVs
  from the exporter, maps in the dressing materials and the scene
  generator in `build.rs`, and texture bytes in the pack (a 1K RGBA PNG
  of procedural detail is 1–3 MB, against under 3 MB of headroom once
  the rest of this report lands). And at 40–100 m a pixel is 3–8 cm, so a sheet's
  1–5 cm detail (brick courses, board grain) is below a pixel: it would
  alias, not read. The modelled detail of 4.1 is what reads at that
  distance. Not recommended unless a close camera arrives.
- **Bevels and weighted normals.** A 2–3 cm bevel is under a pixel at the
  campus's distances, and every box already carries its own normals per
  face (each solid has its own vertices). No visible gain; not done.
- **Mesh LODs.** `balsam` can generate levels of detail
  (`--generateMeshLevelsOfDetail`), but the largest structure has 2,274
  triangles and the largest plant 599, and every tier's drawn triangles
  stay under its budget. Not needed. Whether Qt picks a level per
  instance under `FileInstancing` was not tested.
- **Per-building roughness.** The material classes (paint, timber, metal,
  glass) carry roughness in QML, one material each; a building of its own
  roughness would need its own materials and draw calls. Colour per
  building, which the point colours give for free, carried the
  difference.

## 11. Ranked changes

By payoff for its cost, as the chase camera sees it. Frame-time costs are
section 7.4's, on this machine's Intel UHD 630; "files" is what a real
change would touch.

1. **Rebuild the campus buildings with architecture** (boathouse,
   clubhouse, regatta office, the tower's cabin, the hide).
   - *Payoff*: the largest. The campus is the background at the approved
     shot and at laps 000, 750 and 875, the tower at laps 125 and 250;
     the white boxes are the most generic thing in those frames, and the
     dark scheme's lit windows only work once the windows are windows.
   - *Cost*: +4,860 triangles over the five buildings (each under 2,300),
     +5 draw calls (boathouse 1 → 4, clubhouse and regatta office 3 → 4),
     +0.3 ms at Low to +1.6 ms at Ultra with the pontoons (section 7.4), and most of the structures' +1.1 MB of pack.
   - *Files*: `assets/replay/authored/rowing-dressing.blend` and `.glb`,
     `MANIFEST.json`, `ASSET_PROVENANCE.md` (the rows stay MIT; no input
     from elsewhere: real venues were read as references only),
     `asset_hashes.rs`'s pins, and the generator: either a reviewed script
     under `tools/blender/` that `build_all.py` runs before
     `export_dressing` (this exploration's `remodel.py` and `vkit.py` are
     a starting point, not a finished script) or the meshes modelled in
     the `.blend` by hand, with the export as it is.
   - *ADRs*: 0016 (an authored asset comes from a reviewed generation
     script or a reviewed `.blend` with a deterministic export), 0002
     (licence and provenance), 0011 (pack budget). No new ADR: the
     exporter's contract is unchanged.
2. **Bake ambient occlusion into the structures.**
   - *Payoff*: every eave, reveal, balcony soffit and canopy reads deeper
     at every tier, and the wall bottoms darken; with the plinths, that
     is what sits a building down at Low and Medium, which draw no
     shadows (the surroundings report's floating structures).
   - *Cost*: nothing at run time (colours the meshes already carry), no
     bytes, seconds of baking.
   - *Files*: `rowing-dressing.blend` and `.glb`, `MANIFEST.json`,
     `asset_hashes.rs`; a bake step after the structures are built
     (`upgrade.py`'s `struct-ao`).
   - *The ground bake* (`ground-ao`) costs as little and showed nothing
     measurable from the chase camera (section 5); keep it only if it
     comes free with the structure bake. For the props and the trees at
     Low and Medium, an idea not tried here: a dark contact plate inside
     each prop's and plant's own mesh, drawn only when its owner is (a
     patch baked into the terrain shows whether or not the tree above it
     is drawn at that tier), at the price of a darker core inside the
     real shadow at High and Ultra.
   - *ADRs*: 0016.
3. **Reed beds along the shore and a dense reed clump.**
   - *Payoff*: the lawn stops meeting the water in a clean line; the
     wetland reads as a wetland. Seen in every lap position.
   - *Cost*: the largest triangle cost (+18,852 drawn at Ultra, from 126
     clumps of 158 triangles); the vegetation together, reeds,
     conifers and shrubs, costs +0.3 ms at Low to +1.6 ms at Ultra
     (section 7.4; the reeds alone were not timed). The clump's 46 blades are a
     guess; fewer, wider blades would cost less.
   - *Files*: `rowing-environment.blend` and `.glb`,
     `instances/vegetation-reeds.xml`, `MANIFEST.json`, `asset_hashes.rs`.
   - *ADRs*: 0016, 0011.
4. **Shade the crowns and rebuild the conifer** (with the impostors
   regenerated from them).
   - *Payoff*: crowns read as volumes, darker underneath and inside,
     species apart; the conifer reads as a spruce, not stacked cones.
   - *Cost*: no triangles for the shading; the conifer +6,348 drawn at
     Ultra; the impostors +1,822 texels and +9,283 bytes (cards and
     table).
   - *Files*: `rowing-environment.blend` and `.glb`, the three
     `impostor-*.png` and the conifer's card table, `MANIFEST.json`,
     `asset_hashes.rs`.
   - *ADRs*: 0016, 0011.
5. **Detail the pontoons and the start jetty.**
   - *Payoff*: real at the approved shot and laps 000 and 125, where the
     launch pontoon is 4–27 m away (boards, wet piles, a ladder); lost
     beyond 40 m.
   - *Cost*: +1,510 triangles over three structures, no draw calls,
     included in item 1's frame time.
   - *Files and ADRs*: as 1.
6. **Wind sway** — not now.
   - *Payoff*: life in the plants during playback, the one change here
     that moves.
   - *Cost*: +0.1–0.3 ms at Low and Medium, +3.3 ms at High and
     +4.5 ms at Ultra over the final pack (section 7.4), the same without
     its clock; a `CustomMaterial` and two shaders in
     `qml/RowPlay/Replay/`, `rowplay.qrc`, the plant materials in
     `RowingEnvironment.qml` and the material map in `build.rs`'s scene
     generator. Open questions: the reeds' back faces (section 9), the
     static woodland, pausing the clock with the replay.
   - *ADRs*: none needed for a material; a per-frame `FrameAnimation`
     belongs with the replay's own frame driving, not beside it.

Not recommended: alpha-tested leaf cards, trim sheets or baked textures,
bevels, mesh LODs (section 10).
