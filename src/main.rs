#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(windows)]
mod aim;
#[cfg(windows)]
mod app;
#[cfg(windows)]
mod board;
#[cfg(windows)]
mod card;
#[cfg(windows)]
mod day;
#[cfg(windows)]
mod clip;
#[cfg(windows)]
mod desk;
#[cfg(windows)]
mod drop;
#[cfg(all(windows, debug_assertions))]
mod fake;
#[cfg(windows)]
mod game;
#[cfg(windows)]
mod gfx;
#[cfg(windows)]
mod easel;
#[cfg(windows)]
mod ears;
#[cfg(windows)]
mod give;
#[cfg(windows)]
mod idle;
#[cfg(windows)]
mod lens;
#[cfg(windows)]
mod light;
#[cfg(windows)]
mod listen;
#[cfg(windows)]
mod load;
mod look;
#[cfg(windows)]
mod mix;
#[cfg(windows)]
mod own;
#[cfg(windows)]
mod picture;
#[cfg(windows)]
mod paper;
#[cfg(windows)]
mod pad;
#[cfg(windows)]
mod peer;
mod pick;
#[cfg(windows)]
mod prefs;
#[cfg(windows)]
mod retouch;
#[cfg(windows)]
mod scout;
#[cfg(windows)]
mod second;
#[cfg(windows)]
mod round;
#[cfg(windows)]
mod screens;
#[cfg(windows)]
mod seek;
mod sets;
#[cfg(windows)]
mod services;
#[cfg(windows)]
mod setup;
#[cfg(windows)]
mod shot;
#[cfg(windows)]
mod shots;
#[cfg(windows)]
mod snap;
#[cfg(windows)]
mod stage;
#[cfg(windows)]
mod tools;
#[cfg(windows)]
mod read;
mod tally;
mod update;
mod used;
#[cfg(windows)]
mod view;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    if let Err(e) = app::start() { app::log(&format!("stopped: {e:?}")); app::sorry(&e) }
}
#[cfg(not(windows))]
fn main() { println!("Noon runs on Windows.") }
