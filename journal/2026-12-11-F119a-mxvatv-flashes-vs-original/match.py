# F119a: which of the scene's numbered flashes are in the original's pools. Reads each pooled model's
# position (+0x60) out of an EE RAM image and finds the scene entry placed there.
#   python3 -I match.py RAM.bin SCENE.scn OBJ [OBJ...]
import re, struct, sys
from collections import Counter
ram = open(sys.argv[1], 'rb').read()
scene = open(sys.argv[2], 'rb').read().decode('latin-1')


def word(a):
    return struct.unpack_from('<I', ram, a & 0x1ffffff)[0]


def f32(a):
    return struct.unpack_from('<f', ram, a & 0x1ffffff)[0]


# Every [ModelN] entry in file order: (model number, name, position).
entries = []
for m in re.finditer(r'\[Model(\d+)\]\s*SLT=(\S+)\s*Position=([-\d.]+),([-\d.]+),([-\d.]+)', scene):
    entries.append((int(m.group(1)), m.group(2), tuple(float(m.group(k)) for k in (3, 4, 5))))
flashes = [e for e in entries if re.fullmatch(r'(?i)cameraflash\d\d', e[1])]
print('scene: %d models, %d numbered flashes: %s' % (len(entries), len(flashes), dict(Counter(e[1] for e in flashes))))
for o in sys.argv[3:]:
    o = int(o, 16)
    size, data = word(o + 0x24), word(o + 0x2c)
    count, head, ring = word(o + 0x40), word(o + 0x44), word(o + 0x48)
    models = [word(data + 4 * k) for k in range(size)]
    queue = word(o + 0x3c)
    models += [word(queue + 8 * ((head + k) % ring) + 4) for k in range(count)]
    found, names = [], Counter()
    for m in models:
        p = tuple(f32(m + 0x60 + 4 * k) for k in range(3))
        hit = [e for e in flashes if all(abs(a - b) < 0.01 for a, b in zip(p, e[2]))]
        if hit:
            found.append(hit[0])
            names[hit[0][1]] += 1
    print('object %#x: %d pooled + %d lit = %d models, %d matched in the scene: %s' % (o, size, count, len(models), len(found), dict(names)))
    group = [e for e in flashes if e[1].lower() == found[0][1].lower()] if found else []
    place = sorted(group.index(e) for e in found)
    print('  places in its group of %d (first 20): %s' % (len(group), place[:20]))
    print('  place mod 4: %s' % dict(Counter(k % 4 for k in place)))
    print('  [ModelN] number mod 4: %s' % dict(Counter(e[0] % 4 for e in found)))
    print('  place among all models mod 4: %s' % dict(Counter(entries.index(e) % 4 for e in found)))
    print('  place among all flashes mod 4: %s' % dict(Counter(flashes.index(e) % 4 for e in found)))
    ys = Counter(round(e[2][1], 1) for e in found)
    print('  heights matched: %s' % dict(sorted(ys.items())))
    print('  heights in group: %s' % dict(sorted(Counter(round(e[2][1], 1) for e in group).items())))
