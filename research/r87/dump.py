#!/usr/bin/env python3
"""R87: a one-frame GS dump of the free09 pose (B113's slot 43) from PCSX2 copy 2.

Presses the menu item with "GS Dump" in its name over AT-SPI. Advanced settings are switched on in
the copy's ini for this run (the item is hidden without), and the ini put back afterwards. Prints
the new dump's path. Run from the worktree:

    KIT_PCSX2=2 ./kit pcsx2 with -- python3 research/r87/dump.py
"""
import glob, os, subprocess, sys, time

ROOT = os.getcwd()
sys.path.insert(0, ROOT)
sys.path.insert(0, os.path.join(ROOT, 'research/journal/2026-10-20-c6-c6-recording2-capture/playback'))
from ps2kit.pine import Pine  # noqa: E402

COPY = '/home/rycs/runs/openmx/pcsx2/s2/PCSX2'
INI = f'{COPY}/inis/PCSX2.ini'
env = dict(os.environ, WAYLAND_DISPLAY='wayland-1', XDG_SESSION_TYPE='wayland',
           QT_LINUX_ACCESSIBILITY_ALWAYS_ON='1', QT_ACCESSIBILITY='1')
os.environ.update(env)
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


before = set(glob.glob(f'{COPY}/snaps/**/*.gs*', recursive=True))
kept = open(INI).read()
try:
    open(INI, 'w').write(kept.replace('[UI]\n', '[UI]\nShowAdvancedSettings = true\n', 1))
    subprocess.run(['./kit', 'pcsx2', 'start'], env=env, check=True, timeout=300)
    try:
        pid = int(open('/run/user/1000/pcsx22.pid').read().split()[0])
        time.sleep(10)
        p = Pine()
        p.load_state(43)
        time.sleep(3)
        p.resume()
        time.sleep(2)
        found = [m for m in items(A.app_of(pid)) if 'GS Dump' in m.get_name()]
        print('menu items:', [m.get_name() for m in found], flush=True)
        if found:
            print(A.press(found[0]))
        time.sleep(8)
    finally:
        subprocess.run(['./kit', 'pcsx2', 'stop'], env=env, timeout=120)
finally:
    open(INI, 'w').write(kept)
print('new dumps:', sorted(set(glob.glob(f'{COPY}/snaps/**/*.gs*', recursive=True)) - before))
