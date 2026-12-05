"""B72/B71: bones in a car's model space.

ROOT is the address of the car model root node's world matrix (rows x, y, z, position); BONES the
first of N bone matrices 0x40 apart. Prints each bone's position in the root's space.

usage: python3 -I research/b72/local.py IMAGE ROOT_HEX BONES_HEX N
"""
import struct
import sys

ram = open(sys.argv[1], 'rb').read()
root, first, n = int(sys.argv[2], 16), int(sys.argv[3], 16), int(sys.argv[4])
m = struct.unpack_from('<16f', ram, root)
print('root rows', [round(v, 5) for v in m])
for k in range(n):
    b = struct.unpack_from('<16f', ram, first + 0x40 * k)
    d = [b[12] - m[12], b[13] - m[13], b[14] - m[14]]
    loc = [sum(d[c] * m[4 * r + c] for c in range(3)) for r in range(3)]
    print(f'{k:2} {loc[0]:9.4f} {loc[1]:9.4f} {loc[2]:9.4f}')
