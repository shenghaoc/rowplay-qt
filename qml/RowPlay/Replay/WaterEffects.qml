// SPDX-License-Identifier: GPL-3.0-or-later
// Blender Phase 7: the RowErg's wake, catch spray and drive mist, and the
// SkiErg's snow trail and pole spray, as Qt Quick 3D Particles. The BikeErg
// has none. Qt owns the particles (when one is emitted, where it flies,
// how it fades, the random draws); Rust says what happened in the replay:
// a catch, the mist window, how fast each lane travels, a seek
// (`Replay.waterFrame`, rowplay_viewmodel::replay::water). Values are the
// web's (renderer3d.ts at 173c6fa; the spec's design.md, section 5).
//
// The emitters are children of the lane nodes, which carry the placement on
// the loop and its yaw and nothing else, so their velocities are in the
// lane's frame and their particles stay level. The particles themselves live
// in the scene: a wake particle stays where it was laid.
import QtQuick
import QtQuick3D
import QtQuick3D.Particles3D
import RowPlay
import RowPlay.Replay

Node {
    id: water

    // The live and ghost lane nodes (placement and yaw).
    required property Node liveLane
    required property Node ghostLane
    // The rig nodes under them (the hull's bob, surge and roll), and the hull
    // Models the wakes start from; null where the sport has no hull.
    required property Node liveRig
    required property Node ghostRig
    property var liveHull: null
    property var ghostHull: null
    // Whether Qt Quick 3D draws (the scene's `quick3dFunctional`). Where it
    // does not, no mesh gets bounds, so the wake skips its hull lookup and
    // starts at the lane offset; the scene logs the skip (issue #263).
    property bool quick3dFunctional: true

    readonly property var wl: Replay.waterLayout
    readonly property var ts: Replay.tierSettings
    readonly property int wakeCap: ts ? ts.wakeCap : 0
    readonly property int sprayCap: ts ? ts.sprayCap : 0
    readonly property int perCatch: ts ? ts.sprayPerCatch : 0
    readonly property color foam: Replay.foamColor
    // The wake is white in both themes, as the web's is (`trailColor`,
    // renderer3d.ts:646); only the spray takes the theme's foam.
    readonly property color wakeColor: RowingStyle.particleMask
    // The web's discs are at most 0.22 opaque (renderer3d.ts:798) over
    // teal water (:649). Direction C's water is lighter, so the same disc
    // lifts it half as far; this peak gives a fresh disc the web's lift
    // (the spec's design.md, section 5, has the arithmetic). The SkiErg's
    // snow is lighter than the web's too: its peak gives the web's lift at
    // blue hour, and nothing white can on the light theme's snow.
    readonly property real wakePeak: Replay.sportIndex === 0 ? 0.45 : 0.30

    // Set from the bundle by apply(), once a frame.
    property bool on: false
    property int seenCatches: -1
    property int seenSeek: -1

    // The tier, the sport and reduce motion can change on a paused replay,
    // before Rust sends another bundle.
    readonly property bool allowed: wakeCap > 0 && Replay.sportIndex !== 2
                                    && !Replay.reduceMotion
    // +1 where the lane's +z points astern (the row rig is turned round),
    // -1 where its -z does.
    readonly property real astern: Replay.sportIndex === 0 ? 1 : -1
    // Whether the effects are drawn.
    readonly property bool drawn: on && allowed
    onDrawnChanged: if (!drawn) live = false
    // Whether the particle system exists: while the replay plays with the
    // effects drawn, and for a second after it pauses. Qt redraws the window
    // on every frame for as long as a ParticleSystem3D exists, stopped,
    // paused or running, so a replay that sits paused must not have one.
    // After a pause the particles run on for that second, long enough for
    // the spray in the air to land (a droplet lives 0.83 s at most), and
    // then the system goes, and the foam with it. A load or a seek drops it
    // at once. Each play makes a new system, which lays the trail.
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

    // Whether the missing hull has been logged for this particle system.
    property bool hullReported: false

    // What the gate reads.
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
            // A new system lays each lane's trail, on the frame after the
            // one it was made in.
            property int frames: 0
            property bool trailDue: true
            readonly property string allocation: foamLive.maxAmount + "/" + foamGhost.maxAmount
                                                 + "/" + droplet.maxAmount
            // Where the emitters sit, in their lanes' frames (the gate's line).
            readonly property vector3d wakeAt: wakeLiveStarboard.position
            readonly property vector3d ghostWakeAt: wakeGhostStarboard.position
            readonly property vector3d sprayLeftAt: sprayLeft.position
            readonly property vector3d sprayRightAt: sprayRight.position

            // The root's layers: the scene puts them on the layer the
            // water's mirror view does not draw (ADR 0016, "The rowing
            // water"). A Node's layers do not reach its children.
            layers: water.layers
            // The gate walk fixes the seed; a user's replay is random.
            useRandomSeed: !Settings.gateMode
            seed: 7
            Component.onCompleted: water.systems += 1

            // The wake: flat discs on the water that spread and fade over
            // their life. The web's discs are 0.44 m in radius
            // (renderer3d.ts:1223), scaled 0.42 to 0.90 (:799). Each particle
            // is allocated at the Ultra budget: the tier sets the wake's life
            // span and the burst count, never `maxAmount`, because Qt resets
            // a particle when it changes.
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
            // Spray and mist droplets (the web's are 0.05 m in radius, scaled
            // 0.55 to 1.70 and shrinking to 0.4 of that as they die).
            SpriteParticle3D {
                id: droplet
                maxAmount: water.wl.sprayMax
                sprite: discSprite
                billboard: true
                particleScale: 0.05
                color: Qt.rgba(water.foam.r, water.foam.g, water.foam.b, 0.9)
                fadeInDuration: 0
                fadeOutDuration: 120
            }
            // The web's gravity on its droplets: 5.5 m/s² (renderer3d.ts:2828).
            Gravity3D {
                particles: [droplet]
                magnitude: 5.5
                direction: Qt.vector3d(0, -1, 0)
            }

            // A round sprite drawn by Qt Quick, so no image file is shipped.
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

            // Once a frame: move the emitters to the bundle `w`, lay the
            // trails if they are due, and burst for `catches` new catches.
            // Each wake starts at its hull's stern as the scene has placed
            // it (`sternOnLane`), rising with the hull's bob; the web's
            // stamp point is a fixed distance astern on the lane
            // (renderer3d.ts:2813). Neither rides the hull's stroke surge,
            // which would bunch the stamps on the recovery and thin them in
            // the drive.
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

    // Half a lane's wake: the stamps that drift to one side. The web's
    // stamps alternate, port and starboard, and are 0.6 m off the track by
    // the end of the trail (renderer3d.ts:794), so the wake opens in a V.
    // `side` is +1 or -1 along the lane's x; `life` is the wake's whole
    // life, which a stamp laid after a seek has only part of.
    component WakeEmitter: ParticleEmitter3D {
        id: wakeEmitter
        property real side: 1
        property int life: 1000
        // Nothing is emitted once the replay has paused.
        enabled: Replay.playing
        emitRate: 0
        particleScale: 0.42
        particleEndScale: 0.90
        // Flat on the water.
        particleRotation: Qt.vector3d(-90, 0, 0)
        // The direction is set because Qt's default is 100 units a second
        // upward: a wake left with it leaves the water at once.
        velocity: VectorDirection3D {
            direction: Qt.vector3d(wakeEmitter.side * 600 / Math.max(1, wakeEmitter.life), 0, 0)
            directionVariation: Qt.vector3d(0, 0, 0)
        }
    }

    // One emitter a blade, or a pole basket: a burst at each catch, and the
    // RowErg's mist while the blade is in the water. `side` is +1 or -1
    // along the lane's x, away from the athlete. The web's start velocities
    // (renderer3d.ts:2840-2844): outward 0.35 to 1.05, astern 0.45 to 1.15,
    // upward 1.35 to 2.90 m/s.
    component SprayEmitter: ParticleEmitter3D {
        id: sprayEmitter
        property real side: 1
        parent: water.liveLane
        enabled: Replay.playing
        lifeSpan: 640
        lifeSpanVariation: 190
        particleScale: 1.1
        particleScaleVariation: 0.55
        particleEndScale: 0.44
        velocity: VectorDirection3D {
            direction: Qt.vector3d(sprayEmitter.side * 0.7, 2.125, water.astern * 0.8)
            directionVariation: Qt.vector3d(0.35, 0.775, 0.35)
        }
    }

    // Where a blade meets the water, or a basket the snow, in the lane's
    // frame: under the middle of the leaf, just above the surface (the web
    // starts its droplets 0.10 to 0.18 m up).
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

    // Where a lane's wake starts, in the lane's frame: the hull's stern as
    // the scene has placed it, the wake's height over the water. The stern
    // is the hull Model's farthest vertex astern on its centre line, at the
    // waterline (the hull's +z; `the_hull_is_the_7_8_m_shell` holds it 3.9 m
    // from the rig's origin, `row_equipment::HULL_STERN`), mapped through
    // the hull node, so it carries the rig's bob and roll and anything the
    // asset places the hull with. The stroke surge (the rig's z) is taken
    // out: the lane travels slower in the scene than the hull surges, so
    // stamps laid from the surging stern would run backwards on the recovery
    // and bunch (the web's stamp point does not ride it either,
    // renderer3d.ts:2813). A sport without a hull (the SkiErg) starts its
    // trail where Rust says, `emitterZ` on the lane: the web's offset. The
    // rower's hull is required: without its node, or before its mesh has
    // bounds, the wake would start off the boat, so that is logged once a
    // system, and the gate counts the line (FORBIDDEN_PATTERNS). Bounds come
    // from what Quick 3D drew, so the lookup runs only where it draws.
    function sternOnLane(lane, rig, hull, emitterZ) {
        // Only the rower has a hull; the scene caches the shell's hull node
        // whatever the sport, so the sport decides, not the node.
        if (Replay.sportIndex !== 0 || !quick3dFunctional)
            return Qt.vector3d(0, wl.wakeHeight, emitterZ)
        var b = hull ? hull.bounds : null
        if (!b || b.maximum.z === b.minimum.z) {
            if (!hullReported) {
                hullReported = true
                console.warn("replay water: no hull node for the wake, which starts at the lane offset")
            }
            return Qt.vector3d(0, wl.wakeHeight, emitterZ)
        }
        var stern = Qt.vector3d(0, 0, b.maximum.z)
        var at = lane.mapPositionFromScene(hull.mapPositionToScene(stern))
        return Qt.vector3d(at.x, at.y + wl.wakeHeight, at.z - rig.position.z)
    }

    // A lane's wake: both halves at the stern `at`, each emitting every
    // other stamp. The two emit in step, so the port half sits one stamp
    // spacing further astern (the way `z` points): its stamps then fall
    // between the starboard half's, as the web's alternate.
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

    // Lay a lane's trail at once: one positioned burst a stamp, older stamps
    // with less life left, further off the track and larger, as if they had
    // been emitted in turn. Qt adds a burst's position to its emitter's
    // (qquick3dparticleemitter.cpp:1005), so the stamp's place in the lane's
    // frame is given from the emitter.
    function layTrail(port, starboard, trail, life) {
        var n = Math.floor(trail.length / 2)
        for (var i = 0; i < n; ++i) {
            var left = 1 - (i + 1) / (n + 1)
            var emitter = i % 2 === 0 ? starboard : port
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

    // Once a frame, from applyFrame: read the bundle, and hand it to the
    // particle system if there is one. `left` and `right` are the live blade
    // leaves, or the SkiErg's pole baskets.
    function apply(left, right) {
        var w = Replay.waterFrame
        if (!w || w.length < wl.length) return
        on = w[wl.enabled] > 0.5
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
        loader.item.frame(w, rose, left, right)
    }

    // The gate's line: what is on, the tier's budgets, whether there is a
    // particle system and what it allocates, what the scene did with the
    // catches and seeks Rust reported, whether the mist is on, and where the
    // emitters sit in their lanes' frames (the wakes at the sterns, the spray
    // under the blades or baskets).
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
                + ", spray at " + (s ? at(s.sprayLeftAt) + " / " + at(s.sprayRightAt) : "none")
    }
}
