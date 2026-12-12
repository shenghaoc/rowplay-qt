// SPDX-License-Identifier: GPL-3.0-or-later
// The replay scene (Phase 5a assets + Phase 5b playback): procedural-sky IBL,
// filmic tonemapping, the web's per-sport key light, a ground plane tinted
// from the venue palette, and the V3 equipment and the athlete as balsam
// components (ADR 0008). Phase 5b adds the chase camera, athlete joint
// posing, equipment motion (oars, poles, crank, wheels on the course loop)
// and the transport, a floating HUD since the design system (ADR 0013). One
// FrameAnimation drives Replay.tick; one onFrameChanged applies the flat
// frame bundle — one bridge crossing per rendered frame (spec R1.3).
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

    // The race verdict as the HUD words it; the gate walk logs it (#79).
    readonly property alias verdictLine: verdictLabel.text

    // Whether Qt Quick 3D draws here: only when Qt Quick renders through
    // QRhi (issue #263). On Qt Quick's software path (the offscreen platform,
    // QT_QUICK_BACKEND=software) the View3D draws nothing and no mesh gets
    // bounds, so the checks that read what Quick 3D drew (the wake's hull
    // stern, the gate's capture check) are skipped. What the scene found is
    // logged once on every platform, and the gate test classifies the run
    // from that line.
    readonly property int graphicsApi: GraphicsInfo.api
    readonly property bool quick3dFunctional: rhiBased(graphicsApi)
    property bool quick3dReported: false
    function rhiBased(api) {
        return [GraphicsInfo.OpenGL, GraphicsInfo.Direct3D11, GraphicsInfo.Direct3D12,
                GraphicsInfo.Vulkan, GraphicsInfo.Metal, GraphicsInfo.Null].indexOf(api) >= 0
    }
    // Unknown until the window's scene graph is up. The handler reads the
    // API itself: it can run before `quick3dFunctional` is re-evaluated.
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

    // ---- constants from the Replay singleton ----
    readonly property var fl: Replay.frameLayout
    readonly property var el: Replay.equipmentLayout
    // Read once: every `Replay.meshRoles` access converts the whole JSON map
    // across the bridge, and walkRigs looks a role up for every node of four
    // Rigs components (~115 ms per scene walk in a debug build when read per
    // node, ~1 ms from this copy). The map is Constant.
    readonly property var meshRoles: Replay.meshRoles
    readonly property string sportPrefix: [
        "equipment:row:", "equipment:ski:", "equipment:bike:",
    ][Replay.sportIndex]

    // The frame's 19 bones as the athlete's joint names, frame order (index
    // 0 = Hips), read once from the GLB through the backend.
    readonly property var semanticBones: Replay.boneNames

    // ---- node references (built by setupScene) ----
    property var jointNodes: []
    // The deformation block's targets (ADR 0025): the shoulder half-angle
    // helpers' nodes, left then right, and the corrective shapes' morph
    // targets in the frame's order. Each is empty when the athlete has none.
    property var shoulderHalfNodes: []
    property var correctiveTargets: []
    property var ghostShoulderHalfNodes: []
    property var ghostCorrectiveTargets: []
    property var seatNode: null
    property var boatNode: null          // boat-assembly (single instance)
    property var hullNode: null          // the boat's hull Model: the wake starts at its stern
    property var drivetrainNode: null
    property var frameNode: null         // bike frame-assembly (single instance)
    property var oarRigNode: null        // primary (right) oar
    property var oarRigMirror: null      // mirror (left) oar
    property var wheelAssemblyNode: null
    property var wheelMirror: null       // second wheel
    // Equipment leaves: blade and pole parts, one per side.
    // Keyed "right"/"left" → Node reference.
    property var bladeNodes: ({})
    property var poleShaftNodes: ({})
    property var poleGripNodes: ({})
    property var poleBasketNodes: ({})
    property var anchorsByTemplate: ({})
    property var mirrorByTemplate: ({})
    // Ghost node caches (same structure as player, separate references).
    property var ghostJointNodes: []
    property var ghostSeatNode: null
    property var ghostOarRigNode: null
    property var ghostOarRigMirror: null
    property var ghostWheelNode: null
    property var ghostWheelMirror: null
    property var ghostDrivetrainNode: null
    property var ghostBladeNodes: ({})
    property var ghostHullNode: null
    // The gate reads the water effects' report through the scene.
    function gateWaterReport() { return waterEffects.gateReport() }
    property var ghostPoleShaftNodes: ({})
    property var ghostGripNodes: ({})
    property var ghostBasketNodes: ({})
    // Gate hook: the shadow check's twin capture renders the same frame with
    // the key light's shadow off (Main.qml, the tier cycle's High step).
    property bool shadowsSuppressed: false
    // Gate hook: the venue draw check's twin capture renders the same frame
    // with the shown variant's instanced draws hidden (Main.qml, the SkiErg
    // capture, #121). Restores exactly the Models it hid.
    property bool venueInstancesSuppressed: false
    property var venueSuppressedModels: []
    onVenueInstancesSuppressedChanged: {
        if (venueInstancesSuppressed) {
            var draws = venueInstanceDraws[Replay.sportIndex + "|" + Replay.effectiveQuality] || []
            var hidden = []
            for (var i = 0; i < draws.length; ++i) {
                if (draws[i].model.visible) {
                    draws[i].model.visible = false
                    hidden.push(draws[i].model)
                }
            }
            venueSuppressedModels = hidden
            console.log("replay venue instanced draws hidden:", hidden.length)
        } else {
            for (var j = 0; j < venueSuppressedModels.length; ++j)
                venueSuppressedModels[j].visible = true
            venueSuppressedModels = []
        }
    }
    // ---- HUD text parts (updated by applyFrame) ----
    property string clockText: ""
    property string totalText: ""
    property string distanceText: ""
    property string paceText: ""
    property string rateText: ""
    property string wattsText: ""
    property string heartText: ""

    // Runtime-gate probe: inspect rendered bounds, independent of which
    // layout arranges the labels. Called only by Main's gate walk.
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
        // This demo has all four gauges: missing a chip cannot make it pass.
        for (var i = 0; i < metricChips.count; ++i) {
            var chip = metricChips.itemAt(i)
            if (!chip || !chip.visible || !inside(chip)
                    || chip.implicitWidth > chip.width + 1) {
                console.log("gate metric chip:", i, chip ? chip.implicitWidth : -1,
                            "allocated", chip ? chip.width : -1)
                return false
            }
            var at = chip.mapToItem(hud, 0, 0)
            var gapAt = gap.mapToItem(hud, 0, 0)
            if (at.x < gapAt.x + gap.width && at.x + chip.width > gapAt.x
                    && at.y < gapAt.y + gap.height && at.y + chip.height > gapAt.y)
                return false
        }
        return metricChips.count === 4
    }

    // Gate hook (#129): each blade leaf as rendered (rotation and scale,
    // quaternions as x, y, z, w) beside the frame values placeLeaf7 composed
    // it from, so the runtime gate can check that QML applies the blade roll
    // and that the blades square in the drive and feather in the recovery.
    // `p` is the leaf's position in the scene, hull roll included, so the
    // gate can check how far the hull rolls with both blades buried (#186).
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
            var gf = Replay.ghostFrame
            report("ghost-left", ghostBladeNodes["left"], gf, fl.bladeLeft, el.bladeRollSigns[0])
            report("ghost-right", ghostBladeNodes["right"], gf, fl.bladeRight, el.bladeRollSigns[1])
        }
        return parts.join("; ")
    }

    function gateSpeedFocusTracksSelection() {
        var original = Replay.speedIndex
        var next = original === 0 ? 1 : 0
        var oldChoice = speedRepeater.itemAt(original)
        var nextChoice = speedRepeater.itemAt(next)
        if (!oldChoice || !nextChoice)
            return false
        oldChoice.forceActiveFocus(Qt.TabFocusReason)
        Replay.setSpeedIndex(next)
        var followsShortcut = nextChoice.activeFocus && nextChoice.checked
        Replay.setSpeedIndex(original)
        return followsShortcut && oldChoice.activeFocus && oldChoice.checked
    }

    // ---- 3D scene ----
    // The water's mirror image (ADR 0016): the rowing scene again, from the
    // camera mirrored in the water plane, at half the size, from the Medium
    // tier up. It is never seen itself: the water samples it
    // (RowingWater.qml). Content layers keep the two views apart. Layer 1 is
    // the scene's alone (the water, which is not in its own reflection, the
    // water's particles, and the key light that casts the shadow), and
    // layer 2 is this view's (the key light again, without a shadow pass).
    View3D {
        id: mirrorView
        readonly property bool wanted: Replay.sportIndex === 0 && Replay.effectiveQuality > 0
        visible: false
        width: scene.width / 2
        height: scene.height / 2
        importScene: scene.scene
        camera: mirrorCamera
        environment: SceneEnvironment {
            backgroundMode: SceneEnvironment.SkyMaterial
            // Its own sky: on OpenGL, a SkyMaterial that two views share
            // is drawn wrongly in one of them (qt-bridges-notes). A quarter
            // of the scene's cube is enough at this view's size.
            skyMaterial: RowingSky { radianceMapSize: 256 }
            fog: rowingHaze
            // Linear writes the light this view gathers with no tonemap
            // curve, so the scene's view tonemaps it once, with the water.
            tonemapMode: SceneEnvironment.TonemapModeLinear
            antialiasingMode: SceneEnvironment.NoAA
        }
        // Rust places it with every frame (camera::mirror_view): the
        // scene's camera reflected in the water, with a projection whose
        // near plane is the water, so nothing under the surface is drawn.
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
        id: scene
        // The scene fills the route; the transport floats over it.
        anchors.fill: parent

        // The tier settings resolve MSAA and shadow parameters from the
        // current quality index + sport (Replay.tierSettings JSON).
        readonly property var ts: Replay.tierSettings
        readonly property int msaa: ts ? ts.msaaSamples : 4

        // The trace reads the shader generation and pipeline creation
        // totals, which Quick 3D only collects with the extended data on.
        renderStats.extendedDataCollectionEnabled: Settings.replayTrace
                                                   || replayRoot.gateRenderStats

        environment: ExtendedSceneEnvironment {
            backgroundMode: Replay.sportIndex === 0 ? SceneEnvironment.SkyMaterial
                                                    : SceneEnvironment.SkyBox
            skyMaterial: Replay.sportIndex === 0 ? rowingSky : null
            antialiasingMode: scene.msaa > 0 ? SceneEnvironment.MSAA
                                              : SceneEnvironment.NoAA
            antialiasingQuality: scene.msaa >= 4 ? SceneEnvironment.High
                                                 : SceneEnvironment.Medium
            tonemapMode: SceneEnvironment.TonemapModeFilmic
            exposure: 1.0
            // Specular anti-aliasing stops the sparkle on thin, glossy parts
            // (the rower's riggers) as they move. The tier settings turn it
            // on where it changes the image (tier.rs).
            specularAAEnabled: scene.ts ? scene.ts.specularAa : false
            // A light probe beside a SkyMaterial leaves the background
            // undrawn, even with no image in it (Qt 6.12.1).
            lightProbe: Replay.sportIndex === 0 ? null : skyProbe
            fog: Fog {
                id: rowingHaze
                enabled: Replay.sportIndex === 0
                depthEnabled: true
                // Haze over the whole basin: it starts at the boat and
                // thickens early, so the near bank keeps its colour and the
                // far bank, 240 to 300 m out, sits in the sky's horizon.
                depthNear: 10
                depthFar: 700
                depthCurve: 0.6
                density: 0.75
                color: RowingStyle.fog
            }
        }

        // The sky and the light it gives (ADR 0016). The rowing venue's is
        // RowingSky, which Qt renders and filters when the scheme changes.
        // The SkiErg and BikeErg skies are Qt's procedural sky baked from
        // the venue palette into one committed, prefiltered probe per scheme
        // (issue #67), which Quick 3D only uploads.
        RowingSky { id: rowingSky }
        Texture { id: skyProbe }
        property string builtSkyKey: ""
        readonly property string skyKey: Replay.sportIndex + "/" + Replay.schemeDark
        onSkyKeyChanged: rebuildSky()
        function rebuildSky() {
            if (scene.builtSkyKey === scene.skyKey) return
            scene.builtSkyKey = scene.skyKey
            if (Replay.sportIndex === 0) {
                replayRoot.trace("sky.rebuild", "kind=material sport=" + replayRoot.traceSport())
                skyProbe.source = ""
                return
            }
            replayRoot.trace("sky.rebuild", "kind=ktx sport=" + replayRoot.traceSport())
            skyProbe.source = "qrc:/qt/qml/RowPlay/Environments/authored/"
                    + (Replay.sportIndex === 1 ? "sky-ski-" : "sky-bike-")
                    + (Replay.schemeDark ? "dark" : "light") + ".ktx"
        }

        PerspectiveCamera {
            id: camera
            // camera::CLIP_NEAR and CLIP_FAR, which the mirror view repeats.
            clipNear: 0.1
            clipFar: 1000
            // Layer 1 is this view's alone: the rowing water and the key
            // light that casts the shadow (see mirrorView).
            layers: ContentLayer.Layer0 | ContentLayer.Layer1
        }

        // Key light (web SUN_OFFSETS, LookAtNode → DirectionalLight).
        Node { id: sunTarget; y: Replay.shadowTargetHeight }
        LookAtNode {
            position: Qt.vector3d(Replay.sunOffset[0], Replay.sunOffset[1],
                                  Replay.sunOffset[2])
            target: sunTarget
            // The mirror view's key light: the same light without the
            // shadow, which would cost that view a second shadow pass. A
            // camera's layers choose its lights as well as its models.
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
                brightness: Replay.sportIndex === 0 ? RowingStyle.keyBrightness : 1.2
                castsShadow: !replayRoot.shadowsSuppressed
                             && (scene.ts ? scene.ts.shadows : true)
                // The tier's map size (TierSettings.shadow_map_size, the
                // web's shadow.mapSize): 1024 at High, 2048 at Ultra (#96).
                shadowMapQuality: scene.ts && scene.ts.shadowMapSize >= 2048
                                  ? Light.ShadowMapQualityVeryHigh
                                  : Light.ShadowMapQualityHigh
                shadowFactor: 80
                // With the venue flagged as the web flags it, only the live
                // athlete both casts and receives, and the acne left was a
                // speckle on the body at 0.02 m of bias and 4-sample PCF.
                // 0.05 m with a 32-bit depth map and 16 samples over 5 cm
                // clears it; 0.1 m cleared it too, but thinned the rower's
                // own shadow in the gate's check capture to 0.96 % (#96).
                shadowBias: 0.05; use32BitShadowmap: true
                softShadowQuality: Light.PCF16; pcfFactor: 0.05
                shadowMapFar: 60; csmNumSplits: 2
            }
        }

        // Ground plane (venue palette tint, ADR 0005).
        Model {
            visible: Replay.sportIndex !== 0
            source: "#Rectangle"; y: 0; scale: Qt.vector3d(60, 60, 1)
            eulerRotation.x: -90; receivesShadows: true; castsShadows: false
            materials: PrincipledMaterial { baseColor: Replay.groundColor; roughness: 0.9 }
        }

        RowingWater {
            id: rowingWater
            visible: Replay.sportIndex === 0
            tier: Replay.effectiveQuality
            cockpit: Replay.loadState !== "error" ? rigGroup : null
            rival: Replay.hasGhost && Replay.loadState !== "error" ? ghostRigGroup : null
            layers: ContentLayer.Layer1
            mirror: mirrorView.wanted ? mirrorView : null
            viewSize: Qt.vector2d(scene.width * Screen.devicePixelRatio,
                                  scene.height * Screen.devicePixelRatio)
        }
        RowingCourse { visible: Replay.sportIndex === 0 && Replay.loadState !== "error" }
        // Blender Phase 3: the banks, woodland and far bank around the basin.
        // They replace the web venue's land and vegetation (walkVenue hides
        // those).
        RowingEnvironment {
            visible: Replay.sportIndex === 0 && Replay.loadState !== "error"
            tier: Replay.effectiveQuality
        }
        // Blender Phase 4: the course dressing. The finish tower, the start
        // jetty, the pontoons, the bridge, the campus, the boardwalk and
        // hide, the distance boards and the island replace the web venue's
        // structures and its island (walkVenue hides those too).
        RowingDressing {
            visible: Replay.sportIndex === 0 && Replay.loadState !== "error"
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
            // The hull's wet band: its vertex colours scale the roughness
            // (red) and the clearcoat roughness (green) toward the waterline.
            // Parts without colours keep a mask of 1: Qt 6.11 enables masks
            // only for meshes that carry the attribute.
            vertexColorsMaskEnabled: true
            vertexColorRedMask: PrincipledMaterial.RoughnessMask
            vertexColorGreenMask: PrincipledMaterial.ClearcoatRoughnessAmountMask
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
        // The left blade is the right one reflected in its own z (a hatchet
        // blade has a handedness a pi turn cannot give). Reflection reverses
        // the winding, so this copy culls front faces instead of back faces;
        // it is not double-sided, which would flip its normals.
        PrincipledMaterial {
            id: rowingPaintMirror
            baseColor: rowingPaint.baseColor
            roughness: rowingPaint.roughness
            clearcoatAmount: rowingPaint.clearcoatAmount
            clearcoatRoughnessAmount: rowingPaint.clearcoatRoughnessAmount
            cullMode: Material.FrontFaceCulling
        }

        // ---- Venue (Phase 6b): the twelve baked venue variants ----
        // The GLBs are authored in the web's course space (innerR 22 /
        // outerR 34, y-up, metres), so the components sit at the origin with
        // no offset. All twelve are instantiated statically — the balsam
        // components are engine-owned, which a dynamically created 3D
        // component is not reliably part of the renderable scene (found in
        // 6b; qt-bridges-notes) — and exactly the (sport, effective tier)
        // match is visible. Visibility flips are instant, so governor
        // step-downs swap the venue without a reload. Each variant is walked
        // (materials, instance tables, tier textures) once, on first show.
        Node {
            id: venueRoot

            VenueRowerLow {
                visible: Replay.loadState !== "error" && Replay.sportIndex === 0
                         && Replay.effectiveQuality === 0
            }
            VenueRowerMedium {
                visible: Replay.loadState !== "error" && Replay.sportIndex === 0
                         && Replay.effectiveQuality === 1
            }
            VenueRowerHigh {
                visible: Replay.loadState !== "error" && Replay.sportIndex === 0
                         && Replay.effectiveQuality === 2
            }
            VenueRowerUltra {
                visible: Replay.loadState !== "error" && Replay.sportIndex === 0
                         && Replay.effectiveQuality === 3
            }
            VenueSkiLow {
                visible: Replay.loadState !== "error" && Replay.sportIndex === 1
                         && Replay.effectiveQuality === 0
            }
            VenueSkiMedium {
                visible: Replay.loadState !== "error" && Replay.sportIndex === 1
                         && Replay.effectiveQuality === 1
            }
            VenueSkiHigh {
                visible: Replay.loadState !== "error" && Replay.sportIndex === 1
                         && Replay.effectiveQuality === 2
            }
            VenueSkiUltra {
                visible: Replay.loadState !== "error" && Replay.sportIndex === 1
                         && Replay.effectiveQuality === 3
            }
            VenueBikeLow {
                visible: Replay.loadState !== "error" && Replay.sportIndex === 2
                         && Replay.effectiveQuality === 0
            }
            VenueBikeMedium {
                visible: Replay.loadState !== "error" && Replay.sportIndex === 2
                         && Replay.effectiveQuality === 1
            }
            VenueBikeHigh {
                visible: Replay.loadState !== "error" && Replay.sportIndex === 2
                         && Replay.effectiveQuality === 2
            }
            VenueBikeUltra {
                visible: Replay.loadState !== "error" && Replay.sportIndex === 2
                         && Replay.effectiveQuality === 3
            }
        }

        // ---- Course / rig hierarchy ----
        Node {
            id: courseNode
            Node {
                id: rigGroup

                // Primary (right-side) equipment + athlete leaves.
                Rigs {
                    id: rigs
                    visible: Replay.loadState !== "error"

                    // Static materials — values transcribe MaterialRole::spec()
                    // and are cross-checked at startup (validateMaterials).
                    // The athlete's are its own (see the Athlete below).
                    PrincipledMaterial { id: matEquipmentPainted; baseColor: Replay.livePaint; metalness: 0.05; roughness: 0.35 }
                    PrincipledMaterial { id: matEquipmentDark; baseColor: Theme.replayEquipmentDark; metalness: 0.2; roughness: 0.5 }
                    PrincipledMaterial { id: matEquipmentLight; baseColor: Theme.replayEquipmentLight; metalness: 0.1; roughness: 0.4 }
                    PrincipledMaterial { id: matEquipmentMetal; baseColor: Theme.replayEquipmentMetal; metalness: 0.9; roughness: 0.25 }
                    PrincipledMaterial { id: matEquipmentRubber; baseColor: Theme.replayEquipmentRubber; metalness: 0.0; roughness: 0.9 }
                    PrincipledMaterial { id: matEquipmentGrip; baseColor: Theme.replayEquipmentGrip; metalness: 0.0; roughness: 0.85 }
                    PrincipledMaterial { id: matEquipmentTrim; baseColor: Theme.replayEquipmentTrim; metalness: 0.3; roughness: 0.4 }
                }

                // Mirror-side copy: only multi-instance templates (left oar,
                // left ski, second wheel) are shown; everything else is hidden.
                // The material declarations live on the primary copy; this one
                // references them by id in the walkRigs material assignment.
                Rigs {
                    id: rigsMirror
                    visible: Replay.loadState !== "error"
                }

                // Blender Phase 2: the authored shell and sculls under the
                // V3 rowing names and roles (rowing_shell.rs checks them at
                // build time). The walk hides the V3 pack's own rowing nodes
                // and places these instead; the mirror copy gives the left
                // oar and blade.
                RowingRig {
                    id: rowingRig
                    visible: Replay.loadState !== "error"
                }
                RowingRig {
                    id: rowingRigMirror
                    visible: Replay.loadState !== "error"
                }

                // Blender Phase 6: the SkiErg pole at the solver's length,
                // under the V3 pole leaves' names and roles (ski_pole.rs
                // checks them at build time). The walk hides the V3 pack's
                // pole leaves and caches these instead; the mirror copy is
                // the left pole.
                SkiPole {
                    id: skiPole
                    visible: Replay.loadState !== "error"
                }
                SkiPole {
                    id: skiPoleMirror
                    visible: Replay.loadState !== "error"
                }

                // The athlete's materials keep its authored PBR values
                // (build.rs binds them); the palette gives their colours,
                // and the sport its outfit (ADR 0026).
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
                    visible: Replay.loadState !== "error"
                }
            }
        }

        // ---- Ghost group (on the ghost loop, inside the same View3D) ----
        Node {
            id: ghostCourseNode
            visible: Replay.hasGhost
            Node {
                id: ghostRigGroup
                Rigs {
                    id: ghostRigs
                    visible: Replay.hasGhost && Replay.loadState !== "error"

                    // Ghost material variants: equipment goes 45% opacity
                    // (materialSpecs.ghostOpacity), and the ghost painted
                    // equipment uses the ghost paint colour. The ghost
                    // athlete's are its own (see the Athlete below).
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
                }
                RowingRig {
                    id: ghostRowingRig
                    visible: Replay.hasGhost && Replay.loadState !== "error"
                }
                RowingRig {
                    id: ghostRowingRigMirror
                    visible: Replay.hasGhost && Replay.loadState !== "error"
                    // The left ghost blade's mirrored winding (see walkRigs).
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
                // The water under the rival's open cockpit (RowingWaterWell).
                RowingWaterWell {
                    visible: Replay.sportIndex === 0 && Replay.loadState !== "error"
                    water: rowingWater
                }
                // The ghost athlete: its body opaque, its shorts and trim at
                // 45% (the web's athlete depth rule).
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
                    visible: Replay.hasGhost && Replay.loadState !== "error"
                }
            }
        }

        // Blender Phase 7: the wake, catch spray and drive mist, as Qt Quick
        // 3D Particles on the lane nodes. Rust says when; Qt owns the rest.
        WaterEffects {
            id: waterEffects
            // Not in the water's mirror image (ADR 0016).
            layers: ContentLayer.Layer1
            liveLane: courseNode
            ghostLane: ghostCourseNode
            liveRig: rigGroup
            ghostRig: ghostRigGroup
            liveHull: hullNode
            ghostHull: ghostHullNode
            quick3dFunctional: replayRoot.quick3dFunctional
        }

        // Drive Replay.tick from the rendering loop, but only while something
        // moves: playback, or a short settle after a change made while
        // paused (#93). A still scene renders on demand. On macOS (cocoa,
        // Metal) a running FrameAnimation keeps the window rendering at the
        // display rate, 120 frames/s for a paused replay; under Xvfb +
        // llvmpipe it fires only on frames something else caused, so the
        // settle asks the View3D for each of its frames itself (a window
        // update alone does not re-render a View3D that is not dirty).
        FrameAnimation {
            running: replayRoot.visible && Replay.hasWorkout
                     && Replay.loadState === "ready"
                     && (Replay.playing || replayRoot.settleFrames > 0)
            onTriggered: {
                Replay.tick(frameTime)
                if (Replay.playing) {
                    // Feed the governor with the Quick 3D render pass cost
                    // of playback; a still scene says nothing about it.
                    Replay.sampleRenderTime(scene.renderStats.frameTime)
                } else if (replayRoot.settleFrames > 0) {
                    replayRoot.settleFrames -= 1
                    if (replayRoot.settleFrames > 0) {
                        scene.update()
                    }
                }
                // Bench: collect renderStats.frameTime for measurement,
                // plus wall-clock delta for cross-check.
                if (replayRoot.benchCollecting) {
                    replayRoot.benchSample(scene.renderStats.frameTime)
                    if (replayRoot.benchWarmup <= 0)
                        replayRoot.benchWallSample(frameTime * 1000)
                }
            }
        }

        Component.onCompleted: {
            replayRoot.trace("scene.create")
            scene.rebuildSky()
            replayRoot.setupScene()
        }
    }

    // ---- HUD hit areas (round 3's 2f) ----
    // Touch needs a larger target than a pointer: every HUD control answers
    // within at least `minimumTarget` px each way. The mask reaches past the
    // control's edges, so its compact visual and its place in the layout
    // stay as they are; `reachX` caps the sideways reach where another
    // control or the times sit beside it, so no two hit areas overlap.
    // The mask alone is not enough: Qt 6.11 leaves an item out of pointer
    // delivery when the point is outside its rectangle grown by its pointer
    // handlers' largest margin, before it asks the mask
    // (QQuickDeliveryAgentPrivate::eventTargets). So each control also
    // carries a passive `HitMargin` whose margin reaches as far as its mask.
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

    // ---- Transport HUD (ADR 0013, 0015) ----
    // Floating controls over the scene: play / pause, elapsed time, the
    // scrubber, total time and distance; then the speed, the metric chips
    // and the race gap, which move under the speed where the two do not fit
    // side by side (a compact window); the verdict gets its own line when a
    // ghost finishes. The controls are the style's (ADR 0015); the panel,
    // the times, the chips and the verdict are content, drawn as before.
    // Back navigation is the toolbar's leading button (Main.qml). The HUD is
    // opaque, on the grouped surface: translucent, text on it fell below AA
    // over dark parts of the scene. All text is pre-rendered in Rust
    // (Replay.hudText). While playing it hides after about 3 s without
    // pointer movement (see "HUD auto-hide" below).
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

        // The verdict: parts[0] is win / lose / tie (locale ids from the web).
        readonly property var verdictParts: Replay.verdictText.split("|")
        readonly property bool compactGap: Theme.widthClass(replayRoot.width) === Theme.widthCompact
        // The race gap as the web words it: parts[0] is ahead / behind, the
        // metres fill the locale's {m} and the seconds, formatted in Rust
        // with their unit, follow in brackets. Empty without a ghost.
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

            // Each row of controls is at least the minimum target tall, so
            // the controls' hit areas fit inside their rows and never reach
            // the next one (a style with smaller controls, Fusion, would
            // otherwise overlap them by a couple of pixels).
            RowLayout {
                Layout.fillWidth: true
                Layout.minimumHeight: replayRoot.minimumTarget
                spacing: Theme.spacingMedium

                // Play / pause: a command button showing the platform's play
                // or pause symbol, as the transport state has it.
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

                // The times and the distance keep their width; the
                // scrubber gives way in a narrow window.
                Label {
                    Layout.minimumWidth: implicitWidth
                    text: replayRoot.clockText
                    font: Theme.tabularBody
                    color: Theme.textPrimary
                    Accessible.name: text
                }

                // The scrubber stays the HUD's own (ADR 0015: the HUD is
                // content). The macOS style's slider draws its track beyond
                // the knob at 243 on the HUD's 244 grey, so the rest of the
                // workout vanished. Its hit area reaches up and down to the
                // minimum target, not sideways, where the times sit.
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

            // The speed beside the chips, or above them where the two need
            // more than the HUD's width. The switch back waits for some
            // spare room, so a value that widens during playback cannot
            // flip the layout back and forth.
            GridLayout {
                id: hudLower

                property bool needsStack: false
                readonly property bool stacked: hud.compactGap || needsStack
                readonly property real needed: speedControl.implicitWidth + columnSpacing
                                               + chipRow.implicitWidth
                // The room the HUD gives the row, not the row's own width:
                // side by side the row is never narrower than its two
                // columns' minimum, which can equal `needed`, so its own
                // width would never show that they do not fit.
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

                // The speed (design.md, "SegmentedControl, per use"): the
                // style's tool buttons, checkable in an exclusive group and
                // all as wide as the widest, at least the minimum target. One
                // tab stop, the checked choice, as in a radio group: the
                // arrows move the choice while it has focus, and neither they
                // nor Space reach the window's seek and play shortcuts then.
                RowLayout {
                    id: speedControl
                    property int focusedIndex: -1

                    // Every choice is as wide as the widest label in bold,
                    // the checked choice's weight, so a change of speed moves
                    // nothing (a layout's uniform cells take the mean), and
                    // at least the minimum target.
                    readonly property real choiceWidth: {
                        var widest = replayRoot.minimumTarget
                        for (var i = 0; i < speedRepeater.count; ++i) {
                            var choice = speedRepeater.itemAt(i)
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
                            var base = speedRepeater.count > 0 ? speedRepeater.itemAt(0).font
                                                               : Qt.application.font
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
                    // while a different choice owns keyboard focus.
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

                    // A nested layout fills by default; the choices keep
                    // their own width.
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
                            // The checked choice's label is bold as well as on the
                            // style's checked wash: Basic's wash differs from the
                            // others by 1.4:1 in light and 1.05:1 in dark, too
                            // little to carry the choice alone.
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

                // Beside the speed as tall as it, so its items centre in the
                // row exactly as they did in one RowLayout. At its own
                // height (a layout's maximum comes from its items, so
                // fillHeight cannot stretch it) the grid centred it at a
                // rounded 2 px, and the race gap sat 1 px lower.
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

                    // Beside the speed the chips sit at the trailing edge,
                    // under it at the leading edge.
                    Item {
                        Layout.fillWidth: true
                        visible: !hudLower.stacked
                    }

                    // Metric chips: the web gauge caption above the tabular
                    // value in its Metric Mapping Rule colour (the caption
                    // names the metric, so the colour is never the only cue).
                    // The model is constant and each chip reads its value by
                    // index, so a new frame updates two labels in place; a
                    // model built from the values would rebuild the chips
                    // whenever one changed.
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

                    // Race gap: the web's words and ▲ / ▼ glyph (visible
                    // when a ghost is loaded).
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

            // Long translations get the full compact HUD width rather than
            // competing with all four metric chips on the same line.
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

            // Race verdict at finish (locale ids from the web): the words
            // carry the result, the colour only repeats it. The rival is
            // always a past session here (the port has no pace or file
            // ghost), named by its date and distance as on the web (#79).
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

    // ---- HUD auto-hide ----
    // While playing, the HUD fades out after about 3 s without pointer
    // movement, and the pointer hides with it. Any pointer movement, a tap,
    // a replay key, a focus change or a pause brings it back (instantly
    // under reduce motion). It never hides while keyboard focus is inside it.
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
    // The one state in which the HUD may hide: shown, playing, and keyboard
    // focus elsewhere. Every change of it (play or pause, the route shown or
    // left, focus into or out of the HUD) wakes the HUD.
    readonly property bool hudMayHide: visible && Replay.playing && !hudHasFocus

    // Shows the HUD and restarts the countdown, only while it may hide.
    // Timer.restart() starts a stopped timer whatever a `running` binding
    // says, so the countdown is driven here alone, never by a binding.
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
    // Quick delivers a synthetic hover event at the last pointer position
    // after every frame that changed an item
    // (QQuickDeliveryAgentPrivate::flushFrameSynchronousEvents, on by
    // default), and waking on those kept the HUD up forever.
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

    // Error / loading overlay (when no workout is loaded): the message and
    // the way back, on the HUD's surface.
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
            // The same way back as the toolbar's button, by the same name.
            Button {
                Layout.alignment: Qt.AlignHCenter
                text: Tr.t("common.back")
                Accessible.name: text
                onClicked: Library.closeReplay()
            }
        }
    }

    // ---- Keyboard shortcuts (web replay transport keys) ----
    // Every one of them also brings the HUD back.
    Shortcut { id: playShortcut; enabled: replayRoot.visible && Replay.hasWorkout; sequence: "Space"; onActivated: { Replay.toggle(); replayRoot.wakeHud() } }
    Shortcut { enabled: replayRoot.visible && Replay.hasWorkout; sequence: "Left"; onActivated: { Replay.seekBy(-10); replayRoot.wakeHud() } }
    Shortcut { enabled: replayRoot.visible && Replay.hasWorkout; sequence: "Right"; onActivated: { Replay.seekBy(10); replayRoot.wakeHud() } }
    Shortcut { enabled: replayRoot.visible && Replay.hasWorkout; sequence: "Shift+Left"; onActivated: { Replay.seekBy(-30); replayRoot.wakeHud() } }
    Shortcut { enabled: replayRoot.visible && Replay.hasWorkout; sequence: "Shift+Right"; onActivated: { Replay.seekBy(30); replayRoot.wakeHud() } }
    Shortcut { enabled: replayRoot.visible && Replay.hasWorkout; sequence: "["; onActivated: { Replay.stepSpeed(-1); replayRoot.wakeHud() } }
    Shortcut { enabled: replayRoot.visible && Replay.hasWorkout; sequence: "]"; onActivated: { Replay.stepSpeed(1); replayRoot.wakeHud() } }
    Shortcut { enabled: replayRoot.visible && Replay.hasWorkout; sequences: ["Home", "0"]; onActivated: { Replay.seek(0); replayRoot.wakeHud() } }

    // ---- On-demand rendering while paused (#93) ----
    // A change made while paused (a seek, the sport, tier or scheme, a
    // ghost, the viewport) renders on its own, because it changes the
    // scene. The tick animation then runs a few frames more, each one
    // asking the View3D for a render: buffer uploads and the sky's light
    // probe can take more than one frame to land. After that the scene is
    // still and renders nothing until the next change. The HUD's fade runs
    // its own animation.
    readonly property int settleFrameCount: 6
    property int settleFrames: 0
    function settle() {
        if (!Replay.playing) {
            settleFrames = settleFrameCount
        }
    }
    // Leaving the route pauses the replay. It reloads from the start when
    // the route opens again, so ticking it out of sight only cost frames.
    onVisibleChanged: {
        if (!visible) {
            Replay.pause()
        }
        trace("scene.visible", "value=" + visible)
        if (visible)
            traceFrames = 0
    }

    // ---- Replay-entry trace (ROWPLAY_REPLAY_TRACE, issue #67) ----
    // Log points on the trace's clock (backend::trace): the sky rebuild,
    // setupScene, material validation, the rule walk and the venue walk mark
    // their start and end where they run, and the handler below logs the
    // window's first frames after the route is shown, each with the View3D's
    // own statistics of the last frame it rendered. Quick 3D keeps those per
    // frame and its getters read them without a notification, so they are
    // the latest frame's. The handler runs on the GUI thread (frameSwapped
    // is a render-thread signal, queued here), before the next frame can
    // sync. `gen` and `pipe` are running totals in ms since start-up: shader
    // generation (Quick 3D's material shaders, cache misses only) and
    // pipeline creation (QRhi: shader compilation or cache lookups).
    //
    // The sport is read when called: a binding would still hold the previous
    // sport inside the handlers that a sport switch runs.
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
            var stats = scene.renderStats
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

    // ---- Connections ----
    Connections {
        target: Replay
        function onFrameChanged() {
            replayRoot.applyFrame()
            replayRoot.settle()
        }
        function onReplayChanged() {
            if (Replay.loadState === "ready") {
                replayRoot.applySceneRules()
                // Venue: all tier/quality/sport notifications share one
                // signal, so detect what actually changed.
                replayRoot.syncVenue()
            }
            replayRoot.settle()
        }
        function onPlaybackChanged() { replayRoot.settle() }
    }
    onWidthChanged: Replay.setViewport(width, height)
    onHeightChanged: Replay.setViewport(width, height)

    // ---- roleId → material ----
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
    // Ghost material variant: same keys, but equipment and athlete trim/shorts
    // get 45% opacity (the web's athlete depth rule).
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

    // ---- helpers ----
    function quatFromFrame(f, i) {
        return Qt.quaternion(f[i + 3], f[i], f[i + 1], f[i + 2])
    }
    function vec3FromFrame(f, i) {
        return Qt.vector3d(f[i], f[i + 1], f[i + 2])
    }


    // ---- setupScene ----
    function setupScene() {
        trace("setup.begin", "sport=" + traceSport())
        var list = Replay.anchors
        for (var i = 0; i < list.length; ++i)
            anchorsByTemplate[list[i].template] = list[i]
        var mlist = Replay.mirrorAnchors
        for (var i = 0; i < mlist.length; ++i)
            mirrorByTemplate[mlist[i].template] = mlist[i]
        // Joint-node lookup (walk the athlete subtree).
        var jn = []
        for (var j = 0; j < semanticBones.length; ++j) jn.push(null)
        walkForJoints(athlete, jn)
        jointNodes = jn
        validateJoints()
        // Ghost joint lookup.
        var gjn = []
        for (var k = 0; k < semanticBones.length; ++k) gjn.push(null)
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
        // The key light's shadow roles, as the web flags its objects: the
        // live athlete casts and receives, the live equipment only casts,
        // the ghost does neither (renderer3d.ts, `finalizeAvatar`). A Qt
        // Quick 3D Model casts and receives by default, three.js meshes
        // neither; the venue's roles come with its walk (#96).
        setShadowRoles(athlete, true, true)
        setShadowRoles(rigs, true, false)
        setShadowRoles(rigsMirror, true, false)
        setShadowRoles(rowingRig, true, false)
        setShadowRoles(rowingRigMirror, true, false)
        setShadowRoles(ghostAthlete, false, false)
        setShadowRoles(ghostRigs, false, false)
        setShadowRoles(ghostRigsMirror, false, false)
        setShadowRoles(ghostRowingRig, false, false)
        setShadowRoles(ghostRowingRigMirror, false, false)
        setLodBias(athlete, athleteLodBias)
        setLodBias(ghostAthlete, athleteLodBias)
        venueSchemeCached = Replay.schemeDark
        syncVenue()
        Replay.reportReady()
        trace("setup.end", "sport=" + traceSport())
    }

    function setShadowRoles(node, casts, receives) {
        if (!node) return
        if (node.castsShadows !== undefined) {
            node.castsShadows = casts
            node.receivesShadows = receives
        }
        var ch = node.children
        for (var i = 0; ch && i < ch.length; ++i) setShadowRoles(ch[i], casts, receives)
    }

    // The athlete's meshes carry automatic levels of detail (build.rs), and
    // Qt picks one per view from the size it covers on screen. A bias below 1
    // keeps more detail for longer; 0 draws the full mesh. It is set on the
    // Models, so the scene's camera and the water's mirror camera both use it.
    readonly property real athleteLodBias: 0.25
    function setLodBias(node, bias) {
        if (!node) return
        if (node.levelOfDetailBias !== undefined)
            node.levelOfDetailBias = bias
        var ch = node.children
        for (var i = 0; ch && i < ch.length; ++i) setLodBias(ch[i], bias)
    }

    // The close-up lens the captures judge the athlete through. It draws the
    // full meshes: from 2.4 m, the bias above still takes a coarser level.
    function gateSetCloseup(on) {
        camera.levelOfDetailBias = on ? 0 : 1
        Replay.setCloseupCamera(on)
    }

    // Gate hooks: the vertices each view drew in its last frame, with either
    // athlete held at full detail. The difference from the same frame as the
    // scene draws it is what that athlete's levels save in that view.
    property bool gateRenderStats: false
    function gateLodDraw(athleteFull, ghostFull) {
        gateRenderStats = true
        setLodBias(athlete, athleteFull ? 0 : athleteLodBias)
        setLodBias(ghostAthlete, ghostFull ? 0 : athleteLodBias)
    }
    function gateRedraw() {
        scene.update()
        mirrorView.update()
    }
    function gateDrawnVertices() {
        return "main=" + scene.renderStats.drawVertexCount
               + " mirror=" + (mirrorView.wanted ? mirrorView.renderStats.drawVertexCount : 0)
    }

    function walkForJoints(node, list) {
        if (!node) return
        for (var j = 0; j < semanticBones.length; ++j) {
            if (node.objectName === semanticBones[j]) { list[j] = node; break }
        }
        var ch = node.children
        for (var i = 0; ch && i < ch.length; ++i) walkForJoints(ch[i], list)
    }

    // The shoulder half-angle helpers' nodes under `root`, left then right.
    function deformationNodes(root) {
        var names = Replay.shoulderHalfNames
        var byName = {}
        collectNodesByName(root, byName)
        var nodes = []
        for (var i = 0; i < names.length; ++i) {
            if (byName[names[i]] !== undefined) nodes.push(byName[names[i]])
            else console.warn("replay: unresolved shoulder helper:", names[i])
        }
        return nodes
    }

    // Gate hook (ADR 0025): where forcing the shoulder shapes may change the
    // picture, as "x,y" points in fractions of `target`'s size. Each probed
    // vertex is skinned with the joint nodes and inverse bind poses Qt skins
    // it with, at rest and forced, and the line between the two is sampled
    // every 4 px.
    function gateShapeRegion(target) {
        var skin = skinOf(athlete)
        if (!skin) return ""
        // The scene's one camera, which Quick 3D finds by itself to draw;
        // mapFrom3DScene needs it named.
        scene.camera = camera
        var matrices = []
        for (var j = 0; j < skin.joints.length; ++j)
            matrices.push(skin.joints[j].sceneTransform.times(skin.inverseBindPoses[j]))
        var v = Replay.correctiveProbeVertices()
        function projected(i, from) {
            var p = Qt.vector3d(v[i + from], v[i + from + 1], v[i + from + 2])
            var sum = Qt.vector3d(0, 0, 0)
            for (var k = 0; k < 4; ++k) {
                var weight = v[i + 10 + k]
                if (weight > 0)
                    sum = sum.plus(matrices[v[i + 6 + k]].times(p).times(weight))
            }
            var at = scene.mapFrom3DScene(sum)
            return scene.mapToItem(target, at.x, at.y)
        }
        var cells = {}
        for (var i = 0; i < v.length; i += 14) {
            var a = projected(i, 0)
            var b = projected(i, 3)
            var steps = Math.max(1, Math.ceil(Math.hypot(b.x - a.x, b.y - a.y) / 4))
            for (var s = 0; s <= steps; ++s) {
                var x = a.x + (b.x - a.x) * s / steps
                var y = a.y + (b.y - a.y) * s / steps
                cells[Math.round(x / 2) * 2 + " " + Math.round(y / 2) * 2] = true
            }
        }
        return Object.keys(cells).map(function(cell) {
            var at = cell.split(" ")
            return (at[0] / target.width).toFixed(5) + "," + (at[1] / target.height).toFixed(5)
        }).join(" ")
    }

    // The skin of the first skinned model under `node`.
    function skinOf(node) {
        if (!node) return null
        if (node.skin) return node.skin
        var ch = node.children
        for (var i = 0; ch && i < ch.length; ++i) {
            var skin = skinOf(ch[i])
            if (skin) return skin
        }
        return null
    }

    // The corrective shapes' morph targets of an Athlete, frame order. Qt
    // reads a model's first targets only, as many as its mesh has shapes,
    // and those are the ones the generated component lists (build.rs).
    function correctiveList(root) {
        var targets = []
        for (var i = 0; i < root.correctives.length; ++i) targets.push(root.correctives[i])
        if (targets.length !== 0 && targets.length !== fl.correctiveCount)
            console.warn("replay: the athlete has", targets.length, "corrective shapes, the frame",
                         fl.correctiveCount)
        return targets
    }

    // Assign one frame's deformation block: a weight per corrective shape
    // and a rotation per shoulder helper, as Rust computed them.
    function applyDeformation(f, targets, halves) {
        for (var c = 0; c < targets.length; ++c) targets[c].weight = f[fl.correctives + c]
        if (halves.length === 2) {
            halves[0].rotation = quatFromFrame(f, fl.shoulderHalfLeft)
            halves[1].rotation = quatFromFrame(f, fl.shoulderHalfRight)
        }
    }

    // Check that every semantic bone resolves to a real joint node.
    function validateJoints() {
        var missing = []
        for (var j = 0; j < semanticBones.length; ++j) {
            if (!jointNodes[j]) missing.push(semanticBones[j])
        }
        if (missing.length > 0)
            console.warn("replay: unresolved semantic joints:", missing.join(", "))
        return missing.length === 0
    }

    // ---- validateMaterials (same as 5a) ----
    function validateMaterials() {
        var specs = Replay.materialSpecs
        for (var i = 0; i < specs.length; ++i) {
            var spec = specs[i]
            var mat = byRole[spec.id]
            if (mat === undefined) {
                Replay.reportError("no QML material for role " + spec.id); return false
            }
            if (mat.metalness !== spec.metalness || mat.roughness !== spec.roughness) {
                Replay.reportError("material " + spec.id + " drift"); return false
            }
        }
        return true
    }

    // ---- applySceneRules (materials + visibility + placement) ----
    // The V3 pack's nodes the authored equipment replaces: the rowing
    // templates and blade (the shell, Blender Phase 2) and the pole's three
    // leaves (the pole, Blender Phase 6).
    readonly property var replacedByAuthored: /^equipment:(row:|ski:pole-)/
    property int materialsApplied: 0
    property int templatesPlaced: 0
    property int leavesHidden: 0

    onSportPrefixChanged: { if (Replay.loadState === "ready") applySceneRules() }

    function applySceneRules() {
        trace("rules.begin", "sport=" + traceSport())
        materialsApplied = 0; templatesPlaced = 0; leavesHidden = 0
        seatNode = null; boatNode = null; hullNode = null
        drivetrainNode = null; frameNode = null
        oarRigNode = null; oarRigMirror = null
        wheelAssemblyNode = null; wheelMirror = null
        bladeNodes = {}; poleShaftNodes = {}; poleGripNodes = {}; poleBasketNodes = {}
        // The V3 pack's rowing nodes and pole leaves give way to the
        // authored shell's and pole's.
        walkRigs(rigs, anchorsByTemplate, false, undefined, replacedByAuthored)
        walkRigs(rigsMirror, mirrorByTemplate, true, undefined, replacedByAuthored)
        walkRigs(rowingRig, anchorsByTemplate, false)
        walkRigs(rowingRigMirror, mirrorByTemplate, true)
        walkRigs(skiPole, anchorsByTemplate, false)
        walkRigs(skiPoleMirror, mirrorByTemplate, true)
        // Ghost rigs: same materials and anchors, separate node caches.
        // Save and restore the player caches around the ghost walk.
        var savedSeat = seatNode, savedBoat = boatNode, savedHull = hullNode
        var savedDrive = drivetrainNode, savedFrame = frameNode
        var savedOar = oarRigNode, savedOarM = oarRigMirror
        var savedWheel = wheelAssemblyNode, savedWheelM = wheelMirror
        var savedBlade = bladeNodes, savedShaft = poleShaftNodes
        var savedGrip = poleGripNodes, savedBasket = poleBasketNodes
        seatNode = null; boatNode = null; hullNode = null; drivetrainNode = null; frameNode = null
        oarRigNode = null; oarRigMirror = null
        wheelAssemblyNode = null; wheelMirror = null
        bladeNodes = {}; poleShaftNodes = {}; poleGripNodes = {}; poleBasketNodes = {}
        walkRigs(ghostRigs, anchorsByTemplate, false, ghostByRole, replacedByAuthored)
        walkRigs(ghostRigsMirror, mirrorByTemplate, true, ghostByRole, replacedByAuthored)
        walkRigs(ghostRowingRig, anchorsByTemplate, false, ghostByRole)
        walkRigs(ghostRowingRigMirror, mirrorByTemplate, true, ghostByRole)
        walkRigs(ghostSkiPole, anchorsByTemplate, false, ghostByRole)
        walkRigs(ghostSkiPoleMirror, mirrorByTemplate, true, ghostByRole)
        ghostSeatNode = seatNode; ghostOarRigNode = oarRigNode; ghostHullNode = hullNode
        ghostOarRigMirror = oarRigMirror; ghostWheelNode = wheelAssemblyNode
        ghostWheelMirror = wheelMirror; ghostDrivetrainNode = drivetrainNode
        ghostBladeNodes = bladeNodes; ghostPoleShaftNodes = poleShaftNodes
        ghostGripNodes = poleGripNodes; ghostBasketNodes = poleBasketNodes
        // Restore player caches.
        seatNode = savedSeat; boatNode = savedBoat; hullNode = savedHull
        drivetrainNode = savedDrive; frameNode = savedFrame
        oarRigNode = savedOar; oarRigMirror = savedOarM
        wheelAssemblyNode = savedWheel; wheelMirror = savedWheelM
        bladeNodes = savedBlade; poleShaftNodes = savedShaft
        poleGripNodes = savedGrip; poleBasketNodes = savedBasket
        console.log("replay scene rules:", materialsApplied, "materials,",
                    templatesPlaced, "templates placed,", leavesHidden, "leaves hidden")
        walkGripHelpers()
        equipmentCheck()
        trace("rules.end", "sport=" + traceSport() + " materials=" + materialsApplied
              + " templates=" + templatesPlaced)
    }

    // Finger grip table (Phase 7): the backend solves each sport's digit
    // closure once per sport switch and exposes the helpers' names and their
    // final local rotations, four floats each (x, y, z, w). Nothing else
    // animates the finger helpers and the per-frame bundle only carries the
    // 19 semantic joints, so one application per sport walk sticks. Ghost
    // rigs share the helper names and get the same table.
    function collectNodesByName(node, map) {
        if (!node) return
        if (node.objectName && node.rotation !== undefined) map[node.objectName] = node
        var ch = node.children
        for (var i = 0; ch && i < ch.length; ++i) collectNodesByName(ch[i], map)
    }

    function walkGripHelpers() {
        var names = Replay.gripHelpers
        var q = Replay.gripPoses
        var playerMap = {}, ghostMap = {}
        collectNodesByName(athlete, playerMap)
        collectNodesByName(ghostAthlete, ghostMap)
        var found = 0, missing = []
        for (var i = 0; i < names.length; ++i) {
            var quat = Qt.quaternion(q[4 * i + 3], q[4 * i], q[4 * i + 1], q[4 * i + 2])
            var posed = false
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

    // Structural equipment inventory — fixed counts from the V3 contract's
    // anchor table. The gate test asserts every line against these numbers so
    // missing geometry fails loudly.
    function equipmentCheck() {
        // Fixed inventory per sport, derived from the V3 contract's anchor
        // table (assets/replay/README.md):
        //   RowErg:  1 boat + its hull + 2 oars + 2 blades + 1 seat = 7
        //   SkiErg:  2 skis + 2×3 pole-parts                        = 8
        //   BikeErg: 1 frame + 1 drivetrain + 2 wheels               = 4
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
                ["ski-right",     true],   // always placed by primary walk
                ["ski-left",      true],   // always placed by mirror walk
                ["shaft-right",  !!poleShaftNodes["right"]],
                ["shaft-left",   !!poleShaftNodes["left"]],
                ["grip-right",   !!poleGripNodes["right"]],
                ["grip-left",    !!poleGripNodes["left"]],
                ["basket-right", !!poleBasketNodes["right"]],
                ["basket-left",  !!poleBasketNodes["left"]],
            ]
        } else if (sportPrefix === "equipment:bike:") {
            inventory = [
                ["frame",        frameNode !== null],
                ["drivetrain",   drivetrainNode !== null],
                ["wheel-front",  wheelAssemblyNode !== null],
                ["wheel-rear",   wheelMirror !== null],
            ]
        }
        var present = 0
        for (var i = 0; i < inventory.length; ++i) {
            if (inventory[i][1]) present += 1
            else console.warn("replay equipment missing:", inventory[i][0])
        }
        var sportTag = ["row", "ski", "bike"][Replay.sportIndex]
        console.log("replay equipment " + sportTag + ":", present, "of", inventory.length)
        // Tier readback: log the actual applied scene settings so the bench
        // and gate can verify the tier picker is reaching the renderer.
        var ts = Replay.tierSettings
        var sets = ts ? ts.textureSets : []
        var tierTag = ["low", "medium", "high", "ultra"][Replay.qualityIndex] || "medium"
        console.log("replay tier " + tierTag + ": msaa="
                    + scene.environment.antialiasingMode
                    + " aaQuality=" + scene.environment.antialiasingQuality
                    + " specularAA=" + scene.environment.specularAAEnabled
                    + " shadow=" + keyLight.castsShadow)
        console.log("replay textures " + sportTag + " " + tierTag + ":", sets.length, "sets",
                    sets.length > 0 ? sets.join(",") : "(none)")
    }

    // ---- Venue (Phase 6b) ----
    // The twelve baked variants are instantiated statically inside the scene
    // (venueRoot); exactly the (sport, effective tier) match is visible. Each
    // variant is walked once, on first show: balsam's materials take the
    // scheme's colour, their vertex colours and the tier's textures from the
    // variant's `venueMaterials`, and each instance-group archetype takes its
    // `FileInstancing` table from `venueGroups` (build.rs writes both from the
    // vendored contract). The registries live for the whole session, and
    // textures are shared by source.
    // The web rower venue's nodes the authored rowing assets replace: the
    // painted water overlays (Phase 1) and the land and vegetation (Phase 3).
    readonly property var replacedVenueNode:
        /:(apron|ripple|reflection|sun-glint|mist-band|shoreline|horizon-far|horizon-mid|valley-ridges|pines|pine-trunks|broadleaves|campus-path|basin-center|finish-tower|launch-dock|regatta-pavilion|boathouse|timing-tower|course-bridge|distance-posts|wetland-boardwalk|wetland-hide)/
    // The materials the walks styled, by variant and name, which a scheme
    // change re-colours.
    property var venueMaterials: ({})
    property var venueTextureCache: ({})
    property var venueWalked: ({})
    // Per variant, the instanced Models the walk set up, which its draw
    // inventory reads back.
    property var venueInstanceDraws: ({})
    property bool venueSchemeCached: false
    // The tier's normal-map flag for the walk in progress, read once per walk
    // instead of converting Replay.tierSettings for every texture slot.
    property bool venueNormalMaps: false

    function syncVenue() {
        if (Replay.loadState !== "ready") return
        var key = Replay.sportIndex + "|" + Replay.effectiveQuality
        if (venueWalked[key] === true) {
            if (venueSchemeCached !== Replay.schemeDark) {
                venueSchemeCached = Replay.schemeDark
                retintVenue()
            }
            return
        }
        venueWalked[key] = true
        venueSchemeCached = Replay.schemeDark
        var tiers = Replay.tierSettings
        venueNormalMaps = !!(tiers && tiers.normalMaps)
        // The twelve variants sit inside venueRoot in (sport asc, tier asc)
        // declaration order.
        var item = venueRoot.children[Replay.sportIndex * 4 + Replay.effectiveQuality]
        if (!item || item.venueMaterials === undefined) {
            failVenue("no static component for " + key)
            return
        }
        trace("venue.walk.begin", "sport=" + traceSport() + " tier=" + Replay.effectiveQuality)
        applyVenue(item, key)
        trace("venue.walk.end", "sport=" + traceSport() + " tier=" + Replay.effectiveQuality)
    }

    function failVenue(reason) {
        var sportTag = ["row", "ski", "bike"][Replay.sportIndex]
        console.warn("replay venue FAILED " + sportTag + ":", reason)
        Replay.reportError("venue load failed: " + reason)
    }

    function venueBaseColor(entry) {
        return RowingStyle.venueColor(entry.name, Replay.schemeDark ? entry.dark : entry.light)
    }

    // Style one of balsam's materials from the variant's data, once per
    // variant: its Models share balsam's materials, and a material's texture
    // bindings count once. Returns the bindings applied.
    function styleVenueMaterial(item, key, material) {
        var name = material.objectName
        if (venueMaterials[key + "|" + name] !== undefined) return 0
        var spec = item.venueMaterials[name]
        if (spec === undefined) {
            failVenue("no data for material " + name)
            return 0
        }
        var entry = { material: material, name: name, light: spec.light, dark: spec.dark }
        venueMaterials[key + "|" + name] = entry
        material.baseColor = Qt.color(venueBaseColor(entry))
        if (spec.vertexColors) material.vertexColorsEnabled = true
        return bindVenueTextures(material, spec)
    }

    // Tier-gated texture binding (R3.1): the variant's data holds exactly the
    // bindings its tier makes — none at Low (the web builds those variants
    // with no slots at all), procedural-only at Medium, sets at High, plus
    // normals at Ultra. Texture objects are shared across variants by source
    // (the same Poly Haven derivative). UV repeat is already baked into the
    // GLB's UVs; textures must repeat for tiles beyond 0–1. The data keeps
    // the web's slot names; Qt's diffuse slot is `baseColorMap`.
    function bindVenueTextures(material, spec) {
        var textures = spec.textures
        if (!textures) return 0
        var bindings = 0
        for (var slot in textures) {
            if (slot === "normalMap" && !venueNormalMaps) continue
            var source = textures[slot]
            var texture = venueTextureCache[source]
            if (texture === undefined) {
                texture = Qt.createQmlObject(
                    "import QtQuick3D; Texture { tilingModeHorizontal: Texture.Repeat; tilingModeVertical: Texture.Repeat }",
                    venueRoot, "venueTexture")
                texture.source = source
                venueTextureCache[source] = texture
            }
            material[slot === "map" ? "baseColorMap" : slot] = texture
            if (slot === "normalMap" && spec.normalStrength !== undefined)
                material.normalStrength = spec.normalStrength
            bindings += 1
        }
        return bindings
    }

    // Walk one static venue variant: style every Model's materials, and give
    // each instance-group archetype its table.
    function walkVenue(item, key, node) {
        var children = node.children
        var applied = 0
        for (var i = 0; children && i < children.length; ++i) {
            var child = children[i]
            // The continuous water surface replaces the old painted overlays,
            // RowingEnvironment (Blender Phase 3) the land and vegetation (the
            // banks, the horizon and ridge bands, the woodland and reeds), and
            // RowingDressing (Blender Phase 4) the structures (tower, pontoons,
            // dock, buildings, bridge, posts, boardwalk, hide) and the island.
            // Every rower venue node is therefore hidden; the walk still
            // styles its materials, so the venue texture counts hold.
            if (replacedByRowingAssets(child))
                child.visible = false
            if (child.instancing !== undefined && child.source !== undefined) {
                // The web's shadow flags (#96).
                var shadowFlags = Replay.venueShadowFlags(child.objectName)
                child.castsShadows = (shadowFlags & 1) !== 0
                child.receivesShadows = (shadowFlags & 2) !== 0
                var group = item.venueGroups[child.objectName]
                if (group !== undefined) {
                    // The archetype sits at identity (the baker premultiplied
                    // the group transform into the instance records).
                    child.instancing = group.instancing
                    venueInstanceDraws[key].push({ name: child.objectName, model: child,
                                                   group: group })
                }
                for (var m = 0; m < child.materials.length; ++m)
                    applied += styleVenueMaterial(item, key, child.materials[m])
            }
            applied += walkVenue(item, key, child)
        }
        return applied
    }

    function applyVenue(item, key) {
        venueInstanceDraws[key] = []
        var applied = walkVenue(item, key, item)
        var groupCount = 0
        var instances = 0
        for (var name in item.venueGroups) {
            groupCount += 1
            instances += item.venueGroups[name].instances
        }
        var sportTag = ["row", "ski", "bike"][Replay.sportIndex]
        console.log("replay venue " + sportTag + ":", item.venueNodes, "nodes,",
                    groupCount, "instanced groups,", instances, "instances,",
                    Object.keys(item.venueMaterials).length, "materials")
        var tierTag = ["low", "medium", "high", "ultra"][Replay.effectiveQuality] || "medium"
        console.log("replay venue " + sportTag + " textures " + tierTag + ":",
                    applied)
        logVenueDraws(item, key, sportTag, tierTag)
    }

    // The venue's draw inventory (#121): what the walk left drawable, read
    // back from the scene. Each of the variant's instance groups is drawn
    // (the walk gave its Model the group's table, and the Model is visible up
    // to the variant root), replaced (its Model hidden under a node that the
    // authored rowing assets replace) or broken (anything else, a group the
    // walk found no Model for included, which fails the venue). Reading a
    // table is Qt's: a FileInstancing reads it at the first scene sync, and
    // warns there if it cannot. The variant root's own visibility is its
    // selection binding, which may not have re-evaluated yet inside this
    // notification.
    function logVenueDraws(item, key, sportTag, tierTag) {
        var draws = venueInstanceDraws[key] || []
        var found = {}
        var shown = [0, 0], replaced = [0, 0], broken = []
        for (var d = 0; d < draws.length; ++d) {
            var draw = draws[d]
            found[draw.name] = true
            var node = draw.model
            while (node && node !== item && node.visible) node = node.parent
            if (node === item) {
                shown[0] += 1
                shown[1] += draw.group.instances
            } else if (hiddenByRowingAssets(draw.model, item)) {
                replaced[0] += 1
                replaced[1] += draw.group.instances
            } else {
                broken.push(draw.name)
            }
        }
        for (var name in item.venueGroups)
            if (found[name] !== true) broken.push(name)
        console.log("replay venue " + sportTag + " draws " + tierTag + ":",
                    shown[0], "instanced groups,", shown[1], "instances drawn;",
                    replaced[0], "groups,", replaced[1], "instances replaced;",
                    broken.length, "broken")
        if (broken.length > 0)
            failVenue("instance groups not drawn: " + broken.join(", "))
    }

    // The rule walkVenue hides a rower venue node by: the authored rowing
    // assets draw what it drew.
    function replacedByRowingAssets(node) {
        return node.visible !== undefined && !!node.objectName
            && node.objectName.indexOf("environment:rower:") === 0
            && replacedVenueNode.test(node.objectName)
    }

    // Whether a venue node is hidden only because the walk hid it or an
    // ancestor below the variant root for the rowing assets: every hidden
    // node on its chain must be one the walk hid.
    function hiddenByRowingAssets(node, item) {
        var hidden = false
        while (node && node !== item) {
            if (!node.visible) {
                if (!replacedByRowingAssets(node)) return false
                hidden = true
            }
            node = node.parent
        }
        return hidden && node === item
    }

    // Scheme change: re-colour the styled materials in place — no re-walk.
    function retintVenue() {
        for (var key in venueMaterials) {
            var entry = venueMaterials[key]
            entry.material.baseColor = Qt.color(venueBaseColor(entry))
        }
    }

    // Walk one balsam Rigs component: assign materials, show/hide by sport,
    // place templates at anchors, cache nodes for per-frame updates.
    // `isMirror` restricts the mirror copy to multi-instance templates only.
    // `replaced` hides the nodes whose names it matches without caching them
    // (the V3 pack's rowing equipment and pole leaves, replaced by the
    // authored shell and pole).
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
        // The hull Model carries a material role, so it takes the first
        // branch below; it is cached here, as the wake starts at its stern.
        if (!isMirror && node.objectName === "equipment:row:boat-assembly:hull") hullNode = node
        if (meta !== undefined) {
            if (node.materials !== undefined && matMap[meta.role] !== undefined) {
                node.materials = [matMap[meta.role]]
                if (!materialMap && node.objectName.indexOf("equipment:row:") === 0) {
                    var rowing = { "equipment-painted": rowingPaint,
                        "equipment-dark": rowingCarbon, "equipment-metal": rowingMetal,
                        "equipment-light": rowingBlade }
                    if (rowing[meta.role] !== undefined) node.materials = [rowing[meta.role]]
                }
                materialsApplied += 1
            }
            if (meta.slot !== null && meta.slot !== undefined) {
                // Equipment leaves belonging to the current sport are shown
                // and cached for per-frame positioning; everything else hidden.
                var leafBelongs = meta.slot.lastIndexOf(sportPrefix, 0) === 0
                if (leafBelongs) {
                    node.visible = true
                    cacheLeaf(meta.slot, side, node)
                    if (meta.slot === "equipment:row:blade") {
                        // The left blade is the right one reflected in its
                        // own z, not turned (rowingPaintMirror explains the
                        // culling); the layout holds both leaves' scales.
                        var bladeScale = el.bladeLeafScales[isMirror ? 0 : 1]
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
            var belongs = node.objectName.lastIndexOf(sportPrefix, 0) === 0
            var anchor = anchorMap[node.objectName]
            var isMulti = anchor !== undefined && anchor.instances > 1
            // The mirror copy shows only multi-instance templates.
            var show = isMirror ? (belongs && isMulti) : belongs
            node.visible = show
            if (show && anchor) {
                node.position = Qt.vector3d(
                    anchor.position[0], anchor.position[1], anchor.position[2])
                node.eulerRotation.y = anchor.yaw * 180 / Math.PI
                templatesPlaced += 1
            }
            // Cache template nodes that applyFrame updates per tick.
            if (!isMirror) {
                if (node.objectName === "equipment:row:boat-assembly") boatNode = node
                if (node.objectName === "equipment:row:seat-carriage") seatNode = node
                if (node.objectName === "equipment:row:oar-rig") oarRigNode = node
                if (node.objectName === "equipment:bike:frame-assembly") frameNode = node
                if (node.objectName === "equipment:bike:drivetrain-assembly") drivetrainNode = node
                if (node.objectName === "equipment:bike:wheel-assembly") wheelAssemblyNode = node
            } else {
                if (node.objectName === "equipment:row:oar-rig") oarRigMirror = node
                if (node.objectName === "equipment:bike:wheel-assembly") wheelMirror = node
            }
        }
        var ch = node.children
        for (var i = 0; ch && i < ch.length; ++i)
            walkRigs(ch[i], anchorMap, isMirror, materialMap, replaced)
    }

    function cacheLeaf(slot, side, node) {
        switch (slot) {
        case "equipment:row:blade":        bladeNodes[side] = node; break
        case "equipment:ski:pole-shaft":   poleShaftNodes[side] = node; break
        case "equipment:ski:pole-grip":    poleGripNodes[side] = node; break
        case "equipment:ski:pole-basket":  poleBasketNodes[side] = node; break
        }
    }

    // ---- applyFrame (the per-tick frame-bundle reader) ----
    function applyFrame() {
        var f = Replay.poseFrame
        if (!f || f.length < fl.length) return

        // Camera (world space).
        camera.position = vec3FromFrame(f, fl.cameraPosition)
        camera.lookAt(vec3FromFrame(f, fl.cameraAim))
        camera.fieldOfView = f[fl.cameraFov]

        // Course placement.
        courseNode.position = Qt.vector3d(f[fl.courseX], 0, f[fl.courseZ])
        courseNode.rotation = quatFromFrame(f, fl.courseYaw)

        // Profile accents.
        rigGroup.position = Qt.vector3d(0, f[fl.accentBob], f[fl.accentSurge])
        rigGroup.rotation = quatFromFrame(f, fl.accentRoll)

        // Semantic joints (19 × 7 floats: tx ty tz qx qy qz qw).
        for (var j = 0; j < fl.jointCount; ++j) {
            var jn = jointNodes[j]
            if (!jn) continue
            var at = fl.joints + j * fl.jointStride
            jn.position = Qt.vector3d(f[at], f[at + 1], f[at + 2])
            jn.rotation = Qt.quaternion(f[at + 6], f[at + 3], f[at + 4], f[at + 5])
        }
        applyDeformation(f, correctiveTargets, shoulderHalfNodes)

        // Equipment: fully composed carriage attachment (rower).
        if (seatNode) seatNode.position = vec3FromFrame(f, fl.seatPosition)

        // Oar rigs: right (primary) and left (mirror).
        if (oarRigNode) oarRigNode.rotation = quatFromFrame(f, fl.oarRight)
        if (oarRigMirror) oarRigMirror.rotation = quatFromFrame(f, fl.oarLeft)

        // Blades: position and oar-rig rotation precomputed in Rust, rolled
        // about the shaft by the frame's blade roll (placeLeaf7).
        placeLeaf7(bladeNodes["left"],  f, fl.bladeLeft, el.bladeRollSigns[0])
        placeLeaf7(bladeNodes["right"], f, fl.bladeRight, el.bladeRollSigns[1])

        // Wheel assemblies: both rotate by the same amount.
        var wq = quatFromFrame(f, fl.wheel)
        if (wheelAssemblyNode) wheelAssemblyNode.rotation = wq
        if (wheelMirror) wheelMirror.rotation = wq

        // Crank / drivetrain: single instance.
        if (drivetrainNode) drivetrainNode.rotation = quatFromFrame(f, fl.crank)

        // Poles: positions precomputed in Rust, rotation from the pole root,
        // drawn at size by the authored pole.
        applyPoleLeaves(f, fl.poleLeft,  fl.poleLeavesLeft,  "left")
        applyPoleLeaves(f, fl.poleRight, fl.poleLeavesRight, "right")

        // HUD text parts (pipe-separated from Rust).
        var parts = Replay.hudText.split("|")
        clockText    = parts[0] || ""
        totalText    = parts[1] || ""
        distanceText = parts[2] || ""
        paceText     = parts[3] || ""
        rateText     = parts[4] || ""
        wattsText    = parts[5] || ""
        heartText    = parts[6] || ""

        // Ghost frame (same layout, separate data).
        if (Replay.hasGhost) applyGhostFrame()

        // Water effects: one small bundle, read after both lanes are placed.
        var spray = Replay.sportIndex === 1 ? poleBasketNodes : bladeNodes
        waterEffects.apply(spray["left"], spray["right"])
    }

    function applyGhostFrame() {
        var gf = Replay.ghostFrame
        if (!gf || gf.length < fl.length) return

        // Ghost course placement.
        ghostCourseNode.position = Qt.vector3d(gf[fl.courseX], 0, gf[fl.courseZ])
        ghostCourseNode.rotation = quatFromFrame(gf, fl.courseYaw)
        ghostRigGroup.position = Qt.vector3d(0, gf[fl.accentBob], gf[fl.accentSurge])
        ghostRigGroup.rotation = quatFromFrame(gf, fl.accentRoll)

        // Ghost joints.
        for (var j = 0; j < fl.jointCount; ++j) {
            var jn = ghostJointNodes[j]
            if (!jn) continue
            var at = fl.joints + j * fl.jointStride
            jn.position = Qt.vector3d(gf[at], gf[at + 1], gf[at + 2])
            jn.rotation = Qt.quaternion(gf[at + 6], gf[at + 3], gf[at + 4], gf[at + 5])
        }
        applyDeformation(gf, ghostCorrectiveTargets, ghostShoulderHalfNodes)

        // Ghost equipment.
        if (ghostSeatNode) ghostSeatNode.position = vec3FromFrame(gf, fl.seatPosition)
        if (ghostOarRigNode) ghostOarRigNode.rotation = quatFromFrame(gf, fl.oarRight)
        if (ghostOarRigMirror) ghostOarRigMirror.rotation = quatFromFrame(gf, fl.oarLeft)
        var wq = quatFromFrame(gf, fl.wheel)
        if (ghostWheelNode) ghostWheelNode.rotation = wq
        if (ghostWheelMirror) ghostWheelMirror.rotation = wq
        if (ghostDrivetrainNode) ghostDrivetrainNode.rotation = quatFromFrame(gf, fl.crank)

        // Ghost blades, rolled like the player's.
        placeLeaf7(ghostBladeNodes["right"], gf, fl.bladeRight, el.bladeRollSigns[1])
        placeLeaf7(ghostBladeNodes["left"], gf, fl.bladeLeft, el.bladeRollSigns[0])

        // Ghost pole positions.
        applyPoleLeaves(gf, fl.poleLeft, fl.poleLeavesLeft, "left",
                        ghostPoleShaftNodes, ghostGripNodes, ghostBasketNodes)
        applyPoleLeaves(gf, fl.poleRight, fl.poleLeavesRight, "right",
                        ghostPoleShaftNodes, ghostGripNodes, ghostBasketNodes)
    }

    // Read a leaf's position (xyz) and rotation (quat xyzw) from the frame.
    // A blade leaf: the frame's position and oar-rig quaternion, then the
    // blade's roll about its own x, the shaft (`oarQuat ⊗ qx(sign · roll)`;
    // Rust's equipment::blade_leaf_rotation states the same product, and the
    // rig-phase fixture pins it against the web's rendered blades, #129).
    // `sign` is the leaf's equipmentLayout.bladeRollSigns entry: the left
    // leaf's π turn and z reflection flip the roll the web applies to both.
    function placeLeaf7(node, f, at, sign) {
        if (!node) return
        node.position = vec3FromFrame(f, at)
        node.rotation = quatFromFrame(f, at + 3).times(
                    Quaternion.fromAxisAndAngle(1, 0, 0, sign * f[fl.bladeRollDeg]))
    }

    // Read the pole leaf positions and authored +Z visual rotation. The
    // basket retains its separate -Y placement frame. The authored pole draws
    // each leaf at its size in its frame, so none is scaled.
    function applyPoleLeaves(f, poleAt, leavesAt, side, shaftMap, gripMap, basketMap) {
        var rot = quatFromFrame(f, side === "left" ? fl.poleVisualLeft : fl.poleVisualRight)
        var shaft = (shaftMap || poleShaftNodes)[side]
        if (shaft) { shaft.position = vec3FromFrame(f, leavesAt); shaft.rotation = rot }
        var grip = (gripMap || poleGripNodes)[side]
        if (grip) { grip.position = vec3FromFrame(f, leavesAt + 3); grip.rotation = rot }
        var basket = (basketMap || poleBasketNodes)[side]
        if (basket) { basket.position = vec3FromFrame(f, leavesAt + 6); basket.rotation = quatFromFrame(f, poleAt + 3) }
    }

    // ---- Bench mode (ROWPLAY_REPLAY_BENCH=1) ----
    // Collects View3D.renderStats.frameTime (the Qt Quick 3D render pass
    // cost: sync + prepare + render, independent of compositor presentation).
    // Must run with QSG_NO_VSYNC=1 — without it, renderStats.frameTime
    // includes the vsync wait and reports the display refresh interval.
    property bool benchCollecting: false
    property var benchTimes: []
    property int benchTarget: 600
    property int benchWarmup: 120
    property int benchExcluded: 0
    property var benchWallTimes: []
    property int benchWallOver50: 0
    property string benchLabel: ""

    function benchStart(label) {
        replayRoot.benchLabel = label
        replayRoot.benchTimes = []
        replayRoot.benchWarmup = 120
        replayRoot.benchExcluded = 0
        replayRoot.benchWallTimes = []
        replayRoot.benchWallOver50 = 0
        replayRoot.benchCollecting = true
    }

    function benchSample(renderTimeMs) {
        if (replayRoot.benchWarmup > 0) { replayRoot.benchWarmup -= 1; return }
        // Cap at 100 ms: GC pauses and buffer uploads produce 200+ ms
        // outliers that aren't sustained render cost.
        if (renderTimeMs > 100) { replayRoot.benchExcluded += 1; return }
        benchTimes.push(renderTimeMs)
        if (benchTimes.length >= benchTarget) {
            benchCollecting = false
            benchReport()
        }
    }

    function benchWallSample(wallMs) {
        replayRoot.benchWallTimes.push(wallMs)
        if (wallMs > 50) replayRoot.benchWallOver50 += 1
    }

    function benchReport() {
        var sorted = benchTimes.slice().sort(function(a, b) { return a - b })
        var n = sorted.length
        if (n === 0) return
        var median = sorted[Math.floor(n / 2)]
        var p95 = sorted[Math.floor(n * 0.95)]
        var wn = replayRoot.benchWallTimes.length
        var wsorted = wn > 0 ? replayRoot.benchWallTimes.slice().sort(function(a,b){return a-b}) : [0]
        var wmedian = wsorted[Math.floor(wsorted.length / 2)]
        var wp95 = wsorted[Math.floor(wsorted.length * 0.95)]
        console.log("replay bench " + benchLabel + ":"
                    + " n=" + n
                    + " excluded=" + replayRoot.benchExcluded
                    + " median=" + median.toFixed(2) + "ms"
                    + " p95=" + p95.toFixed(2) + "ms"
                    + " | wall median=" + wmedian.toFixed(2) + "ms"
                    + " p95=" + wp95.toFixed(2) + "ms"
                    + " >50ms=" + replayRoot.benchWallOver50)
    }
}
