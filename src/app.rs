//! Puts the parts together: settings, the notch, the desktop layer and the report.
use crate::own;
use crate::desk::{Apart, Layer, Painter, Pic, Way, clock_x};
use crate::easel::{self, Easel, Shown, State};
use crate::gfx::{CARD, Device, Need};
use crate::prefs::{self, Facts, Prefs, Want};
use crate::shots::Shots;
use crate::day::Day;
use crate::used::Used;
use crate::read::Read;
use crate::tally::{self, Tally};
use crate::seek::Seek;
use crate::round::{For, Round};
use crate::sets::{Sets, Told};
use crate::aim::Aim;
use crate::pad::Write;
use crate::peer::Peer;
use crate::tools::Tools;
use crate::win::{self, Ev, Item, Manner, Notch};
use crate::board::{Wall, Wish};
use crate::card::{self, Answer, Ask};
use crate::idle::Idle;
use crate::screens::{Sides, Style};
use noon::vigil::{AFTER, LOOKS};
use crate::game::{self, Watch};
use crate::picture::{self, Cut, Ready};
use crate::{services, setup, shot, update};
use std::path::PathBuf;
use std::sync::{Condvar, Mutex};
use noon::tone::Tone;
use noon::dates::Date;
use noon::layout::Desk;
use noon::preset::{self, Preset, Why};
use noon::model::{Hud, Order, PAGES, Page, TILES, Tiles, Tuck};
use noon::release::{Home, Start, VERSION, newer};
use noon::scene::{Look, scene};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, GetCurrentThread, NORMAL_PRIORITY_CLASS, SetPriorityClass, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

pub fn folder() -> PathBuf {
    let p = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into())).join("Noon");
    let _ = std::fs::create_dir_all(&p);
    p
}
pub fn log(s: &str) {
    use std::io::Write;
    let n = services::now();
    let p = folder().join("log.txt");
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > 200_000) { let _ = std::fs::remove_file(&p); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let _ = writeln!(f, "{:02}:{:02}:{:02}.{:03} {s}", n.h, n.m, n.s, n.ms); }
    #[cfg(debug_assertions)]
    eprintln!("{s}");
}
pub fn sorry(e: &windows::core::Error) { tell(&format!("Noon could not start.\n\n{e}")) }
fn tell(s: &str) { unsafe { MessageBoxW(None, &HSTRING::from(s), w!("Noon"), MB_OK | MB_ICONERROR); } }

/// Writes to a side file first, so a crash or a full disk never leaves half a file.
/// While another program has the file open Windows does not let it be replaced, only written to.
pub fn put(p: &std::path::Path, b: &[u8]) { let t = p.with_extension("new"); if std::fs::write(&t, b).is_ok() && std::fs::rename(&t, p).is_err() && std::fs::write(p, b).is_ok() { let _ = std::fs::remove_file(&t); } }
pub fn keep(name: &str, text: &str) { put(&folder().join(name), text.as_bytes()) }
/// The settings that wait to be written, and whether somebody is writing: a press is not to wait for a disk that is busy.
static LATER: (Mutex<(Option<String>, bool)>, Condvar) = (Mutex::new((None, false)), Condvar::new());
fn later(text: String) {
    let Ok(mut l) = LATER.0.lock() else { return };
    l.0 = Some(text);
    if std::mem::replace(&mut l.1, true) { return }
    drop(l);
    let write = || loop {
        let Ok(mut l) = LATER.0.lock() else { return };
        let Some(text) = l.0.take() else { l.1 = false; LATER.1.notify_all(); return };
        drop(l);
        keep("settings.txt", &text);
    };
    if std::thread::Builder::new().name("settings".into()).stack_size(128 << 10).spawn(write).is_err() { write() }
}
/// Until all of it is on the disk, before somebody else reads it or this ends.
fn written() { if let Ok(l) = LATER.0.lock() { let _ = LATER.1.wait_timeout_while(l, std::time::Duration::from_secs(3), |l| l.1); } }

#[derive(Clone, Copy, PartialEq)]
pub struct Settings { pub rtl: bool, pub pill: bool, pub tuck: Tuck, pub click: bool, pub volume: bool, pub lang: bool, pub caps: bool, pub num: bool, pub power: bool, pub song: bool, pub stay: u8, pub game: bool, pub desk: bool, pub pic: Pic, pub last: &'static str, pub follow: bool, pub motion: bool, pub auto: bool, pub card: bool, pub large: bool, pub sight: u8,
    /// Screenshots of Windows show in the island, there is a shortcut of our own, and each is also saved as a file.
    pub shots: bool, pub shot_key: bool, pub shot_file: bool,
    /// Backgrounds change by themselves: at all, after how many minutes, and only those of the user's own list.
    pub cycle: bool, pub every: u16, pub only: bool,
    /// A line in the editor of pictures becomes a true form when the hand rests.
    pub shapes: bool,
    /// Messages of other programs in the island, only who wrote, and without Windows' own window for them.
    pub toasts: bool, pub veil: bool, pub hush: bool,
    /// Bluetooth devices, the brightness, the microphone, who uses the camera, and the look of the bars.
    pub blue: bool, pub light: bool, pub mic: bool, pub uses: bool, pub bars: u8, pub wheels: [u8; 2],
    /// What plays as a cassette; more than one that plays, and whether one that begins stops the others.
    pub tape: bool, pub many: bool, pub alone: bool,
    /// Files at hand and whether as a list, a look into them, turning them into other kinds, and to a phone and back; what was copied and whether it is still there after Windows starts again, and the sound of each program.
    pub shelf: bool, pub list: bool, pub peek: bool, pub turn: bool, pub phone: bool, pub clips: bool, pub clips_stay: bool, pub mixer: bool,
    /// The calendar, whether by the week, and a word before a meeting; things to do, their shortcut, and reminders; the weather, and a word before rain.
    pub cal: bool, pub week: bool, pub meet: bool, pub todo: bool, pub todo_key: bool, pub mind: bool, pub sky: bool, pub wet: bool,
    /// The Hebrew calendar beside the other one, when days of rest come in and go out, and a word half an hour before.
    pub heb: bool, pub rests: bool, pub eve: bool,
    /// How long one sits in front of each program, after how many minutes to say something about a rest (none: 0), and how busy the computer is.
    pub screen: bool, pub breaks: u8, pub gauge: bool,
    /// Cups of water with how many a day, a word after two hours without one, and writing down what was spent.
    pub water: bool, pub goal: u8, pub drink: bool, pub money: bool,
    /// The search, and what it looks for: programs, files, settings of Windows, sums, what Noon does.
    pub find: bool, pub seeks: [bool; 5],
    /// A colour from the screen.
    pub hue_key: bool,
    /// Notes, and the shortcut for a new one.
    pub notes: bool, pub note_key: bool,
    /// The teleprompter, its shortcut, and that nobody sees it who sees the screen from elsewhere.
    pub prompt: bool, pub prompt_key: bool, pub unseen: bool,
    /// A big clock on the whole screen while nobody is at the computer, after which time, how it looks, and whether it wanders.
    pub wait: bool, pub wait_after: u8, pub wait_look: u8, pub wait_moves: bool,
    /// The order of the pages and which are hidden, what the first one shows, and whether the island always begins there.
    pub order: Order, pub tiles: Tiles, pub home: bool,
    /// Which screen the island is on: the one with the mouse, only the main one, or on all.
    pub screens: u8,
    /// The widgets on the desktop. What the colour of the wallpaper reaches: them and the island, only them, nothing; and whether the big clock too.
    pub wall: bool, pub hue: u8, pub hue_clock: bool,
    /// The preset that was chosen last (none: 0), whether presets are about the desktop too, and the shortcut for the next one.
    pub preset: u16, pub preset_desk: bool, pub preset_key: bool }
