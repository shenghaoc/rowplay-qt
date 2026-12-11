# SPDX-License-Identifier: GPL-3.0-or-later
"""Export a scratch athlete .blend with the committed exporter, unchanged:
every source check, the canonical sort, the reference strokes, the look
bake, the digit flesh and the output validation are the committed ones.

    blender -b --factory-startup --python-exit-code 1 \
        --python explore/athlete-silhouette/tools/export_variant.py -- SCRATCH.blend OUT.glb
"""
import hashlib
import sys
from pathlib import Path

import os
ROOT = Path(os.environ.get("ROWPLAY_ROOT", os.getcwd())).resolve()
sys.path.insert(0, str(ROOT / 'tools/blender'))
import export_athlete as ex  # noqa: E402

source, out = (Path(a).resolve() for a in sys.argv[sys.argv.index('--') + 1:][:2])
ex.SOURCE = source
sys.argv = [sys.argv[0], '--', '--source-sha256', hashlib.sha256(source.read_bytes()).hexdigest(),
            '--output', str(out)]
ex.main()
