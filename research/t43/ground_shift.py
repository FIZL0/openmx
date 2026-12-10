#!/usr/bin/env python3
"""How far the port's ground paint sits from the original's, in screen pixels.

    python3 -B research/t43/ground_shift.py ORIGINAL.png PORT.png [PORT2.png ...]

The original's 640x480 is cropped to the port's 640x448 (top and bottom equally, as
research/shots/side_by_side.py does). Two ground patches beside the bike are compared: left
(x 0..200) and right (x 390..640), rows 190..295 of 448 — below the far banks, above the HUD,
clear of the rider and the rider's shadow. Each is turned to grey and high-passed (minus a 15 px
box blur), so the lighting and colour, which the port does not match exactly, drop out and the
paint's pattern is left. For each port frame it prints the pixel shift (dx, dy) within +-40 px at
which the port's
patch correlates best with the original's, and the correlation there and at no shift.

A port whose paint sits where the original's does peaks at (0, 0); a paint offset shows as a shift.

`--height 480` compares whole 640x480 frames, no crop (rows scaled to 480): use it with a port
frame drawn at `--size 640x480`. PCSX2's 640x480 shows the game's picture at 4:3, and a port
frame at 640x448 with the same vertical field of view is about 7% wider across (T43).
"""
import os
import sys

import numpy as np

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "shots"))
import png  # noqa: E402

ROWS = (190, 295)
PATCHES = {"left": (0, 200), "right": (390, 640)}
REACH = 40


def grey(path, height=448):
    w, h, rows = png.read(path)
    top = (h - height) // 2
    a = np.array([list(r) for r in rows[top : top + height]], dtype=np.float64).reshape(height, w, 3)
    return a.mean(axis=2)


def box(a, r):
    c = np.cumsum(np.cumsum(np.pad(a, ((r + 1, r), (r + 1, r)), mode="edge"), 0), 1)
    n = 2 * r + 1
    return (c[n:, n:] - c[:-n, n:] - c[n:, :-n] + c[:-n, :-n]) / (n * n)


def high(a):
    return a - box(a, 7)


def corr(x, y):
    x = x - x.mean()
    y = y - y.mean()
    return float((x * y).sum() / np.sqrt((x * x).sum() * (y * y).sum()))


def best(orig, port, x0, x1):
    y0, y1 = ROWS
    want = orig[y0:y1, x0 + REACH : x1 - REACH]
    scores = {}
    for dy in range(-REACH, REACH + 1):
        for dx in range(-REACH, REACH + 1):
            got = port[y0 + dy : y1 + dy, x0 + REACH + dx : x1 - REACH + dx]
            scores[(dx, dy)] = corr(want, got)
    top = max(scores, key=scores.get)
    return top, scores[top], scores[(0, 0)]


def main(argv):
    if len(argv) < 2:
        print(__doc__)
        return 1
    global ROWS
    height = 448
    if "--height" in argv:
        i = argv.index("--height")
        height = int(argv[i + 1])
        del argv[i : i + 2]
        ROWS = tuple(r * height // 448 for r in ROWS)
    orig = high(grey(argv[0], height))
    for path in argv[1:]:
        port = high(grey(path, height))
        for name, (x0, x1) in PATCHES.items():
            (dx, dy), peak, zero = best(orig, port, x0, x1)
            print(f"{os.path.basename(path)} {name}: best shift ({dx:+d}, {dy:+d}) px, r {peak:.3f}; at (0, 0) r {zero:.3f}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
