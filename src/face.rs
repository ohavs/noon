//! What stands on each widget: a list of simple things to draw. The list is compared with the one that is on the screen, so a widget is painted only when something on it really changed.
use crate::agenda::{Book, hours, until};
use crate::dates::Date;
use crate::ics::Event;
use crate::sky::{self, Sky};
use crate::tasks::{Tasks, clock, label};
use crate::tone::Tone;
use crate::widget::{Box4, GAP, Kind, U};
use std::f32::consts::TAU;

pub type Ink = [f32; 4];
const fn hex(c: u32, a: f32) -> Ink { [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, a] }
const fn white(a: f32) -> Ink { [1.0, 1.0, 1.0, a] }
const WHITE: Ink = white(1.0);
const LOW: Ink = hex(0xff8276, 1.0);

/// The colours of a widget: the card, words that step back, the one that stands out, and what is written on that.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Paint { pub card: Ink, pub soft: Ink, pub hot: Ink, pub dark: Ink }
impl Default for Paint { fn default() -> Self { Self { card: hex(0x11141c, 0.92), soft: white(0.8), hot: hex(0xff9a62, 1.0), dark: hex(0x14100e, 1.0) } } }
impl Paint {
    /// The same in one colour of the wallpaper.
    pub fn of(t: &Tone) -> Self { let c = |[r, g, b]: [f32; 3], a| [r, g, b, a]; Self { card: c(t.at(0.36, 1.0, 0.0), 0.94), soft: c(t.at(0.92, 0.35, 0.0), 0.88), hot: c(t.at(0.84, 1.0, 0.05), 1.0), dark: c(t.at(0.2, 0.4, 0.0), 1.0) } }
    /// On the way from one to another.
    pub fn toward(&self, to: &Self, p: f32) -> Self { let m = |a: Ink, b: Ink| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * p); Self { card: m(self.card, to.card), soft: m(self.soft, to.soft), hot: m(self.hot, to.hot), dark: m(self.dark, to.dark) } }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side { Left, Mid, Right }
