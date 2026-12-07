#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Capture the athlete with the native palette instrument.

Uses the settled-frame capture, the transform recorder (`capture_contact.py`)
and a material-state inventory, with a current-Cargo artifact selector and
eight-role validation. Run alone: it temporarily instruments two QML files and
restores both in finally. Capture tooling and inputs must first be committed.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess

from capture import FIRST_CAPTURE_STEP, ROOT, continue_past_the_walk, replace_once
from capture_contact import DIAGNOSTIC, SAMPLES
from athlete_evidence import (git, sha, verify_instrument, INSTRUMENTS, INPUTS,
                              SCALAR_FIELDS, MAP_FIELDS, TEXTURE_FIELDS)
from export_athlete import ROLES, read_glb


def instrument_record():
    if git(ROOT, 'status', '--porcelain').strip():
        raise ValueError('commit instruments/inputs and keep the worktree clean before capture')
    commit = git(ROOT, 'rev-parse', 'HEAD').decode().strip()
    result = {'commit': commit, 'instruments': {}}
    for path in INSTRUMENTS + INPUTS:
        if (ROOT/path).read_bytes() != git(ROOT, 'show', f'{commit}:{path}'):
            raise ValueError('uncommitted capture input: '+path)
        if path in INSTRUMENTS:
            result['instruments'][path] = sha((ROOT/path).read_bytes())
    verify_instrument(result, INSTRUMENTS)
    return result


def cargo_artifacts(messages, package_id, target, root=ROOT):
    """Resolve this invocation only; never glob a stale target directory."""
    executables = [m['executable'] for m in messages if m.get('reason') == 'compiler-artifact'
                   and m.get('package_id') == package_id and m.get('target') == target and m.get('executable')]
    outputs = [m['out_dir'] for m in messages if m.get('reason') == 'build-script-executed'
               and m.get('package_id') == package_id]
    if len(executables) != 1 or len(outputs) != 1:
        raise ValueError('expected exactly one current executable and OUT_DIR')
    executable = (root/executables[0]).resolve()
    out = (root/outputs[0]).resolve()
    qml = out/'replay-balsam/athlete/Rowplay_athlete.qml'
    meshes = sorted((out/'replay-balsam/athlete/meshes').glob('*.mesh'))
    if len(meshes) != 1 or meshes[0].name != 'rowplayAthlete_mesh.mesh':
        raise ValueError('unexpected current athlete mesh inventory')
    files = {'executable': executable, 'generated_qml': qml, 'athlete_mesh': meshes[0],
             'runtime_athlete': out/'replay_athlete.json'}
    if any(not p.is_file() for p in files.values()):
        raise ValueError('missing current Cargo artifact')
    text = qml.read_text(encoding='utf-8')
    if 'objectName: "rowplayAthlete"' not in text or text.count('required property color') != 8:
        raise ValueError('generated component is not the static athlete material contract')
    return {'package_id': package_id, 'out_dir': str(out), **{k: str(p) for k,p in files.items()},
            'sha256': {k: sha(p.read_bytes()) for k,p in files.items()}}


def build_capture(out):
    metadata = json.loads(subprocess.check_output(['cargo', 'metadata', '--format-version=1', '--no-deps'], cwd=ROOT))
    packages = [p for p in metadata['packages'] if Path(p['manifest_path']).resolve() == ROOT/'crates/rowplay-app/Cargo.toml']
    if len(packages) != 1:
        raise ValueError('ambiguous application package')
    package = packages[0]
    targets = [t for t in package['targets'] if t['kind'] == ['bin'] and t['name'] == 'rowplay-app']
    if len(targets) != 1:
        raise ValueError('ambiguous application target')
    command = ['cargo', 'build', '--locked', '-p', package['id'],
               '--message-format=json-render-diagnostics']
    log = out/'cargo-build.jsonl'
    with log.open('w', encoding='utf-8', newline='\n') as output:
        subprocess.run(command, cwd=ROOT, stdout=output, check=True)
    messages = [json.loads(line) for line in log.read_text(encoding='utf-8').splitlines()]
    if not any(m.get('reason') == 'build-finished' and m.get('success') is True for m in messages):
        raise ValueError('Cargo did not confirm successful completion')
    result = cargo_artifacts(messages, package['id'], targets[0])
    result.update(command=command, messages_sha256=sha(log.read_bytes()),
                  target_dir_env=os.environ.get('CARGO_TARGET_DIR'))
    return result


