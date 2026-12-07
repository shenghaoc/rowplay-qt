# SPDX-License-Identifier: GPL-3.0-or-later
"""Write the committed record of athlete captures: panels and small tables.

Run after `capture_athlete.py`, `athlete_masks.py` and `athlete_skin.py`:

    python3 tools/blender/athlete_record.py build/athlete-light \\
      docs/evidence/<record>/light

The capture's directory keeps everything the tools wrote. The record keeps
what a reader needs and the tools cannot cheaply recompute from the
repository alone, and nothing more:

- `<sport>-panel.jpg`: per sample, the chase view and each hand (plus the
  whole athlete from the front and side when the capture took them), cut
  from the native grabs and labelled. A panel is a derivative for review;
  no measurement reads it.
- `skin.csv`: per sample, hand and region, the deformed skin's distance to
  the equipment's triangles and to its proxy, each fingertip's
  distance to its own skin and to the equipment, and the palm landmark's.
- `silhouettes.csv`: per hand mask, the native and CPU silhouettes and
  their IoU.
- `deformation.csv`: per sample and body region, the triangles' area ratio
  and stretch.
- `manifest.json`: the capture's manifest, one key per line, with paths
  inside the repository written from its root (`./`) and the home
  directory written `~`, with `/` separators on every OS.

The record directory holds one capture's record: a run replaces every file
an earlier run wrote there, and refuses a directory holding anything else.

The raw grabs, transform palettes, masks and full JSON stay in `build/`.
"""
import argparse
import csv
import json
from pathlib import Path
import re
from urllib.parse import unquote

from capture_contact import SAMPLES

SPORTS = {1001: 'row', 1003: 'ski', 1004: 'bike'}
TILE = 420
FONT = Path('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf')


def font(size):
    """DejaVu Sans where installed, Pillow's own font otherwise."""
    from PIL import ImageFont
    return ImageFont.truetype(str(FONT), size) if FONT.is_file() else ImageFont.load_default(size)


def tile(path, label):
    """One grab, scaled to the tile width, with its name on it."""
    from PIL import Image, ImageDraw  # only the panels need Pillow
    image = Image.open(path)
    if image.mode != 'RGBA' or image.getextrema()[3][0] != 255:
        raise ValueError(f'{path.name}: the grab is not opaque; its colours cannot be read')
    image = image.convert('RGB')
    image = image.resize((TILE, round(image.height * TILE / image.width)), Image.LANCZOS)
    draw = ImageDraw.Draw(image)
    text = font(15)
    box = draw.textbbox((8, 6), label, font=text)
    draw.rectangle((box[0] - 4, box[1] - 3, box[2] + 4, box[3] + 3), fill=(0, 0, 0))
    draw.text((8, 6), label, font=text, fill=(255, 255, 255))
    return image


def panels(capture, record, expected):
    """One panel per sport: a row per sample, a column per view."""
    from PIL import Image
    written = []
    for workout, samples in SAMPLES.items():
        rows = []
        for name, step in samples:
            views = [view for view in ('chase', 'front', 'side', 'left', 'right')
                     if f'{name}-{view}' in expected]
            if views:
                rows.append([tile(capture / f'{name}-{view}.png', f'{name} (step {step}) {view}')
                             for view in views])
        if not rows:
            continue
        width = max(len(row) for row in rows) * TILE
        heights = [max(t.height for t in row) for row in rows]
        sheet = Image.new('RGB', (width, sum(heights)), (255, 255, 255))
        y = 0
        for row, height in zip(rows, heights):
            for x, image in enumerate(row):
                sheet.paste(image, (x * TILE, y))
            y += height
        path = record / f'{SPORTS[workout]}-panel.jpg'
        sheet.save(path, quality=85, optimize=True)
        written.append(path.name)
    return written


def write_csv(path, header, rows):
    with path.open('w', encoding='utf-8', newline='\n') as handle:
        writer = csv.writer(handle, lineterminator='\n')
        writer.writerow(header)
        writer.writerows(rows)


def number(value, digits=3):
    return '' if value is None else f'{value:.{digits}f}'


def skin_rows(skin):
    """A row per sample, hand and region.

    A digit's row ends with its fingertip helper's distances, the palm's
    with its contract landmark's; the other two columns stay empty.
    """
    for sample in skin:
        for hand, report in sample['hands'].items():
            for region, row in report['regions'].items():
                palm = region == 'Palm'
                yield [sample['name'].removesuffix('-chase'), hand, region, row['triangles'],
                       number(row['actual_min_mm']), number(row['actual_p05_mm']),
                       number(row['actual_fraction_within_2mm'], 4),
                       number(row['proxy_min_signed_mm']),
                       number(row['proxy_penetration_fraction'], 4),
                       number(row.get('terminal_to_own_skin_mm')),
                       number(row.get('terminal_to_equipment_mm')),
                       number(report.get('palm_landmark_to_palm_skin_mm') if palm else None),
                       number(report.get('palm_landmark_to_equipment_mm') if palm else None)]


