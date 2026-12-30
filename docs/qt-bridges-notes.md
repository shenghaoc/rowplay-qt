# Qt Bridges for Rust and Qt: findings

This document lists limits and defects of Qt Bridges for Rust (`qtbridge`)
and of Qt that the code works around. The findings apply to these versions:

| Component | Version |
|---|---|
| qtbridge | 0.4.1 (Technology Preview) |
| CXX-Qt and cxx-qt-lib | 0.10.0 |
| cxx and cxx-gen | 1.0.206 and 0.7.206 |
| Qt | 6.12.1 |

A finding that names Qt 6.11 comes from the source of that version, or from a
measurement on it. The code keeps the workaround.

Upstream for qtbridge: `https://codereview.qt-project.org/q/project:qt/qtbridge-rust`
and `https://qt-project.atlassian.net/browse/QTBRIDGES`.

## qtbridge

### QML module URI and singletons

- Problem: `#[qobject]` derives the module URI from the Cargo package name
  and the version from the Cargo version. Thus `rowplay-app` registers as
  `import rowplay_app`. `#[qobject]` refuses `NoQmlElement` together with
  `Singleton`.
- Workaround: each backend uses `#[qobject(NoQmlElement)]` and a manual
  `impl QmlElement` with `URI = "RowPlay"`, version 1.0 and
  `IS_SINGLETON = true`. Rust types and the `qmldir` module then share one
  URI.
- Code: `crates/rowplay-app/src/backend/*.rs`, `crates/rowplay-app/src/smoke.rs`.

### Resources

- Problem: `include_bytes_qml!` emits one token for each byte and registers
  the include path as the resource path. It is not applicable to a QML
  module or to large assets.
- Workaround: `build.rs` runs `rcc --binary` and the application calls
  `qtbridge::qresource::register_bytes` for each bundle. Four bundles are
  registered.
- Code: `crates/rowplay-app/build.rs`, `crates/rowplay-app/src/lib.rs`.

### Property and argument types

- Problem: qtbridge supports scalars, `String`, `Vec` of these, QObjects in
  `Rc<RefCell<T>>`, and `serde_json::Value` with the `serde_json` feature. It
  has no `QVector3D`, `QColor`, `QPointF`, map, tuple or plain struct.
- Workaround: the replay sends each frame as one flat `Vec<f64>`
  (`Replay.poseFrame`). QML reads the offsets from `Replay.frameLayout`.
  Structured constants are `serde_json::Value` properties.
- Code: `crates/rowplay-app/src/backend/replay.rs`,
  `crates/rowplay-geometry/src/frame.rs`,
  `qml/RowPlay/Replay/ReplayScene.qml`.

### A `serde_json::Value` property converts on each read

- Problem: each QML read of such a property converts the full value to a
  `QJsonValue`, a `QVariant` and a JavaScript object. qtbridge caches
  nothing, also for a `Constant` property. A lookup in a loop for
  approximately 70 map entries cost 115 ms for one scene walk.
- Workaround: read the property one time into a QML `property var`. Pass
  the value down as an argument.
- Code: `meshRoles` in `qml/RowPlay/Replay/ReplayScene.qml`.

### A shared `Notify` signal updates all its properties

- Problem: each `Member` property must have a `Notify` signal. If many
  properties share one signal, each emission evaluates all their bindings
  and handlers again.
- Workaround: a value that changes at frame rate has its own signal. The
  governor diagnostics use `diagnosticsChanged`, not `replayChanged`.
- Code: `crates/rowplay-app/src/backend/replay.rs`.

### A `Member` property is writable from QML

- Problem: `qproperty!("name", Member = field, Notify = changed)` also
  generates a WRITE accessor. QML can assign backend state that only Rust
  must set. `Constant`, and `Read = getter` without `Write`, are read-only.
- Workaround: none. The QML of the application does not write these
  properties.

### An unregistered property reads as `undefined`

- Problem: qtbridge writes no `.qmltypes` file. Thus `qmllint` and `qmlls`
  cannot see Rust types. A property that QML reads but that has no
  `qproperty!` gives `undefined`, with no error and no warning.
- Workaround: `just qmltypes` writes `qml/RowPlay/backend.qmltypes`, and the
  `typeinfo` line of `qml/RowPlay/qmldir` names it. The text comes from the
  `QMetaObject` that qtbridge builds for each registered singleton
  (`rowplay_quicktest::qmltypes`). qmllint then knows each member of each
  singleton (`just qmllint`). The `qmltypes` test of `rowplay-app` fails if
  the file is not current. The file gives each property as read-only,
  although a `Notify` property has a WRITE accessor (above):
  qmllint then refuses a write from QML. The gate test also finds each
  `Singleton.member` reference in `qml/` for the names in `SINGLETONS`
  (`Library`, `Detail`, `Settings`, `Sync` and `Replay`) and passes the
  list in `ROWPLAY_GATE_MEMBER_CHECK`. The shell does a dynamic lookup of
  each member and the test fails on `undefined`. `SINGLETONS` does not
  contain `Live`, thus the gate test does not examine the members of
  `Live`; qmllint does.
- Constraint: add each new Rust singleton to `SINGLETONS` in the test and
  to the registry object of `checkGateMembers`, and run
  `just qmltypes` after a change to a singleton. The `QMetaObject` has no
  names of slot parameters and no source file, thus the file has neither.
  The file gives a `serde_json::Value` as `QVariant`: its metatype is
  `QJsonValue`, for which qmllint knows no members.
