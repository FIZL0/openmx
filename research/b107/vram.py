"""R86: lay a PCSX2 save state's GS memory out as PSMCT32 pictures, to find the ground's paint target.

usage: python3 -I research/b107/vram.py GS.bin OUT.png [FIRST_PAGE PAGES_ACROSS ROWS]
GS.bin is the member of that name in a .p2s (a zip, zstd: Python 3.14's zipfile reads it).
"""
import struct, sys, zlib

BLOCKS = [[0, 1, 4, 5, 16, 17, 20, 21], [2, 3, 6, 7, 18, 19, 22, 23],
          [8, 9, 12, 13, 24, 25, 28, 29], [10, 11, 14, 15, 26, 27, 30, 31]]
COLUMN = [[0, 1, 4, 5, 8, 9, 12, 13], [2, 3, 6, 7, 10, 11, 14, 15]]
# The freeze ends with the four GIF paths and Q (84 bytes) after the 4 MB of local memory.
TAIL = 84


def vram(path):
    data = open(path, 'rb').read()
    start = len(data) - TAIL - 4 * 1024 * 1024
    return data[start:start + 4 * 1024 * 1024]


def picture(mem, first, across, rows):
    """`rows` lines of a PSMCT32 buffer `across` pages wide from page `first`, as RGB bytes."""
    out = bytearray()
    for y in range(rows):
        for x in range(across * 64):
            page = first + (y // 32) * across + x // 64
            block = BLOCKS[(y % 32) // 8][(x % 64) // 8]
            word = page * 2048 + block * 64 + COLUMN[y % 2][x % 8] + (y % 8) // 2 * 16
            at = (word * 4) % len(mem)
            out += mem[at:at + 3]
    return bytes(out)


def png(path, w, h, rgb):
    def chunk(kind, body):
        return struct.pack('>I', len(body)) + kind + body + struct.pack('>I', zlib.crc32(kind + body))
    lines = b''.join(b'\0' + rgb[3 * w * y:3 * w * (y + 1)] for y in range(h))
    open(path, 'wb').write(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0))
                           + chunk(b'IDAT', zlib.compress(lines)) + chunk(b'IEND', b''))


if __name__ == '__main__':
    mem = vram(sys.argv[1])
    first, across, rows = (int(a) for a in sys.argv[3:6]) if len(sys.argv) > 3 else (0, 8, 2048)
    rgb = picture(mem, first, across, rows)
    if sys.argv[2].endswith('.raw'):
        open(sys.argv[2], 'wb').write(rgb)
    else:
        png(sys.argv[2], across * 64, rows, rgb)
