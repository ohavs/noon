# Backgrounds for Noon

Noon fetches one file from here when a background is chosen, and checks its size and SHA-256. A file holds the photo, its front with clean edges, and a map of where the front is (see `tools/backgrounds/pack.py` on the main branch).

These are in the public domain:

| From | Files |
|---|---|
| [Budgie backgrounds](https://github.com/BuddiesOfBudgie/budgie-backgrounds), CC0 1.0 | dune, wave, saturn, skyline, lake, colosseum, shrike, tea, wren, otter (oakland-zoo-otters), oval (piazza-gae-aulenti), boston (beacon-street-sunset) |
| NASA, through [Pop!_OS wallpapers](https://github.com/pop-os/wallpapers) | earth (nasa-53884), moonrise (nasa-45068), nebula (nasa-89127) |
| Unsplash photos published as CC0, through [Pop!_OS wallpapers](https://github.com/pop-os/wallpapers) | fullmoon (Tim McCartney), mesa (Jasper van der Meij), dolomites (Benjamin Voros), jelly (NG), nightdune (Jared Evans), frames (Tony Webster), tarn (Sean Afnan), trails (Ahmadreza Sajadi), eclipse (Jake Hills) |
| Unsplash photos published as CC0, through [elementary wallpapers](https://github.com/elementary/wallpapers) | arch (Ashim D'Silva), peaks (Luca Bravo), teal (Ryan Schroeder), tulips (Leigh Kendell), walrus (Jay Ruzesky), pier (Sunset by the Pier), lantern (Mr. Lee), capsule (SpaceX) |
| Drawn for Noon by `tools/terrain.py` | dawn, day, night |

These are under the [Unsplash licence](https://unsplash.com/license), through [elementary wallpapers](https://github.com/elementary/wallpapers). They were cropped and their front was cut out:

| Photo | File |
|---|---|
| [Viktor Forgacs](https://unsplash.com/photos/q8XSCZYh6D8) | tower |
| [TJ Holowaychuk](https://unsplash.com/photos/iGrsa9rL11o) | dahlia |
| [Martin Adams](https://unsplash.com/photos/MpTdvXlAsVE) | petals |
| [Photo of Valley, Aniket Doele](https://unsplash.com/photos/M6XC789HLe8) | valley |

`1/depth.bin` is not a photo. It tells Noon what is near and what is far in a picture of the user's own, and is fetched once, when the first such picture is chosen: the weights of [Depth Anything V2 Small](https://github.com/DepthAnything/Depth-Anything-V2), Copyright the Depth Anything V2 authors, under the Apache License 2.0 (see `depth-license.txt`). Changed for Noon: stored as 16-bit numbers in an order of our own.
