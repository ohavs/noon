//! The search, from the shortcut to what is opened. It is asleep until the shortcut: then a second, short Noon (`scout.rs`) tells which programs there are.
use crate::app::{Settings, log};
use crate::scout::{self, Mail, Program, Scout};
use crate::view::Act;
use crate::view::ask::{GREY, ORANGE, Row, Sign, USED};
use crate::win::{Ask, Ev, KEY_OPEN, Notch};
use noon::field::Go;
use noon::find;
use noon::model::{Page, View};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, GetForegroundWindow, SetForegroundWindow};

/// What a line does.
#[derive(Clone)]
enum Do { Program(String), Open(String), Copy(String), Timer(u32), Shot, Hue, Note, Rest, Preset(u16) }
/// So many lines are shown.
const ROWS: usize = 5;
#[derive(Default)]
pub struct Seek {
    shown: bool, took: Option<f64>, half: u16, scout: Option<Scout>, runs: u32,
    programs: Vec<Program>, wanted: Vec<u16>, does: Vec<Do>, presets: Vec<(u16, String)>,
    /// The number of the last question about files, when to ask it, and what came back for it.
    question: u32, at: Option<f64>, answered: bool, files: Vec<(String, bool)>,
    /// Something was opened, so the keyboard belongs to it. Should it not come, whoever had it before gets it back at this time.
    left: Option<f64>,
    /// The windows there were before that, and when to look for a new one.
    seen: Vec<isize>, look: f64, calm: u8,
}
impl Seek {
    pub fn on(&mut self, n: &mut Notch, set: &Settings, e: &Ev) {
        if !set.find { return }
        let t = n.now();
        let here = n.m.view == View::Page(Page::Find);
        match *e {
            Ev::Hotkey(KEY_OPEN) => if here { n.shut() } else { n.m.visit(Page::Find, true, t); n.escape(true); self.write(n) },
            Ev::Tool(Act::Ask) => self.write(n),
            Ev::Tool(Act::Take(i)) => self.take(n, set, i as usize),
            Ev::Tool(Act::Used(i)) => if let Some(p) = n.d.kit.ask.used.get(i as usize).and_then(|u| self.programs.get(u.0 as usize)) { let k = p.key.clone(); self.act(n, set, Do::Program(k)) },
            Ev::Blur if n.d.kit.ask.typing && n.m.is_open() && self.took.take().is_some_and(|k| t - k < 0.5) => n.focus(true),
            Ev::Blur => if n.d.kit.ask.typing { (n.d.kit.ask.typing, n.m.held) = (false, false); if n.m.is_open() { n.shut() } n.again() },
            Ev::Type(c, _) if n.d.kit.ask.typing => {
                let feel = n.feel();
                if n.d.kit.ask.field.typed(c, &mut self.half, || crate::services::pasted(feel)) { self.changed(n, set) }
            }
            Ev::Key(c, ..) if n.d.kit.ask.typing => {
                let k = &mut n.d.kit.ask;
                let (rtl, many) = (k.field.rtl().unwrap_or(set.rtl), k.rows.len());
                match VIRTUAL_KEY(c) {
                    VK_RETURN => { let i = k.sel; return if k.blank() { if !k.used.is_empty() { self.on(n, set, &Ev::Tool(Act::Used(0))) } } else { self.take(n, set, i) } }
                    VK_ESCAPE => return n.shut(),
                    VK_DOWN | VK_TAB if many > 0 => k.sel = (k.sel + 1) % many,
                    VK_UP if many > 0 => k.sel = (k.sel + many - 1) % many,
                    VK_LEFT => k.field.go(if rtl { Go::After } else { Go::Before }),
                    VK_RIGHT => k.field.go(if rtl { Go::Before } else { Go::After }),
                    VK_HOME => k.field.go(Go::Home), VK_END => k.field.go(Go::End),
                    VK_DELETE => { k.field.go(Go::Delete); return self.changed(n, set) }
                    _ => return,
                }
                n.again();
            }
            _ => {}
        }
    }
    fn write(&mut self, n: &mut Notch) { (n.d.kit.ask.typing, n.m.held, self.took, self.left) = (true, true, Some(n.now()), None); n.focus(false); n.again() }
    /// Other words: what is known shows at once, files a moment later.
    fn changed(&mut self, n: &mut Notch, set: &Settings) {
        self.question += 1;
        (self.at, self.answered) = (None, true);
        let q = n.d.kit.ask.field.text.trim().to_string();
        if set.seeks[1] && find::words(&q).is_some() && find::sum(&q).is_none() { (self.at, self.answered) = (Some(n.now() + 0.11), false) } else { self.files.clear() }
        n.d.kit.ask.sel = 0;
        self.look(n, set);
    }
    /// Puts together what goes with the words.
    fn look(&mut self, n: &mut Notch, set: &Settings) {
        let he = set.rtl;
        let k = &mut n.d.kit.ask;
        let q = k.field.text.trim().to_string();
        // What was chosen stays chosen when more comes.
        let was = k.rows.get(k.sel).map(|r| r.name.clone()).filter(|_| k.sel > 0);
        let mut all: Vec<((u8, u32), Row, Do)> = vec![];
        let icon = |icon: &'static str, c: u32, name: String, sub: &str| Row { sign: Sign::Icon(icon, c), name, sub: sub.into(), large: false };
        if !q.is_empty() {
            let copy = if he { "Enter מעתיק את התוצאה" } else { "Enter copies it" };
            if set.seeks[3] {
                if let Some(v) = find::sum(&q) { let s = find::number(v); all.push(((0, 0), Row { large: true, ..icon("calculator", ORANGE, s.clone(), copy) }, Do::Copy(s))) }
                else if let Some((v, u)) = find::turn(&q, he) { let s = find::number(v); all.push(((0, 0), Row { large: true, ..icon("calculator", ORANGE, format!("{s} {u}"), copy) }, Do::Copy(s))) }
            }
            if set.seeks[4] {
                if let Some(m) = find::timer(&q) { all.push(((0, 1), icon("timer", ORANGE, match (he, m) { (true, 1) => "טיימר לדקה".into(), (true, m) => format!("טיימר ל-{m} דקות"), (_, 1) => "Timer, one minute".into(), (_, m) => format!("Timer, {m} minutes") }, "Noon"), Do::Timer(m))) }
                if let Some(f) = find::fit(&q, if he { "צילום מסך" } else { "Screenshot" }, "צילום מסך screenshot snip") { all.push(((f * 4 + 1, 0), icon("camera", ORANGE, if he { "צילום מסך" } else { "Screenshot" }.into(), "Noon"), Do::Shot)) }
                if set.notes && let Some(f) = find::fit(&q, if he { "פתק חדש" } else { "New note" }, "פתק חדש new note") { all.push(((f * 4 + 1, 2), icon("sticky-note", ORANGE, if he { "פתק חדש" } else { "New note" }.into(), "Noon"), Do::Note)) }
                if let Some(f) = find::fit(&q, if he { "מסך המתנה" } else { "Idle screen" }, "מסך המתנה שומר מסך שעון גדול idle screen saver big clock") { all.push(((f * 4 + 1, 3), icon("monitor", ORANGE, if he { "מסך המתנה" } else { "Idle screen" }.into(), "Noon"), Do::Rest)) }
                for (i, (id, name)) in self.presets.iter().enumerate() { if let Some(f) = find::fit(&q, name, "פריסט פריסטים מצב הגדרות preset presets mode") { all.push(((f * 4, i as u32), icon("bookmark", ORANGE, name.clone(), if he { "פריסט" } else { "Preset" }), Do::Preset(*id))) } }
                if set.hue_key && let Some(f) = find::fit(&q, if he { "צבע מהמסך" } else { "Colour from the screen" }, "color picker pipette hex rgb טפטפת צבע") { all.push(((f * 4 + 1, 1), icon("pipette", ORANGE, if he { "צבע מהמסך" } else { "Colour from the screen" }.into(), "Noon"), Do::Hue)) }
            }
            if set.seeks[0] { for (i, p) in self.programs.iter().enumerate() { if let Some(f) = find::fit(&q, &p.name, "") { all.push(((f * 4, u32::MAX - p.worth), Row { sign: Sign::Program(i as u16), name: p.name.clone(), sub: if he { "תוכנה" } else { "Program" }.into(), large: false }, Do::Program(p.key.clone()))) } } }
            if set.seeks[2] { for p in &find::PLACES { let (name, other) = if he { (p.he, p.en) } else { (p.en, p.he) }; if let Some(f) = find::fit(&q, name, &format!("{other} {}", p.more)) { all.push(((f * 4 + 2, 0), icon(p.icon, GREY, name.into(), if he { "הגדרות Windows" } else { "Windows settings" }), Do::Open(format!("ms-settings:{}", p.to)))) } } }
            for (i, (p, dir)) in self.files.iter().enumerate() {
                let name = p.rsplit(['\\', '/']).next().unwrap_or(p);
                all.push(((find::fit(&q, name, "").unwrap_or(5) * 4 + 3, i as u32), Row { sign: Sign::File(p.clone(), *dir), name: name.into(), sub: find::folder(p, he), large: false }, Do::Open(p.clone())));
            }
        }
        all.sort_by_key(|a| a.0);
        // One place is for a file, however many programs go with the words.
        if let Some(i) = all.iter().position(|a| matches!(a.1.sign, Sign::File(..))) && i >= ROWS { let f = all.remove(i); all.insert(ROWS - 1, f) }
        all.truncate(ROWS);
        (k.rows, self.does) = all.into_iter().map(|(_, r, d)| (r, d)).unzip();
        k.sel = was.and_then(|w| k.rows.iter().position(|r| r.name == w)).unwrap_or(0);
        k.sure = self.answered && !self.programs.is_empty();
        self.signs(n);
        n.size_up();
        n.again();
    }
    /// Asks for the pictures of the programs on show that did not come yet.
    fn signs(&mut self, n: &Notch) {
        let k = &n.d.kit.ask;
        let Some(s) = &mut self.scout else { return };
        let show = k.rows.iter().filter_map(|r| if let Sign::Program(i) = r.sign { Some(i) } else { None }).chain(k.used.iter().map(|u| u.0));
        for i in show { if !self.wanted.contains(&i) { self.wanted.push(i); s.sign(i) } }
    }
    fn take(&mut self, n: &mut Notch, set: &Settings, i: usize) { if let Some(d) = self.does.get(i).cloned() { self.act(n, set, d) } }
    /// Something is being opened. Only the one in front may bring a window to the front, so we stay it until the new one is there.
    fn lead(&mut self, n: &Notch) {
        (self.left, self.seen, self.look, self.calm) = (Some(n.now() + 4.0), crate::win::windows(), 0.0, 0);
        unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); }
    }
    /// Whether that is over: it came to the front by itself, or we brought it there.
    fn led(&mut self, n: &mut Notch) -> bool {
        let (front, all) = (unsafe { GetForegroundWindow() }.0 as isize, crate::win::windows());
        // Windows' own helpers come to the front for a moment too, and then it falls back to us: only a window that stays there is it.
        if front != n.feel().0 as isize && all.contains(&front) { self.calm += 1; return self.calm > 3 }
        self.calm = 0;
        if let Some(h) = all.into_iter().find(|h| !self.seen.contains(h)) { let _ = unsafe { SetForegroundWindow(HWND(h as _)) }; }
        false
    }
    fn act(&mut self, n: &mut Notch, set: &Settings, d: Do) {
        let he = set.rtl;
        match d {
            // Started while the keyboard is still ours, so that Windows lets it come to the front.
            Do::Program(k) => { self.lead(n); crate::ears::open(k); n.shut() }
            Do::Open(p) => { self.lead(n); scout::open(p); n.shut() }
            Do::Copy(s) => { let ok = crate::services::copy(n.feel(), &s, false); n.shut(); if ok { n.say("copy", if he { "הועתק".into() } else { "Copied".into() }) } }
            Do::Timer(m) => { n.d.timer = noon::model::Timer { total: m as f32 * 60.0, left: m as f32 * 60.0, run: true, mode: 0 }; n.shut(); n.say("timer", match (he, m) { (true, 1) => "הטיימר רץ, דקה".into(), (true, m) => format!("הטיימר רץ, {m} דקות"), (_, 1) => "The timer runs, one minute".into(), (_, m) => format!("The timer runs, {m} minutes") }) }
            Do::Rest => { n.shut(); crate::win::note(Ev::Tool(Act::Rest)) }
            Do::Preset(id) => { n.shut(); crate::win::note(Ev::Preset(id)) }
            Do::Note => { n.shut(); crate::win::note(Ev::Tool(Act::Jot)) }
            Do::Hue => { n.shut(); crate::win::note(Ev::Tool(Act::Aim)) }
            Do::Shot => { n.shut(); crate::win::note(Ev::Snap(Ask::Begin)) }
        }
    }
    /// Begins and ends together with the page, and takes in what came back. Returns when it wants to be asked again.
    pub fn run(&mut self, n: &mut Notch, set: &Settings) -> Option<f64> {
        let t = n.now();
        for m in std::mem::take(&mut n.finds) { self.mail(n, set, m) }
        let shown = n.m.view == View::Page(Page::Find) && !n.m.hidden;
        if shown != self.shown {
            self.shown = shown;
            if shown {
                self.runs += 1;
                self.presets = if set.seeks[4] { crate::sets::read().all.into_iter().map(|p| (p.id, p.name)).collect() } else { vec![] };
                self.scout = Scout::start(n.post.clone(), self.runs).map_err(|e| log(&format!("search: {e}"))).ok();
            } else {
                let mine = std::mem::replace(&mut n.d.kit.ask, Default::default()).typing;
                (n.m.held, self.scout, self.programs, self.wanted, self.does, self.files, self.presets, self.at) = (false, None, vec![], vec![], vec![], vec![], vec![], None);
                if mine && self.left.is_none() { n.unfocus(); }
                n.size_up();
                n.tidy();
            }
        }
        if let Some(l) = self.left && t >= self.look {
            self.look = t + 0.06;
            if self.led(n) { (self.left, self.seen) = (None, vec![]) } else if t >= l { (self.left, self.seen) = (None, vec![]); n.unfocus(); }
        }
        if self.at.is_some_and(|a| t >= a) { self.at = None; if let Some(s) = &mut self.scout { s.files(self.question, n.d.kit.ask.field.text.trim()) } else { self.answered = true } }
        [self.at, self.left.map(|_| self.look)].into_iter().flatten().map(|a| (a - t).max(0.0)).reduce(f64::min)
    }
    fn mail(&mut self, n: &mut Notch, set: &Settings, m: Mail) {
        let now = self.scout.as_ref().map(|s| s.id);
        match m {
            Mail::Programs(id, all) if Some(id) == now => {
                self.programs = all;
                let mut best: Vec<_> = self.programs.iter().enumerate().collect();
                // Where Windows knows nothing yet, what nearly everybody uses comes first.
                const KNOWN: [&str; 12] = ["chrome", "msedge", "firefox", "microsoft.windows.explorer", "whatsapp", "spotify", "word", "excel", "notepad", "calculator", "immersivecontrolpanel", "terminal"];
                best.sort_by_key(|(_, p)| (u32::MAX - p.worth, KNOWN.iter().position(|k| p.key.to_lowercase().contains(k)).unwrap_or(99)));
                n.d.kit.ask.used = if set.seeks[0] { best.into_iter().take(USED).map(|(i, p)| (i as u16, p.name.clone())).collect() } else { vec![] };
                self.look(n, set);
            }
            Mail::Sign(id, i, p) if Some(id) == now => { let (art, key) = (p.as_ref().and_then(|p| n.art(p)), self.programs.get(i as usize).map_or(String::new(), |p| p.key.clone())); n.d.kit.ask.signs.push((i, key, art)); n.again() }
            Mail::Files(id, q, all) if Some(id) == now && q == self.question => { (self.files, self.answered) = (all, true); self.look(n, set) }
            _ => {}
        }
    }
}
