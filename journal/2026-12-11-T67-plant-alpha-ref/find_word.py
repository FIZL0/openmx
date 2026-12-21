"""Find a 32-bit little-endian word at any 4-byte step in one or more files.

usage: python3 -I find_word.py <word> <file> [file ...]
"""
import struct, sys
w = int(sys.argv[1], 0)
for path in sys.argv[2:]:
    b = open(path, 'rb').read()
    hits = [o for o in range(0, len(b) - 3, 4) if struct.unpack_from('<I', b, o)[0] == w]
    print(path, len(hits), ' '.join('%#x' % o for o in hits[:30]))
