"""B52: the original's rider in a machine, with no pad: a from-savestate input recording switches to it.

/dev/uinput is root-only again, so this is C28's way (research/c28/tape.sh): a .p2m2 made by
research/c15/tape.py pauses, goes down twice to "Switch To Machine", Crosses, presses Right RIGHTS
times on the machine card, Crosses, then rides on idle; tape.sh plays it from BASE over AT-SPI and
screenshots the copy. The first run saves the running ride as BASE (save slot 8, moved out).

Run under `./kit pcsx2 with --` with KIT_PCSX2 set.

usage: switch_shot.py OUT NAME BASE RIGHTS [IDLE_TICKS]
  BASE: OUT/tapes/BASE.p2s; when missing, the copy's running ride is saved as it (start it with
  research/r52/boot.py free09 2 5 SLOT KIND to park the machine: "Switch To Machine" is greyed
  out where nothing is parked).
"""
import os
import shutil
import subprocess
import sys
import time

sys.path.insert(0, '.')
from ps2kit.pine import Pine  # noqa: E402

out, name, rights = sys.argv[1], sys.argv[2], int(sys.argv[4])
idle = int(sys.argv[5]) if len(sys.argv) > 5 else 240
os.makedirs(os.path.join(out, 'tapes'), exist_ok=True)
base = os.path.join(out, 'tapes', sys.argv[3] + '.p2s')
folder = '/home/rycs/runs/openmx/pcsx2/s1/PCSX2/savestates'

p = Pine(check=False, lock=False, timeout=10.0)
if not os.path.exists(base):
    slot = os.path.join(folder, f'{p.game_id()} (9866FE54).08.p2s')
    if os.path.exists(slot):  # boot.py's save to slot 8: take it as the base
        print('base from slot 8', flush=True)
    else:
        p.save_state(8)
    t0, last = time.time(), -1
    while True:
        size = os.path.getsize(slot) if os.path.exists(slot) else -1
        if size > 0 and size == last:
            break
        if time.time() - t0 > 60:
            raise SystemExit('the save did not land')
        last = size
        time.sleep(1.0)
    shutil.move(slot, base)
    print('base saved', os.path.getsize(base), flush=True)

pad = ['# B52: pause, Switch To Machine, Right x%d, Cross, then idle' % rights, 'release', 'sleep 30t',
       'down start', 'sleep 9t', 'up start', 'sleep 45t']
for _ in range(2):
    pad += ['down down', 'sleep 9t', 'up down', 'sleep 36t']
pad += ['down cross', 'sleep 9t', 'up cross', 'sleep 150t']
for _ in range(rights):
    pad += ['down right', 'sleep 9t', 'up right', 'sleep 36t']
pad += ['down cross', 'sleep 9t', 'up cross', f'sleep {idle}t']
script = os.path.join(out, 'tapes', name + '.pad')
with open(script, 'w') as f:
    f.write('\n'.join(pad) + '\n')
tape = os.path.join(out, 'tapes', name + '.p2m2')
subprocess.run([sys.executable, '-I', 'research/c15/tape.py', 'context/recordings/animandpump.p2m2', script, tape],
               check=True)
ticks = 30 + 54 + 2 * 45 + 159 + rights * 45 + 9 + idle
pid = subprocess.run(['./kit', 'pcsx2', 'status'], capture_output=True, text=True).stdout.split('(pid ')[1].split(')')[0]
shot = os.path.join(out, name + '.png')
subprocess.run(['bash', 'research/c28/tape.sh', pid, tape, base, str(ticks // 30 + 2), shot], check=True)
print(name, 'shot', shot, flush=True)
