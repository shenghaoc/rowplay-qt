# Evidence: the desktop supplement stack (refs #65 and #64)

Captures and accessibility-tree reports for the three stacked pull requests
`claude/sleepy-johnson-mh60bs` (per-language supplement),
`claude/sleepy-johnson-mh60bs-65` (`settings.demoMode`, `common.back`) and
`claude/sleepy-johnson-mh60bs-64` (`replay.noStrokeDataHint`). Evidence only:
this branch shares no history with `main` and is never merged.

All data is the app's deterministic demo data. Taken on 2026-12-02 in a Linux
container: Ubuntu 24.04.5, Qt 6.11.3, Xvfb `-screen 0 1280x800x24`, Mesa
llvmpipe (`QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1`), no window manager.

| Commit | What |
| --- | --- |
| `43b10f2` | `main`, the stack's base: the "before" captures (quick gate walk) |
| `0ba8bdf` | the stack's top (`-64`, containing all three): the "after" captures (full gate walk with phase shots) and every AT-SPI run |

## `pr65/`

- `settings-en-before-after.png`: the gate walk's `settings` capture, cropped,
  on `main` and at the stack's top. The switch read "demo mode" (the web's
  lower-case `common.demoMode` badge) and reads "Demo mode".
- `settings-en-de-ja.png`: the same row in English, German and Japanese, from
  the AT-SPI runs.
- `atspi-labels-{en,de,ja}.json`: what the accessibility tree exposes. The
  switch and its label are named by `settings.demoMode`; after pressing Replay
  on the first workout, the replay toolbar's back button is a push button named
  by `common.back` ("Back", "Zurück", "戻る"), and no push button carries the
  old `replay.closePanel` name.

## `pr64/`

- `detail-nostrokes-en-before-after.png`: the gate walk's `detail-nostrokes`
  capture (workout 9001, "5000m steady", no per-stroke data), cropped, on
  `main` and at the stack's top.
- `detail-nostrokes-de-ja.png`: the header's trailing column in German and
  Japanese. The Japanese text wraps to two lines within the column's cap.
- `atspi-hint-{en,de,ja}.json`: workout 9001 selected (date filter
  2024-01-14, then a click on its list item). The Replay push button is
  neither focusable nor sensitive and its description is the reason; the
  reason itself is a `label` node, the next node after the button in the
  tree's reading order, with nothing between them.

## `scripts/`

The probes that wrote the JSON (pyatspi with the system Python 3.12, run as
`xvfb-run -a -s "-screen 0 1280x800x24" dbus-run-session -- scripts/a11y_langs.sh`
with `QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1`). Their paths are that container's.
No screen reader was run with speech: the reports are the tree that Orca reads,
not Orca's output.
