#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Read a packaged rowplay-qt.app's macOS application menu, beside Apple's own (#80).

Qt titles the application menu's About, Preferences and Quit items itself
(`MAC_APPLICATION_MENU`, qtbase `qcocoamenuitem.mm`); the app supplies the
translations (`crates/rowplay-app/src/macos_app_menu.rs`). This reads what
the menu actually says, through the accessibility API (System Events), in a
real window session on macOS:

1. Apple's wording: TextEdit's application menu in each of the six UI
   languages (`-AppleLanguages`). Its Settings item is the one whose key
   equivalent is ",".
2. The bundle's menu at start-up in each language (the language comes from
   a preferences file under a throwaway `ROWPLAY_DATA_DIR`), compared with
   TextEdit's Settings title, and a capture of the open menu in English and
   German.
3. A live language switch: start in English, open the settings with the
   Preferences chord (Cmd+,), scroll them to the language picker, open it
   with a click and pick Deutsch with the keyboard (two Down presses and
   Return), as a person would, read the menu, then switch to Finder and back
   and read it again. The picker's own accessible name, translated, shows
   that the language changed. Qt retitles the application menu when the focus window
   changes (`QCocoaMenuBar::updateMenuBarImmediately`) and an item when it
   is synced; this shows which titles follow a switch. Qt leaves offscreen
   items out of the accessibility tree (`QCocoaAccessible::shouldBeIgnored`),
   so the picker can be found only once it has been scrolled into view.

The menus are opened for the captures with a real mouse click on the
application menu's title (a small Swift helper posting CGEvents; System
Events' `click` did not open them on GitHub's runner), falling back to the
accessibility API's AXPress when Swift is missing. A second helper posts the
scroll-wheel events; it is built apart, so that a failure to build it leaves
the clicks working.

The terminal or runner needs Accessibility (System Events UI scripting,
posted events) and Screen Recording (screencapture) permission; GitHub's
macOS images grant both. Informational: it reports what it saw and exits 1
only when it could not read a menu at all.

Usage:
    macos-app-menu.py APP --out DIR
"""

import argparse
import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

# (rowplay's language code, the AppleLanguages code for TextEdit)
LANGUAGES = (
    ("en", "en"),
    ("zh", "zh-Hans"),
    ("de", "de"),
    ("es", "es"),
    ("fr", "fr"),
    ("ja", "ja"),
)
CAPTURED = ("en", "de")
TEXTEDIT = "/System/Applications/TextEdit.app/Contents/MacOS/TextEdit"
# The language picker's accessible name (lang.switch) in each UI language,
# in the picker's order (Settings.languageNames): two Down presses move it
# from English to Deutsch. Qt reports a non-editable ComboBox as a menu
# button whose title is that name (qcocoaaccessibility.mm, `role`;
# qcocoaaccessibilityelement.mm, `accessibilityTitle`), and the name follows
# the switch, so the title also tells which language the app is in.
LANGUAGE_PICKER_TITLES = {
    "en": "Switch language",
    "zh": "切换语言",
    "de": "Sprache wechseln",
    "es": "Cambiar idioma",
    "fr": "Changer de langue",
    "ja": "言語を切り替え",
}
# Posts a mouse click at a point, or a key press, as a person's input.
CLICKER_SOURCE = """
import CoreGraphics
import Foundation
let args = CommandLine.arguments
func post(_ event: CGEvent?) { event?.post(tap: .cghidEventTap) }
if args.count == 4 && args[1] == "click", let x = Double(args[2]), let y = Double(args[3]) {
    let point = CGPoint(x: x, y: y)
    post(CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: point, mouseButton: .left))
    usleep(150_000)
    post(CGEvent(mouseEventSource: nil, mouseType: .leftMouseDown, mouseCursorPosition: point, mouseButton: .left))
    usleep(80_000)
    post(CGEvent(mouseEventSource: nil, mouseType: .leftMouseUp, mouseCursorPosition: point, mouseButton: .left))
} else if args.count == 3 && args[1] == "key", let code = UInt16(args[2]) {
    post(CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: true))
    usleep(50_000)
    post(CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: false))
} else {
    exit(2)
}
usleep(100_000)
"""
# Scrolls the view under (x, y) by dy pixels, count times.
SCROLLER_SOURCE = """
import CoreGraphics
import Foundation
let args = CommandLine.arguments
guard args.count == 5, let x = Double(args[1]), let y = Double(args[2]),
      let dy = Int32(args[3]), let count = Int(args[4]) else { exit(2) }
let point = CGPoint(x: x, y: y)
CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: point,
        mouseButton: .left)?.post(tap: .cghidEventTap)
