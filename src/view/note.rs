//! The page of notes: their names on one side, the open one on its paper on the other.
use super::*;
use noon::field::{Field, leans};
use noon::note::{Note, Notes};
use std::cell::RefCell;
use windows::Win32::Graphics::DirectWrite::{DWRITE_HIT_TEST_METRICS, DWRITE_LINE_METRICS, IDWriteTextLayout};

const PAPER: [u32; noon::note::INKS] = [0xffe9a8, 0xffcdb2, 0xcfe6c9, 0xcfdcf7];
const DARK: u32 = 0x1c1a14;
const LIST: f32 = 190.0;
const ROW: f32 = 56.0;
const TOP: f32 = 54.0;
/// The words on the paper: how large, how far apart, and the room there is for them.
const SIZE: f32 = 16.5;
pub const LINE: f32 = 25.5;
const ROOM: (f32, f32) = (364.0, 7.0 * LINE);

/// One paragraph as it lies on the paper. `from`: its first letter; `unit`: the same as Windows counts.
struct Para { from: usize, len: usize, unit: u32, y: f32, h: f32, rtl: bool, text: String, lay: Option<IDWriteTextLayout> }
pub struct Pad {
    pub notes: Notes, pub field: Field, pub typing: bool, pub scroll: Spring,
    /// What was thrown away last, while it can still come back.
    pub gone: Option<(usize, Note)>,
    /// Where the paper was pressed: the mouse may be further by the time it is looked at.
    pub press: Option<(f32, f32)>,
    paras: RefCell<Vec<Para>>,
}
impl Default for Pad { fn default() -> Self { Self { notes: Notes::default(), field: Field::paper(String::new()), typing: false, scroll: Spring::new(0.0), gone: None, press: None, paras: RefCell::default() } } }
impl Pad {
    /// Where each paragraph lies. Those that stay the same are not measured again.
    pub fn lay(&self, g: &crate::gfx::Type, rtl: bool) {
        let mut old = std::mem::take(&mut *self.paras.borrow_mut());
        let (mut all, mut from, mut unit, mut y) = (vec![], 0, 0, 0.0);
        let whole = self.field.rtl().unwrap_or(rtl);
        for t in self.field.text.split('\n') {
            let way = leans(t).unwrap_or(whole);
            let len = t.chars().count();
            let known = old.iter().position(|p| p.rtl == way && p.text == t).map(|i| old.swap_remove(i));
            let (lay, h) = match known { Some(p) => (p.lay, p.h), None if t.is_empty() => (None, LINE), None => match g.paragraph(t, ROOM.0, SIZE, 500, LINE, way) { Some((l, h)) => (Some(l), h), None => (None, LINE) } };
            let units = t.encode_utf16().count() as u32;
            all.push(Para { from, len, unit, y, h, rtl: way, text: t.into(), lay });
            (from, unit, y) = (from + len + 1, unit + units + 1, y + h);
        }
        *self.paras.borrow_mut() = all;
    }
    /// Which way the paragraph goes that is being written.
    pub fn way(&self, rtl: bool) -> bool { self.paras.borrow().iter().rev().find(|p| p.from <= self.field.at).map_or(rtl, |p| p.rtl) }
    pub fn scroll_up(&mut self) { self.scroll = Spring::new(0.0) }
    pub fn tall(&self) -> f32 { self.paras.borrow().last().map_or(LINE, |p| p.y + p.h) }
    /// Where a letter begins: from the left of the paper, and from the top of the words.
    pub fn place(&self, at: usize) -> (f32, f32) {
        let ps = self.paras.borrow();
        let Some(p) = ps.iter().rev().find(|p| p.from <= at) else { return (0.0, 0.0) };
        let edge = if p.rtl { ROOM.0 } else { 0.0 };
        let Some(l) = &p.lay else { return (edge, p.y) };
        let (mut x, mut y, mut m) = (edge, 0.0, DWRITE_HIT_TEST_METRICS::default());
        let _ = unsafe { l.HitTestTextPosition(self.field.unit(at) - p.unit, false, &mut x, &mut y, &mut m) };
        // Behind the last letter one goes on at the end of the line, also when a number or another language stands there.
        if at == p.from + p.len && p.len > 0 {
            let (mut trail, mut inside, mut last) = (Default::default(), Default::default(), DWRITE_HIT_TEST_METRICS::default());
            if unsafe { l.HitTestPoint(if p.rtl { -9.0 } else { ROOM.0 + 9.0 }, p.h - LINE / 2.0, &mut trail, &mut inside, &mut last) }.is_ok() { return (if p.rtl { last.left } else { last.left + last.width }, p.y + p.h - LINE) }
        }
        (x, p.y + (m.top / LINE).round() * LINE)
    }
    /// The letter at a place of the paper.
    pub fn letter(&self, x: f32, y: f32) -> usize {
        let ps = self.paras.borrow();
        if y < 0.0 { return 0 }
        let Some(p) = ps.iter().rev().find(|p| p.y <= y) else { return 0 };
        let Some(l) = &p.lay else { return p.from };
        let (mut trail, mut inside, mut m) = (Default::default(), Default::default(), DWRITE_HIT_TEST_METRICS::default());
        if unsafe { l.HitTestPoint(x, (y - p.y).min(p.h - 1.0), &mut trail, &mut inside, &mut m) }.is_err() { return p.from }
        // Beside the line: where it begins or ends, whatever stands there.
        if x < m.left || x > m.left + m.width {
            let mut rows = vec![DWRITE_LINE_METRICS::default(); 64.max((p.h / LINE) as usize + 1)];
            let mut n = 0;
            if unsafe { l.GetLineMetrics(Some(&mut rows), &mut n) }.is_ok() && n > 0 {
                let i = (((y - p.y) / LINE) as usize).min(n as usize - 1);
                let start: u32 = rows[..i].iter().map(|r| r.length).sum();
                let end = start + rows[i].length;
                // The space a line was broken at belongs to it, but what comes after that is on the next one.
                let u = if (x < m.left) != p.rtl { start } else if i + 1 == n as usize { end } else { end - rows[i].trailingWhitespaceLength.max(1) };
                return self.field.letter(p.unit + u).min(p.from + p.len);
            }
        }
        let u = p.unit + m.textPosition + if trail.as_bool() { m.length } else { 0 };
        self.field.letter(u).min(p.from + p.len)
    }
    /// The end of the line that is seen, on the side where it begins or ends.
    pub fn edge(&self, end: bool) -> usize {
        let (_, y) = self.place(self.field.at);
        let rtl = self.way(false);
        self.letter(if rtl == end { -9.0 } else { ROOM.0 + 9.0 }, y + LINE / 2.0)
    }
    fn far(&self) -> f32 { (self.tall() - ROOM.1).max(0.0) }
    /// Moves so that the place of writing is seen.
    pub fn follow(&mut self) {
        let y = self.place(self.field.at).1;
        let to = self.scroll.t.clamp((y + LINE - ROOM.1).max(0.0), y).clamp(0.0, self.far());
        self.scroll.tune(0.22, 1.0);
        self.scroll.to(to);
    }
    pub fn wheel(&mut self, by: f32) { let to = (self.scroll.t - by * 3.0 * LINE).clamp(0.0, self.far()); self.scroll.tune(0.30, 1.0); self.scroll.to(to) }
    /// How long the list of names is.
    pub fn long(&self) -> f32 { self.notes.all.len() as f32 * ROW - 4.0 }
    /// The parts of the lines that are chosen: left, top, width, height.
    fn marks(&self) -> Vec<(f32, f32, f32, f32)> {
        let (a, b) = self.field.span();
        let mut all = vec![];
        if a == b { return all }
        for p in self.paras.borrow().iter().filter(|p| p.from <= b && p.from + p.len >= a) {
            let (s, e) = (a.max(p.from), b.min(p.from + p.len));
            // The end of a line that is chosen too can be seen.
            if b > p.from + p.len { let (x, y) = self.place(p.from + p.len); all.push((if p.rtl { x - 6.0 } else { x }, y, 6.0, LINE)) }
            let Some(l) = &p.lay else { continue };
            if s >= e { continue }
            let (us, ue) = (self.field.unit(s) - p.unit, self.field.unit(e) - p.unit);
            let (mut m, mut n) = ([DWRITE_HIT_TEST_METRICS::default(); 64], 0u32);
            if unsafe { l.HitTestTextRange(us, ue - us, 0.0, 0.0, Some(&mut m), &mut n) }.is_ok() { for m in &m[..(n as usize).min(64)] { all.push((m.left, p.y + m.top, m.width, m.height)) } }
        }
        // Pieces that touch are one.
        all.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
        let mut one: Vec<(f32, f32, f32, f32)> = vec![];
        for m in all { match one.last_mut() { Some(l) if (l.1 - m.1).abs() < 2.0 && m.0 <= l.0 + l.2 + 1.5 => l.2 = l.2.max(m.0 + m.2 - l.0), _ => one.push(m) } }
        one
    }
}

