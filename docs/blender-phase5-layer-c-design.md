# Blender Phase 5: Layer C design

Status: **decided by the owner on 2026-12-08, as recorded here. Step A,
the digit flesh, step A2, the grip surfaces measured on the drawn
equipment, of step B the RowErg thumb's opposition and the BikeErg
forearm, and of step C the pole's length are implemented
([§ 2](#2-digit-flesh-a), [§ 2b](#2b-grip-surfaces-a2),
[§ 3](#rowerg-the-thumbs-opposition-from-the-hand),
[§ 3](#bikeerg-the-hood-and-the-forearm), [§ 1](#the-decided-law));
nothing else is. The BikeErg
thumb's seat is open ([§ 3](#bikeerg-the-thumb-open)). A2's skin evidence is
captured, and its acceptance does not hold: the helper counts and the skin
still disagree on every sport, at the thumbs and at five other pairs of
digits ([§ 2b](#acceptance-not-met)).** One decision left
open here has since been
taken: the frame grows for corrective shapes and shoulder helpers
([ADR 0025](decisions/0025-deformation-block-in-the-frame.md), accepted). The
shapes, the helper joints and their drivers are built
([rebuild record](blender-phase5-athlete-rebuild.md#narrowed-weights-shoulder-helpers-and-corrective-shapes)).

Layer C is the contact calibration of the athlete of ADR 0021, posed as ADR
0022 decides. Its open items are the
[Layer C list](blender-phase5-athlete-rebuild.md#layer-c) of the rebuild
record. This document records how each is to be closed: what was measured,
what the owner decided from it, and the order of work.

Every measured figure is from 2026-12-08, before the decisions:

- the body solver's dense sweep (`cargo run -p rowplay-viewmodel --example
  contact_probe -- --dense`: 2,000 steps per sport, every joint's local
  transform, the wrists' metrics and the grip closure's report);
- forward kinematics over those locals with the GLB's rest pose;
- the skin of the `.blend`'s export against its bones, in the rest pose.

The scripts were scratch and are not kept. Each measurement becomes a test
in `athlete_checks.rs` or `athlete_body.rs` when its item is built. Figures
are truncated, never rounded up. rowplay's source was read for intent and
never run (ADR 0020). No figure here is new since the decisions: where a
decision needs one that does not exist yet, this document says it is
measured when built.

## Sources for the decisions

The decisions on the SkiErg pull and the pole rest on these. Each was read
on 2026-12-08 unless noted, and is linked again where a figure from it is
stated.

- Concept2, [SkiErg technique](https://www.concept2.com/training/skierg-technique),
  and its two blog posts on the same subject,
  [SkiErg technique](https://www.concept2.com/blog/skierg-technique) (2018)
  and [part two](https://www.concept2.com/blog/skierg-technique-part-two)
  (2016).
- Concept2, [5 common errors on the SkiErg](https://www.concept2.com/blog/5-common-errors-on-the-skierg)
  (2019).
- FIS, *International Ski Competition Rules, Book II: Cross-Country*,
  [October 2026 edition](https://assets.fis-ski.com/f/252177/x/8d80ac5c93/icr-crosscountry-2025_clean.pdf)
  (from the [FIS document library](https://www.fis-ski.com/inside-fis/document-library/cross-country-documents)).
  The classical pole-length rule is article 343.8.1 in that edition and in
  the FIS guideline of 2016. The decision cites it as 343.8.2, which is how
  Torvik et al. cite it; it is the same rule.
- Torvik, van den Tillaar and Sandbakk (2021), "Choice of pole and ski
  lengths among elite cross-country skiers: the influence of sex and
  performance level", *Frontiers in Sports and Active Living* 3:654864,
  [doi:10.3389/fspor.2021.654864](https://doi.org/10.3389/fspor.2021.654864).
- Carlsen, Rud, Myklebust and Losnegard (2018), "Pole lengths influence
  O2-cost during double poling in highly trained cross-country skiers",
  *European Journal of Applied Physiology* 118:271–281,
  [doi:10.1007/s00421-017-3767-x](https://doi.org/10.1007/s00421-017-3767-x).
  It is the owner's source. It could not be opened while this was written
  (the publisher asked for a sign-in), so no figure here is taken from it.

## Summary

Three findings changed what Layer C is.

1. **The SkiErg hand circles the shoulder once a cycle**, over the top on
   the drive and underneath on the recovery. The twist the hand asks of the
   forearm therefore winds a full turn per cycle, and no division of that
   twist between wrist, forearm and humerus is continuous. This is the
   cause of the arm's roll flips, of the forearm roll past its range, and
   of most SkiErg wrist figures. It comes from the law the port took from
   the web: a pole whose tip stays planted, and a hand solved onto it.
2. **The fingers sink because the closure's flesh is 0.9 mm and the
   athlete's is 8 to 15 mm.** That is a calibration of the closure against
   the mesh, and it was meant to make the helper counts mean what the skin
   does. Step A built it, and on its own it does not: the fingers sink much
   less, but the closure seats the same digits as before, so the gate's
   counts did not move, and they still disagree with the skin's, now
   because digits the closure seats stand off the equipment.
   [§ 2](#2-digit-flesh-a) traces each gap. Most come from the closure's
   surfaces, which were the web's radii and not the drawn equipment, so
   step A2 measured the drawn surfaces and gave them to the closure
   ([§ 2b](#2b-grip-surfaces-a2)). The closure now seats the four fingers
   of each hand on every sport and no thumb, each seated finger within
   1.76 mm of its surface. The skin, captured since, does not agree on
   any sport ([§ 2b](#acceptance-not-met)): besides the thumbs, the BikeErg
   ring fingers and pinkies stand 2.4 to 2.8 mm off the hood, and the
   RowErg pinkies, the SkiErg pinkies and the SkiErg right index leave the
   grip by 2.0 to 4.0 mm in one sample each. The RowErg thumb is B's, and
   built: its opposition is derived from the athlete's hand, which seats
   both thumbs (10/10). The BikeErg thumb is an open item
   ([§ 3](#bikeerg-the-thumb-open)). The SkiErg thumb's seat, the BikeErg wrap's band, the skin
   over the flexed end joints and the digits at the hand's ends, where the
   equipment moves in the hand, are not yet any step's.
3. **The thumbs fail for three different reasons**, one per sport: the
   SkiErg thumb is laid along a pole that ends below it, the RowErg thumb
   starts inside the handle's end, and the BikeErg thumb is held at its tip
   only.

What the owner decided, in the order of work:

| | Item | Frame | Decision (2026-12-08) |
| --- | --- | --- | --- |
| A | Digit flesh measured on the mesh | none | go ahead |
| A2 | The grip surfaces measured on the drawn equipment: the RowErg handle, the SkiErg grip with its real top, and the BikeErg hood under each finger | none | go ahead, after A: B's measurements, taken first as a step of their own |
| B | Thumbs: the RowErg thumb's opposition from the hand (the anchor stays the web's), the BikeErg thumb (open: [§ 3](#bikeerg-the-thumb-open)); the SkiErg thumb's seat left B on 2026-12-08 ([§ 3](#skierg-pointing-up-the-pole-past-the-grips-real-top)). With them, the forearm squared from the hood's contact axis (the hood's measurement is A2) | none | go ahead, after A2 |
| C | The SkiErg pull follows the hand's arc, the pole follows the hand, and the pole is 83 % of stature | none | decided; a recorded divergence from the web |
| D | A rotation-continuity test for the arms | none | go ahead; lands with C |
| F1 | The clavicle takes about one third of the arm's swing | none | accepted; amends ADR 0022's solver law |
| F2 | Corrective shapes for what compression remains | +16 floats, with the shoulder helpers | the frame's slots decided in ADR 0025, which supersedes the draft ADR 0023; the shapes are built |
| E | Hand opening and the SkiErg strap release | none | dropped: the hand stays closed on the pole |

The order is A → A2 → B → C with D → F1 → F2, and F2 only if it is still
needed.

## 1. The SkiErg pull

### What was found: the pull winds the arm

The SkiErg's landmarks today, by step of the 2,000: full plant until 490
(cycle 0.245), the release ramp to pole-off at 580 (0.29), flight until
1880 (0.94), then the pre-plant ramp back to full plant at 2,000.

**The hand goes over the shoulder.** In the chest's own frame, the right
wrist from the shoulder, in metres (side, up the trunk, forward):

| Step | Phase | Wrist from shoulder | Upper arm above the chest's horizontal |
| ---: | --- | --- | ---: |
| 0 | plant | 0.10, 0.24, 0.41 | 4.8° |
| 300 | pull | 0.02, 0.33, 0.26 | 70.6° |
| 400 | pull | −0.09, 0.23, −0.14 | 6.4° |
| 500 | release starts | −0.02, −0.18, −0.51 | −20.7° |
| 560 | release ramp | 0.11, −0.42, −0.17 | −36.3° |
| 1100 | recovery | 0.09, −0.24, 0.04 | −41.2° |
| 1400 | recovery | 0.13, 0.01, 0.26 | −50.5° |
| 1700 | reach | 0.09, 0.33, 0.42 | 30.5° |

The shoulder-to-wrist chord turns about the body's side axis by exactly one
turn per cycle (+1.00, both arms, in the world and in the chest's frame).
The RowErg's and the BikeErg's turn by zero. A skier's hand comes down in
front of the chest and returns the way it came. This one passes above the
shoulder joint at step 400, with the elbow straight behind, and comes back
underneath. The pull and release rows of the SkiErg panel (a removed
`blender055` capture; its manifest still pins it) showed it: the
hands at the ears with the elbows up, then the arms behind the back.

**Why.** The web authors a hand path that does not wind: `skiPreferredHand`
is an arc about the shoulder from 32° above the horizontal in front, down
through the front and straight down, to 24° behind that. The solved hand is
not on it. While the pole is planted, its tip stays where it was planted in
the rig's frame (0.24 m ahead, `setPlantTipWorld`), the pole is rigid and
1.37 m long, and the grip is solved onto the pole's sphere about that tip
(`solveRigidContactPoint3D`). The web's own comment calls the arc a seed
that the planted pole overrides. The hand is 1.387 m high at the plant,
almost directly above the tip, and stays between 1.36 and 1.39 m until step
400 while it moves 0.39 m back and the shoulders drop under it. It can only
come down by going far behind the tip: 1.21 m high and about 0.63 m behind
it at step 490. That is the web's law, read from its source and ported
faithfully (`rig_pose.rs`, `pose.rs`, `ski_arm`); whether the web's own arm
rolls on screen was not run.

**What it does to the arm.**

- The twist the hand asks of the forearm, measured as the hand's curl axis
  against the elbow's hinge about the forearm, winds one full turn per
  cycle (+1.00 left, −1.00 right) and spans 436.7° unwrapped. 292° of that
  falls between steps 0 and 500, with the pole planted. The RowErg's spans
  74.3° and the BikeErg's 4.0°, with no winding.
- A twist that winds cannot be divided continuously. The wrist keeps ±30°
  and the forearm takes the rest, half of which goes to the humerus
  (`share_ski_pronation`). Half of an angle is not defined on a circle: when
  the asked twist crosses ±180° the forearm's ±150° changes sign, so the
  humerus's ±75° flips by 150° and the forearm by 60°. Those are the
  measured one-step turns (143.8° to 151.0°, and 60.0° to 69.6°), at the
  three crossings on each arm. Any continuous division must give one bone
  the whole 180° at the crossing. One such division was worked through: the
  wrist's and the humerus's shares fall to zero toward the seam and the
  forearm takes up to 180° alone. It is continuous, and it turns the
  forearm past 150° through steps 353 to 530 instead of flipping the
  shoulder at three. It moves the defect, so it is not taken.
- The angle between the forearm and the gripped axis runs from 10.3° to
  175.8° on the SkiErg, outside 45° to 135° on 1,329 of 2,000 steps. The
  RowErg's runs from 65.2° to 106.8° and the BikeErg's from 57.0° to 60.4°.
  A fist holds a rod near square to the forearm, and the wrist's deviation
  is that angle's distance from square: the RowErg's 24.82° and 16.77°, the
  BikeErg's 32.95°, and the SkiErg's 79.74° and 85.82° are each that
  distance, to a tenth of a degree. By phase, on the SkiErg:

  | Phase | Steps | Outside 45° to 135° | Range |
  | --- | --- | ---: | --- |
  | Planted | 0 to 490 | 292 of 490 | 22° to 87° |
  | Release ramp | 490 to 580 | 57 of 90 | 33° to 147° |
  | Flight | 580 to 1880 | 860 of 1,300 | 10° to 176° |
  | Pre-plant | 1880 to 2,000 | 120 of 120 | 27° to 42° |

  At the plant the forearm points about 54° upward at the top of a pole
  that is within about 12° of vertical: the athlete reaches up to it.

**The release ramp is a loop with a high gain.** Steps 532 to 560 are
inside the release ramp, where the tip is still partly held at the plant.
The grip there is a fixed point of a loop: the grip's position sets the
pole's direction, that sets the hand's orientation, and the fist's channel
in that orientation moves the grip (`ski_arm`, step 3). Where the arm and
the pole are nearly in line the loop's gain is highest: the solver's own
comment records nine millimetres of grip for each millimetre of reach.
Today the forearm already turns 12.9° to 16.5° a step at 532 to 535, the
wrist moves 11.2 mm in one step at 530, and the hand turns 7.3° to 7.5° a
step at 523 to 525 and 533 to 535. That is why a release tried earlier had
to jump there, and why nothing that keeps the planted tip is tuned further.

### The decided law

**Not built.** Decisions 1 and 2 below are not built: the push built
under them released at step 175 of 2,000. The SkiErg is posed from
[keyframed reference strokes](blender-phase5-reference-motion.md) instead,
which keep the tip planted through the contact. Decision 3, the pole's
length, is built and stays.

Three decisions, all the owner's (2026-12-08). Together they replace the
web's law for the SkiErg arm and pole, and they are a recorded divergence
([source map](source-map.md#divergences-recorded-by-the-rust-port)).

**1. The pull follows the hand's arc, not the planted tip.**

- **Top.** The hands are slightly above eye level, in front, with the
  elbows bent about 90°. That is
  [Concept2's start position](https://www.concept2.com/training/skierg-technique).
  It is not a straight-armed reach overhead: reaching too high is the first
  of Concept2's
  [five common errors](https://www.concept2.com/blog/5-common-errors-on-the-skierg).
- **Drive.** The arms swing down beside the body with the elbow bend held,
  the handles passing close to the face, the trunk leading. Concept2's
  technique page has the core and trunk start the drive with the arms
  following, and its errors page asks for the arms to stay bent. The pages
  read here give no distance from the face; that part is the owner's.
- **Finish.** The hands are beside the thighs, just behind the hips. The
  arms are long but not locked, the wrists near neutral, the thumbs aiming
  at the thighs. Concept2's technique page puts the handles alongside the
  thighs, with the arms not fully extended, the wrists unbent and the
  thumbs toward the thighs. Its errors page names pulling further back a
  fault, so "just behind" is a small margin, and its bound is stated with
  the test.
- **Recovery.** The hands go back up the same arc.
- The shoulder-to-wrist chord swings back and forth and never winds. The
  elbow never goes behind or above the head.

The web's `skiPreferredHand` is the starting point: it is already an arc
that does not wind. Its ends move to the decision's top and finish, the
elbow bend is held where the web's arc lets the arm straighten, and the
recovery retraces the drive, where the web authors a separate return. How
much of the web's arc survives is settled when it is built.

**2. The pole follows the hand.**

- The tip is derived: the point on the snow one pole length from the hand,
  behind it, in the plane of the arm's swing. With the hand at height *h*
  above the snow and a pole of length *L*, that is √(*L*² − *h*²) behind
  the hand.
- Contact begins when the descending hand brings the tip to the snow, and
  ends at the finish. Both are functions of the step alone, so rule 1 of
  ADR 0022 holds.
- The tip moves back relative to the skier as the hand comes down. Over the
  snow the skier moves forward, so the tip may slip in the world. That slip
  is measured over the dense sweep and reported with the pull. It is not
  tuned away. No figure for it exists yet. (The web's comments record why
  it planted the tip: a tip that retreated with the distance travelled slid
  its basket about 2 m a pull.)
- The planted-tip law goes: `setPlantTipWorld`'s port, the tip fixed in the
  rig's frame while planted, and the hand solved onto the pole's sphere
  about it. What else of the closure leaves with it (the release ramp, the
  floor after the release, the reach passes) is settled when built, by what
  the arc still needs.

The arc is the grip's: the centre of the fist's channel, as the web's
preferred hand is. Then the chain runs one way and has no loop: the grip,
the tip, the pole's direction, the hand's frame, the wrist, the arm.

**3. The pole is 83 % of stature.**

- 83 % is the cap for classical technique in the
  [FIS rules](https://assets.fis-ski.com/f/252177/x/8d80ac5c93/icr-crosscountry-2025_clean.pdf)
  (article 343.8.1; see [Sources](#sources-for-the-decisions) for the
  number). It is inside the 82 to 85 % that classic skiers use, the range
  the owner takes from Torvik et al. and Carlsen et al.
  [Torvik et al.](https://doi.org/10.3389/fspor.2021.654864) report 83.9 %
  ± 0.9 for the classic poles of 123 elite skiers.
- **Built.** For this athlete's 1.876 m (the rest mesh, hair included)
  83 % is 1.557 m, against the web's 1.37 m, which is 73 %.
- FIS measures the pole from its tip to the strap's highest attachment.
  On the drawn pole that is the top of the strap ring, 7.53 mm below the
  centre of the hand's channel, where the solver holds the pole. So the
  solver's length, tip to channel centre, is 1.557 + 0.0075 = 1.5646 m
  (`ski_equipment::POLE_LENGTH`; `pose::geometry::SKI_POLE_LENGTH` is the
  same constant, so the two cannot differ). FIS measures stature with
  boots on; the athlete's stature here is the rest mesh's, sole to hair.
  `the_skierg_pole_is_83_percent_of_stature` (`athlete_body.rs`) measures
  both on the drawn assets and pins them.
- The drawn pole is authored at that length (Blender Phase 6,
  `assets/replay/authored/ski-pole.glb` from `tools/blender/ski_pole.py`).
  It keeps the V3 pack's three leaves, their names and roles, and the grip
  at the size the scene drew it, strap ring included; the shaft ends at the
  solver's tip and the basket's plate sits `ski_equipment::POLE_BASKET_RISE`
  (26 mm) above it, where the solver puts the basket. The scene draws each
  leaf at the pole's root, unscaled. `ski_pole::validate_ski_pole`
  (`build.rs`) and `the_skierg_pole_is_83_percent_of_stature` check that
  the drawn tip, strap top and basket agree with the solver's to 1 µm.
- **Open:** the strap ring the length is measured to lies inside the grip
  body, 40.5 mm below the grip's top, where a real strap leaves the grip.
  Moving it there would shorten the solver's pole by about 40.5 mm and
  change the pull; it is not done
  ([#259](https://github.com/shenghaoc/rowplay-qt/issues/259), "Known departures").

The replay's state, the stroke's timing and the frame are untouched. The
law changes where the arm and the pole are within the cycle, and nothing
else.

### Acceptance

Measured over the dense sweep, on both arms. None of it is fitted, and none
of it has been measured: the law is not built.

- The shoulder-to-wrist chord does not wind: its turn about the body's side
  axis over a cycle is zero, as the RowErg's and the BikeErg's is.
- The twist asked of the forearm never crosses the seam at ±180°. It is
  measured on every step of the dense sweep, and on none does it reach or
  pass ±180°, so the wrist's and the humerus's shares never meet the seam.
  Its margin from the seam is reported when the pull is built; none is
  stated now. The twist's span does not show this: a twist that runs from
  170° to 190° spans 20° and crosses the seam.
- The angle between the forearm and the pole stays within 45° to 135° while
  the pole is in contact.
- The top and the bottom of the hand's path match decision 1, measured in
  the chest's frame like the table above: at the top the wrist is in front
  of the shoulder and slightly above the eye line with the elbow bent about
  90°; at the finish it is beside the thigh, just behind the hip joint,
  with the elbow short of straight; and on no step is the elbow behind or
  above the head. The eye line and the hip are measured on the mesh, and
  the bounds for "slightly", "about" and "just" are stated with the test.
- [The rotation-continuity test](#the-rotation-continuity-test-d) passes.
  It is the separate check for jumps: the seam criterion above does not
  stand in for it, nor it for the seam.

The slip of the tip in the world is reported beside these. It is a
measurement, not a pass or a fail.

### What the decisions leave to the build

- **The pole off the snow.** The decisions place the tip in contact. From
  the finish back to the next contact the pole is still in the closed hand
  ([section 4](#4-the-hand-stays-closed)), so its attitude there has to be
  stated: continuous with the contact's at both ends, in the plane of the
  arm's swing, with the tip behind the hand. It also sets the step at which
  the descending tip meets the snow. It is proposed with the built pull,
  judged by the same forearm-to-pole window, and shown to the owner.
- **The flight's wrist figures.** The flexion of 53.91° (step 1286), the
  ulnar deviation of 79.74° (step 1399) and the radial deviation of 85.82°
  (step 627) are all off the snow today, where the pole is 10° to 176° from
  the forearm. They follow from the item above and are measured again with
  it.
- **ADR 0022.** Its item 6 describes the web's closure with a planted tip.
  It is amended when the pull lands, not before: until then it describes
  the solver as built.

### The arm solver the pull is built on (2026-12-09)

`rowplay_core::replay::arm_ik` solves one arm analytically, after Tolani,
Goswami and Badler (*Graphical Models* 62(5), 2000, 353–388), with the
feasible swivel intervals inside the joint limits after Kallmann (*Computer
Animation and Virtual Worlds* 19(2), 2008, 79–91). The SkiErg's
reference strokes solve their arms with it; the RowErg and the BikeErg
move onto it next.

- **The closed form.** The elbow's flexion follows from the shoulder–wrist
  distance alone. The elbow lies on a circle about that line, and the swivel
  angle places it there: 0 is the elbow's lowest point, and for a forward
  reach a positive swivel raises it outward. The elbow bends on the plane's
  normal, so it stays on its hinge: the ISB carrying angle reads 0.
- **Hard limits.** A swivel is feasible when every ranged joint is inside its
  published range in the ISB convention (`joint_angles`):
  - shoulder axial rotation, where the shoulder is read (20° to 160° of
    elevation);
  - elbow flexion;
  - the elbow's sideways bend, within the carrying angle's upper end (15°;
    Alsubael and Hegazy 2010, as Umur and Surucu 2022 cite it);
  - forearm pronation;
  - wrist flexion and deviation.

  A goal with no feasible swivel is `Infeasible`, naming the limit that
  binds. So is a wrist beyond reach, or one that needs the elbow past its
  range. The solver never returns a pose past a range.
- **The intervals.** Each ranged angle meets a range's end where a
  trigonometric polynomial of the swivel vanishes: first order for the
  shoulder's rotation, the elevations it is read between and the wrist's
  flexion, second order for the forearm's pronation and the wrist's
  deviation (the derivation is in the module's docs). First-order roots are
  closed form, φ = δ ± acos(−k / R). Second-order roots are isolated by
  halving the circle until a bound on the second derivative shows that a
  piece holds no root or is monotone, and found by bracketed Newton steps.
  The roots cut the circle into arcs, and one evaluation decides each arc.
  A quartic in tan(φ/2), solved by Ferrari's method, was used first: it lost
  roots near ±180°, where it is ill-conditioned, so goals read as infeasible
  or reported swivels past a range (found 2026-12-10). Unit tests check
  every limit's crossings against a bisected re-read of the angle, and the
  intervals against a sweep of 23,000 goals. A solve costs about 10 µs
  (the nearest swivel) to 21 µs (least strain) in a release build on an
  Apple M5, over 200 forward reaches; the quartic took 6 to 17 µs, and
  bracketing the ends on 720 samples about 155 µs.
- **The choice.** It is either the feasible swivel nearest a preferred one
  (Kallmann) or the one whose worst joint is furthest inside its range
  (`strain`). The solve has no state: no warm start and no iteration on the
  pose.

### The rotation-continuity test (D)

`nothing_jumps_between_steps` bounds positions, and the roll flips move the
joints by millimetres, so it passes. Its companion bounds each frame
joint's world rotation between neighbouring steps, over the dense sweep, on
all three sports. Today's largest legitimate turns are 16.5° (the SkiErg
forearm) and 7.5° (the hand); the flips are 143.8° to 151.0° and 60.0° to
69.6°. A bound of 25° separates them. It fails today on the SkiErg, so it
lands with the pull, not before it with an exception.

## 2. Digit flesh (A)

The closure holds each digit's bone points (its joint centres and its tip)
at the grip's radius plus a flesh allowance. The allowance is 0.9 mm
(`DEFAULT_DIGIT_FLESH`, the web hero's envelope) and 9.5 mm under a thumb
on a flat end. The athlete's own flesh, from each bone's axis to the skin
on the palm side, in the rest pose:

| Digit | At the middle joint | At the end joint | Under the pad |
| --- | ---: | ---: | ---: |
| Thumb | 13.8 to 15.9 mm (both joints) | | 12.8 to 13.1 mm |
| Index | 12.0 mm | 9.3 mm | 11.6 mm |
| Middle | 11.1 mm | 9.1 mm | 13.2 mm |
| Ring | 11.2 mm | 8.3 mm | 12.2 mm |
| Pinky | 9.0 mm | 8.8 mm | 10.6 mm |

So a helper the closure reports as seated has its skin 8 to 15 mm inside
the surface. That is what Layer B measured: fingers 15.1 mm inside the
RowErg handle and 15.9 mm inside the SkiErg grip, and thumbs 17.8 to
20.5 mm inside. It is also why the gate's helper count and the skin's count
disagree in both directions (RowErg 8/10 against 10/10, SkiErg 10/10
against 8/10, BikeErg 10/10 against 6/10).

**Decided: go ahead.** The export measures the flesh at each digit's
stations on the mesh and writes it beside the hand's axes it already
measures there. The closure takes each station's own value
(`finger_flesh` and `thumb_flesh` exist as options and are unset), less a
small, stated compression for skin pressed on a grip. Nothing is fitted:
the values are the mesh's.

**What follows from it.** The digits close less, and the skin sits on the
grips instead of inside them. What changes is the closure's own: its
reports, its pass counts (the digits it seats), and the gate's helper
counts taken from them, which are then the skin's.

What does not change: the fist's channel, and so the hand targets, the
arms' solve and the wrists' pinned figures. The channel's centre is the
palm contact plus the seat's flesh plus the grip's radius
(`HandFrame::channel_centre`, `rowplay-core`'s `hand_grip.rs`);
`finger_flesh` and `thumb_flesh` enter only the closure of the digits. The
SkiErg arm closure's passes (ADR 0022) follow the channel, so they stay as
well.

No architecture changes and the frame does not grow. This is first because
every skin-contact figure after it is measured against it.

**Status: implemented (2026-12-08).** As decided, with two departures
from the text above. The owner dropped the compression: the closure seats
the measured skin exactly on the surface. And the flesh in the hand joints' glTF
`extras` is the export's own measurement, not this section's scratch figures: from the
bone's axis along its palm side to the skin of the digit's own faces, at
the head of the intermediate and distal bones, and the fullest of 65
points along the distal bone for the pad. It runs from 6.97 mm (the right
pinky's end joint) to 12.90 mm (the left thumb's pad): the joints read
about 1 to 4 mm thinner than the table above, and the pads up to 2 mm
thinner (the middle finger's). What it did:

- The fingers sink much less. At the RowErg's and the SkiErg's phases they
  touch the drawn equipment and lie 2 to 5 mm inside the grip's cylinder,
  where they lay 12 to 15 mm inside (deepest over the samples: RowErg
  15.1 → 8.5 mm, SkiErg 15.9 → 15.8 mm at the release, BikeErg 4.2 mm
  inside → 1.7 mm outside).
- The closure seats the same digits (RowErg 8/10, SkiErg and BikeErg
  10/10), so the gate's counts did not change. They still disagree with
  the skin's (digits within 2 mm in every sample: 10/10 → 8/10, 8/10 →
  4/10, 6/10 → 2/10), now because digits the closure seats stand off: the
  BikeErg ring finger and pinky (11.7 and 25.8 mm, the hood under them,
  measured in [A2](#2b-grip-surfaces-a2)), its index and middle (2.3 and 2.2 mm, the wrap search's 4 mm band),
  the RowErg pinky at the catch (5.2 mm) and the SkiErg index at the
  release (5.6 mm), where the equipment moves in the hand between samples.
- The SkiErg thumb's derived opposition moved from −0.674 and −0.670 rad to
  −0.7871 and −0.7837 rad (truncated), and its skin is further off the pole (to
  30.7 mm, from 26.3 mm), which B owns.
- No compression is proposed: none of the gaps is flesh standing proud of
  a grip, and seated digits are still inside the cylinder.

The channel, the hand targets, the arms' solve, the SkiErg arm closure's
passes and the wrists' pinned figures are unchanged, bit for bit. The
figures are the [rebuild record's Layer C](blender-phase5-athlete-rebuild.md#layer-c).

## 2b. Grip surfaces (A2)

### What was found: the closure held the web's grips

The closure closed each hand on the web's surface, not on the equipment
this app draws: a cylinder about the hand's channel axis, with no end, of
the radius the web's renderer draws (`gripContractFor`: 23 mm for the
RowErg handle, 16 mm for the SkiErg pole and 18 mm for the BikeErg hood).
After step A that was most of what was left between the helper counts and
the skin:

- Seated fingers lay 2 to 5 mm inside the drawn RowErg and SkiErg grips.
- The drawn hood lies well inside the 18 mm cylinder under the ring finger
  and pinky, which stood 11.7 and 25.8 mm off it.
- The SkiErg grip's top, 33 mm above the channel centre, was read from the
  leaf fit's constants and had never been measured on the mesh, and the
  closure's pole had no top at all.

**Decided (2026-12-08): measure each surface the closure holds on the
drawn mesh, in the closure's own frame, and give the closure those
surfaces.** A cylinder where the drawn section is round to within the 2 mm
of the acceptance, a stated shape where it is not. The measurement is
derived from the assets and rerunnable, with no radius set by hand and no
compression allowance. The SkiErg grip gets its real top. The thumb is not
seated on it: laid toward the handle end, it reaches past that top
([§ 3](#skierg-pointing-up-the-pole-past-the-grips-real-top)).

### How it is measured

In Rust, from the GLBs the scene draws (`replay::grip_surface`, with the
view-model's GLB reader): the RowErg grip from the authored shell, and the
SkiErg grip and the BikeErg hoods from the V3 rig pack, the SkiErg grip
fitted along its pole as the scene fits it. `build.rs` measures them on
every build that reads those files and embeds the result beside the
athlete, so the app needs no measurement at start-up.

Rust and not the Blender export, because:

- The closure's frame is the body solver's: the equipment frames the hand
  targets are placed in, the SkiErg leaf fit and the hand frame from the
  athlete's contract all live in the view-model. Blender would have to
  rebuild them.
- The surfaces then follow the drawn equipment without Blender. A
  redrawn mesh is re-measured on the next build, and one the measurement
  cannot take fails the build, naming its sport and node: one that is not
  round where it must be, or whose seat radius does not settle. Phase 6 (#230)
  keeps the rowing handle's radius and length.
- `the_measured_grips_are_pinned` fails on any change to a measured
  figure, and on any change of a micrometre or more to a station or an
  outline point the closure reads (a fingerprint of the closure's
  geometry, beside the readable summary). It names the example that prints them (`cargo run -p
  rowplay-viewmodel --example grip_surfaces`), so the change
  is re-measured and re-judged, not absorbed.

In each hand's closure frame the axis is the line through its hand
target along the equipment's thumb-ward shaft. The mesh is cut across the
axis at stations no more than 1 mm apart, and each cut's outline is read
from the axis along 360 rays. The held part is the drawn parts whose cut at
the hand target goes round the axis, and its length is the surface's. Open
parts are closed across their rims, and an outline is the union of the
parts' cuts, since the hood is drawn as three overlapping parts. A
surface round at every station, to within 2 mm, is a surface of
revolution of each station's midrange, capped at the held part's ends,
whatever its radius does: the SkiErg grip keeps its top even if it were
redrawn with one radius. The RowErg handle is the one cylinder: round and
of one radius, to within 2 mm, it is a cylinder of its midrange radius
with no end, as the web's, and its end is the web's 0.04 m stop that its
thumb presses (`thumb_end_axial`). Anything else is the drawn outlines
themselves, which only the BikeErg may take: its hand keeps one roll about
the hood, where the RowErg's and the SkiErg's wrists turn the hand about
its equipment from step to step. The test
`a_digit_seated_on_the_model_touches_the_drawn_grip` measures each model
against the drawn triangles wherever the model lies.

### What was measured

Figures truncated.

| | RowErg handle | SkiErg grip | BikeErg hood |
| --- | --- | --- | --- |
| The closure's shape | a cylinder | a surface of revolution, 115 stations | the drawn sections, 131 stations |
| Round about the closure's axis | within 0.09 mm at every station | within 1.17 mm at every station | no: the axis lies outside the drawn hood at 54 of 131 stations, and where it is inside, an outline departs up to 56.24 mm from round |
| Radius | 21.41 to 23.30 mm, so 0.94 mm from its midrange | 6.75 to 17.24 mm along its length, so not a cylinder | — |
| Held length, from the channel centre | −280.00 to 39.99 mm | −80.63 to 32.99 mm, its top | −84.03 to 45.09 mm |
| Seat: the surface's distance under the palm | 22.35 mm (web 23) | 15.34 mm (web 16) | 20.92 mm (web 18) |
| The model against the drawn triangles | within 0.93 mm | within 1.17 mm | within 0.14 mm |

The SkiErg grip's top is 32.99 mm above the channel centre: the 33 mm read
from the leaf fit's constants holds. The hood's outline at the palm's
station leaves the axis toward the palm at 20.9 to 21.1 mm (the seat,
20.92 mm, is that ray solved to a fixed point). Toward the pinky it thins
and the axis passes outside it below 34 mm from the channel centre, which
is why the ring finger and pinky stood off the 18 mm cylinder.

### What moved, and why

The channel centre is the palm contact plus the seat's flesh plus the
seat radius (`HandFrame::channel_centre`), so it moved by the seat
radius's change: −0.64 mm (RowErg), −0.65 mm (SkiErg) and +2.92 mm
(BikeErg). Over the dense sweep, against `main` (`contact_probe --dense`):

- **The hand targets**: unchanged on the RowErg and the BikeErg, where they
  are the rig's contacts. The SkiErg's moved by up to 0.49 mm (step 512):
  its grips are placed from the posed shoulders by the pole and arm
  closure, whose passes follow the channel.
- **The arms**: the RowErg upper arms turn by up to 0.22°, forearms 0.06°
  and hands 0.35°, and the oar's yaw, solved with the arm, by up to
  0.0014 rad. The SkiErg's by up to 0.42°, 0.84° and 0.47°, the BikeErg's
  by up to 0.12°, 0.27° and 1.73°.
- **The BikeErg trunk**: its hip hinge is sized from the arms' reach,
  which includes the wrist-to-channel distance (`arm_reach`), so 2.92 mm
  more reach hinges the hips by up to 0.19° less (step 361), and the legs
  follow onto the pedals (upper legs 0.21°, lower legs 0.04°, feet 0.03°,
  each in its parent's frame). Over the sweep the hinge goes from 26.17°
  to 31.68° to 25.98° to 31.49°, and the torso from 43.94° to 44.45° to
  44.12° to 44.64°, still above its 40° bound. No other joint moves on any
  sport, and the pelvis targets are unchanged.
- **The arm reach** (`arm_reach`, the shoulder joint to the channel
  centre): 631.94 → 631.61 mm on the RowErg, 628.57 → 628.28 mm on the
  SkiErg and 629.49 → 630.89 mm on the BikeErg, and so the SkiErg arc
  scale 0.7781 → 0.7777. The elbows and knees stay at 9.81° to 145.09°
  and 7.64° to 122.05° (145.08° before).
- **The wrists' pinned figures** (`athlete_checks.rs`): RowErg flexion
  51.40° → 51.69°; every SkiErg figure within 0.24°; BikeErg extension
  44.10° → 45.75° and ulnar deviation 32.95° → 33.00°, still past 30° on
  every step (B squares the forearm). The steps outside the range (0,
  1634, 2001) and the SkiErg forearm roll's (192 to 525) are unchanged.
- **The closure**, by its own reports (left, right):

  | Digit | RowErg | SkiErg | BikeErg |
  | --- | --- | --- | --- |
  | Fingers | 0.00 mm, seated, as before | 0.00 mm, seated, as before | index 1.24, 1.12 → 0.88, 0.77 mm; middle 2.18, 2.12 → −0.29, −0.35 mm; ring 1.13, 1.10 → 1.76, 1.73 mm; pinky 0.25, 0.30 → 1.18, 1.27 mm; seated |
  | Thumb | 16.61 and 16.57 mm past its end stop, open, as before | 0.00 → 79.45, 79.47 mm, open | 0.00 → 13.32, 12.79 mm, open |
  | Helpers seated (the gate's count) | 8/10 → 8/10 | 10/10 → 8/10 | 10/10 → 8/10 |

  The BikeErg pinky closes much further to meet the hood (its first joint
  from 16.87° to 89.95°). The thumbs that open do so because their
  surface is now the drawn one. The BikeErg thumb hooks under the hood
  toward the pinky, where the hood lies away from the 18 mm cylinder. It
  does not reach the surface, so the closure flexes it to its limits;
  seating it is B. The SkiErg thumb, laid toward the top of the grip, has
  its pad past the drawn top, 79.45 and 79.47 mm from the grip. The
  closure does not flex it looking for that grip: it is posed, as before
  A2, on the shaft under the palm (a cylinder of the measured seat radius
  with no end, `ClosureOptions::thumb_pose_surface`), where it lies
  straight, its three stages 0°, 0° and 0°, and it is reported against
  the drawn grip. Its opposition is still derived where its pad meets
  that shaft (`ski_thumb_toward_the_grip_top`): −0.7871 and −0.7837 rad
  become −0.7822 and −0.7784 rad with the seat radius, which turns the
  thumb's root 0.28° and 0.29° from where `main` holds it. Its other two
  joints are bit-identical to `main`'s. (As A2 was first built, the
  closure flexed this thumb to its limits against the drawn grip, 50.87
  and 49.97 mm off, and it folded over the fist. That is corrected in
  the same pull request.)

The digit flesh and the seat's flesh are unchanged.

### Acceptance: not met

The acceptance is that, on all three sports, a digit the closure seats has
its skin within 2 mm of the drawn surface in every sample, and the
reverse. On the closure's side every seated finger is within 1.76 mm of
its surface at the solve, and every model is within 1.17 mm of the drawn
triangles. The skin was captured natively afterwards, at `main` and at
this step, over step A's 23 samples. **It does not
agree with the counts on any sport**, truncated figures:

| After A2 | RowErg | SkiErg | BikeErg |
| --- | --- | --- | --- |
| Helpers seated (the gate's count) | 8/10 | 8/10 | 8/10 |
| Digits whose skin is within 2 mm in every sample (before → after) | 8/10 → 8/10 | 4/10 → 5/10 | 2/10 → 6/10 |
| Digits on which the two agree | 6/10 | 7/10 | 4/10 |
| They disagree on | both thumbs, both pinkies | the right index, both pinkies | both thumbs, both ring fingers, both pinkies |

The surfaces did what they were measured for: the BikeErg ring finger and
pinky came from 11.7 and 25.8 mm off the hood to 2.6 and 2.8 mm, its index
and middle from 2.3 and 2.2 mm to 1.6 and 1.2 mm, and the SkiErg index at
the release from 5.6 mm to 2.0 mm. What is left, by cause:

- **The RowErg and BikeErg thumbs (B).** Their skin touches the
  equipment in every sample while the closure did not seat them (the
  RowErg thumb's opposition, built in B; the BikeErg thumb held by its pad
  alone, open).
- **The SkiErg thumbs** agree: unseated, and off the grip in every
  sample (13.8 to 30.4 mm). Their seat is open, with no step
  ([§ 3](#skierg-pointing-up-the-pole-past-the-grips-real-top)).
- **The BikeErg ring fingers and pinkies**, 2.4 to 2.8 mm off the hood in
  every sample. The wrap search settles them 1.18 to 1.76 mm off inside
  its 4 mm band, and the skin lies 0.7 to 1.6 mm further off than the
  closure reports on every BikeErg finger. That remainder is the skin's
  deformation, and is not fitted. The drawn joints are the solved points
  within 0.002 mm, and the closure's hood is 0.1 to 0.5 mm further from
  the end joints than the drawn triangles, which errs the other way. The
  hood lies on the far side of each end joint from the curl, and there
  the posed skin is 4.51 to 5.84 mm from the joint: 2.1 to 4.6 mm thinner
  than the rest mesh in the same direction of the bone, and 1.8 to 2.5 mm
  thinner than the rest flesh the closure holds the joint by.
- **The digits at the hand's ends**, off in one sample each: the RowErg
  pinkies 4.0 mm at the catch, the SkiErg pinkies 3.2 and 3.1 mm at the
  worst ulnar step, and the SkiErg right index 2.04 mm at the release
  (the left, 1.97 mm, agrees). One closure is solved per sport and hand,
  and the equipment moves in the hand between samples.

None of the last three is owned by a step of this design, and none is
fixed here. The agreement is not claimed.

**The 2 mm acceptance cannot be met at flexed joints with rest-pose
flesh.** The closure holds each joint by the flesh measured on the rest
mesh, and the posed skin over a flexed end joint is 1.8 to 2.5 mm thinner
than that, which alone is the size of the acceptance. Measuring the flesh
on the posed skin is the candidate later step. It is not done here.

**The SkiErg thumb is drawn as on `main`**: straight, pointing toward the
pole's handle end, which is the owner's rule
([§ 3](#skierg-pointing-up-the-pole-past-the-grips-real-top)).

## 3. Thumbs (B)

### SkiErg: pointing up the pole, past the grip's real top

Two facts, both measured.

- The closure lays the thumb along the pole toward the top of the grip
  with no flexion: its three stages are 0°, 0° and 0°, with an opposition
  of −38.4° (`ski_thumb_toward_the_grip_top`). It reports contact at
  0.01 mm, because the closure's pole is a cylinder with no end.
- The drawn pole ends close above the hand's channel centre. By the leaf
  fit's constants the shaft starts at the centre and the grip leaf, 150 mm
  long, is centred 42 mm down the pole from it, so the grip's top is 33 mm
  above the centre. The thumb side of this athlete's hand is further from
  the centre than that. So the thumb lies along a pole that is not there,
  and it is seen standing above the top, like a thumb held up
  (the plant row of the SkiErg panel, a removed `blender055` capture).
  The 33 mm is read from the constants and agrees with the captures.

**Decided: the thumb's rule stays.** It points toward the handle end of the
pole, which is the owner's rule of 2026-12-03 (the source map's "SkiErg
thumb opposition"). It does not wrap round the grip. The web's thumb, which
folds across the fingers toward the tip (1.75 rad), stays replaced.

Only its seating changes, so that the thumb lies on a grip that is there:

1. First the grip's top is measured on the drawn pole, to replace the 33 mm
   read from the constants. No fix is made before that.
2. The closure's SkiErg surface gets that real extent, so a thumb past the
   end is not reported in contact.
3. The thumb is seated against the real top. If its pad cannot reach the
   grip with the rule kept, the grip leaf's placement along the pole moves,
   not the rule and not the pole's length from the hand to the tip.

Steps 1 and 2 are built in [A2](#2b-grip-surfaces-a2): the top is
32.99 mm above the channel centre, and the closure, which now ends the
grip there, does not seat the thumb.

**Step 3 cannot be done, and is withdrawn (owner, 2026-12-08).** Measured
in the closure's frame, on the right hand (the left is within 0.1 mm
unless given):

- The grip's top is 32.99 mm above the channel centre, and its cap is
  9.61 mm in radius. The thumb's root is 15.8 mm above the centre and
  44.7 mm off the grip's axis.
- Straight, at the derived opposition, the thumb's joints are 69.6 and
  101.1 mm up the axis and its tip 123.4 mm. The thumb's first joint is
  already 36 mm above the top, and the pad about 90 mm.
- The closure's flat-end thumb mode (the RowErg thumb's press on the
  handle's end) checks only the height along the axis. Given the top as
  its end, it reports the thumb seated with its tip 104.1 mm off the
  axis: on the cap's plane, not on the cap, bent about 88°. Over every
  opposition from −1.5 to 1.5 rad the tip stays 46 to 150 mm off the
  axis.
- A search over the opposition and all three joints, against the
  measured surface, finds no pose inside the thumb's limits with the pad
  within 0.5 mm of the grip. The nearest is 19.4 mm off (20.2 mm on the
  left), fully folded (0°, 71.6° and 77.3°). With 20° of flexion or less
  in all, the nearest is 41.3 mm off (41.5 mm on the left).

The grip is not moved or extended either. A real pole grip, or a SkiErg
handle, ends a few centimetres above the fist, so the drawn top is right.

So under the owner's rule, on a realistic grip, the straight thumb
reaches past the top, and it is not seated. The closure poses it along
the shaft as on `main` and reports it honestly unseated; the gate's count
stays 8/10. **The SkiErg thumb's seat is an open Layer C item with no
step.** B cannot seat it either, so it is not in B.

Its skin distance is 10.9 mm right and 14.5 mm left at the best steps,
26.3 mm at step 1399, before A. The worst is off the
snow and is measured again with
[the pull](#what-the-decisions-leave-to-the-build).

### RowErg: the thumb's opposition from the hand

**The fault: 16.6 mm short of the handle's end (8/10 before).** The RowErg
thumb presses the handle's flat end, 0.04 m thumb-ward of the palm's channel
centre (`SCULL_GRIP_ANCHOR_FROM_END`, the web hero's hand). The web turns the
thumb by 0.3 rad (17.18°, `SCULL_THUMB_OPPOSE`), set on the web's hand. On
this athlete's longer first thumb segment that carries the thumb's knuckle,
with its flesh, inside the end, and flexing cannot bring it back out: the
closure reports the thumb 16.61 mm (left) and 16.57 mm (right) short of the
stop, which is the two missing helpers of 8/10, and the skin lies in the
handle (20.5 mm inside the grip's labelled cylinder at its deepest, as the
[rebuild record](blender-phase5-athlete-rebuild.md) has it).

**Decided (owner, 2026-12-09): derive the thumb's opposition, and keep the
web's 40 mm anchor.** In sculling the hand sits near the end of the handle
with the fingers wrapped round it and the thumb capping the end, so the hand
stays where the web puts it and the thumb turns until it clears the end.
Moving the hand to the thumb is the other way, and it is measured below and
not taken.

**Built.** `grip::row_thumb_on_the_end_face` derives the opposition as
`ski_thumb_toward_the_grip_top` derives the SkiErg's, with the athlete's
measured flesh and on the measured surface, and no angle is fitted. From the
web's value the thumb turns a degree at a time, both ways, and the first
opposition at which the closure's own solve puts the pad on the end face is
taken, its edge found by bisection; the nearer direction wins. On this
athlete it is −3.38° (left) and −3.32° (right), against the web's 17.18°. At
it the closure seats both thumbs: its first stage straight, its middle stage
at the stage's 71.61° limit and its last at 47.39° (left) and 45.18° (right),
the pad on the face within 0.01 mm. The RowErg's count is 10/10, and the gate
expects it. The web's value stays the fallback when no opposition within a
quarter turn seats the thumb.

**What moved, against `main`, over the dense sweep** (`contact_probe --dense`,
2,000 steps per sport): the six thumb helpers on the RowErg, at every step,
and nothing else on any sport. The hand targets, the residuals, the oar's
yaw, the wrists, the pelvis and every other joint's local transform are
bit-identical, on the RowErg, the SkiErg and the BikeErg. So the arms, the
oar and the hands stand where they did, the radial deviation is as pinned
(16.76° at most, inside its 20° range), and every finger is posed as before:
the index finger overhangs the handle's end by what it did (0.8 mm on `main`),
by construction, since only the thumb's helpers turn.

**What the closure does not see.** Its end is a plane, as the web's, not the
handle's disc. With the knuckle on the face, the pad lies past the rim: its
flesh stands 12.1 and 12.2 mm from it. The thumb's skin at the derived
opposition is not measured: the closure's report is, and the fingers' skin is
as in [§ 2b](#acceptance-not-met), their poses being unchanged. The RowErg
thumbs' agreement with the skin is open until it is.

**Measured and not taken: the anchor moved to the hand.** With the opposition
at the web's value, the end can stand as far thumb-ward as the straight
thumb clears it: 23.38 mm (left) and 23.42 mm (right) of the channel centre,
where the web's hand is 40. The knuckle sets it. The hand target moves
toward the end, 16.5 to 16.6 mm, to 796.61 and 796.57 mm from the pivot
against the web's 780, and both thumbs seat. It also:

- moves the hand targets by up to 66.3 mm (median 17.6 mm, step 728) and
  turns the oar's yaw by up to 4.8° and 3.0° either side of the tangency
  near the drive's end (steps 705 to 734 and 884 to 919), where the arm
  draw asks for a grip about as near as the oar's circle comes and the yaw
  moves as the square root of the reach's margin
  ([ADR 0022](decisions/0022-athlete-posed-in-rust.md), item 5), and by
  less than 0.9° elsewhere;
- turns the upper arms up to 17.2°, the hands up to 24.0° and the forearms
  up to 3.9°, and moves the wrist: radial deviation 14.44° (16.76°);
- leaves the index finger overhanging the end by 17.3 and 17.4 mm (0.7 and
  0.8 mm before);
- moves the RowErg pinkies 0.39 to 0.50 mm further off the handle: 4.59 and
  4.52 mm at the catch (4.09 and 4.02) and 2.19 and 2.12 mm at the worst
  ulnar step (1.79 and 1.73).

An estimate that the anchor should sit about 58 mm inboard of the end, and
the hand move 18 mm away from it, had the sign of the knuckle's depth
reversed: the knuckle starts inside the end, so the anchor that clears it is
nearer the end, not further.

### BikeErg: the thumb, open

The thumb hooks under the hood: the web's opposition, 89.38°, with the first
stage at 11.93°, the middle at 0° and the last at 77.34°. The closure holds
only the pad's tip on the hood's cylinder, and reports it 13.32 mm (left) and
12.79 mm (right) off, so it does not seat it (8/10). The thumb's joints
carry 13.8 to 15.9 mm of flesh and are not held at all, so the thumb's
length lies inside the cylinder (the skin 17.8 mm inside it at its deepest).

**Decided (owner, 2026-12-09): the thumb stays posed as on `main`, and its
seat is an open item.** Holding its joints along the hood as the BikeErg
fingers are (`wrap_finger_stages`), with the measured flesh and against the
measured hood sections, was tried. Three poses are measured, left and right,
on the posed skin against the drawn hood:

- **The joints held at the web's opposition (89.38°).** The first stage
  closes to about 46° and the pad leaves the hood: the last segment's skin
  stands 35.5 mm off it and the middle one's 6.2 mm, the first segment is
  still 10.8 and 10.7 mm inside, and the thumb sticks out beside the hood.
- **About 131°.** The closure wraps the thumb along the top of the hood,
  pointing back.
- **6.6°.** The web's law for this thumb (seated, hooked under the hood, not
  outboard of the contact), applied to the held thumb, is met only between
  6° and 7.25° of opposition (6.25° and 7.25° on the right), and there the
  pad meets the brake lever.

A real hood grip wraps the thumb round the hood's inner side, and none of
the three poses does. **The lever is not modelled.** What would seat the
thumb is open, with no step yet.

**Not built (step B, 2026-12-09): the thumb is posed as on `main`, for the
owner to decide.** On the measured hood, holding its joints does not seat
the thumb; it pushes it out beside the hood. Measured on the posed skin
(left and right), against the drawn hood:

- As on `main`, held by its pad: stages 11.93°, 0° and 77.34° at the web's
  89.38° opposition, and no contact by the closure (its tip 13.32 and
  12.79 mm off). The first segment's skin is 11.2 mm inside the hood and
  the middle one's 10.5 mm; the last stands 5.9 and 6.0 mm off.
- Held along its joints at that opposition: the first stage closes to about
  46°, and the pad leaves the hood. The last segment's skin stands 35.5 mm
  off and the middle one's 6.2 mm, the first is still 10.8 and 10.7 mm
  inside, and the thumb sticks out beside the hood.
- The web's law for this thumb (seated, hooked under the hood, not outboard
  of the contact), applied to the held thumb: met only between 6° and 7.25°
  of opposition (6.25° and 7.25° on the right), against the web's 89.38°.
  There the pad meets the brake lever, which the closure's surface does not
  hold. Near 131° the closure also wraps it, along the top of the hood,
  pointing back.

So no pose holds the thumb along its length and hooked under the hood
without meeting the lever. What would be needed is open: the lever in the
closure's surface, an opposition of this athlete's own, or the thumb kept
as it is.

### BikeErg: the hood and the forearm

- **The hood under the ring finger and pinky.** They are 7.2 mm and 15.9 mm
  off the hood. The closure's hood is an 18 mm cylinder, and the drawn hood
  under those two fingers was not compared with it. **Decided: measure it.**
  The drawn hood's section is measured under each finger, and the closure
  takes that surface. Built in [A2](#2b-grip-surfaces-a2). By its own
  report the closure seats both, its helpers 1.76 mm (ring) and 1.18 mm
  (pinky) off the drawn hood on the left. The skin is measured: the ring
  fingers' and pinkies' skin is 2.4 to 2.8 mm off the drawn hood in every
  sample, past the 2 mm acceptance, because the posed skin over a flexed
  end joint is thinner than the rest flesh the closure holds it by
  ([§ 2b, acceptance](#acceptance-not-met)).
- **Ulnar deviation, 32.95°, past 30° on every step.** The forearm is 57.0°
  to 60.4° from the hood's axis, 33° from square, all cycle. **Decided: the
  forearm is squared from the hood's contact axis.** The other route, the
  hip hinge that sizes the reach, is not taken. The figure is 2.95° past
  the range.

**The forearm, built (step B, 2026-12-09).** With the shoulder and the
wrist where they are, what the arm can give is a swing of the elbow about the
line between them. The elbow's pole turns from the arm pole (`ARM_POLE`,
ADR 0022's item 4) toward the hood's contact axis until the forearm is within
the wrist joint's published normal range of ulnar deviation, 30° (the American
Academy of Orthopaedic Surgeons' *Joint Motion*, 1965, as tabulated by
Schoenmarklin and Marras 1993, Table 8), of square to that axis
(`joint_angles::WRIST_DEVIATION`). The bound takes the range's figure, not
an acceptance limit of ours, but it bounds the forearm's lean, not the ISB
wrist angle: read in ISB with the wrist extended 38.84°, the same lean is
39.93° of ulnar deviation, past the range on every step (the athlete checks,
since 2026-12-09). Since the ranges became the mean + 2 SD (Engstrand et al.
2021; owner decision, 2026-12-09) the bound is 51°: the wrist reads 37.65° of
extension and 42.14° of ulnar deviation, inside the range on every step. A
step already within it keeps the arm pole. Against `main`, over the dense sweep:

- Ulnar deviation 30.00° at most (33.00°), and no step outside the range.
  The forearm is 60.0° to 60.3° from the hood's axis (56.9° to 60.3°).
- The elbow moves at most 14.2 mm, up and outward, and 913 of the 4,002
  arm-steps do not move at all. The upper arms turn up to 16.6° and the
  hands against the forearms with them; the shoulders, the wrists, the
  hands and the trunk stay where they are.
- Wrist extension 46.40° (45.75°). The forearm's roll is 50.1° to 67.3° of
  supination (48.1° to 52.2°), inside its 80°. The rig has no forearm twist
  bone, so that turn is the wrist's: up to 64.0° from rest (46.1°), inside
  its 75° budget.

The trunk does not move: the hip hinge is sized from the shoulder joint to
the channel centre's reach, and neither moves.

**Measured and not taken:** swinging on until the forearm's supination
reaches its 80°. It squares the forearm 2.0° to 4.2° further (ulnar 27.91° at
most) with the forearm at the end of its range on every step, but the wrist
turns 72.8° to 75.0° and the skin creases at the wrist, and the rig has no
forearm twist bones to share that turn. Swung all the way to the axis, the
elbow would ride above the arm and the forearm would pass a half turn.

Twist joints are decided and not built
([forearm twist joints](blender-phase5-forearm-twist-joints.md),
2026-12-10): two joints a forearm, a weight split that adds no fifth
influence, and 16 floats in the frame. They are built in a later stack,
after the RowErg and the BikeErg move to `ArmIk`.

## 4. The hand stays closed

**Decided: the hand opening and the strap release are dropped.** The hand
stays closed on the pole on every step.

The SkiErg's reference strokes bear it out: the closed hand's pivot
range holds the pole through the whole cycle
([the measurement](blender-phase5-reference-motion.md#the-strap-hold-the-hand-stays-closed)).

The earlier proposal (E) was a value per hand in the frame, from a closed
grip to an open hand, with the SkiErg pole hung from a strap pivot once it
had left the snow. It is not built, for two reasons:

- It is the owner's rule that the hand mostly does not move against the
  pole, and the SkiErg agrees with it: its handles are held through the
  whole stroke.
- The measurements had already shown it could not reach the defect it was
  proposed for. The wrist's worst bends are while the pole is planted or
  leaving (extension 127.17° at step 533, the hand's long axis 127.2° off
  the forearm at the same step), where an opening is zero. They are the
  pull's.

With it go the two frame slots it asked for, its second finger table, its
blend of the finger helpers in Qt, and the strap pivot.

What it measured is kept only where another item reads it:

- The flight's wrist figures (flexion 53.91° at step 1286, ulnar deviation
  79.74° at step 1399, radial deviation 85.82° at step 627, and 57° past
  square at pole-off, step 580) now belong to
  [the pull](#what-the-decisions-leave-to-the-build).
- The release ramp's loop is part of
  [why the law changes](#what-was-found-the-pull-winds-the-arm).
- The fingers sink in a closed hand on all three sports, which is
  [the flesh's](#2-digit-flesh-a). The helper counts disagreed with the
  skin's for that cause and for the closure's surfaces, which were the
  web's radii, not the drawn equipment ([A2](#2b-grip-surfaces-a2)).

## 5. The shoulders and hips (F)

**The clavicle share is accepted.** The clavicle takes about one third of
the arm's swing. That is the body's own scapulohumeral rhythm, roughly two
parts at the ball joint to one at the shoulder girdle.

- The clavicle is a frame joint already, and the solver holds it within 6°
  of rest today, so the ball joint takes the whole swing. The share needs
  no frame growth.
- Measured on the captured poses with the weights as they are, a share of
  one third takes the shoulders' compressed share from 11.09 % to 8.17 % on
  average and from 16.92 % to 13.68 % at worst.
- It amends ADR 0022's solver law, and ADR 0022 is amended when it lands.
  The share is derived and stated, like the elbow pole.
- It comes after the pull, because the SkiErg's swing changes with the
  pull, and before any shoulder corrective, because it changes the pose a
  corrective would be sculpted on.

**The contract for corrective shapes is decided**
([ADR 0025](decisions/0025-deformation-block-in-the-frame.md), accepted
2026-12-10; it supersedes the draft ADR 0023's four floats). The frame has
eight shape weights (elbows, knees, wrists and shoulders) and two shoulder
helpers' rotations. The shapes, the helper joints and their drivers are
built. None of the eight is a hip's, so the crease at the front of the flexed
hip (14.73 % at worst, at the RowErg catch) has no corrective.

## 6. Every remaining item

The order is the order of work. "Flesh" is [section 2](#2-digit-flesh-a),
"pull" is [section 1](#1-the-skierg-pull).

The wrist and forearm figures in this table are ISB readings
(`athlete_checks.rs`, 2026-12-09) against the ranges of the mean + 2 SD.
The 16.76° and 30.00° elsewhere in this document are the earlier
goniometer's.

| Item | Now | Cause, as measured | Approach, as decided | Depends on |
| --- | --- | --- | --- | --- |
| Fingers inside the grip's cylinder | 15.9 mm SkiErg, 15.1 mm RowErg | flesh of 0.9 mm against 8 to 13 mm | flesh | nothing |
| Helper counts against the skin | differ on all three sports | the same; and the closure's surfaces, the web's radii and not the drawn equipment | flesh (A), then the drawn surfaces (A2); the skin's capture after A2 shows they still disagree, on 6, 7 and 4 of 10 digits agreeing ([§ 2b](#acceptance-not-met)) | nothing |
| RowErg helpers | 10/10 (8/10 before B) | the web's opposition carries the thumbs inside the handle's end | the thumb's opposition derived from the hand (B, built) | flesh |
| Thumb inside the cylinder | 20.5 mm RowErg (not remeasured after B), 17.8 mm BikeErg | the opposition; the thumb held at its tip only | the opposition (B, built); the BikeErg thumb is open | flesh |
| SkiErg thumb off the pole | 10.9 and 14.5 mm at best, 26.3 mm at step 1399 | laid along a pole that ends below it; off the snow, the wrist | the rule kept and the grip's top kept (A2: 32.99 mm), so not seated: open, with no step; the worst step with the pull | pull |
| BikeErg ring finger and pinky off the hood | skin 2.4 to 2.8 mm off after A2 (7.2 and 15.9 mm before); the closure's helpers 1.18 to 1.76 mm | before A2, the closure's hood was an 18 mm cylinder; after it, the posed skin over the flexed end joint is 1.8 to 2.5 mm thinner than the rest flesh ([§ 2b](#acceptance-not-met)) | the drawn hood's section under each finger, given to the closure (A2, built); the candidate later step, the flesh measured on the posed skin, is not decided | flesh |
| RowErg radial deviation | 25.43°, inside its 39° | the forearm is 106.8° from the handle at its widest | no change of its own: the hand does not move with the thumb's opposition | thumbs |
| BikeErg ulnar deviation | 42.14°, inside its 51° | the forearm is 60.0° to 60.3° from the hood's axis, all cycle | square the forearm from the hood's contact axis: built ([§ 3](#bikeerg-the-hood-and-the-forearm)) | nothing; built with B |
| SkiErg wrist | 46.85° of flexion, 56.06° of extension, 27.84° of radial and 45.39° of ulnar deviation; inside its range on every step | the web's carried pole, replaced | built: posed from the [reference strokes](blender-phase5-reference-motion.md) | nothing |
| SkiErg forearm roll | pronation 3.46° to 91.37°, inside its range on every step | the web's law, replaced | built: posed from the [reference strokes](blender-phase5-reference-motion.md) | nothing |
| SkiErg arm's roll | no joint turns more than 25° between two steps (`nothing_turns_far_between_steps_at_any_glide`) | the web's law, replaced | built: posed from the [reference strokes](blender-phase5-reference-motion.md) | nothing |
| Shoulders | 16.92 % compressed at worst | a ball joint turned past 100° | the clavicle share; a corrective shape only if still needed | pull; then ADR 0025's shoulder shapes and helpers |
| Hips | 14.73 % at worst | the crease at the front of a hip flexed past 100° | none of ADR 0025's eight shapes is a hip's | a later decision |

After each step the native captures are retaken and the pinned figures
re-pinned, so each change is judged alone.

## Decided, and still open

Decided by the owner on 2026-12-08:

1. The flesh calibration (A), the RowErg thumb (B), the
   BikeErg hood's measurement and the rotation-continuity test (D) go
   ahead.
2. The SkiErg pull follows the hand's arc, the pole follows the hand, the
   planted-tip law goes, and the pole is 83 % of stature. It is a recorded
   divergence from the web.
3. The hand stays closed on the pole. The hand opening and the strap
   release are dropped.
4. The SkiErg thumb keeps the owner's rule and is seated on the grip's
   real top, measured first. (Withdrawn the same day, once measured: the
   straight thumb reaches past the top, so it is not seated, and the grip
   is not moved. Item 8.)
5. The BikeErg forearm is squared from the hood's contact axis. (Built to
   within the wrist joint's published normal ulnar range, 30°:
   [§ 3](#bikeerg-the-hood-and-the-forearm).)
6. The clavicle takes about one third of the arm's swing.
7. The order of work is A → B → the pull with D → the clavicle share → the
   corrective shapes, only if still needed.
8. The SkiErg thumb is posed as on `main`, along the pole toward its
   handle end, and reported unseated. The drawn grip's top stays where it
   is.
9. The RowErg thumb's opposition is derived from the athlete's hand, and
   the web's 40 mm anchor stays (2026-12-09).
10. The BikeErg thumb is posed as on `main`, and its seat is open
    ([§ 3](#bikeerg-the-thumb-open)). The brake lever is not modelled.

Still open:

- **The BikeErg thumb's seat** (step B): posed as on `main`. Holding its
  joints at the web's opposition leaves the pad 35.5 mm off, 131° lies on
  top of the hood pointing back, and 6.6° meets the brake lever; a real
  hood grip wraps the thumb round the hood's inner side
  ([§ 3](#bikeerg-the-thumb-open)).
- **Measured when built**, since no figure exists yet: the tip's slip in
  the world, the eye line and the hip on the mesh, the compression allowed
  for skin on a grip, and which length of the pole the 83 % is. The grip's
  top on the drawn pole and the drawn hood's section are A2's
  ([§ 2b](#2b-grip-surfaces-a2)).
- **After A2's skin evidence**, with no step yet:
  the BikeErg ring fingers and pinkies 2.4 to 2.8 mm off the hood (the
  wrap's 4 mm band, and 0.7 to 1.6 mm between the closure's report and the
  skin, which is the skin drawn in over the flexed end joints: 1.8 to
  2.5 mm thinner there than the rest flesh), and the digits at the hand's ends, which leave the grip in one
  sample each as the equipment moves in the hand, where one closure is
  solved per sport and hand: the RowErg pinkies 4.0 mm at the catch, the
  SkiErg pinkies 3.2 and 3.1 mm at the worst ulnar step, and the SkiErg
  right index 2.04 mm at the release.
- **The BikeErg thumb's seat**, with no step
  ([§ 3](#bikeerg-the-thumb-open)): the thumb is posed as on `main`.
- **The SkiErg thumb's seat**, with no step: under the owner's rule, on
  a realistic grip, the straight thumb reaches past the top. The nearest
  seated pose is 19.4 mm off, fully folded, and 41.3 mm off with flexion
  of 20° or less.
- **The flesh on the posed skin**, a candidate later step: the 2 mm
  acceptance cannot be met at flexed joints with rest-pose flesh.
- **Proposed when built**: the pole's attitude off the snow.
