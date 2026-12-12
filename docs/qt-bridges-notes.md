# Qt Bridges for Rust — feedback log

Friction points, bugs and missing features met while building rowplay-qt with
`qtbridge` (original observations: 0.2.0, Qt 6.11.2, Rust 1.98.1, Linux
x86_64; current version: 0.4.1, migration entry 24 below; 0.3.0 in entry 21). Each entry has a
minimal repro so it can be sent upstream
(`https://codereview.qt-project.org/q/project:qt/qtbridge-rust`,
bug tracker `https://qt-project.atlassian.net/browse/QTBRIDGES`).

What worked well is listed at the end so the report is balanced.

## 1. QML module URI is derived from the Cargo package name and cannot be overridden

`#[qobject]` implements `QmlRegister` with `URI` = `CARGO_PKG_NAME` with every
non-alphanumeric character replaced by `_` (`qtbridge-gen/src/qt_gen_impl/qml_element.rs`).
A package named `rowplay-app` therefore registers into `import rowplay_app`, and
the module version is the Cargo `major.minor`.

Repro: `cargo new rowplay-app`, add `#[qobject(Singleton)] impl Backend {}`,
`QApp::new().register::<Backend>()`; QML must `import rowplay_app`.

Workaround used: `#[qobject(NoQmlElement)]` plus a hand-written
`impl QmlRegister for SmokeBackend { const URI: &str = "RowPlay"; … }`
(`crates/rowplay-app/src/smoke.rs`).

Suggestion: `#[qobject(Uri = "RowPlay", Version = "1.0", ElementName = "Smoke")]`.

## 2. `Singleton` and `NoQmlElement` are mutually exclusive, but a manual singleton works

`qobject_macro_params.rs` rejects `NoQmlElement, Singleton`, yet a manual
`QmlRegister` with `IS_SINGLETON = true` registers fine. The restriction is
therefore only cosmetic and blocks the obvious "singleton with a custom URI".

## 3. `include_bytes_qml!` does not scale to real assets and leaks path components

`qtbridge-gen/src/qt_resource/include_bytes.rs` builds an rcc tree in the
proc macro and emits it as `&[#(#data),*]`, one token per byte. A 700 KB
`.glb` becomes ~700 k tokens; a QML module needs one call per file; and the
qrc path is the include path verbatim, so `include_bytes_qml!("../qml/Main.qml")`
registers `:/../qml/Main.qml`.

Repro: `include_bytes_qml!("../../qml/RowPlay/Main.qml", "qt/qml")` from
`crates/rowplay-app/src/main.rs`, then `load_qml_from_file("qrc:/qt/qml/RowPlay/Main.qml")`
fails to find the file.

Workaround used: `build.rs` runs `rcc --binary --no-compress qml/rowplay.qrc`
(found via `qmake -query QT_INSTALL_LIBEXECS`) and the app calls
`qtbridge::qresource::register_bytes(include_bytes!(concat!(env!("OUT_DIR"), "/rowplay.rcc")))`.

Suggestion: an `include_qrc!("../../qml/rowplay.qrc")` macro or a
`qtbridge-build-utils` helper that runs `rcc --binary` and exposes the path.

## 4. Supported property and argument types stop at scalars, `String`, `Vec<scalar>` and QObjects

`QPropertyMember` / `QMetaCallArg` (`qtbridge-runtime/src/qpropertymember.rs`,
`qmetacallarg.rs`) cover primitives, `String`, `Vec<primitive | String>`,
`Rc<RefCell<T: QObjectHolder>>`, `Vec<Rc<RefCell<T>>>` and, behind the
`serde_json` feature, `serde_json::Value`. No `QVector3D`, `QColor`,
`QPointF`, `QVariantMap`, tuples or plain structs.

Consequence for a 3D app: a per-frame pose has to be flattened into many
scalar properties (`sphereY`, `cubeAngle`, …) or serialised as JSON, which is
either chatty or allocation-heavy. `crates/rowplay-app/src/smoke.rs` uses
scalars with one `frameChanged` notify.

Suggestion: `QVector3D`, `QQuaternion`, `QColor`, `QPointF/QSizeF/QRectF` as
`QPropertyMember` / `QMetaCallArg` and a `#[derive(QGadget)]` for POD structs.

## 5. No organisation name / domain / version setters on `QApp`

`QApp` exposes `application_name` only. `QSettings` and `QStandardPaths`
(Phase 3 preferences and cache locations) need the organisation name and
domain, and about-dialogs need `applicationVersion`. Process arguments *are*
forwarded: `QGuiApplication::new()` builds `argc`/`argv` from `std::env::args_os()`
(`qtbridge-type-lib/src/generated/gui/qguiapplication/qguiapplication.rs`), so
`rowplay-app -platform offscreen` works.

Suggestion: `organization_name`, `organization_domain`, `application_version`
builder methods on `QApp`.

Packaging consequence (Phase 9): the version reaches Info.plist, the Inno
Setup script and the AppStream metadata from `cargo metadata`, but nothing
inside the running app can read it (no About dialog until this lands or
the version is threaded through a backend property).

## 6. Signal handler names default to `onFoo_bar`

A `#[qsignal] fn frame_changed(&mut self)` is `onFrame_changed` in QML unless
`qml_name = "frameChanged"` is given; `ConvertToCamelCase` on the `qobject`
covers slots. Documented, but easy to trip over. Suggestion: camelCase by
default for both slots and signals, snake_case opt-in.

## 7. `qtbridge-runtime` links `QtQuickTest` into every application

`qtbridge-runtime/build.rs` lists `["Core", "Gui", "Qml", "QuickTest"]`. Every
binary depends on `libQt6QuickTest`, which distribution packages split into a
`-dev`/test package and which is pointless at runtime. Suggestion: move the
test dependency behind a feature.

## 8. Windows/macOS support statement

The README lists Linux x86_64, Windows x64 and macOS arm64 (experimental).
Our CI matrix builds on all three; Linux aarch64 and macOS x86_64 are not
listed. Recorded so that CI failures on those legs are attributed correctly.

## 9. No `.qmltypes` for Rust-registered types, so `qmllint` / `qmlls` cannot see them

`qmllint -I qml qml/RowPlay/Main.qml` reports `Unqualified access` for every
use of the Rust singleton `Smoke` and marks `import RowPlay` as unused in
`SmokeScene.qml`, because nothing describes the Rust-registered types to the
tooling (the README lists QML language-server support as a future plan).
Every Rust-backed property therefore loses completion, type checking and the
`unqualified` lint, which is the main guard against typos in QML bindings.

Suggestion: have `#[qobject]` (or a `qtbridge-build-utils` helper) emit a
`plugins.qmltypes` / `qmldir` `typeinfo` entry per registered type so
`qmllint` and `qmlls` can resolve them.

## 10. macOS binaries reference Qt frameworks through `@rpath` but no `LC_RPATH` is emitted

On macOS (arm64, Qt 6.11.2 frameworks from aqt), any binary linking
`qtbridge-runtime` fails at launch with:

```
dyld[…]: Library not loaded: @rpath/QtCore.framework/Versions/A/QtCore
  Referenced from: …/target/debug/deps/rowplay_app-…
  Reason: no LC_RPATH's found
```

Repro: `cargo test -p rowplay-app` on macOS with `qmake` from a framework
install on `PATH`; the build succeeds, the test binary aborts before `main`.
`otool -l <binary>` shows the `@rpath/…` load commands but no `LC_RPATH`.

Workaround used: run with `DYLD_FALLBACK_FRAMEWORK_PATH=$QT_ROOT_DIR/lib`
(CI sets it for the macOS test step). Suggestion: have the runtime build
script emit `-Wl,-rpath,<qt_lib_dir>` (or `@loader_path`-relative rpaths)
on Apple targets, as it effectively does on Linux.

**Resolved on our side (Phase 9, 2026-09-19):** `crates/rowplay-app/build.rs`
now emits `cargo::rustc-link-arg-bins` / `-tests` of
`-Wl,-rpath,<QT_INSTALL_LIBS>` and `-Wl,-rpath,@executable_path/../Frameworks`
on Apple targets (`emit_apple_rpaths`). Measured: `otool -l` shows both
`LC_RPATH` entries, `cargo run` / `cargo test -p rowplay-app` work with no
`DYLD_*` variable set, and `macdeployqt` drops the absolute entry from the
bundled binary (only `@executable_path/../Frameworks` remains). The upstream
suggestion stands: the runtime crate should emit this itself, since every
qtbridge binary on macOS needs it. ci.yml's macOS test step runs without the
fallback variable so the fix stays exercised.

Same defect, second direction: `DYLD_FRAMEWORK_PATH=$QT_ROOT_DIR/lib`
also launches the binary. Qt Creator / aqt-style env scripts often export
that variable (not the FALLBACK form), so a machine that "just works" after
sourcing a Qt env can look like the link is correct when it is still
missing every `LC_RPATH`. Both variables only mask the absent rpath; neither
is a substitute for emitting `-Wl,-rpath,…` on Apple targets. Prefer the
FALLBACK form in scripts (narrower override, matches CI) and treat a working
`DYLD_FRAMEWORK_PATH` as the same note-10 symptom, not a different fix.

## 15. A missing `qproperty!` registration reads as `undefined` with no QML error

