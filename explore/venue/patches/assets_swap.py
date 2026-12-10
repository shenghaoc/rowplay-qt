# SPDX-License-Identifier: GPL-3.0-or-later
"""Shared by the patches: swap a scratch variant's exported outputs in for
the committed ones while vcap.py builds (it restores them afterwards)."""

from pathlib import Path

HERE = Path(__file__).resolve().parent
OUTPUTS = ("rowing-dressing.glb", "rowing-environment.glb")


def swaps(variant, extra=()):
    src = HERE.parent / "scratch" / variant / "authored"
    if not (src / "export.json").exists():
        raise SystemExit(f"{src} has no export.json: run export_variant.py first")
    out = {}
    for name in OUTPUTS + tuple(extra):
        out[f"assets/replay/authored/{name}"] = src / name
    for png in sorted(src.glob("*.png")):
        out[f"assets/replay/authored/{png.name}"] = png
    for table in sorted((src / "instances").glob("*.xml")):
        if table.name == "course.xml":
            continue
        out[f"assets/replay/authored/instances/{table.name}"] = table
    return out
