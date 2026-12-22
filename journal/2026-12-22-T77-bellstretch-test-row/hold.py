#!/usr/bin/env python3
"""T77: boot MX vs. ATV Unleashed in this kit copy with the Glamis state in slot 8, and keep it up
until OUT_DIR/stop exists (or 25 minutes), so the steps of dump.py can be run one at a time by hand.
The ini and slot 8 are put back at the end.

    ./kit display -- env KIT_PCSX2=3 ./kit pcsx2 with -- python3 journal/2026-12-22-T77-bellstretch-test-row/hold.py STATE.p2s OUT_DIR
"""
import os, shutil, subprocess, sys, time

ROOT = os.getcwd()
STATE, OUT = sys.argv[1], os.path.abspath(sys.argv[2])
ISO = '/home/rycs/repos/openmx-mods/iso/MX vs. ATV Unleashed (USA).iso'
N = os.environ['KIT_PCSX2']
COPY = f'/home/rycs/runs/openmx/pcsx2/s{N}/PCSX2'
INI = f'{COPY}/inis/PCSX2.ini'
SLOT = f'{COPY}/savestates/SLUS-21104 (95BB1901).08.p2s'

os.makedirs(OUT, exist_ok=True)
config = open(f'{ROOT}/kit.toml').read()
for old, new in (('serial = "SLUS-20767"', 'serial = "SLUS-21104"'),
                 ('iso = "MX Unleashed (USA).iso"', f'iso = "{ISO}"'),
                 ('vsync_addr = "0x479d04"', 'vsync_addr = "0x3fa6d8"')):
    assert old in config, old
    config = config.replace(old, new, 1)
open(f'{OUT}/kit-mxvatv.toml', 'w').write(config)
os.environ.update(KIT_CONFIG=f'{OUT}/kit-mxvatv.toml', QT_LINUX_ACCESSIBILITY_ALWAYS_ON='1', QT_ACCESSIBILITY='1')
print('DISPLAY', os.environ.get('DISPLAY'), 'WAYLAND_DISPLAY', os.environ.get('WAYLAND_DISPLAY'), flush=True)

assert not os.path.exists(SLOT), 'slot 8 is taken'
kept = open(INI).read()
try:
    shutil.copyfile(STATE, SLOT)
    open(INI, 'w').write(kept.replace('[UI]\n', '[UI]\nShowAdvancedSettings = true\n', 1))
    subprocess.run(['./kit', 'pcsx2', 'start'], check=True, timeout=300)
    print('up', flush=True)
    try:
        deadline = time.monotonic() + 1500
        while not os.path.exists(f'{OUT}/stop') and time.monotonic() < deadline:
            time.sleep(2)
    finally:
        subprocess.run(['./kit', 'pcsx2', 'stop'], timeout=120)
finally:
    open(INI, 'w').write(kept)
    if os.path.exists(SLOT):
        os.remove(SLOT)
    print('put back', flush=True)