def deformation_rows(deformation):
    for sample in deformation:
        for region, row in sample['regions'].items():
            yield [sample['name'].removesuffix('-chase'), region, row['triangles'],
                   number(row['area_ratio'].get('min'), 4), number(row['area_ratio'].get('median'), 4),
                   number(row['area_ratio'].get('max'), 4), number(row['min_stretch'].get('min'), 4),
                   number(row['max_stretch'].get('max'), 4),
                   number(row['rest_area_fraction_compressed_below_half'], 5),
                   number(row['rest_area_fraction_stretched_over_two'], 5)]


REPOSITORY = Path(__file__).resolve().parents[2]
GENERATED = {'skin.csv', 'silhouettes.csv', 'deformation.csv', 'manifest.json',
             *(f'{sport}-panel.jpg' for sport in SPORTS.values())}


def portable(value, roots=None):
    """The manifest with no machine's directories in it.

    Paths in the repository are written from its root (`./`) and the rest
    of the home directory as `~`, with `/` separators on every OS, so the
    record names no checkout or user and reads the same wherever it was
    made. Paths are compared by their parts, so a root is replaced only
    where it is a whole leading part: beside a checkout at `~/rowplay-qt`,
    `~/rowplay-qt-target` stays a sibling. A `file://` URL's path (Cargo's
    package id) is replaced the same way.
    """
    roots = roots or ((REPOSITORY, '.'), (Path.home(), '~'))

    def short_path(text):
        for root, short in roots:
            try:
                rest = Path(text).relative_to(root)
            except ValueError:
                continue
            return short if rest == Path() else f'{short}/{rest.as_posix()}'
        return None

    def string(text):
        url = re.fullmatch(r'([a-z+]*file://)(/[^#?]*)(.*)', text, re.DOTALL)
        if url:
            scheme, location, tail = url.groups()
            location = unquote(location)
            # A file URL writes a drive path as /C:/...
            if re.match(r'/[A-Za-z]:', location):
                location = location[1:]
            short = short_path(location)
            return text if short is None else scheme + short + tail
        short = short_path(text)
        return text if short is None else short

    def walk(item):
        if isinstance(item, str):
            return string(item)
        if isinstance(item, list):
            return [walk(v) for v in item]
        if isinstance(item, dict):
            return {string(k): walk(v) for k, v in item.items()}
        return item

    return walk(value)


def prepare_record(record):
    """An empty record directory: the files an earlier run wrote are removed,
    and anything else in it is refused, so one record never mixes captures."""
    record.mkdir(parents=True, exist_ok=True)
    entries = sorted(record.iterdir())
    for entry in entries:
        if entry.name not in GENERATED or not entry.is_file():
            raise ValueError(f'{record}: {entry.name} is not part of a generated record; '
                             'write the record into an empty directory')
    for entry in entries:
        entry.unlink()


def manifest_lines(manifest):
    keys = list(manifest)
    lines = ['{'] + [json.dumps(key) + ':' + json.dumps(manifest[key], separators=(',', ':'))
                     + (',' if i + 1 < len(keys) else '') for i, key in enumerate(keys)] + ['}']
    return '\n'.join(lines) + '\n'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('capture', type=Path)
    parser.add_argument('record', type=Path)
    args = parser.parse_args()
    capture = args.capture.resolve()
    manifest = json.loads((capture / 'manifest.json').read_text(encoding='utf-8'))
    prepare_record(args.record)
    written = panels(capture, args.record, set(manifest['expected']))
    silhouettes = json.loads((capture / 'skin-validation.json').read_text(encoding='utf-8'))
    write_csv(args.record / 'silhouettes.csv',
              ['mask', 'native_pixels', 'cpu_pixels', 'iou', 'alpha_min'],
              [[r['name'], r['native_pixels'], r['cpu_pixels'], number(r['iou'], 4), r['alpha_min']]
               for r in silhouettes])
    write_csv(args.record / 'deformation.csv',
              ['sample', 'region', 'triangles', 'area_ratio_min', 'area_ratio_median',
               'area_ratio_max', 'min_stretch_min', 'max_stretch_max',
               'rest_area_compressed_below_half', 'rest_area_stretched_over_two'],
              deformation_rows(json.loads((capture / 'deformation.json').read_text(encoding='utf-8'))))
    written += ['silhouettes.csv', 'deformation.csv']
    if (capture / 'skin.json').is_file():
        write_csv(args.record / 'skin.csv',
                  ['sample', 'hand', 'region', 'triangles', 'equipment_min_mm', 'equipment_p05_mm',
                   'fraction_within_2mm', 'proxy_min_signed_mm', 'proxy_penetration_fraction',
                   'tip_to_own_skin_mm', 'tip_to_equipment_mm', 'palm_landmark_to_skin_mm',
                   'palm_landmark_to_equipment_mm'],
                  skin_rows(json.loads((capture / 'skin.json').read_text(encoding='utf-8'))))
        written.append('skin.csv')
    (args.record / 'manifest.json').write_text(manifest_lines(portable(manifest)), encoding='utf-8', newline='\n')
    written.append('manifest.json')
    print('\n'.join(written))


if __name__ == '__main__':
    main()