# Every material of every athlete node, with its complete audited state.
MATERIAL_RECORDER = r'''
    property var auditIdentities: []
    property var auditScalarFields: __SCALAR_FIELDS__
    property var auditMapFields: __MAP_FIELDS__
    property var auditTextureFields: __TEXTURE_FIELDS__
    function auditIdentity(object, kind) {
        for (var i=0; i<auditIdentities.length; ++i)
            if (auditIdentities[i].object === object) return auditIdentities[i].identity
        var identity=kind+":"+auditIdentities.length
        auditIdentities.push({object:object, identity:identity})
        return identity
    }
    function auditTexture(texture) {
        if (!texture) return null
        var value={identity:auditIdentity(texture,"texture"), source:texture.source.toString(),
            sourceItem:!!texture.sourceItem, textureData:!!texture.textureData}
        for (var i=0; i<auditTextureFields.length; ++i) {
            var key=auditTextureFields[i]
            if (texture[key] === undefined) throw new Error("missing audited texture property "+key)
            value[key]=texture[key]
        }
        return value
    }
    function auditMaterialState(m) {
        var state={baseColor:m.baseColor.toString(),
            emissiveFactor:[m.emissiveFactor.x,m.emissiveFactor.y,m.emissiveFactor.z]}
        for (var i=0; i<auditScalarFields.length; ++i) {
            var key=auditScalarFields[i]
            if (m[key] === undefined) throw new Error("missing audited material property "+key)
            state[key]=m[key]
        }
        for (var j=0; j<auditMapFields.length; ++j) {
            if (m[auditMapFields[j]] === undefined) throw new Error("missing audited map property "+auditMapFields[j])
            state[auditMapFields[j]]=auditTexture(m[auditMapFields[j]])
        }
        return {identity:auditIdentity(m,"material"),objectName:m.objectName,state:state}
    }
    function auditEntries() {
        var result=[]
        function visit(n, path) {
            if (n.materials !== undefined)
                result.push({node:n,path:path,materials:Array.prototype.slice.call(n.materials)})
            var ch=n.children
            for (var i=0; ch && i<ch.length; ++i) visit(ch[i],path+"/"+i)
        }
        visit(athlete,"athlete")
        return result
    }
    function auditSnapshot() {
        var entries=auditEntries(), result=[]
        for (var i=0; i<entries.length; ++i) {
            var e=entries[i], materials=[]
            for (var j=0; j<e.materials.length; ++j) materials.push(auditMaterialState(e.materials[j]))
            result.push({node:e.path,objectName:e.node.objectName,materialCount:materials.length,materials:materials})
        }
        return result
    }
    function athleteView(view) {
        hud.visible=false
        if (view === "left" || view === "right") { contactView(view); return }
        var index=view === "face" ? 4 : view === "lower" ? 0 : 2
        var target=jointNodes[index].mapPositionToScene(Qt.vector3d(0,0,0))
        var offset=view === "face" ? Qt.vector3d(.12,.10,.56)
                  : view === "lower" ? Qt.vector3d(.85,.35,1.10)
                  : view === "front" ? Qt.vector3d(0,.10,2.60)
                  : view === "side" ? Qt.vector3d(2.60,.10,0) : Qt.vector3d(.90,.30,1.10)
        camera.position=target.plus(rigGroup.mapDirectionToScene(offset))
        camera.lookAt(target); camera.fieldOfView=45
    }
    function athleteDump(name) {
        console.log("ATHLETE_MATERIALS " + JSON.stringify({name:name,
            materials:name.endsWith("-mask") ? [] : auditSnapshot(),
            schemeDark:Replay.schemeDark, tier:Replay.effectiveQuality,
            keyBrightness:keyLight.brightness, probeExposure:scene.environment.probeExposure,
            probe:skyProbe.source.toString(),
            enums:{opaque:PrincipledMaterial.Opaque, back:Material.BackFaceCulling}}))
    }
'''
MATERIAL_RECORDER = (MATERIAL_RECORDER.replace('__SCALAR_FIELDS__', json.dumps(SCALAR_FIELDS))
                     .replace('__MAP_FIELDS__', json.dumps(MAP_FIELDS))
                     .replace('__TEXTURE_FIELDS__', json.dumps(TEXTURE_FIELDS)))


VIEWS = ['upper', 'lower', 'face', 'left', 'right']
# The SkiErg's plant and release, whole-body views first.
PLANT_RELEASE = ('ski-plant', 'ski-release')
PLANT_RELEASE_VIEWS = ['front', 'side', 'left', 'right']


