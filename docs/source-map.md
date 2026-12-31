# Source map

This document shows where each ported module of rowplay-qt was read from,
and where the port is different on purpose. The sources are rowplay (the web
application) and rowplay-studio (the Swift application, "Studio"). The two
sources are prior art, not authorities (ADR 0024). New work does not have to
add to this document.

## Pinned references

| Repository | Branch | Commit | Local checkout (git-ignored) |
| --- | --- | --- | --- |
| `https://github.com/shenghaoc/rowplay` | `main` | `173c6facbcedef419ad39168c5e3e642abb7e57e` | `reference/rowplay` |
| `https://github.com/shenghaoc/rowplay-studio` | `main` | `3d406a5b7677372de35fb0817c7133a2589c6564` | `reference/rowplay-studio` |
| `https://github.com/qt/qtbridge-rust-examples` | default | `763bbfbd400791ac09da9d8ba3903310c4313fe2` | `reference/qtbridge-rust-examples` |

Other pins:

- The sign-out flow of the web was read at rowplay
  `3e7443f3c0359064883140c48d78cd218d56ea33`. That commit is the last one
  before the web removed its server-side cache.
- The vendored venues and the V3 rig pack come from rowplay `011e830`
  (`ASSET_PROVENANCE.md`).
- The golden fixtures in `tests/fixtures/` come from Studio at the pinned
  commit (`tests/fixtures/PROVENANCE.md`).

The code of rowplay is read and not run (ADR 0020). The repository contains
no generator and no record of the web in operation.
`ASSET_PROVENANCE.md` gives the source and the licence of each asset.
The `docs/source-map.md` of Studio gives the detail of the web-to-Swift
column.

## Mapping tables

In the tables, a web path without a directory is in `src/lib/` or
`src/lib/replay/` of rowplay. A Studio path is in `Sources/RowPlayCore/` or
in the application's `Views/`. A dash shows that the source has no
equivalent.

### `rowplay-geometry`