- Code: `crates/rowplay-quicktest/src/qmltypes.h`,
  `crates/rowplay-app/tests/qmltypes.rs`,
  `crates/rowplay-app/tests/qml_runtime_gate.rs`, `checkGateMembers` in
  `qml/RowPlay/GateHarness.qml`.

### `qproperty!` refuses doc comments

- Problem: a `///` comment directly above `qproperty!(...)` fails with
  "Attributes for qproperty! macro are not supported". Slots and signals
  accept `///`.
- Workaround: use `//` comments above property macros.

### Signal and slot names

- Problem: a `#[qsignal] fn frame_changed` has the QML handler
  `onFrame_changed`.
- Workaround: give `qml_name = "frameChanged"` on each signal.
  `ConvertToCamelCase` on the `qobject` converts the slots.

### A slot must have a receiver and owned strings

- Problem: a `#[qslot]` must be a method, and qtbridge accepts `String` but
  not `&str` as an argument. Clippy pedantic then reports `unused_self` and
  `needless_pass_by_value` on a pure slot.
- Workaround: the slot allows the two lints.
- Code: `crates/rowplay-app/src/backend/replay.rs`, `library.rs`,
  `settings.rs`.

### Model notifications before attachment

- Fact: since qtbridge 0.3.0, a `#[qsignal]` call on an object without a
  QObject does nothing. The methods of `QListModelBase`, for example
  `reset`, then only call their `*_unnotified` method. Thus a backend needs
  no guard, and the unit tests call its slots on objects without a QObject.
- Constraint: `reset` calls `reset_unnotified`, which panics by default.
  Each model that calls `reset` must implement it.
- Constraint: `index`, `sibling`, `set_data` and `remove_rows` of the model
  adapter still call `expect("No proxy")`. Only Qt calls them, thus the
  object then has a QObject.
- Other facts: the model roles are the field names of the
  `#[derive(QModelItem)]` struct as written (snake_case in QML).
- Code: `crates/rowplay-app/src/backend/library.rs`,
  `crates/rowplay-app/src/backend/replay.rs`.

### Model proxy re-entry in qtbridge 0.3.0

qtbridge 0.3.0 aborted in optimised builds when a model reset re-entered the
model proxy. qtbridge 0.4.1 has the correction. Debug builds did not show the
defect, thus CI also runs the quick gate walk on a release build.

### Worker threads

- Problem: a worker thread cannot touch a QObject. `QThreadHandle<T>`, from
  `QmlObject::get_thread_handle` on the Qt thread, posts a closure to the Qt
  event loop. `invoke_mut` borrows the object mutably and qtbridge aborts if
  the object is already borrowed. qtbridge drops the closure silently if the
  object does not exist.
- Pattern: the worker posts each event as one closure,
  `handle.invoke_mut(move |backend| backend.apply_event(&run, event))`. All
  closures go to the application object as queued calls, thus they run in the
  order of the posts. A timer as a fallback is not necessary: a post fails
  only without an application or without the object, and then no timer runs.
- Stale events: a closure that is in the queue cannot be removed. Thus it
  holds an `Arc` that identifies its run, and the backend ignores it if that
  run is not the current run.
- Panics: a worker that panics posts nothing, and qtbridge does not report
  it. `catch_panic` in `crates/rowplay-app/src/backend/mod.rs` catches the
  panic, thus the worker always posts its last event.
- Constraint: do not run a nested event loop (`processEvents`, `exec`,
  `QEventLoop`) in a slot, or in a QML handler of a signal that the closure
  emits.
- Constraint: an object without a QObject gives a handle that discards each
  closure. Thus the unit tests call the function that applies an event
  directly.
- Code: `crates/rowplay-app/src/backend/sync.rs`, `live.rs`, `settings.rs`.

### A QML load failure does not stop the process

- Problem: `load_qml_from_file` returns no result and `run()` only starts
  the event loop. If the root file does not load, Qt logs the error and the
  process continues with no window and no exit code.
- Workaround: none in the application. Run a gate walk by hand with a
  time limit and read the log first. If the log has no "gate screenshot
  saved" line, the walk did not run.

### `QApp` has no application identity

- Problem: `QApp` has `application_name` only. It has no organisation name,
  domain, version or `desktopFileName`. On Linux, Qt gives the desktop file
  name to the window system. Without it, a task manager cannot match the
  window to the `.desktop` entry (ADR 0018).
- Workaround: `rowplay-app` depends directly on cxx-qt-lib at the version
  that qtbridge locks. It calls
  `cxx_qt_lib::QGuiApplication::set_desktop_file_name` before the QML load.
- Code: `crates/rowplay-app/src/lib.rs`, `Cargo.toml`.

### No `QTranslator`

- Problem: qtbridge and cxx-qt-lib have no `QTranslator` binding, and
  `QApp::qml_engine` is hidden. Rust cannot install a translator.
- Workaround: `QQmlApplicationEngine` loads `i18n/qml_<lang>.qm` from the
  directory of the main QML file and loads it again when `Qt.uiLanguage`
  changes. QML assigns `Qt.uiLanguage` imperatively, because a `Binding`
  cannot target it. A new engine loads the catalogue of the default
  `QLocale`, thus `run` sets that default first (`Locale::set_default`).
- Qt's own strings: `build.rs` compiles each `qml_<lang>.qm` with a
  dependency on `qtbase_<lang>.qm` and embeds the two files together. Qt
  loads a dependency from the directory of the catalogue. Qt searches the
  messages of the catalogue before those of the dependency. If a dependency
  does not load, the full catalogue fails, thus `build.rs` refuses a build
  without each `qtbase_<lang>.qm`.
