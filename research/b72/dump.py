"""Print words of a RAM image as floats and hex, 16 bytes a row.

usage: python3 -I research/b72/dump.py IMAGE BASE_HEX FROM_HEX TO_HEX
  rows from BASE+FROM to BASE+TO, labelled by their offset from BASE.
"""
import struct
import sys

ram = open(sys.argv[1], 'rb').read()
base, lo, hi = (int(v, 16) for v in sys.argv[2:5])
for row in range(lo, hi, 16):
    a = base + row
    fs = struct.unpack_from('<4f', ram, a)
    us = struct.unpack_from('<4I', ram, a)
    print(f'+{row:#06x}', ' '.join(f'{v:12.5f}' if abs(v) < 1e7 else f'{"big":>12}' for v in fs), ' '.join(f'{v:08x}' for v in us))
