# rowplay-qt roadmap

This document gives the state of the application and the open work.

## Status

| Area | What the application does |
| --- | --- |
| Logbook and analytics | The sidebar, the dashboard, the workout detail and the stroke charts show the cached workouts. Rust formats each value. |
| Sync and cache | The app syncs the Concept2 Logbook with the user's token into a SQLite cache. The OS keychain holds the token. Log out deletes the cache and the token. Demo mode needs no account. |
| Replay, per sport | RowErg, SkiErg and BikeErg replay in 3D with a transport, a chase camera, a HUD and four quality tiers. A ghost of the same sport gives a race gap and a verdict. |
| Venues and surroundings | The RowErg basin is an authored asset: terrain, plants, structures, course dressing, a cloud sky and water with a reflection. The SkiErg terrain, snowdrifts, conifer forest and structures are an authored asset on its vendored venue. The SkiErg has a sky with clouds and a sun, and a depth fog. The BikeErg velodrome is an authored asset: a 250 m track and its hall, with baked light. A reflection probe lights the athletes and the equipment from the hall. |
| Athlete | Rust poses one modelled athlete. The SkiErg pull blends keyframed reference strokes. `just hero-fit` holds the fit of the athlete in the boat. |
| Water effects | RowErg has a wake, catch spray and drive mist. SkiErg has a snow trail and pole spray. BikeErg has no effect. The effects are off at Low and under reduce motion. |
| Live mode | Settings can start a poll of the newest Logbook page at a fixed interval, with a backoff after a failure. |
| Packaging, Linux | CI builds an AppImage and does a launch check. A release draft attaches it. |
| Packaging, macOS | CI builds a `.app` and a `.dmg` and does a launch check. |
| Packaging, Windows | CI builds an installer and a portable zip and does a launch check. |
| Design system | Controls use the native Qt style: macOS, FluentWinUI3 on Windows, Fusion on Linux. `Theme` holds the content tokens and five width classes. Menus and dialogs have access keys on Windows and Linux. |
| Internationalisation | Six languages (en, zh, ja, de, es, fr) change while the app runs. The catalogues are ID-based. |

## Open work

### True scale of the course

The RowErg and the BikeErg move one metre for each logged metre on the
lines that their venues export (ADR 0030). The SkiErg moves on the scaled
loop, at 0.19 of its logged speed.

- **SkiErg.** Waits for a route from its venue. No such export is planned.

### Athlete, hero fit and water effects

All items in this section are tracked in #259. That issue holds the full
list and the measured values. Unless an item names a different document,
its design is in [athlete.md](athlete.md).

- **RowErg and BikeErg arms.** Move them to reference strokes with IK, as
  the SkiErg has. After the finish, the RowErg wrists and shoulders go out
  of their normal ranges. Design: [athlete-motion.md](athlete-motion.md).
- **Forearm twist joints.** The design is accepted and not built. Build
  them after the item above.
- **Clavicle share.** The clavicle does not take its share of the arm
  swing.
