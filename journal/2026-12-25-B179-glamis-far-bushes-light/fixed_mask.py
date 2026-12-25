"""B179: the dune bushes before and after on one set of pixels, as the mask grows with the fix.
usage: fixed_mask.py DIR (with/, without/, after/ from shoot.sh; r-gpu.png, r-software.png)"""
import sys; sys.path.insert(0,'journal/2026-12-25-T104-triage-by-hand-list')
sys.dont_write_bytecode=True
import bushes as b, numpy as np
S=sys.argv[1]; import os; O=os.path.expanduser('~')+'/repos/openmx-mods/out/accuracy/nat03-2026-12-10/lm-bleacher_long.original.png'
o=b.read(O); B=b.read(S+'/without/lm-bleacher_long.png'); w=b.read(S+'/with/lm-bleacher_long.png')
P={'before':w,'after':b.read(S+'/after/lm-bleacher_long.png'),'after gpu again':b.read(S+'/r-gpu.png'),'after software':b.read(S+'/r-software.png')}
x,y,W,H=465,158,100,42
c=lambda a,dx=0,dy=0:a[y+dy:y+dy+H,x+dx:x+dx+W]
m0=np.abs(c(w)-c(B)).max(axis=2)>8; m1=np.abs(c(P['after'])-c(B)).max(axis=2)>8
for name,m in(('mask before',m0),('mask after',m1),('either',m0|m1)):
  for k,p in P.items():
    for d in((1,1),(1,2)):
      mo=c(o,*d)[m].mean(0); mp=c(p)[m].mean(0); print(name,int(m.sum()),k,d,b.fmt(mo),b.fmt(mp),'%.2f'%(b.luma(mp)/b.luma(mo)))
