#!/usr/bin/env python3
"""B114: the port's paint target against the original's, window by window: how well they line up
where they are, the whole-texel shift that lines them up best, and the brightness ratio at both.

usage: python3 -I research/b114/localshift.py DIR
DIR holds target.raw (the original's, as research/r87/split.py writes it) and port_target.raw
(research/r87/probe.rs), both 512x832 rgb.
"""
import sys
import numpy as np

d = sys.argv[1]
o = np.fromfile(f'{d}/target.raw', np.uint8).reshape(832, 512, 3).astype(float)
p = np.fromfile(f'{d}/port_target.raw', np.uint8).reshape(832, 512, 3).astype(float)


def corr(a, b):
    a, b = a - a.mean(), b - b.mean()
    return float((a * b).sum() / (np.linalg.norm(a) * np.linalg.norm(b) + 1e-9))


# (u0, u1, v0, v1); near_r, near_l and mid_r are R87's patches with a margin.
WINDOWS = [('near_r', (262, 294, 690, 728)), ('near_l', (208, 240, 690, 735)), ('mid_r', (270, 304, 584, 638)),
           ('rows150', (40, 470, 120, 220)), ('rows480', (40, 470, 480, 600)), ('rows620', (40, 470, 620, 730))]
for name, (u0, u1, v0, v1) in WINDOWS:
    want = o[v0:v1, u0:u1, 0]
    best = max((corr(want, p[v0 + dv:v1 + dv, u0 + du:u1 + du, 0]), du, dv)
               for du in range(-24, 25) for dv in range(-24, 25))
    _, du, dv = best
    mean = o[v0:v1, u0:u1].mean((0, 1))
    here = p[v0:v1, u0:u1].mean((0, 1)) / mean
    shifted = p[v0 + dv:v1 + dv, u0 + du:u1 + du].mean((0, 1)) / mean
    print(f'{name:8} corr here {corr(want, p[v0:v1, u0:u1, 0]):.2f} best {best[0]:.2f} at du {du} dv {dv}'
          f' | ratio here {np.round(here, 3)} shifted {np.round(shifted, 3)}')
