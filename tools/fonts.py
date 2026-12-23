#!/usr/bin/env python3
"""Fetches the clock and text faces of the desktop, keeps only the letters we draw, and gives each a private family name.
usage: fonts.py WORKDIR OUTDIR"""
import io, os, re, sys, urllib.parse, urllib.request
from concurrent.futures import ThreadPoolExecutor
from fontTools import subset
from fontTools.ttLib import TTFont
CLOCK = dict(classic="Bodoni Moda:opsz,wght@28,600", round="Google Sans Flex:ROND,wght@100,640", tall="Big Shoulders:wght@800", poster="Anton", heavy="Gloock", soft="Fraunces:wght@600", book="Playfair Display:wght@700", fine="Instrument Serif", thin="Italiana", wide="Unbounded:wght@600", tech="Space Grotesk:wght@600", dots="Doto:wght@900", neon="Tilt Neon", lines="Monoton", deco="Limelight", block="Rubik Mono One", hand="Caveat:wght@700")
TEXT = dict(rubik="Rubik:wght@600", heebo="Heebo:wght@700", frank="Frank Ruhl Libre:wght@700", suez="Suez One", secular="Secular One", karantina="Karantina:wght@700", amatic="Amatic SC:wght@700", varela="Varela Round", bella="Bellefair", playpen="Playpen Sans Hebrew:wght@600", fredoka="Fredoka:wght@600")
DIGITS = "0123456789:"
LETTERS = "".join(chr(c) for c in [*range(0x20, 0x7f), *range(0x5d0, 0x5eb), 0x5be, 0x5f3, 0x5f4, 0xb0, 0xb7, 0x2013, 0x2014, 0x2019, 0x201d, 0x2026])
work, out = sys.argv[1:3]
get = lambda u: urllib.request.urlopen(urllib.request.Request(u, headers={"User-Agent": "Wget/1.21"}), timeout=30).read()
def one(item):
    name, fam = item
    path = os.path.join(work, name + ".ttf")
    if not os.path.exists(path):
        css = get("https://fonts.googleapis.com/css2?family=" + urllib.parse.quote(fam, safe=":@,;.")).decode()
        url = re.findall(r"url\((https://fonts\.gstatic\.com/[^)]+)\)", css)
        open(path, "wb").write(get(url[0]))
    f = TTFont(path)
    o = subset.Options(); o.layout_features = ["kern", "mark", "ccmp", "liga"]; o.hinting = False; o.name_IDs = [0, 13, 14]
    s = subset.Subsetter(o); s.populate(text=DIGITS if name in CLOCK else LETTERS); s.subset(f)
    n = f["name"]
    for i, v in {1: "tz" + name, 2: "Regular", 3: "tz" + name, 4: "tz" + name, 6: "tz" + name}.items(): n.setName(v, i, 3, 1, 0x409)
    f["OS/2"].usWeightClass = 400; f["OS/2"].usWidthClass = 5; f["OS/2"].fsSelection = f["OS/2"].fsSelection & ~0x21 | 0x40; f["head"].macStyle = 0
    for t in ("fvar", "gvar", "avar", "HVAR", "MVAR", "STAT", "DSIG"):
        if t in f: del f[t]
    miss = [c for c in (DIGITS if name in CLOCK else "אבגדהוזחטיכלמנסעפצקרשתךםןףץ0123456789") if ord(c) not in f.getBestCmap()]
    p = os.path.join(out, name + ".ttf"); f.save(p)
    return f"{name}: {os.path.getsize(p)} bytes{' MISSING ' + ''.join(miss) if miss else ''}"
with ThreadPoolExecutor(8) as ex: print(*ex.map(one, {**CLOCK, **TEXT}.items()), sep="\n")
