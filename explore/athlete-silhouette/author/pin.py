#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Re-pin the athlete's two files in MANIFEST.json and the source SHA in the docs."""
import hashlib, json, re, sys
from pathlib import Path
root = Path(sys.argv[1]); old_src = sys.argv[2]
a = root / 'assets/replay/authored'
man = a / 'MANIFEST.json'
text = man.read_text()
doc = json.loads(text)
for name in ('rowplay-athlete.blend', 'rowplay-athlete.glb'):
    data = (a / name).read_bytes()
    old = doc['files'][name]
    new_sha = hashlib.sha256(data).hexdigest()
    text = text.replace(f'"bytes": {old["bytes"]},\n      "sha256": "{old["sha256"]}"', f'"bytes": {len(data)},\n      "sha256": "{new_sha}"')
    print(name, len(data), new_sha)
    if name.endswith('.blend'):
        new_src = new_sha
man.write_text(text)
for rel in ('tools/blender/README.md', 'docs/blender-phase5-athlete-rebuild.md'):
    p = root / rel; t = p.read_text(); assert old_src in t, rel
    p.write_text(t.replace(old_src, new_src))
