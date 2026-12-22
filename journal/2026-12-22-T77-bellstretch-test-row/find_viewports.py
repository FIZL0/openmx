#!/usr/bin/env python3
"""T77: viewport-like blocks in an EE RAM image, matched loosely: an eye (w = 1) inside the map's box,
a unit forward and a unit up after it (each w = 1), and a fov of 30..120 at eye+0x30. The base printed
is eye - 0x140, as tools/accuracy's MXVATV layout has it (eye +0x140, forward +0x150, up +0x160, fov +0x170).

usage: python3 -I find_viewports.py RAM.bin
"""
import array, math, sys

ram = open(sys.argv[1], 'rb').read()
f = array.array('f', ram[:len(ram) // 4 * 4])
for i in range(0, len(f) - 16, 4):
    x, y, z, w = f[i:i + 4]
    if w != 1.0 or not (500 < x < 6000 and -100 < y < 2000 and 500 < z < 6000):
        continue
    fw, up = f[i + 4:i + 7], f[i + 8:i + 11]
    if f[i + 7] != 1.0 or f[i + 11] != 1.0:
        continue
    if abs(math.sqrt(sum(c * c for c in fw)) - 1) > 1e-3 or abs(math.sqrt(sum(c * c for c in up)) - 1) > 1e-3:
        continue
    fov = f[i + 12]
    if not 30 <= fov <= 120:
        continue
    print(f'base {4 * i - 0x140:#x}: eye {x:.2f} {y:.2f} {z:.2f} forward {fw[0]:.3f} {fw[1]:.3f} {fw[2]:.3f} fov {fov:.1f}')
