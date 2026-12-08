#!/usr/bin/env python3
"""B113: decode a 16-bit (PSMCT16 / PSMCT16S) frame out of a PCSX2 save state's GS memory.

usage: python3 -I research/b113/frame16.py GS.bin OUT.raw FBP [FBW=10] [W=640] [H=448] [16|16S]
Writes W*H*3 raw rgb, each 5-bit channel shifted left 3 (as the PCRTC shows it). FBP is in 8 KB
pages, FBW in 64-pixel units. Tables from the GS manual's PSMCT16 layout (as PCSX2's GSdx has them).
"""
import sys
import numpy as np

TAIL = 84  # see research/b107/vram.py
BLOCK16 = [[0, 2, 8, 10], [1, 3, 9, 11], [4, 6, 12, 14], [5, 7, 13, 15],
           [16, 18, 24, 26], [17, 19, 25, 27], [20, 22, 28, 30], [21, 23, 29, 31]]
BLOCK16S = [[0, 2, 16, 18], [1, 3, 17, 19], [8, 10, 24, 26], [9, 11, 25, 27],
            [4, 6, 20, 22], [5, 7, 21, 23], [12, 14, 28, 30], [13, 15, 29, 31]]
COLUMN16 = [[0, 2, 8, 10, 16, 18, 24, 26, 1, 3, 9, 11, 17, 19, 25, 27],
            [4, 6, 12, 14, 20, 22, 28, 30, 5, 7, 13, 15, 21, 23, 29, 31],
            [32, 34, 40, 42, 48, 50, 56, 58, 33, 35, 41, 43, 49, 51, 57, 59],
            [36, 38, 44, 46, 52, 54, 60, 62, 37, 39, 45, 47, 53, 55, 61, 63],
            [64, 66, 72, 74, 80, 82, 88, 90, 65, 67, 73, 75, 81, 83, 89, 91],
            [68, 70, 76, 78, 84, 86, 92, 94, 69, 71, 77, 79, 85, 87, 93, 95],
            [96, 98, 104, 106, 112, 114, 120, 122, 97, 99, 105, 107, 113, 115, 121, 123],
            [100, 102, 108, 110, 116, 118, 124, 126, 101, 103, 109, 111, 117, 119, 125, 127]]


def vram(path):
    data = open(path, 'rb').read()
    start = len(data) - TAIL - 4 * 1024 * 1024
    return np.frombuffer(data[start:start + 4 * 1024 * 1024], '<u2')


def frame(mem, fbp, fbw=10, w=640, h=448, kind='16'):
    blocks = np.array(BLOCK16S if kind == '16S' else BLOCK16)
    column = np.array(COLUMN16)
    y, x = np.mgrid[0:h, 0:w]
    page = fbp + (y // 64) * fbw + x // 64
    half = page * 4096 + blocks[(y % 64) // 8, (x % 64) // 16] * 128 + column[y % 8, x % 16]
    v = mem[half % mem.size].astype(np.uint32)
    return (np.stack([v & 31, v >> 5 & 31, v >> 10 & 31], -1) << 3).astype(np.uint8)


if __name__ == '__main__':
    a = sys.argv[1:]
    args = [int(s) for s in a[2:6]]
    kind = a[6] if len(a) > 6 else '16'
    open(a[1], 'wb').write(frame(vram(a[0]), *args, kind=kind).tobytes())
