#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Runs main.qml with Qt 6.12's qml tool (a separate install; the repository
stays on Qt 6.11.2) in every mode, interleaved, and reports the GPU frame
time from QSG_RENDER_TIMING + QSG_RHI_PROFILE ("last retrieved GPU frame
time") between 2 s and 11.5 s of each run. Holds while any rowplay-app runs
and marks a run that overlapped one as contended.

    python3 explore/surroundings/tools/skymaterial_test/run.py [--rounds 2]
"""

import argparse
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import threading
import time

HERE = Path(__file__).resolve().parent
EXPLORE = HERE.parents[1]
QML = Path.home() / "Qt/6.12.0/macos/bin/qml"
MODES = ["cube", "screen", "cubebox", "cubeanim", "screenanim"]
STAMP = re.compile(r"^\[\s*([\d.]+)\]")
GPU = re.compile(r"last retrieved GPU frame time was ([\d.]+) ms")


def busy():
    return subprocess.run(["pgrep", "-x", "rowplay-app"], capture_output=True).returncode == 0


def run(mode, faces, probe, shot):
    while busy():
        time.sleep(2)
    env = dict(os.environ, QT_QPA_PLATFORM="cocoa", QSG_RHI_BACKEND="metal",
               QSG_RENDER_TIMING="1", QSG_RHI_PROFILE="1",
               QT_MESSAGE_PATTERN="[%{time process}] %{message}")
    contended = threading.Event()
    done = threading.Event()

    def watch():
        while not done.is_set():
            if busy():
                contended.set()
            time.sleep(0.25)

    watcher = threading.Thread(target=watch, daemon=True)
    watcher.start()
    proc = subprocess.run([str(QML), str(HERE / "main.qml"), "--", mode, faces, probe, str(shot)],
                          env=env, capture_output=True, text=True, timeout=90)
    done.set()
    gpu = []
    for line in (proc.stdout + proc.stderr).splitlines():
        m, g = STAMP.match(line), GPU.search(line)
        if m and g and 2.0 <= float(m.group(1)) <= 11.5:
            gpu.append(float(g.group(1)))
    errors = [l for l in (proc.stdout + proc.stderr).splitlines()
              if "error" in l.lower() or "warning" in l.lower()]
    q = statistics.quantiles(gpu, n=20) if len(gpu) >= 20 else [float("nan")] * 19
    return {"mode": mode, "exit": proc.returncode, "contended": contended.is_set(),
            "frames": len(gpu), "gpu_median": round(statistics.median(gpu), 3) if gpu else None,
            "gpu_p95": round(q[18], 3), "shot": shot.exists(), "errors": errors[:8]}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--scheme", default="overcast")
    parser.add_argument("--output", type=Path, default=EXPLORE / "build/skymaterial")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    sky = EXPLORE / "build/sky" / args.scheme
    faces = f"file://{sky}/{args.scheme}_%p.png"
    probe = f"file://{sky}/{args.scheme}.ktx"
    results = []
    for r in range(args.rounds):
        for mode in MODES:
            res = run(mode, faces, probe, args.output / f"{mode}.png")
            res["round"] = r
            results.append(res)
            print(json.dumps(res), flush=True)
    (args.output / "results.json").write_text(json.dumps(results, indent=1))
    for mode in MODES:
        rows = [x for x in results if x["mode"] == mode and x["gpu_median"] and not x["contended"]]
        meds = [x["gpu_median"] for x in rows]
        print(f"{mode:11s} runs {len(rows)} gpu median {statistics.median(meds) if meds else float('nan'):.3f} ms"
              f"  (per run {meds})")


if __name__ == "__main__":
    main()
