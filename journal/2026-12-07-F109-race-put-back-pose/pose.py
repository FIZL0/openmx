"""F109: read a bike's saved put-back pose out of a RAM image.

python3 -I pose.py <state name under context/states, without .ee.bin> <bike address in hex>...
"""
import struct, sys, os

base = os.path.join("/home/rycs/repos/openmx/context", "states")
name = sys.argv[1]
ram = open(os.path.join(base, name + ".ee" + ".bin"), "rb").read()

def w(a):
    return struct.unpack_from("<I", ram, a & 0x1ffffff)[0]

def f(a):
    return struct.unpack_from("<f", ram, a & 0x1ffffff)[0]

def v(a):
    return tuple(round(f(a + 4 * k), 3) for k in range(4))

bikes = [int(x, 16) for x in sys.argv[2:]]
if not bikes:
    # The bike's vtable 0x454ef0 sits at bike +0x48 (its constructor FUN_00279ed0, R79).
    bikes = [a - 0x48 for a in range(0, len(ram), 16) if w(a) == 0x454ef0 and a >= 0x48]
    bikes += [a - 0x48 for a in range(8, len(ram), 16) if w(a) == 0x454ef0 and a >= 0x48]
for bike in bikes:
    card = w(bike + 0xf9c)
    act = w(bike + 4000)
    print("bike %x card %x act %x wreck748 %x c84 %d" % (bike, card, act, w(bike + 0x748), w(bike + 0xc84)))
    if card:
        print("  card flags %x  +0x40 %x  +0x120 %s" % (w(card + 8), w(card + 0x40), v(card + 0x120)))
    if act:
        print("  act mode +100 %d" % w(act + 100))
    body = w(bike + 2000)
    if body:
        print("  body +0xe0 %s" % (v(body + 0xe0),))
    print("  saved 3b0 %s  3c0 %s  3d0 %s" % (v(bike + 0x3b0), v(bike + 0x3c0), v(bike + 0x3d0)))
    print("  1350 %s  lift 13a0 %r" % (v(bike + 0x1350), f(bike + 0x13a0)))
