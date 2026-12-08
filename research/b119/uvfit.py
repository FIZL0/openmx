#!/usr/bin/env python3
"""B119: each paint pass's texture mapping as the original draws it, fitted from a one-frame GS
dump: every textured draw into the paint target (page 238), its vertices put back on the ground
(y = 0) through the paint camera (camera +0xc0 in eeMemory.bin, as research/r87/split.py), and
(S/Q, T/Q) fitted as an affine function of the ground's x and z.

usage: python3 -I research/b119/uvfit.py DIR DUMP.gs.zst.passes.json
DIR holds eeMemory.bin (research/r87/extract.py); the json is research/b117/passes.py's.

R88: then prints how far each full-target pass is from the port's, in feet, (dx, dz): the port reads
at ground point p + (dx, dz) what the original drew at p. p is the strip's own four corners, which
the game keeps in the camera (+0x7d8). "left" is what remains once the pass is turned as the
original turns it: by the entry of its 6000-entry cos/sin table at or below `Angle`, uncorrected
(the port's `CurveTable::coarse`), also for the masks, whose Angle is 0. The state must be saved
within a frame or two of the dump, or the camera's travel is counted too.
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
strips = []  # R88: (TBP, fitted slopes, the four corners' S/Q T/Q) of each full-target pass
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
    if len(vs) == 4 and err < 1e-3:
        strips.append((tbp, np.array([[au, bu], [av, bv]]), st))

# free09's terrainscreenspacemesh.psm: (UScale, VScale, Angle in radians).
PSM = [(1 / 6912, -1 / 6912, 0), (-0.01, 0.01, 30), (-0.02, 0.02, 30), (-0.01, 0.01, 45), (-0.02, 0.02, 45)]
STEP, INV_STEP = float(np.float32(0.0010473721)), float(np.float32(954.77045))  # the cos/sin table's


def table_angle(a):
    """The angle of the table entry at or below `a`."""
    a = np.arctan2(np.sin(a), np.cos(a))
    return int((np.pi + a) * INV_STEP) * STEP - np.pi


def matrix(us, vs_, a):
    return np.array([[us * np.cos(a), us * np.sin(a)], [-vs_ * np.sin(a), vs_ * np.cos(a)]])


def feet(m, st, p):
    """What to add to each ground point p for matrix m to read the S/Q T/Q the original drew there."""
    d = st - p @ m.T
    return np.linalg.solve(m, (d - np.round(d)).T).T


corners = np.frombuffer(ee[camera + 0x7d8:camera + 0x7f8], '<f4').reshape(4, 2).astype(float)
print('\nfrom the port, feet (mean of the corners, then the worst corner):')
worst = 0.0
for tbp, slopes, st in strips:
    us, vs_, angle = min(PSM, key=lambda e: np.abs(matrix(*e) - slopes).max() / abs(e[0]))
    port = feet(matrix(us, vs_, angle), st, corners)
    turn = np.angle(np.exp(1j * (table_angle(angle) - angle)))
    left = feet(matrix(us, vs_, table_angle(angle)), st, corners)
    worst = max(worst, np.hypot(*left.T).max())
    print(f'  TBP {tbp} scale {abs(us):.6f} angle {angle:2}: ({port[:, 0].mean():+.2f}, {port[:, 1].mean():+.2f})'
          f' worst {np.hypot(*port.T).max():.2f} | table turn {turn * 1000:+.3f} mrad'
          f' | left ({left[:, 0].mean():+.2f}, {left[:, 1].mean():+.2f}) worst {np.hypot(*left.T).max():.2f}')
print(f'{len(strips)} passes, left at most {worst:.2f} ft')
