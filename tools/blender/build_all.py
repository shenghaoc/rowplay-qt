# SPDX-License-Identifier: GPL-3.0-or-later
"""Generate the Direction C assets. Run with Blender, arguments after --."""

import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import sys

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from common import contact_sheet, export, instance_table, linear, material, reset
from probes import bake
import export_dressing
import export_environment
import shell
import ski_pole
import sport_skies
from water import normals as water_field

SEED = 20260926
ROOT = Path(__file__).resolve().parents[2]


def sky(output, dark):
    scene = reset()
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 8
    scene.cycles.seed = SEED
    scene.render.resolution_x = 512
    scene.render.resolution_y = 256
    scene.render.resolution_percentage = 100
    world = bpy.data.worlds.new("blue-hour" if dark else "overcast")
    world.use_nodes = True
    scene.world = world
    nodes, links = world.node_tree.nodes, world.node_tree.links
    tex = nodes.new("ShaderNodeTexCoord")
    separate = nodes.new("ShaderNodeSeparateXYZ")
    links.new(tex.outputs["Normal"], separate.inputs[0])
    scale = nodes.new("ShaderNodeMath")
    scale.operation = "MULTIPLY_ADD"
    scale.inputs[1].default_value = 0.5
    scale.inputs[2].default_value = 0.5
    links.new(separate.outputs["Z"], scale.inputs[0])
    ramp = nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements.remove(ramp.color_ramp.elements[1])
    # Independent later-ambient palette: a bright cool horizon above darker water.
    colors = ("#424e61", "#aeb9cc", "#7e96b9") if dark else ("#747d7c", "#ccd0cf", "#e1e7eb")
    for i, (position, color) in enumerate(zip((0.0, 0.5, 1.0), colors)):
        elem = ramp.color_ramp.elements[0] if i == 0 else ramp.color_ramp.elements.new(position)
        elem.position = position
        elem.color = linear(color)
    links.new(scale.outputs[0], ramp.inputs[0])
    links.new(ramp.outputs["Color"], nodes["Background"].inputs["Color"])
    nodes["Background"].inputs["Strength"].default_value = 1.15
    cam_data = bpy.data.cameras.new("equirectangular")
    cam_data.type = "PANO"
    cam_data.panorama_type = "EQUIRECTANGULAR"
    cam = bpy.data.objects.new("equirectangular", cam_data)
    scene.collection.objects.link(cam)
    cam.rotation_euler = (math.pi / 2, 0, 0)
    scene.camera = cam
    scene.render.image_settings.file_format = "HDR"
    scene.render.filepath = str(output)
    bpy.ops.render.render(write_still=True)


def sport_sky(output, sky):
    """One SkiErg or BikeErg sky (sport_skies.py), written through Blender's
    image API as linear Radiance HDR and checked by reading it back."""
    reset()
    pixels = sport_skies.radiance(sky)
    height, width, _ = pixels.shape
    rgba = np.ones((height, width, 4), dtype=np.float32)
    rgba[:, :, :3] = pixels[::-1]  # Blender's pixel rows run bottom to top
    img = bpy.data.images.new(sky["name"], width, height, alpha=False, float_buffer=True)
    # Non-Color writes the floats as they are. With "Linear Rec.709", the
    # float image's default, Blender sRGB-encoded them on save.
    img.colorspace_settings.name = "Non-Color"
    img.pixels.foreach_set(rgba.ravel())
    img.filepath_raw = str(output)
    img.file_format = "HDR"
    img.save()
    return sport_skies.check_written(output, pixels)


def sport_skies_pack(output, balsam):
    """The four sport skies and their Qt-prefiltered probes (issue #67),
    with the inputs crates/rowplay-viewmodel/tests/baked_sky_inputs.rs pins."""
    record = {"generator": sport_skies.QT_SOURCE, "width": sport_skies.WIDTH,
              "height": sport_skies.HEIGHT, "skies": {}}
    names = []
    for sky in sport_skies.SKIES:
        name = sky["name"]
        error = sport_sky(output / f"{name}.hdr", sky)
        bake(output / f"{name}.hdr", output / f"{name}.ktx", balsam, ROOT / "build/blender-probes")
        inputs = {key: value for key, value in sky.items() if key != "name"}
        inputs["sunLatitude"] = float(inputs["sunLatitude"])
        inputs["sunLongitude"] = float(inputs["sunLongitude"])
        record["skies"][name] = dict(inputs, hdrError=round(error, 6))
        names += [f"{name}.hdr", f"{name}.ktx"]
    return record, names


def water(output):
    """The Phase 3 water normal (water.py), written through Blender's image API."""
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
    # Fixed world-space lane edges outside the oar sweep; preserve 26/30 m lanes.
    result = []
    for radius in (23.1, 33.3):
        for i in range(128):
            angle = i * 2 * math.pi / 128
            result.append({"position": [round(radius * math.sin(angle), 6), 0,
                                        round(radius * math.cos(angle), 6)],
                           "color": "#d77838" if i % 16 < 4 else "#e8e7df"})
    return result


