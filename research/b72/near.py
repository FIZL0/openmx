"""Words in [LO, HI) of a RAM image that point into [TARGET - BACK, TARGET].

usage: python3 -I research/b72/near.py IMAGE TARGET_HEX LO_HEX HI_HEX [BACK_HEX]
"""
import struct
import sys

ram = open(sys.argv[1], 'rb').read()
t, lo, hi = (int(v, 16) for v in sys.argv[2:5])
back = int(sys.argv[5], 16) if len(sys.argv) > 5 else 0x200
for a in range(lo, hi, 4):
    w = struct.unpack_from('<I', ram, a)[0] & 0x01ffffff
    if t - back <= w <= t:
        print(hex(a), f'+{a - lo:#x}', f'-> {w:#x} (target - {t - w:#x})')
