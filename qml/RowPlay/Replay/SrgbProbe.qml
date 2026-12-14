// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick3D

// The check of the colour decode of MapMaterial (backend/srgb_probe.rs). The
// left half is MapMaterial with a colour map of one known texel. The right
// half is a PrincipledMaterial with the 8-bit colour of that texel. The
// light, the roughness and the tonemap are the same, and nothing is
// specular, thus the two halves have the same pixels only if the shader
// decodes the sRGB texel to the linear value that Qt gives the colour.
// Only the gate walk loads this item.
View3D {
    id: probe
    // The directory of the probe set, from Settings.gateSrgbProbeMaps().
    required property string mapRoot
    // The texel, as backend/srgb_probe.rs writes it.
    required property color texel

    width: 160
    height: 80
    environment: SceneEnvironment {
        backgroundMode: SceneEnvironment.Color
        clearColor: "black"
        tonemapMode: SceneEnvironment.TonemapModeNone
        antialiasingMode: SceneEnvironment.NoAA
    }
    OrthographicCamera {
        position: Qt.vector3d(0, 0, 100)
        clipNear: 1
        clipFar: 200
        horizontalMagnification: 1
        verticalMagnification: 1
    }
    DirectionalLight {
        // Along -z, onto the two quads.
        eulerRotation: Qt.vector3d(0, 0, 0)
        brightness: 0.9
        ambientColor: "black"
    }
    Model {
        source: "#Rectangle"
        // The rectangle is 100 units square: each quad covers its half.
        x: -40
        scale: Qt.vector3d(0.8, 0.8, 1)
        materials: MapMaterial {
            set: "probe"
            mapRoot: probe.mapRoot
            // The texel alone gives the colour.
            tint: "white"
            maps: true
            colorMap: true
            colorMean: Qt.vector3d(1, 1, 1)
            broadMix: 0.0
            tileSize: 1.0
            occlusion: 0.0
            bump: 0.0
            dryRoughness: 1.0
            drySpecular: 0.0
            nearDistance: 1000
            farDistance: 2000
        }
    }
    Model {
        source: "#Rectangle"
        x: 40
        scale: Qt.vector3d(0.8, 0.8, 1)
        materials: PrincipledMaterial {
            baseColor: probe.texel
            roughness: 1.0
            metalness: 0.0
            specularAmount: 0.0
        }
    }
}
