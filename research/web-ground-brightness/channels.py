#!/usr/bin/env python3
"""R103: per patch (the boxes of T73's detail.py), the mean of each colour channel of a shot.

usage: python3 -I channels.py SHOT [SHOT...]
"""
import subprocess, sys
import numpy as np

BOXES = [('near_l', 60, 40, 20, 260), ('near_r', 80, 30, 460, 260), ('mid_r', 100, 20, 420, 190),
         ('mid_l', 80, 20, 120, 215), ('bank_l', 60, 15, 40, 165), ('fore', 400, 60, 120, 370)]

for path in sys.argv[1:]:
    raw = subprocess.run(['magick', path, '-resize', '640x448!', '-depth', '8', 'rgb:-'], check=True, capture_output=True).stdout
    a = np.frombuffer(raw, np.uint8).reshape(448, 640, 3).astype(float)
    cells = [f'{n} ' + '/'.join(f'{a[y0:y0 + h, x0:x0 + w, c].mean():5.1f}' for c in range(3)) for n, w, h, x0, y0 in BOXES]
    print(path.split('/')[-1][:12].ljust(12), '  '.join(cells))
