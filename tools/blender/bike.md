# The modelling steps of `bike.blend`

The file is the source of the BikeErg bicycle (ADR 0016). `bike.py` exports
the collection `rowplay-bike` and models nothing. An agent made the file in
a Blender 5.3 session, through the Blender MCP server, and looked at a
render after each step. Each tube is a section that the session swept
along a path of points placed for that tube. The references were
photographs of track bicycles, which are not in the repository.
`ASSET_PROVENANCE.md` gives the source of each dimension.

In the file, z is up and -y is forward. The tyres stand on z = 0.

## The type

A velodrome has track bicycles: one fixed gear, no freewheel and no brake
(UCI regulations, article 1.3.025). Thus the bicycle has one chainring of
48 teeth, one cog of 15 teeth, a track handlebar and no brake, lever or
derailleur.

## The frame

1. Put the bottom bracket 0.275 m above the ground: the wheel radius of
   0.335 m less a drop of 60 mm.
2. Put the rear axle 0.380 m behind the bottom bracket along the chainstay,
   and the front axle 0.967 m in front of the rear axle.
3. Make the seat tube at 74.5 degrees and the head tube at 74.0 degrees.
   The head tube is 0.200 m long and the seat tube is 0.560 m long.
4. Sweep an oval section along each tube: the down tube is the largest,
   and the seat stays are the smallest.
5. Put a rear fork end of 6 mm plate on each side of the rear axle.
6. Make the fork: a crown, two blades with an oval section and a rake of
   32 mm. Track frames with a head tube of 74 degrees have a rake of 28 mm
   to 35 mm (the MASH Steel and the A-Frame Cycles Track on
   bikeinsights.com), thus the trail is approximately 63 mm.

## The handlebar and the saddle

1. The stem is 80 mm long with a rise of 15 mm.
2. The handlebar is a track bar: 380 mm between the centres of the drops,
   a reach of 106 mm and a drop of 170 mm. The top goes down and forward
   from the clamp with no flat part.
3. The tape is on each drop, from the hook to the end.
4. The saddle is 270 mm long. Its top is 0.729 m from the bottom bracket
   along the seat tube.

## The wheels, the crankset and the pedals

1. Each wheel has a tyre of 22 mm, a rim 45 mm deep, a hub with two
   flanges and spokes: 20 at the front and 24 at the rear. The rear hub has the cog on the right.
2. The crankset has the chainring on the right, 42.5 mm from the centre
   plane, and two cranks of 165 mm. The left crank is down.
3. Each pedal is a body with its platform 9 mm above its axle. The centre
   of each pedal is 120.15 mm from the centre plane.
4. The chain is two straight runs between the chainring and the cog.

## The markers

1. Put an empty on the bottom bracket, on each axle and on each pedal axle.
2. Put `marker:saddle` on the top of the saddle, where the rider sits.
3. Put each grip marker on the axis of the tube in the hook of its drop,
   and each thumb marker 50 mm along the tube to the front.

## The fit

The saddle height, the head tube, the stem and the saddle marker were
changed until the posed athlete had these values
(`cargo test -p rowplay-viewmodel --test athlete_checks -- --ignored
print_the_measurements`):

- Knee flexion at the bottom of the stroke: 26.6 degrees.
- Hip flexion: 72.5 to 121.7 degrees.
- Ankle dorsiflexion: 7.0 to 25.4 degrees.
- Elbow flexion: 21.6 to 30.2 degrees.
- Wrist: 7.5 degrees of extension and 5.1 degrees of ulnar deviation at
  most.
- Each hand and each sole on its target.

## What is not good

- The tubes are swept sections. The joints have no weld and no lug, and
  the fork crown is a simple shape.
- The spokes are thin prisms. A wheel of 20 or 24 spokes is a real
  track wheel; at the chase camera a spoke is less than a pixel wide.
- Each pedal is one body. It has no cleat mechanism, and the shoe has no
  cleat.
- The chain is two bands. It has no links and it does not move. A link
  is 12.7 mm long, less than a pixel at the chase camera, thus a moving
  chain would not show.
- The head tube is long and the stem is short for a track bicycle of this
  size. The athlete has a straight trunk, thus it cannot reach a lower
  handlebar.
- The frame has no graphics.
