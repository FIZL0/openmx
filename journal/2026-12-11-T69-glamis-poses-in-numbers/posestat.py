"""T69: T65's Glamis pose shots in numbers, not by eye.

For each pose: the original (T42's PCSX2 shot, stretched to 640x480) and the port's three columns
(GPU original plants, GPU default, software original plants), each read in the top band of the
frame (640x300+0+0: above the original's HUD, where the bushes and the horizon are).

Prints per picture: mean colour and red share of the band, and of its brightest 20% (leaves and
lit sand, as B149a's leafstat.py); the mean difference from the original per pixel (0-255, on a
160x75 shrink so a camera a pixel or two off does not count); and, per pose, the mean difference
between GPU original plants and GPU default at full size.

usage: python3 posestat.py ORIGINAL_DIR SHOT_DIR
"""
import subprocess
import sys

BAND = "640x300+0+0"
POSES = ["start", "centre-n", "centre-s", "centre-w", "overview", "ridge",
         "lm-bleacher_small", "lm-bleacher_long", "lm-billboard_fullbore_05", "live"]
COLUMNS = [("gpu-orig", "GPU original plants"), ("gpu-default", "GPU default"),
           ("sw-orig", "software original plants")]


def pixels(path, shrink=None):
    cmd = ["magick", path, "-resize", "640x480!", "-crop", BAND, "+repage"]
    if shrink:
        cmd += ["-resize", shrink + "!"]
    raw = subprocess.run(cmd + ["-depth", "8", "rgb:-"], capture_output=True, check=True).stdout
    return [raw[i:i + 3] for i in range(0, len(raw) - 2, 3)]


def mean(px):
    return [sum(p[c] for p in px) / len(px) for c in range(3)]


def red(m):
    return m[0] / max(1e-9, sum(m))


def brightest(px, share=0.2):
    px = sorted(px, key=lambda p: 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2], reverse=True)
    return px[: max(1, int(len(px) * share))]


def diff(a, b):
    return sum(abs(x[c] - y[c]) for x, y in zip(a, b) for c in range(3)) / (3 * len(a))


def far_off(a, b, by=40):
    """Share of pixels where any channel is off by more than `by`: a dropped or extra bush
    shows as a patch of these, where a tint shows as none."""
    return sum(1 for x, y in zip(a, b) if max(abs(x[c] - y[c]) for c in range(3)) > by) / len(a)


def fmt(m):
    return f"{m[0]:.0f},{m[1]:.0f},{m[2]:.0f}"


def main():
    odir, sdir = sys.argv[1], sys.argv[2]
    print("| Pose | Picture | Band mean | Red | Top 20% mean | Red | Diff from original | Far off | Far off, full size |")
    print("|---|---|---|---|---|---|---|---|---|")
    between = []
    for pose in POSES:
        orig = f"{odir}/{pose}.original.png"
        o_full, o_small = pixels(orig), pixels(orig, "160x75")
        rows = [("original", o_full, None, None, None)]
        for col, _ in COLUMNS:
            path = f"{sdir}/{pose}.{col}.png"
            small = pixels(path, "160x75")
            full = pixels(path)
            rows.append((col, full, diff(small, o_small), far_off(small, o_small), far_off(full, o_full)))
        for name, px, d, f, ff in rows:
            m, t = mean(px), mean(brightest(px))
            print(f"| {pose} | {name} | {fmt(m)} | {red(m):.3f} | {fmt(t)} | {red(t):.3f} | "
                  f"{'' if d is None else f'{d:.1f}'} | {'' if f is None else f'{f:.1%}'} | "
                  f"{'' if ff is None else f'{ff:.1%}'} |")
        between.append((pose, diff(rows[1][1], rows[2][1])))
    print()
    print("| Pose | GPU original plants vs GPU default, mean diff per pixel (full size) |")
    print("|---|---|")
    for pose, d in between:
        print(f"| {pose} | {d:.2f} |")


if __name__ == "__main__":
    main()
