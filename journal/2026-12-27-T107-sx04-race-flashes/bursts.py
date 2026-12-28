# T107: every burst in a race.py log: when it starts, the level it aims at, its peak, and who caused it.
#   python3 -I bursts.py LOG.csv
import csv, sys
rows = list(csv.DictReader(open(sys.argv[1])))
f0 = int(rows[0]['frame'])
prev = None
for i, r in enumerate(rows):
    t = (int(r['frame']) - f0) / 60
    if prev:
        for k in range(5):
            a, b = prev, r
            if a['stunt%d' % k] != b['stunt%d' % k] and int(b['stunt%d' % k]) not in ():
                if '-v' in sys.argv:
                    print('%7.2f   racer %d stunt %s -> %s ground %s' % (t, k, a['stunt%d' % k], b['stunt%d' % k], b['ground%d' % k]))
            if a['flags%d' % k] != b['flags%d' % k] and ('-v' in sys.argv or (int(a['flags%d' % k], 16) ^ int(b['flags%d' % k], 16)) & 0x10201):
                print('%7.2f   racer %d flags %s -> %s place %s' % (t, k, a['flags%d' % k], b['flags%d' % k], b['place%d' % k]))
        L, l = float(r['length1']), float(prev['length1'])
        if L > l:
            top = [max(int(q['lit%d' % g]) for q in rows[i:i + 60]) for g in (1, 2, 3)]
            peak = max(float(q['level1']) for q in rows[i:i + 62])
            half = max(2.0, l) / 2
            frm = float(prev['level1'])
            print('%7.2f BURST aim %.4f (from %.4f) peak %.4f lit at most %s' % (t, frm + float(r['rate1']) * half, frm, peak, top))
    prev = r
lit = [sum(int(r['lit%d' % g]) for r in rows) / len(rows) for g in (1, 2, 3)]
rest = [r for r in rows if float(r['length1']) == 0]
print('%d rows, %.1f s; mean lit %s; at rest %d rows, lit there %s' % (len(rows), (int(rows[-1]['frame']) - f0) / 60, [round(x, 2) for x in lit],
      len(rest), [sorted({int(r['lit%d' % g]) for r in rest}) for g in (1, 2, 3)]))
