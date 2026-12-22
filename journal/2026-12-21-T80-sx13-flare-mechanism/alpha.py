"""T80: frame-buffer alpha at the places the flare's occlusion test uses, from PCSX2's draw dump
(SaveRT + SaveAlpha: *_alpha.png, grey, from (0,0); the software renderer crops to the drawn part).
usage: python3 -I alpha.py PICTURE...
  sun box: the 26x26 square at the sun that draw 454 marks (frame 0x1180, 307..332 x 154..179)
  pass N: the square each halving writes (32, 16, 8, 4, 2 px, at y 32, 70, 90, 100, 110)
  texel: (1,111), the one the flare texture's alpha is copied from
GS alpha: 128 = 1.0; the flare uses it unclamped (255 = 2.0)."""
import subprocess
import sys

BOXES = [('sun box', 307, 154, 26, 26), ('pass 1', 0, 32, 32, 32), ('pass 2', 0, 70, 16, 16),
         ('pass 3', 0, 90, 8, 8), ('pass 4', 0, 100, 4, 4), ('pass 5', 0, 110, 2, 2), ('texel', 1, 111, 1, 1)]


def load(path):
    d = subprocess.run(['magick', path, '-colorspace', 'gray', '-depth', '8', 'pgm:-'], capture_output=True, check=True).stdout
    parts = d.split(b'\n', 3)
    w, h = map(int, parts[1].split())
    return w, h, parts[3]


for path in sys.argv[1:]:
    w, h, px = load(path)
    out = []
    for name, x0, y0, bw, bh in BOXES:
        vals = [px[y * w + x] for y in range(y0, y0 + bh) for x in range(x0, x0 + bw) if x < w and y < h]
        if vals:
            out.append(f'{name} {sum(vals) / len(vals):.1f}' + (f' ({min(vals)}..{max(vals)})' if len(vals) > 1 else ''))
    if w == 128 and h == 128:  # the flare texture
        out = [f'whole {sum(px[:w * h]) / (w * h):.1f} ({min(px[:w * h])}..{max(px[:w * h])})']
    print(f'{path.split("/")[-1]} [{w}x{h}]: ' + ' | '.join(out))