impl Default for Settings { fn default() -> Self { Self { rtl: true, pill: false, tuck: Tuck::Line, click: false, volume: true, lang: true, caps: true, num: true, power: true, song: true, stay: 1, game: true, desk: true, pic: Pic::Scene("dawn"), last: "dawn", follow: false, motion: false, auto: true, card: false, large: false, sight: 1, shots: true, shot_key: true, shot_file: false, shapes: true, cycle: false, every: noon::cycle::USUAL, only: false, toasts: true, veil: false, hush: false, blue: true, light: true, mic: true, uses: true, bars: 0, tape: false, many: true, alone: false, wheels: [0; 2], shelf: true, list: false, peek: true, turn: true, phone: true, clips: true, clips_stay: true, mixer: true, cal: true, week: false, meet: true, todo: true, todo_key: true, mind: true, sky: true, wet: true, heb: true, rests: true, eve: false, screen: true, breaks: 0, gauge: true, water: false, goal: 8, drink: false, money: false, find: true, seeks: [true; 5], hue_key: true, notes: true, note_key: true, prompt: false, prompt_key: true, unseen: true, screens: 0, wait: false, wait_after: 0, wait_look: 0, wait_moves: true, order: Order::default(), tiles: Tiles::default(), home: false, wall: false, hue: 0, hue_clock: false, preset: 0, preset_desk: false, preset_key: true } } }
/// The colour of Windows' own wallpaper: which picture it is of, whether to look which one shows now, and the one that is being read; and what was done with the colour last.
#[derive(Default)]
struct Dye { own: Option<Tone>, of: String, look: bool, minute: u16, asks: Option<std::sync::mpsc::Receiver<Tone>>, done: Option<(u8, bool, Option<Tone>)> }
/// How large backgrounds are shown to choose from in the large window.
const SIZES: [&str; 3] = ["small", "middle", "large"];
/// What the wheel can do over the island.
const SCREENS: [&str; 3] = ["mouse", "main", "all"];
const WHEELS: [&str; 4] = ["volume", "light", "song", "none"];
/// How the bars of the music look.
const HUES: [&str; 3] = ["all", "widgets", "none"];
const BARS: [&str; 4] = ["bars", "wave", "dots", "off"];
impl Settings {
    fn read(text: &str) -> Self {
        let (mut s, mut heb) = (Self::default(), false);
        let size = |v: &str| SIZES.iter().position(|s| *s == v).unwrap_or(0) as u8;
        for l in text.lines() {
            let Some((k, v)) = l.split_once(' ') else { continue };
            let on = v != "off";
            match k {
                "language" => s.rtl = v != "en",
                "shape" => s.pill = v == "pill",
                "rest" => s.tuck = match v { "hidden" => Tuck::Gone, "full" => Tuck::Full, _ => Tuck::Line },
                "opens" => s.click = v == "click",
                "volume" => s.volume = on,
                "keyboard" => s.lang = on,
                "caps" => s.caps = on,
                "num" => s.num = on,
                "stay" => s.stay = match v { "short" => 0, "long" => 2, _ => 1 },
                "power" => s.power = on,
                "game" => s.game = on,
                "song" => s.song = on,
                "desk" => s.desk = on,
                "into-windows" => s.follow = v == "on",
                "motion" => s.motion = v == "on",
                "updates" => s.auto = on,
                "card" => s.card = v == "on",
                "large" => s.large = v == "on",
                "shots" => s.shots = on,
                "shot-key" => s.shot_key = on,
                "shot-file" => s.shot_file = v == "on",
                "shapes" => s.shapes = on,
                "changes" => s.cycle = v == "on",
                "changes-every" => s.every = noon::cycle::every(v),
                "changes-only-mine" => s.only = v == "on",
                "messages" => s.toasts = on,
                "messages-hidden" => s.veil = v == "on",
                "messages-only-here" => s.hush = v == "on",
                "bluetooth" => s.blue = on,
                "brightness" => s.light = on,
                "microphone" => s.mic = on,
                "camera" => s.uses = on,
                "shelf" => s.shelf = on,
                "shelf-look" => s.list = v == "list",
                "peek" => s.peek = on,
                "convert" => s.turn = on,
                "phone" => s.phone = on,
                "copies" => s.clips = on,
                "copies-stay" => s.clips_stay = on,
                "program-sound" => s.mixer = on,
                "calendar" => s.cal = on,
                "calendar-look" => s.week = v == "week",
                "meetings" => s.meet = on,
                "tasks" => s.todo = on,
                "task-key" => s.todo_key = on,
                "reminders" => s.mind = on,
                "weather" => s.sky = on,
                "rain" => s.wet = on,
                "hebrew-calendar" => { s.heb = on; heb = true }
                "rest-times" => s.rests = on,
                "screen-time" => s.screen = on,
                "rest-after" => s.breaks = v.parse().ok().filter(|b| [45, 60, 90].contains(b)).unwrap_or(0),
                "load" => s.gauge = on,
                "water" => s.water = on,
                "cups" => s.goal = v.parse().ok().filter(|g| (1..=20).contains(g)).unwrap_or(8),
                "water-word" => s.drink = on,
                "expenses" => s.money = on,
                "rest-word" => s.eve = v == "on",
                "pick-colour" => s.hue_key = on,
                "notes" => s.notes = on,
                "note-key" => s.note_key = on,
                "teleprompter" => s.prompt = v == "on",
                "teleprompter-key" => s.prompt_key = on,
                "teleprompter-unseen" => s.unseen = on,
                "waiting" => s.wait = v == "on",
                "screen" => s.screens = SCREENS.iter().position(|w| *w == v).unwrap_or(0) as u8,
                "waiting-after" => s.wait_after = v.parse().ok().and_then(|m: u8| AFTER.iter().position(|a| *a == m)).unwrap_or(0) as u8,
                "waiting-look" => s.wait_look = LOOKS.iter().position(|l| *l == v).unwrap_or(0) as u8,
                "waiting-moves" => s.wait_moves = on,
                "search" => s.find = on,
                "search-in" => s.seeks = noon::find::kinds(v),
                "pages" => s.order = Order::read(v),
                "home" => s.tiles = Tiles::read(v),
                "always-home" => s.home = v == "on",
                "widgets" => s.wall = v == "on",
                "colour" => s.hue = HUES.iter().position(|h| *h == v).unwrap_or(0) as u8,
                "colour-clock" => s.hue_clock = v == "on",
                "preset" => s.preset = v.parse().unwrap_or(0),
                "preset-desk" => s.preset_desk = v == "on",
                "preset-key" => s.preset_key = on,
                "wheel" => s.wheels[0] = WHEELS.iter().position(|b| *b == v).unwrap_or(0) as u8,
                "ctrl-wheel" => s.wheels[1] = WHEELS.iter().position(|b| *b == v).unwrap_or(0) as u8,
                "music-bars" => s.bars = BARS.iter().position(|b| *b == v).unwrap_or(0) as u8,
                "music-look" => s.tape = v == "cassette",
                "players" => s.many = v == "on",
                "players-alone" => s.alone = v == "on",
                "view-large" => s.sight = size(v),
                "picture" => s.pic = match scene(v) { Some(k) => Pic::Scene(k.id), None if v == "own" => Pic::Own, None => Pic::Scene("dawn") },
                "background" => if let Some(k) = scene(v) { s.last = k.id },
                _ => {}
            }
        }
        if let Pic::Scene(id) = s.pic { s.last = id }
        // Until it is chosen, it goes with the language.
        if !heb { s.heb = s.rtl }
        s
    }
    fn text(&self) -> String {
        let on = |v| if v { "on" } else { "off" };
        let (cups, preset, every) = (self.goal.to_string(), self.preset.to_string(), self.every.to_string());
        let after = AFTER[(self.wait_after as usize).min(3)].to_string();
        let (order, tiles, seeks, breaks) = (self.order.text(), self.tiles.text(), noon::find::write(&self.seeks), if self.breaks == 0 { "off".to_string() } else { self.breaks.to_string() });
        [
            ("language", if self.rtl { "he" } else { "en" }), ("shape", if self.pill { "pill" } else { "attached" }), ("rest", match self.tuck { Tuck::Line => "line", Tuck::Gone => "hidden", Tuck::Full => "full" }), ("opens", if self.click { "click" } else { "hover" }),
            ("screen", SCREENS[(self.screens as usize).min(2)]), ("waiting", on(self.wait)), ("waiting-after", &after), ("waiting-look", LOOKS[(self.wait_look as usize).min(2)]), ("waiting-moves", on(self.wait_moves)),
            ("wheel", WHEELS[self.wheels[0].min(3) as usize]), ("ctrl-wheel", WHEELS[self.wheels[1].min(3) as usize]),
            ("messages", on(self.toasts)), ("messages-hidden", on(self.veil)), ("messages-only-here", on(self.hush)), ("music-look", if self.tape { "cassette" } else { "cover" }), ("players", on(self.many)), ("players-alone", on(self.alone)), ("bluetooth", on(self.blue)), ("brightness", on(self.light)), ("microphone", on(self.mic)), ("camera", on(self.uses)), ("shelf", on(self.shelf)), ("shelf-look", if self.list { "list" } else { "cards" }), ("peek", on(self.peek)), ("convert", on(self.turn)), ("phone", on(self.phone)), ("copies", on(self.clips)), ("copies-stay", on(self.clips_stay)), ("program-sound", on(self.mixer)), ("calendar", on(self.cal)), ("calendar-look", if self.week { "week" } else { "month" }), ("meetings", on(self.meet)), ("tasks", on(self.todo)), ("task-key", on(self.todo_key)), ("reminders", on(self.mind)), ("weather", on(self.sky)), ("rain", on(self.wet)), ("hebrew-calendar", on(self.heb)), ("rest-times", on(self.rests)), ("rest-word", on(self.eve)), ("screen-time", on(self.screen)), ("rest-after", &breaks), ("load", on(self.gauge)), ("water", on(self.water)), ("cups", &cups), ("water-word", on(self.drink)), ("expenses", on(self.money)), ("search", on(self.find)), ("search-in", &seeks), ("pick-colour", on(self.hue_key)), ("notes", on(self.notes)), ("note-key", on(self.note_key)), ("teleprompter", on(self.prompt)), ("teleprompter-key", on(self.prompt_key)), ("teleprompter-unseen", on(self.unseen)), ("pages", &order), ("home", &tiles), ("always-home", on(self.home)), ("music-bars", BARS[self.bars.min(3) as usize]),
            ("volume", on(self.volume)), ("keyboard", on(self.lang)), ("caps", on(self.caps)), ("num", on(self.num)), ("stay", ["short", "usual", "long"][self.stay as usize]), ("power", on(self.power)), ("song", on(self.song)), ("game", on(self.game)),
            ("widgets", on(self.wall)), ("colour", HUES[self.hue as usize]), ("colour-clock", on(self.hue_clock)), ("desk", on(self.desk)), ("picture", match self.pic { Pic::Scene(id) => id, Pic::Own => "own" }), ("background", self.last), ("into-windows", on(self.follow)), ("motion", on(self.motion)), ("updates", on(self.auto)), ("card", on(self.card)), ("large", on(self.large)), ("view-large", SIZES[self.sight.min(2) as usize]), ("shots", on(self.shots)), ("shot-key", on(self.shot_key)), ("shot-file", on(self.shot_file)), ("shapes", on(self.shapes)), ("changes", on(self.cycle)), ("changes-every", &every), ("changes-only-mine", on(self.only)),
            ("preset", &preset), ("preset-desk", on(self.preset_desk)), ("preset-key", on(self.preset_key)),
        ].iter().map(|(k, v)| format!("{k} {v}\n")).collect()
    }
    fn write(&self) { later(self.text()) }
    fn manner(&self) -> Manner { Manner { rtl: self.rtl, pill: self.pill, tuck: self.tuck, by_click: self.click, volume: self.volume, lang: self.lang, caps: self.caps, num: self.num, power: self.power, song: self.song, stay: [0.65, 1.0, 1.9][self.stay as usize], toasts: self.toasts, veil: self.veil, blue: self.blue, light: self.light, mic: self.mic, uses: self.uses, look: self.bars, tape: self.tape, many: self.many, alone: self.alone, wheels: self.wheels, pages: PAGES.iter().chain([&Page::Find]).filter(|p| self.there(**p)).fold(0, |n, p| n | 1 << *p as u32), tools: [self.shelf, self.clips, self.mixer], list: self.list, phone: self.shelf && self.phone, task_key: self.todo_key, keys: [self.hue_key, self.notes && self.note_key, self.prompt && self.prompt_key, false], order: self.order, tiles: self.tiles, home: self.home, screens: self.screens, around: false } }
    /// The switch of a page that can be left out.
    /// Whether a page is wanted at all.
    pub fn there(&self, p: Page) -> bool { match p { Page::Shelf => self.shelf, Page::Clips => self.clips, Page::Sound => self.mixer, Page::Cal => self.cal, Page::Todo => self.todo, Page::Sky => self.sky, Page::Notes => self.notes, Page::Read => self.prompt, Page::Find => self.find, Page::Used => self.screen || self.gauge, Page::Tally => self.water || self.money, _ => true } }
    fn page(&mut self, p: Page) -> Option<&mut bool> { Some(match p { Page::Shelf => &mut self.shelf, Page::Clips => &mut self.clips, Page::Sound => &mut self.mixer, Page::Cal => &mut self.cal, Page::Todo => &mut self.todo, Page::Notes => &mut self.notes, Page::Read => &mut self.prompt, Page::Sky => &mut self.sky, Page::Used if !self.gauge => &mut self.screen, _ => return None }) }
}

/// Which Windows this is, by the number of its build.
pub fn build() -> u32 { reg(w!("CurrentBuildNumber")).parse().unwrap_or(0) }
fn reg(name: PCWSTR) -> String {
    let mut b = [0u16; 128];
    let mut n = 256u32;
    unsafe {
        let key = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
        if RegGetValueW(HKEY_LOCAL_MACHINE, key, name, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n)).is_ok() { return String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]) }
        let mut d = 0u32;
        n = 4;
        if RegGetValueW(HKEY_LOCAL_MACHINE, key, name, RRF_RT_REG_DWORD, None, Some((&mut d as *mut u32).cast()), Some(&mut n)).is_ok() { return d.to_string() }
    }
    "?".into()
}

