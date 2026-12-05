"""F102: print N matrices 0x40 apart from FIRST: position less POINT, w, and the rows' lengths.

usage: python3 -I research/f102/run.py IMAGE FIRST_HEX N X Y Z
"""
import struct
import sys

ram = open(sys.argv[1], 'rb').read()
first, n = int(sys.argv[2], 16), int(sys.argv[3])
p = [float(v) for v in sys.argv[4:7]]
for k in range(n):
    m = struct.unpack_from('<16f', ram, first + 0x40 * k)
    lens = [sum(m[4 * r + c] ** 2 for c in range(3)) ** 0.5 for r in range(3)]
    d = [m[12] - p[0], m[13] - p[1], m[14] - p[2]]
    print(f'{k:2} {d[0]:10.4f} {d[1]:10.4f} {d[2]:10.4f} w {m[15]:.3f} rows', ' '.join(f'{v:.3f}' for v in lens))