usleep(150_000)
for _ in 0..<count {
    if let wheel = CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1,
                           wheel1: dy, wheel2: 0, wheel3: 0) {
        wheel.location = point
        wheel.post(tap: .cghidEventTap)
    }
    usleep(50_000)
}
usleep(300_000)
"""
# The menu bar's top-left corner: the Apple menu, the application menu and
# its open menu, in points.
CAPTURE_REGION = "0,0,720,420"


class ScriptError(RuntimeError):
    pass


def osascript(script, timeout=60):
    env = dict(os.environ, LANG="en_US.UTF-8")
    result = subprocess.run(
        ["osascript", "-"], input=script, capture_output=True, text=True,
        encoding="utf-8", timeout=timeout, env=env,
    )
    if result.returncode != 0:
        raise ScriptError(result.stderr.strip() or f"osascript exited {result.returncode}")
    return result.stdout.rstrip("\n")


def process(pid):
    return f"(first process whose unix id is {pid})"


def wait_for_menu(pid, timeout=90):
    """Waits until the process shows an application menu with items."""
    deadline = time.monotonic() + timeout
    last = "no answer"
    while time.monotonic() < deadline:
        try:
            count = osascript(
                'tell application "System Events" to return (count of menu items of '
                f"menu 1 of menu bar item 2 of menu bar 1 of {process(pid)}) as text",
                timeout=20,
            )
            if int(count) >= 3:
                time.sleep(2)
                return
            last = f"{count} items"
        except (ScriptError, ValueError, subprocess.TimeoutExpired) as error:
            last = str(error)
        time.sleep(1)
    raise ScriptError(f"no application menu for pid {pid} after {timeout} s: {last}")


def bring_to_front(pid):
    osascript(f'tell application "System Events" to set frontmost of {process(pid)} to true')
    time.sleep(1)


def read_menu(pid):
    """The application menu's title and its items, each with its key equivalent."""
    out = osascript(f"""
tell application "System Events"
    set appMenu to menu bar item 2 of menu bar 1 of {process(pid)}
    set out to (name of appMenu) & linefeed
    repeat with menuEntry in (menu items of menu 1 of appMenu)
        set itemName to name of menuEntry
        if itemName is missing value then set itemName to "-"
        set shortcut to ""
        set modifierBits to ""
        try
            set shortcut to value of attribute "AXMenuItemCmdChar" of menuEntry
            if shortcut is missing value then set shortcut to ""
        end try
        try
            set modifierBits to (value of attribute "AXMenuItemCmdModifiers" of menuEntry) as text
        end try
        set out to out & itemName & tab & shortcut & tab & modifierBits & linefeed
    end repeat
    return out
end tell
""")
    lines = out.split("\n")
    items = []
    for line in lines[1:]:
        if not line:
            continue
        name, key, modifiers = (line.split("\t") + ["", ""])[:3]
        if name != "-":
            items.append({"title": name, "key": key,
                          "modifiers": int(modifiers) if modifiers.isdigit() else 0})
    return {"menu": lines[0], "items": items}


def shortcut(item):
    """An item's key equivalent, e.g. "Opt+Cmd+H" (kAXMenuItemModifier* bits)."""
    if not item["key"]:
        return ""
    bits = item.get("modifiers", 0)
    names = [name for bit, name in ((4, "Ctrl"), (2, "Opt"), (1, "Shift")) if bits & bit]
    if not bits & 8:
        names.append("Cmd")
    return "+".join(names + [item["key"]])


def settings_title(menu):
    return next((item["title"] for item in menu["items"] if item["key"] == ","), None)


def build_helper(directory, name, swift):
    """Compiles a CGEvent helper; None when Swift is unavailable or it fails."""
    source = Path(directory) / f"{name}.swift"
    binary = Path(directory) / name
    source.write_text(swift)
    try:
        result = subprocess.run(["xcrun", "swiftc", "-O", str(source), "-o", str(binary)],
                                capture_output=True, text=True, timeout=300)
    except (OSError, subprocess.TimeoutExpired) as error:
        print(f"no {name} helper: {error}", file=sys.stderr)
        return None
    if result.returncode != 0:
        print(f"no {name} helper: {result.stderr.strip()}", file=sys.stderr)
        return None
    return binary


def menu_title_centre(pid):
    out = osascript(f"""
tell application "System Events"
    set appMenu to menu bar item 2 of menu bar 1 of {process(pid)}
    set {{x, y}} to position of appMenu
    set {{w, h}} to size of appMenu
    return ((x + w / 2) as text) & " " & ((y + h / 2) as text)
end tell
""")
    x, y = out.replace(",", ".").split()
    return float(x), float(y)


