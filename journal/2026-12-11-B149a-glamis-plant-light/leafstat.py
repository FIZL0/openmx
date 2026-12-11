"""B149a: mean colour of the brightest share of pixels in a crop of a picture (plant leaves over
darker ground), to compare the port's plants with the original's in numbers.
usage: python3 leafstat.py IMAGE WxH+X+Y [share]"""
import subprocess, sys

img, geom = sys.argv[1], sys.argv[2]
share = float(sys.argv[3]) if len(sys.argv) > 3 else 0.2
raw = subprocess.run(["magick", img, "-crop", geom, "+repage", "-depth", "8", "rgb:-"], capture_output=True, check=True).stdout
px = [raw[i:i + 3] for i in range(0, len(raw) - 2, 3)]
px.sort(key=lambda p: 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2], reverse=True)
top = px[: max(1, int(len(px) * share))]
mean = [sum(p[c] for p in top) / len(top) for c in range(3)]
s = sum(mean)
print(f"{img.split('/')[-1]} {geom}: top {share:.0%} mean rgb {mean[0]:.0f},{mean[1]:.0f},{mean[2]:.0f}"
      f"  share r/g/b {mean[0]/s:.3f},{mean[1]/s:.3f},{mean[2]/s:.3f}")
