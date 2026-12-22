#!/usr/bin/env python3
"""T77: where an EE RAM image holds one float to within TOL, with the 8 floats after it.

usage: python3 -I find_one.py RAM.bin value [TOL]
"""
import array, sys

ram = open(sys.argv[1], 'rb').read()
v = float(sys.argv[2])
tol = float(sys.argv[3]) if len(sys.argv) > 3 else 0.01
f = array.array('f', ram[:len(ram) // 4 * 4])
n = 0
for i in range(len(f) - 8):
    if abs(f[i] - v) < tol:
        print(f'{4 * i:#x}:', ' '.join(f'{w:.6g}' for w in f[i:i + 8]))
        n += 1
        if n > 30:
            break
