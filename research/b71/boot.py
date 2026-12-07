"""B71: R52's boot.py with the machine-racer flag a parameter. Flag 0 parks the kind's own bay
([Monster1]), the way c34's buggy images were set (3, 0), where the pause menu's Switch To Machine
is offered; with flag 1 (R52's) the racer is parked and the item is greyed out.

R74: what greys the item is the unlock flag, not the flag word above. The pause menu offers a
machine only once its type is unlocked or the cheat flag at [0x004e2778]+0x5c is set (0x003a8330 reads
it the same way for the walk-up prompt). To drive the parked truck after this boot (free09 2 5 SLOT 4 0):
  python3 -c "from ps2kit.pine import Pine; p=Pine(check=False,lock=False); a=p.read32(0x4e2778); p.write32(a+0x5c,1)"
then pause (start), down, down, cross: the truck's driver is player 0 and cross drives it.

usage: boot.py TRACK LEAGUE TYPE SLOT KIND FLAG [FRAMES]
  KIND: 1 Biplane, 2 Helicopter, 3 Buggy, 4 Monster, 5 Baja, 6 none (the slot's machine word)
"""
import sys, time
sys.path.insert(0, '.')
from ps2kit.pine import Pine

track, league, kind, slot, machine = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]), int(sys.argv[5])
flag = int(sys.argv[6])
frames = int(sys.argv[7]) if len(sys.argv) > 7 else 300
APP_START_MODE, SETTINGS, SCENE, ALL_AI, IN_GAME = 0x00479d98, 0x00479d64, 0x00479d5c, 0x004e06b8, 0x004e2650

p = None
t0 = time.time()
while p is None:
    try:
        p = Pine(check=False, lock=False, timeout=5.0)
    except SystemExit:
        if time.time() - t0 > 60:
            raise
        time.sleep(0.2)
print('pine up', round(time.time() - t0, 1), flush=True)

name = track.encode() + b'\0'
while True:
    if time.time() - t0 > 240:
        raise SystemExit('no scene in 240 s')
    try:
        s = p.read32(SETTINGS)
        if s:
            ev = p.read32(s + 0xc)
            p.write32(APP_START_MODE, 2)
            p.write32(s, 1)
            p.write32(ALL_AI, 0)
            if ev:
                p.write32(ev + 0, league)
                p.write32(ev + 4, kind)
                for i, b in enumerate(name):
                    p.write8(ev + 8 + i, b)
                p.write8(ev + 0x114, 1)
                p.write32(ev + 0x10c, 2)
                p.write32(ev + 0x110, 0)
                p.write32(ev + 0x11c, machine)
                p.write8(ev + 0x120, flag)
                p.write32(ev + 0x124, 0)
        if p.read32(SCENE):
            break
    except (OSError, RuntimeError):
        pass
    time.sleep(0.02)
print('scene', round(time.time() - t0, 1), flush=True)
while p.read32(IN_GAME) != 1:
    if time.time() - t0 > 400:
        raise SystemExit('never in game')
    time.sleep(0.1)
f = p.frame()
print('in game, frame', f, flush=True)
while p.frame() - f < frames:
    if time.time() - t0 > 900:
        raise SystemExit('frames stalled')
    time.sleep(0.25)
print('frame', p.frame(), flush=True)
p.save_state(slot)
time.sleep(2)
print('saved', slot, flush=True)
