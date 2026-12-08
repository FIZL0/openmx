"""R86: B107's free09 patches, each screen against its own paint on the same ground.

The ground under every screen pixel is the probe's `ground.bin`. The original's paint is its render
target through fit.py's homography, refined here so that the original's screen follows it best; the
port's paint is `target.raw.top`.

usage: python3 -I research/b107/screen.py DIR   (DIR holds original.raw port.raw ground.bin
target.raw target.raw.top)
"""
import sys
import numpy as np

d = sys.argv[1]
load = lambda n, shape, t=np.uint8: np.frombuffer(open(f'{d}/{n}', 'rb').read(), t).reshape(shape).astype(float)
target = load('target.raw', (832, 512, 3))
top = load('target.raw.top', (900, 1000, 3))
screens = [load('original.raw', (448, 640, 3)), load('port.raw', (448, 640, 3))]
ground = load('ground.bin', (448, 640, 2), '<f4')
# fit.py's "ground to target".
H = np.array([[-18.92927, -8.238218, 9472.365], [-0.3118269, 4.602101, -4836.647],
              [-0.000873955, -0.0646369, 1.0]])
BOXES = [('near_l', 60, 40, 20, 260), ('near_r', 80, 30, 460, 260), ('mid_r', 100, 20, 420, 190),
         ('mid_l', 80, 20, 120, 215), ('bank_l', 60, 15, 40, 165)]


def bilinear(a, x, y):
    h, w = a.shape[:2]
    i, j = np.clip(x.astype(int), 0, w - 2), np.clip(y.astype(int), 0, h - 2)
    fx, fy = np.clip(x - i, 0, 1)[..., None], np.clip(y - j, 0, 1)[..., None]
    return (a[j, i] * (1 - fx) + a[j, i + 1] * fx) * (1 - fy) + (a[j + 1, i] * (1 - fx) + a[j + 1, i + 1] * fx) * fy


def texel(h, xz):
    p = np.stack([xz[..., 0] - 3810, xz[..., 1] - 3210, np.ones(xz.shape[:-1])], -1) @ h.T
    return p[..., 0] / p[..., 2], p[..., 1] / p[..., 2]


def inside(u, v):
    return (u >= 0) & (u < 383) & (v >= 64) & (v < 831)


def correlation(a, b):
    a, b = a - a.mean(), b - b.mean()
    return float((a * b).sum() / (np.linalg.norm(a) * np.linalg.norm(b) + 1e-9))


# Refine on the ground half of the screen, in tiles so that every part counts alike; the rider and
# bike (the middle) are left out.
tiles = []
for y in range(160, 400, 40):
    for x in range(0, 640, 64):
        if 200 < x + 32 < 440 and y > 180:
            continue
        py, px = np.mgrid[y:y + 40:2, x:x + 64:2]
        if (ground[py, px, 0] > 0).all():
            tiles.append((screens[0][py, px, 0], ground[py, px]))


def score(h):
    got = []
    for want, xz in tiles:
        u, v = texel(h, xz)
        if inside(u, v).mean() > 0.95:
            got.append(correlation(want, bilinear(target, u, v)[..., 0]))
    return float(np.mean(sorted(got)[len(got) // 10:])) if len(got) > len(tiles) / 3 else -1.0


# Move the homography as shifts and stretches of the texels it gives.
def moved(h, p):
    du, dv, su, sv, ku, kv = p
    return np.array([[1 + su, ku, du], [kv, 1 + sv, dv], [0, 0, 1]]) @ h


p, best = np.zeros(6), score(H)
print('tiles %d, mean correlation at the road fit %.3f' % (len(tiles), best))
steps = np.array([8, 8, 0.02, 0.02, 0.02, 0.02])
for _ in range(7):
    again = True
    while again:
        again = False
        for i in range(6):
            for s in (1, -1):
                q = p.copy()
                q[i] += s * steps[i]
                r = score(moved(H, q))
                if r > best + 1e-5:
                    p, best, again = q, r, True
    steps = steps / 2
h = moved(H, p)
print('refined %.3f, shift/stretch' % best, p.round(3).tolist())

print('patch    ground ft | screen orig, port (port/orig) | paint orig, port (port/orig) | screen/paint orig, port | corr')
for name, w, hh, x0, y0 in BOXES:
    py, px = np.mgrid[y0:y0 + hh, x0:x0 + w]
    xz = ground[py, px]
    u, v = texel(h, xz)
    m = inside(u, v) & (xz[..., 0] > 0)
    o, port = screens[0][py, px], screens[1][py, px]
    mine = bilinear(top, xz[..., 0] - 3810, xz[..., 1] - 3210)
    fmt = lambda a: ','.join('%.0f' % c for c in a)
    rat = lambda a, b: ','.join('%.2f' % c for c in a / b)
    far = np.hypot(xz[..., 0] - 4309.642, xz[..., 1] - 3310.102).mean()
    if m.mean() < 0.5:
        print(f'{name:7} {far:5.0f} | {fmt(o.mean((0, 1)))} {fmt(port.mean((0, 1)))} ({rat(port.mean((0, 1)), o.mean((0, 1)))}) | off the paint target; port paint {fmt(mine.mean((0, 1)))}')
        continue
    theirs = bilinear(target, u, v)
    so, sp, to, tp = o[m].mean(0), port[m].mean(0), theirs[m].mean(0), mine[m].mean(0)
    print(f'{name:7} {far:5.0f} | {fmt(so)} {fmt(sp)} ({rat(sp, so)}) | {fmt(to)} {fmt(tp)} ({rat(tp, to)}) | {rat(so, to)} {rat(sp, tp)} | {correlation(o[m][:, 0], theirs[m][:, 0]):.2f}')

# The ground above the HUD: the original's screen over its own paint.
py, px = np.mgrid[150:300, 0:640]
xz = ground[py, px]
u, v = texel(h, xz)
m = inside(u, v) & (xz[..., 0] > 0) & ~((px > 200) & (px < 440) & (py > 180))
o, t = screens[0][py, px][m], bilinear(target, u, v)[m]
print('all ground: screen/paint original', (o.mean(0) / t.mean(0)).round(3).tolist(),
      'port/original screen', (screens[1][py, px][m].mean(0) / o.mean(0)).round(3).tolist())
