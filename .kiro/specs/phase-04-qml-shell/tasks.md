# Phase 4 — QML shell: tasks

Spec first, then one small commit per deliverable. Two stacked PRs: 4a on
`phase-4a-shell` (off `main`), 4b on `phase-4b-screens` (off `phase-4a-shell`).

## PR 4a — foundation

- [x] Write the Phase 4 spec (requirements, design, tasks) and commit it before
      any code.
- [x] `crates/rowplay-viewmodel`: crate skeleton (forbid unsafe, pedantic
      lints, SPDX headers), added to `default-members` and the Qt-free CI job.
- [x] `viewmodel::nav`: `DetailNavigationState` port with unit tests
      (re-expressed from Studio's `ReplayNavigationTests`).
- [x] `viewmodel::dates`: six-language month/day-name tables + `fmt_date_short`
      / `fmt_date_full` / `fmt_time_of_day` on core datetime, with tests.
- [x] `viewmodel::settings`: language list, grouped timezone list (chrono-tz),
      unit mapping and validation, with tests.
- [x] `rowplay-platform::preferences`: add the `language` preference
      (default `en`), round-trip test.
- [x] Theme: `qml/RowPlay/Theme.qml` singleton porting `DesignTokens.swift` +
      `DESIGN.md` (palette light/dark via `Qt.styleHints.colorScheme`, metric
      colours, spacing, radii, typography scale, delta-colour helper).
- [x] Fusion style: `qtquickcontrols2.conf` in the qrc; palette coloured from
      `Theme.qml`.
- [x] Backend singletons: `Settings` and `Sync` (thin adapters; `hasToken`
      only; keyring save/disconnect; preferences persistence).
- [x] Sync worker thread: `std::thread` + `mpsc` + `QmlMethodInvoker`
      (`pumpEvents` slot), cancel via the coordinator `AtomicBool`; findings
      recorded in `docs/qt-bridges-notes.md`.
- [x] App shell: `Main.qml` `ApplicationWindow` (title, 1000×680 minimum),
      split view with sidebar/detail placeholders, toolbar (sport filter,
      reload, settings), keyboard shortcuts, empty state.
- [x] Settings screen: token section (password field, save, disconnect with
      confirmation), preferences (units, timezone, language), demo-mode
      toggle, sync section (progress, cancel, last result).
- [x] i18n: the retired locale generator (ADR 0020) (six locales → ID-based `.ts`, English
      fill, `--check` mode); committed `i18n/rowplay_*.ts`.
- [x] i18n (2026-12): the desktop supplement (`DESKTOP_SUPPLEMENT`) takes a
      value per language with the English fallback, marks its messages with
      an `<extracomment>`, and fails generation on a placeholder set that
      differs between languages or an id the web has; the retired `i18n_parity` test (ADR 0020) accepts
      the declared supplement ids and no other non-web id.
- [x] i18n: `Tr.qml` (`t(id, vars)` = `qsTrId` + web-`interpolate` parity);
      every QML string in 4a through `Tr.t`.
- [x] i18n: `build.rs` runs `lrelease` and bundles `qml_<lang>.qm` into the
      rcc under `:/qt/qml/RowPlay/i18n/`; `Qt.uiLanguage` bound to the
      language preference; live switch verified by hand in all six languages.
- [x] i18n parity tests (Qt-free, in CI): identical id sets (908), QML id
      scan, regeneration check when `reference/` exists.
- [x] QML runtime-error gate: smoke mode walks the shell screens; test fails
      on `TypeError` / `ReferenceError` / `Binding loop` / `Unable to assign`
      / `is not defined`; wired into CI next to the smoke screenshot.
- [x] Docs: roadmap, source-map rows + divergences, qt-bridges-notes (new
      findings incl. no QTranslator/engine access on QApp), AGENTS.md (new
      crate + i18n workflow), README (RHEL recipe corrections: pip→uv/pipx,
      Wayland smoke without Xvfb).
- [ ] Validation: fmt / clippy (`RUSTFLAGS="-D warnings"`, `--workspace
      --all-targets`) / test / `git diff --check`; manual Wayland pass light +
      dark; open the PR with scope, results, versions, findings.

## PR 4b — screens

- [x] Backend: `Library` singleton + sidebar `QListModel` (`SidebarRow`
      `QModelItem` ≤ 15 roles), bulk reset loading; `Detail` singleton
      (header, metric strip, splits model, stroke series).
- [x] `viewmodel::library` / `dashboard` / `detail` / `strokes` with tests
      (Studio statics ported: `toggleSort`, `pbLabel`, `powerText`,
      `downsampleStrokes`, chart domains, split boundaries; dashboard summary
      + PB derivations from core analytics).
- [x] Sidebar screen: grouped list, sport/date-range/text filters, sort menu,
      PB badges, keyboard navigation, `Accessible.name`.
- [x] Dashboard screen: metric tiles (`MetricTile.qml`), personal bests,
      period summary, Qt Graphs bar + line charts fed by `replace(...)`.
- [x] Detail screen: header, metric strip, splits/intervals table, HR and
      targets display.
- [x] Stroke analysis: pace/power charts with split boundaries and average
      rules, empty-strokes state, handling synthesised strokes like Studio.
- [x] Performance: 5,000-workout synthetic library; filter < 50 ms; smooth
      sidebar scroll; numbers recorded in the PR.
- [x] Runtime-error gate walks every screen; CI screenshots (dashboard,
      detail, settings) uploaded as artifacts.
- [x] Docs: source-map rows for every ported view, roadmap Phase 4 done,
      README screenshots (demo data), deferred list in the PR.
- [x] Validation as 4a, plus manual pass over every screen (light/dark,
      Wayland); open the PR against `phase-4a-shell` (retarget to `main` when
      4a merges).

## Deferred (listed in both PRs, not built)

Replay (Phase 5), live mode (Phase 8), HR import, annotations, comparison
panel, file actions/export, rival controls.

## Manual-testing fixes (post-4b)

- [x] Register `Sync.progressText` (a missing bridge property read as
      `undefined` with no QML error) and drive a `ProgressBar` from
      `progressFraction` (indeterminate at -1); drop the unused
      `progressCompleted`.
- [x] Root-cause gate check: scan `qml/` for every `Library.` / `Detail.` /
      `Settings.` / `Sync.` member reference and probe each at runtime,
      failing on any that resolves to `undefined`.
- [x] Incremental sync by default: skip a detail whose cached identity stamp
      (`date` + `date_utc`) still matches the summary; stop paging once a
      whole page is cached and unchanged; `full: bool` through `sync_with`
      and the backend; two buttons (`settings.syncIncremental` /
      `settings.syncFull`); report `skipped_count`.
- [x] Cache: `SummaryStamp`, the default `summary_stamps()` derivation and a
      SQLite column-read override with a v1→v2 migration for `date_utc`.
- [x] Sidebar refreshes while a sync runs (every 25 saved details and on
      completion) via `Sync.libraryRefreshRequested`.
- [x] Mock-client tests: a second sync over an unchanged library issues zero
      detail requests; a changed stamp refetches only that workout; full mode
      re-pages and re-fetches everything.
- [x] Hermetic gate runs (`ROWPLAY_DATA_DIR`) so the walk cannot clear a real
      cache; end-to-end gate assertions for all three sync modes.
- [x] Divergences recorded in `docs/source-map.md`.

### Review follow-up (early-stop soundness)

- [x] Persist a `fully_synced` checkpoint next to the cache
      (`WorkoutCache::is_fully_synced`/`set_fully_synced`, SQLite's
      `sync_state` table) and gate the incremental early page stop on it, so a
      cancelled or failing first run still pages to the end and picks up the
      older workouts. Cleared on cancellation and on `failed_count > 0`.
- [x] SQLite v2 now builds `CREATE_SCHEMA_V2` for fresh databases and applies
      `MIGRATE_V1_TO_V2` only when upgrading a real v1 file; a test asserts the
      two paths agree column-for-column.
- [x] Tests: cancelled first sync → incremental fetches the missing older
      details (and does not refetch page 1); a failed detail is refetched next
      run; a clean run restores the early stop across repeated runs.
- [x] Test-only environment hooks (`ROWPLAY_SYNC_MOCK`,
      `ROWPLAY_GATE_MEMBER_CHECK`, `ROWPLAY_SMOKE_GATE`) now read under
      `cfg(debug_assertions)` only.
- [x] Documented the edited-workout limitation of stamp-based incremental sync
      (comments/verification/stroke-upload edits need Full re-sync).
