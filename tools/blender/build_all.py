# SPDX-License-Identifier: GPL-3.0-or-later
"""Generates the replay assets. Run with Blender, with the arguments after --."""

import argparse
import hashlib
import json
import math
from pathlib import Path
import sys

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from common import contact_sheet, export, instance_table, material, reset
import bike
import export_bike_dressing
import export_dressing
import export_environment
import export_ski_dressing
import export_ski_environment
import impostors
import shell
import ski_pole
from water import normals as water_field

SEED = 20260926
ROOT = Path(__file__).resolve().parents[2]


def water(output):
    """Writes the water normal map (water.py) through the image API of Blender."""
    normals, record = water_field()
    size = record["size"]
    pixels = np.ones((size, size, 4), dtype=np.float32)
    pixels[:, :, :3] = normals * 0.5 + 0.5
    img = bpy.data.images.new("water-normal", size, size)
    img.colorspace_settings.name = "Non-Color"
    img.pixels.foreach_set(pixels.ravel())
    img.filepath_raw = str(output)
    img.file_format = "PNG"
    img.save()
    return record


def buoy(output, previews):
    reset()
    bpy.ops.mesh.primitive_uv_sphere_add(segments=16, ring_count=8, radius=1)
    obj = bpy.context.object
    obj.name = "course-buoy"
    obj.scale = (0.14, 0.14, 0.105)
    obj.location.z = 0.035
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    obj.data.materials.append(material("buoy", "#d77838", 0.48))
    for face in obj.data.polygons:
        face.use_smooth = True
    triangles = export(output)
    if previews:
        previews.mkdir(parents=True, exist_ok=True)
        contact_sheet(previews / "buoy-contact-sheet.png")
    return triangles


def placements():
    # Fixed world-space lane edges outside the oar sweep. Keep the 26/30 m lanes.
    result = []
    for radius in (23.1, 33.3):
        for i in range(128):
            angle = i * 2 * math.pi / 128
            result.append({"position": [round(radius * math.sin(angle), 6), 0,
                                        round(radius * math.cos(angle), 6)],
                           "color": "#d77838" if i % 16 < 4 else "#e8e7df"})
    return result


def rowing_shell(output, previews):
    """Builds the single scull and its sculls. Examines the budget before the export."""
    reset()
    counts = shell.build(material("rowplay-neutral", "#8c9399", 0.5))
    total = shell.rendered_triangles(counts)
    if total > shell.TRIANGLE_BUDGET:
        raise ValueError(f"shell and oars: {total} triangles exceeds {shell.TRIANGLE_BUDGET}")
    shell.export(output)
    shell.validate(output)
    if previews:
        previews.mkdir(parents=True, exist_ok=True)
        shell.contact_sheet(previews / "shell-contact-sheet.png")
    return {"blender": bpy.app.version_string, "triangles": dict(counts, rendered=total),
            "budget": shell.TRIANGLE_BUDGET}


def skierg_pole(output):
    """Exports the SkiErg pole and ski. Examines the budget before the export."""
    counts = ski_pole.build(output.with_name("ski-equipment.blend"))
    total = sum(counts.values())
    if total > ski_pole.TRIANGLE_BUDGET:
        raise ValueError(f"ski equipment: {total} triangles exceeds {ski_pole.TRIANGLE_BUDGET}")
    ski_pole.export(output)
    ski_pole.validate(output)
    return {"blender": bpy.app.version_string, "triangles": dict(counts, total=total),
            "budget": ski_pole.TRIANGLE_BUDGET, "length": ski_pole.POLE_LENGTH,
            "skiLength": ski_pole.SKI_LENGTH}


