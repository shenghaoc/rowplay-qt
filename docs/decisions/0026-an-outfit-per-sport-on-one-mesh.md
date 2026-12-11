# ADR 0026 — An outfit per sport on one mesh: outfit regions drawn with a role's material

Status: accepted (2026-12-12, owner-directed). The regions, their table
and the binding are built. **Amends
[ADR 0025](0025-deformation-block-in-the-frame.md)**, decision 7: the skin
is sixteen primitives, not eight.

## Context

The athlete was dressed the same in every sport: a short-sleeved top and
shorts. The owner decided on 2026-12-12 that the athlete wears what the
sport is done in:

- **RowErg:** a sleeveless tight suit that ends at mid-thigh.
- **SkiErg:** a cross-country race suit with long sleeves and full-length
  legs, thin gloves and a headband.
- **BikeErg:** a short-sleeved jersey and bib shorts that end above the
  knee. No helmet: the BikeErg is ridden indoors.

The owner also set how: one mesh and no new geometry where possible, clean
edge loops at the garments' edges, and each region's material role chosen
at run time from the active sport. Three meshes were ruled out.

The athlete's contract stood in the way in one place. The skin was one
primitive for each of its eight material roles (ADR 0021, and ADR 0025's
decision 7), and Qt Quick 3D gives a primitive one material. A triangle
therefore had one role in every sport.

## Decision

1. **The parts whose role depends on the sport are outfit regions.** There
   are eight: the upper sleeve (armhole to mid-biceps), the lower sleeve
   (to the wrist), the hand, the thigh (the rowing suit's leg hem to above
   the knee), that hem's band, the lower leg (to the shoe), and the
   headband's parts on the brow and on the hair. `OUTFIT_REGIONS`
   (`crates/rowplay-viewmodel/src/replay/outfit.rs`) names them.
2. **A region is one more GLB material and primitive of the one mesh.**
   Its material is named `athlete-region-<part>` and comes after the eight
   roles in the source's slots. The source, the exporter and the reader
   each require all eight roles and all eight regions, each once. The
   skin is sixteen primitives. Every primitive still carries every
   corrective shape, and one weight still drives a shape on all of them.
3. **A region has no material at run time.** `build.rs` removes the
   material balsam writes for it and makes its entry in the model's
   `materials` a choice between role materials by the component's `sport`
   property, which the scene binds to `Replay.sportIndex`. A region so
   takes its role's colour from the palette, its authored PBR values and
   its ghost opacity. The eight role materials stay the athlete's only
   materials, and no role, theme key or tint is added.
4. **Rust holds the table.** `OutfitRegion::role` gives each region's role
   in each sport, and `build.rs` writes the choices from it. QML holds no
   outfit rule: it passes the sport's index.

   | region | RowErg | SkiErg | BikeErg |
   |---|---|---|---|
   | upper sleeve | skin | fabric | fabric |
   | lower sleeve | skin | fabric | skin |
   | hand | skin | shorts | skin |
   | thigh hem | trim | shorts | shorts |
   | thigh | skin | shorts | shorts |
   | lower leg | skin | shorts | skin |
   | headband, brow | skin | trim | skin |
   | headband, hair | hair | trim | hair |

5. **A garment is a role border on one continuous surface.** No region has
   thickness or an inside, so no pose can show the inside of a garment.
   The surface under a sleeve is the arm itself.
6. **The ghost's rule is by garment role, in every sport** (owner,
   2026-12-12). A region draws on the ghost as the role the table gives
   it in the active sport: shorts and trim at 45 % opacity, every other
   role opaque. No region and no sport has a ghost rule of its own. So the
   SkiErg ghost's tights, gloves and headband are translucent, as its
   shorts are, and the RowErg and BikeErg ghosts' bare arms and legs are
   opaque.
7. **The colours are the roles' colours** (owner, 2026-12-12). Sleeves are
   fabric; tights and gloves are shorts; the headband is trim. The rowing
   suit's leg hem band is trim on the RowErg only, so the bib shorts end
   with no trim band.
8. **The source as saved is the rower.** Each region's slot holds a copy of
   the material of its RowErg role, so Blender shows the rowing suit, and
   the exporter's regional counts and the look tool treat a region as
   that part of the body.

## Consequences

- An outfit costs no triangles of its own. The edge loops the regions
  need cost 464: the short sleeve's hem (192, a cut) and the headband's
  two edges (272, two cuts). The wrist and the line above the knee are
  rings the mesh already had. The gloves cost nothing, and the headband
  is the 272.
- The athlete draws sixteen primitives where it drew eight, and so do the
  ghost and the rowing water's reflection. The cost is below 0.1 ms of GPU
  time a frame, and the render thread does not change (table below).
- Each sport adds a translucent region on the ghost only where the
  sport's garment is shorts or trim (decision 6).

### The cost of sixteen primitives

