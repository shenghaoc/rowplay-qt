# SPDX-License-Identifier: GPL-3.0-or-later
"""Variants for `capture_variant.py`: each patches a throwaway worktree.

A variant returns a JSON-able record of what it changed. It may:
- add QML to ReplayScene.qml (materials inside the View3D, functions in the
  scene item), applied at the capture's first step by `exploreApply()`;
- copy a variant athlete GLB and its contract over the committed pair (only
  in the throwaway worktree);
- patch the exporter or the build script (only in the throwaway worktree).

Shaders are referenced by absolute file URL, so the resource bundle and
the build script stay untouched by material variants.
"""
import hashlib
import json
from pathlib import Path
import shutil

HERE = Path(__file__).resolve().parent
SHADERS = HERE / 'shaders'
EXPLORE = HERE.parent

SCENE_FN_ANCHOR = '    // ---- applyFrame (the per-tick frame-bundle reader) ----'
SCENE_MAT_ANCHOR = '        PerspectiveCamera { id: camera; clipNear: 0.1; clipFar: 1000 }'
ENV_ANCHOR = '            tonemapMode: SceneEnvironment.TonemapModeFilmic\n'

# The eight athlete materials in primitive order (the component's own ids).
ROLE_PROPS = ['skinMaterial', 'fabricMaterial', 'shortsMaterial', 'footwearMaterial',
              'hairMaterial', 'trimMaterial', 'eyeMaterial', 'faceDetailMaterial']


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def insert(path, anchor, text, after=False):
    s = path.read_text()
    if s.count(anchor) != 1:
        raise ValueError(f'anchor moved in {path.name}: {anchor[:60]}')
    s = s.replace(anchor, anchor + text if after else text + anchor)
    path.write_text(s)


def material_swap(worktree, materials, replace):
    """Declare `materials` (QML text) and swap roles at the first capture step.

    `replace` maps a role property (e.g. 'skinMaterial') to a material id.
    """
    scene = worktree / 'qml/RowPlay/Replay/ReplayScene.qml'
    insert(scene, SCENE_MAT_ANCHOR, materials)
    swaps = ', '.join(f'"{k}": {v}' for k, v in replace.items())
    fn = f'''
    function exploreApply() {{
        var swaps = {{{swaps}}}
        var order = {json.dumps(ROLE_PROPS)}
        function visit(n) {{
            if (n.objectName === "rowplayAthlete" && n.materials !== undefined) {{
                var list = []
                for (var i = 0; i < order.length; ++i)
                    list.push(swaps[order[i]] !== undefined ? swaps[order[i]] : athlete[order[i]])
                n.materials = list
                console.log("EXPLORE_APPLY swapped " + Object.keys(swaps).join(","))
            }}
            var ch = n.children
            for (var j = 0; ch && j < ch.length; ++j) visit(ch[j])
        }}
        visit(athlete)
    }}
'''
    insert(scene, SCENE_FN_ANCHOR, fn)


def shader(name):
    path = SHADERS / name
    if not path.is_file():
        raise FileNotFoundError(path)
    return path.as_uri(), sha(path)


def custom_block(mat_id, role, color_prop, frag, extra=''):
    url, _ = shader(frag)
    return f'''        CustomMaterial {{
            id: {mat_id}
            objectName: "{role}"
            shadingMode: CustomMaterial.Shaded
            property color uBaseColor: athlete.{color_prop}
            {extra}
            fragmentShader: "{url}"
        }}
'''


# ---------------------------------------------------------------- variants

def baseline(worktree):
    return {'change': 'none'}


def skin_identity(worktree):
    """Control: Qt's own Burley diffuse and default specular, in a CustomMaterial."""
    block = custom_block('exploreSkin', 'athlete-skin', 'skinColor', 'skin-identity.frag',
                         'property real uRoughness: 0.6; property real uSpecular: 1.0')
    material_swap(worktree, block, {'skinMaterial': 'exploreSkin'})
    return {'change': 'skin role -> CustomMaterial reproducing PrincipledMaterial',
            'shader_sha256': shader('skin-identity.frag')[1]}


WRAP = ('property vector3d uWrap: Qt.vector3d(0.42, 0.20, 0.14); '
        'property vector3d uBleed: Qt.vector3d(0.5, 0.85, 1.0)')


def skin_wrap_block(specular):
    return custom_block('exploreSkin', 'athlete-skin', 'skinColor', 'skin-wrap.frag',
                        f'property real uRoughness: 0.6; property real uSpecular: {specular}; ' + WRAP)