| Rust | Web | Studio | Note |
| --- | --- | --- | --- |
| `crates/rowplay-geometry/src/workout.rs` | `types.ts` | `Models/Sport.swift` | `Sport` and `Stroke`. Web fields, camelCase JSON. |
| `crates/rowplay-geometry/src/monotone_curve.rs` | — | — | rowplay-qt only. Steffen 1990 (ADR 0031). |
| `crates/rowplay-geometry/src/motion.rs` | `motion.ts` | `Replay/ReplayMotion.swift`, `Replay/ReplayPerformanceGovernor.swift` | |
| `crates/rowplay-geometry/src/surge.rs` | — | — | rowplay-qt only. The surge in a stroke (ADR 0033). |
| `crates/rowplay-geometry/src/hull_float.rs` | — | — | rowplay-qt only. The heave and the pitch of the single scull on the water (`rower_hull_float`, ADR 0037). |
| `crates/rowplay-geometry/src/stroke_model.rs` | `strokeModel.ts` | `Replay/ReplayStrokePose.swift`, `Replay/ReplayStrokePoseAggregates.swift` | A row ends at the end of a drive and holds its strokes (ADR 0035). |
| `crates/rowplay-geometry/src/motion_graph.rs` | `motionGraph.ts` | `Replay/ReplayMotionGraph.swift` | Web evaluation order. No `*Into` scratch samplers. |
| `crates/rowplay-geometry/src/quality.rs` | `replayRenderer.ts` (`RenderQuality`), `renderer3d.ts` (`QUALITY`) | `Replay/ReplayRenderQuality.swift` | |
| `crates/rowplay-geometry/src/rig_pose.rs` | `renderer3dRowAvatar.ts`, `renderer3dBikeAvatar.ts` (`animate`) | `Replay/ReplayRigPose.swift` | Web phase calibration. |
| `crates/rowplay-geometry/src/row_equipment.rs` | `rowRig.ts` | — | |
| `crates/rowplay-geometry/src/ski_equipment.rs` | `skiEquipment.ts` | — | |
| `crates/rowplay-geometry/src/bike_equipment.rs` | — | — | The pedal angle of Kautz et al. (1991) and the grip closure of the drop. |
| `crates/rowplay-geometry/src/hand_grip.rs` | `handGrip.ts` | `ReplayHandClosure.swift` | |
| `crates/rowplay-geometry/src/hand_grip/thumb_wrap.rs` | — | — | The SkiErg thumb wrap. Napier 1956, Cooney et al. 1981, Barakat et al. 2013: [athlete.md](athlete.md#the-skierg-thumb). |
| `crates/rowplay-geometry/src/wrist.rs` | `handGrip.ts`, `rigV4.ts`, `renderer3dV4Motion.ts` | `ReplayAthleteContactSolver.swift` | Channel orientation, wrist budgets. |
| `crates/rowplay-geometry/src/arm_ik.rs` | — | — | Tolani et al. 2000, Kallmann 2008. |
| `crates/rowplay-geometry/src/joint_angles.rs` | — | — | ISB convention (Wu et al. 2005). The file gives the source of each range. |
| `crates/rowplay-geometry/src/glb.rs` | `renderer3dAssets.ts` (`collectReplayAssetTemplateLibrary`, role and slot lists) | `Replay3D/ReplayAssetCatalog.swift`, `ReplayAssetLibrary.swift` | V3 pack contract reader. |
| `crates/rowplay-geometry/src/materials.rs` | `renderer3dAssets.ts` (`ReplayAssetMaterialResolver`), `renderer3dV4Assets.ts` (`REPLAY_V4_SURFACE_ROLES`) | `ReplayAthleteMaterialLibrary.swift`, `ReplaySportRig.swift` | 15 roles. |
| `crates/rowplay-geometry/src/anchors.rs` | `static/replay-assets/README.md`, `renderer3dAssets.ts` (`setReplayAssetTemplateAnchor`) | `ReplayAssetCatalog.swift` | |
| `crates/rowplay-geometry/src/course.rs` | `renderer3d.ts` (`placeAvatar`, `SPORT_PROFILES`), `renderer3dAvatarKit.ts` | — | The RowErg's exported line, as a circuit with the return lane for each boat (ADR 0038), and the velodrome's measuring line at a scale of 1; the SkiErg keeps the web's loop (30 m and 26 m) as a route with a scale of 0.19 and a lane offset of −4 m. |
| `crates/rowplay-geometry/src/route.rs` | — | — | rowplay-qt only (ADR 0030). A circuit with a way in is ADR 0038. |
| `crates/rowplay-geometry/src/velodrome.rs`, `qml/RowPlay/Replay/BikeCourse.qml`, `qml/RowPlay/Replay/velodrome-track.frag` | `renderer3d.ts` (`makeLaneGeometry`, `addBikeCourseDetails`) | — | The track is modelled in `assets/replay/authored/velodrome.blend` (ADR 0029); its geometry and markings follow the UCI sources, not the web. |
| `crates/rowplay-geometry/src/piste.rs`, `qml/RowPlay/Replay/SkiCourse.qml` | `renderer3d.ts` (`addSkierCourseDetails`, the course ring and its edge lines) | — | The layout is the web's. The lanes and grooves are flat strips, not tubes. |
| `crates/rowplay-geometry/src/equipment.rs` | `renderer3dRowAvatar.ts`, `renderer3dSkiAvatar.ts`, `renderer3dBikeAvatar.ts` | `ReplayRowerRig.swift` | Quaternions for QML. |
| `crates/rowplay-geometry/src/pose.rs` | `rowRig.ts` | `ReplayRigPose.swift` | Contact targets. The BikeErg targets are the markers of `bike.glb`. |
| `crates/rowplay-geometry/src/body.rs` | `renderer3dRowAvatar.ts` (`placeUpperBody`, `placeArms`), `rowRig.ts` (`solveRowerOarYaw`), `renderer3dBikeAvatar.ts` (`placeBikeTorso`) | `ReplayAthleteRig.swift` | ADR 0022. |
| `crates/rowplay-geometry/src/body/stroke.rs`, `crates/rowplay-geometry/src/stroke_clip.rs` | — | — | SkiErg reference strokes: [athlete-motion.md](athlete-motion.md). |
| `crates/rowplay-geometry/src/body/deformation.rs` | — | — | ADR 0025. |
| `crates/rowplay-geometry/src/grip.rs` | `renderer3d.ts` (`gripContractFor`), the three avatar files | — | |
| `crates/rowplay-geometry/src/grip_surface.rs` | — | — | Measured on the drawn equipment. |
| `crates/rowplay-geometry/src/hand_flesh.rs` | — | — | The finger backs and the thumb pad, measured on the athlete mesh. |
| `crates/rowplay-geometry/src/athlete.rs` | `rowplay-athlete-v4.contract.json` (names, hierarchy) | `ReplayAthleteCatalog.swift` | ADR 0021. |
| `crates/rowplay-geometry/src/venue.rs`, `crates/rowplay-geometry/src/venue_runtime.rs` | `renderer3dEnvironment.ts`, `renderer3dVenueKit.ts` | `ReplayEnvironment*.swift` | Contract check, shadow roles, height changes. `crates/rowplay-geometry/src/venue_qml.rs` writes them, the materials and the instance groups of the 4 venue variants (the SkiErg) into the balsam QML at build time. |
| `crates/rowplay-geometry/src/frame.rs` | — | `ReplayFrame` | 255 floats. |
| `crates/rowplay-geometry/src/rowing_shell.rs`, `crates/rowplay-geometry/src/ski_pole.rs`, `crates/rowplay-geometry/src/bike.rs`, `crates/rowplay-geometry/src/environment.rs`, `crates/rowplay-geometry/src/dressing.rs`, `crates/rowplay-geometry/src/instance_table.rs` | — | — | Checks of the authored assets. |

### `rowplay-core`

| Rust | Web | Studio | Note |
| --- | --- | --- | --- |
| `crates/rowplay-core/src/models.rs` | `types.ts` | `Models/{Workout,DistanceUnit}.swift` | Web fields, camelCase JSON. `Workout::new` uses the defaults of `tests/unit/fixtures.ts`. |
| `crates/rowplay-core/src/formatting.rs`, `crates/rowplay-core/src/num.rs` | `format.ts` | `Support/RowPlayFormatting.swift` | `num.rs` gives `Math.round`. `QLocale` writes the decimals (`crates/rowplay-qtcore/src/locale.rs`). Imperial is from Studio. |
| `crates/rowplay-core/src/datetime.rs` | `datetime.ts` | `Support/RowPlayDateTime.swift` | Parse and day keys. |
| `crates/rowplay-core/src/privacy.rs` | `privacy.ts`, `server/logger.ts` | `Support/PrivacyRedaction.swift` | |
| `crates/rowplay-core/src/analytics.rs` | `analytics.ts` (`distanceBand`, `durationBand`, `summariseBySport`) | `Analytics/WorkoutAnalytics.swift` | Also the dashboard summaries of Studio. |
| `crates/rowplay-core/src/personal_bests.rs` | `analytics.ts` (`pbWorkoutIds`) | `Analytics/PersonalBests.swift` | Seven web distances, ±2 %. |
| `crates/rowplay-core/src/performance_predictor.rs` | `performancePredictor.ts` | `Analytics/PerformancePredictor.swift` | Paul's Law, with a personal fit. Fixture `performance-predictor-parity.json`, calculated by hand, 0.006 s. |
| `crates/rowplay-core/src/workout_query.rs` | `workoutQuery.ts` | `Library/WorkoutQuery.swift` | |
| `crates/rowplay-core/src/workout_tag.rs` | `workoutTag.ts` | — | The list filter uses it. |
| `crates/rowplay-core/src/demo.rs` | `mockData.ts` | `Fixtures/DemoWorkoutLibrary.swift` | The web generator, with two differences. The last row stops at the finish line and takes the time that its distance needs; the web gives it the time of a full stroke. Each rep of the interval demo is rowed from rest; the web rows the reps as one piece. |
| `crates/rowplay-core/src/concept2.rs` | `server/concept2.ts` (raw shapes, `map*`, `synthStrokes`, `getWorkout`) | `Concept2/Concept2Models.swift`, `Concept2/Concept2Mapper.swift` | Web unit rules. 25 MiB payload limit. |
| `crates/rowplay-fixtures/src/lib.rs` | — | `Tests/RowPlayCoreTests/Fixtures/ParityFixture{,Loader}.swift` | SHA-256 manifest check. |

### `rowplay-core::replay`

| Rust | Web | Studio | Note |
| --- | --- | --- | --- |
| `crates/rowplay-core/src/replay/engine.rs` | `engine.ts` | `Replay/ReplaySample.swift`, `Replay/ReplayState.swift` | Web math, Studio state machine. The scene position has no source (ADR 0031). |
| `crates/rowplay-core/src/replay/travel.rs` | — | — | rowplay-qt only. The standing start and the finish glide (ADR 0034), and the glide to a stop in a rest or a pause (ADR 0036). |
| `crates/rowplay-core/src/replay/rests.rs` | — | — | rowplay-qt only. The rests on the clock (ADR 0036). |
| `crates/rowplay-core/src/replay/scene.rs` | — | — | rowplay-qt only. The scene in parts (ADR 0036). |
| `crates/rowplay-core/src/replay/theme.rs` | `renderer.ts` (`COLORS_*`, `VENUES_*`) | — | Exact web strings. |
| `crates/rowplay-core/src/replay/comparability.rs` | `comparabilityGuard.ts` | `Replay/ComparabilityGuard.swift` | |
| `crates/rowplay-core/src/replay/race_gap.rs` | `replayGap.ts` | `Replay/ReplayRaceGap.swift` | Fixture `replay-race-gap-parity.json`. |
| `crates/rowplay-core/src/replay/race_result.rs` | `replayGap.ts` (finish) | `Replay/ReplayRaceResult.swift` | Fixture `replay-race-result-parity.json`. |
| `crates/rowplay-core/src/replay/rivals.rs` | `sources.ts` | `Replay/ReplayRival*.swift` | CSV, TCX and FIT. |

### `rowplay-platform`

| Rust | Web | Studio | Note |
| --- | --- | --- | --- |
| `crates/rowplay-platform/src/library.rs` | — | `Library/WorkoutLibrary{Loader,Snapshot,Source}.swift` | Cache, then demo, then empty. |
| `crates/rowplay-platform/src/token_store.rs` | `server/session.ts` | `Sync/TokenStore.swift`, `Platform/KeychainTokenStore.swift` | `keyring` backends. |
| `crates/rowplay-platform/src/concept2/mod.rs`, `crates/rowplay-platform/src/concept2/http.rs` | `server/concept2.ts` (client) | `Sync/Concept2Client.swift`, `Concept2/{Concept2Endpoint,Concept2Error,HTTPTransport,URLSessionConcept2Client}.swift` | `ureq` with rustls. The `url` crate parses and resolves the URLs, and the redirect policy is ours. |
| `crates/rowplay-platform/src/workout_cache/mod.rs`, `crates/rowplay-platform/src/workout_cache/sqlite.rs`, `crates/rowplay-platform/src/workout_cache/fallback.rs` | — | `Sync/WorkoutCache.swift`, `Storage/SQLiteWorkoutCache.swift` | `rusqlite`. `0700` and `0600` on Unix. |
| `crates/rowplay-platform/src/preferences.rs` | `safeStorage.ts`, `i18n.ts`, `replayRenderer.ts` (`safeStorage`) | `Platform/AppPreferences.swift` | No token field. |
| `crates/rowplay-platform/src/sync.rs` | `server/data.ts` | `Sync/WorkoutSync{Coordinator,Result,Error}.swift` | Synchronous. A flag cancels it. |
| `crates/rowplay-platform/src/paths.rs` | — | `Concept2SyncController.defaultCachePath` | `QStandardPaths`. |
| `crates/rowplay-platform/src/logging.rs` | `server/logger.ts` | `Support/PrivacySafeLogger.swift` | `tracing` and `rolling-file`. |
| `crates/rowplay-platform/src/account.rs` | `routes/settings/+page.svelte` (`deleteData`), `routes/api/account/delete/+server.ts`, `server/data.ts` (`clearUserCachedData`) | `Platform/Concept2SyncController.swift` (`disconnect`) | Read at `3e7443f`. |
| `crates/rowplay-platform/src/live.rs` | `liveMode.ts`, `routes/api/live/*` | `Live/LiveSource.swift` | Page 1, 25 rows. |

### `rowplay-viewmodel`

| Rust | Web | Studio | Note |
| --- | --- | --- | --- |
| `crates/rowplay-viewmodel/src/dates.rs` | `datetime.ts` (`fmtDate`, `fmtTimeFromEpochMillis`) | `Date.FormatStyle` | The time zones. `QLocale` gives the form. |
| `crates/rowplay-viewmodel/src/settings.rs` | `timezoneOptions.ts`, `i18n.ts` (`SUPPORTED_LANGUAGES`, `LANGUAGES`) | — | Exact option list. |
| `crates/rowplay-viewmodel/src/nav.rs` | — | `DetailNavigationState.swift` | Route stack. |
| `crates/rowplay-viewmodel/src/library.rs` | `workoutQuery.ts`, `components/WorkoutList.svelte` | `SidebarView.swift` | |
| `crates/rowplay-viewmodel/src/dashboard.rs` | `routes/dashboard/+page.svelte` | `DashboardView.swift`, `MetricTile.swift` | |
| `crates/rowplay-viewmodel/src/detail.rs` | `routes/replay/[id]/+page.svelte` | `WorkoutDetailView.swift` | |
| `crates/rowplay-viewmodel/src/strokes.rs` | chart derivations (`downsampleStrokes`) | `WorkoutStrokeAnalysisView.swift` | |
| `crates/rowplay-viewmodel/src/live.rs` | `liveMode.ts`, `liveMode.svelte.ts` | `Live/LiveModeState.swift`, `Live/LivePollingCadence.swift` | Default interval 60 s. |
| `crates/rowplay-viewmodel/src/role.rs` | — | `DesignTokens.swift` | Metric colour roles. |

### `rowplay-viewmodel::replay`

| Rust | Web | Studio | Note |
| --- | --- | --- | --- |
| `crates/rowplay-viewmodel/src/replay/palette.rs` | `renderer3d.ts` (venue environments, `SUN_OFFSETS`, `SHADOW_TARGET_HEIGHT`) | `Replay3DSceneBuilder.swift`, `ReplayEnvironmentPlan.swift` | |
| `crates/rowplay-viewmodel/src/replay/camera.rs` | `renderer3d.ts` (`CAMERA_RIGS`, `BASE_CAMERA_FOV`, `SPEED_CAMERA_FOV_GAIN`) | `ReplayCamera.swift`, `ReplayCameraController.swift` | `mirror_view` has no source. The lens follows the speed of the distance curve with no smoothing (ADR 0031). The lag is along the lane and across it (`chase_on`, ADR 0038); the web's lag is in the scene. |
| `crates/rowplay-viewmodel/src/replay/hud.rs` | `routes/replay/[id]/+page.svelte` | `ReplayRivalGapFormatting` | |
| `crates/rowplay-viewmodel/src/replay/race.rs` | `comparabilityGuard.ts`, `engine.ts` | `ReplayRaceGap.swift` | |
| `crates/rowplay-viewmodel/src/replay/tier.rs` | `renderer3d.ts` (`QUALITY`) | `ReplayRenderConfiguration` | |
| `crates/rowplay-viewmodel/src/replay/water.rs` | `renderer3d.ts` (`WakeTrail`, catch spray, drive mist) | `ReplayWakeHistory` | [water-effects.md](water-effects.md). The wake is at the drawn hull with the rate of the hull speed, and the spray has the speed of the blade at its entry (ADR 0039); the web has the mean distance and an authored velocity. |

### `rowplay-app`, QML and catalogues

| Rust, QML or tool | Web | Studio | Note |
| --- | --- | --- | --- |
| `i18n/rowplay_en.ts` and the five other catalogues, `qml/RowPlay/Tr.qml` | `i18n.ts`, `locales/*.ts` | — | Message id = web key. `qsTrId` and `.arg()` replace the web `interpolate`. |
| `qml/RowPlay/Theme.qml` | — | `DesignTokens.swift`, `DESIGN.md` | ADR 0013, ADR 0015. |
| `qml/RowPlay/Main.qml`, `crates/rowplay-app/src/backend/library.rs`, `crates/rowplay-app/src/backend/detail.rs` | — | `ContentView.swift`, `App/RowPlayStudioApp.swift` | Split view and routes. |
| `qml/RowPlay/SettingsScreen.qml`, `crates/rowplay-app/src/backend/settings.rs` | `routes/settings/+page.svelte`, `routes/auth/token/+page.svelte` | `SettingsView.swift` | QML sees `hasToken` only. |
| `crates/rowplay-app/src/backend/sync.rs` | `server/data.ts` (sync flow) | `Platform/Concept2SyncController.swift` | Worker thread and `QThreadHandle`. |
| `qml/RowPlay/SidebarPanel.qml` | `components/WorkoutList.svelte` | `SidebarView.swift` | |
| `qml/RowPlay/DashboardScreen.qml`, `qml/RowPlay/MetricTile.qml` | `routes/dashboard/+page.svelte` | `DashboardView.swift`, `MetricTile.swift` | Qt Graphs. |
| `qml/RowPlay/DetailScreen.qml` | `routes/replay/[id]/+page.svelte` | `WorkoutDetailView.swift` | No tools, annotations, comparison or export. |
| `qml/RowPlay/StrokeAnalysisPanel.qml`, `qml/RowPlay/StrokeChart.qml` | chart derivations | `WorkoutStrokeAnalysisView.swift` | |
| `qml/RowPlay/LiveModePanel.qml`, `crates/rowplay-app/src/backend/live.rs` | `liveMode.svelte.ts` | `LiveModePanelView.swift` | |
| `crates/rowplay-app/src/backend/replay.rs` | — (`CourseRenderer3D` has this state) | `Replay3D/RealityReplaySceneView.swift` | Adapter only. |
| `qml/RowPlay/Replay/ReplayScene.qml` | `renderer3d.ts` | `Replay3D/Replay3DSceneBuilder.swift` | |
| `qml/RowPlay/Replay/WaterEffects.qml` | `renderer3d.ts` (wake, spray, mist) | — | Qt Quick 3D Particles. |
| `crates/rowplay-app/build.rs`, `crates/rowplay-app/src/replay/assets.rs` | — (the browser parses the `.glb`) | `script/convert_rowplay_equipment.py`, `script/convert_rowplay_athlete.py` | `balsam` components (ADR 0008). |
| `crates/rowplay-app/tests/asset_hashes.rs` | `static/replay-assets/` | `script/sync_rowplay_reference.py` | Path, size and SHA-256 of each asset. |
| `crates/rowplay-app/tests/qml_runtime_gate.rs` | `renderer3d.test.ts` | `App/ReplayAcceptanceHarnessView.swift` | The gate walk. |
| `crates/rowplay-app/src/macos_app_menu.rs` | — | — | macOS Settings title. |

### Assets and Blender tools

`ASSET_PROVENANCE.md` and [assets.md](assets.md) give the full record.

| Asset or tool | Web | Studio | Note |
| --- | --- | --- | --- |
| `assets/replay/rowplay-rigs-v3.glb`, `assets/replay/environments/` | `static/replay-assets/` | USDZ derivatives | Byte-for-byte copies. |
| `assets/replay/venues/` | `renderer3dEnvironment.ts`, `renderer3dVenueKit.ts` (baked) | its own port | One GLB and one contract for each sport and tier. |
| `assets/replay/authored/rowplay-athlete.glb`, `tools/blender/export_athlete.py` | bone names and hierarchy only | — | CC0 base mesh (ADR 0021). |
| `tools/blender/skierg_stroke.py` | `SKI_HEAD_GAZE_COUNTER_TILT` only | — | Published double poling data. |
| `assets/replay/authored/rowing-shell.glb`, `rowing-shell.blend`, `tools/blender/rowing_shell.py` | `rowRig.ts` grip | — | |
| `assets/replay/authored/ski-pole.glb`, `ski-equipment.blend` | — | — | Our model. The node names are those of the V3 pack. |
| `assets/replay/authored/bike.blend`, `bike.glb`, `tools/blender/bike.py`, `crates/rowplay-geometry/src/bike.rs` | — | — | A track bicycle of this project. [ASSET_PROVENANCE.md](../ASSET_PROVENANCE.md) gives the sources of its dimensions. |
| `qml/RowPlay/Replay/SkiSky.qml`, `qml/RowPlay/Replay/ski-sky.frag` | `renderer.ts` (`VENUES_*`), `renderer3d.ts` (`SUN_OFFSETS`) | — | SkiErg sky. The web has no clouds. |
| `tools/blender/export_environment.py`, `tools/blender/export_dressing.py`, `tools/blender/impostors.py`, `tools/blender/water.py` | the venue builder, for the kinds of structure | — | Rowing venue (ADR 0016). |
| `tools/blender/export_ski_environment.py`, `qml/RowPlay/Replay/SkiEnvironment.qml` | sectors of the hills and the snowbanks of the venue builder, and the tree sites of its bake | — | SkiErg terrain, snowdrifts and conifer forest (ADR 0016). |
| `tools/blender/export_ski_dressing.py`, `qml/RowPlay/Replay/SkiDressing.qml` | positions and sizes of the SkiErg structures of the venue builder | — | SkiErg structures and floodlights (ADR 0016). |

### Desktop supplement

A desktop string uses a web key if one fits. The supplement contains only
the ids that the web does not have. Each entry of `i18n/*.ts` with an
`<extracomment>` that starts with "Desktop supplement" is in this table. If
the web adds one of these keys, remove the entry and use the web's
translations.

| Id | Used by | Reason |
| --- | --- | --- |
| `workoutList.dateFormat`, `workoutList.dateWrongFormat`, `workoutList.dateNotReal` | `SidebarPanel.qml` | The web has native date inputs. |
| `settings.reduceMotion` | `SettingsScreen.qml` | The web has no toggle. |
| `settings.demoMode` | `SettingsScreen.qml` | `common.demoMode` of the web is a lower-case badge. |
| `common.back` | Replay toolbar, replay overlay | `replay.back` of the web names the dashboard. |
| `replay.noStrokeDataHint` | `DetailScreen.qml` | The web Replay is always available. |
| `settings.appVersion` | `SettingsScreen.qml`, About dialog | The web shows no version. |
| `liveMode.refresh`, `liveMode.neverUpdated`, `liveMode.notImplemented`, `liveMode.rateLimitRetry` | `LiveModePanel.qml`, `backend/live.rs` | The web panel has no manual check, demo stub or countdown. |
| `about.openLogFolder`, `about.logFolderFailed` | About dialog | The web has no local log. |
| `nav.about` | Application menu, Windows and Linux | The web has no About. |
| `token.introAfterKeychain` | `SettingsScreen.qml` | `token.introAfter` of the web names a browser cookie. |
| `token.introAfterNoKeychain` | `SettingsScreen.qml` | The web has no keychain. |
| `token.keychainUnavailable` | `SettingsScreen.qml` | The web has no keychain. |
| `settings.deleteKeychainFailed` | `backend/settings.rs` | The web has no keychain. |
| `sync.added` | `SettingsScreen.qml` | The web has one message with two counts. A Qt message has one count. |
| `replay.restCountdown` | `ReplayScene.qml` | The web replay has no rest on its clock. |
| `desktop.mnemonic.<key>` | `Tr.m` | Access keys (ADR 0019). |

## Divergences

The web is the rule unless the table shows a different decision. "Studio"
in the Rust column shows that the port follows Studio.

### Data, formats and analytics

| Area | Web | Studio | Rust | Reason |
| --- | --- | --- | --- | --- |
| Mapper defaults | Absent `workout_type` and `verified` stay undefined | `JustRow`, `verified = true` | Web | The defaults of Studio have no source. |
| `is_interval` | Non-empty `workout.intervals` | Also `workout_type` with "interval" | Web | The API does not document `workout_type` as a signal. |
| Detail without stroke rows | Split-derived timeline, `hasStrokeData` false | Empty strokes, flag kept | Web | A true flag gives one cycle for each synthetic point. |
| `Sport::from_concept2_type` | Exact match | Lower case first | Web | The API sends lower case. |
| `fmt_distance`, negative value | Kilometres only at `>= 1000` | Absolute threshold | Web for metric, Studio for imperial | The web has no imperial format. |
| Non-finite values | `NaN m`, `NaN:NaN`, exponent hours | `--`, `--:--` | Studio | The web output is an error case. |
| `best_pace` without a pace | `Infinity` | `0` | `None` | Idiomatic sentinel. Ties keep the web order. |
| Personal bests | Two variants, seven distances | One function, plus 42,195 m | Web | The changes of Studio have no source. |
| Race predictor | Named Paul's Law, computes Riegel: `t₀·(d/d₀)^1.06` | Same | Paul's Law: +5 s for 500 m for each doubling (Paul Smith, "Paul's Law Clarified", rec.sport.rowing, February 2004). A personal fit of the seconds for each doubling where the athlete has PBs at two distances or more, the fit is positive and it gives a positive time at each distance. Each row names its rule. The SkiErg and the BikeErg take the same rule: no published equivalent was found. | The name and the formula differ in the sources. Paul's Law is the rule that rowers use. |
| Prediction table, bad input | Rows with undefined values | Empty table | Studio | The web result has no use. |
| List query | `q` reads comments only. `sport` is not a filter. Power sentinel `-1`. Stable ties. | Wider search, sport is a filter, other sentinels | Web | |
| `Split.index` | 0-based | 1-based | Web | |
| Demo library | Cadence-cycle strokes, `9001` in `America/New_York` | Distance-step strokes, UTC | Web | The web generator is the demo data, with the time of the last row corrected and the reps of the interval demo rowed apart. |
| Time-zone names | `Intl`, not case-sensitive | `TimeZone(identifier:)` | `chrono-tz`, exact IANA name | The API sends canonical names. |
| `parse_instant_millis` | `±HHMM` in the regex | — | `±HH:MM` and `±HHMM` | Superset of the web regex. |
| Redaction patterns | 8 patterns | 7 patterns, 16 KiB limit | Union of the two, with the limit | Not weaker than each source. |
| Input bounds | None | Pace, logbook and day-key limits | Logbook and day-key limits of Studio, plus 40 for instants | Privacy invariant. |
| Log levels | debug, info, warn, error | info, warn, error | info, warn, error | |
| Date display | `Intl.DateTimeFormat`, browser zone | `Date.FormatStyle` | `QLocale`, home time zone | The medium date is the long date of Qt without the weekday, with the short month. A time of day has no seconds. |
| Demo live workout | `generateMockWorkout` | — | Not ported. A demo poll gives `LivePollError::NotImplemented`. | The mock must have an injected random source. |

### Concept2 client, cache and sync

| Area | Web | Studio | Rust | Reason |
| --- | --- | --- | --- | --- |
| Status mapping | Message with the status | Typed cases | Web statuses, Studio types. `RateLimited` has the `Retry-After` seconds. | `NotFound(id)` is for the mock only. |
| `total_pages` fallback | The fetched page | `1` | Web | |
| Paging bound | Running maximum | Reported value | Web | A bad page cannot shorten the walk. |
| Redirects | Browser rules | Same HTTPS host and port | Same-origin HTTPS, or loopback `http` for a loopback request. Refuses `\`, `@`, a scheme with no `//`, `..` and interior `//`. `url` changes `https:///host/` to `https://host/`, and the origin check then decides. | A local test server has no TLS. The character rules fail closed. |
| Timeouts | 10 s for each request | 30 s and 300 s | Studio | The client has its own deadline for the full fetch. |
| Transport error text | Has the status | Not printed | A fixed failure class | An error string can show request detail. |
| Cache summary rows | — | From the summary columns | From `detail_json` | The columns of Studio drop `privacy` and other fields. |
| Cache `date` column | — | `REAL` | `TEXT`, the logbook string | A parse to an instant invents a time zone. |
| Cache `date_utc` column | — | Absent | Present | The change check reads a column, not each `detail_json`. |
| Preferences | Browser storage | `UserDefaults` | One JSON file, atomic write | Portable. A corrupt file gives all defaults. |
| Token store | Server session | macOS Keychain | Keychain, Credential Manager, Secret Service | A test fails if `keyring` uses its mock. |
| Sync modes | Incremental and full | The same | `Sync.start`, `Sync.startFull` | The workout stamp is `date` plus `date_utc`. |
| Incremental stop | Unknown | Walks all pages | Stops at the first unchanged full page, only if `fully_synced` is set | Without the checkpoint, a broken first sync loses old workouts. |
| Edited workouts | Always current | Reads through | Not refreshed if the stamp is the same | The list has no `updated_at`. A full sync refreshes them. |
| Skip count | — | — | `skipped_count`, `Sync.statusSkipped` | "No work" must be different from a failure. |
| Sync result text | `sync.incrementalDone` | Status message | `sync.incrementalDone` if an incremental sync saved no row, or `sync.done` | Web keys only. |
| Progress text | In components | Status strings | The sync worker makes it | QML does no metric format. |
| Sign-out order | Cache, then session | Token, then cache | Stop writers, empty the cache, remove the token | A failure must not leave data without a Log out button. |
| Log out during a sync | Control disabled | Control disabled | Log out cancels the sync and waits (`AccountWriters`) | A sync cannot write after the delete. |
| Deleted rows | Rows deleted | Rows deleted | One transaction, then `VACUUM` | SQLite keeps deleted bytes in free pages. |
| Database not open at start | — | — | `FallbackWorkoutCache`. A log out opens the file again or fails. | A delete must not leave the file. |
| Log out outcome | Toast, then dashboard | — | Same strings in the token row. The page stays. | The application has no toasts. The log gets the redacted error. |
| Demo mode after log out | Signed out is demo mode | Demo mode off | The preference stays | The preference is not account data. |
| Delete without a token | Delete section on each settings page | — | "Clear cached data" group, only with cached workouts and no token | Log out is not available then. |
| Log file | Server log | `os_log` | `rowplay-qt.log` in `paths::log_dir`, 1 MiB, five files | A launcher shows no stderr. The messages of Qt and QML are also in the file. |
| Keychain failure | — | Token-save failure | `Settings.keychainAvailable`, `token.keychainUnavailable`; `settings.deleteKeychainFailed` after a log out | The user must act. `token.rejected` blames the token. |
| Live poll visibility | 300 s floor for a hidden tab, poll on show | — | The window does not drive `tab_visible` | Not connected. |

### Replay model

| Area | Web | Studio | Rust | Reason |
| --- | --- | --- | --- | --- |
| `warp_stroke_phase` | Piecewise linear, C0 | The same | C1 and periodic, a cubic Hermite for each half | The C0 seam gave speed jumps on the SkiErg. The contract is the same. |
| Stroke pose | Restrained amplitude, entry-end progress | Livelier, time progress | Web, without the intensity, the amplitude and the fatigue | The application uses the web pipeline only. The intensity scaled the bob of the rower, which the float of the hull replaces. Nothing read the amplitude and the fatigue (ADR 0037). |
| SkiErg drive share | 0.34 from rate, power and duration | The same | `SKIERG_POLING_SHARE`, 26.61875 % | Owner decision. Holmberg et al. 2005 and Zhu et al. 2024. The web value has no source. |
| RowErg drive share | 0.38, with changes for rate, power and duration | The same | `rower_drive_share`, 39 % at 20 spm to 54 % at 40 spm | ADR 0032. Kleshnev 2012. |
| RowErg sequence and blade | Authored windows | The same | Published start and peak times of the legs, the trunk and the arms in the drive; the blade windows and the arms' return of the single scull, which keep the hands out of the body and reach the catch angle (`motion_graph`) | ADR 0032. Kleshnev, RBN 2007 to 2012. |
| Playback clock | `requestAnimationFrame` loop | Tick-driven state | Studio. The clock runs only while the replay plays. | A `FrameAnimation` renders at display rate. A change while paused renders its own frame. |
| Ghost clock | Sampled at the player's frame time | Elapsed from the ghost's first stroke | The shared workout clock from 0 s (`race_gap::ghost_frame`) | ADR 0034. A fix to port back to rowplay. |
| Race gap in seconds | Difference of elapsed times | The same | The time since the leader was at the trailer's distance (`race_gap::race_gap_seconds`) | ADR 0034. A fix to port back to rowplay. |
| Start and finish | Playback from the first row to the last | The same | A standing start from rest at 0 s and a finish glide of 6 s (`travel`) | ADR 0034. |
| Rows | Each row is the catch of one cycle | The same | Each row of a log of strokes is the end of a drive (the end of a crank turn on the BikeErg) and holds `round(Δt · spm / 60)` strokes (`stroke_model`) | ADR 0035. |
| Rests | None in the port of `engine.ts` | None in the port of `ReplayState` | The clock has the rests in it, the figures hold there, the rival rests with the player, and the scene glides to a stop (`rests`, `scene`) | ADR 0036. |
| Rival's sport | `areComparable`: sport, axis, band | The same | `race::Race` takes a rival of the same sport only | The scene draws one sport. The axis rule stays in `comparability`. |
| Verdict time | `frame.t >= duration - 0.05` | From the target crossing | Web (`hud::race_finished`) | |
| `sample_at`, non-finite `t` | `NaN` | Zero frame | Studio | |
| Frame watts and heart rate | `f64` lerp | Integer | Web | |
| Finish on distance | Last sample | Interpolated crossing | Studio | Sparse traces decide wrongly. |
| Rival parsers | No bounds | 25 MiB, 200,000 samples, DOCTYPE refused | Studio. The `csv` crate reads the CSV, `quick-xml` reads the TCX and `fitparser` decodes the FIT, with its header and data CRCs. The TCX probe reads UTF-8 and Latin-1. Watts stay `f64`. | Security invariant. |
| Constant-pace watts | RowErg basis | By sport | By sport (`constant_pace_strokes`) | The fixture uses the BikeErg divisor. |
| Speed presets | 0.5, 1, 2, 4, 8 | Same factors | 0.5, 1, 1.5, 2, 4 | 1.5× is more useful for review than 8×. |
| Quality budgets | Counts and browser fields | Portable budgets | Studio budgets with the web wake and spray counts | Browser fields have no Qt meaning. |
| `PerfGovernor` spikes | Samples up to 250 ms | — | Clamps at 3× budget. A step down must gain 10 %, or it rolls back and locks. | Stalls that a tier change cannot cure. |
| Rower rig phase | Seat `0.26 − 0.44·pelvisTravel`, sweep on `armDraw`, roll on `bladeWater` | Inverted, roll on feather | Web | The chain of Studio moves the athlete backward. |
| BikeErg phase | Pedals `−(r·cos, r·sin)`, wheel radius 0.31 | Pedals π away, 0.335 | The pedal axles, the crank length (0.165 m) and the wheel radius (0.335 m) are the markers of `bike.glb` | A track bicycle with real dimensions. |
| Oar rotation order | `qy(yaw) ⊗ qz(roll)` | `qz(roll) ⊗ qy(yaw)` | Web | The order of Studio scales the handle lift by `cos(yaw)`. |
| Surge in a stroke | ±0.48 m (RowErg), 1.45 m (SkiErg), authored | The same | The equation of motion (`surge`), at the scale of the course | ADR 0033. |
| Hull roll and pitch | A sine on a free clock, no pitch | — | Seeded noise over the strokes; the pitch follows the centre of mass | ADR 0033. |
| Hull roll, buried blades | `rollDamp = 1 − 0.8·bladeWater` | None | Web (`course::BURIED_BLADE_ROLL_DAMPING`) | |
| Opposite unit vectors | Half turn if `dot + 1 < EPSILON` | — | `glam`'s `DQuat::from_rotation_arc`: half turn if `dot < −(1 − 2ε)` (`wrist.rs`) | The web check gave the identity for some opposite pairs, where `dot + 1` is one ULP of 1. |
| Shortest-arc dead zone | None | None | `glam`'s `DQuat::from_rotation_arc` gives the identity if `dot > 1 − 2ε` (below 3e-8 rad) | The rounding level of `f64`. The pole, the wrist rest and the hand channel all use it. |

### Athlete and equipment

[athlete.md](athlete.md), [athlete-motion.md](athlete-motion.md) and
[hero-fit.md](hero-fit.md) give the measurements.

| Area | Web | Studio | Rust | Reason |
| --- | --- | --- | --- | --- |
| Athlete | Vendored hero pack | Converted pack | `rowplay-athlete.glb`, modelled on a CC0 base. Only bone names and hierarchy are from the web. | ADR 0021. |
| Athlete motion | Three clips, bent by IK passes | Procedural rig pose | RowErg and BikeErg: `rowplay_geometry::body`, no clips, each step a function of the step. | ADR 0022. The clips do not fit this body. |
| SkiErg pose | `renderer3dSkiAvatar.ts`, planted tip | — | `BodySolver::pose_stroke`: reference strokes from published double poling, with an IK layer | No prior art. Rust samples the clips. Qt does not play them. |
| Trunk | Attitudes for pelvis, torso, girdle, neck, head | One `torsoLean` | Web. The spine takes half of the pelvis-to-torso turn. | The athlete has two spine joints. |
| Elbow pole | — | `[0.65, −0.22, −0.70]` | `[0.80, −0.10, −0.60]` | ADR 0022. The pole of Studio put the RowErg wrist out of range. |
| RowErg oar solve | `placeArms` on a procedural hand frame, with `reachCorrections` | — | `BodySolver::pose` solves the yaw with the athlete's arm | Owner decision. The port orients the hand from the skeleton it draws. |
| RowErg grip lever | Inboard only | — | Inboard and the 0.04 m drop (`grip_lever`) | Without the drop, the hands were 12.7 mm off. |
| RowErg reach at tangency | Pins to the nearest point | — | C¹ ramp (`ease_tangency`) | The pin gave a 53 mm step at the finish. |
| RowErg tilt relief | Not guarded | — | Fades with the forearm's share in the palm plane (`tilt_guard`) | The wrist stepped 28 mm near the palm normal. |
| BikeErg elbow | Elbow below the shoulder | — | The pole turns toward the drop axis until the ulnar deviation is in range (`bike_arm_pole`) | Owner decision. The fixed pole was out of range on each step. |
| Digit flesh | 0.9 mm for all digits | — | One value for each digit and station, from the GLB (`StationFlesh`) | The web value put the skin 8 to 15 mm into the grips. |
| Grip surfaces | Cylinders of 23, 16 and 18 mm | — | Measured on the drawn grips (`GripSurfaces::measure`) | The application draws its own grips. |
| SkiErg thumb | Opposed 1.75 rad | — | Derived, wrapped across the front of the grip (`solve_thumb_wrap`) | The web value points the thumb to the tip. The thumb rests near the index and middle backs, not seated. |
| RowErg thumb | Opposed 0.3 rad | — | Derived, on the end face | The web value keeps the longer thumb off the end. |
| SkiErg pole length | 1.37 m | — | 85 % of stature to the strap (`ski_equipment::POLE_LENGTH`) | FIS measure. Owner decision. |
| SkiErg pole mesh | V3 leaves, grip 0.042 m down | Y-long fit, 0.075 m | `ski-pole.glb`, `+Z`, the web fit | The leaves stay at the pole root, not scaled. |
| Rowing shell and sculls | V3 open-U shell, spoon blade | Converted V3 | `rowing-shell.glb`, modelled in Blender with its own names | ADR 0016. |
| Rower rig | Span 1.76, grip 0.66 from the pin, leaf at 1.82 | Web numbers | Real single scull: `row_equipment::{OARLOCK, SCULL_INBOARD, SCULL_LENGTH, BLADE_OFFSET}`. `rower_oar_roll` puts the blade at its depth and its clearance. The pins and the stroke fit published catch and finish angles. | Owner decision (ADR 0017). Published rig ranges. |
| Rower cockpit | Carriage at 0.29, hips at 0.38, oarlock at 0.51 | Web numbers | `row_equipment::{SEAT_TOP, SEAT_ABOVE_HEELS}`, `anchors::ROW_SEAT_CARRIAGE`, `pose::geometry::{ROW_PELVIS, ROW_FOOT}` | Owner decision. The web seat put the athlete into the pad. Open mismatches are tracked in #259. |
| Seat vertical cue | The moving group follows it | — | `seat_y` is 0 | The cue lifted the wheels off the rails. |
| Recovery blade height | About 0.5 m | — | Cap at 0.09 m (`rower_blade_height`) | Kleshnev's 8 to 10 cm. The web height put the handles in the lap. |
| Left blade | Same leaf and roll on each side | The same | Reflected leaf, roll sign −1 (`BLADE_LEAF_SCALES`, `BLADE_ROLL_SIGNS`) | A hatchet blade has a hand. |
| Blade roll product | In the oar group | — | QML does `oarQuat ⊗ qx(sign · roll)`. | The only product that QML does. |
| Hull wet band | None | None | Vertex-colour masks | ADR 0016. |

### Replay scene and assets

| Area | Web | Studio | Rust | Reason |
| --- | --- | --- | --- | --- |
| Asset load | `GLTFLoader` at run time | USDZ | `balsam` components in each build | ADR 0008. QML cannot address a `RuntimeLoader` scene. |
| Venues | Procedural builder at run time | Own port | Baked GLB and contract, vendored | ADR 0005, ADR 0020. |
| Venue instancing | `InstancedMesh` | — | One archetype mesh, transforms and tints in the contract, one `FileInstancing` table for each group | `balsam` drops `EXT_mesh_gpu_instancing`. |
| Instance tint | `scatterTint` | — | `build.rs` scales the material by the largest tint channel | Qt cannot multiply above 1. |
| Venue textures | Texture `repeat` | — | `repeat` baked into the UVs, bindings in the contract | Qt textures have no UV transform. |
| Venue materials | `themed()` at each scheme change | — | The walk keeps the two colours and re-tints | No reload. |
| Venue palette | `VENUES_*`, `themed()` | Venue plans | Data from `palette.rs`, not `Theme.qml` | `Theme.qml` is the shell palette. |
| Role materials | Built at load | SceneKit materials | 15 static `PrincipledMaterial`s, checked by `validateMaterials` | A material without an owner disappears. |
| Equipment copies | `clone()` or `InstancedMesh` | One model each | Two `Rigs` components, primary and mirror | A JS-assigned `InstanceList` did not render there. |
| Leaf transforms | JS or shader | Swift | Rust packs them into the frame | All replay maths is in Rust. |
| Frame | One property write for each channel | JSON `ReplayFrame` | One `Vec<f32>` of 255 floats | One bridge call for each frame. |
| Light rig | Hemisphere, key, fills, rim | Sun and fill | Key light and the sky. BikeErg: the light of the hall is baked into the vertex colours of the velodrome. An almost vertical key light from the roof lights the track, the infield and the riders. The hall probe lights the athletes and the equipment. The lamps are emissive. | The sky gives the ambient light (ADR 0004). In the BikeErg hall, a `ReflectionProbe` gives it to the athletes and the equipment from the hall in its baked light and the lamps (ADR 0016, ADR 0029). |
| Sky | Vertex colours changed in place | — | Rowing: `RowingSky.qml`. SkiErg: `SkiSky.qml`, with the sun in the direction of the key light. BikeErg: no sky. The background is the colour of the hall's haze, and `hallProbe` in `ReplayScene.qml` lights the athletes and the equipment. | ADR 0016. `ProceduralSkyTextureData` costs a prefilter on the CPU at each change. A `SkyMaterial` filters on the GPU. |
| Fog | `THREE.Fog` from the venue contract (`fog`, `fogNear`, `fogFar`) | — | Qt depth `Fog` in the horizon colour of the sky. Rowing: 10 m to 1,800 m. SkiErg: 110 m to 1,100 m, at each tier, thus the summits show. BikeErg: 72 m to 165 m (`velodrome::FOG_NEAR`, `velodrome::FOG_FAR`) in a faint warm grey, at each tier. | ADR 0016. The SkiErg fog of the web (74 m to 205 m) has its own colour. The BikeErg fog of the web is blue-grey; the hall's haze is warm grey. |
| Sun angles | — | — | Pinned f32 constants in `palette.rs` | `atan2f` differs by one ULP between platforms. |
| Shadows | Orthographic envelopes, normal bias | — | Three cascades (two splits) to 60 m, bias 0.05, 32-bit map, PCF16 | Qt defaults assume a scene 100 times larger. |
| Shadow roles | Flags on some meshes | — | `venue_caster_rank`, `venue_receives`, `venue_qml` (build.rs writes the roles into the generated QML) | A Qt `Model` casts and receives by default. |
| Camera | Near 0.1, far 500, QA cameras | Own camera | Web chase camera for the SkiErg. The BikeErg and the rower have their own rigs (`camera::rig`): the rower and the pair of rowers have a 20° lens from the stern quarter. The lateral direction is the normal of the course route. Far 3000 (`camera::CLIP_FAR`), because the rowing course is 2 km long. No QA cameras. | The QA cameras are for the web capture harness only. |
| Rowing land and plants | Flat banks, ridge bands | Own port | `rowing-environment.glb`, instance tables, cards for the far plants | ADR 0016. The plants are four species of the bank, a shrub and reeds. |
| SkiErg hills and snowbanks | Instanced foothills, peaks, snowcaps and snowbanks | Own port | `ski-environment.glb`: one terrain mesh and one snowdrift mesh for each tier | ADR 0016. |
| SkiErg forest | Instanced pines, pine trunks and broadleaves | Own port | `ski-environment.glb`: three conifer variants, drawn from `instances/ski-forest-*.xml`; ridge cards from `impostors.py` | ADR 0016. |
| Reed wind | — | — | The `wind` shape key of the reeds, a morph target. Four instanced groups with their own weight (`write_reed_groups`, `RowingEnvironment.qml`). | The clock stops while the replay is paused and when reduce motion is on. Not a `CustomMaterial` (docs/qt-bridges-notes.md). |
| Rowing structures | Venue builder | Own port | `rowing-dressing.glb`: boathouse, landing, finish tower, clubhouse, start bridge and tower, aligner's hut, footbridge, jetty, boardwalk, stand and numbered boards | ADR 0016. The rules of World Rowing give the positions (`tools/blender/rowing-venue.md`). |
| SkiErg structures | Venue builder | Own port | `ski-dressing.glb`: timing arch, three pavilions, terrace, eight floodlights | ADR 0016. The web positions stay. The arch's legs stand outside the course. |
| BikeErg hall | Venue builder | — | `velodrome.glb`: the bowl of seats, the vault and its trusses, the catwalk and its floodlights, two scoreboards, the infield | ADR 0029. A modelled hall with baked light, not the web venue. |
| Rowing water | Flat surface, painted overlays | — | Fixed normal map. From Medium up, a mirror view and a dark body. Wet bank band. | ADR 0016. No scroll and no speed term. |
| Cockpit water | — | — | `RowingWater.qml` leaves the cockpits open. `RowingWaterWell.qml` is below the rival's keel. | No water surface in the hull. |
| Wake length | Newest n stamps, one each 0.18 m | Bounded history | Qt particles with a life span for n alive, 20 s maximum | Qt particles live by time. |
| Wake fade | `√f · f · 0.22` | By index | Linear from 0.45. Snow trail from 0.30. | Qt fades linearly. The water is lighter. |
| Wake after a seek | Empty | Reset | `water::wake_trail` lays the trail | Owner decision. |
| Wake start | Lane point, 4.15 m back | The same | Below the hull's stern, on the water (`HULL_STERN`, `sternOnLane`) | The hull moves on the water (ADR 0037), and the wake is on the water. |
| Spray start | Fixed side offset | The same | Below each blade leaf or pole basket | The blade can meet the water elsewhere. |
| Drive mist | Own droplets, 35 % chance, 55 % pool rule | — | The catch emitter at 21 a second (`mist_active`) | One emitter. Owner decision. |
| Spray shape | — | — | Streaks: a `TrailEmitter3D` puts discs behind each droplet | A droplet in flight reads as a line. Not `LineParticle3D` (docs/qt-bridges-notes.md). |
| Spray effort | Scales with intensity | Seeded | Not scaled. Qt random draws. | Less data from Rust. |
| Effects on pause | Stay | — | Run 1 s, then the particle system unloads | A paused replay must be idle. |

### Shell

| Area | Web | Studio | Rust and QML | Reason |
| --- | --- | --- | --- | --- |
| Catalogues | `locales/*.ts` | Not localised | Qt `.ts` with web ids, `%1` placeholders and numerus forms | The web has no plural rules. Its pairs `<id>` and `<id>_one` are one message here, with the number of forms that its language has. |
| Settings text | Web ids | English labels | Nearest web key for each Studio label | The catalogue has web keys and the supplement only. |
| Connected state | Log out button | Text rows | Web | No web key for "Connected". |
| Unit picker | Metric only | "Metric", "Imperial" | `km`, `mi` | No web key for the words. |
| Time-zone picker | Grouped `<select>` | Date-picker sheet | Filter field and `ComboBox` (`timezone_matches`), no groups | The pop-up has no section headers. |
| Date range | Native date inputs | `DatePicker` | Text day keys. The placeholder shows the format, and a refused field shows its mistake. | Qt Quick Controls has no date picker. |
| Sync failure | — | Status text | `sync.failed`, the error and `sync.retry` | The error alone gave no retry. |
| Window | Tab title | "RowPlay Studio", 1000×680 | `rowplay`, 480×480 minimum, scaled with the text | The width classes go down to 480 px. |
| Width classes | One column, mobile drawer | Split view | M3 size classes. Below 840 px the sidebar is a drawer. | ADR 0013. |
| Shortcuts | Browser | Cmd+1, Cmd+R, Cmd+, | `QKeySequence.StandardKey` where Qt has one | ADR 0013. Each OS keeps its chords. |
| Access keys | None | None | Alt+letter on Windows and Linux (`Tr.m`) | ADR 0019. The buttons of the screens have none (tracked in #104). |
| Way to the dashboard | Header navigation | Sidebar | The second button of the toolbar, on each platform. | macOS has no application menu in the toolbar. |
| Application menu | Header navigation | Native menu bar | macOS: native roles. Windows, Linux: a toolbar menu with About. | The About dialog has the log folder. |
| macOS Settings title | — | SwiftUI `Settings` | Own translation of Qt's "Preferences..." (`macos_app_menu.rs`) | Qt catalogues have the old wording. |
| Icons | lucide SVG | SF Symbols | SF Symbols, Segoe Fluent, or SVG on Linux (`Glyphs.iconName`) | ADR 0015. |
| Logout confirmation | None | Dialog | Dialog with `settings.deleteConfirm`, platform button order | The text says what the log out deletes. |
| Sport filter | Tab bar | Segmented picker | `ComboBox` | ADR 0015. The native styles draw no tab bar. |
| Colours | daisyUI themes | System colours | System palette, fitted to contrast floors (`fitContrast`) | ADR 0015. |
| Typography | SF Pro Rounded | SF Pro Rounded | System font, `tnum`, a text floor | SF Pro is Apple only. |
| Start selection | — | Default demo workout | Studio | The gate captures use it. |
| Sidebar dates | "Mar 5, 2026" in each row | "5 Mar 26" | "Mar 5, 2026" in the heading of the day. A row shows the time of day. | The heading has the date. A row under a different day, from the home time zone, also shows its date. |
| Day sections | Flat list | Flat list | Sections by local day | Desktop behaviour. |
| Sport badge | SVG icons | SF Symbols | Own glyphs (`Glyphs.qml`) | No new asset. |
| "Challenge" tile | None | Tile | None | No web key. |
| PB labels | "2k", "Half", "Full" | "Marathon" | Web | |
| Pace chart x axis | Date scale | Date scale | Index axis with Rust date labels | Qt Graphs has no date axis with text ticks. |
| Splits table | `index + 1`, `—` for rest rows, heart rate at the end | 0-based, rest rows as work rows | Web numbers and rest rows. Studio rate and heart-rate values. | `heartRate.average` falls back to `hr`. |
| Stroke charts | Four gauges and charts | Pace and power | Pace, power, rate, heart rate. Heart rate draws the first segment without a gap. | |
| Replay availability | Replays from splits | Stroke data necessary | Studio (`nav.rs`) | |
| Replay transport | Card below the canvas | Bar below the scene | HUD on the scene, hidden after 3 s of play | ADR 0013. |
| Replay route | Site header, back link | Sidebar stays | No sidebar. Back returns to the workout. | The destination of Studio. |
| Settings over the replay | Separate route | Separate window | Settings closes the replay first | A settings change reloads the library. |
| Reduce motion | OS preference | Toggle and OS preference | `Settings.reduceReplayMotion` toggle only | Qt does not give the OS preference. |
| Race verdict | Text from templates | Swift format | Rust gives data. QML fills the web template. Session rivals only. | The template has locale text. |
| Race gap | Pill, hidden at the finish | "Ahead", "Behind", "Level" | Web words and numbers, plain text, shown at the finish | ADR 0013. |
| Version | None | — | `Settings.appVersion` | A bug report must identify the build. |
| Help text, athlete | Clip athlete with fallbacks | — | Own paragraph in six catalogues | ADR 0022. No screen shows the text. |