struct App {
    set: Settings, doc: Desk, look: Look, layer: Option<Layer>, tried: Vec<(Way, String)>, minute: (u16, u16), plain: bool, frames: Vec<f32>, prefs: Option<Prefs>,
    key: (i32, i32, u32, String), here: Option<Home>, ask: Option<std::sync::mpsc::Sender<()>>, leaving: bool,
    /// The programs that send messages, how to learn who they are, and whether Windows' own window for them is off now.
    writers: Vec<(String, String)>, find: Option<std::sync::mpsc::Receiver<Vec<(String, String)>>>, hushing: bool, /// Who tells was looked for since that is on.
    sought: bool,
    /// The background editor, and screenshots.
    easel: Option<Easel>, shots: Shots, tools: Tools, day: Day, used: Used, tally: Tally,
    /// Until when a second click deletes the expenses, and whether they were just put in a file.
    sure: f64, saved: f64, seek: Seek, aim: Aim, pad: Write, read: Read, peer: Peer, wall: Wall, dye: Dye, idle: Idle, sides: Sides, sets: Sets, round: Round, /// The screen the settings are about; 0 is the main one.
    aimed: u32, seen: Vec<crate::screens::Screen>, /// The presets as the settings show them, while that page is open.
    shown: prefs::Sets,
    /// Why the link that was pasted is of no use.
    why: Option<&'static str>,
    /// A background being fetched and drawn aside, when to try again after it failed, and what the layer was made from.
    job: Option<std::sync::mpsc::Receiver<std::result::Result<(), String>>>, retry: Option<f64>, shows: Option<(Pic, Look, bool)>, redone: bool,
    /// Windows' own wallpaper with the clock in it, while that is wanted: what it is, a new one that is being made and since when, and a wallpaper that could not be used.
    into: Option<&'static noon::scene::Scene>, making: Option<(std::sync::mpsc::Receiver<own::Step>, String)>, began: f64, cannot: String,
    /// Watching for games, what is remembered of them, and when to make way for one.
    watch: Watch, games: noon::games::Notes, bye: Option<(f64, u32)>,
    /// Memory while everything rests, and when it was last looked at.
    rest: Option<(usize, usize)>, looked: f64, lost: f64,
}
impl App {
    /// How the island behaves, and what the widgets need of it.
    fn manner(&self) -> Manner {
        let mut m = Manner { around: self.wall.shows(self.set.wall, noon::widget::Kind::Power), ..self.set.manner() };
        // Without a preset the shortcut stays free for others.
        m.keys[3] = self.set.preset_key && self.sets.any;
        m
    }
    /// Brings the widgets up to date with the settings.
    fn widgets(&mut self, n: &mut Notch) {
        self.wall.set(self.set.wall, self.set.rtl, n.m.calm, n.now());
        let m = self.manner();
        if m != n.manner() { n.behave(m) }
    }
    /// What the desktop layer depends on. Windows reports many changes; only these matter.
    fn key(&self) -> (i32, i32, u32, String) { unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN), windows::Win32::UI::HiDpi::GetDpiForSystem(), if self.set.pic == Pic::Own { own::shown() } else { String::new() }) } }
    /// The letters as they are now: on one background their colour goes with the hour.
    fn worn(&self) -> Desk { self.pic().scene().map_or_else(|| self.doc.clone(), |s| s.worn(&self.look, &self.doc)) }
    fn screen() -> ((f32, f32), f32) { unsafe { ((GetSystemMetrics(SM_CXSCREEN) as f32 / if crate::screens::halves() { 2.0 } else { 1.0 }, GetSystemMetrics(SM_CYSCREEN) as f32), windows::Win32::UI::HiDpi::GetDpiForSystem() as f32 / 96.0) } }
    fn today() -> ((u16, u16), Date) { let n = services::now(); ((n.h, n.m), Date { y: n.y, m: n.mo as u32, d: n.d as u32 }) }
    fn painter(&self) -> Result<Painter> {
        let ((w, h), unit) = Self::screen();
        let dev = Device::new(Need::All)?;
        let scene = Apart::load(&dev.pics, self.pic(), &self.look, &self.doc, ((w.max(h) * 1.05) as u32).max(1600))?;
        let mut p = Painter::new(dev, scene, (w, h), unit, self.worn(), self.set.rtl)?;
        (p.time, p.date) = Self::today();
        if self.set.hue < 2 && self.set.hue_clock { let t = p.hue; p.tint = Some(crate::desk::dyed(&t)) }
        Ok(p)
    }
    /// The editor closes by itself: a game starts or Noon ends. Work in it that was not saved yet is not lost.
    fn rescue(&mut self, now: f64) { if self.easel.as_ref().is_some_and(Easel::edited) { self.commit(now) } }
    /// What is really on the desktop.
    fn pic(&self) -> Pic { match self.into { Some(s) if self.set.pic == Pic::Own && self.set.follow => Pic::Scene(s.id), _ => self.set.pic } }
    /// The wallpaper of Windows with the clock in it, when there is one of the wallpaper that shows now.
    fn deep(&self) -> Option<&'static noon::scene::Scene> { own::followed().filter(|f| self.into.is_some_and(|i| i.id == f.0.id) || f.1 == own::shown()).map(|f| f.0) }
    fn turn(&mut self, pic: Pic) {
        if pic == self.set.pic { return }
        self.set.pic = pic;
        self.into = if pic == Pic::Own && self.set.follow { self.into = None; self.deep() } else { None };
        (self.look, self.doc) = picture::read(self.pic().any(), &self.doc);
        match pic { Pic::Scene(id) => self.set.last = id, Pic::Own => picture::forget(0) }
    }
    fn stands(&self) -> (Pic, Look, bool) { (self.pic(), self.look, self.pic().scene().is_some_and(|s| s.moon_first(&self.look, clock_x(&self.doc)))) }
    /// Brings the desktop up to date: only the letters when the picture is still the same.
    fn show(&mut self, now: f64) {
        if self.shows != Some(self.stands()) { return self.layer(now) }
        let doc = self.worn();
        match &mut self.layer { Some(l) => { l.plan().doc = doc; if let Err(e) = l.refresh() { log(&format!("desktop: {e:?}")) } } None => self.layer(now) }
    }
    /// Fetches and draws a background aside. The desktop stays as it is until that is done.
    fn prepare(&mut self, still: Option<Cut>) {
        if let (Some(s), None) = (self.pic().scene(), &self.job) { self.job = Some(picture::prepare(s, self.look, clock_x(&self.doc), still, 0)) }
    }
    /// The other screens, as soon as the main one is done. `anew`: Windows lost their pictures.
    fn sides(&mut self, now: f64, anew: bool) {
        if self.job.is_some() { return }
        let style = self.style();
        if let Some(m) = self.sides.show(now, &style, anew, &self.doc) { self.sides.making = Some(m.on); self.job = Some(picture::prepare(m.scene, m.look, m.clock_x, Some(m.cut), m.on)) }
    }
    fn style(&self) -> Style { let (time, date) = Self::today(); Style { he: self.set.rtl, dye: self.set.hue < 2 && self.set.hue_clock, time, date } }
    /// Looks whether that is done. Returns when to look again.
    fn job(&mut self, n: &mut Notch, now: f64) -> Option<f64> {
        use std::sync::mpsc::TryRecvError;
        match self.job.as_ref()?.try_recv() {
            Err(TryRecvError::Empty) => return Some(0.03),
            Ok(Ok(())) => { self.job = None; if self.sides.making.is_none() { self.round.alone = false } if self.sides.making.take().is_some() { self.sides(now, false) } else { self.layer(now) } if self.easel.is_none() { n.tidy() } }
            e if self.sides.making.take().is_some() => { log(&format!("background of another screen: {}", match e { Ok(Err(e)) => e, _ => "stopped".into() })); (self.job, self.sides.later) = (None, Some(now + 60.0)) }
            // Nobody waits for this very one: another that is here already will do.
            e if std::mem::take(&mut self.round.alone) => { log(&format!("background: {}", match e { Ok(Err(e)) => e, _ => "stopped".into() })); self.job = None; if !self.change(n, true) { self.retry = Some(now + 60.0) } }
            e => { log(&format!("background: {}", match e { Ok(Err(e)) => e, _ => "stopped".into() })); (self.job, self.retry) = (None, Some(now + 60.0)) }
        }
        None
    }
    /// Another background, without anybody asking for it now. `here`: one that is on this computer already.
    fn change(&mut self, n: &mut Notch, here: bool) -> bool {
        let (was, old) = (self.set, self.pic());
        let Some(new) = self.round.next(old, was.only, here) else { return false };
        // The other screens go along: with the same one where it was the same, and each with its own where it was not. One that shows the wallpaper of Windows keeps it.
        for (on, p) in self.sides.want.clone() {
            if p.scene().is_none() { continue }
            let to = if p == old { Some(new) } else { self.round.next(p, was.only, here) };
            if let Some(t) = to { self.sides.choose(on, Some(Pic::Scene(t))) }
        }
        self.turn(Pic::Scene(new));
        log("another background, by itself");
        self.settled(n, was, false);
        // What cannot be fetched is not tried again and again.
        self.round.alone = !here;
        true
    }
    /// The user's list: does what is in line, and tells who asked. Returns when to look again.
    fn round(&mut self, n: &mut Notch, now: f64) -> Option<f64> {
        for t in [&mut self.round.asks, &mut self.round.new] { if t.is_some_and(|t| now > t.1) { *t = None } }
        if !self.round.works() { return None }
        let Some((why, of, r)) = self.round.run() else { return Some(0.04) };
        match &r {
            Ok(s) => { log("the list of the user has one more, or one as it is now"); if let Some(p) = &mut self.prefs { p.fresh(s.id) } if why == For::Settings { self.round.new = Some((of.id, now + 2.5)) } }
            Err(e) => {
                log(&format!("the list of the user: {e}"));
                if why == For::Settings { let he = self.set.rtl; n.say("bookmark", if e.contains("enough") { if he { format!("ברשימה שלך כבר {} רקעים", own::LONG) } else { format!("Your list is full: {} backgrounds", own::LONG) } } else if he { "לא נשמר ברשימה. ננסה שוב?".into() } else { "Not saved to your list. Try again?".into() }) }
            }
        }
        if why == For::Editor && let Some(e) = &mut self.easel && let Err(e) = e.listed(r) { log(&format!("backgrounds: {e:?}")) }
        if self.easel.is_none() { n.tidy() }
        Some(0.0)
    }
    /// Takes one off the list for good. What is on the desktop does not vanish: what it was made of comes in its place.
    fn unkeep(&mut self, n: &mut Notch, s: &'static noon::scene::Scene) {
        let was = self.set;
        let base = Pic::Scene(noon::scene::SCENES.iter().find(|b| b.id == s.photo()).unwrap_or(&noon::scene::SCENES[0]).id);
        if self.set.last == s.id { self.set.last = base.any().id }
        if self.set.pic == Pic::Scene(s.id) { self.turn(base) }
        for (on, _) in self.sides.want.clone().into_iter().filter(|w| w.1 == Pic::Scene(s.id)) { self.sides.choose(on, Some(base)) }
        own::drop(s.id);
        self.round.cycle.lost(s.id);
        self.round.write();
        let now = n.now();
        if self.set == was { self.sides(now, false) } else { self.settled(n, was, false) }
    }
    /// Puts what the background editor shows on the desktop, and keeps what was done there to other backgrounds.
    fn commit(&mut self, now: f64) {
        let Some(e) = &mut self.easel else { return };
        let soon = e.asked();
        let (State { scene: s, look, doc }, others) = e.save();
        for o in others { picture::write(o.scene, &o.look, &o.doc); if o.scene.is_kept() { self.round.ask(For::Changed, o, self.set.rtl) } }
        if s.is_kept() { self.round.ask(For::Changed, State { scene: s, look, doc: doc.clone() }, self.set.rtl) }
        if self.aimed != 0 {
            picture::write(s, &look, &doc);
            self.sides.choose(self.aimed, Some(Pic::of(s)));
            // The same picture may be on the main screen too.
            if self.pic().any().id == s.id { (self.look, self.doc) = (look, doc); self.show(now) }
            return self.sides(now, false);
        }
        let was = self.set;
        // The wallpaper of Windows, with the clock on it or in it; or another background.
        let deep = own::followed().map(|f| f.0).filter(|f| f.id == s.id);
        if s.is_windows() || deep.is_some() {
            (self.set.pic, self.set.follow, self.into) = (Pic::Own, deep.is_some() || soon, deep);
            (self.cannot, self.began) = (String::new(), 0.0);
            if deep.is_none() { picture::forget(0) }
        } else { (self.set.pic, self.set.last, self.into) = (Pic::Scene(s.id), s.id, None) }
        (self.set.desk, self.look, self.doc) = (true, look, doc);
        picture::write(s, &self.look, &self.doc);
        if self.set != was { self.set.write() }
        self.show(now);
    }
    /// The editor, with one background in it, or the one on the desktop. It takes the place of the settings.
    fn edit(&mut self, n: &mut Notch, pic: Option<Pic>) {
        if let Some(e) = &self.easel { return e.front() }
        if pic.is_none() { self.aimed = 0 }
        let now = n.now();
        n.m.close(now);
        let ((screen, unit), (time, date)) = (Self::screen(), Self::today());
        let pic = pic.unwrap_or(self.set.pic);
        let deep = self.deep().filter(|_| self.aimed == 0);
        let s = if self.set.pic == pic { self.pic().any() } else if pic == Pic::Own && self.set.follow && let Some(d) = deep { d } else { pic.any() };
        let (look, doc) = if self.set.pic == pic { (self.look, self.doc.clone()) } else { picture::read(s, &self.doc) };
        let dye = self.set.hue < 2 && self.set.hue_clock;
        // It is seen before the settings go, so that the desktop does not flash up between them.
        match Easel::open(self.set.rtl, self.plain, State { scene: s, look, doc }, deep, screen, unit, time, date).and_then(|mut e| { e.dye = dye; e.run().map(|_| e) }) { Ok(e) => (self.easel, self.prefs) = (Some(e), None), Err(e) => log(&format!("backgrounds: {e:?}")) }
    }
    /// Lets the background editor work, and does what was asked for there.
    fn easel(&mut self, n: &mut Notch, now: f64) -> Option<f64> {
        let e = self.easel.as_mut()?;
        let (asks, again) = match e.run() { Ok(r) => r, Err(e) => { log(&format!("backgrounds: {e:?}")); if self.easel.as_ref().is_some_and(Easel::edited) { self.commit(now) } self.easel = None; return None } };
        let asked = !asks.is_empty();
        // The desktop may still be waiting for the same photo.
        if e.came() && self.retry.is_some() { self.layer(now) }
        for a in asks {
            match a {
                easel::Ask::Save => self.commit(now),
                easel::Ask::Deepen => if self.making.is_none() { self.making = Some((own::add(own::Take::Follow), own::shown())) },
                easel::Ask::Keep => { let st = self.easel.as_ref()?.state().clone(); self.round.ask(For::Editor, st, self.set.rtl) }
                easel::Ask::Drop(s) if s.is_kept() => { self.unkeep(n, s); if let Err(e) = self.easel.as_mut()?.gone(s) { log(&format!("backgrounds: {e:?}")) } }
                easel::Ask::Drop(s) => {
                    // What is on the desktop does not vanish: the first background comes in its place.
                    if self.set.last == s.id { self.set.last = noon::scene::SCENES[0].id }
                    if self.set.pic == Pic::Scene(s.id) { self.turn(Pic::Scene(noon::scene::SCENES[0].id)); }
                    self.set.write();
                    own::drop(s.id);
                    self.sides.lost(s.id);
                    self.round.cycle.lost(s.id);
                    self.round.write();
                    self.sides(now, false);
                    if let Err(e) = self.easel.as_mut()?.gone(s) { log(&format!("backgrounds: {e:?}")) }
                    if self.set.desk { self.show(now) }
                }
                // Always back to where the backgrounds are.
                easel::Ask::Back => {
                    self.settings(Some(prefs::DESK));
                    let f = self.facts(n);
                    if let Some(p) = &mut self.prefs { let _ = p.run(&f); }
                    self.easel = None;
                    n.tidy();
                    return Some(0.0);
                }
            }
        }
        let side = (self.aimed != 0).then(|| self.sides.pic(self.aimed));
        let now = side.map_or(self.pic(), |p| p.unwrap_or(self.set.pic));
        let there = side.map_or(self.set.desk, |p| p.is_some());
        let e = self.easel.as_mut()?;
        e.tell(if there && now.any().id == e.state().scene.id { if self.job.is_some() || self.retry.is_some() { Shown::Soon } else { Shown::Yes } } else { Shown::No });
        // What was asked for is seen at once.
        Some(if asked { 0.0 } else { again })
    }
    /// Puts the clock into Windows' own wallpaper, when that is wanted, and again whenever Windows shows another one.
    fn into(&mut self, now: f64) {
        if !(self.set.follow && self.set.pic == Pic::Own) { self.into = None; return }
        let of = own::shown();
        if of == self.cannot || self.making.is_some() { return }
        if own::followed().is_some_and(|f| f.1 == of) { return }
        // Pictures that change all the time are not worth the work: once in five minutes is enough.
        if self.began > 0.0 && now < self.began + 300.0 { self.retry = Some(self.began + 300.0); return }
        self.began = now;
        self.making = Some((own::add(own::Take::Follow), of));
    }
    /// Looks how far that is. Returns when to look again.
    fn made(&mut self, n: &mut Notch, now: f64) -> Option<f64> {
        let (rx, of) = self.making.as_ref()?;
        let of = of.clone();
        let step = loop { match rx.try_recv() { Ok(s @ (own::Step::Choosing | own::Step::Fetching(_) | own::Step::Looking)) => if let Some(e) = &mut self.easel { e.step(s) } Ok(s) => break s, Err(std::sync::mpsc::TryRecvError::Empty) => return Some(0.5), Err(_) => break own::Step::Nothing } };
        self.making = None;
        if let own::Step::Done(s) = step {
            let old = own::followed();
            own::follow(s, &of);
            // How the clock looks goes on; where it stands belongs to the picture.
            let (mut look, mut doc) = picture::read(s, &self.doc);
            if self.into.is_some() {
                (look.haze, look.warm, look.light) = (self.look.haze, self.look.warm, self.look.light);
                for e in doc.els.iter_mut().filter(|e| e.kind != noon::layout::Kind::Text) { if let Some(w) = self.doc.els.iter().find(|w| w.kind == e.kind) { (e.font, e.on, e.format) = (w.font, w.on, w.format) } }
            }
            picture::write(s, &look, &doc);
            let wanted = self.set.follow && self.set.pic == Pic::Own;
            if wanted { (self.into, self.look, self.doc) = (Some(s), look, doc) }
            if let Some(e) = &mut self.easel && let Err(e) = e.deepened(Some(s)) { log(&format!("backgrounds: {e:?}")) }
            if let Some((o, _)) = old && o.id != s.id { own::drop(o.id) }
        } else {
            if self.into.take().is_some() { (self.look, self.doc) = picture::read(self.set.pic.any(), &self.doc) }
            self.cannot = of;
            if let Some(e) = &mut self.easel && let Err(e) = e.deepened(None) { log(&format!("backgrounds: {e:?}")) }
        }
        if self.set.desk { self.layer(now) }
        if self.easel.is_none() { n.tidy() }
        None
    }
    fn layer(&mut self, now: f64) { self.main_layer(now); self.sides(now, false) }
    fn main_layer(&mut self, now: f64) {
        self.key = self.key();
        self.retry = None;
        if !self.set.desk { self.layer = None; return }
        self.into(now);
        if self.pic().scene().is_some_and(|s| s.hours()) { self.look.day = crate::day::light(self.set.rtl, None) }
        // At the start of Windows its desktop may not be there yet. It tells us when it is.
        if crate::desk::find_place().is_none() { log("no desktop yet"); self.layer = None; return }
        let ((size, unit), (time, date)) = (Self::screen(), Self::today());
        // Ways that already failed here are not tried again.
        for way in if self.set.motion { [Way::Moving, Way::Still] } else { [Way::Still, Way::Moving] } {
            if self.tried.iter().any(|t| t.0 == way) { continue }
            // One of our backgrounds has to be finished first. Until then what is there stays.
            let mut ready = None;
            if let Some(s) = self.pic().scene() {
                let cut = Cut::of(&Cut::frame(s, size));
                if way == Way::Moving { if !picture::ready(s, &self.look) { return self.prepare(None) } }
                else if let Some(r) = Ready::find(&picture::key(s, &self.look, &cut, clock_x(&self.doc)), &cut, 0) { ready = Some((s, self.look, r)) } else { return self.prepare(Some(cut)) }
            }
            let made = match way {
                Way::Moving => self.painter().and_then(|p| Layer::moving(p, now)),
                Way::Still => Layer::still(ready, (POINT::default(), size), unit, self.worn(), self.set.rtl, time, date, (self.set.hue < 2 && self.set.hue_clock, self.dye.own), now),
            };
            match made {
                Ok(l) => {
                    log(&format!("desktop layer: {way:?}"));
                    if let Some(old) = self.layer.take() { old.leave(&l) }
                    (self.layer, self.minute, self.shows, self.redone) = (Some(l), time, Some(self.stands()), false);
                    return;
                }
                // A finished picture that cannot be read says nothing about the way: draw it once more.
                Err(e) if way == Way::Still && self.pic() != Pic::Own && !self.redone => { log(&format!("desktop layer: {e:?}; drawing the picture again")); self.redone = true; picture::forget(0); return self.layer(now) }
                Err(e) => { log(&format!("desktop layer {way:?} failed: {e:?}")); self.tried.push((way, format!("error {e:?}"))) }
            }
        }
        self.layer = None;
    }
    fn report(&self, n: &Notch) {
        let mut s = format!("Noon {VERSION}, installed: {}\nThis file holds only technical facts about Windows. No names, files or pictures.\n\n", if self.here.is_some() { "yes" } else { "no" });
        s += &format!("Windows: {} {} build {}.{}\n", reg(w!("ProductName")), reg(w!("DisplayVersion")), reg(w!("CurrentBuildNumber")), reg(w!("UBR")));
        s += &format!("Graphics: {}\nScreen: {}x{}, scale {}\n", if n.card.is_empty() { "not used yet" } else { &n.card }, unsafe { GetSystemMetrics(SM_CXSCREEN) }, unsafe { GetSystemMetrics(SM_CYSCREEN) }, n.scale());
        s += &format!("Notch: {}\nBackground: {}\n", n.how(), self.pic().scene().map_or("the user's own", |s| s.id));
        let (now, all) = services::memory();
        let mb = |b: usize| b as f64 / 1048576.0;
        if let Some((r, a)) = self.rest { s += &format!("Memory at rest: {:.1} MB, with what Windows put aside {:.1} MB\n", mb(r), mb(a)) }
        s += &format!("Memory now: {:.1} MB, with what Windows put aside {:.1} MB\n", mb(now), mb(all));
        let drivers = services::drivers();
        s += &format!("Drawing with the graphics card: {}, drivers loaded: {}\n", self.set.card, if drivers.is_empty() { "none".into() } else { drivers.join(", ") });
        for (what, all) in [("Motion", &self.frames), ("Drawing", &n.drew)] {
            let mut f = all.clone();
            f.sort_by(f32::total_cmp);
            let at = |p: f32| f[((f.len() - 1) as f32 * p) as usize];
            if !f.is_empty() { s += &format!("{what}: {} frames, usual {:.1} ms, slowest tenth {:.1} ms, slowest 1% {:.1} ms\n", f.len(), at(0.5), at(0.9), at(0.99)) }
        }
        for (what, first, worst) in prefs::SLOW.lock().unwrap().iter() { s += &format!("Slow in the settings: {what}, seen after {first} ms, then still for {worst} ms\n") }
        match &self.layer {
            Some(l) => {
                s += &format!("Desktop layer: {:?}, raised {}, seen on screen: {}\n", l.way, l.place.raised, l.verdict.map_or("not known yet (a window covers the desktop)".into(), |v| format!("{:.0}%", v * 100.0)));
                for t in &self.tried { s += &format!("Tried before: {:?}: {}\n", t.0, t.1) }
                s += &format!("\nDesktop windows:\n{}", l.place.tree);
            }
            None => { s += if self.set.desk { "Desktop layer: none\n" } else { "Desktop layer: turned off\n" }; for t in &self.tried { s += &format!("Tried: {:?}: {}\n", t.0, t.1) } }
        }
        if let Some(b) = self.games.took { s += &format!("\nMemory in game mode: {:.1} MB\n", mb(b)) }
        keep("report.txt", &s);
    }
    /// Makes room for the version that waits. True when this one should end now.
    fn update(&mut self, n: &mut Notch) -> bool {
        let Some(h) = &self.here else { return false };
        let new = n.d.update.clone().unwrap_or_default();
        match h.update() {
            Ok(()) if setup::launch(&["--wait", "--updated"]) => { log("updating"); self.leaving = true; true }
            r => {
                // Swapped but it cannot even be started: undo.
                if r.is_ok() { h.back(&new); }
                log(&format!("update did not start: {r:?}"));
                n.d.update = None;
                n.say("globe", if self.set.rtl { "העדכון לא הצליח. ננסה שוב." } else { "The update failed. Will try again." }.into());
                false
            }
        }
    }
    /// Game mode: says so, and a moment later all of this ends but the tray icon. `pid` is the game that asked for it, or 0.
    fn play(&mut self, n: &mut Notch, pid: u32) {
        if self.bye.is_some() { return }
        self.rescue(n.now());
        self.shots.rescue(n);
        (self.prefs, self.easel) = (None, None);
        n.game(true);
        self.bye = Some((n.now() + noon::model::GAME_SAYS + 0.5, pid));
    }
    fn away(&mut self, n: &mut Notch, pid: u32) -> bool {
        let mut a = vec!["--wait".to_string(), "--game".into(), pid.to_string()];
        if n.d.timer.active() { a.extend(["--timer".into(), game::timer_text(&n.d.timer)]) }
        let set = self.set;
        self.used.leave(n, &set);
        self.leaving = setup::again(&a);
        if !self.leaving { n.d.kit.used.usage.gone = None }
        if self.leaving && let Some(h) = &self.here { h.settled() }
        self.leaving
    }
    /// The right click on the tray icon: only the way in and the way out.
    fn menu(&mut self, n: &mut Notch) {
        let t = |a: &'static str, b: &'static str| if self.set.rtl { a } else { b };
        let (on, all) = (self.set.preset, if self.sets.any { self.sets.shelf().all.iter().map(|p| (p.id, p.name.clone())).collect::<Vec<_>>() } else { vec![] });
        if self.prefs.is_none() { self.sets.rest() }
        let ready = n.d.update.as_ref().map(|v| if self.set.rtl { format!("עדכן עכשיו לגרסה {v}") } else { format!("Update now to {v}") });
        let mut items = vec![Item::Do(1, t("הגדרות", "Settings")), Item::Do(4, t("מצב משחק", "Game mode")), Item::Line, Item::Do(2, t("יציאה", "Quit"))];
        if !all.is_empty() { items.insert(0, Item::Line) }
        for (id, name) in all.iter().rev() { items.insert(0, Item::Mark(100 + *id as usize, name, *id == on)) }
        if let Some(r) = &ready { items.insert(0, Item::Do(3, r)) }
        match win::menu(n.feel(), &items, self.set.rtl) { i if i > 100 => win::note(Ev::Preset((i - 100) as u16)), 1 => win::note(Ev::Settings), 2 => win::note(Ev::Quit), 3 => win::note(Ev::Update), 4 => self.play(n, 0), _ => {} }
    }
    fn facts(&self, n: &Notch) -> Facts {
        // All that is ours, also what Windows put aside: the strict number. Whole tenths, so the window is drawn again only when a number on it really changes.
        let round = |b: usize| b / 104_857 * 104_857;
        let ring = if self.prefs.as_ref().is_some_and(|p| p.page() == prefs::DESK) {
            let (r, many) = (&self.round, if self.set.cycle { self.round.many(self.set.only) } else { 0 });
            prefs::Ring { cycle: r.cycle.clone(), mine: r.mine, next: if self.set.cycle && self.set.desk && many > 1 { r.when(self.set.every, self.set.rtl) } else { String::new() }, many, busy: r.busy(), new: r.new.map(|n| n.0), asks: r.asks.map(|a| a.0) }
        } else { Default::default() };
        Facts { ring, sets: self.shown.clone(), screens: self.seen.iter().map(|s| (s.id, s.name.0.clone(), s.name.1.clone())).collect(), there: if self.aimed == 0 { Some(self.set.pic).filter(|_| self.set.desk) } else { self.sides.pic(self.aimed) }, aimed: self.aimed, coming: self.sides.busy(), every: self.set.desk && self.seen.iter().all(|s| s.id == 0 || self.sides.pic(s.id) == Some(self.set.pic)), spent: tally::any(), sure: n.now() < self.sure, saved: n.now() < self.saved, counted: !n.d.kit.used.usage.days.is_empty(), cells: std::array::from_fn(|i| self.wall.board.get(noon::widget::KINDS[i]).on), deep: if self.set.follow { self.deep() } else { None }, set: self.set, soon: if self.set.pic == Pic::Own { (self.making.is_some() || self.job.is_some()) as u8 } else if self.retry.is_some() { 2 } else { self.job.is_some() as u8 }, startup: self.here.as_ref().map(|_| setup::starts_with_windows()), updates: self.ask.is_some(), ready: n.d.update.clone(), rest: self.rest.map(|r| round(r.1)), free: n.free, mic_free: n.mic_free, clips_free: n.clips_free, task_free: n.task_free, keys_free: n.keys_free, why: self.why,
            cals: { let d = &n.d.kit.diary; d.keys.iter().enumerate().map(|(i, k)| { let c = d.book.cals.iter().find(|c| c.key == *k); (c.map_or(String::new(), |c| c.name.clone()), crate::view::day::COLOURS[i % 6], c.map_or(0, |c| c.ok), c.is_some_and(|c| c.failed)) }).collect() },
            place: n.d.kit.diary.place.as_ref().map(|p| p.name.clone()), dim: self.day.dim(), places: self.day.places.as_ref().map(|l| l.iter().map(|p| (p.name.clone(), p.area.clone())).collect()), searching: self.day.searching(), access: crate::ears::ACCESS.load(std::sync::atomic::Ordering::Relaxed), writers: self.writers.iter().map(|w| (w.1.clone(), n.choice.lets(&w.0))).collect(), games: self.games.clone(), now: if self.prefs.as_ref().is_some_and(|p| p.page() == 20) { round(services::memory().1) } else { 0 } }
    }
    /// Asks aside which programs send messages: Windows takes a while to tell their names.
    fn writers(&mut self) {
        if self.find.is_some() { return }
        let (tx, rx) = std::sync::mpsc::channel();
        self.find = Some(rx);
        let _ = std::thread::Builder::new().name("writers".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let _ = tx.send(crate::ears::programs());
            services::wake();
            unsafe { CoUninitialize() }
        });
    }
    /// Keeps Windows' own window for messages off for exactly those that show in the island, and puts back what was there before for all others.
    fn messages(&mut self, n: &mut Notch, end: bool) {
        if let Some(Ok(w)) = self.find.as_ref().map(|f| f.try_recv()) { (self.find, self.writers) = (None, w); self.hushing = false }
        let new = std::mem::take(&mut n.wrote);
        let on = !end && self.set.toasts && self.set.hush && crate::ears::ACCESS.load(std::sync::atomic::Ordering::Relaxed) == 1;
        if new.is_empty() && on == self.hushing && !n.turned { return }
        // Once is enough: on a new computer nobody has told anything yet, and what tells for the first time comes with its message.
        if on && self.writers.is_empty() && !self.sought { self.writers() }
        self.sought = on;
        (self.hushing, n.turned) = (on, false);
        let was = n.choice.clone();
        let mut keep = vec![];
        for (k, v) in std::mem::take(&mut n.choice.hushed) { if on && n.choice.lets(&k) { keep.push((k, v)) } else { crate::ears::banner(&k, v); } }
        if on { for k in self.writers.iter().map(|w| &w.0).chain(&new) { if n.choice.lets(k) && !keep.iter().any(|h| h.0 == *k) { let v = crate::ears::banner(k, Some(0)); if v != Some(0) { keep.push((k.clone(), v)) } } } }
        n.choice.hushed = keep;
        if n.choice != was { crate::app::keep("messages.txt", &n.choice.text()) }
    }
    /// The one colour of what is on the desktop, for the widgets, the island and the clock. A picture is read only when it is another one.
    fn tint(&mut self, n: &mut Notch) {
        let (d, s) = (&mut self.dye, &self.set);
        if let Some(r) = &d.asks { match r.try_recv() { Ok(t) => { (d.asks, d.own) = (None, Some(t)); n.tidy() } Err(std::sync::mpsc::TryRecvError::Disconnected) => d.asks = None, _ => {} } }
        let mut to = None;
        if s.hue == 0 || s.hue == 1 && (s.wall || s.hue_clock) {
            to = self.layer.as_ref().and_then(Layer::hue);
            if to.is_none() {
                // One of our own backgrounds is on its way: its colour comes with it.
                if s.desk && match self.into { Some(_) if s.follow => true, _ => s.pic != Pic::Own } && self.job.is_some() { return }
                if d.asks.is_none() && std::mem::take(&mut d.look) {
                    let of = own::shown();
                    if of != d.of {
                        d.of = of;
                        let (tx, rx) = std::sync::mpsc::channel();
                        let _ = std::thread::Builder::new().name("colour".into()).spawn(move || {
                            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
                            let _ = tx.send(crate::desk::hue());
                            services::wake();
                            unsafe { CoUninitialize() }
                        });
                        d.asks = Some(rx);
                    }
                }
                if d.own.is_none() && d.asks.is_some() { return }
                to = d.own;
            }
        }
        let done = (s.hue, s.hue_clock, to);
        if d.done == Some(done) { return }
        d.done = Some(done);
        log(&format!("colour: {}", to.map_or("our own".into(), |t| t.write())));
        n.dye(to.filter(|_| s.hue == 0).map_or(Default::default(), |t| crate::view::Hot::of(&t)));
        self.wall.dye(to.map_or(Default::default(), |t| noon::face::Paint::of(&t)), n.now());
        let ink = to.filter(|_| s.hue_clock).map(|t| crate::desk::dyed(&t));
        if let Some(l) = &mut self.layer && l.plan().tint != ink { l.plan().tint = ink; if let Err(e) = l.refresh() { log(&format!("desktop: {e:?}")) } }
    }
    /// Everything a preset keeps, as it is now.
    fn taken(&self) -> String {
        let s = self.pic().any();
        preset::whole(&self.set.text(), s.id, &(if s.is_windows() { String::new() } else { self.look.write() } + &self.doc.write()), &self.wall.board.text())
    }
    /// Whether anything is not as it is in a preset.
    fn differs(&self, text: &str) -> bool {
        let mut body = preset::lines(text, self.set.preset_desk);
        // Where backgrounds change by themselves, which one it is now says nothing.
        let any = self.set.cycle && preset::get(&body, "changes") == Some("on");
        if any { body = body.lines().filter(|l| !matches!(l.split(' ').next(), Some("picture" | "into-windows"))).map(|l| format!("{l}\n")).collect() }
        if Settings::read(&(self.set.text() + &body)) != self.set { return true }
        // The desktop only when it belongs to presets, and what is on the picture only when that is there.
        if !self.set.preset_desk { return false }
        let (s, design, widgets) = (self.pic().any(), preset::part(text, "design"), preset::part(text, "widget"));
        let same = |t: &str| (Look { day: 0.0, ..Look::read(t, s) }, Desk::read(t).write());
        !any && preset::get(&body, "picture").is_some() && preset::get(text, "scene") == Some(s.id) && !design.is_empty() && same(&design) != same(&(self.look.write() + &self.doc.write())) || self.set.wall && !widgets.is_empty() && noon::widget::Board::read(&widgets).text() != self.wall.board.text()
    }
    /// Puts on what a preset says. Everything else stays.
    fn wear(&mut self, n: &mut Notch, id: u16, text: &str) {
        let (was, now) = (self.set, n.now());
        let body = preset::lines(text, was.preset_desk);
        self.set = Settings { preset: id, ..Settings::read(&(was.text() + &body)) };
        let mut anew = false;
        if preset::get(&body, "picture").is_some() {
            let set = self.set;
            if (set.pic, set.follow) != (was.pic, was.follow) {
                self.into = None;
                if set.pic == Pic::Own { if set.follow { self.into = self.deep() } if was.pic != Pic::Own { picture::forget(0) } }
                (self.look, self.doc) = picture::read(self.pic().any(), &self.doc);
            }
            let (s, design) = (self.pic().any(), preset::part(text, "design"));
            if preset::get(text, "scene") == Some(s.id) && !design.is_empty() {
                let (l, d) = (Look::read(&design, s), Desk::read(&design));
                anew = (Look { day: 0.0, ..l }, &d) != (Look { day: 0.0, ..self.look }, &self.doc);
                if anew { picture::write(s, &l, &d); (self.look, self.doc) = (l, d) }
            }
        }
        let widgets = preset::part(text, "widget");
        if was.preset_desk && !widgets.is_empty() { let b = noon::widget::Board::read(&widgets); if b.text() != self.wall.board.text() { self.wall.put(b, now) } }
        let set = self.set;
        self.settled(n, was, false);
        // With another background the desktop is on its way already.
        if anew && set.desk && (set.desk, set.pic, set.motion, set.follow) == (was.desk, was.pic, was.motion, was.follow) { self.show(now) }
        self.dye.look = true;
        self.widgets(n);
        n.again();
    }
    /// Moves to a preset. What was changed since the last one was chosen, and not saved, can still be saved after that.
    fn pick(&mut self, n: &mut Notch, id: u16) { self.go_to(n, id, true) }
    /// `spare`: whether what was not saved is put aside.
    fn go_to(&mut self, n: &mut Notch, id: u16, spare: bool) {
        // The background editor has the last word about the desktop while it is open.
        if let Some(e) = &self.easel { return e.front() }
        let from = self.set.preset;
        let Some(p) = self.sets.shelf().get(id).cloned() else { return };
        if spare && let Some(old) = self.sets.shelf().get(from).cloned() && self.differs(&old.text) { let text = self.taken(); self.sets.shelf().aside = Some((Why::Left, Preset { text, ..old })); self.sets.keep() }
        self.wear(n, id, &p.text);
        n.say("bookmark", if self.set.rtl { format!("פריסט: \u{2068}{}\u{2069}", p.name) } else { format!("Preset: \u{2068}{}\u{2069}", p.name) });
        if self.prefs.is_none() { self.sets.rest() }
    }
    /// What was pressed on the page of the presets.
    fn presets(&mut self, w: Want, n: &mut Notch) {
        let (now, on) = (n.now(), self.set.preset);
        let said = self.prefs.as_ref().map_or(String::new(), |p| p.said().to_string());
        match w {
            Want::Preset(id) => return self.pick(n, id),
            Want::PresetNew => {
                let text = self.taken();
                let s = self.sets.shelf();
                let name = s.free(if self.set.rtl { "פריסט" } else { "Preset" });
                if let Some(id) = s.add(name, text) { self.set.preset = id; self.set.write(); if let Some(p) = &mut self.prefs { p.rename(id) } }
            }
            Want::Named(id) => { let name = preset::name(&said); if !name.is_empty() && let Some(p) = self.sets.shelf().get_mut(id) { p.name = name } }
            Want::Bin(id) => { self.sets.shelf().drop(id); if on == id { self.set.preset = 0; self.set.write() } }
            Want::PresetSave => { let text = self.taken(); if let Some(p) = self.sets.shelf().get_mut(on) { p.text = text } }
            Want::PresetBack => return self.go_to(n, on, false),
            Want::Restore => if let Some(id) = self.sets.shelf().back() {
                let text = self.sets.shelf().get(id).map(|p| p.text.clone()).unwrap_or_default();
                // The one that was deleted while it was on is on again, if nothing changed since then.
                if id == on { self.wear(n, id, &text) } else if on == 0 && !self.differs(&text) { self.set.preset = id; self.set.write() }
            },
            Want::Forgo => self.sets.shelf().aside = None,
            Want::CodeCopy => { let desk = self.set.preset_desk; if let Some(c) = self.sets.shelf().get(on).map(|p| preset::code(p, desk)) && services::copy(n.feel(), &c, false) { self.sets.say(Told::Copied, "", now + 3.0) } return }
            Want::CodeAdd => {
                let pasted = said.trim().is_empty();
                let words = if pasted { services::pasted(n.feel()).unwrap_or_default() } else { said };
                match preset::read(&words) {
                    Ok(p) => if !self.adopt(n, p, now) { return },
                    Err(e) => return self.sets.say(match e { preset::No::Newer => Told::Newer, _ if pasted => Told::NoCode, _ => Told::Bad }, "", now + 12.0),
                }
                if let Some(p) = &mut self.prefs { p.clear() }
            }
            _ => return,
        }
        self.sets.keep();
        self.widgets(n);
    }
    /// Takes in what came with a code. A preset of the same name becomes this one; how it was can be brought back.
    fn adopt(&mut self, n: &mut Notch, mut p: Preset, now: f64) -> bool {
        // What is written on the desktop here, and where the widgets stand, belongs to this computer.
        if let (Some(scene), design) = (preset::get(&p.text, "scene").map(String::from), preset::part(&p.text, "design")) && !design.is_empty() {
            let mut d = Desk::read(&design);
            for e in self.doc.els.iter().filter(|e| e.kind == noon::layout::Kind::Text) { let mut e = e.clone(); e.id = d.next; d.next += 1; d.els.push(e) }
            let mut b = noon::widget::Board::read(&preset::part(&p.text, "widget"));
            for w in &mut b.all { let here = self.wall.board.get(w.kind); if here.on && here.big == w.big { w.at = here.at } }
            let look = design.lines().find(|l| l.starts_with("look ")).map_or(String::new(), |l| format!("{l}\n"));
            p.text = preset::whole(&p.text, &scene, &(look + &d.write()), &b.text());
        }
        let on = self.set.preset;
        let Some(old) = self.sets.shelf().all.iter().find(|o| o.name == p.name).cloned() else {
            let ok = self.sets.shelf().add(p.name.clone(), p.text).is_some();
            self.sets.say(if ok { Told::Added } else { Told::Full }, &p.name, now + 12.0);
            return ok;
        };
        let id = old.id;
        let was = if id == on { self.taken() } else { old.text.clone() };
        self.sets.shelf().aside = Some((Why::Over, Preset { text: was, ..old }));
        if let Some(o) = self.sets.shelf().get_mut(id) { o.text = p.text.clone() }
        self.sets.say(Told::Changed, &p.name, now + 12.0);
        if id == on { self.wear(n, id, &p.text) }
        true
    }
    /// What the page of the presets shows.
    fn look_at_sets(&mut self, n: &Notch) {
        let (now, set) = (n.now(), self.set);
        if now > self.sets.until { self.sets.told = Told::Nothing }
        let here = self.pic().any().id;
        let changed = self.sets.shelf().get(set.preset).map(|p| p.text.clone()).is_some_and(|t| self.differs(&t));
        let s = &mut self.shown;
        if std::mem::take(&mut self.sets.fresh) || (s.here, s.desk, s.on) != (here, set.preset_desk, set.preset) {
            (s.here, s.desk, s.on) = (here, set.preset_desk, set.preset);
            let shelf = self.sets.shelf();
            s.all = shelf.all.iter().map(|p| {
                let k = Settings::read(&preset::lines(&p.text, false));
                let pages: Vec<Page> = k.order.all.iter().copied().filter(|p| k.there(*p) && !k.order.hides(*p)).collect();
                prefs::Card { id: p.id, name: p.name.clone(), pill: k.pill, tuck: k.tuck, pages, scene: Some(preset::get(&p.text, "scene").unwrap_or("")).filter(|_| set.preset_desk).and_then(|s| if s == "windows" { Some(s) } else { scene(s).map(|s| s.id) }).unwrap_or(here).to_string() }
            }).collect();
            s.aside = shelf.aside.as_ref().map(|(w, p)| (*w, p.name.clone()));
            let on = shelf.get(set.preset);
            s.code = on.map_or(String::new(), |p| preset::code(p, set.preset_desk));
            s.alone = set.preset_desk && on.is_some_and(|p| preset::get(&p.text, "picture").is_some_and(|w| w != "own" && !noon::scene::SCENES.iter().any(|s| s.id == scene(w).map_or(w, |k| k.photo()))));
        }
        (s.changed, s.told, s.about) = (changed, self.sets.told, self.sets.about.clone());
    }
    /// The settings window, on the page that is needed.
    /// Which screens there are now. The settings are never about one that is gone.
    fn look_around(&mut self) {
        let was = std::mem::replace(&mut self.seen, crate::screens::all());
        if self.seen.len() < 2 { self.seen.clear() }
        if was != self.seen && let Some(p) = &mut self.prefs { p.again() }
        if !self.seen.iter().any(|s| s.id == self.aimed) { self.aimed = 0 }
    }
    fn settings(&mut self, page: Option<usize>) {
        self.look_around();
        // It begins with the list where the background of the desktop is.
        if self.prefs.is_none() { self.round.mine = self.pic().scene().is_some_and(|s| s.is_kept()); self.why = None; match Prefs::open(self.set.rtl, self.plain, self.set.large, page.unwrap_or(0)) { Ok(p) => { self.prefs = Some(p); self.writers() } Err(e) => return log(&format!("settings: {e:?}")) } } else if page.is_none() { return self.prefs.as_ref().unwrap().front() }
        if let (Some(p), Some(i)) = (&mut self.prefs, page) { p.go(i); p.front() }
    }
    /// Lets the settings window work and does what was pressed there. Returns when it wants to be asked again.
    fn prefs(&mut self, n: &mut Notch) -> Option<f64> {
        if self.prefs.as_ref()?.page() == prefs::PRESETS { self.look_at_sets(n) } else if self.shown != Default::default() { self.shown = Default::default() }
        let f = self.facts(n);
        let (wants, again) = match self.prefs.as_mut()?.run(&f) { Ok(r) => r, Err(e) => { log(&format!("settings: {e:?}")); self.prefs = None; return None } };
        for w in wants {
            let t = std::time::Instant::now();
            self.want(w, n);
            if self.prefs.is_none() && w != Want::Close { prefs::slow(format!("{w:?}"), t.elapsed().as_millis() as u32, 0) }
        }
        if self.prefs.is_none() { self.sets.rest(); self.shown = Default::default(); n.tidy() }
        self.prefs.as_ref().map(|_| again)
    }
    fn want(&mut self, w: Want, n: &mut Notch) {
        let (now, was) = (n.now(), self.set);
        let s = &mut self.set;
        match w {
            Want::Page(_) => {}
            Want::Wall => s.wall ^= true,
            // One that was pressed is to be seen, also when all were off until now.
            Want::Cell(i) => { let k = noon::widget::KINDS[i as usize]; if std::mem::replace(&mut s.wall, true) || !self.wall.board.get(k).on { self.wall.turn(k, now) } if was.wall { self.widgets(n) } }
            Want::Tidy => self.wall.tidy(now),
            Want::Hue(i) => s.hue = i,
            // With no colour anywhere there is none for the clock either.
            Want::HueClock => if s.hue == 2 { (s.hue, s.hue_clock) = (0, true) } else { s.hue_clock ^= true },
            Want::Toasts => s.toasts ^= true,
            Want::Veil => s.veil ^= true,
            Want::Hush => s.hush ^= true,
            Want::Blue => s.blue ^= true,
            Want::Light => s.light ^= true,
            Want::Mic => s.mic ^= true,
            Want::Uses => s.uses ^= true,
            Want::Shelf => s.shelf ^= true,
            Want::List(v) => s.list = v,
            Want::Peek => s.peek ^= true,
            Want::Turn => s.turn ^= true,
            Want::Phone => s.phone ^= true,
            Want::Clips => s.clips ^= true,
            Want::ClipsStay => s.clips_stay ^= true,
            Want::ClipsClear => crate::clip::clear(n.post.clone()),
            Want::Mixer => s.mixer ^= true,
            Want::Bars(v) => s.bars = v,
            Want::Tape(v) => s.tape = v,
            Want::Many => s.many ^= true,
            Want::Alone => s.alone ^= true,
            Want::Cal => { s.cal ^= true; self.why = None }
            Want::Week(v) => s.week = v,
            Want::Meet => s.meet ^= true,
            Want::Todo => s.todo ^= true,
            Want::TodoKey => s.todo_key ^= true,
            Want::Mind => s.mind ^= true,
            Want::Sky => s.sky ^= true,
            Want::Wet => s.wet ^= true,
            Want::Heb => s.heb ^= true,
            Want::Water => s.water ^= true,
            Want::Goal(g) => s.goal = g,
            Want::Drink => s.drink ^= true,
            Want::Money => s.money ^= true,
            Want::Table => { if tally::table(s.rtl).is_some() { self.saved = n.now() + 8.0 } return }
            // What was written down in a year does not go by one click.
            Want::Empty => { let now = n.now(); if now < self.sure { self.sure = 0.0; self.tally.forget(n) } else { self.sure = now + 5.0 } return }
            Want::Screen => s.screen ^= true,
            Want::Breaks(b) => s.breaks = b,
            Want::Gauge => s.gauge ^= true,
            Want::Forget => { self.used.forget(n); return }
            Want::Rests => s.rests ^= true,
            Want::Eve => s.eve ^= true,
            Want::HueKey => s.hue_key ^= true,
            Want::Notes => s.notes ^= true,
            Want::NoteKey => s.note_key ^= true,
            Want::Prompt => s.prompt ^= true,
            Want::Screens(w) => s.screens = w,
            Want::On(id) => self.aimed = id,
            Want::Every => {
                let p = Some(self.aimed).filter(|a| *a != 0).and_then(|a| self.sides.pic(a)).unwrap_or(s.pic);
                for id in self.seen.iter().map(|s| s.id).filter(|id| *id != 0) { if self.sides.pic(id) != Some(p) { self.sides.choose(id, Some(p)) } }
                if !s.desk || p != s.pic { s.desk = true; self.turn(p) }
                self.sides(now, false)
            }
            Want::Wait => s.wait ^= true,
            Want::WaitAfter(a) => s.wait_after = a,
            Want::WaitLook(l) => s.wait_look = l,
            Want::WaitMoves => s.wait_moves ^= true,
            Want::WaitNow => { let s = self.set; self.idle.begin(n, &s, true); return }
            Want::PromptKey => s.prompt_key ^= true,
            Want::Unseen => s.unseen ^= true,
            Want::Find => s.find ^= true,
            Want::Seek(i) => s.seeks[i as usize] ^= true,
            Want::Home => s.home ^= true,
            Want::Tile(i) => s.tiles.turn(TILES[i as usize]),
            Want::Swap(i) => s.tiles.swap(i as usize),
            Want::Put(p, to) => s.order.put(PAGES[p as usize], to as usize),
            // A page that is not there at all comes with everything it does.
            Want::Eye(i) => { let p = PAGES[i as usize]; let off = if p == Page::Tally && !s.there(p) { (s.water, s.money) = (true, true); true } else { s.page(p).is_some_and(|on| !std::mem::replace(on, true)) }; if off { if s.order.hides(p) { s.order.turn(p) } } else { s.order.turn(p) } }
            Want::Paste => { let words = services::pasted(n.feel()).unwrap_or_default(); let set = self.set; self.why = self.day.connect(n, &set, &words) }
            Want::Part(i) => { self.why = None; self.day.part(n, i as usize) }
            Want::Site(i) => { launch([w!("https://calendar.google.com/calendar/r/settings"), w!("https://outlook.live.com/calendar/0/options/calendar/SharedCalendars"), w!("https://www.icloud.com/calendar"), w!("https://open-meteo.com")][i.min(3) as usize]) },
            Want::Search => if let Some(p) = &self.prefs { let (words, set) = (p.city().to_string(), self.set); self.day.search(n, &set, &words) },
            Want::Place(i) => { let set = self.set; self.day.settle(n, &set, i as usize) }
            Want::Lift(_) | Want::City | Want::Sign(_) | Want::Look(_) | Want::Step(_) | Want::Touch => {}
            Want::Wheel(i, v) => s.wheels[i as usize] = v,
            Want::Writer(i) => if let Some(w) = self.writers.get(i as usize) { n.choice.turn(&w.0); n.turned = true; keep("messages.txt", &n.choice.text()) },
            Want::Allow => launch(w!("ms-settings:privacy-notifications")),
            Want::Close => self.prefs = None,
            Want::Wide(v) => s.large = v,
            Want::Large | Want::Least => {}
            Want::Size(v) => s.sight = v,
            Want::Lang(v) => s.rtl = v,
            Want::Tuck(v) => s.tuck = v,
            Want::Pill(v) => s.pill = v,
            Want::Click(v) => s.click = v,
            Want::Volume => s.volume ^= true,
            Want::Keys => s.lang ^= true,
            Want::Caps => s.caps ^= true,
            Want::Num => s.num ^= true,
            Want::Stay(v) => s.stay = v,
            Want::Power => s.power ^= true,
            Want::Song => s.song ^= true,
            Want::Game => self.play(n, 0),
            Want::Games => s.game ^= true,
            Want::Said(v) => { self.games.say(v); game::write(&self.games); self.watch.again() }
            // What is chosen counts for the screen that is chosen above.
            Want::Desk if self.aimed != 0 => { let p = if self.sides.pic(self.aimed).is_some() { None } else { Some(self.pic()) }; self.sides.choose(self.aimed, p); self.sides(now, false) }
            Want::Pic(p) if self.aimed != 0 => { self.sides.choose(self.aimed, Some(p)); self.sides(now, false) }
            Want::Desk => s.desk ^= true,
            Want::Pic(p) => { s.desk = true; self.turn(p) }
            Want::Cycle => { s.cycle ^= true; if s.cycle { s.desk = true } }
            Want::Sooner(up) => s.every = noon::cycle::step(s.every, up),
            Want::Only => { s.only ^= true; self.round.mine = s.only }
            Want::Next => { if !s.desk || self.job.is_some() { return } self.change(n, false); return }
            Want::Mine(v) => { self.round.mine = v; return }
            Want::Tick(p) => { self.round.cycle.turn(p.any().id); self.round.write(); return }
            // All that is shown there, or none of it.
            Want::Ticks => {
                let ids: Vec<_> = Round::all(false).into_iter().filter(|i| scene(i).is_some_and(|s| s.is_kept()) == self.round.mine).collect();
                let on = !ids.iter().all(|i| self.round.cycle.takes(i));
                self.round.cycle.all(&ids, on);
                self.round.write();
                return;
            }
            Want::Keep(p) => {
                if self.round.busy().is_some() { return }
                let s = if p == s.pic { self.pic().any() } else { p.any() };
                let (look, doc) = if p == self.set.pic { (self.look, self.doc.clone()) } else { picture::read(s, &self.doc) };
                self.round.ask(For::Settings, State { scene: s, look, doc }, self.set.rtl);
                return;
            }
            // What was made by hand does not go by one press.
            Want::Unkeep(p) => { let s = p.any(); if self.round.asks.take().is_some_and(|a| a.0 == s.id && now < a.1) { self.unkeep(n, s) } else { self.round.asks = Some((s.id, now + 4.0)) } return }
            Want::Fresh => { self.edit(n, None); if let Some(e) = &mut self.easel { e.fresh() } }
            Want::Motion => s.motion ^= true,
            Want::Card => s.card ^= true,
            Want::Shots => s.shots ^= true,
            Want::ShotKey => s.shot_key ^= true,
            Want::ShotFile => s.shot_file ^= true,
            Want::Shapes => s.shapes ^= true,
            Want::ShotNow => { self.prefs = None; win::note(Ev::Snap(win::Ask::Begin)) }
            Want::Auto => { s.auto ^= true; update::AUTO.store(s.auto, std::sync::atomic::Ordering::Relaxed) }
            Want::Startup => setup::start_with_windows(!setup::starts_with_windows()),
            Want::Check => if let Some(a) = &self.ask { let _ = a.send(()); },
            Want::Update => win::note(Ev::Update),
            Want::Edit(p) => self.edit(n, Some(p)),
            Want::Report => { self.report(n); launch(&HSTRING::from(folder().join("report.txt").as_os_str())) }
            // These run on their own, so they can close this one.
            Want::Install => if let Ok(me) = std::env::current_exe() { let _ = guest(|| std::process::Command::new(me).arg("--setup").spawn()); },
            Want::Remove => { self.prefs = None; setup::launch(&["--uninstall"]); }
            Want::Quit => win::note(Ev::Quit),
            Want::PresetDesk => s.preset_desk ^= true,
            Want::PresetKey => s.preset_key ^= true,
            Want::Preset(_) | Want::PresetNew | Want::Named(_) | Want::Bin(_) | Want::PresetSave | Want::PresetBack | Want::Restore | Want::Forgo | Want::CodeCopy | Want::CodeAdd => return self.presets(w, n),
            Want::Rename(_) | Want::CodeLine => {}
        }
        self.settled(n, was, true);
    }
    /// Lets everything follow the settings, that were `was` until now. `show`: what was turned on shows itself.
    fn settled(&mut self, n: &mut Notch, was: Settings, show: bool) {
        let now = n.now();
        let set = self.set;
        if set == was { return }
        set.write();
        if set.manner() != was.manner() { n.behave(self.manner()) }
        if (set.wall, set.rtl) != (was.wall, was.rtl) { self.widgets(n) }
        // Whatever was chosen stays for as long as was said, beginning now.
        if (set.pic, set.cycle, set.every, set.desk) != (was.pic, was.cycle, was.every, was.desk) { (self.round.alone, self.round.asks) = (false, None); if set.cycle { self.round.anew() } }
        n.listen(set.shots || set.clips, set.shot_key);
        if set.clips != was.clips { self.tools.begin(n, &set, false) }
        if (set.cal, set.week, set.sky, set.todo, set.heb, set.rests) != (was.cal, was.week, was.sky, was.todo, was.heb, was.rests) { self.day.choose(n, &set) }
        if (set.screen, set.gauge) != (was.screen, was.gauge) { self.used.choose(n, &set) }
        if (set.water, set.goal, set.money) != (was.water, was.goal, was.money) { self.tally.choose(n, &set) }
        // A page that came opens for a moment.
        let page = if set.shelf && (!was.shelf || set.list != was.list) { Some(Page::Shelf) } else if set.clips && !was.clips { Some(Page::Clips) } else if set.mixer && !was.mixer { Some(Page::Sound) } else if set.cal && (!was.cal || set.week != was.week || set.heb && (!was.heb || set.rests != was.rests)) { Some(Page::Cal) } else if set.todo && !was.todo { Some(Page::Todo) } else if (set.screen, set.gauge) != (was.screen, was.gauge) && (set.screen && !was.screen || set.gauge && !was.gauge) { n.d.kit.used.load = !(set.screen && !was.screen); self.used.choose(n, &set); Some(Page::Used) } else if set.sky && !was.sky { Some(Page::Sky) } else if set.water && (!was.water || set.goal != was.goal) || set.money && !was.money { Some(Page::Tally) } else if set.prompt && !was.prompt { Some(Page::Read) } else if set.tiles != was.tiles { Some(Page::Home) } else { None };
        if let Some(p) = page.filter(|_| show) { n.size_up(); n.m.visit(p, false, now); n.m.leave(now + 3.2); n.again() }
        // Turning a moment on shows what it looks like, and where.
        let on = |a: bool, b: bool| a && !b;
        let example = if on(set.meet, was.meet) { Some(Hud::Meet) } else if on(set.mind, was.mind) { Some(Hud::Mind) } else if on(set.wet, was.wet) { Some(Hud::Wet) } else if on(set.eve, was.eve) { Some(Hud::Eve) } else if set.breaks > 0 && set.breaks != was.breaks { Some(Hud::Tired) } else if on(set.drink, was.drink) { Some(Hud::Drink) } else if on(set.volume, was.volume) || set.stay != was.stay { Some(Hud::Volume) } else if on(set.toasts, was.toasts) || set.toasts && set.veil != was.veil { Some(Hud::Toast) } else if on(set.blue, was.blue) { Some(Hud::Blue) } else if on(set.light, was.light) { Some(Hud::Light) } else if on(set.mic, was.mic) { Some(Hud::Mic) } else if on(set.uses, was.uses) { Some(Hud::Using) } else if on(set.lang, was.lang) { Some(Hud::Lang) } else if on(set.caps, was.caps) { Some(Hud::Caps) } else if on(set.num, was.num) { Some(Hud::Num) } else if on(set.power, was.power) { Some(if n.d.battery.is_some_and(|b| b.1) { Hud::Charge } else { Hud::Unplugged }) } else { None };
        if let Some(h) = example.filter(|_| show) { n.example(h) }
        if set.card != was.card {
            CARD.store(set.card, std::sync::atomic::Ordering::Relaxed);
            n.rebuild();
            if set.motion { self.layer(now) } else { self.sides(now, false) }
        }
        if (set.desk, set.pic, set.motion, set.follow) != (was.desk, was.pic, was.motion, was.follow) { if set.motion != was.motion { self.tried.clear() } self.layer(now) }
        else if set.rtl != was.rtl && let Some(l) = &mut self.layer { l.plan().he = set.rtl; if let Err(e) = l.refresh() { log(&format!("desktop: {e:?}")) } }
    }
}

