#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Exploration capture harness for the rowing surroundings (not a gate).

Instruments Main.qml and ReplayScene.qml in memory, applies optional
experiment patches (explore/surroundings/patches/*.py), rebuilds the app,
runs the captures gate profile with a driver at step 66 and restores every
touched file in `finally`. It never edits committed assets.

The driver:
  * sizes the window so the View3D is 960x540 points (1920x1080 device
    pixels on this 2x display);
  * maps lap metres to seek fractions by scanning the workout (seek is
    synchronous, so the frame's course position can be read back at once);
  * grabs the View3D alone (no HUD) at each lap position and tier;
  * plays timed windows for GPU frame times (Metal timestamps, read from
    QSG_RENDER_TIMING's "last retrieved GPU frame time" lines).

    source .envrc
    python3 explore/surroundings/tools/xcap.py --output explore/surroundings/captures/base-light \\
        --scheme light --tiers 1,3 --timing-tiers 0,1,2,3
"""

import argparse
import importlib.util
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import threading
import sys
import time

ROOT = Path(__file__).resolve().parents[3]
PATCHES = ROOT / "explore/surroundings/patches"
MAIN = "qml/RowPlay/Main.qml"
SCENE = "qml/RowPlay/Replay/ReplayScene.qml"

# Eight points round the 1000 m loop (second lap, away from the start), plus
# the approved moment of the earlier audits (986.06 m on the first lap).
LAP_METRES = [1000 + 125 * i for i in range(8)]
APPROVED_METRES = 986.06103515625


def sub(texts, path, old, new, count=1):
    """Replace `old` exactly `count` times in texts[path] (refuse drift)."""
    text = texts[path]
    if text.count(old) != count:
        raise ValueError(f"{path}: hook moved ({text.count(old)} matches): {old[:90]!r}")
    texts[path] = text.replace(old, new)


def driver_js(jobs):
    return r'''
            case 66: {
                if (root.xJobs === null) {
                    root.xJobs = ''' + json.dumps(jobs) + r'''
                    root.xCursor = 0
                }
                if (root.xHoldUntil > 0) {
                    if (Date.now() < root.xHoldUntil) { root.gateStep = 65; break }
                    root.xHoldUntil = 0
                    Replay.pause()
                    console.log("XTIMING_END " + root.xHoldLabel)
                }
                if (root.xCursor >= root.xJobs.length) {
                    console.log("XDONE")
                    Qt.quit()
                    break
                }
                var peek = root.xJobs[root.xCursor]
                if (peek.kind === "play" || peek.kind === "grab") {
                    // Another session's rowplay-app shares the GPU and can
                    // cover this window (a covered window renders no frames):
                    // xcap.py's monitor writes the busy file; hold until it clears.
                    root.xPollBusy()
                    if (root.xBusy && (root.xBusySince === 0 || Date.now() - root.xBusySince < 1800000)) {
                        if (root.xBusySince === 0) {
                            root.xBusySince = Date.now()
                            console.log("XBUSY_BEGIN " + (peek.label || peek.name))
                        }
                        root.gateStep = 65
                        break
                    }
                    if (root.xBusySince > 0) {
                        console.log("XBUSY_END " + (Date.now() - root.xBusySince) + " ms" + (root.xBusy ? " (timeout)" : ""))
                        root.xBusySince = 0
                    }
                    if (peek.kind === "play" && !root.active) { root.raise(); root.requestActivate() }
                }
                var job = root.xJobs[root.xCursor]
                root.xCursor += 1
                var view = replayScene.exploreView
                var fl = Replay.frameLayout
                if (job.kind === "size") {
                    var dpr = Screen.devicePixelRatio
                    var wantW = job.w / dpr, wantH = job.h / dpr
                    root.width = Math.round(root.width + wantW - view.width)
                    root.height = Math.round(root.height + wantH - view.height)
                    console.log("XSIZE window", root.width, root.height, "view", view.width, view.height, "dpr", dpr)
                } else if (job.kind === "checksize") {
                    console.log("XSIZE check view", view.width * Screen.devicePixelRatio,
                                view.height * Screen.devicePixelRatio)
                } else if (job.kind === "scan") {
                    // Unwrapped loop angle against the seek fraction.
                    var table = [], prev = null, turns = 0
                    for (var i = 0; i <= job.steps; ++i) {
                        var f = i / job.steps
                        Replay.seek(f)
                        var fr = Replay.poseFrame
                        var a = Math.atan2(fr[fl.courseX], fr[fl.courseZ])
                        if (a < 0) a += 2 * Math.PI
                        if (prev !== null && a < prev - Math.PI) turns += 1
                        prev = a
                        table.push([f, (turns + a / (2 * Math.PI)) * 1000])
                    }
                    var fractions = {}
                    for (var t = 0; t < job.targets.length; ++t) {
                        var m = job.targets[t], found = -1
                        for (var k = 1; k < table.length; ++k) {
                            if (table[k - 1][1] <= m && table[k][1] >= m) {
                                var span = table[k][1] - table[k - 1][1]
                                found = table[k - 1][0] + (span > 0 ? (m - table[k - 1][1]) / span : 0) * (table[k][0] - table[k - 1][0])
                                break
                            }
                        }
                        fractions[m] = found
                    }
                    root.xFractions = fractions
                    console.log("XSCAN " + JSON.stringify({total: table[table.length - 1][1], fractions: fractions}))
                } else if (job.kind === "grab") {
                    if (job.tier !== undefined) Replay.setQualityIndex(job.tier)
                    var fs = job.f !== undefined ? job.f : root.xFractions[job.metres]
                    Replay.seek(fs)
                    var fr2 = Replay.poseFrame
                    var c = fl.cameraPosition, ai = fl.cameraAim
                    console.log("XFRAME " + JSON.stringify({name: job.name, fraction: fs, metres: job.metres,
                        tier: Replay.effectiveQuality, camera: [fr2[c], fr2[c + 1], fr2[c + 2]],
                        aim: [fr2[ai], fr2[ai + 1], fr2[ai + 2]], fov: fr2[fl.cameraFov],
                        course: [fr2[fl.courseX], fr2[fl.courseZ]], distance: replayScene.distanceText}))
                    root.grabSettledScene("x-" + job.name)
                } else if (job.kind === "play") {
                    Replay.setQualityIndex(job.tier)
                    Replay.seek(job.f !== undefined ? job.f : root.xFractions[job.metres])
                    Replay.setSpeedIndex(job.speed !== undefined ? job.speed : 1)
                    Replay.play()
                    root.xHoldLabel = job.label
                    root.xHoldUntil = Date.now() + job.ms
                    console.log("XTIMING_BEGIN " + job.label)
                } else if (job.kind === "set") {
                    // Experiment toggles live on the RowingStyle singleton
                    // (patches add writable x* properties there).
                    for (var key in job.values) RowingStyle[key] = job.values[key]
                    console.log("XSET " + JSON.stringify(job.values))
                    root.gateSceneFresh = true
                } else if (job.kind === "wait") {
                    root.xHoldLabel = "wait"
                    root.xHoldUntil = Date.now() + job.ms
                }
                root.gateStep = 65
                break
            }'''


def instrument(texts, jobs, busy_url):
    # Driver state on the window.
    sub(texts, MAIN, "    property int step529Cursor: 520",
        "    property int step529Cursor: 520\n"
        "    property var xJobs: null\n    property int xCursor: 0\n"
        "    property var xFractions: ({})\n    property real xHoldUntil: 0\n"
        "    property string xHoldLabel: \"\"\n"
        "    property bool xBusy: false\n    property real xBusySince: 0\n"
        "    property string xBusyUrl: \"" + busy_url + "\"\n"
        "    function xPollBusy() {\n"
        "        var r = new XMLHttpRequest()\n"
        "        r.onreadystatechange = function() {\n"
        "            if (r.readyState === XMLHttpRequest.DONE) root.xBusy = r.responseText.indexOf(\"1\") === 0\n"
        "        }\n"
        "        r.open(\"GET\", root.xBusyUrl)\n"
        "        r.send()\n"
        "    }")
    sub(texts, MAIN, "            case 66:\n                break\n", driver_js(jobs) + "\n")
    # x- grabs take the View3D alone (no HUD, no toolbar).
    sub(texts, MAIN, "        var target = item ? item : shellRoot",
        "        var target = item ? item : (name.indexOf(\"x-\") === 0 ? replayScene.exploreView : shellRoot)")
    sub(texts, SCENE, "    readonly property alias verdictLine: verdictLabel.text",
        "    readonly property alias verdictLine: verdictLabel.text\n"
        "    readonly property alias exploreView: scene")


def load_patch(name):
    path = PATCHES / f"{name}.py"
    spec = importlib.util.spec_from_file_location(f"xpatch_{name}", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def jobs_for(args, variants):
    """Grabs per variant, then interleaved timing windows (A, B, A, B ...)
    at each position so clock drift lands on every variant alike."""
    jobs = [{"kind": "size", "w": 1920, "h": 1080}, {"kind": "wait", "ms": 600},
            {"kind": "checksize"},
            {"kind": "scan", "steps": 2000, "targets": LAP_METRES + [APPROVED_METRES]}]
    positions = [("approved", APPROVED_METRES)] + [
        (f"lap{int(m) - 1000:03d}", m) for m in LAP_METRES]
    if args.positions:
        keep = set(args.positions.split(","))
        positions = [p for p in positions if p[0] in keep]
    names = list(variants) if variants else [""]
    if args.variants:
        # Run in the order given: a variant's look can depend on what the one
        # before it loaded (fault 4 in REPORT.md 4.5). Before e13c the order
        # was the patches' VARIANTS order; result.json's frames record it.
        wanted = args.variants.split(",")
        unknown = [n for n in wanted if n not in names]
        if unknown:
            raise SystemExit(f"unknown variants: {unknown}")
        names = wanted
    for variant in names:
        if variants:
            jobs.append({"kind": "set", "values": variants[variant]})
            jobs.append({"kind": "wait", "ms": args.settle_ms})
        suffix = f"-{variant}" if variant else ""
        for tier in [int(t) for t in args.tiers.split(",") if t != ""]:
            for name, metres in positions:
                jobs.append({"kind": "grab", "tier": tier, "metres": metres,
                             "name": f"{name}-t{tier}{suffix}"})
    for tier in [int(t) for t in args.timing_tiers.split(",") if t != ""]:
        # Settle the tier first so its upload is not timed.
        jobs.append({"kind": "grab", "tier": tier, "metres": LAP_METRES[0], "name": f"timing-warm-t{tier}"})
        for name, metres in positions:
            if name == "approved":
                continue
            for variant in names:
                if variants:
                    jobs.append({"kind": "set", "values": variants[variant]})
                suffix = f"-{variant}" if variant else ""
                jobs.append({"kind": "play", "tier": tier, "metres": metres, "ms": args.timing_ms,
                             "label": f"t{tier}-{name}{suffix}"})
    return jobs


def timing_by_variant(timing, variants):
    """Median of the per-window GPU medians, per tier and variant."""
    out = {}
    for label, value in timing.items():
        if value.get("frames", 0) < 100 or value.get("contended"):
            continue  # starved (covered window) or sharing the GPU with another app
        parts = label.split("-")
        tier = parts[0]
        variant = "-".join(parts[2:]) if len(parts) > 2 else ""
        out.setdefault(f"{tier}/{variant}", []).append(value["gpu_median"])
    return {k: {"windows": len(v), "gpu_median_of_medians": round(statistics.median(v), 3),
                "gpu_max_window": round(max(v), 3)} for k, v in sorted(out.items())}


def foreign_pids(own):
    out = subprocess.run(["pgrep", "-x", "rowplay-app"], capture_output=True, text=True).stdout.split()
    return sorted(int(p) for p in out if int(p) != own)


def watch_foreign(proc, busy_file, contention, t_start):
    """Every 250 ms: is another rowplay-app (another worktree's session) running?
    Writes busy.txt for the driver and records each busy sample's time
    (seconds since launch, the log's %{time process} clock)."""
    last = None
    while proc.poll() is None:
        pids = foreign_pids(proc.pid)
        busy = bool(pids)
        if busy != last:
            tmp = busy_file.with_suffix(".tmp")
            tmp.write_text("1\n" if busy else "0\n")
            tmp.replace(busy_file)
            last = busy
        if busy:
            contention.append([round(time.monotonic() - t_start, 2), pids])
        time.sleep(0.25)


def parse_timing(log_text, contention=()):
    """GPU and render-thread times per XTIMING window (ms)."""
    stamp = re.compile(r"^\[\s*([\d.]+)\]")
    windows, current = {}, None
    for line in log_text.splitlines():
        m = stamp.match(line)
        if "XTIMING_BEGIN " in line:
            current = line.split("XTIMING_BEGIN ", 1)[1].strip()
            windows[current] = {"gpu": [], "render": [], "frame": [], "t0": float(m.group(1)) if m else None}
            continue
        if "XTIMING_END " in line:
            if current and m:
                windows[current]["t1"] = float(m.group(1))
            current = None
            continue
        if current is None:
            continue
        g = re.search(r"last retrieved GPU frame time was ([\d.]+) ms", line)
        if g:
            windows[current]["gpu"].append(float(g.group(1)))
        r = re.search(r"frame rendered in (\d+)ms, sync=(\d+), render=(\d+), swap=(\d+)", line)
        if r:
            windows[current]["render"].append(int(r.group(3)))
            windows[current]["frame"].append(int(r.group(1)))
    summary = {}
    for label, w in windows.items():
        gpu = w["gpu"][10:]  # drop the first frames after the seek/play
        if not gpu:
            summary[label] = {"frames": 0}
            continue
        q = statistics.quantiles(gpu, n=20) if len(gpu) >= 20 else [max(gpu)] * 19
        duration = (w.get("t1", 0) - w["t0"]) if w.get("t0") is not None and w.get("t1") else None
        t0, t1 = w.get("t0"), w.get("t1")
        contended = bool(t0 is not None and t1 is not None and
                         any(t0 - 0.5 <= t <= t1 + 0.5 for t, _ in contention))
        summary[label] = {"frames": len(gpu), "contended": contended,
                          "gpu_median": round(statistics.median(gpu), 3),
                          "gpu_p95": round(q[18], 3), "gpu_max": round(max(gpu), 3),
                          "render_median": statistics.median(w["render"]) if w["render"] else None,
                          "seconds": round(duration, 2) if duration else None}
    return summary


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--scheme", choices=("light", "dark"), default="light")
    parser.add_argument("--patch", action="append", default=[], help="patch name under patches/")
    parser.add_argument("--tiers", default="1,3", help="capture tiers (0 Low .. 3 Ultra)")
    parser.add_argument("--timing-tiers", default="", help="tiers to time during playback")
    parser.add_argument("--timing-ms", type=int, default=5000)
    parser.add_argument("--positions", default="", help="comma list, e.g. approved,lap000")
    parser.add_argument("--variants", default="", help="comma list of a patch's VARIANTS to run")
    parser.add_argument("--settle-ms", type=int, default=800)
    parser.add_argument("--no-build", action="store_true")
    parser.add_argument("--keep", action="store_true", help="leave the instrumented QML in place")
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    patches = [load_patch(name) for name in args.patch]
    variants = {}
    for patch in patches:
        for vname, values in getattr(patch, "VARIANTS", {}).items():
            variants[vname] = dict(variants.get(vname, {}), **values)
    if variants:
        # Every variant names every key, so one never inherits another's.
        keys = {k for values in variants.values() for k in values}
        defaults = {}
        for patch in patches:
            defaults.update(getattr(patch, "DEFAULTS", {}))
        variants = {n: {k: v.get(k, defaults[k]) for k in sorted(keys)} for n, v in variants.items()}
    jobs = jobs_for(args, variants)
    touched = {MAIN, SCENE}
    for patch in patches:
        touched |= set(getattr(patch, "FILES", []))
    originals = {path: (ROOT / path).read_text() for path in touched}
    texts = dict(originals)
    instrument(texts, jobs, (output / "busy.txt").as_uri())
    for patch in patches:
        patch.apply(texts, sub, ROOT)
    (output / "run.json").write_text(json.dumps({
        "scheme": args.scheme, "patches": args.patch, "tiers": args.tiers,
        "timing_tiers": args.timing_tiers, "timing_ms": args.timing_ms, "jobs": jobs,
        "head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
    }, indent=1))
    try:
        for path, text in texts.items():
            (ROOT / path).write_text(text)
        if not args.no_build:
            subprocess.run(["cargo", "build", "-p", "rowplay-app"], cwd=ROOT, check=True)
        env = dict(os.environ, ROWPLAY_SMOKE_GATE="1", ROWPLAY_SYNC_MOCK="1",
                   ROWPLAY_GATE_PROFILE="captures", ROWPLAY_PHASE_SHOTS="1",
                   ROWPLAY_FORCE_COLOR_SCHEME=args.scheme,
                   ROWPLAY_SMOKE_SCREENSHOT_DIR=str(output), ROWPLAY_DATA_DIR=str(output / "data"),
                   QT_QPA_PLATFORM="cocoa", QSG_RHI_BACKEND="metal",
                   QSG_RHI_PROFILE="1", QSG_RENDER_TIMING="1",
                   QT_MESSAGE_PATTERN="[%{time process}] %{message}")
        env["QML_XHR_ALLOW_FILE_READ"] = "1"
        busy_file = output / "busy.txt"
        busy_file.write_text("0\n")
        contention = []
        started = time.time()
        with (output / "gate.log").open("w") as log:
            proc = subprocess.Popen([str(ROOT / "target/debug/rowplay-app")], cwd=ROOT, env=env,
                                    stdout=log, stderr=subprocess.STDOUT)
            t_start = time.monotonic()
            monitor = threading.Thread(target=watch_foreign, daemon=True,
                                       args=(proc, busy_file, contention, t_start))
            monitor.start()
            try:
                code = proc.wait(timeout=4 * 3600)
            finally:
                if proc.poll() is None:
                    proc.kill()
            monitor.join(timeout=2)
            if code != 0:
                raise RuntimeError(f"rowplay-app exited with {code}; inspect gate.log")
        (output / "contention.json").write_text(json.dumps(contention))
        log_text = (output / "gate.log").read_text()
        frames = [json.loads(l.split("XFRAME ", 1)[1]) for l in log_text.splitlines() if "XFRAME " in l]
        scan = [json.loads(l.split("XSCAN ", 1)[1]) for l in log_text.splitlines() if "XSCAN " in l]
        timing = parse_timing(log_text, contention)
        result = {"seconds": round(time.time() - started, 1), "frames": frames, "scan": scan,
                  "timing": timing, "never_settled": log_text.count("never settled"),
                  "done": "XDONE" in log_text,
                  "sizes": [l.split("XSIZE ", 1)[1] for l in log_text.splitlines() if "XSIZE " in l]}
        result["timing_by_variant"] = timing_by_variant(timing, variants)
        (output / "result.json").write_text(json.dumps(result, indent=1))
        print(json.dumps({k: result[k] for k in ("seconds", "never_settled", "done", "sizes")}, indent=1))
        for label, value in timing.items():
            print(label, value)
        for label, value in result["timing_by_variant"].items():
            print("VARIANT", label, value)
        if not result["done"]:
            raise RuntimeError("driver did not finish; inspect gate.log")
    finally:
        if not args.keep:
            for path, text in originals.items():
                (ROOT / path).write_text(text)


if __name__ == "__main__":
    sys.exit(main())
