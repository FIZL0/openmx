"""B101: set the vertex colours of sx24's crowd seat models live in a kit copy, to see how much of the
crowd's colour is its own and how much shows through it.

The two seat models (sdb_seating_night01-12 and 13-46, byte-identical within each group) are copied
into EE RAM once per instance (find_member.py lists the copies; one more copy, off the 16-byte grid, is
the load buffer). Every 4-byte group inside a copy that is one of the seats' colours on the disc
(51,51,51,128 and the rest, from crates/game-render's psg reader) is set to R,G,B,128. The copies are found
by matching the two members' bytes (SEAT_A, SEAT_B: the .psg files pulled off sx24.res) in RAM.

usage: KIT_PCSX2=N python3 -B research/b101/poke_seat_colours.py R,G,B SEAT_A SEAT_B [--from R,G,B/R,G,B...] | --restore

--from pokes only those colours (and any model given, as sdb_stadium_night.psg with --from 36,36,36).
"""
import sys, time
sys.path.insert(0, '.')
from ps2kit.pine import Pine

LO, HI = 0x9a0000, 0xa60000
COLOURS = {(51, 51, 51), (66, 66, 66), (73, 77, 84), (81, 84, 90), (85, 89, 94), (94, 94, 101)}
state = 'research/b101/seat_colours.txt'
p = Pine(check=False, lock=False, timeout=5.0)
if '--restore' in sys.argv:
    for line in open(state):
        a, b = line.split()
        p.write32(int(a, 16), int(b, 16))
    print('restored')
    raise SystemExit
rgb = [int(v) for v in sys.argv[1].split(',')]
data = p.read_block(LO, HI - LO)
inside = set()
files = [a for a in sys.argv[2:] if a.endswith('.psg')]
if '--from' in sys.argv:
    COLOURS = {tuple(int(v) for v in c.split(',')) for c in sys.argv[sys.argv.index('--from') + 1].split('/')}
for path in files:
    d = open(path, 'rb').read()
    for at in range(0, len(d) - 32, 64):
        i = data.find(d[at:at + 32])
        while i >= 0:
            inside.update(range(i - at, i - at + len(d)))
            i = data.find(d[at:at + 32], i + 1)
saved = []
for i in range(0, len(data) - 4, 4):
    if i in inside and data[i + 3] == 0x80 and tuple(data[i:i + 3]) in COLOURS:
        saved.append((LO + i, int.from_bytes(data[i:i + 4], 'little')))
with open(state, 'w') as f:
    for a, w in saved:
        f.write(f'{a:x} {w:x}\n')
new = rgb[0] | rgb[1] << 8 | rgb[2] << 16 | 0x80 << 24
for a, _ in saved:
    p.write32(a, new)
print('poked', len(saved), 'colours')
p.resume()
time.sleep(1.5)
p.pause()
