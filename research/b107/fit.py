"""R86: which ground each texel of the original's paint target shows, as a homography (the paint is
drawn on a flat plane, so one is exact). Fitted to the road in it: its centre dashes and its left
edge line, whose place on the ground the port's paint seen from above gives (`target.raw.top`, a foot
a texel from x 3810, z 3210, 1000 by 900; the probe writes it). Which dash is which is chosen by how
well the whole target then matches. Prints the homography and each band of the target against the
port's paint on the same ground.

usage: python3 -I research/b107/fit.py target.raw target.raw.top
"""
import sys
import numpy as np

X0, Z0, TW, TH = 3810.0, 3210.0, 1000, 900
# Read off the top view: dash centres every 31.75 ft from z 3231.8 at x 4464; the left line at 4434.
DASH_X, DASH_Z, DASH_STEP, EDGE_X = 4464.0, 3231.8, 31.75, 4434.0
# Read off the target of this save state: (u, v).
DASHES = [(226.0, 97.8), (233.6, 110.4), (242.0, 124.9), (252.5, 142.2), (264.7, 162.8), (279.5, 187.8),
          (298.6, 219.5), (322.7, 259.8), (354.7, 313.5)]
EDGE = [(193.0, 80.0), (257.0, 200.0), (295.0, 280.0), (314.0, 320.0), (333.0, 360.0), (353.0, 400.0), (372.0, 440.0)]
target = np.frombuffer(open(sys.argv[1], 'rb').read(), np.uint8).reshape(832, 512, 3).astype(float)
top = np.frombuffer(open(sys.argv[2], 'rb').read(), np.uint8).reshape(TH, TW, 3).astype(float)


def homography(first):
    """Target (u, v) to ground (x - X0, z - Z0), if the first (farthest) dash listed is number
    `first`. The road alone leaves a shear open, so a camera that looks along +z (it does, to 0.4
    degrees) is assumed: v = (a + b z) / (z + c), u = u0 + (f x + g) / (z + c)."""
    z = np.array([DASH_Z + DASH_STEP * (first - k) - Z0 for k in range(len(DASHES))])
    u, v = np.array(DASHES).T
    a, b, c = np.linalg.lstsq(np.stack([np.ones_like(z), z, -v], 1), v * z, rcond=None)[0]
    eu, ev = np.array(EDGE).T
    ez = (a - c * ev) / (ev - b)
    au, az = np.concatenate([u, eu]), np.concatenate([z, ez])
    ax = np.concatenate([np.full(len(u), DASH_X - X0), np.full(len(eu), EDGE_X - X0)])
    u0, f, g = np.linalg.lstsq(np.stack([az + c, ax, np.ones_like(ax)], 1), au * (az + c), rcond=None)[0]
    ground_to_target = np.array([[f, u0, g + u0 * c], [0, b, a], [0, 1, c]])
    h = np.linalg.inv(ground_to_target)
    return h / h[2, 2]


def at(h, u, v):
    w = h[2, 0] * u + h[2, 1] * v + h[2, 2]
    return (h[0, 0] * u + h[0, 1] * v + h[0, 2]) / w, (h[1, 0] * u + h[1, 1] * v + h[1, 2]) / w


def sample(x, z):
    i = np.clip(x.astype(int), 0, TW - 2)
    j = np.clip(z.astype(int), 0, TH - 2)
    fx, fz = np.clip(x - i, 0, 1)[..., None], np.clip(z - j, 0, 1)[..., None]
    return (top[j, i] * (1 - fx) + top[j, i + 1] * fx) * (1 - fz) + (top[j + 1, i] * (1 - fx) + top[j + 1, i + 1] * fx) * fz


def correlation(a, b):
    a, b = a - a.mean(), b - b.mean()
    return float(a @ b / (np.linalg.norm(a) * np.linalg.norm(b) + 1e-9))


gu, gv = np.meshgrid(np.arange(8, 376, 2), np.arange(80, 824, 2))
tried = []
for first in range(0, 28):
    h = homography(first)
    x, z = at(h, gu, gv)
    inside = (x > 0) & (x < TW - 1) & (z > 0) & (z < TH - 1)
    if inside.mean() > 0.7:
        tried.append((correlation(target[gv[inside], gu[inside], 0], sample(x, z)[inside][:, 0]), first))
tried.sort(reverse=True)
print('dash number, correlation:', [(f, round(c, 3)) for c, f in tried[:4]])
h = homography(tried[0][1])


# The road only reaches texel row 313: refine all eight numbers on the whole target, each band of
# rows counting alike so that the near ground does too. Moved as the ground under four corners.
def through(corners):
    rows, rhs = [], []
    for (u, v), (x, z) in zip(CORNERS, corners.reshape(4, 2)):
        rows += [[u, v, 1, 0, 0, 0, -u * x, -v * x], [0, 0, 0, u, v, 1, -u * z, -v * z]]
        rhs += [x, z]
    return np.append(np.linalg.solve(np.array(rows), np.array(rhs)), 1.0).reshape(3, 3)


CORNERS = [(40, 140), (340, 140), (340, 800), (40, 800)]
bands = [np.meshgrid(np.arange(8, 376, 4), np.arange(lo, lo + 64, 4)) for lo in range(64, 832, 64)]
seen = [target[v, u, 0].ravel() for u, v in bands]


def score(corners):
    h = through(corners)
    total = 0.0
    for (u, v), want in zip(bands, seen):
        total += correlation(want, sample(*at(h, u, v))[..., 0].ravel())
    return total / len(bands)


corners = np.array([c for u, v in CORNERS for c in at(h, u, v)])
best, step = score(corners), 16.0
print('mean band correlation from the road: %.3f' % best)
while step >= 0.1:
    moved = False
    for move in [np.eye(8)[i] for i in range(8)] + [np.tile([1, 0], 4), np.tile([0, 1], 4),
                                                   np.array([0, 0, 0, 0, 0, 1, 0, 1.0]), np.array([0, 0, 0, 0, 1.0, 0, 1, 0])]:
        for sign in (step, -step):
            r = score(corners + sign * move)
            if r > best + 1e-5:
                best, corners, moved = r, corners + sign * move, True
    if not moved:
        step /= 2
h = through(corners)
print('mean band correlation refined: %.3f' % best)
back = np.linalg.inv(h)
print('ground (x - 3810, z - 3210, 1) to target:', (back / back[2, 2]).tolist())
u, v = np.array(DASHES + EDGE).T
x, z = at(h, u, v)
print('dash miss ft', np.abs(x[:9] + X0 - DASH_X).round(1).tolist(), 'edge miss ft', np.abs(x[9:] + X0 - EDGE_X).round(1).tolist())
gu, gv = np.meshgrid(np.arange(8, 376), np.arange(64, 832))
x, z = at(h, gu, gv)
mine, theirs = sample(x, z), target[gv, gu]
inside = (x > 0) & (x < TW - 1) & (z > 0) & (z < TH - 1)
for lo in range(64, 832, 64):
    m = inside & (gv >= lo) & (gv < lo + 64)
    o, p = theirs[m].mean(0), mine[m].mean(0)
    print('%3d..%3d z %4.0f original %s port %s ratio %s correlation %.2f' % (
        lo, lo + 64, z[m].mean() + Z0, o.round().astype(int).tolist(), p.round().astype(int).tolist(), (p / o).round(3).tolist(),
        correlation(theirs[m][:, 0], mine[m][:, 0])))
o, p = theirs[inside].mean(0), mine[inside].mean(0)
print('all original %s port %s ratio %s' % (o.round().astype(int).tolist(), p.round().astype(int).tolist(), (p / o).round(3).tolist()))
