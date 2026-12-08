#!/usr/bin/env python3
"""B117b: the port's free09 patch means (B107's boxes, research/r87/split.py) in two 640x448 shots,
and after/before per patch. The task's check: 0.92-0.96 on near_l, near_r, mid_r and mid_l.

usage: python3 -I research/b117b/patches.py BEFORE.png AFTER.png
"""
import subprocess, sys
import numpy as np

BOXES = [('near_l', 60, 40, 20, 260), ('near_r', 80, 30, 460, 260), ('mid_r', 100, 20, 420, 190),
         ('mid_l', 80, 20, 120, 215), ('bank_l', 60, 15, 40, 165)]


def load(path):
    raw = subprocess.run(['magick', path, '-resize', '640x448!', '-depth', '8', 'rgb:-'], check=True, capture_output=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(448, 640, 3).astype(float)


before, after = load(sys.argv[1]), load(sys.argv[2])
fails = 0
for name, w, h, x0, y0 in BOXES:
    b, a = before[y0:y0 + h, x0:x0 + w].mean((0, 1)), after[y0:y0 + h, x0:x0 + w].mean((0, 1))
    r = a.sum() / b.sum()
    checked = name != 'bank_l'
    ok = 0.92 <= r <= 0.96
    fails += checked and not ok
    print(f'{name:7} before {",".join("%.1f" % c for c in b)} after {",".join("%.1f" % c for c in a)} '
          f'after/before {r:.3f} ({",".join("%.3f" % c for c in a / b)}){"" if not checked else " ok" if ok else " OUT"}')
print('check:', 'pass' if not fails else f'{fails} out of 0.92-0.96')
