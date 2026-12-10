#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Summarise a vcap timing run (exploration).

    python -X utf8 explore/venue/tools/timing.py DIR [--pairs a:b,b:c] [--metric render|wall]

Reads DIR/<exe>-r<k>/result.json (one per binary and round). Each bench
window gives a median frame time per run: render (the View3D's
renderStats.frameTime) and wall (the wall-clock frame delta).

Prints markdown: per tier and position, each binary's mean over the rounds
with its range; then, for each pair a:b, the cost of b over a as the mean
of the per-round differences (b in round k minus a in round k) with their
range, per bench and per tier. In a balanced run (vcap.py --balanced: A B C,
C B A, ...) with an even number of rounds, a steady drift of the machine
cancels in that mean.

--rounds 2-5 keeps only those rounds (drop rounds in pairs, an even one and
the odd one after it, to keep the balance). Windows that look disturbed (a
frame over 100 ms excluded by the bench, a 95th percentile more than
max(6 ms, 20 %) above the median, or another rowplay window open during the
run, which vcap.py records) are listed first, whatever the metric.
"""

import argparse
import json
from pathlib import Path
import statistics

TIERS = {"t0": "Low", "t1": "Medium", "t2": "High", "t3": "Ultra"}


def load(root, keep=None):
    runs = {}  # label -> exe -> {round: bench}
    for d in sorted(Path(root).iterdir()):
        result = d / "result.json"
        if not result.is_file():
            continue
        exe, _, k = d.name.rpartition("-r")
        if keep is not None and int(k) not in keep:
            continue
        res = json.loads(result.read_text(encoding="utf-8"))
        for label, bench in res["bench"].items():
            # vcap.py records other rowplay windows seen during the run.
            bench = dict(bench, overlap=res.get("overlap", []))
            runs.setdefault(label, {}).setdefault(exe, {})[int(k)] = bench
    return runs


def disturbed(bench):
    median, p95 = bench["render_median"], bench["render_p95"]
    return (bench.get("excluded", 0) > 0 or p95 > median + max(6.0, 0.2 * median)
            or bool(bench.get("overlap")))


def order(labels):
    return sorted(labels, key=lambda l: (l.split("-")[0], l.split("-", 1)[1]))


def main():
    p = argparse.ArgumentParser()
    p.add_argument("root")
    p.add_argument("--pairs", default="")
    p.add_argument("--metric", choices=("render", "wall"), default="render")
    p.add_argument("--rounds", default="", help="first-last round to keep, e.g. 2-5")
    args = p.parse_args()
    key = f"{args.metric}_median"
    keep = None
    if args.rounds:
        first, _, last = args.rounds.partition("-")
        keep = set(range(int(first), int(last or first) + 1))
    runs = load(args.root, keep)
    flagged = [(label, exe, k, b) for label, per in runs.items() for exe, rounds in per.items()
               for k, b in sorted(rounds.items()) if disturbed(b)]
    rounds_seen = sorted({k for per in runs.values() for r in per.values() for k in r})
    print(f"Rounds: {', '.join(str(k) for k in rounds_seen)}.\n")
    if flagged:
        print("Disturbed windows (excluded frames, p95 far above the median, or another rowplay "
              "window open during the run):\n")
        for label, exe, k, b in sorted(flagged, key=lambda f: (f[2], f[1], f[0])):
            other = f", overlapped by {', '.join(b['overlap'])}" if b.get("overlap") else ""
            print(f"- round {k}, {exe}, {label}: median {b['render_median']:.2f}, p95 {b['render_p95']:.2f}, "
                  f"excluded {b.get('excluded', 0)}{other}")
        print()
    exes = []
    for per in runs.values():
        for e in per:
            if e not in exes:
                exes.append(e)
    print(f"Metric: {args.metric} median, ms; mean over rounds (min–max).\n")
    print("| Tier | Position | " + " | ".join(exes) + " |")
    print("| --- | --- | " + " | ".join("---:" for _ in exes) + " |")
    for label in order(runs):
        tier, position = label.split("-", 1)
        cells = []
        for e in exes:
            values = [b[key] for b in runs[label].get(e, {}).values()]
            cells.append(f"{statistics.mean(values):.2f} ({min(values):.2f}–{max(values):.2f})" if values else "–")
        print(f"| {TIERS.get(tier, tier)} | {position} | " + " | ".join(cells) + " |")
    pairs = [tuple(x.split(":")) for x in args.pairs.split(",") if x]
    if not pairs:
        return
    print("\nCost of b over a: mean of the per-round differences (min–max), ms.\n")
    print("| Tier | Position | " + " | ".join(f"{a} → {b}" for a, b in pairs) + " |")
    print("| --- | --- | " + " | ".join("---:" for _ in pairs) + " |")
    per_tier = {}
    for label in order(runs):
        tier, position = label.split("-", 1)
        cells = []
        for a, b in pairs:
            ra, rb = runs[label].get(a, {}), runs[label].get(b, {})
            ks = sorted(set(ra) & set(rb))
            diffs = [rb[k][key] - ra[k][key] for k in ks]
            if not diffs:
                cells.append("–")
                continue
            per_tier.setdefault((tier, a, b), []).extend(diffs)
            cells.append(f"{statistics.mean(diffs):+.2f} ({min(diffs):+.2f}–{max(diffs):+.2f})")
        print(f"| {TIERS.get(tier, tier)} | {position} | " + " | ".join(cells) + " |")
    print("\n| Tier | " + " | ".join(f"{a} → {b}" for a, b in pairs) + " |")
    print("| --- | " + " | ".join("---:" for _ in pairs) + " |")
    for tier in TIERS:
        cells = []
        for a, b in pairs:
            diffs = per_tier.get((tier, a, b))
            cells.append(f"{statistics.mean(diffs):+.2f}" if diffs else "–")
        print(f"| {TIERS[tier]} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
