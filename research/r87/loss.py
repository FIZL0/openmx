#!/usr/bin/env python3
"""R87: what the original's screen loses against its paint target: a multiply or a subtraction, and
the GS dither settings the state holds.

usage: python3 -I research/r87/loss.py DIR   (after split.py, which writes target.raw and original.raw)
"""
import struct, sys
import numpy as np

d = sys.argv[1]
ee = open(f'{d}/eeMemory.bin', 'rb').read()
u32 = lambda a: int.from_bytes(ee[a:a + 4], 'little')
PAINT = np.frombuffer(ee, '<f4', 16, u32(u32(0x49F518) + 0x924) + 0xc0).reshape(4, 4).astype(float)
raw = lambda n, shape, t=np.uint8: np.frombuffer(open(f'{d}/{n}', 'rb').read(), t).reshape(shape).astype(float)
theirs, screen = raw('target.raw', (832, 512, 3)), raw('original.raw', (448, 640, 3))
ground = raw('ground.bin', (448, 640, 3), '<f4')

py, px = np.mgrid[150:300, 0:640]
x, z = ground[py, px, 0], ground[py, px, 2]
p = np.stack([x, 0 * x, z, 1 + 0 * x], -1) @ PAINT
u = 256 * (1 + p[..., 0] / p[..., 3]) - 0.5
v = 416 * (1 - p[..., 1] / p[..., 3]) - 0.5
m = (u >= 0) & (u < 510) & (v >= 96) & (v < 830) & (x > 0) & ~((px > 200) & (px < 440) & (py > 180))
i, j = u[m].astype(int), v[m].astype(int)
fx, fy = (u[m] - i)[:, None], (v[m] - j)[:, None]
paint = (theirs[j, i] * (1 - fx) + theirs[j, i + 1] * fx) * (1 - fy) + (theirs[j + 1, i] * (1 - fx) + theirs[j + 1, i + 1] * fx) * fy
seen = screen[py[m], px[m]]

# Binned by paint level, so that what misalignment there is averages out.
for k, name in enumerate('rgb'):
    levels, means = [], []
    for lo in range(40, 200, 10):
        s = (paint[:, k] >= lo) & (paint[:, k] < lo + 10)
        if s.sum() > 300:
            levels.append(paint[s, k].mean())
            means.append(seen[s, k].mean())
    a, b = np.polyfit(levels, means, 1)
    print(name, 'screen = %.3f * paint %+.1f;' % (a, b), 'screen/paint by level', [(round(float(l)), round(float(s / l), 3)) for l, s in zip(levels, means)])

# GSState::Freeze: u32 version, then the global registers as u64s.
gs = open(f'{d}/GS.bin', 'rb').read()
names = ['PRIM', 'PRMODECONT', 'TEXCLUT', 'SCANMSK', 'TEXA', 'FOGCOL', 'DIMX', 'DTHE', 'COLCLAMP', 'PABE']
regs = dict(zip(names, struct.unpack_from('<10Q', gs, 4)))
dimx = regs['DIMX']
entry = lambda n: ((dimx >> (4 * n)) & 7) - 8 * ((dimx >> (4 * n + 2)) & 1)
table = [entry(n) for n in range(16)]
print('version', struct.unpack_from('<I', gs)[0], 'DTHE', regs['DTHE'] & 1, 'COLCLAMP', regs['COLCLAMP'] & 1)
print('DIMX', [table[r:r + 4] for r in range(0, 16, 4)], 'mean', sum(table) / 16)
