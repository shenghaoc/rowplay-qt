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
   Preferences chord (Cmd+,), move the language picker to Deutsch with the
   keyboard (as a person would), read the menu, then switch to Finder and
   back and read it again. Qt retitles the application menu when the
   focus window changes (`QCocoaMenuBar::updateMenuBarImmediately`) and an
   item when it is synced; this shows which titles follow a switch.

The terminal or runner needs Accessibility (System Events UI scripting) and
Screen Recording (screencapture) permission; GitHub's macOS images grant
both. Informational: it reports what it saw and exits 1 only when it could
not read a menu at all.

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
# The picker's accessible name in English (Tr.t("lang.switch")).
LANGUAGE_PICKER = "Switch language"
# The menu bar's top-left corner: the Apple menu, the application menu and
# its open menu, in points.
CAPTURE_REGION = "0,0,720,420"


class ScriptError(RuntimeError):
    pass


def osascript(script, timeout=60):
    env = dict(os.environ, LANG="en_US.UTF-8")
    result = subprocess.run(
        ["osascript", "-"], input=script, capture_output=True, text=True,
        timeout=timeout, env=env,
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
        try
            set shortcut to value of attribute "AXMenuItemCmdChar" of menuEntry
            if shortcut is missing value then set shortcut to ""
        end try
        set out to out & itemName & tab & shortcut & linefeed
    end repeat
    return out
end tell
""")
    lines = out.split("\n")
    items = []
    for line in lines[1:]:
        if not line:
            continue
        name, _, key = line.partition("\t")
        if name != "-":
            items.append({"title": name, "key": key})
    return {"menu": lines[0], "items": items}


def settings_title(menu):
    return next((item["title"] for item in menu["items"] if item["key"] == ","), None)


def capture_open_menu(pid, path):
    """Opens the application menu, captures the corner of the screen, closes it."""
    bring_to_front(pid)
    osascript(f"""
tell application "System Events"
    ignoring application responses
        click menu bar item 2 of menu bar 1 of {process(pid)}
    end ignoring
end tell
""")
    time.sleep(1.5)
    subprocess.run(["screencapture", "-x", f"-R{CAPTURE_REGION}", str(path)], check=False)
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
                capture_open_menu(proc.pid, report["out"] / "textedit-menu-de.png")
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
                capture_open_menu(proc.pid, report["out"] / f"app-menu-{language}.png")
        except (ScriptError, subprocess.TimeoutExpired) as error:
            menu = {"error": str(error)}
        finally:
            stop(proc)
        report["startup"][language] = menu
        if "error" in menu:
            lines.append(f"- {language}: could not read the menu: {menu['error']}")
            continue
        titles = " / ".join(f"{item['title']}" + (f" (Cmd+{item['key']})" if item["key"] else "")
                            for item in menu["items"])
        ours = settings_title(menu)
        reference = report["textedit"].get(language, {})
        apple = settings_title(reference) if "items" in reference else None
        verdict = "matches TextEdit" if ours == apple else f"TextEdit says `{apple}`"
        lines.append(f"- {language}: {titles}")
        lines.append(f"  - Settings item: `{ours}` ({codepoints(ours)}): {verdict}")
    lines.append("")


def live_switch(report, lines, binary, data_root):
    lines.append("## A live switch from English to German\n")
    proc = launch_rowplay(binary, "en", Path(data_root) / "live")
    stages = {}
    try:
        wait_for_menu(proc.pid)
        bring_to_front(proc.pid)
        stages["1 start-up (en)"] = read_menu(proc.pid)
        # Cmd+, opens the settings (the Preferences item's key equivalent);
        # the picker takes keyboard focus through the accessibility API and
        # two Down presses move it en -> zh -> de, each a live switch.
        picker = osascript(f"""
tell application "System Events"
    set p to {process(pid=proc.pid)}
    set frontmost of p to true
    delay 0.5
    keystroke "," using command down
    delay 2
    set picker to missing value
    repeat with candidate in (entire contents of window 1 of p)
        set label to ""
        try
            set label to description of candidate
        end try
        if label is not "{LANGUAGE_PICKER}" then
            try
                set label to title of candidate
            end try
        end if
        if label is "{LANGUAGE_PICKER}" then
            set picker to candidate
            exit repeat
        end if
    end repeat
    if picker is missing value then return "not found"
    set value of attribute "AXFocused" of picker to true
    delay 0.5
    key code 125
    delay 1.5
    key code 125
    delay 2
    set shown to ""
    try
        set shown to value of picker
    end try
    if shown is missing value then set shown to ""
    return "picker: " & shown
end tell
""", timeout=180)
        report["live_picker"] = picker
        lines.append(f"- language picker after two Down presses: {picker}")
        stages["2 after the live switch (de)"] = read_menu(proc.pid)
        capture_open_menu(proc.pid, report["out"] / "app-menu-de-live.png")
        osascript('tell application "Finder" to activate')
        time.sleep(2)
        bring_to_front(proc.pid)
        stages["3 after switching to Finder and back"] = read_menu(proc.pid)
        capture_open_menu(proc.pid, report["out"] / "app-menu-de-refocused.png")
    except (ScriptError, subprocess.TimeoutExpired) as error:
        stages["error"] = {"error": str(error)}
    finally:
        stop(proc)
    report["live"] = stages
    for stage, menu in stages.items():
        if "error" in menu:
            lines.append(f"- {stage}: {menu['error']}")
        else:
            lines.append(f"- {stage}: " + " / ".join(item["title"] for item in menu["items"]))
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
        textedit_reference(report, lines)
        rowplay_startup(report, lines, binary, data_root)
        live_switch(report, lines, binary, data_root)

    text = "\n".join(lines)
    (args.out / "report.md").write_text(text)
    report["out"] = str(report["out"])
    (args.out / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2))
    print(text)
    read_any = any("items" in menu for menu in report["startup"].values())
    return 0 if read_any else 1


if __name__ == "__main__":
    sys.exit(main())
