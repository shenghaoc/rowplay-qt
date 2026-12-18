// SPDX-License-Identifier: GPL-3.0-or-later
// The water effects, as Qt Quick 3D Particles: the wake, the catch spray and
// the drive mist of the RowErg, and the snow trail and the pole spray of the
// SkiErg. Rust reports the replay events in `Replay.waterFrame`
// (rowplay_viewmodel::replay::water). docs/water-effects.md gives the values.
//
// The emitters are children of the lane nodes, thus their velocities are in
// the lane frame. The particles stay in the scene frame.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick3D
import QtQuick3D.Particles3D
import RowPlay
import RowPlay.Replay

Node {
    id: water

    // The lane nodes (placement and yaw).
    required property Node liveLane
    required property Node ghostLane
    // The rig nodes (bob, surge and roll) and the hull Models where the wakes
    // start. Null if the sport has no hull.
    required property Node liveRig
    required property Node ghostRig
    property var liveHull: null
    property var ghostHull: null
    // False if Qt Quick 3D does not draw. Then no mesh has bounds, and the
    // wake starts at the lane offset.
    property bool quick3dFunctional: true

    readonly property var wl: Replay.waterLayout
    readonly property var ts: Replay.tierSettings
    readonly property int wakeCap: ts ? ts.wakeCap : 0
    readonly property int sprayCap: ts ? ts.sprayCap : 0
    readonly property int perCatch: ts ? ts.sprayPerCatch : 0
    readonly property color foam: Replay.foamColor
    // The wake is white in the two themes. Only the spray uses the foam colour.
    readonly property color wakeColor: RowingStyle.particleMask
    // The peak opacity of a wake disc (docs/water-effects.md).
    readonly property real wakePeak: Replay.sportIndex === 0 ? 0.45 : 0.30

    // apply() sets these one time for each frame.
    property bool on: false
    property int seenCatches: -1
    property int seenSeek: -1

    // These can change while the replay is paused, before the next bundle.
    readonly property bool allowed: wakeCap > 0 && Replay.sportIndex !== 2
                                    && !Replay.reduceMotion
    // +1 if the +z of the lane points astern (the row rig is reversed), -1 if
    // not.
    readonly property real astern: Replay.sportIndex === 0 ? 1 : -1
    // The mean start speed of a droplet of the spray (m/s), from the bundle.
    property real spraySpeed: 0
    readonly property bool drawn: on && allowed
    onDrawnChanged: if (!drawn) live = false
    // True while the particle system exists. Qt redraws the window on each
    // frame while a ParticleSystem3D exists, thus a paused replay must not
    // have one. The system stays for 1 s after a pause, to let the spray land
    // (0.83 s maximum). A load or a seek removes it immediately.
    property bool live: false
    readonly property bool playing: Replay.playing
    onPlayingChanged: {
        if (playing) {
            landing.stop()
            live = false
        } else {
            landing.restart()
        }
    }
    Timer {
        id: landing
        interval: 1000
        onTriggered: water.live = false
    }

    // True after the missing-hull warning for this system.
    property bool hullReported: false

    // Counters for the gate.
    property int bursts: 0
    property int catchesSeen: 0
    property int trailsLaid: 0
    property int systems: 0

    Loader3D {
        id: loader
        active: water.drawn && water.live
        sourceComponent: system
    }

    Component {
        id: system

        ParticleSystem3D {
            id: particles

            property int liveLife: 1000
            property int ghostLife: 1000
            property bool mist: false
            // A new system lays the trails on its second frame.
            property int frames: 0
            property bool trailDue: true
            readonly property string allocation: foamLive.maxAmount + "/" + foamGhost.maxAmount
                                                 + "/" + droplet.maxAmount
            // The emitter positions, for the gate line.
            readonly property vector3d wakeAt: wakeLiveStarboard.position
            readonly property vector3d ghostWakeAt: wakeGhostStarboard.position
            readonly property vector3d sprayLeftAt: sprayLeft.position
            readonly property vector3d sprayRightAt: sprayRight.position

            // The layer that the mirror view of the water does not draw
            // (ADR 0016). The layers of a Node do not apply to its children.
            layers: water.layers
            // The gate walk uses a fixed seed.
            useRandomSeed: !Settings.gateMode
            seed: 7
            Component.onCompleted: water.systems += 1

            // `maxAmount` is the Ultra budget for all tiers, because Qt resets
            // a particle when `maxAmount` changes.
            SpriteParticle3D {
                id: foamLive
                maxAmount: water.wl.wakeMax
                sprite: discSprite
                billboard: false
                particleScale: 0.44
                color: Qt.rgba(water.wakeColor.r, water.wakeColor.g, water.wakeColor.b,
                               water.wakePeak)
                fadeInDuration: 0
                fadeOutDuration: particles.liveLife
            }
            SpriteParticle3D {
                id: foamGhost
                maxAmount: water.wl.wakeMax
                sprite: discSprite
                billboard: false
                particleScale: 0.44
                color: Qt.rgba(water.wakeColor.r, water.wakeColor.g, water.wakeColor.b,
                               water.wakePeak)
                fadeInDuration: 0
                fadeOutDuration: particles.ghostLife
            }
            // The spray and mist droplets.
            SpriteParticle3D {
                id: droplet
                maxAmount: water.wl.sprayMax
                sprite: discSprite
                billboard: true
                particleScale: 0.04
                color: Qt.rgba(water.foam.r, water.foam.g, water.foam.b, 0.9)
                fadeInDuration: 0
                fadeOutDuration: 120
            }
            Gravity3D {
                particles: [droplet]
                magnitude: water.wl.gravity
                direction: Qt.vector3d(0, -1, 0)
            }
            // The streak of a droplet. Each droplet leaves stationary discs
            // that shrink and fade in 80 ms, thus the droplet draws a short
            // line behind it. Do not use `LineParticle3D`: Qt 6.12.1 crashes
            // when the Loader3D removes and makes again a system that has one
            // (docs/qt-bridges-notes.md).
            SpriteParticle3D {
                id: streak
                maxAmount: water.wl.sprayMax * 6
                sprite: discSprite
                billboard: true
                particleScale: 0.035
                color: Qt.rgba(water.foam.r, water.foam.g, water.foam.b, 0.5)
                fadeInDuration: 0
                fadeOutDuration: 80
            }
            TrailEmitter3D {
                system: particles
                follow: droplet
                particle: streak
                emitRate: 75
                lifeSpan: 80
                particleScale: 1.0
                particleEndScale: 0.3
            }

            // Qt Quick draws the round sprite, thus no image file is
            // necessary.
            Texture {
                id: discSprite
                sourceItem: Rectangle {
                    width: 64
                    height: 64
                    radius: 32
                    color: RowingStyle.particleMask
                }
            }

            WakeEmitter { id: wakeLivePort; system: particles; parent: water.liveLane; particle: foamLive; side: -1 }
            WakeEmitter { id: wakeLiveStarboard; system: particles; parent: water.liveLane; particle: foamLive }
            WakeEmitter { id: wakeGhostPort; system: particles; parent: water.ghostLane; particle: foamGhost; side: -1 }
            WakeEmitter { id: wakeGhostStarboard; system: particles; parent: water.ghostLane; particle: foamGhost }
            SprayEmitter { id: sprayLeft; system: particles; particle: droplet; emitRate: particles.mist ? water.wl.mistRate : 0 }
            SprayEmitter { id: sprayRight; system: particles; particle: droplet; emitRate: particles.mist ? water.wl.mistRate : 0 }

            // Runs one time for each frame. Moves the emitters to the bundle
            // `w`, lays the trails if they are due, and bursts for `catches`
            // new catches.
            function frame(w, catches, left, right) {
                var wl = water.wl
                liveLife = Math.round(w[wl.wakeLifeMs])
                ghostLife = Math.round(w[wl.ghostWakeLifeMs])
                mist = w[wl.mist] > 0.5
                water.setWake(wakeLivePort, wakeLiveStarboard, w[wl.wakeRate], liveLife,
                              water.sternOnLane(water.liveLane, water.liveRig, water.liveHull,
                                                w[wl.emitterZ]))
                water.setWake(wakeGhostPort, wakeGhostStarboard,
                              Replay.hasGhost ? w[wl.ghostWakeRate] : 0, ghostLife,
                              water.sternOnLane(water.ghostLane, water.ghostRig, water.ghostHull,
                                                w[wl.emitterZ]))
                if (trailDue && frames > 0 && Replay.playing) {
                    water.layTrail(wakeLivePort, wakeLiveStarboard, Replay.wakeTrail, liveLife)
                    if (Replay.hasGhost)
                        water.layTrail(wakeGhostPort, wakeGhostStarboard, Replay.ghostWakeTrail,
                                       ghostLife)
                    trailDue = false
                    water.trailsLaid += 1
                }
                frames += 1
                water.placeSpray(sprayLeft, left)
                water.placeSpray(sprayRight, right)
                if (catches > 0 && water.perCatch > 0) {
                    sprayLeft.burst(water.perCatch)
                    sprayRight.burst(water.perCatch)
                    water.bursts += 1
                }
            }
        }
    }

    // One half of the wake of a lane. The stamps alternate between port and
    // starboard and drift 0.6 m off the track. `side` is
    // +1 or -1 along the x of the lane. `life` is the full life of the wake.
    component WakeEmitter: ParticleEmitter3D {
        id: wakeEmitter
        property real side: 1
        property int life: 1000
        enabled: Replay.playing
        emitRate: 0
        particleScale: 0.42
        particleEndScale: 0.90
        // Flat on the water.
        particleRotation: Qt.vector3d(-90, 0, 0)
        // Set the direction. The Qt default is 100 units per second up.
        velocity: VectorDirection3D {
            direction: Qt.vector3d(wakeEmitter.side * 600 / Math.max(1, wakeEmitter.life), 0, 0)
            directionVariation: Qt.vector3d(0, 0, 0)
        }
    }

    // One emitter for each blade or pole basket: a burst at each catch, and
    // the mist of the RowErg. `side` is +1 or -1 along the x of the lane, away
    // from the athlete. A droplet starts at `speed` (m/s): the speed of the
    // blade through the water when it goes in, or of the snow off the basket
    // (`water::blade_entry_speed`, `water::POLE_SPRAY_SPEED`).
    component SprayEmitter: ParticleEmitter3D {
        id: sprayEmitter
        property real side: 1
        readonly property real speed: water.spraySpeed
        parent: water.liveLane
        enabled: Replay.playing
        lifeSpan: 640
        lifeSpanVariation: 190
        particleScale: 1.1
        particleScaleVariation: 0.55
        particleEndScale: 0.44
        velocity: VectorDirection3D {
            direction: Qt.vector3d(sprayEmitter.side * water.wl.sprayDirection[0],
                                   water.wl.sprayDirection[1],
                                   water.astern * water.wl.sprayDirection[2])
                       .times(sprayEmitter.speed)
            directionVariation: Qt.vector3d(water.wl.sprayVariation[0],
                                            water.wl.sprayVariation[1],
                                            water.wl.sprayVariation[2])
                                .times(sprayEmitter.speed)
        }
    }

    // Puts the emitter below the middle of the blade or basket, 0.1 m above
    // the surface, in the lane frame.
    function placeSpray(emitter, blade) {
        if (!blade) return
        var b = blade.bounds
        var mid = b ? Qt.vector3d((b.minimum.x + b.maximum.x) / 2,
                                  (b.minimum.y + b.maximum.y) / 2,
                                  (b.minimum.z + b.maximum.z) / 2)
                    : Qt.vector3d(0, 0, 0)
        var at = water.liveLane.mapPositionFromScene(blade.mapPositionToScene(mid))
        emitter.position = Qt.vector3d(at.x, 0.1, at.z)
        emitter.side = at.x < 0 ? -1 : 1
    }

    // Returns the start of the wake in the lane frame: below the stern of the
    // hull, at the wake height over the water. The wake is on the water: the
    // heave and the pitch of the hull do not move it up or down. The stern is
    // the maximum +z of the hull bounds (`row_equipment::HULL_STERN`), mapped
    // through the hull node. The stern is that of the hull as the scene draws
    // it, with the stroke surge (the z of the rig): the emission rate has the
    // speed of the hull, thus the stamps have one spacing. Without a hull,
    // the trail starts at `emitterZ` on the rig. If the rower has no hull
    // bounds, the function logs one
    // warning for each system, and the gate counts that line
    // (FORBIDDEN_PATTERNS).
    function sternOnLane(lane, rig, hull, emitterZ) {
        // The scene caches the hull node for all sports, thus the sport makes
        // the decision.
        const surge = rig ? rig.position.z : 0
        if (Replay.sportIndex !== 0 || !quick3dFunctional)
            return Qt.vector3d(0, wl.wakeHeight, emitterZ + surge)
        var b = hull ? hull.bounds : null
        if (!b || b.maximum.z === b.minimum.z) {
            if (!hullReported) {
                hullReported = true
                console.warn("replay water: no hull node for the wake, which starts at the lane offset")
            }
            return Qt.vector3d(0, wl.wakeHeight, emitterZ + surge)
        }
        var stern = Qt.vector3d(0, 0, b.maximum.z)
        var at = lane.mapPositionFromScene(hull.mapPositionToScene(stern))
        return Qt.vector3d(at.x, wl.wakeHeight, at.z)
    }

    // Sets the two halves of the wake at the stern `at`. The port half is one
    // stamp spacing farther astern, thus its stamps go between the starboard
    // stamps.
    function setWake(port, starboard, rate, life, at) {
        var dir = at.z < 0 ? -1 : 1
        port.emitRate = rate / 2
        port.life = life
        port.lifeSpan = life
        port.position = Qt.vector3d(at.x, at.y, at.z + dir * wl.stampSpacing)
        starboard.emitRate = rate / 2
        starboard.life = life
        starboard.lifeSpan = life
        starboard.position = at
    }

    // Lays the full trail of a lane with one positioned burst for each stamp.
    // An older stamp has less life, is farther off the track and is larger. Qt
    // adds the burst position to the emitter position
    // (qquick3dparticleemitter.cpp:1005).
    function layTrail(port, starboard, trail, life) {
        var n = Math.floor(trail.length / 2)
        for (let i = 0; i < n; ++i) {
            let left = 1 - (i + 1) / (n + 1)
            let emitter = i % 2 === 0 ? starboard : port
            emitter.lifeSpan = Math.max(1, Math.round(life * left))
            emitter.particleScale = 0.42 + 0.48 * (1 - left)
            emitter.burst(1, 0, Qt.vector3d(trail[2 * i] + emitter.side * 0.6 * (1 - left)
                                            - emitter.position.x,
                                            0,
                                            trail[2 * i + 1] - emitter.position.z))
        }
        port.lifeSpan = life
        port.particleScale = 0.42
        starboard.lifeSpan = life
        starboard.particleScale = 0.42
    }

    // applyFrame calls this one time for each frame. `left` and `right` are
    // the live blade leaves or the pole baskets of the SkiErg.
    function apply(left, right) {
        var w = Replay.waterFrame
        if (!w || w.length < wl.length) return
        on = w[wl.enabled] > 0.5
        spraySpeed = w[wl.spraySpeed]
        var seek = Math.round(w[wl.seekSerial])
        if (seek !== seenSeek) {
            seenSeek = seek
            live = false
            hullReported = false
        }
        if (drawn && Replay.playing) live = true
        var catches = Math.round(w[wl.catchCount])
        var rose = seenCatches >= 0 && catches > seenCatches ? catches - seenCatches : 0
        seenCatches = catches
        if (!loader.item) return
        catchesSeen += rose
        // qmllint: Loader.item is the ParticleSystem3D of `system`, whose own members qmllint cannot see.
        // qmllint disable missing-property
        loader.item.frame(w, rose, left, right)
    }

    // Returns the gate line.
    function gateReport() {
        var s = loader.item
        function at(v) { return [v.x.toFixed(3), v.y.toFixed(3), v.z.toFixed(3)].join(",") }
        return "on " + drawn
                + ", wake " + (drawn ? wakeCap : 0)
                + ", ghost wake " + (drawn ? wakeCap : 0)
                + ", spray " + (drawn ? sprayCap : 0)
                + ", per catch " + (drawn ? perCatch : 0)
                + ", system " + (s ? "allocated " + s.allocation : "none")
                + ", catches " + catchesSeen
                + ", bursts " + bursts
                + ", trails " + trailsLaid
                + ", systems " + systems
                + ", seed " + (!s ? "none" : s.useRandomSeed ? "random" : "fixed " + s.seed)
                + ", mist " + (s ? s.mist : "none")
                + ", wake at " + (s ? at(s.wakeAt) : "none")
                + ", ghost wake at " + (s ? at(s.ghostWakeAt) : "none")
                + ", surge " + (liveRig ? liveRig.position.z.toFixed(3) : "none")
                + ", ghost surge " + (ghostRig ? ghostRig.position.z.toFixed(3) : "none")
                + ", spray speed " + spraySpeed.toFixed(3)
                + ", spray at " + (s ? at(s.sprayLeftAt) + " / " + at(s.sprayRightAt) : "none")
                // qmllint enable missing-property
    }
}