fn settle(r: std::result::Result<(), String>) -> Result<()> { if let Err(e) = r { log(&e); std::process::exit(1) } Ok(()) }
/// The first meeting: install, or just run. True means go on and run from here.
fn welcome(he: bool, asked: bool) -> Result<bool> {
    let have = setup::installed();
    if !asked && let Some(v) = &have && !newer(VERSION, v) && setup::launch(&[]) { return Ok(false) }
    let t = |a: &'static str, b: &'static str| if he { a } else { b };
    let (title, line);
    let a = match &have {
        Some(v) if newer(VERSION, v) => {
            title = if he { format!("עדכון לגרסה {VERSION}") } else { format!("Update to {VERSION}") };
            line = if he { format!("מותקנת אצלך גרסה {v}") } else { format!("You have version {v}") };
            Ask { he, title: &title, lines: [&line, t("ההגדרות והעיצוב שלך נשארים", "Your settings and design stay")], toggle: t("להפעיל עם Windows", "Start with Windows"), on: setup::starts_with_windows(), yes: t("עדכן", "Update"), no: t("בלי להתקין", "Just run it") }
        }
        _ => Ask { he, title: "", lines: [t("מתקינים פעם אחת, והוא תמיד שם", "Install once and it is always there"), t("בלי הרשאות מנהל", "No administrator needed")], toggle: t("להפעיל עם Windows", "Start with Windows"), on: true, yes: t("התקן", "Install"), no: if asked { t("ביטול", "Cancel") } else { t("בלי להתקין", "Just run it") } },
    };
    match card::ask(&a)? {
        Answer::Yes(startup) => { match setup::install(startup, he) { Ok(()) => { setup::launch(&["--wait", "--welcome"]); } Err(e) => { log(&e); tell(&e) } } Ok(false) }
        Answer::No => Ok(!asked),
        Answer::Closed => Ok(false),
    }
}
fn remove(he: bool, quiet: bool) -> Result<()> {
    if quiet { return settle(setup::uninstall(false)) }
    let t = |a: &'static str, b: &'static str| if he { a } else { b };
    let a = Ask { he, title: t("להסיר את Noon?", "Remove Noon?"), lines: [t("הרקע והאייקונים שלך לא משתנים", "Your wallpaper and icons do not change"), t("אפשר להתקין שוב בכל רגע", "You can install it again at any time")], toggle: t("למחוק גם את ההגדרות והעיצוב", "Delete my settings and design too"), on: false, yes: t("הסר", "Remove"), no: t("ביטול", "Cancel") };
    if let Answer::Yes(settings) = card::ask(&a)? && let Err(e) = setup::uninstall(settings) { tell(&e) }
    Ok(())
}

