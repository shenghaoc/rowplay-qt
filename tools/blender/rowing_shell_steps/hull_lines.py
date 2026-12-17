# SPDX-License-Identifier: GPL-3.0-or-later
"""The lines of the hull: the station table, the section law and the draft for the load."""
import math
from numpy.polynomial import polynomial
HALF_LENGTH = 3.9
COCKPIT_BOW, COCKPIT_STERN = -0.86, 0.99
SKIN = 0.007
def lerp(a, b, t):
    return a + (b - a) * t


def smooth(t):
    t = min(max(t, 0.0), 1.0)
    return t * t * (3 - 2 * t)


def interp(points, x):
    """Monotone cubic interpolation (Fritsch-Carlson) through sorted (x, y) points."""
    xs = [p[0] for p in points]
    ys = [p[1] for p in points]
    if x <= xs[0]:
        return ys[0]
    if x >= xs[-1]:
        return ys[-1]
    n = len(xs)
    d = [(ys[i + 1] - ys[i]) / (xs[i + 1] - xs[i]) for i in range(n - 1)]
    m = [d[0]] + [0.0 if d[i - 1] * d[i] <= 0 else (d[i - 1] + d[i]) / 2
                  for i in range(1, n - 1)] + [d[-1]]
    for i in range(n - 1):
        if d[i] == 0:
            m[i] = m[i + 1] = 0.0
        else:
            a, b = m[i] / d[i], m[i + 1] / d[i]
            s = a * a + b * b
            if s > 9:
                t = 3 / math.sqrt(s)
                m[i], m[i + 1] = t * a * d[i], t * b * d[i]
    i = max(j for j in range(n - 1) if xs[j] <= x)
    h = xs[i + 1] - xs[i]
    t = (x - xs[i]) / h
    return ((2 * t ** 3 - 3 * t ** 2 + 1) * ys[i] + (t ** 3 - 2 * t ** 2 + t) * h * m[i]
            + (-2 * t ** 3 + 3 * t ** 2) * ys[i + 1] + (t ** 3 - t ** 2) * h * m[i + 1])


# ---- Hull ---------------------------------------------------------------------
# The mid-body is the mean of the two 7.8 m single-scull moulds of Falcon
# (falconracingamerica.com, moulds 212 and 116): 0.2755 at the waterline,
# 0.346 at the sheer, 0.2225 deep and 0.4275 across the gunwales. The Maas
# 27 is a second source. Each section is a superellipse below the waterline
# (FULLNESS), then flares to the sheer. From |z| 2.9 out, the ends have
# their own plan form, sheer and stems.
FALCON_WATERLINE = 0.2755
FALCON_MAX_WIDTH = 0.346
FALCON_DEPTH = 0.2225
FALCON_GUNWALE = 0.4275
# The sheer above the water at the cockpit. With the elliptic bottom, Falcon's
# depth of 0.2225 would put the sheer 0.14 m above the water and 0.04 m above
# the seat: the hips and thighs of the athlete would go into the gunwales.
# 0.075 is the highest sheer that keeps them out (hero-fit); the hull is
# 0.159 m deep at the cockpit, a recorded mismatch (docs/hero-fit.md).
TOPSIDE = 0.075
WATERLINE_SHARE = FALCON_WATERLINE / FALCON_MAX_WIDTH
FLARE = 1.6       # the flare of the topsides: their half-width increases as height**FLARE
# The exponent of the bottom superellipse |x/a|**n + |y/h|**n = 1, which
# Falcon does not publish. A racing shell is semicircular in cross-section
# (Wikipedia, "Racing shell"), thus the bottom is an ellipse: 2. With the
# waterline beam of Falcon, the load floats it at 0.084 m, and the feet stay
# inside the hull with the heels 0.06 m below the water (hero-fit).
FULLNESS = 2.0
# Plan form (half-beam at the sheer): the max width of Falcon along the
# cockpit, with long fine entries at the two ends.
BEAM = [(-3.90, 0.004), (-3.72, 0.040), (-3.40, 0.082), (-2.90, 0.118),
        (-2.20, 0.146), (-1.40, 0.163), (-0.60, 0.171), (0.30, FALCON_MAX_WIDTH / 2),
        (0.95, 0.172), (1.60, 0.164), (2.40, 0.145), (3.10, 0.118),
        (3.60, 0.062), (3.90, 0.004)]
