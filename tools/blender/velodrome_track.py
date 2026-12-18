# SPDX-License-Identifier: GPL-3.0-or-later
"""The geometry of the BikeErg velodrome track: a UCI 250 m indoor track.

The track is the ruled surface of Stanoev (2022), "On technical
considerations of UCI-regulated velodrome track design", arXiv 2207.13556,
equation (12):

- The directrix is the inner edge of the blue band. It has two straights,
  two circular bends of radius `BEND_RADIUS` and four transition curves
  whose curvature grows linearly (Euler spirals). Section 5 and Table 4 of
  the paper give the symmetric design that this module follows.
- The banking is `BANK_STRAIGHT` on the straights and `BANK_BEND` in the
  bends. It changes on the transition curves only, as a sinusoid (the
  paper, Table 4(a), names the shape and gives no equation). Of the
  sinusoidal ramps this is `t - sin(2 pi t) / (2 pi)`, whose first and
  second derivatives are 0 at both ends of the transition, the conditions
  that the paper sets for the quintic curvature (Eq. 16). With a half
  cosine the second derivative jumps there, and so does the curvature of
  each line up the banking: the stayers' line turned 0.55 degrees of lean
  at 11 m/s in 0.1 m where a bend starts.
- The safety zone is level, the blue band has the constant slope
  `BANK_BLUE_BAND`, and the track has the banking of its station.
- The measuring line is `MEASURING_LINE` up the slope from the inner edge of
  the track (UCI Art. 3.6.069 and 3.6.079). The lap is measured on it and
  is `LAP` metres. `_straight_half()` solves the length of the straights
  for that lap.

The UCI article "What is track cycling?" gives the track of Shanghai: 250 m,
7.5 m wide, 45 degrees in the bends and 13 degrees on the straights. The
paper gives the bend radius (21.5 m, in the UCI range of 19 m to 25 m), the
length of a transition (31.56 m) and the slope of the blue band (12
degrees). The blue band is 10 % of the track width (Art. 3.6.071) and the
blue band and the safety zone are 4 m together (Art. 3.6.072).

Axes: Blender, metres, +Z up. The centre of the track is the origin. The
home straight is at -Y and the riders go towards +X on it, thus they turn
left (anticlockwise from above). The finish line is at lap distance 0, at
the middle of the home straight. glTF gives (x, z, -y).

The module uses `math` only, thus `cargo xtask` and the tests can run it
without Blender.
"""

import math

LAP = 250.0
TRACK_WIDTH = 7.5
BLUE_BAND = 0.1 * TRACK_WIDTH
SAFETY_ZONE = 4.0 - BLUE_BAND
BEND_RADIUS = 21.5
TRANSITION = 31.56
BANK_STRAIGHT = math.radians(13.0)
BANK_BEND = math.radians(45.0)
BANK_BLUE_BAND = math.radians(12.0)
# Rulings on the track, from its inner edge, in metres (UCI Art. 3.6.079 to
# 3.6.081). Each value is the inner edge of its 5 cm line (Art. 3.6.078).
MEASURING_LINE = 0.20
SPRINTERS_LINE = 0.85
STAYERS_LINE = max(TRACK_WIDTH / 3.0, 2.45)
LINE_WIDTH = 0.05
# The half arc of a bend: the transition turns the heading by
# TRANSITION / (2 R), and the quadrant turns it by a quarter turn.
ARC_HALF = BEND_RADIUS * (math.pi / 2.0) - TRANSITION / 2.0


def _bank(t):
    """The banking at the fraction `t` of a transition (0 = straight): the
    sinusoidal ramp `t - sin(2 pi t) / (2 pi)`. Its first and its second
    derivative are 0 at both ends."""
    t = min(max(t, 0.0), 1.0)
    ramp = t - math.sin(2.0 * math.pi * t) / (2.0 * math.pi)
    return BANK_STRAIGHT + (BANK_BEND - BANK_STRAIGHT) * ramp


def _bank_rate(t):
    """d(bank)/ds on a transition."""
    if t <= 0.0 or t >= 1.0:
        return 0.0
    return (BANK_BEND - BANK_STRAIGHT) * (1.0 - math.cos(2.0 * math.pi * t)) / TRANSITION


def _quadrant_profile(s, half):
    """Curvature, banking and d(bank)/ds at `s` metres of the directrix in
    the first quadrant (from the middle of the home straight to the apex of
    the bend)."""
    if s <= half:
        return 0.0, BANK_STRAIGHT, 0.0
    if s <= half + TRANSITION:
        t = (s - half) / TRANSITION
        return t / BEND_RADIUS, _bank(t), _bank_rate(t)
    return 1.0 / BEND_RADIUS, BANK_BEND, 0.0


def _offset(bank, ruling):
    """The horizontal and vertical offset of a ruling from the directrix
    (equation 12 of the paper). A negative ruling is on the blue band or the
    safety zone."""
    if ruling >= 0.0:
        a = BLUE_BAND * math.cos(BANK_BLUE_BAND) + ruling * math.cos(bank)
        b = BLUE_BAND * math.sin(BANK_BLUE_BAND) + ruling * math.sin(bank)
        return a, b
    if ruling >= -BLUE_BAND:
        d = ruling + BLUE_BAND
        return d * math.cos(BANK_BLUE_BAND), d * math.sin(BANK_BLUE_BAND)
    return ruling + BLUE_BAND, 0.0


