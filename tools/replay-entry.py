#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Replay-entry timing (issue #67): press-to-first-frame per sport, cold and
warm shader/pipeline caches, median of N runs.

Runs the app's `entry` gate profile (a debug build, or a release build with
`--config profile.release.debug-assertions=true`, which keeps the gate's
hooks) with `ROWPLAY_REPLAY_TRACE=1`. Each run is a fresh process that opens
one sport's demo workout twice: the first press is the sport's first entry
in that process, the second the same route again with every in-process
cache warm. The trace (`backend::trace`) stamps the press, the route switch,
the load, the scene's rule and venue walks and the first presented frames
on one clock; Qt's render-loop timing (`QSG_RENDER_TIMING`) splits the first
frame into sync, render and swap.

Caches:
  cold  every Qt shader and pipeline cache of the app empty: Qt Quick's
        pipeline cache (qtpipelinecache-*), Quick 3D's shader cache
        (q3dshadercache-*) and Qt's GL program cache (qtshadercache-*). On
        Linux the run gets its own empty XDG_CACHE_HOME, which also empties
        Mesa's shader cache. On Windows and macOS the tool deletes those
        three directories under the app's own cache location before each
        run; GPU driver caches there stay as they are.
  warm  the same caches after one priming walk through all three sports.

`QSG_RHI_DISABLE_DISK_CACHE` is not "cold": with the cache off, Quick 3D
bakes only the running backend's shader variant, while a first launch with
an empty, enabled cache bakes every variant to store them.

Run it with the platform you want to measure in the environment, e.g.

    QT_QPA_PLATFORM=wayland tools/replay-entry.py            # Linux, GPU
    LIBGL_ALWAYS_SOFTWARE=1 QT_QPA_PLATFORM=wayland tools/replay-entry.py
    $env:QT_QPA_PLATFORM="windows"; py tools/replay-entry.py # Windows, D3D11

