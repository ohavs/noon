"""Cuts the front of a picture exactly, from a rough map of what is near (name.d.npy, by Depth Anything V2 Small) and of the main thing (name.i.npy, by IS-Net).

usage: cut.py name ...   writes out/name.jpg, out/name.f.jpg (the front, its colours carried on past its edge) and out/name.m.png (where the front is)
"""
import sys, numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter as G, binary_erosion as E, binary_dilation as DI, label, zoom
W,H=2400,1350
R={ # source, threshold, half width of the unsure band
'dune':('d',.10,26),'wave':('d',.22,18),'saturn':('i',.2,12),'skyline':('i',.5,12),'earth':('d',.10,40),'moonrise':('d',.07,22),'moon':('i',.5,8),
'dish':('i',.5,8),'mesa':('x',.16,14),'arch':('d',.42,20),'dolomites':('d',.16,24),'lake':('x',.06,16),'jelly':('i',.5,14),'nightdune':('d',.10,22),
'colosseum':('d',.30,18),'nebula':('d',.55,20),'trails':('d',.18,26),'frames':('x',.17,8),'tarn':('d',.05,18),'heron':('d',.25,10),'tea':('d',.16,40),'wren':('d',.10,18),'shrike':('i',.45,6),'grand':('d',.12,20),
'peaks':('d',.08,20),'tower':('d',.12,12),'dahlia':('d',.42,16),'petals':('d',.25,12),'valley':('d',.08,20),'tulips':('d',.44,14),'walrus':('i',.5,14),'teal':('d',.07,16),
'pier':('d',.035,6),'otter':('x',.28,8),'oval':('d',.05,8),'boston':('d',.09,12),'capsule':('d',.62,5),'lantern':('i',.35,6),'eclipse':('d',.5,4)}
def up(a): return np.array(Image.fromarray(a.astype(np.float32)).resize((W,H),Image.BICUBIC))
def clean(m,n):   # drops islands smaller than n pixels, on both sides
    for v in (True,False):
        l,k=label(m==v)
        if k>1: c=np.bincount(l.ravel()); c[0]=0; m=np.where((c[l]<n)&(l>0),not v,m)
    return m
def cut(n):
    s,t,w=R[n]; I=np.asarray(Image.open(n+'.png').convert('RGB'),np.float32)/255
    m=up(np.load(f'{n}.{s}.npy')) if s!='x' else np.maximum(up(np.load(f'{n}.d.npy')),(up(np.load(f'{n}.i.npy'))>.4)*.9)
    if n=='skyline': m[int(H*.565):]=1
    L=I@np.array([.3,.59,.11],np.float32)
    if n=='oval': m=np.maximum(m,((L<.74)|(np.ptp(I,axis=-1)>.09))*1.0)
    if n=='pier': m[int(H*.44):int(H*.56)]=np.maximum(m,(L<.20)*1.0)[int(H*.44):int(H*.56)]
    b=clean(m>t,20000 if n not in('shrike','frames','heron','colosseum','capsule','lantern','tulips','oval','pier') else 1500)
    if n in('saturn','nebula','lake'): b=clean(b,120000)
    if n=='eclipse':   # the moons are circles
        d=up(np.load('eclipse.d.npy')); q=d-G(d,90); q=q>q.max()*.45; k,c=label(q); Y,X=np.mgrid[:H,:W]; a=np.zeros((H,W))
        for j in range(1,c+1):
            y,x=np.nonzero(k==j)
            if len(y)>=9000: a=np.maximum(a,np.clip((np.ptp(y)+np.ptp(x))/4-np.hypot(X-(x.min()+x.max())/2,Y-(y.min()+y.max())/2),0,1))
        Image.fromarray((a*255).astype('uint8')).save(n+'.mask.png'); return a
    if n=='shrike':
        o=DI(b,iterations=9); bg=np.stack([G(I[...,c]*~o,40)/(G((~o).astype(np.float32),40)+1e-4) for c in range(3)],-1)
        a=np.clip((np.abs(I-bg).max(-1)-.07)/.12,0,1)*DI(b,iterations=5); Image.fromarray((a*255).astype('uint8')).save(n+'.mask.png'); return a
    # work in half size where it does not matter
    k=max(1,w//4); st=np.ones((3,3),bool)
    F=E(b,st,iterations=w,border_value=1); B=E(~b,st,iterations=w,border_value=1)
    def side(M,sig):
        a=G(M.astype(np.float32),sig); return np.stack([G(I[...,c]*M,sig)/(a+1e-5) for c in range(3)],-1),a
    cf,af=side(F,w*1.3); cb,ab=side(B,w*1.3)
    d=cf-cb; q=((I-cb)*d).sum(-1)/((d*d).sum(-1)+2e-3)
    near=np.clip((q-.12)/.76,0,1)
    ok=np.clip(((d*d).sum(-1)-.004)/.02,0,1)          # where both sides look alike, trust the rough map
    soft=np.clip((G(b.astype(np.float32),2.0)-.1)/.8,0,1)
    a=near*ok+soft*(1-ok); a=np.where(F,1,np.where(B,0,a))
    if n=='moon':
        y,x=np.nonzero(b); cx,cy=(x.min()+x.max())/2,(y.min()+y.max())/2; r=np.sqrt(b.sum()/np.pi); Y,X=np.mgrid[:H,:W]; a=np.clip(r-1.5-np.hypot(X-cx,Y-cy)+.5,0,1); print('moon',cx,cy,r)
    # islands left by the split
    k,_=label(a>.4); 
    c=np.bincount(k.ravel()); c[0]=0; a=np.where((c[k]<400)&(k>0)&(n!='shrike'),0,a)
    if n in('earth','moonrise','grand','tea','trails','nightdune','dune','tarn','lake','dolomites','mesa','peaks','valley','teal','pier','boston','walrus'):
        a=np.maximum(a,np.maximum.accumulate(a>.95,0))
        if n in('earth','moonrise'):   # one clean line instead of a noisy one
            from scipy.ndimage import median_filter as MF
            y=(a>.5).argmax(0).astype(np.float32); X=np.linspace(-1,1,W)
            y=np.polyval(np.polyfit(X,MF(y,61),5),X) if n=='earth' else G(MF(y,9),2.5)
            a=np.clip((np.arange(H)[:,None]-y[None])/(14 if n=='earth' else 2.2)+.5,0,1)
    Image.fromarray((np.clip(a,0,1)*255).astype('uint8')).save(n+'.mask.png'); return a
def plate(n,a):
    P=(1600,900); im=Image.open(n+'.png').convert('RGB').resize(P,Image.LANCZOS); m=Image.fromarray((np.clip(a,0,1)*255).astype('uint8')).resize(P,Image.LANCZOS)
    I=np.asarray(im,np.float32); al=np.asarray(m,np.float32)/255; w=(al>.985).astype(np.float32); out=I*w[...,None]; got=w.copy()
    for sg in (2,5,14,50,200):
        k=G(w,sg); c=np.stack([G(I[...,j]*w,sg) for j in range(3)],-1)/(k[...,None]+1e-4); t=np.clip(k*8,0,1)*(1-got); out+=c*t[...,None]; got+=t
    out+=I*(1-got)[...,None]
    im.save(f'out/{n}.jpg',quality=84,optimize=True,progressive=True); Image.fromarray(np.clip(out,0,255).astype('uint8')).save(f'out/{n}.f.jpg',quality=84,optimize=True); m.save(f'out/{n}.m.png',optimize=True)
import os; os.makedirs('out',exist_ok=True)
for n in sys.argv[1:]: plate(n,cut(n)); print(n,end=' ',flush=True)