# The load: the 14 kg minimum hull of World Rowing (Rule 40 bye-law) and the
# athlete. Busta et al. 2023 give 91 kg at 1.899 m for heavyweight men. At
# the same body-mass index, 1.876 m (ADR 0021) gives 88.8 kg. Fresh water,
# 1000 kg/m3.
BOAT_KG = 14.0
ATHLETE_KG = 91.0 * (1.875996112823 / 1.899) ** 2
DISPLACEMENT = (BOAT_KG + ATHLETE_KG) / 1000.0
BOB = 0.0194          # the largest bob of the rower (course::profile, measured)
# The base sheer and keel, relative to the water at a draft of 0.204. The
# draft sets the sheer and keel of the mid-body (float_draft).
_PHASE2_SHEER = [(-3.90, 0.038), (-3.00, 0.066), (3.10, 0.062), (3.90, 0.032)]
_PHASE2_KEEL = [(-3.90, 0.016), (-3.55, -0.059), (-3.00, -0.144), (-2.20, -0.192),
                (-1.20, -0.204), (1.40, -0.204), (2.30, -0.199), (3.10, -0.148),
                (3.60, -0.056), (3.90, 0.014)]


def hull_tables(draft):
    """Returns the sheer and the keel for a draft at the cockpit."""
    keel = [(z, y if y > 0 else y * draft / 0.204) for z, y in _PHASE2_KEEL]
    top = TOPSIDE
    (z0, y0), (z1, y1), (z2, y2), (z3, y3) = _PHASE2_SHEER
    sheer = [(z0, y0), (z1, y1), (-1.80, (y1 + top) / 2 + 0.012), (-1.00, top),
             (1.10, top), (2.00, (y2 + top) / 2 + 0.012), (z2, y2), (z3, y3)]
    return sheer, keel


def beam(z):
    return interp(BEAM, z)


def _section(b, top, bottom, s, inset):
    """Returns the starboard half-section, s in [0, 1] from the keel to the sheer."""
    depth = max(top - bottom, 1e-4)
    wl = depth * WATERLINE_RATIO
    a = b * WATERLINE_SHARE
    if s <= 0.5:
        theta = s * math.pi
        power = 2 / FULLNESS
        return (max(a - inset, 0.0) * math.sin(theta) ** power,
                bottom + inset + (wl - inset) * (1 - math.cos(theta) ** power))
    t = (s - 0.5) * 2
    return (max(b * (WATERLINE_SHARE + (1 - WATERLINE_SHARE) * t ** FLARE) - inset, 0.0),
            bottom + wl + (depth - wl) * t)


def _area(b, top, bottom, water, steps=120):
    if water <= bottom:
        return 0.0
    area, last = 0.0, _section(b, top, bottom, 0.0, 0.0)
    for i in range(1, steps + 1):
        point = _section(b, top, bottom, i / steps, 0.0)
        if point[1] > water:
            span = (water - last[1]) / max(point[1] - last[1], 1e-12)
            point = (lerp(last[0], point[0], span), water)
        area += (last[0] + point[0]) * (point[1] - last[1])
        if point[1] >= water:
            break
        last = point
    return area


def _volume(draft, stations=240):
    sheer_t, keel_t = hull_tables(draft)
    dz = 2 * HALF_LENGTH / stations
    return sum(_area(interp(BEAM, z), interp(sheer_t, z), interp(keel_t, z), 0.0) * dz
               for z in (-HALF_LENGTH + (i + 0.5) * dz for i in range(stations)))


