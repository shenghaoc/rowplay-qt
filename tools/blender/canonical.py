# SPDX-License-Identifier: GPL-3.0-or-later
"""Makes the triangle order of an opaque GLB canonical, with no change to the
winding or the vertices. Writes the bounds and the extras that the app reads
into the JSON chunk of a GLB."""

import json
import math
import struct

# The grids of `_quantize`, in the units of each attribute. Blender on two
# operating systems can write a float that differs in its last bits (1e-19 in
# a coordinate near zero, 1e-4 in a normal that Blender averages). Rounding
# to a grid much coarser than that noise and much finer than a visible change
# makes the two exports the same bytes, unless a value is within its noise of
# the middle between two grid points. The position grid only clears the
# residue near zero: the grips and the poles are pinned to 0.01 mm, and the
# body solver reads them.
POSITION_GRID = 2.0 ** -30   # 1e-9 m; a no-op beyond 1/64 m from the origin
NORMAL_GRID = 2.0 ** -12     # 0.014 degree; a length within 2.2e-4 of 1 (glTF: 5e-4)
OTHER_GRID = 2.0 ** -20      # UVs, colours, tangents, weights and morph targets


def _read(path):
    data = bytearray(path.read_bytes())
    magic, version, length, json_size, kind = struct.unpack_from("<5I", data)
    if (magic, version, length, kind) != (0x46546C67, 2, len(data), 0x4E4F534A):
        raise ValueError("expected a glTF 2.0 GLB")
    doc = json.loads(data[20:20 + json_size])
    binary_size, binary_kind = struct.unpack_from("<2I", data, 20 + json_size)
    binary_start = 28 + json_size
    if binary_kind != 0x004E4942 or binary_start + binary_size != len(data):
        raise ValueError("expected one binary chunk")
    return data, doc, binary_start, binary_size


def _views(doc, binary_size, sparse=()):
    """Returns the byte range of each buffer view. `sparse` contains the
    accessors that can be sparse: Blender writes morph targets as sparse."""
    buffers = doc["buffers"]
    if (len(buffers) != 1 or "uri" in buffers[0]
            or not 0 <= binary_size - buffers[0]["byteLength"] <= 3):
        raise ValueError("expected one embedded buffer")
    ranges = []
    for view in doc["bufferViews"]:
        start = view.get("byteOffset", 0)
        end = start + view["byteLength"]
        if (view.get("buffer") != 0 or "byteStride" in view or view.get("extensions")
                or start < 0 or end <= start or end > buffers[0]["byteLength"]
                or any(start < hi and lo < end for lo, hi in ranges)):
            raise ValueError("expected disjoint, bounded, tightly packed buffer views")
        ranges.append((start, end))
    for index, accessor in enumerate(doc["accessors"]):
        if accessor.get("extensions") or ("sparse" in accessor and index not in sparse):
            raise ValueError("expected unextended dense accessors")
        if "sparse" in accessor:
            rows = accessor["sparse"]
            views = (rows["indices"]["bufferView"], rows["values"]["bufferView"])
            if (not 0 < rows["count"] <= accessor["count"]
                    or any(not 0 <= v < len(ranges) for v in views)
                    or rows["indices"].get("extensions") or rows["values"].get("extensions")):
                raise ValueError("invalid sparse morph target")
    return ranges


def _sort(data, doc, binary_start, ranges, primitive):
    index = primitive["indices"]
    if not 0 <= index < len(doc["accessors"]):
        raise ValueError("invalid index accessor")
    accessor = doc["accessors"][index]
    view_index = accessor["bufferView"]
    if not 0 <= view_index < len(ranges):
        raise ValueError("invalid index buffer view")
    if any(i != index and a.get("bufferView") == view_index
           for i, a in enumerate(doc["accessors"])):
        raise ValueError("index buffer view must not alias vertex attributes")
    if (accessor["type"] != "SCALAR" or "sparse" in accessor
            or accessor.get("normalized") or accessor.get("extensions")
            or accessor["componentType"] not in (5121, 5123, 5125)):
        raise ValueError("expected tightly packed unsigned scalar indices")
    code = {5121: "B", 5123: "H", 5125: "I"}[accessor["componentType"]]
    count = accessor["count"]
    relative = accessor.get("byteOffset", 0)
    size = struct.calcsize(code)
    lo, hi = ranges[view_index]
    if count <= 0 or count % 3 or relative < 0 or relative % size or relative + count * size > hi - lo:
        raise ValueError("incomplete or out-of-bounds triangles")
    attributes = primitive["attributes"]
    if any(i == index or not 0 <= i < len(doc["accessors"]) for i in attributes.values()):
        raise ValueError("invalid vertex attribute accessor")
    vertex_count = doc["accessors"][attributes["POSITION"]]["count"]
    if any(doc["accessors"][i]["count"] != vertex_count for i in attributes.values()):
        raise ValueError("vertex attribute counts differ")
    offset = binary_start + lo + relative
    indices = struct.unpack_from(f"<{count}{code}", data, offset)
    if max(indices) >= vertex_count:
        raise ValueError("index outside vertex attributes")
    triangles = []
    for i in range(0, count, 3):
        a, b, c = indices[i:i + 3]
        triangles.append(min((a, b, c), (b, c, a), (c, a, b)))
    triangles.sort()
    flat = [index for triangle in triangles for index in triangle]
    struct.pack_into(f"<{count}{code}", data, offset, *flat)