and keep the window frontmost: a covered window renders no frames. Logs are
kept under --out; `--report DIR` re-reads a kept directory.
"""

from __future__ import annotations

import argparse
import os
import platform
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SPORTS = ("row", "ski", "bike")
MESSAGE_PATTERN = "%{time process} %{if-category}%{category}: %{endif}%{message}"
QT_CACHE_DIRS = ("qtpipelinecache-", "q3dshadercache-", "qtshadercache-")

TRACE = re.compile(r"^rowplay-trace (\d+(?:\.\d+)?) (\S+)(?: (.*))?$")
RENDERLOOP = re.compile(
    r"syncAndRender: frame rendered in (\d+)ms,(?: polish=(\d+),)? "
    r"sync=(\d+), render=(\d+), swap=(\d+)"
)
WINDOW_EVENTS = ("window.visible", "window.visibility", "window.screen",
                 "window.scenegraph-initialized", "window.scenegraph-invalidated",
                 "window.scenegraph-error")


def default_binary(release: bool) -> Path:
    name = "rowplay-app.exe" if os.name == "nt" else "rowplay-app"
    return ROOT / "target" / ("release" if release else "debug") / name


def app_cache_dir() -> Path | None:
    """The app's QStandardPaths::CacheLocation outside Linux (application
    name `rowplay-qt`, no organisation)."""
    if sys.platform == "darwin":
        return Path.home() / "Library" / "Caches" / "rowplay-qt"
    if os.name == "nt":
        local = os.environ.get("LOCALAPPDATA")
        return Path(local) / "rowplay-qt" / "cache" if local else None
    return None


def clear_qt_caches(base: Path) -> list[str]:
    removed = []
    if base.is_dir():
        for entry in base.iterdir():
            if entry.is_dir() and entry.name.startswith(QT_CACHE_DIRS):
                shutil.rmtree(entry)
                removed.append(entry.name)
    return removed


def run_walk(binary: Path, sports: str, log: Path, cache_home: Path | None,
             timeout: float) -> int:
    env = dict(os.environ)
    env.update({
        "ROWPLAY_SMOKE_GATE": "1",
        "ROWPLAY_GATE_PROFILE": "entry",
        "ROWPLAY_GATE_ENTRY": sports,
        "ROWPLAY_REPLAY_TRACE": "1",
        "QSG_INFO": "1",
        "QSG_RENDER_TIMING": "1",
        "QT_FORCE_STDERR_LOGGING": "1",
        "QT_MESSAGE_PATTERN": MESSAGE_PATTERN,
        "LANG": "C.UTF-8",
    })
    if cache_home is not None:
        env["XDG_CACHE_HOME"] = str(cache_home)
    with tempfile.TemporaryDirectory(prefix="rowplay-entry-") as data:
        env["ROWPLAY_DATA_DIR"] = data
        with log.open("wb") as out:
            try:
                return subprocess.run([str(binary)], env=env, stdout=out,
                                      stderr=subprocess.STDOUT, timeout=timeout,
                                      check=False).returncode
            except subprocess.TimeoutExpired:
                return -1


def fields(detail: str | None) -> dict[str, str]:
    return dict(pair.split("=", 1) for pair in (detail or "").split() if "=" in pair)


def parse(log: Path) -> dict:
    """Per entry: the press, the GUI thread's share, the first frame and its
    split, shader generation and pipeline creation, window events."""
    entries: list[dict] = []
    info: dict[str, str] = {}
    last_loop = None
    totals = {"gen": 0.0, "pipe": 0.0, "pipelines": 0}
    current = None
    timed_out = False
    previous_rhi = None
    for raw in log.read_text(encoding="utf-8", errors="replace").splitlines():
        line = raw.strip()
        if "gate entry: frames timed out" in line:
            timed_out = True
        loop = RENDERLOOP.search(line)
        if loop:
            last_loop = {"total": int(loop[1]), "sync": int(loop[3]),
                         "render": int(loop[4]), "swap": int(loop[5])}
            continue
        if "qt.scenegraph.general:" in line and "render loop" in line:
            info.setdefault("loop", line.split("qt.scenegraph.general:", 1)[1].strip())
        if "qt.rhi.general:" in line:
            text = line.split("qt.rhi.general:", 1)[1].strip()
            # GL names its renderer on one line; D3D lists every adapter and
            # marks the chosen one on the line after it ("using this adapter").
            if "RENDERER" in text or "Metal" in text:
                info.setdefault("gpu", text)
            elif text.startswith("using this") and previous_rhi:
                info["gpu"] = previous_rhi
            previous_rhi = text
        match = TRACE.match(line)
        if not match:
            continue
        at, event, detail = float(match[1]), match[2], fields(match[3])
        if event == "trace.start":
            info["profile"] = detail.get("profile", "?")
            info["os"] = detail.get("os", "?")
        elif event == "press":
            current = {"sport": detail.get("sport"), "press": at, "frames": [],
                       "window_events": [], "before": dict(totals)}
            entries.append(current)
        elif current is None:
            continue
        elif event == "press.end":
            current["gui"] = at - current["press"]
        elif event in WINDOW_EVENTS:
            current["window_events"].append(event)
        elif event == "frame":
            frame = {"at": at, **{k: float(v) for k, v in detail.items()
                                  if k in ("sync", "prep", "render", "gen", "pipe", "pipelines")}}
            if not current["frames"]:
                frame["loop"] = last_loop
                info.setdefault("api", detail.get("api", "?"))
            current["frames"].append(frame)
            totals = {"gen": frame["gen"], "pipe": frame["pipe"], "pipelines": frame["pipelines"]}
    for entry in entries:
        frames = entry["frames"]
        if not frames:
            continue
        first, last = frames[0], frames[-1]
        entry["first_frame"] = first["at"] - entry["press"]
        entry["loop"] = first.get("loop")
        entry["q3d_prep"] = first["prep"]
        entry["gen"] = last["gen"] - entry["before"]["gen"]
        entry["pipe"] = last["pipe"] - entry["before"]["pipe"]
        entry["pipelines"] = last["pipelines"] - entry["before"]["pipelines"]
        entry["second_frame"] = frames[1]["at"] - first["at"] if len(frames) > 1 else None
    return {"entries": entries, "info": info, "timed_out": timed_out}


def median(values: list[float]) -> str:
    values = [v for v in values if v is not None]
    return f"{statistics.median(values) / 1000:.2f}" if values else "–"


def median_ms(values: list[float]) -> str:
    values = [v for v in values if v is not None]
    return f"{statistics.median(values):.0f}" if values else "–"


def report(out: Path) -> str:
    rows: dict[tuple[str, str, str], list[dict]] = {}
    info: dict[str, str] = {}
    problems = []
    for log in sorted(out.glob("*-run*.log")):
        cache, sport, _ = log.stem.split("-", 2)
        parsed = parse(log)
        info.update({k: v for k, v in parsed["info"].items() if k not in info})
        if parsed["timed_out"]:
            problems.append(f"{log.name}: a hold ran out its bound (no frames)")
        if len(parsed["entries"]) != 2 or any("first_frame" not in e for e in parsed["entries"]):
            problems.append(f"{log.name}: expected two entries with frames, got {len(parsed['entries'])}")
            continue
        for kind, entry in zip(("first", "again"), parsed["entries"]):
            if entry["window_events"]:
                problems.append(f"{log.name}: window events during the {kind} entry: "
                                + ", ".join(entry["window_events"]))
            rows.setdefault((cache, sport, kind), []).append(entry)
    lines = [
        f"Platform: {platform.system()} {platform.release()}, QPA "
        f"{os.environ.get('QT_QPA_PLATFORM', '(default)')}, API {info.get('api', '?')}, "
        f"{info.get('loop', '?')}, {info.get('profile', '?')} build",
        f"GPU: {info.get('gpu', '?')}",
        "",
        "Seconds are medians of the runs; the split columns are the first frame's, in ms.",
        "",
        "| Cache | Sport | Entry | Runs | Press → first frame (s) | GUI thread (ms) | Sync | Render | Swap "
        "| Shader gen (ms) | Pipelines (ms) | Pipelines | Each run (s) |",
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |",
    ]
    for cache in ("cold", "warm"):
        for sport in SPORTS:
            for kind in ("first", "again"):
                group = rows.get((cache, sport, kind))
                if not group:
                    continue
                loops = [e["loop"] for e in group if e.get("loop")]
                each = ", ".join(f"{e['first_frame'] / 1000:.2f}" for e in group)
                lines.append(
                    f"| {cache} | {sport} | {kind} | {len(group)} "
                    f"| {median([e['first_frame'] for e in group])} "
                    f"| {median_ms([e.get('gui') for e in group])} "
                    f"| {median_ms([l['sync'] for l in loops])} "
                    f"| {median_ms([l['render'] for l in loops])} "
                    f"| {median_ms([l['swap'] for l in loops])} "
                    f"| {median_ms([e['gen'] for e in group])} "
                    f"| {median_ms([e['pipe'] for e in group])} "
                    f"| {median_ms([e['pipelines'] for e in group])} | {each} |")
    if problems:
        lines += ["", "Problems:"] + [f"- {p}" for p in problems]
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--binary", type=Path, help="the app binary (default: target/debug)")
    parser.add_argument("--release", action="store_true", help="use target/release")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--sports", default=",".join(SPORTS))
    parser.add_argument("--cache", choices=("cold", "warm", "both"), default="both")
    parser.add_argument("--timeout", type=float, default=300.0, help="seconds per walk")
    parser.add_argument("--out", type=Path, help="log directory (default: a new temporary one)")
    parser.add_argument("--report", type=Path, metavar="DIR", help="only re-read a log directory")
    args = parser.parse_args()

    if args.report:
        print(report(args.report))
        return 0
    binary = args.binary or default_binary(args.release)
    if not binary.exists():
        sys.exit(f"no app binary at {binary}: build it first (cargo build -p rowplay-app)")
    sports = [s.strip() for s in args.sports.split(",") if s.strip()]
    unknown = [s for s in sports if s not in SPORTS]
    if unknown:
        sys.exit(f"unknown sports {unknown}: use {', '.join(SPORTS)}")
    out = args.out or Path(tempfile.mkdtemp(prefix="rowplay-entry-logs-"))
    out.mkdir(parents=True, exist_ok=True)
    linux = sys.platform.startswith("linux")
    shared = None if linux else app_cache_dir()
    if not linux and shared is None:
        sys.exit("cannot tell where the app keeps its cache on this platform")
    if shared is not None:
        print(f"cold runs delete {', '.join(d + '*' for d in QT_CACHE_DIRS)} under {shared}")

    modes = ("cold", "warm") if args.cache == "both" else (args.cache,)
    for mode in modes:
        cache_home = out / f"cache-{mode}" if linux else None
        if mode == "warm":
            if cache_home is not None:
                shutil.rmtree(cache_home, ignore_errors=True)
            else:
                clear_qt_caches(shared)
            prime = out / "warm-prime.walk"
            started = time.monotonic()
            code = run_walk(binary, ",".join(SPORTS), prime, cache_home, args.timeout)
            print(f"warm: primed the caches in {time.monotonic() - started:.1f} s (exit {code})")
            if code != 0:
                sys.exit(f"warm: the priming walk failed (exit {code}), so the caches "
                         f"are not warm; its log is {prime}")
        for run in range(1, args.runs + 1):
            for sport in sports:
                if mode == "cold":
                    if cache_home is not None:
                        shutil.rmtree(cache_home, ignore_errors=True)
                    else:
                        clear_qt_caches(shared)
                log = out / f"{mode}-{sport}-run{run}.log"
                started = time.monotonic()
                code = run_walk(binary, f"{sport},{sport}", log, cache_home, args.timeout)
                entries = parse(log)["entries"]
                first = next((e["first_frame"] for e in entries if "first_frame" in e), None)
                shown = f"{first / 1000:.2f} s" if first is not None else "no frame"
                print(f"{mode} {sport} run {run}: first entry {shown}, walk "
                      f"{time.monotonic() - started:.1f} s, exit {code}")
    print()
    print(report(out))
    print(f"\nlogs: {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