- Other facts:
  - An ID-based `.ts` file must have an empty `<source>`. With a nonempty
    source, `qsTrId` silently finds nothing. `lupdate` writes the correct
    form (`i18n/README.md`).
  - `qtbase_en.qm` has no messages.
  - The engine also installs `qt_<system locale>.qm` from the Qt
    installation. The application catalogue has priority. The English
    catalogue sets the seven application-menu titles of macOS.
  - `QQmlEngine::retranslate` updates only bindings that call `qsTr`,
    `qsTranslate` or `qsTrId`. A binding on `Shortcut.nativeText` keeps the
    old language. `Tr.keys(shortcut)` reads `nativeText` in a translation
    lookup, thus it follows the language.
  - Qt translates `nativeText` but not `portableText`. The gate sends
    chords from `portableText`.
  - On Windows, Qt writes `console.log` in the ANSI code page. The gate
    probes percent-encode their text.
- Code: `crates/rowplay-app/build.rs`, `qml/RowPlay/Tr.qml`,
  `crates/rowplay-app/src/macos_app_menu.rs`.

### No Qt message handler

- Problem: qtbridge and cxx-qt-lib do not bind `qInstallMessageHandler`. A
  binding must have a C++ trampoline. Without it, Qt and QML messages go to
  stderr only, or to `OutputDebugString` on Windows without a console.
- Workaround: `rowplay_qtcore::QtMessages` installs a handler. It gives each
  message to the log and then to the default handler of Qt.
- Code: `crates/rowplay-qtcore/src/messages.h`.

### No safe way to set logging rules or the message pattern

- Problem: `QApp` has no setter for the logging filter rules or the message
  pattern. cxx-qt-lib binds `q_set_message_pattern` as an `unsafe fn`, and
  Rust 2024 makes `std::env::set_var` unsafe. The workspace forbids unsafe
  code.
- Workaround: the replay trace (`ROWPLAY_REPLAY_TRACE`) writes its own
  lines from Rust. To get Qt's frame times, export `QSG_INFO=1`,
  `QSG_RENDER_TIMING=1` and `QT_MESSAGE_PATTERN` before the start.
- Code: `crates/rowplay-app/src/backend/trace.rs`.

### No Qt Quick 3D base class

`Base = ...` accepts only `QListModel`, `QTableModel` and `QParserStatus`.
Rust cannot supply a `QQuick3DInstancing` subclass.

### macOS: no `LC_RPATH`

- Problem: `qtbridge-runtime` links the Qt frameworks through `@rpath` but
  emits no `LC_RPATH`. A binary then fails at launch with "Library not
  loaded". `DYLD_FRAMEWORK_PATH` and `DYLD_FALLBACK_FRAMEWORK_PATH` hide the
  defect.
- Workaround: `emit_apple_rpaths` in `build.rs` emits the Qt library
  directory and `@executable_path/../Frameworks` for binaries and tests.
  `macdeployqt` removes the absolute entry from the bundle.
- Constraint: the rpath applies to the targets of `rowplay-app` only.
- Code: `crates/rowplay-app/build.rs`.

### `QtQuickTest` is always linked

`qtbridge-runtime` links `QuickTest` into each application. Thus packages
must include `libQt6QuickTest`.

### CXX and cxx-gen patch numbers must agree

- Problem: CXX and each generator write their patch number into each bridge
  symbol (`cxxbridge1$198$...`). Cargo resolves `cxx-gen` apart from `cxx`.
  If the numbers differ, the link fails with missing symbols.
- Workaround: `rowplay-app` pins `cxx = "=1.0.N"` and `cxx-gen = "=0.7.N"`.
  Change the two pins together.
- Code: `crates/rowplay-app/Cargo.toml`.

### Supported platforms

qtbridge lists Linux x86_64, Windows x64 and macOS arm64. It does not list
Linux aarch64 or macOS x86_64.

### No Qt Quick Test entry point

qtbridge 0.4.1 and cxx-qt-lib 0.10.0 do not bind `quick_test_main`, the C++
function that starts Qt Quick Test. Its `char **argv` argument cannot cross
CXX. qtbridge-rust has a `quicktest` crate with a host for it, but crates.io
does not have the crate. A Git dependency on it brings a second
`qtbridge-type-lib`, which Cargo refuses (`links = "qtbridge-type-lib"`)
unless a `[patch]` replaces it with the crates.io copy.

The `Class` option of `#[run_quick_test]` gives QML one object as a context
property. It does not register a QML type.

- Reproduce: add `quicktest = { git = "https://github.com/qt/qtbridge-rust",
  rev = "cdd681c4efd0ccb9e670c407bf5b9a0e4962ecb3" }` to a crate that uses
  qtbridge 0.4.1 from crates.io. `cargo metadata` fails with the `links`
  conflict.
- Workaround: one test-only C++ function in `crates/rowplay-quicktest`
  (ADR 0001). A test calls `QmlElement::register()` for each type before Qt
  Quick Test starts.
- Request: `quicktest` on crates.io, or
  `quick_test_main(args: &[String], name: &str) -> i32` in qtbridge.

## Qt Quick 3D

### The `offscreen` platform draws no 3D

