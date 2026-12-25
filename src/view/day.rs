//! The day of whoever sits here: the first page with what they chose to see, the calendar, things to do and the weather.
use super::*;
use noon::agenda::{Book, hours, until};
use noon::dates::Date;
use noon::feast::{self, Rest};
use noon::field::Field;
use noon::ics::Event;
use noon::sky::{self, Look, Place, Sky};
use noon::tasks::{Again, Task, Tasks, clock, label, read};

/// Each calendar has a colour, in the order they were added.
pub const COLOURS: [u32; 6] = [0x6aa8ff, 0xff9a62, 0xff86b4, 0x5fd08a, 0xb79bff, 0xffd56b];
const DARK: Rgba = hex(0x0c0d11, 1.0);
const SOFT_INK: Rgba = hex(0xc3c6cf, 1.0);

pub struct Diary {
    /// Minutes since 1970 on the clock of the user, how far that is ahead of Greenwich, and which of the three there are at all.
    pub now: i64, pub mine: i64, pub has: [bool; 3],
    /// The calendars by their keys, what is in them, whether it is shown by the week, and whether that was just changed on the page.
    pub keys: Vec<u64>, pub book: Book, pub week: bool, pub turned: Option<bool>,
    /// The chosen day, counted from 1970, and the month on show.
    pub day: i64, pub month: Date,
    pub tasks: Tasks, pub field: Field, pub typing: bool,
    pub place: Option<Place>, pub sky: Option<Sky>,
    /// The Hebrew calendar too, and with days of rest: the next ones after the chosen day, and how many days are left from it until a feast.
    pub heb: bool, pub rests: bool, pub rest: Option<Rest>, pub feast: Option<i64>, pub eve: Option<Rest>, pub tired: i64,
    /// What comes down by itself: a meeting, a thing to do, and rain with when it stops and how warm it is.
    pub meet: Option<Event>, pub mind: Option<Task>, pub wet: Option<(i64, i64, f32)>,
}
impl Default for Diary { fn default() -> Self { Self { now: 0, mine: 0, has: [true; 3], keys: vec![], book: Book::default(), week: false, turned: None, day: 0, month: Date { y: 2026, m: 1, d: 1 }, tasks: Tasks::default(), field: Field::default(), typing: false, place: None, sky: None, heb: false, rests: false, rest: None, feast: None, eve: None, tired: 60, meet: None, mind: None, wet: None } } }
/// Heights in the list of things to do and among the meetings of a day.
const TASK: f32 = 40.0;
const HEAD: f32 = 26.0;
const MEET: f32 = 57.0;
const DAY: f32 = 32.0;
/// The same for a month with the Hebrew days in it, how wide one is, and what lies under the meetings then.
const BOTH: f32 = 41.0;
const WIDE: f32 = 42.0;
const FOOT: f32 = 58.0;
/// Below the line to write in.
pub const UNDER: f32 = 104.0;

impl Diary {
    pub fn today(&self) -> i64 { self.now.div_euclid(1440) }
    /// What the clock says where the weather is.
    pub fn there(&self) -> i64 { self.now + self.sky.as_ref().map_or(0, |s| s.ahead - self.mine) }
    pub fn colour(&self, key: u64) -> Rgba { hex(COLOURS[self.keys.iter().position(|k| *k == key).unwrap_or(0) % COLOURS.len()], 1.0) }
    /// How large each of the three pages is.
    pub fn sizes(&self) -> [(f32, f32); 3] {
        let (l, n) = (self.tasks.all.len(), self.tasks.shown(self.now).1);
        let list = if l == 0 { 54.0 } else { l as f32 * TASK + ((n > 0) as u8 + (l > n) as u8) as f32 * HEAD };
        [if self.week { (760.0, if self.heb { 342.0 } else { 326.0 }) } else if self.heb { (742.0, 342.0) } else { (690.0, 306.0) }, (600.0, (UNDER + list + 14.0).min(340.0)), if self.sky.is_some() && self.place.is_some() { (650.0, 308.0) } else { (520.0, 170.0) }]
    }
    /// How long what is on a page is, below its first line.
    pub fn long(&self, p: Page) -> f32 {
        match p {
            Page::Cal if !self.week => self.head() + self.book.on(self.day).len() as f32 * MEET - 7.0,
            Page::Todo => { let (l, n) = (self.tasks.all.len(), self.tasks.shown(self.now).1); l as f32 * TASK + ((n > 0) as u8 + (l > n) as u8) as f32 * HEAD }
            _ => 0.0,
        }
    }
    /// How far below the name of the day its meetings begin.
    fn head(&self) -> f32 { if self.heb { 54.0 } else { 34.0 } }
    /// What stays at the bottom of a page while the rest of it moves.
    pub fn foot(&self, p: Page) -> f32 { if p == Page::Cal && self.heb && !self.week { FOOT + 10.0 } else { 0.0 } }
    pub fn go(&mut self, day: i64) { self.day = day; self.month = Date::of(day).month(0) }
    /// What a tile can show: one that has nothing to tell yet gives way to another.
    fn tile(&self, t: Tile, all: &[Tile]) -> Tile {
        let to = match t {
            Tile::Next if !self.has[0] || self.keys.is_empty() => Tile::Date,
            Tile::Todo if !self.has[1] => Tile::Date,
            Tile::Sky if !self.has[2] || self.place.is_none() || self.sky.is_none() => Tile::Volume,
            _ => return t,
        };
        if all.contains(&to) { t } else { to }
    }
}

