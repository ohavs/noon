<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="assets/logo/noon-word.svg"><img src="assets/logo/noon-word-dark.svg" alt="Noon" width="300"></picture></p>

A notch for Windows, and a big desktop clock that hides behind the mountain. Written in Rust, drawn with Direct2D, no browser inside.

**[Download Noon.exe](../../releases/latest)**, open it and press Install. It needs no administrator, starts with Windows, and offers new versions in the notch.

<p align="center"><img src="docs/screenshot.png" alt="The notch open over a desktop clock that stands behind a mountain" width="720"></p>

At rest it is a line at the top edge, or nothing at all. The graphics card is only used while something is shown: point at the line, change the volume, start a song. Everything is set in its own window, one click on the tray icon.

It is young: the notch, the clock and its edit screen work; an equalizer by frequency, notifications, widgets and depth for any picture come next.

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
| `src/desk.rs`, `studio.rs` | the layer behind the desktop icons, the edit screen |
| `src/raster.rs` | shapes to pixels without a graphics card, for the line and the clock at rest |
| `src/prefs.rs` | the settings window |
| `src/games.rs`, `game.rs` | telling a game from a film; game mode, when only the tray icon stays |
| `src/setup.rs`, `card.rs`, `update.rs` | install, remove, look for a newer version |
| `tools/logo.py` | the logo, drawn from a few numbers |
| `tools/terrain.py` | the mountain pictures, drawn from nothing |

## A new version

Raise `version` in `Cargo.toml` and push to `main`. GitHub builds it, runs it on a real Windows (install, open, edit, remove) and, if that went well, publishes the release. Installed copies look there every six hours, check size and SHA-256, and offer it in the notch.

Fonts and icons: see `docs/licenses.txt`.
