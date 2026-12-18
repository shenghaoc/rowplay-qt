# ADR 0029 - The velodrome is a modelled venue, and the BikeErg rides its track

Status: accepted.

## Context

The BikeErg replay drew a circle of 1 km with a track that Rust generated:
a ring of timber, banked at one angle, inside the hidden baked venue of
rowplay. A real indoor track is not a circle. It has two straights and two
bends, joined by transition curves, and its banking changes along the lap.
ADR 0016 makes each venue a modelled asset with a `.blend` source. Its
exception for scripted geometry covers slopes that follow workout data;
the banking of a track does not.

The sources for the geometry are:

- The UCI page "What is track cycling?" (www.uci.org): the Shanghai track
  is 250 m long and 7.5 m wide, banked at most 45° in the bends and at
  least 13° on the straights.
- The Wikipedia article "Velodrome": the lap is measured 20 cm up from
  the bottom of the track; 250 m for the Olympic Games and the world
  championships; two 180° bends with easement curves; the blue band is
  about 10 % of the surface; indoor tracks have pine boards.
- Stanoev, "Geometry of UCI track cycling velodromes" (arXiv 2207.13556):
  the ruled surface of the track (eq. 12), the transition curves with a
  linear curvature (Euler spirals) and a sinusoidal banking, and the UCI
  articles that it quotes (Regulations Part 3, Arts. 3.6.067 to 3.6.084:
  the form, the 250 m lap, the constant width of at least 7 m, the blue
  band of at least 10 % of the width, the 4 m of blue band and safety zone,
  the measuring line at 20 cm, the sprinters' line at 85 cm, the stayers'
  line at the larger of a third of the width and 2.45 m, lines 5 cm wide).
  Table 1 of the paper gives bend radii of 19 to 25 m for a 250 m track.

The UCI regulations themselves were not downloaded. The values that they
do not fix are estimates: the bend radius (21.5 m, the symmetric design of
the paper), the transition length (31.56 m, from the same design), the
position of the finish line (8 m before the end of the home straight)
and the hall.

The hall has no single model and no photograph as its source: the sites
with the photographs and the design guides refused the downloads. It
follows what indoor 250 m halls have in common: a bowl of seats behind a
walkway at the top of the track, steel trusses across the short span,
floodlights on a catwalk over the track, and an infield that a tunnel
under the track reaches. Its dimensions are estimates.

## Decision

- `assets/replay/authored/velodrome.blend` is the source of the velodrome.
  It was modelled in Blender 5.3 through the Blender MCP server, against
  the figures of the paper. The steps are in
  `tools/blender/velodrome.md`. `tools/blender/velodrome_track.py`
  is the geometry of the track that the steps use.
- `tools/blender/export_velodrome.py` examines the source (the lap of the
  measuring line, the banking, the budgets) and writes `velodrome.glb` and
  `velodrome-line.json`: the inner and the outer edge of the track at each
  column of the track mesh. `cargo xtask blender velodrome` runs it.
- `rowplay_viewmodel::replay::velodrome` reads the line at build time.
  The live rider rides the measuring line, the ghost the stayers' line. The
  height and the heading of a rider come from the line, and the lean from
  the speed and the curvature of the line (ADR 0039). Thus the
  route and the track cannot drift apart. A test examines that each point
  of the line is a vertex of the track in the GLB.
- The paint of the track (the blue band, the safety zone, the lines and
  the boards) is a shader on the texture coordinates of the track, not
  geometry and not a texture. It fades by its size on the screen.
- The hall is in the same source: the bowl (a walkway, twelve rows of
  tip-up seats, stair aisles, vomitories, an upper concourse and doors),
  15 fish-belly trusses with purlins under a vault of 24 m, a catwalk with
  87 floodlights over the track, 45 floodlights over the infield and 30
  house lights, a scoreboard over each bend, and in the infield the stair
  to the tunnel, the boards, the team pens and the stand of the judges.
  It has no spectators.
- The light of the hall is baked. Each luminaire has a spot light in the
  source. Cycles bakes their direct and indirect diffuse light, without
  the colour of the surface, to the vertices: a grey level that is 1.0
  where the timber is brightest. The export writes it as the vertex colour
  of each mesh but the lamps. The hall materials are unlit and draw their
  colour times that level. Thus one bake serves the light and the dark
  scheme, the hall has no lightmap texture, and it costs no light in the
  frame. The track and the infield also take the key light, because the
  riders cast their shadows on them.
- The colours of the hall are in the theme (`TrackPalette`).
- The BikeErg has no baked venue and no dressing pack: the hall is the
  velodrome.

## Consequences

- ADR 0016's "circular replay" holds for the RowErg and the SkiErg. The
  BikeErg rides a 250 m stadium; four laps are one kilometre.
- A change to the track is a change to the `.blend` and an export. The
  Rust module holds no geometry, only the UCI distances of the paint.
- A change to the hall is a change to the `.blend`, a new bake (step 22
  of `tools/blender/velodrome.md`) and an export.
- The chase camera of the BikeErg keeps to the inside of the rider,
  because the banking rises to the outside. It is 5.4 m behind the rider
  and aims 5 m ahead of the rider, thus the track ahead and the hall are
  in the picture. The rig of the web application looked down at the rider
  and showed timber only.
- With a ghost, the chase camera frames the pair only while the ghost is
  within `camera::GHOST_FRAME_ENGAGE` metres along the lap, and it follows
  the rider alone past `camera::GHOST_FRAME_RELEASE` metres. The band
  between the two keeps the camera from pumping. A pair framed across the
  infield of the 250 m lap put the midpoint in the infield and shrank the
  riders to a few pixels. The gate probes the framing on the demo race.
- The pair framing moves the camera back until both rigs, from the track
  under the wheels to the head (`camera::BIKE_PAIR_BOX`), are in the
  vertical FOV as well as in the horizontal FOV. With the aim 5 m ahead,
  the horizontal fit alone put the nearer rider below the picture on a
  wide viewport.
