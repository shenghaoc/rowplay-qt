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
"""The SkiErg and BikeErg skies: Qt's procedural sky, baked (issue #67).

Until 2026-12 the replay built these two sports' skies at run time with Qt
Quick 3D's `ProceduralSkyTextureData`, and Quick 3D prefiltered each into the
light probe on the first frame after every sport change: about 14 s under
llvmpipe. Their inputs never vary at run time. They are constants of the
sport and the colour scheme (the web venue palette and the key light's
offset). So the same four skies are generated here, once, and baked through
the rower's pipeline (ADR 0016): an equirectangular HDR written through
Blender's image API, prefiltered by Qt's balsam, compacted by
`probes.compact_ktx`.

`radiance` is a port of `ProceduralSkyTextureData::generateSkyTexture` in Qt
Quick 3D 6.11.3 (`src/helpers/proceduralskytexturedata.cpp`, SHA-256 in
`QT_SOURCE`): the same per-texel formula, colour conversion, curves, sun disc
and glow, at the size the replay used (Medium quality, 1024 x 512). It ports
the formula, not Qt's float rounding: it computes in double precision, and
the HDR's 8-bit mantissas are far coarser than the difference.

The inputs below are the values of `rowplay_viewmodel::replay::palette`
(`sky_palette`, `sun_elevation_degrees`, `sun_azimuth_degrees`) that the
replay passed to the generator. `build_all.py` records them in
`MANIFEST.json`, and `crates/rowplay-viewmodel/tests/baked_sky_inputs.rs`
fails when the Rust palette and the recorded inputs disagree.
"""

import math
import struct

import numpy as np

QT_SOURCE = {
    "file": "qtquick3d/src/helpers/proceduralskytexturedata.cpp",
    "tag": "v6.11.3",
    "sha256": "da96b6d0dbec9eb68f25e2892f08bf03141115f31ac03e609f0ddfbf9d63bc5d",
}

# ProceduralSkyTextureData's defaults (proceduralskytexturedata_p.h, Qt
# 6.11.3). The replay set only the colours, the sun's position and the three
# energies (1.0, the defaults), so every other parameter is the default.
SKY_CURVE = 0.09
GROUND_CURVE = 0.02
SUN_ANGLE_MIN = 1.0
SUN_ANGLE_MAX = 100.0
SUN_CURVE = 0.05
ENERGY = 1.0

# Medium quality, the replay's: 1024 x 512, so Quick 3D's probe has 512 px
# faces (max(512, height / 2)), as balsam's does.
WIDTH, HEIGHT = 1024, 512

# The replay's inputs per sport and scheme. groundHorizonColor and
# groundBottomColor were both the palette's ground.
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
    """`LinearColor(const QColor &)`: QColor's channel floats through the sRGB
    transfer function, with Qt's 0.04045 threshold."""
    channels = [int(hex_color[i:i + 2], 16) / 255.0 for i in (1, 3, 5)]
    return np.array([c / 12.92 if c < 0.04045 else ((c + 0.055) / 1.055) ** 2.4
                     for c in channels])


def ease(x, c):
    """The generator's `ease` for 0 < c < 1, the only case its defaults use."""
    if not 0.0 < c < 1.0:
        raise ValueError("ease is ported for 0 < c < 1 only")
    x = np.clip(x, 0.0, 1.0)
    return 1.0 - np.power(1.0 - x, 1.0 / c)


def sun_direction(latitude, longitude):
    """(0, 0, -1) turned by the latitude about X, then the longitude about Y."""
    a, b = math.radians(latitude), math.radians(longitude)
    return np.array([-math.cos(a) * math.sin(b), math.sin(a), -math.cos(a) * math.cos(b)])


def radiance(sky, width=WIDTH, height=HEIGHT):
    """Linear RGB radiance, float32, shape (height, width, 3). Row 0 is the
    zenith (the generator's j = 0, which it writes to the texture's last
    row: the top of the image), column 0 is the generator's phi = 0."""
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

    # Ground: groundHorizonColor towards groundBottomColor; the replay set
    # both to the palette's ground, so the curve leaves it uniform.
    c_ground = (v_angle - math.pi * 0.5) / (math.pi * 0.5)
    ground_color = ground + ease(c_ground, GROUND_CURVE)[..., None] * (ground - ground)
    ground_color = ground_color * ENERGY

    # Sky: skyHorizonColor towards skyTopColor, then the sun disc and glow.
    c_sky = v_angle / (math.pi * 0.5)
    sky_color = horizon + ease(1.0 - c_sky, SKY_CURVE)[..., None] * (top - horizon)
    sky_color = sky_color * ENERGY
    direction = sun_direction(float(np.float32(sky["sunLatitude"])),
                              float(np.float32(sky["sunLongitude"])))
    sun_angle = np.degrees(np.arccos(np.clip(normal @ direction, -1.0, 1.0)))
    # The sun is opaque, so `color.blend(sun)` is the sun itself.
    glow = ease((sun_angle - SUN_ANGLE_MIN) / (SUN_ANGLE_MAX - SUN_ANGLE_MIN), SUN_CURVE)
    glowing = sun + glow[..., None] * (sky_color - sun)
    sky_color = np.where((sun_angle < SUN_ANGLE_MIN)[..., None], sun,
                         np.where((sun_angle < SUN_ANGLE_MAX)[..., None], glowing, sky_color))

    color = np.where((normal[..., 1] < 0)[..., None], ground_color, sky_color)
    return color.astype(np.float32)


def read_hdr(path):
    """A Radiance RGBE file (as Blender writes it: `-Y H +X W`, flat or
    new-style run-length scanlines), decoded to float32 (H, W, 3), row 0 at
    the top. Bounded: it refuses anything else rather than guess."""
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
    """The HDR Blender wrote decodes to the generated radiance within RGBE's
    precision: each texel's largest channel within 2^-7 of its own value (an
    8-bit mantissa, truncated or rounded), the others within that much of
    the largest. Returns the largest relative error found."""
    decoded = read_hdr(path)
    if decoded.shape != expected.shape:
        raise ValueError(f"HDR is {decoded.shape}, expected {expected.shape}")
    peak = np.maximum(expected.max(axis=-1, keepdims=True), 1e-6)
    error = float((np.abs(decoded - expected) / peak).max())
    if error > 2.0 ** -7:
        raise ValueError(f"HDR differs from the generated sky by {error:.5f} of a texel's peak")
    return error
