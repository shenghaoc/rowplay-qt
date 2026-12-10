#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Triangles and primitives (draw calls) per mesh in GLB files (exploration).

    python -X utf8 explore/venue/tools/glbstat.py A.glb [B.glb ...]

Reads only the GLB's JSON chunk: a primitive's triangles are its index
count / 3 (or its POSITION count / 3 when it has no indices). Prints one
JSON line per file: {mesh: [triangles, primitives]} and the totals.
"""

import json
from pathlib import Path
import struct
import sys


def stats(path):
    data = Path(path).read_bytes()
    magic, _, _ = struct.unpack_from("<III", data, 0)
    if magic != 0x46546C67:
        raise SystemExit(f"{path} is not a GLB")
    length, kind = struct.unpack_from("<II", data, 12)
    doc = json.loads(data[20:20 + length])
    accessors = doc["accessors"]
    meshes = {}
    for mesh in doc.get("meshes", []):
        tris = 0
        for prim in mesh["primitives"]:
            if "indices" in prim:
                tris += accessors[prim["indices"]]["count"] // 3
            else:
                tris += accessors[prim["attributes"]["POSITION"]]["count"] // 3
        meshes[mesh.get("name", "?")] = [tris, len(mesh["primitives"])]
    total = [sum(v[0] for v in meshes.values()), sum(v[1] for v in meshes.values())]
    return {"file": str(path), "bytes": len(data), "meshes": meshes, "total": total}


if __name__ == "__main__":
    for p in sys.argv[1:]:
        print(json.dumps(stats(p)))
