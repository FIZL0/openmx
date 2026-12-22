# R102: the light a flare adds, as ring means round the flare's own centre of mass, so the port's and the
# original's rings are centred the same way (R92's flare_diff.py picks a peak spot, which wanders on the
# moon's flat top). Also prints the plateau: how many pixels the added light is within 3 levels of its peak.
# usage: python3 -I rings.py WITH.png WITHOUT.png MAXROW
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
peak = max(max(r) for r in d)
plateau = sum(1 for r in d for v in r if v >= peak - 3)
print(f"centroid ({cx:.0f},{cy:.0f}) peak diff {peak:.0f} plateau {plateau} px total {tot/1000:.0f}k")
out = []
for r in (0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 100, 130):
    vs = []
    for ang in range(0, 360, 5):
        x = int(round(cx + r * math.cos(math.radians(ang)))); y = int(round(cy + r * math.sin(math.radians(ang))))
        if 0 <= x < w and 0 <= y < maxrow: vs.append(d[y][x])
    out.append(f"r{r} {sum(vs)/len(vs):.1f}" if vs else f"r{r} -")
print("  ".join(out))
