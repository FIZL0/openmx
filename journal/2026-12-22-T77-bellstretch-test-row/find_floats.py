#!/usr/bin/env python3
"""T77: where an EE RAM image holds a float triple (a model's position) to within TOL, and the floats
around it (16 before, the triple, 4 after).

usage: python3 -I find_floats.py RAM.bin x y z [TOL]
"""
import array, sys

ram = open(sys.argv[1], 'rb').read()
x, y, z = map(float, sys.argv[2:5])
tol = float(sys.argv[5]) if len(sys.argv) > 5 else 0.05
f = array.array('f', ram[:len(ram) // 4 * 4])
n = 0
for i in range(4, len(f) - 8):
    if abs(f[i] - x) < tol and abs(f[i + 1] - y) < tol and abs(f[i + 2] - z) < tol:
        print(f'{4 * i:#x}:', ' '.join(f'{v:.5g}' for v in f[i - 16:i + 7]))
        n += 1
        if n > 20:
            break
