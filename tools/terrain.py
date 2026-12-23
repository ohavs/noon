"""Renders an original alpine wallpaper with a true depth buffer.
usage: terrain.py <scene> <width> <height> <spp> <outdir>"""
import sys, math, os
import numpy as np
from numba import njit, prange
from PIL import Image

N = 1024
SIZE = 1024.0

@njit(cache=True)
def hsh(x, y, s):
    n = (x * 374761393 + y * 668265263 + s * 982451653) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((n ^ (n >> 16)) & 0xFFFFFF) / 16777215.0

@njit(cache=True)
def vn(x, y, s):
    xi = math.floor(x); yi = math.floor(y)
    fx = x - xi; fy = y - yi
    ux = fx*fx*fx*(fx*(fx*6-15)+10); uy = fy*fy*fy*(fy*(fy*6-15)+10)
    a = hsh(int(xi), int(yi), s); b = hsh(int(xi)+1, int(yi), s)
    c = hsh(int(xi), int(yi)+1, s); d = hsh(int(xi)+1, int(yi)+1, s)
    return (a+(b-a)*ux)*(1-uy)+(c+(d-c)*ux)*uy

@njit(cache=True)
def fbm(x, y, o, s):
    v = 0.0; a = .5
    for i in range(o):
        v += a*vn(x, y, s+i); x, y = 1.6*x+1.2*y, -1.2*x+1.6*y; a *= .5
    return v

@njit(cache=True)
def ridged(x, y, o, s):
    v = 0.0; a = .5; w = 1.0
    for i in range(o):
        n = 1-abs(2*vn(x, y, s+i)-1); n = n*n*w
        w = min(1.0, max(0.0, n*1.8)); v += a*n
        x, y = 1.6*x+1.2*y, -1.2*x+1.6*y; a *= .5
    return v

@njit(parallel=True, cache=True)
def make(seg):
    h = np.zeros((N, N), np.float32)
    for j in prange(N):
        for i in range(N):
            x = i/N; y = j/N
            wx = x+.060*(fbm(x*6, y*6, 5, 11)-.48)+.012*(fbm(x*26, y*26, 3, 15)-.45); wy = y+.060*(fbm(x*6+9, y*6+3, 5, 31)-.48)+.012*(fbm(x*26+7, y*26, 3, 19)-.45)
            r = ridged(wx*5.2+3.1, wy*5.2+1.7, 6, 71)
            v = 62*r*(.3+.9*y)+8
            for k in range(seg.shape[0]):
                x0, y0, h0, x1, y1, h1, sl = seg[k]
                ex = x1-x0; ey = y1-y0; q = ((wx-x0)*ex+(wy-y0)*ey)/(ex*ex+ey*ey); q = min(1.0, max(0.0, q))
                dx = wx-x0-ex*q; dy = wy-y0-ey*q; d = math.sqrt(dx*dx+dy*dy)*N
                top = h0+(h1-h0)*q**.82
                saw = 9*(fbm(q*9+k*7, k*3.1, 4, 77)-.45)*(1-abs(2*q-1)**6)
                m = top+saw-sl*d*(1-.00115*min(d, 260))+(r-.45)*min(26.0, d*.30)
                if m > v:
                    v = m
                else:
                    e = max(0.0, 9-(v-m))/9; v += e*e*2.2
            h[j, i] = v
    return h

@njit(cache=True)
def erode(h, drops, seed):
    np.random.seed(seed)
    n = h.shape[0]
    for _ in range(drops):
        x = np.random.random()*(n-3)+1; y = np.random.random()*(n-3)+1
        dx = 0.0; dy = 0.0; sp = 1.0; wat = 1.0; sed = 0.0
        for _s in range(48):
            i = int(x); j = int(y); fx = x-i; fy = y-j
            a = h[j, i]; b = h[j, i+1]; c = h[j+1, i]; d = h[j+1, i+1]
            gx = (b-a)*(1-fy)+(d-c)*fy; gy = (c-a)*(1-fx)+(d-b)*fx
            H = a*(1-fx)*(1-fy)+b*fx*(1-fy)+c*(1-fx)*fy+d*fx*fy
            dx = dx*.1-gx*.9; dy = dy*.1-gy*.9
            l = math.sqrt(dx*dx+dy*dy)
            if l < 1e-6: break
            dx /= l; dy /= l; nx = x+dx; ny = y+dy
            if nx < 1 or ny < 1 or nx > n-3 or ny > n-3: break
            ii = int(nx); jj = int(ny); gx2 = nx-ii; gy2 = ny-jj
            H2 = h[jj, ii]*(1-gx2)*(1-gy2)+h[jj, ii+1]*gx2*(1-gy2)+h[jj+1, ii]*(1-gx2)*gy2+h[jj+1, ii+1]*gx2*gy2
            dh = H2-H
            cap = max(-dh, .01)*sp*wat*2.2
            if sed > cap or dh > 0:
                dep = min(dh, sed) if dh > 0 else (sed-cap)*.3
                sed -= dep; am = dep
            else:
                am = -min((cap-sed)*.3, -dh); sed -= am
            h[j, i] += am*(1-fx)*(1-fy); h[j, i+1] += am*fx*(1-fy)
            h[j+1, i] += am*(1-fx)*fy; h[j+1, i+1] += am*fx*fy
            sp = math.sqrt(max(0.0, sp*sp-dh*2)); sp = min(sp, 6.0); wat *= .985
            x = nx; y = ny

