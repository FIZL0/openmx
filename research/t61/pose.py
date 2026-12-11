#!/usr/bin/env python3
"""T61: one-frame GS dumps of the original's paint on the other free-ride maps (free06, 07, 10, 11).

For each TRACK: start PCSX2 copy 3 fresh, boot straight into the track with S133's scripted boot
(research/r52/boot.py's pokes, no parked machine, no pad), ride FRAMES frames standing at the spawn,
pause, save slot 44, ask for a single-frame GS dump, then stop the copy. Slot 44 is the dumped
frame's state to within a frame or two, which research/b119/uvfit.py and research/t34/compare.py
need (they read the paint camera from it). Writes OUT/<track>/state.p2s and dump.gs.zst.
Slot 44 is taken away again.

    KIT_PCSX2=3 ./kit pcsx2 with -- python3 -B research/t61/pose.py OUT Free06

Give one map per run: with several, the second `./kit pcsx2 start` still finds the stopped copy
"already running" and the run dies with no PINE.
"""
import glob, os, shutil, subprocess, sys, time

ROOT = os.getcwd()
sys.path.insert(0, ROOT)
sys.path.insert(0, os.path.join(ROOT, 'research/journal/2026-10-20-c6-c6-recording2-capture/playback'))
from ps2kit.pine import Pine  # noqa: E402

PCSX2 = '/home/rycs/runs/openmx/pcsx2'
COPY = f'{PCSX2}/s3/PCSX2'
INI = f'{COPY}/inis/PCSX2.ini'
SLOT = f'{COPY}/savestates/SLUS-20767 (9866FE54).44.p2s'
FRAMES = 300
env = dict(os.environ, WAYLAND_DISPLAY='wayland-1', XDG_SESSION_TYPE='wayland',
           QT_LINUX_ACCESSIBILITY_ALWAYS_ON='1', QT_ACCESSIBILITY='1')
os.environ.update(env)
import atspi_lib as A  # noqa: E402

APP_START_MODE, SETTINGS, SCENE, ALL_AI, IN_GAME = 0x00479d98, 0x00479d64, 0x00479d5c, 0x004e06b8, 0x004e2650
LEAGUE, KIND = 2, 5  # S133's free ride

out, tracks = sys.argv[1], sys.argv[2:]
assert not os.path.exists(SLOT), 'copy 3 already has slot 44'


def items(node, depth=6):
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child is None:
            continue
        if child.get_role_name() == 'menu item':
            yield child
        if depth:
            yield from items(child, depth - 1)


def pine(t0):
    while True:
        try:
            return Pine(check=False, lock=False, timeout=5.0)
        except SystemExit:
            if time.time() - t0 > 60:
                raise
            time.sleep(0.2)


def boot(p, track, t0):
    """research/r52/boot.py's pokes, with the event's machine slot set to none (6)."""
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
                    p.write32(ev + 0, LEAGUE)
                    p.write32(ev + 4, KIND)
                    for i, b in enumerate(name):
                        p.write8(ev + 8 + i, b)
                    p.write8(ev + 0x114, 1)
                    p.write32(ev + 0x10c, 2)
                    p.write32(ev + 0x110, 0)
                    p.write32(ev + 0x11c, 6)
                    p.write8(ev + 0x120, 0)
                    p.write32(ev + 0x124, 0)
            if p.read32(SCENE):
                break
        except (OSError, RuntimeError):
            pass
        time.sleep(0.02)
    while p.read32(IN_GAME) != 1:
        if time.time() - t0 > 400:
            raise SystemExit('never in game')
        time.sleep(0.1)


kept = open(INI).read()
try:
    open(INI, 'w').write(kept.replace('[UI]\n', '[UI]\nShowAdvancedSettings = true\n', 1))
    for track in tracks:
        os.makedirs(f'{out}/{track}', exist_ok=True)
        pid = None
        subprocess.run(['./kit', 'pcsx2', 'start'], env=env, check=True, timeout=300)
        try:
            t0 = time.time()
            pid = int(open('/run/user/1000/pcsx23.pid').read().split()[0])
            p = pine(t0)
            boot(p, track, t0)
            f = p.frame()
            print(track, 'in game at', round(time.time() - t0, 1), 's, frame', f, flush=True)
            while p.frame() - f < FRAMES:
                if time.time() - t0 > 900:
                    raise SystemExit('frames stalled')
                time.sleep(0.25)
            item = next(m for m in items(A.app_of(pid)) if 'GS Dump' in m.get_name() and 'Single' in m.get_name())
            p.pause()
            time.sleep(1)
            p.save_state(44)
            time.sleep(4)
            shutil.copy(SLOT, f'{out}/{track}/state.p2s')
            os.remove(SLOT)
            before = set(glob.glob(f'{COPY}/snaps/*.gs*'))
            A.press(item)
            time.sleep(1)
            p.resume()
            time.sleep(3)
            p.pause()
            time.sleep(2)
            new = sorted(set(glob.glob(f'{COPY}/snaps/*.gs*')) - before)
            assert new, 'no dump'
            shutil.move(new[0], f'{out}/{track}/dump.gs.zst')
            print(track, 'done', flush=True)
        finally:
            subprocess.run(['./kit', 'pcsx2', 'stop'], env=env, timeout=120)
            # `stop` returns before the process is gone; the next `start` would then find it.
            end = time.time() + 60
            while pid and os.path.exists(f'/proc/{pid}') and time.time() < end:
                time.sleep(0.5)
            time.sleep(3)
finally:
    open(INI, 'w').write(kept)  # after the emulator has written its own out
    if os.path.exists(SLOT):
        os.remove(SLOT)
