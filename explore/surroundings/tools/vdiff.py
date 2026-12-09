#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Pixel statistics of exploration variants against a base capture.

For each variant capture x-<pos>-t<tier>-<variant>.png next to its base
(x-<pos>-t<tier>-base.png): share of pixels changed by more than 8 levels,
mean absolute difference per band (top, middle, bottom third of the frame),
and luminance spread of the top 12 % (sky structure) and of the band 30-45 %
(the horizon: far bank against sky). Prints JSON lines.

    /usr/bin/python3 explore/surroundings/tools/vdiff.py explore/surroundings/captures/e1-light
"""

import json
from pathlib import Path
import re
import sys

import numpy as np
from PIL import Image


def load(path):
    a = np.asarray(Image.open(path).convert("RGB"), dtype=np.float32)
    return a


def lum(a):
    return a[..., 0] * 0.2126 + a[..., 1] * 0.7152 + a[..., 2] * 0.0722


def stats(a):
    h = a.shape[0]
    y = lum(a)
    return {"sky_mean": round(float(y[: int(h * 0.12)].mean()), 1),
            "sky_std": round(float(y[: int(h * 0.12)].std()), 2),
            "horizon_std": round(float(y[int(h * 0.30): int(h * 0.45)].std()), 2),
            "frame_mean": round(float(y.mean()), 1)}


def main():
    root = Path(sys.argv[1])
    pat = re.compile(r"x-(?P<pos>[a-z0-9]+)-t(?P<tier>\d)-(?P<var>[a-z0-9-]+)\.png$")
    for path in sorted(root.glob("x-*-t*-*.png")):
        m = pat.search(path.name)
        if not m or m["var"] == "base":
            continue
        base = root / f"x-{m['pos']}-t{m['tier']}-base.png"
        if not base.exists():
            continue
        a, b = load(base), load(path)
        d = np.abs(a - b).max(axis=-1)
        h = d.shape[0]
        bands = [d[: h // 3], d[h // 3: 2 * h // 3], d[2 * h // 3:]]
        print(json.dumps({"pos": m["pos"], "tier": int(m["tier"]), "variant": m["var"],
                          "changed_pct": round(float((d > 8).mean() * 100), 2),
                          "mad_bands": [round(float(x.mean()), 2) for x in bands],
                          "base": stats(a), "variant_stats": stats(b)}))


if __name__ == "__main__":
    main()
