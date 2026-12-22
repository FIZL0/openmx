#!/usr/bin/env python3
"""T77: press "Screenshot" and "Save Single Frame GS Dump" in the running kit copy over AT-SPI, and move
the new files of its snaps folder to OUT_DIR with NAME in front.

    python3 dumpnow.py NAME OUT_DIR
Run from the worktree with KIT_PCSX2 set; PCSX2 must have been started with the Qt a11y env (hold.py does)
and ShowAdvancedSettings on (for the GS dump item).
"""
import glob, os, shutil, sys, time

ROOT = os.getcwd()
NAME, OUT = sys.argv[1], os.path.abspath(sys.argv[2])
N = os.environ['KIT_PCSX2']
COPY = f'/home/rycs/runs/openmx/pcsx2/s{N}/PCSX2'
sys.path.insert(0, os.path.join(ROOT, 'research/journal/2026-10-20-c6-c6-recording2-capture/playback'))
sys.dont_write_bytecode = True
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


def press(pid, what):
    found = [m for m in items(A.app_of(pid)) if what(m.get_name())]
    print('menu items:', [m.get_name() for m in found], flush=True)
    if found:
        print(A.press(found[0]), flush=True)


pid = int(open(f'/run/user/1000/pcsx2{N}.pid').read().split()[0])
mark = set(glob.glob(f'{COPY}/snaps/**/*', recursive=True))
press(pid, lambda n: n == 'Screenshot' or 'Save Screenshot' in n)
time.sleep(3)
press(pid, lambda n: 'GS Dump' in n)
time.sleep(15)
os.makedirs(OUT, exist_ok=True)
for path in sorted(set(glob.glob(f'{COPY}/snaps/**/*', recursive=True)) - mark):
    if os.path.isfile(path):
        to = os.path.join(OUT, f'{NAME}-' + os.path.basename(path))
        shutil.move(path, to)
        print('moved', to, os.path.getsize(to))
