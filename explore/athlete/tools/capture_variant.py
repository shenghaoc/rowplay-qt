#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Capture one athlete variant natively, in a throwaway worktree.

Exploration tool. It never edits the branch it lives on: it applies a
variant (see `variants.py`) to the tracked files of a separate worktree,
instruments the gate walk the way `tools/blender/capture_athlete.py` does,
builds, captures, optionally measures GPU time, and restores the worktree.

    python3 explore/athlete/tools/capture_variant.py --worktree XA \
        --variant baseline --output explore/athlete/captures/NAME

The material audit of `capture_athlete.py` is left out on purpose: it
requires PrincipledMaterial properties, and variants may use
CustomMaterial. Joint, camera and rig transforms are recorded the same way
(`contactDump`), so `athlete_skin.py`-style measurements still apply.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import variants  # noqa: E402

# Phase samples: the same steps as tools/blender/capture_contact.py SAMPLES.
SAMPLES = {
    1001: [('row-catch', 0), ('row-middrive', 380), ('row-finish', 760),
           ('row-halfslide', 1380)],
    1003: [('ski-approach', 1900), ('ski-plant', 0), ('ski-pull', 300),
           ('ski-release', 540), ('ski-recovery', 1100)],
    1004: [('bike-top', 0), ('bike-quarter', 500)],
}
SELECTIONS = {
    'all': None,
    'look': {'row-catch', 'row-finish', 'ski-plant', 'bike-top'},
    'deform': {'row-catch', 'row-middrive', 'row-finish', 'row-halfslide', 'ski-plant',
               'ski-release', 'bike-quarter'},
    'one': {'row-finish'},
}
VIEWS = {
    'all': ['upper', 'lower', 'face', 'left', 'right'],
    'look': ['upper', 'face', 'front'],
    'deform': ['upper', 'lower', 'left', 'right'],
    'closeup': ['elbow', 'knee', 'shoulder'],
    'faces': ['face', 'front'],
    'none': [],
}