def capture_open_menu(pid, path, report):
    """Opens the application menu, captures the corner of the screen, closes it."""
    bring_to_front(pid)
    clicker = report.get("clicker")
    if clicker:
        x, y = menu_title_centre(pid)
        subprocess.run([str(clicker), "click", f"{x:.0f}", f"{y:.0f}"], check=False, timeout=30)
        method = f"CGEvent click at ({x:.0f}, {y:.0f})"
    else:
        osascript(f"""
tell application "System Events"
    ignoring application responses
        perform action "AXPress" of menu bar item 2 of menu bar 1 of {process(pid)}
    end ignoring
end tell
""")
        method = "AXPress"
    time.sleep(1.5)
    shot = subprocess.run(["screencapture", "-x", f"-R{CAPTURE_REGION}", str(path)],
                          check=False, capture_output=True, text=True)
    if shot.returncode == 0 and Path(path).is_file():
        report.setdefault("captures", {})[Path(path).name] = method
    else:
        # Listed as missing, never as taken: a failed screencapture
        # (no Screen Recording permission, say) writes no file.
        error = shot.stderr.strip() or "no file written"
        report.setdefault("capture_errors", {})[Path(path).name] = (
            f"screencapture exited {shot.returncode}: {error}")
    if clicker:
        subprocess.run([str(clicker), "key", "53"], check=False, timeout=30)
    else:
        try:
            osascript('tell application "System Events" to key code 53', timeout=15)
        except (ScriptError, subprocess.TimeoutExpired):
            # System Events can stay busy with the open menu; restart it.
            subprocess.run(["killall", "System Events"], check=False)
            time.sleep(1)
            osascript('tell application "System Events" to key code 53', timeout=15)
    time.sleep(0.5)


def codepoints(text):
    return " ".join(f"U+{ord(ch):04X}" for ch in text) if text else ""


def stop(proc):
    proc.terminate()
    try:
        proc.wait(timeout=10)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()


