"""B72: side and front-left shots of each MX vs. ATV pack car with its driver, for a before/after.

Each car is switched into by B52's idle tape (research/b52/tape.py) at free09's start and shot at tick
45 from a held camera FAR ft out, UP ft over the car's origin, looking at its seat.

usage: python3 -I research/b72/shots.py OPENMX OUT MODS [CAR ...]   run from the worktree
  OPENMX the shell binary; MODS a mods folder holding machines/mxvatv_cars
"""
import math
import os
import subprocess
import sys

binary, out, mods = sys.argv[1:4]
only = sys.argv[4:]
os.makedirs(os.path.join(out, 'tapes'), exist_ok=True)
START = (4310.0, 208.0, 3316.0, 0.0)
# car -> (eye height, distance, look-at height)
CARS = {
    'buggy': (10, 20, 3),
    'monstertruck': (16, 30, 10),
    'baja': (12, 26, 5),
    'golfcart': (10, 18, 4.5),
    'sandrail': (10, 20, 4),
}


def pose(angle, up, far, look):
    a = math.radians(angle + START[3])
    x, z = START[0] + far * math.sin(a), START[2] + far * math.cos(a)
    y = START[1] + up
    dx, dy, dz = START[0] - x, START[1] + look - y, START[2] - z
    yaw = math.degrees(math.atan2(dx, dz))
    pitch = math.degrees(math.atan2(dy, math.hypot(dx, dz)))
    return f'{x:.1f},{y:.1f},{z:.1f},{yaw:.1f},{pitch:.1f},45'


tape = os.path.join(out, 'tapes', 'car.tape')
subprocess.run([sys.executable, 'research/b52/tape.py', tape, '60', 'mxvatv_car'], check=True)
for car, (up, far, look) in CARS.items():
    if only and car not in only:
        continue
    # side: through the driver's window, at the seat's height
    for view, angle, eye, out_ft in (('side', -90, look + 1, far * 0.5), ('front', -40, up, far), ('high', -60, up * 2, far * 0.6)):
        cmd = [binary, '--track', 'free09', '--headless', '--frames', '50', '--play', tape, '--shot-frame', '45',
               '--shot-pose', pose(angle, eye, out_ft, look), '--mxvatv-car', car, '--mods', mods,
               '--shot', os.path.join(out, f'{car}-{view}.png')]
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=300)
        print(car, view, 'exit', r.returncode, flush=True)
        if r.returncode:
            print(r.stderr[-600:], flush=True)
    # cab: from the passenger's side, inside the car, looking across at the driver (the pack's cars
    # draw untextured here, so their windows are not see-through)
    held = f'{START[0] + 2.5:.1f},{START[1] + look + 1.5:.1f},{START[2] + 0.5:.1f},-90.0,-15.0,70'
    cmd = [binary, '--track', 'free09', '--headless', '--frames', '50', '--play', tape, '--shot-frame', '45',
           '--shot-pose', held, '--mxvatv-car', car, '--mods', mods, '--shot', os.path.join(out, f'{car}-cab.png')]
    r = subprocess.run(cmd, capture_output=True, text=True, timeout=300)
    print(car, 'cab', 'exit', r.returncode, flush=True)