macOS 27.2.1, Metal, Apple M5, Qt 6.12.1, a 1200 × 800 window at 2×,
2026-12-12. The replay bench on release builds with the test hooks, the
ghost loaded, 600 frames a tier after 120 frames of warm-up. The builds are
the commit before this ADR (eight primitives) and this ADR's commit
(sixteen). They ran interleaved in six rounds of alternating order. The
instrumentation is that of the levels-of-detail measurement
(`docs/qt-bridges-notes.md`), as a scratch patch that is not committed:
the GPU time is `renderStats.lastCompletedGpuTime` with `QSG_RHI_PROFILE=1`.
The render thread is the scene's `renderStats.renderTime`, plus the
reflection view's on the RowErg above Low. The frame time itself stays at
the display's 8.0 ms interval (120 Hz) even with `QSG_NO_VSYNC=1`, so it
cannot show a difference. Each figure is the median over the six rounds of
each run's median, in ms. The last column is the median, over the rounds,
of the per-round difference, with its range in brackets.

| Sport, tier | GPU, 8 | GPU, 16 | GPU difference | Render thread, 8 | Render thread, 16 | Render-thread difference |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| RowErg, Low | 4.44 | 4.40 | −0.01 [−0.24, +0.15] | 0.93 | 0.94 | +0.00 [−0.03, +0.37] |
| RowErg, Medium | 4.52 | 4.51 | −0.04 [−0.63, +0.60] | 1.99 | 1.96 | +0.05 [−0.12, +0.21] |
| RowErg, High | 4.88 | 4.82 | −0.08 [−0.25, +2.89] | 1.77 | 1.86 | +0.11 [−0.15, +4.15] |
| RowErg, Ultra | 4.76 | 4.85 | +0.04 [−0.12, +0.24] | 1.98 | 1.70 | −0.08 [−0.41, +0.12] |
| SkiErg, Low | 4.00 | 4.02 | +0.02 [+0.01, +0.03] | 0.86 | 0.87 | +0.00 [−0.01, +0.06] |
| SkiErg, Medium | 4.44 | 4.46 | +0.02 [+0.01, +0.03] | 0.82 | 0.86 | +0.05 [−0.06, +0.24] |
| SkiErg, High | 4.37 | 4.45 | +0.09 [−0.09, +0.37] | 0.56 | 0.57 | +0.01 [−0.08, +0.03] |
| SkiErg, Ultra | 4.38 | 4.39 | +0.02 [−0.21, +0.30] | 0.59 | 0.61 | +0.01 [−0.05, +0.05] |
| BikeErg, Low | 4.08 | 4.12 | +0.03 [+0.03, +0.04] | 0.93 | 0.96 | +0.02 [−0.10, +0.07] |
| BikeErg, Medium | 4.18 | 4.21 | +0.03 [+0.03, +0.04] | 1.00 | 0.99 | −0.00 [−0.09, +0.12] |
| BikeErg, High | 4.47 | 4.65 | +0.05 [+0.02, +0.43] | 0.67 | 0.62 | −0.05 [−0.11, +0.01] |
| BikeErg, Ultra | 4.55 | 4.69 | +0.12 [−0.13, +2.93] | 0.66 | 0.67 | −0.01 [−0.06, +5.29] |

- At Low and Medium on the SkiErg and the BikeErg, sixteen primitives cost
  0.01 to 0.04 ms of GPU time in every round. Elsewhere the rounds differ
  by more than that, and the medians stay within ±0.12 ms.
- Two runs with sixteen primitives stalled once (RowErg High in round 1,
  BikeErg Ultra in round 4): in that run alone the GPU time rose by 2.9 ms
  and the render thread by 4 to 5 ms. A web browser played video during
  the series, so the machine was not idle. The medians keep these runs out.
- At this light load the GPU may run at a lower clock, so a GPU time here
  is not the same as the time at full load. Windows and Linux have not
  been measured.
- A sport's outfit is one line of the table. A fourth outfit region is a
  slot in the source, an entry in `OUTFIT_REGIONS` and in the exporter's
  `REGIONS`, and an edge loop if the mesh has no ring there.
- ADR 0025's gate check holds again as first written: the shoulder shapes
  move the upper sleeve, a primitive past the first.

## Rejected

- **Three meshes, or three GLBs.** Three times the pack bytes and three
  sets of corrective shapes to derive and review, for a difference of
  role.
- **A material for each region.** Sixteen materials whose colours and
  ghost rule would repeat the eight roles'. The role materials are bound
  once.
- **A mask in a vertex attribute or a texture, read by a custom shader.**
  The athlete may carry no map (ADR 0021), and its materials are
  `PrincipledMaterial`s so that Qt's lighting, shadows and tonemapping
  treat it as the rest of the scene.
- **Shell geometry over the skin for sleeves and legs.** New triangles,
  an inside to hide in deep poses, and a second surface for the eight
  shapes to keep in step.
