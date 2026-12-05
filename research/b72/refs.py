"""Words in [LO, HI) of a RAM image that point at TARGET (kseg bits masked).

usage: python3 -I research/b72/refs.py IMAGE TARGET_HEX LO_HEX HI_HEX
"""
import struct
import sys

ram = open(sys.argv[1], 'rb').read()
t, lo, hi = (int(v, 16) for v in sys.argv[2:5])
for a in range(lo, hi, 4):
    if struct.unpack_from('<I', ram, a)[0] & 0x01ffffff == t:
        print(hex(a), f'+{a - lo:#x}')
