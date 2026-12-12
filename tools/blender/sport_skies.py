# SPDX-License-Identifier: GPL-3.0-only
# SPDX-FileCopyrightText: 2022 The Qt Company Ltd.
#
# This file follows Qt Quick 3D 6.11.3's
# src/helpers/proceduralskytexturedata.cpp and the defaults in its
# proceduralskytexturedata_p.h (Copyright (C) 2022 The Qt Company Ltd.,
# LicenseRef-Qt-Commercial OR GPL-3.0-only). As a port of their sky formula
# it is GPL-3.0-only, where the repository's other tooling is
# GPL-3.0-or-later (ADR 0016). The skies it computes hold no Qt code and are
# MIT (ASSET_PROVENANCE.md).
"""The SkiErg and BikeErg skies: the procedural sky of Qt, baked.

The inputs of these skies are constants of the sport and the colour scheme,
and a prefilter at run time takes approximately 14 s with llvmpipe. Thus this
script generates the four skies one time (ADR 0016): an equirectangular HDR
written through the image API of Blender, prefiltered by the balsam of Qt and
compacted by `probes.compact_ktx`.

`radiance` is a port of `ProceduralSkyTextureData::generateSkyTexture` in Qt
Quick 3D 6.11.3 (`src/helpers/proceduralskytexturedata.cpp`, SHA-256 in
`QT_SOURCE`), at Medium quality (1024 x 512). It ports the formula in double
precision, not the float rounding of Qt.

The inputs below are the values of `rowplay_viewmodel::replay::palette`.
`build_all.py` records them in `MANIFEST.json`, and
`crates/rowplay-viewmodel/tests/baked_sky_inputs.rs` compares the record with
the Rust palette.
"""

import math
import struct

import numpy as np

QT_SOURCE = {
    "file": "qtquick3d/src/helpers/proceduralskytexturedata.cpp",
    "tag": "v6.11.3",
    "sha256": "da96b6d0dbec9eb68f25e2892f08bf03141115f31ac03e609f0ddfbf9d63bc5d",
}

# The defaults of ProceduralSkyTextureData (proceduralskytexturedata_p.h, Qt
# 6.11.3). The inputs set only the colours, the sun position and the three
# energies (1.0, the defaults). Each other parameter is the default.
SKY_CURVE = 0.09
GROUND_CURVE = 0.02
SUN_ANGLE_MIN = 1.0
SUN_ANGLE_MAX = 100.0
SUN_CURVE = 0.05
ENERGY = 1.0

# Medium quality: 1024 x 512. Thus the Quick 3D probe has 512 px faces
# (max(512, height / 2)), as the balsam probe has.
WIDTH, HEIGHT = 1024, 512

# The inputs for each sport and scheme. groundHorizonColor and
# groundBottomColor are the ground of the palette.
SKIES = (
    {"name": "sky-ski-light", "sport": "ski", "scheme": "light",
     "skyTop": "#357db3", "skyHorizon": "#dcecf5", "ground": "#d5e4ee", "sun": "#fff5cf",
     "sunLatitude": "56.025715", "sunLongitude": "-122.00538"},
    {"name": "sky-ski-dark", "sport": "ski", "scheme": "dark",
     "skyTop": "#061522", "skyHorizon": "#28516a", "ground": "#9fbfd0", "sun": "#e8d5a1",
     "sunLatitude": "56.025715", "sunLongitude": "-122.00538"},
    {"name": "sky-bike-light", "sport": "bike", "scheme": "light",
     "skyTop": "#edf3f4", "skyHorizon": "#cbd8da", "ground": "#c99b68", "sun": "#fff7d8",
     "sunLatitude": "52.009274", "sunLongitude": "-50.19443"},
    {"name": "sky-bike-dark", "sport": "bike", "scheme": "dark",
     "skyTop": "#1b2934", "skyHorizon": "#40515b", "ground": "#775337", "sun": "#f2c981",
     "sunLatitude": "52.009274", "sunLongitude": "-50.19443"},
)


def linear_color(hex_color):
    """`LinearColor(const QColor &)`: applies the sRGB transfer function to
    the channel floats of QColor, with the 0.04045 threshold of Qt."""
    channels = [int(hex_color[i:i + 2], 16) / 255.0 for i in (1, 3, 5)]
    return np.array([c / 12.92 if c < 0.04045 else ((c + 0.055) / 1.055) ** 2.4
                     for c in channels])


def ease(x, c):
    """The `ease` of the generator for 0 < c < 1, the only case that its defaults use."""
    if not 0.0 < c < 1.0:
        raise ValueError("ease is ported for 0 < c < 1 only")
    x = np.clip(x, 0.0, 1.0)
    return 1.0 - np.power(1.0 - x, 1.0 / c)


def sun_direction(latitude, longitude):
    """Returns (0, 0, -1) turned by the latitude about X, then by the longitude about Y."""
    a, b = math.radians(latitude), math.radians(longitude)
    return np.array([-math.cos(a) * math.sin(b), math.sin(a), -math.cos(a) * math.cos(b)])


