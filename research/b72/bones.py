"""B72/B71: find runs of bone matrices near a point in a RAM image.

A bone is a 4x4 world matrix (rows x, y, z, position) with position w = 1 and an orthonormal
rotation; a skeleton is a run of them 0x40 apart. Prints every run of at least MIN bones whose
positions all lie within REACH ft of POINT, with each bone's position minus POINT.

usage: python3 -I research/b72/bones.py IMAGE X Y Z [REACH] [MIN]
"""
import struct
import sys

ram = open(sys.argv[1], 'rb').read()
p = [float(v) for v in sys.argv[2:5]]
reach = float(sys.argv[5]) if len(sys.argv) > 5 else 8.0
least = int(sys.argv[6]) if len(sys.argv) > 6 else 16


def bone(a):
    m = struct.unpack_from('<16f', ram, a)
    if m[15] != 1.0 or m[3] != 0.0 or m[7] != 0.0 or m[11] != 0.0:
        return None
    d = [m[12] - p[0], m[13] - p[1], m[14] - p[2]]
    if sum(v * v for v in d) > reach * reach:
        return None
    for r in range(3):
        n = sum(m[4 * r + c] ** 2 for c in range(3))
        if abs(n - 1.0) > 0.02:
            return None
    return d


a = 0
end = len(ram) - 0x40
while a < end:
    run = []
    b = a
    while b < end:
        d = bone(b)
        if d is None:
            break
        run.append(d)
        b += 0x40
    if len(run) >= least:
        print(f'{a:#x}: {len(run)} bones')
        for k, d in enumerate(run):
            print(f'  {k:2} {d[0]:9.4f} {d[1]:9.4f} {d[2]:9.4f}')
        a = b
    else:
        a += 16
