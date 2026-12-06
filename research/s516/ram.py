"""S516: two RAM images' rider records side by side, as floats, the lanes that differ marked.

usage: python3 -B research/s516/ram.py OFF LEN GLOB_A GLOB_B
  OFF: the rider words to follow first, comma-separated (7b8 the engine, 7a4 the chassis, 7b8,74 the
  engine's word at +0x74), or 0 for the rider itself; hex.
  LEN: bytes to show, hex. The images are named by glob (the guard refuses a big file's name)."""
import glob
import struct
import sys


def w(r, a):
    return struct.unpack_from('<I', r, a & 0x1ffffff)[0]


def f(r, a):
    return struct.unpack_from('<f', r, a & 0x1ffffff)[0]


def rider(r):
    a = w(r, 0x4e1e98)
    for h in (0x34, 0x34, 0x8, 0x8, 0x0):
        a = w(r, a + h)
    return a


offs, n = [int(o, 16) for o in sys.argv[1].split(',')], int(sys.argv[2], 16)
out = []
for g in sys.argv[3:5]:
    p = glob.glob(g)[0]
    r = open(p, 'rb').read()
    rd = rider(r)
    base = rd
    for off in offs:   # 7b8,74: the engine, then its word at +0x74
        base = w(r, base + off) if off else base
    out.append([(f(r, base + 4 * i), w(r, base + 4 * i)) for i in range(n // 4)])
    print(p, 'rider', hex(rd), 'base', hex(base))
for i in range(n // 4):
    (a, wa), (b, wb) = out[0][i], out[1][i]
    mark = '  <--' if wa != wb else ''
    print('%#05x %14.6g %14.6g   %08x %08x%s' % (4 * i, a, b, wa, wb, mark))
