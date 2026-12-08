#!/usr/bin/env python3
"""R87: patch means of poke.py's slots 47-51, and each as a ratio of the control (slot 47).

usage: python3 -I research/r87/pokes.py OUTDIR
"""
import glob, io, subprocess, sys, zipfile
import numpy as np

BOXES = [('near_l', 60, 40, 20, 260), ('near_r', 80, 30, 460, 260), ('mid_r', 100, 20, 420, 190),
         ('mid_l', 80, 20, 120, 215), ('bank_l', 60, 15, 40, 165)]
control = None
for slot in range(47, 52):
    f = glob.glob(f'/home/rycs/runs/openmx/pcsx2/s2/PCSX2/savestates/*.{slot}.p2s')[0]
    png = zipfile.ZipFile(f).read('Screenshot.png')
    rgb = subprocess.run(['magick', 'png:-', '-resize', '640x448!', '-depth', '8', 'rgb:-'], input=png,
                         capture_output=True, check=True).stdout
    open(f'{sys.argv[1]}/{slot}.png', 'wb').write(png)
    a = np.frombuffer(rgb, np.uint8).reshape(448, 640, 3).astype(float)
    means = np.array([a[y:y + h, x:x + w].reshape(-1, 3).mean(0) for _, w, h, x, y in BOXES])
    control = means if control is None else control
    print(slot, ' | '.join(f'{b[0]} {m[0]:.0f},{m[1]:.0f},{m[2]:.0f} ({(m / c).mean():.2f})'
                           for b, m, c in zip(BOXES, means, control)))
