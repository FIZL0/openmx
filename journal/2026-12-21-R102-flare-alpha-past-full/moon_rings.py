# R102: absolute luminance ring means round the moon, for a picture where the original's hardware renderer
# draws the moon too (so software minus hardware is nothing). The moon's centre is the centroid of pixels
# over 120 within 70 px of the given guess. Sky only: no ring pixel below row MAXROW.
# usage: python3 -I moon_rings.py PNG GX GY MAXROW
import math, subprocess, sys
p, gx, gy, maxrow = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4])
d = subprocess.run(["magick", p, "-resize", "640x480!", "-colorspace", "sRGB", "-depth", "8", "-colorspace", "Gray", "gray:-"], capture_output=True, check=True).stdout
w = 640
def L(x, y): return d[y * w + x]
xs = ys = n = 0
for y in range(max(0, gy - 70), min(480, gy + 70)):
    for x in range(max(0, gx - 70), min(w, gx + 70)):
        if L(x, y) > 120: xs += x; ys += y; n += 1
cx, cy = xs / n, ys / n
tot = sum(L(x, y) for y in range(min(maxrow, 480)) for x in range(w) if math.hypot(x - cx, y - cy) < 100)
print(f"{p}: centre ({cx:.0f},{cy:.0f}) bright px {n}  sum within r100 {tot/1000:.0f}k")
out = []
for r in (0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 100):
    vs = []
    for ang in range(0, 360, 5):
        x = int(round(cx + r * math.cos(math.radians(ang)))); y = int(round(cy + r * math.sin(math.radians(ang))))
        if 0 <= x < w and 0 <= y < maxrow: vs.append(L(x, y))
    out.append(f"r{r} {sum(vs)/len(vs):.1f}")
print("  ".join(out))
