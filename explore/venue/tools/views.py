# SPDX-License-Identifier: GPL-3.0-or-later
"""Write explore/venue/notes/views.json: the chase-camera poses the capture
harness logged (XFRAME, Qt axes) and close-up review views of each structure
from the water, toward the basin's centre.

    python -X utf8 explore/venue/tools/views.py explore/venue/captures/base-light/result.json
"""
import json
import math
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[3]
result = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
bounds = json.loads((ROOT / "explore/venue/notes/structure-bounds.json").read_text(encoding="utf-8"))
views, seen = [], set()
sun = None
for frame in result["frames"]:
    name = frame["name"].rsplit("-t", 1)[0]
    if name in seen or name.startswith("timing"):
        continue
    seen.add(name)
    sun = frame["sun"], frame["sunTarget"]
    views.append({"name": f"chase-{name}", "camera": frame["camera"], "aim": frame["aim"],
                  "fov": frame["fov"], "sun": frame["sun"], "sunTarget": frame["sunTarget"]})
# Close-ups: (structure, distance from its centre toward the basin, eye height).
REVIEW = [("finish-tower", 26, 2.5), ("boathouse", 30, 2.5), ("clubhouse", 30, 2.5),
          ("regatta-office", 30, 2.5), ("wetland-hide", 18, 1.8), ("wetland-boardwalk", 22, 1.8),
          ("start-jetty", 12, 1.8), ("launch-pontoon", 14, 1.8), ("coaching-pontoon", 14, 1.8),
          ("course-bridge", 22, 1.8)]
for name, distance, eye in REVIEW:
    mn, mx = bounds[f"dressing:row:{name}"]
    cx, cy = (mn[0] + mx[0]) / 2, (mn[1] + mx[1]) / 2
    r = math.hypot(cx, cy)
    ux, uy = -cx / r, -cy / r          # toward the basin's centre
    px, py = cx + ux * distance, cy + uy * distance
    mid = (mn[2] + mx[2]) / 2
    # Blender (x, y, z) -> Qt (x, z, -y)
    views.append({"name": f"review-{name}", "camera": [px, eye, -py], "aim": [cx, mid * 0.8, -cy],
                  "fov": 40, "sun": sun[0], "sunTarget": sun[1]})
out = ROOT / "explore/venue/notes/views.json"
out.write_text(json.dumps(views, indent=1), encoding="utf-8")
print(len(views), "views ->", out)
