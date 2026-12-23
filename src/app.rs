//! Puts the parts together: settings, the notch, the desktop layer and the report.
use crate::desk::{Layer, Painter, Pic, Scene, Way};
use crate::gfx::{CARD, Device, Need};
use crate::prefs::{self, Facts, Prefs, Want};
use crate::studio::Studio;
use crate::win::{self, Ev, Item, Manner, Notch};
use crate::card::{self, Answer, Ask};
use crate::game::{self, Watch};
use crate::{services, setup, shot, update};
use std::path::PathBuf;
use noon::dates::Date;
use noon::layout::Desk;
use noon::model::{Hud, Tuck};
use noon::release::{Home, Start, VERSION, newer};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::ShellExecuteW;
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
    println!("{s}");
}
pub fn sorry(e: &windows::core::Error) { tell(&format!("Noon could not start.\n\n{e}")) }
fn tell(s: &str) { unsafe { MessageBoxW(None, &HSTRING::from(s), w!("Noon"), MB_OK | MB_ICONERROR); } }

/// Writes to a side file first, so a crash or a full disk never leaves half a file.
pub fn keep(name: &str, text: &str) { let p = folder().join(name); let t = p.with_extension("new"); if std::fs::write(&t, text).is_ok() { let _ = std::fs::rename(&t, &p); } }