def capture_cases(scheme, tier, selection):
    cases, expected, step = [], [], FIRST_CAPTURE_STEP
    def add(action):
        nonlocal step
        cases.append(f'case {step}: {action}; break')
        step += 1
    scene = 'detailColumn.children[3]'
    for workout, samples in SAMPLES.items():
        add(f'Replay.loadWorkout({workout}); Replay.loadGhost(-1); Replay.setQualityIndex({tier}); Replay.setSchemeDark({str(scheme == "dark").lower()})')
        for name, cycle in samples:
            if selection == 'stressed' and name not in ('row-catch', 'ski-release', 'bike-quarter'):
                continue
            if selection == 'ski' and not name.startswith('ski-'):
                continue
            if selection == 'plant-release' and name not in PLANT_RELEASE:
                continue
            views = PLANT_RELEASE_VIEWS if selection == 'plant-release' else VIEWS
            add(f'Replay.setGuardCycleStep({cycle}); root.grabSettledScene("{name}-chase")')
            expected.append(name+'-chase')
            for view in views:
                capture=name+'-'+view
                add(f'{scene}.contactMask(false); {scene}.athleteView("{view}"); root.grabSettledScene("{capture}")')
                expected.append(capture)
                if view in ('left','right'):
                    add(f'{scene}.contactMask(true); root.grabSettledScene("{capture}-mask")')
                    expected.append(capture+'-mask')
                    add(f'{scene}.contactMask(false)')
    add('Qt.quit()')
    return cases, expected


def refused_grabs(returncode, log):
    """The gate's capture check (issue #102) refuses a flat grab and the app
    then exits with status 3. A contact mask is flat by design; any other
    refusal, and any other status, fails the capture."""
    refused = [line.split('REFUSED ', 1)[1].split(':', 1)[0]
               for line in log.splitlines() if 'gate capture REFUSED ' in line]
    unexpected = [name for name in refused if not name.endswith('-mask')]
    if unexpected or returncode not in ((3,) if refused else (0,)):
        raise ValueError(f'capture run failed (status {returncode}); refused: {refused}; inspect gate.log')
    return refused


def material_parameters(glb):
    """The athlete's authored metalness and roughness per role, from its GLB
    (glTF's defaults are 1 for both)."""
    result = {}
    for material in glb['materials']:
        pbr = material.get('pbrMetallicRoughness', {})
        result[material['name']] = {'metalness': pbr.get('metallicFactor', 1.0),
                                    'roughness': pbr.get('roughnessFactor', 1.0)}
    return result


