# T107: rides (or only watches) an SX04 race of MX vs. ATV Unleashed in PCSX2 copy 9 and logs, for every
# game frame, the three flash groups, each racer's card and each bike's place on the track.
#   race.sh OUT.csv SECONDS idle                      the player sits still (records the AI riders' lines)
#   race.sh OUT.csv SECONDS follow LINE.csv RIDER     steers the player along RIDER's line in LINE.csv
# Starts from state slot 9 (the gate, 1 lap, 4 opponents). The addresses are that state's own: heap
# objects, found by their vtables with bikes.py.
import csv, math, struct, sys, time
from ps2kit.pine import Pine
from ps2kit import pad

NODES = [0x1d13620, 0x1d5d130, 0x1dab580, 0x1def760, 0x1e27360]   # bike +0xe4
BIKES = [0x1d13ba0, 0x1d67280, 0x1da9260, 0x1ded330, 0x1e2eed0]
CARDS = [0x687d80, 0x687f70, 0x688160, 0x688350, 0x688540]        # bike +0x680
GROUPS = [0x136edf0, 0xf03e30, 0x1433bd0]                         # CameraFlash01, 02, 03
FRAME = 0x3fa6d8

import os
# TRICK="20 45": from each of these seconds on, the next jump of the player gets one stunt (triangle held in the air).
# LOOK: how far ahead it aims, in seconds; SLOW: the turn (radians) above which it brakes.
tricks = [float(t) for t in os.environ.get('TRICK', '').split()]
look, slow_at = float(os.environ.get('LOOK', '0.35')), float(os.environ.get('SLOW', '0.6'))
button = os.environ.get('BUTTON', 'triangle')
# SLOT: the state to start from (9 the gate). KEEP=9: state 8 is written at that second and the ride ends, with
# the player's gap to the leader printed: win.py goes on from the best of several such legs.
slot, keep = int(os.environ.get('SLOT', '9')), float(os.environ.get('KEEP', '0'))
air, held, done_at = 0, None, None
out, secs, mode = sys.argv[1], float(sys.argv[2]), sys.argv[3]
line = None
if mode == 'follow':
    k = int(sys.argv[5])
    line = []
    for r in csv.DictReader(open(sys.argv[4])):
        p = (float(r['x%d' % k]), float(r['z%d' % k]))
        if not line or math.dist(p, line[-1]) > 3:
            line.append(p)

p = Pine()
pad.send(['release'])
p.load_state(slot)
time.sleep(1.5)
regions = [(FRAME, 4)] + [(g + 0x24, 0x40) for g in GROUPS] + [(c, 0x80) for c in CARDS]
regions += [(n + 0x70, 0x40) for n in NODES] + [(b + 0x1528, 4) for b in BIKES] + [(b + 0x324, 4) for b in BIKES]
fields = ['frame']
for g in range(1, 4):
    fields += ['hidden%d' % g, 'lit%d' % g, 'head%d' % g, 'level%d' % g, 'length%d' % g, 'rate%d' % g]
for k in range(5):
    fields += ['x%d' % k, 'y%d' % k, 'z%d' % k, 'fx%d' % k, 'fz%d' % k, 'uy%d' % k, 'flags%d' % k, 'place%d' % k, 'stunt%d' % k, 'ground%d' % k]
f = open(out, 'w', newline='')
w = csv.writer(f)
w.writerow(fields)
frame = p.frame()
first = frame
at, last_steer, gas, t_print = (0 if slot == 9 else None), None, False, 0
stuck, prev = 0, None
missed = 0
while frame - first < secs * 60:
    new = p.next_frame(frame)
    missed += max(0, new - frame - 1)
    frame = new
    b = p.read_regions(regions)
    u = lambda o: struct.unpack_from('<I', b, o)[0]
    fl = lambda o: struct.unpack_from('<f', b, o)[0]
    row, o = [u(0)], 4
    for g in range(3):
        # hidden +0x24, lit +0x40, head +0x44, level +0x50, length +0x58, rate +0x5c
        row += [u(o), u(o + 0x1c), u(o + 0x20), round(fl(o + 0x2c), 6), round(fl(o + 0x34), 4), round(fl(o + 0x38), 5)]
        o += 0x40
    cards = [(u(o + k * 0x80 + 8), u(o + k * 0x80 + 0x2c)) for k in range(5)]
    o += 5 * 0x80
    nodes = [[fl(o + k * 0x40 + j * 4) for j in range(16)] for k in range(5)]
    o += 5 * 0x40
    stunts = [struct.unpack_from('<i', b, o + 4 * k)[0] for k in range(5)]
    ground = [u(o + 20 + 4 * k) for k in range(5)]
    for k in range(5):
        n = nodes[k]
        row += [round(n[12], 2), round(n[13], 2), round(n[14], 2), round(n[8], 3), round(n[10], 3), round(n[5], 3),
                hex(cards[k][0]), cards[k][1], stunts[k], ground[k]]
    w.writerow(row)
    me = nodes[0]
    x, z = me[12], me[14]
    if mode == 'follow':
        # The nearest point of the line ahead of the last one, then a point further on to aim at.
        if at is None:
            at = min(range(len(line)), key=lambda i: math.dist(line[i], (x, z)) + 9 * abs(i / len(line) - float(os.environ['AT'])) * 100)
        best = min(range(at, min(at + 25, len(line))), key=lambda i: math.dist(line[i], (x, z)))
        at = best
        v = 0 if prev is None else math.dist(prev, (x, z)) * 30
        prev = (x, z)
        aim = line[min(at + 5 + int(v * look / 3), len(line) - 1)]
        want = math.atan2(aim[0] - x, aim[1] - z)
        have = math.atan2(me[8], me[10])
        d = (want - have + math.pi) % (2 * math.pi) - math.pi
        steer = max(-1, min(1, d * 2.2))
        cmds = []
        if last_steer is None or abs(steer - last_steer) > 0.04:
            cmds.append('stick l %.2f 0' % steer)
            last_steer = steer
        slow = abs(d) > slow_at and v > 35
        if slow == gas:
            cmds += ['up cross', 'down square'] if slow else ['up square', 'down cross']
            gas = not slow
        t = (frame - first) / 60
        air = 0 if ground[0] else air + 1
        if held is None and tricks and t >= tricks[0] and air >= 4 and me[13] > 0 and not slow:
            tricks.pop(0)
            held = t
            cmds.append('down ' + button)
        elif held is not None and (t - held > 0.6 or ground[0]):
            held = None
            cmds.append('up ' + button)
        if cards[0][0] & 1 and done_at is None:
            done_at = t
            print('FINISHED at %.2f place %d' % (t, cards[0][1]), flush=True)
        if keep and t > keep and ground[0] and v > 25 and done_at is None:
            # The gap to the leading rider, in points of the line (3 ft each).
            near = range(max(0, at - 90), min(len(line), at + 90))
            others = [min(near, key=lambda i: math.dist(line[i], (nodes[j][12], nodes[j][14]))) for j in range(1, 5)]
            p.save_state(8)
            time.sleep(2)
            print('KEPT at %.2f AT=%.3f LEAD=%d' % (t, at / len(line), at - max(others) - 1000 * cards[0][1]))
            break
        if done_at is not None and t > done_at + 6:
            break
        if cmds:
            pad.send(cmds)
        if frame - t_print >= 120:
            t_print = frame
            print('t %.1f at %d/%d v %.0f d %.2f place %d flags %x lit %s' % ((frame - first) / 60, at, len(line), v, d, cards[0][1], cards[0][0], row[2:20:6]), flush=True)
pad.send(['release'])
print('frames', frame - first, 'missed', missed)
