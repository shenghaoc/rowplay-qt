# ADR 0034 — The workout clock, the standing start and the finish glide

Status: accepted

## Context

The playback started at the first logged row, and the ghost started at its
own first row. The scene distance went from the first row with the speed of
that row, thus the athlete started in motion at some metres from the start
line. At the last row the playback stopped. The race gap in seconds was
the difference of two elapsed times from two first strokes.

## Decision

- **The workout clock.** The playback time is the time of the workout, from
  0 s. The line of the HUD starts at (0 s, 0 m) (`engine::logged_line`). A
  last sample at the logbook time and distance ends it where the rows end
  earlier (`engine::workout_line`). The HUD total is the logbook time.
- **The standing start** (`replay::travel`). At 0 s the athlete is on the
  start line, at rest, at the catch. The RowErg blades are squared and
  buried. The first stroke is the solution from rest of the equation of
  motion of ADR 0033. In a stroke in motion the legs start the drive
  before the catch, thus the body turns from the recovery to the drive
  some 0.01 of a cycle before it: the first stroke starts there, with the
  body at rest, and its cycle runs from that turn to the end of the
  stroke. The start runs to the end of the drive of the second stroke,
  where a row of a log of strokes ends (ADR 0035). The first stroke has
  the largest force that lets the hull meet the second row, and the second
  one the force that puts the hull on that row. Where the first row is
  several strokes (a split), the force is that of a steady stroke at the
  speed of the row. The periodic surge takes over from the end of the
  start. At that seam the slope of the mean curve makes the speed
  continuous. A workout that ends before the end of the second drive is
  all start: one force puts the hull on its last row.
- **The blade hold.** From rest the legs move the body to the bow faster
  than the push moves the system, thus the hull would go back. A squared,
  buried blade in still water gives the force that stops the pin going
  back. The equation of motion has this force as a one-sided constraint
  `H ≥ 0`: it is 0 while the hull moves forward, and it holds a hull at
  rest while the force that holds it is not negative. It is not a clamp on
  the output. On the SkiErg and the BikeErg the static friction holds the
  athlete at rest. The hold acts at 73 of the 1,025 points of a first
  stroke of 2 s at 30 spm (0.14 s), with a peak of 0.78 kN. In a stroke in motion the slowest hull
  speed is 2.2 m/s or more from 18 to 40 spm, thus the hold never acts
  (`the_blades_hold_the_hull_only_at_the_start`). The water lets the
  blades go where the hold is 0, and the hull comes to rest where its speed
  is 0, each inside a step of the solution. With these events at a whole
  step only, the distance of the start had steps of up to 1.3 mm as a
  function of its force, and no force put the hull on some first rows
  (`the_start_distance_is_continuous_in_its_force`,
  `the_hull_moves_off_inside_a_step`).
- **The finish glide.** After the last row no force acts, and the distance
  has a closed form from the speed at the last row:
  - RowErg: `d = d_end + (m/k)·ln(1 + k·v_end·τ/m)`.
  - SkiErg and BikeErg: with the friction `a` and the drag `b` for each
    kilogram, `V = √(a/b)`, `ω = √(ab)` and `θ0 = atan(v_end/V)`,
    `d = d_end + ln(cos(θ0 − ωτ)/cos θ0)/b` until the athlete stops at
    `τ = θ0/ω`.
  The playback shows 6 s of glide (`FINISH_GLIDE_SECONDS`). This is a
  presentation choice: the HUD holds the final figures and the verdict for
  the time to read one line, and a RowErg boat at 4.5 m/s loses 45 % of its
  speed in it. A HUD that the playback hid comes back at the finish and
  stays in the glide (`Replay.finished`). A seek covers the glide.
- **The rest pose**, from the existing channels. The RowErg goes to the
  finish with the blades feathered flat on the water. The SkiErg stands
  upright after the pole-off. The BikeErg is a fixed-gear track bike: the
  cranks turn with the wheel at the development of the last row.
- **The exact race gap.** The gap in seconds is the time since the leader
  was at the current logged distance of the trailer
  (`race_gap::race_gap_seconds`). It is positive when the player leads. The
  two share the workout clock: a trailer that has finished a shorter
  workout stays where it is and the gap grows until the leader finishes. At
  one distance, the gap is the time between the two arrivals there: 0 for
  two athletes that rest there together, and the margin at the finish of
  one target distance.
- **The ghost** is on the shared workout clock, with no offset for a first
  stroke.
- **One reference body.** The three sports have one athlete of 88.8 kg:
  Busta et al. 2023 give 91 kg at 1.899 m for heavyweight men, scaled to the
  stature of 1.876 m at their body-mass index. It is an estimate. Each sport
  adds its equipment:
  - RowErg: the boat, 14 kg (World Rowing minimum), and two sculls of
    1.4 kg (Kleshnev, RBN 2002/04). Drag factor 3.19 N·s²/m² (Kleshnev).
  - SkiErg: skis, boots and poles, 2.44 kg (Lundin and Stoner). Glide
    friction 0.0241 (Tjørstad et al. 2022), drag area 0.44 m² (Ainegren and
    Jonsson 2018), dry air at −4 °C.
  - BikeErg: a track bike of 6.8 kg (UCI minimum, Art. 1.3.019; no measured
    mass was found) and 1.6 kg of wheel inertia (Danek et al. 2021, §5.6).
    Rolling friction 0.0025 and drag area 0.258 m² (Martin et al. 2006;
    no measure of an endurance rider in the drops was found). Air
    1.179 kg/m³ (Kordi et al. 2024).
  The rider of 78.8 kg and the skier of 75.3 kg are gone.

## Consequences

- The race gap and the ghost alignment differ from rowplay and
  rowplay-studio. The fixtures `replay-race-gap-parity.json` and
  `replay-race-result-parity.json` hold the new values. This is a fix to
  port back to rowplay.
- The timeline gives a row of no time the time of one stroke
  (`normalize_entry`), thus the later rows are not at their logged times
  there, and the scene is marked as guarded (roadmap). The mean curve
  stays on the samples.
- The surge validation of ADR 0033 (the speed range and the time of the
  minimum) is measured with the row at the end of the drive (ADR 0035).
