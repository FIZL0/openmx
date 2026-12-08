#!/usr/bin/env python3
"""B119: each paint pass's texture mapping as the original draws it, fitted from a one-frame GS
dump: every textured draw into the paint target (page 238), its vertices put back on the ground
(y = 0) through the paint camera (camera +0xc0 in eeMemory.bin, as research/r87/split.py), and
(S/Q, T/Q) fitted as an affine function of the ground's x and z.

usage: python3 -I research/b119/uvfit.py DIR DUMP.gs.zst.passes.json
DIR holds eeMemory.bin (research/r87/extract.py); the json is research/b117/passes.py's.
"""
import json, sys
import numpy as np

d, dump = sys.argv[1], sys.argv[2]
ee = open(f'{d}/eeMemory.bin', 'rb').read()
u32 = lambda a: int.from_bytes(ee[a:a + 4], 'little')
camera = u32(u32(0x49F518) + 0x924)
PAINT = np.frombuffer(ee[camera + 0xc0:camera + 0x100], '<f4').reshape(4, 4).astype(float)
bits = lambda v, lo, n: v >> lo & ((1 << n) - 1)


def ground(x, y):
    """The point (gx, 0, gz) the paint camera shows at target position (x, y)."""
    nx, ny = x / 256 - 1, 1 - y / 416
    a = [PAINT[0][0] - nx * PAINT[0][3], PAINT[2][0] - nx * PAINT[2][3], nx * PAINT[3][3] - PAINT[3][0]]
    b = [PAINT[0][1] - ny * PAINT[0][3], PAINT[2][1] - ny * PAINT[2][3], ny * PAINT[3][3] - PAINT[3][1]]
    det = a[0] * b[1] - a[1] * b[0]
    return (a[2] * b[1] - a[1] * b[2]) / det, (a[0] * b[2] - a[2] * b[0]) / det


runs = []
for v in json.load(open(dump)):
    if v['fbp'] != 238:
        continue
    key = (v['tbp'], v['tex0'], v['alpha'], v['tex1'])
    if not runs or runs[-1][0] != key:
        runs.append([key, []])
    runs[-1][1].append(v)

print('camera (eye) for reference: paint matrix row 3', np.round(PAINT[3], 2))
for (tbp, tex0, alpha, tex1), vs in runs:
    # Each of the program's passes is one strip of four corners over the whole target.
    if len(vs) < 4:
        continue
    pts = np.array([ground(v['x'], v['y']) for v in vs])
    st = np.array([(v['s'] / v['q'], v['t'] / v['q']) for v in vs])
    A = np.column_stack([pts, np.ones(len(pts))])
    fit, res, *_ = np.linalg.lstsq(A, st, rcond=None)
    err = np.abs(A @ fit - st).max()
    (au, av), (bu, bv), (cu, cv) = fit
    w, h = 1 << bits(tex0, 26, 4), 1 << bits(tex0, 30, 4)
    print(f'{len(vs):4} verts TBP {tbp} {w}x{h} PSM {bits(tex0, 20, 6)} ALPHA {alpha:x} TEX1 {tex1:x} | '
          f'u = {au:+.7f} x {bu:+.7f} z {cu:+.4f}   v = {av:+.7f} x {bv:+.7f} z {cv:+.4f} | max err {err:.2e}'
          f' | ground x {pts[:, 0].min():.0f}..{pts[:, 0].max():.0f} z {pts[:, 1].min():.0f}..{pts[:, 1].max():.0f}')
