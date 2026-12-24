# Backgrounds for Noon

Noon fetches one file from here when a background is chosen, and checks its size and SHA-256. A file holds the photo, its front with clean edges, and a map of where the front is (see `tools/backgrounds/pack.py` on the main branch).

All photos are in the public domain:

| From | Files |
|---|---|
| [Budgie backgrounds](https://github.com/BuddiesOfBudgie/budgie-backgrounds), CC0 1.0 | dune, wave, saturn, skyline, lake, colosseum, shrike, tea, wren |
| NASA, through [Pop!_OS wallpapers](https://github.com/pop-os/wallpapers) | earth (nasa-53884), moonrise (nasa-45068), nebula (nasa-89127) |
| Unsplash photos published as CC0, through [Pop!_OS wallpapers](https://github.com/pop-os/wallpapers) | fullmoon (Tim McCartney), mesa (Jasper van der Meij), dolomites (Benjamin Voros), jelly (NG), nightdune (Jared Evans), frames (Tony Webster), tarn (Sean Afnan) |
| Unsplash photo published as CC0, through [elementary wallpapers](https://github.com/elementary/wallpapers) | arch (Ashim D'Silva) |
| Drawn for Noon by `tools/terrain.py` | dawn, day, night |

`1/depth.bin` is not a photo. It tells Noon what is near and what is far in a picture of the user's own, and is fetched once, when the first such picture is chosen: the weights of [Depth Anything V2 Small](https://github.com/DepthAnything/Depth-Anything-V2), Copyright the Depth Anything V2 authors, under the Apache License 2.0 (see `depth-license.txt`). Changed for Noon: stored as 16-bit numbers in an order of our own.
