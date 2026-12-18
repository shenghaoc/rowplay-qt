# Hero fit

Hero fit is the fit of the athlete to the boat and the equipment:

```text
athlete ↔ seat ↔ rails ↔ stretcher ↔ cockpit ↔ riggers
        ↔ oars / poles ↔ shell / machine
```

[ADR 0017](decisions/0017-athlete-contact-truth-and-hero-fit.md) is the
decision. The boat and its rig follow real single sculls.

## How to measure

```text
cargo xtask hero-fit
```

- The command is `crates/xtask/src/hero_fit.rs`. It reads the committed
  GLB files: the athlete, the shell, the ski pole and the rigs. Qt, a
  window and a capture are not necessary.
- It poses the athlete as the app does, skins it, and puts the shell parts
  where the replay frame puts them.
- It prints one Markdown table. Each row has a bound and the source of the
  bound, or the reason why it has no bound.
- If a row is outside its bound, the command names the row and exits with
  status 1.
- The test `the_athlete_fits_the_boat_inside_every_bound` fails on the same
  condition. It runs only in a release build:
  `cargo test --release -p xtask`. CI runs it in the job that has no Qt.

The frame is the rig frame: metres, y up from the waterline at rest, x
toward the right of the athlete, z toward the stern. The athlete faces the
stern. The table does not include the heave, the roll, the pitch and the
surge of the hull, because they move the athlete and the boat together.

The command measures four RowErg phases of the 2,000-step cycle:

| Phase | Step |
| --- | ---: |
| Catch | 0 |
| Mid-drive | 485 |
| Finish | 970 |
| Half slide | 1485 |

It also measures the full stroke: the angles of the oar, the trunk, the
crossing of the hands, the inner-skin row and the closed parts.

A recorded mismatch is a published range that the boat does not meet. Its
row prints the range and "mismatch", and it does not fail the command.

## Bounds in force

The constants are in `mod bounds` of `hero_fit.rs`. Lengths are in metres.

### Rig