/// So many things are being started right now that are not ours; none while we have not stepped back.
static GUESTS: std::sync::Mutex<Option<u32>> = std::sync::Mutex::new(None);
/// From now on whatever else runs comes before our drawing. Only this thread, which listens to the mouse, stays where it is.
fn step_back() { unsafe { *GUESTS.lock().unwrap() = Some(0); let _ = SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS); let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST); } }
/// What is started from here would come after everything else too, and it should not.
pub fn guest<T>(f: impl FnOnce() -> T) -> T {
    let turn = |by: i32| if let Some(n) = &mut *GUESTS.lock().unwrap() { *n = n.saturating_add_signed(by); let _ = unsafe { SetPriorityClass(GetCurrentProcess(), if *n > 0 { NORMAL_PRIORITY_CLASS } else { BELOW_NORMAL_PRIORITY_CLASS }) }; };
    turn(1);
    let r = f();
    // Windows may do it only a moment later.
    if std::thread::Builder::new().stack_size(64 << 10).spawn(move || { std::thread::sleep(std::time::Duration::from_secs(2)); turn(-1) }).is_err() { turn(-1) }
    r
}
/// Opens a file, a folder, an address or a page of Windows' settings the way Windows does it.
pub fn launch<P: windows::core::Param<PCWSTR>>(what: P) { guest(|| unsafe { ShellExecuteW(None, w!("open"), what, None, None, SW_SHOWNORMAL); }) }

