"""Cuts photos to the shape of a screen. All are in the public domain, but tower, dahlia, petals and valley, which are under the Unsplash licence.

b/  CC0, https://github.com/BuddiesOfBudgie/budgie-backgrounds (folder backgrounds)
a/  https://github.com/pop-os/wallpapers (folder original): Unsplash photos from the time their licence was CC0, and NASA pictures;
    ashim-dsilva is the same kind of photo, from https://github.com/elementary/wallpapers
c/  https://github.com/elementary/wallpapers (now and in its history)

usage: crop.py [name ...]   reads ../found/, writes name.png
"""
import sys
from PIL import Image
Image.MAX_IMAGE_PIXELS=None
F='../found/'
P={
'dune':('b/extreme-desert-hike',.5,.46,1), 'wave':('b/ocean-waves',.5,.5,1), 'saturn':('b/saturnian-profile',.5,.45,.86),
'skyline':('b/singaporean-cityscape',.5,.5,1), 'earth':('a/nasa-53884',.5,.40,1), 'moonrise':('a/nasa-45068',.5,.42,1),
'moon':('a/tim-mccartney-39907',.49,.50,.62), 'dish':('a/galen-crout-175291',.5,.5,1), 'mesa':('a/jasper-van-der-meij-97274-edit',.5,.36,1),
'arch':('a/ashim-dsilva',.5,.46,1), 'dolomites':('a/benjamin-voros-250200',.5,.45,1), 'lake':('b/lake-sherburne',.5,.5,1),
'jelly':('a/ng-32703',.5,.5,1), 'nightdune':('a/jared-evans-119758',.5,.5,1), 'colosseum':('b/roman-colosseum',.5,.5,1),
'ribbons':('b/waves-midnight',.5,.5,1), 'nebula':('a/nasa-89127',.5,.5,1), 'trails':('a/ahmadreza-sajadi-10140-edit',.5,.55,1),
'frames':('a/tony-webster-97532',.5,.6,1), 'tarn':('a/sean-afnan-244576',.5,.45,1), 'grand':('a/jad-limcaco-183877',.5,.3,1),
'shrike':('b/perched-shrike',.5,.5,1), 'heron':('b/pondering-heron',.5,.5,1), 'tea':('b/tea-gardens',.5,.35,1), 'wren':('b/canyon-wren',.5,.5,1),
'peaks':('c/luca-bravo',.5,.42,1), 'tower':('c/viktor-forgacs',.5,.45,1), 'dahlia':('c/tj-holowaychuk',.5,.5,1), 'petals':('c/martin-adams',.5,.55,1),
'valley':('c/photo-of-valley',.5,.42,1), 'tulips':('c/leigh-kendell-581',.5,.45,1), 'walrus':('c/jay-ruzesky',.5,.4,1), 'teal':('c/ryan-schroeder',.5,.45,1),
'pier':('a/pier',.5,.42,1), 'lantern':('a/mr-lee',.5,.42,1), 'eclipse':('a/jake-hills-36605',.5,.45,1), 'capsule':('a/spacex-81773',.5,.5,1),
'otter':('b/oakland-zoo-otters',.5,.5,1), 'oval':('b/piazza-gae-aulenti',.5,.45,1), 'boston':('b/beacon-street-sunset',.5,.5,1)}
if __name__=='__main__':
    for n in sys.argv[1:] or P:
        f,cx,cy,k=P[n]; m=Image.open(F+f+'.jpg'); W,H=m.size
        w=min(W,H*16/9)*k; h=w*9/16; x=min(max(cx*W-w/2,0),W-w); y=min(max(cy*H-h/2,0),H-h)
        m.convert('RGB').crop((int(x),int(y),int(x+w),int(y+h))).resize((2400,1350),Image.LANCZOS).save(n+'.png',compress_level=1)