- Problem: the `offscreen` platform uses the software scene graph, where Qt
  Quick 3D does not render. It also presents no frames, thus `grabToImage`
  callbacks do not fire and `FileInstancing` reads no table. A capture shows
  a viewport in the flat window colour.
- Workaround: for 3D captures use a real window, or Xvfb with
  `QT_QPA_PLATFORM=xcb`, `QSG_RHI_BACKEND=opengl` and
  `LIBGL_ALWAYS_SOFTWARE=1`. The gate does its viewport and shadow checks
  only with `QSG_RHI_BACKEND` set.
- Code: `assert_viewport_rendered` in `crates/rowplay-app/tests/common/mod.rs`.

### Content created at runtime does not always render

- Problem: a component subtree from `Qt.createComponent` and
  `createObject(sceneNode)` gave a complete object graph with no warning,
  but Qt drew nothing. A material that nothing owns is deleted by the
  garbage collector, and its `Model` then disappears. A Quick 3D object with
  a 2D parent logs "was not placed in the graphics scene".
- Workaround: declare each object that must render statically, and change
  `visible` from data. Give an object from `createObject` a Quick 3D parent.
  Do a render test of each new runtime-created object.
- Known to render: an instancing object and a `Texture` that JavaScript
  assigns to a statically declared `Model`.
- Code: `qml/RowPlay/Replay/ReplayScene.qml`. The gate fails on the log
  message.

### `RuntimeLoader` hides its nodes

- Problem: the nodes that `RuntimeLoader` imports have no `objectName`, and
  QML cannot get to them through `children`.
- Workaround: `build.rs` converts the packs with `balsam` (ADR 0008).
- Code: `build_replay_balsam` in `crates/rowplay-app/build.rs`.

### `balsam` output

- `balsam` is a `QGuiApplication`. `build.rs` runs it with
  `QT_QPA_PLATFORM=offscreen`, because a build host can have no display.
- `balsam` drops the glTF `extras` and sets each `objectName` to the glTF
  name. All models of a pack share one placeholder material.
- Without `--removeComponentAnimations`, the component has timelines that
  run automatically. `build.rs` passes the flag.
- A mesh becomes `meshes/<name>_mesh.mesh`. The name is in lower case with
  an underscore for each other character. `build.rs` makes sure that each
  necessary file exists.
- The primitives of a mesh become subsets, and `Model.materials` maps to
  them in sequence.
- `balsam` selects the ids in the component, and the ids change between Qt
  versions. `bind_athlete_materials` finds each material by `objectName`.
- `balsam` drops `EXT_mesh_gpu_instancing` with no warning. Each instance
  then draws one time at the origin.
- `balsam` keeps glTF `COLOR_0` as `attr_color` and reads sparse morph
  accessors. The `.mesh` file stores each morph target dense.
- The generated files must have a hand-written `qmldir` and rcc aliases.

### Morph targets

ADR 0025 gives the `MorphTarget` entries that `balsam` writes, the eight
entries that Qt Quick 3D reads, and the limit of eight shapes.

- The declaration sequence of the `MorphTarget` objects is different between
  platforms. Take the sequence from `morphTargets`.
- `View3D.mapFrom3DScene` works only if the view names its `camera`.
- A morph target operates on an instanced model: Qt applies the target to
  the vertex position before the instance transform
  (`qssgvertexpipelineimpl.cpp`). The weight is a property of the model,
  thus all instances of a model have the same pose. The reeds are four
  instanced models with one weight each (`write_reed_groups`).
- Code: `crates/rowplay-app/build.rs`, `assert_corrective_shapes_draw` in
  `crates/rowplay-app/tests/common/mod.rs`.

### Levels of detail on the athlete

`build.rs` passes `--generateMeshLevelsOfDetail` to `balsam` for the
athlete GLB only. `balsam` writes the levels into the one `.mesh` file, and
Qt selects one level for each view from the size of the model on the
screen. The levels skin and morph on Qt 6.12.1. The scene draws the athlete
three times: the athlete, the ghost and the reflection in the water.

- `levelOfDetailBias` works in the opposite direction to a quality value.
  1 uses the values of `balsam`. A smaller value keeps more detail. 0 draws
  the full mesh. `Model` and `Camera` each have a bias.
- The scene sets 0.25 on the `Model` of each athlete (`athleteLodBias` in
  `ReplayScene.qml`). Thus the scene camera and the mirror camera of the
  water use the same bias. A camera bias must be set on each camera, and it
  also applies to other models with levels.
- 0.25 keeps the eyes, the brows, the nose and the mouth of the rower at the
  chase camera in a 1200 × 800 window. 0.35 and 0.5 make the nose and the
  mouth blotchy. 0.25 costs 0.0 to 0.6 ms of GPU time more than 0.5.
- The close-up lens sets its camera bias to 0, thus it draws the full mesh.
  A rower close-up still uses the levels in the reflection.
- Triangles drawn at 1200 × 800, of the full 48,632: the skier 24,292 at the
  chase camera, the rower 12,964, the rival 8,738 and the reflection of the
  rower 2,341. A larger window or a denser screen draws finer levels.
- meshoptimizer in `balsam` makes the levels. No person reviews their
  shapes. They follow the reviewed mesh at build time.
- The gate logs the triangles that each view draws, as set up and with one
  athlete at full detail (`gate lod …`), on the chase frames and the
  close-ups of the SkiErg and the rower. It forces the shoulder shapes on
  the two chase frames (`replay-ski-shapes`, `replay-row-shapes`), because the shapes move on
  the coarser levels. If the frame of a state is not drawn in the 60 ticks
  of the hold, that state and each state after it log `failed`, and the
  test fails.
