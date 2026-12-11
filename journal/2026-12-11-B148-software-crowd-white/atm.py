# B148: an .atm's first frame, level by level: mean brightness, alpha, and what passes the seats'
# alpha test (160 of 255). Optionally writes each level as PREFIX_WxH.ppm and its alpha as .pgm.
#   python3 -I atm.py FILE.atm [PREFIX]
import struct
import sys


def le(d, a):
    return struct.unpack_from('<I', d, a)[0]


def unswizzle(i):
    return (i & 0xE7) | ((i & 0x08) << 1) | ((i & 0x10) >> 1)


d = open(sys.argv[1], 'rb').read()
if sys.argv[1].lower().endswith('.pst'):
    frames, f = 1, d
else:
    frames = le(d, 4)
    size = (len(d) - 12) // frames
    frame = int(sys.argv[3]) if len(sys.argv) > 3 else 0
    f = d[12 + frame * size:12 + (frame + 1) * size]
pal = []
for i in range(256):
    a = 8 + 4 * unswizzle(i)
    pal.append((f[a], f[a + 1], f[a + 2], min(255, f[a + 3] * 2)))
at = 1036
mips = []
for _ in range(le(f, 1032)):
    h, w, c = le(f, at), le(f, at + 4), le(f, at + 8)
    mips.append((w, h, at + 16))
    at += 16 + c
print('frames', frames, 'levels', [(w, h) for w, h, _ in reversed(mips)])
for w, h, a in reversed(mips):
    rgba = [pal[p] for p in f[a:a + w * h]]
    n = len(rgba)
    lum = [0.3 * r + 0.59 * g + 0.11 * b for r, g, b, _ in rgba]
    passing = [l for l, p in zip(lum, rgba) if p[3] >= 160]
    failing = [l for l, p in zip(lum, rgba) if p[3] < 160]
    print(f'{w}x{h}: brightness {sum(lum) / n:.1f}, alpha {sum(p[3] for p in rgba) / n:.1f}, '
          f'passing {len(passing) / n:.2f} at {sum(passing) / max(1, len(passing)):.1f}, '
          f'failing at {sum(failing) / max(1, len(failing)):.1f}, '
          f'by alpha {sum(l * p[3] / 255 for l, p in zip(lum, rgba)) / n:.1f}')
    if len(sys.argv) > 2:
        with open(f'{sys.argv[2]}_{w}x{h}.ppm', 'wb') as o:
            o.write(f'P6 {w} {h} 255\n'.encode())
            o.write(bytes(c for p in rgba for c in p[:3]))
        with open(f'{sys.argv[2]}_{w}x{h}_a.pgm', 'wb') as o:
            o.write(f'P5 {w} {h} 255\n'.encode())
            o.write(bytes(p[3] for p in rgba))
