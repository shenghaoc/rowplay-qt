#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Rows of two deformation tables that differ, side by side.
    deform_diff.py BASE.txt OTHER.txt"""
import sys
def rows(path):
    out, joint = {}, None
    for line in open(path):
        if ': angle' in line:
            joint = line.split(':')[0]
        elif line.startswith('| ') and joint:
            c = [x.strip() for x in line.strip('|\n').split('|')]
            out[(joint, c[0])] = c[2]
    return out
a, b = rows(sys.argv[1]), rows(sys.argv[2])
worse = better = 0
for k in a:
    if a[k] != b.get(k):
        x = [float(v) for v in a[k].split('/')]; y = [float(v) for v in b[k].split('/')]
        s = sum(y) - sum(x); worse += s > 0; better += s < 0
        print(f'{k[0]:15s} {k[1]:15s} {a[k]:18s} -> {b[k]:18s} {s:+.1f}')
print('rows', len(a), 'worse', worse, 'better', better)
