# Phase 5c — Quality tiers and polish: tasks

- [ ] T1 `replay::quality` tier-settings resolver in the view-model + unit
  tests against the environments README table and `budgets()` (R1.1, R1.2).
- [ ] T2 Scene wiring: MSAA, shadows, conditional texture sets, instance
  caps; Settings quality picker + persisted preference (R1.1–R1.3).
- [ ] T3 Governor integration: sampling in `tick`, sticky degradation,
  manual override, diagnostics strip (R2.1–R2.3, R4.2).
- [ ] T4 Ghost group + race gap/verdict overlays + compare control + rival
  file import (R3.1–R3.4).
- [ ] T5 Reduce-motion polish for camera and particles (R4.1).
- [ ] T6 Bench mode + per-sport per-tier measurements on hardware GL, PR
  table with GPU string and env, roadmap exit note (R5.1).
- [ ] T7 Docs: source map, roadmap, qtbridge notes; CI validation record
  (R5.2).

## Follow-ups

- [x] T8 The race gap is worded with the web's `replay.ahead` /
  `replay.behind`, as R3.3 asks (R3.3 and the "Ghosts" design paragraph said
  "render from Rust strings"; they now say what both overlays do, the verdict
  having moved to QML in the design system). It was English built in Rust
  ("20 m (0:04 ahead)") in every language, with a "—" under half a metre that
  the web never shows. Rust now passes `ahead|metres|seconds` or
  `behind|metres|seconds` (`hud::race_gap_bundle`, rounded as the web rounds,
  with `Math.round` and `toFixed(1)`), and QML words it. A level race counts
  as ahead, as on the web. Two differences from the web remain (the source
  map's "Race gap" divergence): the gap stays beside the verdict at the
  finish, and the web's coloured pill is not ported. The native gate (Apple
  M5, light) shows the change where a ghost is loaded and nowhere else:
  `replay-ghost` and the 24 phase shots and close-ups differ in the HUD's
  lower row only, "1 m (0:00 behind)" becoming "▼ behind by 1m (0.1s)".

- [x] T9 Compact localized gaps: at the compact width class the gap has
  its own full-width wrapping row below a two-column grid of metric chips.
  The full runtime gate visits a 480 px ghost replay in all six locales, asserts the visible
  gap and all four chips stay inside the HUD without overlap, and captures
  each locale. This covers the longer Spanish wording found in PR review.
  The compact two-column grid also accommodates Windows font metrics;
  the first fix kept all four chips in one row and failed the Spanish
  bounds assertion on Windows CI.
  CI installs Noto CJK fonts for these measurements and retains all six
  locale captures in its screenshot artifact; missing-glyph boxes cannot
  substitute for Chinese or Japanese visual validation.

- [x] T10 The verdict names the rival session (#79). QML passed `{date}`
  and `{distance}` to `replay.raceVerdictWinSession` / `LoseSession` as
  empty strings, so it read "You beat your   by 3.2s". The replay backend
  now exports the ghost workout's `ghostDateText` / `ghostDistanceText`,
  formatted like the web's `fmtDate` / `fmtDistance`. The date follows a
  language or time-zone change. The distance is the web's `fmtDistance`
  whatever the preferred unit, because the template writes its margin in
  metres and miles beside it would mix units. Unit tests pin the labels for
  demo 1002 and the `fmtDistance` cases. The full gate walk
  seeks the ghost race to the finish at step 61, logs the verdict, and
  seeks back before the tier captures. Demo 1001 against 1002 reads "You
  beat your May 24, 2026 5.00 km by 49.5s (you finished 214 m ahead)".
