#!/usr/bin/env python3
"""K89: what the port's picture would look like with the original's 16-bit frame copied.

Takes a port shot and writes two mock-ups beside it:
  OUT.avg.png    option A: the average loss, LOSS levels off every channel (R87 measured 4.8).
  OUT.dither.png option B: the GS's own ordered dither and 5-bit truncation, per PS2 pixel.

The dither table is the game's own, read from R87's GS dump of free09 (DIMX 0x6071243571603524,
DTHE 1 on the copy to the shown frame): the PS2's standard 4x4 table. The PS2 frame is 640x448
shown at 4:3, so a screen pixel takes the entry of the PS2 pixel under it.

This mock does one dither pass on the port's finished picture (mean loss 4.0). The original does
two: the plain copy, then the display blend (B93b) read back from the 16-bit frame and quantised
again, which R87 measured as 4.8 levels.

usage: uv run --with numpy --with pillow python -I frame16_mock.py SHOT.png [LOSS=4.8]
"""
import sys
import numpy as np
from PIL import Image

DIMX = 0x6071243571603524


def table():
    t = np.zeros((4, 4), int)
    for y in range(4):
        for x in range(4):
            v = DIMX >> (16 * y + 4 * x) & 7
            t[y, x] = v - 8 if v & 4 else v
    return t


def dither(img):
    h, w, _ = img.shape
    y, x = np.mgrid[0:h, 0:w]
    px, py = x * 640 // w, y * 448 // h
    d = table()[py % 4, px % 4][..., None]
    v = np.clip(img.astype(int) + d, 0, 255)
    return ((v >> 3) << 3).astype(np.uint8)


def average(img, loss):
    return np.clip(np.floor(img.astype(float) - loss + 0.5), 0, 255).astype(np.uint8)


if __name__ == '__main__':
    path = sys.argv[1]
    loss = float(sys.argv[2]) if len(sys.argv) > 2 else 4.8
    img = np.asarray(Image.open(path).convert('RGB'))
    stem = path[:-4]
    Image.fromarray(average(img, loss)).save(stem + '.avg.png')
    Image.fromarray(dither(img)).save(stem + '.dither.png')
    print('table', table().tolist())
    print('mean loss dither', round(float((img.astype(int) - dither(img)).mean()), 2))
