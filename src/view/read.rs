//! The teleprompter: words that go by at the top of the screen, right under the camera.
use super::*;
use std::cell::RefCell;
use windows::Win32::Graphics::DirectWrite::{DWRITE_TEXT_ALIGNMENT_CENTER, IDWriteTextLayout};

const ROOM: f32 = 548.0;
/// Where the words end and the buttons begin.
const END: f32 = 192.0;
/// The smallest and the largest words, and how many of their pixels go by in a second.
const BIG: (f32, f32) = (18.0, 38.0);
const FAST: (f32, f32) = (5.0, 45.0);

/// One paragraph: its words, and where it lies.
pub struct Part { lay: Option<IDWriteTextLayout>, y: f32, h: f32 }
pub struct Script {
    pub text: String,
    /// The words before others took their place.
    pub was: Option<String>,
    /// How far it has gone, and whether it goes on.
    pub at: f32, pub on: bool, pub done: bool,
    /// How fast and how large, from nothing to one.
    pub fast: f32, pub big: f32,
    /// Those who see the screen from elsewhere do not see it. There was nothing to paste. Notes are at hand.
    pub unseen: bool, pub none: bool, pub notes: bool,
    /// The row of signs has left and the words are up at the camera; how fast they really go now.
    pub lift: Spring, pub pace: f32,
    pub parts: RefCell<(f32, usize, Vec<Part>)>,
}
impl Default for Script { fn default() -> Self { Self { text: String::new(), was: None, at: 0.0, on: false, done: false, fast: 0.5, big: 0.5, unseen: false, none: false, notes: false, lift: Spring::new(0.0), pace: 0.0, parts: Default::default() } } }
impl Script {
    pub fn px(&self) -> f32 { (BIG.0 + (BIG.1 - BIG.0) * self.big).round() }
    fn line(&self) -> f32 { (self.px() * 1.36).round() }
    /// So many pixels in a second. Larger words go as many lines, not as many pixels.
    fn speed(&self) -> f32 { FAST.0 * (FAST.1 / FAST.0).powf(self.fast) * self.px() / 28.0 }
    /// Other words, from their start.
    pub fn set(&mut self, text: String) { self.text = text; self.fresh(); (self.at, self.done, self.none) = (0.0, false, false) }
    fn fresh(&mut self) { self.parts.borrow_mut().1 = usize::MAX }
    pub fn lay(&self, g: &crate::gfx::Type, rtl: bool) {
        let mut p = self.parts.borrow_mut();
        if p.0 == self.px() && p.1 == self.text.len() { return }
        let (mut y, line) = (0.0, self.line());
        let whole = noon::field::leans(&self.text).unwrap_or(rtl);
        let all = self.text.lines().map(|t| {
            let t = t.trim();
            let (lay, h) = if t.is_empty() { (None, line * 0.55) } else { g.paragraph(t, ROOM, self.px(), 600, line, noon::field::leans(t).unwrap_or(whole)).map_or((None, line), |(l, h)| { unsafe { let _ = l.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER); } (Some(l), h) }) };
            y += h;
            Part { lay, y: y - h, h }
        }).collect();
        *p = (self.px(), self.text.len(), all);
    }
    fn tall(&self) -> f32 { self.parts.borrow().2.last().map_or(0.0, |p| p.y + p.h) }
    /// How far it can go: the last line stays where one reads.
    fn most(&self) -> f32 { (self.tall() - self.line()).max(0.0) }
    /// Words of another size: the same ones stay where one reads.
    pub fn grow(&mut self, big: f32, g: Option<&crate::gfx::Type>, rtl: bool) {
        let was = self.tall();
        self.big = big;
        if let Some(g) = g { self.lay(g, rtl) }
        if was > 0.0 { self.at = (self.at * self.tall() / was).clamp(0.0, self.most()) }
    }
    pub fn wheel(&mut self, n: f32) { self.at = (self.at - n * self.line()).clamp(0.0, self.most()); self.done = false }
    /// What is left of it, in seconds.
    pub fn left(&self) -> f32 { (self.most() - self.at).max(0.0) / self.speed() }
    /// The words are on their way.
    pub fn goes(&self) -> bool { self.on || self.pace > 0.2 }
    /// Says whether something else than the words still moves.
    pub fn step(&mut self, step: f32, calm: bool) -> bool {
        self.lift.to(if self.on { 1.0 } else { 0.0 });
        if calm { self.lift.snap() }
        self.lift.tune(0.42, 1.0);
        self.lift.step(step);
        let to = if self.on { self.speed() } else { 0.0 };
        self.pace += (to - self.pace) * (1.0 - (-step / 0.18).exp());
        if self.goes() && self.tall() > 0.0 {
            self.at += self.pace * step;
            if self.at >= self.most() { (self.at, self.done, self.on, self.pace) = (self.most(), self.on || self.done, false, 0.0) }
        } else { self.pace = 0.0 }
        if self.lift.rest(0.004) { self.lift.snap(); false } else { true }
    }
    /// How far up the words are: 0 under the row of signs, 1 at the camera.
    pub fn up(&self) -> f32 { self.lift.v.clamp(0.0, 1.0) }
}

