#!/usr/bin/env python3
"""T76: find MX vs. ATV eco objects in an EE RAM image (`./kit state ram`).

The eco update 0x004702a0 reads far at +0xa0, near at +0xa4 and scale at +0xc8 (T67); the ambient
colour sits at +0x1d40. Prints every address where those look like an eco object.

usage: python3 -I find_eco.py RAM.bin
"""
import struct, sys
ram = open(sys.argv[1], 'rb').read()
print('nat03eco names:', ram.lower().count(b'nat03eco'))
for a in range(0x100000, len(ram) - 0x2000, 4):
    far, near = struct.unpack_from('<ff', ram, a + 0xa0)
    if not (10 < near < far < 5000 and far == int(far) and near == int(near)):
        continue
    scale = struct.unpack_from('<f', ram, a + 0xc8)[0]
    if not (0.01 < scale < 100):
        continue
    c = struct.unpack_from('<4f', ram, a + 0x1d40)
    if all(0 < x < 300 for x in c[:3]):
        print(hex(a), 'far', far, 'near', near, 'scale', scale, 'ambient', c)
