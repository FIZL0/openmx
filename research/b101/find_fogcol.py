"""B101: the GS FOGCOL writes in an EE RAM dump: every A+D pair (a 64-bit value, then the 64-bit register
number 0x3d) on the 16-byte grid, with the colour it sets: the first three of each colour, then a count
of every colour. On sx24 every write is (134,118,115), the scene's fog colour, at 0x60c400, 0x119d440
and 0x11e5ab0.

usage: python3 -I research/b101/find_fogcol.py RAM.bin
"""
import struct, sys
from collections import Counter
d = open(sys.argv[1], 'rb').read()
seen = Counter()
for at in range(0, len(d) - 16, 16):
    value, reg = struct.unpack_from('<QQ', d, at)
    if reg == 0x3d and value >> 24 == 0:
        seen[(value & 0xff, value >> 8 & 0xff, value >> 16 & 0xff)] += 1
        if seen[(value & 0xff, value >> 8 & 0xff, value >> 16 & 0xff)] <= 3:
            print(hex(at), 'FOGCOL', value & 0xff, value >> 8 & 0xff, value >> 16 & 0xff)
print(seen.most_common(10))
