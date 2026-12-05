"""B71: the MXU truck's driver base, CofG minus the body's quaternion turning its +0x180 offset.

The truck's measure (boot 0x003e1710) writes car +0xfe0 = body +0x50 - rotate(body +0x170, body +0x180)
and its driver request (0x003e02a0) copies +0xfe0 to the base (+0x7d0). This prints the pieces, the
base it gives and the model root node's world position (car +0x18c node, +0x80 matrix), to see whether
the base is the model's origin.

usage: python3 -I research/b71/origin.py DIR STEM CAR_HEX   (the image is DIR/STEM.eeMemory.bin)
"""
import os
import struct
import sys

ram = open(os.path.join(sys.argv[1], sys.argv[2] + '.eeMemory' + '.bin'), 'rb').read()
car = int(sys.argv[3], 16)


def word(a):
    return struct.unpack_from('<I', ram, a)[0] & 0x01ffffff


def vec(a, n=4):
    return list(struct.unpack_from(f'<{n}f', ram, a))


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def rotate(q, v):
    # v + 2w (q x v) + 2 q x (q x v), q = (x, y, z, w)
    u = q[:3]
    t = [2 * c for c in cross(u, v)]
    return [v[i] + q[3] * t[i] + cross(u, t)[i] for i in range(3)]


body = word(car + 0x160)
cofg = vec(body + 0x50)
q = vec(body + 0x170)
off = vec(body + 0x180)
print('body', hex(body))
print('cofg +0x50', [round(v, 4) for v in cofg])
print('quat +0x170', [round(v, 5) for v in q])
print('offset +0x180', [round(v, 4) for v in off])
for name, qq in (('q', q), ('conj q', [-q[0], -q[1], -q[2], q[3]])):
    r = rotate(qq, off[:3])
    print(f'base by {name}', [round(cofg[i] - r[i], 4) for i in range(3)])
print('car +0xfe0', [round(v, 4) for v in vec(car + 0xfe0)])
print('car +0x7d0', [round(v, 4) for v in vec(car + 0x7d0)])
node = word(car + 0x18c)
m = vec(node + 0x80, 16)
print('root node', hex(node), 'position', [round(v, 4) for v in m[12:15]])
box = word(car + 0x740)
if box:
    print('car +0x740 ->', hex(box), [round(v, 4) for v in vec(box, 3)])
print('car +0x1010', [round(v, 4) for v in vec(car + 0x1010, 3)])
