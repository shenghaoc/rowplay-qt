# The modelling steps of `ski-equipment.blend`

The file is the source of the SkiErg pole and ski (ADR 0016). `ski_pole.py`
exports the collection `export` and models nothing. A person or an agent
made the file in a Blender 5.3 session, through the Blender MCP server, and
looked at a Cycles render after each step. The references were photographs
of racing classic skis, bindings and poles, which are not in the
repository. `ASSET_PROVENANCE.md` gives the source of each dimension.

The collection `source` has the parts as modelled: z is up, and the centre
of the hand is at the origin of the pole. The collection `export` has the
same parts in the frames of the replay.

## The ski

1. Make 61 sections along 2.07 m. A section has a flat base, two vertical
   sidewalls and a top with two shoulders.
2. Set the width: 44 mm from the tail to the middle, 41 mm at the shoulder
   of the tip, then a point of 8 mm.
3. Set the thickness: 7 mm at the ends and 24 mm below the binding.
4. Turn up the last 0.22 m of the tip by 62 mm and the last 30 mm of the
   tail by 6 mm.
5. The top is `top-deck`. The base and the sidewalls are `base`.
6. The toe bar of the binding is 0.92 m from the tail. This point is the
   origin.
7. Run `ski_equipment_steps/paint_ski.py`. It paints the vertex colours
   `Col` of the top deck: the paint of the athlete on the flat top, a dark
   band on the shoulders, and a dark tip and tail. The replay multiplies
   the colour of the athlete by `Col`. There are no letters and no mark of
   a maker.

## The binding

1. Put a plate 44 mm wide from 0.215 m behind the toe bar to 0.085 m in
   front of it.
2. Put the toe housing in front of the plate, with a slope on its front
   and a release lever on its top.
3. Put two guide ridges along the plate and a heel plate at its rear.
4. Bevel the edges by 1.2 mm.

## The pole

1. The shaft is a tube that tapers from 16 mm at the grip to 10 mm at the
   basket, with a ferrule and a point at the tip.
2. The grip is 32 mm at the middle of the hand. It is slimmer at its top
   and it tapers to 22 mm at the little finger. With a grip of one
   diameter, the fingers stop the pole before it has the pivot of the
   strokes (`grip::ski_pole_pivot`).
3. The strap is a band 16 mm wide on a loop. The loop goes from the grip,
   30 mm above the centre of the hand, round the back of the wrist. Its
   highest point is the strap attachment of the FIS rule.
4. The basket is a hub and a scoop to the rear, 34 mm long. The middle of
   the edge of the scoop is 26 mm above the tip (`POLE_BASKET_RISE`).
5. The tip is 1.5646 m below the centre of the hand. Thus the tip is
   85 % of the stature of the athlete below the strap attachment.

## What is not good

- The strap is rigid. It does not follow the wrist. The grip turns with
  the hand, thus the loop stays round the wrist; a strap that bends needs
  a bone of its own in the pose of each frame.
- The ski has no camber. In the double poling of the SkiErg the athlete
  stands on both skis, and with half of the weight on a classic ski the
  kick zone carries no load (Gear West, on fasterskier.com). The camber
  that remains is a few millimetres under the binding, less than a pixel
  at the chase camera.
- The binding is one generic shape. It has no moving part.