def float_draft():
    """Returns the draft at which the hull volume below the water carries
    DISPLACEMENT: the waterline at equilibrium."""
    lo, hi = 0.02, 0.2
    for _ in range(48):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if _volume(mid) < DISPLACEMENT else (lo, mid)
    return (lo + hi) / 2


# The design waterline is the floating waterline.
WATERLINE_RATIO = 0.084 / (0.084 + TOPSIDE)   # the solve below replaces this value
for _ in range(40):
    DRAFT = float_draft()
    if abs(DRAFT / (DRAFT + TOPSIDE) - WATERLINE_RATIO) < 1e-10:
        break
    WATERLINE_RATIO = DRAFT / (DRAFT + TOPSIDE)
SHEER, KEEL = hull_tables(DRAFT)


def sheer(z):
    return interp(SHEER, z)


def keel(z):
    return interp(KEEL, z)


def crown(z):
    if z < 0:
        return 0.040 * smooth((z + HALF_LENGTH) / 1.6)
    return 0.036 * smooth((HALF_LENGTH - z) / 1.6)


def deck_y(x, z):
    b = max(beam(z), 1e-4)
    return sheer(z) + crown(z) * (1 - min(abs(x) / b, 1.0) ** 1.8)


def section_point(z, s, inset=0.0):
    return _section(beam(z), sheer(z), keel(z), s, inset)


def section_at_height(z, y, inset=0.0):
    lo, hi = 0.0, 1.0
    for _ in range(40):
        mid = (lo + hi) / 2
        if section_point(z, mid, inset)[1] < y:
            lo = mid
        else:
            hi = mid
    return section_point(z, hi, inset)[0]


def hull_sections():
    """Returns the section law of the cockpit span (`replayHullSections`).

    rowing-water.frag and rowing_shell::HullSections evaluate the same closed
    form. The half-beam at the sheer is a degree-5 polynomial in
    u = (2 z - bow - stern) / (stern - bow), fitted in 0.1 mm. Below the
    water the section is a superellipse to the keel. Above the water it
    flares to the sheer. An inset makes the section narrower and lifts its
    bottom. The values are rounded, thus each platform writes the same bytes."""
    lo, hi = COCKPIT_BOW, COCKPIT_STERN
    zs = [lerp(lo, hi, i / 200) for i in range(201)]
    us = [(2 * z - lo - hi) / (hi - lo) for z in zs]
    coefficients = [float(f"{c:.10g}") for c in polynomial.polyfit(us, [beam(z) for z in zs], 5)]
    worst = max(abs(sum(c * u ** k for k, c in enumerate(coefficients)) - beam(z)) for u, z in zip(us, zs))
    if worst > 1e-4:
        raise ValueError(f"the beam polynomial misses the plan form by {worst * 1000:.3f} mm")
    return {"span": [lo, hi], "beam": coefficients,
            "waterlineShare": float(f"{WATERLINE_SHARE:.12g}"), "draft": float(f"{DRAFT:.12g}"),
            "fullness": FULLNESS, "topside": float(f"{TOPSIDE:.12g}"), "flare": FLARE,
            "skin": SKIN}


def sections_half_width(law, z, y, inset=0.0):
    """Returns the half-width that `replayHullSections` gives at station z and height y."""
    lo, hi = law["span"]
    u = (2 * z - lo - hi) / (hi - lo)
    b = sum(c * u ** k for k, c in enumerate(law["beam"]))
    share = law["waterlineShare"]
    if y <= 0:
        depth = law["draft"] - inset
        if depth <= 0 or -y >= depth:
            return 0.0
        return (max(b * share - inset, 0.0)
                * max(1 - (-y / depth) ** law["fullness"], 0.0) ** (1 / law["fullness"]))
    t = min(y / law["topside"], 1.0)
    return max(b * (share + (1 - share) * t ** law["flare"]) - inset, 0.0)
