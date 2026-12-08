#!/usr/bin/env python3
"""R89: a one-frame GS dump of MX vs. ATV Unleashed from a save state, in your own PCSX2 copy.

Boots the MX vs. ATV disc through a scratch kit.toml (the worktree's, with the disc, serial and vsync
changed), loads the state from slot 8, and presses the "GS Dump" menu item over AT-SPI, as
research/r87/dump.py does. Puts the ini and slot 8 back. Run from the worktree:

    KIT_PCSX2=1 ./kit pcsx2 with -- python3 research/r89/dump.py md166/atv-race SCRATCH_DIR

The first argument is a state's folder and stem in the shared context's mxvatv-ps2/. A state made by
an older PCSX2 does not load (the copy's emulog says so) and the dump is then of the title screen.
"""
import glob, os, shutil, subprocess, sys, time

ROOT = os.getcwd()
STATE = os.path.expanduser(f'~/repos/openmx/context/mxvatv-ps2/{sys.argv[1]}.p2s')
SCRATCH = sys.argv[2]
ISO = os.path.expanduser('~/repos/openmx-mods/iso/MX vs. ATV Unleashed (USA).iso')
N = os.environ['KIT_PCSX2']
COPY = f'/home/rycs/runs/openmx/pcsx2/s{N}/PCSX2'
INI = f'{COPY}/inis/PCSX2.ini'
SLOT = f'{COPY}/savestates/SLUS-21104 (95BB1901).08.p2s'

config = open(f'{ROOT}/kit.toml').read()
for old, new in (('serial = "SLUS-20767"', 'serial = "SLUS-21104"'),
                 ('iso = "MX Unleashed (USA).iso"', f'iso = "{ISO}"'),
                 ('vsync_addr = "0x479d04"', 'vsync_addr = "0x3fa6d8"')):
    assert old in config, old
    config = config.replace(old, new, 1)
open(f'{SCRATCH}/kit-mxvatv.toml', 'w').write(config)

os.environ.update(KIT_CONFIG=f'{SCRATCH}/kit-mxvatv.toml', WAYLAND_DISPLAY='wayland-1',
                  XDG_SESSION_TYPE='wayland', QT_LINUX_ACCESSIBILITY_ALWAYS_ON='1', QT_ACCESSIBILITY='1')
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


assert not os.path.exists(SLOT), 'slot 8 is taken'
before = set(glob.glob(f'{COPY}/snaps/**/*.gs*', recursive=True))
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
        found = [m for m in items(A.app_of(pid)) if 'GS Dump' in m.get_name()]
        print('menu items:', [m.get_name() for m in found], flush=True)
        if found:
            print(A.press(found[0]))
        time.sleep(8)
    finally:
        subprocess.run(['./kit', 'pcsx2', 'stop'], timeout=120)
finally:
    open(INI, 'w').write(kept)
    os.remove(SLOT)
new = sorted(set(glob.glob(f'{COPY}/snaps/**/*.gs*', recursive=True)) - before)
print('new dumps:', new)
for path in new:
    shutil.move(path, SCRATCH)
