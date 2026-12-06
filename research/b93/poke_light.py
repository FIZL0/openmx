"""B94: set sx24's live ambient and sun colours (the three float copies found in EE RAM, 0..1 a channel)
on a running kit copy, let it draw a second, and leave it paused for a shot.

usage: KIT_PCSX2=N python3 -B research/b93/poke_light.py AR,AG,AB SR,SG,SB   (0..255 each)
"""
import sys, time
sys.path.insert(0, '.')
from ps2kit.pine import Pine

# Where sx24's race (boot.py sx24 0 2) keeps its light colours: (ambient, sun) float triples.
COPIES = [(0x61c9f0, 0x61c9c0), (0xa0d0f0, 0xa0d1f0), (0x11a7dc0, 0x11a7d90)]
amb = [float(v) / 255 for v in sys.argv[1].split(',')]
sun = [float(v) / 255 for v in sys.argv[2].split(',')]
p = Pine(check=False, lock=False, timeout=5.0)
p.resume()
for a, s in COPIES:
    for k in range(3):
        p.write_f32(a + 4 * k, amb[k])
        p.write_f32(s + 4 * k, sun[k])
time.sleep(1.5)
p.pause()
print('ambient', [round(p.read_f32(COPIES[0][0] + 4 * k) * 255, 1) for k in range(3)],
      'sun', [round(p.read_f32(COPIES[0][1] + 4 * k) * 255, 1) for k in range(3)])