@njit(parallel=True, cache=True)
def detail(h):
    o = h.copy()
    for j in prange(2, N-2):
        for i in range(2, N-2):
            gx = (h[j, i+2]-h[j, i-2])/4; gy = (h[j+2, i]-h[j-2, i])/4
            sl = math.sqrt(gx*gx+gy*gy)
            wx = i*.045+.8*fbm(i*.03, j*.03, 3, 201); wy = j*.045+.8*fbm(i*.03+7, j*.03, 3, 205)
            r = ridged(wx, wy, 5, 210)-.55
            o[j, i] = h[j, i]+r*min(9.0, sl*7.5)
    return o

@njit(cache=True)
def smp(h, x, y):
    n = h.shape[0]
    x = min(max(x, 0.0), n-1.001); y = min(max(y, 0.0), n-1.001)
    i = int(x); j = int(y); fx = x-i; fy = y-j
    fx = fx*fx*(3-2*fx)*.5+fx*.5; fy = fy*fy*(3-2*fy)*.5+fy*.5
    return (h[j, i]*(1-fx)+h[j, i+1]*fx)*(1-fy)+(h[j+1, i]*(1-fx)+h[j+1, i+1]*fx)*fy

@njit(cache=True)
def mix(a, b, t): return a+(b-a)*t
@njit(cache=True)
def sst(a, b, x):
    t = min(1.0, max(0.0, (x-a)/(b-a))); return t*t*(3-2*t)

