#!/usr/bin/env python3
"""B113: B107's patch means of any pictures (resized to 640x448), and each one's ratio to the first.

usage: python3 -I research/b113/patches.py ORIGINAL.png PORT.png [MORE.png ...]
"""
import subprocess, sys
import numpy as np

BOXES = [('near_l', 60, 40, 20, 260), ('near_r', 80, 30, 460, 260), ('mid_r', 100, 20, 420, 190),
         ('mid_l', 80, 20, 120, 215), ('bank_l', 60, 15, 40, 165)]


def load(path):
    raw = subprocess.run(['magick', path, '-resize', '640x448!', '-depth', '8', 'rgb:-'],
                         capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(448, 640, 3).astype(float)


def means(a):
    return [a[y:y + h, x:x + w].reshape(-1, 3).mean(0) for _, w, h, x, y in BOXES]


base = means(load(sys.argv[1]))
for path in sys.argv[1:]:
    m = means(load(path))
    cells = [f'{b[0]} {v[0]:.0f},{v[1]:.0f},{v[2]:.0f} ({v[0]/o[0]:.2f},{v[1]/o[1]:.2f},{v[2]/o[2]:.2f})'
             for b, v, o in zip(BOXES, m, base)]
    print(path.rsplit('/', 1)[-1], ' | '.join(cells))
