//! What is drawn on a screenshot. Everything stays an object, so it can be moved, coloured or taken back later. No drawing and no Windows calls here.
use crate::forms::{self, Form};
use crate::shape::{P, Seg};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool { Move, Pen, Marker, Arrow, Box, Text, Blur, Number, Crop }
pub const TOOLS: [Tool; 9] = [Tool::Move, Tool::Pen, Tool::Marker, Tool::Arrow, Tool::Box, Tool::Text, Tool::Blur, Tool::Number, Tool::Crop];
pub const INKS: [u32; 7] = [0xff4b4b, 0xff9a62, 0xffd84d, 0x3fcf7f, 0x4d9dff, 0xffffff, 0x14161d];
pub const WIDTHS: [f32; 3] = [3.0, 5.0, 9.0];
/// Whether letters on this colour have to be dark.
pub fn dark_on(ink: u8) -> bool { matches!(ink, 1 | 2 | 3 | 5) }

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl Rect {
    pub fn of(a: P, b: P) -> Self { Self { x: a.0.min(b.0), y: a.1.min(b.1), w: (a.0 - b.0).abs(), h: (a.1 - b.1).abs() } }
    pub fn corners(&self) -> [P; 4] { [(self.x, self.y), (self.x + self.w, self.y), (self.x + self.w, self.y + self.h), (self.x, self.y + self.h)] }
    pub fn grow(&self, by: f32) -> Self { Self { x: self.x - by, y: self.y - by, w: self.w + 2.0 * by, h: self.h + 2.0 * by } }
    pub fn has(&self, p: P) -> bool { p.0 >= self.x && p.0 <= self.x + self.w && p.1 >= self.y && p.1 <= self.y + self.h }
}

/// One thing on the picture. `p`: every point of a line or what its form says, two ends of an arrow, a frame or a blur, the middle of a text or a number.
#[derive(Clone, PartialEq, Debug)]
pub struct Mark { pub kind: Tool, pub p: Vec<P>, pub ink: u8, pub size: f32, pub text: String,
    /// How wide the words are, in heights of their letters.
    pub wide: f32,
    /// What makes the squares of this blur different from those of any other.
    pub seed: u32,
    /// Of a line: what it was made into.
    pub form: Form,
}
impl Mark {
    pub fn letters(&self) -> f32 { 10.0 + self.size * 2.4 }
    /// How thick a line is drawn.
    pub fn line(&self) -> f32 { if self.kind == Tool::Marker { 10.0 + self.size * 2.4 } else { self.size } }
    pub fn rect(&self) -> Rect {
        let at = self.p[0];
        match self.kind {
            Tool::Text => { let z = self.letters(); let (w, h) = ((self.wide + 0.9) * z, z * 1.65); Rect { x: at.0 - w / 2.0, y: at.1 - h / 2.0, w, h } }
            Tool::Number => { let r = 11.0 + self.size; Rect { x: at.0 - r, y: at.1 - r, w: 2.0 * r, h: 2.0 * r } }
            _ if self.form == Form::Round => { let (u, v) = (self.p[1], self.p[2]); let (w, h) = ((u.0 - at.0).hypot(v.0 - at.0), (u.1 - at.1).hypot(v.1 - at.1)); Rect { x: at.0 - w, y: at.1 - h, w: 2.0 * w, h: 2.0 * h } }
            _ => { let (mut a, mut b) = (at, at); for p in &self.p { a = (a.0.min(p.0), a.1.min(p.1)); b = (b.0.max(p.0), b.1.max(p.1)) } Rect::of(a, b) }
        }
    }
    /// Pulled by its two ends.
    pub fn ends(&self) -> bool { matches!(self.kind, Tool::Arrow | Tool::Box | Tool::Blur) || self.form == Form::Line }
    /// Only a line from one end to the other: nothing around it says that it is chosen, its ends do.
    pub fn thin(&self) -> bool { self.kind == Tool::Arrow || self.form == Form::Line }
    pub fn drawn(&self) -> bool { matches!(self.kind, Tool::Pen | Tool::Marker) }
    /// A line drawn by hand, made smooth, or the form that it became.
    pub fn curve(&self) -> Vec<Seg> { forms::draw(self.form, &self.p) }
    /// What is drawn around it when it is chosen.
    pub fn frame(&self, view: f32) -> Rect { self.rect().grow(5.0 / view + if self.drawn() { self.line() / 2.0 } else { 0.0 }) }
    /// Whether this is on it, not only within it.
    fn on(&self, p: P, by: f32) -> bool {
        let near = |q: &[P], by: f32| q.windows(2).any(|w| forms::apart(p, w[0], w[1]) < by);
        match self.kind {
            Tool::Pen | Tool::Marker => near(&forms::along(self.form, &self.p), by + self.line() / 2.0),
            Tool::Arrow => near(&self.p, by + 2.0),
            Tool::Box => { let c = self.rect().corners(); near(&[c[0], c[1], c[2], c[3], c[0]], by) }
            _ => self.rect().grow(by).has(p),
        }
    }
    fn go(&mut self, dx: f32, dy: f32) { for q in &mut self.p { *q = (q.0 + dx, q.1 + dy) } }
    /// So many times as wide and as high, with `at` staying in its place. A form remains what it is.
    fn swell(&mut self, at: P, x: f32, y: f32) { for q in &mut self.p { *q = (at.0 + (q.0 - at.0) * x, at.1 + (q.1 - at.1) * y) } }
    pub fn arrow(&self) -> Vec<Seg> {
        let (a, b) = (self.p[0], self.p[1]);
        let n = (b.0 - a.0).hypot(b.1 - a.1).max(1.0);
        let (f, h) = ((b.1 - a.1).atan2(b.0 - a.0), (8.0 + self.size * 2.6).min(n * 0.6));
        let side = |t: f32| (b.0 + h * (f + t).cos(), b.1 + h * (f + t).sin());
        vec![Seg::M(a), Seg::L(b), Seg::M(side(2.5)), Seg::L(b), Seg::L(side(-2.5))]
    }
}

