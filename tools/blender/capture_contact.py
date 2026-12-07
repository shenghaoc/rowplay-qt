# SPDX-License-Identifier: GPL-3.0-or-later
"""The athlete capture's contact states and native Qt transform recorder.

A library for `capture_athlete.py`: the sampled cycle steps and the QML that
masks the athlete, aims the hand views and dumps the transform palette.
Samples use the existing 2000-step debug clock: fallback 30 spm,
distance = step * 3 m; the capture manifest records this explicitly.
"""

# Workout id -> (capture name, replay step of the 2000-step cycle).
#
# The first names of each sport are its technique phases. The others are the
# steps where a measure of the dense sweep is worst (2026-12-07, printed by
# `cargo test -p rowplay-viewmodel --test athlete_checks print_ -- --ignored
# --nocapture` and `crates/rowplay-viewmodel/tests/athlete_body.rs`), so the
# evidence covers the extremes and not only the phases:
#
# - row-flexion, row-radial, row-ulnar: the largest wrist flexion (51.4
#   degrees), radial deviation (16.8) and ulnar deviation (24.8).
# - row-wrist-step: the largest move of a wrist in one step (11.1 mm).
# - ski-extension, ski-radial, ski-flexion, ski-ulnar: the largest wrist
#   extension (127.2 degrees), radial deviation (85.8), flexion (53.9) and
#   ulnar deviation (79.7). The largest wrist step (11.2 mm, at 531) is
#   next to ski-extension.
# - ski-roll-in, ski-roll-out: the first and last steps of the forearm roll
#   past its normal range (192 to 525).
# - bike-extension, bike-ulnar: the largest wrist extension (44.1 degrees)
#   and ulnar deviation (33.0). The hands hold fixed hoods, so the BikeErg
#   wrist moves only with the trunk.
SAMPLES = {
    1001: [('row-catch', 0), ('row-middrive', 380), ('row-finish', 760),
           ('row-halfslide', 1380), ('row-wrist-step', 724), ('row-flexion', 800),
           ('row-radial', 812), ('row-ulnar', 1875)],
    1003: [('ski-approach', 1900), ('ski-plant', 0), ('ski-pull', 300),
           ('ski-release', 540), ('ski-recovery', 1100),
           ('ski-roll-in', 192), ('ski-roll-out', 525), ('ski-extension', 533),
           ('ski-radial', 627), ('ski-flexion', 1286), ('ski-ulnar', 1399)],
    1004: [('bike-top', 0), ('bike-quarter', 500), ('bike-extension', 293),
           ('bike-ulnar', 1336)],
}

DIAGNOSTIC = r'''
    // Temporary capture instrument; never shipped in the app.
    property var contactSavedMaterials: []
    function contactMask(on) {
        if (on) {
            function visit(n) {
                if (n.materials !== undefined) {
                    contactSavedMaterials.push({node:n, materials:Array.prototype.slice.call(n.materials)})
                    n.materials = [contactMaskMaterial]
                }
                var children = n.children
                for (var i=0; children && i<children.length; ++i) visit(children[i])
            }
            visit(athlete)
        } else {
            for (var i=0; i<contactSavedMaterials.length; ++i)
                contactSavedMaterials[i].node.materials = contactSavedMaterials[i].materials
            contactSavedMaterials = []
        }
        rigs.visible = !on; rigsMirror.visible = !on
        rowingRig.visible = !on; rowingRigMirror.visible = !on
    }
    function contactView(side) {
        var hand = jointNodes[side === "left" ? 8 : 12]
        var target = hand.mapPositionToScene(Qt.vector3d(0, 0, 0))
        var offset = rigGroup.mapDirectionToScene(Qt.vector3d(side === "left" ? -0.23 : 0.23, 0.12, 0.23))
        camera.position = target.plus(offset)
        camera.lookAt(target)
        camera.fieldOfView = 45
    }
    function contactDump(name) {
        function vec(v) { return [v.x, v.y, v.z] }
        function transform(n) {
            return [[0,0,0], [1,0,0], [0,1,0], [0,0,1]].map(function(p) {
                return vec(n.mapPositionToScene(Qt.vector3d(p[0],p[1],p[2])))
            })
        }
        var map = {}, nodes = {}, equipment = {}
        collectNodesByName(athlete, map)
        for (var key in map) nodes[key] = transform(map[key])
        function collect(n, out) {
            if (!n) return
            if (n.objectName && n.mapPositionToScene !== undefined && n.visible)
                out[n.objectName] = transform(n)
            var children = n.children
            for (var i = 0; children && i < children.length; ++i) collect(children[i],out)
        }
        collect(Replay.sportIndex === 0 ? rowingRig : rigs, equipment)
        var mirrored = {}
        collect(Replay.sportIndex === 0 ? rowingRigMirror : rigsMirror, mirrored)
        var record = {name:name, frame:Array.prototype.slice.call(Replay.poseFrame),
            layout:fl, grip:JSON.parse(Replay.gripPoses), contacts:Replay.gripContacts,
            nodes:nodes, equipment:equipment, mirrored:mirrored,
            rig:transform(rigGroup), camera:transform(camera),
            viewport:[scene.width,scene.height],
            viewportOrigin:[scene.mapToItem(null,0,0).x,scene.mapToItem(null,0,0).y], fov:camera.fieldOfView,
            devicePixelRatio:scene.Screen.devicePixelRatio,
            poleGrips: {left:poleGripNodes["left"] ? transform(poleGripNodes["left"]) : null,
                        right:poleGripNodes["right"] ? transform(poleGripNodes["right"]) : null},
            tier:Replay.effectiveQuality, sport:Replay.sportIndex}
        console.log("CONTACT_FRAME " + JSON.stringify(record))
        // The root grab is held by the gate. Do not start a second async
        // scene grab here: the next camera step can overtake its callback.
    }
'''
