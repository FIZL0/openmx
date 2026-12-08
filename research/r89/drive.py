#!/usr/bin/env python3
"""R89: boot MX vs. ATV in your own PCSX2 copy and press its menu items, to drive it by hand.

Needs the scratch kit.toml dump.py writes (KIT_CONFIG). The emulator stays up between calls.

    drive.py start        advanced settings on (kept ini beside it), boot
    drive.py menu NAME    press the first menu item with NAME in its name ("Save Screenshot",
                          "Save Single Frame GS Dump")
    drive.py stop         close it and put the ini back
"""
import os, shutil, subprocess, sys

ROOT = os.getcwd()
N = os.environ['KIT_PCSX2']
INI = f'/home/rycs/runs/openmx/pcsx2/s{N}/PCSX2/inis/PCSX2.ini'
os.environ.update(WAYLAND_DISPLAY='wayland-1', XDG_SESSION_TYPE='wayland',
                  QT_LINUX_ACCESSIBILITY_ALWAYS_ON='1', QT_ACCESSIBILITY='1')
sys.dont_write_bytecode = True


def items(node, depth=6):
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child is None:
            continue
        if child.get_role_name() == 'menu item':
            yield child
        if depth:
            yield from items(child, depth - 1)


if sys.argv[1] == 'start':
    assert not os.path.exists(INI + '.r89'), 'already started'
    shutil.copyfile(INI, INI + '.r89')
    text = open(INI).read()
    open(INI, 'w').write(text.replace('[UI]\n', '[UI]\nShowAdvancedSettings = true\n', 1))
    subprocess.run(['./kit', 'pcsx2', 'start'], check=True, timeout=300)
elif sys.argv[1] == 'menu':
    sys.path.insert(0, os.path.join(ROOT, 'research/journal/2026-10-20-c6-c6-recording2-capture/playback'))
    import atspi_lib as A
    pid = int(open(f'/run/user/1000/pcsx2{N}.pid').read().split()[0])
    found = [m for m in items(A.app_of(pid)) if sys.argv[2] in m.get_name()]
    if not found:
        sys.exit(f'no such item; there are: {[m.get_name() for m in items(A.app_of(pid))]}')
    print(found[0].get_name(), A.press(found[0]))
elif sys.argv[1] == 'stop':
    subprocess.run(['./kit', 'pcsx2', 'stop'], timeout=120)
    shutil.move(INI + '.r89', INI)