type Step = (Vec<Mark>, Option<Rect>);
#[derive(Clone, PartialEq, Debug)]
enum Held { New, End(usize), Move { from: P, was: Mark, first: bool },
    /// A line that has just become a form, still in the hand. `hand`: as it was drawn.
    Set { from: P, was: Mark, hand: Mark, first: bool },
    /// The chosen line, by a corner or a side of what is around it.
    Pull { i: usize, from: P, was: Mark, first: bool }, Cut { from: P, was: Rect }, Corner { i: usize, was: Rect } }
/// What a press leaves to be done outside: words have to be typed here, new ones or those of an object.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Press { Done, Write(P, Option<usize>) }

/// The picture with everything on it, measured in its own units.
#[derive(Clone, PartialEq, Debug)]
pub struct Sheet {
    pub w: f32, pub h: f32, pub marks: Vec<Mark>, pub crop: Option<Rect>, past: Vec<Step>, next: Vec<Step>,
    pub tool: Tool, pub ink: u8, pub width: usize, pub sel: Option<usize>, pub live: Option<Mark>,
    /// The part being chosen while cropping.
    pub cut: Option<Rect>, held: Option<Held>, seed: u32,
}
/// The smallest part one can crop to.
const LEAST: f32 = 24.0;
/// The smallest a line can be made, and the smallest that is worth understanding.
const TINY: f32 = 8.0;
const FORM: f32 = 18.0;

impl Sheet {
    pub fn new(w: f32, h: f32, seed: u32) -> Self { Self { w, h, marks: vec![], crop: None, past: vec![], next: vec![], tool: Tool::Pen, ink: 0, width: 1, sel: None, live: None, cut: None, held: None, seed } }
    pub fn plain(&self) -> bool { self.marks.is_empty() && self.crop.is_none() }
    pub fn can(&self) -> (bool, bool) { (!self.past.is_empty(), !self.next.is_empty()) }
    pub fn busy(&self) -> bool { self.held.is_some() }
    fn all(&self) -> Rect { Rect { x: 0.0, y: 0.0, w: self.w, h: self.h } }
    /// The part of the picture that is seen now: all of it while cropping.
    pub fn part(&self) -> Rect { if self.cut.is_some() { self.all() } else { self.crop.unwrap_or(self.all()) } }
    /// Which number a mark shows: they follow each other in the order they were put down.
    pub fn number(&self, i: usize) -> usize { self.marks[..i.min(self.marks.len())].iter().filter(|m| m.kind == Tool::Number).count() + 1 }

    fn note(&mut self) { self.past.push((self.marks.clone(), self.crop)); if self.past.len() > 80 { self.past.remove(0); } self.next.clear() }
    fn go(&mut self, back: bool) {
        let Some(s) = (if back { self.past.pop() } else { self.next.pop() }) else { return };
        let was = (std::mem::replace(&mut self.marks, s.0), std::mem::replace(&mut self.crop, s.1));
        if back { self.next.push(was) } else { self.past.push(was) }
        (self.sel, self.cut, self.live, self.held) = (None, None, None, None);
        if self.tool == Tool::Crop { self.tool = Tool::Move }
    }
    pub fn undo(&mut self) { self.go(true) }
    pub fn redo(&mut self) { self.go(false) }

    pub fn take(&mut self, t: Tool) {
        (self.tool, self.sel, self.live, self.held) = (t, None, None, None);
        self.cut = (t == Tool::Crop).then(|| self.crop.unwrap_or(Rect { x: self.w * 0.06, y: self.h * 0.06, w: self.w * 0.88, h: self.h * 0.88 }));
    }
    /// Only what was chosen stays. Or all of it again.
    pub fn chop(&mut self, whole: bool) {
        let Some(c) = self.cut.take() else { return };
        let new = if whole || c.w > self.w - 2.0 && c.h > self.h - 2.0 { None } else { Some(c) };
        if new != self.crop { self.note(); self.crop = new }
        self.tool = Tool::Move;
    }
    pub fn wipe(&mut self) { if let Some(i) = self.sel.take() { self.note(); self.marks.remove(i); } }
    pub fn color(&mut self, ink: u8) { self.ink = ink; if let Some(i) = self.sel && self.marks[i].ink != ink && self.marks[i].kind != Tool::Blur { self.note(); self.marks[i].ink = ink } }
    pub fn thick(&mut self, n: usize) { self.width = n; if let Some(i) = self.sel && self.marks[i].size != WIDTHS[n] && self.marks[i].kind != Tool::Blur { self.note(); self.marks[i].size = WIDTHS[n] } }
    pub fn make(&mut self, kind: Tool, p: Vec<P>) -> Mark { self.seed = self.seed.wrapping_mul(0x9e37_79b1).wrapping_add(0x7f4a_7c15); Mark { kind, p, ink: self.ink, size: WIDTHS[self.width], text: String::new(), wide: 0.0, seed: self.seed, form: Form::Free } }
    /// Words were typed: new ones, others in place of those of `i`, or none, and then it goes.
    pub fn write(&mut self, i: Option<usize>, m: Mark) {
        match i {
            Some(i) if self.marks.get(i) == Some(&m) => {}
            Some(i) if m.text.trim().is_empty() => { self.note(); self.marks.remove(i); self.sel = None }
            Some(i) => { self.note(); self.marks[i] = m; self.sel = Some(i) }
            None if m.text.trim().is_empty() => {}
            None => { self.note(); self.marks.push(m); self.sel = Some(self.marks.len() - 1) }
        }
    }

