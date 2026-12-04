#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Generate the web reference rig: the web's hero athlete without its mesh.

Usage: tools/gen-web-reference-rig.py [<rowplay-checkout>]

The pose solver's web-parity tests replay fixtures that the web recorded on
its own hero athlete, so they need that athlete's skeleton: its nodes, its
skin's joints and inverse binds, and its three cycle clips. This tool copies
exactly those from the web's pack (pinned by SHA-256) into
tests/fixtures/web-reference-rig.glb and copies the pack's contract verbatim
beside it. Meshes, materials, vertex data and skin weights are dropped. The
result is test-only: nothing builds, packages or draws it.

The kept accessors are copied byte for byte, in their original order.
"""
from __future__ import annotations

import hashlib
import json
import pathlib
import struct
import sys

REPO = pathlib.Path(__file__).resolve().parent.parent
DEST = REPO / "tests" / "fixtures"
PINNED_COMMIT = "011e8303b66b4d2265a6f1ec8b3ed9d8ed497086"
PACK = "static/replay-assets/rowplay-athlete-v4.glb"
PACK_SHA = "a564a4dbd4922e2ba76ef21a23f5bf0eb1b0180846548f9d7110e55ffd8f760e"
CONTRACT = "static/replay-assets/rowplay-athlete-v4.contract.json"
CONTRACT_SHA = "62dd814ba6113ca57419aac42905233f8e07589846be5c3a25bbadcf55d63dd3"
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
SIZE = {5126: 4, 5125: 4, 5123: 2, 5121: 1}


def strip(data: bytes) -> bytes:
    magic, version, length, size, kind = struct.unpack_from("<5I", data)
    assert (magic, version, length, kind) == (0x46546C67, 2, len(data), 0x4E4F534A)
    doc = json.loads(data[20 : 20 + size])
    binary = data[28 + size :]
    kept: list[int] = []

    def keep(index: int) -> int:
        if index not in kept:
            kept.append(index)
        return index

    for skin in doc["skins"]:
        keep(skin["inverseBindMatrices"])
    for clip in doc["animations"]:
        for sampler in clip["samplers"]:
            keep(sampler["input"])
            keep(sampler["output"])
    kept.sort()
    remap = {old: new for new, old in enumerate(kept)}
    out = bytearray()
    accessors, views = [], []
    for old in kept:
        accessor = dict(doc["accessors"][old])
        view = doc["bufferViews"][accessor["bufferView"]]
        assert "sparse" not in accessor and "byteStride" not in view
        start = view.get("byteOffset", 0) + accessor.pop("byteOffset", 0)
        count = accessor["count"] * WIDTH[accessor["type"]] * SIZE[accessor["componentType"]]
        out += b"\0" * (-len(out) % 4)
        views.append({"buffer": 0, "byteOffset": len(out), "byteLength": count})
        out += binary[start : start + count]
        accessor["bufferView"] = len(views) - 1
        accessors.append(accessor)
    for skin in doc["skins"]:
        skin["inverseBindMatrices"] = remap[skin["inverseBindMatrices"]]
    for clip in doc["animations"]:
        for sampler in clip["samplers"]:
            sampler["input"] = remap[sampler["input"]]
            sampler["output"] = remap[sampler["output"]]
    for node in doc["nodes"]:
        node.pop("mesh", None)
        node.pop("skin", None)
    for key in ("meshes", "materials", "images", "textures", "samplers"):
        doc.pop(key, None)
    out += b"\0" * (-len(out) % 4)
    doc["accessors"], doc["bufferViews"] = accessors, views
    doc["buffers"] = [{"byteLength": len(out)}]
    encoded = json.dumps(doc, separators=(",", ":"), allow_nan=False).encode()
    encoded += b" " * (-len(encoded) % 4)
    return (
        struct.pack("<5I", 0x46546C67, 2, 28 + len(encoded) + len(out), len(encoded), 0x4E4F534A)
        + encoded
        + struct.pack("<2I", len(out), 0x004E4942)
        + bytes(out)
    )


def main() -> int:
    if len(sys.argv) > 2:
        print(__doc__, file=sys.stderr)
        return 2
    web = pathlib.Path(sys.argv[1]) if len(sys.argv) == 2 else REPO / "reference" / "rowplay"
    pack = (web / PACK).read_bytes()
    contract = (web / CONTRACT).read_bytes()
    if hashlib.sha256(pack).hexdigest() != PACK_SHA or hashlib.sha256(contract).hexdigest() != CONTRACT_SHA:
        print(f"the web athlete pack differs from the one pinned at {PINNED_COMMIT}", file=sys.stderr)
        return 1
    (DEST / "web-reference-rig.glb").write_bytes(strip(pack))
    (DEST / "web-reference-rig.contract.json").write_bytes(contract)
    print("wrote tests/fixtures/web-reference-rig.glb and web-reference-rig.contract.json;")
    print("refresh tests/fixtures/manifest.json with tools/vendor-fixtures.py")
    return 0


if __name__ == "__main__":
    sys.exit(main())
