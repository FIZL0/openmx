"""B179: the vertex colours of every plant picture in four GS dumps of the original at Glamis, by
screen side, beside what 0x00473620's formula gives at each dump's yaw.
usage, from the worktree root: python3 sides.py Nat03BB.pst
"""
import os,subprocess,sys,re,collections,math
S=os.path.dirname(os.path.abspath(__file__)); T=sys.argv[1]
sun=(1010.4,-528.0,746.9)  # Nat03.scn: TargetPosition - Position
amb=(137,141,170)
def pred(yaw,sgn):
    y=math.radians(yaw); F=(math.sin(y),math.cos(y))
    n=math.hypot(sun[0],sun[2]); s=(sun[0]/n,sun[2]/n)
    R=(F[1],-F[0]); B=(-F[0],-F[1]); out={}
    for name,v in(('left',(-R[0]+sgn*.1*B[0],-R[1]+sgn*.1*B[1])),('mid',B),('right',(R[0]+sgn*.1*B[0],R[1]+sgn*.1*B[1]))):
        l=math.hypot(*v); k=max(0,-(v[0]*s[0]+v[1]*s[1])/l)
        out[name]=tuple(min(128,int(a*128/255*(1+k))) for a in amb)
    return out
D=os.path.expanduser('~/repos/openmx/context/mxvatv-ps2/')
for f,yaw in(('research/plant-fade-dump/glamis-stop2',-46.3),('research/plant-fade-dump/glamis-software-sw1',-53.65),(D+'t85/glamis-stop1',119.55),(D+'t85/glamis-ride1',-125.7)):
    src=open(S+'/boards.py').read().replace('vs[:24]','vs')
    o=subprocess.run([sys.executable,'-c',src,f+'.gs.zst',T],capture_output=True,text=True).stdout
    on=False; V=[]
    for l in o.splitlines():
        if l.startswith('TEST'): on='aref 16 ' in l; continue
        if on:
            m=re.match(r"\s+\((\d+), (\d+), (\d+), \d+\) \d+ \(([^)]*)\) (\S+),(\S+)",l)
            if m: 
                q=[float(x) for x in m[4].split(',')]; V.append((tuple(map(int,m.groups()[:3])),float(m[5]),q[0]/q[2]))
    c=collections.Counter(); mids=[]; flip=collections.Counter()
    for i in range(0,len(V)-5,6):
        a,b,_,_,d,_=V[i:i+6]
        lo,hi=(b,V[i+5]) if b[1]<V[i+5][1] else (V[i+5],b)
        c[(lo[0],a[0],hi[0])]+=1; flip[lo[2]<hi[2]]+=1
        if hi[1]!=lo[1]: mids.append((round((a[1]-lo[1])/(hi[1]-lo[1]),2), round((a[2]-lo[2])/(hi[2]-lo[2]),2)))
    print(f.split('/')[-1],'screen left,mid,right:',c.most_common(4)); print('  pred -.1B',pred(yaw,-1),'\n  pred +.1B',pred(yaw,1)); print('  low u on the left',dict(flip),'mid x,u share',collections.Counter(mids).most_common(8))
