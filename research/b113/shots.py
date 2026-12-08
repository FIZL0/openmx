#!/usr/bin/env python3
"""B113: pull Screenshot.png out of copy 2's slots 41 (R86, software), 42 (hardware), 43 (software),
make each a 640x448 raw rgb with ImageMagick, and print B107's patch means on each.

usage: python3 -I research/b113/shots.py OUTDIR
"""
import glob, subprocess, sys, zipfile
import numpy as np

out = sys.argv[1]
BOXES = [('near_l', 60, 40, 20, 260), ('near_r', 80, 30, 460, 260), ('mid_r', 100, 20, 420, 190),
         ('mid_l', 80, 20, 120, 215), ('bank_l', 60, 15, 40, 165)]
for slot, name in [(41, 'r86_soft'), (42, 'hard'), (43, 'soft')]:
    f = glob.glob(f'/home/rycs/runs/openmx/pcsx2/s2/PCSX2/savestates/*.{slot}.p2s')[0]
    open(f'{out}/{name}.png', 'wb').write(zipfile.ZipFile(f).read('Screenshot.png'))
    size = subprocess.run(['magick', 'identify', '-format', '%wx%h', f'{out}/{name}.png'],
                          capture_output=True, text=True).stdout
    subprocess.run(['magick', f'{out}/{name}.png', '-resize', '640x448!', '-depth', '8',
                    f'rgb:{out}/{name}.raw'], check=True)
    a = np.frombuffer(open(f'{out}/{name}.raw', 'rb').read(), np.uint8).reshape(448, 640, 3).astype(float)
    cells = []
    for b, w, h, x, y in BOXES:
        m = a[y:y + h, x:x + w].reshape(-1, 3).mean(0)
        cells.append(f'{b} {m[0]:.0f},{m[1]:.0f},{m[2]:.0f}')
    print(name, size, ' | '.join(cells))
