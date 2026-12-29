//! Notes of the user, from the shortcut to the file. They are read when the page opens and leave the memory when it closes.
use crate::app::{Settings, log};
use crate::day::{lock, locked};
use crate::view::Act;
use crate::view::note::{LINE, Pad};
use crate::win::{Ev, KEY_NOTE, Notch};
use noon::field::{Field, Go};
use noon::model::{Page, View};
use noon::note::Notes;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// How it was before something was changed: the words, and where the writing went on.
type Past = Vec<(String, usize)>;
#[derive(Default)]
pub struct Write {
    shown: bool,
    /// A new paper was asked for before the page was there.
    fresh: bool,
    /// When to put it in the file.
    save: Option<f64>,
    past: Past, next: Past,
    /// The last thing was a letter of a word: the next one belongs to it.
    run: bool,
    /// Where one goes when lines are shorter than where one came from.
    goal: Option<f32>,
    took: Option<f64>, half: u16, press: Option<(f64, usize)>,
}
fn held(k: VIRTUAL_KEY) -> bool { unsafe { GetKeyState(k.0 as i32) < 0 } }
impl Write {
    pub fn on(&mut self, n: &mut Notch, set: &Settings, e: &Ev) {
        if !set.notes { return }
        let t = n.now();
        match *e {
            Ev::Hotkey(KEY_NOTE) => if n.d.kit.pad.typing { n.shut() } else { self.ask(n) },
            Ev::Tool(Act::Jot) => self.ask(n),
            Ev::Keep => self.keep(n),
            Ev::Tool(a) if self.shown => self.act(n, a),
            Ev::Blur if n.d.kit.pad.typing && n.m.is_open() && self.took.take().is_some_and(|k| t - k < 0.5) => n.focus(true),
            Ev::Blur => if n.d.kit.pad.typing { (n.d.kit.pad.typing, n.m.held) = (false, false); if !n.m.inside && n.m.is_open() { n.shut() } n.again() },
            Ev::Type(c, shift) if n.d.kit.pad.typing => self.typed(n, c, shift),
            Ev::Key(k, ctrl, shift) if n.d.kit.pad.typing => self.key(n, VIRTUAL_KEY(k), ctrl, shift),
            _ => {}
        }
    }
    /// The page with a clean paper, ready to be written on, from anywhere.
    fn ask(&mut self, n: &mut Notch) { let t = n.now(); n.m.visit(Page::Notes, true, t); n.escape(true); self.fresh = true; self.write(n) }
    fn write(&mut self, n: &mut Notch) { (n.d.kit.pad.typing, n.m.held, self.took) = (true, true, Some(n.now())); n.focus(false); n.again() }
    /// Before something changes. Letters of one word are one step.
    fn step(&mut self, n: &Notch, letter: bool) {
        self.next.clear();
        if !(letter && self.run) { let f = &n.d.kit.pad.field; if self.past.len() >= 40 { self.past.remove(0); } self.past.push((f.text.clone(), f.at)) }
        self.run = letter;
    }
    /// After it changed.
    fn changed(&mut self, n: &mut Notch) {
        let at = n.d.kit.pad.notes.at;
        let p = &mut n.d.kit.pad;
        p.gone = None;
        if let Some(o) = p.notes.all.get_mut(at) { o.text.clone_from(&p.field.text) }
        self.save = Some(n.now() + 0.8);
        self.goal = None;
        self.seen(n);
    }
    fn seen(&mut self, n: &mut Notch) { let rtl = n.m.rtl; if let Some(ty) = n.types() { n.d.kit.pad.lay(&ty, rtl) } n.d.kit.pad.follow(); n.again() }
    fn put(&mut self, n: &mut Notch, s: &str, letter: bool) { self.step(n, letter); n.d.kit.pad.field.put(s); self.changed(n) }
    fn typed(&mut self, n: &mut Notch, c: u16, shift: bool) {
        match c {
            1 => { n.d.kit.pad.field.all(); self.run = false; n.again() }
            3 | 24 => {
                let s = n.d.kit.pad.field.chosen().replace('\n', "\r\n");
                if !s.is_empty() && crate::services::copy(n.feel(), &s, false) && c == 24 { self.step(n, false); n.d.kit.pad.field.wipe(); self.changed(n) }
            }
            22 => if let Some(s) = crate::services::pasted(n.feel()) { self.put(n, &s, false) },
            26 | 25 => self.back(n, c == 25 || shift),
            8 | 127 => { let f = &n.d.kit.pad.field; if f.at == 0 && f.from == 0 { return } self.step(n, c == 8 && f.at == f.from); n.d.kit.pad.field.go(if c == 8 { Go::Back } else { Go::Word }); self.changed(n) }
            13 => self.put(n, "\n", false),
            0xd800..0xdc00 => self.half = c,
            0xdc00..0xe000 => if let Some(Ok(c)) = char::decode_utf16([self.half, c]).next() { self.put(n, c.encode_utf8(&mut [0; 4]), true) },
            32.. => if let Some(c) = char::from_u32(c as u32) { self.put(n, c.encode_utf8(&mut [0; 4]), c != ' ') },
            _ => {}
        }
    }
    fn back(&mut self, n: &mut Notch, on: bool) {
        let Some((text, at)) = (if on { self.next.pop() } else { self.past.pop() }) else { return };
        let f = &mut n.d.kit.pad.field;
        let was = (std::mem::replace(&mut f.text, text), f.at);
        f.to(at, false);
        if on { self.past.push(was) } else { self.next.push(was) }
        self.run = false;
        self.changed(n);
    }
    fn key(&mut self, n: &mut Notch, k: VIRTUAL_KEY, whole: bool, hold: bool) {
        let p = &mut n.d.kit.pad;
        // Which way is on depends on the paragraph, as the eye goes.
        let rtl = p.way(n.m.rtl);
        let side = |left: bool| match (left == rtl, whole) { (on, true) => Go::Leap(on), (true, _) => Go::After, _ => Go::Before };
        let rows = match k { VK_UP => -1.0, VK_DOWN => 1.0, VK_PRIOR => -6.0, VK_NEXT => 6.0, _ => 0.0 };
        match k {
            VK_DELETE => { self.step(n, false); n.d.kit.pad.field.go(Go::Delete); return self.changed(n) }
            VK_LEFT => p.field.moved(side(true), hold),
            VK_RIGHT => p.field.moved(side(false), hold),
            VK_HOME | VK_END => { let end = k == VK_END; let to = match (whole, end) { (true, true) => p.field.len(), (true, _) => 0, _ => p.edge(end) }; p.field.to(to, hold) }
            _ if rows != 0.0 => {
                let (x, y) = p.place(p.field.at);
                let x = *self.goal.get_or_insert(x);
                let to = y + (rows + 0.5) * LINE;
                let at = if to < 0.0 { 0 } else if to > p.tall() { p.field.len() } else { p.letter(x, to) };
                p.field.to(at, hold);
            }
            _ => return,
        }
        if rows == 0.0 { self.goal = None }
        self.run = false;
        self.seen(n);
    }
    /// The letter under the mouse.
    fn under(&self, n: &mut Notch) -> Option<usize> { let (x, y) = n.d.kit.pad.press.take().or_else(|| n.spot(Act::Paper))?; let p = &n.d.kit.pad; Some(p.letter(x - 18.0, y - 14.0 + p.scroll.v)) }
    fn act(&mut self, n: &mut Notch, a: Act) {
        let t = n.now();
        match a {
            Act::Paper => if let Some(at) = self.under(n) {
                let twice = self.press.is_some_and(|(w, l)| t - w < 0.45 && l.abs_diff(at) < 2);
                self.press = (!twice).then_some((t, at));
                (self.run, self.goal) = (false, None);
                let hold = held(VK_SHIFT) && n.d.kit.pad.typing;
                let f = &mut n.d.kit.pad.field;
                if twice { f.word(at) } else { f.to(at, hold) }
                if !n.d.kit.pad.typing { self.write(n) }
                n.again();
            },
            Act::Trace => if let Some(at) = self.under(n) { if n.d.kit.pad.field.at != at && self.press.is_none_or(|p| p.1 != at) { n.d.kit.pad.field.to(at, true); self.press = None; self.seen(n) } },
            Act::Leaf(i) => { n.d.kit.pad.notes.turn(i as usize); self.lay(n); self.save = Some(t) }
            Act::Fresh => { self.new(n); self.write(n) }
            Act::Bin => { let p = &mut n.d.kit.pad; p.gone = p.notes.bin(); if p.notes.all.is_empty() { p.notes.add(); } self.lay(n); self.save = Some(t) }
            Act::Undo => { let p = &mut n.d.kit.pad; if let Some(g) = p.gone.take() { if p.notes.now().is_some_and(|o| o.empty()) { p.notes.bin(); } p.notes.back(g) } self.lay(n); self.save = Some(t) }
            Act::Stain(i) => { let p = &mut n.d.kit.pad; let at = p.notes.at; if let Some(o) = p.notes.all.get_mut(at) { o.ink = i } self.save = Some(t); n.again() }
            _ => {}
        }
    }
    fn new(&mut self, n: &mut Notch) {
        if !n.d.kit.pad.notes.add() { n.say("sticky-note", if n.m.rtl { "יש כבר 60 פתקים".into() } else { "There are 60 notes already".into() }); return }
        n.d.kit.pad.scroll_up();
        self.lay(n);
    }
    /// Another paper lies open now.
    fn lay(&mut self, n: &mut Notch) {
        let p = &mut n.d.kit.pad;
        p.field = Field::paper(p.notes.now().map_or(String::new(), |o| o.text.clone()));
        let end = p.field.len();
        p.field.to(end, false);
        p.scroll = noon::motion::Spring::new(0.0);
        (self.past, self.next, self.run, self.goal, self.press) = Default::default();
        let most = n.d.kit.limit(Page::Notes);
        if n.d.kit.scroll.t > most { n.d.kit.scroll.to(most) }
        if n.d.kit.pad.typing { self.seen(n) } else { n.again() }
    }
    pub fn keep(&mut self, n: &Notch) { if self.save.take().is_some() { lock("notes.bin", &n.d.kit.pad.notes.write()) } }
    /// Returns when it wants to be asked again.
    pub fn run(&mut self, n: &mut Notch, set: &Settings) -> Option<f64> {
        let t = n.now();
        let shown = set.notes && n.m.view == View::Page(Page::Notes) && !n.m.hidden;
        if shown != self.shown {
            self.shown = shown;
            if shown {
                let p = &mut n.d.kit.pad;
                p.notes = match locked("notes.bin") { Some(s) => Notes::read(&s), None => { if crate::app::folder().join("notes.bin").exists() { log("notes: cannot be read") } Notes::default() } };
                if p.notes.all.is_empty() { p.notes.add(); }
                n.d.kit.scroll = noon::motion::Spring::new(0.0);
                self.lay(n);
                let (y, most) = (n.d.kit.pad.notes.at as f32 * 56.0, n.d.kit.limit(Page::Notes));
                n.d.kit.scroll = noon::motion::Spring::new((y - 56.0).clamp(0.0, most));
            } else {
                self.keep(n);
                let mine = std::mem::replace(&mut n.d.kit.pad, Pad::default()).typing;
                *self = Self::default();
                if mine { n.m.held = false; n.unfocus(); }
                n.tidy();
            }
        }
        if std::mem::take(&mut self.fresh) && shown { self.new(n) }
        if self.save.is_some_and(|s| t >= s) { self.keep(n) }
        self.save.map(|s| s - t)
    }
}