def skin_wrap(worktree, specular=1.0):
    """Wrap diffuse with a red-shifted terminator and penumbra; specular AA."""
    material_swap(worktree, skin_wrap_block(specular), {'skinMaterial': 'exploreSkin'})
    return {'change': 'skin role -> wrap-lit CustomMaterial', 'specularAmount': specular,
            'shader_sha256': shader('skin-wrap.frag')[1]}


def skin_wrap_lowspec(worktree):
    return skin_wrap(worktree, specular=0.5)


def skin_scatter(worktree):
    """Burley kept; red-weighted terminator band and penumbra; specular 0.5."""
    block = custom_block('exploreSkin', 'athlete-skin', 'skinColor', 'skin-scatter.frag',
                         'property real uRoughness: 0.6; property real uSpecular: 0.5; '
                         'property real uWrap: 0.5; '
                         'property vector3d uScatter: Qt.vector3d(0.55, 0.12, 0.04); '
                         'property vector3d uBleed: Qt.vector3d(0.5, 0.85, 1.0)')
    material_swap(worktree, block, {'skinMaterial': 'exploreSkin'})
    return {'change': 'skin role -> Burley + scatter band CustomMaterial', 'specularAmount': 0.5,
            'shader_sha256': shader('skin-scatter.frag')[1]}


def fabric_sheen(worktree):
    blocks = (custom_block('exploreFabric', 'athlete-fabric', 'fabricColor', 'fabric-sheen.frag',
                           'property real uRoughness: 0.9; property real uSheen: 0.45')
              + custom_block('exploreShorts', 'athlete-shorts', 'shortsColor', 'fabric-sheen.frag',
                             'property real uRoughness: 0.9; property real uSheen: 0.35'))
    material_swap(worktree, blocks, {'fabricMaterial': 'exploreFabric', 'shortsMaterial': 'exploreShorts'})
    return {'change': 'fabric and shorts -> sheen CustomMaterial',
            'shader_sha256': shader('fabric-sheen.frag')[1]}


def ssao(worktree, strength=55, distance=0.09, softness=40):
    scene = worktree / 'qml/RowPlay/Replay/ReplayScene.qml'
    insert(scene, ENV_ANCHOR,
           f'            aoEnabled: true; aoStrength: {strength}; aoDistance: {distance}; '
           f'aoSoftness: {softness}; aoSampleRate: 4; aoDither: true; aoBias: 0.0\n', after=True)
    return {'change': 'scene-wide SSAO', 'aoStrength': strength, 'aoDistance': distance,
            'aoSoftness': softness}


def ssao_wide(worktree):
    return ssao(worktree, strength=60, distance=0.3, softness=50)


def scatter_block():
    return custom_block('exploreSkin', 'athlete-skin', 'skinColor', 'skin-scatter.frag',
                        'property real uRoughness: 0.6; property real uSpecular: 0.5; '
                        'property real uWrap: 0.5; '
                        'property vector3d uScatter: Qt.vector3d(0.55, 0.12, 0.04); '
                        'property vector3d uBleed: Qt.vector3d(0.5, 0.85, 1.0)')


def fabric2_blocks():
    return (custom_block('exploreFabric', 'athlete-fabric', 'fabricColor', 'fabric-sheen2.frag',
                         'property real uRoughness: 0.9; property real uSheen: 0.45')
            + custom_block('exploreShorts', 'athlete-shorts', 'shortsColor', 'fabric-sheen2.frag',
                           'property real uRoughness: 0.9; property real uSheen: 0.35'))


QML_LOOK_SWAPS = {'skinMaterial': 'exploreSkin', 'fabricMaterial': 'exploreFabric',
                  'shortsMaterial': 'exploreShorts'}


def look_qml(worktree):
    """Every QML-only look change together: scatter skin, fabric sheen, SSAO."""
    material_swap(worktree, scatter_block() + fabric2_blocks(), QML_LOOK_SWAPS)
    record = ssao(worktree)
    return {'change': 'scatter skin (specular 0.5) + fabric sheen (direct light) + SSAO', 'ssao': record,
            'shaders': {n: shader(n)[1] for n in ('skin-scatter.frag', 'fabric-sheen2.frag')}}


def fabric_ssao_probe(worktree):
    """Isolates the Qt 6.11.2 failure: SHARED_VARS custom material + SSAO."""
    record = fabric_sheen(worktree)
    record['ssao'] = ssao(worktree)
    return record


