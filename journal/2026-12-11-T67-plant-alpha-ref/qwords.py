"""Print quadwords of a RAM image as two 64-bit halves (A+D data, register).

usage: python3 -I qwords.py <ram image> <address> <count>
"""
import struct, sys
ram = open(sys.argv[1], 'rb').read()
a = int(sys.argv[2], 0)
for i in range(int(sys.argv[3], 0)):
    o = a + 16 * i
    lo, hi = struct.unpack_from('<QQ', ram, o)
    print('%08x  %016x %016x' % (o, lo, hi))