impl Ctx<'_> {
    pub(super) fn notes(&mut self) {
        let (rtl, p) = (self.m.rtl, &self.d.kit.pad);
        // Another one.
        self.pill(Some("plus"), if rtl { "פתק" } else { "Note" }, 16.0, 25.0, 30.0, true, Act::Fresh);
        for i in 0..p.notes.all.len() { self.name(i) }
        let (w, h) = (self.w - 36.0 - LIST - 14.0, self.m.size(self.v).1 - TOP - 16.0);
        let x = self.x(18.0 + LIST + 14.0, w);
        self.piece(How::Rise, x + w / 2.0, TOP + h / 2.0, |c| c.paper(x, TOP, w, h));
    }
    fn name(&mut self, i: usize) {
        let (x, w, y) = (self.x(18.0, LIST), LIST, TOP + i as f32 * ROW);
        let act = Act::Leaf(i as u8);
        self.moved(How::Rise, x, y, w, ROW - 4.0, |c, y| {
            let (rtl, p) = (c.m.rtl, &c.d.kit.pad);
            let n = &p.notes.all[i];
            if i == p.notes.at { c.g.tile(x, y, w, ROW - 4.0, 14.0, white(0.13)) } else if c.d.hover == Some(act) { c.g.tile(x, y, w, ROW - 4.0, 14.0, white(0.07)) }
            let (name, more) = n.head();
            // A drop of its own colour says which one it is.
            c.g.dot(c.x(18.0 + 15.0, 0.0), y + 17.5, 4.0, hex(PAPER[n.ink as usize % PAPER.len()], 1.0));
            let (name, new) = if name.is_empty() { (if rtl { "פתק חדש" } else { "New note" }, true) } else { (name, false) };
            c.start(name, 18.0 + 27.0, y + 17.5, 14.5, 600, if new { MUTE } else { INK }, w - 40.0);
            c.start(if more.is_empty() { "…" } else { more }, 18.0 + 27.0, y + 36.5, 13.0, 500, MUTE, w - 40.0);
            c.felt(x, y, w, ROW - 4.0, act);
        });
    }
    fn paper(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let (rtl, p, ink) = (self.m.rtl, &self.d.kit.pad, hex(DARK, 1.0));
        let on = p.notes.now().map_or(0, |n| n.ink) as usize % PAPER.len();
        self.g.tile(x, y, w, h, 20.0, hex(PAPER[on], 1.0));
        self.hit(x, y, w, h, Act::Paper);
        let (l, t, v) = (x + (w - ROOM.0) / 2.0, y + 14.0, p.scroll.v);
        p.lay(self.g.types(), rtl);
        self.g.push(x + 6.0, y + 8.0, w - 12.0, ROOM.1 + 8.0);
        if p.field.is_empty() { self.g.text(if rtl { "כותבים כאן. נשמר לבד" } else { "Write here. It is kept by itself" }, if rtl { l + ROOM.0 } else { l }, t + LINE / 2.0, SIZE, 500, fade(ink, 0.55), if rtl { At::Right } else { At::Left }, ROOM.0); }
        if p.typing { for (a, b, w, h) in p.marks() { if b - v < ROOM.1 + 4.0 && b + h - v > -8.0 { self.g.bar(l + a, t + b - v, w, h, 3.0, fade(ink, 0.18)) } } }
        for q in p.paras.borrow().iter() { if let Some(lay) = &q.lay && q.y - v < ROOM.1 + 4.0 && q.y + q.h - v > -8.0 { self.g.face_at(lay, l, t + q.y - v, ink) } }
        if p.typing { let (cx, cy) = p.place(p.field.at); self.g.bar(l + cx - 1.0, t + cy - v + 3.0, 2.0, LINE - 6.0, 1.0, ink) }
        self.g.pop();
        if p.far() > 0.5 { let s = (ROOM.1 * ROOM.1 / p.tall()).max(24.0); self.g.bar(if rtl { x + 7.0 } else { x + w - 11.0 }, t + (ROOM.1 - s) * (v / p.far()).clamp(0.0, 1.0), 4.0, s, 2.0, fade(ink, 0.25)) }
        // The colours, under the words.
        for i in 0..PAPER.len() {
            let a = 14.0 + 12.0 + (PAPER.len() - 1 - i) as f32 * 30.0;
            let (cx, cy, act) = (if rtl { x + a } else { x + w - a }, y + h - 12.0 - 12.0, Act::Stain(i as u8));
            let over = self.d.hover == Some(act);
            self.g.dot(cx, cy, if over { 12.5 } else { 12.0 }, hex(PAPER[i], 1.0));
            self.g.ring(cx - 12.0, cy - 12.0, 24.0, 0.0, if i == on { 2.5 } else { 1.5 }, fade(ink, 0.0), fade(ink, if i == on { 1.0 } else if over { 0.5 } else { 0.24 }));
            self.hit(cx - 15.0, cy - 16.0, 30.0, 32.0, act);
        }
        // At the other end: away with it, reading it out, and back with the last one that was thrown away.
        let (cy, full) = (y + h - 24.0, p.notes.now().is_some_and(|n| !n.empty()));
        let mut a = 8.0;
        for (icon, act, there) in [("trash-2", Act::Bin, full), ("scroll-text", Act::Aloud, full && self.d.kit.aloud), ("undo-2", Act::Undo, p.gone.is_some())] {
            if !there { continue }
            let word = if act == Act::Undo { if rtl { "להחזיר" } else { "Bring back" } } else { "" };
            let wide = 34.0 + if word.is_empty() { 0.0 } else { self.g.width(word, 14.0, 600) + 8.0 };
            let at = if rtl { x + w - a - wide } else { x + a };
            let over = self.d.hover == Some(act);
            if over { self.g.bar(at, cy - 16.0, wide, 32.0, 16.0, fade(ink, 0.1)) }
            let c = fade(ink, if over { 1.0 } else { 0.66 });
            self.g.icon(icon, if rtl { at + wide - 25.5 } else { at + 8.5 }, cy - 8.5, 17.0, c, false);
            if !word.is_empty() { self.g.text(word, if rtl { at + wide - 32.0 } else { at + 32.0 }, cy, 14.0, 600, c, if rtl { At::Right } else { At::Left }, 120.0) ; }
            self.hit(at, cy - 18.0, wide, 36.0, act);
            a += wide + 4.0;
        }
    }
}
