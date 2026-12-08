#!/usr/bin/env python3
"""B119: the original's paint target against one or more of the port's, by 128-row band and by
R87's patches, with how well the fine pattern lines up (correlation of the red channel after a
16-texel box blur is taken off) and how far the 32x32 blocks spread.

usage: python3 -I research/b119/compare.py DIR [port_target.raw ...]
DIR holds target.raw (research/r87/split.py, or research/b107/vram.py's page 238 picture).
"""
import sys
import numpy as np

d = sys.argv[1]
names = sys.argv[2:] or ['port_target.raw']
o = np.fromfile(f'{d}/target.raw', np.uint8).reshape(832, 512, 3).astype(float)


def box(a, r):
    c = np.cumsum(np.cumsum(np.pad(a, ((r + 1, r), (r + 1, r), (0, 0)), mode='edge'), 0), 1)
    return (c[2 * r + 1:, 2 * r + 1:] - c[:-2 * r - 1, 2 * r + 1:] - c[2 * r + 1:, :-2 * r - 1] + c[:-2 * r - 1, :-2 * r - 1]) / (2 * r + 1) ** 2


def corr(a, b):
    a, b = a - a.mean(), b - b.mean()
    return float((a * b).sum() / (np.linalg.norm(a) * np.linalg.norm(b) + 1e-9))


PATCHES = [('near_r', 271, 285, 698, 721), ('near_l', 208, 240, 690, 735), ('mid_r', 270, 304, 584, 638)]
ofine = o - box(o, 8)
for n in names:
    p = np.fromfile(f'{d}/{n}', np.uint8).reshape(832, 512, 3).astype(float)
    pfine = p - box(p, 8)
    print(f'== {n}')
    for lo in range(96, 832, 128):
        hi = min(lo + 128, 830)
        s = (slice(lo, hi), slice(2, 510))
        print(f'rows {lo:3}..{hi:3}: ratio {np.round(p[s].mean((0, 1)) / o[s].mean((0, 1)), 3)}'
              f' corr {corr(o[s][..., 0], p[s][..., 0]):.2f} fine corr {corr(ofine[s][..., 0], pfine[s][..., 0]):.2f}')
    for name, u0, u1, v0, v1 in PATCHES:
        s = (slice(v0, v1), slice(u0, u1))
        print(f'{name}: ratio {np.round(p[s].mean((0, 1)) / o[s].mean((0, 1)), 3)}')
    blocks = [p[v:v + 32, u:u + 32].sum() / max(o[v:v + 32, u:u + 32].sum(), 1) for v in range(96, 800, 32) for u in range(0, 512, 32)]
    print(f'32x32 block ratio spread (std): {np.std(blocks):.3f}')
