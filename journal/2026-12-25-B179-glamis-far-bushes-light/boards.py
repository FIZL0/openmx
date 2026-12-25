"""B179: the plant draws of a GS dump, vertex by vertex, on T58's plants.py. usage: boards.py DUMP PST"""
import sys,re,collections,struct
src=open('journal/2026-12-11-T58-glamis-gs-dump/plants.py').read()
# record each plant vertex: test word, prim, colour, uv, xy, kick
src=src.replace("        plant_rgba.append(tuple(rgba))","        plant_rgba.append(tuple(rgba))\n        VERTS.append((regs[0x47+ctx],prim,tuple(rgba),regs[3],regs[2],x/16-(off&0xffff)/16,y/16-(off>>32&0xffff)/16,regs[0x42+ctx]))")
src=src.replace("    elif reg not in (2, 3, 0x0a, 0x0f):","    elif reg == 3:\n        regs[3]=(w[0]&0x3fff)|((w[1]&0x3fff)<<16)\n    elif reg == 2:\n        regs[2]=struct.unpack('<3f',chunk[:12])\n    elif reg not in (0x0a, 0x0f):")
VERTS=[]
sys.argv=['plants.py',sys.argv[1]]+(sys.argv[2:3] or [])
import io,contextlib
g={'VERTS':VERTS,'__name__':'x'}
with contextlib.redirect_stdout(io.StringIO()): exec(compile(src,'plants','exec'),g)
by=collections.OrderedDict()
for v in VERTS: by.setdefault((v[0],v[1],v[7]),[]).append(v)
for k,vs in by.items():
    print('TEST %#x aref %d atst %d prim %#x alpha %#x n %d'%(k[0],k[0]>>4&255,k[0]>>1&7,k[1],k[2],len(vs)), collections.Counter(v[2] for v in vs).most_common(6))
    if len(sys.argv)>=2 and (k[1]&7) and k[0]>>4&255 in (0,1,16,80,120):
        for v in vs[:24]: print('   ',v[2],v[3] if v[3] else '', v[4], '%.1f,%.1f'%(v[5],v[6]))
