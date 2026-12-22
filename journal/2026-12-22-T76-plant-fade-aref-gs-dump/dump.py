#!/usr/bin/env python3
"""T76: a one-frame GS dump of MX vs. ATV with plants in the fade band.

The state used on 12-21 was copy 9's slot-8 `.backup`; T58 knew it as Glamis, but it had been re-saved
on 12-21 and is now nat10 (its plant palette is Nat10eco.pst's). ECO below is that state's eco object.

journal/2026-12-11-T58-glamis-gs-dump/dump.py, plus one step: after the state loads, the eco object's
fade distances (far at +0xa0, near at +0xa4, read by the eco update 0x004702a0 every frame, T67) are
written smaller over PINE, so the bushes already on screen get fade bytes above 32. The plant draw
0x004730a0 then builds its TEST word from those bytes as the game does; only the distances change.

    KIT_PCSX2=3 ./kit pcsx2 with -- python3 journal/2026-12-22-T76-plant-fade-aref-gs-dump/dump.py \
        STATE.p2s OUT_DIR [NEAR FAR]
"""
import glob, os, shutil, subprocess, sys, time

ROOT = os.getcwd()
STATE, OUT = sys.argv[1], sys.argv[2]
NEAR, FAR = (float(sys.argv[3]), float(sys.argv[4])) if len(sys.argv) > 4 else (0.0, 300.0)
ECO = 0x19bae00  # found in the state's RAM by find_eco.py: far 300, near 200, scale 11.38 (nat10)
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
open(f'{OUT}/kit-mxvatv.toml', 'w').write(config)

os.environ.update(KIT_CONFIG=f'{OUT}/kit-mxvatv.toml', WAYLAND_DISPLAY='wayland-1',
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


def press(menu, want):
    found = [m for m in menu if want(m.get_name())]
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
        time.sleep(3)
        print('eco far, near, scale before:', p.read_f32(ECO + 0xa0), p.read_f32(ECO + 0xa4),
              p.read_f32(ECO + 0xc8), flush=True)
        menu = list(items(A.app_of(pid)))
        press(menu, lambda name: name == 'Screenshot' or 'Save Screenshot' in name)
        time.sleep(3)
        p.write_f32(ECO + 0xa0, FAR)
        p.write_f32(ECO + 0xa4, NEAR)
        time.sleep(3)
        print('eco far, near after:', p.read_f32(ECO + 0xa0), p.read_f32(ECO + 0xa4), flush=True)
        press(menu, lambda name: name == 'Screenshot' or 'Save Screenshot' in name)
        time.sleep(3)
        press(menu, lambda name: 'GS Dump' in name)
        time.sleep(10)
    finally:
        subprocess.run(['./kit', 'pcsx2', 'stop'], timeout=120)
finally:
    open(INI, 'w').write(kept)
    os.remove(SLOT)
new = sorted(set(glob.glob(f'{COPY}/snaps/**/*', recursive=True)) - before)
print('new files:', new)
for path in new:
    if os.path.isfile(path):
        shutil.move(path, OUT)