@njit(parallel=True, cache=True)
def render(h, W, H, spp, cam, fov, pitch, sun, pal, night, zcut, hmax):
    out = np.zeros((H, W, 4), np.float32); dep = np.zeros((H, W), np.float32)
    # pal rows: 0 zenith,1 mid,2 horizon,3 sunlight,4 ambient,5 rock,6 snow,7 fog,8 forest
    cp = math.cos(pitch); spi = math.sin(pitch); asp = W/H; tf = math.tan(fov/2)
    for py in prange(H):
        for px in range(W):
            acc0 = 0.0; acc1 = 0.0; acc2 = 0.0; al = 0.0; ds = 0.0
            for s in range(spp):
                jx = ((s*0.754877)+.5) % 1; jy = ((s*0.569840)+.5) % 1
                u = (2*(px+jx)/W-1)*asp*tf; v = (1-2*(py+jy)/H)*tf
                rx = u; ry = v*cp+spi; rz = -(cp-v*spi)
                l = math.sqrt(rx*rx+ry*ry+rz*rz); rx /= l; ry /= l; rz /= l
                t = max(2.0, zcut); hit = False; lt = t
                while t < 1500:
                    x = cam[0]+rx*t; y = cam[1]+ry*t; z = cam[2]+rz*t
                    if (y > hmax and ry > 0) or z < 0: break
                    g = smp(h, x, z)
                    if y < g:
                        a = lt; b = t
                        for _ in range(9):
                            m = (a+b)/2
                            if cam[1]+ry*m < smp(h, cam[0]+rx*m, cam[2]+rz*m): b = m
                            else: a = m
                        t = b; hit = True; break
                    lt = t; t += max(.18, (y-g)*.28)
                # sky
                e = max(0.0, ry); k1 = sst(-.05, .24, e); k2 = sst(.10, .50, e)
                r = mix(mix(pal[2, 0], pal[1, 0], k1), pal[0, 0], k2)
                g_ = mix(mix(pal[2, 1], pal[1, 1], k1), pal[0, 1], k2)
                b_ = mix(mix(pal[2, 2], pal[1, 2], k1), pal[0, 2], k2)
                cs = max(0.0, rx*sun[0]+ry*sun[1]+rz*sun[2])
                gl = .30*cs**7+.35*cs**60
                r += pal[3, 0]*gl*.55; g_ += pal[3, 1]*gl*.45; b_ += pal[3, 2]*gl*.38
                if not night:
                    cl = fbm(rx/max(.05, ry+.10)*.9+4, 5.2/max(.05, ry+.10)*.35, 6, 5)
                    cv = sst(.52, .80, cl)*sst(.0, .12, ry)*(1-sst(.35, .7, ry))*.42
                    r = mix(r, pal[2, 0]*1.10, cv); g_ = mix(g_, pal[2, 1]*1.05, cv); b_ = mix(b_, pal[2, 2]*1.05, cv)
                else:
                    band = math.exp(-((rx*.62+ry*.78-.42)**2)*26)
                    neb = fbm(rx*7+3, ry*7+1, 6, 8)
                    r += band*neb*.085; g_ += band*neb*.10; b_ += band*neb*.17
                a_ = 0.0; dd = 1e4
                if hit:
                    x = cam[0]+rx*t; z = cam[2]+rz*t; y = cam[1]+ry*t
                    ep = .7+t*.0012
                    nx = smp(h, x-ep, z)-smp(h, x+ep, z); nz = smp(h, x, z-ep)-smp(h, x, z+ep); ny = 2*ep
                    dn = max(0.0, 1-t/900)
                    f = 1.9
                    nx += dn*.42*(fbm(x*f, z*f, 4, 3)-.47); nz += dn*.42*(fbm(x*f+50, z*f+9, 4, 4)-.47)
                    q = math.sqrt(nx*nx+ny*ny+nz*nz); nx /= q; ny /= q; nz /= q
                    dif = max(0.0, nx*sun[0]+ny*sun[1]+nz*sun[2])
                    sh = 1.0; st = 1.0
                    while st < 260 and sh > .01:
                        gy = y+.3+sun[1]*st; hh = smp(h, x+sun[0]*st, z+sun[2]*st)
                        sh = min(sh, 14*(gy-hh)/st+.25)
                        if gy > hmax: break
                        st += max(.6, (gy-hh)*.35)
                    sh = max(0.0, min(1.0, sh))
                    sn = sst(44, 84, y+30*(fbm(x*.05, z*.05, 4, 21)-.5))*sst(.50, .70, ny+.16*(fbm(x*.35, z*.35, 3, 23)-.5))
                    fo = (1-sst(26, 58, y+24*(fbm(x*.12, z*.12, 4, 41)-.5)))*sst(.45, .75, ny)
                    tx = .62+.76*fbm(x*.5, z*.5+y*1.4, 5, 61)
                    c0 = pal[5, 0]*tx; c1 = pal[5, 1]*tx; c2 = pal[5, 2]*tx
                    c0 = mix(c0, pal[8, 0]*tx, fo); c1 = mix(c1, pal[8, 1]*tx, fo); c2 = mix(c2, pal[8, 2]*tx, fo)
                    c0 = mix(c0, pal[6, 0], sn); c1 = mix(c1, pal[6, 1], sn); c2 = mix(c2, pal[6, 2], sn)
                    amb = (.55+.45*ny); L = dif*sh
                    bn = max(0.0, -nx*sun[0]-nz*sun[2])*.16
                    c0 = c0*(pal[3, 0]*L*2.3+pal[4, 0]*(amb+bn)); c1 = c1*(pal[3, 1]*L*2.3+pal[4, 1]*(amb+bn)); c2 = c2*(pal[3, 2]*L*2.3+pal[4, 2]*(amb+bn))
                    fg = 1-math.exp(-(t/760)**2.1)
                    low = math.exp(-max(0.0, y-6)/17)*(1-math.exp(-(t/330)**2))*(.35+1.1*fbm(x*.022, z*.022+3, 4, 91))
                    fg = min(.97, fg+low*.85*(1-fg)); ff = .25*cs**4
                    r = mix(c0, pal[7, 0]+pal[3, 0]*ff, fg); g_ = mix(c1, pal[7, 1]+pal[3, 1]*ff*.8, fg); b_ = mix(c2, pal[7, 2]+pal[3, 2]*ff*.6, fg)
                    a_ = 1.0; dd = t
                acc0 += r; acc1 += g_; acc2 += b_; al += a_; ds += min(dd, 2000)
            out[py, px, 0] = acc0/spp; out[py, px, 1] = acc1/spp; out[py, px, 2] = acc2/spp; out[py, px, 3] = al/spp
            dep[py, px] = ds/spp
    return out, dep

def tone(c, ex=1.0):
    c = np.maximum(c*ex, 0); a, b, cc, d, e = 2.51, .03, 2.43, .59, .14
    c = np.clip(c*(a*c+b)/(c*(cc*c+d)+e), 0, 1)
    return np.where(c <= .0031308, 12.92*c, 1.055*np.power(np.maximum(c, 1e-6), 1/2.4)-.055)