def validate_materials(records, expected, scheme, tier):
    """Every captured athlete material keeps its role, its authored PBR values
    (`expected`, from `material_parameters`) and no unreviewed feature."""
    checked = []
    for record in records:
        if record['schemeDark'] != (scheme == 'dark') or record['tier'] != tier:
            raise ValueError('scheme/tier drift: '+record['name'])
        if record['name'].endswith('-mask'):
            continue
        entries = record['materials']
        if len(entries) != 1 or entries[0]['objectName'] != 'rowplayAthlete' or entries[0]['materialCount'] != 8:
            raise ValueError('unexpected visible athlete material inventory')
        materials = entries[0]['materials']
        if [m['objectName'] for m in materials] != list(ROLES):
            raise ValueError('material primitive order/roles drift')
        if len({m['identity'] for m in materials}) != 8:
            raise ValueError('material roles share an object')
        for m in materials:
            state, spec = m['state'], expected[m['objectName']]
            for key in ['metalness','roughness']:
                if abs(state[key]-spec[key]) > 1e-6:
                    raise ValueError(m['objectName']+' '+key+' differs from saved source')
            if not state['vertexColorsEnabled'] or state['alphaMode'] != record['enums']['opaque'] or state['opacity'] != 1:
                raise ValueError('albedo/opacity drift')
            if state['cullMode'] != record['enums']['back']:
                raise ValueError('closed surface culling drift')
            if any(state[key] is not None for key in MAP_FIELDS):
                raise ValueError('unapproved material texture dependency')
            for key in ['clearcoatAmount','heightAmount','transmissionFactor','thicknessFactor']:
                if state[key] != 0:
                    raise ValueError('unexpected material feature: '+key)
            if state['emissiveFactor'] != [0,0,0]:
                raise ValueError('unexpected material emission')
        checked.append(record['name'])
    return {'captures': checked, 'roles': list(ROLES), 'productionMaterialStateVerified': True}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--scheme', choices=['light','dark'], default='light')
    parser.add_argument('--tier', choices=['medium','high'], default='medium')
    parser.add_argument('--selection', choices=['all','stressed','ski','plant-release'], default='all')
    args = parser.parse_args()
    tooling = instrument_record()
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=False)
    tier = 1 if args.tier == 'medium' else 2
    cases, expected = capture_cases(args.scheme, tier, args.selection)
    paths = [ROOT/'qml/RowPlay/Main.qml', ROOT/'qml/RowPlay/Replay/ReplayScene.qml']
    originals = [p.read_text(encoding='utf-8') for p in paths]
    main_qml = replace_once(originals[0], '            case 53: Replay.loadWorkout(1001); break     // rower demo workout',
                            f'            case 53: Replay.pause(); Replay.loadGhost(-1); root.gateStep = {FIRST_CAPTURE_STEP - 1}; break')
    main_qml = continue_past_the_walk(main_qml)
    main_qml = replace_once(main_qml, '            switch (root.gateStep) {',
                            '            switch (root.gateStep) {\n'+'\n'.join(cases))
    anchor = '            result.saveToFile(base + ".ppm")'
    main_qml = replace_once(main_qml, anchor, anchor+f'\n            if (root.gateStep >= {FIRST_CAPTURE_STEP}) {{ detailColumn.children[3].contactDump(name); detailColumn.children[3].athleteDump(name) }}')
    scene = replace_once(originals[1], '    // ---- applyFrame (the per-tick frame-bundle reader) ----',
                         DIAGNOSTIC+MATERIAL_RECORDER+'\n    // ---- applyFrame (the per-tick frame-bundle reader) ----')
    anchor = '        PerspectiveCamera { id: camera; clipNear: 0.1; clipFar: 1000 }'
    scene = replace_once(scene, anchor, '        DefaultMaterial { id: contactMaskMaterial; lighting: DefaultMaterial.NoLighting; diffuseColor: "#ff00ff"; vertexColorsEnabled: false }\n'+anchor)
    expected_materials = material_parameters(read_glb(ROOT/INPUTS[1])[0])
    manifest = {'schema': 'rowplay.athlete.native.v1', 'tooling': tooling,
                'inputs': {p: sha((ROOT/p).read_bytes()) for p in INPUTS},
                'instrumented_qml': {str(p.relative_to(ROOT)): sha(s.encode()) for p,s in zip(paths,[main_qml,scene])},
                'qt': subprocess.check_output(['qmake','-query','QT_VERSION'],encoding='utf-8').strip(),
                'scheme': args.scheme, 'tier': args.tier, 'samples': SAMPLES, 'expected': expected,
                'renderer': os.environ.get('QSG_RHI_BACKEND'), 'platform': os.environ.get('QT_QPA_PLATFORM'),
                'clock': 'fallback 30 spm; phase=step/2000*tau; distance=step*3 m',
                'acceptance': 'measurement capture; no automatic visual/contact acceptance claim'}
    try:
        for path, value in zip(paths, [main_qml, scene]): path.write_text(value, encoding='utf-8', newline='\n')
        artifacts = build_capture(out)
        manifest['cargo'] = artifacts
        manifest['cargo']['launched_executable'] = artifacts['executable']
        (out/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n', encoding='utf-8', newline='\n')
        env = dict(os.environ, ROWPLAY_SMOKE_GATE='1', ROWPLAY_SYNC_MOCK='1', ROWPLAY_GATE_PROFILE='full',
                   ROWPLAY_FORCE_COLOR_SCHEME=args.scheme, ROWPLAY_SMOKE_SCREENSHOT_DIR=str(out),
                   ROWPLAY_DATA_DIR=str(out/'data'), QT_MESSAGE_PATTERN='[%{time process}] %{message}')
        with (out/'gate.log').open('w', encoding='utf-8', newline='\n') as log:
            run = subprocess.run([artifacts['executable']],cwd=ROOT,env=env,stdout=log,stderr=subprocess.STDOUT,timeout=1200)
        log = (out/'gate.log').read_text(encoding='utf-8')
        refused_grabs(run.returncode, log)
        captured = {}
        for prefix, filename in [('CONTACT_FRAME ', 'frames.json'),('ATHLETE_MATERIALS ', 'materials.json')]:
            records = [json.loads(line.split(prefix,1)[1]) for line in log.splitlines() if prefix in line]
            if [r['name'] for r in records] != expected:
                raise ValueError('missing/duplicate/out-of-order capture: '+prefix)
            captured[filename] = records
            (out/filename).write_text(json.dumps(records,indent=2)+'\n', encoding='utf-8', newline='\n')
        validation = validate_materials(captured['materials.json'],expected_materials,args.scheme,tier)
        (out/'material-validation.json').write_text(json.dumps(validation,indent=2)+'\n', encoding='utf-8', newline='\n')
        forbidden = ['failed to load component','Unexpected token','screenshot FAILED','ReferenceError:','TypeError:',
                     'Failed to compile','Failed to generate shader','Shader compilation failed']
        if any(text in log for text in forbidden):
            raise ValueError('native runtime/capture error; inspect gate.log')
    finally:
        for path, text in zip(paths, originals): path.write_text(text, encoding='utf-8', newline='\n')
    verify_instrument(tooling, INSTRUMENTS)


if __name__ == '__main__':
    main()
