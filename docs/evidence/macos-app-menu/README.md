# macOS application menu evidence (#80)

The packaged `rowplay-qt.app`'s application menu, open, in English and
German, beside TextEdit's German menu for Apple's wording. Read ADR 0013's
"Application menu titles" and the "macOS Settings title" divergence in
`docs/source-map.md` for what the titles are and where they come from.

| File | Shows | SHA-256 |
| --- | --- | --- |
| `app-menu-en.png` | rowplay at start-up in English: About rowplay, Settings… (⌘,), Services, Hide rowplay (⌘H), Hide Others (⌥⌘H), Show All, Quit rowplay (⌘Q) | `55ba7a40d3d8977925c8a07fe69f2304322b0e3a171a32e6facbcd584f7e78f6` |
| `app-menu-de.png` | rowplay at start-up in German: Über rowplay, Einstellungen … (⌘,), Dienste, rowplay ausblenden, Andere ausblenden, Alle anzeigen, rowplay beenden | `be07095632e0edc6a29a0d95d775451cde578780f2980beeb4a267b9e8396f0c` |
| `textedit-menu-de.png` | TextEdit in German, for comparison: its Settings item reads "Einstellungen …", with the same space | `140e740ea9fb60ea7584e95a46d908fc54bf85bb2041d262aefa3a3947394514` |

- **Where:** the macOS leg of the release workflow, dispatched on this
  pull request's branch:
  [run 46989733325](https://github.com/shenghaoc/rowplay-qt/actions/runs/46989733325),
  job `Package (macos-26)`, GitHub's `macos-26` runner (macOS 26.7.2,
  Qt 6.11.2), 2026-12-02, artifact `macos-app-menu`.
- **How:** `tools/package/macos-app-menu.py`. It starts the packaged app
  with its language set in a throwaway preferences file, opens the
  application menu with a real mouse click (a CGEvent), and captures the
  screen's top-left 720×420 points with `screencapture`. The same run read
  every item's title through the accessibility API in all six languages; its
  report is in the run's step summary.
- **Checked from the bytes first:** every pixel is opaque. Against the
  closed-menu captures of an earlier run, each capture changes one rectangle
  hanging from the menu bar, x 31–248 in English and x 31–282 in German:
  the German menu is 34 points wider, as its longer labels need.

## A live language switch

Read in a later run of the same workflow on the same runner image,
[run 47000975510](https://github.com/shenghaoc/rowplay-qt/actions/runs/47000975510)
(job `Package (macos-26)`; the report is in its log and step summary). The
script starts the app in English, opens the settings with ⌘,, scrolls them
to the language picker and picks Deutsch with a click, two Down presses and
Return. It reads the application menu through the accessibility API:

| Stage | About | Settings | Services | Hide | Hide Others | Show All | Quit |
| --- | --- | --- | --- | --- | --- | --- | --- |
| start-up (en) | About rowplay | Settings… | Services | Hide rowplay | Hide Others | Show All | Quit rowplay |
| right after the switch | About rowplay | **Einstellungen …** | Services | Hide rowplay | Hide Others | Show All | Quit rowplay |
| after Finder took focus and gave it back | **Über rowplay** | **Einstellungen …** | **Dienste** | **rowplay ausblenden** | **Andere ausblenden** | **Alle anzeigen** | **rowplay beenden** |

That is what Qt's source predicts (ADR 0013, `docs/qt-bridges-notes.md`).
The run's captures of these stages are in its `macos-app-menu` artifact
and are not copied here. In that run TextEdit's German menu bar could not
be found ("Invalid index"); the cause is unexplained. The two runs before
it read TextEdit's German Settings title as "Einstellungen …", with the
same code points as rowplay's.

The captures show the deterministic demo library only. They are generated
from this repository's code under its licence.