VIEW_FUNCTION = r'''
    // Exploration capture views (temporary instrument, never shipped).
    function exploreView(view) {
        hud.visible = false
        if (view === "left" || view === "right") { contactView(view); return }
        if (view === "elbow" || view === "knee" || view === "shoulder") { exploreCloseup(view); return }
        var index = view === "face" ? 4 : view === "lower" ? 0 : 2
        var target = jointNodes[index].mapPositionToScene(Qt.vector3d(0, 0, 0))
        var offset = view === "face" ? Qt.vector3d(.12, .10, .56)
                   : view === "lower" ? Qt.vector3d(.85, .35, 1.10)
                   : view === "front" ? Qt.vector3d(0, .10, 2.60)
                   : view === "side" ? Qt.vector3d(2.60, .10, 0)
                   : view === "back" ? Qt.vector3d(-.6, .35, -2.2)
                   : Qt.vector3d(.90, .30, 1.10)
        camera.position = target.plus(rigGroup.mapDirectionToScene(offset))
        camera.lookAt(target); camera.fieldOfView = 45
    }
    // Close-ups of the left elbow, knee and shoulder. The elbow and knee
    // camera looks along the normal of the bend plane (the crease shows in
    // profile), tilted outward; the joint nodes alone place it, so every
    // variant of one frame gets the same camera.
    function exploreCloseup(view) {
        function at(i) { return jointNodes[i].mapPositionToScene(Qt.vector3d(0, 0, 0)) }
        var out = rigGroup.mapDirectionToScene(Qt.vector3d(-1, 0, 0)).normalized()
        var up = rigGroup.mapDirectionToScene(Qt.vector3d(0, 1, 0)).normalized()
        var forward = rigGroup.mapDirectionToScene(Qt.vector3d(0, 0, 1)).normalized()
        var b, dir, distance
        if (view === "shoulder") {
            b = at(6)
            dir = out.plus(forward.times(.5)).plus(up.times(.45)).normalized()
            distance = .45
        } else {
            var i = view === "elbow" ? 6 : 13
            var a = at(i); b = at(i + 1); var c = at(i + 2)
            var u = a.minus(b), v = c.minus(b)
            var n = u.crossProduct(v)
            if (n.length() < .15 * u.length() * v.length()) n = out
            n = n.normalized()
            if (n.dotProduct(out.plus(up)) < 0) n = n.times(-1)
            dir = n.plus(out.times(.35)).normalized()
            distance = view === "elbow" ? .45 : .60
        }
        camera.position = b.plus(dir.times(distance))
        camera.lookAt(b); camera.fieldOfView = 45
    }
    // GPU/CPU frame timing while the replay plays (QSG_RHI_PROFILE=1).
    property bool exploreBenching: false
    property var exploreGpu: []
    property var exploreRender: []
    property var explorePrepare: []
    property var exploreSync: []
    property int exploreWarm: 0
    property string exploreLabel: ""
    function exploreBenchStart(label, closeView) {
        exploreLabel = label; exploreGpu = []; exploreRender = []; explorePrepare = []
        exploreSync = []; exploreWarm = 60; exploreBenching = true
        scene.renderStats.extendedDataCollectionEnabled = true
    }
    function exploreBenchStop() {
        exploreBenching = false
        function q(a, p) { var s = a.slice().sort(function(x, y) { return x - y });
                           return s.length ? s[Math.min(s.length - 1, Math.floor(s.length * p))] : -1 }
        console.log("EXPLORE_BENCH " + JSON.stringify({label: exploreLabel, n: exploreGpu.length,
            gpu: {p50: q(exploreGpu, .5), p05: q(exploreGpu, .05), p95: q(exploreGpu, .95)},
            render: {p50: q(exploreRender, .5), p95: q(exploreRender, .95)},
            prepare: {p50: q(explorePrepare, .5), p95: q(explorePrepare, .95)},
            sync: {p50: q(exploreSync, .5), p95: q(exploreSync, .95)},
            drawCalls: scene.renderStats.drawCallCount, vertices: scene.renderStats.drawVertexCount,
            passes: scene.renderStats.renderPassCount, meshBytes: scene.renderStats.meshDataSize,
            api: scene.renderStats.graphicsAPIName, tier: Replay.effectiveQuality,
            viewport: [scene.width, scene.height], dpr: scene.Screen.devicePixelRatio}))
    }
    FrameAnimation {
        running: replayRoot.exploreBenching
        onTriggered: {
            if (replayRoot.exploreWarm > 0) { replayRoot.exploreWarm -= 1; return }
            var rs = scene.renderStats
            if (rs.lastCompletedGpuTime > 0) replayRoot.exploreGpu.push(rs.lastCompletedGpuTime)
            replayRoot.exploreRender.push(rs.renderTime)
            replayRoot.explorePrepare.push(rs.renderPrepareTime)
            replayRoot.exploreSync.push(rs.syncTime)
        }
    }
'''


def sha(data):
    return hashlib.sha256(data).hexdigest()


def git(worktree, *args):
    return subprocess.check_output(['git', '-C', str(worktree), *args])


def capture_cases(scheme, tier, selection, views, bench):
    cases, expected, step = [], [], 300
    scene = 'detailColumn.children[3]'

    def add(action):
        nonlocal step
        cases.append(f'case {step}: {action}; break')
        step += 1
    # A material variant swaps the athlete's roles once, before the first load.
    add(f'if (typeof {scene}.exploreApply === "function") {scene}.exploreApply()')
    chosen = SELECTIONS[selection]
    for workout, samples in SAMPLES.items():
        picked = [(n, c) for n, c in samples if chosen is None or n in chosen]
        if not picked and not bench:
            continue
        add(f'Replay.loadWorkout({workout}); Replay.loadGhost(-1); '
            f'Replay.setQualityIndex({tier}); Replay.setSchemeDark({str(scheme == "dark").lower()})')
        for name, cycle in picked:
            add(f'Replay.setGuardCycleStep({cycle}); root.grabSettledScene("{name}-chase")')
            expected.append(name + '-chase')
            for view in views:
                capture = name + '-' + view
                add(f'{scene}.contactMask(false); {scene}.exploreView("{view}"); '
                    f'root.grabSettledScene("{capture}")')
                expected.append(capture)
                if view in ('left', 'right'):
                    add(f'{scene}.contactMask(true); root.grabSettledScene("{capture}-mask")')
                    expected.append(capture + '-mask')
                    add(f'{scene}.contactMask(false)')
        if bench:
            sport = {1001: 'row', 1003: 'ski', 1004: 'bike'}[workout]
            for view in ('chase', 'upper'):
                add('Replay.setGuardCycleStep(-1); Replay.seek(0.2)')
                add(f'Replay.play(); {scene}.exploreBenchStart("{sport}-{view}")')
                if view != 'chase':
                    add(f'{scene}.exploreView("{view}")')
                for _ in range(bench):
                    add('/* bench hold */ 0')
                add(f'{scene}.exploreBenchStop(); Replay.pause()')
    add('Qt.quit()')
    return cases, expected


