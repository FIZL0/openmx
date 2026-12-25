"""Match the big screen's picture in each original SX04 shot against every shot's full frame.

Usage: python3 -I match.py SHOTS_DIR [OUT.png]

SHOTS_DIR holds NAME.original.png (openmx-mods out/accuracy/sx04, 1284x963).
The screen's corners were read by eye off enlarged shots, in pixels of an 1186x890 copy.
Each screen is straightened, cut into its left and right half, and each half is compared
(normalised correlation of the brightness) with every whole frame shrunk to the same size.
"""
import sys

import numpy as np
from PIL import Image

W, H = 64, 32
# top-left, top-right, bottom-right, bottom-left
SCREENS = {
    "centre-s": [(173, 73), (330, 105), (331, 156), (175, 132)],
    "centre-n": [(498, 103), (617, 103), (617, 151), (498, 151)],
    "ridge": [(392, 128), (498, 132), (498, 175), (392, 171)],
    "lm-crowd01_sx04": [(231, 110), (363, 138), (363, 181), (231, 160)],
    "start": [(520, 120), (609, 120), (609, 155), (520, 155)],
    "live": [(517, 137), (609, 137), (609, 173), (517, 173)],
}


def warp(img, quad, w, h):
    """The picture inside quad, straightened to w x h."""
    dst = [(0, 0), (w, 0), (w, h), (0, h)]
    rows, rhs = [], []
    for (x, y), (u, v) in zip(dst, quad):
        rows.append([x, y, 1, 0, 0, 0, -u * x, -u * y])
        rows.append([0, 0, 0, x, y, 1, -v * x, -v * y])
        rhs += [u, v]
    coeff = np.linalg.solve(np.array(rows, float), np.array(rhs, float))
    return img.transform((w, h), Image.PERSPECTIVE, coeff, Image.BICUBIC)


def corr(a, b):
    a = np.asarray(a.convert("L"), float)
    b = np.asarray(b.convert("L"), float)
    a, b = a - a.mean(), b - b.mean()
    return float((a * b).sum() / np.sqrt((a * a).sum() * (b * b).sum()))


def main():
    folder = sys.argv[1]
    shots = {n: Image.open(f"{folder}/{n}.original.png").convert("RGB").resize((1186, 890), Image.LANCZOS)
             for n in SCREENS}
    frames = {n: s.resize((W, H), Image.LANCZOS) for n, s in shots.items()}
    print("screen (half)".ljust(24) + "".join(n[:9].rjust(11) for n in frames) + "  left/right")
    sheet = Image.new("RGB", (3 * 324, len(SCREENS) * 166), "white")
    for row, (name, quad) in enumerate(SCREENS.items()):
        flat = warp(shots[name], quad, 2 * W, H)
        halves = [flat.crop((0, 0, W, H)), flat.crop((W, 0, 2 * W, H))]
        for side, half in zip(("left", "right"), halves):
            scores = {n: corr(half, f) for n, f in frames.items()}
            best = max(scores, key=scores.get)
            line = f"{name} ({side})".ljust(24) + "".join(f"{s:11.3f}" for s in scores.values())
            print(line + f"  {corr(*halves):.3f}  best: {best}")
        for col, pic in enumerate((halves[0], halves[1], frames[name])):
            sheet.paste(pic.resize((320, 160), Image.BICUBIC), (col * 324, row * 166))
    if len(sys.argv) > 2:
        sheet.save(sys.argv[2])


main()
