#!/usr/bin/env python3
"""Collects the copyright line of every bundled face. Each one was checked to live under ofl/ in github.com/google/fonts. usage: notices.py FONTDIR OUT"""
import glob, os, sys
from fontTools.ttLib import TTFont
src, out = sys.argv[1:3]
seen = []
for p in sorted(glob.glob(os.path.join(src, "*.ttf"))):
    n = TTFont(p)["name"]; g = lambda i: str(n.getName(i, 3, 1, 0x409) or "").strip()
    seen.append((g(16) or g(1), g(0), g(13), g(14)))
root = os.path.join(os.path.dirname(__file__), "..", "assets")
ofl = open(os.path.join(root, "OFL-GoogleSans.txt"), encoding="utf-8").read()
ofl = ofl[ofl.index("-----"):] if "-----" in ofl else ofl
text = "Noon includes the following open works. The faces are cut down to the letters the app draws and carry private names.\n\n"
text += "Faces, under the SIL Open Font License 1.1:\n" + "".join(f"  {a}: {b}\n" for a, b, _, _ in seen) + "  Google Sans: see below\n\n" + ofl
text += "\n\nIcons: Lucide\n\n" + open(os.path.join(root, "LICENSE-Lucide.txt"), encoding="utf-8").read()
open(out, "w", encoding="utf-8").write(text)
print(len(seen), "faces")
