"""B101: find sx24's fog colour and distances in an EE RAM dump (./kit pine block 0 0x2000000 --out RAM).

usage: python3 -I research/b101/find_fog.py RAM.bin
"""
import struct, sys
d = open(sys.argv[1], 'rb').read()


def find(pat, label):
    i = d.find(pat)
    hits = []
    while i >= 0 and len(hits) < 20:
        hits.append(hex(i))
        i = d.find(pat, i + 1)
    print(label, hits)


find(struct.pack('<3f', 134 / 255, 118 / 255, 115 / 255), 'colour 0..1 floats')
find(struct.pack('<3f', 134.0, 118.0, 115.0), 'colour 0..255 floats')
find(bytes([134, 118, 115]), 'colour bytes')
find(struct.pack('<3I', 134, 118, 115), 'colour u32s')
start = struct.unpack('<f', struct.pack('<f', 0.3 * (2000 - 64)))[0]
find(struct.pack('<f', start), 'start')
find(struct.pack('<ff', start, 2000.0), 'start,end')
find(struct.pack('<ff', 2000.0, start), 'end,start')
find(struct.pack('<f', 255.0 / (start - 2000.0)), '255/(start-end)')