    /// The topmost thing under the mouse. `view`: how large a unit is seen.
    pub fn hit(&self, p: P, view: f32) -> Option<usize> {
        let k = 1.0 / view.min(1.0);
        let top = |is: &dyn Fn(&Mark) -> bool| (0..self.marks.len()).rev().find(|&i| is(&self.marks[i]));
        // What lies inside a circle or a frame can be reached through it.
        top(&|m| m.on(p, if m.thin() { 10.0 } else { 6.0 } * k)).or_else(|| top(&|m| !m.thin() && m.rect().grow(8.0 * k).has(p)))
    }
    /// The end of the chosen thing that is under the mouse.
    pub fn end(&self, p: P, view: f32) -> Option<usize> {
        let m = &self.marks[self.sel?];
        if !m.ends() { return None }
        (0..2).find(|&i| near(p, m.p[i], 14.0 / view.min(1.0)))
    }
    /// Where the chosen line can be pulled larger or smaller: the corners from the left above around, and the middles of the sides from the upper one around, if there is room for them.
    pub fn grips(&self, view: f32) -> Vec<(usize, P)> {
        let Some(m) = self.sel.and_then(|i| self.marks.get(i)).filter(|m| m.drawn() && !m.ends()) else { return vec![] };
        let (r, f) = (m.rect(), m.frame(view));
        let (x, y, room) = (f.x + f.w / 2.0, f.y + f.h / 2.0, 56.0 / view);
        let mut o: Vec<(usize, P)> = f.corners().into_iter().enumerate().collect();
        if f.w > room && r.h > 1.0 { o.extend([(4, (x, f.y)), (6, (x, f.y + f.h))]) }
        if f.h > room && r.w > 1.0 { o.extend([(5, (f.x + f.w, y)), (7, (f.x, y))]) }
        o
    }
    pub fn grip(&self, p: P, view: f32) -> Option<usize> { self.grips(view).into_iter().find(|g| near(p, g.1, 13.0 / view.min(1.0))).map(|g| g.0) }
    /// With the pencil in hand: whether a press here takes the form that is chosen, and does not begin another line.
    pub fn holds(&self, p: P, view: f32) -> bool {
        matches!(self.tool, Tool::Pen | Tool::Marker) && self.sel.and_then(|i| self.marks.get(i)).is_some_and(|m| m.form != Form::Free && if m.thin() { m.on(p, 10.0 / view.min(1.0)) } else { m.frame(view).has(p) })
    }
    /// The hand rests with the button down: what it drew becomes the form it stands for, if it is one.
    pub fn settle(&mut self) -> bool {
        let (Some(Held::New), Some(m)) = (&self.held, &mut self.live) else { return false };
        let r = m.rect();
        if !m.drawn() || r.w.hypot(r.h) < FORM { return false }
        let Some(f) = forms::find(&m.p) else { return false };
        let (hand, from) = (m.clone(), m.p[m.p.len() - 1]);
        (m.form, m.p) = (f.form, f.p);
        self.held = Some(Held::Set { from, was: m.clone(), hand, first: true });
        true
    }
    /// What the hand is at: pulling at one of the places around the chosen line, or moving something.
    pub fn pulled(&self) -> Option<usize> { if let Some(Held::Pull { i, .. }) = self.held { Some(i) } else { None } }
    pub fn moves(&self) -> bool { matches!(self.held, Some(Held::Move { .. })) }
    /// As it was drawn, while what it became is still in the hand.
    pub fn hand(&self) -> Option<&Mark> { if let Some(Held::Set { hand, first: true, .. }) = &self.held { Some(hand) } else { None } }
    pub fn corner(&self, p: P, view: f32) -> Option<usize> { let c = self.cut?.corners(); (0..4).find(|&i| near(p, c[i], 20.0 / view.min(1.0))) }