- The `.mesh` file of the athlete is 9,069,464 bytes, 2,703,540 bytes more
  than without levels. The release binary is 2,707,456 bytes larger.
- In the replay bench (Windows 11, Direct3D 11, Intel UHD Graphics 630,
  release builds, 600 frames for each tier), the GPU time with the levels
  is 0.30 to 3.10 ms less in each sport and tier. The render thread stays
  at a floor of 6.0 ms where the scene is light.

### Instancing

- The entry type of an `InstanceList` is `InstanceListEntry`. `Instance` is
  not a type.
- `FileInstancing` reads an XML table directly. `build.rs` writes one table
  for each venue group.
- `FileInstancing` reads its table at the first scene sync. `instanceCount`
  is 0 until then. A table that Qt cannot open logs
  `QQuick3DFileInstancing::getInstanceBuffer ... could not load`.
- `instanceCountOverride` draws a prefix of the table without a new upload.
  The tables are sorted by tier.
- Hide a variant that has no instance at a tier with `visible`. Do not use
  an override of 0.
- The instance colour multiplies the vertex colour. `InstanceListEntry.color`
  is not a clean data channel: a size passed through it drew approximately
  15 times less area.
- A `Model.source` from `balsam` is relative to its component. A `Model` in
  a different component that uses the same url finds no file. Resolve the
  url in the context of the source object.
- Code: `qml/RowPlay/Replay/ReplayScene.qml`, `RowingCourse.qml`,
  `crates/rowplay-app/build.rs`. The gate fails on `Failed to find file` and
  `Failed to load mesh`.

### Materials and meshes

- Vertex-colour masks (`vertexColorsMaskEnabled`) apply only to a mesh that
  has a colour attribute. Other meshes get a mask of 1.
- A negative scale does not change the winding. Qt culls the front faces of
  a reflected model, and `NoCulling` inverts its light. The left blade uses
  a material with `cullMode: Material.FrontFaceCulling`.
- A `CustomMaterial` whose shader does not compile draws nothing, and
  the walk goes on. Qt logs `Failed to compile fragment shader` with the
  GLSL error once, at the first draw. The names of the snippet are GLSL
  names: `half` is reserved and failed `velodrome-track.frag`. The gate
  fails on the line.
- One NaN in the cube of a `ReflectionProbe` turns every model that the
  probe lights black. A colour from `Replay.trackColors` is a string, not
  a `color`: `.r` of it is `undefined`, and an `emissiveFactor` from it
  was NaN. Convert with `Qt.color()` first.
- A shaded `CustomMaterial` (`velodrome-track.frag`) with
  `receivesReflections: true` draws dark into the cube of the
  `ReflectionProbe` that lights it (Qt 6.12.1, OpenGL on llvmpipe). The
  glossy frame of the bike, which reflects the floor of the cube, was
  black. With the track not a receiver, the frame has its paint again and
  the track looks the same in the view. The cause inside Qt was not
  isolated: the probe may read its own cube while it renders it.
- glTF stores 1 minus Blender's v. balsam turns it back: `UV0` in a
  shader is Blender's coordinate (`velodrome-track.frag`).
- A shaded `CustomMaterial` gets the vertex colours only if its shader
  names `VAR_COLOR`. Qt then multiplies them into `BASE_COLOR`. Name
  `VAR_COLOR` one time only (`map-surface.frag`).
- `PrincipledMaterial` names: `baseColorMap`, `normalStrength` (a float),
  `Model.receivesShadows`. A `Texture` must set `tilingModeHorizontal` and
  `tilingModeVertical` to repeat. No UV transform exists.
- In a file that also imports `QtQuick.Controls`, `Material.NoCulling`
  refers to the attached `Material` of Controls. Use
  `PrincipledMaterial.NoCulling`.

### Specular anti-aliasing

`SceneEnvironment.specularAAEnabled` makes the lit materials of Qt rougher
where the normal changes fast across a pixel. Thus a thin highlight does
not sparkle. The scene turns it on for the rower at all four tiers
(`specularAa` in the tier settings) and off for the SkiErg and the BikeErg.
The mirror view does not use it.
It is off for the SkiErg and the BikeErg because on those scenes it changes
nothing visible, and the spokes of the BikeErg flicker slightly more.

- On the rower, it changes the riggers, the oar looms and the deck. Without
  it, the rigger stays show as bright dots that move from frame to frame,
  most at Low, which has no MSAA.
- On the SkiErg, the frames do not change. On the BikeErg, only the spokes
  of the wheel change, and they flicker slightly more.
- In the replay bench (Windows 11, Direct3D 11, Intel UHD Graphics 630,
  Qt 6.12.1, release builds, 600 frames for each tier), it costs the rower
  0.0 to 0.2 ms of GPU time.

### A `CustomMaterial` always receives shadows

- Problem: a model with a `CustomMaterial` ignores
  `Model.receivesShadows: false`. `qssgrhicustommaterialsystem.cpp` gives
  `true` to `setRhiMaterialProperties` as `receivesShadows`. The default
  material gives the flag of the model (`qssgrenderhelpers.cpp`). Thus
  `enableShadows` is 1 for each shadow light, and each fragment samples the
  shadow map. `castsShadows: false` operates correctly: the shadow pass
  draws only the casters.
