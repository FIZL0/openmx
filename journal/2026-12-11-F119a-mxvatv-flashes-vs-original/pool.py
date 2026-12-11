# F119a: the original's flash pools out of an EE RAM image, as model pointers, and the floats each
# model holds (to find where it keeps its position).
#   python3 -I pool.py RAM.bin OBJ [OBJ...]       OBJ: a flash object's address (its vtable word - 4)
#   python3 -I pool.py RAM.bin --model ADDR       the first 0x100 words of one model
import struct, sys
ram = open(sys.argv[1], 'rb').read()


def word(a):
    return struct.unpack_from('<I', ram, a & 0x1ffffff)[0]


def f32(a):
    return struct.unpack_from('<f', ram, a & 0x1ffffff)[0]


if sys.argv[2] == '--model':
    m = int(sys.argv[3], 16)
    for k in range(0, 0x400, 4):
        print('%+#06x %08x %g' % (k, word(m + k), f32(m + k)))
    sys.exit()
for o in sys.argv[2:]:
    o = int(o, 16)
    size, data = word(o + 0x24), word(o + 0x2c)
    print('object %#x: pool %d at %#x, lit %d, head %d, ring %d, ready %d, brightness %g, floor %g' % (
        o, size, data, word(o + 0x40), word(o + 0x44), word(o + 0x48), word(o + 0x4c), f32(o + 0x50), f32(o + 0x54)))
    print('  first models: ' + ' '.join('%#x' % word(data + 4 * k) for k in range(min(size, 8))))
