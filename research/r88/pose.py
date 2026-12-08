#!/usr/bin/env python3
"""R88: two free09 poses, each a one-frame GS dump with the paint camera read beside it.

Runs PCSX2 copy 3 from B113's slot 43 state (copied from copy 2 as slot 43, taken away after). For
each pose: load, ride WAIT seconds, pause, save slot 44, ask for a GS dump, resume. Slot 44 is then
the dumped frame's state to within a frame or two. While it runs, the paint matrix is read over PINE
as fast as it answers, so the camera's travel is on record too. Writes OUT/<pose>/ with state.p2s,
dump.gs.zst and eyes.json ([seconds since the load, the 16 floats of the matrix]).

    KIT_PCSX2=3 ./kit pcsx2 with -- python3 -B research/r88/pose.py OUT
"""
import glob, json, os, shutil, struct, subprocess, sys, time

ROOT = os.getcwd()
sys.path.insert(0, ROOT)
sys.path.insert(0, os.path.join(ROOT, 'research/journal/2026-10-20-c6-c6-recording2-capture/playback'))
from ps2kit.pine import Pine  # noqa: E402

PCSX2 = '/home/rycs/runs/openmx/pcsx2'
COPY = f'{PCSX2}/s3/PCSX2'
INI = f'{COPY}/inis/PCSX2.ini'
SLOT = 'SLUS-20767 (9866FE54).%02d.p2s'
env = dict(os.environ, WAYLAND_DISPLAY='wayland-1', XDG_SESSION_TYPE='wayland',
           QT_LINUX_ACCESSIBILITY_ALWAYS_ON='1', QT_ACCESSIBILITY='1')
os.environ.update(env)
import atspi_lib as A  # noqa: E402

out = sys.argv[1]
POSES = [('early', 0.3), ('late', 6.0)]


def items(node, depth=6):
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child is None:
            continue
        if child.get_role_name() == 'menu item':
            yield child
        if depth:
            yield from items(child, depth - 1)


def matrix(p):
    camera = p.read32(p.read32(0x49F518) + 0x924)
    return list(struct.unpack('<16f', p.read_block(camera + 0xc0, 64)))


def watch(p, seen, start, seconds):
    end = time.time() + seconds
    while time.time() < end:
        m = matrix(p)
        if not seen or seen[-1][1] != m:
            seen.append([time.time() - start, m])
        time.sleep(0.005)


states = f'{COPY}/savestates'
added = [f'{states}/{SLOT % n}' for n in (43, 44)]
assert not any(os.path.exists(f) for f in added), 'copy 3 already has slot 43 or 44'
shutil.copy(f'{PCSX2}/s2/PCSX2/savestates/{SLOT % 43}', added[0])
kept = open(INI).read()
try:
    open(INI, 'w').write(kept.replace('[UI]\n', '[UI]\nShowAdvancedSettings = true\n', 1))
    subprocess.run(['./kit', 'pcsx2', 'start'], env=env, check=True, timeout=300)
    try:
        pid = int(open('/run/user/1000/pcsx23.pid').read().split()[0])
        time.sleep(10)
        p = Pine()
        item = next(m for m in items(A.app_of(pid)) if 'GS Dump' in m.get_name() and 'Single' in m.get_name())
        for name, wait in POSES:
            os.makedirs(f'{out}/{name}', exist_ok=True)
            p.load_state(43)
            time.sleep(3)
            seen, start = [], time.time()
            p.resume()
            watch(p, seen, start, wait)
            p.pause()
            time.sleep(1)
            if os.path.exists(added[1]):
                os.remove(added[1])
            p.save_state(44)
            time.sleep(4)
            shutil.copy(added[1], f'{out}/{name}/state.p2s')
            before = set(glob.glob(f'{COPY}/snaps/*.gs*'))
            A.press(item)
            time.sleep(1)
            asked = time.time() - start
            p.resume()
            watch(p, seen, start, 3)
            p.pause()
            time.sleep(2)
            new = sorted(set(glob.glob(f'{COPY}/snaps/*.gs*')) - before)
            assert new, 'no dump'
            shutil.move(new[0], f'{out}/{name}/dump.gs.zst')
            json.dump(dict(asked=asked, eyes=seen), open(f'{out}/{name}/eyes.json', 'w'))
            print(name, 'done:', len(seen), 'camera readings', flush=True)
            p.resume()
    finally:
        subprocess.run(['./kit', 'pcsx2', 'stop'], env=env, timeout=120)
finally:
    time.sleep(3)
    open(INI, 'w').write(kept)  # after the emulator has written its own out
    for f in added:
        if os.path.exists(f):
            os.remove(f)
