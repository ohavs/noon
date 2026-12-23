#!/usr/bin/env python3
"""Packs the rendered sizes into the Windows icon. usage: logo-pack.py PNGDIR ASSETS   (after logo.py and logo.js)"""
import struct, sys, shutil
from PIL import Image
src, out = sys.argv[1:3]
rows = []
for s in (16, 20, 24, 32, 40, 48, 64, 128, 256):
    if s > 64: data = open(f"{src}/i{s}.png", "rb").read()
    else:
        im = Image.open(f"{src}/i{s}.png").convert("RGBA")
        px = b"".join(im.crop((0, y, s, y + 1)).tobytes("raw", "BGRA") for y in range(s - 1, -1, -1))
        data = struct.pack("<IiiHHIIiiII", 40, s, 2 * s, 1, 32, 0, len(px), 0, 0, 0, 0) + px + bytes(((s + 31) // 32) * 4 * s)
    rows.append((s, data))
at, head, body = 6 + 16 * len(rows), struct.pack("<HHH", 0, 1, len(rows)), b""
for s, d in rows: head += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(d), at + len(body)); body += d
open(f"{out}/icon.ico", "wb").write(head + body)
shutil.copy(f"{src}/i256.png", f"{out}/icon.png")
w = Image.open(f"{src}/word.png").convert("RGBA")
w.resize((w.width // 2, w.height // 2), Image.LANCZOS).save(f"{out}/word.png", optimize=True)
