#!/usr/bin/env python3
"""T85: the port's fade for each Glamis plant at a pose, beside the original's plant draws in a GS dump.

The port (crates/game-render/src/eco.rs): a plant's seen distance is its horizontal distance from the
eye times sqrt(fov/77) (`seen_distance`); its fade byte is (int)(128·(d − 200)/100) between Glamis's
EcoDistance3D 200 and EcoDistance2D 300 (`look`); the model's alpha is k/128 with
k = clamp(128 − (f − 32)·128/96, 0, 128) (`mxvatv_plant_fade`); the GS reference the original would
test it at is (int)(k/2) (`mxvatv_plant_reference`). The software renderer draws that alpha as the
share of the model's pixels it keeps (F121's `soft_cover`).

The plants come from the built mod's nat03.esb as Ecosystem::parse reads it, positions in 65536ths of
the map's 5760 ft (the original's eco scale 11.3778 units a foot is 65536/5760). Heights are the file's
(only used to place a plant on screen; the fade is horizontal).

Each fading plant on screen is printed with its projected x on the dump's 640-wide frame, and matched
to the original's plant draws (`*.plants.out.txt`, T58's plants.py) whose box holds that x.

    python3 -I research/plant-fade-dump/compare.py POSE PLANTS_OUT
POSE is x,y,z,yaw,pitch,fov as `--shot-pose` (ride.py's pose file).
"""
import math, os, re, struct, sys

ESB = os.path.expanduser('~/repos/openmx-mods/out/mods/tracks/mxvatv_nat03/Env/nat03/nat03.esb')
EXTENT, NEAR, FAR = 5760.0, 200.0, 300.0
x0, y0, z0, yaw, pitch, fov = (float(v) for v in sys.argv[1].split(','))
d = open(ESB, 'rb').read()
p = 0


def take(n):
    global p
    p += n
    return d[p - n:p]


def u8():
    return take(1)[0]


def string():
    n = u8()
    return take(n).split(b'\0')[0].decode('latin-1')


version = struct.unpack('<I', take(4))[0]
species = []
for slot in range(256):
    if not u8():
        continue
    model = string()
    string()
    take(4 * 6 + 4 * 5 + 12)
    if version == 2:
        take(36)
        if u8():
            string()
    count = struct.unpack('<I', take(4))[0]
    take(count * (4 + 12 + 12 + 8))
    species.append((slot, model))
if u8():
    string()
if version == 2:
    take(4)
    if u8():
        string()
count = struct.unpack('<I', take(4))[0]
slots = {s: m for s, m in species}
plants = []
for _ in range(count):
    kind = u8()
    x, y, z = struct.unpack('<HHH', take(6))
    take(2)
    s = EXTENT / 65536.0
    plants.append((slots.get(kind & 0x7f, '?'), x * s, y * s, z * s))
assert p == len(d), (p, len(d))

# The camera: forward from yaw/pitch, right = forward × up (yaw 0 along +z, 90 along +x).
fy, fp = math.radians(yaw), math.radians(pitch)
fwd = (math.sin(fy) * math.cos(fp), math.sin(fp), math.cos(fy) * math.cos(fp))
right = (math.cos(fy), 0.0, -math.sin(fy))
up = (fwd[1] * right[2] - fwd[2] * right[1], fwd[2] * right[0] - fwd[0] * right[2], fwd[0] * right[1] - fwd[1] * right[0])
t = math.tan(math.radians(fov) / 2)


def k_of(f):
    return max(0.0, min(128.0, 128.0 - (f - 32) * 128.0 / 96.0))


boxes = []
for line in open(sys.argv[2]):
    m = re.search(r'n (\d+) box (-?\d+),(-?\d+)--?(\d+),(\d+).*AREF (\d+)', line)
    if m and 'upload' in line:
        n, bx0, by0, bx1, by1, aref = (int(g) for g in m.groups())
        boxes.append((bx0, bx1, by0, by1, aref, n))

print('pose', sys.argv[1], '| %d plants in nat03.esb' % len(plants))
print('%-14s %8s %8s %6s %4s %6s %5s %5s %4s  %s' % ('plant', 'x', 'z', 'seen', 'f', 'alpha', 'AREF', 'sx', 'sy', 'original draws whose box holds sx,sy (AREF)'))
for model, x, y, z in plants:
    v = (x - x0, y - y0, z - z0)
    depth = sum(a * b for a, b in zip(v, fwd))
    if depth <= 1:
        continue
    sx = 320 + 320 * sum(a * b for a, b in zip(v, right)) / (depth * t)
    sy = 224 - 320 * sum(a * b for a, b in zip(v, up)) / (depth * t) * 448 / 480
    if not -40 < sx < 680:
        continue
    seen = math.sqrt(((x - x0) ** 2 + (z - z0) ** 2) * fov / 77.0)
    if not NEAR <= seen <= FAR:
        continue
    f = min(int(128 * (seen - NEAR) / (FAR - NEAR)), 127)
    if f == 0:
        continue
    k = k_of(f)
    # The plant's base point: its box must hold it in x and, within 12 px, in y (the original's
    # frame is 448 lines, the projection's vertical scale is approximate).
    near_boxes = [b for b in boxes if b[0] - 4 <= sx <= b[1] + 4 and b[2] - 12 <= sy <= b[3] + 12]
    print('%-14s %8.1f %8.1f %6.1f %4d %6.3f %5d %5.0f %4.0f  %s' % (
        model[:14], x, z, seen, f, k / 128, int(k * 0.5), sx, sy,
        ' '.join('%d,%d-%d,%d(%d)' % (b[0], b[2], b[1], b[3], b[4]) for b in near_boxes)))
print()
print('original plant draws (box, AREF, alpha = 2·AREF/128, the fade byte it implies):')
for bx0, bx1, by0, by1, aref, n in boxes:
    f = 32 + (128 - 2 * aref) * 96 / 128
    print('  box %d,%d-%d,%d  n %d  AREF %d  alpha %.3f  f %.0f..%.0f  seen %.1f..%.1f ft' % (
        bx0, by0, bx1, by1, n, aref, 2 * aref / 128, f - 1.5, f, NEAR + (f - 1.5) * 100 / 128, NEAR + f * 100 / 128))
