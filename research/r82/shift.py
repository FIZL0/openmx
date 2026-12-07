"""R82: is the port's railing edge lower or higher than the original's, or just steeper?

For the 140 columns of crowd_up_c, take the row means of grey over rows 62-75 of each 640x448 shot,
and find the vertical shift (in rows, with a gain and offset fitted) that best lays the port's profile
on the original's. Also the steepest one-row climb of each.

usage: python3 -B research/r82/shift.py DIR   (DIR holds the *.640.png files compare.sh made)
"""
import subprocess, sys

d = sys.argv[1]


def profile(name):
    raw = subprocess.run(
        ["magick", f"{d}/{name}.640.png", "-crop", "140x30+250+54", "+repage", "-depth", "8", "gray:-"],
        capture_output=True, check=True).stdout
    return {54 + r: sum(raw[r * 140:(r + 1) * 140]) / 140 for r in range(30)}


def fit(orig, port, shift):
    ys = range(62, 76)
    a = []
    for y in ys:
        p = y + shift
        lo = int(p // 1)
        a.append(port[lo] + (port[lo + 1] - port[lo]) * (p - lo))
    b = [orig[y] for y in ys]
    ma, mb = sum(a) / len(a), sum(b) / len(b)
    gain = sum((x - ma) * (y - mb) for x, y in zip(a, b)) / sum((x - ma) ** 2 for x in a)
    rms = (sum((mb + gain * (x - ma) - y) ** 2 for x, y in zip(a, b)) / len(a)) ** 0.5
    return rms, gain


orig = profile("original")
print("profile rows 62-75, then best shift (rows, + = port edge lower), gain, rms, steepest climb")
for name in ["original", "port-b94.blend", "port-b93", "port-now"]:
    port = profile(name)
    shift = min((s / 10 for s in range(-30, 31)), key=lambda s: fit(orig, port, s)[0])
    rms, gain = fit(orig, port, shift)
    climb = max(port[y + 1] - port[y] for y in range(62, 75))
    print(f"{name:15s}", " ".join(f"{port[y]:.0f}" for y in range(62, 76)),
          f"| shift {shift:+.1f} gain {gain:.2f} rms {rms:.1f} climb {climb:.1f}")
