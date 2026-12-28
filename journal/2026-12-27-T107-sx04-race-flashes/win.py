# T107: wins the lap by legs. Each leg (LEG seconds) is ridden TRIES times with differing lines, aim and brake
# settings, always from the same saved moment; the try that ends in the best place, then nearest the leader, is kept and
# the next leg starts there. The last leg is ridden to the finish. Nothing in the game's memory is written.
#   python3 -I win.py OUTDIR LINE.csv RIDER [LINE.csv RIDER ...]     (LINE.csv: race.py logs cut at the finish)
import os, random, re, shutil, subprocess, sys
here = os.path.dirname(os.path.abspath(__file__))
SLOT8 = os.path.expanduser('~/repos/ps2-decomp-kit-slots/pcsx2/s9/PCSX2/savestates/SLUS-21104 (95BB1901).08.p2s')
out, lines = sys.argv[1], [(sys.argv[i], sys.argv[i + 1]) for i in range(2, len(sys.argv), 2)]
random.seed(int(os.environ.get('SEED', '1')))
tries, secs, last_at = int(os.environ.get('TRIES', '6')), os.environ.get('LEG', '8'), float(os.environ.get('LAST', '0.8'))
at, leg, start, won = '0', 0, None, False
while not won and leg < 14:
    last, best = float(at) > last_at, None
    for n in range(tries * (3 if last else 1)):
        if start:
            shutil.copyfile(start, SLOT8)
        line, k = random.choice(lines)
        env = dict(os.environ, SLOT='8' if start else '9', AT=at, LOOK='%.2f' % random.uniform(.28, .46),
                   SLOW='%.2f' % random.uniform(.5, .95), KEEP='0' if last else (secs if start else os.environ.get('FIRST', '12')))
        log = '%s/leg_%d_%d.csv' % (out, leg, n)
        r = subprocess.run(['bash', here + '/race.sh', log, '90', 'follow', line, k], env=env, capture_output=True, text=True).stdout
        kept, fin = re.search(r'KEPT at (\S+) AT=(\S+) LEAD=(\S+)', r), re.search(r'FINISHED at \S+ place (\d)', r)
        print('leg', leg, 'try', n, 'from', at, os.path.basename(line), k, env['LOOK'], env['SLOW'], kept and kept.group(0), fin and fin.group(0), flush=True)
        if fin and fin.group(1) == '1':
            print('WON', log)
            won = True
            break
        if kept and (best is None or int(kept.group(3)) > best[0]):
            best = (int(kept.group(3)), kept.group(2))
            shutil.copyfile(SLOT8, '%s/best_%d.p2s' % (out, leg))
    if last or best is None:
        break
    start, at, leg = '%s/best_%d.p2s' % (out, leg), best[1], leg + 1
