#!/usr/bin/env python3
"""R87: what the terrain draw really samples, free of the 16-bit loss: screen at TerrainColor 160
less screen at 64 (poke.py), times 128/96, against the paint target in the control's own GS memory.

usage: python3 -I research/r87/effective.py CONTROL_DIR POKES_DIR OUT.png
CONTROL_DIR is slot 47 extracted, with ground.bin (probe.rs, same pose); POKES_DIR holds 47.png,
48.png and 51.png (pokes.py). OUT.png maps effective/paint, 128 grey = 1.0, black = off the target.
"""
import os, subprocess, sys
import numpy as np

here = os.path.dirname(os.path.abspath(__file__))
sys.path.append(os.path.join(here, '..', 'b107'))
import vram  # noqa: E402

d, shots, out = sys.argv[1:4]
ee = open(f'{d}/eeMemory.bin', 'rb').read()
u32 = lambda a: int.from_bytes(ee[a:a + 4], 'little')
PAINT = np.frombuffer(ee, '<f4', 16, u32(u32(0x49F518) + 0x924) + 0xc0).reshape(4, 4).astype(float)
theirs = np.frombuffer(vram.picture(vram.vram(f'{d}/GS.bin'), 238, 8, 832), np.uint8).reshape(832, 512, 3).astype(float)
ground = np.fromfile(f'{d}/ground.bin', '<f4').reshape(448, 640, 3).astype(float)


def shot(slot):
    rgb = subprocess.run(['magick', f'{shots}/{slot}.png', '-resize', '640x448!', '-depth', '8', 'rgb:-'],
                         capture_output=True, check=True).stdout
    return np.frombuffer(rgb, np.uint8).reshape(448, 640, 3).astype(float)


at47, at64, at160 = shot(47), shot(48), shot(51)
effective = (at160 - at64) * 128 / 96
x, z = ground[..., 0], ground[..., 2]
p = np.stack([x, 0 * x, z, 1 + 0 * x], -1) @ PAINT
u = 256 * (1 + p[..., 0] / p[..., 3]) - 0.5
v = 416 * (1 - p[..., 1] / p[..., 3]) - 0.5
m = (u >= 0) & (u < 510) & (v >= 96) & (v < 830) & (x > 0)
i, j = np.clip(u.astype(int), 0, 510), np.clip(v.astype(int), 0, 830)
fx, fy = np.clip(u - i, 0, 1)[..., None], np.clip(v - j, 0, 1)[..., None]
paint = (theirs[j, i] * (1 - fx) + theirs[j, i + 1] * fx) * (1 - fy) + (theirs[j + 1, i] * (1 - fx) + theirs[j + 1, i + 1] * fx) * fy

fmt = lambda a: ','.join('%.3f' % c for c in a)
BOXES = [('near_l', 60, 40, 20, 260), ('near_r', 80, 30, 460, 260), ('mid_r', 100, 20, 420, 190),
         ('mid_l', 80, 20, 120, 215), ('bank_l', 60, 15, 40, 165)]
for name, w, h, x0, y0 in BOXES:
    box = (slice(y0, y0 + h), slice(x0, x0 + w))
    e, t, s = effective[box][m[box]], paint[box][m[box]], at47[box][m[box]]
    print(f'{name:7} effective/paint {fmt(e.mean(0) / t.mean(0))} | screen - effective {fmt(s.mean(0) - e.mean(0))}')
whole = np.zeros_like(m)
whole[100:300] = True
whole[180:300, 200:440] = False
whole &= m
print('all ground: effective/paint', fmt(effective[whole].mean(0) / paint[whole].mean(0)),
      '| screen - effective', fmt(at47[whole].mean(0) - effective[whole].mean(0)))


def box_blur(a, r):
    c = np.cumsum(np.cumsum(np.pad(a, ((r + 1, r), (r + 1, r))), 0), 1)
    n = 2 * r + 1
    return c[n:, n:] - c[:-n, n:] - c[n:, :-n] + c[:-n, :-n]


w = m.astype(float)
ratio = box_blur(effective.sum(-1) * w, 6) / np.maximum(box_blur(paint.sum(-1) * w, 6), 1)
grey = np.where(m, np.clip(ratio * 128, 0, 255), 0).astype(np.uint8)
subprocess.run(['magick', '-size', '640x448', '-depth', '8', 'gray:-', '-level', '25%,75%', out], input=grey.tobytes(), check=True)