- Cost: a vertex shader that bends the reeds (a shaded `CustomMaterial`
  in place of their `PrincipledMaterial`) added 1.18 ms of GPU time at
  High and 1.28 ms at Ultra on a UHD 630. With the key-light shadow off,
  the difference is approximately 0 ms.
- Workaround: the reeds keep their `PrincipledMaterial`, and a morph
  target bends them (see "Morph targets"). Do not give a `CustomMaterial`
  to a model that must not receive shadows.

### Scale defaults

- Problem: the defaults are for a scene approximately 100 times larger than
  a scene in metres: `clipNear` 10, `shadowBias` 10, `pcfFactor` 2.0,
  `shadowMapFar` 5000. They clip all objects nearer than 10 m and remove all
  shadows.
- Workaround: `ReplayScene.qml` sets `clipNear: 0.1`, `shadowBias: 0.05`
  with a 32-bit map, `PCF16` with `pcfFactor: 0.05`, `shadowMapFar: 60`,
  `csmNumSplits: 2`, and `castsShadows: false` on the ground.
- `LookAtNode` points its -Z axis at the target, thus a child
  `DirectionalLight` shines at the target.

### Sky and light probe

- With `backgroundMode: SceneEnvironment.SkyMaterial`, a `Texture` as
  `lightProbe` leaves the sky undrawn, with no log message. The replay binds
  `lightProbe` to `null` for rowing.
- On OpenGL, two `View3D` items cannot share one `SkyMaterial`. Each view
  has its own instance.
- A change to a `ProceduralSkyTextureData` does not update a light probe
  that Qt rendered before. A new `textureData` object does.
- A model that receives a `ReflectionProbe` takes its diffuse, specular and
  clearcoat light from the cube of the probe, and no image-based light
  (`qssgrenderdefaultmaterialshadergenerator.cpp`, Qt 6.12.1).
- `ReflectionProbe.FirstFrame` with `ReflectionProbe.IndividualFaces`
  renders and filters one face for each scheduled update
  (`rhiRenderReflectionMap`), not six faces in six frames. The filter of a
  face reads the six faces. Thus a complete cube needs 12 calls of
  `scheduleUpdate()`, each in a different frame (ADR 0016).
- The Fresnel of a clearcoat is `qt_schlick3(f0, f90, cos, p)` =
  f0 + (f90 - f0) (1 - cos^p), not Schlick's f0 + (f90 - f0) (1 - cos)^p
  (`principledMaterialFresnel.glsllib` in `libQt6Quick3DRuntimeRender`,
  Qt 6.12.1). The base is multiplied by 1 - amount × Fresnel. With the
  default `clearcoatFresnelPower` of 5, a white sphere with a clearcoat of 1
  under a directional light and no image-based light keeps 46 % of its
  brightness at 0.7 of its radius from the centre, and 18 % at 0.85. A
  larger power makes it darker, not lighter as the documentation says. A
  power of 0.2 keeps 99 % or more at both points. The replay sets 0.1 on
  the rowing paint.
- A material with `lighting: PrincipledMaterial.NoLighting` draws only its
  base colour and ignores `emissiveFactor`
  (`qssgrenderdefaultmaterialshadergenerator.cpp`, Qt 6.12.1). A `color`
  is 1.0 at most. For an emission above 1.0, use a lit, black material with
  `specularAmount: 0` and an `emissiveFactor` vector. The lamps of
  `BikeCourse.qml` are such a material.
- The cube pass draws the sky only for `SkyBox` and `SkyMaterial`
  backgrounds. If not, it clears to `ReflectionProbe.clearColor`.
- Depth fog is `pow(smoothstep(near, far, distance), curve) * density`. Qt
  applies it to materials and not to the sky.

### Scene environment

- `ExtendedSceneEnvironment.ditheringEnabled` removes the bands of the sky
  gradient in the 8-bit output. On a UHD 630, its GPU time is in the
  noise of the measurement (from −0.95 ms to +0.23 ms on each sport and
  tier).
- `aoEnabled` uses `aoDistance` and `aoSoftness` in scene units, and the
  defaults are for a scene approximately 100 times larger. The replay keeps
  ambient occlusion off. With `aoStrength: 60`, `aoDistance: 0.25`,
  `aoSoftness: 30` and `aoSampleRate: 2`, it adds 4.2 ms to 6.5 ms of GPU
  time on each sport and tier on a UHD 630. Paused grabs at the chase
  camera show no contact shadow that a user can see.
- Measure the GPU time with `View3D.renderStats.lastCompletedGpuTime` and
  `QSG_RHI_PROFILE=1`. `QSG_INFO=1` logs the adapter.

### Two views of one scene

The rowing water samples a second `View3D` that imports the same scene.

- Qt 6.12 is necessary. On Qt 6.11, a runtime change of `visible` or
  `layers` gets to only one of the two views.
- The `layers` of a camera select its models and its lights. A light on a
  layer that the camera does not name runs no shadow pass for that view.
- Each view keeps its own tonemap. With `TonemapModeNone`, Qt does not
  apply exposure to the sky or the probe light. Use `TonemapModeLinear` in
  the sampled view and apply the inverse of `qt_linearTosRGB` in the
  material: `x * (x * (x * 0.305306011 + 0.682171111) + 0.012522878)`.
- A `View3D` that is only a `Texture.sourceItem` renders while
  `visible: false`. Its row direction follows the graphics API. The shader
  examines `FRAMEBUFFER_Y_UP` (`rowing-water.frag`).
- `CustomCamera.projection` uses the OpenGL convention on each backend. An
  oblique near plane clips correctly on Direct3D 11 and OpenGL.
