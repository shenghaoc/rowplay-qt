# SPDX-License-Identifier: GPL-3.0-or-later
"""Run the repository's own exporters on a scratch variant (exploration).

    blender -b --factory-startup --python-exit-code 1 -P export_variant.py -- \
        explore/venue/scratch/<variant>/authored

The directory must be named `authored` and hold both sources, as
`assets/replay/authored` does (the exporters find the other source and the
instance tables beside it). Writes the GLBs, instance tables and impostor
cards there, as tools/blender/build_all.py would, in its order (dressing,
environment, impostors), then checks the dressing once more against the
vegetation tables just written. Writes export.json: the exporters' reports
and every output's size.
"""

import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "tools/blender"))

import export_dressing  # noqa: E402
import export_environment  # noqa: E402
import impostors  # noqa: E402

out = Path(sys.argv[sys.argv.index("--") + 1]).resolve()
if out.name != "authored" or ROOT / "assets" in out.parents:
    raise SystemExit(f"{out} is not a scratch 'authored' directory")
report = {}
report["dressing"] = export_dressing.build(out / "rowing-dressing.blend", out)
report["environment"] = export_environment.build(out / "rowing-environment.blend", out)
report["impostors"], _ = impostors.build(out / "rowing-environment.blend", out)
export_dressing.build(out / "rowing-dressing.blend", out)  # the plants against the new footprints
sizes = {}
for f in sorted(out.rglob("*")):
    if f.is_file() and f.suffix in (".glb", ".png", ".xml", ".blend"):
        sizes[str(f.relative_to(out)).replace("\\", "/")] = f.stat().st_size
report["sizes"] = sizes
(out / "export.json").write_text(json.dumps(report, indent=1) + "\n", encoding="utf-8")
print("export_variant: wrote", out / "export.json")
for part in ("dressing", "environment"):
    r = report[part]
    print(f"export_variant: {part} drawn {r['drawnTriangles']} shown {r['shown']}")
print(f"export_variant: impostors shown {report['impostors']['shown']} bytes {report['impostors']['bytes']}")
