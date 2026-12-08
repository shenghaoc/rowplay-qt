# Blender Phase 5: Layer C design

Status: **decided by the owner on 2026-12-08, as recorded here. Step A,
the digit flesh, is implemented ([§ 2](#2-digit-flesh-a)); nothing else
is.** One decision is left open on purpose: whether the frame
grows for corrective shapes
([ADR 0023](decisions/0023-frame-grows-for-pose-driven-channels.md), still a
draft), which is taken after the pull and the clavicle share are built.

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
   the mesh, and it is the one change that makes the helper counts mean
   what the skin does.
3. **The thumbs fail for three different reasons**, one per sport: the
   SkiErg thumb is laid along a pole that ends below it, the RowErg thumb
   starts inside the handle's end, and the BikeErg thumb is held at its tip
   only.

What the owner decided, in the order of work:

| | Item | Frame | Decision (2026-12-08) |
| --- | --- | --- | --- |
| A | Digit flesh measured on the mesh | none | go ahead |
| B | Thumbs: the SkiErg thumb seated on the grip's real top, the RowErg anchor from the hand, the BikeErg thumb held along its joints. With them, the BikeErg hood measured under the ring finger and pinky, and the forearm squared from the hood's contact axis | none | go ahead, after A |
| C | The SkiErg pull follows the hand's arc, the pole follows the hand, and the pole is 83 % of stature | none | decided; a recorded divergence from the web |
| D | A rotation-continuity test for the arms | none | go ahead; lands with C |
| F1 | The clavicle takes about one third of the arm's swing | none | accepted; amends ADR 0022's solver law |
| F2 | Corrective shapes for what compression remains | +4 floats | not decided: ADR 0023, after C and F1 are built |
| E | Hand opening and the SkiErg strap release | none | dropped: the hand stays closed on the pole |

The order is A → B → C with D → F1 → F2, and F2 only if it is still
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
underneath. The pull and release rows of
[the SkiErg panel](evidence/blender055/after/ski-panel.jpg) show it: the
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
- For this athlete's 1.876 m (the rest mesh, hair included) that is
  1.557 m, about 1.56 m, against today's 1.37 m, which is 73 %.
- FIS measures stature with boots on and the pole from its tip to the
  strap's highest attachment. The solver's length runs from the tip to the
  centre of the hand's channel, and the drawn pole's top is above that
  ([the grip's top](#skierg-pointing-up-the-pole-seated-on-the-grips-real-top)).
  Which of the two the 83 % measures on this pole is stated when it is
  built.
- Phase 6 owns the pole. The arc's geometry depends on its length (where
  the tip meets the snow, and so where contact begins), so the length
  changes with the pull, in Phase 5. Phase 6 still looks at it in the hero
  views and fits the drawn pole to it;
  [its spec](../.kiro/specs/blender-06-hero-fit/tasks.md) says so. The two
  constants (`pose::geometry::SKI_POLE_LENGTH` and `rowplay-core`'s
  `ski_equipment::POLE_LENGTH`) change together.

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
stations on the mesh and writes it to the contract, beside the hand's axes
it already measures there. The closure takes each station's own value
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
the measured skin exactly on the surface. And the flesh in the contract is
the export's own measurement, not this section's scratch figures: from the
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
  B), its index and middle (2.3 and 2.2 mm, the wrap search's 4 mm band),
  the RowErg pinky at the catch (5.2 mm) and the SkiErg index at the
  release (5.6 mm), where the equipment moves in the hand between samples.
- The SkiErg thumb's derived opposition moved from −0.674 and −0.670 rad to
  −0.7872 and −0.7837 rad, and its skin is further off the pole (to
  30.7 mm, from 26.3 mm), which B owns.
- No compression is proposed: none of the gaps is flesh standing proud of
  a grip, and seated digits are still inside the cylinder.

The channel, the hand targets, the arms' solve, the SkiErg arm closure's
passes and the wrists' pinned figures are unchanged, bit for bit. The
figures are the [rebuild record's Layer C](blender-phase5-athlete-rebuild.md#layer-c)
and [the captures' record](evidence/layer-c-digit-flesh/README.md).

## 3. Thumbs (B)

### SkiErg: pointing up the pole, seated on the grip's real top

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
  ([the plant row of the SkiErg panel](evidence/blender055/after/ski-panel.jpg)).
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

Its skin distance at the best steps (10.9 mm right, 14.5 mm left) is then
measured again. The worst (26.3 mm at step 1399) is off the snow and is
measured again with [the pull](#what-the-decisions-leave-to-the-build). It
depends on the flesh.

### RowErg: 20.5 mm into the handle, and open (8/10)

One fact explains both. The RowErg thumb presses the handle's flat end. The
palm is anchored 40 mm inboard of that end (`SCULL_GRIP_ANCHOR_FROM_END`,
the web hero's hand). On this athlete the thumb's tip starts 14.56 mm on the
wrong side of where the pad should rest, with the thumb straight (stages 0°,
0° and 25°, opposition 17.2°). Flexing or opposing it cannot bring it back
out, so the closure reports no contact, which is the two missing helpers of
8/10. Less the closure's 9.5 mm allowance, the bone's tip is about 5 mm
inside the handle's end, and 12.8 to 13.1 mm of pad takes the skin most of
the way to the 20.5 mm Layer B measured.

**Decided: go ahead.** The anchor is derived from the athlete's hand: the
palm sits inboard of the end by the thumb's own axial reach at rest plus
its measured pad (40 + 14.56 + 13.0 − 9.5), about 58 mm on this athlete
against the hero's 40. The handle is 320 mm long, so the hand fits. The
RowErg hand target moves 18 mm along the handle, so the oar's yaw and the
wrists are re-measured: the radial deviation is 16.77° against a range of
20° and must stay inside it. It depends on the flesh.

### BikeErg: 17.8 mm into the hood

The thumb hooks under the hood (opposition 89.4°, stages 9.5°, 0° and
12.9°), and the closure holds only its pad's tip on the hood's cylinder.
The thumb's joints carry 13.8 to 15.9 mm of flesh and are not held at all,
so the thumb's length lies inside the cylinder.

**Decided: go ahead.** The thumb's joints are held like the fingers' are
(`wrap_finger_stages`, which the BikeErg already uses for the fingers),
with the measured flesh. It depends on the flesh, and on what the hood
really is (next).

### BikeErg: the hood and the forearm

- **The hood under the ring finger and pinky.** They are 7.2 mm and 15.9 mm
  off the hood. The closure's hood is an 18 mm cylinder, and the drawn hood
  under those two fingers was not compared with it. **Decided: measure it.**
  The drawn hood's section is measured under each finger, and the closure
  takes that surface.
- **Ulnar deviation, 32.95°, past 30° on every step.** The forearm is 57.0°
  to 60.4° from the hood's axis, 33° from square, all cycle. **Decided: the
  forearm is squared from the hood's contact axis.** The other route, the
  hip hinge that sizes the reach, is not taken. The figure is 2.95° past
  the range.

## 4. The hand stays closed

**Decided: the hand opening and the strap release are dropped.** The hand
stays closed on the pole on every step.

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
- The fingers sink in a closed hand on all three sports, and the helper
  counts disagree with the skin for the same cause. Both are
  [the flesh's](#2-digit-flesh-a).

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

**Corrective shapes are not decided.** They need four floats in the frame
(each shoulder by the arm's swing off rest, each hip by its flexion), which
is [ADR 0023](decisions/0023-frame-grows-for-pose-driven-channels.md),
still a draft. The decision is taken after the pull and the clavicle share
are built and the deformation is captured again, on what compression
remains. Neither of them touches the hips: the crease at the front of the
flexed hip (14.73 % at worst, at the RowErg catch) stays as it is until
that decision.

## 6. Every remaining item

The order is the order of work. "Flesh" is [section 2](#2-digit-flesh-a),
"pull" is [section 1](#1-the-skierg-pull).

| Item | Now | Cause, as measured | Approach, as decided | Depends on |
| --- | --- | --- | --- | --- |
| Fingers inside the grip's cylinder | 15.9 mm SkiErg, 15.1 mm RowErg | flesh of 0.9 mm against 8 to 13 mm | flesh | nothing |
| Helper counts against the skin | differ on all three sports | the same | flesh; then the gate's count is the skin's | nothing |
| RowErg helpers | 8/10 | the thumbs start inside the handle's end | the anchor from the hand | flesh |
| Thumb inside the cylinder | 20.5 mm RowErg, 17.8 mm BikeErg | the anchor; the thumb held at its tip only | the anchor; the thumb held along its joints | flesh |
| SkiErg thumb off the pole | 10.9 and 14.5 mm at best, 26.3 mm at step 1399 | laid along a pole that ends below it; off the snow, the wrist | the rule kept, seated on the grip's measured top; the worst step with the pull | flesh; the grip's top, to be measured; pull |
| BikeErg ring finger and pinky off the hood | 7.2 mm, 15.9 mm | not yet measured: the closure's hood is an 18 mm cylinder | measure the drawn hood's section under each finger, then give the closure that surface | flesh |
| RowErg radial deviation | 16.77°, inside 20° | the forearm is 106.8° from the handle at its widest | no change of its own; re-measured after the anchor moves the hand | thumbs |
| BikeErg ulnar deviation | 32.95°, past 30° on every step | the forearm is 57.0° to 60.4° from the hood's axis, 33° from square, all cycle | square the forearm from the hood's contact axis | nothing; built with B |
| SkiErg flexion | 53.91° at step 1286 | a closed fist on a carried pole, off the snow | pull: the pole follows the hand, and its attitude off the snow | pull |
| SkiErg radial deviation | 85.82° at step 627 | the pole 175.8° from the forearm off the snow; 147° at pole-off | the same | pull |
| SkiErg extension | 127.17° at step 533 | the release ramp, the pole still planted | pull: the planted tip goes | pull |
| SkiErg forearm roll | past its range on steps 192 to 525 | the twist winds | pull | pull |
| SkiErg arm's roll | 151.0° and 69.6° in one step, three steps an arm | the same, at the seam | pull, with the rotation test | pull |
| Shoulders | 16.92 % compressed at worst | a ball joint turned past 100°, and on the SkiErg twisted past 90° | the clavicle share; a corrective shape only if still needed | pull; then ADR 0023 |
| Hips | 14.73 % at worst | the crease at the front of a hip flexed past 100° | a corrective shape, if the frame's growth is accepted | ADR 0023 |

After each step the native captures are retaken and the pinned figures
re-pinned, so each change is judged alone.

## Decided, and still open

Decided by the owner on 2026-12-08:

1. The flesh calibration (A), the RowErg and BikeErg thumbs (B), the
   BikeErg hood's measurement and the rotation-continuity test (D) go
   ahead.
2. The SkiErg pull follows the hand's arc, the pole follows the hand, the
   planted-tip law goes, and the pole is 83 % of stature. It is a recorded
   divergence from the web.
3. The hand stays closed on the pole. The hand opening and the strap
   release are dropped.
4. The SkiErg thumb keeps the owner's rule and is seated on the grip's
   real top, measured first.
5. The BikeErg forearm is squared from the hood's contact axis.
6. The clavicle takes about one third of the arm's swing.
7. The order of work is A → B → the pull with D → the clavicle share → the
   corrective shapes, only if still needed.

Still open:

- **ADR 0023**, the frame's growth for corrective shapes (+4), decided on
  what compression remains after the pull and the clavicle share.
- **Measured when built**, since no figure exists yet: the grip's top on
  the drawn pole, the tip's slip in the world, the eye line and the hip on
  the mesh, the compression allowed for skin on a grip, the drawn hood's
  section, and which length of the pole the 83 % is.
- **Proposed when built**: the pole's attitude off the snow.