The most dangerous failure mode found so far. A property that QML reads but
that was never registered with `qproperty!` (here `Sync.progressText`) does
not raise a `TypeError`, a `ReferenceError` or a binding warning: the
expression evaluates to `undefined`, the `Label` renders empty or the string
"undefined", and neither `qmllint` (no `.qmltypes` for Rust types, note #9)
nor the runtime-error gate notices.

Repro: drop a `qproperty!` line from a `#[qobject(NoQmlElement)]` backend,
bind a QML label to that property; the app runs and logs nothing.

Workaround used: the gate scans `qml/` for every `Singleton.member` reference,
passes the list to the app through `ROWPLAY_GATE_MEMBER_CHECK`, and the shell
probes each with dynamic lookup (`typeof Sync["progressText"] === "undefined"`
→ failure). `crates/rowplay-app/tests/qml_runtime_gate.rs` fails on any miss;
verified by injecting a deliberate miss.

Suggestion: have `#[qobject]` emit a `qmldir`/`plugins.qmltypes` entry (the
note #9 ask) — `qmllint` would then catch this at compile time. Failing that,
a debug-build warning when QML reads an unknown member of a Rust-backed
QObject would make the class visible.

## 14. `QListModel::reset()` panics before the QObject is attached

`#[qobject(Base = QListModel)]` works well for the 5,000-row sidebar (bulk
swap the `Vec` in `rebuild`, then `reset()`; role names are the
`#[derive(QModelItem)]` field idents verbatim — snake_case in QML — and the
15-role cap is enough at 13). But the generated `QListModelBase` methods
(`reset`, `push`, …) call `try_get_rust_proxy_ptr().expect("No proxy")`, so
calling `reset()` from `Default::default()` — i.e. while the singleton is
being constructed during QML type resolution, before attachment — panics.

Repro: `#[qobject(Singleton, Base = QListModel)]`, call `self.reset()` inside
`Default::default()`.

Workaround used: `if self.try_get_rust_proxy_ptr().is_some() { self.reset(); }`
(`crates/rowplay-app/src/backend/library.rs`). Data-only rebuilds before
attachment need no notification anyway (no view is bound yet).

Suggestion: make the `QListModelBase` notification helpers no-ops (or return
`bool`) when unattached, and document the construction-order constraint.

## 11. `qproperty!` rejects doc-comment attributes

`#[qobject]` fails with "Attributes for qproperty! macro are not supported"
when a `///` doc comment sits directly above a `qproperty!(…)` invocation
inside the impl block (`qtbridge-gen` parses statement attributes there and
bails). `///` on `#[qslot]`/`#[qsignal]` functions is fine.

Repro: add `/// doc` above any `qproperty!(…)` in the smoke backend.

Workaround used: plain `//` comments above property macros
(`crates/rowplay-app/src/backend/*.rs`).

Suggestion: accept (and drop or forward) doc comments on `qproperty!`.

## 12. No `QTranslator` binding and no engine access on `QApp` — but i18n works without them

`QApp` keeps its `QQmlApplicationEngine` private and `qtbridge-type-lib` has
no `QTranslator`, so a Rust side cannot install translators. That turned out
not to matter: `QQmlApplicationEngine` itself loads
`<main-qml-dir>/i18n/qml_<lang>.qm` from the resource system and reloads on
`Qt.uiLanguage` changes (Qt 6.11 documented behaviour). Setting
`Qt.uiLanguage` from QML (it is a JS global — a `Binding` element cannot
target it, assign imperatively) gives live retranslation of every `qsTrId`
binding with zero Rust involvement.

Caveat found while wiring this up (Qt, not qtbridge): ID-based `.ts` files
must have an **empty `<source>`** for `lrelease` to emit the id lookup —
with a non-empty source, `qsTrId` silently misses even though
`qsTranslate(context, source)` hits. The catalogues keep the canonical shape
(`<source></source>`, English kept in `<oldsource>`; `i18n/README.md`).

Suggestion: still worth exposing the engine (or a `set_ui_language` helper)
on `QApp` so the startup language can be applied before the first QML
evaluation instead of in `Component.onCompleted`.

**Qt's own catalogues need no `QTranslator` either (#80, 2026-12-02).**
The macOS application menu's role items are titled by Qt from its
`MAC_APPLICATION_MENU` strings, which only Qt's `qtbase_<lang>.qm`
translates. Still no `QTranslator` in qtbridge 0.4.1 or cxx-qt-lib 0.10.0
(`grep -rl QTranslator` over both crates finds nothing; `QApp::qml_engine`
is `#[doc(hidden)]` and cxx-qt-lib's `QQmlEngine` binds no translation
API), so a second translator cannot be installed from Rust. Qt's `.qm`
format has its own answer: a catalogue can name **dependencies**
(`<dependencies><dependency catalog="qtbase_de"/></dependencies>` in the
`.ts`; `lrelease a.ts b.ts -qm out.qm` merges several sources and keeps
the dependency). `build.rs` compiles each `qml_<lang>.qm` with a
dependency on `qtbase_<lang>.qm` and embeds that beside it, so the one
catalogue the engine reloads on a `Qt.uiLanguage` change brings Qt's
strings along. What qtbase v6.11.2's `qtranslator.cpp` guarantees:
- a dependency loads from the directory of the catalogue that names it,
  resources included (`do_load`'s `directory` argument);
- a catalogue's own messages are searched before its dependencies'
  (`do_translate` falls through to `subTranslators`), so the app's
  `MAC_APPLICATION_MENU` "Preferences..." title wins over qtbase's;
- a dependency that does not load fails the whole catalogue, so
  `build.rs` refuses to build without every `qtbase_<lang>.qm`.

Two Qt facts found on the way:
- `qtbase_en.qm` holds no messages (33 bytes in 6.11.3): an English UI
  takes Qt's untranslated source strings, or any other installed
  catalogue's.
- `QQmlApplicationEngine` installs a second translator of its own at
  construction: `qt_<QLocale()>.qm` from `QLibraryInfo::TranslationsPath`
  (`qqmlapplicationengine.cpp`, `QQmlApplicationEnginePrivate::init`). It
  follows the **system** locale, fixed at start-up, and loads in a
  development build (Qt's install has the catalogues), not from the macOS
  bundle (macdeployqt deploys none). It was installed first, so the app's
  catalogue is searched before it; the English catalogue pins Qt's seven
  application-menu titles so that it cannot leak into them.

What loading Qt's catalogues changed beyond the menu:
- **Key names follow the language.** `QKeySequence::toString(NativeText)`
  translates in the `QShortcut` context, so a `Shortcut`'s `nativeText`
  reads "Strg+R", "Alt+Gauche", "Échap" or "Leertaste". But `Shortcut`
  does not notify a language change (`qquickshortcut.cpp` emits
  `nativeTextChanged` only when the sequence changes), and
  `QQmlEngine::retranslate` notifies only bindings that called `qsTr`,
  `qsTranslate` or `qsTrId` (they call `captureTranslation`,
  `qqmlbuiltinfunctions.cpp`). A tooltip bound to `nativeText` kept the
  start-up language's names. `Tr.keys(shortcut)` reads `nativeText`
  inside a `QShortcut` lookup, so the binding follows the switch. The
  gate sends chords from `portableText`, which Qt never translates: on
  Windows, where it runs the keyboard contract in French, it could not
  parse "Alt+Gauche".
- **The log is not UTF-8 on Windows.** Qt writes `console.log` there in
  the ANSI code page, and the German title reached the gate as
  "Einstellungen \u{FFFD}". The gate's probes percent-encode their text.
- **2D captures moved, unexplained.** Against the `main` this change was
  rebased onto (2026-12-05), eight 2D captures exceed the noise bound, at
  most 1,378 px and delta 6. All but seven changed pixels lie on a glyph
  edge (a 3×3 luminance range over 40), and no glyph changes shape: text
  moved by a fraction of a pixel. Two parts of the change each move some
  of it:
  - Embedding the six `qtbase_*.qm` files in `main`'s resource bundle,
    unused and with the catalogue unchanged, moves the same eight
    captures (at most 928 px): the sidebar's right-hand column and text in
    the detail pane.
  - Loading them as the catalogue's dependency also moves the sidebar's
    bold text (seven captures against that control, at most 605 px).

  Which text moves depends on the build. On the `main` before (2026-12-02)
  the whole shift was in the sidebar's bold text (seven captures, at most
  1,156 px), and embedding alone reproduced it. There a build that changed
  only one panic message moved nothing, and two walks of one build agreed.
  The mechanism (Qt's distance-field text under llvmpipe) was not found.

Repro of the gap: `grep -rn "QTranslator\|installTranslator"` over
`qtbridge-0.4.1`, `qtbridge-runtime-0.4.1` and `cxx-qt-lib-0.10.0` prints
nothing. Request: `QApp::install_translator` (or a `QTranslator` binding),
for catalogues that do not belong in the engine's `qml_<lang>.qm`.

## 13. `QmlMethodInvoker` cross-thread pattern works, with a borrow caveat

**Superseded in 0.4.1 (entry 24):** `QmlMethodInvoker` and `invoke_method`
are gone; Sync and Live now poke through `QThreadHandle`. The recipe below
(channel + poke + timer fallback) is unchanged, and so is the borrow caveat
below: a poke delivered while the object is mutably borrowed fails on either
path (entry 24).

The worker-thread pattern from the docs holds up: create the singleton on the
Qt thread, call `get_qml_method_invoker()` inside a slot (the object is
attached by then), move the invoker into a `std::thread`, and poke a
`#[qslot]` (`pumpEvents`) through the queued connection after each
`mpsc::Sender::send`. Verified with a full Concept2-mock sync
(`crates/rowplay-app/src/backend/sync.rs`): progress events, completion and
cancellation all arrive on the Qt thread.

Caveat: the queued call panics if the object is mutably borrowed when it
runs, and a poke can in principle be lost if the object dies mid-call — the
app keeps a 50 ms QML `Timer` polling the same slot while a sync runs as a
safety net.

Suggestion: document the recommended "channel + invoker poke + timer
fallback" recipe in the qtbridge docs; it is the only safe cross-thread
story and currently has to be assembled from three API corners.

## 16. A QML load failure leaves `run()` blocking with no window and no error exit

`load_qml_from_file` returns `&mut Self` and only calls
`QQmlApplicationEngine::load` (`qtbridge-runtime/src/qapp.rs`); nothing
checks whether a root object was created, and `run()` is a bare
`QGuiApplication::exec()`. When the root file fails to load — a missing
import, a syntax error, an unknown type — Qt logs the error to stderr and the
event loop then idles with no window: the process never exits and never
returns a non-zero code. Met repeatedly while wiring the generated
`RowPlay.ReplayAssets` module (Phase 5a), each time as a silent hang. The
runtime gate (`crates/rowplay-app/tests/qml_runtime_gate.rs`) launches the app
through `Command::output()`, so a load failure blocks the test binary too,
and CI has no step timeout: it would surface as a job time-out, not as a red
test.

Repro: `QApp::new().load_qml_from_file("qrc:/qt/qml/RowPlay/Main.qml").run()`
with `import DoesNotExist` added to `Main.qml`; the import error is logged
and the process runs until it is killed.

Workaround used: gate walks are run by hand under `timeout`, with stdout and
stderr redirected to a log file and the exit code echoed after it, and the
log is read before any capture is trusted (no "gate screenshot saved" line
means the walk never ran).

Suggestion: make `load_qml_from_file` return a `Result` (Qt has
`QQmlApplicationEngine::objectCreationFailed` and `rootObjects()` to build it
from), or have `run()` return non-zero when no root object was created.

## 17. `grabToImage` returns a black Quick 3D viewport on **one** macOS/Metal host

**Resolved 2026-09-24: not a Metal defect, but the gate test's `offscreen`
default.** Re-checked on an Apple M5 host (macOS 27, Qt 6.11.2), the
configuration this note names:

- `qml_runtime_gate.rs` sets `QT_QPA_PLATFORM=offscreen` whenever the
  caller leaves it unset, and the `offscreen` platform draws no Quick 3D.
  The replay's viewport is then the flat window colour: `#ffffff` in light
  and `#111317` in dark, one colour with zero variance. The dark one reads
  as "solid black". The repro below runs through `cargo test`, so it ran
  offscreen.
- The same gate walk run in a real window (the debug binary run directly
  with `ROWPLAY_SMOKE_GATE=1 ROWPLAY_SMOKE_SCREENSHOT_DIR=…` and
  `QT_QPA_PLATFORM` unset, so `cocoa` on Metal) captures the replay: in a
  200 × 100 downsample of the row viewport, 2602 distinct colours in light
  and 2248 in dark, with no near-black sample, at 2400 × 1600 on the Retina
  display.
- Through the test itself, `QT_QPA_PLATFORM=cocoa QSG_RHI_BACKEND=metal
  ROWPLAY_PHASE_SHOTS=1` passes in both schemes. Until 2026-09-25 the dark
  one failed `replay-row`'s shadow check at a 4.9 % margin against its 5 %
  threshold. That check read the Medium captures, which cast no shadows (the
  tier rules turn them on at High and Ultra), and once the replay hid the
  sidebar its centre sample landed on the athlete and hull: it compared
  their albedo with the water's, and dark water is about as dark as the
  athlete. The check now compares the rower at High with its twin grab
  with the key light's shadow off (`assert_shadows` in
  `crates/rowplay-app/tests/common/mod.rs`). The test
  keeps a caller-provided platform, and `QSG_RHI_BACKEND` turns on its
  viewport and shadow checks: all twelve phase shots clear
  `assert_viewport_rendered` (docs/parity-coverage.md, "Capture caveat").

The rest of this note is the original record.

Not qtbridge, but it silently corrupted a QA baseline, so it belongs here.
Scope of the bug (**narrow, not "capture is broken"**):

- **Affected**: one previous session's host, Apple M5, macOS + Metal,
  Qt 6.11.2. On that host `QQuickItem::grabToImage` composites the 2D
  scene graph correctly but the `View3D` region comes back **solid
  black** on the replay route, while the live window renders it. Phase
  0's sphere-and-cube smoke capture *does* render, so it is not "grab
  is broken for Quick 3D" — the cause is not yet identified
  (candidates: the replay scene's `ExtendedSceneEnvironment` /
  procedural sky probe, its post-processing pass, or the platform's
  Quick 3D texture path).
- **Unaffected**: Linux + Xvfb + Mesa (`QT_QPA_PLATFORM=xcb`,
  `QSG_RHI_BACKEND=opengl`, `LIBGL_ALWAYS_SOFTWARE=1`) — both the
  Linux CI legs and any local Linux session with those env vars.
  Verified 2026-09 in this session by running the gate walk locally
  (`xvfb-run -a cargo test -p rowplay-app --test qml_runtime_gate`);
  the resulting `replay-{row,ski,bike}.ppm` render the venue palettes
  (row teal water, ski near-white snow, bike cream terrace) with zero
  black samples across a 96-point grid over the `View3D` region.
- **Also unaffected**: the author's RHEL box (Wayland, Intel UHD 630),
  used for the Phase 7 T8 baseline.

**Do not read this note as "local visual verification is only
possible on the RHEL box"** — the earlier paragraph in
`docs/parity-coverage.md`'s Capture caveat section (and the
handover) both imply that. A Linux session with Xvfb + Mesa (this
one, and the Linux CI legs) does render the 3D captures. When you
need to look at ski / rower / bike phase output, running the gate walk
locally on Linux is a valid path.

The failure is silent on the affected host because the older
`assert_rendered` samples the **whole window**: the sidebar and chrome
supply well over 64 distinct colours and keep the top colour under
90 %, so an all-black viewport passed. The guard against that:
`common::assert_viewport_rendered` samples the viewport region under
a real GL backend so a blank 3D area fails instead of riding on the
sidebar's colours.

Repro (macOS/Metal only): `ROWPLAY_SMOKE_GATE=1 ROWPLAY_PHASE_SHOTS=1
ROWPLAY_SMOKE_SCREENSHOT_DIR=$PWD/artifacts cargo test -p rowplay-app
--test qml_runtime_gate` on the affected macOS host produces
`artifacts/phase-*-*.ppm` with a black viewport region while the app's
own window shows the scene. If someone hits this on a different macOS
host, log a comment here — the "one macOS/Metal host" scope stands
until a second host reproduces.

**Release impact (updated 2026-09-24, ADR 0014):** macOS is distributed
now, and there is no capture defect to block it. Run the gate walk in a
real window to check macOS pixels (see the resolution above). The note
stays because it silently corrupted a QA baseline once: on any platform,
an offscreen capture shows no 3D, and a flat viewport in a capture means
"which platform ran?" before it means "the renderer is broken".

Phase 7's T8 baseline was captured on the RHEL machine and its twelve
captures are valid — do not re-shoot it on account of this note. New
visual work can be done on the Linux CI leg, on the RHEL box, or on
any Linux session with the Xvfb + Mesa env vars above.

A related capture-path defect, found while checking the phase twins and fixed
in `bf8d77f`: the QA close-up camera (`closeup_camera_view`, only under
`ROWPLAY_PHASE_CLOSEUPS`) **measured ~29–31 m from the athlete on `bf8d77f`** —
one loop radius — because the offset was rotated into the rig frame but never
translated to the athlete's placement, so the twins framed venue geometry. Note
the measurement is of `bf8d77f` only: the function is unchanged since Phase 7
introduced it (`cf85cdb`) and Phase 7's own T8 notes record close-up judgement,
so how those earlier close-ups were framed is an open question
(`docs/parity-coverage.md`, ranking 4) — not a settled "it never worked".

## 18. A `serde_json::Value` property is converted on every read, and one shared `Notify` fans out

`qproperty!` over a `serde_json::Value` member (the `serde_json` feature, the
note #4 route for structured data) hands QML a fresh conversion on every
access: the whole value becomes a `QJsonValue`, then a `QVariant`, then a JS
object, each time the property is read. Nothing is cached on either side, not
even for a `Constant` property whose value can never change. A lookup inside a
loop therefore converts the entire value once per iteration.
`ReplayScene.qml`'s `walkRigs` read `Replay.meshRoles[node.objectName]` for
every node of four `Rigs` components, so one scene walk cost 115 ms (median,
n = 25; debug build, 4-core x86_64 VM, Xvfb + llvmpipe). Reading the map into
a QML property once brought it to 1 ms. The GUI thread's perf profile had the
time in `qtbridge_runtime::serde_tools::serde_to_qjsonvalue`,
`QJsonObject::insertAt` and `QCborValue::fromJsonValue`.

The second half is ours, but qtbridge's shape invites it. Every `Member`
property needs a `Notify` signal, and the `Replay` singleton shares
`replayChanged` across about twenty of them, so any emission re-evaluates every
binding on all of them and runs every `onReplayChanged` handler. The
governor's diagnostics string, refreshed on every 15th rendered frame, rode
that signal. The scene re-ran its full rule walk about four times a second
during playback: a ~115 ms GUI-thread stall every 15 frames. Because the walk
re-assigns materials, it also made a paused replay redraw itself continuously
(70 frames/s, 160 % CPU on llvmpipe). With `diagnosticsChanged` as its own
signal, a paused replay idles at 0.6 % CPU under llvmpipe (roadmap, UI
follow-ups). On macOS it kept rendering at the display rate for a separate
reason: the replay's tick animation ran while paused (#93). On an Apple M5
the paused replay cost 11 % CPU, down from 44 % before this change, and
0.2–1.1 % once #93 stopped the animation while nothing moves.

Repro: expose a ~70-entry `serde_json::Value` map as a `Constant` property and
read `Obj.map[key]` 1,000 times in a QML loop, against `var m = Obj.map` once
and `m[key]` in the loop.

Workaround used: read structured `Constant` properties into a QML `property
var` once (`ReplayScene.qml`'s `meshRoles`), pass plans down a walk as
arguments instead of re-reading them per item, and give values that change
at frame rate their own notify signal.

Suggestion: convert a `Constant` property once and hand out the cached
`QVariant`, and document that each read of a `serde_json` property costs
O(value size).

## 19. A `Member` property is writable from QML

`qproperty!("name", Member = field, Notify = changed)` generates a WRITE
accessor as well as a READ one (`qproperty_info.rs`, `get_write_code`: with
no `Write` method it assigns the member and emits the notify signal). So QML
can assign any such property, and the app's backends use this form for
state that only Rust should set: a scratch probe for the round-2 errors
work (never committed) showed the settings page's failure row with
`Sync.statusId = "sync.failed"`, no failed sync needed. Nothing in the
app's QML writes these properties; `Constant` and `Read = getter` without a
`Write` are the read-only forms.

Repro: a backend with `qproperty!("status", Member = status, Notify =
changed)` and QML running `Obj.status = "x"`: the Rust field changes and
`changed` fires.

Suggestion: a read-only flag for `Member` properties (a `ReadOnly` keyword,
or `Member` read-only unless `Write` is named), since READ plus NOTIFY with
Rust as the only writer is the common case for a backend's state.

## 20. A pure slot must take a receiver and an owned `String`

`Replay.venueShadowFlags(name)` (#96) is a lookup that needs no state. A
`#[qslot]` must still be a method, and qtbridge implements `QMetaCallArg`
for `String` but not `&str`:

```rust
#[qslot]
fn venue_shadow_flags(&self, name: &str) -> i64 { /* ... */ }
// error[E0277]: the trait bound `str: qtbridge::QMetaCallArg` is not satisfied
```

With `&self, name: String` it builds, and clippy pedantic then reports
`unused_self` and `needless_pass_by_value`, which the slot allows with the
reason in a comment.

Suggestion: accept `&str` for string arguments (the call already holds the
converted string), or allow an associated function as a slot.

## 21. Migration to qtbridge 0.3.0 (2026-09-26)

The workspace pinned `qtbridge = "=0.3.0"` (0.4.1 since entry 24) with the existing `serde_json`
feature and Rust MSRV 1.88. Qt remains 6.11.2 and the edition remains 2024.
The source reviewed is upstream release commit
[`d9a89bc1767a444f280e0548edddbd5b2023104c`](https://github.com/qt/qtbridge-rust/tree/d9a89bc1767a444f280e0548edddbd5b2023104c),
alongside [Qt's 0.3 release notes](https://www.qt.io/blog/qt-bridge-for-rust-0.3-cxx-qt-compatibility-and-soundness).
The earlier entries record 0.2 observations unless updated here.

- **Registration (notes 1–2):** `QmlRegister` became `QmlElement`, re-exported
  by `qtbridge`. `crates/qtbridge-runtime/src/qmlelement.rs` retains `URI`,
  `ELEMENT_NAME`, `MAJOR_VERSION`, `MINOR_VERSION` and `IS_SINGLETON`.
  The seven manual implementations still register Smoke, Library, Detail,
  Settings, Sync, Live and Replay as `RowPlay` 1.0 singletons. The generator's
  `qt_gen_impl/qml_element.rs` still derives the default URI from the package
  name. Keep `NoQmlElement`; do not enable `linkme` or change ownership.
- **Instances and workers (note 13):** `QmlObject` now supplies
  `get_qml_method_invoker` (and the attachment helpers), as shown by upstream
  `apps/color_palette/src/basic_login.rs`. Sync and Live import this public
  trait. Their channel, worker threads, queued `pumpEvents` calls and timer
  fallback remain unchanged. `qml_method_invoker.rs` still documents Qt-thread
  dispatch and the mutable-borrow restriction.
- **Attachment guards (note 14):** the historical panic description no longer
  applies to `QListModelBase::reset`: 0.3's
  `crates/qtbridge-interfaces/src/qlist_model/proxy_rust.rs` calls
  `reset_unnotified` when unattached. Its adapter's `index`, `set_data`,
  `remove_rows` and `sibling` paths still contain `expect("No proxy")`.
  Generated signals (`qt_gen_impl/qt_meta_gen/qsignal_info.rs`) now return
  early without a proxy. Library's reset guard and Replay's notification
  guard remain as conservative data-only/attached boundaries, not as a
  claim that 0.3 reset or signals still panic. The hidden `QObjectHolder`
  import is local to each guard; it is not used for public instance APIs.
- **Models and resources:** `QModelItem` now qualifies its own `HashMap`, so
  Library no longer needs that import. `QListModel`, the model roles,
  `QApp`, the four binary qresource bundles, `serde_json` properties and the
  per-frame payload retain their existing interfaces. No QML or workaround
  architecture is rewritten. Older resource-macro limitations in note 3
  are historical; this upgrade does not adopt `include_bytes_qml!`.
- **Lockfile/linker friction:** the targeted update selected `cxx-gen`
  0.7.202 beside the existing CXX 1.0.198 family. A fresh macOS build failed
  with missing `cxxbridge1$198$…` symbols; the generated CXX-Qt sources
  exported `$202$…`. `cargo update -p cxx-gen --precise 0.7.198` aligns the
  generator ABI without upgrading existing CXX packages. Only affected
  CXX-Qt artifacts were cleaned; `Cargo.lock` was not deleted. All seven
  qtbridge packages are 0.3.0; CXX-Qt's five packages are 0.10.0. The other
  additions/removals belong to that graph (including removal of mandatory
  `linkme`), not unrelated dependency updates.
- **Generator alignment guard:** Cargo allowed the split because `cxx-gen`
  and CXX-Qt are new in this graph, and `cxx-qt-build`/`cxx-qt-gen` 0.10.0
  ask only for `cxx-gen` `0.7.176`, a caret range; the targeted update took
  the newest 0.7 beside the existing `cxx` 1.0.198. `cxx` keeps the rest of
  its family in lockstep: it pins `cxxbridge-macro` and `cxxbridge-flags`
  exactly, and `cxx-build` and `cxxbridge-cmd` through a never-true
  `cfg(any())` build-dependency that Cargo resolves (`Cargo.lock` lists the
  CLI) but never builds. `cxx-gen` is only its dev-dependency, which a
  dependent's resolution ignores, so nothing ties `cxx-gen` to `cxx`. Yet
  CXX's macro and each generator write their own `CARGO_PKG_VERSION_PATCH`
  into every bridge symbol (`cxxbridge1$<patch>$…`, `src/syntax/mangle.rs`
  in `cxx-gen` and `cxxbridge-macro`), so their patch numbers must agree.
  Upstream, `cxx-gen` among `cxx`'s own lockstep pins would close the gap:
  the resolver would then unify it with CXX-Qt's range. The macOS App job
  checks that before it builds (`ci.yml`, "Verify CXX generator
  alignment"): it reads `cargo metadata --locked`, prints every CXX,
  `cxx-gen`, CXX-Qt and qtbridge version, and fails on a package resolved
  twice, a CXX or CXX-Qt family split across versions, or a `cxx-gen`
  patch that differs from `cxx`'s.
- **MSRV and checks:** README, workspace metadata and CI now use Rust 1.88.
  The MSRV job's check is named `MSRV (Qt-free crates)`, with no version,
  so this and later bumps rename no required check; it was `MSRV 1.87
  (Qt-free crates)`, and the `main` ruleset must require the new name
  before this change merges. Its compiler is 1.88.0. The regular compiler
  stays at 1.98.1. The `collapsible_if` allowance preserves existing port
  structure. The three constant-size chunk calls flagged by pinned Clippy
  use `as_chunks::<N>()`, available in Rust 1.88, retaining the previous
  ignored-remainder behavior. No `chunks_exact_to_as_chunks` allowance is
  configured because Clippy 1.88 does not recognize that lint. (The MSRV job
  and its check were removed on 2026-12-12, when the MSRV became the pinned
  toolchain.)

Validation on macOS/Apple silicon, Rust 1.98.1 and Qt 6.11.2:

- `cargo test`: 581 passed, two existing ignored tests.
- `cargo fmt --all -- --check` and workspace/all-target clippy with
  `-D warnings`: passed.
- `cargo build -p rowplay-app`: passed after generator alignment. The
  affected CXX-Qt rebuild took 51.49 s; this is not a controlled 0.2/0.3
  compile-time comparison.
- `cargo test -p rowplay-app -- --nocapture` with `QT_QPA_PLATFORM=cocoa`,
  `QSG_RHI_BACKEND=metal`, `ROWPLAY_QT_SMOKE=1`, `ROWPLAY_PHASE_SHOTS=1`,
  `ROWPLAY_PHASE_CLOSEUPS=1` and both artifact directories set: 23 passed.
  The full runtime walk logged 97.3 s and covered all singleton members,
  Library resets, three mock syncs, languages, all sports, ghost and frame
  traffic. The shadow assertion measured 1.62% affected pixels and 11.36%
  darkening; the separate smoke capture contained 12,909 colors. These are
  automated checks, supplemented by inspecting the rower capture.
- A temporary example loaded the real Settings, Library, Live and Sync
  backends into a minimal QML engine. With isolated `ROWPLAY_DATA_DIR`,
  `ROWPLAY_SYNC_MOCK=1` and **no polling fallback**, Live's existing demo
  worker returned `liveMode.notImplemented`, Sync completed, and Library
  reloaded 17 rows. Both completions were observed through signals after
  queued `pumpEvents`. The probe is not in the repository; no
  production QML or worker logic changed. The scratch example needed an
  explicit Qt framework path because the app's existing rpath applies to
  its named binary, not examples.
- `cargo tree --locked` / metadata and the lockfile diff confirm the 0.3
  family, CXX-Qt 0.10.0 and CXX 1.0.198 with generator 0.7.198. No unrelated
  existing package version changed. CI supplies the Linux/macOS/Windows
  app matrix and package/launch checks required by ADR 0012.

## 22. Model-proxy aliasing violates synchronous re-entry (0.3.0, issue #143)

**Classification: qtbridge model-proxy aliasing/soundness defect.** During an
outbound model notification, qtbridge holds a live exclusive Rust reference
(`&mut QListModelProxyRust`) while Qt synchronously re-enters that same proxy
through its C++ back-pointer. This contradicts the exclusive-access contract.
The optimiser may remove the borrow-handoff writes under that contract;
the callback then falls back to `RefCell::try_borrow`, conflicts with the
mutable slot borrow, and panics. CXX correctly aborts at the FFI boundary.
This is neither an LLVM miscompilation nor a demonstrated CXX or CXX-Qt bug,
and the standalone reproducer excludes RowPlay misuse.

**Observed regression.** The release gate fails at step 5
(`Settings.setLanguageIndex` → `Library.reload()`) with:

```text
Failed to borrow for role_names: BorrowError(BorrowError)
panic in ffi function …QListModelProxyRust::role_names, aborting.
```

Linux x86_64 and macOS arm64 reproduce it. The completed macOS matrix is:

| Commit/build | Result |
|---|---|
| `de9b60c`, release | PASS |
| `321168d`, qtbridge 0.3.0 migration, release | FAIL |
| `main` at `cb26725`, release | FAIL |
| `main` at `cb26725`, debug | PASS |

A native Cocoa/Metal release quick gate also aborts at step 5. Tab out of a
sidebar date field reaches the same failure through `editingFinished` →
`Library.setDateRange`. Queuing the reset through `Qt.callLater` was tested
and also fails: the later mutable slot still crosses the same proxy contract.
No release containing qtbridge 0.3.0 had shipped when this was investigated.

**Callback and ownership chain.** QML → `invoke_slot_mut` (holds the model's
`RefMut`) → mutable model operation → `QListModelBase::reset` →
`base_begin_reset_model(&mut self, …)` → `try_store_handle_and_call_cpp_mut`
(store `BorrowState::Mutable`, call C++, restore old state) →
Qt `beginResetModel` → synchronous `modelAboutToBeReset` →
`QQmlDelegateModel::_q_modelAboutToBeReset` → `roleNames` →
C++ proxy back-pointer → the same Rust proxy's `role_names`.
The intended handoff lets that callback read the already-borrowed model.
Without a usable handoff it takes the conflicting fallback borrow.

The critical bridge is handwritten `qtbridge-interfaces` code using direct
`#[cxx::bridge]`. CXX transports that declared contract. CXX-Qt is a
dependency but does not author this proxy contract.

**Standalone evidence.** The completed isolation uses no RowPlay code.
[The upstream report and attachments](upstream/qtbridge-model-reentry/README.md)
preserve the reproducer, tested patch and codegen excerpts.

| Correctly wired qtbridge 0.3.0 variant | Debug | Release |
|---|---|---|
| QML singleton | PASS 3/3 | FAIL 3/3 |
| Creatable QML type | PASS 3/3 | FAIL 3/3 |
| `set_initial_object` + required root property | PASS 3/3 | FAIL 3/3 |

Singleton registration is not required. The earlier non-singleton reducer had
broken QML (missing initial property and an unresolved model name), so its
reset never executed. Its apparent pass was invalid evidence.

With only `qtbridge-interfaces` at O0, release passes 3/3; ordinary optimised
release fails 3/3. Changing only qtbridge's outbound QListModel proxy wrappers
to shared Rust receivers, and their callers from `&mut *proxy` to
`&*proxy`, gives patched debug PASS 3/3 and patched release PASS 5/5.
All three correctly wired variants then pass in both profiles. Patched
release with `codegen-units=1` also passes 3/3. Qt, Rust, CXX, CXX-Qt,
cxx-qt-lib, cxx-gen, the reproducer and QML are unchanged between each
unpatched/patched comparison. The model stays mutable; the C++ operation
still receives the appropriate `Pin<&mut QListModelProxyCpp>`.
The same receiver pattern exists in QAbstractItemModel and QTableModel;
the patch and runtime claims here cover QListModel reset only, not a full
test of every model notification.

**Optimised IR and final binary.** The unpatched Rust proxy receiver carries
`noalias`. Its optimised `base_begin_reset_model` does not preserve the
`BorrowState::Mutable` tag and fat-pointer stores before the synchronous
C++ call. With the shared receiver, that exclusive `noalias` contract is
absent, the three stores precede the C++ call, and `role_names` consumes
the handoff successfully. The existing `base_role_names(&self, …)` is an
in-crate control that also preserves its handoff (the immutable tag).

The saved IR emission uses one codegen unit; the ordinary release binaries
use 16. Final-binary disassembly agrees with the 0.3.0 comparison. This
controlled comparison supersedes the earlier isolated macOS IR observation;
the presence of a store in an earlier artifact alone was insufficient to
establish the failing binary's behaviour. LLVM is optimising according to
the Rust aliasing contract it was given; qtbridge violates that contract.

**Controls and latent history.** A pure CXX-Qt 0.10.0 QAbstractListModel using
the documented custom-base-class pattern passes debug 3/3 and release 3/3
for both creatable and `qml_singleton` variants. The reset synchronously
re-enters `roleNames` and reads Rust state. Its generated representation
does not establish the problematic qtbridge proxy `&mut` contract. CXX-Qt
is not implicated by this evidence. No separate CXX defect was demonstrated
or suggested; its abort is expected handling of the panic, not the cause.

qtbridge 0.2 has the same latent receiver/handoff defect. Its ordinary
16-codegen-unit release build passes 3/3 while keeping the handoff helper
out of line. With `codegen-units=1`, that helper inlines into the exclusive
proxy frame and release fails 3/3. Version 0.2 was not sounder; changes in
inlining exposed the defect in ordinary 0.3 builds.

**Interim mitigation and removal.** RowPlay keeps only
`[profile.release.package.qtbridge-interfaces] opt-level = 0`. O0 contains
the tested optimisation exposure; it is not the source-level soundness fix.
RowPlay's crates and other dependencies stay optimised. No production
dependency is downgraded, upgraded, forked or vendored, and the scratch
patch is not adopted by RowPlay. Remove the override when a fixed upstream
qtbridge release is adopted and the release gates pass without it.
PR #144 is temporary containment only; #143 stays open for that upstream fix.

**Regression protection.** Gate step 45 types the sidebar date range with
QtTest and leaves each field using Tab, asserting focus, range and filtered
rows. The `App release gate` job, required through `App (ubuntu-24.04)`, also runs the release quick gate and uploads
`gate-log-release`; debug assertions retain the gate hooks. This remains the
primary project protection. Until the upstream contract is fixed, the
standalone reproducer additionally supports this inexpensive local/upstream
bridge-upgrade probe:

```sh
cargo run --release --locked --features singleton \
  --config profile.release.codegen-units=1
```

Run it from the report's standalone reproducer (with its documented Qt
environment), without the O0 override. No extra permanent RowPlay CI job is
added. An optional project probe uses the existing gate:

```sh
ROWPLAY_GATE_PROFILE=quick cargo test --release \
  --config profile.release.debug-assertions=true \
  --config profile.release.codegen-units=1 \
  -p rowplay-app --test qml_runtime_gate -- --nocapture
```

**Upstream status.** See the report's duplicate-search and filing status.
Keep #143 open after any merge of #144; closure requires adoption of the
upstream source fix and validation without the O0 override.

*Update (2026-12-02):* qtbridge 0.4.1 ships the source fix: its model
proxies take shared (`&self`) receivers throughout, and no `&mut *proxy`
remains in `qtbridge-interfaces` (57 occurrences in 0.3.0, 0 in 0.4.1). The
defect was those exclusive receivers, so the fix is in the source, not
platform-specific; the reproducer and both Linux release gate probes above
pass without the override, which is removed, and #143 closes with the 0.4.1
migration (entry 24). No macOS arm64 rerun is required for closure.

## 23. `QApp` cannot name the desktop entry (`QGuiApplication::desktopFileName`)

*Still true in 0.4.1 (entry 24):* `QApp` has `application_name` and
`qml_engine`, but no `desktop_file_name`; the workaround below stays.

qtbridge 0.3.0's `QApp` exposes `application_name` and nothing else of
`QGuiApplication`'s identity: no `desktopFileName`, organisation name or
domain, display name or window icon. Its `QGuiApplication` is a private
field. On Linux the desktop file name is what Qt hands the window system:
the Wayland `app_id`, and X11's `_KDE_NET_WM_DESKTOP_FILE` and
`_GTK_APPLICATION_ID`. Without it Qt uses the executable's name, and task
managers (KWin, measured on Plasma 6.6.4) cannot match the window to its
`.desktop` entry. The organisation-domain fallback cannot help either: it
yields `<reversed domain>.<executable>`, not a chosen ID. ADR 0018.

Repro: `QApp::new().application_name("app").load_qml_from_file(...).run()`
under Plasma Wayland; a KWin script prints `window.desktopFileName` as the
executable name, whatever the shipped `.desktop` file is called.

Workaround (no C++, no `unsafe`): cxx-qt-lib 0.10.0 binds the static setter,
and qtbridge 0.3.0 already locks that release, so `rowplay-app` declares it
as a direct dependency at the same exact version and calls
`cxx_qt_lib::QGuiApplication::set_desktop_file_name(&QString::from(id))`
before loading QML. Request: `QApp::desktop_file_name(&str)` beside
`application_name`, or access to the wrapped `QGuiApplication`.

## 24. Migration to qtbridge 0.4.1 (2026-12-02)

Supersedes Dependabot PR #156, whose lockfile was clean (one 0.4.1 family,
CXX-Qt and cxx-qt-lib 0.10.0, nothing resolved twice) but whose Rust no
longer compiled. Qt 6.11.3 (the local install; CI pins its own), Rust
1.98.1, Linux x86_64. qtbridge is now a Technology Preview.

**Lockfile.** `cargo update -p qtbridge --precise 0.4.1` moves qtbridge,
-build-utils, -gen, -interfaces, -runtime and -type-lib to 0.4.1 and drops
`qtbridge-gen-common`. CI's CXX alignment script passes locally: CXX 1.0.198
with cxx-gen 0.7.198 (ABI revision 198), CXX-Qt 0.10.0.

**API changes met.** Only one broke this crate:

- `QmlMethodInvoker`, `invoke_method` and `QmlObject::get_qml_method_invoker`
  are removed. The replacement is `QThreadHandle<T>`, obtained on the Qt
  thread with `QmlObject::get_thread_handle`. It posts a Rust closure to the
  Qt event loop; `invoke` gets `&T`, `invoke_mut` `&mut T`; calls are
  type-checked and need no `#[qslot]`; a closure whose target was deleted is
  dropped silently. Sync and Live now call
  `handle.invoke_mut(Backend::pump_events)`. `pumpEvents` keeps `#[qslot]`
  because the 50 ms QML safety-net timers in `Main.qml` call it.
- Hazard: a closure borrows the object's `Rc<RefCell<_>>`, and qtbridge
  aborts if the object is already mutably borrowed. The 0.3.0 path shared
  the condition: the queued `pumpEvents` call ran through the same mutable
  `#[qslot]` borrow and was documented to panic in the same case (entry 13).
  Either path fails only if delivery happens while the object is mutably
  borrowed, i.e. from a nested event loop inside one of its slots. The risk
  is not new: the 50 ms QML timers already call `pumpEvents` through that
  same borrow. No slot in this crate runs a nested event loop (no `processEvents`, `exec` or `QEventLoop` in
  `crates/rowplay-app/src` or `qml/`); the reasoning is in comments at
  `sync::poke` and `live::finish`.
- `QApp` still lacks `desktop_file_name` (entry 23).
- Nothing else needed changing: the build, clippy and every test compiled
  unmodified.

**#143 probe, without the O0 override** (entry 22):

| Run | Result |
|---|---|
| Standalone reproducer bumped to `=0.4.1`, `cargo run --release --locked --features singleton --config profile.release.codegen-units=1`, `QT_QPA_PLATFORM=offscreen` | PASS 3/3: count 0 → 1, `reset survived`, exit 0 |
| `ROWPLAY_GATE_PROFILE=quick cargo test --release --config profile.release.debug-assertions=true --config profile.release.codegen-units=1 -p rowplay-app --test qml_runtime_gate -- --nocapture` (Xvfb + llvmpipe) | PASS, 4/4 tests, walk to step 232; steps 5 (language → `Library.reload`) and 45 (Tab out of the date fields) framed |
| The same without `codegen-units=1` (CI's release quick gate) | PASS, 4/4, same steps |
| Debug quick gate; debug `cargo test -p rowplay-app` with the full walk | PASS (4/4; 21 + 8 + 4 + 1 + 2) |

The `[profile.release.package.qtbridge-interfaces] opt-level = 0` override
is therefore removed. CI's required release quick gate remains the guard.
Issue #143 closes with this migration: the defect was qtbridge's exclusive
proxy receivers (`&mut *proxy`: 57 in 0.3.0, 0 in 0.4.1), and the Linux
release probes pass without the override. The KDE acceptance harness's
`guards` check for the override is dropped, since the override is gone for
good.
The reproducer's 0.4.1 bump was a scratch copy; the committed reproducer
keeps documenting 0.3.0.

## 25. No way to install a Qt message handler (`qInstallMessageHandler`)

qtbridge 0.4.1 exposes nothing of Qt's logging: `QApp` has no message
handler, and neither has any other public item of `qtbridge`,
`qtbridge-runtime` or `qtbridge-interfaces`. cxx-qt-lib 0.10.0, the release
qtbridge locks, binds `QtMsgType`, `QMessageLogContext`, `qFormatLogMessage`,
`qSetMessagePattern` and `qt_message_output`, but not
`qInstallMessageHandler`. Its argument is a plain C function pointer
(`QtMessageHandler`); cxx passes Rust functions to C++ only as `rust::Fn`,
so binding it takes a C++ trampoline, which is hand-written C++ and FFI.
Issue #172 wanted Qt's and QML's messages (QML warnings, `console.log`) in
the app's log file. Without a handler they keep going to Qt's default
handler: stderr, or `OutputDebugString` on Windows when stderr is not a
console. A release build started from a desktop launcher shows neither.

Repro:
`grep -rn qInstallMessageHandler ~/.cargo/registry/src/*/qtbridge-*0.4.1 ~/.cargo/registry/src/*/cxx-qt-lib-0.10.0`
finds nothing.

Request (qtbridge): a handler on `QApp`, such as
`QApp::message_handler(impl Fn(MessageType, &str /* category */, &str) + Send + Sync + 'static)`,
installed before the engine loads QML. Or, in cxx-qt-lib:
`q_install_message_handler(fn(QtMsgType, &QMessageLogContext, &QString))`
with the trampoline on its C++ side, next to the types it already binds.

Status: open. rowplay-qt writes its own Rust lines to the log file and
leaves Qt's messages on the default handler. Issue #172 stays open until
they reach the file. Issue #193 weighs the options and recommends asking
upstream for this hook (qtbridge or cxx-qt-lib) first, with a crate that
hosts the C++ handler as the fallback.

## 26. No safe way to turn on Qt logging categories or set the message pattern (0.4.1)

The replay-entry trace (issue #67) wanted Qt's own per-frame split
(`qt.scenegraph.time.renderloop`: sync, render, swap) whenever
`ROWPLAY_REPLAY_TRACE` is set. A Rust application cannot switch it on from
inside the process without `unsafe` or C++:

- `QApp` has no setter for logging filter rules
  (`QLoggingCategory::setFilterRules`) and none for the message pattern.
- cxx-qt-lib 0.10.0 binds `q_set_message_pattern`, but as an `unsafe fn`,
  which `#![forbid(unsafe_code)]` rules out.
- Rust 2024 makes `std::env::set_var` unsafe, so the process cannot set
  `QSG_RENDER_TIMING`, `QT_LOGGING_RULES` or `QT_MESSAGE_PATTERN` for Qt to
  read when the application starts.

Minimal repro: any qtbridge application under `#![forbid(unsafe_code)]`
that wants `qt.scenegraph.time.renderloop=true` without its user exporting
`QT_LOGGING_RULES`. Workaround: the trace stamps its own lines from Rust
(`eprintln!` on one monotonic clock), and an entry-measurement run exports
`QSG_INFO=1`, `QSG_RENDER_TIMING=1` and `QT_MESSAGE_PATTERN` by hand. Asked for: `QApp::logging_filter_rules(&str)` and
`QApp::message_pattern(&str)`, applied before the engine starts.

## What worked

- `QApp::new().register::<T>().add_import_path("qrc:/qt/qml").load_qml_from_file(...)`
  mixes Rust-registered types and a `qmldir`-based module under the same URI.
- `qresource::register_bytes` with an `rcc --binary` blob from `build.rs`.
- `Member`-based properties with a shared `Notify` signal, `Constant` members,
  `u64` / `f64` / `String` / `i32` members, and a `&mut self` slot called from
  `FrameAnimation` every frame with no visible overhead in the smoke scene.
- `Qt.exit(code)` propagates through `QApp::run()` to the process exit code.
- Build: `qmake` on `PATH` (or `QMAKE`) is enough; the C++ bridge crates compile
  in about a minute on the first build and are cached afterwards.
- `#[qobject(NoQmlElement, ConvertToCamelCase)]` plus a manual `QmlRegister`
  registers four singletons (`Library`, `Detail`, `Settings`, `Sync`) under
  one custom `RowPlay` URI next to a `qmldir` module of the same name — the
  note #1 workaround scales.
- `Vec<String>` / `Vec<i32>` `Constant` properties, `String`/`bool`/`i32`/
  `f64` `Member` properties with a shared `Notify` signal, and `&mut self`
  slots called from QML at UI rates with no visible overhead.
- `get_qml_method_invoker()` inside a slot + `invoke_method("pumpEvents")`
  from a worker thread (note 13).
- Second `rcc --binary` blob for the `lrelease` output registered alongside
  the QML blob through `qresource::register_bytes` — multiple blobs coexist.
- `#[qobject(Base = QListModel)]` + `#[derive(QModelItem)]` for a 5,000-row
  `ListView`: bulk `Vec` swap + `reset()` (guarded, note 14), `required
  property` role access in delegates, smooth scrolling with lazily created
  delegates. Filtering 5k rows takes 2.5–7.7 ms in the view-model.
- A `Vec<f64>` `Member` property with a `Notify` signal (`Replay.sunOffset`,
  `crates/rowplay-app/src/backend/replay.rs`) reads as a JS array in QML
  (`Qt.vector3d(Replay.sunOffset[0], …)`).
- `serde_json::Value` `Constant` properties (the `serde_json` feature) as
  read-only QML maps and lists: `Replay.meshRoles[node.objectName]` keyed
  lookup, `Replay.anchors` iterated with `.template` / `.position[0]`, and
  `Replay.materialSpecs` cross-checking the statically declared role
  materials in `ReplayScene.qml` against the Rust spec table at startup —
  structured data crosses the bridge without a `QGadget` (the note #4 ask
  still stands for typed or writeable values).
- A `[build-dependencies]` entry on the workspace's own `rowplay-viewmodel`
  lets `build.rs` validate the vendored V3 pack with the same `validate_v3`
  the app uses, on the same bytes the app embeds with `include_bytes!`; the
  balsam module is a third `rcc --binary` blob (`rowplay_replay.rcc`)
  registered next to the other two.

## Not qtbridge, but worth knowing

### Blender Direction C pipeline (2026-09-26)

Linux Qt 6.11.2 balsam preserves the generated probe's clearcoat amount and
roughness, transmission, IOR and PNG normal map (measured with a scratch
conversion probe); the retained athlete imports as a Qt
Skin. No new qtbridge API or C++ island is needed. Optional compression and
texture-extension paths are not used; see the compatibility matrix in
`tools/blender/README.md` for what has and has not been revalidated here.

Qt's HDR baker emits six-face RGBA16F KTX1, 512-square faces and six mip levels,
about 16 MiB per sky. `tools/blender/probes.py` validates that layout and reduces
each level independently to a 128-square top level (about 1 MiB), preserving
roughness indexing and the last diffuse level. Runtime KTX avoids rebaking the
HDR in the replay. Generated HDR sources are permitted by ADR 0016; external
HDRIs remain prohibited. On an Apple M5 under Metal, balsam baked and compacted
both skies and the probes passed visual acceptance (`docs/blender-audit.md`).

An `InstanceList`'s entries are `InstanceListEntry`, not `Instance`: QML
that names the latter fails to load, and as in note #16 the process stays
alive without a usable window. An overlay name filter also
matched material objects; it now requires a `visible` property before hiding
the obsolete painted water overlays. Neither fault was silently ignored.

### Blender Phase 2: shell and oars (2026-09-26)

These come from the Qt 6.11.2 sources (`qssgvertexpipelineimpl_p.h`,
`qssgrenderdefaultmaterialshadergenerator.cpp`), and each was then seen in a
native Metal capture:

- **Vertex-colour masks need the attribute.** Masks
  (`vertexColorsMaskEnabled`, `vertexColorRedMask`, ...) switch on only for a
  mesh that carries a colour attribute. Other meshes get a mask of 1. So one
  material can carry the hull's wet band while the other parts sharing it are
  untouched. balsam keeps glTF `COLOR_0` as `attr_color`.
- **A negative scale does not flip the winding.** A reflected model's front
  faces are culled under the default back-face culling. `NoCulling` makes the
  material double-sided, and the shader then multiplies the normal by
  `gl_FrontFacing ? 1 : -1`, which inverts a reflected model's lighting. The
  left blade (reflected in its own z) therefore uses a copy of its material
  with `cullMode: Material.FrontFaceCulling`.
- **Blender's glTF exporter writes min/max only for POSITION.** The V3 asset
  rules require finite bounds on every attribute. `canonical.bound_attributes`
  adds them, and fails on any non-finite value.

### Blender Phase 3: environment and water (2026-09-26)

Checked in the Qt 6.11.2 sources and then in native Metal captures:

- **balsam names mesh files predictably.** A glTF mesh becomes
  `meshes/<name>_mesh.mesh`, with the name in lower case and every other
  character an underscore: the buoy's `Sphere` became `sphere_mesh.mesh`. A
  declarative `Model { source: "…/meshes/…mesh" }` loads that file directly, so
  the environment never goes through balsam's component, its placeholder
  materials or a runtime walk. `build.rs` checks that every expected file
  exists, so a naming change fails the build.
- **`instanceCountOverride` selects a tier without re-uploading.** Each
  variant's instance table is sorted by tier, so every tier is a prefix.
  Changing the override draws fewer or more instances of the table uploaded
  once. The export guarantees every table has a Low instance, so no count is
  zero.
- **Instance colour multiplies the vertex colour.**
  `qssgvertexpipelineimpl.cpp` sets `qt_vertColor = attr_color` for a mesh
  with colours, then `qt_vertColor *= qt_instanceColor` when instanced. A
  plant's tint scales its baked crown shading, and the material's base colour
  (the scheme's tint) multiplies both.
- **Depth fog** is `pow(smoothstep(near, far, distance), curve) * density`
  towards the fog colour (`fog.glsllib`), applied to materials and not to the
  sky. The Blender review renders reproduce it.
- **`QSG_NO_VSYNC` does not unthrottle Cocoa/Metal.** With it set, the
  replay bench's `renderStats.frameTime` and wall intervals stayed at 8.33 ms
  on a 120 Hz display, so on this Mac the bench shows no headroom. The Metal
  HUD (`MTL_HUD_ENABLED`, `MTL_HUD_LOG_ENABLED`) loaded but logged no metrics,
  so GPU time went unmeasured.

### Blender Phase 4: course dressing and venue furniture (2026-09-27)

Checked in native Metal captures and in the tools' output:

- **balsam keeps a mesh's primitives as subsets, and `Model.materials` maps
  onto them in order.** A glTF mesh whose primitives are split by material
  slot (Blender's placeholder-material export) becomes one `.mesh` file
  with one subset per primitive; a `Model` with `materials: [a, b, c]`
  draws subset `i` with material `i`. The dressing relies on it: one Model
  per structure, its paint, timber, metal, glass and float parts each with
  their own `PrincipledMaterial`, seen in the tower's dark glazing band
  between its white wall bands. The exporter records the class order by
  matching each written primitive back to its slot by the centroids of its
  triangles, so a reordering would refuse the export rather than swap
  materials silently.
- **Blender writes one index accessor for primitives of identical
  topology.** Two boxes anywhere in the file share an index buffer, so a
  pack of hard-surface parts always shares some. `canonicalize_pack` now
  sorts a shared accessor once and checks that every primitive sharing it
  addresses the same vertex count; balsam converts the shared accessor
  without complaint (twenty mesh files, every one loading).
- **A variant with no instance at a tier is hidden by a binding**
  (`visible: tierCounts[tierIndex] > 0`) rather than drawn with an
  `instanceCountOverride` of 0. Whether Qt draws such a Model once at its
  own transform was not measured; the binding sidesteps the question, and
  the environment keeps its rule of a Low instance for every variant.
- **balsam's mesh naming held**: `dressing:row:finish-tower` became
  `meshes/dressing_row_finish_tower_mesh.mesh`, as the Phase 3 note
  predicts, and `build.rs` checks every expected file exists.
- **The High shadow check moved for a legitimate reason.** With the tower,
  the launch pontoon and the jetty casting at High, the check's capture
  (the replay's first frame, looking at the campus) reads 2.44 % of the
  capture darkened by 8.68 % in light, from Phase 3's 1.05 % / 7.83 %. No
  bound was touched; the 1 % floor and 5 % darkening stand.

### Morph targets on a multi-primitive model (ADR 0025)

Found while giving the athlete's skin corrective shapes (Windows 11, D3D11,
Qt 6.11.2, Blender 5.3.0):

- The athlete's mesh has eight primitives (sixteen since ADR 0026) and eight shapes. glTF puts
  targets on a primitive, so balsam writes 64 `MorphTarget`s and lists all
  of them in the one model's `morphTargets`, a primitive after another.
  Later copies get a numbered id; `objectName` is the shape's name on each.
- The order the `MorphTarget`s are declared in is not the list's, and
  differs by platform: balsam writes its resources after a `std::sort`
  that leaves morph targets equal (v6.11.2, `qssgqmlutilities.cpp`).
  libc++ keeps them in order; libstdc++ declares a later primitive's
  shape first, which failed the Linux build (2026-12-10). The ids'
  numbers follow that order too. Take the order from `morphTargets`.
- Qt Quick 3D reads the first eight entries only, and entry *i* moves shape
  *i* on every primitive. Weights of 1 on the first 8 and on all 64 drew
  the same pixels, and weights on entries 9 to 64 alone drew the same
  pixels as none. The documentation of `Model.morphTargets` does not say
  so. `build.rs` keeps the first eight and removes the rest.
- Eight is also the most shapes a mesh can rely on. With nine shapes on
  every primitive (72 targets), a weight on the eighth entry moved its
  shape and a weight on the ninth or tenth moved nothing, on Direct3D 11.
  On Metal (macOS, Qt 6.11.2 and 6.12.1) a weight on the ninth entry
  moved its shape (164 and 158 pixels) and the tenth moved nothing. The
  documentation of `MorphTarget` names no limit.
- Qt 6.12.1 reads the list as 6.11.2 does (Metal, 2026-12-11). balsam
  6.12.1 writes the athlete's 64 targets in the same order, the first
  eight entries draw what all 64 draw, and entries 9 to 64 alone draw
  nothing.
- The gate checks only the two shoulder shapes. On a full walk it grabs
  the SkiErg's frame again with the athlete's seventh and eighth shapes
  forced, which move only the upper sleeves (the ninth primitive since
  ADR 0026's outfit regions; the shirt, the second, before), and the pair
  must differ where those shapes are on screen and nowhere else
  (`replay-ski-shapes`, `assert_corrective_shapes_draw`). A pass shows that
  the list's seventh and eighth entries move the shoulder shapes on that
  primitive. It shows nothing about the other six shapes, or about the skin and
  the other primitives: those points rest on the probes made by hand above.
  The check runs only with `QSG_RHI_BACKEND` and
  `ROWPLAY_SMOKE_SCREENSHOT_DIR` set. Without them, or under another
  profile, the test still passes, and prints `pixel checks skipped` with
  the reason. Since the athlete got levels of detail, the walk forces the
  same shapes on the rower's chase frame too (`replay-ghost-shapes`), which
  draws a coarser level than the skier's.
- `View3D.mapFrom3DScene` needs the view's `camera` set. A scene that
  leaves Quick 3D to find its one camera draws correctly, and the call then
  only warns "Cannot resolve view position without a camera assigned!".
- A position-only target comes out as `attributes: MorphTarget.Position`.
- balsam reads Blender's sparse morph accessors, including the one-entry
  accessor a primitive gets for a shape that does not touch it.
- The generated `.mesh` stores every target dense: 2,796,100 bytes without
  shapes, 6,365,924 with eight position-only ones.

### Levels of detail on the athlete

balsam's `--generateMeshLevelsOfDetail`, which `build.rs` passes for the
athlete's GLB alone, writes the levels into its one `.mesh`, and Qt picks
one per view from the size the model covers on screen. No QML changes are
needed for that, and on Qt 6.12.1 the levels skin and morph: the athlete is
drawn three times (itself, the ghost and the rowing water's reflection),
each skinned and morphed in the vertex shader.

- **`levelOfDetailBias` runs backwards from a quality setting.** 1 trusts
  balsam's figures, a smaller value keeps more detail for longer, and 0
  draws the full mesh. `Model` and `Camera` each have one.
- **The scene sets 0.25 on the athletes' `Model`s** (`athleteLodBias`,
  `ReplayScene.qml`), found by walking the component, so the scene's camera
  and the water's mirror camera both use it. No balsam output is patched
  for it. A camera's bias would have to be repeated on each camera, and
  would take in whatever else later gets levels.
- **Chosen from 0.25, 0.35 and 0.5**, keeping the most detail whose cost
  stays small. All three keep the rower's eyes and brows at the chase
  camera in a 1200 x 800 window; at 0.35 and 0.5 the nose and mouth turn
  blotchy. 0.25 costs 0.0 to 0.6 ms of GPU time over 0.5.
- **The close-up lens turns the levels off** (its camera's bias, 0). From
  2.4 m, 0.25 alone still drew only 60 % of the SkiErg athlete's indices.
  Its captures are for judging the mesh; a rower close-up's reflection
  still uses the levels.
- **Triangles drawn**, 1200 x 800, of the full 48,632: the skier 24,292 at
  the chase camera, the rower 12,964, the rival 8,738, and the rower's
  reflection 2,341. A larger window or a denser screen draws finer levels
  by itself. The levels are meshoptimizer's inside balsam, so no one has
  reviewed their shapes as art; they follow the reviewed mesh at build time.
- **The gate** logs what each view draws as set up and with one athlete at
  full detail (`gate lod …`), on the SkiErg's and the rower's chase frames
  and close-ups, and forces the shoulder shapes on both chase frames: they
  move on the coarser levels (375 px on the skier, 98 px on the rower).
  A state whose frame is not drawn within the hold's 60 ticks logs
  `failed`, and so does every state after it; the scene is restored
  and the test fails, because the counts would be an earlier frame's.
- **Size.** The athlete's `.mesh` grows from 6,365,924 to 9,069,464 bytes
  and the release binary, built with the test hooks, by 2,707,456
  bytes (41.05 to 43.76 MB).

**Frame time** (Windows 11, Direct3D 11, Intel UHD Graphics 630, Qt 6.12.1,
2026-12-12): the replay bench on release builds with test hooks, ghost
loaded, 600 frames a tier, no vsync, an otherwise idle machine, `main` and
the three biases interleaved over three rounds. A scratch patch, not
committed, logged `renderStats.lastCompletedGpuTime` (`QSG_RHI_PROFILE=1`).
Render-thread time is `renderStats.frameTime`; `renderTime` alone jumped
between 0.4 and 18 ms from run to run with vsync off. Means of the three
runs' medians, in ms:

| Sport, tier | GPU, `main` | GPU, 0.25 | Render thread, `main` | Render thread, 0.25 |
| --- | ---: | ---: | ---: | ---: |
| RowErg, Low | 5.86 | 5.29 | 6.42 | 5.96 |
| RowErg, Medium | 9.67 | 8.41 | 10.37 | 9.01 |
| RowErg, High | 20.57 | 18.30 | 21.26 | 19.21 |
| RowErg, Ultra | 25.22 | 22.75 | 26.07 | 23.41 |
| SkiErg, Low | 2.77 | 2.30 | 5.96 | 5.98 |
| SkiErg, Medium | 4.70 | 3.94 | 5.93 | 5.85 |
| SkiErg, High | 13.25 | 11.74 | 13.83 | 12.94 |
| SkiErg, Ultra | 18.04 | 16.71 | 19.33 | 17.76 |
| BikeErg, Low | 2.70 | 2.23 | 5.92 | 5.98 |
| BikeErg, Medium | 3.51 | 2.86 | 5.87 | 5.92 |
| BikeErg, High | 11.22 | 9.93 | 11.96 | 10.61 |
| BikeErg, Ultra | 15.21 | 14.07 | 15.50 | 14.32 |

The GPU time fell in every round, tier and sport, by 0.30 to 3.10 ms. The
render thread sits on a 6.00 ms floor where the scene is light.

### Specular anti-aliasing

`SceneEnvironment.specularAAEnabled` makes Qt's lit materials rougher
where the normal changes fast across a pixel, so a thin highlight spreads
instead of sparkling. The scene's `ExtendedSceneEnvironment` turns it on
for the rower at all four tiers (`specularAa` in the tier settings) and off
for the SkiErg and the BikeErg. The mirror view does not use it.

- **Where it changes the image.** The rower's riggers, the oar looms and
  the deck. Without it, the rigger stays break into bright dots that move
  from frame to frame, most at Low, which has no MSAA. With it, they are
  solid lines. The far railings, the window frames, the far oars and the
  water do not change.
- **Where it does not.** The SkiErg's frames do not change. On the
  BikeErg, only the spokes of the turning wheel change, and they flicker
  slightly more.
- **How it was found.** Eight frames 1/60 s apart, paused, for each sport,
  tier and scheme, on `main` and with the setting on: a scratch patch, not
  committed, put the strip in the gate walk. The mean second difference of
  luminance from frame to frame fell by 2 to 5 % on the rower, changed by
  less than 1 % on the SkiErg and rose by 1 to 5 % on the BikeErg. At most
  0.5 % of the pixels of a frame change.
- **Cost** (Windows 11, Direct3D 11, Intel UHD Graphics 630, Qt 6.12.1,
  measured as in "Levels of detail on the athlete", over three
  interleaved rounds). GPU time on the rower, in ms, without to with: Low
  5.49 to 5.65, Medium 8.90 to 8.99, High 18.99 to 18.95, Ultra 23.63 to
  23.68. Turned on for all sports, it cost the SkiErg and the BikeErg 0.01
  to 0.50 ms for no visible change.

### Venue instancing (#121)

Found while making the baked venues' instance groups draw (Xvfb, llvmpipe,
Qt 6.11.3):

- **`Instance` is not a Qt Quick 3D type.** `InstanceList { instances:
  [Instance { … }] }` fails with `Instance is not a type`, and
  `Qt.createQmlObject` throws. The entry type is `InstanceListEntry`.
- **An instancing object assigned from JavaScript to a statically declared
  balsam Model renders.** The venue walk sets each archetype Model's
  `instancing` to the `FileInstancing` its variant's component declares.
  This is a per-case proof under the consolidated dynamic-content rule
  above, which stands: the components themselves are static.
- **`FileInstancing` reads XML instance tables as they are,** with no
  `instancer` step: `build.rs` writes each venue group's table beside the
  component.
- **`FileInstancing` reads its table at the first scene sync, not when its
  component loads.** `setSource` only marks the table dirty;
  `getInstanceBuffer` reads the file, and `updateSpatialNode` calls it
  during the render sync (`qquick3dinstancing.cpp`, Qt 6.11.2).
  `instanceCount` is 0 until then, and `instanceCountChanged` announces the
  read. A check that reads `instanceCount` when the component loads sees 0
  for every table (it read 0 at 0.37 s and Qt announced every count at
  0.80 s, native D3D11). On the `offscreen` platform no sync runs, so no
  table is ever read. A table Qt cannot open draws nothing and logs
  `QQuick3DFileInstancing::getInstanceBuffer … could not load`, which the
  gate forbids.
- **A url read from one component's object is relative to that
  component.** balsam writes a Model's `source` relative to its component
  (`meshes/mesh_N_mesh.mesh`). Since Qt 6 a url property keeps a relative
  URL as written and resolves it only where it is used ("Changes to Qt
  QML", URL resolution), and Quick 3D resolves a Model's `source` in the
  Model's own QML context. A Model created elsewhere with that `source`
  looks in its own directory, logs `QSSG.warning: Failed to find file` and
  `Failed to load mesh`, draws nothing, and keeps empty `bounds` (minimum
  +FLT_MAX, maximum −FLT_MAX). Resolve the url in the source object's
  context first: Qt 6.11's `Qt.resolvedUrl(url, object)` does. The gate
  fails on either Quick 3D message.

### Qt Quick 3D Particles (Blender Phase 7.1, 2026-12-07)

Qt 6.11.2, checked in scratch scenes by counting the pixels a capture
changes, then in the replay scene.

- **`VectorDirection3D.direction` defaults to 100 units a second upward.** A
  velocity that sets only `directionVariation` still launches every particle
  at 100 m/s. The first wake did that: Qt reported its particles alive, the
  emitter was in place, and not one pixel differed from the same frame with
  the particles hidden. Set `direction` whenever a `VectorDirection3D` is
  used.
- **`startTime` cannot lay a trail behind a moving emitter.** A system
  restarted with `startTime: 4000` puts every warm-up particle at the
  emitter's current position.
- **`burst(count, duration, position)` takes a position in the emitter's
  parent's frame**, not the scene's, and adds it to the emitter's own
  position (`qquick3dparticleemitter.cpp:1005` at v6.11.2). Bursts issued in
  the same tick as `reset()` are lost with it.
- **An emitter's velocity turns with its parent node.** An emitter under a
  node turned 90° about Y sent a +x velocity along the scene's −z.
- **`loggingData.particlesUsed` is not a live count.** It stayed at 20 after
  the `reset()` that cleared a 20-particle trail.
- **`ParticleSystem3D.paused` freezes the picture exactly**: two captures
  1.5 s apart were identical. Its `visible` hides the particles without
  stopping them.
- **A `ParticleSystem3D` keeps the window redrawing for as long as it
  exists.** A still scratch window presented no frame in 3 s; with a
  `ParticleSystem3D` in the scene it presented 432 (144 Hz), stopped, paused
  or running, with no particle alive. Its update animation "runs always"
  (`qquick3dparticlesystem_p.h:155-157` at v6.11.2). The first water effects
  kept one in every replay: CI's llvmpipe walk drew frames `main` never
  draws and took 2.8 s longer at the tier cycle (the spec's design.md,
  section 6), and an idle replay would have kept a user's GPU busy. Put the
  system in a `Loader3D` and load it only while it has work: once the
  loader had unloaded it, the scratch window presented no frame again.
- **Starting a system resets it and clears `paused`.** `setRunning(true)`
  calls `setPaused(false)` and `reset()` before it starts the animation
  (`qquick3dparticlesystem.cpp:284-299`). A `paused` binding whose value has
  not changed is not applied again, so a system restarted on a paused replay
  runs.
- **Changing a particle's `maxAmount` resets it**
  (`qquick3dparticlespriteparticle.cpp:447-455`; the property's
  documentation says so). Allocate once, at the largest budget.
- **A colour table drawn by a Qt Quick item is premultiplied.** A
  `Texture.sourceItem` gradient from white to transparent, used as a
  `SpriteParticle3D.colorTable`, turns the particle grey as it fades and
  ends darker than the background. An image file would be needed for a
  clean ramp.
- **Qt's bundled software OpenGL reproduces CI's llvmpipe timings on
  Windows.** `QT_OPENGL=software QSG_RHI_BACKEND=opengl` loads
  `opengl32sw.dll` (Mesa). It offers a 3.0 compatibility context, where
  Qt Quick 3D's pipelines fail to build; with
  `MESA_GL_VERSION_OVERRIDE=4.5COMPAT MESA_GLSL_VERSION_OVERRIDE=450` the
  gate walk passes, in about 150 s.
- **`InstanceListEntry.color` is not a clean data channel.** A size passed
  through it drew about 15 times less area than the same number in a
  `QQuick3DInstancing` subclass's raw table. The ratio fits a colour-space
  conversion; the cause was not confirmed.
- **qtbridge 0.4.1 has no instancing base.** `Base = …` accepts only
  `QListModel`, `QTableModel` and `QParserStatus`, so a `QQuick3DInstancing`
  subclass cannot be provided from Rust.

### Platforms and tooling

- The `offscreen` QPA platform falls back to the software scene graph, where
  Qt Quick 3D refuses to render (`QSGRendererInterface::isApiRhiBased`). Headless
  rendering needs Xvfb with `xcb` (`libxcb-cursor0 libxcb-icccm4 libxcb-keysyms1
  libxcb-shape0 …` installed) or `eglfs` with `QT_QPA_EGLFS_INTEGRATION=eglfs_x11`,
  plus Mesa (`LIBGL_ALWAYS_SOFTWARE=1`, `QSG_RHI_BACKEND=opengl`).
- Qt warns about the `C` locale; set `LANG=C.UTF-8` in CI.
- aqtinstall 3.3.0 (latest release) cannot install Qt 6.11 or 6.12 on
  Windows: the Windows repository moved to per-arch folders
  (`qt6_6112/qt6_6112_msvc2022_64/Updates.xml`) and aqt still looks for
  `qt6_6112/qt6_6112/Updates.xml` (miurahr/aqtinstall#1007, fixed by
  miurahr/aqtinstall#1000, unreleased). For 6.12.1 its
  `list-qt windows desktop --arch 6.12.1` fails on `Updates.xml` the same
  way. CI installs aqt from the pinned merge commit via
  `jurplel/install-qt-action`'s `aqtsource` on Windows only; Linux and macOS
  work with the released 3.3.0.
- **balsam chooses the ids in a generated component.** Qt 6.12.1's balsam
  writes `id: root` and `objectName: "Root"` on the root node; 6.11.2's
  wrote `id: node` and no name. `build.rs` (`bind_athlete_materials`) reads
  the ids from the generated file and assumes none: it finds each material
  by its `objectName`, which balsam copies from the glTF material's name,
  and puts the athlete's colour properties on the document's root object,
  balsam's own wrapper around the glTF scene. Nothing else in the build or
  the scene reads the root's id or name.
- **Two `View3D`s on one scene (`importScene`): layers hide a model in one
  view, and each view keeps its own tonemap** (Qt 6.11.2 and 6.12.1, D3D11,
  the same figures on both). A model on `ContentLayer.Layer1` is absent
  from the view whose camera has `layers: ContentLayer.Layer0` and drawn in
  the view whose camera names both layers. A view with
  `TonemapModeFilmic` and one with `TonemapModeNone` on the same scene each
  match a single-view reference exactly.
- **Two `View3D`s on one scene need Qt 6.12 when a model is hidden at
  runtime.** On Qt 6.11.2 (D3D11) a change of a Model's `visible` reaches
  only one of the two views, and the other keeps drawing the model: 12 runs
  of 12, with the second view visible or sampled as a texture, for a plain
  and an instanced Model. Which view misses it varies between runs. A
  change of `layers` misses the second view the same way (4 of 4), while
  `opacity`, `scale` and position changes reach both. Qt 6.12.1 applies all
  of them in both views (10 of 10 for `visible`). Tier changes and the scene
  rules hide models through `visible`.
- **`SkyMaterial` (Qt 6.12.1): a light probe beside it leaves the sky
  undrawn.** With `backgroundMode: SceneEnvironment.SkyMaterial`, a
  `skyMaterial` in the default `SkyMaterial.Cubemap` mode and any `Texture`
  as the environment's `lightProbe`, the background is not drawn: a grab's
  sky is `0, 0, 0`, and in a window the item behind shows through. A
  `Texture` with no source does it too, and so does `enableIBL: false`
  with a loaded probe, which the documentation describes as supported
  ("Cubemap forces the cubemap to be generated even when enableIBL is
  false"). Nothing is logged. With `lightProbe: null` the sky is drawn and
  lights the scene. The replay binds `lightProbe` to `null` for rowing and
  to the baked probe for the other sports.
  - Repro: an `ExtendedSceneEnvironment` with `backgroundMode:
    SceneEnvironment.SkyMaterial`, `skyMaterial: SkyMaterial {}` and
    `lightProbe: Texture {}`.
  - A relative `fragmentShader` URL resolves against the QML file, in the
    resource system too, and a QML `color` property arrives in the shader
    linear, as documented.
  - Two `View3D`s on one scene can name the same `SkyMaterial` on
    Direct3D 11: each drew the sky with its own tonemap, within one level
    of a single view. On OpenGL they cannot (Intel UHD 630, Windows, Qt
    6.12.1). A second view that is only sampled as a texture gets a sky
    that darkens toward the zenith, and with both views on screen the
    first one's sky is black and its image-based lighting is wrong.
    Nothing is logged. A `SkyMaterial` instance per view draws both
    correctly, and the OpenGL capture then matches Direct3D's.
- **Software OpenGL on this Windows machine is no stand-in for CI's
  llvmpipe.** Qt 6.12.1's `opengl32sw.dll` is Mesa 11.2.2 (llvmpipe,
  OpenGL 3.0). The gate's quick walk with `QSG_RHI_BACKEND=opengl
  QT_OPENGL=software` gets a context and passes, but the rowing scene it
  draws has a white sky and no instanced models. It still shows which way
  up a texture is. Direct3D's
  software rasteriser works: `QSG_RHI_PREFER_SOFTWARE_RENDERER=1` with the
  default Direct3D 11 picks the Microsoft Basic Render Driver.
- **An untonemapped view is not the linear input of a tonemapped one where
  a light probe is involved** (qtquick3d `v6.12.1`, the same in 6.11.2).
  `qt_exposure` (`tonemapping.glsllib`) applies `1 - exp(-colour * exposure)`
  to the sky box and the probe's lighting only when a tonemapper is on, or
  when the layer's mode is the internal `Custom` that an
  `ExtendedSceneEnvironment` with a tonemapper sets (`ForceIblExposure`,
  `qssglayerrenderdata.cpp`). `TonemapModeNone` skips it, in an
  `ExtendedSceneEnvironment` as well. So a view rendered with
  `TonemapModeNone`, sampled unconverted by a custom material and
  tonemapped once by the sampling view, reproduces an unlit colour exactly
  and a directly lit one within 2 of 255, but not the sky: a procedural sky
  that the tonemapped view draws as `188, 216, 226` comes back as
  `200, 235, 249`. Rendering both views with the same tonemapper instead
  tonemaps the sampled pixels twice (`239, 247, 249` for that sky, and
  `253, 241, 186` for an unlit `243, 194, 79`).
  - `TonemapModeLinear` is the route that works. It applies the exposure
    and `qt_linearTosRGB`, Qt's polynomial approximation of the sRGB curve,
    and no tonemap curve. A custom material that samples such a view and
    applies the inverse, `x * (x * (x * 0.305306011 + 0.682171111) +
    0.012522878)`, hands the sampling view linear light, which it tonemaps
    once. For the rowing scene the sampled pixels then match the sampling
    view's own render within 0.42 of 255 on average (3.00 at most) by day
    and 0.45 (3.81) at blue hour.
- **A `View3D` that is only a `Texture.sourceItem` renders while
  `visible: false`, and its rows follow the graphics API.** Sampled in a
  custom material at `FRAGCOORD.xy / size`, the view's picture comes out
  upright on Direct3D 11 and upside down on OpenGL, hardware and Mesa
  alike: `FRAGCOORD.y` counts from the bottom where `FRAMEBUFFER_Y_UP` is
  positive, and the texture's first row is the picture's top on both. A
  shader that wants a given row tests `FRAMEBUFFER_Y_UP`
  (`rowing-water.frag`).
- **A camera's `layers` choose its lights as well as its models** (Qt
  6.12.1, `QSSGLayerRenderData`'s node filter). A light on a layer the
  camera does not name does not light that view and runs no shadow pass
  for it. Two cameras on one scene can so share every model and differ in
  one light.
- **`CustomCamera.projection` takes OpenGL's convention on every
  backend**: depth from -1 to 1, and Qt applies the clip-space correction
  itself. A projection with an oblique near plane clips at that plane on
  Direct3D 11 and on OpenGL.
- **A shaded `CustomMaterial` gets the mesh's vertex colours only if its
  shader names `VAR_COLOR`, and Qt then multiplies them into `BASE_COLOR`
  itself** (Qt 6.12.1; the documentation does not say so). A fragment
  shader that never mentions `VAR_COLOR` draws the mesh as if its colours
  were white. One that multiplies `VAR_COLOR.rgb` into `BASE_COLOR` draws
  them squared. Naming it once, for instance as `BASE_COLOR`'s alpha,
  gives what a `PrincipledMaterial` with `vertexColorsEnabled` draws, to
  the pixel (`rowing-land.frag`).
- Qt's QML JavaScript engine has no `String.prototype.replaceAll` (ES2021)
  in 6.11 or 6.12; use `split(…).join(…)`.
- `ApplicationWindow.contentItem` is C++-created and refuses `grabToImage`
  ("item has no QML engine"); wrap the shell in a QML `Item` and grab that.
- `grabToImage` callbacks never fire on the `offscreen` QPA platform (no
  frames are produced); screenshot CI steps need Xvfb/`xcb` (or a real
  Wayland session with software GL, which also works:
  `QT_QPA_PLATFORM=wayland QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1`).
- **Xvfb + llvmpipe runs the threaded render loop**, the same loop as a GPU
  host (Qt 6.11.3, Mesa 25.2.8; `QSG_INFO=1` logs `threaded render loop`).
  So `QSG_RENDER_LOOP=basic` is a real change of mechanism there, not a
  restatement of what CI already runs (issue #102's first hypothesis).
- **`QQuickWindow::grabWindow` is reachable from QML without C++**: QtTest's
  `TestResult.grabImage(item)` calls it on the item's window and returns an
  image QML can `save()`. Unlike `grabToImage` (a layer render pass on the
  next frame), it renders the whole window into its own buffer and reads it
  back. The gate uses it with `ROWPLAY_GATE_GRAB=window` (it needs the gate's
  QtTest helper, `ROWPLAY_GATE_KEYS_QML`). Under llvmpipe the two paths'
  replay captures agree within the 3D capture-noise bound (delta ≤ 3).
- ID-based `.ts` catalogues need an empty `<source>` (see note 12); `lupdate`
  writes that shape itself, hand-written files with a non-empty source
  silently break `qsTrId` after `lrelease`.
- **The macOS and Windows Qt Quick Controls styles fall back to Basic,
  not the Fusion they declare** (Qt 6.11.2, run-time style selection).
  - Both styles' CMakeLists list `IMPORTS QtQuick.Controls.Fusion/auto`
    ("Fusion style is the required fallback style"). Qt's documentation
    says a style's qmldir names its fallback.
  - With no fallback set, `QtQuickControls2Plugin::registerTypes`
    registers `QtQuick.Controls.Basic` as an import of the style module,
    and that import wins.
  - Repro on macOS with Qt's `qml` runner: `import QtQuick.Controls;
    Pane {}` pads 12 (Basic; Fusion pads 9). A `ToolBar` is 40 tall
    (Fusion 26), and a `ToolButton`'s background is 40 (Fusion 20).
  - `QT_QUICK_CONTROLS_FALLBACK_STYLE=Fusion` gives Fusion's values.
  - Worth reporting to Qt; ADR 0015 records what it means here.
- **A `containmentMask` larger than its item does not widen its hit area
  on its own** (Qt 6.9+).
  - `QQuickDeliveryAgentPrivate::eventTargets` skips an item, and its
    children, when the point is outside `eventHandlingBounds()` (the
    item's rectangle grown by the largest `margin` of its own pointer
    handlers), and it does this before calling `contains()`.
  - A mask reaching past the item therefore answers only
    `item.contains()` calls, never a real click.
  - Workaround: give the item a passive `HoverHandler` whose `margin`
    reaches as far as the mask. The replay HUD's `HitMargin` does this.
  - Found by real clicks through QtTest's `TestEvent`, after a probe that
    sampled `contains()` had reported the hit areas as working.
- `GridLayout.uniformCellWidths` gives every cell the mean of the items'
  preferred widths, not the widest: five tool buttons of 50.4, 40, 47.3,
  40 and 40 px got 44 each, and the two widest elided (Qt 6.11.2). Size
  the items from the widest yourself. `RowLayout` has no such property;
  assigning it fails the load ("Cannot assign to non-existent property"),
  which leaves the app blocking with no window (note 16).
- A Qt Quick Controls icon first loads an icon-theme file for `icon.name`,
  even with a nonempty `icon.source`. If the theme has no matching file and
  the source is empty, it asks the platform icon engine (SF Symbols on
  macOS, Segoe glyphs on Windows); otherwise it uses the source
  ([`QQuickIconImage::load`, Qt 6.11.2](https://github.com/qt/qtdeclarative/blob/v6.11.2/src/quickcontrolsimpl/qquickiconimage.cpp)).
  `Glyphs.iconSource` supplies Linux's SVG fallback when the theme lacks
  the standard action icon; macOS and Windows keep the source empty for
  their platform engines. The AppImage deploys Qt Svg's image plugin for
  those SVGs. ADR 0018 corrects ADR 0015's earlier precedence claim.
- Popups (Dialog, Drawer, Menu) live in the window's overlay, not under the
  shell's `Item`, so a grab of that item never shows them; grab the popup's
  own item (`contentItem.parent`).
- **Qt Quick Controls underlines an access key always, not while Alt is
  held** (Qt 6.11.2 and 6.11.3; the files involved are byte-identical).
  - A `&` in a button's or menu item's text is hidden, its letter is
    underlined, and `AbstractButton` binds Alt+letter
    (`QKeySequence::mnemonic`, empty on macOS). The underline comes from
    the style's `IconLabel`, whose label is a `MnemonicLabel` with
    `mnemonicVisible`. That property starts true, and nothing in Qt Quick
    sets it, so the underline never waits for Alt as Windows and KDE do.
  - With it false, a `(&X)` suffix (the zh / ja form) is dropped whole,
    brackets included, so the text changes width.
  - An open `Menu` takes the bare letter, and the Alt key closes it.
  - Repro: `ApplicationWindow { visible: true; Dialog { visible: true;
    standardButtons: Dialog.Cancel; Component.onCompleted:
    standardButton(Dialog.Cancel).text = "&Cancel" } }` under Fusion on
    Linux. The C is underlined before any key is pressed, and Alt+C closes
    the dialog.
  - Workaround (ADR 0019, `qml/RowPlay/AccessKeyCues.qml`): follow Alt with
    `Keys` attached to the dialog's popup item, and bind each button's
    `contentItem` label's `mnemonicVisible` to it. Worth reporting to Qt as
    a missing Alt mode.
- **A popup opened while another runs its exit transition loses focus when
  that transition ends** (Qt 6.11.2 and 6.11.3).
  - `QQuickPopupPrivate::finalizeExitTransition` passes focus on only to a
    popup that has focus but not active focus. Otherwise it forces active
    focus onto the window's last focus item.
  - A menu opened during the closing dialog's transition already has
    active focus, so it is passed over and loses its focus. The menu stays
    open, and its letters go nowhere.
  - FluentWinUI3's Dialog has a 167 ms exit transition. Fusion's and
    Basic's have none, so only the Windows leg met this: the gate opened
    the sort menu in the same step that dismissed About.
  - Repro, under FluentWinUI3: in one handler, `dialog.close();
    menu.open()`. Pressing a menu item's letter after 200 ms does nothing.
  - The gate reopens each menu before pressing its letter.
- Qt Graphs in Qt 6.11 uses the post-6.9 type names (`LineSeries`,
  `BarSeries`, `BarSet`, `ValueAxis`, `BarCategoryAxis`, `GraphsView`,
  `GraphsTheme`); most sample code on the web still shows the 6.8 names
  (`Lines`, `Bars`, `ValuesAxis`) or the 6.8 camera-based `GraphsView`.
  Bulk loading is `XYSeries.replace([{x,y}, …])` — one call, object literals
  or `Qt.point` (flat arrays and pair arrays silently produce (0,0)
  points); `BarSet.values = [...]` for bars. Custom tick strings go through
  `AbstractAxis.labelDelegate` (an `Item` with `property string text`).
  Per-series `axisY` works for multi-scale charts, but the extra axis must
  NOT be declared as a `GraphsView` child (its default property is
  `seriesList`, so the axis silently lands there and the series renders
  nothing). `GraphsTheme.colorScheme` has `Automatic` following the system.
- **Qt Graphs 6.12 loads `QtGraphs2D.impl`, and nothing declares it.** A
  `GraphsView` builds its point marker and zoom area from that QML module,
  but `QtGraphs`' `qmldir` names neither an import nor a dependency, so
  `qmlimportscanner` never reports it.
  - On Windows `Qt6Graphs.dll` does not import `Qt6Graphs2DImpl.dll` either.
    `windeployqt` staged neither the module nor the DLL, and the packaged
    app printed `QQmlComponent: Component is not ready` and died with an
    access violation 1.4 s after it started (Qt 6.12.1).
  - On Linux `libQt6Graphs.so` needs `libQt6Graphs2DImpl.so`, which registers
    the module, so the AppImage worked without the module's directory.
  - `ChartTheme.qml` imports `QtGraphs2D.impl`, so the scanner sees it and
    every deployment tool packages it. A package that still misses it now
    fails with QML's "module is not installed", which the launch check
    reads.
- Qt Quick 3D's `RuntimeLoader` (6.11.2) exposes only `source`, `status`,
  `errorString`, `bounds`, `instancing`, `supportedExtensions` and
  `supportedMimeTypes` (`qquick3druntimeloader_p.h`); the nodes it imports
  carry no `objectName` and are not reachable through `children` from QML,
  so neither a material-role walk nor joint posing can address them. Repro:
  `RuntimeLoader { source: "…/rowplay-rigs-v3.glb" }`, then walk `children`
  recursively looking for `objectName === "equipment:row:boat-assembly"` —
  never found. Phase 5a therefore converts the packs with `balsam` at build
  time (ADR 0008, `build_replay_balsam` in `crates/rowplay-app/build.rs`).
- `balsam` output (6.11.2): one `PrincipledMaterial` placeholder per pack
  that every `Model` shares, the glTF `extras` (`replayAsset*`,
  `replayMaterialRole`) dropped, every node's `objectName` set to its glTF
  name, the old athlete's skin as `Skin { joints: [...] }` (51 joints) over `Node`s
  named after the contract's bones (56 `v4*` names, the four `*Contact`
  helpers included) and — unless `--removeComponentAnimations` is passed —
  the three authored clips (`rowplay-v4-row-cycle`, `-ski-cycle`,
  `-bike-cycle`) as `QtQuick.Timeline` `Timeline`s that are `enabled: true`
  with a `TimelineAnimation { running: true; loops: Animation.Infinite }`
  and `KeyframeGroup`s whose keyframes are 58 `.qad` files in an
  `animations/` directory. Bundled without those `.qad` files, the
  auto-running timelines flooded one gate walk with 68,145 "Could not find
  any constructor for value type QQuickQuaternionValueType … Cannot set
  property "rotation"" and 3,717 "position" warnings; the athlete is posed
  from Rust in Phase 5b, so `build.rs` strips the animation component (the
  mesh bytes are identical either way). The generated files need a
  hand-written `qmldir` and rcc aliases to sit at
  `/qt/qml/RowPlay/ReplayAssets/` for `import RowPlay.ReplayAssets`.
- `ProceduralSkyTextureData` lives in `QtQuick3D.Helpers`, and the `Model`
  shadow property is `receivesShadows` (not `receiveShadows`).
- Editing a `ProceduralSkyTextureData` in place does not refresh a light
  probe that has already rendered: with the colour properties rebound per
  sport, the sky box and the IBL stayed on the first sport's palette (the
  sky-top pixel read #90acbc in all three captures). Qt 6.11 sources: every
  setter calls `scheduleTextureUpdate()` → `generateRGBA16FTexture()` →
  `QQuick3DTextureData::setSize/setFormat/setHasTransparency/setTextureData`
  (`proceduralskytexturedata.cpp`) with no `update()` of its own; and
  `QSSGBufferManager::setRhiTexture` (`qssgrenderbuffermanager.cpp`) runs
  `createEnvironmentMap` only while `texture.m_texture == nullptr`, its
  later-update path for `MipModeBsdf` (a light probe) re-uploading only a
  pre-baked `QT_IBL_BAKER_VERSION` file — a regenerated raw image never
  reaches the existing environment cube map. Assigning a *different*
  `textureData` object does refresh it (`QQuick3DTexture::setTextureData`
  sets `TextureDataDirty`, and the manager keys its cache on the data
  pointer). Workaround
  (`qml/RowPlay/Replay/ReplayScene.qml`, `rebuildSky`): a `Component`
  factory creates a new `ProceduralSkyTextureData` whenever the palette key
  changes, assigns it to the probe `Texture` and destroys the old one; the
  captures now read #90acbc (row), #6fa7c9 (ski) and #e0e2e3 (bike). The
  same generator starts the sun at (0, 0, -1) and rotates it about X by
  `sunLatitude`, then about Y by `sunLongitude`. Phase 5b confirmed the
  azimuth convention with the chase camera in frame: `atan2(-x, -z)` from the
  web's SUN_OFFSETS produces a Qt sun direction matching the web's normalised
  offset to three decimal places for all three sports. The replay creates no
  `ProceduralSkyTextureData` (issue #67): the SkiErg and BikeErg skies are
  committed, balsam-prefiltered probes (ADR 0016). The upstream report
  stands.
  A regenerated sky also costs a full prefilter of the probe on the next
  frame, about 14 s under llvmpipe (`docs/roadmap.md`).
- Qt Quick Controls 6.11.2 blocks every `Qt.WindowShortcut` whose item lies
  outside an open popup that is modal **or** closes on Escape
  (`isBlockedByPopup` in `qquickshortcutcontext.cpp`: the first such popup
  in stacking order decides, tooltips aside); `Qt.ApplicationShortcut` is
  not blocked. Checked with QtTest key clicks: an F5 `Shortcut` outside a
  `Drawer` fires while the drawer is closed, and while it is open,
  non-modal and `NoAutoClose`; it does not fire while the drawer is open
  and modal (any close policy) or non-modal with `CloseOnEscape`. A
  `Shortcut` inside the modal drawer's content fires. Repro: an `Item`
  with `Shortcut { sequence: "F5"; onActivated: console.log("F5") }` and
  `Drawer { id: d; modal: false; closePolicy: Popup.CloseOnEscape }`, and
  a `TestCase` that calls `d.open()`, then `keyClick(Qt.Key_F5)`. The
  compact width class's sidebar page is therefore non-modal and
  `NoAutoClose`, closed by the shell's own Escape shortcut, and the modal
  medium drawer carries its own sidebar-toggle and Find shortcuts
  (`Main.qml`).
- A popup's `interactive` governs more than dragging. `Drawer.interactive`
  is documented as "a non-interactive drawer does not react to swipes",
  but in 6.11.2 `QQuickPopupPrivate::tryClose` returns early while it is
  false, and `QQuickPopup::keyPressEvent` accepts Escape without closing
  (`qquickpopup.cpp`): a non-interactive drawer ignores its `closePolicy`
  altogether. Found by pressing Escape and clicking the dimmed strip in
  the running app. To stop a drawer opening on an edge drag, set
  `dragMargin: 0` instead (`AppDrawer.qml`).
- QtTest's `TestEvent` (`import QtTest`) sends real key and mouse events
  in the running app, so a scratch probe can press shortcuts and click
  through popups (on the offscreen platform, where the window is always
  active; window shortcuts match only in the active window). Its
  `mouseWheel` takes `(item, x, y, buttons, modifiers, xDelta, yDelta,
  delay)`, not `TestCase.mouseWheel`'s order, and a wrong order aborts
  on an assert in `quicktestevent.cpp`; its `mouseMove` needs all six
  arguments, `(item, x, y, delay, buttons, modifiers)`, and fails with
  "Insufficient arguments" otherwise. A `ToolTip` declared in a control
  sits in its `data`, not its `children`.
- `createObject` of a Quick 3D object with a 2D parent (the `View3D`) logs
  "QML ProceduralSkyTextureData: Created graphical object was not placed in
  the graphics scene" and the object never reaches the scene graph; parent
  it to a `QQuick3DObject` (here the probe `Texture`). The gate now fails on
  that message.
- Qt Quick 3D's unit defaults assume a scene about a hundred times larger
  than a metre scene: `PerspectiveCamera.clipNear` 10 and `clipFar` 10000
  (`qquick3dperspectivecamera_p.h`), `Light.shadowBias` 10, `pcfFactor` 2.0
  and `shadowMapFar` 5000 (`qquick3dabstractlight_p.h`). `shadowBias` and
  `pcfFactor` are documented as world-space approximations ("needs to be
  tweaked depending on the size of your scene") and with `csmNumSplits` 0 a
  directional shadow map "covers the bounding box of all shadow casting and
  receiving objects". In the metre-scale replay scene the defaults clipped
  everything within 10 m of the camera (the SkiErg and BikeErg cameras sit
  7–7.5 m from the rigs, so their equipment and athlete vanished) and erased
  every shadow (a 10 m depth offset, a 2 m blur and one map stretched over
  the 6 km ground plane). `ReplayScene.qml` sets `clipNear: 0.1`,
  `shadowBias: 0.05` with a 32-bit map and `PCF16` over `pcfFactor: 0.05`
  (0.02 and 0.03 with four samples until #96), `shadowMapFar: 60`,
  `csmNumSplits: 2` and `castsShadows: false` on the ground.
- `LookAtNode` (`QtQuick3D.Helpers`) points its forward (-Z) axis at
  `target`: `updateLookAt` (`lookatnode.cpp`) is the camera `lookAt` maths —
  yaw and pitch from `sourcePosition - targetPosition` — so a child
  `DirectionalLight` shines at the target. The captures agree: the rower's
  sun offset at -X/+Z casts shadows towards +X/-Z.
- The gate's member probe (`checkGateMembers` in `qml/RowPlay/Main.qml`,
  note 15) only probes singletons named in its registry object; a new
  Rust singleton (`Replay`) must be added there and to `SINGLETONS` in
  `crates/rowplay-app/tests/qml_runtime_gate.rs`, or its members are never
  checked and a missing `qproperty!` again reads as `undefined` in silence.
- CI (GitHub Actions, `ubuntu-24.04`) runs the app build with no display:
  `balsam` is a `QGuiApplication`, so it died initialising the default xcb
  platform plugin ("could not connect to display") before converting
  anything, failing `build.rs` with exit 101 while the same build passed on
  a developer Wayland desktop. Conversion needs no window, so `build.rs`
  passes `QT_QPA_PLATFORM=offscreen` to the balsam invocation; verified
  headless (`env -u DISPLAY -u WAYLAND_DISPLAY`) against both packs. The
  workflow's Toolchain report step prints `balsam --version` so a missing
  binary is visible at a glance.
- **A QML `Timer` runs on the animation clock, not on wall time.** Under
  Qt 6.11.2's threaded render loop the animation driver advances one
  display interval (16.7 ms) per presented frame. When frames outrun the
  display rate (Xvfb has no vsync) a `Timer`'s 300 ms interval fires every
  18 frames: 288 ms at 62 fps, 237 ms at 76 fps, measured in both a
  standalone repro and the gate walk (270 frames per 15-tick settle in
  every run). When frames are slower than the display rate, the driver
  falls back to wall time: 315 ms per tick at ~10 fps in the same repro.
  So the gate's tick-counted waits are shorter than their nominal wall
  time on a fast headless renderer, and never longer. Repro: a `Window`
  with a `FrameAnimation` that rotates a `Rectangle` each trigger (with and
  without a 100 ms busy loop) next to a 300 ms repeating `Timer` that logs
  `Date.now()` deltas and the `frameSwapped` count between ticks; run it
  with `qml` under `xvfb-run`.
- **The quality governor made the gate's captures machine-dependent.** It
  samples every rendered frame, and under llvmpipe it steps the scene down
  mid-walk, so two identical walks captured `replay-row` at Medium and at
  Low (4.3 % of pixels, channel delta up to 198). The gate pins the
  requested tier (`Replay.setGovernorAuto(false)` at step 52); the
  governor's ladder stays covered by its unit tests in
  `rowplay_core::replay::motion`.
- **Dynamic Quick 3D content does not reliably reach the rendered scene;
  static declarations are the pattern** (Phases 5a–6b, three independent
  findings). This is the consolidated rule for the codebase; the entries
  below keep the individual evidence. In this repository's setup
  (qtbridge-generated QML engine, Qt 6.11.2), Quick 3D content that must
  rasterise is declared statically in the scene, and what is built at
  runtime from JavaScript is limited to data, inspection, and objects whose
  rendering has been proven per case:
  - *Phase 5a*: a dynamically created `PrincipledMaterial` that nothing owns
    is garbage-collected and its `Model` drops out of the render (ownership
    is one failure mode — parent or retain fixes that case, and parented
    dynamic materials do render).
  - *Phase 5b*: assigning `model.instancing = myInstanceList` from
    JavaScript on a balsam-generated Model had no effect (see the 5b entry
    below); the dual-component pattern replaced it.
  - *Phase 6b*: a fully dynamic component subtree
    (`Qt.createComponent` + `createObject(sceneNode)`) under a `Node` inside
    a `View3D` built a complete, walkable object graph — children
    enumerable, `objectName`s intact, no warnings, no "was not placed in the
    graphics scene" — yet nothing in it ever rasterised. Proven by swapping
    the identical component to a static declaration, which rendered
    immediately. The venue runtime therefore instantiates all twelve
    variants statically and toggles `visible` (which also makes tier swaps
    instant).
  Rule of thumb going forward: any new dynamic Quick 3D creation must be
  render-tested on the first attempt, and the default plan is a static
  declaration with visibility/state driven from data. If upstream documents
  a supported injection path for runtime-created scene content, revisit.
- A dynamically created Quick 3D *material* that nothing owns is garbage
  collected, and the `Model` it was assigned to then drops out of the
  render entirely — no fallback to the default material, while the shadow
  pass still draws it (the row boat left only water and its shadow). This
  is ownership, not dynamic creation: a `PrincipledMaterial` from
  `Component.createObject(null)` (or `Qt.createQmlObject` with no QML
  parent) is JavaScript-owned, and a `Model.materials` list is not a
  JavaScript reference, so the next collection deletes it. Probe (Phase
  5a, one gate run, `gc()` forced right after assignment): the row hull
  with a parentless, unreferenced red material vanished (497 red pixels
  left, the shadow intact); the decks with a parentless green material
  retained in a `property var` rendered (2,939 pixels); the cockpit tub and
  gunwales with a blue material parented to a scene `Node` and not retained
  rendered (1,583 pixels). A second run restored the first
  implementation — 15 materials from `Qt.createQmlObject` parented to a
  singleton `QtObject` and kept in a `var` map — and rendered the full
  lane-painted boat. An earlier version of this note blamed dynamic
  creation as such; that does not reproduce — ownership is a separate,
  fixable failure mode (see the consolidated dynamic-content rule above for
  the cases dynamic creation cannot fix).
  `qml/RowPlay/Replay/ReplayScene.qml` keeps the 15 role materials as
  static children of the scene (like balsam's inline placeholder) and
  cross-checks each one's metalness/roughness against the Rust spec table
  (`Replay.materialSpecs`) at startup — a mismatch calls
  `Replay.reportError` and shows the error overlay — because static
  declarations need nothing kept alive, not because dynamic ones cannot
  work.
- `grabToImage` composites the last *rendered* frame, and an idle Quick 3D
  scene renders exactly one frame per change — so a gate that switches
  sport and grabs on the next timer tick races the renderer: under load or
  llvmpipe the captures showed the *previous* sport's palette, and mesh
  buffer uploads (which progress only on rendered frames) were caught
  half-done as a crumpled hull. Fix in `Main.qml`'s gate: count frames via
  `onAfterAnimating`, keep a `FrameAnimation` running while a replay hold
  is active (an idle scene would otherwise never render the second frame),
  and release the grab only after both N rendered frames and a minimum
  wall time; the release must `return` without advancing the gate step, or
  the next sport switch lands before the asynchronous grab callback.
  **Under Xvfb + llvmpipe, a running `FrameAnimation` does not schedule
  frames on its own**: it fires on frames something else caused. The hold
  advanced only because the replay scene re-dirtied itself every few
  frames: the governor's diagnostics refresh re-ran the scene's rule walk
  through `replayChanged`. With that refresh gone, or with the governor
  pinned, a paused scene renders once and every settle runs out its tick
  bound. The hold now calls the window's `update()` on every trigger and on
  every gate tick while it lasts (2026-09-24). **macOS differs:** on cocoa
  with Metal, a running `FrameAnimation` keeps the window rendering at the
  display rate. The replay's tick animation ran while paused, so a paused
  replay rendered 120 frames/s on a 120 Hz display (Apple M5, measured with
  `QSG_RENDER_TIMING=1`; #93). The explicit `update()` calls are harmless
  there. Since #93 the tick animation runs only while playing, or for a
  few frames after a change made while paused, so both platforms render a
  still replay on demand. **A window `update()` does not re-render a
  `View3D` that is not dirty:** in the default `Offscreen` render mode the
  3D scene renders only when the item's `updatePaintNode` calls
  `scheduleRender()` on its framebuffer node (`qquick3dviewport.cpp` and
  `qquick3dscenerenderer.cpp`, Qt 6.11.2); otherwise the node keeps its
  last texture. So the replay's
  settle frames call the `View3D`'s own `update()`. The gate's hold counts
  window frames, which the window's `update()` is enough for.
- `grabToImage`'s `saveToFile` returns `false` with no Qt warning when the
  target directory does not exist. The gate logged `FAILED` and walked on,
  so every 2D capture in CI (dashboard, settings, detail) had silently never
  been written since Phase 4; the upload step looked healthy because the
  smoke test creates its own artifact directory and `if-no-files-found:
  error` only fires when nothing at all matches. The walk test now creates
  `ROWPLAY_SMOKE_SCREENSHOT_DIR` before launching the app and asserts on the
  files it expects. Rule for later phases: a capture that no test reads back
  is unverified, whatever the upload step says.
- A Windows checkout with `core.autocrlf` breaks byte-exact asset hash
  tests: the old athlete's contract JSON (835 lines) gained exactly 835 CR bytes and
  failed `asset_hashes.rs` on the Windows CI leg only (macOS/Linux check
  out LF). The repo has no `.gitattributes` by default, so one now pins
  `*.json text eol=lf` plus the binary extensions; `git add --renormalize`
  must stay a no-op. Hash tests pin bytes, so they cannot be lenient about
  line endings — the checkout must be.
- **Dynamically assigned properties on balsam Models** (Phase 5b). Setting a
  balsam-generated Model's `instancing` property from JavaScript
  (`model.instancing = myInstanceList`) appeared to have no effect: the
  instanced copies never rendered. The root cause was not conclusively
  isolated — it is one instance of the consolidated dynamic-content rule
  above. The workaround: a second `Rigs` balsam component for the
  mirror-side copies (see "dual-component pattern" below). An instancing
  object assigned from JavaScript to the statically declared venue
  components renders ("Venue instancing" below), so the property
  assignment itself is not the failing ingredient. What failed in Phase 5b
  was never isolated.
- **Dual-component pattern for multi-instance templates** (Phase 5b). The V3
  pack has three templates with `instances > 1` (oar-rig, ski-assembly,
  wheel-assembly) and four equipment leaves (blade, three pole parts) that
  need multiple positioned copies. Rather than instancing, the scene uses
  two `Rigs` balsam components side by side: the primary is walked with the
  assets README's primary anchor table (`Replay.anchors`), the mirror with
  the clone-index-1 table (`Replay.mirrorAnchors`). `walkRigs(node,
  anchorMap, isMirror)` shows only multi-instance templates
  (`anchor.instances > 1`) in the mirror copy and hides everything else. For
  equipment leaves (blades, pole parts), both copies are shown and
  positioned per frame from the Rust-computed transforms in the frame bundle.
  The per-frame update caches node references by side ("right"/"left") and
  reads the flat frame data without any composition.
- **Frame layout contract** (Phase 5b). The per-tick frame bundle is 241
  `f32` values, starting at offset 0 and packed in this order: sequence (1),
  HUD scalars (8: distance, pace, rate, elapsed, speed, ghost gap, finish
  ETA, progress), camera (7: position xyz, aim xyz, fov), course (8: x, z,
  yaw quat, bob, surge, roll quat), 19 semantic joints (133: 7 per joint —
  translation xyz, rotation xyzw), equipment (64: seat z, oar-left/right
  quats, blade-roll degrees, pole-left/right pos+quat, crank quat, wheel
  quat, blade-left/right pos+quat, pole-leaves-left/right 3×xyz), deformation
  (16, ADR 0025: eight corrective shape weights, two shoulder helper
  quats). QML reads
  the layout's named offsets from `Replay.frameLayout` (a JSON object) and
  indexes the flat `Replay.poseFrame` array by those offsets. Every transform
  is computed in Rust (`rowplay_viewmodel::replay::frame`,
  `equipment.rs`); QML assigns, never composes. The one exception, since
  issue #129: each RowErg blade's roll about its shaft, one quaternion
  product in `placeLeaf7` whose operands come from the frame and the layout.
- **Three gate assertions and what each catches** (Phase 5b). (1) Colour
  diversity (≥64 distinct colours, no single colour >90%): catches blank or
  single-colour renders — a completely failed scene or a sky-only frame.
  (2) Fixed equipment inventory per sport (RowErg 6, SkiErg 8, BikeErg 4,
  from the assets README): catches missing geometry. This assertion was added
  because colour diversity alone passed with half the equipment absent — a
  one-oared boat with no blades still showed high diversity from the sky
  gradient and the ground plane. (3) Shadow luminance margin (≥5%, measured
  8–12% on llvmpipe): catches shadow-map failures. The centre band (55–75%
  of height, 40–60% of width) is compared against the far right edge, both
  sampling unshaded ground; the sample regions are tied to the chase camera's
  deterministic framing at t=0 for the demo workouts. **Why it reads High
  with a shadowless twin:** Medium casts no shadows, and with the sidebar
  hidden the centre band samples the athlete and hull, comparing their
  albedo with the ground's (a 4.9 % dark-scheme failure on Metal). It
  compares the rower at High with its twin grab with the key light's
  shadow off: the
  shadow must darken at least 1 % of the capture by more than the noise
  delta, and take more than 5 % of the luminance where it falls, measured
  against the same pixels unshadowed (Apple M5: 9.24 % of the capture by
  10.99 % in light, 8.99 % by 19.08 % in dark; CI's llvmpipe: 9.85 % by
  10.51 %). Those figures counted the acne of a venue that shadowed itself
  (#96). With the web's shadow flags the rower's own shadow is what remains:
  Apple M5 1.62 % by 11.36 % in light, 1.49 % by 20.51 % in dark; CI's
  llvmpipe 1.67 % (16,074 px) by 11.38 %.
- **`renderStats.frameTime` vs wall-clock frame deltas** (Phase 5c). With
  `QSG_NO_VSYNC=1`, `renderStats.frameTime` reports the Qt Quick 3D render
  pass cost (sync + prepare + render), while `FrameAnimation.frameTime`
  measures the threaded render loop's output pacing (~6 ms regardless of
  tier). Without `QSG_NO_VSYNC`, both include the vsync wait and report the
  display refresh interval. For frame-time measurement, `renderStats` with
  vsync off is the correct source; for stutter detection,
  `FrameAnimation.frameTime` is the correct source because it measures what
  the user sees. The `drawCallCount` and `drawVertexCount` on
  `View3D.renderStats` read zero on Qt 6.11.2; the render pass cost is
  trustworthy despite this (cross-checked against wall-clock stutter counts:
  both agree at ~42–54 spikes per 720-frame run). An earlier figure of 20%
  spike rate was from excluding >100 ms samples from `renderStats` only; the
  wall-clock cross-check corrected this to ~6%.
- **Ghost geometry doubles the balsam scene** (Phase 5c). Two `Rigs` × 2
  (primary + mirror) plus two `Athlete` components = 4× the player's balsam
  geometry in the scene graph. On the Intel UHD 630, this produces ~6% of
  frames with >50 ms stalls from structural overhead (GC, buffer uploads)
  that no tier change reduces. The `PerfGovernor` was extended with outlier
  clamping (3× budget) and a payoff check (roll back if a step-down doesn't
  improve the EMA by ≥10%) so it settles rather than walking the sticky
  ladder to Low. The user stays at their chosen tier with occasional stalls.
  Reducing ghost draw calls — instanced geometry or shared scene-graph nodes
  — is the path to fixing the stalls in a later phase. *Re-attributed
  2026-09-24:* the stall rate matches the diagnostics refresh (720 frames /
  15 = 48), which re-ran the whole scene walk through the shared
  `replayChanged` signal (note #18). Re-measure on the UHD 630 before
  attributing whatever remains to the ghost geometry.
- **Desktop-supplement locale keys** (Phase 5c). The web has no UI toggle
  for reduce-motion, so there's no locale key for it. The desktop
  supplement carries the desktop-only ids in all six catalogues, maintained
  directly like every other id (ADR 0020; "Desktop supplement" in
  `docs/source-map.md`).
- **`balsam` silently drops `EXT_mesh_gpu_instancing`** (Phase 6a). Feeding
  Qt 6.11.2's `balsam` a GLB whose nodes carry three.js's
  `EXT_mesh_gpu_instancing` extension (marked `extensionsRequired`) produces
  a component with a single plain `Model` per node and no warning — every
  instance collapses onto the origin. The extension is not in the list of
  extensions balsam warns about, so this fails silently in a scene where the
  only visible symptom is missing scenery. Minimal repro: export any three.js
  `InstancedMesh` (three r184 `GLTFExporter`) and run
  `balsam --removeComponentAnimations -o out in.glb`; the generated QML has
  no `Instances`/`InstanceList` and the mesh appears once. Qt's own importer
  (`QQuick3DInstancing`) does support the extension in QML form, so the gap is
  the balsam conversion, not the runtime.
- **Blender's glTF importer does not preserve object names for mesh nodes it
  synthesises, and expands instances** (Phase 6a). For a glTF scene the
  exporter wrote from three.js, Blender's importer created extra unnamed mesh
  objects under the named empties where the source had instanced nodes, and
  its exporter then wrote those children as `Mesh_6`, `Mesh_6.001`, …,
  destroying the `objectName`-keyed runtime contract. Once the baker stopped
  emitting `EXT_mesh_gpu_instancing` and named every node, Blender's round-trip
  preserved all names 1:1 — but its importer also copies a shared material
  into `name.001` copies when the meshes using it disagree about vertex
  colours (Blender models vertex colour as a shader node, glTF as a per-vertex
  attribute), and its default `export_vertex_color="MATERIAL"` then drops the
  colour attribute for meshes whose shader no longer references it. The venue
  clean-up script consolidates the copies back onto the base name and exports
  with `export_vertex_color="ACTIVE"`.
- **Dynamically created Quick 3D components never reach the rendered frame**
  (Phase 6b) — the third and most absolute instance of the consolidated
  dynamic-content rule above: a full component subtree under a scene `Node`,
  complete and walkable, never rasterises and never warns. The venue runtime
  instantiates all twelve variants statically and toggles `visible`. If
  upstream knows a supported way to inject runtime-created components into a
  live scene graph, the dynamic loader is the preferred shape and this note
  can be retired.
- **Qt 6.11 `PrincipledMaterial` slot/property drift vs three.js and older Qt**
  (Phase 6b), found wiring the venue contracts onto Qt materials:
  three's `map` slot is `baseColorMap` in Qt; Qt 6.11 renamed
  `PrincipledMaterial.normalScale` (vector2d) to `normalStrength` (float);
  `Texture` needs explicit `tilingModeHorizontal/Vertical: Texture.Repeat` —
  UV transform (`texture.repeat`) does not exist, so the bake multiplies the
  repeat into the geometry UVs; and `Material.DisableCulling`/
  `Material.NoCulling` is shadowed by QtQuick.Controls' attached `Material`
  in files importing both — qualify through the concrete type
  (`PrincipledMaterial.NoCulling`).
- **Debug-binary measurements vs a release spot check** (Phase 6b
  follow-up). All frame-time measurements in this project are taken on a
  debug binary because the gate and bench hooks (`ROWPLAY_SMOKE_GATE`,
  `ROWPLAY_REPLAY_BENCH`) are compiled out of release via `test_env`; that
  keeps the 6b table comparable with 5c's. To size the artifact, one release
  run was made with the hooks temporarily re-enabled locally (not committed):
  same machine, scene, seed and bench settings. Result: **medians are
  build-independent** — 10.0–12.5 ms across all twelve sport×tier cells on
  both builds (debug 9.7–12.2 ms) — so `tick`'s CPU side is not a measurable
  share of the frame cost and the ~10–12 ms floor is real render cost, not a
  debug artifact. p95 moved by more than medians (row-high 28.3 debug →
  20.5 release, ski-ultra 26.9 → 20.9, but bike-ultra 23.5 → 31.3), i.e.
  within run-to-run variance for the GPU-bound tail; wall-clock stall counts
  were equal (46–56 per 720 frames on both). Conclusion: the debug-binary
  methodology overstates nothing that the 22 ms budget judges; spot-checking
  release again after future CPU-side changes is still worthwhile.
- **p95 at 600 frames resolves Low/Medium but not High/Ultra tails**
  (Phase 6b follow-up). Three additional identical debug bench runs (same
  binary, env, data dir) plus the PR run and the release spot check give
  five samples per cell. Low/Medium p95 is tight — 17.9–21.3 ms across all
  runs, identical-run spread ≤ 7 %, worst sample 21.3 — so "Medium holds its
  22 ms budget" is safe to state per-run. High/Ultra p95 straddles the 22 ms
  line and swings 23–38 % between identical runs (bike-high: 21.0, 21.0,
  22.8, 29.4 across four runs) because the tail has a second mode near the
  threshold and the 30th-worst of 600 samples flips across it. Protocol
  going forward: tail claims at High/Ultra are stated as ranges over ≥ 3
  runs ("typically at or above 22 ms"), never as a single-run p95; medians
  are stable everywhere (9.7–12.8 ms across all 58 samples) and need no such
  treatment.
- **`Font.TabularNumbers` does not exist; a font object drops it silently**
  (UI fixes, refs #54). Phase 4's `Theme.qml` fonts were JS objects such as
  `({ pixelSize: 13, weight: Font.DemiBold, features: Font.TabularNumbers })`.
  The enum is `undefined` in Qt 6.11, and the object-to-`font` conversion
  ignores an undefined member without a word (`features {}`), so no text
  ever got tabular figures. Assigned directly (`font.features:
  Font.TabularNumbers`) the same mistake is loud — "Unable to assign
  [undefined] to QVariantMap", which the runtime gate fails on.
  `font.features` is a map of OpenType tags since Qt 6.6: `features: {
  "tnum": 1 }` works both ways (verified under the `qml` runtime). DejaVu
  Sans, the Xvfb default, has tabular digits anyway, so the loss only shows
  with proportional-digit fonts such as SF Pro. Measured on macOS under the
  `qml` runtime (the system font, 16 px semibold): "1:11.1" is 37.36 px wide
  and "0:00.0" 48.94 px with the enum or with no feature, and both are
  48.69 px with `"tnum": 1`. The first fix covered `Theme.qml` and missed
  one inline font object, the dashboard's PB time (found in review), so the
  gate test now fails on the name anywhere in `qml/`
  (`qml_names_no_font_tabular_numbers_enum`).
- **Qt Graphs' Y axis has a fixed 40 px label column** (UI fixes, refs #50).
  In 6.11.2 the Y axis strip is `m_defaultAxisLabelsWidth` 40 + 5 +
  `m_defaultAxisTickersWidth` 15 px (`qgraphsview_p.h`, marked "Add
  properties for these"); each label delegate is sized to the 40 px and
  asked to right-align, whatever its text. A wider custom label (a Rust pace
  string such as "2:54.3/500m") overflows into the ticks and the plot.
  Neither the delegate's `implicitWidth` nor `labelFormat` changes the
  column; what works is right-anchoring the delegate's text and reserving
  the overflow through `GraphsView.marginLeft` (`ChartUtils.yLabelOverflow`),
  with a transparent axis `color` so no tick marks sit under long labels.
  The automatic `tickInterval` also aims at about ten ticks regardless of
  the plot height (refs #49).
- **Qt Graphs' X axis labels every tick and never thins them** (round 2).
  Labels centred on neighbouring ticks simply overlap when they are wider
  than the tick spacing, and a label centred on the last tick runs past the
  plot's right edge. What works on an index axis: a `tickInterval` of
  ceil((widest label + gap) / tick spacing), with the plot's width from
  `GraphsView.plotArea` (a `QRectF`, revision 6.9), a `tickAnchor` on the
  newest point, and a `marginRight` of half the widest label
  (`ChartUtils.labelStep`, `widestLabel`). The default margins are 20 px
  (`qgraphsview_p.h`). At KDE's 14 pt test font the bar chart's category
  labels also overflow the 15 px boxes Qt Graphs gives them (17 px of
  text), but the boxes do not clip, so they draw whole.
- **`QT_FONT_DPI` does nothing on cocoa** (round 2, Qt 6.11.2): the system
  font stays 13 px, so a larger system font cannot be emulated for the
  native platform. The offscreen platform takes it (`QT_ENABLE_HIGHDPI_SCALING=0
  QT_FONT_DPI=96` gives its 9 pt "Sans Serif" 12 px, `149` gives 18 px, KDE's
  14 pt at 96 dpi), and it renders Chinese and Japanese, which is how the
  text floor was checked on a Mac. `Qt.platform.os` stays `osx` there, so
  the macOS floor applies.
- **A `Repeater` cannot create chart series** (UI fixes, refs #52). The
  stroke charts' split-boundary `LineSeries` were a `Repeater` delegate
  inside the `GraphsView` since Phase 4: a series is not an `Item`, nothing
  was created, and nothing warned. An `Instantiator` creating the series
  plus `GraphsView.insertSeries(0, series)` / `removeSeries(series)` in
  `onObjectAdded` / `onObjectRemoved` works.
- **A `ScrollView` child sized with `width: parent.width` follows its own
  implicit width** (UI fixes, refs #57): its parent is the Flickable
  content item, whose width tracks the content. `contentWidth:
  availableWidth` on the view plus `width: scroll.availableWidth` on the
  child spans the view.
- **An item grab is not the screen where the item is translucent** (UI
  fixes, refs #61). `grabToImage` renders the item on a transparent
  background; the window background is not part of the item. Pixels that
  nothing the grab root paints covers are stored translucent: alpha in the
  PNG (a viewer composites them over its own page colour) and, in the
  alpha-less PPM the Rust visual assertions read, the bare colour. Repro
  under the `qml` runtime (offscreen): a 10 % black `Rectangle` inside a
  bare `Item` grabs as (0, 0, 0, 26) / PPM (0, 0, 0); inside a white
  `Rectangle` as (229, 229, 229) in both, matching an `xwd` capture of the
  window. The gate's `shellRoot` is therefore painted in the window colour.
- **Under the Basic style, `AbstractButton` in a property type names Basic's
  own composite type** (UI design system, ADR 0013). Basic ships an
  `AbstractButton.qml`, so in a file that imports `QtQuick.Controls`,
  `property AbstractButton target` is typed as that composite. A `Switch`
  (Basic's `Switch.qml` derives from `T.Switch`, not from it) is then
  rejected at load: "Unable to assign ToggleSwitch_QMLTYPE_54 to
  AbstractButton_QMLTYPE_17". Type such properties with the template:
  `import QtQuick.Templates as T` and `property T.AbstractButton target`
  (`FormRow.toggleTarget`).
- **Basic's `DialogButtonBox` stretches its buttons and paints
  `palette.window`** (`Basic/DialogButtonBox.qml`: `alignment` is undefined
  for more than one button, and the background is `control.palette.window`).
  In a dialog on a popup surface that differs from the window colour, as in
  dark mode, the box shows a band of the window colour under the buttons.
  `AppDialogButtonBox` sets `alignment: Qt.AlignRight`, no background and
  PushButton delegates, and keeps the default `buttonLayout` so the
  platform theme still orders the buttons.
- **`QT_FONT_DPI` scales the device pixel ratio, not the font, under
  high-DPI scaling** (the Qt 6 default). On `xcb`, `QT_FONT_DPI=144` drew
  the whole UI 1.5× larger while `Qt.application.font` stayed 12 px (9 pt at
  96 dpi), so it does not exercise a larger system font.
  `QT_ENABLE_HIGHDPI_SCALING=0 QT_FONT_DPI=144` does: the device pixel ratio
  stays 1, the 9 pt system font becomes 18 px, and `Theme.scale` reflows the
  layout (checked in a scratch gallery of every control at 120 and
  144 dpi).
- **`FontMetrics.advanceWidth()` registers no binding dependency** (UI
  design system, ADR 0013). A binding re-runs when a property it read
  changes, and a C++ method call reads nothing on the binding's behalf: a
  binding over `metrics.advanceWidth(text)` follows its text, never
  `metrics.font`. If it first runs before the `FontMetrics`' own font
  binding has landed, it keeps a width measured in the default font, and it
  never follows a live change of the system font, which `Theme` scales
  from. Found in 5/7: given `Layout.maximumWidth: implicitWidth`, the
  settings quality control measured its titles at the default 12 px
  instead of its own 11 px and drew 308 px wide instead of 292. Repro under
  the `qml` runtime (offscreen): that `SegmentedControl` in a `FormRow`
  measures its widest title at 53.78 px, and at 49.30 px without the
  `Layout` line; a `ChartUtils.yLabelOverflow` binding keeps its 25 px
  reserve after its metrics' font grows from 10 to 20 px, where 89 px is
  needed. Reading the font in the binding (`void metrics.font`) registers
  the dependency: 292 px in every case, and 89 px after the change.
- **`ComboBox.WidestText` measures only a `TextInput` content item** (UI
  design system, review of #70). `QQuickComboBoxPrivate::
  calculateWidestTextWidth()` (qtdeclarative `v6.11.2`) returns 0 unless
  `contentItem` is a `QQuickTextInput`, so with a `Label` content item the
  policy leaves `implicitContentWidth` at 0 and the implicit width is the
  background's. Probed under the `qml` runtime on macOS: the compact
  `SegmentedControl`'s `PopupButton` (a `Label`) reported 0 for the sport
  choices at every text size, so its width never depended on its text.
  The control now measures its widest choice with a `FontMetrics` in the
  button's font (`compactWidth`).
- **Qt Quick Layouts round each item's width up to a whole pixel** (UI
  design system, 4/7). `QQuickGridLayoutEngine` constructs its engine with
  `snapToPixelGrid` set (`qquickgridlayoutengine_p.h`, Qt 6.11.2), so a
  row of fractional preferred widths computed to fill a width exactly
  lays out wider than it, by up to a pixel per item. Repro under the `qml`
  runtime (offscreen): seven `Rectangle`s in a `RowLayout` (`spacing:
  11`) whose preferred widths sum with the gaps to 832.0 give the row an
  `implicitWidth` of 835, and the last one ends at 834.9. The splits
  table's spare-width shares were fractional, so its scroller clipped the
  last column wherever the table fits; whole-pixel shares end it flush. A
  `Flow` does not snap: it places an item at a fractional x.
- **Basic's `ScrollBar` draws a track under the OS contrast preference**
  (UI design system, second-reviewer pass). Its `background` is a
  `Rectangle` in `palette.mid` at the thumb's opacity, visible only while
  `Qt.styleHints.accessibility.contrastPreference === Qt.HighContrast`
  (`Controls/Basic/ScrollBar.qml`, Qt 6.11.2). A scroll bar that replaces
  only `contentItem` keeps it, and the app's `ROWPLAY_FORCE_CONTRAST=high`
  never shows it, because Basic reads the OS preference. `AppScrollBar`'s
  high-contrast thumb measured 1.00–1.06:1 on that track, so it sets
  `background: Item {}`.
- **A checkable `AbstractButton` reports the CheckBox role**
  (`QQuickAbstractButton::accessibleRole()`, qtdeclarative v6.11.2), with
  its checked state. An explicit `Accessible.role: Accessible.Button`
  overrides that and hides the toggle from a screen reader.
- **A window `Shortcut` takes Space from a focused button.** An
  `AbstractButton` does not accept Space on `ShortcutOverride`, so a window
  shortcut on the same key wins and the focused button is never pressed
  (probed with a scratch Qt Quick Test). A control that owns a key while
  focused accepts it in `Keys.onShortcutOverride`, as `SegmentedControl`
  does for the arrows and `ToolbarButton` now does for Space.
- **An `Animation on x` that stops leaves `x` where it was.** The
  property's binding stays but does not re-run until a dependency changes,
  so a centred segment stopped mid-sweep stays off-centre (x 113.3 against
  70.0 in a probe of `AppProgressBar`). Setting the binding again when the
  animation stops puts it back.
- **Open popups are not part of any item grab.** A `Popup`, `Menu`,
  `ToolTip` or `Dialog` renders in the window's overlay, a sibling of the
  content item. `grabToImage` on content never includes it, and the
  window's root item refuses a QML grab ("item has no QML engine", like
  `ApplicationWindow.contentItem` above). Captures of open popups come from
  the screen (`import -window root` on the Xvfb display).
- **The system accent and the contrast preference, per platform** (UI
  design system, ADR 0013). Read from the qtbase `v6.11.2` sources
  (`ef55f427`), and probed on Linux.
  - **Accent on macOS:** `palette.accent` is `NSColor.controlAccentColor`
    (`qcocoatheme.mm`, `qt_mac_createSystemPalette`).
  - **Accent on Windows:** the UISettings accent, or the DWM `AccentColor`
    registry value (`qwindowstheme.cpp`, `qt_accentColor`): AccentDark1 in
    light mode, AccentLight2 in dark mode.
  - **Accent on Linux: none from qtbase.** No platform theme in qtbase sets
    `QPalette::Accent`: not the generic theme, the desktop portal, GNOME /
    gtk3 or KDE. The portal theme reads `color-scheme` and `contrast` only;
    the portal's `accent-color` is unused (qtbase `v6.11.2`). What the
    palette holds then depends on the theme:
    - the generic theme and `offscreen` keep `qt_fusionPalette()`'s
      `#308cc6` (`qplatformtheme.cpp`);
    - **qtbase's KDE theme (`QKdeTheme`) reports `#000000`**, measured under
      Plasma 6.6.4 with the AppImage's Qt, and re-measured unchanged on
      Plasma 6.7.5 (ADR 0018). It starts from
      `QPalette()`, which before the application palette exists is Qt's
      black palette, where `qt_ensure_default_accent_color` marks the
      accent as set (black). It then writes Highlight from `kdeglobals`'
      `[Colors:Selection] BackgroundNormal` but never Accent, so Qt's
      documented "accent defaults to highlight" never applies. Plasma's
      accent therefore reaches this Qt through the highlight only. A Qt
      defect, to report upstream (qtbase, `qkdetheme.cpp:346`): set Accent
      from the selection colour, or start from a palette with no accent set.

    `Theme.resolveAccent` reads either default as "no accent set" and
    uses the highlight when it is not `#308cc6` too, else the brand blue.
    A Plasma session sets the accent only through a distribution's Qt
    (plasma-integration's theme); the AppImage's Qt never loads the
    host's plugin and gets `QKdeTheme` instead.
  - **Contrast:** `Qt.styleHints.accessibility.contrastPreference` (Qt 6.10)
    is `HighContrast`:
    - on macOS under "Increase contrast"
      (`accessibilityDisplayShouldIncreaseContrast`; the source does not
      show whether toggling it notifies a running app);
    - on Windows under a contrast theme (`SPI_GETHIGHCONTRAST`);
    - on Linux from the portal's `contrast` key or GNOME's
      `org.gnome.desktop.a11y.interface high-contrast`.

    The generic, KDE and `offscreen` themes always report `NoPreference`,
    and so does KDE's own plasma-integration theme, which implements
    `colorScheme()` but not `contrastPreference()` (master `276324f5`): a
    high-contrast Plasma colour scheme reaches the app as palette colours
    only, and the app keeps its own ramps there.
    Measured on Fedora 44 Plasma 6.6.4 and again on 6.7.5 (ADR 0018):
    `NoPreference`, and the portal's `contrast` key is 0.
  - **Probed here:** under `xcb` on Xvfb with no desktop, and under
    `offscreen`, the probe reads accent `#308cc6`, `NoPreference`, colour
    scheme `Unknown` and a 9 pt (12 px) "Sans Serif" system font. The macOS
    and Windows rows come from the sources only (tracked in #66).
    `ROWPLAY_FORCE_CONTRAST=high` exercises the high-contrast variant on any
    platform.
  - **Probed on macOS** (2026-09-25, Apple M5, macOS 27, Qt 6.11.2, cocoa,
    "Increase contrast" off): `contrastPreference` 0 (`NoPreference`).
    The palette's text roles carry alpha, so contrast must be measured on
    the composited colour (`Theme.over`):
    - light: window and button `#ffffff`, window and button text
      `#d8000000` (black at 85 %, `#272727` on white, 14.93:1), placeholder
      `#7f000000` (3.94:1 on white, under AA), highlight `#a5cdff` with text
      `#d8000000`, and the Disabled group's text `#3f000000`;
    - dark: window and button `#1e1e1e`, text `#d8ffffff` (12.27:1),
      placeholder `#8cffffff`, highlight `#314f78` with text `#d8ffffff`;
    - `highlight` is the selected-text background, not the accent (that is
      `palette.accent`, `#0a60ff`), and it sits close to the window colour:
      1.64:1 in light and 2.00:1 in dark;
    - setting `Qt.styleHints.colorScheme` switches the palette between the
      two at run time, so the app's scheme request reaches the palette.

    What the palette reports under "Increase contrast" is not measured: it
    is a system setting, for the owner to switch (#66).
- **`QKeySequence.StandardKey` per platform** (UI design system, shortcuts;
  qtbase `v6.11.2` `qplatformtheme.cpp` key-binding table). Priority rows
  come first, and the first entry is what `QKeySequence(StandardKey)` and a
  singular `Shortcut.sequence` use.

  | Key | Generic Unix (X11 scheme) | macOS (Ctrl = Command) | Windows |
  | --- | --- | --- | --- |
  | Preferences | none (KDE: Ctrl+Shift+,) | Cmd+, | none |
  | Quit | Ctrl+Q | Cmd+Q | none |
  | Close | Ctrl+W | Cmd+W, Cmd+F4 | Ctrl+F4, Ctrl+W |
  | Find | Ctrl+F | Cmd+F | Ctrl+F |
  | Refresh | F5 (GNOME: Ctrl+R first) | Cmd+R | F5 |
  | Back | Alt+Left | Cmd+[, Cmd+Left | Alt+Left, Backspace |

  The dedicated keys (Settings, Exit, Close, Find, Refresh, Back) are left
  out of the table. The `offscreen` platform sets no keyboard scheme and
  falls back to the Windows column: a probe read Close as Ctrl+F4 and Quit
  as none there, against Ctrl+W and Ctrl+Q under `xcb`.
- **Bind `StandardKey.Back` to its primary chord only.**
  `QQuickTextInput::event` accepts `ShortcutOverride` for Backspace and a
  list of editing sequences, but not for `MoveToStartOfLine`. On macOS that
  is Cmd+Left, the second `Back` chord, so a window shortcut with
  `sequences: [StandardKey.Back]` would take "move to line start" away from
  every text field. `sequence: StandardKey.Back` binds only the primary
  chord (Alt+Left; Cmd+[ on macOS). It logs "Only binding to one of
  multiple key bindings associated with 13" once at load, which is
  expected.
- **`Qt.labs.platform`'s `MenuBar` is native on macOS only.** Elsewhere,
  without `QApplication`, it prints "ERROR: No native Menu implementation
  available. Qt Labs Platform requires Qt Widgets on this setup." (probed
  under `xcb`). The shell therefore creates it through an `Instantiator`
  that is active only on macOS.
  - **Role items.** On macOS, items with a role (About, Preferences, Quit)
    move into the application menu. Their titles come from Qt's own
    `MAC_APPLICATION_MENU` strings ("About %1", "Preferences...", "Quit %1",
    `qcocoamenuitem.mm`) through `QCoreApplication::translate`, after a
    `QMenuBar`-context lookup no Qt catalogue fills; the item's `text` is
    ignored. Since #80 the app's catalogues translate them (note 12).
  - **Live language switch.** Qt's Cocoa plugin does not handle a language
    change. It titles an item when it syncs it (`QCocoaMenuItem::sync` via
    `mergeText`) and retitles the whole application menu in
    `QCocoaMenuBar::updateMenuBarImmediately` (`qtTranslateApplicationMenu`),
    which runs when the focus window changes or a menu is inserted. The
    Preferences item's `text` follows the language, so `Qt.labs.platform`
    re-syncs it and its title changes at once; About and Quit (whose `text`
    is the app name) and the items Qt adds (Services, Hide, Hide Others,
    Show All) keep the previous language until the window next gains
    focus. Opening the application menu does not retitle it: its `NSMenu`
    has no platform menu, so `menuWillOpen:` returns early
    (`qcocoansmenu.mm`).
  - **Empty menus.** A menu left with no visible items after the move is
    hidden (`qcocoamenubar.mm`).
  - **Read on macOS** (#80; macOS 26.7.2): the packaged
    app's menu at start-up in all six languages, beside TextEdit's, and
    across a live switch from English to German made with the settings'
    language picker. Right after the switch only Settings… had changed
    ("Einstellungen …"); About, Services, Hide, Hide Others, Show All and
    Quit were still English. After Finder took focus and the app took it
    back, all seven were German. That is the behaviour read from the
    source above. #66 lists what a
    person still checks.
  - **Driving Qt Quick through macOS accessibility** (met while reading
    the menus that way). Qt leaves offscreen items out of the tree
    (`QCocoaAccessible::shouldBeIgnored` ignores `offscreen`), so a control
    below a scroll view's edge cannot be found until it is scrolled into
    view. A non-editable `ComboBox` is an `AXMenuButton`, not a pop-up
    button, and its `Accessible.name` is its AXTitle, while AXDescription
    carries `Accessible.description` (`qcocoaaccessibility.mm`,
    `qcocoaaccessibilityelement.mm`). System Events' `click` opened no
    menu on GitHub's runner, where a posted CGEvent click did.
- **While anything animates, Qt Quick sends a synthetic hover every
  frame** (UI design system, the replay HUD). After each frame that changed
  an item, `QQuickDeliveryAgentPrivate::flushFrameSynchronousEvents`
  delivers a hover event at the last known pointer position, unless an item
  holds the mouse grab (`frameSynchronousHoverEnabled`, a private flag that
  defaults to on; qtdeclarative `v6.11.2`, `qquickdeliveryagent.cpp` and
  `qquickdeliveryagent_p_p.h`). It keeps hover states right under moving
  items, but a `HoverHandler` sees `pointChanged` on every animated frame
  while the pointer rests. The first build of the HUD's "hide after 3 s
  without pointer movement" therefore never hid while the replay played
  (driven under Xvfb). The HUD now wakes only when the position differs by
  at least a pixel from the last one it acted on.
- **`Timer.restart()` starts a timer whatever its `running` binding says**
  (UI design system, the replay HUD). `restart()` stops and starts the
  timer from C++; the `running` binding survives but is re-evaluated only
  when one of its inputs changes. The HUD called `restart()` from handlers
  on the same changes the binding depended on (play / pause, focus), so
  whether a paused or focused HUD hid three seconds later depended on the
  order the handler and the binding ran. Driven under Xvfb, it hid 4.5 s
  after a pause and 4.5 s after opening idle. The countdown is now
  imperative only: no `running` binding, `restart()` only while the HUD
  may hide, `stop()` otherwise, and the condition checked again on
  `triggered`.