def bicycle(output):
    """Exports the BikeErg bicycle. Examines the budget before the export."""
    counts = bike.build(output.with_name("bike.blend"))
    total = sum(counts.values())
    if total > bike.TRIANGLE_BUDGET:
        raise ValueError(f"bike: {total} triangles exceeds {bike.TRIANGLE_BUDGET}")
    bike.export(output)
    bike.validate(output)
    return {"blender": bpy.app.version_string, "triangles": dict(counts, total=total),
            "budget": bike.TRIANGLE_BUDGET}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=ROOT / "assets/replay/authored")
    parser.add_argument("--previews", type=Path, default=ROOT / "build/previews")
    parser.add_argument("--only", choices=("all", "shell", "ski-pole", "bike", "water", "environment", "impostors",
                                            "dressing", "ski-environment", "ski-impostors", "ski-dressing",
                                            "bike-dressing"),
                        default="all",
                        help="rebuild one part alone and re-pin it in MANIFEST.json: shell, "
                             "ski-pole, bike, "
                             "water or environment, impostors (the far bank's tree line), "
                             "dressing, ski-environment, ski-impostors (the cards of the SkiErg "
                             "ridges), ski-dressing, bike-dressing")
    parser.add_argument("--ski-course", type=json.loads,
                        help="the SkiErg course as JSON (piste::environment_contract); "
                             "`cargo xtask blender` gives it")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    if bpy.app.version[0] != 5:
        sys.exit("Blender 5 is required (any 5.x release); this is " + bpy.app.version_string)
    if args.only in ("all", "ski-environment", "ski-dressing") and args.ski_course is None:
        sys.exit("the ski environment and the ski dressing need --ski-course: run `cargo xtask blender`, which gives it from piste.rs")
    args.output.mkdir(parents=True, exist_ok=True)
    print("Blender", bpy.app.version_string, "seed", SEED)
    if args.only != "all":
        report = json.loads((args.output / "MANIFEST.json").read_text(encoding="utf-8"))
        if args.only == "shell":
            report["shell"] = rowing_shell(args.output / "rowing-shell.glb", args.previews)
            pinned = ["rowing-shell.glb"]
        elif args.only == "bike":
            report["bike"] = bicycle(args.output / "bike.glb")
            pinned = ["bike.blend", "bike.glb"]
        elif args.only == "ski-pole":
            report["skiPole"] = skierg_pole(args.output / "ski-pole.glb")
            pinned = ["ski-equipment.blend", "ski-pole.glb"]
        elif args.only == "water":
            report["water"] = water(args.output / "water-normal.png")
            pinned = ["water-normal.png"]
        elif args.only == "impostors":
            report["impostors"], pinned = impostors.build(args.output / "rowing-environment.blend", args.output)
        elif args.only == "ski-impostors":
            report["skiImpostors"], pinned = impostors.build_ski(args.output / "ski-environment.blend", args.output)
        elif args.only == "dressing":
            report["dressing"] = export_dressing.build(args.output / "rowing-dressing.blend", args.output)
            pinned = ["rowing-dressing.blend", "rowing-dressing.glb",
                      *(f"instances/dressing-{v}.xml" for v in export_dressing.VARIANTS)]
        elif args.only == "ski-environment":
            report["skiEnvironment"] = export_ski_environment.build(
                args.output / "ski-environment.blend", args.output, args.ski_course)
            pinned = ["ski-environment.blend", "ski-environment.glb", "ski-bough.png",
                      *(f"instances/ski-forest-{v}.xml" for v in export_ski_environment.VARIANTS)]
        elif args.only == "bike-dressing":
            report["bikeDressing"] = export_bike_dressing.build(args.output / "bike-dressing.blend", args.output)
            pinned = ["bike-dressing.blend", "bike-dressing.glb"]
        elif args.only == "ski-dressing":
            report["skiDressing"] = export_ski_dressing.build(
                args.output / "ski-dressing.blend", args.output, args.ski_course)
            pinned = ["ski-dressing.blend", "ski-dressing.glb",
                      *(f"instances/ski-dressing-{v}.xml" for v in export_ski_dressing.VARIANTS)]
        else:
            report["environment"] = export_environment.build(
                args.output / "rowing-environment.blend", args.output)
            pinned = ["rowing-environment.blend", "rowing-environment.glb",
                      *(f"instances/vegetation-{v}.xml" for v in export_environment.VARIANTS)]
        for name in pinned:
            data = (args.output / name).read_bytes()
            report["files"][name] = {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}
        report["files"] = dict(sorted(report["files"].items()))
        write_manifest(args.output, report)
        return
    water_report = water(args.output / "water-normal.png")
    triangles = buoy(args.output / "buoy.glb", args.previews)
    (args.output / "instances").mkdir(exist_ok=True)
    (args.output / "instances/course.xml").write_text(instance_table(placements()), encoding="utf-8",
                                                      newline="\n")
    shell_report = rowing_shell(args.output / "rowing-shell.glb", args.previews)
    pole_report = skierg_pole(args.output / "ski-pole.glb")
    bike_report = bicycle(args.output / "bike.glb")
    # These run last: each opens its source file and replaces the scene. The
    # dressing is first, because the environment export reads its footprints.
    dressing_report = export_dressing.build(args.output / "rowing-dressing.blend", args.output)
    environment_report = export_environment.build(args.output / "rowing-environment.blend", args.output)
    impostors_report, _ = impostors.build(args.output / "rowing-environment.blend", args.output)
    ski_environment_report = export_ski_environment.build(
        args.output / "ski-environment.blend", args.output, args.ski_course)
    ski_impostors_report, _ = impostors.build_ski(args.output / "ski-environment.blend", args.output)
    # The ski dressing reads the ground of the ski environment.
    ski_dressing_report = export_ski_dressing.build(
        args.output / "ski-dressing.blend", args.output, args.ski_course)
    bike_dressing_report = export_bike_dressing.build(args.output / "bike-dressing.blend", args.output)
    report = {"blender": bpy.app.version_string, "seed": SEED,
              "buoyTriangles": triangles, "buoyInstances": 256,
              "textureMax": 512, "shell": shell_report, "skiPole": pole_report, "bike": bike_report, "water": water_report,
              "environment": environment_report, "impostors": impostors_report, "dressing": dressing_report,
              "skiEnvironment": ski_environment_report, "skiImpostors": ski_impostors_report,
              "skiDressing": ski_dressing_report, "bikeDressing": bike_dressing_report,
              "files": pin_files(args.output)}
    report.update(carried_records(args.output / "MANIFEST.json"))
    write_manifest(args.output, report)