def launch_rowplay(binary, language, data_root):
    data = Path(data_root) / language
    (data / "config").mkdir(parents=True, exist_ok=True)
    (data / "config" / "preferences.json").write_text(json.dumps({"language": language}))
    env = {key: value for key, value in os.environ.items()
           if not key.startswith(("QT_", "QML", "QSG_", "DYLD_"))}
    env["ROWPLAY_DATA_DIR"] = str(data)
    return subprocess.Popen([str(binary)], env=env,
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def textedit_reference(report, lines):
    lines.append("## Apple's wording: TextEdit's application menu\n")
    for language, apple in LANGUAGES:
        proc = subprocess.Popen(
            [TEXTEDIT, "-AppleLanguages", f"({apple})", "-ApplePersistenceIgnoreState", "YES"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        try:
            wait_for_menu(proc.pid)
            menu = read_menu(proc.pid)
            if language == "de":
                capture_open_menu(proc.pid, report["out"] / "textedit-menu-de.png", report)
        except (ScriptError, subprocess.TimeoutExpired) as error:
            menu = {"error": str(error)}
        finally:
            stop(proc)
        report["textedit"][language] = menu
        if "error" in menu:
            lines.append(f"- {language}: could not read the menu: {menu['error']}")
            continue
        titles = " / ".join(item["title"] for item in menu["items"])
        settings = settings_title(menu)
        lines.append(f"- {language}: {titles}")
        lines.append(f"  - Settings item: `{settings}` ({codepoints(settings)})")
    lines.append("")


def rowplay_startup(report, lines, binary, data_root):
    lines.append("## rowplay at start-up\n")
    for language, _ in LANGUAGES:
        proc = launch_rowplay(binary, language, data_root)
        try:
            wait_for_menu(proc.pid)
            bring_to_front(proc.pid)
            menu = read_menu(proc.pid)
            if language in CAPTURED:
                capture_open_menu(proc.pid, report["out"] / f"app-menu-{language}.png", report)
        except (ScriptError, subprocess.TimeoutExpired) as error:
            menu = {"error": str(error)}
        finally:
            stop(proc)
        report["startup"][language] = menu
        if "error" in menu:
            lines.append(f"- {language}: could not read the menu: {menu['error']}")
            continue
        titles = " / ".join(item["title"] + (f" ({shortcut(item)})" if item["key"] else "")
                            for item in menu["items"])
        ours = settings_title(menu)
        reference = report["textedit"].get(language, {})
        apple = settings_title(reference) if "items" in reference else None
        verdict = "matches TextEdit" if ours == apple else f"TextEdit says `{apple}`"
        lines.append(f"- {language}: {titles}")
        lines.append(f"  - Settings item: `{ours}` ({codepoints(ours)}): {verdict}")
    lines.append("")


def window_point(pid, fx, fy):
    """A point inside the front window, as fractions of its size."""
    out = osascript(f"""
tell application "System Events"
    set frontWindow to window 1 of {process(pid)}
    set {{x, y}} to position of frontWindow
    set {{w, h}} to size of frontWindow
    return ((x + w * {fx}) as text) & " " & ((y + h * {fy}) as text)
end tell
""")
    x, y = out.replace(",", ".").split()
    return float(x), float(y)


def find_language_picker(pid, focus=False):
    """The language picker's centre and title, or what was seen without it.

    Matches the menu button (or pop-up button) titled `lang.switch` in any
    UI language; with `focus`, also gives it keyboard focus through the
    accessibility API.
    """
    titles = ", ".join(f'"{title}"' for title in LANGUAGE_PICKER_TITLES.values())
    take_focus = 'set value of attribute "AXFocused" of candidate to true' if focus else ""
    out = osascript(f"""
tell application "System Events"
    set everything to entire contents of window 1 of {process(pid)}
    set roleNames to ""
    set buttonTitles to ""
    repeat with candidate in everything
        set elementRole to ""
        try
            set elementRole to role of candidate
        end try
        set roleNames to roleNames & elementRole & linefeed
        if elementRole is "AXMenuButton" or elementRole is "AXPopUpButton" or elementRole is "AXComboBox" then
            set titleText to ""
            try
                set titleText to title of candidate
            end try
            if titleText is missing value then set titleText to ""
            set buttonTitles to buttonTitles & elementRole & " '" & titleText & "'; "
            if {{{titles}}} contains titleText then
                {take_focus}
                set {{pointX, pointY}} to position of candidate
                set {{sizeW, sizeH}} to size of candidate
                return "found" & linefeed & ((pointX + sizeW / 2) as text) & linefeed & ((pointY + sizeH / 2) as text) & linefeed & titleText
            end if
        end if
    end repeat
    return "missing" & linefeed & buttonTitles & linefeed & roleNames
end tell
""", timeout=180)
    fields = out.split("\n")
    if fields[0] == "found" and len(fields) >= 4:
        title = fields[3]
        language = next((code for code, name in LANGUAGE_PICKER_TITLES.items() if name == title), "?")
        return {"x": float(fields[1].replace(",", ".")), "y": float(fields[2].replace(",", ".")),
                "value": f"{language} ({title})"}
    counts = {}
    for role in fields[2:]:
        if role:
            counts[role] = counts.get(role, 0) + 1
    roles = ", ".join(f"{role} {n}" for role, n in sorted(counts.items()))
    buttons = fields[1] if len(fields) > 1 and fields[1] else "none"
    return {"missing": f"{roles}; buttons: {buttons}"}


def press(report, *codes):
    for code in codes:
        if report.get("clicker"):
            subprocess.run([str(report["clicker"]), "key", str(code)], check=False, timeout=30)
        else:
            osascript(f'tell application "System Events" to key code {code}', timeout=15)
        time.sleep(0.8)


def switch_language(pid, report):
    """Opens the settings and moves the language picker English -> 中文 -> Deutsch.

    Returns what happened, in words, and the language the picker's title
    reports afterwards, or None when it did not change.
    """
    osascript(f"""
tell application "System Events"
    set frontmost of {process(pid)} to true
    delay 0.5
    keystroke "," using command down
end tell
""")
    time.sleep(3)
    picker = find_language_picker(pid)
    steps = []
    scroller = report.get("scroller")
    if "missing" in picker and scroller:
        # The picker is the last row of the settings, below the window's
        # bottom edge; which sign scrolls down depends on the event's
        # interpretation, so try both.
        x, y = window_point(pid, 0.75, 0.6)
        for delta in (-400, 400):
            subprocess.run([str(scroller), f"{x:.0f}", f"{y:.0f}", str(delta), "12"],
                           check=False, timeout=60)
            time.sleep(1.5)
            steps.append(f"scrolled {delta:+d} px x 12 at ({x:.0f}, {y:.0f})")
            picker = find_language_picker(pid)
            if "missing" not in picker:
                break
    if "missing" in picker:
        how = "; ".join(steps) if steps else "no scroll helper"
        return f"picker not found ({how}); seen: {picker['missing']}", None
    before = picker["value"]
    steps.append(f"found the picker in {before}")
    if report.get("clicker"):
        # A click opens its pop-up on the current entry; Down twice, Return.
        subprocess.run([str(report["clicker"]), "click", f"{picker['x']:.0f}", f"{picker['y']:.0f}"],
                       check=False, timeout=30)
        time.sleep(1)
        press(report, 125, 125, 36)
        time.sleep(2)
        after = find_language_picker(pid)
        steps.append(f"click, Down, Down, Return: {after.get('value', 'picker lost')}")
        if after.get("value") not in (None, before):
            return "; ".join(steps), after["value"].split(" ", 1)[0]
    # Focus through the accessibility API and Down twice (no pop-up).
    find_language_picker(pid, focus=True)
    time.sleep(0.5)
    press(report, 125, 125)
    time.sleep(2)
    after = find_language_picker(pid)
    steps.append(f"focus, Down, Down: {after.get('value', 'picker lost')}")
    if after.get("value") not in (None, before):
        return "; ".join(steps), after["value"].split(" ", 1)[0]
    return "; ".join(steps), None


def live_switch(report, lines, binary, data_root):
    lines.append("## A live switch from English to German\n")
    proc = launch_rowplay(binary, "en", Path(data_root) / "live")
    stages = {}
    try:
        wait_for_menu(proc.pid)
        bring_to_front(proc.pid)
        stages["1 start-up (en)"] = read_menu(proc.pid)
        outcome, language = switch_language(proc.pid, report)
        report["live_picker"] = outcome
        lines.append(f"- the switch: {outcome}")
        if not language:
            lines.append("  - the language did not change, so the stages below show no switch")
        stages[f"2 after the live switch ({language or 'no switch'})"] = read_menu(proc.pid)
        capture_open_menu(proc.pid, report["out"] / "app-menu-de-live.png", report)
        osascript('tell application "Finder" to activate')
        time.sleep(2)
        bring_to_front(proc.pid)
        stages["3 after switching to Finder and back"] = read_menu(proc.pid)
        capture_open_menu(proc.pid, report["out"] / "app-menu-de-refocused.png", report)
    except (ScriptError, subprocess.TimeoutExpired) as error:
        stages["error"] = {"error": str(error)}
    finally:
        stop(proc)
    report["live"] = stages
    first = stages.get("1 start-up (en)", {}).get("items", [])
    for stage, menu in stages.items():
        if "error" in menu:
            lines.append(f"- {stage}: {menu['error']}")
            continue
        lines.append(f"- {stage}: " + " / ".join(item["title"] for item in menu["items"]))
        if first and menu["items"] is not first:
            changed = [old["title"] for old, new in zip(first, menu["items"])
                       if old["title"] != new["title"]]
            lines.append(f"  - changed since start-up: {', '.join(changed) if changed else 'none'}")
    lines.append("")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("app", type=Path, help="the rowplay-qt.app bundle")
    parser.add_argument("--out", type=Path, required=True, help="report and capture directory")
    args = parser.parse_args()
    binary = args.app / "Contents" / "MacOS" / "rowplay-qt"
    if not binary.is_file():
        sys.exit(f"{binary} not found")
    args.out.mkdir(parents=True, exist_ok=True)

    report = {"out": args.out, "textedit": {}, "startup": {}, "live": {}}
    lines = ["# macOS application menu (#80)\n",
             f"macOS {subprocess.run(['sw_vers', '-productVersion'], capture_output=True, text=True).stdout.strip()}, "
             f"bundle `{args.app}`\n"]
    with tempfile.TemporaryDirectory(prefix="rowplay-menu-") as data_root:
        report["clicker"] = build_helper(data_root, "clicker", CLICKER_SOURCE)
        report["scroller"] = build_helper(data_root, "scroller", SCROLLER_SOURCE)
        textedit_reference(report, lines)
        rowplay_startup(report, lines, binary, data_root)
        live_switch(report, lines, binary, data_root)

    lines.append("## Captures\n")
    for name, method in report.get("captures", {}).items():
        lines.append(f"- `{name}`: menu opened by {method}")
    for name, error in report.get("capture_errors", {}).items():
        lines.append(f"- `{name}`: not captured ({error})")
    lines.append("")
    for helper in ("clicker", "scroller"):
        report[helper] = str(report[helper]) if report.get(helper) else None
    text = "\n".join(lines)
    (args.out / "report.md").write_text(text)
    report["out"] = str(report["out"])
    (args.out / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2))
    print(text)
    read_any = any("items" in menu for menu in report["startup"].values())
    return 0 if read_any else 1


if __name__ == "__main__":
    sys.exit(main())