#[derive(Clone, Copy, PartialEq)]
pub struct Settings { pub rtl: bool, pub pill: bool, pub tuck: Tuck, pub click: bool, pub volume: bool, pub lang: bool, pub caps: bool, pub num: bool, pub power: bool, pub song: bool, pub stay: u8, pub game: bool, pub desk: bool, pub pic: Pic, pub motion: bool, pub auto: bool, pub card: bool }
impl Default for Settings { fn default() -> Self { Self { rtl: true, pill: false, tuck: Tuck::Line, click: false, volume: true, lang: true, caps: true, num: true, power: true, song: true, stay: 1, game: true, desk: true, pic: Pic::Dawn, motion: false, auto: true, card: false } } }
impl Settings {
    fn read(text: &str) -> Self {
        let mut s = Self::default();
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
                "motion" => s.motion = v == "on",
                "updates" => s.auto = on,
                "card" => s.card = v == "on",
                "picture" => s.pic = match v { "night" => Pic::Night, "own" => Pic::Own, _ => Pic::Dawn },
                _ => {}
            }
        }
        s
    }
    fn text(&self) -> String {
        let on = |v| if v { "on" } else { "off" };
        [
            ("language", if self.rtl { "he" } else { "en" }), ("shape", if self.pill { "pill" } else { "attached" }), ("rest", match self.tuck { Tuck::Line => "line", Tuck::Gone => "hidden", Tuck::Full => "full" }), ("opens", if self.click { "click" } else { "hover" }),
            ("volume", on(self.volume)), ("keyboard", on(self.lang)), ("caps", on(self.caps)), ("num", on(self.num)), ("stay", ["short", "usual", "long"][self.stay as usize]), ("power", on(self.power)), ("song", on(self.song)), ("game", on(self.game)),
            ("desk", on(self.desk)), ("picture", match self.pic { Pic::Dawn => "dawn", Pic::Night => "night", Pic::Own => "own" }), ("motion", on(self.motion)), ("updates", on(self.auto)), ("card", on(self.card)),
        ].iter().map(|(k, v)| format!("{k} {v}\n")).collect()
    }
    fn write(&self) { keep("settings.txt", &self.text()) }
    fn manner(&self) -> Manner { Manner { rtl: self.rtl, pill: self.pill, tuck: self.tuck, by_click: self.click, volume: self.volume, lang: self.lang, caps: self.caps, num: self.num, power: self.power, song: self.song, stay: [0.65, 1.0, 1.9][self.stay as usize] } }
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
    set: Settings, doc: Desk, layer: Option<Layer>, tried: Vec<(Way, String)>, minute: (u16, u16), plain: bool, frames: Vec<f32>, studio: Option<Studio>, prefs: Option<Prefs>,
    key: (i32, i32, u32, String), here: Option<Home>, ask: Option<std::sync::mpsc::Sender<()>>, leaving: bool,
    /// Watching for games, what is remembered of them, and when to make way for one.
    watch: Watch, games: noon::games::Notes, bye: Option<(f64, u32)>,
    /// Memory while everything rests, and when it was last looked at.
    rest: Option<(usize, usize)>, looked: f64, lost: f64,
}
impl App {
    /// What the desktop layer depends on. Windows reports many changes; only these matter.
    fn key(&self) -> (i32, i32, u32, String) { unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN), windows::Win32::UI::HiDpi::GetDpiForSystem(), if self.set.pic == Pic::Own { crate::desk::wallpaper() } else { String::new() }) } }
    fn screen() -> ((f32, f32), f32) { unsafe { ((GetSystemMetrics(SM_CXSCREEN) as f32, GetSystemMetrics(SM_CYSCREEN) as f32), windows::Win32::UI::HiDpi::GetDpiForSystem() as f32 / 96.0) } }
    fn today() -> ((u16, u16), Date) { let n = services::now(); ((n.h, n.m), Date { y: n.y, m: n.mo as u32, d: n.d as u32 }) }
    fn painter(&self) -> Result<Painter> {
        let ((w, h), unit) = Self::screen();
        let dev = Device::new(Need::All)?;
        let scene = Scene::load(&dev.pics, self.set.pic, ((w.max(h) * 1.05) as u32).max(1600))?;
        let mut p = Painter::new(dev, scene, (w, h), unit, self.doc.clone(), self.set.rtl)?;
        (p.time, p.date) = Self::today();
        Ok(p)
    }
    fn edit(&mut self, n: &mut Notch) {
        if self.studio.is_some() { return }
        let now = n.now();
        n.m.close(now);
        match self.painter().and_then(|p| Studio::open(p, self.plain)) { Ok(s) => self.studio = Some(s), Err(e) => log(&format!("editor: {e:?}")) }
    }
    /// Lets the edit screen work. Saves and shows the result when it closes.
    fn studio(&mut self, now: f64) {
        let Some(s) = &mut self.studio else { return };
        let open = s.run().unwrap_or_else(|e| { log(&format!("editor: {e:?}")); false });
        if *s.doc() != self.doc { self.doc = s.doc().clone(); keep("desk.txt", &self.doc.write()) }
        if open { return }
        self.studio = None;
        if !self.set.desk { self.set.desk = true; self.set.write() }
        match &mut self.layer { Some(l) => { l.plan().doc = self.doc.clone(); if let Err(e) = l.refresh() { log(&format!("desktop: {e:?}")) } } None => self.layer(now) }
    }
    fn layer(&mut self, now: f64) {
        self.layer = None;
        self.key = self.key();
        if !self.set.desk { return }
        // At the start of Windows its desktop may not be there yet. It tells us when it is.
        if crate::desk::find_place().is_none() { log("no desktop yet"); return }
        // Ways that already failed here are not tried again.
        for way in if self.set.motion { [Way::Moving, Way::Still] } else { [Way::Still, Way::Moving] } {
            if self.tried.iter().any(|t| t.0 == way) { continue }
            let made = match way {
                Way::Moving => self.painter().and_then(|p| Layer::moving(p, now)),
                Way::Still => { let ((size, unit), (time, date)) = (Self::screen(), Self::today()); Layer::still(self.set.pic, size, unit, self.doc.clone(), self.set.rtl, time, date, now) }
            };
            match made {
                Ok(l) => { log(&format!("desktop layer: {way:?}")); (self.layer, self.minute) = (Some(l), Self::today().0); return }
                Err(e) => { log(&format!("desktop layer {way:?} failed: {e:?}")); self.tried.push((way, format!("error {e:?}"))) }
            }
        }
    }
    fn report(&self, n: &Notch) {
        let mut s = format!("Noon {VERSION}, installed: {}\nThis file holds only technical facts about Windows. No names, files or pictures.\n\n", if self.here.is_some() { "yes" } else { "no" });
        s += &format!("Windows: {} {} build {}.{}\n", reg(w!("ProductName")), reg(w!("DisplayVersion")), reg(w!("CurrentBuildNumber")), reg(w!("UBR")));
        s += &format!("Graphics: {}\nScreen: {}x{}, scale {}\n", if n.card.is_empty() { "not used yet" } else { &n.card }, unsafe { GetSystemMetrics(SM_CXSCREEN) }, unsafe { GetSystemMetrics(SM_CYSCREEN) }, n.scale());
        s += &format!("Notch: {}\n", n.how());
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
        (self.prefs, self.studio) = (None, None);
        n.game(true);
        self.bye = Some((n.now() + noon::model::GAME_SAYS + 0.5, pid));
    }
    fn away(&mut self, n: &Notch, pid: u32) -> bool {
        let mut a = vec!["--wait".to_string(), "--game".into(), pid.to_string()];
        if n.d.timer.active() { a.extend(["--timer".into(), game::timer_text(&n.d.timer)]) }
        self.leaving = setup::again(&a);
        if self.leaving && let Some(h) = &self.here { h.settled() }
        self.leaving
    }
    /// The right click on the tray icon: only the way in and the way out.
    fn menu(&mut self, n: &mut Notch) {
        let t = |a: &'static str, b: &'static str| if self.set.rtl { a } else { b };
        let ready = n.d.update.as_ref().map(|v| if self.set.rtl { format!("עדכן עכשיו לגרסה {v}") } else { format!("Update now to {v}") });
        let mut items = vec![Item::Do(1, t("הגדרות", "Settings")), Item::Do(4, t("מצב משחק", "Game mode")), Item::Line, Item::Do(2, t("יציאה", "Quit"))];
        if let Some(r) = &ready { items.insert(0, Item::Do(3, r)) }
        match win::menu(n.feel(), &items, self.set.rtl) { 1 => win::note(Ev::Settings), 2 => win::note(Ev::Quit), 3 => win::note(Ev::Update), 4 => self.play(n, 0), _ => {} }
    }
    fn facts(&self, n: &Notch) -> Facts {
        // All that is ours, also what Windows put aside: the strict number. Whole tenths, so the window is drawn again only when a number on it really changes.
        let round = |b: usize| b / 104_857 * 104_857;
        Facts { set: self.set, startup: self.here.as_ref().map(|_| setup::starts_with_windows()), updates: self.ask.is_some(), ready: n.d.update.clone(), rest: self.rest.map(|r| round(r.1)), games: self.games.clone(), now: round(services::memory().1) }
    }
    /// Lets the settings window work and does what was pressed there. Returns when it wants to be asked again.
    fn prefs(&mut self, n: &mut Notch) -> Option<f64> {
        let f = self.facts(n);
        let (wants, again) = match self.prefs.as_mut()?.run(&f) { Ok(r) => r, Err(e) => { log(&format!("settings: {e:?}")); self.prefs = None; return None } };
        for w in wants { self.want(w, n) }
        if self.prefs.is_none() { n.tidy() }
        self.prefs.as_ref().map(|_| again)
    }
    fn want(&mut self, w: Want, n: &mut Notch) {
        let (now, was) = (n.now(), self.set);
        let s = &mut self.set;
        match w {
            Want::Page(_) => {}
            Want::Close => self.prefs = None,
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
            Want::Desk => s.desk ^= true,
            Want::Pic(p) => (s.pic, s.desk) = (p, true),
            Want::Motion => s.motion ^= true,
            Want::Card => s.card ^= true,
            Want::Auto => { s.auto ^= true; update::AUTO.store(s.auto, std::sync::atomic::Ordering::Relaxed) }
            Want::Startup => setup::start_with_windows(!setup::starts_with_windows()),
            Want::Check => if let Some(a) = &self.ask { let _ = a.send(()); },
            Want::Update => win::note(Ev::Update),
            Want::Edit => { self.prefs = None; self.edit(n) }
            Want::Report => { self.report(n); unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(folder().join("report.txt").as_os_str()), None, None, SW_SHOWNORMAL); } }
            // These run on their own, so they can close this one.
            Want::Install => if let Ok(me) = std::env::current_exe() { let _ = std::process::Command::new(me).arg("--setup").spawn(); },
            Want::Remove => { self.prefs = None; setup::launch(&["--uninstall"]); }
            Want::Quit => win::note(Ev::Quit),
        }
        let set = self.set;
        if set == was { return }
        set.write();
        if set.manner() != was.manner() { n.behave(set.manner()) }
        // Turning a moment on shows what it looks like, and where.
        let on = |a: bool, b: bool| a && !b;
        let show = if on(set.volume, was.volume) || set.stay != was.stay { Some(Hud::Volume) } else if on(set.lang, was.lang) { Some(Hud::Lang) } else if on(set.caps, was.caps) { Some(Hud::Caps) } else if on(set.num, was.num) { Some(Hud::Num) } else if on(set.power, was.power) { Some(if n.d.battery.is_some_and(|b| b.1) { Hud::Charge } else { Hud::Unplugged }) } else { None };
        if let Some(h) = show { n.example(h) }
        if set.card != was.card {
            CARD.store(set.card, std::sync::atomic::Ordering::Relaxed);
            n.rebuild();
            if set.motion { self.layer(now) }
        }
        if (set.desk, set.pic, set.motion) != (was.desk, was.pic, was.motion) { if set.motion != was.motion { self.tried.clear() } self.layer(now) }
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