    pub fn down(&mut self, p: P, view: f32) -> Press {
        if let Some(was) = self.cut { self.held = Some(match self.corner(p, view) { Some(i) => Held::Corner { i, was }, None => Held::Cut { from: p, was } }); return Press::Done }
        if let Some(i) = self.end(p, view) { self.note(); self.held = Some(Held::End(i)); return Press::Done }
        if let (Some(i), Some(s)) = (self.grip(p, view), self.sel) { self.held = Some(Held::Pull { i, from: p, was: self.marks[s].clone(), first: true }); return Press::Done }
        if let Some(s) = self.sel && self.holds(p, view) { self.held = Some(Held::Move { from: p, was: self.marks[s].clone(), first: true }); return Press::Done }
        match self.tool {
            Tool::Move => {
                self.sel = self.hit(p, view);
                if let Some(i) = self.sel {
                    let m = self.marks[i].clone();
                    if m.kind != Tool::Blur { self.ink = m.ink; if let Some(w) = WIDTHS.iter().position(|w| *w == m.size) { self.width = w } }
                    self.held = Some(Held::Move { from: p, was: m, first: true });
                }
            }
            Tool::Number => { self.sel = None; self.note(); let m = self.make(Tool::Number, vec![p]); self.marks.push(m) }
            Tool::Text => { self.sel = None; return Press::Write(p, self.hit(p, view).filter(|i| self.marks[*i].kind == Tool::Text)) }
            Tool::Crop => {}
            t => { self.sel = None; let m = self.make(t, vec![p, p]); (self.live, self.held) = (Some(m), Some(Held::New)) }
        }
        Press::Done
    }
    /// The mouse moves with the button down. `even`: a square, and an arrow straight or at half a corner.
    pub fn drag(&mut self, p: P, view: f32, even: bool) {
        let (w, h) = (self.w, self.h);
        let on = (p.0.clamp(0.0, w), p.1.clamp(0.0, h));
        match &mut self.held {
            None => {}
            Some(Held::New) => if let Some(m) = &mut self.live {
                if m.drawn() { if !near(p, m.p[m.p.len() - 1], 1.2 / view.max(0.2)) { m.p.push(p) } } else { m.p[1] = if even { straight(m.kind, m.p[0], p) } else { p } }
            },
            Some(Held::End(i)) => if let Some(s) = self.sel { let m = &mut self.marks[s]; let other = m.p[1 - *i]; m.p[*i] = if even { straight(if m.thin() { Tool::Arrow } else { m.kind }, other, p) } else { p } },
            Some(Held::Set { from, was, first, .. }) => {
                if *first { if near(p, *from, 7.0 / view.max(0.2)) { return } (*from, *first) = (p, false) }
                let mut m = was.clone();
                if m.form == Form::Line { let q = (m.p[1].0 + p.0 - from.0, m.p[1].1 + p.1 - from.1); m.p[1] = if even { straight(Tool::Arrow, m.p[0], q) } else { q } } else {
                    // Away from its middle it grows, and towards it it shrinks.
                    let r = m.rect();
                    let c = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                    let k = ((p.0 - c.0).hypot(p.1 - c.1) / (from.0 - c.0).hypot(from.1 - c.1).max(TINY)).max(TINY / r.w.max(r.h));
                    m.swell(c, k, k);
                }
                self.live = Some(m);
            }
            Some(Held::Pull { i, from, was, first }) => {
                if *first && near(p, *from, 3.0 / view.max(0.2)) { return }
                let (mut m, begin, r) = (was.clone(), std::mem::replace(first, false), was.rect());
                let (dx, dy) = (p.0 - from.0, p.1 - from.1);
                // Which side goes with the mouse: the right and lower one, the other one, or neither.
                let (x, y) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)][*i];
                let grown = |by: f32, all: f32| if all < 1.0 { 1.0 } else { ((all + by) / all).max(TINY.min(all) / all) };
                let (mut kx, mut ky) = (grown(dx * x, r.w), grown(dy * y, r.h));
                // A corner keeps what is round round. With Shift it goes wherever the mouse does.
                if *i < 4 && !even { let n = r.w.hypot(r.h); kx = grown((dx * x * r.w + dy * y * r.h) / n, n); ky = kx }
                m.swell((r.x + if x < 0.0 { r.w } else { 0.0 }, r.y + if y < 0.0 { r.h } else { 0.0 }), kx, ky);
                if begin { self.note() }
                if let Some(s) = self.sel { self.marks[s] = m }
            }
            Some(Held::Move { from, was, first }) => {
                let from = *from;
                if *first && near(p, from, 3.0 / view.max(0.2)) { return }
                let (mut m, begin) = (was.clone(), std::mem::replace(first, false));
                m.go(p.0 - from.0, p.1 - from.1);
                if begin { self.note() }
                if let Some(s) = self.sel { self.marks[s] = m }
            }
            Some(Held::Cut { from, was }) => self.cut = Some(Rect { x: (was.x + p.0 - from.0).clamp(0.0, w - was.w), y: (was.y + p.1 - from.1).clamp(0.0, h - was.h), ..*was }),
            Some(Held::Corner { i, was }) => {
                let far = was.corners()[(*i + 2) % 4];
                // Pulled past the far corner it turns over, and stays inside the picture and not too small.
                let side = |v: f32, far: f32, all: f32| { let least = LEAST.min(all); if v >= far && far + least <= all { (far, (v - far).max(least)) } else { let l = v.min(far - least).max(0.0); (l, (far - l).max(least)) } };
                let ((x, w), (y, h)) = (side(on.0, far.0, w), side(on.1, far.1, h));
                self.cut = Some(Rect { x, y, w, h });
            }
        }
    }
    pub fn up(&mut self) {
        let held = self.held.take();
        // A form comes after the line it was, so taking back once gives the line again.
        if let Some(Held::Set { hand, .. }) = held { if let Some(m) = self.live.take() { let i = self.marks.len(); self.note(); self.marks.push(hand); self.note(); self.marks[i] = m; self.sel = Some(i) } return }
        // A press on it, and nothing more, lets go of it: the next line can begin inside.
        if matches!(held, Some(Held::Move { first: true, .. })) && self.tool != Tool::Move { self.sel = None }
        if held == Some(Held::New) && let Some(m) = self.live.take() {
            let (r, line) = (m.rect(), m.drawn());
            if if line { m.p.iter().any(|q| !near(*q, m.p[0], 4.0)) } else { r.w.hypot(r.h) > 8.0 } { self.note(); self.marks.push(m); if !line { self.sel = Some(self.marks.len() - 1) } }
        }
    }
    /// The arrow keys.
    pub fn nudge(&mut self, dx: f32, dy: f32) { if let Some(i) = self.sel { self.note(); self.marks[i].go(dx, dy) } }
}
fn near(a: P, b: P, d: f32) -> bool { (a.0 - b.0).hypot(a.1 - b.1) < d }
fn straight(kind: Tool, a: P, p: P) -> P {
    let (dx, dy) = (p.0 - a.0, p.1 - a.1);
    if kind == Tool::Arrow { let step = std::f32::consts::FRAC_PI_4; let f = (dy.atan2(dx) / step).round() * step; let n = dx.hypot(dy); return (a.0 + n * f.cos(), a.1 + n * f.sin()) }
    (p.0, a.1 + dx.abs() * if dy < 0.0 { -1.0 } else { 1.0 })
}