# Records of the pack that this script does not build. It copies them from
# the manifest that it replaces. The athlete record comes from
# `export_athlete.py` (ADR 0021). The pins include the athlete files.
CARRIED = ("athlete",)


def pin_files(output):
    """Returns each file of the pack, subfolders included, by its path from `output`.

    The approved source snapshot of the athlete is in `sources/`.
    """
    files = {}
    for path in sorted(p for p in output.rglob("*") if p.is_file()):
        name = path.relative_to(output).as_posix()
        if name == "MANIFEST.json":
            continue
        data = path.read_bytes()
        files[name] = {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}
    return files


def carried_records(manifest):
    """Returns the `CARRIED` records of the replaced manifest, if it has them."""
    if not manifest.is_file():
        return {}
    previous = json.loads(manifest.read_text(encoding="utf-8"))
    return {key: previous[key] for key in CARRIED if key in previous}


# The plain-Git budget of the authored pack (ADR 0011, ADR 0016, ADR 0021):
# 20 MiB, the same limit as in `asset_hashes.rs`. The pack contains the
# environment and dressing sources and outputs, and the athlete
# (approximately 6.0 MB).
PACK_BUDGET = 20 * 1024 * 1024


def write_manifest(output, report):
    if sum(f["bytes"] for f in report["files"].values()) > PACK_BUDGET:
        raise ValueError(f"authored pack exceeds {PACK_BUDGET} bytes")
    (output / "MANIFEST.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8", newline="\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