def rowing_shell(output, previews):
    """The single scull and its sculls (Phase 2), budget-checked before export."""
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
    """The SkiErg pole at its length (Phase 6), budget-checked before export."""
    reset()
    counts = ski_pole.build(material("rowplay-neutral", "#8c9399", 0.5))
    total = sum(counts.values())
    if total > ski_pole.TRIANGLE_BUDGET:
        raise ValueError(f"ski pole: {total} triangles exceeds {ski_pole.TRIANGLE_BUDGET}")
    ski_pole.export(output)
    ski_pole.validate(output)
    return {"blender": bpy.app.version_string, "triangles": dict(counts, total=total),
            "budget": ski_pole.TRIANGLE_BUDGET, "length": ski_pole.POLE_LENGTH}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=ROOT / "assets/replay/authored")
    parser.add_argument("--previews", type=Path, default=ROOT / "build/previews")
    parser.add_argument("--balsam", default=os.environ.get("ROWPLAY_BALSAM", "balsam"))
    parser.add_argument("--only", choices=("all", "shell", "ski-pole", "water", "environment", "dressing",
                                            "sport-skies"),
                        default="all",
                        help="rebuild one part alone and re-pin it in MANIFEST.json: shell (Phase 2), "
                             "ski-pole (Phase 6), "
                             "water or environment (Phase 3), dressing (Phase 4), sport-skies (issue #67)")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    if bpy.app.version[0] != 5:
        sys.exit("Blender 5 is required (any 5.x release); this is " + bpy.app.version_string)
    args.output.mkdir(parents=True, exist_ok=True)
    print("Blender", bpy.app.version_string, "seed", SEED)
    if args.only != "all":
        report = json.loads((args.output / "MANIFEST.json").read_text(encoding="utf-8"))
        if args.only == "shell":
            report["shell"] = rowing_shell(args.output / "rowing-shell.glb", args.previews)
            pinned = ["rowing-shell.glb"]
        elif args.only == "ski-pole":
            report["skiPole"] = skierg_pole(args.output / "ski-pole.glb")
            pinned = ["ski-pole.glb"]
        elif args.only == "water":
            report["water"] = water(args.output / "water-normal.png")
            pinned = ["water-normal.png"]
        elif args.only == "sport-skies":
            report["sportSkies"], pinned = sport_skies_pack(args.output, args.balsam)
        elif args.only == "dressing":
            report["dressing"] = export_dressing.build(args.output / "rowing-dressing.blend", args.output)
            pinned = ["rowing-dressing.blend", "rowing-dressing.glb",
                      *(f"instances/dressing-{v}.xml" for v in export_dressing.VARIANTS)]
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
    sky(args.output / "overcast.hdr", False)
    sky(args.output / "blue-hour.hdr", True)
    for name in ("overcast", "blue-hour"):
        bake(args.output / f"{name}.hdr", args.output / f"{name}.ktx", args.balsam,
             ROOT / "build/blender-probes")
    sport_skies_report, _ = sport_skies_pack(args.output, args.balsam)
    water_report = water(args.output / "water-normal.png")
    triangles = buoy(args.output / "buoy.glb", args.previews)
    (args.output / "instances").mkdir(exist_ok=True)
    (args.output / "instances/course.xml").write_text(instance_table(placements()), encoding="utf-8",
                                                      newline="\n")
    shell_report = rowing_shell(args.output / "rowing-shell.glb", args.previews)
    pole_report = skierg_pole(args.output / "ski-pole.glb")
    # Last: each opens its source file in place of the scene. The dressing
    # goes first, since the environment's export reads its footprints.
    dressing_report = export_dressing.build(args.output / "rowing-dressing.blend", args.output)
    environment_report = export_environment.build(args.output / "rowing-environment.blend", args.output)
    report = {"blender": bpy.app.version_string, "seed": SEED,
              "buoyTriangles": triangles, "buoyInstances": 256,
              "textureMax": 512, "shell": shell_report, "skiPole": pole_report, "water": water_report,
              "environment": environment_report, "dressing": dressing_report,
              "sportSkies": sport_skies_report, "files": pin_files(args.output)}
    report.update(carried_records(args.output / "MANIFEST.json"))
    write_manifest(args.output, report)


# Records of the pack this script does not build, kept from the manifest it
# replaces: the athlete's, written by its own export
# (`export_athlete.py`, ADR 0021). Its files are pinned with the rest.
CARRIED = ("athlete",)


def pin_files(output):
    """Every file of the pack, in its folders too, by its path from `output`.

    The athlete's approved source snapshot lives in `sources/`.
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
    """The `CARRIED` records of the manifest being replaced, if any."""
    if not manifest.is_file():
        return {}
    previous = json.loads(manifest.read_text(encoding="utf-8"))
    return {key: previous[key] for key in CARRIED if key in previous}


# The authored pack's plain-Git budget (ADR 0011). Blender Phase 3 raised it
# from 4 to 6 MiB for the environment's source file and its outputs,
# Phase 4 to 8 MiB for the dressing's, and the baked SkiErg and BikeErg
# skies (issue #67, ADR 0016) to 13 MiB for their four probes and HDRs, and
# Phase 5.4's athlete (ADR 0021: the CC0 snapshot, the modelled source and
# its export, about 6.0 MB) to 20 MiB, the bound `asset_hashes.rs` checks.
PACK_BUDGET = 20 * 1024 * 1024


def write_manifest(output, report):
    if sum(f["bytes"] for f in report["files"].values()) > PACK_BUDGET:
        raise ValueError(f"authored pack exceeds {PACK_BUDGET} bytes")
    (output / "MANIFEST.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8", newline="\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
