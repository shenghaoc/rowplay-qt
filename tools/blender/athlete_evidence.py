# SPDX-License-Identifier: GPL-3.0-or-later
"""Fail-closed evidence contracts for the athlete's native captures.

A library for `capture_athlete.py` and `athlete_skin.py`. It names the
audited PrincipledMaterial state: the active colour/PBR/coat/normal/alpha/
raster scalars, every possible texture input, and the texture transform
fields. It also names the capture's instruments and inputs, and proves that
a capture was made by the committed instruments from the committed inputs.
Capture and analysis check the same two lists, so a manifest that leaves an
entry out is refused before any bytes are compared.
"""
import hashlib
import subprocess

from capture import ROOT

SCALAR_FIELDS = '''vertexColorsEnabled roughness roughnessChannel metalness metalnessChannel
specularAmount specularTint specularSingleChannelEnabled specularChannel
baseColorSingleChannelEnabled baseColorChannel clearcoatAmount clearcoatChannel
clearcoatRoughnessAmount clearcoatRoughnessChannel clearcoatNormalStrength
normalStrength opacity opacityChannel invertOpacityMapValue alphaMode alphaCutoff
lighting blendMode cullMode depthDrawMode occlusionAmount occlusionChannel
emissiveSingleChannelEnabled emissiveChannel heightAmount transmissionFactor thicknessFactor
vertexColorsMaskEnabled fresnelScaleBiasEnabled clearcoatFresnelScaleBiasEnabled'''.split()
MAP_FIELDS = '''baseColorMap roughnessMap metalnessMap specularMap normalMap
clearcoatMap clearcoatRoughnessMap clearcoatNormalMap opacityMap emissiveMap
occlusionMap specularReflectionMap lightProbe heightMap transmissionMap thicknessMap'''.split()
TEXTURE_FIELDS = '''scaleU scaleV positionU positionV pivotU pivotV rotationUV
mappingMode tilingModeHorizontal tilingModeVertical flipU flipV minFilter magFilter
mipFilter generateMipmaps'''.split()

INSTRUMENTS = ['tools/blender/'+name+'.py' for name in (
    'capture_athlete', 'capture', 'capture_contact', 'athlete_evidence',
    'contact_skin', 'export_athlete', 'canonical', 'athlete_skin', 'athlete_masks',
    'audit_athlete')]
INPUTS = [
    'assets/replay/authored/rowplay-athlete.blend',
    'assets/replay/authored/rowplay-athlete.glb',
    'assets/replay/authored/rowplay-athlete.contract.json',
    'assets/replay/authored/sources/rowplay-human-base-male-v1.4.1.blend',
    'assets/replay/authored/rowing-shell.glb', 'assets/replay/rowplay-rigs-v3.glb',
    'qml/RowPlay/Theme.qml', 'qml/RowPlay/Replay/ReplayScene.qml', 'qml/RowPlay/Main.qml',
]


def sha(data):
    return hashlib.sha256(data).hexdigest()


def git(root, *args):
    return subprocess.check_output(['git', '-C', str(root), *args], stderr=subprocess.PIPE)


def verify_instrument(record, paths, root=ROOT):
    """Require `paths` at the recorded commit, at HEAD and on disk to be identical."""
    commit = record['commit']
    result = subprocess.run(['git', '-C', str(root), 'merge-base', '--is-ancestor', commit, 'HEAD'],
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if result.returncode:
        raise ValueError('capture tooling commit is not an ancestor of HEAD; regenerate')
    if set(record['instruments']) != set(paths):
        raise ValueError('capture instrument inventory differs; regenerate')
    for name in paths:
        historical = git(root, 'show', f'{commit}:{name}')
        if (sha(historical) != record['instruments'][name] or
                historical != git(root, 'show', f'HEAD:{name}') or
                historical != (root/name).read_bytes()):
            raise ValueError('capture was produced by a different instrument; regenerate: '+name)
    return record


def verify_capture(manifest, instruments=INSTRUMENTS, inputs=INPUTS, root=ROOT):
    """Require a capture's full instrument and input inventories, then their bytes."""
    verify_instrument(manifest['tooling'], instruments, root)
    if set(manifest['inputs']) != set(inputs):
        raise ValueError('capture input inventory differs; regenerate')
    for path in inputs:
        if sha((root/path).read_bytes()) != manifest['inputs'][path]:
            raise ValueError('capture input drift: '+path)
    return manifest
