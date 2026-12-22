#!/usr/bin/env python3
"""T77: a one-frame GS dump of MX vs. ATV Unleashed at Glamis with a Billboard_Bell_Stretch in view.

T58's dump.py (the Glamis state in this copy's slot 8, "Save Single Frame GS Dump" over AT-SPI), with
the ride camera held at a pose of this folder's poses.txt first:
- `accuracy shoot` (openmx-mods tools/accuracy) finds the ride camera's viewport in a fresh capture and
  shoots every pose, so the view can be checked by eye;
- then for each pose the camera is held again (its update slot to the stub), the pose written into the
  viewport, and a screenshot and a GS dump taken, before the camera is let go.
Run from the worktree:

    ./kit display -- env KIT_PCSX2=3 ./kit pcsx2 with -- python3 journal/2026-12-22-T77-bellstretch-test-row/dump.py STATE.p2s OUT_DIR
"""
import glob, os, re, shutil, subprocess, sys, time

ROOT = os.getcwd()
HERE = os.path.dirname(os.path.abspath(__file__))
STATE, OUT = sys.argv[1], os.path.abspath(sys.argv[2])
MODS = '/home/rycs/repos/openmx-mods'
MOD = f'{MODS}/out/mods/tracks/mxvatv_nat03'
ACCURACY = f'{MODS}/target/debug/accuracy'
ISO = f'{MODS}/iso/MX vs. ATV Unleashed (USA).iso'
N = os.environ['KIT_PCSX2']
COPY = f'/home/rycs/runs/openmx/pcsx2/s{N}/PCSX2'
INI = f'{COPY}/inis/PCSX2.ini'
SLOT = f'{COPY}/savestates/SLUS-21104 (95BB1901).08.p2s'
# The follow camera's update slot, its update and the stub (accuracy's source.rs, MXVATV).
CAM_SLOT, CAM_UPDATE, CAM_STUB = 0x003cc730, 0x0048b490, 0x001288a0
# The viewport's eye, forward, up and fov offsets (source.rs).
EYE, FORWARD, UP, FOV = 0x140, 0x150, 0x160, 0x170

os.makedirs(OUT, exist_ok=True)
config = open(f'{ROOT}/kit.toml').read()
for old, new in (('serial = "SLUS-20767"', 'serial = "SLUS-21104"'),
                 ('iso = "MX Unleashed (USA).iso"', f'iso = "{ISO}"'),
                 ('vsync_addr = "0x479d04"', 'vsync_addr = "0x3fa6d8"')):
    assert old in config, old
    config = config.replace(old, new, 1)
open(f'{OUT}/kit-mxvatv.toml', 'w').write(config)

os.environ.update(KIT_CONFIG=f'{OUT}/kit-mxvatv.toml', QT_LINUX_ACCESSIBILITY_ALWAYS_ON='1', QT_ACCESSIBILITY='1')
sys.path.insert(0, ROOT)
sys.path.insert(0, os.path.join(ROOT, 'research/journal/2026-10-20-c6-c6-recording2-capture/playback'))
sys.dont_write_bytecode = True
from ps2kit.pine import Pine  # noqa: E402
import atspi_lib as A  # noqa: E402


def items(node, depth=6):
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child is None:
            continue
        if child.get_role_name() == 'menu item':
            yield child
        if depth:
            yield from items(child, depth - 1)


def write(at, value, kind):
    subprocess.run(['./kit', 'pine', 'write', f'{at:#x}', value, '--as', kind], check=True, timeout=60)


def poses():
    for line in open(f'{HERE}/poses.txt'):
        if line.strip() and not line.startswith('#'):
            name, *v = line.split()
            yield name, [float(x) for x in v]


def press(pid, what):
    menu = list(items(A.app_of(pid)))
    found = [m for m in menu if what(m.get_name())]
    print('menu items:', [m.get_name() for m in found], flush=True)
    if found:
        print(A.press(found[0]), flush=True)
    return bool(found)


assert not os.path.exists(SLOT), 'slot 8 is taken'
before = set(glob.glob(f'{COPY}/snaps/**/*', recursive=True))
kept = open(INI).read()
try:
    shutil.copyfile(STATE, SLOT)
    open(INI, 'w').write(kept.replace('[UI]\n', '[UI]\nShowAdvancedSettings = true\n', 1))
    subprocess.run(['./kit', 'pcsx2', 'start'], check=True, timeout=300)
    try:
        pid = int(open(f'/run/user/1000/pcsx2{N}.pid').read().split()[0])
        time.sleep(45)  # past the boot screens, where a load is not taken
        p = Pine()
        p.load_state(8)
        time.sleep(3)
        p.resume()
        time.sleep(8)
        shoot = subprocess.run([ACCURACY, 'shoot', '--mod', MOD, '--out', HERE, '--kit', f'{ROOT}/kit'],
                               capture_output=True, text=True, timeout=600)
        print(shoot.stdout, shoot.stderr, flush=True)
        at = re.search(r'viewport is at (0x[0-9a-f]+)', shoot.stdout)
        assert at, 'no viewport found'
        vp = int(at.group(1), 16)
        for name, v in poses():
            write(CAM_SLOT, f'{CAM_STUB:#x}', 'u32')
            try:
                for off, xs in ((FORWARD, v[3:6]), (UP, v[6:9]), (EYE, v[0:3])):
                    for i, x in enumerate(xs):
                        write(vp + off + 4 * i, repr(x), 'f32')
                write(vp + FOV, repr(v[9]), 'f32')
                time.sleep(2)
                mark = set(glob.glob(f'{COPY}/snaps/**/*', recursive=True))
                press(pid, lambda n: n == 'Screenshot' or 'Save Screenshot' in n)
                time.sleep(3)
                press(pid, lambda n: 'GS Dump' in n)
                time.sleep(15)
                for path in sorted(set(glob.glob(f'{COPY}/snaps/**/*', recursive=True)) - mark):
                    if os.path.isfile(path):
                        shutil.move(path, os.path.join(OUT, f'{name}-' + os.path.basename(path)))
            finally:
                write(CAM_SLOT, f'{CAM_UPDATE:#x}', 'u32')
            time.sleep(2)
    finally:
        subprocess.run(['./kit', 'pcsx2', 'stop'], timeout=120)
finally:
    open(INI, 'w').write(kept)
    if os.path.exists(SLOT):
        os.remove(SLOT)
new = sorted(set(glob.glob(f'{COPY}/snaps/**/*', recursive=True)) - before)
print('new files:', new)
for path in new:
    if os.path.isfile(path):
        shutil.move(path, OUT)
print('out:', sorted(os.listdir(OUT)))
