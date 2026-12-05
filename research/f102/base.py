"""F102/F101: print an MX vs. ATV car's driver request words (+0x8a0..+0x920) in a RAM image.

usage: python3 -I research/f102/base.py IMAGE CAR_HEX
"""
import struct
import sys

ram = open(sys.argv[1], 'rb').read()
c = int(sys.argv[2], 16)


def f(a, n):
    return struct.unpack_from('<%df' % n, ram, a)


print('base', *('%.4f' % v for v in f(c + 0x8e0, 3)))
for off in range(0x8a0, 0x920, 0x10):
    print(hex(off), ['%.4f' % v for v in f(c + off, 4)], ['%08x' % v for v in struct.unpack_from('<4I', ram, c + off)])
