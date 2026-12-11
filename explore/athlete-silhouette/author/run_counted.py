# SPDX-License-Identifier: GPL-3.0-or-later
# Run a steps file with an intersection count after every press (diagnostic).
import bpy, numpy as np
A = bpy.app.driver_namespace['author']
counts = []
def counted(fn):
    def inner(*a, **k):
        e = fn(*a, **k)
        s, _ = A['overlaps'](A['positions']())
        d = np.linalg.norm(A['positions']() - A['REST0'], axis=1) * 1000
        counts.append((e['name'], e['verticesMoved'], len(s - A['OV0']), round(float(d[A['HEM']].max()), 3)))
        return e
    return inner
fake = dict(A)
fake['fatten'] = counted(A['fatten']); fake['scale_loop'] = counted(A['scale_loop'])
fake['both'] = lambda name, point, mm, size, **kw: [fake['fatten'](name + 'Left', point, mm, size, **kw), fake['fatten'](name + 'Right', (-point[0], point[1], point[2]), mm, size, **kw)]
exec(open(STEPS).read().replace("bpy.app.driver_namespace['author']", "FAKE"), {'bpy': bpy, 'FAKE': fake})