/// A very small copy of the picture, four bytes a pixel, blue first. All that a blur ever gets to see.
#[derive(Clone, PartialEq, Debug)]
pub struct Low { pub w: usize, pub h: usize, pub data: Vec<u8> }
impl Low {
    /// Mean colour of a part, given in shares of the whole.
    fn mean(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> [f32; 3] {
        let at = |v: f32, n: usize| ((v * n as f32) as isize).clamp(0, n as isize - 1) as usize;
        let (l, t) = (at(x0, self.w), at(y0, self.h));
        let (r, b) = (at(x1 - 1e-4, self.w).max(l), at(y1 - 1e-4, self.h).max(t));
        let (mut sum, mut n) = ([0f32; 3], 0f32);
        for y in t..=b { for x in l..=r { let p = &self.data[(y * self.w + x) * 4..]; for i in 0..3 { sum[i] += p[i] as f32 / 255.0 } n += 1.0 } }
        sum.map(|v| v / n)
    }
    /// How bright a part is, 0 to 1. `size`: how large the whole picture is, in the units of the part.
    pub fn light(&self, r: Rect, size: (f32, f32)) -> f32 { let m = self.mean(r.x / size.0, r.y / size.1, (r.x + r.w) / size.0, (r.y + r.h) / size.1); 0.11 * m[0] + 0.59 * m[1] + 0.30 * m[2] }
}
/// One square of a blur, in units, and how coarse the colours under them are taken.
const SQUARE: f32 = 11.0;
const PATCH: f32 = 44.0;
/// So few shades that other words in the same place give the same ones.
const STEPS: f32 = 8.0;
/// The squares that hide a part of the picture: how many across and down, and their colours. They are made from the rough shade of a few wide patches and from chance,
/// not from what stood there, so no one can work back to it, not even by trying every phone number there is.
pub fn squares(low: &Low, r: Rect, size: (f32, f32), seed: u32) -> (usize, usize, Vec<u8>) {
    let n = |v: f32, by: f32| ((v / by).round() as usize).max(1);
    let (w, h, gx, gy) = (n(r.w, SQUARE), n(r.h, SQUARE), n(r.w, PATCH), n(r.h, PATCH));
    let part = |x0: f32, y0: f32, x1: f32, y1: f32| low.mean((r.x + r.w * x0) / size.0, (r.y + r.h * y0) / size.1, (r.x + r.w * x1) / size.0, (r.y + r.h * y1) / size.1);
    // How light, how blue and how red. The last two are paler than they were: a quiet tint, not a pattern of its own.
    let patch: Vec<[f32; 3]> = (0..gx * gy).map(|i| {
        let (x, y) = ((i % gx) as f32, (i / gx) as f32);
        let c = part(x / gx as f32, y / gy as f32, (x + 1.0) / gx as f32, (y + 1.0) / gy as f32);
        let l = 0.114 * c[0] + 0.587 * c[1] + 0.299 * c[2];
        [(l * STEPS).round() / STEPS, ((c[0] - l) * 0.564 * STEPS * 2.0).round() / STEPS / 2.0 * 0.7, ((c[2] - l) * 0.713 * STEPS * 2.0).round() / STEPS / 2.0 * 0.7]
    }).collect();
    let chance = |x: usize, y: usize| { let mut v = seed ^ (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841); for m in [0x7feb_352du32, 0x297a_2d39] { v = (v ^ (v >> 15)).wrapping_mul(m) } (v ^ (v >> 15)) as f32 / u32::MAX as f32 };
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h { for x in 0..w {
        // Between the middles of the patches the colours run into each other.
        let on = |i: usize, n: usize, g: usize| { let v = ((i as f32 + 0.5) / n as f32 * g as f32 - 0.5).clamp(0.0, g as f32 - 1.0); (v as usize, (v as usize + 1).min(g - 1), v.fract()) };
        let ((x0, x1, fx), (y0, y1, fy)) = (on(x, w, gx), on(y, h, gy));
        let c = chance(x, y) - 0.5;
        let mix = |i: usize| { let l = |a: f32, b: f32, t: f32| a + (b - a) * t; l(l(patch[y0 * gx + x0][i], patch[y0 * gx + x1][i], fx), l(patch[y1 * gx + x0][i], patch[y1 * gx + x1][i], fx), fy) };
        let (l, b, r) = (mix(0), mix(1), mix(2));
        // Light things get darker squares, dark things lighter ones, so that it is always seen that something is hidden.
        let l = l + 0.34 * if l > 0.5 { c - 0.42 } else { c + 0.42 };
        for v in [l + 1.772 * b, l - 0.344 * b - 0.714 * r, l + 1.402 * r] { out.push((v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8) }
        out.push(255);
    } }
    (w, h, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sheet() -> Sheet { Sheet::new(800.0, 500.0, 7) }
    fn draw(s: &mut Sheet, t: Tool, a: P, b: P) { s.take(t); s.down(a, 1.0); for i in 1..=8 { s.drag((a.0 + (b.0 - a.0) * i as f32 / 8.0, a.1 + (b.1 - a.1) * i as f32 / 8.0), 1.0, false) } s.up() }
    #[test]
    fn every_tool_leaves_one_thing_and_undo_takes_each_back() {
        let mut s = sheet();
        for t in [Tool::Pen, Tool::Marker, Tool::Arrow, Tool::Box, Tool::Blur] { draw(&mut s, t, (100.0, 100.0), (200.0, 160.0)) }
        assert_eq!(s.marks.iter().map(|m| m.kind).collect::<Vec<_>>(), [Tool::Pen, Tool::Marker, Tool::Arrow, Tool::Box, Tool::Blur]);
        let full = s.marks.clone();
        for n in (0..5).rev() { s.undo(); assert_eq!(s.marks.len(), n) }
        assert_eq!(s.can(), (false, true));
        for _ in 0..5 { s.redo() }
        assert_eq!(s.marks, full);
        s.undo();
        draw(&mut s, Tool::Box, (10.0, 10.0), (60.0, 60.0));
        assert!(!s.can().1, "something new ends what could be done again");
    }
    #[test]
    fn a_slip_of_the_mouse_leaves_nothing() {
        let mut s = sheet();
        for t in [Tool::Pen, Tool::Arrow, Tool::Box] { s.take(t); s.down((50.0, 50.0), 1.0); s.drag((52.0, 51.0), 1.0, false); s.up() }
        assert!(s.plain() && !s.can().0);
        // A quick stroke of which the mouse told only its two ends is one all the same.
        s.take(Tool::Pen);
        s.down((50.0, 50.0), 1.0);
        s.drag((200.0, 90.0), 1.0, false);
        s.up();
        assert_eq!(s.marks.len(), 1);
    }
    #[test]
    fn things_can_be_chosen_moved_and_pulled_by_an_end() {
        let mut s = sheet();
        draw(&mut s, Tool::Arrow, (100.0, 100.0), (300.0, 100.0));
        draw(&mut s, Tool::Box, (400.0, 100.0), (500.0, 200.0));
        s.take(Tool::Move);
        assert_eq!((s.hit((200.0, 106.0), 1.0), s.hit((200.0, 130.0), 1.0), s.hit((450.0, 150.0), 1.0)), (Some(0), None, Some(1)));
        s.down((200.0, 100.0), 1.0);
        s.drag((201.0, 101.0), 1.0, false);
        assert_eq!(s.marks[0].p[0], (100.0, 100.0), "a click does not move it");
        s.drag((220.0, 140.0), 1.0, false);
        s.up();
        assert_eq!(s.marks[0].p, [(120.0, 140.0), (320.0, 140.0)]);
        s.down((320.0, 140.0), 1.0);
        s.drag((400.0, 300.0), 1.0, false);
        s.up();
        assert_eq!(s.marks[0].p, [(120.0, 140.0), (400.0, 300.0)]);
        s.undo();
        s.undo();
        assert_eq!(s.marks[0].p, [(100.0, 100.0), (300.0, 100.0)]);
    }
    /// Round a middle by hand, not quite evenly, and a little past where it began.
    fn ring(s: &mut Sheet, c: P, r: f32) {
        let at = |t: f32| { let r = r * (1.0 + 0.04 * (t * 3.0).sin()); (c.0 + r * t.cos(), c.1 + 0.95 * r * t.sin()) };
        s.down(at(0.0), 1.0);
        for i in 1..=80 { s.drag(at(i as f32 * 0.081), 1.0, false) }
    }
    #[test]
    fn a_hand_that_rests_makes_a_true_circle_of_its_line() {
        let mut s = sheet();
        ring(&mut s, (300.0, 200.0), 60.0);
        assert!(s.settle() && s.hand().is_some());
        assert!(!s.settle(), "once is enough");
        // The hand shakes a little as it lets go.
        let was = s.live.clone().unwrap();
        s.drag((was.rect().x + was.rect().w + 3.0, 200.0 + 12.0), 1.0, false);
        s.up();
        let (m, r) = (&s.marks[0], s.marks[0].rect());
        assert_eq!((s.marks.len(), s.sel, m.form, m), (1, Some(0), Form::Round, &was));
        assert!((r.w - r.h).abs() < 0.01 && (r.w - 118.0).abs() < 6.0 && (r.x + r.w / 2.0 - 300.0).abs() < 4.0, "{r:?}");
        s.undo();
        assert!(s.marks[0].form == Form::Free && s.marks[0].p.len() > 50, "the line as it was drawn is there again");
        s.undo();
        assert!(s.plain());
        s.redo();
        s.redo();
        assert_eq!(s.marks[0].form, Form::Round);
    }
    #[test]
    fn still_in_the_hand_it_grows_with_the_mouse() {
        let mut s = sheet();
        ring(&mut s, (300.0, 200.0), 60.0);
        s.settle();
        for x in [370.0, 390.0, 420.0] { s.drag((x, 212.0), 1.0, false) }
        s.up();
        let r = s.marks[0].rect();
        assert!((r.w - r.h).abs() < 0.01 && (150.0..210.0).contains(&r.w), "{r:?}");
        // A line follows with the end that is held.
        s.take(Tool::Pen);
        s.down((100.0, 400.0), 1.0);
        for i in 1..=40 { s.drag((100.0 + 5.0 * i as f32, 400.0 + (i % 3) as f32), 1.0, false) }
        assert!(s.settle());
        for q in [(320.0, 400.0), (330.0, 450.0)] { s.drag(q, 1.0, false) }
        s.up();
        let m = &s.marks[1];
        assert!(m.form == Form::Line && near(m.p[0], (100.0, 401.0), 3.0) && near(m.p[1], (310.0, 451.0), 12.0), "{:?}", m.p);
    }
    #[test]
    fn a_form_is_pulled_by_its_corners_and_sides_and_moved_by_its_inside() {
        let mut s = sheet();
        ring(&mut s, (300.0, 200.0), 60.0);
        s.settle();
        s.up();
        let was = s.marks[0].rect();
        let g = s.grips(1.0);
        assert_eq!(g.len(), 8);
        // The lower right corner: larger, still round, and the upper left one stays.
        let q = g[2].1;
        assert_eq!(s.grip(q, 1.0), Some(2));
        s.down(q, 1.0);
        for d in [2.0, 20.0, 40.0] { s.drag((q.0 + d, q.1 + d), 1.0, false) }
        s.up();
        let r = s.marks[0].rect();
        assert!((r.w - r.h).abs() < 0.01 && (r.w - was.w - 40.0).abs() < 0.5 && (r.x - was.x).abs() < 0.01 && (r.y - was.y).abs() < 0.01, "{r:?}");
        // A side: only wider. And never turned over, however far.
        let q = s.grips(1.0).into_iter().find(|g| g.0 == 5).unwrap().1;
        s.down(q, 1.0);
        s.drag((q.0 + 30.0, q.1 + 9.0), 1.0, false);
        let wide = s.marks[0].rect();
        assert!((wide.w - r.w - 30.0).abs() < 0.01 && (wide.h - r.h).abs() < 0.01);
        s.drag((q.0 - 900.0, q.1), 1.0, false);
        assert!((s.marks[0].rect().w - TINY).abs() < 0.01);
        s.up();
        s.undo();
        assert_eq!(s.marks[0].rect(), r);
        // The inside of what is chosen moves it. A press alone lets go of it, and then a line begins there.
        s.sel = Some(0);
        assert!(s.holds((r.x + 30.0, r.y + 40.0), 1.0));
        s.down((r.x + 30.0, r.y + 40.0), 1.0);
        s.drag((r.x + 50.0, r.y + 90.0), 1.0, false);
        s.up();
        assert_eq!((s.marks.len(), (s.marks[0].rect().x - r.x).round(), (s.marks[0].rect().y - r.y).round()), (1, 20.0, 50.0));
        s.down((320.0, 260.0), 1.0);
        s.up();
        assert_eq!((s.sel, s.marks.len()), (None, 1));
        s.down((300.0, 260.0), 1.0);
        s.drag((340.0, 262.0), 1.0, false);
        s.up();
        assert_eq!(s.marks.len(), 2);
    }
    #[test]
    fn what_lies_inside_a_circle_is_reached_through_it() {
        let mut s = sheet();
        draw(&mut s, Tool::Arrow, (290.0, 200.0), (330.0, 200.0));
        s.take(Tool::Pen);
        ring(&mut s, (300.0, 200.0), 60.0);
        s.settle();
        s.up();
        assert_eq!([(310.0, 203.0), (300.0, 230.0), (359.0, 200.0), (420.0, 200.0)].map(|p| s.hit(p, 1.0)), [Some(0), Some(1), Some(1), None]);
    }
    #[test]
    fn colour_and_width_go_to_what_is_chosen() {
        let mut s = sheet();
        draw(&mut s, Tool::Box, (100.0, 100.0), (200.0, 200.0));
        s.color(3);
        s.thick(2);
        assert_eq!((s.marks[0].ink, s.marks[0].size), (3, 9.0));
        s.wipe();
        assert!(s.marks.is_empty());
        for _ in 0..3 { s.undo() }
        assert_eq!((s.marks[0].ink, s.marks[0].size), (0, 5.0));
    }
    #[test]
    fn numbers_follow_each_other_also_after_one_goes() {
        let mut s = sheet();
        s.take(Tool::Number);
        for x in 1..=3 { s.down((x as f32 * 100.0, 50.0), 1.0); s.up() }
        assert_eq!([0, 1, 2].map(|i| s.number(i)), [1, 2, 3]);
        s.take(Tool::Move);
        s.down((100.0, 50.0), 1.0);
        s.up();
        s.wipe();
        assert_eq!((s.marks.len(), s.number(1)), (2, 2));
    }
    #[test]
    fn words_new_changed_and_emptied() {
        let mut s = sheet();
        s.take(Tool::Text);
        assert_eq!(s.down((100.0, 100.0), 1.0), Press::Write((100.0, 100.0), None));
        let mut m = s.make(Tool::Text, vec![(100.0, 100.0)]);
        s.write(None, m.clone());
        assert!(s.plain(), "nothing typed, nothing there");
        (m.text, m.wide) = ("שלום".into(), 2.0);
        s.write(None, m.clone());
        s.take(Tool::Text);
        assert_eq!(s.down((110.0, 100.0), 1.0), Press::Write((110.0, 100.0), Some(0)));
        s.write(Some(0), m.clone());
        assert!(s.can().0);
        s.undo();
        assert!(!s.can().0, "the same words are not a change");
        s.redo();
        m.text = "  ".into();
        s.write(Some(0), m);
        assert!(s.marks.is_empty());
    }
    #[test]
    fn cropping_stays_inside_and_can_be_changed_later() {
        let mut s = sheet();
        s.take(Tool::Crop);
        s.down((48.0, 30.0), 1.0);
        s.drag((-90.0, 100.0), 1.0, false);
        let c = s.cut.unwrap();
        assert_eq!((c.x, c.y), (0.0, 100.0));
        // Past the opposite corner, and then moved far outside.
        s.drag((900.0, 900.0), 1.0, false);
        let c = s.cut.unwrap();
        assert!(c.x + c.w <= 800.0 && c.y + c.h <= 500.0 && c.w >= LEAST && c.h >= LEAST, "{c:?}");
        s.up();
        s.down((c.x + c.w / 2.0, c.y + c.h / 2.0), 0.4);
        s.up();
        s.take(Tool::Crop);
        s.down((400.0, 250.0), 1.0);
        s.drag((-900.0, -900.0), 1.0, false);
        s.up();
        let c = s.cut.unwrap();
        assert_eq!((c.x, c.y), (0.0, 0.0));
        s.chop(false);
        assert_eq!((s.crop, s.part(), s.tool), (Some(c), c, Tool::Move));
        s.take(Tool::Crop);
        assert_eq!((s.cut, s.part().w), (Some(c), 800.0), "all of the picture is there again");
        s.chop(true);
        assert!(s.crop.is_none());
        s.undo();
        assert_eq!(s.crop, Some(c));
    }
    #[test]
    fn every_corner_can_be_pulled_anywhere() {
        for i in 0..4 { for p in [(-50.0, -50.0), (400.0, 250.0), (5000.0, 10.0), (60.0, 5000.0), (799.0, 499.0)] {
            let mut s = sheet();
            s.take(Tool::Crop);
            let c = s.cut.unwrap().corners()[i];
            s.down(c, 1.0);
            s.drag(p, 1.0, false);
            let c = s.cut.unwrap();
            assert!(c.x >= 0.0 && c.y >= 0.0 && c.x + c.w <= 800.01 && c.y + c.h <= 500.01 && c.w >= LEAST - 0.01 && c.h >= LEAST - 0.01, "{i} {p:?} {c:?}");
        } }
    }
    #[test]
    fn shift_makes_squares_and_straight_arrows() {
        let mut s = sheet();
        s.take(Tool::Box);
        s.down((100.0, 100.0), 1.0);
        s.drag((180.0, 130.0), 1.0, true);
        s.up();
        let r = s.marks[0].rect();
        assert_eq!((r.w, r.h), (80.0, 80.0));
        s.take(Tool::Arrow);
        s.down((300.0, 100.0), 1.0);
        s.drag((400.0, 108.0), 1.0, true);
        s.up();
        assert!((s.marks[1].p[1].1 - 100.0).abs() < 0.01);
    }
    /// Lines of dark strokes on white, a different one for each `n`: like other digits in the same place.
    fn letters(n: usize) -> Low {
        let mut data = vec![255u8; 320 * 200 * 4];
        for y in 60..80 { for x in 40..140 { if (x * 7 + y * 3 + n * (x / 4 + y / 3)).is_multiple_of(3) { data[(y * 320 + x) * 4..][..3].fill(0) } } }
        Low { w: 320, h: 200, data }
    }
    #[test]
    fn a_blur_says_nothing_about_what_stood_there() {
        let r = Rect { x: 40.0, y: 60.0, w: 100.0, h: 20.0 };
        let one = squares(&letters(0), r, (320.0, 200.0), 5);
        assert_eq!((one.0, one.1, one.2.len()), (9, 2, 72));
        let same = (1..200).filter(|n| squares(&letters(*n), r, (320.0, 200.0), 5) == one).count();
        assert!(same > 190, "other words look the same: {same} of 199");
        let other = squares(&letters(0), r, (320.0, 200.0), 6);
        assert!(one.2.iter().zip(&other.2).map(|(a, b)| a.abs_diff(*b)).max().unwrap() > 25);
        // It is seen on white and on black.
        for v in [255u8, 0] {
            let c = squares(&Low { w: 4, h: 4, data: vec![v; 64] }, r, (320.0, 200.0), 1).2;
            assert!(c.chunks_exact(4).filter(|p| p[0].abs_diff(v) > 12).count() > 12);
        }
    }
    #[test]
    fn squares_fit_any_size() {
        let low = letters(1);
        for (w, h) in [(0.4, 0.4), (5.0, 300.0), (320.0, 200.0)] { let (a, b, c) = squares(&low, Rect { x: 319.0, y: -4.0, w, h }, (320.0, 200.0), 1); assert_eq!(a * b * 4, c.len()) }
        assert!(low.light(Rect { x: 200.0, y: 100.0, w: 50.0, h: 50.0 }, (320.0, 200.0)) > 0.99);
    }
}
