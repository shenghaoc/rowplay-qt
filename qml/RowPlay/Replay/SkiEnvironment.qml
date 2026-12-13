// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick3D
import RowPlay

// The SkiErg environment: the foothills and the range beyond the trees, and
// the snowdrifts at the course. build.rs converts the meshes of
// ski-environment.blend, one of each part for each tier. The vendored
// venue has no hills and no snowbanks. Vertex colours
// give the albedo, and the material colour is the tint of the scheme.
Node {
    id: environment
    required property int tier
    readonly property string tierName: ["low", "medium", "high", "ultra"][Math.max(0, Math.min(3, tier))]
    readonly property string meshes: "qrc:/qt/qml/RowPlay/ReplayAssets/ski-environment/meshes/environment_ski_"

    PrincipledMaterial {
        id: land
        baseColor: Replay.snowColors.land
        vertexColorsEnabled: true
        roughness: 0.95
    }

    Model {
        objectName: "environment:ski:terrain"
        source: environment.meshes + "terrain_" + environment.tierName + "_mesh.mesh"
        materials: [land]
        castsShadows: false
        receivesShadows: false
    }
    // The drifts stand at the course, thus they receive the shadow of the
    // key light at High and Ultra.
    Model {
        objectName: "environment:ski:drifts"
        source: environment.meshes + "drifts_" + environment.tierName + "_mesh.mesh"
        materials: [land]
        castsShadows: false
        receivesShadows: true
    }
}
