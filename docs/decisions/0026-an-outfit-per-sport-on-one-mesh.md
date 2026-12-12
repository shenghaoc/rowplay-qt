# ADR 0026 — An outfit per sport on one mesh: outfit regions drawn with a role's material

Status: accepted.

## Context

The athlete wears the clothing of the sport:

- **RowErg:** a sleeveless tight suit that ends at mid-thigh.
- **SkiErg:** a cross-country race suit with long sleeves and full-length
  legs, thin gloves and a headband.
- **BikeErg:** a short-sleeved jersey and bib shorts that end above the
  knee. No helmet, because the BikeErg is indoors.

The athlete is one mesh. The garment edges are clean edge loops. The
active sport selects the material role of each region at run time.

Qt Quick 3D gives one material to a primitive. With one primitive for each
of the eight material roles (ADR 0021), a triangle has one role in all
sports.

## Decision

1. **The parts whose role changes with the sport are outfit regions.**
   There are eight: the upper sleeve (armhole to mid-biceps), the lower
   sleeve (to the wrist), the hand, the thigh (the leg hem of the rowing
   suit to above the knee), the band of that hem, the lower leg (to the
   shoe), and the headband on the brow and on the hair. The variants of
   `OutfitRegion` (`crates/rowplay-viewmodel/src/replay/outfit.rs`) name
   them.
2. **A region is one more GLB material and primitive of the mesh.** Its
   material is `athlete-region-<part>`. It comes after the eight roles in
   the slots of the source. The source, the exporter and the reader each
   require each role and each region one time. The skin has sixteen
   primitives. Each primitive has all corrective shapes, and one weight
   moves a shape on all of them.
3. **A region has no material at run time.** `build.rs` removes the
   material that balsam writes for a region. The entry of the region in
   the `materials` of the model selects a role material by the `sport`
   property of the component, which the scene binds to
   `Replay.sportIndex`. Thus a region gets the palette colour, the
   authored PBR values and the ghost opacity of its role. The eight role
   materials are the only materials of the athlete.
4. **Rust holds the table.** `OutfitRegion::role` gives the role of each
   region in each sport, and `build.rs` writes the selections from it.
   QML has no outfit rule. It supplies the index of the sport.

   | Region | RowErg | SkiErg | BikeErg |
   |---|---|---|---|
   | upper sleeve | skin | fabric | fabric |
   | lower sleeve | skin | fabric | skin |
   | hand | skin | shorts | skin |
   | thigh hem | trim | shorts | shorts |
   | thigh | skin | shorts | shorts |
   | lower leg | skin | shorts | skin |
   | headband, brow | skin | trim | skin |
   | headband, hair | hair | trim | hair |

5. **A garment is a role border on one continuous surface.** A region has
   no thickness and no inside. Thus no pose can show the inside of a
   garment.
6. **The ghost rule is by role, in each sport.** A region shows on the
   ghost as the role that the table gives for the active sport: shorts
   and trim at 45 % opacity, the other roles opaque. Thus the tights,
   gloves and headband of the SkiErg ghost are translucent, and the bare
   arms and legs of the RowErg and BikeErg ghosts are opaque.
7. **The colours are the role colours.** Sleeves are fabric. Tights and
   gloves are shorts. The headband is trim. The leg hem band is trim on
   the RowErg only, thus the bib shorts have no trim band.
8. **The saved source is the rower.** The slot of each region has a copy
   of the material of its RowErg role. Thus Blender shows the rowing suit,
   and the exporter and the look tool count a region as that part of the
   body.

## Consequences

- An outfit adds no triangles. The edge loops of the regions add 464
  triangles: the hem of the short sleeve (192) and the two edges of the
  headband (272). The wrist and the line above the knee are rings that
  the mesh has.
- The athlete, the ghost and the reflection each draw sixteen primitives.
  On macOS (Metal, Apple M5, Qt 6.12.1) the difference from eight
  primitives is less than 0.1 ms of GPU time a frame in each sport and
  tier, and the render thread does not change. Windows and Linux are not
  measured.
- A sport shows translucent regions on the ghost only where its garment
  is shorts or trim.
- A sport's outfit is one column of the table. A new outfit region is a
  slot in the source, a variant of `OutfitRegion` and an entry in `REGIONS`
  of the exporter, and an edge loop if the mesh has no ring there.
- The gate check of ADR 0025 is correct: the shoulder shapes move the
  upper sleeve, a primitive after the first.

## Rejected

- **Three meshes or three GLB files.** Three times the pack bytes, and
  three sets of corrective shapes to derive and review.
- **A material for each region.** Sixteen materials that repeat the
  colours and the ghost rule of the eight roles.
- **A mask in a vertex attribute or a texture, with a custom shader.** The
  athlete has no map (ADR 0021), and its materials are
  `PrincipledMaterial`s, thus Qt lighting, shadows and tonemapping apply
  to it as to the scene.
- **Shell geometry on the skin for sleeves and legs.** It adds triangles,
  an inside to hide in deep poses, and a second surface for the eight
  shapes.
