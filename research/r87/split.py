#!/usr/bin/env python3
"""R87: B107's free09 patches, split into screen / own paint, and the port's paint against the
original's, with the paint target read where the terrain reads it: the ground point flattened to
y = 0 and seen by the paint camera (camera +0xc0, a 512x832 target). No fitted homography.

usage: python3 -I research/r87/split.py DIR
DIR holds eeMemory.bin, GS.bin, Screenshot.png (extract.py), port_target.raw and ground.bin
(probe.rs), and, if there, port.raw (the port's own 640x448 shot at the same pose).
"""
import os, subprocess, sys
import numpy as np

here = os.path.dirname(os.path.abspath(__file__))
sys.path.append(os.path.join(here, '..', 'b107'))
import vram  # noqa: E402

d = sys.argv[1]
ee = open(f'{d}/eeMemory.bin', 'rb').read()
u32 = lambda a: int.from_bytes(ee[a:a + 4], 'little')
camera = u32(u32(0x49F518) + 0x924)
PAINT = np.frombuffer(ee[camera + 0xc0:camera + 0x100], '<f4').reshape(4, 4).astype(float)
raw = lambda n, shape, t=np.uint8: np.frombuffer(open(f'{d}/{n}', 'rb').read(), t).reshape(shape).astype(float)

# The target starts at page 238. R86 read it from 240, which slid it 128 texels sideways.
open(f'{d}/target.raw', 'wb').write(vram.picture(vram.vram(f'{d}/GS.bin'), 238, 8, 832))
subprocess.run(['magick', f'{d}/Screenshot.png', '-resize', '640x448!', '-depth', '8', f'rgb:{d}/original.raw'], check=True)
theirs = raw('target.raw', (832, 512, 3))
mine = raw('port_target.raw', (832, 512, 3))
screen = raw('original.raw', (448, 640, 3))
port = raw('port.raw', (448, 640, 3)) if os.path.exists(f'{d}/port.raw') else None
ground = raw('ground.bin', (448, 640, 3), '<f4')


def texel(x, z, y=0.0):
    p = np.stack([x, np.broadcast_to(y, x.shape), z, np.ones_like(x)], -1) @ PAINT
    return 256 * (1 + p[..., 0] / p[..., 3]) - 0.5, 416 * (1 - p[..., 1] / p[..., 3]) - 0.5


def bilinear(a, x, y):
    h, w = a.shape[:2]
    i, j = np.clip(np.floor(x).astype(int), 0, w - 2), np.clip(np.floor(y).astype(int), 0, h - 2)
    fx, fy = np.clip(x - i, 0, 1)[..., None], np.clip(y - j, 0, 1)[..., None]
    return (a[j, i] * (1 - fx) + a[j, i + 1] * fx) * (1 - fy) + (a[j + 1, i] * (1 - fx) + a[j + 1, i + 1] * fx) * fy


def correlation(a, b):
    a, b = a - a.mean(), b - b.mean()
    return float((a * b).sum() / (np.linalg.norm(a) * np.linalg.norm(b) + 1e-9))


# The target's first 64 rows hold other things (the shadow's silhouette); 96 leaves a margin.
def holds(u, v):
    return (u >= 0) & (u < 510) & (v >= 96) & (v < 830)


def best_shift(want, u, v, picture, reach):
    got = [(correlation(want, bilinear(picture, u + du, v + dv)[..., 0]), du, dv)
           for du in range(-reach, reach + 1) for dv in range(-reach, reach + 1)]
    return max(got)


fmt = lambda a: ','.join('%.0f' % c for c in a)
rat = lambda a, b: ','.join('%.2f' % c for c in a / b)

print('== the two paint targets, texel for texel (port/original), by 128-row band')
vv, uu = np.mgrid[96:830, 2:510]  # the first two columns are not ground either
there = mine[vv, uu].sum(-1) > 0
for lo in range(96, 830, 128):
    m = there & (vv >= lo) & (vv < lo + 128)
    if not m.any():
        continue
    o, p = theirs[vv, uu][m], mine[vv, uu][m]
    print(f'rows {lo:3}..{min(lo + 128, 830):3}: original {fmt(o.mean(0))} port {fmt(p.mean(0))} ({rat(p.mean(0), o.mean(0))}) corr {correlation(o[:, 0], p[:, 0]):.2f}')
o, p = theirs[vv, uu][there], mine[vv, uu][there]
print(f'all: ({",".join("%.3f" % c for c in p.mean(0) / o.mean(0))}) corr {correlation(o[:, 0], p[:, 0]):.2f}')
u, v = np.meshgrid(np.arange(16, 496, 2.0), np.arange(112, 816, 2.0))
c, du, dv = best_shift(theirs[v.astype(int), u.astype(int), 0], u, v, mine, 6)
print(f'best whole-texel shift of the port paint against the original: {du},{dv} (corr {c:.3f})')

print('\n== screen against paint: the same shift search on the ground half of the screen')
py, px = np.mgrid[150:300, 0:640]
x, y, z = np.moveaxis(ground[py, px], -1, 0)
open_ground = ~((px > 200) & (px < 440) & (py > 180))
for name, plane in [('flattened to y = 0', 0.0), ('at its own height', y)]:
    u, v = texel(x, z, plane)
    m = holds(u, v) & (x > 0) & open_ground
    if m.mean() < 0.1:
        print(f'{name}: off the target')
        continue
    c, du, dv = best_shift(screen[py, px, 0][m], u[m], v[m], theirs, 8)
    so, to = screen[py, px][m].mean(0), bilinear(theirs, u[m], v[m]).mean(0)
    print(f'{name}: corr {correlation(screen[py, px, 0][m], bilinear(theirs, u[m], v[m])[..., 0]):.3f}, best shift {du},{dv} ({c:.3f}), screen/paint {rat(so, to)}')

print('\n== per patch (B107 boxes)')
BOXES = [('near_l', 60, 40, 20, 260), ('near_r', 80, 30, 460, 260), ('mid_r', 100, 20, 420, 190),
         ('mid_l', 80, 20, 120, 215), ('bank_l', 60, 15, 40, 165)]
for name, w, h, x0, y0 in BOXES:
    py, px = np.mgrid[y0:y0 + h, x0:x0 + w]
    x, y, z = np.moveaxis(ground[py, px], -1, 0)
    u, v = texel(x, z)
    m = holds(u, v) & (x > 0)
    so = screen[py, px]
    if m.mean() < 0.9:
        print(f'{name:7} off the paint target ({m.mean():.0%} on it); screen original {fmt(so.mean((0, 1)))}')
        continue
    to, tp = bilinear(theirs, u[m], v[m]).mean(0), bilinear(mine, u[m], v[m]).mean(0)
    so = so[m].mean(0)
    line = f'{name:7} texels u {u.min():.0f}..{u.max():.0f} v {v.min():.0f}..{v.max():.0f} | screen {fmt(so)} | paint {fmt(to)} port {fmt(tp)} | screen/paint {rat(so, to)} | port/original paint {rat(tp, to)}'
    if port is not None:
        sp = port[py, px][m].mean(0)
        line += f' | port screen {fmt(sp)} /orig {rat(sp, so)} /own paint {rat(sp, tp)}'
    print(line)