/// The two colours of the sky, from the top down.
fn air(look: Look, day: bool) -> (Rgba, Rgba) {
    let (a, b) = match (look, day) {
        (Look::Clear | Look::Some, true) => (0x2f6fb8, 0x5b9fd6), (Look::Clear | Look::Some, _) => (0x0d1430, 0x27305c),
        (Look::Clouds | Look::Fog, true) => (0x46586f, 0x71849a), (Look::Clouds | Look::Fog, _) => (0x1c2435, 0x39465c),
        (Look::Snow, _) => (0x3d4f68, 0x6d819b), (Look::Storm, _) => (0x1a2236, 0x3a4560), _ => (0x22354f, 0x3e5876),
    };
    (hex(a, 1.0), hex(b, 1.0))
}
/// A cloud `w` wide.
fn cloud(g: &Gfx, x: f32, y: f32, w: f32, c: Rgba) {
    let k = w / 104.0;
    let s = shape::svg("M20 40a14 14 0 0 1 3-27 20 20 0 0 1 37-3 15 15 0 0 1 25 9 11 11 0 0 1 0 21z");
    let f = |p: shape::P| (x + p.0 * k, y + p.1 * k);
    use shape::Seg::*;
    g.fill(&s.into_iter().map(|s| match s { M(p) => M(f(p)), L(p) => L(f(p)), Q(a, p) => Q(f(a), f(p)), C(a, b, p) => C(f(a), f(b), f(p)), A(r, t, l, w, p) => A((r.0 * k, r.1 * k), t, l, w, f(p)), Z => Z }).collect::<Vec<_>>(), c);
}
/// The sky behind the numbers. `t`: seconds, for what moves in it. Large it fills the island, small it fills a tile.
/// `keep`: what of it has to be kept, or is there already.
fn heaven(g: &mut Gfx, (x, y, w, h): (f32, f32, f32, f32), r: f32, code: u8, day: bool, t: f64, small: bool, keep: Option<([f32; 4], bool)>) {
    let look = sky::look(code);
    let (a, b) = air(look, day);
    if keep.is_none_or(|k| !k.1) { g.slope(x, y, w, h, r, a, b) }
    if let Some(([x, y, w, h], false)) = keep { g.beneath_all(x, y, w, h) }
    // How far something has drifted there and back.
    let drift = |i: usize| (26.0 * (0.5 - 0.5 * ((t / 26.0 + i as f64 * 0.3) * std::f64::consts::PI).cos())) as f32;
    let k = if small { 0.55 } else { 1.0 };
    // From left to right the numbers are on the other side, and so is everything in the sky.
    let rtl = g.rtl;
    let puff = |g: &Gfx, i: usize, px: f32, py: f32, pw: f32, c: Rgba| { let a = w * px / 100.0 + drift(i) * k; cloud(g, x + if rtl { a } else { w - a - pw * k }, y + py * k, pw * k, c) };
    let grey = hex(0xc8d7eb, 1.0);
    g.push(x, y, w, h);
    if matches!(look, Look::Clear | Look::Some) {
        if !day { for i in 0..if small { 14 } else { 30 } { let blink = 0.62 + 0.3 * ((t * 0.7 + i as f64 * 1.7).sin() as f32); g.dot(x + w * ((i * 41) % 100) as f32 / 100.0, y + ((i * 67) % 230) as f32 * if small { 0.6 } else { 1.0 } + 4.0, 1.0, white(blink)) } }
        let (s, cx, cy) = if small { (23.75, x + 40.0, y + 40.0) } else { (38.0, x + w * 0.36 + 40.0, y + 86.0) };
        let cx = if rtl { cx } else { 2.0 * x + w - cx };
        if day {
            for (k, a) in [(1.72, 0.12), (1.32, 0.22), (1.0, 1.0)] { g.dot(cx, cy, s * k, hex(0xffd56b, a)) }
        } else {
            g.dot(cx, cy, s, hex(0xf3ecd8, 1.0));
            for (dx, dy, r, a) in [(-0.3, -0.25, 0.2, 0.5), (0.25, 0.3, 0.27, 0.45), (0.32, -0.38, 0.13, 0.5)] { g.dot(cx + dx * s, cy + dy * s, r * s, hex(0xd8cfb6, a)) }
        }
        if day || look == Look::Some { puff(g, 0, if small { 24.0 } else { 30.0 }, if small { 52.0 } else { 78.0 }, 96.0, if day { white(0.5) } else { hex(0x8f9ac4, 0.5) }) }
        if look == Look::Some { puff(g, 1, 4.0, 30.0, 130.0, white(if day { 0.26 } else { 0.12 })) }
    } else if matches!(look, Look::Clouds | Look::Fog) {
        puff(g, 0, 2.0, 0.0, 210.0, white(0.26)); puff(g, 1, 26.0, 42.0, 170.0, white(0.18)); puff(g, 2, 60.0, 8.0, 190.0, white(0.13));
        if look == Look::Fog { for i in 0..4 { g.bar(x - 30.0 + drift(i) * 2.0, y + (58.0 + i as f32 * 26.0) * k, w * (0.7 + 0.1 * i as f32), 12.0 * k, 6.0 * k, white(0.07)) } }
    } else {
        puff(g, 0, 0.0, -10.0, 230.0, fade(grey, 0.24)); puff(g, 1, 38.0, -4.0, 210.0, fade(grey, 0.16));
        let flake = look == Look::Snow;
        for i in 0..if small { 12 } else { 34 } {
            let p = (t / if flake { 5.5 } else { 0.9 } + ((i * 53) % 90) as f64 / 90.0).fract() as f32;
            let (dx, dy) = (x + w * ((i * 37) % 100) as f32 / 100.0, y - 24.0 + (h + 32.0) * p);
            if flake { g.dot(dx + 7.0 * ((p * 9.0 + i as f32).sin()), dy, if i % 3 == 0 { 2.2 } else { 1.6 }, white(0.7)) } else { g.line((dx, dy), (dx - 4.2 * k, dy + 19.6 * k), 1.5, hex(0xdcebff, 0.5)) }
        }
        // Now and then it flashes, softly.
        if look == Look::Storm { let p = (t / 7.0).fract() as f32; let f = (1.0 - (p * 14.0 - 1.0).abs()).max(0.0) + 0.6 * (1.0 - (p * 14.0 - 2.6).abs()).max(0.0); if f > 0.0 { g.bar(x, y, w, h, 0.0, white(0.16 * f)) } }
    }
    g.pop();
}
/// The whole island is the sky while its page is open.
/// `again`: the colours are there already, and only what moves in it is drawn.
pub(super) fn behind(g: &mut Gfx, m: &Model, d: &Data, now: f64, alpha: f32, again: bool) {
    let k = &d.kit.diary;
    let Some(s) = &k.sky else { return };
    if k.place.is_none() || alpha <= 0.01 { return }
    let (_, code, day) = s.present(k.there());
    let (w, h) = (m.w.v + 40.0, m.h.v.max(40.0) + 20.0);
    let keep = g.alpha;
    g.alpha = keep * alpha;
    // The sky itself keeps its size: only the edge of the island moves over it.
    let (sw, sh) = m.size(View::Page(Page::Sky));
    heaven(g, (W / 2.0 - w.max(sw) / 2.0, m.y.v - 2.0, w.max(sw), h.max(sh)), 0.0, code, day, if m.calm { 3.0 } else { now + 40.0 }, false, Some(([W / 2.0 - m.w.v / 2.0 - m.e.v.max(0.0), m.y.v, m.w.v + 2.0 * m.e.v.max(0.0), m.h.v], again)));
    g.alpha = keep;
}

