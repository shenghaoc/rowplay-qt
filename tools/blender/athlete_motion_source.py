# SPDX-License-Identifier: GPL-3.0-or-later
"""Extract the athlete's motion source from the web's hero athlete pack.

The three cycle clips, the bone and helper hierarchy and the contract's
animation block come from rowplay (MIT). This tool copies them, and nothing
else, from the web's pack into one reviewed JSON file. `export_athlete.py`
reads that file; no mesh, material or skin weight of the web's athlete is
kept. Run it against a checkout of rowplay at the pinned commit::

    python3 tools/blender/athlete_motion_source.py --reference reference/rowplay

Every float is a binary32 value written as its shortest round-trip double, so
the exporter packs back the web's exact bytes.
"""

import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).parent))
from export_athlete import ROOT, accessor, read_glb, require, sha  # noqa: E402

OUTPUT = ROOT / 'assets/replay/authored/sources/rowplay-athlete-motion.json'
COMMIT = '011e8303b66b4d2265a6f1ec8b3ed9d8ed497086'
PACK = 'static/replay-assets/rowplay-athlete-v4.glb'
PACK_SHA = 'a564a4dbd4922e2ba76ef21a23f5bf0eb1b0180846548f9d7110e55ffd8f760e'
CONTRACT = 'static/replay-assets/rowplay-athlete-v4.contract.json'
CONTRACT_SHA = '62dd814ba6113ca57419aac42905233f8e07589846be5c3a25bbadcf55d63dd3'


def extract(pack, contract):
    """Return the motion source for the web pack at `pack` and its contract."""
    require(sha(pack) == PACK_SHA and sha(contract) == CONTRACT_SHA, 'web athlete pack SHA differs')
    doc, binary = read_glb(pack)
    legacy = json.loads(contract.read_text())
    names = [n.get('name') for n in doc['nodes']]
    animated = {c['target']['node'] for a in doc['animations'] for c in a['channels']}
    skin = doc['skins'][0]
    binds = {names[node]: [inverse[c*4+r] for r in range(3) for c in range(3)]
             for node, inverse in zip(skin['joints'], accessor(doc, binary, skin['inverseBindMatrices']))
             if node in animated}
    clips = []
    for clip in doc['animations']:
        channels = []
        for channel in clip['channels']:
            sampler = clip['samplers'][channel['sampler']]
            channels.append({'node': names[channel['target']['node']], 'path': channel['target']['path'],
                             'interpolation': sampler['interpolation'],
                             'times': [t[0] for t in accessor(doc, binary, sampler['input'])],
                             'values': [list(v) for v in accessor(doc, binary, sampler['output'])]})
        clips.append({'name': clip['name'], 'channels': channels})
    bones = legacy['bones']
    return {'schema': 'rowplay.athlete.motion-source.v1',
            'licence': 'MIT',
            'source': {'repository': 'rowplay', 'commit': COMMIT,
                       'pack': {'path': PACK, 'sha256': PACK_SHA},
                       'contract': {'path': CONTRACT, 'sha256': CONTRACT_SHA}},
            'bones': {k: bones[k] for k in ('semanticOrderedNames', 'helperNames', 'hierarchy', 'helpers')},
            'animation': legacy['animation'],
            'animatedBindRotations': binds,
            'clips': clips}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=Path, default=ROOT / 'reference/rowplay')
    parser.add_argument('--output', type=Path, default=OUTPUT)
    args = parser.parse_args()
    result = extract(args.reference / PACK, args.reference / CONTRACT)
    args.output.write_text(json.dumps(result, indent=1, allow_nan=False) + '\n')
    print(args.output, sha(args.output))


if __name__ == '__main__':
    main()
