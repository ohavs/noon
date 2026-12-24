//! Screen time and the load of the computer. What is in front is looked at with the beat that is there anyway; the rest happens only while the page is open.
use crate::app::Settings;
use crate::day::{Say, lock, locked};
use crate::load::{self, Mail};
use crate::view::Act;
use crate::win::{self, Ev, Notch};
use noon::dates::Date;
use noon::model::{Page, View};
use noon::usage::{self, HOUR, Usage};
use std::sync::mpsc::Sender;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

const FILE: &str = "screen.bin";
/// So many programs have a line on the page, and so many seconds are in a picture of the load.
pub const SHOWN: usize = 5;
pub const LONG: usize = 40;

/// The clock of the user, in seconds.
fn clock() -> i64 { let n = crate::services::now(); Date { y: n.y, m: n.mo as u32, d: n.d as u32 }.days() * usage::DAY + n.h as i64 * HOUR + n.m as i64 * 60 + n.s as i64 }

#[derive(Default)]
pub struct Used {
    /// The window in front and the file it runs, the last touch as Windows counts it, and as the clock does.
    front: isize, path: Option<String>, tick: u32, touch: i64,
    save: f64, shown: bool, minute: i64, asked: Vec<String>,
    /// Measures as long as it is there.
    load: Option<Sender<()>>,
}
impl Used {
    /// `back`: Noon was away for a game, which was in front until now.
    pub fn begin(&mut self, n: &mut Notch, set: &Settings, back: bool) {
        let now = clock();
        let u = &mut n.d.kit.used;
        u.usage = locked(FILE).map_or(Usage::default(), |t| Usage::read(&t, now.div_euclid(usage::DAY)));
        u.now = now;
        if u.usage.gone.is_some() { if back && set.screen { u.usage.back(now) } else { u.usage.gone = None } u.usage.changed = true }
        // What was kept before it was turned off goes after a week all the same.
        if !set.screen && !u.usage.days.is_empty() { u.usage.changed = true }
        self.keep(n);
        self.choose(n, set);
    }
    pub fn choose(&mut self, n: &mut Notch, set: &Settings) {
        n.d.kit.used.has = (set.screen, set.gauge);
        self.turned(n);
        n.size_up();
    }
    pub fn keep(&mut self, n: &mut Notch) {
        let u = &mut n.d.kit.used.usage;
        if std::mem::take(&mut u.changed) { lock(FILE, &if u.days.is_empty() && u.gone.is_none() { String::new() } else { u.text() }) }
        self.save = n.now() + 300.0;
    }
    pub fn forget(&mut self, n: &mut Notch) { n.d.kit.used.usage = Usage::default(); (self.asked, self.front) = (vec![], 0); lock(FILE, ""); n.again() }
    /// Noon makes way for a game: what is in front now goes on being used.
    pub fn leave(&mut self, n: &mut Notch, set: &Settings) {
        if set.screen { self.look(n, set); let now = clock(); if let Some(p) = &self.path { n.d.kit.used.usage.gone = Some((now, p.clone())); n.d.kit.used.usage.changed = true } }
        self.keep(n);
    }
    fn look(&mut self, n: &mut Notch, set: &Settings) -> Option<i64> {
        let h = unsafe { GetForegroundWindow() };
        if h.0 as isize != self.front {
            self.front = h.0 as isize;
            self.path = if h.is_invalid() { None } else { crate::game::owner(h).map(|o| o.1) };
            // The screen that is there while the computer is locked.
            if self.path.as_ref().is_some_and(|p| matches!(noon::games::name(p).as_str(), "lockapp" | "logonui")) { self.path = None }
            // It may not have been able to say yet.
            if self.path.is_none() && !h.is_invalid() { self.front = 0 }
        }
        let now = clock();
        let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if unsafe { GetLastInputInfo(&mut i) }.as_bool() && i.dwTime != self.tick { (self.tick, self.touch) = (i.dwTime, now - (unsafe { GetTickCount() }.wrapping_sub(i.dwTime) / 1000) as i64) }
        let plays = n.d.media.as_ref().is_some_and(|m| m.playing && self.path.as_ref().is_some_and(|p| usage::plays(&m.by, p) || win::covers(h)));
        let u = &mut n.d.kit.used;
        u.now = now;
        u.usage.see(now, self.touch, self.path.as_deref(), plays);
        if set.breaks > 0 { u.usage.tired(now, set.breaks as i64) } else { None }
    }
    pub fn on(&mut self, n: &mut Notch, set: &Settings, day: &mut crate::day::Day, e: &Ev) {
        match *e {
            Ev::Beat if set.screen || set.breaks > 0 => {
                if let Some(m) = self.look(n, set) { day.say(Say::Tired(m)) }
                // Only the reminder is wanted: nothing of it is kept.
                if !set.screen { n.d.kit.used.usage.changed = false; return }
                if n.now() >= self.save { self.keep(n) }
                if self.shown && n.d.kit.used.now.div_euclid(60) != self.minute { self.faces(n); n.again() }
            }
            Ev::Keep => self.keep(n),
            Ev::Tool(Act::Usage(load)) if load != n.d.kit.used.load => { n.d.kit.used.load = load; self.turned(n); n.size_up(); n.again() }
            _ => {}
        }
    }
    /// The names and pictures of those on the page, asked for once.
    fn faces(&mut self, n: &mut Notch) {
        let u = &n.d.kit.used;
        self.minute = u.now.div_euclid(60);
        let all: Vec<String> = u.usage.top(u.now.div_euclid(usage::DAY)).iter().take(SHOWN + 3).map(|a| u.usage.apps[a.0].path.clone()).filter(|p| !self.asked.contains(p)).collect();
        if !all.is_empty() { self.asked.extend(all.iter().cloned()); load::faces(n.post.clone(), all) }
    }
    /// Another side of the page, or another choice in the settings.
    fn turned(&mut self, n: &mut Notch) {
        let u = &mut n.d.kit.used;
        u.load = if !u.has.0 { true } else { u.load && u.has.1 };
        if self.shown && u.load { if self.load.is_none() { self.load = Some(load::start(n.post.clone())) } }
        else if self.load.take().is_some() { let u = &mut n.d.kit.used; (u.past, u.heavy) = Default::default() }
        if self.shown && !n.d.kit.used.load { self.faces(n) }
    }
    pub fn run(&mut self, n: &mut Notch) {
        let shown = n.m.view == View::Page(Page::Used) && !n.m.hidden;
        for m in std::mem::take(&mut n.loads) {
            match m {
                Mail::Face(p, name, art) => {
                    n.d.kit.used.usage.named(&p, &name);
                    if shown && !n.d.kit.signs.iter().any(|s| s.0 == p) { let a = art.as_ref().and_then(|a| n.art(a)); n.d.kit.signs.push((p, a)) }
                }
                Mail::Sample(s) if self.load.is_some() => { let p = &mut n.d.kit.used.past; if p.len() == LONG { p.pop_front(); } p.push_back(s) }
                Mail::Heavy(l) if self.load.is_some() => n.d.kit.used.heavy = l,
                _ => {}
            }
            if shown { n.again() }
        }
        if shown != self.shown {
            self.shown = shown;
            self.asked.clear();
            self.turned(n);
            if !shown { self.keep(n); n.tidy() }
        }
    }
}
