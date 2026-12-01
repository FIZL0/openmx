"""B52: openmx's seated shots of every machine and skin, from two held cameras beside the seat.

Each machine is switched into by an idle tape (tape.py) at the start of free09 and shot at tick 45
from its left side and its front left, close to the seat. Writes OUT/<name>-side.png and -front.png.

usage: shots.py OUT [MODS] [NAME ...]    run from the worktree; MODS: a mods folder holding machine packs
"""
import math
import os
import subprocess
import sys

out = sys.argv[1]
mods = sys.argv[2] if len(sys.argv) > 2 and os.path.isdir(sys.argv[2]) else None
only = sys.argv[3:] if mods else sys.argv[2:]
os.makedirs(os.path.join(out, 'tapes'), exist_ok=True)

START = (4310.0, 208.0, 3316.0, 0.0)  # free09's start, facing +z: where a car or the helicopter is put
PLANE = (4632.0, 135.0, 3451.0, 90.0)  # free09's parked biplane, which a switch takes
MONSTER = (4594.0, 133.6, 3838.0, 0.0)  # free09's parked monster truck, which a switch takes


def car(name):
    return ('mxvatv_car', 8, 15, ['--mxvatv-car', name], START)


# name -> (tape switch word, eye height over the machine, how far out the camera stands, more args, where)
MACHINES = {
    'buggy': ('buggy', 7, 13, [], START),
    'monster': ('monster', 15, 18, [], MONSTER),
    'baja': ('baja', 8, 15, [], START),
    'helicopter': ('helicopter', 9, 34, [], START),
    'biplane': ('biplane', 9, 24, [], PLANE),
    'kiowa1': ('helicopter@mxvatv_fliers/kiowa', 9, 34, [], START),
    'kiowa2': ('helicopter@mxvatv_fliers/kiowa2', 9, 34, [], START),
    'kiowa3': ('helicopter@mxvatv_fliers/kiowa3', 9, 34, [], START),
    'kiowa4': ('helicopter@mxvatv_fliers/kiowa4', 9, 34, [], START),
    # a pack's plane is spawned on the player, not taken from the bay
    'biplane1': ('biplane@mxvatv_fliers/biplane', 9, 24, [], START),
    'biplane2': ('biplane@mxvatv_fliers/biplane2', 9, 24, [], START),
    'biplane3': ('biplane@mxvatv_fliers/biplane3', 9, 24, [], START),
    'biplane4': ('biplane@mxvatv_fliers/biplane4', 9, 24, [], START),
    'mxbuggy': car('buggy'),
    'mxmonster': car('monstertruck'),
    'mxbaja': car('baja'),
    'mxgolf': car('golfcart'),
    'mxsandrail': car('sandrail'),
}


def pose(angle, up, far, at):
    """A camera `far` feet out at `angle` degrees round from the machine's nose, `up` over it, looking at its seat."""
    a = math.radians(angle + at[3])
    x, z = at[0] + far * math.sin(a), at[2] + far * math.cos(a)
    y = at[1] + up
    look = 10 if up > 10 else 4  # the monster's cab stands high
    dx, dy, dz = at[0] - x, at[1] + look - y, at[2] - z
    yaw = math.degrees(math.atan2(dx, dz))
    pitch = math.degrees(math.atan2(dy, math.hypot(dx, dz)))
    return f'{x:.1f},{y:.1f},{z:.1f},{yaw:.1f},{pitch:.1f},45'


for name, (word, up, far, more, at) in MACHINES.items():
    if only and name not in only:
        continue
    tape = os.path.join(out, 'tapes', name + '.tape')
    subprocess.run([sys.executable, 'research/b52/tape.py', tape, '60', word], check=True)
    for view, angle in (('side', -90), ('front', -40), ('cam', None)):
        held = [] if angle is None else ['--shot-pose', pose(angle, up, far, at)]
        cmd = ['target/release/openmx', '--track', 'free09', '--headless', '--frames', '50', '--play', tape,
               '--shot-frame', '45', *held, *more, '--shot', os.path.join(out, f'{name}-{view}.png')]
        if mods:
            cmd += ['--mods', mods]
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=300)
        said = [l for l in r.stdout.splitlines() if l.startswith(('car: ', 'vehicle: ', 'kiowa: ', 'biplane: ', 'atv'))]
        print(name, view, 'exit', r.returncode, '|', ' / '.join(said[-3:]), flush=True)
        if r.returncode:
            print(r.stderr[-600:], flush=True)
