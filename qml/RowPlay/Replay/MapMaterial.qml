// SPDX-License-Identifier: GPL-3.0-or-later
// A surface with a CC0 material set of assets/replay/materials/
// (ADR 0028). Each surface that uses such a set is an instance of this type.
// The mesh and `tint` give the colour. The maps give the detail, thus the
// colours of the scheme stay.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick3D

CustomMaterial {
    id: surface
    shadingMode: CustomMaterial.Shaded
    vertexShader: "map-surface.vert"
    fragmentShader: "map-surface.frag"

    // The directory of the set, for example "grass004".
    required property string set
    // The directory that holds the sets. Only the gate's sRGB probe
    // (SrgbProbe.qml) gives a different one.
    property string mapRoot: "qrc:/qt/qml/RowPlay/Environments/materials/"
    // The edge of the largest level in the file name: "1k", or "512" for a
    // set that only small parts use.
    property string resolution: "1k"
    // False draws the colours of the mesh only and loads no map.
    property bool maps: false
    // The set has a colour map, and the surface uses it.
    property bool colorMap: false

    // The uniforms of map-surface.frag, by name. Each surface gives its
    // colour from the scheme, thus the type has no default colour.
    required property color tint
    property real detail: maps ? 1.0 : 0.0
    property real colorDetail: maps && colorMap ? 1.0 : 0.0
    // The mean of the colour map in linear light, which
    // `cargo xtask assets materials` prints.
    property vector3d colorMean: Qt.vector3d(1, 1, 1)
    // The mean of the occlusion map, which the same task prints.
    property real occlusionMean: 1.0
    // 1: only the green of the mesh gets the hue of the colour map.
    property real hueOnGreen: 0.0
    // A second set for the ground that is not green in the mesh: the earth of
    // a bank. The surface uses the colour map and the normal map of the set.
    // An empty name gives none.
    property string soilSet: ""
    property string soilResolution: "512"
    readonly property bool soilMaps: maps && soilSet !== ""
    property real soil: soilMaps ? 1.0 : 0.0
    property vector3d soilColorMean: Qt.vector3d(1, 1, 1)
    property real soilTile: 2.0
    // The share of the second colour sample at a larger scale, which hides
    // the repeat of the tile. 0 takes no second sample.
    property real broadMix: 0.4
    // Patches of 2 m to 6 m in the turf: clover, dry grass and wear. The shade
    // of the colour map at a very large scale gives them. 0 gives none.
    property real patches: 0.0
    // The edge of one tile in the scene, in metres.
    property real tileSize: 2.0
    property real occlusion: 0.5
    property real bump: 0.35
    // 1: the roughness map cannot make the surface smoother than
    // `dryRoughness`.
    property real roughFloor: 1.0
    // The detail has its full amount to `nearDistance` metres from the
    // camera, and `farDetail` of it from `farDistance`.
    property real nearDistance: 12
    property real farDistance: 45
    property real farDetail: 0.12
    // A part that moves has the maps in the space of its mesh. `tileSize` is
    // then in the units of the mesh.
    property bool meshSpace: false
    property real meshMapping: meshSpace ? 1.0 : 0.0
    // A building has texture coordinates in metres, and the maps follow them.
    property bool uvSpace: false
    property real uvMapping: uvSpace ? 1.0 : 0.0
    property real metalness: 0.0
    // Groomed ridges along a ring around the origin: the slope of a ridge,
    // the distance between two ridges in metres, and the shade in a furrow.
    property real ridge: 0.0
    property real ridgeSpacing: 0.05
    property real ridgeShade: 0.08
    // The wet band at the water plane. A `wetHeight` of 0 gives none.
    property real wetHeight: 0.0
    property real wetShade: 0.6
    property real dryRoughness: 0.95
    property real wetRoughness: 0.45
    property real drySpecular: 0.2
    property real wetSpecular: 0.5

    component Map: Texture {
        required property string map
        required property bool used
        property string from: surface.set
        property string size: surface.resolution
        source: used
                ? surface.mapRoot + from + "/" + from + "-" + map + "-" + size + ".ktx"
                : ""
        // The file has its mip levels.
        mipFilter: Texture.Linear
        tilingModeHorizontal: Texture.Repeat
        tilingModeVertical: Texture.Repeat
    }
    property TextureInput colorMapInput: TextureInput {
        enabled: surface.maps && surface.colorMap
        texture: Map { map: "color"; used: surface.maps && surface.colorMap }
    }
    property TextureInput normalMap: TextureInput { enabled: surface.maps; texture: Map { map: "normal"; used: surface.maps } }
    property TextureInput soilColorMap: TextureInput {
        enabled: surface.soilMaps
        texture: Map { map: "color"; used: surface.soilMaps; from: surface.soilSet; size: surface.soilResolution }
    }
    property TextureInput soilNormalMap: TextureInput {
        enabled: surface.soilMaps
        texture: Map { map: "normal"; used: surface.soilMaps; from: surface.soilSet; size: surface.soilResolution }
    }
    property TextureInput ormMap: TextureInput { enabled: surface.maps; texture: Map { map: "orm"; used: surface.maps } }
}
