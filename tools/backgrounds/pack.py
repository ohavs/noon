"""Puts one background into one file: the picture, its front with clean edges, and where the front is.

usage: pack.py OUT name ...   run where crop.py and cut.py ran. dawn, day and night take name-full.png of tools/terrain.py and front.mask.png.
otter: a blue thing in the water was painted over by hand before all this.
A pack is "NOON1\\n", three lengths (32 bit, low byte first), then a JPEG, a JPEG and a grey PNG.
"""
import io, struct, sys
from PIL import Image
Image.MAX_IMAGE_PIXELS = None

def jpg(im, q):
    # Not progressive: such a file can be read row by row, without holding all of it.
    b = io.BytesIO(); im.save(b, 'JPEG', quality=q, optimize=True, progressive=False, subsampling=2); return b.getvalue()
def png(im):
    b = io.BytesIO(); im.save(b, 'PNG', optimize=True); return b.getvalue()
def write(path, pic, plate, mask):
    parts = [jpg(pic, 85), jpg(plate, 84), png(mask)]
    open(path, 'wb').write(b'NOON1\n' + struct.pack('<3I', *map(len, parts)) + b''.join(parts))

if __name__ == '__main__':
    out = sys.argv[1]
    for n in sys.argv[2:]:
        if n in ('dawn', 'day', 'night'):
            import numpy as np
            from scipy.ndimage import gaussian_filter as G
            pic = Image.open(f'{n}-full.png').convert('RGB'); mask = Image.open('front.mask.png').convert('L'); size = (1600, 900)
            i = np.asarray(pic.resize(size, Image.LANCZOS), np.float32); a = np.asarray(mask.resize(size, Image.LANCZOS), np.float32) / 255
            w = (a > .985).astype(np.float32); p = i * w[..., None]; got = w.copy()
            for s in (2, 5, 14, 50, 200):
                k = G(w, s); c = np.stack([G(i[..., j] * w, s) for j in range(3)], -1) / (k[..., None] + 1e-4); t = np.clip(k * 8, 0, 1) * (1 - got); p += c * t[..., None]; got += t
            plate = Image.fromarray(np.clip(p + i * (1 - got)[..., None], 0, 255).astype('uint8'))
        else:
            from crop import F, P
            key = 'moon' if n == 'fullmoon' else n
            f, cx, cy, k = P[key]
            m = Image.open(F + f + '.jpg'); W, H = m.size
            w = min(W, H * 16 / 9) * k; h = w * 9 / 16; x = min(max(cx * W - w / 2, 0), W - w); y = min(max(cy * H - h / 2, 0), H - h)
            m = m.convert('RGB').crop((int(x), int(y), int(x + w), int(y + h)))
            pic = m if m.width <= 3840 else m.resize((3840, 2160), Image.LANCZOS)
            mask = Image.open(f'{key}.mask.png').convert('L'); plate = Image.open(f'out/{key}.f.jpg').convert('RGB')
        write(f'{out}/{n}.pack', pic, plate, mask)
        print(n, pic.size, mask.size, flush=True)
