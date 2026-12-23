//! Puts the parts together: settings, tray menu, the notch, the desktop layer and the report.
use crate::desk::{Layer, Painter, Pic, Scene, Way};
use crate::gfx::Device;
use crate::studio::Studio;
use crate::win::{self, Ev, Item, Notch};
use crate::card::{self, Answer, Ask};
use crate::{services, setup, shot, update};
use std::path::PathBuf;
use std::rc::Rc;
use noon::dates::Date;
use noon::layout::{Desk, FACES};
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
fn keep(name: &str, text: &str) { let p = folder().join(name); let t = p.with_extension("new"); if std::fs::write(&t, text).is_ok() { let _ = std::fs::rename(&t, &p); } }

struct Settings { rtl: bool, pill: bool, desk: bool, pic: Pic, auto: bool }
impl Settings {
    fn read() -> Self {
        let mut s = Self { rtl: true, pill: false, desk: true, pic: Pic::Dawn, auto: true };
        for l in std::fs::read_to_string(folder().join("settings.txt")).unwrap_or_default().lines() {
            match l.split_once(' ') {
                Some(("language", v)) => s.rtl = v != "en",
                Some(("shape", v)) => s.pill = v == "pill",
                Some(("desk", v)) => s.desk = v != "off",
                Some(("updates", v)) => s.auto = v != "off",
                Some(("picture", v)) => s.pic = match v { "night" => Pic::Night, "own" => Pic::Own, _ => Pic::Dawn },
                _ => {}
            }
        }
        s
    }
    fn write(&self) {
        keep("settings.txt", &format!("language {}\nshape {}\ndesk {}\npicture {}\nupdates {}\n", if self.rtl { "he" } else { "en" }, if self.pill { "pill" } else { "attached" }, if self.desk { "on" } else { "off" }, match self.pic { Pic::Dawn => "dawn", Pic::Night => "night", Pic::Own => "own" }, if self.auto { "on" } else { "off" }));
    }
}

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

