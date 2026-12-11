# R92: what the flare adds to a picture: (picture with the flare) - (the same picture without it), per pixel
# luminance on a 640x480 frame, sky part only (rows above the horizon row given). Standard library only.
# usage: python3 -I flare_diff.py WITH.png WITHOUT.png MAXROW
import math, subprocess, sys
def load(path):
    d = subprocess.run(["magick", path, "-resize", "640x480!", "-colorspace", "sRGB", "-depth", "8", "ppm:-"], capture_output=True, check=True).stdout
    p = d.split(b"\n", 3)
    w, h = map(int, p[1].split())
    return w, h, p[3]
def L(px, w, x, y):
    i = 3 * (y * w + x)
    return 0.299 * px[i] + 0.587 * px[i + 1] + 0.114 * px[i + 2]
a, b, maxrow = sys.argv[1], sys.argv[2], int(sys.argv[3])
w, h, A = load(a); _, _, B = load(b)
d = [[max(0.0, L(A, w, x, y) - L(B, w, x, y)) if y < maxrow else 0.0 for x in range(w)] for y in range(h)]
tot = sum(map(sum, d))
cx = sum(x * v for row in d for x, v in enumerate(row)) / tot
cy = sum(y * v for y, row in enumerate(d) for v in row) / tot
# the sun is where the diff is largest on a sparse 3x3 sample (6 px apart) sum
best = (0, 0, 0)
for y in range(8, maxrow, 2):
    for x in range(8, w - 8, 2):
        s = sum(d[y + j][x + i] for j in (-6, 0, 6) for i in (-6, 0, 6))
        if s > best[0]: best = (s, x, y)
sx, sy = best[1], best[2]
print(f"centroid ({cx:.0f},{cy:.0f}) peak-spot ({sx},{sy}) peak diff {max(max(r) for r in d):.0f}  total {tot/1000:.0f}k")
print("r  mean_diff(angles up/sideways, sky only)")
rows = []
for r in (0, 4, 8, 16, 24, 32, 48, 64, 80, 100, 130, 160, 200, 250, 300):
    vs = []
    for ang in range(0, 360, 5):
        x = int(round(sx + r * math.cos(math.radians(ang)))); y = int(round(sy + r * math.sin(math.radians(ang))))
        if 0 <= x < w and 0 <= y < maxrow: vs.append(d[y][x])
    m = sum(vs) / len(vs) if vs else float('nan')
    rows.append((r, m)); print(f"{r:<4}{m:7.1f}")
pk = rows[0][1]
for frac in (0.5, 0.25, 0.1):
    rr = next((r for r, m in rows if m < pk * frac), None)
    print(f"falls under {int(frac*100)}% of the centre by r = {rr}")