def probe_face_detail(worktree):
    """Draw the face-detail role unlit magenta, to see where it is."""
    block = ('        DefaultMaterial { id: exploreProbe; lighting: DefaultMaterial.NoLighting; '
             'diffuseColor: "#ff00ff"; vertexColorsEnabled: false }\n')
    material_swap(worktree, block, {'faceDetailMaterial': 'exploreProbe'})
    return {'change': 'face-detail role -> unlit magenta'}


def glb_variant(name):
    def apply(worktree):
        return athlete_pair(worktree, name)
    apply.__doc__ = f'Variant GLB/contract pair explore/athlete/build/{name}.'
    return apply


def look_all(worktree):
    """Vertex-colour look GLB + scatter skin + fabric sheen (no SSAO)."""
    record = athlete_pair(worktree, 'look-glb')
    material_swap(worktree, scatter_block() + fabric2_blocks(), QML_LOOK_SWAPS)
    record['change'] = 'look-glb + scatter skin + fabric sheen'
    return record


def athlete_pair(worktree, name):
    """Copy a variant GLB/contract pair (built under explore/athlete/build)."""
    src = EXPLORE / 'build' / name
    glb, contract = src / 'rowplay-athlete.glb', src / 'rowplay-athlete.contract.json'
    dst = worktree / 'assets/replay/authored'
    shutil.copyfile(glb, dst / 'rowplay-athlete.glb')
    shutil.copyfile(contract, dst / 'rowplay-athlete.contract.json')
    return {'glb': name, 'glb_sha256': sha(glb), 'contract_sha256': sha(contract)}


# ------------------------------------------------------------ morph probe

MORPH_JOINTS = {  # semantic joint-node indices (proximal, hinge, distal)
    'LeftElbow': (6, 7, 8), 'RightElbow': (10, 11, 12),
    'LeftKnee': (13, 14, 15), 'RightKnee': (16, 17, 18),
}


def allow_morph_runtime(worktree):
    """The viewmodel refuses morph targets; lift that one rule (throwaway)."""
    path = worktree / 'crates/rowplay-viewmodel/src/replay/athlete.rs'
    s = path.read_text()
    old = '        if p.get("mode").and_then(Value::as_u64).unwrap_or(4) != 4 || p.get("targets").is_some() {'
    if s.count(old) != 1:
        raise ValueError('runtime morph rule moved')
    path.write_text(s.replace(old, '        if p.get("mode").and_then(Value::as_u64).unwrap_or(4) != 4 {'))


