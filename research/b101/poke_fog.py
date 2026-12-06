"""B101: set sx24's live fog colour (the three 0..255 float triples found in EE RAM by find_fog.py) on a
running kit copy, let it draw a second, and leave it paused for a shot.

Did not work: the picture did not change. These floats are the fog object's; the GS FOGCOL packets
(find_fogcol.py) are probably built from them once, so a poke after loading never reaches the screen
(not checked). That is not a sign the stands are unfogged: poke_seat_colours.py showed they are.

usage: KIT_PCSX2=N python3 -B research/b101/poke_fog.py R,G,B
"""
import sys, time
sys.path.insert(0, '.')
from ps2kit.pine import Pine

COPIES = [0xa0c090, 0xa0c110, 0xa0d2f0]
rgb = [float(v) for v in sys.argv[1].split(',')]
p = Pine(check=False, lock=False, timeout=5.0)
p.resume()
for a in COPIES:
    for k in range(3):
        p.write_f32(a + 4 * k, rgb[k])
time.sleep(1.5)
p.pause()
print('fog', [p.read_f32(COPIES[0] + 4 * k) for k in range(3)])
