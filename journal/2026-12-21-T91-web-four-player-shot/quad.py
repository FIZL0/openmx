"""T91: a four-player (quarters) software shot against a WebGL2 one, round both seams.

For each quarter's edge at the seams it prints, line by line from 3 before the seam to 2 after:
the mean red of the line on each shot and the mean |sw - gpu| (red, green and blue summed).
Lines are columns for the upright seam (x = w/2, top half and bottom half apart) and rows for the
level seam (y = h/2, left half and right half apart). Reads the PNGs through ImageMagick.

    python3 -I quad.py SW.png GPU.png
"""

import subprocess
import sys


def rgb(path):
    """Width, height and the RGB bytes of a picture, by `magick` as a binary PPM."""
    raw = subprocess.run(["magick", path, "-depth", "8", "ppm:-"], check=True, capture_output=True).stdout
    # Header: P6, width, height, maxval, each followed by one whitespace byte. Split only the header,
    # so pixel bytes that happen to be whitespace are kept.
    fields, at = [], 0
    while len(fields) < 4:
        while raw[at] in b" \t\n\r\v\f":
            at += 1
        start = at
        while raw[at] not in b" \t\n\r\v\f":
            at += 1
        fields.append(raw[start:at])
    w, h = int(fields[1]), int(fields[2])
    return w, h, raw[at + 1 : at + 1 + w * h * 3]


(w, h, a), (_, _, b) = rgb(sys.argv[1]), rgb(sys.argv[2])


def line(pixels):
    """Mean red on each shot and mean |sw - gpu| over the given (x, y) pixels."""
    ra = rb = apart = 0
    for x, y in pixels:
        i = (y * w + x) * 3
        ra += a[i]
        rb += b[i]
        apart += sum(abs(a[i + k] - b[i + k]) for k in range(3))
    n = len(pixels)
    return ra / n, rb / n, apart / n


cx, cy = w // 2, h // 2
for name, ys in (("top half", range(0, cy)), ("bottom half", range(cy, h))):
    print(f"upright seam, {name} (columns):")
    for x in range(cx - 3, cx + 3):
        sr, gr, d = line([(x, y) for y in ys])
        print(f"  column {x}: red sw {sr:6.1f} gpu {gr:6.1f}  apart {d:6.2f}{'   <- seam' if x == cx else ''}")
for name, xs in (("left half", range(0, cx)), ("right half", range(cx, w))):
    print(f"level seam, {name} (rows):")
    for y in range(cy - 3, cy + 3):
        sr, gr, d = line([(x, y) for x in xs])
        print(f"  row {y}: red sw {sr:6.1f} gpu {gr:6.1f}  apart {d:6.2f}{'   <- seam' if y == cy else ''}")