def radiance(sky, width=WIDTH, height=HEIGHT):
    """Returns linear RGB radiance, float32, shape (height, width, 3).

    Row 0 is the zenith: the j = 0 of the generator, which it writes to the
    last row of the texture, the top of the image. Column 0 is the phi = 0
    of the generator."""
    phi = (np.arange(width) / (width - 1)) * 2.0 * math.pi
    theta = (np.arange(height) / (height - 1)) * math.pi
    phi, theta = np.meshgrid(phi, theta)
    normal = np.stack((-np.sin(phi) * np.sin(theta), np.cos(theta),
                       -np.cos(phi) * np.sin(theta)), axis=-1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    v_angle = np.arccos(np.clip(normal[..., 1], -1.0, 1.0))

    top, horizon = linear_color(sky["skyTop"]), linear_color(sky["skyHorizon"])
    ground = linear_color(sky["ground"])
    sun = linear_color(sky["sun"]) * ENERGY

    # Ground: groundHorizonColor to groundBottomColor. The two are the ground
    # of the palette, thus the curve keeps it uniform.
    c_ground = (v_angle - math.pi * 0.5) / (math.pi * 0.5)
    ground_color = ground + ease(c_ground, GROUND_CURVE)[..., None] * (ground - ground)
    ground_color = ground_color * ENERGY

    # Sky: skyHorizonColor to skyTopColor, then the sun disc and the glow.
    c_sky = v_angle / (math.pi * 0.5)
    sky_color = horizon + ease(1.0 - c_sky, SKY_CURVE)[..., None] * (top - horizon)
    sky_color = sky_color * ENERGY
    direction = sun_direction(float(np.float32(sky["sunLatitude"])),
                              float(np.float32(sky["sunLongitude"])))
    sun_angle = np.degrees(np.arccos(np.clip(normal @ direction, -1.0, 1.0)))
    # The sun is opaque, thus `color.blend(sun)` is the sun.
    glow = ease((sun_angle - SUN_ANGLE_MIN) / (SUN_ANGLE_MAX - SUN_ANGLE_MIN), SUN_CURVE)
    glowing = sun + glow[..., None] * (sky_color - sun)
    sky_color = np.where((sun_angle < SUN_ANGLE_MIN)[..., None], sun,
                         np.where((sun_angle < SUN_ANGLE_MAX)[..., None], glowing, sky_color))

    color = np.where((normal[..., 1] < 0)[..., None], ground_color, sky_color)
    return color.astype(np.float32)


def read_hdr(path):
    """Decodes a Radiance RGBE file to float32 (H, W, 3), row 0 at the top.

    It accepts only the layout that Blender writes: `-Y H +X W`, with flat or
    new-style run-length scanlines. It refuses each other layout."""
    data = path.read_bytes()
    end = data.find(b"\n\n")
    if not data.startswith(b"#?") or end < 0 or end > 4096:
        raise ValueError("not a Radiance HDR header")
    if b"FORMAT=32-bit_rle_rgbe" not in data[:end]:
        raise ValueError("unsupported HDR format")
    line_end = data.index(b"\n", end + 2)
    size = data[end + 2:line_end].split()
    if len(size) != 4 or size[0] != b"-Y" or size[2] != b"+X":
        raise ValueError("unsupported HDR orientation")
    height, width = int(size[1]), int(size[3])
    if not (0 < width <= 8192 and 0 < height <= 8192):
        raise ValueError("HDR size out of range")
    pos = line_end + 1
    rgbe = np.zeros((height, width, 4), dtype=np.uint8)
    for row in range(height):
        if data[pos:pos + 2] == b"\x02\x02" and 8 <= width < 32768:
            if struct.unpack(">H", data[pos + 2:pos + 4])[0] != width:
                raise ValueError("HDR scanline width mismatch")
            pos += 4
            for channel in range(4):
                col = 0
                while col < width:
                    count = data[pos]
                    pos += 1
                    if count > 128:
                        count -= 128
                        rgbe[row, col:col + count, channel] = data[pos]
                        pos += 1
                    else:
                        if count == 0:
                            raise ValueError("bad HDR run")
                        rgbe[row, col:col + count, channel] = np.frombuffer(
                            data, dtype=np.uint8, count=count, offset=pos)
                        pos += count
                    col += count
                if col != width:
                    raise ValueError("HDR run overflows its scanline")
        else:
            rgbe[row] = np.frombuffer(data, dtype=np.uint8, count=width * 4,
                                      offset=pos).reshape(width, 4)
            pos += width * 4
    if pos != len(data):
        raise ValueError("unexpected trailing HDR data")
    exponent = rgbe[..., 3].astype(np.int32)
    scale = np.where(exponent > 0, np.ldexp(1.0, exponent - 136), 0.0)
    return (rgbe[..., :3].astype(np.float64) * scale[..., None]).astype(np.float32)


def check_written(path, expected):
    """Makes sure that the HDR from Blender decodes to the generated radiance
    in the precision of RGBE (2^-7 of the largest channel of each texel).
    Returns the largest relative error."""
    decoded = read_hdr(path)
    if decoded.shape != expected.shape:
        raise ValueError(f"HDR is {decoded.shape}, expected {expected.shape}")
    peak = np.maximum(expected.max(axis=-1, keepdims=True), 1e-6)
    error = float((np.abs(decoded - expected) / peak).max())
    if error > 2.0 ** -7:
        raise ValueError(f"HDR differs from the generated sky by {error:.5f} of a texel's peak")
    return error
