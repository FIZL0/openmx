"""B72/B71: find a car's driver request in a RAM image.

For a car object at CAR, finds where the .phy's PelvisBoxPosition (three floats) sits inside the
object, then every word in the object that points at it (the request's offset pointer), and prints
the 0x40 bytes after each such pointer as floats and hex, so the base and phase can be read.

usage: python3 -I research/b72/scan.py IMAGE CAR_HEX PX PY PZ [SIZE_HEX]
"""
import struct
import sys

img, car = sys.argv[1], int(sys.argv[2], 16)
want = [float(v) for v in sys.argv[3:6]]
size = int(sys.argv[6], 16) if len(sys.argv) > 6 else 0x2000
ram = open(img, 'rb').read()


def f(a):
    return struct.unpack_from('<f', ram, a)[0]


def u(a):
    return struct.unpack_from('<I', ram, a)[0]


boxes = [a for a in range(car, car + size, 4) if all(abs(f(a + 4 * i) - want[i]) < 1e-6 for i in range(3))]
print('pelvis box at', [hex(a) + f' (+{a - car:#x})' for a in boxes])
for b in boxes:
    ptrs = [a for a in range(car, car + size, 4) if u(a) & 0x01ffffff == b]
    print(f' pointers to {b:#x}:', [f'+{a - car:#x}' for a in ptrs])
    whole = [a for a in range(0, len(ram), 4) if u(a) & 0x01ffffff == b]
    print(f' anywhere:', [hex(a) for a in whole[:20]])
    for p in ptrs:
        for row in range(0, 0xa0, 16):
            a = p + row
            print(f'  +{a - car:#06x}', ' '.join(f'{f(a + 4 * i):12.5f}' for i in range(4)), ' '.join(f'{u(a + 4 * i):08x}' for i in range(4)))
