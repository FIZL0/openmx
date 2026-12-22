"""T80: one line per GS draw from PCSX2's draw dump (DumpGSData + SaveInfo: NNNNN_context.txt and
NNNNN_vertex.txt), the registers that say where a draw reads and writes.
usage: python3 -I drawlist.py DUMPDIR [FIRST LAST] [--verts]"""
import os
import re
import sys


def fields(text):
    """{'TEX0.TBP0': '0x2300', ...} from a context.txt."""
    out, reg = {}, None
    for line in text.splitlines():
        m = re.match(r'^([A-Z0-9_]+):\s*$', line)
        if m:
            reg = m.group(1)
            continue
        m = re.match(r'^\s+([A-Za-z0-9_]+):\s*(.*?)\s*$', line)
        if m and reg:
            out[f'{reg}.{m.group(1)}'] = m.group(2)
    return out


def main():
    args = [a for a in sys.argv[1:] if not a.startswith('--')]
    verts = '--verts' in sys.argv
    d = args[0]
    lo, hi = (int(args[1]), int(args[2])) if len(args) > 2 else (0, 10**9)
    for name in sorted(os.listdir(d)):
        m = re.match(r'^(\d+)_context\.txt$', name)
        if not m or not lo <= int(m.group(1)) <= hi:
            continue
        n = int(m.group(1))
        f = fields(open(os.path.join(d, name)).read())
        g = lambda k: f.get(k, '?').split(' #')[0]
        prim = f.get('PRIM.PRIM', '?').split('# ')[-1]
        tex = (f"tex {g('TEX0.TBP0')} psm {f.get('TEX0.PSM', '?').split('# ')[-1]} "
               f"{1 << int(g('TEX0.TW'))}x{1 << int(g('TEX0.TH'))} {f.get('TEX0.TFX', '?').split('# ')[-1]} "
               f"tcc {g('TEX0.TCC')} filt {f.get('TEX1.MMAG', '?').split('# ')[-1]}") if g('PRIM.TME') == '1' else 'no tex'
        alpha = f"abe {g('PRIM.ABE')} {f.get('ALPHA.FIX', '')}" if g('PRIM.ABE') == '1' else 'abe 0'
        blend = ''
        if g('PRIM.ABE') == '1':
            t = open(os.path.join(d, name)).read()
            mm = re.search(r'# => (.*)', t)  # PCSX2 writes '# =>' only under ALPHA (the blend formula)
            blend = mm.group(1) if mm else ''
        print(f"{n:5d} {prim:13s} fb {g('FRAME.FBP')} w{g('FRAME.FBW')} {f.get('FRAME.PSM', '?').split('# ')[-1]} "
              f"msk {g('FRAME.FBMSK')} | z {g('ZBUF.ZBP')} te {g('TEST.ZTE')}/{g('TEST.ZTST')} zmsk {g('ZBUF.ZMSK')} | {tex} | "
              f"{alpha} {blend} | ate {g('TEST.ATE')} {f.get('TEST.ATST', '').split('# ')[-1]} ref {g('TEST.AREF')} "
              f"afail {f.get('TEST.AFAIL', '').split('# ')[-1]} date {g('TEST.DATE')} | "
              f"scis {g('SCISSOR.SCAX0')}-{g('SCISSOR.SCAX1')},{g('SCISSOR.SCAY0')}-{g('SCISSOR.SCAY1')} "
              f"ofs {g('XYOFFSET.OFX')},{g('XYOFFSET.OFY')} clamp {f.get('CLAMP.WMS', '').split('# ')[-1]}")
        if verts:
            vp = os.path.join(d, f'{n:05d}_vertex.txt')
            if os.path.exists(vp):
                vs = [l.strip() for l in open(vp) if l.strip().startswith('- {')]
                for v in vs[:4]:
                    print('        ' + v)
                if len(vs) > 4:
                    print(f'        ... {len(vs)} vertices')


main()
