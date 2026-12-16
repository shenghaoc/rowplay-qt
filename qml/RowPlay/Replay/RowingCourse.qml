// SPDX-License-Identifier: GPL-3.0-or-later
// The buoys of the six lanes (tools/blender/rowing_course.py). A buoy is
// 15 cm wide, thus it has its full mesh only near the camera. Beyond
// `farEnd` it is smaller than a pixel and is not drawn.
import QtQuick
import QtQuick3D
import RowPlay.ReplayAssets

Node {
    id: course
    readonly property real nearEnd: 30
    readonly property real farEnd: 500
    PrincipledMaterial { id: buoyMaterial; baseColor: "white"; roughness: 0.48 }
    // build.rs exports the instance table.
    component Placements: FileInstancing {
        source: "qrc:/qt/qml/RowPlay/ReplayAssets/instances/course.bin"
    }
    Placements { id: nearPlacements }
    Placements { id: farPlacements }
    CourseBuoy { id: buoy }
    CourseBuoyFar { id: farBuoy }

    function applyInstances(node, placements, from, to) {
        if (node.instancing !== undefined && node.source !== undefined) {
            node.instancing = placements
            node.instancingLodMin = from
            node.instancingLodMax = to
            node.materials = [buoyMaterial]
            node.castsShadows = false
            node.receivesShadows = false
        }
        var children = node.children
        for (let i = 0; children && i < children.length; ++i)
            applyInstances(children[i], placements, from, to)
    }
    Component.onCompleted: {
        applyInstances(buoy, nearPlacements, -1, nearEnd)
        applyInstances(farBuoy, farPlacements, nearEnd, farEnd)
    }
}
