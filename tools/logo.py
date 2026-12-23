#!/usr/bin/env python3
"""Draws the Noon logo from a few numbers. usage: logo.py OUTDIR
The second o stretches into the island, with an equalizer in it, and the first o is the sun going behind it,
as the desktop clock goes behind the mountain. The n is the notch upside down."""
import os, sys
WHITE, INK, ORANGE = "#f5f6f8", "#0f1220", "#ff9a62"
W, GAP, AIR = 23, 6.5, 12           # stroke, gap between the sun and the island, space between letters; letters are 100 high
AT, LONG = 62, 158                  # where the island starts over the sun, how long it is
BARS = (14, 30, 20, 34, 16)
SUN = '<linearGradient id="sun" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffd7a1"/><stop offset=".5" stop-color="#ff9a62"/><stop offset="1" stop-color="#f2683f"/></linearGradient>'
SKY = '<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4557a3"/><stop offset=".6" stop-color="#252f60"/><stop offset="1" stop-color="#171b38"/></linearGradient>'

def n(x, ink):
    r = 50 - W / 2
    return f'<path d="M{x+W/2:g} 100V50a{r:g} {r:g} 0 0 1 {2*r:g} 0V100" fill="none" stroke="{ink}" stroke-width="{W}"/>'

def pill(x, y, w, h, look): return f'<rect x="{x:g}" y="{y:g}" width="{w:g}" height="{h:g}" rx="{min(w, h)/2:g}" {look}/>'

def oo(ink, bars=True, stroke=W, gap=GAP, at=AT, long=LONG):
    s = (f'<mask id="m" maskUnits="userSpaceOnUse" x="-9" y="-9" width="400" height="118"><rect x="-9" y="-9" width="400" height="118" fill="#fff"/>{pill(at-gap, -gap, long+2*gap, 100+2*gap, "")}</mask>'
         f'<circle cx="50" cy="50" r="50" fill="url(#sun)" mask="url(#m)"/>' + pill(at + stroke/2, stroke/2, long - stroke, 100 - stroke, f'fill="none" stroke="{ink}" stroke-width="{stroke}"'))
    if bars: s += "".join(pill(at + long/2 - 26 + i*13 - 3.5, 50 - h/2, 7, h, f'fill="{ORANGE}"') for i, h in enumerate(BARS))
    return s, at + long

def word(ink=WHITE):
    s, w = oo(ink)
    x = 100 + AIR + w + AIR
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-2 -2 {x+104:g} 104"><title>Noon</title><defs>{SUN}</defs>{n(0, ink)}<g transform="translate({100+AIR} 0)">{s}</g>{n(x, ink)}</svg>'

def icon(small=False):
    # Up to 32 pixels the equalizer would be a smudge: it goes, and the rest grows.
    (s, w), k = (oo(WHITE, False, 28, 10, 54, 122), 1.0) if small else (oo(WHITE), .78)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200"><title>Noon</title><defs>{SUN}{SKY}</defs><rect width="200" height="200" rx="46" fill="url(#sky)"/>'
            f'<g transform="translate({100-w*k/2:g} {100-50*k:g}) scale({k:g})">{s}</g></svg>')

if __name__ == "__main__":
    out = sys.argv[1]
    for name, s in {"noon-word": word(), "noon-word-dark": word(INK), "noon-icon": icon(), "noon-icon-small": icon(True)}.items():
        open(os.path.join(out, name + ".svg"), "w").write(s)
