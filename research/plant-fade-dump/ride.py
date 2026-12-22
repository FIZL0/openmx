#!/usr/bin/env python3
"""T85: ride the MX vs. ATV bike by pad from the loaded state and watch for fading plant draws.

Read only (pad input and PINE reads; nothing is written to RAM). Holds the throttle (Cross) and an
optional left-stick x for SECONDS, polling all of EE RAM for plant TEST words. A plant TEST word with
AREF 2..63 is a plant in the fade band (AREF 0 and 1 are other materials with the same word). With
--dump K, the first poll with K or more fading words presses Save Single Frame GS Dump (its frame
picture comes with it) into OUT_DIR, and the ride stops. With --stop as well, it first brakes (Square)
until the pose holds, counts again, and dumps if at least K//2 fading words are left; else it rides on.

    KIT_PCSX2=2 KIT_PCSX2_LOCKED=1 KIT_CONFIG=... python3 research/plant-fade-dump/ride.py \
        SECONDS [--steer X] [--load] [--stop] [--dump K OUT_DIR NAME]
"""
import collections, glob, math, os, shutil, struct, subprocess, sys, time

ROOT = os.getcwd()
sys.path.insert(0, ROOT)
sys.dont_write_bytecode = True
from ps2kit.pine import Pine  # noqa: E402

argv = sys.argv[1:]
seconds = float(argv.pop(0))
steer = float(argv[argv.index('--steer') + 1]) if '--steer' in argv else 0.0
want = None
if '--dump' in argv:
    i = argv.index('--dump')
    want, out, name = int(argv[i + 1]), argv[i + 2], argv[i + 3]
p = Pine()


def pad(*cmds):
    subprocess.run(['./kit', 'pad', 'send', *cmds], check=True, timeout=60, stdout=subprocess.DEVNULL)


def tally():
    buf = p.read_block(0x100000, 0x1f00000)
    found = collections.Counter()
    for o in range(0, len(buf) - 16, 16):
        if buf[o + 8] != 0x47:
            continue
        data, reg = struct.unpack_from('<QQ', buf, o)
        if reg == 0x47 and data & 0xfffffffffff00f == 0x05800d:
            found[(data >> 4) & 0xff] += 1
    return found


VIEWPORT = 0x1271ac0  # the ride camera in this state (T77's find_viewports.py)
EYE, FORWARD, UP, FOV = 0x140, 0x150, 0x160, 0x170  # tools/accuracy's viewport offsets (T77 place.py)
N = os.environ['KIT_PCSX2']
COPY = f'/home/rycs/runs/openmx/pcsx2/s{N}/PCSX2'


def pose():
    """The ride camera as `--shot-pose x,y,z,yaw,pitch,fov` (crates/openmx/src/shot_pose.rs)."""
    e = [p.read_f32(VIEWPORT + EYE + 4 * i) for i in range(3)]
    f = [p.read_f32(VIEWPORT + FORWARD + 4 * i) for i in range(3)]
    yaw = math.degrees(math.atan2(f[0], f[2]))
    pitch = math.degrees(math.asin(max(-1.0, min(1.0, f[1]))))
    return '%.2f,%.2f,%.2f,%.3f,%.3f,%.2f' % (*e, yaw, pitch, p.read_f32(VIEWPORT + FOV))


def menu_press(pid, what):
    import atspi_lib as A

    def items(node, depth=6):
        for i in range(node.get_child_count()):
            child = node.get_child_at_index(i)
            if child is None:
                continue
            if child.get_role_name() == 'menu item':
                yield child
            if depth:
                yield from items(child, depth - 1)

    found = [m for m in items(A.app_of(pid)) if what(m.get_name())]
    print('menu items:', [m.get_name() for m in found], A.press(found[0]) if found else '', flush=True)


def dump(out, name):
    """Save Single Frame GS Dump first (its own frame picture comes with it); the pose
    is read just before and after the press, the counts just before."""
    sys.path.insert(0, os.path.join(ROOT, 'research/journal/2026-10-20-c6-c6-recording2-capture/playback'))
    pid = int(open(f'/run/user/1000/pcsx2{N}.pid').read().split()[0])
    mark = set(glob.glob(f'{COPY}/snaps/**/*', recursive=True))
    before = pose()
    frame = p.frame()
    menu_press(pid, lambda n: 'GS Dump' in n)
    after, frame2 = pose(), p.frame()
    print('pose before', before, 'frame', frame, flush=True)
    print('pose after ', after, 'frame', frame2, flush=True)
    pad('up cross', 'release')
    time.sleep(12)
    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, f'{name}-pose.txt'), 'w') as f:
        f.write(f'before {before} frame {frame}\nafter {after} frame {frame2}\n')
    for path in sorted(set(glob.glob(f'{COPY}/snaps/**/*', recursive=True)) - mark):
        if os.path.isfile(path):
            to = os.path.join(out, f'{name}-' + os.path.basename(path))
            shutil.move(path, to)
            print('moved', to, os.path.getsize(to), flush=True)


if '--load' in argv:
    p.load_state(8)
    time.sleep(3)
    p.resume()
    time.sleep(2)
pad('down cross', f'stick l {steer} 0')
end = time.monotonic() + seconds
best = (0, None)
try:
    while time.monotonic() < end:
        found = tally()
        fading = {a: c for a, c in found.items() if 2 <= a < 64}
        n = sum(fading.values())
        print('frame %d fading %d %s solid %d' % (p.frame(), n, dict(sorted(fading.items())), found[64]),
              flush=True)
        if want is not None and n >= want and '--stop' not in argv:
            dump(out, name)
            break
        if want is not None and n >= want:
            # --stop: brake to a standstill first, so the dumped frame's camera is the pose read.
            pad('up cross', 'release', 'down square')
            last = None
            for _ in range(30):
                time.sleep(0.5)
                now = pose()
                if now == last:
                    break
                last = now
            found = tally()
            n = sum(c for a, c in found.items() if 2 <= a < 64)
            print('stopped at', now, 'fading', n, dict(sorted(found.items())), flush=True)
            if n >= want // 2:
                dump(out, name)
                break
            pad('up square', 'down cross')
            time.sleep(2)
finally:
    pad('up cross', 'release')