def grid(value, step):
    """Rounds `value` to a multiple of `step`, with no negative zero."""
    snapped = round(value / step) * step
    return 0.0 if snapped == 0.0 else snapped


def _floats(data, binary_start, ranges, view, byte_offset, count, index):
    """Returns the `count` floats at `byte_offset` in buffer view `view`, and
    their offset in `data`. Fails on a non-finite value."""
    lo, hi = ranges[view]
    if byte_offset < 0 or byte_offset + count * 4 > hi - lo:
        raise ValueError(f"accessor {index} reaches outside its buffer view")
    offset = binary_start + lo + byte_offset
    values = struct.unpack_from(f"<{count}f", data, offset)
    if any(not math.isfinite(v) for v in values):
        raise ValueError(f"accessor {index} holds a non-finite value")
    return values, offset


def _round_floats(data, offset, values, step):
    """Writes `values` rounded to `step` at `offset` and returns the stored floats."""
    struct.pack_into(f"<{len(values)}f", data, offset, *(grid(v, step) for v in values))
    return struct.unpack_from(f"<{len(values)}f", data, offset)


def _quantize(data, doc, binary_start, ranges, primitives):
    """Rounds each float vertex attribute and morph target of `primitives`
    to its grid, and writes its min and max again where the accessor has
    them. Each accessor is rounded one time.

    A sparse morph target has its values rounded, over a dense base or over
    the zeros of an accessor with no buffer view, and its bounds come from
    the values the accessor gives: the base with the sparse values in place."""
    widths = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
    codes = {5121: ("B", 1), 5123: ("H", 2), 5125: ("I", 4)}
    done = set()
    jobs = []
    for primitive in primitives:
        for name, index in sorted(primitive["attributes"].items()):
            jobs.append((name, index))
        for target in primitive.get("targets", []):
            for name, index in sorted(target.items()):
                jobs.append(("TARGET", index))
    for name, index in jobs:
        if index in done:
            continue
        done.add(index)
        accessor = doc["accessors"][index]
        if accessor["componentType"] != 5126:
            continue
        width = widths[accessor["type"]]
        count = accessor["count"] * width
        step = {"POSITION": POSITION_GRID, "NORMAL": NORMAL_GRID}.get(name, OTHER_GRID)
        if "bufferView" in accessor:
            values, offset = _floats(data, binary_start, ranges, accessor["bufferView"],
                                     accessor.get("byteOffset", 0), count, index)
            stored = list(_round_floats(data, offset, values, step))
        else:
            stored = [0.0] * count
        if "sparse" in accessor:
            rows = accessor["sparse"]
            code, size = codes[rows["indices"]["componentType"]]
            lo, hi = ranges[rows["indices"]["bufferView"]]
            relative = rows["indices"].get("byteOffset", 0)
            if relative < 0 or relative + rows["count"] * size > hi - lo:
                raise ValueError(f"accessor {index}: sparse indices outside their buffer view")
            where = struct.unpack_from(f"<{rows['count']}{code}", data, binary_start + lo + relative)
            if any(not 0 <= i < accessor["count"] for i in where):
                raise ValueError(f"accessor {index}: a sparse index outside the accessor")
            values, offset = _floats(data, binary_start, ranges, rows["values"]["bufferView"],
                                     rows["values"].get("byteOffset", 0), rows["count"] * width, index)
            overrides = _round_floats(data, offset, values, step)
            for row, vertex in enumerate(where):
                stored[vertex * width:(vertex + 1) * width] = overrides[row * width:(row + 1) * width]
        if "min" in accessor or "max" in accessor:
            columns = [stored[k::width] for k in range(width)]
            accessor["min"] = [min(column) for column in columns]
            accessor["max"] = [max(column) for column in columns]


def canonicalize(path):
    data, doc, binary_start, binary_size = _read(path)
    # This function is for the single, opaque buoy only. It refuses other
    # layouts, because their order and alias rules are not known.
    if (len(doc["meshes"]) != 1 or len(doc["meshes"][0]["primitives"]) != 1
            or len(doc.get("materials", [])) != 1 or doc.get("extensionsUsed")
            or doc.get("extensionsRequired")):
        raise ValueError("expected one unextended buoy primitive and material")
    primitive = doc["meshes"][0]["primitives"][0]
    material = doc["materials"][0]
    if (primitive.get("mode", 4) != 4 or primitive.get("material") != 0
            or material.get("alphaMode", "OPAQUE") != "OPAQUE"
            or material.get("extensions") or primitive.get("extensions")
            or primitive.get("targets")):
        raise ValueError("canonical export requires unextended opaque triangles")
    ranges = _views(doc, binary_size)
    _sort(data, doc, binary_start, ranges, primitive)
    _quantize(data, doc, binary_start, ranges, [primitive])
    _write(path, data, doc, binary_start)


