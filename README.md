<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="assets/logo/noon-word.svg"><img src="assets/logo/noon-word-dark.svg" alt="Noon" width="300"></picture></p>

A notch for Windows, and a big desktop clock that hides behind the mountain, the moon or a bird on a branch. Written in Rust, drawn with Direct2D, no browser inside.

**[Download Noon.exe](../../releases/latest)**, open it and press Install. It needs no administrator, starts with Windows, and offers new versions in the notch.

<p align="center"><img src="docs/screenshot.png" alt="The notch open over a desktop clock that stands behind a mountain" width="720"></p>

At rest it is a line at the top edge, or nothing at all. Something is drawn only while it is shown: point at the line, change the volume, start a song. The processor does the drawing and the graphics card stays free for your games; a switch in the settings gives it the work if you want that. Everything is set in its own window, one click on the tray icon.

50 backgrounds come with it. Click one and it is on the desktop; click its pencil and it opens in the editor. There you drag the clock, the date and your own words on the picture itself, and change the sky, the light, the mist and the moon, live and inside the limits that keep each of them beautiful. The desktop changes when you save. Photos are fetched once, when chosen, from the `backgrounds` branch here.

<p align="center"><img src="docs/backgrounds.jpg" alt="The background editor: a live picture, its controls, the clocks and a gallery of backgrounds" width="720"></p>

A picture of your own works too, or the wallpaper Windows already shows: Noon finds out what is near and what is far, on your computer, and puts the clock behind it, with a slider for how deep it stands. One mountain goes through the day with the real sunrise and sunset. Every screen can have its own background, or keep what Windows shows. Keep what you made, each with its clock, colours and words, in a list of your own; and let the backgrounds change by themselves after a time you choose, all of them, only those you tick, or only your list. **Widgets** (clock, date, weather, meetings, tasks, music, a timer, batteries) stand where you put them on the desktop and take their colour from the picture behind them.

<p align="center"><img src="docs/own.jpg" alt="The editor with a picture of the user's own: a small bird on a rock stands in front of the clock" width="720"></p>

Ctrl+Alt+S takes a screenshot of a part of the screen, a window or all of it. It is on the clipboard at once and appears in the notch: drag it out to anywhere, or click it and the notch opens into an editor with arrows, a pen, frames, words, numbers, a mosaic over what others should not see, and cropping. Draw a circle, an ellipse, a rectangle, any other shape of four sides or a straight line by hand, hold still for a moment at the end, and it becomes an exact one that can be moved, stretched and made larger. What Windows' own shortcuts take appears there too.

<p align="center"><img src="docs/shot.jpg" alt="The notch open as an editor over the desktop: a screenshot with an arrow, a frame, numbers and a mosaic" width="720"></p>

Messages of other programs come down in the notch: a click opens the program, a code in one can be copied with one button, several become one, and each program can be left out. The same goes for Bluetooth devices with their battery, the brightness (on external screens too), the microphone (Ctrl+Alt+M silences it everywhere) and who is using the camera, which also leaves a dot beside the line. What plays moves bars, a wave or dots. The mouse wheel over the notch, alone or with Ctrl, turns the volume, the brightness or the songs, as you choose. All of it sleeps until Windows says that something changed, and all of it can be turned off.

<p align="center"><img src="docs/told.jpg" alt="Four moments of the notch: a message, a code with a button that copies it, three messages as one, and who is using the camera" width="720"></p>

Three more pages, each with a switch in the settings. **Files**: drag anything to the top of the screen and it stays at hand, words and pictures from the browser too, until you drag it out again, one by one or all together; the files themselves never move. **Copied**: the last 30 copies with a search, kinds and pins, a white edge around the newest picture for a moment, and a pencil on each picture that opens it in the editor; a click or Enter pastes into the window you were writing in, Ctrl+Alt+V opens it from anywhere. What a password manager marks as secret is never kept, the rest is encrypted for your user on your computer. **Sound**: a bar for each program that makes a sound, and one click between speakers and headphones.

<p align="center"><img src="docs/tools.jpg" alt="Two pages of the notch over the desktop: three files at hand, and the last copies as cards with a search" width="720"></p>

Drag a file there and press it once to look into it: pictures, PDF, sound, film, words and archives. It can become another kind of file, or go to a phone that reads a code with its camera, over your network at home and nowhere else.

And the day itself. **Calendar**: paste the secret link of a Google, Outlook or iCloud calendar and its meetings show by the month or the week, with Hebrew dates, holidays and the times of Shabbat if you want them; five minutes before a meeting begins it comes down in the notch with a button that joins the call. **Tasks**: write it as you would say it, "call the garage tomorrow at 9", in Hebrew or English, and the notch reminds you; Ctrl+Alt+T from anywhere. **Weather**: a city you choose, the coming hours and the week over a sky that looks like the one outside, and a word before the rain. The pages can be put in any order or hidden, and the first page shows the three things you want there. The links and the meetings are encrypted for your user on your computer, and nothing but the place of the city is ever sent.

<p align="center"><img src="docs/day.jpg" alt="Two pages of the notch over the desktop: a month with the meetings of today, and the weather under a night sky" width="720"></p>

Close at hand:

