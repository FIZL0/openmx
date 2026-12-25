"""T104: MX vs. ATV's plants, one bush at a time: the port's colour against the original's.

Which pixels are plant is not guessed: the port is shot twice at each pose, once as it is and once
with the map's EcosystemFile line taken out, and a pixel that changes is a plant's (or its shadow's).
The original is read on those same pixels, after moving it up to 4 px each way to line the crop up.

Per bush: how many plant pixels, mean colour of the port and the original on them, brightness
(port / original), red share of both, and the same brightness on the crop's other pixels, which says
how much of a gap is the ground and sky and not the plants.

start is read from SUN_DIR: ORIGINAL_DIR's picture of it has no sun glare, SUN_DIR's (the
original on PCSX2's software renderer) has it.

usage: python3 bushes.py ORIGINAL_DIR SUN_DIR WITH_DIR WITHOUT_DIR SHEET_DIR
"""
import subprocess
import sys

import numpy as np

W, H = 640, 480
# pose, bush, near or far, x, y, width, height in the 640x480 picture
BUSHES = [
    ("centre-s", "near, bottom", "near", 325, 385, 145, 85),
    ("centre-s", "on the ridge", "far", 266, 168, 72, 34),
    ("centre-s", "right of the board", "far", 455, 160, 60, 28),
    ("centre-w", "near, bottom", "near", 148, 385, 100, 85),
    ("centre-w", "on the skyline", "far", 62, 108, 78, 30),
    ("ridge", "right, near", "near", 485, 305, 80, 60),
    ("ridge", "row in the dip", "far", 230, 280, 120, 32),
    ("ridge", "left of the dip", "far", 98, 270, 36, 34),
    ("lm-billboard_fullbore_05", "big one, right", "near", 415, 165, 175, 118),
    ("lm-billboard_fullbore_05", "in front of the fence", "near", 295, 210, 65, 65),
    ("lm-bleacher_small", "left of the stand", "far", 110, 255, 80, 30),
    ("lm-bleacher_small", "dune, upper", "far", 435, 212, 75, 32),
    ("lm-bleacher_small", "dune, right", "far", 525, 230, 100, 60),
    ("lm-bleacher_long", "on the dune, right", "far", 465, 158, 100, 42),
    ("lm-bleacher_long", "behind the stand", "far", 280, 190, 80, 36),
    ("start", "big one", "near", 195, 118, 160, 98),
    ("start", "left", "near", 132, 162, 75, 60),
    ("start", "middle", "near", 428, 155, 80, 55),
]


def read(path):
    raw = subprocess.run(["magick", path, "-resize", f"{W}x{H}!", "-depth", "8", "rgb:-"],
                         capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(H, W, 3).astype(float)


def luma(m):
    return 0.299 * m[0] + 0.587 * m[1] + 0.114 * m[2]


def fmt(m):
    return f"{m[0]:.0f},{m[1]:.0f},{m[2]:.0f}"


def main():
    odir, sundir, wdir, ndir, sheets = sys.argv[1:6]
    print("| Pose | Bush | | Plant px | Moved | Original | Port | Brightness, port/original "
          "| Red share, original | Red share, port | Brightness of the rest |")
    print("|---|---|---|---|---|---|---|---|---|---|---|")
    totals = {"near": [], "far": []}
    pictures = {}
    for pose, bush, where, x, y, w, h in BUSHES:
        if pose not in pictures:
            pictures[pose] = (read(f"{sundir if pose == 'start' else odir}/{pose}.original.png"), read(f"{wdir}/{pose}.png"),
                              read(f"{ndir}/{pose}.png"))
        original, port, bare = pictures[pose]
        p, b = port[y:y + h, x:x + w], bare[y:y + h, x:x + w]
        mask = np.abs(p - b).max(axis=2) > 8
        best = None
        for dy in range(-4, 5):
            for dx in range(-4, 5):
                if y + dy < 0 or x + dx < 0 or y + dy + h > H or x + dx + w > W:
                    continue
                o = original[y + dy:y + dy + h, x + dx:x + dx + w]
                d = np.abs(o - p).mean()
                if best is None or d < best[0]:
                    best = (d, dx, dy, o)
        _, dx, dy, o = best
        n = int(mask.sum())
        if n < 20:
            print(f"| {pose} | {bush} | {where} | {n} | | too few plant pixels | | | | | |")
            continue
        mo, mp = o[mask].mean(axis=0), p[mask].mean(axis=0)
        ro, rp = o[~mask].mean(axis=0), p[~mask].mean(axis=0)
        bright = luma(mp) / luma(mo)
        so, sp = mo[0] / mo.sum(), mp[0] / mp.sum()
        totals[where].append((bright, sp - so, luma(rp) / luma(ro)))
        print(f"| {pose} | {bush} | {where} | {n} | {dx},{dy} | {fmt(mo)} | {fmt(mp)} | {bright:.2f} "
              f"| {so:.3f} | {sp:.3f} | {luma(rp) / luma(ro):.2f} |")
        shown = np.where(mask[..., None], 255.0, 0.0).repeat(3, axis=2)
        sheet = np.concatenate([o, p, shown], axis=1).astype(np.uint8)
        name = f"{sheets}/{pose}-{bush.replace(' ', '-').replace(',', '')}.png"
        subprocess.run(["magick", "-size", f"{w * 3}x{h}", "-depth", "8", "rgb:-", "-filter", "point",
                        "-resize", "300%", name], input=sheet.tobytes(), check=True)
    print()
    for where, rows in totals.items():
        a = np.array(rows)
        print(f"{where}: {len(a)} bushes; brightness port/original mean {a[:, 0].mean():.2f}, "
              f"{a[:, 0].min():.2f} to {a[:, 0].max():.2f}; red share port minus original mean "
              f"{a[:, 1].mean():+.3f}, {a[:, 1].min():+.3f} to {a[:, 1].max():+.3f}; "
              f"rest of the crops {a[:, 2].mean():.2f}")


if __name__ == "__main__":
    main()