struct App { set: Settings, doc: Desk, layer: Option<Layer>, dev: Rc<Device>, tried: Vec<(Way, String)>, minute: (u16, u16), plain: bool, frames: Vec<f32>, studio: Option<Studio>, key: (i32, i32, u32, String), here: Option<Home>, ask: Option<std::sync::mpsc::Sender<()>>, leaving: bool }
impl App {
    /// What the desktop layer depends on. Windows reports many changes; only these matter.
    fn key(&self) -> (i32, i32, u32, String) { unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN), windows::Win32::UI::HiDpi::GetDpiForSystem(), if self.set.pic == Pic::Own { crate::desk::wallpaper() } else { String::new() }) } }
    fn painter(&self) -> Result<Painter> {
        let (w, h, unit) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN), windows::Win32::UI::HiDpi::GetDpiForSystem() as f32 / 96.0) };
        let scene = Scene::load(&self.dev, self.set.pic, ((w.max(h) as f32 * 1.05) as u32).max(1600))?;
        let mut p = Painter::new(self.dev.clone(), scene, (w as f32, h as f32), unit, self.doc.clone(), self.set.rtl)?;
        let n = services::now();
        (p.time, p.date) = ((n.h, n.m), Date { y: n.y, m: n.mo as u32, d: n.d as u32 });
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
        match &mut self.layer { Some(l) => { l.p.doc = self.doc.clone(); if let Err(e) = l.refresh() { log(&format!("desktop: {e:?}")) } } None => self.layer(now) }
    }
    fn layer(&mut self, now: f64) {
        self.layer = None;
        self.key = self.key();
        if !self.set.desk { return }
        // Ways that already failed here are not tried again.
        for way in [Way::Composed, Way::Plain] {
            if self.tried.iter().any(|t| t.0 == way) || self.plain && way == Way::Composed { continue }
            let made = self.painter().and_then(|p| Layer::new(p, way, now));
            match made {
                Ok(l) => { log(&format!("desktop layer: {way:?}")); self.layer = Some(l); return }
                Err(e) => { log(&format!("desktop layer {way:?} failed: {e:?}")); self.tried.push((way, format!("error {e:?}"))) }
            }
        }
    }
    fn report(&self, n: &Notch) {
        let mut s = format!("Noon {VERSION}, installed: {}\nThis file holds only technical facts about Windows. No names, files or pictures.\n\n", if self.here.is_some() { "yes" } else { "no" });
        s += &format!("Windows: {} {} build {}.{}\n", reg(w!("ProductName")), reg(w!("DisplayVersion")), reg(w!("CurrentBuildNumber")), reg(w!("UBR")));
        s += &format!("Graphics: {}\nScreen: {}x{}, scale {}\n", self.dev.gpu, unsafe { GetSystemMetrics(SM_CXSCREEN) }, unsafe { GetSystemMetrics(SM_CYSCREEN) }, n.scale());
        s += &format!("Notch: {}, blur {}\n", n.how(), n.blurs());
        if self.frames.len() > 20 {
            let mut f = self.frames.clone();
            f.sort_by(f32::total_cmp);
            let at = |p: f32| f[((f.len() - 1) as f32 * p) as usize];
            s += &format!("Motion: {} frames, usual {:.1} ms, slowest 1% {:.1} ms\n", f.len(), at(0.5), at(0.99));
        }
        match &self.layer {
            Some(l) => {
                s += &format!("Desktop layer: {:?}, raised {}, seen on screen: {}\n", l.way, l.place.raised, l.verdict.map_or("not known yet (a window covers the desktop)".into(), |v| format!("{:.0}%", v * 100.0)));
                for t in &self.tried { s += &format!("Tried before: {:?}: {}\n", t.0, t.1) }
                s += &format!("\nDesktop windows:\n{}", l.place.tree);
            }
            None => { s += if self.set.desk { "Desktop layer: none\n" } else { "Desktop layer: turned off\n" }; for t in &self.tried { s += &format!("Tried: {:?}: {}\n", t.0, t.1) } }
        }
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
    fn menu(&mut self, n: &mut Notch) -> bool {
        let he = self.set.rtl;
        let t = |a: &'static str, b: &'static str| if he { a } else { b };
        let now_face = self.doc.els.iter().find(|e| e.kind == noon::layout::Kind::Clock).map_or("", |e| e.font);
        let faces = FACES.iter().enumerate().map(|(i, f)| Item::Do(100 + i, if he { f.he } else { f.en }, f.id == now_face)).collect();
        let ready = n.d.update.as_ref().map(|v| if he { format!("עדכן עכשיו לגרסה {v}") } else { format!("Update now to {v}") });
        let mut items = vec![
            Item::Do(1, t("שעון עומק מאחורי האייקונים", "Depth clock behind the icons"), self.set.desk),
            Item::Do(11, t("ערוך שעון, תאריך וטקסט\tCtrl+Alt+E", "Edit clock, date and text\tCtrl+Alt+E"), false),
            Item::More(t("תמונה", "Picture"), vec![Item::Do(2, t("זריחה", "Sunrise"), self.set.pic == Pic::Dawn), Item::Do(3, t("לילה", "Night"), self.set.pic == Pic::Night), Item::Do(4, t("הרקע שלי, בלי עומק בינתיים", "My wallpaper, no depth yet"), self.set.pic == Pic::Own)]),
            Item::More(t("גופן השעון", "Clock face"), faces),
            Item::Line,
            Item::More(t("צורה", "Shape"), vec![Item::Do(5, t("צמוד לקצה", "Attached to the edge"), !self.set.pill), Item::Do(6, t("גלולה צפה", "Floating pill"), self.set.pill)]),
            Item::More("שפה / Language", vec![Item::Do(7, "עברית", he), Item::Do(8, "English", !he)]),
            Item::Line,
        ];
        if self.here.is_some() {
            items.push(Item::Do(12, t("הפעלה עם Windows", "Start with Windows"), setup::starts_with_windows()));
            if self.ask.is_some() { items.push(Item::Do(13, t("עדכון אוטומטי", "Update by itself"), self.set.auto)); items.push(Item::Do(14, t("בדוק עדכונים", "Check for updates"), false)) }
        } else { items.push(Item::Do(15, t("התקן את Noon...", "Install Noon..."), false)) }
        items.extend([Item::Line, Item::Do(9, t("דוח בדיקה", "Test report"), false), Item::Do(10, t("יציאה", "Quit"), false)]);
        if let Some(r) = &ready { items.insert(0, Item::Line); items.insert(0, Item::Do(16, r, false)) }
        let c = win::menu(n.feel(), &items, he);
        let now = n.now();
        match c {
            1 => { self.set.desk = !self.set.desk; self.layer(now) }
            2..=4 => { self.set.pic = [Pic::Dawn, Pic::Night, Pic::Own][c - 2]; self.set.desk = true; self.layer(now) }
            5 | 6 => { self.set.pill = c == 6; n.pill(c == 6) }
            7 | 8 => { self.set.rtl = c == 7; n.language(c == 7); if let Some(l) = &mut self.layer { l.p.he = c == 7; let _ = l.refresh(); } }
            9 => { self.report(n); unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(folder().join("report.txt").as_os_str()), None, None, SW_SHOWNORMAL); } }
            10 => return true,
            11 => { self.edit(n); return false }
            12 => { setup::start_with_windows(!setup::starts_with_windows()); return false }
            13 => { self.set.auto = !self.set.auto; update::AUTO.store(self.set.auto, std::sync::atomic::Ordering::Relaxed) }
            14 => { if let Some(a) = &self.ask { let _ = a.send(()); } return false }
            // On its own, so it can close this one and put the installed one in its place.
            15 => { if let Ok(me) = std::env::current_exe() { let _ = std::process::Command::new(me).arg("--setup").spawn(); } return false }
            16 => return self.update(n),
            c if c >= 100 => {
                if let (Some(f), Some(e)) = (FACES.get(c - 100), self.doc.els.iter_mut().find(|e| e.kind == noon::layout::Kind::Clock)) { e.font = f.id }
                keep("desk.txt", &self.doc.write());
                if let Some(l) = &mut self.layer { l.p.doc = self.doc.clone(); let _ = l.refresh(); }
            }
            _ => return false,
        }
        self.set.write();
        false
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
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
    let a: Vec<String> = std::env::args().collect();
    let has = |k: &str| a.iter().position(|x| x == k);
    let get = |i: usize| a.get(i).map_or("", |s| s.as_str());
    if let Some(i) = has("--shot") { return shot::run(get(i + 1), get(i + 2).parse().unwrap_or(1.0), get(i + 3).parse().ok()) }
    if let Some(i) = has("--desk") { return shot::desk(get(i + 1)) }
    setup::follow_first_test();
    let set = Settings::read();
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
    let dev = Rc::new(Device::new()?);
    let plain = has("--plain").is_some();
    let mut n = Notch::new(dev.clone(), set.rtl, set.pill, plain)?;
    let doc = Desk::read(&std::fs::read_to_string(folder().join("desk.txt")).unwrap_or_default());
    let mut app = App { set, doc, layer: None, dev, tried: vec![], minute: (99, 99), plain, frames: vec![], studio: None, key: Default::default(), here, ask: None, leaving: false };
    log(&format!("notch: {}", n.how()));
    win::tray(n.feel(), true);
    update::AUTO.store(app.set.auto, std::sync::atomic::Ordering::Relaxed);
    let feed = update::feed();
    if let (Some(h), false) = (setup::here(), feed.is_empty()) { app.ask = Some(update::start(feed, h, n.post.clone())) }
    let he = app.set.rtl;
    let mut hello = if has("--welcome").is_some() { Some(if he { "מותקן ומוכן".to_string() } else { "Noon is ready".into() }) } else if has("--updated").is_some() { Some(if he { format!("עודכן לגרסה {VERSION}") } else { format!("Updated to {VERSION}") }) } else if has("--back").is_some() { Some(if he { format!("חזרנו לגרסה {VERSION}") } else { format!("Back to {VERSION}") }) } else { None };
    let mut settled = false;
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
            if now > 0.8 && let Some(s) = hello.take() { n.say("check", s) }
            // Ten good seconds: this version stays.
            if now > 10.0 && !settled { settled = true; if let Some(h) = &app.here { h.settled(); let _ = setup::list(h); } }
            if until.is_some_and(|u| now > u) { win::note(Ev::Quit) }
            let mut again: Option<f64> = until.map(|_| 0.05);
            for e in ev {
                match e {
                    Ev::Tray | Ev::TrayKey => if app.menu(n) { win::note(Ev::Quit); again = Some(0.0) },
                    Ev::Hotkey(win::KEY_EDIT) => app.edit(n),
                    Ev::Update => if app.update(n) { win::note(Ev::Quit); again = Some(0.0) },
                    Ev::Screen => if app.key() != app.key { log("the screen changed"); if app.studio.is_some() { app.studio = None } app.layer(now) },
                    Ev::Colors => { win::tray(n.feel(), true); app.tried.clear(); app.layer(now) }
                    Ev::Beat => {
                        let t = services::now();
                        let gone = app.layer.as_ref().is_some_and(|l| l.gone());
                        if gone { log("the desktop layer was closed by Windows; back again"); app.layer(now) }
                        if let Some(l) = &mut app.layer {
                            if (t.h, t.m) != app.minute {
                                app.minute = (t.h, t.m);
                                if let Some(s) = &mut app.studio { s.time(app.minute) }
                                (l.p.time, l.p.date) = (app.minute, Date { y: t.y, m: t.mo as u32, d: t.d as u32 });
                                if let Err(e) = l.refresh() { log(&format!("clock: {e:?}")) }
                            }
                            if let Some(v) = l.check(now) {
                                log(&format!("desktop layer {:?}: {:.0}% seen", l.way, v * 100.0));
                                if v <= 0.6 { let way = l.way; app.tried.push((way, format!("not visible, {:.0}%", v * 100.0))); app.layer(now) }
                                app.report(n);
                            }
                        }
                    }
                    _ => {}
                }
            }
            if app.studio.is_some() { app.studio(now); again = Some(again.unwrap_or(1.0).min(0.5)) }
            // While the desktop is in front, near and far things follow the mouse.
            if let Some(l) = &mut app.layer && l.way == Way::Composed {
                let front = unsafe { GetForegroundWindow() };
                if matches!(win::class_of(front).as_str(), "Progman" | "WorkerW") {
                    let mut p = POINT::default();
                    unsafe { let _ = GetCursorPos(&mut p); }
                    let f = &l.p.frame;
                    l.look((p.x as f32 / f.sw * 2.0 - 1.0).clamp(-1.0, 1.0), (p.y as f32 / f.sh * 2.0 - 1.0).clamp(-1.0, 1.0), now);
                    again = Some(again.unwrap_or(1.0).min(0.08));
                }
            }
            if let Some(ms) = n.took() { if app.frames.len() < 4000 { app.frames.push(ms) } }
            again
        });
        match r {
            Ok(()) => break Ok(()),
            // The graphics driver restarted: start over with a new device.
            Err(e) if !app.dev.alive() || e.code().0 as u32 == 0x8899_000C => {
                log(&format!("graphics came back after {e:?}"));
                app.layer = None;
                app.studio = None;
                let dev = Rc::new(Device::new()?);
                app.dev = dev.clone();
                n.rebuild(dev)?;
                app.layer(n.now());
            }
            // Something in drawing is not liked here: try again the simple way before giving up.
            Err(e) if errors < 3 => { errors += 1; log(&format!("drawing: {e:?}; simpler now")); n.simpler(); if errors > 1 { n.rebuild(app.dev.clone())?; n.simpler() } }
            Err(e) => break Err(e),
        }
    };
    app.report(&n);
    win::tray(n.feel(), false);
    app.studio = None;
    app.layer = None;
    if r.is_ok() && !app.leaving && let Some(h) = &app.here { h.settled() }
    log("stop");
    r
}