impl Ctx<'_> {
    /// The words themselves: all that moves while they go by.
    pub(super) fn words(&mut self) {
        let d = self.d;
        let s = &d.kit.read;
        if s.text.is_empty() { return }
        let up = s.up();
        let (top, base, x) = (lerp(50.0, 0.0, up), lerp(58.0, 34.0, up), (self.w - ROOM) / 2.0);
        self.g.beneath(x - 2.0, top, ROOM + 4.0, END - top);
        let p = s.parts.borrow();
        let seen: Vec<(&IDWriteTextLayout, f32, f32)> = p.2.iter().filter_map(|p| p.lay.as_ref().map(|l| (l, x, base + p.y - s.at, p.h))).filter(|p| p.2 < END && p.2 + p.3 > top).map(|p| (p.0, p.1, p.2)).collect();
        self.g.fading(&seen, (0.0, top, self.w, END), (lerp(10.0, 26.0, up), 74.0), INK);
    }
    pub(super) fn read(&mut self) {
        let (rtl, s) = (self.m.rtl, &self.d.kit.read);
        let (up, empty) = (s.up(), s.text.is_empty());
        let top = lerp(50.0, 0.0, up);
        if empty {
            let word = match (rtl, s.none) { (true, true) => "אין עכשיו טקסט מועתק", (true, _) => "מה תרצה להקריא?", (_, true) => "No text is copied now", _ => "What will you read out?" };
            let more = match (rtl, s.none) { (true, true) => "מעתיקים את הטקסט, חוזרים לכאן ולוחצים שוב", (true, _) => "הטקסט ייגלל כאן, ממש מתחת למצלמה", (_, true) => "Copy the words, come back here and press again", _ => "The words go by here, right under the camera" };
            let (mid, notes) = (self.w / 2.0, s.notes);
            self.piece(How::Rise, mid, 98.0, |c| { c.g.text(word, mid, 92.0, 21.0, 700, INK, At::Mid, 560.0); c.g.text(more, mid, 119.0, 14.5, 500, MUTE, At::Mid, 560.0); });
            let (a, b) = if rtl { ("הדבקת טקסט", "כתיבה בפתק") } else { ("Paste the words", "Write a note") };
            let wide = |c: &Self, w: &str| c.g.width(w, 14.0, 700) + 50.0;
            let all = wide(self, a) + if notes { wide(self, b) + 10.0 } else { 0.0 };
            let from = (self.w - all) / 2.0;
            let w = self.pill(Some("clipboard-paste"), a, if notes { from + wide(self, b) + 10.0 } else { from }, 182.0, 40.0, true, Act::Fill);
            if notes { let _ = w; self.pill(Some("sticky-note"), b, from, 182.0, 40.0, false, Act::Jot); }
            return
        }
        // The words. A click on them stops them, or lets them go on.
        self.piece(How::Rise, self.w / 2.0, 110.0, |c| { c.words(); c.hit(0.0, top, c.w, END - top, Act::Read); });
        let (on, y) = (s.on, 219.0);
        let mut a = 18.0;
        for (icon, s, act, strong) in [(if on { "pause" } else { "play" }, 40.0, Act::Read, true), ("rotate-ccw", 36.0, Act::Again, false), ("clipboard-paste", 36.0, Act::Fill, false)] {
            let x = self.x(a, s) + s / 2.0;
            self.piece(How::Pop, x, y, |c| { c.round(icon, x, y, s, act, strong); c.hit(x - s / 2.0 - 3.0, y - 25.0, s + 6.0, 50.0, act); });
            a += s + 8.0;
        }
        if s.was.is_some() {
            let x = self.x(a, 36.0) + 18.0;
            self.piece(How::Pop, x, y, |c| { c.round("undo-2", x, y, 36.0, Act::Undo, false); c.hit(x - 21.0, y - 25.0, 42.0, 50.0, Act::Undo); });
            a += 44.0;
        }
        a += 10.0;
        let w = (self.w - 22.0 - a - 20.0) / 2.0;
        for (icon, v, act) in [("gauge", s.fast, Act::Fast), ("type", s.big, Act::Big)] {
            let (x, l) = (self.x(a, w), w - 28.0);
            let bx = self.x(a + 28.0, l);
            self.piece(How::Rise, x + w / 2.0, y, |c| {
                c.g.icon(icon, c.x(a, 17.0), y - 8.5, 17.0, MUTE, false);
                let k = (l - 16.0) * v + 8.0;
                c.g.bar(bx, y - 3.0, l, 6.0, 3.0, white(0.16));
                c.g.bar(if rtl { bx + l - k } else { bx }, y - 3.0, k, 6.0, 3.0, c.d.tint(c.v));
                c.g.dot(if rtl { bx + l - k } else { bx + k }, y, if c.d.hover == Some(act) || c.d.down == Some(act) { 9.5 } else { 8.5 }, WHITE);
                c.hit(bx - 6.0, y - 22.0, l + 12.0, 44.0, act);
            });
            a += w + 20.0;
        }
    }
    /// At the end of the row of signs, while nothing goes by: how long it takes, and that nobody else sees it.
    pub(super) fn aloud(&mut self) {
        let s = &self.d.kit.read;
        if s.text.is_empty() { return }
        let left = s.left().round() as u32;
        let word = format!("{}:{:02}", left / 60, left % 60);
        let w = self.g.width(&word, 13.0, 600);
        self.end(&word, 20.0, 25.0, 13.0, 600, MUTE);
        if s.unseen { let x = self.far(20.0 + w + 9.0, 16.0); self.g.icon("eye-off", x, 17.0, 16.0, MUTE, false) }
    }
}
