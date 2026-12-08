#!/usr/bin/env python3
"""R87: split the loss between the terrain draw and the copy to the 16-bit screen, and check the
terrain's own S,T against the paint camera.

The scene is drawn into a 32-bit buffer at page 70, then copied to the shown 16-bit frame. Per patch:
the paint target, the 32-bit scene buffer and the screen, from one save state's GS memory.

usage: python3 -I research/r87/buffers.py STATE_DIR [DUMP.tris.json]
STATE_DIR is an extracted save state with ground.bin (probe.rs) beside it. With the ground's
triangles (gsdump.py, same pose) it also checks the terrain's own S,T against the paint camera and
prints the whole split: paint, detail pass and fog, 16-bit copy.
"""
import json, os, subprocess, sys
import numpy as np

here = os.path.dirname(os.path.abspath(__file__))
sys.path.append(os.path.join(here, '..', 'b107'))
import vram  # noqa: E402

d = sys.argv[1]
ee = open(f'{d}/eeMemory.bin', 'rb').read()
u32 = lambda a: int.from_bytes(ee[a:a + 4], 'little')
PAINT = np.frombuffer(ee, '<f4', 16, u32(u32(0x49F518) + 0x924) + 0xc0).reshape(4, 4).astype(float)
mem = vram.vram(f'{d}/GS.bin')


def picture(page, across, rows):
    return np.frombuffer(vram.picture(mem, page, across, rows), np.uint8).reshape(rows, 64 * across, 3).astype(float)


# The scene buffer is 512 wide (FBW 8) and the copy stretches it to 640, bilinear.
paint, scene = picture(238, 8, 832), picture(70, 8, 448)
at = np.arange(640) * 512 / 640
left = np.minimum(at.astype(int), 510)
part = (at - left)[None, :, None]
scene = scene[:, left] * (1 - part) + scene[:, left + 1] * part
screen = subprocess.run(['magick', f'{d}/Screenshot.png', '-resize', '640x448!', '-depth', '8', 'rgb:-'],
                        capture_output=True, check=True).stdout
screen = np.frombuffer(screen, np.uint8).reshape(448, 640, 3).astype(float)
subprocess.run(['magick', '-size', '640x448', '-depth', '8', 'rgb:-', f'{d}/scene.png'],
               input=scene.astype(np.uint8).tobytes(), check=True)
ground = np.fromfile(f'{d}/ground.bin', '<f4').reshape(448, 640, 3).astype(float)
x, z = ground[..., 0], ground[..., 2]
p = np.stack([x, 0 * x, z, 1 + 0 * x], -1) @ PAINT
U = 256 * (1 + p[..., 0] / p[..., 3])
V = 416 * (1 - p[..., 1] / p[..., 3])
u, v = U - 0.5, V - 0.5
m = (u >= 0) & (u < 510) & (v >= 96) & (v < 830) & (x > 0)
i, j = np.clip(u.astype(int), 0, 510), np.clip(v.astype(int), 0, 830)
fx, fy = np.clip(u - i, 0, 1)[..., None], np.clip(v - j, 0, 1)[..., None]
sampled = (paint[j, i] * (1 - fx) + paint[j, i + 1] * fx) * (1 - fy) + (paint[j + 1, i] * (1 - fx) + paint[j + 1, i + 1] * fx) * fy

fmt = lambda a: ','.join('%.3f' % c for c in a)
num = lambda a: ','.join('%.1f' % c for c in a)
BOXES = [('near_l', 60, 40, 20, 260), ('near_r', 80, 30, 460, 260), ('mid_r', 100, 20, 420, 190),
         ('mid_l', 80, 20, 120, 215), ('bank_l', 60, 15, 40, 165)]
print('patch   paint | scene buffer | screen | scene/paint | screen - scene')
for name, w, h, x0, y0 in BOXES:
    box = (slice(y0, y0 + h), slice(x0, x0 + w))
    k = m[box]
    a, b, c = sampled[box][k].mean(0), scene[box][k].mean(0), screen[box][k].mean(0)
    print(f'{name:7} {num(a)} | {num(b)} | {num(c)} | {fmt(b / a)} | {num(c - b)}')

