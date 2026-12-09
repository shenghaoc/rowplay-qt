#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Paired GPU timing from an xcap.py log: keeps only windows that rendered
continuously (>= --min-frames; a hidden or occluded window renders a handful
of frames and its median means nothing), then reports per variant the median
GPU time and the median difference against base at the same tier and position."""

import argparse
import ast
import json
import re
import statistics as st
from collections import defaultdict
from pathlib import Path

LINE = re.compile(r"^t(\d+)-(\w+?)-([\w-]+) (\{.*\})$")


def read_windows(source):
    """Timing windows from a capture directory or its result.json (the
    "timing" map, keyed "t<tier>-<point>-<variant>"), or from an xcap.py
    stdout log ("t<tier>-<point>-<variant> {...}" lines)."""
    path = Path(source)
    if path.is_dir():
        path = path / "result.json"
    if path.suffix == ".json":
        for name, data in json.loads(path.read_text())["timing"].items():
            tier, rest = name[1:].split("-", 1)
            pos, variant = rest.split("-", 1)
            yield tier, pos, variant, data
        return
    for raw in open(path, encoding="utf-8", errors="replace"):
        m = LINE.match(raw.strip())
        if m:
            tier, pos, variant, body = m.groups()
            yield tier, pos, variant, ast.literal_eval(body)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("log", help="capture directory, its result.json, or an xcap.py log")
    parser.add_argument("--min-frames", type=int, default=100)
    parser.add_argument("--base", default="base")
    args = parser.parse_args()
    windows = defaultdict(list)  # (tier, variant) -> [(pos, gpu)]
    dropped = 0
    for tier, pos, variant, data in read_windows(args.log):
        if data["frames"] < args.min_frames or data.get("contended"):
            dropped += 1
            continue
        windows[(tier, variant)].append((pos, data["gpu_median"]))
    print(f"dropped {dropped} windows under {args.min_frames} frames")
    for (tier, variant), rows in sorted(windows.items()):
        base = dict(windows.get((tier, args.base), []))
        deltas = [gpu - base[pos] for pos, gpu in rows if pos in base]
        med = st.median(g for _, g in rows)
        d = f"{st.median(deltas):+.2f} ms over {len(deltas)} pairs" if deltas and variant != args.base else ""
        print(f"t{tier} {variant:16s} n={len(rows)} median {med:.2f} ms  {d}")


if __name__ == "__main__":
    main()