pub fn start() -> Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let has = |k: &str| a.iter().position(|x| x == k);
    let get = |i: usize| a.get(i).map_or("", |s| s.as_str());
    if a.get(1).is_some_and(|k| k == "--peek") { crate::look::work(); return Ok(()) }
    if a.get(1).is_some_and(|k| k == "--share") { crate::give::work(); return Ok(()) }
    if a.get(1).is_some_and(|k| k == "--find") { crate::scout::work(); return Ok(()) }
    // The user's own pictures are backgrounds like all others, so they have to be known before anything else is read.
    own::gather();
    written();
    let set = Settings::read(&std::fs::read_to_string(folder().join("settings.txt")).unwrap_or_default());
    let timer = has("--timer").and_then(|i| game::timer_read(get(i + 1)));
    // Game mode needs nothing of what follows.
    if let Some(i) = has("--game") { return if setup::only(10_000)? { game::rest(get(i + 1).parse().unwrap_or(0), set.rtl, timer) } else { Ok(()) } }
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
    if a.get(1).is_some_and(|k| k == "--own") { own::work(&a[2..], set.rtl); return Ok(()) }
    if let Some(i) = has("--shot") { return shot::run(get(i + 1), get(i + 2).parse().unwrap_or(1.0), get(i + 3).parse().ok(), get(i + 4)) }
    if let Some(i) = has("--desk") { return shot::desk(get(i + 1)) }
    if let Some(i) = has("--widgets-shot") { return shot::widgets(get(i + 1), get(i + 2).parse().unwrap_or(1.0)) }
    if let Some(i) = has("--settings-shot") { return prefs::shots(get(i + 1), get(i + 2).parse().unwrap_or(1.0)) }
    let set = if setup::follow_first_test() { Settings::read(&std::fs::read_to_string(folder().join("settings.txt")).unwrap_or_default()) } else { set };
    CARD.store(set.card, std::sync::atomic::Ordering::Relaxed);
    let quiet = has("--quiet").is_some();
    if has("--uninstall").is_some() { return remove(set.rtl, quiet) }
    if has("--install").is_some() && quiet { return settle(setup::install(true, set.rtl)) }
    let here = setup::here();
    if (a.len() == 1 && here.is_none() || has("--setup").is_some()) && !welcome(set.rtl, has("--setup").is_some())? { return Ok(()) }
    // One Noon at a time. A second start only asks the first to show itself.
    if !setup::only(if has("--wait").is_some() { 10_000 } else { 0 })? { setup::call(); return Ok(()) }
    log(&format!("start {VERSION}"));
    if has("--forward").is_none() { step_back() }
    if let Some(h) = &here {
        if h.starting(VERSION) == Start::WentBack { log("this version did not get through its start; back to the one before"); setup::launch(&["--wait", "--back"]); return Ok(()) }
        if set.auto && let Some(v) = h.waiting(VERSION) && h.update().is_ok() { if setup::launch(&["--wait", "--updated"]) { log("updating"); return Ok(()) } h.back(&v); }
        #[cfg(debug_assertions)]
        if std::env::var("NOON_CRASH").is_ok_and(|v| v == VERSION) { log("pretending to crash"); std::process::exit(3) }
    }
    #[cfg(debug_assertions)]
    if let Some(i) = has("--fake") { crate::fake::start(get(i + 1) == "raised") }
    let plain = has("--plain").is_some();
    crate::idle::SOON.store(has("--soon").is_some(), std::sync::atomic::Ordering::Relaxed);
    let mut n = Notch::new(set.manner(), plain)?;
    let into = own::followed().filter(|_| set.follow && set.pic == Pic::Own).map(|f| f.0);
    let (look, doc) = picture::read(into.unwrap_or(set.pic.any()), &Desk::default());
    let mut app = App { set, doc, look, sets: Sets::new(), shown: Default::default(), writers: vec![], find: None, hushing: false, sought: false, easel: None, shots: Shots::default(), tools: Tools::default(), day: Day::default(), used: Used::default(), tally: Tally::default(), sure: 0.0, saved: 0.0, seek: Seek::default(), aim: Aim::default(), pad: Write::default(), read: Read::default(), peer: Peer::default(), wall: Wall::new(), dye: Dye { look: true, ..Default::default() }, idle: Idle::default(), sides: Sides::read(), round: Round::read(), aimed: 0, seen: vec![], why: None, job: None, retry: None, shows: None, redone: false, into, making: None, began: 0.0, cannot: String::new(), layer: None, tried: vec![], minute: (99, 99), plain, frames: vec![], prefs: None, key: Default::default(), here, ask: None, leaving: false, watch: if has("--back-by-hand").is_some() { Watch::but_not_this() } else { Watch::default() }, games: game::notes(), bye: None, lost: -99.0, rest: None, looked: 0.0 };
    n.listen(app.set.shots || app.set.clips, app.set.shot_key);
    // Coming back from a game or an update is not a new start of Windows.
    app.tools.begin(&mut n, &set, has("--wait").is_none());
    app.day.begin(&mut n, &set);
    app.tally.begin(&mut n, &set);
    app.used.begin(&mut n, &set, has("--back-by-hand").or(has("--game-over")).is_some());
    n.choice = noon::toast::Choice::read(&std::fs::read_to_string(folder().join("messages.txt")).unwrap_or_default());
    // What an earlier run left silenced is put right by the first look.
    n.turned = true;
    win::tray(n.feel(), true, 1, "Noon");
    if let Some(t) = timer { n.go_on(t) }
    let mut back = has("--back-by-hand").or(has("--game-over")).is_some();
    update::AUTO.store(app.set.auto, std::sync::atomic::Ordering::Relaxed);
    let feed = update::feed();
    if let (Some(h), false) = (setup::here(), feed.is_empty()) { app.ask = Some(update::start(feed, h, n.post.clone())) }
    let he = app.set.rtl;
    let mut hello = if has("--welcome").is_some() { Some(if he { "מותקן ומוכן".to_string() } else { "Noon is ready".into() }) } else if has("--updated").is_some() { Some(if he { format!("עודכן לגרסה {VERSION}") } else { format!("Updated to {VERSION}") }) } else if has("--back").is_some() { Some(if he { format!("חזרנו לגרסה {VERSION}") } else { format!("Back to {VERSION}") }) } else { None };
    let mut settled = false;
    let mut show_settings = has("--settings").is_some();
    let until = has("--for").and_then(|i| get(i + 1).parse::<f64>().ok());
    let script = has("--open").is_some();
    let mut opened = false;
    let mut script_edit = has("--edit").is_some();
    let mut script_shot = has("--screenshot").map(|i| get(i + 1).parse::<f64>().unwrap_or(1.0));
    #[cfg(debug_assertions)]
    if let Some(i) = has("--moments") { crate::fake::moments(n.post.clone(), get(i + 1)) }
    #[cfg(debug_assertions)]
    let mut script_menu = has("--menu").is_some();
    app.layer(n.now());
    app.widgets(&mut n);
    app.report(&n);
    let mut errors = 0;
    let r = loop {
        let r = win::run(&mut n, |n, ev| {
            let now = n.now();
            if script && !opened && now > 1.0 { opened = true; n.m.open(Page::Home, true, now); }
            #[cfg(debug_assertions)]
            if script_menu && now > 1.0 { script_menu = false; win::note(Ev::Tray) }
            if script_edit && now > 1.0 { script_edit = false; app.edit(n, None) }
            if script_shot.take_if(|t| now > *t).is_some() { win::note(Ev::Snap(win::Ask::Begin)) }
            if show_settings && now > 0.5 { show_settings = false; win::note(Ev::Settings) }
            if back && now > 0.8 { back = false; n.game(false) }
            if let Some((t, pid)) = app.bye { if now >= t { app.bye = None; if app.away(n, pid) { win::note(Ev::Quit); return Some(0.0) } } }
            if now > 0.8 && let Some(s) = hello.take() { n.say("check", s) }
            // Ten good seconds: this version stays.
            if now > 10.0 && !settled { settled = true; if let Some(h) = &app.here { h.settled(); let _ = setup::list(h); } }
            if until.is_some_and(|u| now > u) { win::note(Ev::Quit) }
            let mut again: Option<f64> = until.map(|_| 0.05);
            for e in ev {
                let (set, plain) = (app.set, app.plain);
                app.shots.on(n, &set, e, plain);
                app.tools.on(n, &set, e);
                app.day.on(n, &set, e);
                app.used.on(n, &set, &mut app.day, e);
                app.tally.on(n, &set, &mut app.day, e);
                app.seek.on(n, &set, e);
                app.aim.on(n, &set, e);
                app.read.on(n, &set, e);
                app.pad.on(n, &set, e);
                app.peer.on(n, &set, e);
                app.idle.on(n, &set, e);
                match app.wall.on(n, e) { Some(Wish::Settings) => app.settings(Some(prefs::WALL)), Some(Wish::Changed) => app.widgets(n), None => {} }
                match e {
                    Ev::Tray => { app.menu(n); again = Some(0.0) }
                    Ev::Settings => app.settings(None),
                    Ev::Tool(crate::view::Act::Connect(p)) => { n.shut(); app.settings(Some(if *p == Page::Cal { prefs::DAY } else { prefs::TODO })) }
                    Ev::Hotkey(win::KEY_EDIT) => app.edit(n, None),
                    Ev::Hotkey(win::KEY_GAME) => app.play(n, 0),
                    Ev::Hotkey(win::KEY_NEXT) => { let id = app.sets.shelf().next(app.set.preset); if let Some(id) = id { app.pick(n, id) } }
                    Ev::Preset(id) => app.pick(n, *id),
                    Ev::Update => if app.update(n) { win::note(Ev::Quit); again = Some(0.0) },
                    Ev::Screen => { app.dye.look = true; if app.key() != app.key { log("the screen changed"); app.main_layer(now); let (screen, unit) = App::screen(); if let Some(e) = &mut app.easel && let Err(e) = e.fit(screen, unit) { log(&format!("backgrounds: {e:?}")) } if let Some(p) = &mut app.prefs { p.again() } } app.sides(now, false); if app.prefs.is_some() || app.easel.is_some() { app.look_around() } }
                    // Not at any price: should Windows keep asking, once in ten seconds is enough.
                    Ev::Lost => if app.layer.is_some() && now > app.lost + 10.0 { app.lost = now; log("Windows lost the desktop picture; drawing it again"); app.main_layer(now); app.sides(now, true) },
                    Ev::Colors => { win::tray(n.feel(), true, 1, "Noon"); app.tried.clear(); app.dye.look = true; app.main_layer(now); app.sides(now, true) }
                    Ev::Beat => {
                        // A timer that runs is not taken away by itself.
                        if app.set.game && !n.d.timer.run && let Some(pid) = app.watch.look(now, &mut app.games) { app.play(n, pid) }
                        let t = services::now();
                        if let Some(e) = &mut app.easel { let (t, d) = App::today(); e.time(t, d) }
                        if app.retry.is_some_and(|t| now >= t) { app.layer(now) }
                        if app.sides.gone() || app.sides.later.is_some_and(|t| now >= t) { app.sides(now, false) }
                        let gone = app.layer.as_ref().is_some_and(|l| l.gone());
                        if gone { log("the desktop layer was closed by Windows; back again"); app.layer(now) }
                        if t.m != app.dye.minute { (app.dye.minute, app.dye.look) = (t.m, true) }
                        // Another background, when it is time and nothing else is being done.
                        if app.set.cycle && app.set.desk && app.bye.is_none() && app.easel.is_none() && app.job.is_none() && app.making.is_none() && app.round.time(app.set.every) { app.change(n, false); }
                        // One step further through the day. The old picture stays until the new one is there.
                        if (t.h, t.m) != app.minute && (t.m % 3 == 0 || crate::idle::SOON.load(std::sync::atomic::Ordering::Relaxed)) && app.set.desk && app.job.is_none() && app.pic().scene().is_some_and(|s| s.hours()) && crate::day::light(app.set.rtl, None) != app.look.day { app.layer(now) }
                        if (t.h, t.m) != app.sides.minute { app.sides.minute = (t.h, t.m); if app.sides.hours() && t.m % 3 == 0 { app.sides(now, false) } let s = app.style(); app.sides.time(&s) }
                        let other = app.set.follow && app.set.pic == Pic::Own && (t.h, t.m) != app.minute && app.key() != app.key;
                        if let Some(l) = &mut app.layer {
                            if (t.h, t.m) != app.minute {
                                app.minute = (t.h, t.m);
                                // Windows does not always say that it shows another picture.
                                if other { win::note(Ev::Screen) }
                                (l.plan().time, l.plan().date) = (app.minute, Date { y: t.y, m: t.mo as u32, d: t.d as u32 });
                                if let Err(e) = l.refresh() { log(&format!("clock: {e:?}")) }
                            }
                            if let Some(v) = l.check(now) {
                                log(&format!("desktop layer {:?}: {:.0}% seen", l.way, v * 100.0));
                                if v <= 0.6 { let way = l.way; app.tried.push((way, format!("not visible, {:.0}%", v * 100.0))); app.layer(now) }
                                app.report(n);
                                n.tidy();
                            }
                        }
                    }
                    _ => {}
                }
            }
            // What it takes while nobody looks, once things have calmed down.
            if n.asleep() && app.prefs.is_none() && app.easel.is_none() && app.job.is_none() && app.making.is_none() && !app.shots.busy() { if app.looked == 0.0 { app.looked = now + 8.0 } else if now >= app.looked { app.rest = Some(services::memory()); app.looked = now + 60.0 } } else { app.looked = 0.0 }
            if let Some((t, _)) = app.bye { again = Some(again.unwrap_or(1.0).min((t - now).max(0.0))) }
            if let Some(a) = app.made(n, now) { again = Some(again.unwrap_or(1.0).min(a)) }
            if let Some(a) = app.round(n, now) { again = Some(again.unwrap_or(1.0).min(a)) }
            if let Some(a) = app.job(n, now) { again = Some(again.unwrap_or(1.0).min(a)) }
            app.messages(n, false);
            let (set, plain) = (app.set, app.plain);
            if let Some(a) = app.shots.run(n, &set, plain) { again = Some(again.unwrap_or(1.0).min(a)) }
            if let Some(a) = app.tools.run(n, &set) { again = Some(again.unwrap_or(1.0).min(a)) }
            app.day.run(n, &set);
            app.used.run(n);
            app.tally.run(n, &set);
            if let Some(a) = app.read.run(n, &set) { again = Some(again.unwrap_or(1.0).min(a)) }
            if let Some(a) = app.pad.run(n, &set) { again = Some(again.unwrap_or(1.0).min(a)) }
            if let Some(a) = app.idle.run(n) { again = Some(again.unwrap_or(1.0).min(a)) }
            if let Some(a) = app.peer.run(n, &set) { again = Some(again.unwrap_or(1.0).min(a)) }
            if let Some(a) = app.aim.run(n) { again = Some(again.unwrap_or(1.0).min(a)) }
            if let Some(a) = app.seek.run(n, &set) { again = Some(again.unwrap_or(1.0).min(a)) }
            app.tint(n);
            if let Some(a) = app.wall.run(n) { again = Some(again.unwrap_or(1.0).min(a)) }
            // Turned over on the page itself: it stays so.
            if n.m.view == noon::model::View::Page(Page::Cal) && n.d.kit.diary.turned.take().is_some_and(|w| w != app.set.week) { app.set.week ^= true; app.set.write() }
            if let Some(a) = app.easel(n, now) { again = Some(again.unwrap_or(1.0).min(a)) }
            if let Some(a) = app.prefs(n) { again = Some(again.unwrap_or(1.0).min(a)) }
            // While the desktop is in front, near and far things follow the mouse.
            if let Some(l) = &mut app.layer && l.way == Way::Moving {
                let front = unsafe { GetForegroundWindow() };
                if matches!(win::class_of(front).as_str(), "Progman" | "WorkerW") {
                    let mut p = POINT::default();
                    unsafe { let _ = GetCursorPos(&mut p); }
                    let f = l.plan().frame;
                    l.look((p.x as f32 / f.sw * 2.0 - 1.0).clamp(-1.0, 1.0), (p.y as f32 / f.sh * 2.0 - 1.0).clamp(-1.0, 1.0), now);
                    again = Some(again.unwrap_or(1.0).min(0.08));
                }
            }
            if let Some(a) = crate::gfx::rest() { again = Some(again.unwrap_or(1.0).min(a)) }
            if let Some(ms) = n.took() { if app.frames.len() < 4000 { app.frames.push(ms) } }
            again
        });
        match r {
            Ok(()) => break Ok(()),
            // The graphics driver restarted, or something in drawing is not liked here: begin anew, and simpler each time.
            Err(e) if errors < 4 => {
                errors += 1;
                log(&format!("drawing: {e:?}; again, try {errors}"));
                app.rescue(n.now());
                app.shots.rescue(&mut n);
                (app.prefs, app.easel) = (None, None);
                if errors > 1 { n.simpler() }
                n.rebuild();
                if app.layer.as_ref().is_some_and(|l| l.way == Way::Moving) { app.layer(n.now()) }
            }
            Err(e) => break Err(e),
        }
    };
    app.pad.keep(&n);
    app.read.keep(&n);
    app.used.keep(&mut n);
    app.report(&n);
    win::tray(n.feel(), false, 1, "");
    // Nobody shows messages now: Windows does again. In a game nobody should.
    if !app.leaving { app.messages(&mut n, true) }
    app.rescue(n.now());
    app.shots.rescue(&mut n);
    (app.prefs, app.easel, app.layer, app.sides) = (None, None, None, Sides::default());
    if r.is_ok() && !app.leaving && let Some(h) = &app.here { h.settled() }
    written();
    log("stop");
    r
}
