import struct,sys
r=open(sys.argv[1],'rb').read()
n=len(r)//4
w=struct.unpack('<%dI'%n,r); f=struct.unpack('<%df'%n,r)
for i,x in enumerate(w):
    if x==0x3d0450:
        o=i*4-4
        g=lambda k:w[(o+k)//4]
        print('bike',hex(o),'node',hex(g(0xe4)),'card',hex(g(0x680)),'mgr',hex(g(0x684)))
        nd=g(0xe4)&0x1ffffff
        if nd: print('  node',[round(f[nd//4+k],2) for k in range(0x70//4,0xd0//4)])
        c=g(0x680)&0x1ffffff
        if c: print('  card',[hex(w[c//4+k]) for k in range(0,40)])