- Code: `qml/RowPlay/Replay/ReplayScene.qml`.

### Particles

- `VectorDirection3D.direction` defaults to 100 units for each second,
  upward. Always set `direction`.
- `startTime` cannot put a trail behind an emitter that moves.
- `burst(count, duration, position)` uses the frame of the emitter's parent
  and adds the emitter position. A burst in the same tick as `reset()` is
  lost.
- The velocity of an emitter turns with its parent node.
- `loggingData.particlesUsed` is not a live count.
- `paused` freezes the picture. `visible` hides the particles but does not
  stop them.
- A `ParticleSystem3D` makes the window draw each frame while it exists.
  Put it in a `Loader3D` and load it only while it has work.
- A start of the system resets it and clears `paused`.
- A change of `maxAmount` resets the particle. Allocate one time, at the
  largest quantity.
- A colour table from a Qt Quick item is premultiplied. A fade to
  transparent becomes grey.
- `LineParticle3D` crashes Qt 6.12.1 (access violation) when a `Loader3D`
  removes and makes again a system that has one. A seek or a tier change
  does this. In a walk of 480 seeks and tier changes, 9 of 10 runs
  crashed. With the same walk, the `SpriteParticle3D` spray and the
  `TrailEmitter3D` spray completed 2 of 2 runs each.
- `TrailEmitter3D` puts its particles at the position of the particle that
  it follows. In each frame, it emits `emitRate` × frame time particles for
  each followed particle. Without a `velocity`, the trail particles do not
  move.
- Code: `qml/RowPlay/Replay/WaterEffects.qml`.

### Frames and captures

- `grabToImage` composites the last rendered frame, and an idle scene
  renders one frame for each change. The gate counts presented frames and
  waits for a minimum time before a grab.
- Under Xvfb with llvmpipe, a `FrameAnimation` does not schedule frames. The
  gate calls `update()` on the window while it holds. On macOS, a
  `FrameAnimation` keeps the window at the display rate.
- A window `update()` does not render a `View3D` that is not dirty. Call
  `update()` on the `View3D`.
- `saveToFile` returns `false` with no warning if the directory does not
  exist. The gate test creates the directory and asserts on the files.
- `grabToImage` renders the item on a transparent background. The gate
  paints `shellRoot` in the window colour.
- `ApplicationWindow.contentItem` refuses `grabToImage`. Grab a QML `Item`
  that contains the shell.
- A popup is in the window overlay, thus an item grab does not show it.
  Grab the popup's own item, or the screen.
- QtTest's `TestResult.grabImage(item)` calls `QQuickWindow::grabWindow`.
  The gate uses it with `ROWPLAY_GATE_GRAB=window`.
- The quality governor makes captures different between machines. The gate
  calls `Replay.setGovernorAuto(false)`.
- `renderStats.frameTime` with `QSG_NO_VSYNC=1` is the cost of the render
  pass. `FrameAnimation.frameTime` is the interval that the user sees.
  On Cocoa with Metal, `QSG_NO_VSYNC` does not remove the frame limit.
- `drawCallCount` and `drawVertexCount` read zero unless
  `extendedDataCollectionEnabled` is true. The collection has a cost, thus
  the replay bench turns it on only after its timed frames.
- Code: `qml/RowPlay/GateHarness.qml`, `crates/rowplay-app/tests/qml_runtime_gate.rs`.

## Qt Quick, Controls and Graphs

### Timers and animations

- A QML `Timer` runs on the animation clock. If frames are faster than the
  display rate, a 300 ms interval is shorter in wall time. It is not longer.
- `Timer.restart()` starts a timer and ignores its `running` binding. The
  replay HUD controls its timer imperatively only.
- While an item animates, Qt Quick sends a synthetic hover event in each
  frame. A `HoverHandler` sees `pointChanged` while the pointer is still.
  The HUD ignores a change of less than one pixel.
- An `Animation on x` that stops leaves `x` at its last value. Set the
  binding again.
- Code: `qml/RowPlay/Replay/ReplayScene.qml`.

### Shortcuts and keys

- Qt Quick Controls blocks each `Qt.WindowShortcut` outside an open popup
  that is modal or that closes on Escape. It does not block a
  `Qt.ApplicationShortcut`. Thus the compact sidebar drawer is non-modal
  with `NoAutoClose`, and the modal drawer has its own shortcuts.
- A non-interactive popup ignores its `closePolicy`. To prevent an edge
  drag, set `dragMargin: 0`.
- A window `Shortcut` takes Space from a focused button. A control that
  owns a key accepts it in `Keys.onShortcutOverride` (`CommandButton.qml`).
- Bind `StandardKey.Back` with `sequence`, not `sequences`. On macOS the
  second chord is Cmd+Left, which a text field uses. Qt logs "Only binding
  to one of multiple key bindings" one time.
- The `offscreen` platform uses the Windows key bindings: Close is Ctrl+F4
  and Quit has no chord.
- `Qt.labs.platform` has a native `MenuBar` on macOS only. Other platforms
  log an error, thus an `Instantiator` creates it on macOS only.
- On macOS, Qt moves role items into the application menu and takes their
  titles from its `MAC_APPLICATION_MENU` strings. After a language change,
  About, Quit and Qt's own items keep the old language until the window
  gets focus again.
- Code: `qml/RowPlay/Main.qml`.

### Access keys and popups

- Qt Quick Controls always underlines an access key. `mnemonicVisible` of
  the label starts true and nothing sets it. The application keeps this
  behaviour of the style (ADR 0019).
