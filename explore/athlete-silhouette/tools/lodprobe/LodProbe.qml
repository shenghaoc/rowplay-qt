// SPDX-License-Identifier: GPL-3.0-or-later
// Does Qt Quick 3D's automatic level of detail work on the athlete, a
// skinned model with eight morph targets? Load a balsam output (with or
// without --generateMeshLevelsOfDetail) as `Athlete`, pose a forearm, set the
// corrective weights, and log the vertices drawn and a grab at the chase
// size (~55 px tall) and close, with the level of detail on and off.
//   copy this file beside balsam's Rowplay_athlete.qml, then
//   qml.exe LodProbe.qml -- OUTDIR
import QtQuick
import QtQuick3D

Window {
    id: win
    width: 1200
    height: 800
    visible: true
    color: "#808890"
    property string out: Qt.application.arguments[Qt.application.arguments.length - 1]
    property int step: 0
    property var rest: null
    property int wait: 0
    // (name, distance m, camera LOD bias, forearm bent, morph weight)
    property var plan: [
        ["far-lod1", 23.6, 1.0, true, 1], ["far-lod0", 23.6, 0.0, true, 1],
        ["near-lod1", 2.6, 1.0, true, 1], ["near-lod0", 2.6, 0.0, true, 1],
        ["near-forcedlow", 2.6, 1000.0, true, 1], ["near-forcedlow-rest", 2.6, 1000.0, false, 0],
        ["far-lod1-rest", 23.6, 1.0, false, 0], ["mid-lod1", 9.0, 1.0, true, 1], ["mid-lod0", 9.0, 0.0, true, 1],
        ["near-lod1-w0", 2.6, 1.0, true, 0], ["near-lod0-w0", 2.6, 0.0, true, 0],
        ["far-lod1-w0", 23.6, 1.0, true, 0], ["far-lod0-w0", 23.6, 0.0, true, 0],
        ["close-lod1", 1.2, 1.0, true, 1], ["close-lod0", 1.2, 0.0, true, 1],
        ["far-b050", 23.6, 0.5, true, 1], ["mid-b050", 9.0, 0.5, true, 1], ["near-b050", 2.6, 0.5, true, 1], ["close-b050", 1.2, 0.5, true, 1],
        ["far-b025", 23.6, 0.25, true, 1], ["mid-b025", 9.0, 0.25, true, 1], ["near-b025", 2.6, 0.25, true, 1], ["close-b025", 1.2, 0.25, true, 1],
        ["far-b010", 23.6, 0.1, true, 1], ["near-b010", 2.6, 0.1, true, 1], ["close-b010", 1.2, 0.1, true, 1],
        ["far40-lod0", 40.0, 0.0, true, 1], ["far40-lod1", 40.0, 1.0, true, 1], ["far40-b025", 40.0, 0.25, true, 1]]

    function find(node, name) {
        if (node.objectName === name)
            return node
        for (var i = 0; i < node.children.length; ++i) {
            var hit = find(node.children[i], name)
            if (hit)
                return hit
        }
        return null
    }

    View3D {
        id: view
        anchors.fill: parent
        renderStats.extendedDataCollectionEnabled: true
        environment: SceneEnvironment { clearColor: "#808890"; backgroundMode: SceneEnvironment.Color }
        PerspectiveCamera { id: cam; position: Qt.vector3d(0, 1.0, 23.6); clipNear: 0.05; clipFar: 500 }
        DirectionalLight { eulerRotation.x: -40; eulerRotation.y: 30 }
        Rowplay_athlete { id: athlete; eulerRotation.y: 180 }
    }

    Timer {
        interval: 50
        repeat: true
        running: true
        onTriggered: {
            if (win.step >= win.plan.length) { console.log("LODPROBE done"); Qt.quit(); return }
            var p = win.plan[win.step]
            var model = win.find(athlete, "rowplayAthlete")
            var forearm = win.find(athlete, "athleteLeftForearm")
            if (win.wait === 0) {
                cam.position = Qt.vector3d(0, 1.0, p[1])
                cam.levelOfDetailBias = p[2]
                if (win.rest === null)
                    win.rest = forearm.rotation
                forearm.rotation = p[3] ? win.rest.times(Quaternion.fromEulerAngles(0, 0, 100)) : win.rest
                for (var i = 0; i < 8; ++i)
                    model.morphTargets[i].weight = p[4] * 10
            }
            win.wait += 1
            if (win.wait === 12) {
                console.log("LODPROBE " + p[0] + " vertices " + view.renderStats.drawVertexCount
                            + " draws " + view.renderStats.drawCallCount + " meshBytes " + view.renderStats.meshDataSize)
                view.grabToImage(function(r) { r.saveToFile(win.out + "/" + p[0] + ".png") })
            }
            if (win.wait === 16) { win.wait = 0; win.step += 1 }
        }
    }
}
