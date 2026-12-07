# SPDX-License-Identifier: GPL-3.0-or-later
"""Write the athlete's hand masks into a capture's directory.

Run with Blender, after the capture::

    blender -b -noaudio --python-exit-code 1 \\
      --python tools/blender/athlete_masks.py -- build/athlete-light

A mask labels each vertex of each GLB primitive with the hand region its
faces belong to in the reviewed source's face sets: each hand's palm and
five digits. The labels are authored surface regions, independent of the
skin weights, so `athlete_skin.py` can check a deformed hand against them.

`masks.json` records the SHA-256 of the `.blend` and the GLB it was read
from, and `athlete_skin.py` refuses masks of other files. It is written
beside the capture, never into the repository: it is regenerated from the
committed source whenever it is needed.
"""

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import sys

# Blender's --python does not put the script's folder on sys.path.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from export_athlete import SOURCE, accessor, inspect_source, read_glb, require, sha  # noqa: E402

GLB = SOURCE.with_suffix('.glb')
SCHEMA = 'rowplay.athlete.masks'

# The reviewed source's face sets of each hand region.
REGIONS = {'LeftPalm': [10], 'RightPalm': [9],
           'LeftIndex': list(range(88, 92)), 'RightIndex': list(range(76, 80)),
           'LeftMiddle': list(range(92, 96)), 'RightMiddle': list(range(72, 76)),
           'LeftRing': list(range(96, 100)), 'RightRing': list(range(68, 72)),
           'LeftPinky': list(range(100, 104)), 'RightPinky': list(range(64, 68)),
           'LeftThumb': list(range(84, 88)), 'RightThumb': list(range(80, 84))}


def vertex_labels(body):
    """Each source vertex's region: the one most of its faces belong to."""
    face_sets = body.data.attributes['.sculpt_face_set']
    region_of = {face_set: label for label, ids in REGIONS.items() for face_set in ids}
    votes = defaultdict(Counter)
    for face in body.data.polygons:
        label = region_of.get(face_sets.data[face.index].value, 'other')
        for vertex in face.vertices:
            votes[vertex][label] += 1
    return {vertex.index: votes[vertex.index].most_common(1)[0][0] for vertex in body.data.vertices}


def primitive_masks(body, doc, binary):
    """Per GLB primitive, the indices of its vertices in each region.

    The GLB's positions are the source's, in Qt's axes (x, z, -y) and
    unchanged in value, so each exported vertex is found by its position.
    """
    labels = vertex_labels(body)
    by_position = {(v.co[0], v.co[2], -v.co[1]): labels[v.index] for v in body.data.vertices}
    masks = []
    for primitive in doc['meshes'][0]['primitives']:
        points = [tuple(p) for p in accessor(doc, binary, primitive['attributes']['POSITION'])]
        require(all(p in by_position for p in points), 'exported positions differ from the source')
        masks.append({label: [i for i, p in enumerate(points) if by_position[p] == label]
                      for label in REGIONS})
    return masks


def main():
    import bpy
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('capture', type=Path)
    args = parser.parse_args(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else [])
    out = args.capture.resolve()
    require(out.is_dir(), f'no capture directory at {out}')
    blend_sha, glb_sha = sha(SOURCE), sha(GLB)
    bpy.ops.wm.open_mainfile(filepath=str(SOURCE))
    body, _, _ = inspect_source()
    doc, binary = read_glb(GLB)
    record = {'schema': SCHEMA,
              'blend': {'file': SOURCE.name, 'sha256': blend_sha},
              'glb': {'file': GLB.name, 'sha256': glb_sha},
              'regions': list(REGIONS),
              'primitives': primitive_masks(body, doc, binary)}
    require(all(any(m[label] for m in record['primitives']) for label in REGIONS),
            'a hand region has no vertex')
    require(sha(SOURCE) == blend_sha, 'reading the masks changed the source')
    (out / 'masks.json').write_text(json.dumps(record, separators=(',', ':')) + '\n', encoding='utf-8', newline='\n')
    print(f'wrote {out / "masks.json"}')


if __name__ == '__main__':
    main()