impl Ctx<'_> {
    /// White, or see-through, with a sign and a word. Begins `a` from the far end. Returns how wide it is.
    pub(super) fn pill(&mut self, icon: Option<&'static str>, word: &str, a: f32, cy: f32, h: f32, strong: bool, act: Act) -> f32 {
        let (size, rtl) = (14.0, self.m.rtl);
        let i = if icon.is_some() { 22.0 } else { 0.0 };
        let w = self.g.width(word, size, 700) + 28.0 + i;
        let x = self.x(self.w - a - w, w);
        self.piece(How::Pop, x + w / 2.0, cy, |c| {
            let (over, d) = (c.d.hover == Some(act), if c.d.down == Some(act) { 1.2 } else { 0.0 });
            c.g.bar(x + d, cy - h / 2.0 + d, w - 2.0 * d, h - 2.0 * d, h / 2.0, match (strong, over) { (true, true) => WHITE, (true, _) => hex(0xe9ebef, 1.0), (_, o) => white(if o { 0.22 } else { 0.14 }) });
            let ink = if strong { DARK } else { INK };
            if let Some(n) = icon { c.g.icon(n, if rtl { x + w - 14.0 - 16.0 } else { x + 14.0 }, cy - 8.0, 16.0, ink, false) }
            c.g.text(word, if rtl { x + w - 14.0 - i } else { x + 14.0 + i }, cy, size, 700, ink, if rtl { At::Right } else { At::Left }, 220.0);
            c.hit(x - 3.0, cy - h / 2.0 - 5.0, w + 6.0, h + 10.0, act);
        });
        w
    }
    /// A short word about time, with a sign, that ends `a` from the far end. Returns how wide it is.
    pub(super) fn chip(&mut self, icon: &'static str, word: &str, a: f32, cy: f32, c: (Rgba, Rgba)) -> f32 {
        let rtl = self.m.rtl;
        let w = self.g.width(word, 13.0, 600) + 36.0;
        let x = self.x(self.w - a - w, w);
        self.g.bar(x, cy - 12.0, w, 24.0, 12.0, c.0);
        self.g.icon(icon, if rtl { x + w - 9.0 - 13.0 } else { x + 9.0 }, cy - 6.5, 13.0, c.1, false);
        self.g.text(word, if rtl { x + w - 27.0 } else { x + 27.0 }, cy, 13.0, 600, c.1, if rtl { At::Right } else { At::Left }, 200.0);
        w
    }

    // ---------- the first page ----------
    pub(super) fn home(&mut self) {
        let tiles = self.m.tiles;
        for (i, t) in tiles.all().iter().enumerate() {
            let t = self.d.kit.diary.tile(*t, tiles.all());
            let (a, w) = tiles.place(i);
            let x = self.x(a, w);
            let go = match t { Tile::Song => Some(Page::Music), Tile::Todo => Some(Page::Todo), Tile::Sky => Some(Page::Sky), Tile::Volume => Some(Page::Sound), _ => Some(Page::Cal) }.filter(|p| match p.tool() { Some(i @ 3..) => self.d.kit.diary.has[i - 3], Some(2) => self.d.kit.mixer, _ => true });
            self.piece(How::Rise, x + w / 2.0, 131.0, |c| {
                let over = go.is_some() && c.d.hover == go.map(Act::Tile);
                if t != Tile::Sky || c.d.kit.diary.sky.is_none() || c.d.kit.diary.place.is_none() { c.g.tile(x, 54.0, w, 154.0, 20.0, c.d.hot.ground(if over { 0.12 } else { 0.07 })) }
                if let Some(p) = go { c.hit(x, 54.0, w, 154.0, Act::Tile(p)) }
                match t { Tile::Song => c.song(a, w), Tile::Date => c.date(a, w), Tile::Next => c.next(a, w), Tile::Todo => c.todo(a, w), Tile::Sky => c.weather(x, a, w, over), Tile::Volume => c.level(x, w) }
            });
        }
    }
    fn song(&mut self, a: f32, w: f32) {
        let (rtl, room) = (self.m.rtl, w - 28.0);
        let Some(m) = &self.d.media else {
            self.start(if rtl { "שקט כאן" } else { "All quiet" }, a + 14.0, 167.0, 14.5, 600, INK, room);
            self.start(if rtl { "הפעל מוזיקה" } else { "Play something" }, a + 14.0, 187.0, 13.5, 500, MUTE, room);
            return;
        };
        self.start(&m.title, a + 14.0, 167.0, 14.5, 600, INK, room);
        self.start(&m.artist, a + 14.0, 187.0, 13.5, 500, MUTE, room);
        // Back is on the left in every language, as on every player.
        let mid = self.x(a + w - 14.0 - 52.0, 0.0);
        let on = m.playing;
        self.button("skip-back", mid - 36.0, 94.0, 32.0, 15.0, Act::Prev);
        self.button(if on { "pause" } else { "play" }, mid, 94.0, 34.0, 19.0, Act::Play);
        self.button("skip-forward", mid + 36.0, 94.0, 32.0, 15.0, Act::Next);
        if m.dur > 0.0 { let (x, l) = (self.x(a + 14.0, room), room * (m.pos / m.dur).clamp(0.0, 1.0)); self.g.bar(x, 138.0, room, 3.0, 1.5, white(0.16)); self.g.bar(x, 138.0, l.max(3.0), 3.0, 1.5, m.tint) }
    }
    fn date(&mut self, a: f32, w: f32) {
        let (d, room) = (self.d, w - 28.0);
        self.start(&d.weekday, a + 14.0, 77.0, 14.0, 600, self.d.hot.sun, room);
        self.start(&d.day, a + 13.0, 119.0, 42.0, 700, INK, room);
        self.start(&d.month, a + 14.0, 167.0, 14.5, 600, INK, room);
        let k = &d.kit.diary;
        self.start(&match Date::of(k.today()).holiday(self.m.rtl) { Some(h) if k.now > 0 => format!("{} · {h}", d.hebrew), _ => d.hebrew.clone() }, a + 14.0, 187.0, 13.5, 500, MUTE, room);
    }
    fn next(&mut self, a: f32, w: f32) {
        let (rtl, room, k) = (self.m.rtl, w - 28.0, &self.d.kit.diary);
        if k.keys.is_empty() || !k.has[0] { return self.empty(a, w, "calendar-days", if rtl { "עוד אין יומן" } else { "No calendar yet" }) }
        let Some((key, e)) = k.book.soon(k.now) else {
            self.start(if rtl { "הפגישה הבאה" } else { "Next meeting" }, a + 14.0, 77.0, 14.0, 500, MUTE, room);
            self.start(if rtl { "אין פגישות" } else { "No meetings" }, a + 14.0, 124.0, 18.0, 700, INK, room);
            self.start(if rtl { "עד סוף מחר" } else { "Until tomorrow night" }, a + 14.0, 146.0, 13.5, 500, MUTE, room);
            return;
        };
        let c = k.colour(*key);
        self.g.dot(self.x(a + 18.0, 0.0), 77.0, 4.0, c);
        self.start(&until(e.start, k.now, rtl), a + 29.0, 77.0, 14.0, 500, MUTE, room - 15.0);
        self.start(&e.title, a + 14.0, 122.0, 18.0, 700, INK, room);
        let l = self.start(&clock(e.start), a + 14.0, 145.0, 13.5, 500, MUTE, room);
        if !e.place.is_empty() { let l = l + self.start("·", a + 14.0 + l + 5.0, 145.0, 13.5, 500, MUTE, 20.0) + 10.0; self.start(&e.place, a + 14.0 + l, 145.0, 13.5, 500, MUTE, room - l); }
        if e.link.is_some() {
            let (word, act) = (if rtl { "הצטרף" } else { "Join" }, Act::Join(u16::MAX));
            let pw = self.g.width(word, 13.0, 600) + 44.0;
            let x = self.x(a + 14.0, pw);
            let over = self.d.hover == Some(act);
            self.g.bar(x, 168.0, pw, 28.0, 14.0, if over { self.d.hot.pale } else { fade(self.d.hot.sun, 0.2) });
            let ink = if over { hex(0x23110a, 1.0) } else { self.d.hot.pale };
            self.g.icon("video", if rtl { x + pw - 12.0 - 14.0 } else { x + 12.0 }, 175.0, 14.0, ink, false);
            self.g.text(word, if rtl { x + pw - 32.0 } else { x + 32.0 }, 182.0, 13.0, 600, ink, if rtl { At::Right } else { At::Left }, 100.0);
            self.hit(x - 4.0, 162.0, pw + 8.0, 40.0, act);
        }
    }
    fn empty(&mut self, a: f32, w: f32, icon: &'static str, words: &str) {
        let x = self.x(a, w) + w / 2.0;
        self.g.icon(icon, x - 13.0, 103.0, 26.0, white(0.45), false);
        self.g.text(words, x, 152.0, 14.0, 500, MUTE, At::Mid, w - 20.0);
    }
    fn todo(&mut self, a: f32, w: f32) {
        let (rtl, room, k) = (self.m.rtl, w - 28.0, &self.d.kit.diary);
        let n = k.tasks.left();
        self.start(&match (n, rtl) { (0, true) => "אין משימות".into(), (1, true) => "משימה אחת".into(), (n, true) => format!("{n} משימות"), (0, _) => "Nothing to do".into(), (1, _) => "One task".into(), (n, _) => format!("{n} tasks") }, a + 14.0, 77.0, 14.0, 500, MUTE, room);
        if n == 0 { let x = self.x(a + 14.0, 30.0); self.g.dot(x + 15.0, 130.0, 15.0, fade(GREEN, 0.2)); self.g.icon("check", x + 7.0, 122.0, 16.0, GREEN, false); self.start(if rtl { "הכול בוצע" } else { "All done" }, a + 14.0, 176.0, 18.0, 700, INK, room); return }
        for (i, t) in k.tasks.shown(k.now).0.into_iter().filter(|t| t.done.is_none()).take(3).enumerate() {
            let cy = 118.0 + i as f32 * 31.0;
            let x = self.x(a + 14.0, 14.0);
            self.g.ring(x, cy - 7.0, 14.0, 0.0, 2.0, WHITE, hex(0x7c818e, 1.0));
            self.start(&t.text, a + 37.0, cy, 14.5, 600, INK, room - 23.0);
        }
    }
    fn weather(&mut self, x: f32, a: f32, w: f32, over: bool) {
        let (rtl, room, k) = (self.m.rtl, w - 28.0, &self.d.kit.diary);
        let (Some(s), Some(_)) = (&k.sky, &k.place) else { return self.empty(a, w, "cloud-sun", if rtl { "עוד לא נבחרה עיר" } else { "No city yet" }) };
        let (t, code, day) = s.present(k.there());
        // The sun stands at the far end, away from the number.
        heaven(self.g, (x, 54.0, w, 154.0), 20.0, code, day, 3.0, true, None);
        if over { self.g.tile(x, 54.0, w, 154.0, 20.0, white(0.07)) }
        self.start(&degrees(t), a + 13.0, 87.0, 42.0, 700, WHITE, room);
        self.start(sky::words(code, day, rtl), a + 14.0, 167.0, 14.5, 600, WHITE, room);
        if let Some(d) = s.week(k.there()).next() { self.start(&if rtl { format!("מקסימום {}, מינימום {}", degrees(d.hi), degrees(d.lo)) } else { format!("High {}, low {}", degrees(d.hi), degrees(d.lo)) }, a + 14.0, 187.0, 13.5, 500, white(0.92), room); }
    }
    fn level(&mut self, x: f32, w: f32) {
        let (mid, d) = (x + w / 2.0, self.d);
        let v = if d.muted { 0.0 } else { d.volume };
        self.g.ring(mid - 33.0, 80.0, 66.0, v, 6.0, hex(0x6aa8ff, 1.0), white(0.14));
        self.g.text(&format!("{:.0}", v * 100.0), mid, 113.0, 18.0, 700, INK, At::Mid, 60.0);
        self.g.text(if self.m.rtl { "ווליום" } else { "Volume" }, mid, 172.0, 13.5, 500, MUTE, At::Mid, w);
    }

    // ---------- calendar ----------
    /// The far end of the first line: which month, the way to its neighbours, and the other way to see it.
    pub(super) fn calendar(&mut self) {
        let (rtl, k) = (self.m.rtl, &self.d.kit.diary);
        let (week, cx) = (k.week, self.far(16.0, 32.0) + 16.0);
        self.piece(How::Rise, cx, 25.0, |c| { c.round(if week { "calendar-days" } else { "columns-3" }, cx, 25.0, 32.0, Act::Week, false); c.hit(cx - 18.0, 6.0, 36.0, 38.0, Act::Week) });
        if week {
            self.piece(How::Rise, self.far(140.0, 0.0), 25.0, |c| { c.end(if rtl { "שבעת הימים הבאים" } else { "The next seven days" }, 58.0, 25.0, 14.0, 600, MUTE); });
            return self.seven();
        }
        let name = format!("{} {}", k.month.month_name(rtl), k.month.y);
        self.piece(How::Rise, self.far(140.0, 0.0), 25.0, |c| {
            let on = c.far(54.0, 28.0) + 14.0;
            // The way on points where reading goes.
            for (cx, by, icon) in [(on, 1, if rtl { "chevron-left" } else { "chevron-right" }), (c.far(54.0 + 28.0 + 112.0, 28.0) + 14.0, -1, if rtl { "chevron-right" } else { "chevron-left" })] {
                let act = Act::Month(by);
                if c.d.hover == Some(act) { c.g.dot(cx, 25.0, 14.0, white(0.13)) }
                c.g.icon(icon, cx - 8.0, 17.0, 16.0, if c.d.hover == Some(act) { WHITE } else { MUTE }, false);
                c.hit(cx - 16.0, 6.0, 32.0, 38.0, act);
            }
            let mid = c.far(54.0 + 28.0, 112.0) + 56.0;
            c.g.text(&name, mid, 25.0, 14.0, 600, INK, At::Mid, 112.0);
            c.hit(mid - 50.0, 6.0, 100.0, 38.0, Act::Month(0));
        });
        self.month();
        self.agenda();
    }
    fn month(&mut self) {
        let (rtl, k) = (self.m.rtl, &self.d.kit.diary);
        let (first, heb) = (k.month, k.heb);
        let (one, high) = if heb { (WIDE, BOTH) } else { (236.0 / 7.0, DAY) };
        let from = first.days() - first.weekday() as i64;
        let rows = (first.weekday() as u32 + first.length()).div_ceil(7);
        let mid = self.x(18.0 + 3.5 * one, 0.0);
        self.piece(How::Rise, mid, 160.0, |c| {
            let k = &c.d.kit.diary;
            let names = if rtl { ["א׳", "ב׳", "ג׳", "ד׳", "ה׳", "ו׳", "ש׳"] } else { ["S", "M", "T", "W", "T", "F", "S"] };
            for (i, n) in names.iter().enumerate() { let x = c.x(18.0 + i as f32 * one, one); c.g.text(n, x + one / 2.0, TOP + 10.0, 13.0, 500, MUTE, At::Mid, one); }
            for i in 0..rows as i64 * 7 {
                let (day, d) = (from + i, Date::of(from + i));
                let x = c.x(18.0 + (i % 7) as f32 * one, one);
                let (cx, cy, act) = (x + one / 2.0, TOP + 24.0 + ((i / 7) as f32 + 0.5) * high - 0.5, Act::Day(day as i32));
                let (on, today) = (day == k.day, day == k.today());
                let (w, h) = if heb { (one - 3.0, high - 2.0) } else { (32.0, 31.0) };
                if on || c.d.hover == Some(act) { c.g.bar(cx - w / 2.0, cy - h / 2.0, w, h, if heb { 13.0 } else { 15.5 }, if on { WHITE } else { white(0.1) }) }
                let ink = if on { DARK } else if today { c.d.hot.sun } else if d.m != first.m { hex(0x6d717d, 1.0) } else { INK };
                let busy = k.book.busy(day);
                if heb {
                    // Under the number its Hebrew day, lit on a feast. Meetings are a dot in the corner.
                    let small = if on { hex(0x4a4e59, 1.0) } else if d.holiday(true).is_some() { fade(c.d.hot.sun, if d.m != first.m { 0.55 } else { 1.0 }) } else { fade(MUTE, if d.m != first.m { 0.55 } else { 0.95 }) };
                    c.g.text(&d.d.to_string(), cx, cy - 7.0, 14.0, if on || today { 700 } else { 500 }, ink, At::Mid, one);
                    c.g.text(&d.small_hebrew(), cx, cy + 9.5, 12.0, 500, small, At::Mid, one);
                    if busy { c.g.dot(cx + if rtl { -13.0 } else { 13.0 }, cy - 12.0, 2.2, if on { c.d.hot.deep } else { c.d.hot.sun }) }
                    c.hit(x, cy - high / 2.0, one, high, act);
                    continue;
                }
                c.g.text(&d.d.to_string(), cx, if busy { cy - 2.0 } else { cy }, 13.5, if on || today { 700 } else { 500 }, ink, At::Mid, 32.0);
                if busy { c.g.dot(cx, cy + 9.5, 2.0, if on { c.d.hot.deep } else { c.d.hot.sun }) }
                c.hit(x, cy - DAY / 2.0, one, DAY, act);
            }
        });
    }
    fn agenda(&mut self) {
        let (rtl, k) = (self.m.rtl, &self.d.kit.diary);
        let heb = k.heb;
        let (a, d) = (18.0 + if heb { 7.0 * WIDE } else { 236.0 } + 22.0, Date::of(k.day));
        let w = self.w - a - 18.0;
        let x = self.x(a, w);
        let name = match (k.day - k.today(), rtl) { (0, true) => "היום", (1, true) => "מחר", (-1, true) => "אתמול", (0, _) => "Today", (1, _) => "Tomorrow", (-1, _) => "Yesterday", _ => d.weekday_name(rtl) };
        let (n, none) = (k.book.on(k.day).len(), k.keys.is_empty());
        self.moved(How::Rise, x, TOP, w, 26.0, |c, y| {
            let mut l = c.start(name, a, y + 12.0, 16.0, 700, INK, 120.0) + 10.0;
            l += c.start(&d.write(3, rtl), a + l, y + 13.0, 13.5, 500, MUTE, 120.0) + 6.0;
            if heb { c.start(&format!("{} {}", d.hebrew(), d.hebrew_year()), a, y + 34.0, 14.0, 500, SOFT_INK, 200.0); } else {
                l += c.start("·", a + l, y + 13.0, 13.5, 500, MUTE, 10.0) + 6.0;
                l += c.start(&d.hebrew(), a + l, y + 13.0, 13.5, 500, MUTE, 120.0);
            }
            if let Some(h) = d.holiday(rtl) { let hw = c.g.width(h, 12.5, 600) + 18.0; if a + l + 10.0 + hw < c.w - 16.0 { let hx = c.x(a + l + 10.0, hw); c.g.bar(hx, y + 1.0, hw, 23.0, 11.5, fade(c.d.hot.sun, 0.2)); c.g.text(h, hx + hw / 2.0, y + 12.5, 12.5, 600, c.d.hot.pale, At::Mid, hw); } }
        });
        if heb { self.rests(a, w) }
        if n == 0 {
            let mid = x + w / 2.0;
            let low = if heb { 10.0 } else { 0.0 };
            self.piece(How::Rise, mid, 170.0, |c| { c.g.icon("calendar-days", mid - 14.0, low + if none { 108.0 } else { 128.0 }, 28.0, white(0.4), false); c.g.text(match (none, rtl) { (true, true) => "כאן יופיעו הפגישות מהיומן שלך", (true, _) => "Meetings from your calendar show here", (_, true) => "אין פגישות ביום הזה", _ => "Nothing on this day" }, mid, low + if none { 152.0 } else { 172.0 }, 14.5, 500, MUTE, At::Mid, w); });
            if none { let word = if rtl { "חיבור יומן" } else { "Connect a calendar" }; let pw = self.g.width(word, 14.0, 700) + 28.0; self.pill(None, word, 18.0 + (w - pw) / 2.0, if heb { 197.0 } else { 200.0 }, 36.0, true, Act::Connect(Page::Cal)); }
            return;
        }
        for i in 0..n { self.event(i, x, a, w) }
        self.slider(Page::Cal);
    }
    /// Under the meetings: when days of rest come in and go out, and what the next feast is.
    fn rests(&mut self, a: f32, w: f32) {
        let (rtl, k, y) = (self.m.rtl, &self.d.kit.diary, self.m.size(self.v).1 - 14.0 - FOOT);
        let away = k.rests && k.place.is_none();
        let wide = if away || k.rest.is_some() { w - 8.0 - 136.0 } else { 0.0 };
        if wide > 0.0 {
            let x = self.x(a, wide);
            self.piece(How::Rise, x + wide / 2.0, y + FOOT / 2.0, |c| {
                let k = &c.d.kit.diary;
                let act = Act::Connect(Page::Cal);
                c.g.tile(x, y, wide, FOOT, 16.0, white(if away && c.d.hover == Some(act) { 0.12 } else { 0.07 }));
                let Some(r) = k.rest.filter(|_| !away) else {
                    c.hit(x, y, wide, FOOT, act);
                    c.g.icon("flame", c.x(a + 13.0, 18.0), y + 20.0, 18.0, c.d.hot.sun, false);
                    c.start(if rtl { "זמני שבת וחג" } else { "Times of Shabbat" }, a + 41.0, y + 20.0, 14.0, 600, INK, wide - 52.0);
                    c.start(if rtl { "בוחרים עיר" } else { "Choose a city" }, a + 41.0, y + 39.0, 13.0, 500, MUTE, wide - 52.0);
                    return;
                };
                let l = c.start(r.feast(rtl).unwrap_or(if rtl { "שבת" } else { "Shabbat" }), a + 14.0, y + 18.0, 14.0, 600, INK, 120.0) + 6.0;
                let city = k.place.as_ref().map_or("", |p| &p.name);
                let l = l + c.start("·", a + 14.0 + l, y + 18.0, 13.0, 500, MUTE, 10.0) + 6.0;
                c.start(city, a + 14.0 + l, y + 18.0, 13.0, 500, MUTE, wide - 26.0 - l);
                for (i, (icon, at)) in [("flame", r.from), ("moon", r.to)].into_iter().enumerate() {
                    let b = a + 13.0 + i as f32 * (wide - 14.0) / 2.0;
                    c.g.icon(icon, c.x(b, 15.0), y + 32.5, 15.0, if i == 0 { c.d.hot.sun } else { SOFT_INK }, false);
                    let l = c.start(Date::of(at.div_euclid(1440)).letter(rtl), b + 21.0, y + 40.5, 13.0, 500, MUTE, 40.0) + 6.0;
                    c.start(&clock(at), b + 21.0 + l, y + 40.0, 15.5, 700, INK, 60.0);
                }
            });
        }
        let Some(left) = self.d.kit.diary.feast else { return };
        let (b, w) = if wide > 0.0 { (a + wide + 8.0, w - wide - 8.0) } else { (a, w) };
        let x = self.x(b, w);
        self.piece(How::Rise, x + w / 2.0, y + FOOT / 2.0, |c| {
            let k = &c.d.kit.diary;
            let (d, act) = (Date::of(k.day + left), Act::Day((k.day + left) as i32));
            let today = k.day == k.today();
            c.g.tile(x, y, w, FOOT, 16.0, white(if left > 0 && c.d.hover == Some(act) { 0.12 } else { 0.07 }));
            if left > 0 { c.hit(x, y, w, FOOT, act) }
            c.start(d.holiday(rtl).unwrap_or(""), b + 14.0, y + 18.0, 14.0, 600, c.d.hot.pale, w - 26.0);
            let candle = feast::candle(k.day).filter(|_| left < 2);
            let sub = match (candle, left, rtl) {
                (Some(n), _, true) => format!("בערב נר {}", ["א׳", "ב׳", "ג׳", "ד׳", "ה׳", "ו׳", "ז׳", "ח׳"][n as usize - 1]),
                (Some(n), _, _) => format!("Candle {n} tonight"),
                (_, 0, true) => if today { "היום".into() } else { "ביום הזה".into() }, (_, 0, _) => if today { "Today".into() } else { "On this day".into() },
                _ if !today => d.write(3, rtl),
                (_, 1, true) => "מחר".into(), (_, 1, _) => "Tomorrow".into(), (_, n, true) => format!("עוד {n} ימים"), (_, n, _) => format!("In {n} days"),
            };
            c.start(&sub, b + 14.0, y + 40.0, 13.0, 500, MUTE, w - 26.0);
        });
    }
    fn event(&mut self, i: usize, x: f32, a: f32, w: f32) {
        self.moved(How::Rise, x, TOP + self.d.kit.diary.head() + i as f32 * MEET, w, MEET - 7.0, |c, y| {
            let (k, rtl) = (&c.d.kit.diary, c.m.rtl);
            let on = k.book.on(k.day);
            let (key, e) = on[i];
            let next = k.day == k.today() && k.book.soon(k.now).is_some_and(|s| s.1 == *e);
            let past = !e.whole && e.end.max(e.start + 1) <= k.now;
            let act = Act::Row(i as u8);
            let over = matches!(c.d.hover, Some(h) if h == act || h == Act::Join(i as u16));
            let keep = c.g.alpha;
            if past { c.g.alpha = keep * 0.5 }
            c.g.tile(x, y, w, MEET - 7.0, 15.0, white(if next { 0.14 } else if over { 0.11 } else { 0.07 }));
            c.g.bar(c.x(a + 12.0, 5.0), y + 10.0, 5.0, 30.0, 2.5, k.colour(*key));
            c.felt(x, y, w, MEET - 7.0, act);
            let mut room = w - 29.0 - 14.0;
            if e.link.is_some() && !past && (next || over) {
                let (word, act) = (if rtl { "הצטרף" } else { "Join" }, Act::Join(i as u16));
                let pw = c.g.width(word, 14.0, 700) + 50.0;
                let px = c.x(a + w - 8.0 - pw, pw);
                c.g.bar(px, y + 8.0, pw, 34.0, 17.0, if c.d.hover == Some(act) { WHITE } else { hex(0xe9ebef, 1.0) });
                c.g.icon("video", if rtl { px + pw - 13.0 - 16.0 } else { px + 13.0 }, y + 17.0, 16.0, DARK, false);
                c.g.text(word, if rtl { px + pw - 36.0 } else { px + 36.0 }, y + 25.0, 14.0, 700, DARK, if rtl { At::Right } else { At::Left }, 90.0);
                c.felt(px - 3.0, y + 3.0, pw + 6.0, 44.0, act);
                room -= pw + 6.0;
            }
            c.start(if e.title.is_empty() { if rtl { "בלי שם" } else { "No name" } } else { &e.title }, a + 29.0, y + 16.5, 14.5, 600, INK, room);
            let l = c.start(&hours(e, rtl), a + 29.0, y + 35.0, 13.0, 500, MUTE, room);
            if !e.place.is_empty() && l + 40.0 < room { let l = l + c.start("·", a + 29.0 + l + 5.0, y + 35.0, 13.0, 500, MUTE, 10.0) + 10.0; c.start(&e.place, a + 29.0 + l, y + 35.0, 13.0, 500, MUTE, room - l); }
            c.g.alpha = keep;
        });
    }
    fn seven(&mut self) {
        let (today, w) = (self.d.kit.diary.today(), (self.w - 36.0 - 48.0) / 7.0);
        let h = self.m.size(self.v).1 - TOP - 18.0;
        for i in 0..7i64 {
            let a = 18.0 + i as f32 * (w + 8.0);
            let x = self.x(a, w);
            self.piece(How::Rise, x + w / 2.0, 180.0, |c| {
                let (k, rtl, act) = (&c.d.kit.diary, c.m.rtl, Act::Day((today + i) as i32));
                let d = Date::of(today + i);
                c.g.tile(x, TOP, w, h, 16.0, white(if i == 0 { 0.13 } else if c.d.hover == Some(act) { 0.10 } else { 0.05 }));
                let name = match (i, rtl) { (0, true) => "היום", (0, _) => "Today", (_, true) => d.weekday_name(true).trim_start_matches("יום "), _ => &d.weekday_name(false)[..3] };
                c.start(name, a + 10.0, TOP + 20.0, 13.0, 500, MUTE, w - 40.0);
                let feast = d.holiday(rtl).filter(|_| k.heb);
                if k.heb { c.start(feast.unwrap_or(&d.hebrew()), a + 10.0, TOP + 39.0, 12.5, 500, if feast.is_some() { c.d.hot.sun } else { MUTE }, w - 16.0); }
                c.g.text(&d.d.to_string(), c.x(a + w - 10.0, 0.0), TOP + 19.0, 20.0, 700, if i == 0 { c.d.hot.sun } else { INK }, if rtl { At::Left } else { At::Right }, 40.0);
                c.hit(x, TOP, w, h, act);
                let all = k.book.on(today + i);
                let mut y = TOP + if k.heb { 54.0 } else { 38.0 };
                for (n, (key, e)) in all.iter().enumerate() {
                    let two = c.g.rows(&e.title, w - 28.0, 2, 13.0, 600) > 1;
                    let eh = if two { 60.0 } else { 44.0 };
                    let last = n + 1 == all.len();
                    if y + eh > TOP + h - if last { 6.0 } else { 26.0 } { c.start(&if rtl { format!("ועוד {}", all.len() - n) } else { format!("{} more", all.len() - n) }, a + 10.0, TOP + h - 14.0, 12.5, 600, MUTE, w - 16.0); break }
                    let col = k.colour(*key);
                    c.g.tile(x + 7.0, y, w - 14.0, eh, 9.0, fade(col, 0.26));
                    c.g.block(&e.title, x + 14.0, y + 5.0, w - 28.0, if two { 2 } else { 1 }, 13.0, 600, INK);
                    c.start(&if e.whole { hours(e, rtl) } else { clock(e.start) }, a + 14.0, y + eh - 12.0, 12.5, 500, hex(0xd3d6de, 1.0), w - 28.0);
                    y += eh + 6.0;
                }
            });
        }
    }

    // ---------- things to do ----------
    pub(super) fn tasks(&mut self) {
        let (rtl, k) = (self.m.rtl, &self.d.kit.diary);
        let (all, done) = (k.tasks.all.len(), k.tasks.all.len() - k.tasks.left());
        if all > 0 { let s = if rtl { format!("{done} מתוך {all}") } else { format!("{done} of {all}") }; self.piece(How::Rise, self.far(60.0, 0.0), 25.0, |c| { c.end(&s, 20.0, 25.0, 14.0, 500, MUTE); }) }
        let (x, w) = (18.0, self.w - 36.0);
        self.piece(How::Rise, self.w / 2.0, 75.0, |c| {
            let (k, over) = (&c.d.kit.diary, c.d.hover == Some(Act::Write));
            c.g.bar(x, TOP, w, 42.0, 18.0, white(if over || k.typing { 0.13 } else { 0.1 }));
            if k.typing { c.g.frame(x + 1.0, TOP + 1.0, w - 2.0, 40.0, 17.0, 2.0, c.d.hot.sun) }
            c.hit(x, TOP, w, 42.0, Act::Write);
            c.g.icon("plus", c.x(32.0, 20.0), 65.0, 20.0, MUTE, false);
            // What was understood of it shows at once.
            let r = read(&k.field.text, k.now);
            let mut room = w - 62.0;
            if let Some((icon, s)) = tag(r.at, r.whole, r.again, k.now, rtl) { room -= c.chip(icon, &s, 32.0, 75.0, (fade(c.d.hot.sun, 0.2), c.d.hot.pale)) + 12.0 } else if k.typing && !k.field.text.is_empty() { room -= c.chip("check", "Enter", 32.0, 75.0, (white(0.1), SOFT_INK)) + 12.0 }
            let tx = c.x(62.0, room);
            c.line(&k.field, tx, 75.0, room, 16.0, k.typing, if rtl { "משימה חדשה, למשל: מחר ב-9 לקנות חלב" } else { "A new task, like: buy milk tomorrow at 9" });
        });
        if all == 0 { let (mid, s) = (self.w / 2.0, if rtl { "אין משימות. אפשר לנשום" } else { "Nothing to do. Take a breath" }); return self.piece(How::Rise, mid, 130.0, |c| { c.g.text(s, mid, UNDER + 24.0, 14.5, 500, MUTE, At::Mid, 400.0); }) }
        let (list, n) = k.tasks.shown(k.now);
        let ids: Vec<u32> = list.iter().map(|t| t.id).collect();
        let mut y = UNDER;
        for (i, id) in ids.iter().enumerate() {
            if i == 0 || i == n {
                let word = match (i < n, rtl) { (true, true) => "היום", (true, _) => "Today", (_, true) => "בהמשך", _ => "Later" };
                self.moved(How::Rise, 18.0, y, self.w - 36.0, HEAD, |c, y| { c.start(word, 24.0, y + 14.0, 13.5, 600, MUTE, 200.0); });
                y += HEAD;
            }
            self.task(i as u8, *id, y, i >= n);
            y += TASK;
        }
        self.slider(Page::Todo);
    }
    fn task(&mut self, i: u8, id: u32, y: f32, later: bool) {
        let (x, w) = (18.0, self.w - 36.0);
        let (row, check, rid) = (Act::Row(i), Act::Check(i), Act::Erase(i));
        self.moved(How::Rise, x, y, w, TASK, |c, y| {
            let (k, rtl) = (&c.d.kit.diary, c.m.rtl);
            let Some(t) = k.tasks.all.iter().find(|t| t.id == id) else { return };
            let (over, cy, ok) = (matches!(c.d.hover, Some(h) if h == row || h == check || h == rid), y + TASK / 2.0, t.done.is_some());
            if over { c.g.tile(x, y, w, TASK, 14.0, white(0.07)) }
            c.felt(x, y, w, TASK, row);
            let cx = c.x(38.0, 0.0);
            if ok { c.g.dot(cx, cy, 10.5, GREEN); c.g.icon("check", cx - 6.5, cy - 6.5, 13.0, hex(0x07210f, 1.0), false) } else { if c.d.hover == Some(check) { c.g.dot(cx, cy, 10.5, fade(GREEN, 0.25)) } c.g.ring(cx - 11.0, cy - 11.0, 22.0, 0.0, 2.0, WHITE, if c.d.hover == Some(check) { GREEN } else { hex(0x868b99, 1.0) }) }
            let hx = c.x(18.0, 40.0);
            c.felt(hx, y, 40.0, TASK, check);
            let mut room = w - 40.0 - 40.0;
            if let Some((icon, s)) = tag(t.at, t.whole, t.again, k.now, rtl) {
                let late = !ok && t.at.is_some_and(|a| a < k.now && !(t.whole && a.div_euclid(1440) == k.today()));
                room -= c.chip(icon, &s, 18.0 + 38.0, cy, if ok || later { (white(0.1), SOFT_INK) } else if late { (fade(RED, 0.22), hex(0xffb1a5, 1.0)) } else { (fade(c.d.hot.sun, 0.2), c.d.hot.pale) }) + 12.0;
            }
            let l = c.start(&t.text, 62.0, cy, 15.0, 600, if ok { MUTE } else { INK }, room);
            if ok { c.g.bar(c.x(62.0, l), cy + 0.5, l, 1.5, 0.7, MUTE) }
            if over { let dx = c.far(18.0 + 2.0, 34.0) + 17.0; if c.d.hover == Some(rid) { c.g.dot(dx, cy, 15.0, white(0.13)) } c.g.icon("x", dx - 7.5, cy - 7.5, 15.0, if c.d.hover == Some(rid) { WHITE } else { MUTE }, false); c.felt(dx - 17.0, y, 36.0, TASK, rid) }
        });
    }
    /// A line that is being written: what does not fit moves aside so that the place of writing is seen.
    pub(super) fn line(&mut self, f: &Field, x: f32, cy: f32, room: f32, size: f32, typing: bool, hint: &str) {
        let rtl = self.m.rtl;
        if f.text.is_empty() {
            let end = if rtl { x + room } else { x };
            self.g.text(hint, end, cy, size, 400, hex(0x8e93a0, 1.0), if rtl { At::Right } else { At::Left }, room);
            if typing { self.g.bar(if rtl { end + 1.0 } else { end - 3.0 }, cy - 9.0, 1.8, 18.0, 0.9, WHITE) }
            return;
        }
        let (all, at) = (self.g.width(&f.text, size, 500), self.g.caret(&f.text, size, 500, f.units()));
        // Where the words begin when they are too long: the place of writing is inside.
        let left = if all <= room { if rtl { x + room - all } else { x } } else { let l = if rtl { x + room - all } else { x }; l + (x + 6.0 - (l + at)).max(0.0) + (x + room - 6.0 - (l + at)).min(0.0) };
        self.g.push(x - 3.0, cy - 16.0, room + 6.0, 32.0);
        self.g.text(&f.text, left, cy, size, 500, INK, At::Left, 4000.0);
        if typing { self.g.bar(left + at - 0.9, cy - 9.0, 1.8, 18.0, 0.9, WHITE) }
        self.g.pop();
    }

    // ---------- weather ----------
    pub(super) fn forecast(&mut self) {
        let (rtl, k) = (self.m.rtl, &self.d.kit.diary);
        let (Some(s), Some(p)) = (&k.sky, &k.place) else {
            let (mid, none) = (self.w / 2.0, k.place.is_none());
            self.piece(How::Rise, mid, 90.0, |c| { c.g.icon("cloud-sun", mid - 14.0, 58.0, 28.0, white(0.45), false); c.g.text(match (none, rtl) { (true, true) => "בוחרים עיר, והתחזית מופיעה כאן", (true, _) => "Choose a city and its weather shows here", (_, true) => "התחזית עוד לא הגיעה", _ => "The forecast has not arrived yet" }, mid, 104.0, 15.0, 500, MUTE, At::Mid, 480.0); });
            if none { let word = if rtl { "בחירת עיר" } else { "Choose a city" }; let pw = self.g.width(word, 14.0, 700) + 28.0; self.pill(None, word, (self.w - pw) / 2.0, 138.0, 36.0, true, Act::Connect(Page::Sky)); }
            return;
        };
        let (soft, now) = (white(0.92), k.there());
        let (t, code, day) = s.present(now);
        self.piece(How::Rise, self.far(60.0, 0.0), 25.0, |c| { let l = c.end(&p.name, 20.0, 25.0, 14.5, 600, WHITE); c.g.icon("map-pin", c.far(20.0 + l + 6.0, 15.0), 17.5, 15.0, soft, false); });
        self.piece(How::Rise, self.x(120.0, 0.0), 88.0, |c| {
            let a = 18.0 + c.start(&degrees(t), 18.0, 88.0, 66.0, 700, WHITE, 200.0) + 16.0;
            c.start(sky::words(code, day, rtl), a, 83.0, 18.0, 700, WHITE, 180.0);
            if now - s.at < 75 { c.start(&if rtl { format!("מרגיש כמו {}", degrees(s.feels)) } else { format!("Feels like {}", degrees(s.feels)) }, a, 106.0, 14.0, 500, soft, 180.0); }
            let l = c.end(&if rtl { format!("{:.0} קמ״ש", s.wind) } else { format!("{:.0} km/h", s.wind) }, 18.0, 106.0, 14.5, 600, WHITE);
            c.g.icon("wind", c.far(18.0 + l + 6.0, 17.0), 97.5, 17.0, WHITE, false);
            let e = 18.0 + l + 6.0 + 17.0 + 16.0;
            let l = c.end(&format!("{}%", s.chance(now)), e, 106.0, 14.5, 600, WHITE);
            c.g.icon("umbrella", c.far(e + l + 6.0, 17.0), 97.5, 17.0, WHITE, false);
        });
        let (x, w, box_) = (18.0, self.w - 36.0, hex(0x080e1c, 0.3));
        let hs: Vec<_> = s.from_now(now).take(10).cloned().collect();
        self.piece(How::Rise, self.w / 2.0, 170.0, |c| {
            c.g.tile(x, 130.0, w, 84.0, 18.0, box_);
            let one = (w - 16.0) / 10.0;
            for (i, h) in hs.iter().enumerate() {
                let mid = c.x(26.0 + i as f32 * one, one) + one / 2.0;
                let name = if i == 0 { if rtl { "עכשיו".into() } else { "Now".into() } } else { clock(h.at) };
                let (t, code, day) = if i == 0 { (t, code, day) } else { (h.t, h.code, h.day) };
                c.g.text(&name, mid, 146.5, 13.0, 500, white(0.88), At::Mid, one);
                c.g.icon(sky::icon(code, day), mid - 9.5, 160.0, 19.0, WHITE, false);
                c.g.text(&degrees(t), mid + 2.0, 197.5, 14.0, 600, WHITE, At::Mid, one);
            }
        });
        let ds: Vec<_> = s.week(now).take(6).cloned().collect();
        self.piece(How::Rise, self.w / 2.0, 256.0, |c| {
            c.g.tile(x, 224.0, w, 66.0, 18.0, box_);
            let (one, today) = ((w - 16.0) / 6.0, now.div_euclid(1440));
            for (i, d) in ds.iter().enumerate() {
                let mid = c.x(26.0 + i as f32 * one, one) + one / 2.0;
                let date = Date::of(d.date);
                let name = match (d.date - today, rtl) { (0, true) => "היום", (0, _) => "Today", (_, true) => date.weekday_name(true).trim_start_matches("יום "), _ => date.weekday_name(false) };
                c.g.text(name, mid, 241.0, 13.0, 500, white(0.88), At::Mid, one);
                let (hi, lo) = (degrees(d.hi), degrees(d.lo));
                let (a, b) = (c.g.width(&hi, 14.0, 600), c.g.width(&lo, 14.0, 500));
                let all = 19.0 + 8.0 + a + 6.0 + b;
                let from = mid - all / 2.0;
                let at = |o: f32, w: f32| if rtl { from + all - o - w } else { from + o };
                c.g.icon(sky::icon(d.code, true), at(0.0, 19.0), 257.5, 19.0, WHITE, false);
                c.g.text(&hi, at(27.0, a), 267.0, 14.0, 600, WHITE, At::Left, 60.0);
                c.g.text(&lo, at(33.0 + a, b), 267.0, 14.0, 500, white(0.75), At::Left, 60.0);
            }
        });
    }

    // ---------- what comes down by itself ----------
    /// The large sign of it, two lines of words, and what it can be answered with takes `end` of the far side.
    pub(super) fn tell(&mut self, icon: &'static str, c: Rgba, end: f32, title: &str, more: &str, sub: &[&str]) {
        let x = self.x(16.0, 46.0);
        self.piece(How::Pop, x + 23.0, 41.0, |g| { g.g.tile(x, 18.0, 46.0, 46.0, 14.0, c); g.g.icon(icon, x + 11.0, 29.0, 24.0, DARK, false) });
        let room = self.w - 76.0 - end - 12.0;
        self.piece(How::Rise, self.x(180.0, 0.0), 41.0, |c| {
            // Of two parts the second always shows whole: it is why this is said.
            let m = if more.is_empty() { 0.0 } else { c.g.width(more, 16.0, 700) + 6.0 };
            let l = c.start(title, 76.0, 31.0, 16.0, 700, INK, room - m);
            if m > 0.0 { c.start(more, 76.0 + l + 6.0, 31.0, 16.0, 700, c.d.hot.sun, room); }
            let mut l = 0.0;
            for (i, s) in sub.iter().filter(|s| !s.is_empty()).enumerate() { if i > 0 { l += c.start("·", 76.0 + l + 5.0, 53.0, 14.0, 500, MUTE, 10.0) + 10.0 } l += c.start(s, 76.0 + l, 53.0, 14.0, 500, MUTE, (room - l).max(1.0)) }
        });
    }
    pub(super) fn meet(&mut self) {
        let (Some(e), rtl, now) = (self.d.kit.diary.meet.clone(), self.m.rtl, self.d.kit.diary.now) else { return };
        let end = if e.link.is_some() { 16.0 + self.pill(Some("video"), if rtl { "הצטרף" } else { "Join" }, 16.0, 41.0, 36.0, true, Act::Attend) } else { 8.0 };
        let more = until(e.start, now, rtl);
        self.tell("video", self.d.hot.sun, end, &e.title, &if rtl { more } else { more.to_lowercase() }, &[&clock(e.start), &e.place]);
    }
    pub(super) fn mind(&mut self) {
        let (Some(t), rtl) = (self.d.kit.diary.mind.clone(), self.m.rtl) else { return };
        let a = self.pill(Some("check"), if rtl { "בוצע" } else { "Done" }, 16.0, 41.0, 36.0, true, Act::Did);
        let b = self.pill(None, if rtl { "עוד 10 דקות" } else { "In 10 minutes" }, 16.0 + a + 8.0, 41.0, 36.0, false, Act::Wait);
        let sub = if rtl { "תזכורת" } else { "Reminder" };
        let at = t.at.map_or(String::new(), |a| label(a, t.whole, self.d.kit.diary.now, rtl));
        self.tell("bell", hex(0xffd56b, 1.0), 16.0 + a + 8.0 + b, &t.text, "", &[sub, &at]);
    }
    /// Half an hour before a day of rest.
    pub(super) fn eve(&mut self) {
        let (Some(r), rtl, k) = (self.d.kit.diary.eve, self.m.rtl, &self.d.kit.diary) else { return };
        let more = match (r.from - k.now, rtl) { (..=1, true) => "עוד רגע".into(), (..=1, _) => "in a moment".into(), (n, true) => format!("בעוד {n} דקות"), (n, _) => format!("in {n} minutes") };
        let at = if rtl { format!("הדלקת נרות ב-{}", clock(r.from)) } else { format!("Candles at {}", clock(r.from)) };
        let city = k.place.as_ref().map_or(String::new(), |p| p.name.clone());
        self.tell("flame", self.d.hot.sun, 8.0, r.feast(rtl).unwrap_or(if rtl { "שבת" } else { "Shabbat" }), &more, &[&at, &city]);
    }
    /// A word about a rest, after a long time without one.
    pub(super) fn tired(&mut self) {
        let rtl = self.m.rtl;
        let long = noon::usage::sat(self.d.kit.diary.tired, rtl);
        self.tell("coffee", hex(0xffd38a, 1.0), 8.0, &long, if rtl { "מול המסך" } else { "at the screen" }, &[if rtl { "כדאי לקום רגע ולהסתכל רחוק" } else { "Time to get up and look far away" }]);
    }
    pub(super) fn wet(&mut self) {
        let (Some((from, to, t)), rtl, now) = (self.d.kit.diary.wet, self.m.rtl, self.d.kit.diary.now) else { return };
        let title = match (from - now, rtl) { (..=2, true) => "מתחיל גשם".into(), (..=2, _) => "It starts to rain".into(), (n, true) => format!("גשם בעוד {n} דקות"), (n, _) => format!("Rain in {n} minutes") };
        // The next hours are all that is known.
        let last = self.d.kit.diary.sky.as_ref().is_some_and(|s| to - now >= s.from + s.quarters.len() as i64 * 15 - self.d.kit.diary.there());
        let until = match (last, rtl) { (true, true) => "בכל השעות הקרובות".into(), (true, _) => "For the coming hours".into(), (_, true) => format!("עד {} בערך", clock(to)), _ => format!("Until about {}", clock(to)) };
        self.tell("umbrella", hex(0x8fc3ff, 1.0), 8.0, &title, "", &[&until, &degrees(t)]);
    }
}
/// How warm it is. The mark at its beginning keeps a minus on its side in every language.
fn degrees(t: f32) -> String { format!("\u{200e}{}°", t.round() as i32) }
/// When something has to be done, in a few words, with its sign.
fn tag(at: Option<i64>, whole: bool, again: Again, now: i64, he: bool) -> Option<(&'static str, String)> {
    let every = match (again, he) { (Again::No, _) => return at.map(|a| ("bell", label(a, whole, now, he))), (Again::Day, true) => "כל יום", (Again::Day, _) => "Every day", (Again::Week, true) => "כל שבוע", (Again::Week, _) => "Every week", (Again::Month, true) => "כל חודש", _ => "Every month" };
    let at = at?;
    Some(("repeat", match again { Again::Week => { let d = Date::of(at.div_euclid(1440)); if he { format!("כל {}{}", d.weekday_name(true), if whole { String::new() } else { format!(" {}", clock(at)) }) } else { format!("Every {}{}", d.weekday_name(false), if whole { String::new() } else { format!(" {}", clock(at)) }) } } _ if whole => every.into(), _ => format!("{every} {}", clock(at)) }))
}
const TOP: f32 = 54.0;
