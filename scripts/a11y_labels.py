#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""PR 2 / PR 3 label checks over AT-SPI, in the app's current language.
Reads the expected texts from the committed catalogue (i18n/rowplay_<lang>.ts)
and reports what the accessibility tree exposes.
usage: a11y_labels.py OUTDIR LANG"""
import json, re, subprocess, sys, time, html
import pyatspi

out, lang = sys.argv[1], sys.argv[2]
ts = open(f"/home/user/rowplay-qt/i18n/rowplay_{lang}.ts", encoding="utf-8").read()
def tr(id_):
    m = re.search(r'<message id="' + re.escape(id_) + r'">.*?<translation>(.*?)</translation>', ts, re.S)
    return html.unescape(m.group(1))
want = {k: tr(k) for k in ("settings.title", "settings.demoMode", "common.demoMode", "common.replay",
                           "common.back", "replay.closePanel", "replay.noStrokeDataHint")}

def find_app(timeout=60):
    end = time.time() + timeout
    while time.time() < end:
        d = pyatspi.Registry.getDesktop(0)
        for i in range(d.childCount):
            a = d.getChildAtIndex(i)
            if a and a.name in ("rowplay", "rowplay-qt", "rowplay-app"):
                return a
        time.sleep(0.5)

def walk(n, depth=0):
    yield n
    if depth < 40:
        for i in range(n.childCount):
            c = n.getChildAtIndex(i)
            if c:
                yield from walk(c, depth + 1)

def showing(app):
    return [n for n in walk(app) if n.getState().contains(pyatspi.STATE_SHOWING)]

def named(app, name, role=None):
    return [n for n in showing(app) if n.name == name and (role is None or n.getRoleName() == role)]

def info(n):
    return {"role": n.getRoleName(), "name": n.name, "description": n.description}

def shot(name):
    subprocess.run(["import", "-window", "root", f"{out}/{name}.png"], check=False)

report = {"lang": lang, "expected": want}
app = find_app()
time.sleep(4)
# Settings: the demo-mode switch's label.
toggle = named(app, want["settings.title"], "check box")
report["settings_toggle_found"] = bool(toggle)
if toggle:
    toggle[0].queryAction().doAction(0)
    time.sleep(2.5)
    report["demo_label_new"] = [info(n) for n in named(app, want["settings.demoMode"])]
    report["demo_label_old"] = [info(n) for n in named(app, want["common.demoMode"])
                                if want["common.demoMode"] != want["settings.demoMode"]]
    shot("settings")
    toggle = named(app, want["settings.title"], "check box")
    toggle[0].queryAction().doAction(0)
    time.sleep(2.5)
# Replay route: the back button.
replay = named(app, want["common.replay"], "push button")
report["replay_found"] = bool(replay)
if replay:
    replay[0].queryAction().doAction(0)
    time.sleep(8)
    report["back_button_new"] = [info(n) for n in named(app, want["common.back"], "push button")]
    report["back_button_old"] = [info(n) for n in named(app, want["replay.closePanel"], "push button")]
    shot("replay")
print(json.dumps(report, ensure_ascii=False, indent=1))
