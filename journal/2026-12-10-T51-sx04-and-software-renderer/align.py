#!/usr/bin/env python3
"""T35: how well the dune ripples (the detail map) of two 640x480 shots line up.

    python3 -I align.py ORIGINAL.gray OPENMX.gray X Y W H [OLD_SCALE]

(T51's copy of T35's script: OLD_SCALE, when given, replaces the 1.78x old-rule scale.)

Each .gray is 640x480 8-bit grey (`magick IN -resize 640x480! -colorspace gray -depth 8 gray:OUT`).
Both crops are high-passed (less a 9x9 box blur) so lighting and fog drop out and only the fine
pattern is left, then correlated at shifts of -12..12 px and at openmx's crop scaled about its middle
(old rule: a repeat of 27 ft where it should be 48 ft gives a pattern 48/27 = 1.78 times as dense).
"""
import sys
import numpy as np

a = np.fromfile(sys.argv[1], np.uint8).reshape(480, 640).astype(float)
b = np.fromfile(sys.argv[2], np.uint8).reshape(480, 640).astype(float)
x, y, w, h = map(int, sys.argv[3:7])


def high(img):
    k = 4
    p = np.pad(img, k, mode='edge')
    c = np.cumsum(np.cumsum(p, 0), 1)
    c = np.pad(c, ((1, 0), (1, 0)))
    n = 2 * k + 1
    box = (c[n:, n:] - c[:-n, n:] - c[n:, :-n] + c[:-n, :-n]) / n / n
    return img - box


def ncc(p, q):
    p = p - p.mean()
    q = q - q.mean()
    return float((p * q).sum() / np.sqrt((p * p).sum() * (q * q).sum()))


ha, hb = high(a), high(b)
ref = ha[y:y + h, x:x + w]
best = max(((ncc(ref, hb[y + dy:y + dy + h, x + dx:x + dx + w]), dx, dy)
            for dy in range(-12, 13) for dx in range(-12, 13)))
print(f'no shift: {ncc(ref, hb[y:y + h, x:x + w]):.3f}; best {best[0]:.3f} at dx {best[1]} dy {best[2]}')
far = [ncc(ref, hb[y + dy:y + dy + h, x + dx:x + dx + w])
       for dy in range(-12, 13, 6) for dx in range(-12, 13, 6) if abs(dx) + abs(dy) >= 12]
print(f'shifted 12 px or more: mean {np.mean(far):.3f}, max {max(far):.3f}')
# T51: a 7th argument (after the two files and x y w h) gives the old rule's scale (SX04: the old 56 ft repeat against 14 ft is 0.25x).
scales = (float(sys.argv[7]), 1 / float(sys.argv[7])) if len(sys.argv) > 7 else (48 / 27, 27 / 48)
for s in scales:
    yy, xx = np.mgrid[0:h, 0:w]
    sy = np.clip(((yy - h / 2) * s + h / 2 + y).round().astype(int), 0, 479)
    sx = np.clip(((xx - w / 2) * s + w / 2 + x).round().astype(int), 0, 639)
    print(f'openmx scaled {s:.2f}x: {ncc(ref, hb[sy, sx]):.3f}')
