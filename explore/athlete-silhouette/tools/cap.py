#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Exploration capture harness for athlete variants (not a gate).

  build  Swaps a variant's rowplay-athlete.glb in for the committed one
         (none for `base`), builds rowplay-app in release with debug
         assertions (the gate's hooks stay), keeps the binary as
         build/bin/<name>.exe and restores the tree from git.
  run    Runs a built binary natively (Direct3D 11) through the stock
         `captures` gate profile with phase shots and close-ups: the chase
         camera at four phases per sport, the ghost loaded, plus close-ups
         and the blade twins. `--bench` runs the `quick` profile with the
         replay bench instead (600 frames per sport and tier).

    source explore/venue/env.sh   # Qt 6.12.1 first on PATH
    python -X utf8 explore/athlete-silhouette/tools/cap.py build --name base
    python -X utf8 explore/athlete-silhouette/tools/cap.py build --name build \
        --glb explore/athlete-silhouette/scratch/build/rowplay-athlete.glb
    python -X utf8 explore/athlete-silhouette/tools/cap.py run --exe base --scheme light
"""
import argparse
import ctypes
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[3]
HERE = ROOT / 'explore/athlete-silhouette'
BIN = HERE / 'build/bin'
GLB = 'assets/replay/authored/rowplay-athlete.glb'
EXE = ROOT / 'target/release/rowplay-app.exe'


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT, text=True)


def build(args):
    if git('status', '--porcelain', '--', 'qml', 'assets', 'crates').strip():
        raise SystemExit('the tree is not clean under qml/, assets/ or crates/')
    dest = ROOT / GLB
    saved = dest.read_bytes()
    try:
        if args.glb:
            shutil.copyfile(args.glb, dest)
        started = time.time()
        env = dict(os.environ)
        if args.lod:
            env['REAL_BALSAM'] = shutil.which('balsam')
            env['ROWPLAY_BALSAM'] = str(Path(__file__).with_name('balsam-lod.cmd'))
            env['BALSAM_LOD_BIAS'] = args.lod_bias or ''
        else:
            env.pop('ROWPLAY_BALSAM', None)
        subprocess.run(['cargo', 'build', '--release', '--config', 'profile.release.debug-assertions=true',
                        '-p', 'rowplay-app'], cwd=ROOT, env=env, check=True)
        BIN.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(EXE, BIN / f'{args.name}.exe')
        meta = {'name': args.name, 'glb': args.glb, 'lod': args.lod, 'lodBias': args.lod_bias, 'head': git('rev-parse', 'HEAD').strip(),
                'glbBytes': dest.stat().st_size, 'seconds': round(time.time() - started, 1)}
        (BIN / f'{args.name}.json').write_text(json.dumps(meta, indent=1))
        print(json.dumps(meta))
    finally:
        dest.write_bytes(saved)
        if git('status', '--porcelain', '--', 'qml', 'assets', 'crates').strip():
            subprocess.run(['git', 'checkout', '--', 'qml', 'assets', 'crates'], cwd=ROOT, check=True)


def other_rowplay_windows():
    if sys.platform != 'win32':
        return []
    from ctypes import wintypes
    user32 = ctypes.windll.user32
    found = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def each(hwnd, _):
        if user32.IsWindowVisible(hwnd):
            title = ctypes.create_unicode_buffer(64)
            user32.GetWindowTextW(hwnd, title, 64)
            if title.value == 'rowplay':
                pid = wintypes.DWORD()
                user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
                found.append(pid.value)
        return True
    user32.EnumWindows(each, 0)
    return found


def screen_locked():
    """The lock screen (LogonUI) stops a native window's frames: the walk
    would stall after loading, so wait for it to go."""
    if sys.platform != 'win32':
        return False
    tasks = subprocess.run(['tasklist', '/FI', 'IMAGENAME eq LogonUI.exe'], capture_output=True, text=True).stdout
    return 'LogonUI.exe' in tasks


def run(args):
    out = Path(args.output).resolve()
    out.mkdir(parents=True, exist_ok=False)
    announced = False
    while screen_locked():
        if not announced:
            print('waiting: the screen is locked', flush=True)
            announced = True
        time.sleep(20)
    waited = 0
    while other_rowplay_windows() and waited < 3600:
        print('waiting: another rowplay window is open', flush=True)
        time.sleep(15)
        waited += 15
    env = dict(os.environ, ROWPLAY_SMOKE_GATE='1', ROWPLAY_SYNC_MOCK='1',
               ROWPLAY_FORCE_COLOR_SCHEME=args.scheme, ROWPLAY_DATA_DIR=str(out / 'data'),
               QT_QPA_PLATFORM='windows', QSG_RHI_BACKEND='d3d11', QT_FORCE_STDERR_LOGGING='1',
               QT_MESSAGE_PATTERN='[%{time process}] %{message}',
               ROWPLAY_GATE_KEYS_QML=(ROOT / 'crates/rowplay-app/tests/qml/GateKeys.qml').as_uri())
    if args.bench:
        env.update(ROWPLAY_GATE_PROFILE='quick', ROWPLAY_REPLAY_BENCH='1', QSG_NO_VSYNC='1')
    else:
        env.update(ROWPLAY_GATE_PROFILE='captures', ROWPLAY_PHASE_SHOTS='1', ROWPLAY_PHASE_CLOSEUPS='1',
                   ROWPLAY_SMOKE_SCREENSHOT_DIR=str(out))
    started = time.time()
    with (out / 'gate.log').open('w', encoding='utf-8') as log:
        proc = subprocess.Popen([str(BIN / f'{args.exe}.exe')], cwd=ROOT, env=env, stdout=log,
                                stderr=subprocess.STDOUT)
        try:
            code = proc.wait(timeout=1800)
        except subprocess.TimeoutExpired:
            proc.kill()
            code = 'timeout'
    text = (out / 'gate.log').read_text(encoding='utf-8', errors='replace')
    bench = [line.split('] ', 1)[-1] for line in text.splitlines() if 'replay bench' in line]
    result = {'exe': args.exe, 'scheme': args.scheme, 'code': code, 'seconds': round(time.time() - started, 1),
              'refused': [l for l in text.splitlines() if 'REFUSED' in l], 'bench': bench,
              'others': other_rowplay_windows()}
    (out / 'result.json').write_text(json.dumps(result, indent=1))
    for ppm in out.glob('*.ppm'):
        ppm.unlink()
    print(json.dumps(result, indent=1))


def main():
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest='cmd', required=True)
    b = sub.add_parser('build')
    b.add_argument('--name', required=True)
    b.add_argument('--glb')
    b.add_argument('--lod-bias', help='levelOfDetailBias written on the athlete Model (with --lod)')
    b.add_argument('--lod', action='store_true',
                   help='convert the athlete with balsam --generateMeshLevelsOfDetail (tools/balsam-lod.cmd)')
    r = sub.add_parser('run')
    r.add_argument('--exe', required=True)
    r.add_argument('--output', required=True)
    r.add_argument('--scheme', choices=('light', 'dark'), default='light')
    r.add_argument('--bench', action='store_true')
    args = parser.parse_args()
    build(args) if args.cmd == 'build' else run(args)


if __name__ == '__main__':
    main()
