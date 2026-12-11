# SPDX-License-Identifier: GPL-3.0-or-later
"""Print the exporter's summary line from an export log: triangles, SHA."""
import json
import sys

text = open(sys.argv[1], encoding='utf-8').read()
doc = json.loads(text[text.index('{\n  "output"'):text.rindex('}') + 1])
m = doc['measurements']
print('EXPORT', m['triangles'], 'triangles', m['materialTriangles'], doc['sha256'][:12])
