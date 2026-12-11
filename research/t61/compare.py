#!/usr/bin/env python3
"""T61: research/t34/compare.py for any map, which measures at the strip's own four ground points when
the camera holds no stored corners (free10), or with --own. T34's words follow.

T34: free09's paint passes in a fresh GS dump of the original against the port's own numbers.

R88's research/b119/uvfit.py fitted each pass from the dump and checked a model of the table turn.
This one checks what the port's code actually holds after B123: research/t34/probe.rs prints, from
free09 on the disc, each pass's scale and Angle with the (sin, cos) of the software path
(`Pass::turn`) and of the GPU ground shader (ground_wgsl.rs). For every full-target pass in the dump
it prints how far each path reads from what the original drew, in feet, at the strip's four corners
(camera +0x7d8), as uvfit does.

usage: python3 -I research/t61/compare.py DIR DUMP.gs.zst.passes.json PROBE.txt [--own]
(DIR named after the map, as research/t61/pose.py writes it: OUT/Free06)
DIR holds eeMemory.bin (research/r87/extract.py); the json is research/b117/passes.py's; PROBE.txt is
the probe's output (the line starting `PASSES `).
"""
import json, os, sys
import numpy as np

d, dump, probe = sys.argv[1:4]
ee = open(f'{d}/eeMemory.bin', 'rb').read()
u32 = lambda a: int.from_bytes(ee[a:a + 4], 'little')
camera = u32(u32(0x49F518) + 0x924)
PAINT = np.frombuffer(ee[camera + 0xc0:camera + 0x100], '<f4').reshape(4, 4).astype(float)
# T61's probe names the map on each line (`PASSES free06 [...]`); T34's has one unnamed line. Take the
# line of DIR's map (Free06 -> free06), or the first unnamed one.
MAP = os.path.basename(os.path.normpath(os.path.abspath(d))).lower()
lines = [l.split(None, 1)[1] for l in open(probe) if l.startswith('PASSES ')]
port = next(json.loads(l[l.index('['):]) for l in lines if l.startswith('[') or l.split()[0] == MAP)


def ground(x, y):
    """The point (gx, 0, gz) the paint camera shows at target position (x, y)."""
    nx, ny = x / 256 - 1, 1 - y / 416
    a = [PAINT[0][0] - nx * PAINT[0][3], PAINT[2][0] - nx * PAINT[2][3], nx * PAINT[3][3] - PAINT[3][0]]
    b = [PAINT[0][1] - ny * PAINT[0][3], PAINT[2][1] - ny * PAINT[2][3], ny * PAINT[3][3] - PAINT[3][1]]
    det = a[0] * b[1] - a[1] * b[0]
    return (a[2] * b[1] - a[1] * b[2]) / det, (a[0] * b[2] - a[2] * b[0]) / det


def matrix(us, vs_, sin, cos):
    return np.array([[us * cos, us * sin], [-vs_ * sin, vs_ * cos]])


def feet(m, st, p):
    """What to add to each ground point p for matrix m to read the S/Q T/Q the original drew there."""
    dd = st - p @ m.T
    return np.linalg.solve(m, (dd - np.round(dd)).T).T


runs = []
for v in json.load(open(dump)):
    if v['fbp'] != 238:
        continue
    key = (v['tbp'], v['tex0'], v['alpha'], v['tex1'])
    if not runs or runs[-1][0] != key:
        runs.append([key, []])
    runs[-1][1].append(v)

corners = np.frombuffer(ee[camera + 0x7d8:camera + 0x7f8], '<f4').reshape(4, 2).astype(float)
print('strip corners (x, z):', np.round(corners, 1).tolist())
# T61: free10's state keeps no corners there (all zero); measure at the strip's own four points then,
# put back on the ground through the paint camera, or always with --own.
OWN = '--own' in sys.argv or not np.abs(corners).any()
print('measured at', "the strip's own points" if OWN else 'the stored corners')
worst = {'soft': 0.0, 'gpu': 0.0}
offs = {'soft': [], 'gpu': []}  # T61: each pass's offsets at the four points
n, skipped = 0, 0
for (tbp, *_), vs in runs:
    if len(vs) != 4:
        skipped += 1  # not one strip of four corners: a screen-space mesh (roads), not a pass
        continue
    pts = np.array([ground(v['x'], v['y']) for v in vs])
    st = np.array([(v['s'] / v['q'], v['t'] / v['q']) for v in vs])
    A = np.column_stack([pts, np.ones(4)])
    fit, *_ = np.linalg.lstsq(A, st, rcond=None)
    if np.abs(A @ fit - st).max() > 1e-3:
        skipped += 1
        continue
    slopes = fit[:2].T
    at = pts
    if OWN and np.abs(corners).max() > 0:
        print(f'    own points less stored corners, worst {np.abs(pts - corners).max():.2f} ft')
    # Which pass this is, by scale and Angle alone (the exact turn), judging neither path.
    p = min(port, key=lambda e: np.abs(matrix(e['us'], e['vs'], np.sin(e['angle']), np.cos(e['angle'])) - slopes).max() / abs(e['us']))
    out = []
    for path in ('soft', 'gpu'):
        off = feet(matrix(p['us'], p['vs'], *p[path]), st, at if OWN else corners)
        far = np.hypot(*off.T).max()
        worst[path] = max(worst[path], far)
        offs[path].append(off)
        out.append(f'{path} ({off[:, 0].mean():+.2f}, {off[:, 1].mean():+.2f}) worst {far:.2f}')
    n += 1
    print(f'  TBP {tbp:5} scale {abs(p["us"]):.6f} angle {p["angle"]:4}: ' + ' | '.join(out))
print(f'{n} passes ({skipped} other draws into the target left out); software path off at most {worst["soft"]:.2f} ft, GPU ground shader at most {worst["gpu"]:.2f} ft')
# T61: a point put a little off the ground moves every pass by the same feet; a wrong turn moves each
# pass by its own. So the spread between passes at each point is the turn's part alone.
for path in ('soft', 'gpu'):
    o = np.array(offs[path])  # pass, point, (dx, dz)
    spread = np.hypot(*(o - o.mean(axis=0)).transpose(2, 0, 1)).max()
    print(f'{path}: spread between passes at most {spread:.2f} ft')