- The underline goes away when the text of a control changes after its
  creation. The access key continues to operate. Thus a control must have
  its access text from the start: a dialog declares its buttons and does not
  change the text of a standard button. A change of the UI language also
  changes each text. Thus the underlines are then missing until the next
  start (#312). A minimal example:

  ```qml
  Button {
      text: "&Old" // underlined
      Timer { running: true; onTriggered: parent.text = "&New" } // not underlined
  }
  ```
- A popup that opens while a different popup runs its exit transition loses
  focus when the transition ends. FluentWinUI3 dialogs have such a
  transition. The gate opens each menu again before it presses a letter.
- A `containmentMask` larger than its item answers `contains()` but not a
  real click. Qt first examines the item rectangle, which grows only by the
  `margin` of a pointer handler.

### Styles, palette and fonts

- The macOS and Windows styles fall back to Basic, not to Fusion.
  `QT_QUICK_CONTROLS_FALLBACK_STYLE=Fusion` gives Fusion (ADR 0015).
- An icon first loads the theme file for `icon.name`. If the theme has none
  and `icon.source` is empty, it asks the platform icon engine.
  `Glyphs.iconSource` supplies an SVG on Linux only (ADR 0018).
- On Linux, qtbase sets no accent colour. The generic theme keeps
  `#308cc6`, and `QKdeTheme` reports `#000000`. `Theme.resolveAccent` reads
  these two values as "no accent" and then uses the highlight (ADR 0018).
- The generic, KDE and `offscreen` themes always report `NoPreference` for
  contrast. `ROWPLAY_FORCE_CONTRAST=high` forces the high-contrast variant.
- The macOS palette text roles have alpha. Measure contrast on the
  composited colour (`Theme.over`).
- `Font.TabularNumbers` does not exist. A font object drops the undefined
  value silently. Use `features: { "tnum": 1 }`. A gate test refuses the
  name in `qml/`.
- `QT_FONT_DPI` changes the device pixel ratio unless
  `QT_ENABLE_HIGHDPI_SCALING=0` is also set. It has no effect on Cocoa.
- `FontMetrics.advanceWidth()` registers no binding dependency. Read
  `metrics.font` in the binding (`ChartUtils.widestLabel`).

### Layout and controls

- Qt Quick Layouts round each item width up to a full pixel. A row of
  fractional widths becomes wider than its sum.
- `GridLayout.uniformCellWidths` gives each cell the mean of the preferred
  widths, not the widest.
- A child of a `ScrollView` with `width: parent.width` follows its own
  implicit width. Set `contentWidth: availableWidth` on the view and use
  `availableWidth` for the child.
- A checkable `AbstractButton` reports the CheckBox role. An explicit
  `Accessible.role: Accessible.Button` hides the toggle state.

### Qt Graphs

- `GraphsView` loads the `QtGraphs2D.impl` module, but no file declares it.
  `windeployqt` then omits it and the packaged application stops.
  `ChartTheme.qml` imports the module, thus each deployment tool finds it.
- Load points with `XYSeries.replace([{x, y}, ...])`. Flat arrays give
  (0, 0) points with no warning.
- Do not declare an additional axis as a child of `GraphsView`. It goes into
  `seriesList` and the series draws nothing.
- A `Repeater` cannot create a series. Use an `Instantiator` with
  `insertSeries` and `removeSeries` (`StrokeChart.qml`).
- The `hover` signals of a `LineSeries` with `hoverable` come only while the
  pointer is on the line, with a tolerance of some pixels. In a gap and away
  from the line, there is no signal. `ChartCursor.qml` has a `HoverHandler`
  on the full chart and calculates the position from `GraphsView.plotArea`.
- The Y axis has a fixed label column of 40 px. For wider labels, anchor the
  text to the right and add `marginLeft` (`ChartUtils.yLabelOverflow`).
- The X axis shows a label at each tick. `ChartUtils.labelStep` calculates a
  `tickInterval` from the widest label and `GraphsView.plotArea`.

## Platforms and tools

- Set `LANG=C.UTF-8` in CI. Qt gives a warning for the `C` locale.
- aqtinstall 3.3.0 cannot install Qt 6.12 on Windows
  (miurahr/aqtinstall#1007). On Windows, CI installs aqt from a pinned
  commit through `aqtsource`.
- Xvfb with llvmpipe uses the threaded render loop.
- Qt's `opengl32sw.dll` on Windows is an old Mesa with OpenGL 3.0. It draws
  the rowing scene with a white sky and no instanced models. For a software
  renderer on Windows, use `QSG_RHI_PREFER_SOFTWARE_RENDERER=1` with
  Direct3D 11.
- QtTest's `TestEvent` sends real key and mouse events in the application.
  Its `mouseWheel` takes `(item, x, y, buttons, modifiers, xDelta, yDelta,
  delay)`, and `mouseMove` must have all six arguments. The gate helper is
  `crates/rowplay-app/tests/qml/GateKeys.qml`.
- Qt omits offscreen items from the macOS accessibility tree. A
  non-editable `ComboBox` is an `AXMenuButton`.
- A checkout with `core.autocrlf` breaks the asset hash tests.
  `.gitattributes` sets `eol=lf`.
- Blender's glTF exporter writes min and max only for POSITION, and writes
  one index accessor for primitives with the same topology.
  `tools/blender/canonical.py` adds the bounds and sorts a shared accessor
  one time.
