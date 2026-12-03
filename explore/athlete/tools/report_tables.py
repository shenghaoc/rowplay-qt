#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Print REPORT.md's deformation tables and figures from the notes.

    python3 explore/athlete/tools/report_tables.py explore/athlete/notes

Reads the first round's `deform-metrics-*.json` (D1 to D3) and
`likeforlike.json` (D4 and D6). Left side unless a line says otherwise.

Every measured figure is truncated to the decimals shown, never rounded up
(AGENTS.md, "Operational lessons"): a share of 22.07 % prints as 22.0, an
angle of 61.9 degrees as 61. Corrective weights are driver values, not
measurements, and are rounded: the key pose's weight is 0.9999997 in float,
which truncation would print as 0.99.
"""
import json
import math
from pathlib import Path
import sys

ORDER = ['row-catch', 'row-middrive', 'row-finish', 'row-halfslide', 'ski-approach', 'ski-plant',
         'ski-pull', 'ski-release', 'ski-recovery', 'bike-top', 'bike-quarter']
LABEL = {'row-catch': 'row catch', 'row-middrive': 'row mid-drive', 'row-finish': 'row finish',
         'row-halfslide': 'row half-slide', 'ski-approach': 'SkiErg approach', 'ski-plant': 'SkiErg plant',
         'ski-pull': 'SkiErg pull', 'ski-release': 'SkiErg release', 'ski-recovery': 'SkiErg recovery',
         'bike-top': 'BikeErg top', 'bike-quarter': 'BikeErg quarter'}
FIXES = ['baseline', 'weights', 'correctives', 'both']
HELPERS = ['baseline', 'helper-half', 'helper-twist', 'helper-both', 'helper-twist-all', 'helper-both-all']
JOINTS = ('Elbow', 'Knee', 'Shoulder', 'Wrist')


def trunc(x, decimals):
    """Truncate toward zero; the tolerance absorbs binary noise such as 28.999999999999996."""
    scale = 10 ** decimals
    value = math.trunc(x * scale + math.copysign(1e-6, x)) / scale
    return f'{value:.{decimals}f}'


def pct(x):
    return trunc(x * 100, 1)


def deg(x, sign=False):
    text = trunc(x, 0)
    return ('+' + text if sign and x >= 0 else text) + '°'


def first_round(notes):
    """D1 to D3: the first report's tables, from the deform-metrics notes."""
    load = lambda name: {e['name'].removesuffix('-chase'): e
                         for e in json.loads((notes / f'deform-metrics-{name}.json').read_text())}
    base, smooth, sharp, morph = (load(n) for n in ('deform-baseline', 'weights-smooth',
                                                    'weights-sharpen', 'morph-radial'))
    # The probe's weights follow the sorted shape names (variants.py, apply_shape_keys.py).
    shapes = sorted(json.loads((notes / 'correctives-radial-summary.json').read_text())['shapes'])

    def cell(e, joint, bold=False):
        j = e['joints'][joint]
        thin = j['fractionThinnerThan80']
        share = '0 %' if thin == 0 else f'{pct(thin)} %'
        if bold and thin >= 0.15:
            share = f'**{share}**'
        return f"{deg(j['includedAngleDeg'])}, {trunc(j['thicknessRatio']['p05'], 2)}, {share}"

    print('\nD1. Baseline: angle, p05 thickness ratio, thin share\n')
    print('| Phase | Elbow (angle, p05, thin) | Knee | Shoulder | Wrist |')
    print('|---|---|---|---|---|')
    for phase in base:
        print(f'| {LABEL[phase]} | ' + ' | '.join(cell(base[phase], 'Left' + j, True) for j in JOINTS) + ' |')
    hips = max(e['joints'][s + 'Hip']['fractionThinnerThan80'] for e in base.values() for s in ('Left', 'Right'))
    print(f'\nhips, worst thin share over both sides and all phases: {pct(hips)} %')
    region = lambda e, r, k: e['regions'][r][k]
    pelvis = [region(e, 'pelvis', 'compressedBelowHalf') for e in base.values()]
    print(f"compressed below half: pelvis {pct(min(pelvis))}-{pct(max(pelvis))} %, "
          f"shoulders up to {pct(max(region(e, 'shoulders', 'compressedBelowHalf') for e in base.values()))} %, "
          f"BikeErg palms {pct(region(base['bike-quarter'], 'palms', 'compressedBelowHalf'))} %, "
          f"digits {pct(region(base['bike-quarter'], 'digits', 'compressedBelowHalf'))} %")

    rows = [('elbow', 'row-finish'), ('elbow', 'ski-plant'), ('knee', 'row-catch'), ('knee', 'ski-plant'),
            ('knee', 'ski-release'), ('knee', 'bike-quarter')]
    short = lambda e, joint: (f"{trunc(e['joints'][joint]['thicknessRatio']['p05'], 2)}, "
                              f"{pct(e['joints'][joint]['fractionThinnerThan80'])} %")
    print('\nD2. Weights only\n')
    print('| Hinge, phase | Baseline p05, thin | Smoothed (wider blend) | Sharpened (narrower blend) |')
    print('|---|---|---|---|')
    for hinge, phase in rows:
        joint = 'Left' + hinge.capitalize()
        angle = deg(base[phase]['joints'][joint]['includedAngleDeg'])
        print(f'| {hinge}, {LABEL[phase]} ({angle}) | {short(base[phase], joint)} | '
              f'{short(smooth[phase], joint)} | **{short(sharp[phase], joint)}** |')
    stretch = lambda e, r: pct(region(e, r, 'stretchedOverTwo'))
    print(f"stretched over 2x, row finish: forearms {stretch(base['row-finish'], 'forearms')} -> "
          f"{stretch(sharp['row-finish'], 'forearms')} %, upper arms {stretch(base['row-finish'], 'upper_arms')} -> "
          f"{stretch(sharp['row-finish'], 'upper_arms')} %")
    deep = ['row-catch', 'ski-plant', 'ski-release', 'bike-quarter']
    print('shins, deep knee flexion: ' + ', '.join(
        f"{LABEL[p]} {stretch(base[p], 'shins')} -> {stretch(sharp[p], 'shins')} %" for p in deep))

    print('\nD3. The first corrective probe (weight in parentheses)\n')
    print('| Hinge, phase (weight) | Baseline p05, thin | Correctives | Sharpened weights |')
    print('|---|---|---|---|')
    for hinge, phase in rows:
        joint = 'Left' + hinge.capitalize()
        weight = morph[phase]['morphWeights'][shapes.index('corrective_' + joint)]
        print(f'| {hinge}, {LABEL[phase]} ({weight:.2f}) | {short(base[phase], joint)} | '
              f'{short(morph[phase], joint)} | {short(sharp[phase], joint)} |')
    print(f"stretched over 2x with the probe: forearms at the row finish {stretch(morph['row-finish'], 'forearms')} %, "
          'shins ' + ', '.join(f"{LABEL[p]} {stretch(morph[p], 'shins')} %" for p in deep))


