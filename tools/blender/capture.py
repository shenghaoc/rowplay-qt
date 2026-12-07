#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Capture the approved runtime moment and a fixed-time replay sequence.

Temporarily instruments the existing gate, restoring its source in finally.
Run with .envrc sourced and a real Qt renderer (xcb/Wayland or cocoa/Metal).
No user cache is used. --baseline reads the scene at main, not scratch images.
"""

import argparse
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]


def replace_once(text, old, new):
    if text.count(old) != 1:
        raise ValueError(f"capture hook moved: {old[:80]}")
    return text.replace(old, new)


# The gate walk's sequence is Rust's `gate::next_step`, which ends the walk
# past the full walk's last step (246), and the entry profile uses steps 300
# to 302. A capture's own steps, from 400 on, count up by one instead.
NEXT_STEP = '            var next = finished === 0 ? 1 : Settings.gateNextStep(finished)'
FIRST_CAPTURE_STEP = 400


def continue_past_the_walk(main_qml):
    """Let the instrumented walk run the capture's own steps."""
    return replace_once(main_qml, NEXT_STEP, NEXT_STEP.replace(
        'Settings.gateNextStep(finished)',
        f'finished >= {FIRST_CAPTURE_STEP - 1} ? finished + 1 : Settings.gateNextStep(finished)'))


def instrument(original_main):
    """The gate's Main.qml with this capture's steps."""
    # Step 61 dismisses the ghost and then breaks; the capture's first grab
    # goes in between.
    text = replace_once(original_main,
        '                Replay.loadGhost(-1)  // dismiss ghost',
        '                Replay.loadGhost(-1); Replay.seek(0.50091); '
        f'root.grabSettledScene("style-row-middrive"); root.gateStep = {FIRST_CAPTURE_STEP - 1}')
    text = replace_once(text,
        '            case 55: Replay.loadWorkout(1003); break     // skierg demo workout',
        '            case 55: root.gateStep = 58; break // row-only visual comparison')
    cases = []
    step = FIRST_CAPTURE_STEP
    for tier, name in enumerate(("low", "medium", "high", "ultra")):
        cases.append(f'case {step}: Replay.setQualityIndex({tier}); Replay.seek(0.50091); '
                     f'root.grabSettledScene("style-{name}"); break')
        step += 1
    for frame in range(13):
        cases.append(f'case {step}: Replay.setQualityIndex(1); '
                     f'Replay.seek(0.50091 + {frame * 0.25} / Replay.durationSeconds); '
                     f'root.grabSettledScene("motion-{frame:03}"); break')
        step += 1
    cases.append(f'case {step}: Qt.quit(); break')
    text = replace_once(text, "            switch (root.gateStep) {",
                        "            switch (root.gateStep) {\n" + "\n".join(cases))
    anchor = '            result.saveToFile(base + ".ppm")'
    text = replace_once(text, anchor, anchor + '\n            console.log("ART_FRAME " + JSON.stringify({name: name, frame: Array.prototype.slice.call(Replay.poseFrame), grip: Replay.gripPoses, tier: Replay.effectiveQuality}))')
    return continue_past_the_walk(text)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--scheme", choices=("light", "dark"), default="light")
    parser.add_argument("--baseline", action="store_true")
    parser.add_argument("--baseline-ref", default="main")
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    main_path = ROOT / "qml/RowPlay/Main.qml"
    scene_path = ROOT / "qml/RowPlay/Replay/ReplayScene.qml"
    original_main, original_scene = main_path.read_text(encoding="utf-8"), scene_path.read_text(encoding="utf-8")
    text = instrument(original_main)
    try:
        main_path.write_text(text, encoding="utf-8", newline="\n")
        if args.baseline:
            scene_path.write_bytes(subprocess.check_output(
                ["git", "show", f"{args.baseline_ref}:qml/RowPlay/Replay/ReplayScene.qml"], cwd=ROOT))
        subprocess.run(["cargo", "build", "-p", "rowplay-app"], cwd=ROOT, check=True)
        env = dict(os.environ, ROWPLAY_SMOKE_GATE="1", ROWPLAY_SYNC_MOCK="1",
                   ROWPLAY_GATE_PROFILE="full", ROWPLAY_FORCE_COLOR_SCHEME=args.scheme,
                   ROWPLAY_SMOKE_SCREENSHOT_DIR=str(output), ROWPLAY_DATA_DIR=str(output / "data"),
                   QT_MESSAGE_PATTERN="[%{time process}] %{message}")
        with (output / "gate.log").open("w", encoding="utf-8", newline="\n") as log:
            subprocess.run([str(ROOT / "target/debug/rowplay-app")], cwd=ROOT, env=env,
                           stdout=log, stderr=subprocess.STDOUT, check=True, timeout=900)
        log = (output / "gate.log").read_text(encoding="utf-8")
        if any(error in log for error in ("screenshot FAILED", "Error:", "failed to load component", "is not a type")):
            raise RuntimeError("capture failed; inspect gate.log")
        if not (output / "motion-012.png").is_file():
            raise RuntimeError("incomplete replay sequence")
    finally:
        main_path.write_text(original_main, encoding="utf-8", newline="\n")
        scene_path.write_text(original_scene, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
