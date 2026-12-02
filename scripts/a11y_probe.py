#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Probe rowplay-app over AT-SPI: dump the tree, select a workout by its
list-item name, and report the Replay button and its reason.
usage: a11y_probe.py OUTDIR [--select SUBSTRING] [--expect TEXT]"""
import json, sys, time
import pyatspi

out = sys.argv[1]
select = sys.argv[sys.argv.index("--select") + 1] if "--select" in sys.argv else None
expect = sys.argv[sys.argv.index("--expect") + 1] if "--expect" in sys.argv else None

def find_app(timeout=60):
    end = time.time() + timeout
    while time.time() < end:
        d = pyatspi.Registry.getDesktop(0)
        for i in range(d.childCount):
            a = d.getChildAtIndex(i)
            if a and a.name in ("rowplay", "rowplay-qt", "rowplay-app"):
                return a
        time.sleep(0.5)
    return None

def walk(n, depth=0, path=()):
    yield n, depth, path
    if depth < 40:
        for i in range(n.childCount):
            c = n.getChildAtIndex(i)
            if c:
                yield from walk(c, depth + 1, path + (i,))

def states(n):
    s = n.getState()
    return sorted(pyatspi.stateToString(x) for x in s.getStates())

def actions(n):
    try:
        a = n.queryAction()
        return [a.getName(i) for i in range(a.nActions)]
    except NotImplementedError:
        return []

def showing(n):
    return n.getState().contains(pyatspi.STATE_SHOWING)

def dump(app, name):
    with open(f"{out}/{name}", "w") as f:
        for n, d, p in walk(app):
            if not showing(n) and d > 2:
                continue
            f.write("  " * d + f"[{n.getRoleName()}] {n.name!r} desc={n.description!r} "
                    f"states={','.join(states(n))} actions={actions(n)}\n")

app = find_app()
if app is None:
    print(json.dumps({"error": "app not on the bus"})); sys.exit(1)
time.sleep(4)
dump(app, "tree-start.txt")
report = {"app": app.name}
search = sys.argv[sys.argv.index("--search") + 1] if "--search" in sys.argv else None
if search:
    texts = [n for n, d, p in walk(app) if n.getRoleName() == "text" and showing(n)
             and n.getState().contains(pyatspi.STATE_EDITABLE)]
    report["search_field"] = texts[0].name if texts else None
    if texts:
        texts[0].queryComponent().grabFocus(); time.sleep(0.5)
        texts[0].queryEditableText().setTextContents(search); time.sleep(0.5)
        if len(texts) > 1:
            texts[1].queryComponent().grabFocus()   # commit: focus leaves the field
        time.sleep(2)
day = sys.argv[sys.argv.index("--day") + 1] if "--day" in sys.argv else None
lang = sys.argv[sys.argv.index("--lang") + 1] if "--lang" in sys.argv else "en"
import re, html as _html
_ts = open(f"/home/user/rowplay-qt/i18n/rowplay_{lang}.ts", encoding="utf-8").read()
def tr(id_):
    m = re.search(r'<message id="' + re.escape(id_) + r'">.*?<translation>(.*?)</translation>', _ts, re.S)
    return _html.unescape(m.group(1))
F_SEARCH, F_FROM, F_TO = tr("workoutList.search"), tr("workoutList.dateFrom"), tr("workoutList.dateTo")
if day:
    texts = [n for n, d, p in walk(app) if n.getRoleName() == "text" and showing(n)
             and n.getState().contains(pyatspi.STATE_EDITABLE) and n.name in (F_SEARCH, F_FROM, F_TO)]
    by = {n.name: n for n in texts}
    report["date_fields"] = sorted(by)
    for field, nxt in ((F_FROM, F_TO), (F_TO, F_SEARCH)):
        by[field].queryComponent().grabFocus(); time.sleep(0.4)
        by[field].queryEditableText().setTextContents(day); time.sleep(0.4)
        by[nxt].queryComponent().grabFocus(); time.sleep(1.0)   # commit: focus leaves the field
    time.sleep(1.5)
    report["list_items"] = [n.name for n, d, p in walk(app) if n.getRoleName() == "list item" and showing(n)]
if select:
    items = [n for n, d, p in walk(app) if n.getRoleName() in ("list item", "table cell", "tree item")
             and select in (n.name or "")]
    report["candidates"] = [(n.getRoleName(), n.name, actions(n)) for n in items]
    if items:
        item = items[0]
        done = False
        parent = item.parent
        try:
            sel = parent.querySelection()
            done = sel.selectChild(item.getIndexInParent())
            report["selected_via"] = "Selection.selectChild"
        except NotImplementedError:
            pass
        if not done and actions(item):
            item.queryAction().doAction(0)
            report["selected_via"] = f"action {actions(item)[0]}"
        elif not done:
            x, y, w, h = item.queryComponent().getExtents(pyatspi.DESKTOP_COORDS)
            pyatspi.Registry.generateMouseEvent(x + w // 2, y + h // 2, "b1c")
            report["selected_via"] = f"click at {x + w // 2},{y + h // 2}"
        time.sleep(3)
    dump(app, "tree-selected.txt")

# The Replay button, its reason, and their reading order.
showing_nodes = [(n, d, p) for n, d, p in walk(app) if showing(n)]
button = sys.argv[sys.argv.index("--button") + 1] if "--button" in sys.argv else "Replay"
replay = [(n, p) for n, d, p in showing_nodes if n.getRoleName() == "push button" and n.name == button]
report["replay"] = [{"name": n.name, "description": n.description, "states": states(n)} for n, p in replay]
if expect:
    hint = [(n, p) for n, d, p in showing_nodes if n.name == expect and n.getRoleName() != "push button"]
    report["hint"] = [{"role": n.getRoleName(), "name": n.name, "states": states(n)} for n, p in hint]
    if replay and hint:
        order = [p for n, d, p in showing_nodes]
        bi, hi = order.index(replay[0][1]), order.index(hint[0][1])
        report["reading_order"] = {"button": bi, "hint": hi, "hint_follows_button": hi > bi,
                                   "nodes_between": [showing_nodes[k][0].getRoleName() + ":" + repr(showing_nodes[k][0].name)
                                                     for k in range(min(bi, hi) + 1, max(bi, hi))]}
print(json.dumps(report, ensure_ascii=False, indent=1))
