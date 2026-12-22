#!/usr/bin/env python3
"""T73: per patch of a 640x448 free09 shot, the grey mean and the fine-grain energy (the std of the pixel
minus a 5x5 box blur). The near detail map adds fine grain on the ground near the rider.

usage: python3 -I detail.py SHOT [SHOT...]
"""
import subprocess, sys
import numpy as np

BOXES = [('sky', 200, 30, 220, 20), ('near_l', 60, 40, 20, 260), ('near_r', 80, 30, 460, 260),
         ('mid_r', 100, 20, 420, 190), ('mid_l', 80, 20, 120, 215), ('bank_l', 60, 15, 40, 165),
         ('fore', 400, 60, 120, 370)]


def load(path):
    raw = subprocess.run(['magick', path, '-resize', '640x448!', '-depth', '8', '-colorspace', 'gray', 'gray:-'],
                         check=True, capture_output=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(448, 640).astype(float)


def blur(a, r=2):
    k = 2 * r + 1
    p = np.pad(a, r, mode='edge')
    c = np.pad(np.cumsum(np.cumsum(p, 0), 1), ((1, 0), (1, 0)))
    return (c[k:, k:] - c[:-k, k:] - c[k:, :-k] + c[:-k, :-k]) / (k * k)


for path in sys.argv[1:]:
    g = load(path)
    hp = g - blur(g)
    cells = [f'{name} {g[y0:y0 + h, x0:x0 + w].mean():5.1f}/{hp[y0:y0 + h, x0:x0 + w].std():4.2f}'
             for name, w, h, x0, y0 in BOXES]
    print(path.split('/')[-1][:14].ljust(14), '  '.join(cells))
