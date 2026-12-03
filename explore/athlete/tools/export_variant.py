# SPDX-License-Identifier: GPL-3.0-or-later
"""Export a scratch athlete .blend with the committed exporter, unchanged.

    blender -b --factory-startup --python-exit-code 1 \
        --python explore/athlete/tools/export_variant.py -- \
        --source scratch/NAME.blend --output build/NAME/rowplay-athlete.glb [--allow-morph]

It imports `tools/blender/export_athlete.py` and runs its `main()` with
`SOURCE` pointed at the scratch file, so every check, the canonical
ordering, the inherited motion and the contract are the committed ones.
`--allow-morph` relaxes exactly the three checks that refuse shape keys
(the source inspection, the output's "no hidden deformation" rule and the
canonical sort's refusal of morph targets), re-checks the rest of those
rules itself, and asks the glTF exporter for dense (not sparse) targets. The committed exporter and source are never modified.
"""
import argparse
import hashlib
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / 'tools/blender'))
import canonical  # noqa: E402
import export_athlete as ex  # noqa: E402

RELAXED = {
    'unapproved images, actions, corrective shapes or embedded scripts',
    'only triangles; no hidden deformation',
}


def canonicalize_pack_with_targets(path):
    """`canonical.canonicalize_pack` without its refusal of morph targets.

    The sort reorders each primitive's triangles only; vertex order, and so
    every per-vertex morph target, is unchanged.
    """
    data, doc, binary_start, binary_size = canonical._read(path)
    primitives = [p for mesh in doc['meshes'] for p in mesh['primitives']]
    for p in primitives:
        if p.get('mode', 4) != 4 or 'indices' not in p or p.get('extensions'):
            raise ValueError('canonical export requires unextended triangles')
    ranges = canonical._views(doc, binary_size)
    done = set()
    for p in primitives:
        if p['indices'] not in done:
            done.add(p['indices'])
            canonical._sort(data, doc, binary_start, ranges, p)
    path.write_bytes(data)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--source', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--allow-morph', action='store_true')
    args = parser.parse_args(sys.argv[sys.argv.index('--') + 1:])
    source = args.source.resolve()
    ex.SOURCE = source
    if args.allow_morph:
        original = ex.require

        def require(condition, message):
            if message in RELAXED:
                return
            original(condition, message)
        ex.require = require
        canonical.canonicalize_pack = canonicalize_pack_with_targets
        import bpy
        bpy.ops.wm.open_mainfile(filepath=str(source))
        body = bpy.data.objects['rowplayAthlete']
        # The relaxed source rule, minus its shape-key clause.
        original(not any(i.source != 'VIEWER' for i in bpy.data.images)
                 and {a.name for a in bpy.data.actions} == set(ex.GRIP_ACTIONS) and not bpy.data.texts,
                 'unapproved images, actions or embedded scripts')
        original(body.data.shape_keys is not None, '--allow-morph needs shape keys')
        # Blender writes shape keys as sparse accessors by default; the
        # canonical layout rules (and the probe) need dense ones.
        # `bpy.ops.<module>` is created afresh on every access, so the module
        # attribute itself is replaced by a proxy.
        real = bpy.ops.export_scene

        class ExportScene:
            def __getattr__(self, name):
                return getattr(real, name)

            def gltf(self, **kwargs):
                return real.gltf(**kwargs, export_try_sparse_sk=False)
        bpy.ops.export_scene = ExportScene()
    digest = hashlib.sha256(source.read_bytes()).hexdigest()
    sys.argv = [sys.argv[0], '--', '--source-sha256', digest, '--output', str(args.output.resolve())]
    ex.main()


main()
