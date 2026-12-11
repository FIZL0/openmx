# F119a: code words in an EE RAM image that build an address with lui+addiu/ori (any registers), e.g.
# who loads the scene loader's "cameraflash" string.
#   python3 -I refs.py RAM.bin ADDR
import struct, sys
ram = open(sys.argv[1], 'rb').read()
want = int(sys.argv[2], 16)
lo = want & 0xffff
hi = ((want + 0x8000) >> 16) & 0xffff
n = min(len(ram), 0x2000000) // 4
w = struct.unpack('<%dI' % n, ram[:n * 4])
for i in range(0x100000 // 4, n):
    x = w[i]
    op = x >> 26
    if op in (9, 0x19, 0x23, 0x2b) and x & 0xffff == lo:  # addiu/daddiu, lw/sw
        rs = (x >> 21) & 31
        for j in range(max(0, i - 24), i):
            y = w[j]
            if y >> 26 == 15 and y & 0xffff == hi and (y >> 16) & 31 == rs:
                print('%#x: lui at %#x' % (i * 4, j * 4))
                break