if len(sys.argv) > 2:
    # The terrain's own map: its triangles (gsdump.py) rasterized, the nearest (largest Z) winning.
    depth = np.full((448, 640), -1.0)
    own = np.zeros((448, 640, 2))
    shade = np.zeros((448, 640, 2))  # fog F, vertex colour
    for tri in json.load(open(sys.argv[2])):
        tri = [[p[0] * 640 / 512, *p[1:]] for p in tri]  # scene buffer to screen
        (x0, y0, *_), (x1, y1, *_), (x2, y2, *_) = tri
        area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0)
        left, right = max(int(np.ceil(min(x0, x1, x2))), 0), min(int(max(x0, x1, x2)), 639)
        top, bottom = max(int(np.ceil(min(y0, y1, y2))), 0), min(int(max(y0, y1, y2)), 447)
        if area == 0 or left > right or top > bottom:
            continue
        gx, gy = np.meshgrid(np.arange(left, right + 1), np.arange(top, bottom + 1))
        w1 = ((gx - x0) * (y2 - y0) - (x2 - x0) * (gy - y0)) / area
        w2 = ((x1 - x0) * (gy - y0) - (gx - x0) * (y1 - y0)) / area
        w0 = 1 - w1 - w2
        a = np.array(tri)
        z, s, t, q, fog, colour = (w0 * a[0, k] + w1 * a[1, k] + w2 * a[2, k] for k in (2, 3, 4, 5, 6, 7))
        win = (w0 >= -1e-6) & (w1 >= -1e-6) & (w2 >= -1e-6) & (z > depth[gy, gx]) & (q > 0)
        depth[gy[win], gx[win]] = z[win]
        own[gy[win], gx[win]] = np.stack([s[win] / q[win] * 512, t[win] / q[win] * 1024], -1)
        shade[gy[win], gx[win]] = np.stack([fog[win], colour[win]], -1)
    both = m & (depth >= 0)
    off = own[both] - np.stack([U, V], -1)[both]
    print(f'terrain S,T/Q less the paint camera, {both.sum()} pixels: median u {np.median(off[:, 0]):.2f}, '
          f'v {np.median(off[:, 1]):.2f}; median |u| {np.median(abs(off[:, 0])):.2f}, |v| {np.median(abs(off[:, 1])):.2f}')
    rows = np.zeros((448, 640), bool)
    rows[190:448] = True
    for name, uv in (('paint camera', np.stack([U, V], -1)), ('own S,T', own)):
        k = rows & (depth >= 0) & (uv[..., 0] >= 0) & (uv[..., 0] < 511) & (uv[..., 1] >= 96) & (uv[..., 1] < 831)
        a, b = uv[..., 0][k].astype(int), uv[..., 1][k].astype(int)
        print(f'  near ground, screen against paint by {name}: correlation {np.corrcoef(paint[b, a].sum(-1), screen[k].sum(-1))[0, 1]:.3f}')
    for name, w, h, x0, y0 in BOXES:
        box = (slice(y0, y0 + h), slice(x0, x0 + w))
        k = depth[box] >= 0
        uv = np.clip(own[box][k] - 0.5, 0, [510, 830])
        a, b = uv[:, 0].astype(int), uv[:, 1].astype(int)
        t = paint[b, a].mean(0)
        print(f'  {name:7} paint by own S,T {num(t)} | screen/that {fmt(screen[box][k].mean(0) / t)} | '
              f'median offset from camera {np.median(own[box][k] - np.stack([U, V], -1)[box][k], 0).round(1)}')

    # The whole split: paint (by the camera, bilinear) -> ground draw and detail pass -> 16-bit copy.
    ALPHA, ADDED = 0.0715, 1.36  # gsdump.py: the detail texture's mean alpha, and colour x alpha
    FOGCOL = np.array([150.0, 151.0, 139.0])
    print('patch   fog F, vertex colour | predicted scene buffer | measured less predicted | screen/scene')
    for name, w, h, x0, y0 in BOXES:
        box = (slice(y0, y0 + h), slice(x0, x0 + w))
        k = m[box] & (depth[box] >= 0)
        f, c = shade[box][k].mean(0)
        base = sampled[box][k].mean(0) * c / 128
        keep = f / 255
        want = keep * (base * (1 - ALPHA) + ADDED) + (1 - keep) * FOGCOL
        print(f'{name:7} {f:.1f}, {c:.1f} | {num(want)} | {num(scene[box][k].mean(0) - want)} | '
              f'{fmt(screen[box][k].mean(0) / scene[box][k].mean(0))}')
