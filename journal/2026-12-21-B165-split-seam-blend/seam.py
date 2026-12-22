"""B165: how far apart a software and a GPU shot are, column by column round the seam of a
side-by-side split (x = 320 of a 640-wide frame): the mean of |sw - gpu| a pixel, red, green and
blue summed, for each column from 316 to 324. Reads the PNGs through ImageMagick.

    python3 -I seam.py SW.png GPU.png [SEAM]
"""

import subprocess
import sys


def rgb(path):
    """Width, height and the RGB bytes of a picture, by `magick` as a binary PPM."""
    raw = subprocess.run(["magick", path, "-depth", "8", "ppm:-"], check=True, capture_output=True).stdout
    # Header: P6, width height, maxval, each followed by whitespace.
    parts = raw.split(maxsplit=4)
    w, h = int(parts[1]), int(parts[2])
    return w, h, parts[4][: w * h * 3]


(w, h, a), (_, _, b) = rgb(sys.argv[1]), rgb(sys.argv[2])
seam = int(sys.argv[3]) if len(sys.argv) > 3 else w // 2
for x in range(seam - 4, seam + 5):
    apart = 0
    for y in range(h):
        i = (y * w + x) * 3
        apart += sum(abs(a[i + k] - b[i + k]) for k in range(3))
    print(f"column {x}: {apart / h:6.2f} levels apart{'   <- the seam' if x == seam else ''}")
