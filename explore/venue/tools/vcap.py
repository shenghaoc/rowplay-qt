#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Exploration capture and timing harness for the rowing venue (not a gate).

Windows (Direct3D 11) port of explore/surroundings/tools/xcap.py.

Two subcommands:

  build  Instruments Main.qml and ReplayScene.qml in memory, applies the
         named variant patches (QML substitutions and asset swaps, from
         explore/venue/patches/<name>.py), builds rowplay-app in release with
         debug assertions (the gate's hooks stay), copies the binary to
         explore/venue/build/bin/<name>.exe and restores every touched file
         in `finally`. The tree must be clean before and is checked after.

  run    Writes the job list to explore/venue/build/jobs.json and runs one
         or more built binaries in turn (A, B, A, B ... with --rounds; A, B,
         B, A ... with --balanced; --start-round N numbers the rounds from N,
         to append rounds to an earlier run's directory), in a
         native window: the captures gate profile with a driver at step 66
         that reads the jobs file, sizes the window so the View3D has the
         requested pixel size, maps lap metres to seek fractions, grabs the
         View3D alone (no HUD) at each lap position and tier, and times
         playback windows with the replay bench's own instrument
         (renderStats.frameTime and the wall-clock frame delta, 120 warm-up
         frames, then N frames).

    source explore/venue/env.sh
    python -X utf8 explore/venue/tools/vcap.py build --name base
    python -X utf8 explore/venue/tools/vcap.py run --exe base --output \
        explore/venue/captures/base-light --tiers 0,1,3
"""

import argparse
import ctypes
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys
import threading
import time

ROOT = Path(__file__).resolve().parents[3]
VENUE = ROOT / "explore/venue"
PATCHES = VENUE / "patches"
BIN = VENUE / "build/bin"
JOBS = VENUE / "build/jobs.json"
MAIN = "qml/RowPlay/Main.qml"
SCENE = "qml/RowPlay/Replay/ReplayScene.qml"
EXE = ROOT / "target/release/rowplay-app.exe"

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


DRIVER = r'''
            case 66: {
                if (root.xJobs === null) {
                    if (!root.xRequested) {
                        root.xRequested = true
                        var req = new XMLHttpRequest()
                        req.onreadystatechange = function() {
                            if (req.readyState === XMLHttpRequest.DONE) {
                                root.xJobs = JSON.parse(req.responseText)
                                root.xCursor = 0
                                console.log("XJOBS " + root.xJobs.length)
                            }
                        }
                        req.open("GET", "JOBS_URL")
                        req.send()
                    }
                    root.gateStep = 65
                    break
                }
                var rsx = replayScene
                if (root.xBenching) {
                    if (rsx.benchCollecting) { root.gateStep = 65; break }
                    root.xBenching = false
                    Replay.pause()
                }
                if (root.xHoldUntil > 0) {
                    if (Date.now() < root.xHoldUntil) { root.gateStep = 65; break }
                    root.xHoldUntil = 0
                }
                if (root.xCursor >= root.xJobs.length) {
                    console.log("XDONE")
                    Qt.quit()
                    break
                }
                var job = root.xJobs[root.xCursor]
                root.xCursor += 1
                var view = rsx.exploreView
                var fl = Replay.frameLayout
                if (job.kind === "size") {
                    var dpr = Screen.devicePixelRatio
                    var wantW = job.w / dpr, wantH = job.h / dpr
                    root.x = 0
                    root.y = 0
                    root.width = Math.round(root.width + wantW - view.width)
                    root.height = Math.round(root.height + wantH - view.height)
                    console.log("XSIZE window", root.width, root.height, "view", view.width, view.height, "dpr", dpr)
                } else if (job.kind === "checksize") {
                    console.log("XSIZE check view", view.width * Screen.devicePixelRatio,
                                view.height * Screen.devicePixelRatio, "window", root.width, root.height)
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
                        course: [fr2[fl.courseX], fr2[fl.courseZ]],
                        sun: [Replay.sunOffset[0], Replay.sunOffset[1], Replay.sunOffset[2]],
                        sunTarget: Replay.shadowTargetHeight}))
                    root.grabSettledScene("x-" + job.name)
                } else if (job.kind === "bench") {
                    Replay.setQualityIndex(job.tier)
                    Replay.seek(job.f !== undefined ? job.f : root.xFractions[job.metres])
                    Replay.play()
                    rsx.benchTarget = job.frames
                    rsx.benchStart(job.label)
                    root.xBenching = true
                } else if (job.kind === "set") {
                    for (var key in job.values) RowingStyle[key] = job.values[key]
                    console.log("XSET " + JSON.stringify(job.values))
                    root.gateSceneFresh = true
                } else if (job.kind === "wait") {
                    root.xHoldUntil = Date.now() + job.ms
                }
                root.gateStep = 65
                break
            }
'''


def instrument(texts):
    jobs_url = JOBS.resolve().as_uri()
    sub(texts, MAIN, "    property int step529Cursor: 520",
        "    property int step529Cursor: 520\n"
        "    property var xJobs: null\n    property bool xRequested: false\n"
        "    property int xCursor: 0\n    property bool xBenching: false\n"
        "    property var xFractions: ({})\n    property real xHoldUntil: 0")
    sub(texts, MAIN, "            case 66:\n                break\n",
        DRIVER.replace("JOBS_URL", jobs_url) + "\n")
    # x- grabs take the View3D alone (no HUD, no toolbar) and skip the
    # gate's capture check, which reads the shell's layout.
    sub(texts, MAIN, "        var target = item ? item : shellRoot",
        "        var target = item ? item : (name.indexOf(\"x-\") === 0 ? replayScene.exploreView : shellRoot)")
    sub(texts, MAIN, "    function gateCheckCapture(name, item) {\n",
        "    function gateCheckCapture(name, item) {\n        if (name.indexOf(\"x-\") === 0) return\n")
    sub(texts, SCENE, "    readonly property alias verdictLine: verdictLabel.text",
        "    readonly property alias verdictLine: verdictLabel.text\n"
        "    readonly property alias exploreView: scene")


def load_patch(name):
    path = PATCHES / f"{name}.py"
    spec = importlib.util.spec_from_file_location(f"vpatch_{name}", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True)


def build(args):
    if git("status", "--porcelain", "--", "qml", "assets", "crates").strip():
        raise SystemExit("the tree is not clean under qml/, assets/ or crates/")
    patches = [load_patch(name) for name in args.patch]
    touched = {MAIN, SCENE}
    for patch in patches:
        touched |= set(getattr(patch, "FILES", []))
    originals = {path: (ROOT / path).read_text(encoding="utf-8") for path in touched}
    texts = dict(originals)
    instrument(texts)
    swaps = {}
    for patch in patches:
        if hasattr(patch, "apply"):
            patch.apply(texts, sub, ROOT)
        for target, source in getattr(patch, "SWAPS", {}).items():
            swaps[target] = Path(source)
    saved = {}
    try:
        for path, text in texts.items():
            (ROOT / path).write_text(text, encoding="utf-8", newline="\n")
        for target, source in swaps.items():
            dest = ROOT / target
            if dest.exists():
                saved[target] = dest.read_bytes()
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, dest)
        cmd = ["cargo", "build", "--release", "--config",
               "profile.release.debug-assertions=true", "-p", "rowplay-app"]
        started = time.time()
        subprocess.run(cmd, cwd=ROOT, check=True)
        BIN.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(EXE, BIN / f"{args.name}.exe")
        meta = {"name": args.name, "patches": args.patch, "swaps": {k: str(v) for k, v in swaps.items()},
                "head": git("rev-parse", "HEAD").strip(), "seconds": round(time.time() - started, 1),
                "env": {k: v for k, v in sorted(os.environ.items()) if k.startswith("SWAY_")}}
        (BIN / f"{args.name}.json").write_text(json.dumps(meta, indent=1))
        print(json.dumps(meta, indent=1))
    finally:
        for path, text in originals.items():
            (ROOT / path).write_text(text, encoding="utf-8", newline="\n")
        for target in swaps:
            dest = ROOT / target
            if target in saved:
                dest.write_bytes(saved[target])
            else:
                dest.unlink(missing_ok=True)
        # Restore exact bytes and mtimes from git for anything still dirty.
        dirty = git("status", "--porcelain", "--", "qml", "assets", "crates").strip()
        if dirty:
            subprocess.run(["git", "checkout", "--", "qml", "assets", "crates"], cwd=ROOT, check=True)
            subprocess.run(["git", "clean", "-fdq", "--", "assets"], cwd=ROOT, check=True)
        if git("status", "--porcelain", "--", "qml", "assets", "crates").strip():
            raise SystemExit("could not restore the tree")


def positions_for(spec):
    positions = [("approved", APPROVED_METRES)] + [
        (f"lap{int(m) - 1000:03d}", m) for m in LAP_METRES]
    if spec:
        keep = spec.split(",")
        named = dict(positions)
        out = []
        for key in keep:
            if key in named:
                out.append((key, named[key]))
            else:  # a bare number of metres on the second lap
                metres = 1000 + float(key)
                out.append((f"m{key}", metres))
        positions = out
    return positions


def jobs_for(args):
    w, h = (int(v) for v in args.view.split("x"))
    positions = positions_for(args.positions)
    timing_positions = positions_for(args.timing_positions) if args.timing_positions else positions[1:4]
    targets = sorted({m for _, m in positions} | {m for _, m in timing_positions})
    jobs = [{"kind": "size", "w": w, "h": h}, {"kind": "wait", "ms": 800},
            {"kind": "checksize"}, {"kind": "scan", "steps": 2000, "targets": targets}]
    for tier in [int(t) for t in args.tiers.split(",") if t != ""]:
        for name, metres in positions:
            jobs.append({"kind": "grab", "tier": tier, "metres": metres, "name": f"{name}-t{tier}"})
    for tier in [int(t) for t in args.timing_tiers.split(",") if t != ""]:
        # Settle the tier first so its upload is not timed.
        jobs.append({"kind": "grab", "tier": tier, "metres": timing_positions[0][1],
                     "name": f"timing-warm-t{tier}"})
        for name, metres in timing_positions:
            jobs.append({"kind": "bench", "tier": tier, "metres": metres, "frames": args.frames,
                         "label": f"t{tier}-{name}"})
    return jobs


BENCH = re.compile(r"replay bench (\S+): n=(\d+) excluded=(\d+) median=([\d.]+)ms p95=([\d.]+)ms"
                   r" \| wall median=([\d.]+)ms p95=([\d.]+)ms >50ms=(\d+)")


def other_rowplay_windows():
    """Visible rowplay windows (Qt windows titled "rowplay") of programs that
    are not ours (build/bin): another session's bench shares the GPU, and two
    benches at once spoil each other's timings."""
    if sys.platform != "win32":
        return []
    from ctypes import wintypes
    user32, kernel32 = ctypes.windll.user32, ctypes.windll.kernel32
    ours = str(BIN.resolve()).lower()
    found = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def each(hwnd, _):
        if not user32.IsWindowVisible(hwnd):
            return True
        title = ctypes.create_unicode_buffer(64)
        user32.GetWindowTextW(hwnd, title, 64)
        klass = ctypes.create_unicode_buffer(64)
        user32.GetClassNameW(hwnd, klass, 64)
        if title.value != "rowplay" or not klass.value.startswith("Qt"):
            return True
        pid = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        path = ""
        handle = kernel32.OpenProcess(0x1000, False, pid.value)  # query limited information
        if handle:
            size = wintypes.DWORD(1024)
            buf = ctypes.create_unicode_buffer(1024)
            if kernel32.QueryFullProcessImageNameW(handle, 0, buf, ctypes.byref(size)):
                path = buf.value
            kernel32.CloseHandle(handle)
        if not path.lower().startswith(ours):
            found.append(f"{pid.value} {Path(path).name if path else '?'}")
        return True

    user32.EnumWindows(each, 0)
    return sorted(set(found))


def wait_for_quiet(args):
    """Holds until no other rowplay window has been open for --quiet seconds
    (at most --wait-max seconds; then runs anyway, and the overlap check
    flags the run if one is still open)."""
    if args.quiet <= 0:
        return
    started = quiet_since = time.time()
    last = None
    while True:
        others = other_rowplay_windows()
        now = time.time()
        if others:
            quiet_since = now
            if others != last:
                print(f"waiting: another rowplay window is open ({', '.join(others)})", flush=True)
        if now - quiet_since >= args.quiet:
            if last:
                print(f"quiet for {args.quiet} s after {now - started:.0f} s; running", flush=True)
            return
        if now - started >= args.wait_max:
            print(f"waited {args.wait_max} s; running anyway", flush=True)
            return
        last = others
        time.sleep(5)


class OverlapWatch:
    """Samples other rowplay windows every 5 s while one of our runs is open."""

    def __init__(self):
        self.seen = set()
        self.stop = threading.Event()
        self.thread = threading.Thread(target=self.watch, daemon=True)

    def watch(self):
        while True:
            self.seen.update(other_rowplay_windows())
            if self.stop.wait(5.0):
                return

    def __enter__(self):
        self.thread.start()
        return self

    def __exit__(self, *exc):
        self.stop.set()
        self.thread.join()


def run_one(exe, output, args, jobs):
    wait_for_quiet(args)
    output.mkdir(parents=True, exist_ok=False)
    JOBS.parent.mkdir(parents=True, exist_ok=True)
    JOBS.write_text(json.dumps(jobs))
    (output / "run.json").write_text(json.dumps({"exe": exe, "scheme": args.scheme, "jobs": jobs,
                                                 "view": args.view, "novsync": args.novsync}, indent=1))
    env = dict(os.environ, ROWPLAY_SMOKE_GATE="1", ROWPLAY_SYNC_MOCK="1",
               ROWPLAY_GATE_PROFILE="captures", ROWPLAY_PHASE_SHOTS="1",
               ROWPLAY_FORCE_COLOR_SCHEME=args.scheme,
               ROWPLAY_SMOKE_SCREENSHOT_DIR=str(output), ROWPLAY_DATA_DIR=str(output / "data"),
               QT_QPA_PLATFORM="windows", QSG_RHI_BACKEND="d3d11",
               QML_XHR_ALLOW_FILE_READ="1", QT_FORCE_STDERR_LOGGING="1",
               QT_MESSAGE_PATTERN="[%{time process}] %{message}")
    if args.novsync:
        env["QSG_NO_VSYNC"] = "1"
    if args.adapter is not None:
        env["QT_D3D_ADAPTER_INDEX"] = str(args.adapter)
    started = time.time()
    with (output / "gate.log").open("w", encoding="utf-8") as log, OverlapWatch() as overlap:
        proc = subprocess.Popen([str(BIN / f"{exe}.exe")], cwd=ROOT, env=env,
                                stdout=log, stderr=subprocess.STDOUT)
        try:
            try:
                code = proc.wait(timeout=args.run_timeout)
            except subprocess.TimeoutExpired:
                code = "timeout"  # a wedged window: the run is kept, flagged by its code
        finally:
            if proc.poll() is None:
                proc.kill()
    log_text = (output / "gate.log").read_text(encoding="utf-8", errors="replace")
    frames = [json.loads(l.split("XFRAME ", 1)[1]) for l in log_text.splitlines() if "XFRAME " in l]
    benches = {}
    for line in log_text.splitlines():
        m = BENCH.search(line)
        if m:
            benches[m.group(1)] = {"n": int(m.group(2)), "excluded": int(m.group(3)),
                                   "render_median": float(m.group(4)), "render_p95": float(m.group(5)),
                                   "wall_median": float(m.group(6)), "wall_p95": float(m.group(7)),
                                   "over50": int(m.group(8))}
    result = {"exe": exe, "code": code, "seconds": round(time.time() - started, 1), "frames": frames,
              "bench": benches, "never_settled": log_text.count("never settled"),
              "done": "XDONE" in log_text,
              "sizes": [l.split("XSIZE ", 1)[1] for l in log_text.splitlines() if "XSIZE " in l],
              "overlap": sorted(overlap.seen)}
    (output / "result.json").write_text(json.dumps(result, indent=1))
    print(exe, json.dumps({k: result[k] for k in ("code", "seconds", "never_settled", "done", "sizes",
                                                  "overlap")}), flush=True)
    for label, value in benches.items():
        print("  ", label, value)
    for ppm in output.glob("*.ppm"):
        ppm.unlink()
    return result


def run(args):
    jobs = jobs_for(args)
    exes = args.exe.split(",")
    results = []
    many_rounds = args.rounds > 1 or args.start_round > 0
    numbered = len(exes) > 1 or many_rounds
    for round_index in range(args.start_round, args.start_round + args.rounds):
        # --balanced runs odd rounds in reverse (A B C, C B A ...): a binary's
        # mean place in the sequence is the same for all, so a steady drift
        # (the laptop warming) biases none of them. --start-round appends
        # rounds to an earlier run's directory, keeping the parity.
        order = exes[::-1] if args.balanced and round_index % 2 else exes
        for exe in order:
            suffix = f"-r{round_index}" if many_rounds else ""
            out = Path(args.output).resolve() / f"{exe}{suffix}" if numbered \
                else Path(args.output).resolve()
            results.append(run_one(exe, out, args, jobs))
    if numbered:
        summary = {}
        for r in results:
            for label, b in r["bench"].items():
                summary.setdefault(label, {}).setdefault(r["exe"], []).append(
                    [b["render_median"], b["wall_median"]])
        Path(args.output).resolve().mkdir(parents=True, exist_ok=True)
        name = "timing.json" if args.start_round == 0 else f"timing-from-r{args.start_round}.json"
        (Path(args.output).resolve() / name).write_text(json.dumps(summary, indent=1))
        for label, per in summary.items():
            print(label, {exe: v for exe, v in per.items()})


def main():
    parser = argparse.ArgumentParser()
    subs = parser.add_subparsers(dest="cmd", required=True)
    b = subs.add_parser("build")
    b.add_argument("--name", required=True)
    b.add_argument("--patch", action="append", default=[])
    r = subs.add_parser("run")
    r.add_argument("--exe", required=True, help="comma list of built names, run in turn")
    r.add_argument("--output", required=True)
    r.add_argument("--rounds", type=int, default=1)
    r.add_argument("--balanced", action="store_true", help="reverse the order on odd rounds")
    r.add_argument("--start-round", type=int, default=0,
                   help="number of the first round (to append rounds to an earlier run)")
    r.add_argument("--run-timeout", type=int, default=900,
                   help="seconds before a run that has not finished is killed")
    r.add_argument("--quiet", type=int, default=60,
                   help="seconds with no other rowplay window open before each run (0: don't wait)")
    r.add_argument("--wait-max", type=int, default=4 * 3600,
                   help="longest wait for quiet, in seconds")
    r.add_argument("--scheme", choices=("light", "dark"), default="light")
    r.add_argument("--tiers", default="1,3", help="capture tiers (0 Low .. 3 Ultra)")
    r.add_argument("--positions", default="", help="comma list: approved, lap000 ... lap875, or metres")
    r.add_argument("--timing-tiers", default="")
    r.add_argument("--timing-positions", default="")
    r.add_argument("--frames", type=int, default=480)
    r.add_argument("--view", default="1600x900")
    r.add_argument("--novsync", action="store_true")
    r.add_argument("--adapter", type=int, default=None)
    args = parser.parse_args()
    if args.cmd == "build":
        build(args)
    else:
        run(args)


if __name__ == "__main__":
    sys.exit(main())