def like_for_like(data):
    rows = {r['phase']: r for r in data['phases']}
    for joint in JOINTS:
        key = 'Left' + joint
        rotary = joint in ('Shoulder', 'Wrist')
        print(f'\nD4. {joint} (left), thin / stretched, %\n')
        print('| Phase | ' + ('Swing, twist' if rotary else 'Angle') +
              ' | Baseline | Weights only | Correctives only (weight) | Weights + correctives |')
        print('|---|---|---|---|---|---|')
        for phase in ORDER:
            r = rows[phase]
            cells = []
            for v in FIXES:
                e = r['variants'][v]['joints'][key]
                cell = f"{pct(e['thin'])} / {pct(e['stretched'])}"
                if v == 'correctives':
                    w = r['variants'][v].get('morphWeights', {}).get('corrective_' + key)
                    cell += f' ({w:.2f})' if w is not None else ''
                cells.append(cell)
            if rotary:
                rot = r['rotations'][key]
                angle = f"{deg(rot['swingDeg'])}, {deg(rot['twistDeg'], sign=True)}"
            else:
                angle = deg(r['angles'][key])
            print(f'| {LABEL[phase]} | {angle} | ' + ' | '.join(cells) + ' |')
    print('\nD4. Folded skin (left), % of the near-joint area: baseline / weights / correctives / both\n')
    print('| Phase | Elbow | Knee | Shoulder | Wrist |')
    print('|---|---|---|---|---|')
    for phase in ORDER:
        r = rows[phase]
        cells = [' / '.join(pct(r['variants'][v]['joints']['Left' + j]['folded']) for v in FIXES) for j in JOINTS]
        print(f'| {LABEL[phase]} | ' + ' | '.join(cells) + ' |')
    print('\nD4. Right side against left, thin share, largest difference in points')
    for joint in JOINTS:
        worst = max((abs(r['variants'][v]['joints']['Left' + joint]['thin'] -
                         r['variants'][v]['joints']['Right' + joint]['thin']), r['phase'], v)
                    for r in data['phases'] for v in FIXES)
        print(f'{joint}: {pct(worst[0])} ({worst[1]}, {worst[2]})')
    if 'helper-half' not in data['variants']:
        return
    print('\nD6. Shoulder (left) prototypes, thin / stretched / folded, %\n')
    print('| Phase | ' + ' | '.join(HELPERS) + ' |')
    print('|---|' + '---|' * len(HELPERS))
    for phase in ORDER:
        r = rows[phase]
        cells = []
        for v in HELPERS:
            e = r['variants'][v]['joints']['LeftShoulder']
            cells.append(f"{pct(e['thin'])} / {pct(e['stretched'])} / {pct(e['folded'])}")
        print(f'| {LABEL[phase]} | ' + ' | '.join(cells) + ' |')
    print('\nD6. Collateral (shoulder, upper-arm, chest and torso regions, both sides): '
          'stretched > 2x / expanded > 2x / compressed < 0.5, % of area\n')
    names = FIXES + HELPERS[1:]
    print('| Phase | ' + ' | '.join(names) + ' |')
    print('|---|' + '---|' * len(names))
    for phase in ORDER:
        r = rows[phase]
        cells = []
        for v in names:
            c = r['variants'][v]['collateral']
            cells.append(f"{pct(c['stretched'])} / {pct(c['expanded'])} / {pct(c['compressed'])}")
        print(f'| {LABEL[phase]} | ' + ' | '.join(cells) + ' |')
    for v in HELPERS[1:]:
        info = data['variants'][v]
        print(f"{v}: max influences {info['maxInfluences']}, vertices over four {info['verticesOverFour']}")
    for name, check in data.get('driverCheck', {}).items():
        print(f"driver check {name}: {check['frames']} frames, max |native - CPU| {check['maxAbsDifference']:.2e}")


def main():
    notes = Path(sys.argv[1])
    first_round(notes)
    like_for_like(json.loads((notes / 'likeforlike.json').read_text()))


main()