def _quadrant_length(half, ruling, steps=4000):
    """The length of the ruling over the first quadrant (Simpson rule)."""
    total = half
    for start, length in ((half, TRANSITION), (half + TRANSITION, ARC_HALF)):
        h = length / steps
        acc = 0.0
        for i in range(steps + 1):
            s = start + i * h
            kappa, bank, rate = _quadrant_profile(s, half)
            a, _ = _offset(bank, ruling)
            da = -ruling * math.sin(bank) * rate if ruling >= 0.0 else 0.0
            db = ruling * math.cos(bank) * rate if ruling >= 0.0 else 0.0
            f = math.sqrt((1.0 + kappa * a) ** 2 + da * da + db * db)
            acc += f * (1 if i in (0, steps) else (4 if i % 2 else 2))
        total += acc * h / 3.0
    return total


def _straight_half():
    """Half the length of a straight on the directrix, for a lap of `LAP` on
    the measuring line (bisection)."""
    lo, hi = 0.0, 40.0
    for _ in range(60):
        mid = (lo + hi) / 2.0
        if 4.0 * _quadrant_length(mid, MEASURING_LINE) > LAP:
            hi = mid
        else:
            lo = mid
    return (lo + hi) / 2.0


STRAIGHT_HALF = _straight_half()
QUADRANT = STRAIGHT_HALF + TRANSITION + ARC_HALF
DIRECTRIX_LAP = 4.0 * QUADRANT


def _first_quadrant(step):
    """Samples (s, x, y, heading, curvature, bank, bank rate) of the
    directrix in the first quadrant, with the start at (0, 0)."""
    samples = []
    count = max(2, int(math.ceil(QUADRANT / step)))
    x = y = theta = 0.0
    previous = 0.0
    kappa0, bank0, rate0 = _quadrant_profile(0.0, STRAIGHT_HALF)
    samples.append((0.0, x, y, theta, kappa0, bank0, rate0))
    sub = 32
    for i in range(1, count + 1):
        s = QUADRANT * i / count
        h = (s - previous) / sub
        for j in range(sub):
            # Midpoint rule on the heading, which is the integral of the
            # curvature.
            sa = previous + j * h
            k1 = _quadrant_profile(sa, STRAIGHT_HALF)[0]
            km = _quadrant_profile(sa + h / 2.0, STRAIGHT_HALF)[0]
            k2 = _quadrant_profile(sa + h, STRAIGHT_HALF)[0]
            mid_theta = theta + h / 2.0 * (k1 + km) / 2.0
            x += h * math.cos(mid_theta)
            y += h * math.sin(mid_theta)
            theta += h * (k1 + 4.0 * km + k2) / 6.0
        previous = s
        kappa, bank, rate = _quadrant_profile(s, STRAIGHT_HALF)
        samples.append((s, x, y, theta, kappa, bank, rate))
    return samples


def directrix(step=0.25):
    """Samples of the full lap of the directrix, from the finish line, as
    dicts with s, x, y (Blender metres), heading (radians, 0 = +X), kappa and
    bank. The lap is point symmetric: the second quadrant is the first,
    reflected in the X axis and reversed, and the second half of the lap is
    the first half turned by half a turn."""
    first = _first_quadrant(step)
    apex_y = first[-1][2]
    # Put the centre of the track at the origin.
    q1 = [(s, x, y - apex_y, th, k, b) for s, x, y, th, k, b, _ in first]
    q2 = [(2 * QUADRANT - s, x, -y, math.pi - th, k, b) for s, x, y, th, k, b in reversed(q1)][1:]
    half = q1 + q2
    lap = half + [(s + 2 * QUADRANT, -x, -y, th + math.pi, k, b) for s, x, y, th, k, b in half][1:]
    return [dict(s=s, x=x, y=y, heading=th, kappa=k, bank=b) for s, x, y, th, k, b in lap]


def surface_point(sample, ruling):
    """The point of the surface at a directrix sample and a ruling (metres
    from the inner edge of the track, negative for the blue band and the
    safety zone), as (x, y, z) in Blender axes."""
    a, b = _offset(sample["bank"], ruling)
    # The outward normal: the right of the direction of travel.
    nx, ny = math.sin(sample["heading"]), -math.cos(sample["heading"])
    return (sample["x"] + a * nx, sample["y"] + a * ny, b)


def ruling_slope(sample, ruling):
    """The slope of the surface across the lap at a ruling, in radians."""
    if ruling >= 0.0:
        return sample["bank"]
    if ruling >= -BLUE_BAND:
        return BANK_BLUE_BAND
    return 0.0


def line_length(samples, ruling):
    """The 3D length of a ruling over the samples (polyline)."""
    points = [surface_point(sample, ruling) for sample in samples]
    return sum(math.dist(points[i], points[i + 1]) for i in range(len(points) - 1))


if __name__ == "__main__":
    lap = directrix(0.05)
    print(f"straight half {STRAIGHT_HALF:.4f} m, transition {TRANSITION} m, arc half {ARC_HALF:.4f} m")
    print(f"directrix lap {DIRECTRIX_LAP:.3f} m, end {lap[-1]['x']:.6f} {lap[-1]['y']:.6f}")
    print(f"measuring line {line_length(lap, MEASURING_LINE):.4f} m (polyline)")
    for name, ruling in (("sprinters", SPRINTERS_LINE), ("stayers", STAYERS_LINE), ("top", TRACK_WIDTH)):
        print(f"{name} {line_length(lap, ruling):.3f} m")
    xs = [surface_point(p, TRACK_WIDTH) for p in lap]
    print("outer extent x", max(p[0] for p in xs), "y", max(p[1] for p in xs), "top z", max(p[2] for p in xs))
    print("directrix extent x", max(p["x"] for p in lap), "y", max(p["y"] for p in lap))