pub fn start() -> Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let has = |k: &str| a.iter().position(|x| x == k);
    let get = |i: usize| a.get(i).map_or("", |s| s.as_str());
    let set = Settings::read(&std::fs::read_to_string(folder().join("settings.txt")).unwrap_or_default());
    let timer = has("--timer").and_then(|i| game::timer_read(get(i + 1)));
    // Game mode needs nothing of what follows.
    if let Some(i) = has("--game") { return if setup::only(10_000)? { game::rest(get(i + 1).parse().unwrap_or(0), set.rtl, timer) } else { Ok(()) } }
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
    if let Some(i) = has("--shot") { return shot::run(get(i + 1), get(i + 2).parse().unwrap_or(1.0), get(i + 3).parse().ok()) }
    if let Some(i) = has("--desk") { return shot::desk(get(i + 1)) }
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
    if let Some(h) = &here {
        if h.starting(VERSION) == Start::WentBack { log("this version did not get through its start; back to the one before"); setup::launch(&["--wait", "--back"]); return Ok(()) }
        if set.auto && let Some(v) = h.waiting(VERSION) && h.update().is_ok() { if setup::launch(&["--wait", "--updated"]) { log("updating"); return Ok(()) } h.back(&v); }
        #[cfg(debug_assertions)]
        if std::env::var("NOON_CRASH").is_ok_and(|v| v == VERSION) { log("pretending to crash"); std::process::exit(3) }
    }
    #[cfg(debug_assertions)]
    if let Some(i) = has("--fake") { crate::fake::start(get(i + 1) == "raised") }
    let plain = has("--plain").is_some();
    let mut n = Notch::new(set.manner(), plain)?;
    let doc = Desk::read(&std::fs::read_to_string(folder().join("desk.txt")).unwrap_or_default());
    let mut app = App { set, doc, layer: None, tried: vec![], minute: (99, 99), plain, frames: vec![], studio: None, prefs: None, key: Default::default(), here, ask: None, leaving: false, watch: if has("--back-by-hand").is_some() { Watch::but_not_this() } else { Watch::default() }, games: game::notes(), bye: None, lost: -99.0, rest: None, looked: 0.0 };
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
    #[cfg(debug_assertions)]
    let mut script_menu = has("--menu").is_some();
    app.layer(n.now());
    app.report(&n);
    let mut errors = 0;
    let r = loop {
        let r = win::run(&mut n, |n, ev| {
            let now = n.now();
            if script && !opened && now > 1.0 { opened = true; n.m.open(noon::model::Page::Home, true, now); }
            #[cfg(debug_assertions)]
            if script_menu && now > 1.0 { script_menu = false; win::note(Ev::Tray) }
            if script_edit && now > 1.0 { script_edit = false; app.edit(n) }
            if show_settings && now > 0.5 { show_settings = false; win::note(Ev::Settings) }
            if back && now > 0.8 { back = false; n.game(false) }
            if let Some((t, pid)) = app.bye { if now >= t { app.bye = None; if app.away(n, pid) { win::note(Ev::Quit); return Some(0.0) } } }
            if now > 0.8 && let Some(s) = hello.take() { n.say("check", s) }
            // Ten good seconds: this version stays.
            if now > 10.0 && !settled { settled = true; if let Some(h) = &app.here { h.settled(); let _ = setup::list(h); } }
            if until.is_some_and(|u| now > u) { win::note(Ev::Quit) }
            let mut again: Option<f64> = until.map(|_| 0.05);
            for e in ev {
                match e {
                    Ev::Tray => { app.menu(n); again = Some(0.0) }
                    Ev::Settings => match &app.prefs { Some(p) => p.front(), None => match Prefs::open(app.set.rtl, app.plain) { Ok(p) => app.prefs = Some(p), Err(e) => log(&format!("settings: {e:?}")) } },
                    Ev::Hotkey(win::KEY_EDIT) => app.edit(n),
                    Ev::Hotkey(win::KEY_GAME) => app.play(n, 0),
                    Ev::Update => if app.update(n) { win::note(Ev::Quit); again = Some(0.0) },
                    Ev::Screen => if app.key() != app.key { log("the screen changed"); if app.studio.is_some() { app.studio = None } app.layer(now) },
                    // Not at any price: should Windows keep asking, once in ten seconds is enough.
                    Ev::Lost => if app.layer.is_some() && now > app.lost + 10.0 { app.lost = now; log("Windows lost the desktop picture; drawing it again"); app.layer(now) },
                    Ev::Colors => { win::tray(n.feel(), true, 1, "Noon"); app.tried.clear(); app.layer(now) }
                    Ev::Beat => {
                        // A timer that runs is not taken away by itself.
                        if app.set.game && !n.d.timer.run && let Some(pid) = app.watch.look(now, &mut app.games) { app.play(n, pid) }
                        let t = services::now();
                        let gone = app.layer.as_ref().is_some_and(|l| l.gone());
                        if gone { log("the desktop layer was closed by Windows; back again"); app.layer(now) }
                        if let Some(l) = &mut app.layer {
                            if (t.h, t.m) != app.minute {
                                app.minute = (t.h, t.m);
                                if let Some(s) = &mut app.studio { s.time(app.minute) }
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
            if n.asleep() && app.prefs.is_none() && app.studio.is_none() { if app.looked == 0.0 { app.looked = now + 8.0 } else if now >= app.looked { app.rest = Some(services::memory()); app.looked = now + 60.0 } } else { app.looked = 0.0 }
            if let Some((t, _)) = app.bye { again = Some(again.unwrap_or(1.0).min((t - now).max(0.0))) }
            if let Some(a) = app.prefs(n) { again = Some(again.unwrap_or(1.0).min(a)) }
            if app.studio.is_some() { app.studio(now); if app.studio.is_none() { n.tidy() } again = Some(again.unwrap_or(1.0).min(0.5)) }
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
            if let Some(ms) = n.took() { if app.frames.len() < 4000 { app.frames.push(ms) } }
            again
        });
        match r {
            Ok(()) => break Ok(()),
            // The graphics driver restarted, or something in drawing is not liked here: begin anew, and simpler each time.
            Err(e) if errors < 4 => {
                errors += 1;
                log(&format!("drawing: {e:?}; again, try {errors}"));
                (app.prefs, app.studio) = (None, None);
                if errors > 1 { n.simpler() }
                n.rebuild();
                if app.layer.as_ref().is_some_and(|l| l.way == Way::Moving) { app.layer(n.now()) }
            }
            Err(e) => break Err(e),
        }
    };
    app.report(&n);
    win::tray(n.feel(), false, 1, "");
    (app.studio, app.prefs, app.layer) = (None, None, None);
    if r.is_ok() && !app.leaving && let Some(h) = &app.here { h.settled() }
    log("stop");
    r
}
