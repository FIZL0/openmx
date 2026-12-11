# F119a: print the words around every copy of one word in an EE RAM image.
#   python3 -I scan.py RAM.bin WORDHEX [BEFORE_WORDS] [AFTER_WORDS]
import struct, sys
ram = open(sys.argv[1], 'rb').read()
want = int(sys.argv[2], 16)
before = int(sys.argv[3]) if len(sys.argv) > 3 else 28
after = int(sys.argv[4]) if len(sys.argv) > 4 else 8
n = len(ram) // 4
w = struct.unpack('<%dI' % n, ram[:n * 4])
for i, x in enumerate(w):
    if x == want:
        a = i * 4
        print('hit %#x' % a)
        for j in range(-before, after):
            v = w[i + j]
            f = struct.unpack('<f', struct.pack('<I', v))[0]
            print('  %+#05x %#010x %08x %g' % (j * 4, a + j * 4, v, f))
