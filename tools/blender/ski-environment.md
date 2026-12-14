# The modelling steps of `ski-environment.blend`

The file is the source of the SkiErg environment (ADR 0016).
`export_ski_environment.py` exports it and models nothing. A person or an
agent made the file in a Blender 5.3 session, through the Blender MCP
server, and looked at a Cycles render after each step. The references were
photographs of groomed tracks in spruce forest, which are not in the
repository.

## The terrain

1. Make a ring of quads around the course, from 90 m to 640 m from the
   centre: 200 columns and 28 rows at Ultra. The rows are nearer together
   at the course.
2. Put eight foothills by hand, 150 m to 180 m from the centre and 16 m to
   42 m high. Put ten summits by hand, 400 m to 475 m from the centre. The
   highest summit is 172 m: an elevation of 20° from the course.
3. Add a warp and a ridged noise to the heights. Thus the ridges are not
   round.
4. Bring the inner edge and the outer edge down to -0.3 m, below the snow
   plain of the scene.
5. Paint the vertex colours `Col`: snow, with the shade of a low sun; a
   little rock on the steepest slopes; the dark of a forest on the slopes
   below the tree line.
6. High has each second column. Medium and Low have fewer columns and
   rows of the same heights.
7. Run `ski_environment_steps/paint_rock.py`. Snow stays on a slope up to
   approximately 50°; above that it sluffs off, and above 60° it is rare
   (Avalanche Canada, "slope angle"; Utah Avalanche Center). The script
   mixes rock into `Col` from 35° to 50°, broken by a noise of 40 m, and
   on the convex crests above 60 m that the wind scours. It keeps the
   first colours in `ColSnow`, which the export does not write, thus a
   second run gives the same file.

## The boughs (`ski-bough`)

1. `cargo xtask assets fetch` puts three maps of the Poly Haven model
   `fir_tree_01` (CC0) in `.cache/cc0/`: the colour and the alpha of the
   twigs, and the colour of the bark. The file refers to them there.
2. In `ski-bough-source`, make a rectangle for each of the seven twigs of
   the twig map. Put approximately 80 rectangles along a stem, in pairs
   that point out from the stem, larger at the middle. This is one bough.
   Make two boughs.
3. Copy the two boughs. Put clumps of snow on the copies: flat domes with
   a noise on their edge, along the stem and on the twigs.
4. Put a strip with the bark map between the boughs.
5. Render the collection from above with an orthographic camera, 4.8 m
   wide, on 1024 × 1024 texels with a transparent film. Extend the colour
   into the empty texels. Multiply the alpha by 1.8, thus the needles stay
   at a distance. Keep the result as the packed image `ski-bough`.

## The conifers

1. A variant is a trunk of five sides and bough cards. A card is two
   quads: the outer quad droops more.
2. Put the cards in tiers up the trunk. A lower tier has more cards, and
   its cards are longer and droop more (approximately 58° at the base of a
   spruce). Most cards show a bough with snow.
3. Set the normals of the cards to point out and up. Then the sky lights
   the crown as one shape.
4. Darken the vertex colours `Col` at the trunk.
5. `spruce` is 13 m, `fir` is 10 m and `young-spruce` is 5 m.

## The forest

1. Put 28 groves by hand: ten at the course, six behind the buildings of
   the venue, eight on the foothills and four on the far slopes.
2. Put the trees of a grove at random about its centre, with a minimum
   distance between them. The young spruces are at the edge.
3. The first trees of each grove are in Low. Thus each tier shows each
   grove.
4. `impostors.py` puts cards with the side view of a variant on the
   slopes from 120 m to 260 m.

## What is not good

- A bough card is flat. Near the camera, a card that points at the camera
  shows as a line. A crossed card doubles the triangles of a variant:
  `spruce` would have approximately 960 triangles against the budget of
  600, and the forest at Ultra approximately 223,000 against 150,000.
- The rock is a colour of the vertices. A vertex is 3 m to 14 m from the
  next one, thus the rock has soft edges.
- The forest of the far slopes is a colour and cards, not trees.