def instrument(worktree):
    sys.path.insert(0, str(worktree / 'tools/blender'))
    from capture import replace_once, continue_past_the_walk  # noqa: E402
    from capture_contact import DIAGNOSTIC  # noqa: E402
    return replace_once, continue_past_the_walk, DIAGNOSTIC


def build(worktree, out):
    metadata = json.loads(subprocess.check_output(
        ['cargo', 'metadata', '--format-version=1', '--no-deps'], cwd=worktree))
    package = next(p for p in metadata['packages']
                   if Path(p['manifest_path']).resolve() == (worktree / 'crates/rowplay-app/Cargo.toml').resolve())
    command = ['cargo', 'build', '--locked', '-p', package['id'], '--message-format=json-render-diagnostics']
    log = out / 'cargo-build.jsonl'
    with log.open('w') as output:
        subprocess.run(command, cwd=worktree, stdout=output, check=True)
    messages = [json.loads(line) for line in log.read_text().splitlines()]
    exe = [m['executable'] for m in messages if m.get('reason') == 'compiler-artifact'
           and m.get('package_id') == package['id'] and m.get('executable')
           and m['target']['name'] == 'rowplay-app' and m['target']['kind'] == ['bin']]
    outs = [m['out_dir'] for m in messages if m.get('reason') == 'build-script-executed'
            and m.get('package_id') == package['id']]
    if len(exe) != 1 or len(outs) != 1:
        raise ValueError('expected one executable and one OUT_DIR')
    return Path(exe[0]), Path(outs[0])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--worktree', type=Path, required=True)
    parser.add_argument('--variant', required=True, choices=sorted(variants.VARIANTS))
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--scheme', choices=['light', 'dark'], default='light')
    parser.add_argument('--tier', choices=['low', 'medium', 'high', 'ultra'], default='medium')
    parser.add_argument('--selection', choices=sorted(SELECTIONS), default='look')
    parser.add_argument('--views', choices=sorted(VIEWS), default=None)
    parser.add_argument('--bench', type=int, default=0,
                        help='gate steps (300 ms each) to hold per timing run; 0 = no timing')
    parser.add_argument('--keep-ppm', action='store_true')
    args = parser.parse_args()
    worktree = args.worktree.resolve()
    if git(worktree, 'status', '--porcelain').strip():
        raise SystemExit('the variant worktree must start clean')
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=False)
    tier = ['low', 'medium', 'high', 'ultra'].index(args.tier)
    views = VIEWS[args.views] if args.views else VIEWS.get(args.selection, VIEWS['look'])
    cases, expected = capture_cases(args.scheme, tier, args.selection, views, args.bench)
    replace_once, continue_past_the_walk, diagnostic = instrument(worktree)
    main_path = worktree / 'qml/RowPlay/Main.qml'
    scene_path = worktree / 'qml/RowPlay/Replay/ReplayScene.qml'
    manifest = {'schema': 'rowplay.explore.athlete.variant.v1', 'variant': args.variant,
                'worktree_head': git(worktree, 'rev-parse', 'HEAD').decode().strip(),
                'scheme': args.scheme, 'tier': args.tier, 'selection': args.selection,
                'views': views, 'bench_steps': args.bench, 'expected': expected,
                'platform': os.environ.get('QT_QPA_PLATFORM'),
                'renderer': os.environ.get('QSG_RHI_BACKEND'),
                'qt': subprocess.check_output(['qmake', '-query', 'QT_VERSION'], text=True).strip()}
    try:
        manifest['variant_record'] = variants.VARIANTS[args.variant](worktree)
        main_qml = main_path.read_text()
        main_qml = replace_once(main_qml, '            case 53: Replay.loadWorkout(1001); break     // rower demo workout',
                                '            case 53: Replay.pause(); Replay.loadGhost(-1); root.gateStep = 299; break')
        main_qml = continue_past_the_walk(main_qml)
        main_qml = replace_once(main_qml, '            switch (root.gateStep) {',
                                '            switch (root.gateStep) {\n' + '\n'.join(cases))
        anchor = '            result.saveToFile(Settings.screenshotDir + "/" + name + ".ppm")'
        main_qml = replace_once(main_qml, anchor, anchor +
                                '\n            if (root.gateStep >= 300) detailColumn.children[3].contactDump(name)'
                                '\n            if (root.gateStep >= 300 && typeof detailColumn.children[3].exploreAfterGrab === "function")'
                                ' detailColumn.children[3].exploreAfterGrab(name)')
        scene = scene_path.read_text()
        scene = replace_once(scene, '    // ---- applyFrame (the per-tick frame-bundle reader) ----',
                             diagnostic + VIEW_FUNCTION + '\n    // ---- applyFrame (the per-tick frame-bundle reader) ----')
        anchor = '        PerspectiveCamera { id: camera; clipNear: 0.1; clipFar: 1000 }'
        scene = replace_once(scene, anchor, '        DefaultMaterial { id: contactMaskMaterial; lighting: DefaultMaterial.NoLighting; '
                             'diffuseColor: "#ff00ff"; vertexColorsEnabled: false }\n' + anchor)
        main_path.write_text(main_qml)
        scene_path.write_text(scene)
        manifest['patch'] = git(worktree, 'diff', '--stat').decode()
        (out / 'variant.diff').write_bytes(git(worktree, 'diff'))
        exe, out_dir = build(worktree, out)
        manifest['executable'] = str(exe)
        manifest['generated_athlete_qml_sha256'] = sha((out_dir / 'replay-balsam/athlete/Rowplay_athlete.qml').read_bytes())
        (out / 'Rowplay_athlete.qml').write_bytes((out_dir / 'replay-balsam/athlete/Rowplay_athlete.qml').read_bytes())
        (out / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
        env = dict(os.environ, ROWPLAY_SMOKE_GATE='1', ROWPLAY_SYNC_MOCK='1', ROWPLAY_GATE_PROFILE='full',
                   ROWPLAY_FORCE_COLOR_SCHEME=args.scheme, ROWPLAY_SMOKE_SCREENSHOT_DIR=str(out),
                   ROWPLAY_DATA_DIR=str(out / 'data'), QT_MESSAGE_PATTERN='[%{time process}] %{message}')
        if args.bench:
            env['QSG_RHI_PROFILE'] = '1'
        with (out / 'gate.log').open('w') as log:
            subprocess.run([str(exe)], cwd=worktree, env=env, stdout=log, stderr=subprocess.STDOUT,
                           check=True, timeout=1800)
        log = (out / 'gate.log').read_text()
        frames = [json.loads(line.split('CONTACT_FRAME ', 1)[1]) for line in log.splitlines()
                  if 'CONTACT_FRAME ' in line]
        if [f['name'] for f in frames] != expected:
            raise ValueError('missing/duplicate/out-of-order capture')
        (out / 'frames.json').write_text(json.dumps(frames) + '\n')
        bench = [json.loads(line.split('EXPLORE_BENCH ', 1)[1]) for line in log.splitlines()
                 if 'EXPLORE_BENCH ' in line]
        if bench:
            (out / 'bench.json').write_text(json.dumps(bench, indent=2) + '\n')
        forbidden = ['failed to load component', 'Unexpected token', 'screenshot FAILED', 'ReferenceError:',
                     'TypeError:', 'Failed to compile', 'Failed to generate shader', 'Shader compilation failed']
        problems = [text for text in forbidden if text in log]
        manifest['log_problems'] = problems
        manifest['never_settled'] = log.count('never settled')
        (out / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
        if problems:
            raise ValueError('native runtime/capture error; inspect gate.log: ' + ', '.join(problems))
    finally:
        subprocess.run(['git', '-C', str(worktree), 'checkout', '--', '.'], check=True)
        subprocess.run(['git', '-C', str(worktree), 'clean', '-fdq', '--', 'assets', 'qml', 'crates'], check=True)
        if not args.keep_ppm:
            for ppm in out.glob('*.ppm'):
                ppm.unlink()
    print(json.dumps({'output': str(out), 'captures': len(expected),
                      'never_settled': manifest.get('never_settled')}))


if __name__ == '__main__':
    main()