def morph_correctives(worktree, name='correctives', drive=True):
    """Corrective shapes in the GLB; each weight comes from its shape's driver.

    The driver arithmetic is `drivers.py`'s: the included angle for an elbow
    or a knee, the rotation from the key pose for a shoulder. A correctives
    file without drivers (the first probe) gets the angle driver.
    """
    record = athlete_pair(worktree, name)
    allow_morph_runtime(worktree)
    shapes = json.loads((EXPLORE / 'build' / name / 'correctives.json').read_text())['shapes']
    order = sorted(shapes)  # apply_shape_keys.py adds them in this order
    joints = [shapes[k]['joint'] for k in order]
    specs = []
    for k in order:
        d = shapes[k].get('driver') or {'kind': 'angle', 'nodes': list(MORPH_JOINTS[shapes[k]['joint']]),
                                        'keyDeg': shapes[k]['includedAngleDeg'], 'restDeg': 175}
        specs.append({key: d[key] for key in ('kind', 'nodes', 'keyDeg', 'restDeg', 'keyAxes', 'restKeyDeg')
                      if key in d})
    fn = f'''
    // Morph probe (temporary instrument): one corrective per joint; each
    // weight comes from its driver (explore/athlete/tools/drivers.py).
    property var exploreMorphDrivers: {json.dumps(specs)}
    property var exploreMorphNames: {json.dumps(order)}
    property bool exploreMorphDrive: {str(drive).lower()}
    property var exploreMorphTargets: []
    property var exploreMorphWeights: []
    function exploreApply() {{
        function visit(n) {{
            if (n.objectName === "rowplayAthlete" && n.morphTargets !== undefined) {{
                var list = []
                for (var i = 0; i < n.morphTargets.length; ++i) list.push(n.morphTargets[i])
                exploreMorphTargets = list
            }}
            var ch = n.children
            for (var j = 0; ch && j < ch.length; ++j) visit(ch[j])
        }}
        visit(athlete)
        console.log("EXPLORE_APPLY morph targets " + exploreMorphTargets.length)
    }}
    function exploreDriverWeight(d) {{
        if (d.kind === "rotation") {{
            // Angle between the child's local rotation (in its parent's
            // frame) and the key pose's; 1 at the key, 0 at the bind pose.
            var p = jointNodes[d.nodes[0]], c = jointNodes[d.nodes[1]]
            var e = [Qt.vector3d(1, 0, 0), Qt.vector3d(0, 1, 0), Qt.vector3d(0, 0, 1)]
            var t = 0
            for (var i = 0; i < 3; ++i) {{
                var a = p.mapDirectionFromScene(c.mapDirectionToScene(e[i])).normalized()
                t += a.x * d.keyAxes[i][0] + a.y * d.keyAxes[i][1] + a.z * d.keyAxes[i][2]
            }}
            var theta = Math.acos(Math.max(-1, Math.min(1, (t - 1) / 2))) * 180 / Math.PI
            return Math.max(0, Math.min(1, 1 - theta / d.restKeyDeg))
        }}
        var A = jointNodes[d.nodes[0]].scenePosition, B = jointNodes[d.nodes[1]].scenePosition
        var C = jointNodes[d.nodes[2]].scenePosition
        var u = A.minus(B).normalized(), v = C.minus(B).normalized()
        var angle = Math.acos(Math.max(-1, Math.min(1, u.dotProduct(v)))) * 180 / Math.PI
        return Math.max(0, Math.min(1, (d.restDeg - angle) / (d.restDeg - d.keyDeg)))
    }}
    function exploreMorphUpdate() {{
        // balsam writes one MorphTarget per shape per primitive, all on the
        // one Model; every copy of a shape gets its weight.
        if (exploreMorphTargets.length === 0 || jointNodes.length < 19) return
        var w = []
        for (var i = 0; i < exploreMorphDrivers.length; ++i)
            w.push(exploreMorphDrive ? exploreDriverWeight(exploreMorphDrivers[i]) : 0)
        for (var k = 0; k < exploreMorphTargets.length; ++k) {{
            var s = exploreMorphNames.indexOf(exploreMorphTargets[k].objectName)
            if (s >= 0) exploreMorphTargets[k].weight = w[s]
        }}
        exploreMorphWeights = w
    }}
    FrameAnimation {{ running: true; onTriggered: replayRoot.exploreMorphUpdate() }}
    function exploreAfterGrab(name) {{
        console.log("EXPLORE_MORPH " + JSON.stringify({{name: name, weights: exploreMorphWeights}}))
    }}
'''
    insert(worktree / 'qml/RowPlay/Replay/ReplayScene.qml', SCENE_FN_ANCHOR, fn)
    record.update({'change': 'corrective morph targets, driven' if drive else 'morph targets present, weights 0',
                   'joints': joints, 'drivers': specs})
    return record


def morph_zero(worktree):
    """Control: the same GLB with every morph weight held at 0."""
    return morph_correctives(worktree, name='correctives-radial', drive=False)


def morph_radial(worktree):
    return morph_correctives(worktree, name='correctives-radial')


def morph_deltamush(worktree):
    return morph_correctives(worktree, name='correctives-deltamush')


VARIANTS = {
    'baseline': baseline,
    'skin-identity': skin_identity,
    'skin-wrap': skin_wrap,
    'skin-wrap-lowspec': skin_wrap_lowspec,
    'skin-scatter': skin_scatter,
    'fabric-sheen': fabric_sheen,
    'ssao': ssao,
    'ssao-wide': ssao_wide,
    'look-qml': look_qml,
    'morph-radial': morph_radial,
    'morph-deltamush': morph_deltamush,
    'fabric-ssao-probe': fabric_ssao_probe,
    'probe-face-detail': probe_face_detail,
    'glb-ao': glb_variant('glb-ao'),
    'glb-face': glb_variant('glb-face'),
    'glb-look': glb_variant('look-glb'),
    'look-all': look_all,
    'morph-zero': morph_zero,
    'weights-smooth': glb_variant('weights-smooth'),
    'weights-sharpen': glb_variant('weights-sharpen'),
    'hairline': glb_variant('hairline'),
    # Like-for-like set: elbows, knees and shoulders.
    'll-weights': glb_variant('ll-weights'),
    'll-correctives': lambda worktree: morph_correctives(worktree, name='ll-correctives'),
    'll-both': lambda worktree: morph_correctives(worktree, name='ll-both'),
    # Face bake profiles (bake_vertex_look.py --profile): v1 = the first report's.
    'look-v1': glb_variant('look-v1'),
    'look-v2': glb_variant('look-v2'),
    'look-v3': glb_variant('look-v3'),
}
