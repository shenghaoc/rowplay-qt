# SPDX-License-Identifier: GPL-3.0-or-later
"""The height field of the water normal map. It does not use Blender.

The field is periodic on an 8 m tile: its components have integer wave
vectors on the torus of the tile. `WATER` gives the wind-sea spectrum:
log-uniform wavelengths, a cos^6 spread about the wind with a second
direction, a slope that decreases with the wavelength, and a seeded gust
variation.

The slopes are scaled to an RMS of 0.11, which keeps the ripples visible near
the boat and the far water quiet (docs/assets.md). `RowingWater.qml` repeats
the tile each 8 m (6000 m / 750). The boat moves across the tile, and the
tile does not scroll. The tests in `test_water.py` examine the field.
"""

import math

import numpy as np

SEED = 20260926
WATER = {"tile": 8.0, "size": 512, "components": 360, "wavelength": [0.06, 2.8],
         "wind": 28.0, "spread": 6.0, "second": {"share": 0.28, "offset": 74.0, "slope": 0.55},
         "tilt": 0.45, "gust": 0.18, "rmsSlope": 0.11}


def components(spec=WATER, seed=SEED):
    """Returns (m, q) -> (slope, phase): integer wave vectors from the spectrum."""
    rng = np.random.default_rng(seed)
    tile = spec["tile"]
    lam_min, lam_max = spec["wavelength"]
    wind = math.radians(spec["wind"])
    second = spec["second"]
    comps = {}
    tries = 0
    while len(comps) < spec["components"]:
        tries += 1
        if tries > spec["components"] * 400:
            raise ValueError("water spectrum: too few distinct wave vectors")
        lam = math.exp(rng.uniform(math.log(lam_min), math.log(lam_max)))
        is_second = rng.uniform() < second["share"]
        centre = wind + (math.radians(second["offset"]) if is_second else 0.0)
        theta = rng.uniform(-math.pi, math.pi)
        if rng.uniform() > abs(math.cos((theta - centre) / 2.0)) ** spec["spread"]:
            continue
        k = tile / lam
        m, q = round(k * math.cos(theta)), round(k * math.sin(theta))
        if (m, q) == (0, 0) or (m, q) in comps or (-m, -q) in comps:
            continue
        lam_real = tile / math.hypot(m, q)
        if not lam_min * 0.8 <= lam_real <= lam_max * 1.25:
            continue
        slope = (lam_real / lam_max) ** spec["tilt"] * (second["slope"] if is_second else 1.0)
        comps[(m, q)] = (slope, rng.uniform(0, 2 * math.pi))
    return comps


def gusts(spec=WATER, seed=SEED):
    """Returns a maximum of six low wave vectors for the amplitude variation."""
    rng = np.random.default_rng(seed + 1)
    terms = []
    for _ in range(6):
        m, q = int(rng.integers(-2, 3)), int(rng.integers(-2, 3))
        phase = rng.uniform(0, 2 * math.pi)
        if (m, q) != (0, 0):
            terms.append((m, q, phase))
    return terms


def slopes(u, v, comps, terms, spec=WATER):
    """Returns the unscaled slope field (d/du, d/dv) at tile angles u, v in [0, 2 pi)."""
    dx, dy = np.zeros_like(u), np.zeros_like(v)
    for (m, q), (slope, phase) in comps.items():
        k = math.hypot(m, q)
        wave = np.cos(m * u + q * v + phase)
        dx += slope * (m / k) * wave
        dy += slope * (q / k) * wave
    envelope = np.zeros_like(u)
    for m, q, phase in terms:
        envelope += np.cos(m * u + q * v + phase)
    return dx, dy, envelope


def normals(spec=WATER, seed=SEED):
    """Returns unit tangent-space normals (+Z up), with the rows bottom-up as
    Blender stores them, and the manifest record of the spectrum.

    The normals have the shape (size, size, 3)."""
    size = spec["size"]
    comps = components(spec, seed)
    terms = gusts(spec, seed)
    v, u = np.mgrid[:size, :size] / size * (2 * math.pi)
    dx, dy, envelope = slopes(u, v, comps, terms, spec)
    envelope = 1.0 + spec["gust"] * envelope / max(np.abs(envelope).max(), 1e-6)
    dx, dy = dx * envelope, dy * envelope
    scale = spec["rmsSlope"] / math.sqrt((dx * dx + dy * dy).mean())
    result = np.stack((-dx * scale, -dy * scale, np.ones_like(dx)), -1)
    result /= np.linalg.norm(result, axis=-1, keepdims=True)
    lams = sorted(spec["tile"] / math.hypot(m, q) for m, q in comps)
    record = dict(spec, components=len(comps), wavelengthDrawn=[round(lams[0], 4), round(lams[-1], 4)])
    return result, record
