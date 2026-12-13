// SPDX-License-Identifier: GPL-3.0-or-later
// The sky of the SkiErg venue (ADR 0016). SkyMaterial renders ski-sky.frag
// into a cube, which is the background and the source of the image-based
// lighting.
import QtQuick
import QtQuick3D
import RowPlay

SkyMaterial {
    // The direction from the venue to the sun. The scene gives the direction
    // of its key light, thus the sun in the sky and the light agree.
    required property vector3d toSun

    fragmentShader: "ski-sky.frag"
    // The size of the rowing sky.
    radianceMapSize: 512

    // The uniforms of ski-sky.frag, by name. The colours are
    // `palette::sky_colors`.
    property color zenith: Replay.skyColors.zenith
    property color horizon: Replay.skyColors.horizon
    property color ground: Replay.skyColors.ground
    property color sun: Replay.skyColors.sun
}