| Row | Bound | Built value | Source |
| --- | --- | --- | --- |
| Oarlock span, pin to pin | 1.59–1.60 | 1.60 | British Rowing's [rigging table](https://plus.britishrowing.org/?p=14607), men's single: 159–160 cm. British Rowing, [Rigging for success](https://plus.britishrowing.org/2024/04/22/rigging-for-success-understanding-the-key-principles-and-adjustments/), single scull, men. Concept2, [Sculls: length and rigging](https://www.concept2.com/oars/sculls/length-and-rigging): 157–161 cm |
| Gate height, from the sitting surface of the seat to the sill of the swivel, the mean of the two gates | 0.16–0.18 | 0.167 | British Rowing's rigging table, men's single: 16–18 cm above the seat. World Rowing, [Basic Rigging](https://d2cx26qpfwuhvu.cloudfront.net/worldrowing/wp-content/uploads/2020/12/04182714/Level2%EA%9E%89Chapter1%EA%9E%89BasicRigging_English.pdf), PDF page 8, measures from "the lowest point of the seat" |
| Inboard, from the end of the grip to the blade side of the collar | 0.88–0.90 | 0.88 | British Rowing's rigging table, men's single: 88–90 cm |
| The starboard (bow-side) gate above the port gate | 0.005–0.015 | 0.010 | Club rigging policies: 0.5–1.5 cm for the crossover. Concept2: 1 cm |
| Sitting surface of the seat above the heel cups | 0.15–0.20 | 0.153 (crest 0.162) | British Rowing, [Rigging for success](https://plus.britishrowing.org/2024/04/22/rigging-for-success-understanding-the-key-principles-and-adjustments/): 15–20 cm |
| Bottom of the swivel above the water | 0.22–0.26 | 0.258 | The rigging guides: 22–26 cm (Croker, via [rowperfect.co.uk](https://www.rowperfect.co.uk/)) |
| Oar length, from the end of the grip to the tip of the blade | 2.88–2.90 | 2.89 | British Rowing |
| Handle overlap with the oars square, 2 × inboard − span | 0.12–0.20 | 0.16 | Concept2 |
| Shoulder to grip, divided by arm length | ≤ 1 | | Physical: the arm reaches no farther than shoulder to palm |

The rig constants are in `rowplay_core::replay::row_equipment`. The test
`the_rig_the_shell_draws_follows_real_single_sculls` measures the five rig
values from the shell GLB. The sitting surface is the flat top of the pad
below the sitting bones, 10 mm below the crest of the pad (`SEAT_DATUM`).
That is the interpretation of "the lowest point of the seat" in this
project.

### Stroke

The rig and the posture of the athlete are one fit. The pins, the travel of
the seat, the trunk and the arms were set together to the published angles.
The joint ranges and the contact rows are limits of that fit.

| Row | Bound | Built value | Source |
| --- | --- | --- | --- |
| Oar angle at the catch, from square | 56.8–67.2° | 57.6° | [Holt et al. 2020](https://www.frontiersin.org/journals/sports-and-active-living/articles/10.3389/fspor.2020.589013/full), men's single sculls: 62.0 ± 5.2° |
| Oar angle at the finish, from square | 41.2–45.8° | 43.5° | The same: 43.5 ± 2.3° |
| Trunk to the stern at the catch, hips to neck | 20.0–29.0° | 27.8° | Kleshnev, [body segments in the world's best rowers](https://row2k.com/features/6309/rowing-science-analysis-of-angles-of-body-segments-in-the-worlds-best-rowers/): 24.5 ± 4.5° |
| Trunk to the bow at the finish | 21.9–30.7° | 29.7° | The same: 26.3 ± 4.4° |
| Triangles of one arm and scull through the other | 0 | 0 | Physical |
| Triangles of a hand and its handle through the trunk and the legs | 0 | 0 | Physical: the hands stop in front of the ribs |

- The arc of the oar is 101.1°. Holt et al. measured 105.4°.
- The seat travels 0.535 m. At the catch the shins are vertical and the
  knees flex 134°. Kleshnev gives 135° for race winners, as a knee angle of
  45.4°. No source that we read gives a slide length or the distance from
  the stretcher to the pins. The two follow from the fit.
- Holt et al. do not give the rig of their boats.
- The blade is 0.11 m below the water in the drive (`DRIVE_BLADE_DEPTH`),
  thus its top edge is covered.

### Crossing of the hands

The handles overlap by 0.16 m. In the middle of the drive and of the
recovery the hands cross.

- **Convention.** The left hand goes over the right hand and leads it. The
  oarlock of the left hand is 10 mm higher (Concept2,
  [Rigging](https://www.concept2.com/support/oars/rigging)). A
  [survey of the practice](https://www.rowingnews.com/?p=20584) gives 5 mm
  to 15 mm. The left hand is at +x, starboard.
- **Why 10 mm is not sufficient.** At the crossing the pins put one wrist
  only approximately 15 mm above the other. A hand is thicker than that.
  Thus the left hand also leads toward the stern.
- **Model.** `row_equipment::crossover_weight` is 1 near square and 0 from
  0.66 rad. It scales four small motions: the chest turns 0.17 rad, the
  clavicles move one shoulder ahead, one oar rolls more than the other, and
  the hull rolls with them.

### Hull

| Row | Bound | Built value | Source |
| --- | --- | --- | --- |
| Hull length | 7.08–8.645 | 7.8 | [Empacher](https://www.empacher.com/en/products/racing-boats/empacher-racing-single) 7.08–8.37 m (7.78–7.92 m for 75–90 kg). [Dudley Dix, Vision singles](https://dixdesign.com/visionshells.htm) 7.725–8.645 m |
| Hull beam at the waterline | 0.251–0.305 | 0.2755 | Peinert 9.9–11 in (0.251–0.279 m). [Falcon](https://falconracingamerica.com/boats/single-scull/), all single moulds 0.258–0.300 m, 7.8 m moulds 0.273–0.278 m. [Maas 27](https://www.maasboats.com/shells-2/single/) 12 in (0.305 m). Empacher 0.26–0.28 m |
| Hull beam, largest, without the gunwales | 0.317–0.375 | 0.346 | Falcon, "max width" (0.345 and 0.347 m for the 7.8 m moulds) |
| Gunwale breadth, outside | 0.400–0.440 | 0.4275 | Falcon, "gunwale max width" (0.425 and 0.430 m for the 7.8 m moulds). Maas 27: 16.5 in (0.419 m) at the washbox |
| Equilibrium residual | ±15.42 kg | | 15 % of the 102.81 kg load. This row is not acceptance. It only finds a float solve that does not work |

- The length of 7.8 m is a constraint of the shell. The test
  `the_hull_is_the_7_8_m_shell` holds it.
- The mid-body sections follow the Falcon 7.8 m moulds
  (`tools/blender/rowing_shell_steps/hull_lines.py`). The depth from the keel to the sheer
  is 0.2225 m amidships.
- The modelling steps put the water where the hull volume below it, at 1000 kg/m³,
  carries the load. The acceptance of the float is the beam at that
  waterline.
- The load is 14 kg of boat and 88.8 kg of athlete. The 14 kg is the World
  Rowing minimum for a single, as
  [Rowing Australia's 2025 appendix](https://rowingaustralia.com.au/hubfs/Appendix%2015%20-%20Boat%20Weights%20-%202025%20Update%20Final.pdf?hsLang=en)
  quotes it. The 88.8 kg is an estimate:
  [Busta et al. 2023](https://www.frontiersin.org/articles/10.3389/fspor.2023.1115336/full)
  give 91 kg at 1.899 m for heavyweight men, scaled to 1.876 m at their
  body-mass index.
- Falcon does not publish the fullness of the bottom. `FULLNESS` in
  `hull_lines.py` is the exponent of a superellipse, and its value is 2:
  an ellipse. A racing shell has a semicircular cross-section
  ([Wikipedia, "Racing shell"](https://en.wikipedia.org/wiki/Racing_shell)).
  With the waterline beam of Falcon, the load floats the hull at a draft of
  0.084 m.
- The freeboard at the cockpit is 0.075 m (`TOPSIDE`): the highest sheer
  that keeps the hips and the thighs of the athlete out of the gunwales.
  The hull is thus 0.159 m deep at the cockpit, against the 0.2225 m of
  Falcon (recorded mismatches, below).
- The rig, not the water, sets the seat. The heels are 0.06 m below the
  water, the lowest where the feet stay inside the inner skin. The sitting
  surface is 0.15 m above them, thus 0.09 m above the water, and the swivel
  0.168 m above it, thus 0.258 m above the water.
- The test `the_ends_stay_above_the_water` holds the bow tip and the stern
  tip above the water at the lowest heave and the largest pitch of the
  float (ADR 0037).

### Cockpit and contact

| Row | Bound | Source |
| --- | --- | --- |
| Slide rail spacing, centres | 0.165–0.28 (built: 0.165) | The track widths for the [Carl Douglas Lo-Glide seat](https://www.carldouglasrowing.com/item-lo_glide.html) |
| Footboard angle from the horizontal | 38–42° (built: 42°) | World Rowing, Basic Rigging: "between 38 and 42 degrees" |
| Hip skin to the solid of the hull, each side | ≥ 0 | Physical. Below the top of the gunwales, the skin stays inside their inner face. Outside that face, the skin stays above their top |
| Lowest foot skin above the cockpit floor, each foot | ≥ 0 at each phase and over the stroke; ≤ 0.002 at the finish | Physical: no skin in the floor, and the heels rest on it at the finish. The 2 mm is the tolerance of this project for "rest" |
| Sole skin to the face of the footboard, each foot | ≥ 0 at each phase and over the stroke; ≤ 0.002 at the finish | Physical, as for the floor |
| Lowest heel skin to the centre of its cup, in plan | ≤ 0.033 at the finish | Physical: the inner radius of the cup |
| Leg and foot skin inside the inner skin of the hull, at each step | ≥ 0 | Physical. The inner skin is the hull section inset by the 7 mm skin (`SKIN`), with the bottom raised by 7 mm. The hull node carries the law (`replayHullSections`, `rowing_shell::HullSections`) |
| Leg and foot vertices inside the closed parts of the boat | 0 | Physical. The closed parts are the gunwales, riggers, stretcher hardware, footboard, heel cups and slide rails |
| Seat rollers on the rails, least margin | ≥ 0 | Physical, at the two ends of the seat travel (seat z 0.357 and −0.178) |

Other built values that these rows depend on:

- The shoes are 13 cm apart, centre to centre
  (`pose::geometry::ROW_SHOE_CENTRES`), and point along the axis of the
  boat. The source is Postiglione and Draper,
  [Practical boat rigging](https://worldrowing.com/wp-content/uploads/2020/10/Practical-Boat-Rigging-Gianni-Postilione-Conny-Draper.pdf)
  (World Rowing, 2020, page 7): "1x: (13cm)". The heel cups are at the shoe
  centres.
- The hips bone is 0.108 m above the crest of the pad
  (`ROW_PELVIS_OVER_SEAT`). The foot target is 0.1303 m above the floor
  (`ROW_FOOT_OVER_FLOOR`) and 0.733 m along (`ROW_FOOT_ALONG`). Before the
  catch the heel leaves its cup, and the shoe turns on the ball of the foot
  (`ROW_BALL_AHEAD`).
- The recovery blade is 0.08 m above the water
  (`RECOVERY_BLADE_CLEARANCE`). The source is Valery Kleshnev,
  [Blade work profile during recovery](https://www.row2k.com/features/5655/blade-work-profile-during-recovery-by-dr-valery-kleshnev/):
  8–10 cm at mid-recovery.

### Recorded mismatches

Each of these is open, tracked in
[#259](https://github.com/shenghaoc/rowplay-qt/issues/259).

| Row | Published | Built value | Cause |
| --- | --- | --- | --- |
| Hull depth at the cockpit, keel to sheer | 0.2225. Falcon's 7.8 m single-scull moulds | 0.159 | With the elliptic bottom the hull floats at 0.084 m. Falcon's depth would put the sheer 0.14 m above the water and 0.04 m above the seat, where the hips and the thighs of this athlete go into the gunwales |

### Rows with no bound

The command prints these rows and the reason for each.

| Row | Reason |
| --- | --- |
| Shoulder breadth, hip breadth, skin top above the seat | Surveys (ANSUR II) measure them in an upright posture, not in the postures of the stroke |
| Cockpit opening and cockpit beam at the hips | Builders publish the waterline beam, which is a different breadth |
| Freeboard at the cockpit | No published value. The freeboard follows from the float |
| Gunwale top above the seat, seat width, stretcher width, feet breadth, knee spread, knee top, handle height | No published value |
| Leg skin to the nearest boat surface, leg skin to the oar grips | The distance has no sign. The closed-parts row keeps the legs out of the boat |
| Shoulder to grip in metres | The ratio to the arm length has the bound |
| Handle overlap at a phase | The value of Concept2 is for square oars, which has its own row |
| Stature divided by hull length | The two terms are fixed (ADR 0021 and the 7.8 m constraint) |

## Contact and joint tests

The command does not measure hand contact. These tests in
`crates/rowplay-viewmodel/tests/athlete_body.rs` hold it for the three
sports:

- `the_hands_close_on_every_step`: the solver residual of each hand to its
  grip target is less than 0.5 mm on each of the 2,001 steps. The test does
  not measure the skin against the drawn grip. The native-capture check in
  [the athlete](athlete.md) does that.
- `the_soles_reach_their_targets_on_every_step`: each sole is within
  0.5 mm of its target.
- `the_grip_seats_the_recorded_digits`,
  `the_skierg_thumb_wraps_onto_the_fingers` and
  `the_skin_carries_the_body_and_the_grip`.
- `the_skierg_poles_stay_rigid_and_planted_baskets_stay_put`.
- `the_skierg_pole_is_83_percent_of_stature`: the drawn tip, the top of
  the strap and the basket agree with the solver to 1 µm through a cycle.
- `the_rower_oar_yaw_is_solved_with_the_arm`.

The drawn pole is `assets/replay/authored/ski-pole.glb`
(`ski-equipment.blend`, `cargo xtask blender ski-pole`).
`ski_pole::validate_ski_pole` does a check of it in `build.rs`. Its length
from the tip to the strap attachment is 85 % of stature (`ski_equipment`). The basket is 0.026 m above
the tip (`POLE_BASKET_RISE`).

`the_legs_against_their_normal_ranges` in `athlete_checks.rs` reads the
hip and the ankle of each leg at each step of each sport. The convention is
that of the ISB (Wu et al., *J Biomech* 35, 2002, 543–548). The ranges are
in `joint_angles`. They are the normal passive ranges of Roaas and
Andersson for men of 30 to 40 years (*Acta Orthop Scand* 53, 1982,
205–208, Table 1, right side). Each limit is the mean plus 2 SD.

| Angle | Range |
| --- | --- |
| Hip flexion | −20.0 to 136.9° |
| Hip adduction | −52.8 to 45.1° |
| Hip internal rotation | −47.2 to 49.0° |
| Ankle dorsiflexion | −54.7 to 26.9° |
| Foot inversion | −36.8 to 41.5° |
| Knee flexion | 0 to 135° (AAOS) |

The legs of the rower must stay in each range at each step. Roaas and
Andersson measured the hip rotation prone, with the hip extended. The test
applies that range at each hip flexion.

## Reference photographs

The photographs show how a real single scull looks at the catch, the
finish and the recovery at half slide. The repository holds links and
judgements only.

- Do not store, trace, crop, composite or overlay a photograph. No asset
  takes data from one.
- Do not copy branding, one athlete or the shell of one manufacturer.
- Compare the replay at the phase of a photograph with the photograph, by
  its link. Adjust for the judged camera.
- Take each dimension from `cargo xtask hero-fit`. A photograph does not
  set a dimension. Do not tune anatomy to one picture.
- Each phase has two or more athletes and two or more views.

Each photograph is on Wikimedia Commons. The file page gives the author
and the full licence terms.

| Id | Photograph | Licence | Athlete | What it shows |
| --- | --- | --- | --- | --- |
| `catch-henley` | [Mahe Drysdale, Henley 2009](https://commons.wikimedia.org/wiki/File:Mahe_Drysdale.JPG) | CC BY-SA 3.0 | tall heavyweight man | Full compression at the catch, shins almost vertical, arms long, blades at entry. The full hull and the two riggers in profile |
| `catch-skifarka` | [Skifařka](https://commons.wikimedia.org/wiki/File:Skifa%C5%99ka.jpg) (2020) | CC BY-SA 4.0 | woman | The catch from the front quarter. Knees and shoulders against the cockpit |
| `catch-ouse` | [Scull, Great Ouse](https://commons.wikimedia.org/wiki/File:Scull.jpg) (2005) | CC BY 2.0 | masters man | Near the catch (three-quarter slide), blades square, from astern. The rigger span against the shoulders, the knees against the gunwales |
| `finish-griskonis` | [Ruder-EM 2016, 79](https://commons.wikimedia.org/wiki/File:Ruder-EM_2016_79.JPG) | CC BY-SA 4.0 | heavyweight man | The finish from abeam: legs flat, layback, handles at the body. The overlap and the height of the hands |
| `finish-lobnig` | [Ruder-EM 2016, 81](https://commons.wikimedia.org/wiki/File:Ruder-EM_2016_81.JPG) | CC BY-SA 4.0 | woman | The same phase and view with a smaller athlete in the same regatta |
| `finish-tiber` | [Lorenzo Porzio in a single on the Tiber](https://commons.wikimedia.org/wiki/File:Lorenzo_porzio_singolo.jpg) | CC BY 3.0 | man | The finish from astern. Shoulder and hip breadth against the cockpit, hands at the ribs, rigger height above the gunwales |
| `halfslide-malaren` | [Singelsculler 2006, Mälaren](https://commons.wikimedia.org/wiki/File:Singelsculler_2006.jpg) | CC BY-SA 3.0 | club man | The recovery near half slide from above, blades feathered. The seat, the knees and the gunwales in plan |
| `halfslide-lussier` | [Pascal Lussier, 2015 World Championships](https://commons.wikimedia.org/wiki/File:Pascal_Lussier,_2015_-_World_Championships.JPG) | CC0 | international man | Half slide with the oar almost perpendicular. Drive or recovery is not clear, thus use it for body proportions only |
| `halfslide-martin` | [Ruder-EM 2016, 80](https://commons.wikimedia.org/wiki/File:Ruder-EM_2016_80.JPG) | CC BY-SA 4.0 | heavyweight man | Late recovery (three-quarter slide), blades almost square, from the stern quarter. Knee height against the gunwales and the riggers |

The judged camera of each photograph is an estimate from the picture, to
frame a capture. Bearing 0 is ahead of the bow. Bearing 90 is abeam with
the athlete toward the left of the picture. Bearing 180 is astern. Bearing
270 is abeam with the athlete toward the right. Bearing, elevation and
vertical field of view are in degrees. Distance and target (x, y, z) are
in rig metres.

| Id | Bearing | Elevation | Distance | Field of view | Target |
| --- | ---: | ---: | ---: | ---: | --- |
| `catch-henley` | 90 | 3 | 15 | 15 | 0, 0.43, 0.2 |
| `catch-skifarka` | 150 | 4 | 21 | 8 | 0, 0.43, 0.3 |
| `catch-ouse` | 180 | 3 | 18 | 8 | 0, 0.43, 0.3 |
| `finish-griskonis` | 270 | 15 | 28 | 12 | 0, 0.28, 0.0 |
| `finish-lobnig` | 270 | 15 | 28 | 12 | 0, 0.28, 0.0 |
| `finish-tiber` | 180 | 5 | 10 | 15 | 0, 0.48, 0.2 |
| `halfslide-malaren` | 295 | 25 | 11 | 30 | 0, 0.28, 0.0 |
| `halfslide-lussier` | 285 | 5 | 38 | 3 | 0, 0.43, 0.2 |
| `halfslide-martin` | 120 | 15 | 32 | 12 | 0, 0.28, 0.0 |

## Open work

All items are tracked in #259 unless the item says differently.

- **Visual acceptance.** Compare the chase camera in Qt with the reference
  photographs at the catch, the finish and half slide. Answer this
  question: does the athlete in the boat look like a real single scull?
  Include the shape of the bow and the stern, and the SkiErg pole.
- **Rendered-skin contact.** Examine the posed skin at the contacts of the
  three sports.
- **The three recorded mismatches** above.
- **Pole strap.** The strap is a rigid loop on the grip. It does not
  follow the wrist.
- **Rigid foot.** Not tracked in an issue. The athlete has no toe joint.
  Before the catch the whole shoe turns on the ball of the foot. A real
  shoe bends there. A toe joint in the athlete is the correct repair.
- **Skin at the catch.** The knee shape has its key at less flexion, and
  17.2 % of the skin of the knee is thin at the catch
  (`athlete_deformation.rs`).
- **Sources that were not read in full.** Not tracked in an issue. The
  ergonomics table (Scribd), the British Rowing page and the row2k articles
  are quoted from a search index. The World Rowing bye-law for the 14 kg minimum was not read. Read
  each source before you quote it in a different document.