- **Hand grip.** The seat of the hand on the SkiErg grip puts the thenar
  12 mm into the grip (#362). The BikeErg thumb has no seat. On each sport, the contact counts of the
  helpers and of the skin are different.
- **Deformation.** The shoulders and the flexed hip crease. The SkiErg arm
  rolls between steps, which is a defect of the pose solver.
- **Hero-fit mismatches.** The hull is 0.159 m deep at the cockpit, against
  the 0.2225 m of Falcon's moulds.
  Design: [hero-fit.md](hero-fit.md).
- **Visual acceptance.** Compare the chase camera with the photographs of
  real single sculls. Examine the contact of the rendered skin on the
  grips and the pole. The numbers do not prove the look. Design:
  [hero-fit.md](hero-fit.md).
- **Water effects acceptance.** Examine the two themes and all tiers,
  measure the frame time on the Intel UHD 630 and the Apple M5, and tune
  the emit rates. The SkiErg snow trail is almost invisible on the light
  theme. Design: [water-effects.md](water-effects.md).
- **Hull-side foam and blade puddles.** These are not built. The owner
  decided against blade puddles until the acceptance above is complete.
  Design: [water-effects.md](water-effects.md).

### Replay

- **Bench with venue instancing.** Measure the frame cost for each sport
  and tier on the Intel UHD 630 (native Wayland, 144 Hz, ghost on). No
  measurement exists with instancing on. If Medium is more than the 22 ms
  governor budget at p95, move the tier ladder down. Measure the stall
  rate also.
- **Replay entry on hardware.** Run the `entry` gate profile with
  `ROWPLAY_REPLAY_TRACE=1` on Windows D3D11 and on Linux iris. Then set a
  hardware budget. Only the llvmpipe times are known.
- **Captures on hardware OpenGL.** On Intel iris, the gate captures of the
  replay are blank or stale. The capture check refuses them, but the cause
  is not known. Tracked in #102.
- **Wrists at full speed.** Examine the catch, the finish and the feather
  in motion on the three sports and on the ghost. Held frames cannot show
  a stiff wrist. It is not known if this applies to the modelled athlete.
- **Rival controls.** The interface has no control that selects a rival or
  imports a rival file. Only the gate walk loads a ghost. The CSV, TCX and
  FIT parsers are in `rowplay-core`.
- **Native venue builder.** The SkiErg venue is a vendored asset with no
  generator in the repository. A builder ported from
  `renderer3dEnvironment.ts` can replace it. Decision: ADR 0020.
- **Velodrome spectators.** The hall has no spectators. They are work for
  the effects stage. Decision: ADR 0029.
- **Velodrome scoreboards.** The two scoreboards are blank. A live picture
  is not built.
- **Velodrome seats.** Each seat is one quad. A seat with a back and a
  pan is not modelled.
- **Course ring segments.** The tiers use 48, 72, 96 and 144 segments
  (Studio). The SkiErg course reads
  `course_ring_segment_count`. The web uses 48, 80, 112 and 160.
- **SkiErg snow height.** A pole tip plants at 0.055 (`SKI_CONTACT_Y`), and
  the lanes of the course are at 0.02, the height that the skis stand out
  of. Thus a planted tip is 3.5 cm above the snow.
- **Tools cleanup.** The test
  `constants_match_the_web_source_when_the_reference_checkout_exists` in
  `replay/camera.rs` reads `reference/rowplay` with no check of the pin or of
  local edits.
- **Single-scull rig in rowplay.** The rig and the cockpit of the real
  single scull are not ported back to the web application.
- **Workout clock in rowplay.** The workout clock, the exact race gap and
  the ghost on the shared clock (ADR 0034) are not ported back to the web
  application. The fixtures `replay-race-gap-parity.json` and
  `replay-race-result-parity.json` hold the new values.
- **Rows of no time.** The timeline gives a first row at 0 s the time of
  one stroke (`normalize_entry`). Rows at one time later in a log join into
  one row (ADR 0035).
- **Rows to strokes in rowplay.** Rows at the end of the drive and the
  strokes of a row (ADR 0035) are not ported back to the web application.
- **First rows of the demos.** The demos log their first row a full stroke
  after the start. A PM logs it at the end of the first drive
  (`docs/rows-and-strokes.md`), thus the hull from rest is 0.9 to 2.6 m
  behind the first demo row.
- **Rests and pauses in rowplay.** The rests on the clock and the scene in
  parts (ADR 0036) are not ported back to the web application.
- **The rest distance.** What the PM counts as the rest distance of an
  interval is not confirmed (`docs/rests-and-pauses.md`). A log with rests
  and their rest distances, with a licence that allows a copy, would test
  the reading.

### Logbook and analytics

- **Detail features.** Heart-rate import, annotations, the comparison
  panel, and file actions with export are not built.
- **Stroke chart.** The heart-rate stroke chart draws only the first
  segment. `hrSegmentsJson` exports all segments.
- **Time zone picker.** The picker shows no region groups.
- **Translations.** An AI agent must review each catalogue in `i18n/`
  against the English source: the meaning, the register, the terms already
  in use and the style rules of the repository. It files each finding as an
  issue. No person is a gate for this review.
- **Annotation store.** There is none. When one is added, the sign-out
  must clear it.
- **Dead field.** `DashboardSummary.challenge_distance` has no reader.
- **Race predictor.** `performance_predictor` is Paul's Law with a personal
  fit, but no view shows it. The view must say which rule a table uses
  (`PredictionRow::basis`). The web and Studio still compute Riegel's power law under
  the name of Paul's Law; the correction is to be ported back. No published
  equivalent of Paul's Law for the SkiErg or the BikeErg was found; replace
  the fallback when one exists.

### Live mode

- **Visibility decision.** The poll runs at the same interval when the
  window is hidden, which is more frequent than the web. The owner must
  select one of three options: follow the window state as the web does,
  poll only on focus, or remove live mode. Nothing sets `tab_visible`.
- **Verification on real data.** Live mode and its Qt runtime were not
  examined against real uploads. This work waits for the owner's erg.
- **Demo mode.** A demo poll returns no workout. The port of the web's
  `generateMockWorkout` is not built.

### Packaging

- **Release attachments.** `release.yml` does not obey the release policy
  of ADR 0014 yet. The change waits for the owner's approval.
- **Signing and notarisation.** The owner must decide. ADR 0014 lists what
  each one needs.
- **Qt messages in the log file.** The messages of Qt and QML do not go to
  `rowplay-qt.log`, because the bridge has no message handler. Tracked in
  #193.
- **Windows console.** A start from a terminal shows no output. The fix
  (`AttachConsole`) needs `unsafe` code and an ADR.
- **Other packages.** Flatpak is deferred (ADR 0012). macOS x86_64 and
  Linux aarch64 wait for qtbridge support.
- **macOS bundle size.** The bundle is 215 MB. Remove the unused parts of
  its `QtQuick` QML tree.
- **Fedora host.** On Fedora 44, the pinned linuxdeploy tools make a
  broken AppImage (ADR 0018).

### Design system and platforms

Design: [design-system.md](design-system.md).

- **Windows defects.** The focused sidebar row is unreadable in light mode
  and under the contrast themes (#309). In Settings, Tab does not scroll the
  focused control into view (#310), and a hidden control keeps the focus
  (#311). Under the Desert theme, text fields have no visible border (#313).
  The interface does not follow the Windows text size setting. Tracked in
  #331. The API token field and the workout list report an empty name to UI
  Automation. Tracked in #332. An AI agent found these with tooling on one
  build (commit `7cee553`); no person examined the Windows interface.
- **macOS check.** No check of VoiceOver, the menu bar on screen, real key
  presses or the System Settings toggles ran. An agent with computer use on
  a Mac must do them. It does not need to hear VoiceOver:
  - The caption panel shows the spoken text on screen, for screen captures
    (VoiceOver Utility → Visuals → Panels and Menus → Show caption panel).
  - Accessibility Inspector or the AX API gives the attributes of each
    element: `AXRole`, `AXTitle` or `AXDescription`, and `AXValue`. These
    are the values of `kAXRoleAttribute`, `kAXTitleAttribute`,
    `kAXDescriptionAttribute` and `kAXValueAttribute`
    ([Apple's attribute constants](https://developer.apple.com/documentation/applicationservices/carbon_accessibility/attributes)).

  Tracked in #66.
- **Access keys on screens.** The push buttons and the settings rows have
  no access keys. Each settings row needs a `Shortcut`, because Qt Quick
  has no buddy. Decision: ADR 0019. Tracked in #104.
- **Access keys, checks.** An agent with computer use must do a native
  check on KDE Plasma (Wayland) in en and in zh or ja. The underlines are
  missing after a change of the UI language, until the next start (#312, a
  defect of Qt). The test
  `crates/rowplay-viewmodel/tests/access_keys.rs` checks that no two access
  keys in one menu or dialog have the same letter, in each of the six
  catalogues.
- **Plasma contrast.** Plasma reports no contrast preference to Qt, thus
  the high-contrast variant does not start there. Decision: ADR 0018.
- **Live-mode spinner.** The spinner uses the Basic style, because the
  macOS style needs the WebP plugin and no Qt installation of the project
  has it.

### Other open issues

| Issue | Subject |
| --- | --- |
| #268 | The rival FIT reader must make the data CRC trailer mandatory. |
| #189 | Move the rowplay pin forward and port the web's PB-by-pace and rest-split changes. |