def canonicalize_pack(path, morph_targets=False, quantize=True):
    """Sorts each primitive of an opaque, unextended multi-mesh pack.

    `morph_targets` permits morph targets. The sort moves only triangles,
    thus a target does not change. The accessor of a target must not be the
    indices or a vertex attribute of a primitive.

    Each primitive must have no sparse accessor, no extension and only opaque
    materials, thus a new triangle order cannot change the image. Blender
    writes one index accessor for primitives with the same topology. The
    sort does a shared index accessor one time, and each primitive that
    shares it must have the same vertex count.

    `quantize` rounds the floats of each vertex attribute and morph target,
    sparse values included, to the grids at the top of this module
    (`_quantize`). The athlete passes False: its export gives the same bytes
    on each operating system, and its skin is reviewed (ADR 0021).
    """
    data, doc, binary_start, binary_size = _read(path)
    if doc.get("extensionsUsed") or doc.get("extensionsRequired"):
        raise ValueError("expected an unextended pack")
    for material in doc.get("materials", []):
        if material.get("alphaMode", "OPAQUE") != "OPAQUE" or material.get("extensions"):
            raise ValueError("canonical export requires unextended opaque triangles")
    primitives = [p for mesh in doc["meshes"] for p in mesh["primitives"]]
    vertex_counts = {}
    for primitive in primitives:
        if (primitive.get("mode", 4) != 4 or "indices" not in primitive
                or primitive.get("extensions")
                or (primitive.get("targets") and not morph_targets)):
            raise ValueError("canonical export requires unextended opaque triangles")
        count = doc["accessors"][primitive["attributes"]["POSITION"]]["count"]
        if vertex_counts.setdefault(primitive["indices"], count) != count:
            raise ValueError("primitives sharing an index accessor must share a vertex count")
    targets = {i for p in primitives for t in p.get("targets", []) for i in t.values()}
    if targets & {i for p in primitives for i in (p["indices"], *p["attributes"].values())}:
        raise ValueError("a morph target may not alias indices or vertex attributes")
    ranges = _views(doc, binary_size, targets)
    sorted_accessors = set()
    for primitive in primitives:
        if primitive["indices"] in sorted_accessors:
            continue
        sorted_accessors.add(primitive["indices"])
        _sort(data, doc, binary_start, ranges, primitive)
    if quantize:
        _quantize(data, doc, binary_start, ranges, primitives)
        _write(path, data, doc, binary_start)
    else:
        path.write_bytes(data)


def bound_attributes(path):
    """Writes min and max on each vertex attribute accessor. Fails on a
    non-finite value. The asset rules examine the bounds of each attribute."""
    import math
    data, doc, binary_start, binary_size = _read(path)
    formats = {5126: ("f", 4), 5121: ("B", 1), 5123: ("H", 2)}
    widths = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
    attributes = sorted({i for mesh in doc["meshes"] for p in mesh["primitives"]
                         for i in p["attributes"].values()})
    for index in attributes:
        accessor = doc["accessors"][index]
        code, size = formats[accessor["componentType"]]
        width = widths[accessor["type"]]
        view = doc["bufferViews"][accessor["bufferView"]]
        start = binary_start + view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        values = struct.unpack_from(f"<{accessor['count'] * width}{code}", data, start)
        scale = float((1 << (8 * size)) - 1) if accessor.get("normalized") else 1.0
        columns = [[v / scale for v in values[k::width]] for k in range(width)]
        if any(not math.isfinite(v) for column in columns for v in column):
            raise ValueError(f"accessor {index} holds a non-finite value")
        accessor["min"] = [min(column) for column in columns]
        accessor["max"] = [max(column) for column in columns]
        if code != "f":
            accessor["min"] = [round(v * scale) for v in accessor["min"]]
            accessor["max"] = [round(v * scale) for v in accessor["max"]]
    _write(path, data, doc, binary_start)


def set_extras(path, nodes=None, meshes=None, animations=None):
    """Writes glTF `extras` on the named nodes, meshes and animations, which
    must exist."""
    data, doc, binary_start, _ = _read(path)
    for key, extras in (("nodes", nodes or {}), ("meshes", meshes or {}),
                        ("animations", animations or {})):
        named = {item.get("name"): item for item in doc.get(key, [])}
        for name, value in extras.items():
            if name not in named:
                raise ValueError(f"the GLB has no {key[:-1]} {name!r}")
            named[name]["extras"] = value
    _write(path, data, doc, binary_start)


def _write(path, data, doc, binary_start):
    encoded = json.dumps(doc, separators=(",", ":")).encode()
    encoded += b" " * (-len(encoded) % 4)
    binary = bytes(data[binary_start - 8:])
    path.write_bytes(struct.pack("<5I", 0x46546C67, 2, 20 + len(encoded) + len(binary),
                                 len(encoded), 0x4E4F534A) + encoded + binary)


def read_pack(path):
    """Returns the JSON and the binary chunk of a GLB."""
    data = path.read_bytes()
    size, = struct.unpack_from("<I", data, 12)
    doc = json.loads(data[20:20 + size])
    binary = data[28 + size:]
    return doc, binary
