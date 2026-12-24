<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="assets/logo/noon-word.svg"><img src="assets/logo/noon-word-dark.svg" alt="Noon" width="300"></picture></p>

A notch for Windows, and a big desktop clock that hides behind the mountain, the moon or a bird on a branch. Written in Rust, drawn with Direct2D, no browser inside.

**[Download Noon.exe](../../releases/latest)**, open it and press Install. It needs no administrator, starts with Windows, and offers new versions in the notch.

<p align="center"><img src="docs/screenshot.png" alt="The notch open over a desktop clock that stands behind a mountain" width="720"></p>

At rest it is a line at the top edge, or nothing at all. The graphics card is only used while something is shown: point at the line, change the volume, start a song. Everything is set in its own window, one click on the tray icon.

26 backgrounds come with it. Click one and it is on the desktop; click its pencil and it opens in the editor. There you drag the clock, the date and your own words on the picture itself, and change the sky, the light, the mist and the moon, live and inside the limits that keep each of them beautiful. The desktop changes when you save. The wallpaper you already have can be edited the same way. Photos are fetched once, when chosen, from the `backgrounds` branch here.

<p align="center"><img src="docs/backgrounds.jpg" alt="The background editor: a live picture, its controls, the clocks and a gallery of backgrounds" width="720"></p>

Ctrl+Alt+S takes a screenshot of a part of the screen, a window or all of it. It is on the clipboard at once and appears in the notch: drag it out to anywhere, or click it and the notch opens into an editor with arrows, a pen, frames, words, numbers, a mosaic over what others should not see, and cropping. What Windows' own shortcuts take appears there too.

<p align="center"><img src="docs/shot.jpg" alt="The notch open as an editor over the desktop: a screenshot with an arrow, a frame, numbers and a mosaic" width="720"></p>

Messages of other programs come down in the notch: a click opens the program, a code in one can be copied with one button, several become one, and each program can be left out. The same goes for Bluetooth devices with their battery, the brightness (on external screens too), the microphone (Ctrl+Alt+M silences it everywhere) and who is using the camera, which also leaves a dot beside the line. What plays moves bars, a wave or dots. The mouse wheel over the notch, alone or with Ctrl, turns the volume, the brightness or the songs, as you choose. All of it sleeps until Windows says that something changed, and all of it can be turned off.

<p align="center"><img src="docs/told.jpg" alt="Four moments of the notch: a message, a code with a button that copies it, three messages as one, and who is using the camera" width="720"></p>

Three more pages, each with a switch in the settings. **Files**: drag anything to the top of the screen and it stays at hand, words and pictures from the browser too, until you drag it out again, one by one or all together; the files themselves never move. **Copied**: the last 30 copies with a search, kinds and pins; a click or Enter pastes into the window you were writing in, Ctrl+Alt+V opens it from anywhere. What a password manager marks as secret is never kept, the rest is encrypted for your user on your computer. **Sound**: a bar for each program that makes a sound, and one click between speakers and headphones.

<p align="center"><img src="docs/tools.jpg" alt="Two pages of the notch over the desktop: three files at hand, and the last copies as cards with a search" width="720"></p>

It is young: a calendar, tasks, the weather, widgets and depth for any picture come next.

## Build

```
rustup target add x86_64-pc-windows-gnu      # and mingw-w64 for the linker and windres
cargo test --lib                              # everything that does not touch Windows, on any system
cargo build --release --target x86_64-pc-windows-gnu
tools/pack.sh                                 # Noon.exe, latest.txt and the zip, in dist/out
```

## Where things are

| | |
|---|---|
| `src/model.rs`, `motion.rs`, `shape.rs` | what the notch shows, how it moves, its outline |
| `src/layout.rs`, `editor.rs`, `dates.rs` | the clock, date and texts on the desktop, magnets, Hebrew calendar |
| `src/release.rs` | versions, swapping the program file, going back when a version fails |
| `src/win.rs`, `view.rs`, `gfx.rs` | the notch window and its drawing |
| `src/desk.rs` | the layer behind the desktop icons |
| `src/scene.rs` | the 26 backgrounds: what can change in each, inside which limits, and their drawing |
| `src/picture.rs`, `easel.rs` | fetching a background and finishing it for this screen; the window that edits it |
| `src/raster.rs` | shapes to pixels without a graphics card, for the line and the clock at rest |
| `src/prefs.rs` | the settings window |
| `src/grid.rs` | where everything stands in the editor of backgrounds, for any screen |
| `src/games.rs`, `game.rs` | telling a game from a film; game mode, when only the tray icon stays |
| `src/pick.rs`, `snap.rs`, `shots.rs` | choosing a part of the screen; the picture, the clipboard and dragging it out; how these work together |
| `src/marks.rs`, `retouch.rs` | what is drawn on a screenshot; the notch open as its editor |
| `src/toast.rs`, `gear.rs`, `ears.rs` | messages, codes in them, what kind of device; the one thread that sleeps until Windows tells of any |
| `src/stash.rs`, `copies.rs`, `voices.rs` | which files, copies and programs are kept, in which order and how they are called |
| `src/tools.rs`, `view/kit.rs` | the three pages of files, copies and sound: how they work, how they look |
| `src/drop.rs`, `clip.rs`, `mix.rs` | dragging in and out; the clipboard, its encrypted list and pasting; the sound of programs and where it goes |
| `src/ics.rs`, `agenda.rs`, `tasks.rs`, `sky.rs` | reading a calendar with everything that repeats; which meeting is next; a task out of free words; the forecast |
| `src/day.rs`, `view/day.rs` | fetching these every half hour, the keys and the alerts; how the pages look |
| `src/sound.rs`, `listen.rs`, `light.rs` | sound to bars; listening to what plays, only while the bars are seen; the brightness of the screens |
| `src/setup.rs`, `card.rs`, `update.rs` | install, remove, look for a newer version |
| `tools/logo.py` | the logo, drawn from a few numbers |
| `tools/terrain.py` | the mountain pictures, drawn from nothing |
| `tools/backgrounds/pack.py`, `examples/scene.rs` | a photo with its front and a map to one file; any background to a picture, without Windows |

## A new version

Raise `version` in `Cargo.toml` and push to `main`. GitHub builds it, runs it on a real Windows (install, open, edit, remove) and, if that went well, publishes the release. Installed copies look there every six hours, check size and SHA-256, and offer it in the notch.

Fonts and icons: see `docs/licenses.txt`.
