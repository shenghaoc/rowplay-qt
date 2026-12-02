# SPDX-License-Identifier: GPL-3.0-or-later
# Pixel statistics of a before/after capture pair (PPM).
import sys
import numpy as np

def ppm(path):
    data = open(path, "rb").read()
    parts, pos = [], 0
    while len(parts) < 4:
        while data[pos:pos+1].isspace(): pos += 1
        if data[pos:pos+1] == b"#":
            pos = data.index(b"\n", pos) + 1; continue
        end = pos
        while not data[end:end+1].isspace(): end += 1
        parts.append(data[pos:end]); pos = end
    pos += 1
    w, h = int(parts[1]), int(parts[2])
    return np.frombuffer(data, np.uint8, w*h*3, pos).reshape(h, w, 3).astype(int)

a, b = ppm(sys.argv[1]), ppm(sys.argv[2])
d = np.abs(a - b).max(axis=-1)
h, w = d.shape
print(f"{w}x{h}  differing {np.count_nonzero(d)} px ({np.count_nonzero(d)/d.size:.1%})  max delta {d.max()}")
hist = np.bincount(d.ravel())
print("delta histogram:", {i: int(c) for i, c in enumerate(hist) if c})
for t in (3, 4, 6):
    ys, xs = np.nonzero(d > t)
    if len(ys):
        print(f"delta>{t}: {len(ys)} px, bbox x {xs.min()}..{xs.max()} y {ys.min()}..{ys.max()}")
# Per horizontal band of 10 % height: mean signed difference (after - before), per channel
for i in range(10):
    y0, y1 = i*h//10, (i+1)*h//10
    sd = (b[y0:y1] - a[y0:y1]).reshape(-1, 3).mean(axis=0)
    mb = a[y0:y1].reshape(-1, 3).mean(axis=0)
    print(f"band {i}: rows {y0}-{y1}  before mean {mb.round(1)}  after-before {sd.round(2)}  max|d| {d[y0:y1].max()}")
