//! The teleprompter: which words, when they go and stop, and who may see them.
//! The words are read when the page opens and leave the memory when it closes. How far one came is remembered until Noon ends.
use crate::app::Settings;
use crate::day::{lock, locked};
use crate::view::Act;
use crate::view::read::Script;
use crate::win::{Ev, KEY_READ, Notch};
use noon::model::{Page, View};

const FILE: &str = "teleprompter.bin";
/// The longest text: over an hour of talking.
const MOST: usize = 60_000;
#[derive(Default)]
pub struct Read { shown: bool, at: f32, save: Option<f64>, end: Option<f64>, start: bool, words: Option<String>,
    /// When others may see the island again: once the words have left it altogether.
    bare: Option<f64> }

/// How fast, how large, and the words.
fn read() -> (f32, f32, String) {
    let all = locked(FILE).unwrap_or_default();
    let (head, text) = all.split_once('\n').unwrap_or_default();
    let mut v = head.split(' ').map(|v| v.parse::<f32>().ok().filter(|v| (0.0..=1.0).contains(v)).unwrap_or(0.5));
    (v.next().unwrap_or(0.5), v.next().unwrap_or(0.5), text.into())
}
fn clean(s: &str) -> String { s.replace("\r\n", "\n").replace('\r', "\n").trim().chars().filter(|c| *c == '\n' || !c.is_control()).take(MOST).collect() }

impl Read {
    pub fn on(&mut self, n: &mut Notch, set: &Settings, e: &Ev) {
        if !set.prompt { return }
        let t = n.now();
        match *e {
            // From anywhere: it comes and begins; then it stops and goes on.
            Ev::Hotkey(KEY_READ) => if self.shown { self.go(n, !n.d.kit.read.on) } else { n.m.visit(Page::Read, true, t); self.start = true; n.again() },
            // The note that lies open.
            Ev::Tool(Act::Aloud) => { self.words = n.d.kit.pad.notes.now().map(|o| clean(&o.text)).filter(|s| !s.is_empty()); n.m.open(Page::Read, false, t); n.again() }
            Ev::Keep => self.keep(n),
            Ev::Tool(a) if self.shown => match a {
                Act::Read => if !n.d.kit.read.text.is_empty() { self.go(n, !n.d.kit.read.on) },
                Act::Again => { let s = &mut n.d.kit.read; (s.at, s.done) = (0.0, false); self.end = None; n.again() }
                Act::Fill => { let new = crate::services::pasted(n.feel()).map(|s| clean(&s)).filter(|s| !s.is_empty()); match new { Some(s) => self.other(n, s), None => { n.d.kit.read.none = true; n.again() } } }
                Act::Undo => if let Some(s) = n.d.kit.read.was.take() { n.d.kit.read.set(s); self.save = Some(t); n.again() },
                Act::Fast | Act::Big => self.save = Some(t + 0.6),
                _ => {}
            },
            _ => {}
        }
    }
    /// Others take the place of these words. Those from before can come back.
    fn other(&mut self, n: &mut Notch, new: String) {
        let s = &mut n.d.kit.read;
        if s.text == new { return }
        let was = std::mem::take(&mut s.text);
        if !was.is_empty() { s.was = Some(was) }
        s.set(new);
        self.go(n, false);
        self.save = Some(n.now());
    }
    /// Goes, and then neither the mouse nor a program over the whole screen closes it; or stops.
    fn go(&mut self, n: &mut Notch, on: bool) {
        let s = &mut n.d.kit.read;
        let on = on && !s.text.is_empty();
        if on && s.done { (s.at, s.done) = (0.0, false) }
        s.on = on;
        self.end = None;
        n.m.stays = on;
        n.again();
    }
    pub fn keep(&mut self, n: &Notch) { if self.save.take().is_some() { let s = &n.d.kit.read; lock(FILE, &if s.text.is_empty() && (s.fast, s.big) == (0.5, 0.5) { String::new() } else { format!("{:.3} {:.3}\n{}", s.fast, s.big, s.text) }) } }
    /// Returns when it wants to be asked again.
    pub fn run(&mut self, n: &mut Notch, set: &Settings) -> Option<f64> {
        let t = n.now();
        let shown = set.prompt && n.m.view == View::Page(Page::Read) && !n.m.hidden;
        if shown != self.shown {
            self.shown = shown;
            if shown {
                let (fast, big, text) = read();
                self.bare = None;
                n.secret(set.unseen);
                let s = &mut n.d.kit.read;
                *s = Script { fast, big, unseen: set.unseen, notes: set.notes, ..Script::default() };
                s.set(text);
                s.at = self.at;
                if let Some(w) = self.words.take() { self.other(n, w) }
                if std::mem::take(&mut self.start) { self.go(n, true) }
                n.again();
            } else {
                self.keep(n);
                let s = std::mem::take(&mut n.d.kit.read);
                *self = Self { at: if s.done { 0.0 } else { s.at }, bare: Some(t + 0.8), ..Self::default() };
                n.m.stays = false;
                n.tidy();
            }
        }
        if self.bare.is_some_and(|b| t >= b) { self.bare = None; n.secret(false) }
        if shown && n.d.kit.read.done && n.m.stays {
            // Read to the end: a moment to finish the last words, and it leaves.
            n.m.stays = false;
            self.end = Some(t + 4.0);
        }
        if self.end.is_some_and(|e| t >= e) { self.end = None; if shown && !n.m.inside { n.shut() } }
        if self.save.is_some_and(|s| t >= s) { self.keep(n) }
        [self.save, self.end, self.bare].into_iter().flatten().map(|s| (s - t).max(0.0)).reduce(f64::min)
    }
}
