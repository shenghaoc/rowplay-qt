// SPDX-License-Identifier: GPL-3.0-or-later
// The replay scene: the sky, the key light, the venue, the equipment and the
// athlete as balsam components (ADR 0008), the chase camera and the HUD (ADR
// 0013). One `onFrameChanged` applies the flat frame bundle, thus each rendered
// frame crosses the bridge one time.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick3D
import QtQuick3D.Helpers
import RowPlay
import RowPlay.Replay
import RowPlay.ReplayAssets

Item {
    id: replayRoot

    // The race verdict of the HUD, for the gate walk's log.
    readonly property alias verdictLine: verdictLabel.text

    // True when Qt Quick renders through QRhi. On the software path (the
    // offscreen platform, `QT_QUICK_BACKEND=software`) the View3D draws
    // nothing, thus the checks of the drawn scene are skipped. The gate test
    // classifies the run from the log line.
    readonly property int graphicsApi: GraphicsInfo.api
    readonly property bool quick3dFunctional: rhiBased(graphicsApi)
    property bool quick3dReported: false
    function rhiBased(api) {
        return [GraphicsInfo.OpenGL, GraphicsInfo.Direct3D11, GraphicsInfo.Direct3D12,
                GraphicsInfo.Vulkan, GraphicsInfo.Metal, GraphicsInfo.Null].indexOf(api) >= 0
    }
    // The handler reads the API itself, because it can run before
    // `quick3dFunctional` updates.
    onGraphicsApiChanged: reportQuick3d()
    Component.onCompleted: reportQuick3d()
    function reportQuick3d() {
        if (graphicsApi === GraphicsInfo.Unknown || quick3dReported)
            return
        quick3dReported = true
        if (rhiBased(graphicsApi))
            console.log("replay 3D: functional (GraphicsInfo.api " + graphicsApi + ")")
        else
            console.log("replay 3D checks skipped: Qt Quick 3D not functional on this platform"
                        + " (GraphicsInfo.api " + graphicsApi + ")")
    }

    readonly property var fl: Replay.frameLayout
    readonly property var el: Replay.equipmentLayout
    // Read one time: each `Replay.meshRoles` access converts the full JSON map
    // through the bridge (approximately 115 ms for each scene walk in a debug
    // build).
    readonly property var meshRoles: Replay.meshRoles
    readonly property string sportPrefix: [
        "equipment:row:", "equipment:ski:", "equipment:bike:",
    ][Replay.sportIndex]

    // The 19 bones of the frame as joint names, in frame order (index 0 =
    // Hips).
    readonly property var semanticBones: Replay.boneNames

    property var jointNodes: []
    // The deformation targets (ADR 0025): the shoulder half-angle helpers, left
    // then right, and the morph targets of the corrective shapes in frame
    // order.
    property var shoulderHalfNodes: []
    property var correctiveTargets: []
    property var ghostShoulderHalfNodes: []
    property var ghostCorrectiveTargets: []
    property var seatNode: null
    property var boatNode: null          // boat-assembly (single instance)
    property var hullNode: null          // the boat's hull Model: the wake starts at its stern
    // The groups of the bicycle (bike.rs), by node name.
    property var bikeNodes: ({})
    property var ghostBikeNodes: ({})
    property var oarRigNode: null        // primary (right) oar
    property var oarRigMirror: null      // mirror (left) oar
    // The blade and pole leaves, keyed "right" and "left".
    property var bladeNodes: ({})
    property var poleShaftNodes: ({})
    property var poleGripNodes: ({})
    property var poleBasketNodes: ({})
    property var anchorsByTemplate: ({})
    property var mirrorByTemplate: ({})
    property var ghostJointNodes: []
    property var ghostSeatNode: null
    property var ghostOarRigNode: null
    property var ghostOarRigMirror: null
    property var ghostBladeNodes: ({})
    property var ghostHullNode: null
    function gateWaterReport() { return waterEffects.gateReport() }
    property var ghostPoleShaftNodes: ({})
    property var ghostGripNodes: ({})
    property var ghostBasketNodes: ({})
    // Gate hook: the live athlete and its equipment do not cast a shadow
    // (GateHarness.qml). The venue casts as before, thus the difference from the
    // capture of before is the shadow of the athlete and the equipment only.
    // The `shadowCasts` of the live athlete and equipment are bound to it.
    property bool athleteShadowSuppressed: false
    // Gate hook: the instanced draws of the shown venue variant hidden
    // (GateHarness.qml).
    property bool venueInstancesSuppressed: false
    property var venueSuppressedModels: []
    onVenueInstancesSuppressedChanged: {
        if (venueInstancesSuppressed) {
            let item = shownVenue()
            let groups = item ? item.venueGroups : ({})
            let hidden = []
            for (let name in groups) {
                let model = groups[name].model
                if (model.visible) {
                    model.visible = false
                    hidden.push(model)
                }
            }
            venueSuppressedModels = hidden
            console.log("replay venue instanced draws hidden:", hidden.length)
        } else {
            for (let j = 0; j < venueSuppressedModels.length; ++j)
                venueSuppressedModels[j].visible = true
            venueSuppressedModels = []
        }
    }
    property string clockText: ""
    property string totalText: ""
    property string distanceText: ""
    property string paceText: ""
    property string rateText: ""
    property string wattsText: ""
    property string heartText: ""

    // Gate probe: the rendered bounds of the gap label and the chips.
    function gateGapLayoutFits() {
        function inside(item) {
            var at = item.mapToItem(hud, 0, 0)
            var fits = at.x >= Theme.spacingLarge - 1 && at.y >= Theme.spacingLarge - 1
                && at.x + item.width <= hud.width - Theme.spacingLarge + 1
                && at.y + item.height <= hud.height - Theme.spacingLarge + 1
            if (!fits)
                console.log("gate gap bounds:", at.x, at.y, item.width, item.height,
                            "HUD", hud.width, hud.height, "margin", Theme.spacingLarge)
            return fits
        }
        var gap = inlineGap.visible ? inlineGap : compactGap
        if (!gap.visible || !inside(gap) || gap.contentWidth > gap.width + 1
                || gap.contentHeight > gap.height + 1) {
            console.log("gate gap text:", gap.visible, gap.contentWidth, gap.contentHeight,
                        "allocated", gap.width, gap.height)
            return false
        }
        // This demo has the four gauges, thus a missing chip cannot pass.
        for (let i = 0; i < metricChips.count; ++i) {
            let chip = metricChips.itemAt(i)
            if (!chip || !chip.visible || !inside(chip)
                    || chip.implicitWidth > chip.width + 1) {
                console.log("gate metric chip:", i, chip ? chip.implicitWidth : -1,
                            "allocated", chip ? chip.width : -1)
                return false
            }
            let at = chip.mapToItem(hud, 0, 0)
            let gapAt = gap.mapToItem(hud, 0, 0)
            if (at.x < gapAt.x + gap.width && at.x + chip.width > gapAt.x
                    && at.y < gapAt.y + gap.height && at.y + chip.height > gapAt.y)
                return false
        }
        return metricChips.count === 4
    }

    // Gate hook: each blade leaf as rendered (quaternions as x, y, z, w) and
    // the frame values that `placeLeaf7` used, for the blade-roll check. `p` is
    // the leaf's scene position with the hull roll.
    // The reflection roles of the BikeErg scene for the gate. Each model of
    // the four hall tiers, the BikeErg dressing, the track, the athletes and
    // the equipment must receive the light of the hall probe. Each visible
    // model that moves (below `courseNode` and `ghostCourseNode`) must not be
    // in its cube.
    // Returns `receivers=N movers=N faults=N`, then up to eight faults.
    function gateReflectionReport() {
        var faults = []
        var counts = { receivers: 0, movers: 0 }
        function walk(node, path, receives, moves) {
            if (!node || (moves && !node.visible)) return
            if (node.receivesReflections !== undefined) {
                let name = path + "/" + (node.objectName || "?")
                if (receives) {
                    counts.receivers += 1
                    if (!node.receivesReflections) faults.push(name + " does not receive")
                }
                if (moves) {
                    counts.movers += 1
                    if (node.castsReflections) faults.push(name + " casts")
                }
            }
            var children = node.children
            for (let i = 0; children && i < children.length; ++i)
                walk(children[i], path, receives, moves)
        }
        var hall = [venueBikeLow, venueBikeMedium, venueBikeHigh, venueBikeUltra]
        for (let tier = 0; tier < hall.length; ++tier)
            walk(hall[tier], "venue" + tier, true, false)
        walk(bikeDressing, "dressing", true, false)
        walk(bikeCourse, "track", true, false)
        var receivers = { athlete: athlete, rigs: rigs, rigsMirror: rigsMirror,
                          ghostAthlete: ghostAthlete, ghostRigs: ghostRigs,
                          ghostRigsMirror: ghostRigsMirror }
        for (let key in receivers)
            walk(receivers[key], key, true, false)
        walk(courseNode, "live", false, true)
        walk(ghostCourseNode, "ghost", false, true)
        return "receivers=" + counts.receivers + " movers=" + counts.movers
                + " faults=" + faults.length
                + (faults.length > 0 ? " " + faults.slice(0, 8).join(", ") : "")
    }

    function gateBladeReport() {
        var parts = []
        function report(tag, node, f, at, sign) {
            if (!node || !f || f.length < fl.length)
                return
            var q = node.rotation
            var s = node.scale
            var p = node.scenePosition
            parts.push(tag + " q=" + [q.x, q.y, q.z, q.scalar].join(",")
                       + " s=" + [s.x, s.y, s.z].join(",")
                       + " frame=" + [f[at + 3], f[at + 4], f[at + 5], f[at + 6]].join(",")
                       + " roll=" + f[fl.bladeRollDeg] + " sign=" + sign
                       + " p=" + [p.x, p.y, p.z].join(","))
        }
        var f = Replay.poseFrame
        report("left", bladeNodes["left"], f, fl.bladeLeft, el.bladeRollSigns[0])
        report("right", bladeNodes["right"], f, fl.bladeRight, el.bladeRollSigns[1])
        if (Replay.hasGhost) {
            let gf = Replay.ghostFrame
            report("ghost-left", ghostBladeNodes["left"], gf, fl.bladeLeft, el.bladeRollSigns[0])
            report("ghost-right", ghostBladeNodes["right"], gf, fl.bladeRight, el.bladeRollSigns[1])
        }
        return parts.join("; ")
    }

    function gateSpeedFocusTracksSelection() {
        var original = Replay.speedIndex
        var next = original === 0 ? 1 : 0
        var oldChoice = speedRepeater.itemAt(original) as ToolButton
        var nextChoice = speedRepeater.itemAt(next) as ToolButton
        if (!oldChoice || !nextChoice)
            return false
        oldChoice.forceActiveFocus(Qt.TabFocusReason)
        Replay.setSpeedIndex(next)
        var followsShortcut = nextChoice.activeFocus && nextChoice.checked
        Replay.setSpeedIndex(original)
        return followsShortcut && oldChoice.activeFocus && oldChoice.checked
    }

    // The mirror image for the water (ADR 0016): the rowing scene from the
    // camera mirrored in the water plane, at half size, from the Medium tier
    // up. Only the water samples it (RowingWater.qml). Layer 1 is only in the
    // scene's view: the water, its particles and the shadow key light. Layer 2
    // is only in this view: the key light without a shadow.
    View3D {
        id: mirrorView
        readonly property bool wanted: Replay.sportIndex === 0 && Replay.effectiveQuality > 0
                                       && replayRoot.shows("mirror")
        visible: false
        width: sceneView.width / 2
        height: sceneView.height / 2
        importScene: sceneView.scene
        camera: mirrorCamera
        environment: SceneEnvironment {
            backgroundMode: SceneEnvironment.SkyMaterial
            // Its own sky: on OpenGL, a `SkyMaterial` shared by two views is
            // drawn incorrectly in one of them (docs/qt-bridges-notes.md).
            skyMaterial: RowingSky { radianceMapSize: 256 }
            fog: haze
            // Linear, thus the scene's view tonemaps this light one time, with
            // the water.
            tonemapMode: SceneEnvironment.TonemapModeLinear
            antialiasingMode: SceneEnvironment.NoAA
        }
        // Rust gives the pose (`camera::mirror_view`). The near plane of the
        // projection is the water, thus nothing below the surface is drawn.
        renderStats.extendedDataCollectionEnabled: replayRoot.gateRenderStats
        readonly property var pose: wanted ? Replay.mirrorCamera : null
        onPoseChanged: {
            var m = mirrorView.pose
            if (!m || m.length < 22) return
            mirrorCamera.position = Qt.vector3d(m[0], m[1], m[2])
            mirrorCamera.lookAt(Qt.vector3d(m[3], m[4], m[5]))
            mirrorCamera.projection = Qt.matrix4x4(m[6], m[7], m[8], m[9], m[10], m[11], m[12], m[13],
                                                   m[14], m[15], m[16], m[17], m[18], m[19], m[20], m[21])
        }
        CustomCamera {
            id: mirrorCamera
            layers: ContentLayer.Layer0 | ContentLayer.Layer2
        }
    }
    View3D {
        id: sceneView
        anchors.fill: parent

        readonly property var ts: Replay.tierSettings
        readonly property int msaa: ts ? ts.msaaSamples : 4
        // The clock of the reed sway, in seconds. It advances only during
        // playback and stops when reduce motion is on.
        property real windTime: 0

        // Quick 3D collects the shader and pipeline totals of the trace, and
        // the vertex counts of the gate, only with the extended data on.
        renderStats.extendedDataCollectionEnabled: Settings.replayTrace
                                                   || replayRoot.gateRenderStats

        environment: ExtendedSceneEnvironment {
            id: sceneEnvironment
            // The BikeErg hall has a roof and no sky. Its one open side shows
            // the colour of the haze, which is also the clear colour of the
            // hall probe.
            backgroundMode: Replay.sportIndex === 2 ? SceneEnvironment.Color
                                                    : SceneEnvironment.SkyMaterial
            clearColor: Replay.hallHaze
            skyMaterial: [rowingSky, skiSky, null][Replay.sportIndex] || null
            antialiasingMode: sceneView.msaa > 0 ? SceneEnvironment.MSAA
                                              : SceneEnvironment.NoAA
            antialiasingQuality: sceneView.msaa >= 4 ? SceneEnvironment.High
                                                 : SceneEnvironment.Medium
            tonemapMode: SceneEnvironment.TonemapModeFilmic
            exposure: 1.0
            // Specular anti-aliasing stops the sparkle on the riggers of
            // the rower. `tier.rs` sets it.
            specularAAEnabled: sceneView.ts ? sceneView.ts.specularAa : false
            // Dithering removes the bands of the sky gradient in the 8-bit
            // output.
            ditheringEnabled: true
            // No light probe: one with a `SkyMaterial` prevents the draw of
            // the background, also with no image in it (Qt 6.12.1). The sky
            // cube lights the RowErg and the SkiErg, and `hallProbe` lights
            // the BikeErg.
            fog: Fog {
                id: haze
                readonly property bool ski: Replay.sportIndex === 1
                readonly property bool hall: Replay.sportIndex === 2
                enabled: true
                depthEnabled: true
                // Rowing: the haze starts at the boat. The far bank, 240 m to
                // 300 m away, merges into the horizon.
                // SkiErg: the haze starts beyond the forest at the course.
                // The foothills, to 250 m, stay clear. The range, to 640 m
                // from the centre, fades but does not merge into the sky.
                // The same at each tier.
                // BikeErg: the fog depths of the venue contract, a faint warm
                // grey. The track is at most approximately 90 m from the
                // camera, and the curve keeps it, the rider and the ghost
                // clear. The far walls and the roof fade. The same at each
                // tier.
                depthNear: hall ? sceneView.bikeVenue.venueFogNear : ski ? 110 : 10
                depthFar: hall ? sceneView.bikeVenue.venueFogFar : ski ? 1100 : 700
                depthCurve: hall ? 1.5 : 0.6
                density: hall ? 0.35 : ski ? 0.8 : 0.75
                color: hall ? Replay.hallHaze : ski ? Replay.skyColors.horizon : RowingStyle.fog
            }
        }

        // The sky (ADR 0016). The rowing venue uses `RowingSky` and the SkiErg
        // venue `SkiSky`. The BikeErg hall has no sky.
        RowingSky { id: rowingSky }
        SkiSky { id: skiSky; toSun: sceneView.sunOffset.minus(sunTarget.position) }

        // The hall probe (ADR 0016): the BikeErg hall lights itself. The probe
        // renders the hall into a cube from the centre of the track, and Qt
        // filters the cube. Each model in the box with `receivesReflections`
        // takes its diffuse, specular and clearcoat light from the cube, in
        // place of image-based lighting. The lamps and the skylights have an
        // emission (build.rs, `venue_qml::style_venue`), thus they are light sources of the
        // cube, with the surfaces in the key light and the clear colour.
        //
        // - The box is the hall: build.rs calculates it from the wall bays
        //   and the roof shell of the venue (`VenuePackage::hall_box`), 61.5 m
        //   from the centre and 0 m to 13.7 m high. The probe is at its
        //   centre. `parallaxCorrection` puts each reflection on that box, not
        //   at an infinite distance.
        // - The athletes and the equipment have `castsReflections: false`
        //   (build.rs), thus the cube does not contain them.
        // - `FirstFrame` with `IndividualFaces` renders and filters one face
        //   for each scheduled update (`rhiRenderReflectionMap`, Qt 6.12.1),
        //   not six faces in six frames. The filter of a face reads all six
        //   faces. Thus `hallProbeStep` schedules 12 updates, one in each
        //   frame: the second turn filters each face from a complete cube.
        // The BikeErg venue of the effective tier: its hall box and its fog.
        readonly property var bikeVenue: [venueBikeLow, venueBikeMedium, venueBikeHigh,
                                           venueBikeUltra][Math.max(0, Math.min(3, Replay.effectiveQuality))]
        ReflectionProbe {
            id: hallProbe
            visible: Replay.sportIndex === 2
            readonly property vector3d hallMin: sceneView.bikeVenue.venueHallMin
            readonly property vector3d hallMax: sceneView.bikeVenue.venueHallMax
            position: hallMin.plus(hallMax).times(0.5)
            boxSize: hallMax.minus(hallMin)
            parallaxCorrection: true
            refreshMode: ReflectionProbe.FirstFrame
            timeSlicing: ReflectionProbe.IndividualFaces
            // `TierSettings.hall_probe_size`: 128, 256, 256 and 512 pixels.
            quality: {
                var size = sceneView.ts ? sceneView.ts.hallProbeSize : 256
                return size >= 512 ? ReflectionProbe.Medium
                     : size >= 256 ? ReflectionProbe.Low : ReflectionProbe.VeryLow
            }
            clearColor: Replay.hallHaze
        }
        // The updates that the probe must still get, and 1 for the frame that
        // shows the complete cube. 0: the hall has its light.
        property int hallProbePending: 0
        readonly property int hallProbeFaces: 12
        // The time of the last step and the longest frame of a refresh, in ms,
        // for the trace.
        property real hallProbeStamp: 0
        property real hallProbeLongest: 0
        // Each input of the cube: the sport, the tier (the venue variant), the
        // colour scheme, the load state and the size of the cube.
        readonly property string hallProbeKey:
            Replay.sportIndex + "/" + Replay.effectiveQuality + "/" + Replay.schemeDark
            + "/" + Replay.loadState + "/" + hallProbe.quality
        onHallProbeKeyChanged: refreshHallProbe()
        function refreshHallProbe() {
            if (Replay.sportIndex !== 2 || Replay.loadState !== "ready"
                    || !replayRoot.quick3dFunctional) {
                sceneView.hallProbePending = 0
                return
            }
            replayRoot.trace("hall.probe", "refresh key=" + sceneView.hallProbeKey)
            sceneView.hallProbePending = sceneView.hallProbeFaces + 1
            sceneView.hallProbeStamp = 0
            sceneView.hallProbeLongest = 0
            sceneView.update()
        }
        // Runs one time for each frame of the window, before the frame's
        // synchronization. Thus each `scheduleUpdate` gets its own frame.
        function hallProbeStep() {
            // A hidden View3D is not synchronized, and would lose the update.
            if (!replayRoot.visible || sceneView.hallProbePending <= 0) return
            if (Settings.replayTrace) {
                let now = Date.now()
                if (sceneView.hallProbeStamp > 0)
                    sceneView.hallProbeLongest = Math.max(sceneView.hallProbeLongest,
                                                      now - sceneView.hallProbeStamp)
                sceneView.hallProbeStamp = now
            }
            sceneView.hallProbePending -= 1
            if (sceneView.hallProbePending > 0) {
                hallProbe.scheduleUpdate()
                sceneView.update()
            } else {
                replayRoot.trace("hall.probe", "complete faces=" + sceneView.hallProbeFaces
                                 + " longest=" + sceneView.hallProbeLongest + "ms")
            }
        }
        Connections {
            target: sceneView.hallProbePending > 0 ? replayRoot.Window.window : null
            function onAfterAnimating() { sceneView.hallProbeStep() }
        }

        PerspectiveCamera {
            id: camera
            // `camera::CLIP_NEAR` and `CLIP_FAR`, which the mirror view also
            // uses.
            clipNear: 0.1
            clipFar: 1000
            // Layer 1 is only in this view (see `mirrorView`).
            layers: ContentLayer.Layer0 | ContentLayer.Layer1
        }

        // The key light shines from `sunOffset` at `sunTarget`. `SkiSky` draws
        // its sun in the same direction.
        readonly property vector3d sunOffset: Qt.vector3d(Replay.sunOffset[0], Replay.sunOffset[1],
                                                          Replay.sunOffset[2])
        Node { id: sunTarget; y: Replay.shadowTargetHeight }
        // The BikeErg key light is the light of the hall's roof, almost
        // vertical (`palette::sun_offset`). Its brightness is balanced
        // against the emissive lamps (ADR 0016).
        readonly property real hallKeyBrightness: 1.15
        LookAtNode {
            position: sceneView.sunOffset
            target: sunTarget
            // The same light without the shadow, which saves a shadow pass. The
            // layers of a camera also select its lights.
            DirectionalLight {
                visible: mirrorView.wanted
                layers: ContentLayer.Layer2
                color: keyLight.color
                brightness: keyLight.brightness
            }
            DirectionalLight {
                id: keyLight
                layers: ContentLayer.Layer1
                color: Replay.sportIndex === 0 ? RowingStyle.key : Replay.skySun
                brightness: [RowingStyle.keyBrightness, 1.2, sceneView.hallKeyBrightness][Replay.sportIndex]
                castsShadow: replayRoot.shows("shadows")
                             && (sceneView.ts ? sceneView.ts.shadows : true)
                // 1024 at High, 2048 at Ultra (`TierSettings.shadow_map_size`).
                // Each `benchShadows` member is a setting that the bench
                // replaces (`ROWPLAY_BENCH_SHADOWS`).
                shadowMapQuality: replayRoot.benchShadows.map ??
                                  (sceneView.ts && sceneView.ts.shadowMapSize >= 2048
                                   ? Light.ShadowMapQualityVeryHigh
                                   : Light.ShadowMapQualityHigh)
                shadowFactor: 80
                // A bias of 0.05 m with a 32-bit depth map and 16 PCF samples
                // removes the acne on the athlete. A bias of 0.1 m makes the
                // rower's shadow too thin for the gate's shadow check.
                shadowBias: 0.05
                use32BitShadowmap: replayRoot.benchShadows.depth32 ?? true
                softShadowQuality: replayRoot.benchShadows.soft ?? Light.PCF16
                pcfFactor: 0.05
                shadowMapFar: replayRoot.benchShadows.far ?? 60
                csmNumSplits: replayRoot.benchShadows.splits ?? 2
            }
        }

        // The snow beyond the SkiErg venue. It is below the venue's apron
        // (-0.005). The course is SkiCourse.
        Model {
            visible: Replay.sportIndex === 1 && replayRoot.shows("course")
            source: "#Rectangle"; y: -0.02; scale: Qt.vector3d(60, 60, 1)
            eulerRotation.x: -90; receivesShadows: true; castsShadows: false
            materials: PrincipledMaterial { baseColor: Replay.groundColor; roughness: 0.9 }
        }

        RowingWater {
            id: rowingWater
            visible: Replay.sportIndex === 0 && replayRoot.shows("water")
            tier: Replay.effectiveQuality
            cockpit: Replay.loadState !== "error" ? rigGroup : null
            rival: Replay.hasGhost && Replay.loadState !== "error" ? ghostRigGroup : null
            layers: ContentLayer.Layer1
            mirror: mirrorView.wanted ? mirrorView : null
            viewSize: Qt.vector2d(sceneView.width * Screen.devicePixelRatio,
                                  sceneView.height * Screen.devicePixelRatio)
        }
        RowingCourse {
            visible: Replay.sportIndex === 0 && Replay.loadState !== "error"
                     && replayRoot.shows("course")
        }
        SkiCourse {
            visible: Replay.sportIndex === 1 && Replay.loadState !== "error"
                     && replayRoot.shows("course")
            tier: Replay.effectiveQuality
        }
        BikeCourse {
            id: bikeCourse
            visible: Replay.sportIndex === 2 && Replay.loadState !== "error"
                     && replayRoot.shows("course")
            tier: Replay.effectiveQuality
        }
        // The foothills, the range and the snowdrifts beyond the baked venue.
        SkiEnvironment {
            visible: Replay.sportIndex === 1 && Replay.loadState !== "error"
                     && replayRoot.shows("environment")
            tier: Replay.effectiveQuality
        }
        // The SkiErg structures and floodlights. They replace the arch, the
        // pavilions, the terrace and the floodlights of the baked venue.
        SkiDressing {
            visible: Replay.sportIndex === 1 && Replay.loadState !== "error"
                     && replayRoot.shows("dressing")
            tier: Replay.effectiveQuality
        }
        // The BikeErg structures. They replace the stands, the finish gantry,
        // the scoreboard and the roof trusses of the baked venue.
        BikeDressing {
            id: bikeDressing
            visible: Replay.sportIndex === 2 && Replay.loadState !== "error"
                     && replayRoot.shows("dressing")
            tier: Replay.effectiveQuality
        }
        // The banks, the woodland and the far bank of the rowing course.
        RowingEnvironment {
            visible: Replay.sportIndex === 0 && Replay.loadState !== "error"
                     && replayRoot.shows("environment")
            tier: Replay.effectiveQuality
            windTime: sceneView.windTime
        }
        // The course dressing: the structures and the island.
        RowingDressing {
            visible: Replay.sportIndex === 0 && Replay.loadState !== "error"
                     && replayRoot.shows("dressing")
            tier: Replay.effectiveQuality
        }
        PrincipledMaterial {
            id: rowingPaint
            baseColor: RowingStyle.hull
            roughness: 0.3
            clearcoatAmount: Replay.effectiveQuality === 0 ? 0.3 : 0.7
            clearcoatRoughnessAmount: 0.18
        }
        PrincipledMaterial {
            id: rowingCarbon
            baseColor: RowingStyle.carbon
            roughness: 0.4
            clearcoatAmount: 0.35
            clearcoatRoughnessAmount: 0.25
            // The wet band of the hull: vertex colours scale the roughness
            // (red) and the clearcoat roughness (green). Qt 6.11 enables masks
            // only for meshes with the attribute.
            vertexColorsMaskEnabled: true
            vertexColorRedMask: PrincipledMaterial.RoughnessMask
            vertexColorGreenMask: PrincipledMaterial.ClearcoatRoughnessAmountMask
        }
        // The bicycle: ambientCG maps in the space of each part, from
        // Medium up (ADR 0028). The frame keeps the paint of the rider.
        PrincipledMaterial {
            id: bikeCarbon
            baseColor: Theme.replayEquipmentDark
            roughness: 0.35
        }
        MapMaterial {
            id: bikeRubber; set: "rubber004"; resolution: "512"; tint: Theme.replayEquipmentRubber; tileSize: 0.04; bump: 0.7; dryRoughness: 0.9
            maps: Replay.effectiveQuality >= 1; meshSpace: true; occlusion: 0.0; roughFloor: 0.0
            drySpecular: 1.0; nearDistance: 6; farDistance: 30; farDetail: 0.3
        }
        PrincipledMaterial {
            id: bikeMetal
            baseColor: Theme.replayEquipmentMetal
            metalness: 0.9
            roughness: 0.3
        }
        MapMaterial {
            id: bikeSaddle; set: "leather037"; resolution: "512"; tint: Theme.replayEquipmentDark; tileSize: 0.05; bump: 0.7; dryRoughness: 0.6
            maps: Replay.effectiveQuality >= 1; meshSpace: true; occlusion: 0.0; roughFloor: 0.0
            drySpecular: 1.0; nearDistance: 6; farDistance: 30; farDetail: 0.3
        }
        MapMaterial {
            id: bikeTape; set: "leather037"; resolution: "512"; tint: Theme.replayEquipmentGrip; tileSize: 0.03; bump: 0.9; dryRoughness: 0.85
            maps: Replay.effectiveQuality >= 1; meshSpace: true; occlusion: 0.0; roughFloor: 0.0
            drySpecular: 1.0; nearDistance: 6; farDistance: 30; farDetail: 0.3
        }
        PrincipledMaterial {
            id: rowingMetal
            baseColor: RowingStyle.metal
            metalness: 0.9
            roughness: 0.32
        }
        PrincipledMaterial {
            id: rowingBlade
            baseColor: RowingStyle.blade
            roughness: 0.34
            clearcoatAmount: 0.4
        }
        // The top deck of a ski: the colours of its graphic (ski-equipment.md)
        // multiply the paint of the athlete, thus the shoulders, the tip and
        // the tail are dark lacquer.
        PrincipledMaterial {
            id: skiDeck
            baseColor: Replay.livePaint
            vertexColorsEnabled: true
            metalness: 0.05
            roughness: 0.3
        }
        // The left blade is the right blade reflected in its own z, because a
        // hatchet blade has a handedness. The reflection reverses the winding,
        // thus this copy culls front faces. Do not make it double-sided, which
        // flips its normals.
        PrincipledMaterial {
            id: rowingPaintMirror
            baseColor: rowingPaint.baseColor
            roughness: rowingPaint.roughness
            clearcoatAmount: rowingPaint.clearcoatAmount
            clearcoatRoughnessAmount: rowingPaint.clearcoatRoughnessAmount
            cullMode: Material.FrontFaceCulling
        }

        // The 8 baked venue variants of the SkiErg and the BikeErg, in course
        // space (y-up, metres). The rower has none: the authored rowing
        // assets draw its whole scene. All are static instances, because a dynamically created
        // balsam component is not reliably in the renderable scene
        // (docs/qt-bridges-notes.md). Only the variant of the sport and
        // effective tier is visible, thus a governor step changes the venue
        // without a reload. build.rs writes the shadow roles, the
        // instancing and the materials into each variant. The scene sets
        // only the scheme, the bench's casters and the tier's normal maps.
        Node {
            id: venueRoot
            visible: replayRoot.shows("venue")

            VenueSkiLow {
                id: venueSkiLow
                visible: Replay.loadState !== "error" && Replay.sportIndex === 1
                         && Replay.effectiveQuality === 0
                venueDark: Replay.schemeDark
                venueCasters: replayRoot.venueCasters
                venueNormalMaps: replayRoot.venueNormalMaps
            }
            VenueSkiMedium {
                id: venueSkiMedium
                visible: Replay.loadState !== "error" && Replay.sportIndex === 1
                         && Replay.effectiveQuality === 1
                venueDark: Replay.schemeDark
                venueCasters: replayRoot.venueCasters
                venueNormalMaps: replayRoot.venueNormalMaps
            }
            VenueSkiHigh {
                id: venueSkiHigh
                visible: Replay.loadState !== "error" && Replay.sportIndex === 1
                         && Replay.effectiveQuality === 2
                venueDark: Replay.schemeDark
                venueCasters: replayRoot.venueCasters
                venueNormalMaps: replayRoot.venueNormalMaps
            }
            VenueSkiUltra {
                id: venueSkiUltra
                visible: Replay.loadState !== "error" && Replay.sportIndex === 1
                         && Replay.effectiveQuality === 3
                venueDark: Replay.schemeDark
                venueCasters: replayRoot.venueCasters
                venueNormalMaps: replayRoot.venueNormalMaps
            }
            VenueBikeLow {
                id: venueBikeLow
                visible: Replay.loadState !== "error" && Replay.sportIndex === 2
                         && Replay.effectiveQuality === 0
                venueDark: Replay.schemeDark
                venueCasters: replayRoot.venueCasters
                venueNormalMaps: replayRoot.venueNormalMaps
            }
            VenueBikeMedium {
                id: venueBikeMedium
                visible: Replay.loadState !== "error" && Replay.sportIndex === 2
                         && Replay.effectiveQuality === 1
                venueDark: Replay.schemeDark
                venueCasters: replayRoot.venueCasters
                venueNormalMaps: replayRoot.venueNormalMaps
            }
            VenueBikeHigh {
                id: venueBikeHigh
                visible: Replay.loadState !== "error" && Replay.sportIndex === 2
                         && Replay.effectiveQuality === 2
                venueDark: Replay.schemeDark
                venueCasters: replayRoot.venueCasters
                venueNormalMaps: replayRoot.venueNormalMaps
            }
            VenueBikeUltra {
                id: venueBikeUltra
                visible: Replay.loadState !== "error" && Replay.sportIndex === 2
                         && Replay.effectiveQuality === 3
                venueDark: Replay.schemeDark
                venueCasters: replayRoot.venueCasters
                venueNormalMaps: replayRoot.venueNormalMaps
            }
        }

        Node {
            id: courseNode
            Node {
                id: rigGroup

                // The shadow roles (build.rs binds each Model to them): the
                // live equipment only casts, the live athlete casts and
                // receives, and the ghost does neither. The gate can stop
                // the live casting (`athleteShadowSuppressed`). The SkiPole
                // keeps Qt's default, both.
                Rigs {
                    id: rigs
                    visible: Replay.loadState !== "error"
                    shadowCasts: !replayRoot.athleteShadowSuppressed
                    shadowReceives: false

                    // The values copy `MaterialRole::spec()`
                    // (`validateMaterials`).
                    PrincipledMaterial { id: matEquipmentPainted; baseColor: Replay.livePaint; metalness: 0.05; roughness: 0.35 }
                    PrincipledMaterial { id: matEquipmentDark; baseColor: Theme.replayEquipmentDark; metalness: 0.2; roughness: 0.5 }
                    PrincipledMaterial { id: matEquipmentLight; baseColor: Theme.replayEquipmentLight; metalness: 0.1; roughness: 0.4 }
                    PrincipledMaterial { id: matEquipmentMetal; baseColor: Theme.replayEquipmentMetal; metalness: 0.9; roughness: 0.25 }
                    PrincipledMaterial { id: matEquipmentRubber; baseColor: Theme.replayEquipmentRubber; metalness: 0.0; roughness: 0.9 }
                    PrincipledMaterial { id: matEquipmentGrip; baseColor: Theme.replayEquipmentGrip; metalness: 0.0; roughness: 0.85 }
                    PrincipledMaterial { id: matEquipmentTrim; baseColor: Theme.replayEquipmentTrim; metalness: 0.3; roughness: 0.4 }
                }

                // The mirror-side copy shows only the multi-instance templates
                // (left oar, left ski, second wheel).
                Rigs {
                    id: rigsMirror
                    visible: Replay.loadState !== "error"
                    shadowCasts: !replayRoot.athleteShadowSuppressed
                    shadowReceives: false
                }

                // The authored shell and sculls, with the names and roles of
                // the V3 rowing nodes (rowing_shell.rs). The walk hides the V3
                // nodes. The mirror copy gives the left oar and blade.
                RowingRig {
                    id: rowingRig
                    visible: Replay.loadState !== "error"
                    shadowCasts: !replayRoot.athleteShadowSuppressed
                    shadowReceives: false
                }
                RowingRig {
                    id: rowingRigMirror
                    visible: Replay.loadState !== "error"
                    shadowCasts: !replayRoot.athleteShadowSuppressed
                    shadowReceives: false
                }

                // The authored SkiErg pole, with the names and roles of the V3
                // pole leaves (ski_pole.rs). The mirror copy is the left pole.
                SkiPole {
                    id: skiPole
                    visible: Replay.loadState !== "error"
                }
                SkiPole {
                    id: skiPoleMirror
                    visible: Replay.loadState !== "error"
                }

                // The track bicycle (bike.rs). `walkBike` gives it its
                // materials, and `applyBike` moves its groups.
                BikeRig {
                    id: bikeRig
                    visible: Replay.sportIndex === 2 && Replay.loadState !== "error"
                    shadowCasts: !replayRoot.athleteShadowSuppressed
                    shadowReceives: false
                }

                // The athlete's materials keep their authored PBR values
                // (build.rs binds them). The palette gives their colours,
                // and the sport gives the outfit (ADR 0026).
                Athlete {
                    id: athlete
                    skinColor: Theme.replaySkin
                    fabricColor: Theme.replayFabric
                    shortsColor: Theme.replayShorts
                    footwearColor: Theme.replayFootwear
                    hairColor: Theme.replayHair
                    trimColor: Theme.replayTrim
                    eyeColor: Theme.replayEye
                    faceDetailColor: Theme.replayFaceDetail
                    sport: Replay.sportIndex
                    shadowCasts: !replayRoot.athleteShadowSuppressed
                    lodBias: replayRoot.gateAthleteFull ? 0 : replayRoot.athleteLodBias
                    visible: Replay.loadState !== "error"
                             && replayRoot.shows("athlete")
                }
            }
        }

        Node {
            id: ghostCourseNode
            visible: Replay.hasGhost && replayRoot.shows("ghost")
            Node {
                id: ghostRigGroup
                Rigs {
                    id: ghostRigs
                    visible: Replay.hasGhost && Replay.loadState !== "error"
                    shadowCasts: false
                    shadowReceives: false

                    // The ghost equipment has 45 % opacity
                    // (`materialSpecs.ghostOpacity`).
                    PrincipledMaterial { id: gMatPainted; baseColor: Replay.ghostPaint; metalness: 0.05; roughness: 0.35; opacity: 0.45; alphaMode: PrincipledMaterial.Blend }
                    PrincipledMaterial { id: gMatDark; baseColor: Theme.replayEquipmentDark; metalness: 0.2; roughness: 0.5; opacity: 0.45; alphaMode: PrincipledMaterial.Blend }
                    PrincipledMaterial { id: gMatLight; baseColor: Theme.replayEquipmentLight; metalness: 0.1; roughness: 0.4; opacity: 0.45; alphaMode: PrincipledMaterial.Blend }
                    PrincipledMaterial { id: gMatMetal; baseColor: Theme.replayEquipmentMetal; metalness: 0.9; roughness: 0.25; opacity: 0.45; alphaMode: PrincipledMaterial.Blend }
                    PrincipledMaterial { id: gMatRubber; baseColor: Theme.replayEquipmentRubber; metalness: 0.0; roughness: 0.9; opacity: 0.45; alphaMode: PrincipledMaterial.Blend }
                    PrincipledMaterial { id: gMatGrip; baseColor: Theme.replayEquipmentGrip; metalness: 0.0; roughness: 0.85; opacity: 0.45; alphaMode: PrincipledMaterial.Blend }
                    PrincipledMaterial { id: gMatTrimEq; baseColor: Theme.replayEquipmentTrim; metalness: 0.3; roughness: 0.4; opacity: 0.45; alphaMode: PrincipledMaterial.Blend }
                }
                Rigs {
                    id: ghostRigsMirror
                    visible: Replay.hasGhost && Replay.loadState !== "error"
                    shadowCasts: false
                    shadowReceives: false
                }
                RowingRig {
                    id: ghostRowingRig
                    visible: Replay.hasGhost && Replay.loadState !== "error"
                    shadowCasts: false
                    shadowReceives: false
                }
                RowingRig {
                    id: ghostRowingRigMirror
                    visible: Replay.hasGhost && Replay.loadState !== "error"
                    shadowCasts: false
                    shadowReceives: false
                    // The mirrored winding of the left ghost blade (see
                    // `walkRigs`).
                    PrincipledMaterial { id: gMatPaintedMirror; baseColor: Replay.ghostPaint; metalness: 0.05; roughness: 0.35; opacity: 0.45; alphaMode: PrincipledMaterial.Blend; cullMode: Material.FrontFaceCulling }
                }
                SkiPole {
                    id: ghostSkiPole
                    visible: Replay.hasGhost && Replay.loadState !== "error"
                }
                SkiPole {
                    id: ghostSkiPoleMirror
                    visible: Replay.hasGhost && Replay.loadState !== "error"
                }
                BikeRig {
                    id: ghostBikeRig
                    visible: Replay.sportIndex === 2 && Replay.hasGhost
                             && Replay.loadState !== "error"
                    shadowCasts: false
                    shadowReceives: false
                }
                // The water below the rival's open cockpit.
                RowingWaterWell {
                    visible: Replay.sportIndex === 0 && Replay.loadState !== "error"
                             && replayRoot.shows("water")
                    water: rowingWater
                }
                // The ghost athlete: an opaque body, with the shorts and trim
                // at 45 %.
                Athlete {
                    id: ghostAthlete
                    skinColor: Theme.replaySkin
                    fabricColor: Theme.replayFabric
                    shortsColor: Theme.replayShorts
                    footwearColor: Theme.replayFootwear
                    hairColor: Theme.replayHair
                    trimColor: Theme.replayTrim
                    eyeColor: Theme.replayEye
                    faceDetailColor: Theme.replayFaceDetail
                    sport: Replay.sportIndex
                    ghost: true
                    shadowCasts: false
                    shadowReceives: false
                    lodBias: replayRoot.gateGhostFull ? 0 : replayRoot.athleteLodBias
                    visible: Replay.hasGhost && Replay.loadState !== "error"
                             && replayRoot.shows("athlete")
                }
            }
        }

        // The wake, the catch spray and the drive mist: Qt Quick 3D Particles
        // on the lane nodes.
        WaterEffects {
            id: waterEffects
            // Not in the mirror image for the water (ADR 0016).
            layers: ContentLayer.Layer1
            liveLane: courseNode
            ghostLane: ghostCourseNode
            liveRig: rigGroup
            ghostRig: ghostRigGroup
            liveHull: replayRoot.hullNode
            ghostHull: replayRoot.ghostHullNode
            quick3dFunctional: replayRoot.quick3dFunctional
        }

        // Calls `Replay.tick` only during playback or a settle. On macOS a
        // running `FrameAnimation` makes the window render at the display rate.
        // With Xvfb and llvmpipe it triggers only on frames from other causes,
        // thus the settle requests each frame from the View3D.
        FrameAnimation {
            running: replayRoot.visible && Replay.hasWorkout
                     && Replay.loadState === "ready"
                     && (Replay.playing || replayRoot.settleFrames > 0)
            onTriggered: {
                Replay.tick(frameTime)
                if (Replay.playing) {
                    if (!Replay.reduceMotion)
                        sceneView.windTime += frameTime
                    // The governor gets the cost of the Quick 3D render pass
                    // during playback only.
                    Replay.sampleRenderTime(sceneView.renderStats.frameTime)
                } else if (replayRoot.settleFrames > 0) {
                    replayRoot.settleFrames -= 1
                    if (replayRoot.settleFrames > 0) {
                        sceneView.update()
                    } else if (replayRoot.benchCounting) {
                        replayRoot.benchReport()
                    }
                }
                // The bench measures the steady scene: it starts after the
                // hall probe has its cube. The `bike-switch` case measures
                // the frames after a switch of the colour scheme.
                if (replayRoot.benchSwitchesLeft > 0) {
                    replayRoot.benchSwitchSample(frameTime * 1000, sceneView.renderStats.frameTime,
                                                 sceneView.renderStats.lastCompletedGpuTime)
                } else if (replayRoot.benchCollecting && !replayRoot.benchCounting
                           && replayRoot.lightingReady) {
                    replayRoot.benchSample(sceneView.renderStats.frameTime)
                    if (replayRoot.benchWarmup <= 0) {
                        replayRoot.benchWallSample(frameTime * 1000)
                        replayRoot.benchGpuTimes.push(sceneView.renderStats.lastCompletedGpuTime)
                    }
                }
            }
        }

        Component.onCompleted: {
            replayRoot.trace("sceneView.create")
            sceneView.refreshHallProbe()
            replayRoot.setupScene()
        }
    }

    // The HUD hit areas: each control accepts touch in `minimumTarget` px in
    // each direction. The mask extends out of the control, and `reachX` limits
    // the horizontal reach. Qt 6.11 tests the item's rectangle, enlarged by the
    // largest margin of its pointer handlers, before the mask
    // (`QQuickDeliveryAgentPrivate::eventTargets`). Thus each control also has
    // a passive `HitMargin`.
    readonly property real minimumTarget: 40
    component HitMargin: HoverHandler {
        required property real minimum
        margin: Math.max(0, (minimum - Math.min(parent.width, parent.height)) / 2)
    }
    component HitArea: QtObject {
        required property Item target
        required property real minimum
        property real reachX: Infinity
        function contains(point: point) : bool {
            const dx = Math.min(reachX, Math.max(0, (minimum - target.width) / 2))
            const dy = Math.max(0, (minimum - target.height) / 2)
            return point.x >= -dx && point.x <= target.width + dx
                && point.y >= -dy && point.y <= target.height + dy
        }
    }

    // The transport HUD (ADR 0013, ADR 0015). The controls are the style's. The
    // panel, the times, the chips and the verdict are our content. The HUD is
    // opaque, because text on a translucent HUD has less than AA contrast above
    // dark parts of the sceneView. Rust renders all text (`Replay.hudText`).
    Rectangle {
        id: hud

        visible: Replay.hasWorkout && opacity > 0
        opacity: replayRoot.hudShown ? 1 : 0
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Theme.spacingXLarge
        width: Math.min(Theme.px(760), parent.width - 2 * Theme.spacingXLarge)
        height: hudColumn.implicitHeight + 2 * Theme.spacingLarge
        radius: Theme.radiusLarge
        color: Theme.overlayBackground
        border.width: Theme.outlineWidth
        border.color: Theme.highContrast ? Theme.controlBorder : Theme.separator

        Behavior on opacity {
            NumberAnimation {
                duration: Theme.durationMedium
                easing.type: Easing.BezierSpline
                easing.bezierCurve: Theme.easingStandard
            }
        }

        // `parts[0]` is win, lose or tie.
        readonly property var verdictParts: Replay.verdictText.split("|")
        readonly property bool compactGap: Theme.widthClass(replayRoot.width) === Theme.widthCompact
        // `parts[0]` is ahead or behind, `parts[1]` the metres and `parts[2]`
        // the seconds with their unit.
        readonly property string gapLabel: {
            var parts = Replay.gapText.split("|")
            if (parts.length !== 3)
                return ""
            if (parts[0] === "ahead")
                return Tr.t("replay.ahead", { m: parts[1] }) + " (" + parts[2] + ")"
            if (parts[0] === "behind")
                return Tr.t("replay.behind", { m: parts[1] }) + " (" + parts[2] + ")"
            return ""
        }

        ColumnLayout {
            id: hudColumn
            anchors.fill: parent
            anchors.margins: Theme.spacingLarge
            spacing: Theme.spacingMedium

            // The minimum height keeps the hit areas in their row.
            RowLayout {
                Layout.fillWidth: true
                Layout.minimumHeight: replayRoot.minimumTarget
                spacing: Theme.spacingMedium

                CommandButton {
                    id: playButton
                    glyph: Replay.playing ? "pause" : "play"
                    text: Replay.playing ? Tr.t("replay.pause") : Tr.t("replay.play")
                    shortcutText: Tr.keys(playShortcut)
                    icon.width: Theme.px(18)
                    icon.height: Theme.px(18)
                    containmentMask: HitArea {
                        target: playButton
                        minimum: replayRoot.minimumTarget
                    }
                    HitMargin {
                        minimum: replayRoot.minimumTarget
                    }
                    onClicked: Replay.toggle()
                }

                Label {
                    Layout.minimumWidth: implicitWidth
                    text: replayRoot.clockText
                    font: Theme.tabularBody
                    color: Theme.textPrimary
                    Accessible.name: text
                }

                // The HUD's own scrubber (ADR 0015): the macOS style's slider
                // draws its track 243 grey on the HUD's 244 grey. The hit area
                // extends up and down only.
                AppSlider {
                    id: seekSlider
                    Layout.fillWidth: true
                    Layout.minimumWidth: Theme.px(64)
                    from: 0
                    to: 1
                    value: Replay.progress
                    containmentMask: HitArea {
                        target: seekSlider
                        minimum: replayRoot.minimumTarget
                        reachX: 0
                    }
                    HitMargin {
                        minimum: replayRoot.minimumTarget
                    }
                    onMoved: Replay.seek(value)
                    Accessible.name: Tr.t("replay.seekSlider")
                }

                Label {
                    Layout.minimumWidth: implicitWidth
                    text: replayRoot.totalText
                    font: Theme.tabularBody
                    color: Theme.textSecondary
                    Accessible.name: text
                }
                Label {
                    Layout.leftMargin: Theme.spacingSmall
                    Layout.minimumWidth: implicitWidth
                    text: replayRoot.distanceText
                    font: Theme.tabularBody
                    color: Theme.metricDistance
                    Accessible.name: text
                }
            }

            // The speed is adjacent to the chips, or above them when the two do
            // not fit. The change back waits for spare space, which prevents
            // oscillation.
            GridLayout {
                id: hudLower

                property bool needsStack: false
                readonly property bool stacked: hud.compactGap || needsStack
                readonly property real needed: speedControl.implicitWidth + columnSpacing
                                               + chipRow.implicitWidth
                // The HUD's width, not the row's: side by side, the row is
                // never narrower than `needed`.
                readonly property real room: hudColumn.width

                function restack() {
                    if (room <= 0) {
                        return
                    }
                    if (!needsStack && needed > room) {
                        needsStack = true
                    } else if (needsStack && needed + Theme.px(24) < room) {
                        needsStack = false
                    }
                }
                onRoomChanged: restack()
                onNeededChanged: restack()

                Layout.fillWidth: true
                columns: stacked ? 1 : 2
                columnSpacing: Theme.spacingXLarge
                rowSpacing: Theme.spacingMedium

                // The speed: the style's tool buttons in an exclusive group.
                // The checked choice is the one tab stop. While it has focus,
                // the arrows and Space do not get to the window's shortcuts.
                RowLayout {
                    id: speedControl
                    property int focusedIndex: -1

                    // The widest label in bold, thus a speed change moves
                    // nothing.
                    readonly property real choiceWidth: {
                        var widest = replayRoot.minimumTarget
                        for (let i = 0; i < speedRepeater.count; ++i) {
                            let choice = speedRepeater.itemAt(i) as ToolButton
                            if (choice) {
                                widest = Math.max(widest, choice.implicitWidth,
                                                  Math.ceil(boldMetrics.advanceWidth(choice.text))
                                                  + choice.leftPadding + choice.rightPadding)
                            }
                        }
                        return widest
                    }

                    FontMetrics {
                        id: boldMetrics
                        font: {
                            var base = speedRepeater.count > 0 ? (speedRepeater.itemAt(0) as ToolButton).font
                                                               : Application.font
                            return Qt.font({ family: base.family, pixelSize: base.pixelSize,
                                             bold: true })
                        }
                    }

                    function select(index) {
                        if (index < 0 || index >= speedRepeater.count) {
                            return
                        }
                        Replay.setSpeedIndex(index)
                        speedRepeater.itemAt(index).forceActiveFocus(Qt.TabFocusReason)
                    }

                    // A global speed shortcut can change the checked choice
                    // while a different choice has keyboard focus.
                    Connections {
                        target: Replay
                        function onPlaybackChanged() {
                            if (speedControl.focusedIndex < 0
                                    || speedControl.focusedIndex === Replay.speedIndex)
                                return
                            var choice = speedRepeater.itemAt(Replay.speedIndex)
                            if (choice)
                                choice.forceActiveFocus(Qt.OtherFocusReason)
                        }
                    }

                    Layout.fillWidth: false
                    Layout.minimumHeight: replayRoot.minimumTarget
                    spacing: Theme.spacingXxSmall
                    Accessible.role: Accessible.Grouping
                    Accessible.name: Tr.t("replay.playbackSpeed")

                    ButtonGroup {
                        id: speedGroup
                    }

                    Repeater {
                        id: speedRepeater
                        model: Replay.speedLabels

                        ToolButton {
                            id: speedButton

                            required property string modelData
                            required property int index

                            Layout.preferredWidth: speedControl.choiceWidth
                            text: modelData
                            checkable: true
                            checked: index === Replay.speedIndex
                            ButtonGroup.group: speedGroup
                            focusPolicy: checked ? Qt.TabFocus : Qt.NoFocus
                            onActiveFocusChanged: {
                                if (activeFocus)
                                    speedControl.focusedIndex = index
                                else if (speedControl.focusedIndex === index)
                                    speedControl.focusedIndex = -1
                            }
                            // Up and down only: the choices are a few pixels
                            // apart.
                            containmentMask: HitArea {
                                target: speedButton
                                minimum: replayRoot.minimumTarget
                                reachX: 0
                            }
                            HitMargin {
                                minimum: replayRoot.minimumTarget
                            }
                            // Also bold: the checked wash of the Basic style
                            // has a contrast of only 1.4:1 in light and 1.05:1
                            // in dark.
                            font.bold: checked
                            Accessible.role: Accessible.RadioButton
                            Accessible.name: text
                            onClicked: Replay.setSpeedIndex(index)
                            Keys.onLeftPressed: speedControl.select(index - 1)
                            Keys.onRightPressed: speedControl.select(index + 1)
                            Keys.onShortcutOverride: function(event) {
                                if (event.modifiers === Qt.NoModifier
                                        && (event.key === Qt.Key_Left
                                            || event.key === Qt.Key_Right
                                            || event.key === Qt.Key_Space)) {
                                    event.accepted = true
                                }
                            }
                        }
                    }
                }

                // As tall as the speed, thus its items centre in the row.
                GridLayout {
                    id: chipRow
                    Layout.fillWidth: true
                    Layout.minimumHeight: hudLower.stacked
                                          ? 0
                                          : Math.max(speedControl.implicitHeight,
                                                     replayRoot.minimumTarget)
                    columns: hud.compactGap ? 2 : 6
                    columnSpacing: Theme.spacingXLarge
                    rowSpacing: Theme.spacingMedium

                    Item {
                        Layout.fillWidth: true
                        visible: !hudLower.stacked
                    }

                    // The metric chips: the caption names the metric, thus
                    // colour is not the only cue. The model is constant and
                    // each chip reads its value by index, thus a new frame does
                    // not rebuild the chips.
                    Repeater {
                        id: metricChips
                        model: [
                            { id: "replay.gPace", role: 3 },
                            { id: "replay.gRate", role: 6 },
                            { id: "replay.gPower", role: 4 },
                            { id: "replay.gHeart", role: 5 }
                        ]

                        ColumnLayout {
                            id: chip

                            required property var modelData
                            required property int index
                            readonly property string value: index === 0 ? replayRoot.paceText
                                                          : index === 1 ? replayRoot.rateText
                                                          : index === 2 ? replayRoot.wattsText
                                                          : replayRoot.heartText

                            visible: value.length > 0
                            spacing: 0
                            Accessible.name: Tr.t(modelData.id) + " " + value

                            Label {
                                text: Tr.t(chip.modelData.id)
                                font: Theme.compactLabel
                                color: Theme.textSecondary
                                Accessible.ignored: true
                            }
                            Label {
                                text: chip.value
                                font: Theme.tabularBody
                                color: Theme.metricColor(chip.modelData.role)
                                Accessible.ignored: true
                            }
                        }
                    }

                    Label {
                        id: inlineGap
                        visible: !hud.compactGap && Replay.hasGhost && hud.gapLabel.length > 0
                        text: hud.gapLabel
                        font: Theme.tabularBody
                        color: Theme.textPrimary
                        Accessible.name: text
                    }

                    Item {
                        Layout.fillWidth: true
                        visible: hudLower.stacked && !hud.compactGap
                    }
                }
            }

            // A long translation gets the full width of the compact HUD.
            Label {
                id: compactGap
                Layout.fillWidth: true
                visible: hud.compactGap && Replay.hasGhost && hud.gapLabel.length > 0
                text: hud.gapLabel
                font: Theme.tabularBody
                color: Theme.textPrimary
                wrapMode: Text.Wrap
                Accessible.name: text
            }

            // The race verdict. The words give the result, and the colour only
            // repeats it. The rival is always a past session, named by its date
            // and distance.
            Label {
                id: verdictLabel
                Layout.fillWidth: true
                visible: Replay.hasGhost && Replay.verdictText.length > 0
                text: {
                    var parts = hud.verdictParts
                    if (parts[0] === "win")
                        return Tr.t("replay.raceVerdictWinSession",
                            { seconds: parts[1], m: parts[2],
                              date: Replay.ghostDateText,
                              distance: Replay.ghostDistanceText })
                    if (parts[0] === "lose")
                        return Tr.t("replay.raceVerdictLoseSession",
                            { seconds: parts[1], m: parts[2],
                              date: Replay.ghostDateText,
                              distance: Replay.ghostDistanceText })
                    return Tr.t("replay.raceFinished")
                }
                font: Theme.bodyEmphasized
                color: hud.verdictParts[0] === "win" ? Theme.energeticGreen
                     : hud.verdictParts[0] === "lose" ? Theme.alertRed
                     : Theme.textPrimary
                wrapMode: Text.WordWrap
                horizontalAlignment: Text.AlignHCenter
                Accessible.name: text
            }
        }
    }

    // HUD auto-hide: during playback, the HUD and the pointer hide after 3 s
    // without pointer movement. The HUD does not hide while keyboard focus is
    // in it.
    property bool hudShown: true
    readonly property bool hudHasFocus: {
        var item = replayRoot.Window.activeFocusItem
        while (item) {
            if (item === hud) {
                return true
            }
            item = item.parent
        }
        return false
    }
    // Each change of this state wakes the HUD.
    readonly property bool hudMayHide: visible && Replay.playing && !hudHasFocus

    // `Timer.restart()` starts a stopped timer independently of a `running`
    // binding, thus only this function controls the countdown.
    function wakeHud() {
        hudShown = true
        if (hudMayHide) {
            hudTimer.restart()
        } else {
            hudTimer.stop()
        }
    }

    onHudMayHideChanged: wakeHud()

    Timer {
        id: hudTimer
        interval: 3000
        onTriggered: {
            if (replayRoot.hudMayHide) {
                replayRoot.hudShown = false
            }
        }
    }

    // Only a real pointer move wakes the HUD. While the scene animates, Qt
    // Quick delivers a synthetic hover event at the last pointer position after
    // each frame (`QQuickDeliveryAgentPrivate::flushFrameSynchronousEvents`).
    property point lastPointer: Qt.point(-1, -1)
    HoverHandler {
        cursorShape: replayRoot.hudShown ? Qt.ArrowCursor : Qt.BlankCursor
        onPointChanged: {
            const p = point.position
            if (Math.abs(p.x - replayRoot.lastPointer.x) >= 1
                    || Math.abs(p.y - replayRoot.lastPointer.y) >= 1) {
                replayRoot.lastPointer = Qt.point(p.x, p.y)
                replayRoot.wakeHud()
            }
        }
    }
    TapHandler {
        onTapped: replayRoot.wakeHud()
    }
    Connections {
        target: replayRoot.Window.window
        function onActiveFocusItemChanged() {
            if (replayRoot.visible) {
                replayRoot.wakeHud()
            }
        }
    }

    // The error and loading overlay, shown when no workout is loaded.
    Rectangle {
        visible: !Replay.hasWorkout
        anchors.centerIn: parent
        width: Math.min(Theme.px(420), parent.width - 2 * Theme.spacingXLarge)
        height: overlayColumn.implicitHeight + 2 * Theme.spacingXLarge
        radius: Theme.radiusLarge
        color: Theme.overlayBackground
        border.width: Theme.outlineWidth
        border.color: Theme.highContrast ? Theme.controlBorder : Theme.separator

        ColumnLayout {
            id: overlayColumn
            anchors.fill: parent
            anchors.margins: Theme.spacingXLarge
            spacing: Theme.spacingLarge

            Label {
                Layout.fillWidth: true
                visible: Replay.loadState !== "ready"
                text: Replay.loadState === "error"
                      ? Tr.t("replay.view3dError")
                        + (Replay.errorText.length > 0 ? " — " + Replay.errorText : "")
                      : Tr.t("replay.view3dLoading")
                font: Theme.body
                color: Replay.loadState === "error" ? Theme.alertRed : Theme.textSecondary
                wrapMode: Text.WordWrap
                horizontalAlignment: Text.AlignHCenter
                Accessible.name: text
            }
            // The same action and name as the toolbar's Back button.
            Button {
                Layout.alignment: Qt.AlignHCenter
                text: Tr.t("common.back")
                Accessible.name: text
                onClicked: Library.closeReplay()
            }
        }
    }

    // The keyboard shortcuts. Each one also wakes the HUD.
    Shortcut { id: playShortcut; enabled: replayRoot.visible && Replay.hasWorkout; sequence: "Space"; onActivated: { Replay.toggle(); replayRoot.wakeHud() } }
    Shortcut { enabled: replayRoot.visible && Replay.hasWorkout; sequence: "Left"; onActivated: { Replay.seekBy(-10); replayRoot.wakeHud() } }
    Shortcut { enabled: replayRoot.visible && Replay.hasWorkout; sequence: "Right"; onActivated: { Replay.seekBy(10); replayRoot.wakeHud() } }
    Shortcut { enabled: replayRoot.visible && Replay.hasWorkout; sequence: "Shift+Left"; onActivated: { Replay.seekBy(-30); replayRoot.wakeHud() } }
    Shortcut { enabled: replayRoot.visible && Replay.hasWorkout; sequence: "Shift+Right"; onActivated: { Replay.seekBy(30); replayRoot.wakeHud() } }
    Shortcut { enabled: replayRoot.visible && Replay.hasWorkout; sequence: "["; onActivated: { Replay.stepSpeed(-1); replayRoot.wakeHud() } }
    Shortcut { enabled: replayRoot.visible && Replay.hasWorkout; sequence: "]"; onActivated: { Replay.stepSpeed(1); replayRoot.wakeHud() } }
    Shortcut { enabled: replayRoot.visible && Replay.hasWorkout; sequences: ["Home", "0"]; onActivated: { Replay.seek(0); replayRoot.wakeHud() } }

    // Rendering on demand while paused. After a change, the tick animation runs
    // for `settleFrameCount` frames and requests a render for each, because
    // buffer uploads can take more than one frame.
    readonly property int settleFrameCount: 6
    // False while the hall probe of the BikeErg renders its cube. The gate
    // waits for it before a capture, and the bench before its samples.
    readonly property bool lightingReady: sceneView.hallProbePending === 0
    property int settleFrames: 0
    function settle() {
        if (!Replay.playing) {
            settleFrames = settleFrameCount
        }
    }
    // The replay pauses when the route closes.
    onVisibleChanged: {
        if (!visible) {
            Replay.pause()
        }
        trace("sceneView.visible", "value=" + visible)
        if (visible)
            traceFrames = 0
    }

    // The replay-entry trace (`ROWPLAY_REPLAY_TRACE`). The handler below logs
    // the first frames after the route shows, with the View3D statistics. `gen`
    // and `pipe` are totals in ms from startup: shader generation and pipeline
    // creation.
    //
    // Reads the sport at the call, because a binding is not yet updated in the
    // handlers of a sport switch.
    function traceSport() {
        return ["row", "ski", "bike"][Replay.sportIndex] || "unknown"
    }
    readonly property int traceFrameCount: 8
    property int traceFrames: traceFrameCount
    function trace(event, detail) {
        if (Settings.replayTrace)
            Settings.trace(event, detail === undefined ? "" : detail)
    }
    Connections {
        target: Settings.replayTrace ? replayRoot.Window.window : null
        function onFrameSwapped() {
            if (replayRoot.traceFrames >= replayRoot.traceFrameCount)
                return
            replayRoot.traceFrames += 1
            var stats = sceneView.renderStats
            replayRoot.trace("frame", "n=" + replayRoot.traceFrames
                             + " sport=" + replayRoot.traceSport()
                             + " sync=" + stats.syncTime
                             + " prep=" + stats.renderPrepareTime
                             + " render=" + stats.renderTime
                             + " gen=" + stats.materialGenerationTime
                             + " pipe=" + stats.pipelineCreationTime
                             + " pipelines=" + stats.pipelineCount
                             + " api=" + stats.graphicsApiName)
        }
    }

    Connections {
        target: Replay
        function onFrameChanged() {
            replayRoot.applyFrame()
            replayRoot.settle()
        }
        function onReplayChanged() {
            if (Replay.loadState === "ready") {
                replayRoot.applySceneRules()
                replayRoot.syncVenue()
            }
            replayRoot.settle()
        }
        function onPlaybackChanged() { replayRoot.settle() }
    }
    onWidthChanged: Replay.setViewport(width, height)
    onHeightChanged: Replay.setViewport(width, height)

    property var byRole: ({
        "athlete-skin": athlete.skinMaterial, "athlete-fabric": athlete.fabricMaterial,
        "athlete-hair": athlete.hairMaterial, "athlete-footwear": athlete.footwearMaterial,
        "athlete-shorts": athlete.shortsMaterial, "athlete-trim": athlete.trimMaterial,
        "athlete-eye": athlete.eyeMaterial, "athlete-face-detail": athlete.faceDetailMaterial,
        "equipment-painted": matEquipmentPainted, "equipment-dark": matEquipmentDark,
        "equipment-light": matEquipmentLight, "equipment-metal": matEquipmentMetal,
        "equipment-rubber": matEquipmentRubber, "equipment-grip": matEquipmentGrip,
        "equipment-trim": matEquipmentTrim,
    })
    // The material of each part of the bicycle, by the last word of its
    // node name. The frame has the paint of the rider.
    property var bikeParts: ({
        "paint": matEquipmentPainted,
        "tyre": bikeRubber,
        "fork": bikeCarbon, "rim": bikeCarbon, "seat-post": bikeCarbon, "body": bikeCarbon,
        "saddle": bikeSaddle, "bar-tape": bikeTape,
        "stem": bikeMetal, "bar": bikeMetal, "hub": bikeMetal, "spokes": bikeMetal,
        "cog": bikeMetal, "chain": bikeMetal, "chainring": bikeMetal, "arms": bikeMetal,
    })
    property var ghostByRole: ({
        "athlete-skin": ghostAthlete.skinMaterial, "athlete-fabric": ghostAthlete.fabricMaterial,
        "athlete-hair": ghostAthlete.hairMaterial, "athlete-footwear": ghostAthlete.footwearMaterial,
        "athlete-shorts": ghostAthlete.shortsMaterial, "athlete-trim": ghostAthlete.trimMaterial,
        "athlete-eye": ghostAthlete.eyeMaterial, "athlete-face-detail": ghostAthlete.faceDetailMaterial,
        "equipment-painted": gMatPainted, "equipment-dark": gMatDark,
        "equipment-light": gMatLight, "equipment-metal": gMatMetal,
        "equipment-rubber": gMatRubber, "equipment-grip": gMatGrip,
        "equipment-trim": gMatTrimEq,
    })

    function quatFromFrame(f, i) {
        return Qt.quaternion(f[i + 3], f[i], f[i + 1], f[i + 2])
    }
    function vec3FromFrame(f, i) {
        return Qt.vector3d(f[i], f[i + 1], f[i + 2])
    }


    function setupScene() {
        trace("setup.begin", "sport=" + traceSport())
        var list = Replay.anchors
        for (let i = 0; i < list.length; ++i)
            anchorsByTemplate[list[i].template] = list[i]
        var mlist = Replay.mirrorAnchors
        for (let i = 0; i < mlist.length; ++i)
            mirrorByTemplate[mlist[i].template] = mlist[i]
        var jn = []
        for (let j = 0; j < semanticBones.length; ++j) jn.push(null)
        walkForJoints(athlete, jn)
        jointNodes = jn
        validateJoints()
        var gjn = []
        for (let k = 0; k < semanticBones.length; ++k) gjn.push(null)
        walkForJoints(ghostAthlete, gjn)
        ghostJointNodes = gjn
        shoulderHalfNodes = deformationNodes(athlete)
        ghostShoulderHalfNodes = deformationNodes(ghostAthlete)
        correctiveTargets = correctiveList(athlete)
        ghostCorrectiveTargets = correctiveList(ghostAthlete)
        trace("materials.validate.begin")
        var materialsValid = validateMaterials()
        trace("materials.validate.end", "valid=" + materialsValid)
        if (!materialsValid) return
        applySceneRules()
        syncVenue()
        Replay.reportReady()
        trace("setup.end", "sport=" + traceSport())
    }

    // The athlete meshes have automatic levels of detail (build.rs). Qt
    // selects one level for each view from the size of the model on the
    // screen. A bias below 1 keeps more detail, and 0 draws the full mesh.
    // The bias is on the Models (build.rs binds them to the root's
    // `lodBias`), thus the scene camera and the mirror camera both use it
    // (docs/qt-bridges-notes.md).
    readonly property real athleteLodBias: 0.25
    // Gate hooks: the athlete or the ghost at full detail.
    property bool gateAthleteFull: false
    property bool gateGhostFull: false

    // The close-up lens for the captures of the athlete. Its camera bias is
    // 0, thus it draws the full meshes. At 2.4 m, the Model bias alone still
    // selects a coarser level.
    function gateSetCloseup(on) {
        camera.levelOfDetailBias = on ? 0 : 1
        Replay.setCloseupCamera(on)
    }

    // Gate hooks. They give the vertices that each view drew in its last
    // frame, with one or both athletes at full detail. The difference from the
    // same frame at the scene bias is the saving of that athlete's levels.
    property bool gateRenderStats: false
    function gateLodDraw(athleteFull, ghostFull) {
        gateRenderStats = true
        gateAthleteFull = athleteFull
        gateGhostFull = ghostFull
    }
    function gateRedraw() {
        sceneView.update()
        mirrorView.update()
    }
    function gateDrawnVertices() {
        return "main=" + sceneView.renderStats.drawVertexCount
               + " mirror=" + (mirrorView.wanted ? mirrorView.renderStats.drawVertexCount : 0)
    }

    function walkForJoints(node, list) {
        if (!node) return
        for (let j = 0; j < semanticBones.length; ++j) {
            if (node.objectName === semanticBones[j]) { list[j] = node; break }
        }
        var ch = node.children
        for (let i = 0; ch && i < ch.length; ++i) walkForJoints(ch[i], list)
    }

    // Returns the nodes of the shoulder half-angle helpers below `root`, left
    // then right.
    function deformationNodes(root) {
        var names = Replay.shoulderHalfNames
        var byName = {}
        collectNodesByName(root, byName)
        var nodes = []
        for (let i = 0; i < names.length; ++i) {
            if (byName[names[i]] !== undefined) nodes.push(byName[names[i]])
            else console.warn("replay: unresolved shoulder helper:", names[i])
        }
        return nodes
    }

    // Gate hook (ADR 0025): the screen points that the forced shoulder shapes
    // can change, as "x,y" fractions of the size of `target`. Each probe vertex
    // is skinned at rest and forced, and the line between the two is sampled
    // each 4 px.
    function gateShapeRegion(target) {
        var skin = skinOf(athlete)
        if (!skin) return ""
        // `mapFrom3DScene` must have the camera set explicitly.
        sceneView.camera = camera
        var matrices = []
        for (let j = 0; j < skin.joints.length; ++j)
            matrices.push(skin.joints[j].sceneTransform.times(skin.inverseBindPoses[j]))
        var v = Replay.correctiveProbeVertices()
        function projected(i, from) {
            var p = Qt.vector3d(v[i + from], v[i + from + 1], v[i + from + 2])
            // Four joint weights: a reduce, not a block-scoped loop in a nested
            // function (qmllint 6.12.1 stops on that file without a message).
            var sum = [0, 1, 2, 3].reduce(function(acc, k) {
                var weight = v[i + 10 + k]
                return weight > 0 ? acc.plus(matrices[v[i + 6 + k]].times(p).times(weight)) : acc
            }, Qt.vector3d(0, 0, 0))
            var at = sceneView.mapFrom3DScene(sum)
            return sceneView.mapToItem(target, at.x, at.y)
        }
        var cells = {}
        for (let i = 0; i < v.length; i += 14) {
            let a = projected(i, 0)
            let b = projected(i, 3)
            let steps = Math.max(1, Math.ceil(Math.hypot(b.x - a.x, b.y - a.y) / 4))
            for (let s = 0; s <= steps; ++s) {
                let x = a.x + (b.x - a.x) * s / steps
                let y = a.y + (b.y - a.y) * s / steps
                cells[Math.round(x / 2) * 2 + " " + Math.round(y / 2) * 2] = true
            }
        }
        return Object.keys(cells).map(function(cell) {
            var at = cell.split(" ")
            return (at[0] / target.width).toFixed(5) + "," + (at[1] / target.height).toFixed(5)
        }).join(" ")
    }

    // Returns the skin of the first skinned model below `node`.
    function skinOf(node) {
        if (!node) return null
        if (node.skin) return node.skin
        var ch = node.children
        for (let i = 0; ch && i < ch.length; ++i) {
            let skin = skinOf(ch[i])
            if (skin) return skin
        }
        return null
    }

    // The morph targets of the corrective shapes, in frame order (build.rs).
    function correctiveList(root) {
        var targets = []
        for (let i = 0; i < root.correctives.length; ++i) targets.push(root.correctives[i])
        if (targets.length !== 0 && targets.length !== fl.correctiveCount)
            console.warn("replay: the athlete has", targets.length, "corrective shapes, the frame",
                         fl.correctiveCount)
        return targets
    }

    // A weight for each corrective shape and a rotation for each shoulder
    // helper.
    function applyDeformation(f, targets, halves) {
        for (let c = 0; c < targets.length; ++c) targets[c].weight = f[fl.correctives + c]
        if (halves.length === 2) {
            halves[0].rotation = quatFromFrame(f, fl.shoulderHalfLeft)
            halves[1].rotation = quatFromFrame(f, fl.shoulderHalfRight)
        }
    }

    function validateJoints() {
        var missing = []
        for (let j = 0; j < semanticBones.length; ++j) {
            if (!jointNodes[j]) missing.push(semanticBones[j])
        }
        if (missing.length > 0)
            console.warn("replay: unresolved semantic joints:", missing.join(", "))
        return missing.length === 0
    }

    function validateMaterials() {
        var specs = Replay.materialSpecs
        for (let i = 0; i < specs.length; ++i) {
            let spec = specs[i]
            let mat = byRole[spec.id]
            if (mat === undefined) {
                Replay.reportError("no QML material for role " + spec.id); return false
            }
            if (mat.metalness !== spec.metalness || mat.roughness !== spec.roughness) {
                Replay.reportError("material " + spec.id + " drift"); return false
            }
        }
        return true
    }

    // The nodes of the V3 pack that the authored equipment replaces: the rowing
    // templates and blade, the pole and the ski, and the bike templates. The
    // bicycle has no node of the pack.
    readonly property var replacedByAuthored: /^equipment:(row:|ski:|bike:)/
    property int materialsApplied: 0
    property int templatesPlaced: 0
    property int leavesHidden: 0

    onSportPrefixChanged: { if (Replay.loadState === "ready") applySceneRules() }

    function applySceneRules() {
        trace("rules.begin", "sport=" + traceSport())
        materialsApplied = 0; templatesPlaced = 0; leavesHidden = 0
        seatNode = null; boatNode = null; hullNode = null
        oarRigNode = null; oarRigMirror = null
        bladeNodes = {}; poleShaftNodes = {}; poleGripNodes = {}; poleBasketNodes = {}
        walkRigs(rigs, anchorsByTemplate, false, undefined, replacedByAuthored)
        walkRigs(rigsMirror, mirrorByTemplate, true, undefined, replacedByAuthored)
        walkRigs(rowingRig, anchorsByTemplate, false)
        walkRigs(rowingRigMirror, mirrorByTemplate, true)
        walkRigs(skiPole, anchorsByTemplate, false)
        walkRigs(skiPoleMirror, mirrorByTemplate, true)
        var bike = {}, ghostBike = {}
        walkBike(bikeRig, false, bike)
        walkBike(ghostBikeRig, true, ghostBike)
        bikeNodes = bike; ghostBikeNodes = ghostBike
        // The ghost walk uses the same caches. Save the player caches and
        // restore them after.
        var savedSeat = seatNode, savedBoat = boatNode, savedHull = hullNode
        var savedOar = oarRigNode, savedOarM = oarRigMirror
        var savedBlade = bladeNodes, savedShaft = poleShaftNodes
        var savedGrip = poleGripNodes, savedBasket = poleBasketNodes
        seatNode = null; boatNode = null; hullNode = null
        oarRigNode = null; oarRigMirror = null
        bladeNodes = {}; poleShaftNodes = {}; poleGripNodes = {}; poleBasketNodes = {}
        walkRigs(ghostRigs, anchorsByTemplate, false, ghostByRole, replacedByAuthored)
        walkRigs(ghostRigsMirror, mirrorByTemplate, true, ghostByRole, replacedByAuthored)
        walkRigs(ghostRowingRig, anchorsByTemplate, false, ghostByRole)
        walkRigs(ghostRowingRigMirror, mirrorByTemplate, true, ghostByRole)
        walkRigs(ghostSkiPole, anchorsByTemplate, false, ghostByRole)
        walkRigs(ghostSkiPoleMirror, mirrorByTemplate, true, ghostByRole)
        ghostSeatNode = seatNode; ghostOarRigNode = oarRigNode; ghostHullNode = hullNode
        ghostOarRigMirror = oarRigMirror
        ghostBladeNodes = bladeNodes; ghostPoleShaftNodes = poleShaftNodes
        ghostGripNodes = poleGripNodes; ghostBasketNodes = poleBasketNodes
        seatNode = savedSeat; boatNode = savedBoat; hullNode = savedHull
        oarRigNode = savedOar; oarRigMirror = savedOarM
        bladeNodes = savedBlade; poleShaftNodes = savedShaft
        poleGripNodes = savedGrip; poleBasketNodes = savedBasket
        console.log("replay scene rules:", materialsApplied, "materials,",
                    templatesPlaced, "templates placed,", leavesHidden, "leaves hidden")
        walkGripHelpers()
        equipmentCheck()
        trace("rules.end", "sport=" + traceSport() + " materials=" + materialsApplied
              + " templates=" + templatesPlaced)
    }

    function collectNodesByName(node, map) {
        if (!node) return
        if (node.objectName && node.rotation !== undefined) map[node.objectName] = node
        var ch = node.children
        for (let i = 0; ch && i < ch.length; ++i) collectNodesByName(ch[i], map)
    }

    // The finger grip table: the backend solves the digit closure one time for
    // each sport, and gives the helper names and rotations (x, y, z, w).
    // Nothing else moves the finger helpers. The ghost uses the same table.
    function walkGripHelpers() {
        var names = Replay.gripHelpers
        var q = Replay.gripPoses
        var playerMap = {}, ghostMap = {}
        collectNodesByName(athlete, playerMap)
        collectNodesByName(ghostAthlete, ghostMap)
        var found = 0, missing = []
        for (let i = 0; i < names.length; ++i) {
            let quat = Qt.quaternion(q[4 * i + 3], q[4 * i], q[4 * i + 1], q[4 * i + 2])
            let posed = false
            if (playerMap[names[i]] !== undefined) {
                playerMap[names[i]].rotation = quat; posed = true
            }
            if (ghostMap[names[i]] !== undefined) {
                ghostMap[names[i]].rotation = quat; posed = true
            }
            if (posed) found++
            else missing.push(names[i])
        }
        var sportTag = ["row", "ski", "bike"][Replay.sportIndex]
        if (missing.length > 0)
            console.warn("replay grip FAILED " + sportTag + ": missing helpers",
                         missing.join(","))
        else console.log("replay grip " + sportTag + ":", Replay.gripContacts,
                         "digit contacts")
    }

    // The equipment inventory: fixed counts from the anchor table of the V3
    // contract (assets/replay/README.md), for the gate test.
    function equipmentCheck() {
        //   RowErg:  1 boat + its hull + 2 oars + 2 blades + 1 seat = 7
        //   SkiErg:  2 skis + 2×3 pole-parts                        = 8
        //   BikeErg: 1 frame + 1 crankset + 2 wheels + 2 pedals      = 6
        var inventory = []
        if (sportPrefix === "equipment:row:") {
            inventory = [
                ["boat",        boatNode !== null],
                ["hull",        hullNode !== null],
                ["oar-right",   oarRigNode !== null],
                ["oar-left",    oarRigMirror !== null],
                ["blade-right", !!bladeNodes["right"]],
                ["blade-left",  !!bladeNodes["left"]],
                ["seat",        seatNode !== null],
            ]
        } else if (sportPrefix === "equipment:ski:") {
            inventory = [
                ["ski-right",     true],  // the primary walk places it
                ["ski-left",      true],  // the mirror walk places it
                ["shaft-right",  !!poleShaftNodes["right"]],
                ["shaft-left",   !!poleShaftNodes["left"]],
                ["grip-right",   !!poleGripNodes["right"]],
                ["grip-left",    !!poleGripNodes["left"]],
                ["basket-right", !!poleBasketNodes["right"]],
                ["basket-left",  !!poleBasketNodes["left"]],
            ]
        } else if (sportPrefix === "equipment:bike:") {
            inventory = [
                ["frame",        !!bikeNodes["bike:frame"]],
                ["crankset",     !!bikeNodes["bike:crankset"]],
                ["wheel-front",  !!bikeNodes["bike:wheel-front"]],
                ["wheel-rear",   !!bikeNodes["bike:wheel-rear"]],
                ["pedal-left",   !!bikeNodes["bike:pedal-left"]],
                ["pedal-right",  !!bikeNodes["bike:pedal-right"]],
            ]
        }
        var present = 0
        for (let i = 0; i < inventory.length; ++i) {
            if (inventory[i][1]) present += 1
            else console.warn("replay equipment missing:", inventory[i][0])
        }
        var sportTag = ["row", "ski", "bike"][Replay.sportIndex]
        console.log("replay equipment " + sportTag + ":", present, "of", inventory.length)
        // Logs the applied scene settings of the tier, for the bench and the
        // gate.
        var ts = Replay.tierSettings
        var sets = ts ? ts.textureSets : []
        var tierTag = ["low", "medium", "high", "ultra"][Replay.qualityIndex] || "medium"
        console.log("replay tier " + tierTag + ": msaa="
                    + sceneEnvironment.antialiasingMode
                    + " aaQuality=" + sceneEnvironment.antialiasingQuality
                    + " specularAA=" + sceneEnvironment.specularAAEnabled
                    + " dither=" + sceneEnvironment.ditheringEnabled
                    + " shadow=" + keyLight.castsShadow)
        console.log("replay textures " + sportTag + " " + tierTag + ":", sets.length, "sets",
                    sets.length > 0 ? sets.join(",") : "(none)")
    }

    // The venue of the SkiErg and the BikeErg. build.rs declares in each
    // variant what the scene used to set by walking it
    // (`venue_qml::style_venue`). On its first show, the scene logs the
    // inventory of each variant and checks its draws. The rower has no venue.
    //
    // The level of the venue casters (`VenueCasters::level`): the replay
    // bench can select a subset.
    readonly property int venueCasters: Replay.venueCasters()
    // The tier's normal maps.
    readonly property bool venueNormalMaps: !!(Replay.tierSettings && Replay.tierSettings.normalMaps)
    property var venueChecked: ({})
    // The variants of the SkiErg, by tier.
    readonly property var skiVenues: [venueSkiLow, venueSkiMedium, venueSkiHigh, venueSkiUltra]
    // The variants of each sport, by tier. The rower has none.
    readonly property var venueVariants: [
        [],
        skiVenues,
        [venueBikeLow, venueBikeMedium, venueBikeHigh, venueBikeUltra]
    ]

    // The variant of the sport and effective tier, or null for the rower.
    function shownVenue() {
        return venueVariants[Replay.sportIndex][Replay.effectiveQuality] || null
    }

    function syncVenue() {
        if (Replay.loadState !== "ready" || Replay.sportIndex === 0) return
        let key = Replay.sportIndex + "|" + Replay.effectiveQuality
        if (venueChecked[key] === true) return
        venueChecked[key] = true
        let item = shownVenue()
        if (!item) {
            failVenue("no static component for " + key)
            return
        }
        trace("venue.check.begin", "sport=" + traceSport() + " tier=" + Replay.effectiveQuality)
        logVenue(item)
        trace("venue.check.end", "sport=" + traceSport() + " tier=" + Replay.effectiveQuality)
    }

    function failVenue(reason) {
        var sportTag = ["row", "ski", "bike"][Replay.sportIndex]
        console.warn("replay venue FAILED " + sportTag + ":", reason)
        Replay.reportError("venue load failed: " + reason)
    }

    function logVenue(item) {
        let groupCount = 0
        let instances = 0
        for (let name in item.venueGroups) {
            groupCount += 1
            instances += item.venueGroups[name].instances
        }
        let sportTag = ["row", "ski", "bike"][Replay.sportIndex]
        console.log("replay venue " + sportTag + ":", item.venueNodes, "nodes,",
                    groupCount, "instanced groups,", instances, "instances,",
                    item.venueMaterialCount, "materials")
        // The texture bindings of the tier: none at Low, procedural at
        // Medium, sets at High, normals also at Ultra. The normal maps count
        // only where the tier turns them on.
        let tierTag = ["low", "medium", "high", "ultra"][Replay.effectiveQuality] || "medium"
        console.log("replay venue " + sportTag + " textures " + tierTag + ":",
                    item.venueTextureBindings
                    + (item.venueNormalMaps ? item.venueNormalBindings : 0))
        logVenueDraws(item, sportTag, tierTag)
    }

    // The draw inventory of the venue. Each instance group is drawn (visible up
    // to the variant root, with its table) or broken, which fails the venue.
    // The check does not read the visibility of the variant root, because its
    // binding is possibly not updated in this notification.
    function logVenueDraws(item, sportTag, tierTag) {
        let shown = [0, 0], broken = []
        for (let name in item.venueGroups) {
            let group = item.venueGroups[name]
            let node = group.model
            while (node && node !== item && node.visible) node = node.parent
            if (node === item && group.model.instancing === group.instancing) {
                shown[0] += 1
                shown[1] += group.instances
            } else {
                broken.push(name)
            }
        }
        console.log("replay venue " + sportTag + " draws " + tierTag + ":",
                    shown[0], "instanced groups,", shown[1], "instances drawn;",
                    broken.length, "broken")
        if (broken.length > 0)
            failVenue("instance groups not drawn: " + broken.join(", "))
    }

    // The gate's check of the SkiErg materials against the current scheme:
    // the colour that each generated material has now, against the colour of
    // the scheme in the variant's `venueMaterials`. `two-tone` counts the
    // materials whose two colours differ. The SkiErg has no light source.
    function gateVenueSchemeReport() {
        let total = 0, stale = 0, twoTone = 0
        for (let tier = 0; tier < skiVenues.length; ++tier) {
            let entries = skiVenues[tier].venueMaterials
            for (let i = 0; i < entries.length; ++i) {
                let entry = entries[i]
                if (entry.emits) continue
                total += 1
                let expected = Replay.schemeDark ? entry.dark : entry.light
                if (!Qt.colorEqual(entry.material.baseColor, expected)) stale += 1
                if (!Qt.colorEqual(entry.light, entry.dark)) twoTone += 1
            }
        }
        return total + " materials, " + twoTone + " two-tone, " + stale + " stale"
    }

    // Walks one `Rigs` component: assigns materials, shows nodes by sport,
    // places templates at anchors and caches nodes for `applyFrame`. `isMirror`
    // limits the copy to the multi-instance templates. `replaced` hides the
    // nodes that it matches.
    function walkRigs(node, anchorMap, isMirror, materialMap, replaced) {
        if (!node) return
        if (replaced && typeof node.objectName === "string"
                && replaced.test(node.objectName)) {
            node.visible = false
            return
        }
        var matMap = materialMap || byRole
        var side = isMirror ? "left" : "right"
        var meta = replayRoot.meshRoles[node.objectName]
        // The hull model has a material role, thus it uses the first branch
        // below. Cache it here, because the wake starts at its stern.
        if (!isMirror && node.objectName === "equipment:row:boat-assembly:hull") hullNode = node
        if (meta !== undefined) {
            if (node.materials !== undefined && matMap[meta.role] !== undefined) {
                node.materials = [matMap[meta.role]]
                if (!materialMap && node.objectName === "equipment:ski:ski-assembly:top-deck")
                    node.materials = [skiDeck]
                if (!materialMap && node.objectName.indexOf("equipment:row:") === 0) {
                    let rowing = { "equipment-painted": rowingPaint,
                        "equipment-dark": rowingCarbon, "equipment-metal": rowingMetal,
                        "equipment-light": rowingBlade }
                    if (rowing[meta.role] !== undefined) node.materials = [rowing[meta.role]]
                }
                materialsApplied += 1
            }
            if (meta.slot !== null && meta.slot !== undefined) {
                let leafBelongs = meta.slot.lastIndexOf(sportPrefix, 0) === 0
                if (leafBelongs) {
                    node.visible = true
                    cacheLeaf(meta.slot, side, node)
                    if (meta.slot === "equipment:row:blade") {
                        // The left blade is reflected (see
                        // `rowingPaintMirror`).
                        let bladeScale = el.bladeLeafScales[isMirror ? 0 : 1]
                        node.scale = Qt.vector3d(bladeScale[0], bladeScale[1], bladeScale[2])
                        if (isMirror)
                            node.materials = [materialMap ? gMatPaintedMirror : rowingPaintMirror]
                    }
                } else {
                    node.visible = false
                    leavesHidden += 1
                }
            }
        } else if (typeof node.objectName === "string"
                   && node.objectName.lastIndexOf("equipment:", 0) === 0) {
            let belongs = node.objectName.lastIndexOf(sportPrefix, 0) === 0
            let anchor = anchorMap[node.objectName]
            let isMulti = anchor !== undefined && anchor.instances > 1
            let show = isMirror ? (belongs && isMulti) : belongs
            node.visible = show
            if (show && anchor) {
                node.position = Qt.vector3d(
                    anchor.position[0], anchor.position[1], anchor.position[2])
                node.eulerRotation.y = anchor.yaw * 180 / Math.PI
                templatesPlaced += 1
            }
            // The template nodes that `applyFrame` moves.
            if (!isMirror) {
                if (node.objectName === "equipment:row:boat-assembly") boatNode = node
                if (node.objectName === "equipment:row:seat-carriage") seatNode = node
                if (node.objectName === "equipment:row:oar-rig") oarRigNode = node
            } else {
                if (node.objectName === "equipment:row:oar-rig") oarRigMirror = node
            }
        }
        var ch = node.children
        for (let i = 0; ch && i < ch.length; ++i)
            walkRigs(ch[i], anchorMap, isMirror, materialMap, replaced)
    }

    // Walks the bicycle: gives each part its material and records each
    // group in `cache`. The rival has the two ghost materials.
    function walkBike(node, ghost, cache) {
        if (!node) return
        var name = node.objectName
        if (typeof name === "string" && name.indexOf("bike:") === 0) {
            if (node.materials !== undefined) {
                let part = name.slice(name.lastIndexOf(":") + 1)
                let material = ghost ? (part === "paint" ? gMatPainted : gMatDark)
                                     : bikeParts[part]
                if (material !== undefined) {
                    node.materials = [material]
                    materialsApplied += 1
                }
            } else {
                cache[name] = node
            }
        }
        var ch = node.children
        for (let i = 0; ch && i < ch.length; ++i) walkBike(ch[i], ghost, cache)
    }

    // Moves the groups of one bicycle: the wheels and the crankset turn, and
    // each pedal goes to its axle with the pitch of its shoe.
    function applyBike(nodes, f) {
        var wheel = quatFromFrame(f, fl.wheel)
        if (nodes["bike:wheel-front"]) nodes["bike:wheel-front"].rotation = wheel
        if (nodes["bike:wheel-rear"]) nodes["bike:wheel-rear"].rotation = wheel
        if (nodes["bike:crankset"]) nodes["bike:crankset"].rotation = quatFromFrame(f, fl.crank)
        placeLeaf7(nodes["bike:pedal-left"], f, fl.pedalLeft, 0)
        placeLeaf7(nodes["bike:pedal-right"], f, fl.pedalRight, 0)
    }

    function cacheLeaf(slot, side, node) {
        switch (slot) {
        case "equipment:row:blade":        bladeNodes[side] = node; break
        case "equipment:ski:pole-shaft":   poleShaftNodes[side] = node; break
        case "equipment:ski:pole-grip":    poleGripNodes[side] = node; break
        case "equipment:ski:pole-basket":  poleBasketNodes[side] = node; break
        }
    }

    // Applies the frame bundle of one tick.
    function applyFrame() {
        var f = Replay.poseFrame
        if (!f || f.length < fl.length) return

        camera.position = vec3FromFrame(f, fl.cameraPosition)
        camera.lookAt(vec3FromFrame(f, fl.cameraAim))
        camera.fieldOfView = f[fl.cameraFov]

        courseNode.position = Qt.vector3d(f[fl.courseX], 0, f[fl.courseZ])
        courseNode.rotation = quatFromFrame(f, fl.courseYaw)

        // The profile accents.
        rigGroup.position = Qt.vector3d(0, f[fl.accentBob], f[fl.accentSurge])
        rigGroup.rotation = quatFromFrame(f, fl.accentRoll)

        // The semantic joints: 19 × 7 floats (tx ty tz qx qy qz qw).
        for (let j = 0; j < fl.jointCount; ++j) {
            let jn = jointNodes[j]
            if (!jn) continue
            let at = fl.joints + j * fl.jointStride
            jn.position = Qt.vector3d(f[at], f[at + 1], f[at + 2])
            jn.rotation = Qt.quaternion(f[at + 6], f[at + 3], f[at + 4], f[at + 5])
        }
        applyDeformation(f, correctiveTargets, shoulderHalfNodes)

        if (seatNode) seatNode.position = vec3FromFrame(f, fl.seatPosition)

        if (oarRigNode) oarRigNode.rotation = quatFromFrame(f, fl.oarRight)
        if (oarRigMirror) oarRigMirror.rotation = quatFromFrame(f, fl.oarLeft)

        // `placeLeaf7` adds the blade roll.
        placeLeaf7(bladeNodes["left"],  f, fl.bladeLeft, el.bladeRollSigns[0])
        placeLeaf7(bladeNodes["right"], f, fl.bladeRight, el.bladeRollSigns[1])

        if (Replay.sportIndex === 2) applyBike(bikeNodes, f)

        applyPoleLeaves(f, fl.poleLeft,  fl.poleLeavesLeft,  "left")
        applyPoleLeaves(f, fl.poleRight, fl.poleLeavesRight, "right")

        var parts = Replay.hudText.split("|")
        clockText    = parts[0] || ""
        totalText    = parts[1] || ""
        distanceText = parts[2] || ""
        paceText     = parts[3] || ""
        rateText     = parts[4] || ""
        wattsText    = parts[5] || ""
        heartText    = parts[6] || ""

        if (Replay.hasGhost) applyGhostFrame()

        // The water effects: one small bundle, read after the two lanes are
        // placed.
        var spray = Replay.sportIndex === 1 ? poleBasketNodes : bladeNodes
        waterEffects.apply(spray["left"], spray["right"])
    }

    function applyGhostFrame() {
        var gf = Replay.ghostFrame
        if (!gf || gf.length < fl.length) return

        ghostCourseNode.position = Qt.vector3d(gf[fl.courseX], 0, gf[fl.courseZ])
        ghostCourseNode.rotation = quatFromFrame(gf, fl.courseYaw)
        ghostRigGroup.position = Qt.vector3d(0, gf[fl.accentBob], gf[fl.accentSurge])
        ghostRigGroup.rotation = quatFromFrame(gf, fl.accentRoll)

        for (let j = 0; j < fl.jointCount; ++j) {
            let jn = ghostJointNodes[j]
            if (!jn) continue
            let at = fl.joints + j * fl.jointStride
            jn.position = Qt.vector3d(gf[at], gf[at + 1], gf[at + 2])
            jn.rotation = Qt.quaternion(gf[at + 6], gf[at + 3], gf[at + 4], gf[at + 5])
        }
        applyDeformation(gf, ghostCorrectiveTargets, ghostShoulderHalfNodes)

        if (ghostSeatNode) ghostSeatNode.position = vec3FromFrame(gf, fl.seatPosition)
        if (ghostOarRigNode) ghostOarRigNode.rotation = quatFromFrame(gf, fl.oarRight)
        if (ghostOarRigMirror) ghostOarRigMirror.rotation = quatFromFrame(gf, fl.oarLeft)
        if (Replay.sportIndex === 2) applyBike(ghostBikeNodes, gf)

        placeLeaf7(ghostBladeNodes["right"], gf, fl.bladeRight, el.bladeRollSigns[1])
        placeLeaf7(ghostBladeNodes["left"], gf, fl.bladeLeft, el.bladeRollSigns[0])

        applyPoleLeaves(gf, fl.poleLeft, fl.poleLeavesLeft, "left",
                        ghostPoleShaftNodes, ghostGripNodes, ghostBasketNodes)
        applyPoleLeaves(gf, fl.poleRight, fl.poleLeavesRight, "right",
                        ghostPoleShaftNodes, ghostGripNodes, ghostBasketNodes)
    }

    // Places a blade leaf: the frame's position and oar-rig quaternion, then
    // the blade roll about the shaft (`oarQuat ⊗ qx(sign · roll)`). `sign` is
    // the leaf's entry in `equipmentLayout.bladeRollSigns`: the π turn and z
    // reflection of the left leaf reverse the roll.
    function placeLeaf7(node, f, at, sign) {
        if (!node) return
        node.position = vec3FromFrame(f, at)
        node.rotation = quatFromFrame(f, at + 3).times(
                    Quaternion.fromAxisAndAngle(1, 0, 0, sign * f[fl.bladeRollDeg]))
    }

    // The basket keeps its own -Y placement frame. The authored pole draws each
    // leaf at its size, thus no leaf has a scale.
    function applyPoleLeaves(f, poleAt, leavesAt, side, shaftMap, gripMap, basketMap) {
        var rot = quatFromFrame(f, side === "left" ? fl.poleVisualLeft : fl.poleVisualRight)
        var shaft = (shaftMap || poleShaftNodes)[side]
        if (shaft) { shaft.position = vec3FromFrame(f, leavesAt); shaft.rotation = rot }
        var grip = (gripMap || poleGripNodes)[side]
        if (grip) { grip.position = vec3FromFrame(f, leavesAt + 3); grip.rotation = rot }
        var basket = (basketMap || poleBasketNodes)[side]
        if (basket) { basket.position = vec3FromFrame(f, leavesAt + 6); basket.rotation = quatFromFrame(f, poleAt + 3) }
    }

    // False for a part that `ROWPLAY_REPLAY_HIDE` turns off, to measure its
    // cost without a rebuild (CONTRIBUTING.md, "The replay bench").
    function shows(layer) {
        return Settings.replayHidden.indexOf(layer) < 0
    }

    // The key-light shadow settings that the bench replaces, as
    // `gate::ShadowOverride` gives them. It is empty in all other runs.
    readonly property var benchShadows: Settings.benchShadows

    // The replay bench (`ROWPLAY_GATE_PROFILE=bench`): collects
    // `View3D.renderStats.frameTime`. Run it with `QSG_NO_VSYNC=1`, because the
    // frame time includes the vsync wait without it.
    property bool benchCollecting: false
    // True after the samples, while the frame for the counts draws.
    property bool benchCounting: false
    property var benchTimes: []
    property int benchTarget: 600
    property int benchWarmup: 120
    property int benchExcluded: 0
    property var benchWallTimes: []
    // The GPU time of the window. The display rate does not limit it. Each
    // sample after the warm-up stays, a zero included.
    property var benchGpuTimes: []
    // Whether `lastCompletedGpuTime` is a measurement: Qt Quick asks for
    // timestamps (`QSG_RHI_PROFILE`). Every backend counts: the application
    // runs only on desktop systems, and their Vulkan and OpenGL drivers have
    // timestamps, as Metal and Direct3D do. The sample values do not decide
    // this.
    readonly property bool benchGpuTimed: Settings.gateGpuTimestamps
    property int benchWallOver50: 0
    property string benchLabel: ""

    // The scheme case of the bench (`bike-switch`): after the warm-up, the
    // colour scheme switches two times. For each switch, the case logs the
    // longest of the `benchSwitchFrames` frames that follow it. The new cube
    // of the hall probe renders in those frames.
    readonly property int benchSwitchFrames: 60
    property int benchSwitchesLeft: 0
    property int benchSwitchFramesLeft: 0
    property bool benchSwitchFromDark: false
    property var benchSwitchLongest: ({})
    function benchSwitchStart(label) {
        benchStart(label)
        benchSwitchFramesLeft = 0
        benchSwitchesLeft = 2
    }
    function benchSwitchSample(wallMs, renderMs, gpuMs) {
        if (benchSwitchFramesLeft === 0) {
            if (!lightingReady) return
            if (benchWarmup > 0) { benchWarmup -= 1; return }
            benchSwitchLongest = { wall: 0, render: 0, gpu: 0 }
            benchSwitchFramesLeft = benchSwitchFrames
            benchSwitchFromDark = Replay.schemeDark
            Application.styleHints.colorScheme = Replay.schemeDark ? Qt.Light : Qt.Dark
            return
        }
        var longest = benchSwitchLongest
        longest.wall = Math.max(longest.wall, wallMs)
        longest.render = Math.max(longest.render, renderMs)
        longest.gpu = Math.max(longest.gpu, gpuMs)
        benchSwitchFramesLeft -= 1
        if (benchSwitchFramesLeft > 0) return
        // A platform that keeps its palette (Xvfb without a GTK theme) takes
        // no switch: a figure then times a scene that did not change, thus
        // the case logs no figure and the gate fails on the count.
        if (Replay.schemeDark === benchSwitchFromDark)
            console.log("replay bench " + benchLabel + " FAILED: the scheme did not change")
        else
            console.log("replay bench " + benchLabel + " to " + (Replay.schemeDark ? "dark" : "light")
                        + ": frames=" + benchSwitchFrames
                        + " longest wall=" + longest.wall.toFixed(2) + "ms"
                        + " render=" + longest.render.toFixed(2) + "ms"
                        + " gpu=" + (benchGpuTimed ? longest.gpu.toFixed(2) + "ms" : "n/a"))
        benchSwitchesLeft -= 1
        benchWarmup = 30
        if (benchSwitchesLeft === 0)
            benchCollecting = false
    }

    function benchStart(label) {
        replayRoot.benchLabel = label
        replayRoot.benchTimes = []
        replayRoot.benchWarmup = 120
        replayRoot.benchExcluded = 0
        replayRoot.benchWallTimes = []
        replayRoot.benchGpuTimes = []
        replayRoot.benchWallOver50 = 0
        replayRoot.benchCollecting = true
    }

    function benchSample(renderTimeMs) {
        if (replayRoot.benchWarmup > 0) { replayRoot.benchWarmup -= 1; return }
        // Ignore samples above 100 ms: GC pauses and buffer uploads are not
        // sustained render cost.
        if (renderTimeMs > 100) { replayRoot.benchExcluded += 1; return }
        benchTimes.push(renderTimeMs)
        if (benchTimes.length >= benchTarget) benchCount()
    }

    // Draws one still frame for the counts. It is paused at a fixed place,
    // thus two runs draw the same frame. The extended data is on only now,
    // because it has a cost.
    function benchCount() {
        benchCounting = true
        gateRenderStats = true
        Replay.pause()
        Replay.seek(0.5)
        replayRoot.settle()
    }

    function benchWallSample(wallMs) {
        replayRoot.benchWallTimes.push(wallMs)
        if (wallMs > 50) replayRoot.benchWallOver50 += 1
    }

    function benchReport() {
        var mirror = mirrorView.wanted ? mirrorView.renderStats : null
        var counts = Settings.gateBenchCounts(
                    sceneView.renderStats.drawCallCount, mirror ? mirror.drawCallCount : 0,
                    sceneView.renderStats.drawVertexCount, mirror ? mirror.drawVertexCount : 0)
        benchCounting = false
        benchCollecting = false
        gateRenderStats = false
        var n = benchTimes.length
        if (n === 0) return
        // The median and the 95th percentile of a list, as text.
        function figures(times) {
            var sorted = times.slice().sort(function(a, b) { return a - b })
            if (sorted.length === 0) sorted = [0]
            return "median=" + sorted[Math.floor(sorted.length / 2)].toFixed(2) + "ms"
                    + " p95=" + sorted[Math.floor(sorted.length * 0.95)].toFixed(2) + "ms"
        }
        console.log("replay bench " + benchLabel + ":"
                    + " n=" + n
                    + " excluded=" + replayRoot.benchExcluded
                    + " " + figures(benchTimes)
                    + " | gpu " + (replayRoot.benchGpuTimed
                                   ? figures(replayRoot.benchGpuTimes) : "n/a")
                    + " | wall " + figures(replayRoot.benchWallTimes)
                    + " >50ms=" + replayRoot.benchWallOver50
                    + " | " + counts)
    }
}