SC = {
 'dawn': dict(sun=(-.90, .27, .02), night=False, ex=1.02, pal=[
   (.030, .075, .165), (.150, .215, .335), (.92, .42, .22), (1.65, .74, .36), (.085, .135, .235),
   (.17, .140, .13), (.82, .87, .95), (.40, .30, .33), (.030, .048, .046)]),
 'day': dict(sun=(-.62, .62, .48), night=False, ex=.95, pal=[
   (.045, .150, .400), (.160, .360, .640), (.62, .78, .90), (1.35, 1.22, 1.02), (.150, .220, .330),
   (.19, .175, .16), (.90, .93, .97), (.52, .66, .80), (.050, .085, .045)]),
 'night': dict(sun=(-.86, .36, .02), night=True, ex=.82, pal=[
   (.008, .016, .040), (.018, .040, .085), (.050, .105, .165), (.17, .25, .40), (.020, .036, .072),
   (.17, .17, .19), (.80, .87, 1.0), (.040, .085, .135), (.035, .05, .055)]),
}
def main():
    scene, W, H, spp, out = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]), sys.argv[5]
    os.makedirs(out, exist_ok=True); hp = os.path.join(out, 'h.npy')
    if os.path.exists(hp): h = np.load(hp)
    else:
        pk = np.array([
            [.535,.575,176,.400,.735,70,1.02],[.535,.575,176,.660,.700,96,1.05],[.660,.700,96,.700,.860,30,1.0],[.535,.575,176,.500,.420,120,1.0],[.535,.575,176,.545,.760,58,1.25],
            [.400,.735,70,.300,.840,24,.95],[.660,.700,96,.800,.690,60,.95],
            [.240,.360,150,.120,.520,70,.92],[.240,.360,150,.350,.470,80,.95],[.240,.360,150,.180,.200,120,.9],
            [.800,.330,168,.700,.460,84,.92],[.800,.330,168,.930,.450,90,.9],[.800,.330,168,.860,.160,130,.9],
            [.420,.170,196,.300,.250,110,.9],[.420,.170,196,.560,.240,130,.9],[.640,.090,190,.560,.120,120,.9],[.080,.120,190,.200,.140,110,.9],[.95,.110,200,.84,.12,130,.9]], np.float64)
        h = make(pk)
        from scipy.ndimage import gaussian_filter as G, median_filter as M
        base = h.copy(); erode(h, 230000, 7)
        h = M(h, 3); h = .55*G(h, .9)+.45*G(h, 2.2)
        jj, ii = np.mgrid[0:N, 0:N]
        h = detail(h.astype(np.float32)); np.save(hp, h)
    s = SC[scene]; sun = np.array(s['sun'], np.float64); sun /= np.linalg.norm(sun)
    cam = np.array([512., 92., 1010.]); fov = math.radians(33); pitch = math.radians(4.0)
    pal = np.array(s['pal'], np.float64); hm = float(h.max())+2
    zc = 612.0
    full, dep = render(h, W, H, spp, cam, fov, pitch, sun, pal, s['night'], 0.0, hm)
    back, _ = render(h, W, H, spp, cam, fov, pitch, sun, pal, s['night'], zc, hm)
    rng = np.random.default_rng(3)
    if s['night']:
        for im in (full, back):
            sky = 1-im[..., 3]; r2 = np.random.default_rng(3)
            for _ in range(int(W*H/1500)):
                x = r2.integers(1, W-2); y = int(r2.random()**1.3*H*.72)+1; m = r2.random()**9*2.2+.05; tint = r2.random()
                c = np.array([.8+.3*tint, .9, 1.15-.3*tint])*m
                if sky[y, x] > .99:
                    im[y, x, :3] += c
                    if m > 1.1:
                        for a, b in ((0, 1), (1, 0), (0, -1), (-1, 0)): im[y+a, x+b, :3] += c*.16
    d = rng.normal(0, .0045, (H, W, 1))
    f = tone(full[..., :3], s['ex'])+d; b = tone(back[..., :3], s['ex'])+d
    front = (dep < zc).astype(np.float32) if spp == 1 else np.clip(1-(dep-zc)/1.0, 0, 1)
    # coverage mask from an exact second look: pixels that differ because near terrain was removed
    cov = np.clip(full[..., 3]*(dep < zc*1.0), 0, 1)
    Image.fromarray((np.clip(f, 0, 1)*255).astype(np.uint8)).save(f'{out}/{scene}-full.png')
    Image.fromarray((np.clip(b, 0, 1)*255).astype(np.uint8)).save(f'{out}/{scene}-back.png')
    rgba = np.dstack([np.clip(f, 0, 1), cov]); Image.fromarray((rgba*255).astype(np.uint8), 'RGBA').save(f'{out}/{scene}-front.png')
main()