- **Search**, Ctrl+Alt+Space: programs, files, Windows settings, sums and units.
- **A colour from the screen**, Ctrl+Alt+C: a magnifying glass, and the colour is copied the way you write it.
- **Notes**, Ctrl+Alt+N: they save themselves, encrypted.
- **Music**: several players side by side, and a cassette for those who miss it.
- **Screen time** for each program with a word to rest, and how busy the computer is.
- **Water and expenses**: one click for a cup, "coffee 18" for the rest.
- **Teleprompter**: your words go by right under the camera, and nobody sees them in a shared screen.
- **Idle screen**: a big clock while nobody is there. Not during films and calls.

<p align="center"><img src="docs/pages.jpg" alt="Two pages of the notch: a month with Hebrew dates and the times of Shabbat, and a cassette that plays" width="720"></p>

<p align="center"><img src="docs/idle.jpg" alt="Two looks of the idle screen: a clock over a rising sun, and a clock of turning cards" width="720"></p>

Each of these has a switch in the settings, and what is off costs nothing.

**Presets**: the settings as they are now under a name, one for work and one for home. Move between them with a click, Ctrl+Alt+P, the search or the menu near the clock; the background, the clock and the widgets come along if you want. For another computer Noon makes a short code, like `NOON-4M5B-521E-K2`, to paste or to write by hand. No account and no server: everything is in the code itself.

<p align="center"><img src="docs/presets.jpg" alt="The page of the presets: one for home, one for work with the night mountain, and the code of the second one" width="560"></p>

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
| `src/scene.rs`, `scene/art.rs` | the 50 backgrounds: what can change in each, inside which limits, and their drawing; the painted ones |
| `src/picture.rs`, `easel.rs` | fetching a background and finishing it for this screen; the window that edits it |
| `src/cycle.rs`, `round.rs`, `own.rs` | when the next background comes and which; the list of kept ones; pictures of the user's own |
| `src/raster.rs` | shapes to pixels without a graphics card, for the line and the clock at rest |
| `src/prefs.rs` | the settings window |
| `src/preset.rs`, `sets.rs` | what belongs to a preset, and the code that brings one to another computer; keeping them |
| `src/grid.rs` | where everything stands in the editor of backgrounds, for any screen |
| `src/games.rs`, `game.rs` | telling a game from a film; game mode, when only the tray icon stays |
| `src/pick.rs`, `snap.rs`, `shots.rs` | choosing a part of the screen; the picture, the clipboard and dragging it out; how these work together |
| `src/marks.rs`, `forms.rs`, `retouch.rs` | what is drawn on a screenshot; what a line by hand was meant to be; the notch open as its editor |
| `src/toast.rs`, `gear.rs`, `ears.rs` | messages, codes in them, what kind of device; the one thread that sleeps until Windows tells of any |
| `src/stash.rs`, `copies.rs`, `voices.rs` | which files, copies and programs are kept, in which order and how they are called |
| `src/tools.rs`, `view/kit.rs` | the three pages of files, copies and sound: how they work, how they look |
| `src/drop.rs`, `clip.rs`, `mix.rs` | dragging in and out; the clipboard, its encrypted list and pasting; the sound of programs and where it goes |
| `src/ics.rs`, `agenda.rs`, `tasks.rs`, `sky.rs` | reading a calendar with everything that repeats; which meeting is next; a task out of free words; the forecast |
| `src/day.rs`, `view/day.rs` | fetching these every half hour, the keys and the alerts; how the pages look |
| `src/feast.rs`, `purse.rs`, `usage.rs`, `load.rs` | days of rest and when they begin; what was spent; time in front of the screen; how busy the computer is |
| `src/depth.rs`, `front.rs`, `tone.rs`, `own.rs` | what is near and far in a picture, cutting it along its edges, its colour; pictures of the user's own |
| `src/widget.rs`, `face.rs`, `paper.rs`, `board.rs` | the widgets: where they stand, what is on them, painting them, their windows |
| `src/find.rs`, `scout.rs`, `seek.rs`, `view/ask.rs` | the search: sums and names, programs and files, how it works and looks |
| `src/second.rs`, `look.rs`, `give.rs`, `share.rs` | a second, short Noon for heavy things: looking into files, changing them, handing them to a phone |
| `src/lens.rs`, `pad.rs`, `read.rs`, `players.rs` | the magnifying glass, notes, the teleprompter, the programs that play |
| `src/vigil.rs`, `idle.rs`, `screens.rs`, `sides.rs` | the idle screen; more than one screen |
| `src/sound.rs`, `listen.rs`, `light.rs` | sound to bars; listening to what plays, only while the bars are seen; the brightness of the screens |
| `src/setup.rs`, `card.rs`, `update.rs` | install, remove, look for a newer version |
| `tools/logo.py` | the logo, drawn from a few numbers |
| `tools/terrain.py` | the mountain pictures, drawn from nothing |
| `tools/backgrounds/pack.py`, `examples/scene.rs` | a photo with its front and a map to one file; any background to a picture, without Windows |

## A new version

Raise `version` in `Cargo.toml` and push to `main`. GitHub builds it, runs it on a real Windows (install, open, edit, remove) and, if that went well, publishes the release. Installed copies look there every six hours, check size and SHA-256, and offer it in the notch.

Fonts and icons: see `docs/licenses.txt`.
