# R92: radial brightness profile round the sun in a 640x480 picture. Standard library only.
# usage: python3 -I profile.py PICTURE [cx cy]   (cx cy: the sun's place; found as the brightest blur if left out)
import math, subprocess, sys
def load(path):
    d = subprocess.run(["magick", path, "-resize", "640x480!", "-colorspace", "sRGB", "-depth", "8", "ppm:-"], capture_output=True, check=True).stdout
    parts = d.split(b"\n", 3)
    w, h = map(int, parts[1].split())
    px = parts[3]
    return w, h, px
def lum(px, w, x, y):
    i = 3 * (y * w + x)
    return 0.299 * px[i] + 0.587 * px[i + 1] + 0.114 * px[i + 2]
def main():
    w, h, px = load(sys.argv[1])
    if len(sys.argv) > 3:
        cx, cy = float(sys.argv[2]), float(sys.argv[3])
    else:
        best = (-1, 0, 0)
        for y in range(10, 300, 2):
            for x in range(10, w - 10, 2):
                s = 0.0
                for dy in (-4, 0, 4):
                    for dx in (-4, 0, 4):
                        s += lum(px, w, x + dx, y + dy)
                if s > best[0]:
                    best = (s, x, y)
        cx, cy = best[1], best[2]
    print(f"sun at ({cx:.0f},{cy:.0f}) peak lum {lum(px, w, int(cx), int(cy)):.0f}")
    # median over the sky half-circle above the sun (angles 200..340 deg, up is -y) and the sideways wedges
    print("r   med_up  med_all")
    for r in (0, 4, 8, 12, 16, 24, 32, 48, 64, 80, 100, 130, 160, 200, 250):
        vals = []
        for a in range(0, 360, 5):
            x = int(round(cx + r * math.cos(math.radians(a))))
            y = int(round(cy + r * math.sin(math.radians(a))))
            if 0 <= x < w and 0 <= y < h:
                vals.append((a, lum(px, w, x, y)))
        up = sorted(v for a, v in vals if 200 <= a <= 340)
        al = sorted(v for a, v in vals)
        med = lambda s: s[len(s) // 2] if s else float('nan')
        print(f"{r:<4}{med(up):7.1f}{med(al):9.1f}")
main()