#[derive(Clone, PartialEq, Debug)]
pub enum Op {
    /// A tile with soft corners, or its edge when `line` is more than nothing.
    Tile { b: Box4, r: f32, line: f32, c: Ink },
    /// Fully round at its ends.
    Bar { b: Box4, c: Ink },
    Dot { x: f32, y: f32, r: f32, c: Ink },
    /// Part of a ring, clockwise from the top.
    Ring { x: f32, y: f32, r: f32, part: f32, line: f32, c: Ink },
    Line { a: (f32, f32), b: (f32, f32), line: f32, c: Ink },
    Icon { name: &'static str, x: f32, y: f32, s: f32, line: f32, full: bool, c: Ink },
    Text { s: String, x: f32, y: f32, size: f32, weight: u32, c: Ink, side: Side, max: f32, struck: bool },
    /// An icon and a word, together in the middle.
    Label { icon: &'static str, s: String, x: f32, y: f32, c: Ink },
    /// The picture of the song. The number tells one from another.
    Cover { b: Box4, r: f32, id: u64 },
}
/// What can be pressed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit { Join, Check(u8), Write, Connect, City, Play, Next, Prev, Timer }

pub struct Song<'a> { pub title: &'a str, pub artist: &'a str, pub playing: bool, pub part: f32, pub cover: Option<u64> }
pub struct Watch { pub shown: f32, pub part: f32, pub run: bool, pub mode: u8 }
#[derive(Clone, PartialEq, Debug)]
pub struct Charge { pub icon: &'static str, pub name: String, pub level: u8, pub fills: bool }
/// Everything the widgets may tell. `now` counts minutes, as the clock on the wall shows them.
pub struct News<'a> { pub now: i64, pub he: bool, pub book: &'a Book, pub cals: bool, pub tasks: &'a Tasks, pub sky: Option<(&'a Sky, &'a str, i64)>, pub song: Option<Song<'a>>, pub watch: Watch, pub power: &'a [Charge], pub colour: &'a dyn Fn(u64) -> Ink }

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Sheet { pub ops: Vec<Op>, pub hits: Vec<(Box4, Hit)> }
impl Sheet { pub fn at(&self, x: f32, y: f32) -> Option<Hit> { self.hits.iter().rev().find(|(b, _)| x >= b[0] && y >= b[1] && x < b[0] + b[2] && y < b[1] + b[3]).map(|h| h.1) } }

/// `over`: what the mouse is on.
pub fn draw(kind: Kind, big: bool, n: &News, p: &Paint, over: Option<Hit>) -> Sheet {
    let mut c = Pen { w: if big { U * 2.0 + GAP } else { U }, he: n.he, p: *p, over, out: Sheet::default() };
    let all = [0.0, 0.0, c.w, U];
    c.out.ops.push(Op::Tile { b: all, r: 34.0, line: 0.0, c: p.card });
    c.out.ops.push(Op::Tile { b: [0.5, 0.5, c.w - 1.0, U - 1.0], r: 33.5, line: 1.0, c: white(0.12) });
    match kind { Kind::Clock => c.clock(big, n), Kind::Date => c.date(big, n), Kind::Sky => c.sky(big, n), Kind::Next => c.next(big, n), Kind::Todo => c.todo(big, n), Kind::Song => c.song(big, n), Kind::Focus => c.focus(big, n), Kind::Power => c.power(big, n) }
    c.out
}
fn degrees(t: f32) -> String { let t = t.round() as i32; if t < 0 { format!("\u{200e}{t}°") } else { format!("{t}°") } }
/// The day only when it is not today.
fn when(at: i64, whole: bool, now: i64, he: bool) -> String { if at.div_euclid(1440) != now.div_euclid(1440) { label(at, true, now, he) } else if whole { String::new() } else { clock(at) } }

const PAD: f32 = 15.0;
struct Pen { w: f32, he: bool, p: Paint, over: Option<Hit>, out: Sheet }
impl Pen {
    fn t(&self, he: &'static str, en: &'static str) -> &'static str { if self.he { he } else { en } }
    /// The left of something `w` wide that begins `a` after the side where reading begins.
    fn x(&self, a: f32, w: f32) -> f32 { if self.he { self.w - a - w } else { a } }
    fn op(&mut self, o: Op) { self.out.ops.push(o) }
    fn text(&mut self, s: &str, x: f32, y: f32, (size, weight): (f32, u32), c: Ink, side: Side, max: f32) { if !s.is_empty() { self.op(Op::Text { s: s.into(), x, y, size, weight, c, side, max, struck: false }) } }
    fn start(&mut self, s: &str, a: f32, y: f32, f: (f32, u32), c: Ink, max: f32) { let (x, side) = if self.he { (self.w - a, Side::Right) } else { (a, Side::Left) }; self.text(s, x, y, f, c, side, max) }
    /// From the far side.
    fn end(&mut self, s: &str, a: f32, y: f32, f: (f32, u32), c: Ink, max: f32) { let (x, side) = if self.he { (a, Side::Left) } else { (self.w - a, Side::Right) }; self.text(s, x, y, f, c, side, max) }
    fn icon(&mut self, name: &'static str, x: f32, y: f32, s: f32, c: Ink) { self.op(Op::Icon { name, x: x - s / 2.0, y: y - s / 2.0, s, line: 2.0, full: false, c }) }
    fn button(&mut self, b: Box4, h: Hit, hot: bool, icon: &'static str, word: &str) {
        let (over, a) = (self.over == Some(h), self.p.hot);
        let ground = match (hot, over) { (true, true) => [a[0] + (1.0 - a[0]) * 0.3, a[1] + (1.0 - a[1]) * 0.3, a[2] + (1.0 - a[2]) * 0.3, 1.0], (true, _) => a, (_, o) => white(if o { 0.26 } else { 0.15 }) };
        let (ink, x, y) = (if hot { self.p.dark } else { WHITE }, b[0] + b[2] / 2.0, b[1] + b[3] / 2.0);
        self.op(Op::Bar { b, c: ground });
        if word.is_empty() { self.op(Op::Icon { name: icon, x: x - 8.0, y: y - 8.0, s: 16.0, line: 2.0, full: true, c: ink }) } else { self.op(Op::Label { icon, s: word.into(), x, y, c: ink }) }
        self.out.hits.push(([b[0] - 3.0, b[1] - 3.0, b[2] + 6.0, b[3] + 6.0], h));
    }
    /// Nothing to tell yet, and the way to change that.
    fn empty(&mut self, icon: &'static str, words: &str, way: Option<(Hit, &str)>) {
        let (x, y) = (self.w / 2.0, if way.is_some() { 0.0 } else { 14.0 });
        self.icon(icon, x, 42.0 + y, 26.0, self.p.soft);
        self.text(words, x, 76.0 + y, (13.5, 600), WHITE, Side::Mid, self.w - 20.0);
        if let Some((h, word)) = way { self.button([if self.w > U { x - 70.0 } else { PAD }, 103.0, if self.w > U { 140.0 } else { U - PAD * 2.0 }, 32.0], h, true, "plus", word) }
    }

    fn clock(&mut self, big: bool, n: &News) {
        let (m, cx, cy, k) = (n.now.rem_euclid(1440) as f32, self.x(PAD, 120.0) + 60.0, 75.0, 120.0 / 112.0);
        let at = |a: f32, r: f32| (cx + a.sin() * r * k, cy - a.cos() * r * k);
        for i in 0..12 { let (a, far) = (i as f32 / 12.0 * TAU, i % 3 == 0); self.op(Op::Line { a: at(a, 50.0), b: at(a, if far { 42.0 } else { 46.0 }), line: if far { 3.0 } else { 2.0 }, c: white(if far { 1.0 } else { 0.5 }) }) }
        for (a, r, line) in [(m / 720.0 * TAU, 26.0, 6.0), (m % 60.0 / 60.0 * TAU, 40.0, 4.0)] { self.op(Op::Line { a: (cx, cy), b: at(a, r), line, c: WHITE }) }
        self.op(Op::Dot { x: cx, y: cy, r: 3.8, c: self.p.hot });
        if big {
            let d = Date::of(n.now.div_euclid(1440));
            self.start(&clock(n.now), 153.0, 64.0, (44.0, 700), WHITE, 150.0);
            self.start(&d.write(0, n.he), 154.0, 99.0, (13.0, 500), self.p.soft, 148.0);
        }
    }
    fn date(&mut self, big: bool, n: &News) {
        let d = Date::of(n.now.div_euclid(1440));
        let p = self.p;
        self.start(d.weekday_name(n.he), PAD, 23.5, (13.5, 700), p.hot, 120.0);
        self.start(&d.d.to_string(), PAD, 63.0, (44.0, 700), WHITE, 120.0);
        self.start(d.month_name(n.he), PAD, 107.5, (13.5, 600), WHITE, 120.0);
        self.start(&if n.he { d.hebrew() } else { d.y.to_string() }, PAD, 125.5, (13.0, 500), p.soft, 120.0);
        if !big { return }
        let first = d.month(0);
        let rows = (first.weekday() as u32 + first.length()).div_ceil(7);
        let (one, high) = (24.0, 20f32.min(122.0 / (rows + 1) as f32));
        let top = 75.0 - high * (rows + 1) as f32 / 2.0;
        let names = if n.he { ["א", "ב", "ג", "ד", "ה", "ו", "ש"] } else { ["S", "M", "T", "W", "T", "F", "S"] };
        let from = self.w - PAD - one * 7.0;
        for (i, s) in names.iter().enumerate() { let x = self.x(from + i as f32 * one, one) + one / 2.0; self.text(s, x, top + high / 2.0, (12.5, 500), p.soft, Side::Mid, one) }
        for i in 1..=first.length() {
            let at = first.weekday() as u32 + i - 1;
            let (x, y) = (self.x(from + (at % 7) as f32 * one, one) + one / 2.0, top + high * ((at / 7) as f32 + 1.5));
            let now = i == d.d;
            if now { self.op(Op::Bar { b: [x - 11.5, y - high / 2.0, 23.0, high], c: p.hot }) }
            self.text(&i.to_string(), x, y, (12.5, if now { 700 } else { 600 }), if now { p.dark } else { WHITE }, Side::Mid, one);
        }
    }
    fn sky(&mut self, big: bool, n: &News) {
        let Some((s, city, now)) = n.sky else { return self.empty("cloud-sun", self.t("עוד לא נבחרה עיר", "No city yet"), Some((Hit::City, self.t("בחירת עיר", "Choose"))) ) };
        let (p, (t, code, day)) = (self.p, s.present(now));
        self.start(&degrees(t), PAD, 37.0, (44.0, 700), WHITE, 90.0);
        let x = self.x(self.w - PAD - 30.0, 30.0) + 15.0;
        self.icon(sky::icon(code, day), x, 37.0, 30.0, p.hot);
        let most = s.week(now).next().map(|d| if n.he { format!("עד {}", degrees(d.hi)) } else { format!("up to {}", degrees(d.hi)) });
        let words = sky::words(code, day, n.he);
        if !big {
            self.start(city, PAD, 104.0, (13.5, 600), WHITE, 120.0);
            return self.start(&most.map_or(words.into(), |m| format!("{words}, {m}")), PAD, 125.0, (13.0, 500), p.soft, 120.0);
        }
        self.start(city, 96.0, 28.0, (13.5, 600), WHITE, 150.0);
        self.start(&most.map_or(words.into(), |m| format!("{words}, {m}")), 96.0, 47.0, (13.0, 500), p.soft, 150.0);
        let one = (self.w - PAD * 2.0) / 5.0;
        for (i, h) in s.from_now(now).take(5).enumerate() {
            let x = self.x(PAD + i as f32 * one, one) + one / 2.0;
            let (t, code, day) = if i == 0 { (t, code, day) } else { (h.t, h.code, h.day) };
            self.text(&if i == 0 { self.t("עכשיו", "Now").into() } else { clock(h.at) }, x, 80.0, (13.0, 500), p.soft, Side::Mid, one);
            self.icon(sky::icon(code, day), x, 102.5, 20.0, WHITE);
            self.text(&degrees(t), x, 125.0, (13.5, 600), WHITE, Side::Mid, one);
        }
    }
    fn next(&mut self, big: bool, n: &News) {
        let p = self.p;
        if !n.cals { return self.empty("calendar-days", self.t("עוד אין יומן", "No calendar yet"), Some((Hit::Connect, self.t("חיבור", "Connect")))) }
        let name = |e: &Event| if e.title.is_empty() { if n.he { "בלי שם" } else { "No name" }.to_string() } else { e.title.clone() };
        let soon = n.book.soon(n.now);
        let join = self.t("הצטרף", "Join");
        if !big {
            let Some((_, e)) = soon else { return self.empty("calendar-days", self.t("אין פגישות", "No meetings"), None) };
            self.start(&until(e.start, n.now, n.he), PAD, 23.5, (13.5, 700), p.hot, 120.0);
            self.start(&name(e), PAD, 48.5, (16.0, 600), WHITE, 120.0);
            let link = e.link.is_some();
            let (a, b) = if e.place.is_empty() { (hours(e, n.he), String::new()) } else { (e.place.clone(), hours(e, n.he)) };
            self.start(&a, PAD, 71.5, (13.0, 500), p.soft, 120.0);
            if link { self.button([PAD, 103.0, 120.0, 32.0], Hit::Join, true, "video", join) } else { self.start(&b, PAD, 91.0, (13.0, 500), p.soft, 120.0) }
            return;
        }
        let today = n.now.div_euclid(1440);
        let left = |day: i64| -> Vec<&(u64, Event)> { n.book.on(day).into_iter().filter(|(_, e)| e.whole || e.end.max(e.start + 1) > n.now).collect() };
        let (mut day, mut all) = (today, left(today));
        if all.is_empty() { (day, all) = (today + 1, left(today + 1)) }
        if all.is_empty() { return self.empty("calendar-days", self.t("אין פגישות", "No meetings"), None) }
        self.start(if day == today { self.t("היום", "Today") } else { self.t("מחר", "Tomorrow") }, PAD, 23.5, (13.5, 700), p.hot, 200.0);
        if all.len() > 3 { let s = if n.he { format!("ועוד {}", all.len() - 3) } else { format!("{} more", all.len() - 3) }; self.end(&s, PAD, 23.5, (13.0, 500), p.soft, 80.0) }
        for (i, (key, e)) in all.into_iter().take(3).enumerate() {
            let y = 53.0 + i as f32 * 35.0;
            let x = self.x(PAD, 4.0);
            self.op(Op::Bar { b: [x, y - 10.0, 4.0, 20.0], c: (n.colour)(*key) });
            let time = if e.whole { self.t("כל היום", "All day").to_string() } else { clock(e.start) };
            self.end(&time, PAD, y, (13.0, 500), p.soft, 60.0);
            let mut room = self.w - PAD * 2.0 - 12.0 - 60.0;
            if e.link.is_some() && soon.is_some_and(|s| s.1 == *e) { let x = self.x(self.w - PAD - 50.0 - 74.0, 74.0); self.button([x, y - 14.5, 74.0, 29.0], Hit::Join, true, "", join); room -= 80.0 }
            self.start(&name(e), PAD + 12.0, y, (13.5, 600), WHITE, room);
        }
    }
    fn todo(&mut self, big: bool, n: &News) {
        let (p, left) = (self.p, n.tasks.left());
        // Those that wait come first, then what was done today.
        let (all, _) = n.tasks.shown(n.now);
        let mut rows: Vec<_> = all.into_iter().enumerate().collect();
        rows.sort_by_key(|(_, t)| t.done.is_some());
        if rows.is_empty() { return self.empty("list-todo", self.t("אין משימות", "Nothing to do"), Some((Hit::Write, self.t("הוספה", "Add")))) }
        let title = match (left, n.he) { (0, true) => "הכול בוצע".into(), (0, _) => "All done".into(), (1..=3, true) => "משימות".into(), (1..=3, _) => "Tasks".into(), (k, true) => format!("{k} משימות"), (k, _) => format!("{k} tasks") };
        self.start(&title, PAD, 23.5, (13.5, 700), p.hot, self.w - 60.0);
        let x = self.x(self.w - PAD - 22.0, 22.0) + 11.0;
        self.op(Op::Dot { x, y: 24.0, r: 11.0, c: white(if self.over == Some(Hit::Write) { 0.26 } else { 0.15 }) });
        self.icon("plus", x, 24.0, 14.0, WHITE);
        self.out.hits.push(([x - 17.0, 6.0, 34.0, 32.0], Hit::Write));
        for (row, (i, t)) in rows.into_iter().take(3).enumerate() {
            let (y, done, hit) = (53.0 + row as f32 * 35.0, t.done.is_some(), Hit::Check(i.min(255) as u8));
            let x = self.x(PAD, 17.0) + 8.5;
            if done { self.op(Op::Dot { x, y, r: 8.5, c: p.hot }); self.op(Op::Icon { name: "check", x: x - 5.5, y: y - 5.5, s: 11.0, line: 4.0, full: false, c: p.dark }) }
            else { if self.over == Some(hit) { self.op(Op::Dot { x, y, r: 8.5, c: white(0.26) }) } self.op(Op::Ring { x, y, r: 7.5, part: 1.0, line: 2.0, c: p.soft }) }
            let mut room = self.w - PAD * 2.0 - 25.0;
            if big && !done && let Some(at) = t.at { let s = when(at, t.whole, n.now, n.he); if !s.is_empty() { self.end(&s, PAD, y, (13.0, 500), p.soft, 70.0); room -= 76.0 } }
            let (x, side) = if self.he { (self.w - PAD - 25.0, Side::Right) } else { (PAD + 25.0, Side::Left) };
            self.op(Op::Text { s: t.text.clone(), x, y, size: 13.5, weight: 600, c: if done { p.soft } else { WHITE }, side, max: room, struck: done });
            self.out.hits.push(([0.0, y - 17.0, self.w, 34.0], hit));
        }
    }
    fn song(&mut self, big: bool, n: &News) {
        let p = self.p;
        let Some(s) = &n.song else { return self.empty("music", self.t("לא מתנגן כלום", "Nothing plays"), None) };
        let icon = if s.playing { "pause" } else { "play" };
        let (a, side, r) = if big { (16.0, 118.0, 22.0) } else { (PAD, 46.0, 13.0) };
        let x = self.x(a, side);
        match s.cover { Some(id) => self.op(Op::Cover { b: [x, a, side, side], r, id }), None => { self.op(Op::Tile { b: [x, a, side, side], r, line: 0.0, c: white(0.15) }); self.icon("music", x + side / 2.0, a + side / 2.0, side * 0.42, WHITE) } }
        if !big {
            let x = self.x(U - PAD - 38.0, 38.0);
            self.button([x, 19.0, 38.0, 38.0], Hit::Play, true, icon, "");
            self.start(s.title, PAD, 102.5, (13.5, 600), WHITE, 120.0);
            return self.start(s.artist, PAD, 125.0, (13.0, 500), p.soft, 120.0);
        }
        let from = a + side + 14.0;
        let room = self.w - from - 16.0;
        self.start(s.title, from, 27.0, (16.0, 600), WHITE, room);
        self.start(s.artist, from, 48.0, (13.0, 500), p.soft, room);
        let x = self.x(from, room);
        self.op(Op::Bar { b: [x, 82.0, room, 4.0], c: white(0.15) });
        let lit = room * s.part.clamp(0.0, 1.0);
        if lit >= 4.0 { self.op(Op::Bar { b: [x, 82.0, lit, 4.0], c: p.hot }) }
        // Players have the same order in every language.
        let one = (room - 12.0) / 3.0;
        for (i, (h, icon)) in [(Hit::Prev, "skip-back"), (Hit::Play, icon), (Hit::Next, "skip-forward")].into_iter().enumerate() { self.button([x + i as f32 * (one + 6.0), 102.0, one, 32.0], h, h == Hit::Play, icon, "") }
    }
    fn focus(&mut self, big: bool, n: &News) {
        let (p, w) = (self.p, &n.watch);
        let (r, x, y) = if big { (56.0, self.x(PAD, 112.0) + 56.0, 75.0) } else { (44.0, U / 2.0, 56.0) };
        let line = 5.0;
        self.op(Op::Ring { x, y, r: r - line / 2.0, part: 1.0, line, c: white(0.15) });
        if w.part > 0.002 { self.op(Op::Ring { x, y, r: r - line / 2.0, part: w.part.min(1.0), line, c: p.hot }) }
        let s = w.shown as u32;
        self.text(&if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }, x, y, (if big { 26.0 } else { 21.0 } * if s >= 3600 { 0.8 } else { 1.0 }, 700), WHITE, Side::Mid, r * 2.0 - 14.0);
        let (icon, word) = if w.run { ("pause", self.t("עצור", "Pause")) } else { ("play", self.t("התחל", "Start")) };
        if !big { return self.button([U / 2.0 - 42.0, 107.0, 84.0, 29.0], Hit::Timer, false, icon, word) }
        let from = PAD + 112.0 + 18.0;
        self.start(match w.mode { 0 => self.t("טיימר", "Timer"), 1 => self.t("מיקוד", "Focus"), _ => self.t("סטופר", "Stopwatch") }, from, 44.0, (16.0, 600), WHITE, 150.0);
        let minutes = (w.shown / 60.0).ceil() as i64;
        let line = match (w.mode, w.run, n.he) { (2, _, true) => "סופר למעלה".into(), (2, ..) => "Counting up".into(), (_, true, true) => format!("עד {}", clock(n.now + minutes)), (_, true, _) => format!("Until {}", clock(n.now + minutes)), (_, _, true) => format!("{minutes} דקות"), _ => format!("{minutes} minutes") };
        self.start(&line, from, 64.0, (13.0, 500), p.soft, 150.0);
        let x = self.x(from, 104.0);
        self.button([x, 86.0, 104.0, 32.0], Hit::Timer, true, icon, word);
    }
    fn power(&mut self, big: bool, n: &News) {
        if n.power.is_empty() { return self.empty("battery", self.t("אין סוללות כאן", "No batteries"), None) }
        let (p, all) = (self.p, &n.power[..n.power.len().min(4)]);
        let (w, k) = (self.w, all.len());
        for (i, c) in all.iter().enumerate() {
            // Alone it is large; two stand side by side; more of them share the square.
            let (x, y, r, words) = if big { (self.x(PAD + (w - PAD * 2.0) / k as f32 * i as f32, (w - PAD * 2.0) / k as f32) + (w - PAD * 2.0) / k as f32 / 2.0, 56.0, 26.0, true) } else if k == 1 { (U / 2.0, 58.0, 36.0, true) } else {
                let near = if (i % 2 == 0) == self.he { 107.0 } else { 43.0 };
                if k == 2 { (near, 62.0, 26.0, true) } else { (near, if i < 2 { 43.0 } else { 107.0 }, 26.0, false) }
            };
            let ink = if c.level < 20 && !c.fills { LOW } else { p.hot };
            self.op(Op::Ring { x, y, r: r - 2.25, part: 1.0, line: 4.5, c: white(0.15) });
            self.op(Op::Ring { x, y, r: r - 2.25, part: c.level.clamp(1, 100) as f32 / 100.0, line: 4.5, c: ink });
            self.icon(if c.fills { "zap" } else { c.icon }, x, y, r * 0.73, WHITE);
            if words {
                let below = y + r + 14.0;
                self.text(&format!("{}%", c.level), x, below, (13.0, 600), WHITE, Side::Mid, 60.0);
                if big || k == 1 { self.text(&c.name, x, below + 17.0, (13.0, 500), p.soft, Side::Mid, if big { (w - PAD * 2.0) / k as f32 - 4.0 } else { 120.0 }) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::Task;
    use crate::widget::KINDS;
    fn at(h: i64, m: i64) -> i64 { Date { y: 2026, m: 12, d: 24 }.days() * 1440 + h * 60 + m }
    fn with(f: impl FnOnce(&mut News)) {
        let mut book = Book::default();
        let e = |t: &str, h: i64, link: bool| Event { start: at(h, 0), end: at(h, 45), title: t.into(), link: link.then(|| "https://meet.google.com/a".into()), ..Default::default() };
        book.take(1, Some(("Work".into(), vec![e("review", 11, true), e("client", 13, false), e("gym", 18, false), e("late", 21, false)])), at(9, 0));
        let mut tasks = Tasks::default();
        for (i, t) in ["one", "two", "three", "four"].iter().enumerate() { tasks.all.push(Task { id: i as u32 + 1, text: t.to_string(), ..Default::default() }) }
        tasks.check(2, at(10, 0));
        let power = ["laptop", "headphones", "mouse", "keyboard"].map(|i| Charge { icon: i, name: i.into(), level: 64, fills: false });
        let mut n = News { now: at(10, 42), he: true, book: &book, cals: true, tasks: &tasks, sky: None, song: Some(Song { title: "a", artist: "b", playing: true, part: 0.4, cover: Some(7) }), watch: Watch { shown: 1080.0, part: 0.72, run: true, mode: 1 }, power: &power, colour: &|_| WHITE };
        f(&mut n)
    }
    fn words(s: &Sheet) -> Vec<&str> { s.ops.iter().filter_map(|o| match o { Op::Text { s, .. } | Op::Label { s, .. } => Some(s.as_str()), _ => None }).collect() }
    #[test]
    fn everything_stays_on_its_card() {
        with(|n| for he in [true, false] {
            n.he = he;
            for k in KINDS { for big in [false, true] {
                let (s, w) = (draw(k, big, n, &Paint::default(), None), if big { 314.0 } else { 150.0 });
                assert!(s.ops.len() > 3, "{k:?}");
                for o in &s.ops {
                    let (x, y, r, b) = match o {
                        Op::Tile { b, .. } | Op::Bar { b, .. } | Op::Cover { b, .. } => (b[0], b[1], b[0] + b[2], b[1] + b[3]),
                        Op::Dot { x, y, r, .. } | Op::Ring { x, y, r, .. } => (x - r, y - r, x + r, y + r),
                        Op::Line { a, b, .. } => (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)),
                        Op::Icon { x, y, s, .. } => (*x, *y, x + s, y + s),
                        Op::Text { x, y, side, max, size, .. } => match side { Side::Left => (*x, y - size / 2.0, *x, y + size / 2.0), Side::Right => (*x, y - size / 2.0, *x, y + size / 2.0), Side::Mid => { assert!(*max <= w); (*x, y - size / 2.0, *x, y + size / 2.0) } },
                        Op::Label { x, y, .. } => (x - 20.0, y - 8.0, x + 20.0, y + 8.0),
                    };
                    assert!(x >= 0.0 && y >= 0.0 && r <= w && b <= 150.0, "{k:?} {big} {o:?}");
                }
            } }
        });
    }
    #[test]
    fn words_never_begin_where_others_stand() {
        // What starts at one side and what ends at the other must leave each other room.
        with(|n| for k in KINDS {
            let s = draw(k, true, n, &Paint::default(), None);
            let all: Vec<_> = s.ops.iter().filter_map(|o| match o { Op::Text { x, y, side, max, .. } if *side != Side::Mid => Some((*x, *y, *side, *max)), _ => None }).collect();
            for a in all.iter().filter(|a| a.2 == Side::Right) { for b in all.iter().filter(|b| b.2 == Side::Left && (b.1 - a.1).abs() < 5.0) { assert!(a.0 - a.3 >= b.0 + 30.0 || a.0 < b.0, "{k:?} {a:?} {b:?}") } }
        });
    }
    #[test]
    fn tasks_that_wait_come_first_and_are_pressed_by_their_place_in_the_list() {
        with(|n| {
            let s = draw(Kind::Todo, true, n, &Paint::default(), None);
            assert_eq!(words(&s), ["משימות", "one", "three", "four"]);
            let third = s.hits.iter().filter(|h| matches!(h.1, Hit::Check(_))).nth(2).unwrap();
            let Hit::Check(i) = third.1 else { panic!() };
            assert_eq!(n.tasks.shown(n.now).0[i as usize].text, "four");
            assert_eq!((s.at(150.0, 53.0), s.at(26.0, 24.0), s.at(150.0, 24.0)), (Some(Hit::Check(0)), Some(Hit::Write), None));
        });
    }
    #[test]
    fn meetings() {
        with(|n| {
            let small = draw(Kind::Next, false, n, &Paint::default(), None);
            assert_eq!(words(&small), ["בעוד 18 דקות", "review", &hours(&n.book.soon(n.now).unwrap().1, true), "הצטרף"]);
            let big = draw(Kind::Next, true, n, &Paint::default(), None);
            assert_eq!(words(&big), ["היום", "ועוד 1", "11:00", "הצטרף", "review", "13:00", "client", "18:00", "gym"]);
            assert_eq!(big.hits.len(), 1);
            n.now = at(23, 0);
            assert_eq!(words(&draw(Kind::Next, true, n, &Paint::default(), None)), ["אין פגישות"]);
            n.cals = false;
            assert_eq!(draw(Kind::Next, false, n, &Paint::default(), None).hits[0].1, Hit::Connect);
        });
    }
    #[test]
    fn only_what_changed_is_new() {
        with(|n| {
            let before: Vec<Sheet> = KINDS.iter().map(|k| draw(*k, false, n, &Paint::default(), None)).collect();
            n.now += 1;
            n.watch.shown -= 1.0;
            let new: Vec<Kind> = KINDS.iter().enumerate().filter(|(i, k)| draw(**k, false, n, &Paint::default(), None) != before[*i]).map(|(_, k)| *k).collect();
            assert_eq!(new, [Kind::Clock, Kind::Next, Kind::Focus]);
        });
    }
}
