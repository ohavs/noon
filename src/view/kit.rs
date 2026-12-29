//! The pages that can be left out: files at hand, what was copied lately, and the sound of each program.
use super::*;
use noon::copies::{self, Copies, Copy, Kind};
use noon::stash;

/// A file on the shelf. `size`: none until it was looked at. `there`: it is still where it was.
pub struct Filed { pub path: String, pub size: Option<String>, pub there: bool, pub dir: bool, pub art: Option<ID2D1Bitmap1> }
pub struct Copied { pub c: Copy, pub art: Option<ID2D1Bitmap1> }
/// A program that makes sound: `key` is the file it is, for all of its parts.
#[derive(Clone, PartialEq, Debug)]
pub struct Voice { pub key: String, pub name: String, pub level: f32, pub mute: bool }
/// A place sound can go to.
#[derive(Clone, PartialEq, Debug)]
pub struct Out { pub id: String, pub icon: &'static str, pub name: String, pub on: bool }

pub struct Kit {
    pub files: Vec<Filed>, pub list: bool, pub fresh: usize,
    pub clips: Vec<Copied>, pub shown: Vec<usize>, pub kind: u8, pub find: String, pub typing: bool, pub sel: usize, pub time: i64,
    /// The newest picture among the copies, and since when it is seen.
    pub lit: Option<(u64, f64)>,
    pub voices: Vec<Voice>, pub signs: Vec<(String, Option<ID2D1Bitmap1>)>, pub outs: Vec<Out>,
    /// How far the open page is moved up; whether what is dragged is over the zone; what has been read from the disk.
    pub scroll: Spring, pub over: bool, pub ready: [bool; 3], pub mixer: bool,
    /// How many there were the last time, so that a page has its height before it was read.
    pub many: [usize; 3],
    pub diary: day::Diary, pub ask: ask::Ask, pub tone: ask::Tone, pub pad: note::Pad, pub peek: peek::Peek, pub used: used::Used, pub tally: tally::Tally, pub read: read::Script,
    /// Notes can go to the teleprompter.
    pub aloud: bool,
    /// The files can go to a phone.
    pub phone: bool,
}
impl Default for Kit { fn default() -> Self { Self { aloud: false, read: Default::default(), files: vec![], list: false, fresh: 0, clips: vec![], shown: vec![], kind: 0, find: String::new(), typing: false, sel: 0, time: 0, lit: None, voices: vec![], signs: vec![], outs: vec![], scroll: Spring::new(0.0), over: false, ready: [false; 3], mixer: true, many: [0; 3], diary: Default::default(), ask: Default::default(), tone: Default::default(), pad: Default::default() , peek: Default::default(), used: Default::default(), tally: Default::default(), phone: false} } }

const TOP: f32 = 54.0;
const PAD: f32 = 18.0;
const CARD: f32 = 104.0;
const GAP: f32 = 10.0;
const LINE: f32 = 46.0;
const ROW: f32 = 44.0;
/// The most that is seen of a page at once.
const SEEN: f32 = 2.0 * CARD + GAP;

impl Kit {
    /// Nobody looks: nothing of it stays.
    pub fn rest(&mut self) {
        (self.files, self.clips, self.shown, self.voices, self.signs, self.outs) = Default::default();
        self.peek = Default::default();
        (self.find, self.kind, self.sel, self.fresh, self.ready, self.typing, self.lit) = (String::new(), 0, 0, 0, [false; 3], false, None);
    }
    /// The card is another one now: what was drawn with the old one is of no use, and is read again.
    pub fn lose(&mut self) { for f in &mut self.files { f.art = None } for c in &mut self.clips { c.art = None } self.signs.clear(); self.ask.signs.clear(); self.peek.art = None; self.ready = [false; 3] }
    pub fn sift(&mut self) { self.shown = Copies::shown(self.clips.iter().map(|c| &c.c), self.kind, &self.find); self.sel = self.sel.min(self.shown.len().saturating_sub(1)) }
    /// How large each of the pages is that have as much on them as there is.
    pub fn sizes(&self) -> [(f32, f32); GROWS] { let ([a, b, c], [d, e, f]) = (self.tall(), self.diary.sizes()); [(620.0, a), (620.0, b), (620.0, c), d, e, f, self.ask.size(), self.used.size(), self.tally.size()] }
    fn tall(&self) -> [f32; 3] {
        let [f, c, v] = self.many;
        let files = if !self.list || f == 0 { if f > 4 { SEEN + 16.0 } else { CARD + 18.0 } } else { LINE * f.clamp(2, 5) as f32 + 14.0 };
        [TOP + files, TOP + if c > 4 { SEEN + 16.0 } else { CARD + 18.0 }, TOP + if v == 0 { 74.0 } else { ROW * v.min(5) as f32 + 12.0 }]
    }
    fn long(&self, p: Page) -> f32 {
        let cards = |n: usize| (n.div_ceil(4) as f32 * (CARD + GAP) - GAP).max(0.0);
        match p { Page::Shelf if self.list => self.files.len() as f32 * LINE, Page::Shelf => cards(self.files.len()), Page::Clips => cards(self.shown.len()), Page::Notes => self.pad.long(), Page::Cal | Page::Todo | Page::Sky => self.diary.long(p), _ => self.voices.len() as f32 * ROW }
    }
    /// How far the page can be moved.
    pub fn limit(&self, p: Page) -> f32 { if p == Page::Notes { return (self.pad.long() - 248.0).max(0.0) } let Some(i) = p.tool().filter(|_| !matches!(p, Page::Find | Page::Used | Page::Tally)) else { return 0.0 }; if i > 2 { return (self.long(p) - (self.sizes()[i].1 - top(p) - 14.0 - self.diary.foot(p))).max(0.0) } (self.long(p) - (self.tall()[i] - TOP - if i == 2 { 12.0 } else if self.list && i == 0 { 14.0 } else { 16.0 })).max(0.0) }
    /// Moves so that the chosen copy is seen.
    pub fn follow(&mut self) {
        let y = (self.sel / 4) as f32 * (CARD + GAP);
        let seen = self.tall()[1] - TOP - 16.0;
        let to = self.scroll.t.clamp((y + CARD - seen).max(0.0), y).clamp(0.0, self.limit(Page::Clips));
        self.scroll.tune(0.30, 1.0);
        self.scroll.to(to);
    }
    pub fn wheel(&mut self, p: Page, by: f32) { let to = (self.scroll.t - by * 76.0).clamp(0.0, self.limit(p)); self.scroll.tune(0.30, 1.0); self.scroll.to(to) }
}

/// Where what moves on a page begins.
fn top(p: Page) -> f32 { if p == Page::Todo { day::UNDER } else { TOP } }

/// The sheet that stands for a file, `h` high.
pub fn doc(g: &mut Gfx, x: f32, y: f32, h: f32, path: &str, dir: bool, a: f32) {
    let (k, w) = (h / 48.0, h * 38.0 / 48.0);
    if dir { return g.icon("folder", x - 3.0 * k, y + 2.0 * k, 44.0 * k, fade(hex(0xe9b04a, 1.0), a), true) }
    let (name, c) = stash::sheet(&stash::ending(path));
    g.fill(&shape::tile(x, y, w, h, 7.0 * k), fade(hex(c, 1.0), a));
    g.bar(x + 9.0 * k, y + 11.0 * k, w - 18.0 * k, 2.0 * k, k, white(0.8 * a));
    g.bar(x + 9.0 * k, y + 17.0 * k, w - 18.0 * k, 2.0 * k, k, white(0.45 * a));
    if h > 40.0 && !name.is_empty() { g.text(&name, x + w / 2.0, y + h - 12.5 * k, (if name.len() > 3 { 10.0 } else { 11.5 }) * k, 700, white(a), At::Mid, w); }
}

impl Ctx<'_> {
    /// Where the pages that can be left out keep their buttons: the far end of the first line. Returns the left edge of something `w` wide.
    pub(super) fn far(&self, a: f32, w: f32) -> f32 { self.x(self.w - a - w, w) }
    /// A round button there, or on a card.
    pub(super) fn round(&mut self, icon: &'static str, cx: f32, cy: f32, s: f32, act: Act, on: bool) {
        let over = self.d.hover == Some(act);
        let k = if self.d.down == Some(act) { 0.92 } else { 1.0 };
        self.g.dot(cx, cy, s / 2.0 * k, if on { WHITE } else if s < 30.0 { hex(if over { 0x464b59 } else { 0x2a2d36 }, 1.0) } else { white(if over { 0.17 } else { 0.09 }) });
        let i = s * 0.47 * k;
        self.g.icon(icon, cx - i / 2.0, cy - i / 2.0, i, if on { hex(0x0c0d11, 1.0) } else { WHITE }, false);
    }
    /// One of a few, side by side, ending `a` from the far end. Returns how wide it is.
    pub(super) fn segment(&mut self, a: f32, of: &[(&str, Act, bool)]) -> f32 {
        let ws: Vec<f32> = of.iter().map(|o| self.g.width(o.0, 13.0, 600) + 19.0).collect();
        let all = ws.iter().sum::<f32>() + 6.0;
        let x0 = self.far(a, all);
        self.g.bar(x0, 10.0, all, 30.0, 15.0, white(0.09));
        let mut b = 3.0;
        for (o, w) in of.iter().zip(ws) {
            let x = if self.m.rtl { x0 + all - b - w } else { x0 + b };
            if o.2 { self.g.bar(x, 13.0, w, 24.0, 12.0, WHITE) } else if self.d.hover == Some(o.1) { self.g.bar(x, 13.0, w, 24.0, 12.0, white(0.08)) }
            self.g.text(o.0, x + w / 2.0, 25.0, 13.0, 600, if o.2 { hex(0x0c0d11, 1.0) } else { hex(0xc3c6cf, 1.0) }, At::Mid, w);
            self.hit(x, 6.0, w, 38.0, o.1);
            b += w;
        }
        all
    }
    /// What kinds of copies there are to choose from, by their signs.
    fn kinds(&mut self, a: f32, now: u8) {
        let (one, all) = (33.0, 5.0 * 33.0 + 6.0);
        let x0 = self.far(a, all);
        self.g.bar(x0, 10.0, all, 30.0, 15.0, white(0.09));
        for (i, icon) in ["layout-grid", "type", "globe", "palette", "image"].into_iter().enumerate() {
            let (b, act, on) = (3.0 + i as f32 * one, Act::Of(i as u8), now == i as u8);
            let x = if self.m.rtl { x0 + all - b - one } else { x0 + b };
            if on { self.g.bar(x, 13.0, one, 24.0, 12.0, WHITE) } else if self.d.hover == Some(act) { self.g.bar(x, 13.0, one, 24.0, 12.0, white(0.08)) }
            self.g.icon(icon, x + one / 2.0 - 7.5, 17.5, 15.0, if on { hex(0x0c0d11, 1.0) } else { hex(0xc3c6cf, 1.0) }, false);
            self.hit(x, 6.0, one, 38.0, act);
        }
    }
    /// How low the page goes.
    fn floor(&self) -> f32 { self.m.size(self.v).1 - 12.0 - if let View::Page(p) = self.v { self.d.kit.diary.foot(p) } else { 0.0 } }
    /// Something that moves with the page, and is felt only where it is seen.
    fn top(&self) -> f32 { if let View::Page(p) = self.v { top(p) } else { TOP } }
    pub(super) fn felt(&mut self, x: f32, y: f32, w: f32, h: f32, act: Act) { let (t, b) = (y.max(self.top() - 4.0), (y + h).min(self.floor() + 4.0)); if b > t { self.hit(x, t, w, b - t, act) } }
    /// Draws one row or card of a page that can be moved. What lies outside is left out.
    pub(super) fn moved(&mut self, how: How, x: f32, y: f32, w: f32, h: f32, f: impl FnOnce(&mut Self, f32)) {
        let (y, end, top) = (y - self.d.kit.scroll.v, self.floor(), self.top());
        if y + h < top - 4.0 || y > end + 4.0 { return }
        self.piece(how, x + w / 2.0, y + h / 2.0, |c| {
            // Only where something is cut, since cutting is not free.
            let cut = y < top - 4.0 || y + h > end + 4.0;
            if cut { c.g.push(x - 12.0, top - 4.0, w + 24.0, end + 8.0 - top) }
            f(c, y);
            if cut { c.g.pop() }
        });
    }
    pub(super) fn slider(&mut self, p: Page) {
        let (limit, long) = (self.d.kit.limit(p), self.d.kit.long(p));
        if limit <= 0.5 { return }
        let (top, view) = (top(p), self.floor() - top(p));
        let l = (view * view / long).max(24.0);
        let x = self.far(6.0, 4.0);
        self.g.bar(x, top + (view - l) * (self.d.kit.scroll.v / limit).clamp(0.0, 1.0), 4.0, l, 2.0, white(0.22));
    }
    /// Said in the middle of a page with nothing on it.
    fn none(&mut self, icon: &'static str, words: &str) {
        let (x, y) = (self.w / 2.0, (TOP + self.m.size(self.v).1 - 14.0) / 2.0);
        self.piece(How::Rise, x, y, |c| { c.g.icon(icon, x - 13.0, y - 30.0, 26.0, white(0.42), false); c.g.text(words, x, y + 16.0, 15.0, 500, MUTE, At::Mid, c.w - 40.0); });
    }
    /// Where files can be let go: a line of dashes around, and all of it lit once they are over it.
    fn zone(&mut self, x: f32, y: f32, w: f32, h: f32, words: &str, on: bool) {
        let c = hex(0x8fb4ff, 1.0);
        if on { self.g.tile(x, y, w, h, 22.0, c) } else { self.g.tile(x, y, w, h, 22.0, fade(c, 0.07)); self.g.dashed(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 21.0, 2.0, fade(c, 0.55)) }
        let ink = if on { hex(0x0a1430, 1.0) } else { hex(0xcfdcff, 1.0) };
        let t = self.g.width(words, 17.0, 600);
        let l = x + (w - t - 38.0) / 2.0;
        self.g.icon("archive", if self.m.rtl { l + t + 12.0 } else { l }, y + h / 2.0 - 13.0, 26.0, ink, false);
        self.g.text(words, if self.m.rtl { l } else { l + 38.0 }, y + h / 2.0, 17.0, 600, ink, At::Left, w);
    }
    pub(super) fn drop_here(&mut self) {
        let (w, on) = (self.w, self.d.kit.over);
        let words = if self.m.rtl { "שחרר כאן והוא במדף" } else { "Let go and it is on the shelf" };
        self.piece(How::Rise, w / 2.0, 66.0, |c| c.zone(18.0, 16.0, w - 36.0, 98.0, words, on));
    }

    pub(super) fn shelf(&mut self) {
        let (n, rtl) = (self.d.kit.files.len(), self.m.rtl);
        if !self.d.kit.ready[0] && n == 0 { return }
        if self.d.kit.phone {
            let x = self.far(if n > 0 { 56.0 } else { 16.0 }, 32.0);
            self.piece(How::Rise, x + 16.0, 25.0, |c| { c.round("smartphone", x + 16.0, 25.0, 32.0, Act::Phone, false); c.hit(x - 2.0, 6.0, 36.0, 38.0, Act::Phone) });
        }
        if n == 0 { let w = self.w; return self.piece(How::Rise, w / 2.0, 106.0, |c| c.zone(PAD, TOP, w - 2.0 * PAD, CARD, if rtl { "גוררים לכאן קבצים" } else { "Drag files here" }, false)) }
        let x = self.far(16.0, 32.0);
        self.piece(How::Rise, x + 16.0, 25.0, |c| { c.round("trash-2", x + 16.0, 25.0, 32.0, Act::Clean, false); c.hit(x - 2.0, 6.0, 36.0, 38.0, Act::Clean) });
        if n > 1 {
            let words = if rtl { "הכול יחד" } else { "All together" };
            let w = self.g.width(words, 13.0, 600) + 44.0;
            let x = self.far(if self.d.kit.phone { 96.0 } else { 56.0 }, w);
            self.piece(How::Rise, x + w / 2.0, 25.0, |c| {
                c.g.bar(x, 9.0, w, 32.0, 16.0, white(if c.d.hover == Some(Act::All) || c.d.down == Some(Act::All) { 0.17 } else { 0.09 }));
                c.g.icon("grip", if rtl { x + w - 26.0 } else { x + 11.0 }, 17.5, 15.0, white(0.75), false);
                c.g.text(words, if rtl { x + 13.0 } else { x + 32.0 }, 25.0, 13.0, 600, INK, At::Left, w);
                c.hit(x, 6.0, w, 38.0, Act::All);
            });
        }
        for i in 0..n { if self.d.kit.list { self.file_line(i) } else { self.file_card(i) } }
        self.slider(Page::Shelf);
    }
    fn place(&self, i: usize) -> (f32, f32, f32) { let w = (self.w - 2.0 * PAD - 3.0 * GAP) / 4.0; (self.x(PAD + (i % 4) as f32 * (w + GAP), w), TOP + (i / 4) as f32 * (CARD + GAP), w) }
    /// The words under the name of a file, and how strongly all of it shows.
    fn about(&self, f: &Filed) -> (String, f32) {
        let rtl = self.m.rtl;
        if !f.there { return (if rtl { "לא נמצא" } else { "Not found" }.into(), 0.45) }
        (if f.dir { if rtl { "תיקייה" } else { "Folder" }.into() } else { f.size.clone().unwrap_or_default() }, 1.0)
    }
    fn file_card(&mut self, i: usize) {
        let (x, y, w) = self.place(i);
        let (act, rid) = (Act::File(i as u8), Act::Rid(i as u8));
        self.moved(if i < self.d.kit.fresh { How::Pop } else { How::Rise }, x, y, w, CARD, |c, y| {
            let over = matches!(c.d.hover, Some(h) if h == act || h == rid);
            let (f, at, rtl) = (&c.d.kit.files[i], if c.m.rtl { At::Right } else { At::Left }, c.m.rtl);
            let y = if over && c.d.down != Some(act) { y - 2.0 } else { y };
            let (sub, a) = c.about(f);
            c.g.tile(x, y, w, CARD, 17.0, white(if over { 0.14 } else { 0.085 }));
            match &f.art {
                Some(b) => { let s = wide(b, 66.0, 46.0); c.g.photo(b, if rtl { x + w - 12.0 - s } else { x + 12.0 }, y + 11.0, s, 46.0, 9.0) }
                None => doc(c.g, if rtl { x + w - 12.0 - 37.0 } else { x + 12.0 }, y + 11.0, 46.0, &f.path, f.dir, a),
            }
            let tx = if rtl { x + w - 12.0 } else { x + 12.0 };
            c.g.block(stash::name(&f.path), x + 12.0, y + 60.0, w - 24.0, 1, 14.0, 600, fade(INK, a));
            c.g.text(&sub, tx, y + 88.0, 12.5, 500, MUTE, at, w - 24.0);
            c.felt(x, y, w, CARD, act);
            if over { let cx = if rtl { x + 20.0 } else { x + w - 20.0 }; c.round("x", cx, y + 20.0, 26.0, rid, false); c.felt(cx - 18.0, y + 2.0, 36.0, 36.0, rid) }
        });
    }
    fn file_line(&mut self, i: usize) {
        let (x, y, w) = (PAD - 4.0, TOP + i as f32 * LINE, self.w - 2.0 * PAD + 8.0);
        let (act, rid) = (Act::File(i as u8), Act::Rid(i as u8));
        self.moved(if i < self.d.kit.fresh { How::Pop } else { How::Rise }, x, y, w, LINE - 4.0, |c, y| {
            let over = matches!(c.d.hover, Some(h) if h == act || h == rid);
            let f = &c.d.kit.files[i];
            let (sub, a) = c.about(f);
            if over { c.g.tile(x, y, w, LINE - 4.0, 14.0, white(0.09)) }
            let dx = c.x(PAD + 6.0, 28.0);
            match &f.art { Some(b) => c.g.photo(b, dx - 2.0, y + 5.0, 32.0, 32.0, 7.0), None => doc(c.g, dx, y + 4.0, 34.0, &f.path, f.dir, a) }
            let l = c.end(&sub, 58.0, y + 21.0, 12.5, 500, MUTE);
            c.start(stash::name(&f.path), PAD + 48.0, y + 21.0, 14.5, 600, fade(INK, a), c.w - PAD - 48.0 - 58.0 - l - 16.0);
            c.felt(x, y, w, LINE - 4.0, act);
            if over { let cx = c.far(PAD + 4.0, 26.0) + 13.0; c.round("x", cx, y + 21.0, 26.0, rid, false); c.felt(cx - 18.0, y + 2.0, 36.0, 38.0, rid) }
        });
    }

    pub(super) fn clips(&mut self) {
        let rtl = self.m.rtl;
        let k = &self.d.kit;
        if !k.ready[1] && k.clips.is_empty() { return }
        if k.clips.is_empty() { return self.none("clipboard-list", if rtl { "מה שתעתיק יופיע כאן" } else { "What you copy shows here" }) }
        // Words to look for.
        let (typing, now) = (k.typing, k.kind);
        let large = typing || !k.find.is_empty();
        let of = if rtl { ["הכול", "טקסט", "קישורים", "צבעים", "תמונות"] } else { ["All", "Text", "Links", "Colours", "Pictures"] };
        // With many pages there is no room for the words: then their signs say it.
        let words: f32 = of.iter().map(|o| self.g.width(o, 13.0, 600) + 19.0).sum::<f32>() + 6.0;
        let tight = self.signs() + words + 88.0 + 32.0 > self.w;
        let w = if large { if tight && now > 0 { 150.0 } else { 196.0 } } else if tight { 34.0 } else { 88.0 };
        let x = self.far(16.0, w);
        self.piece(How::Rise, x + w / 2.0, 25.0, |c| {
            c.g.bar(x, 10.0, w, 30.0, 15.0, white(if typing || c.d.hover == Some(Act::Find) { 0.15 } else { 0.09 }));
            if typing { c.g.frame(x + 0.8, 10.8, w - 1.6, 28.4, 14.2, 1.6, c.d.hot.sun) }
            c.g.icon("search", if w < 40.0 { x + 10.0 } else if rtl { x + w - 25.0 } else { x + 11.0 }, 18.0, 14.0, MUTE, false);
            if w < 40.0 { return c.hit(x - 3.0, 6.0, w + 6.0, 38.0, Act::Find) }
            let (tx, at, room) = (if rtl { x + w - 31.0 } else { x + 31.0 }, if rtl { At::Right } else { At::Left }, w - 44.0);
            let f = &c.d.kit.find;
            // The end of what is written is what one wants to see.
            let mut s = f.as_str();
            while c.g.width(s, 13.0, 500) > room && let Some((i, _)) = s.char_indices().nth(1) { s = &s[i..] }
            let l = if f.is_empty() { if !typing { c.g.text(if rtl { "חיפוש" } else { "Search" }, tx, 25.0, 13.0, 500, MUTE, at, room); } 0.0 } else { c.g.text(s, tx, 25.0, 13.0, 500, INK, at, room) };
            if typing { c.g.bar(if rtl { tx - l - 3.0 } else { tx + l + 1.0 }, 17.5, 1.6, 15.0, 0.8, WHITE) }
            c.hit(x, 6.0, w, 38.0, Act::Find);
        });
        // While words are looked for they have the room, and only a chosen kind stays beside them.
        let of: Vec<_> = (0..5u8).filter(|i| !large || *i == now && now > 0).map(|i| (of[i as usize], if large { Act::Of(0) } else { Act::Of(i) }, now == i)).collect();
        if tight && !large { self.piece(How::Rise, self.w / 2.0, 25.0, |c| c.kinds(16.0 + w + 8.0, now)) } else if !of.is_empty() { self.piece(How::Rise, self.w / 2.0, 25.0, |c| { c.segment(16.0 + w + 8.0, &of); }) }
        if self.d.kit.shown.is_empty() { return self.none("search", if rtl { "אין העתקה כזאת" } else { "Nothing like that here" }) }
        for i in 0..self.d.kit.shown.len() { self.copied(i) }
        self.slider(Page::Clips);
    }
    fn copied(&mut self, i: usize) {
        let (x, y, w) = self.place(i);
        let n = self.d.kit.shown[i];
        let (act, pin, draw) = (Act::Paste(n as u8), Act::Pin(n as u8), Act::Retouch(n as u8));
        self.moved(How::Rise, x, y, w, CARD, |c, y| {
            let (o, rtl) = (&c.d.kit.clips[n], c.m.rtl);
            let over = matches!(c.d.hover, Some(h) if h == act || h == pin || h == draw);
            let y = if over && c.d.down != Some(act) { y - 2.0 } else { y };
            let (mut ink, mut sub, picture) = (INK, MUTE, o.c.kind == Kind::Picture);
            match (o.c.kind, copies::colour(&o.c.text), &o.art) {
                (Kind::Colour, Some(v), _) => { c.g.tile(x, y, w, CARD, 17.0, hex(v, 1.0)); ink = if copies::dark(v) { WHITE } else { hex(0x23110a, 1.0) }; sub = fade(ink, 0.8); if v < 0x181a20 { c.g.frame(x + 0.5, y + 0.5, w - 1.0, CARD - 1.0, 16.5, 1.0, white(0.2)) } }
                (Kind::Picture, _, Some(b)) => { c.g.photo(b, x, y, w, CARD, 17.0); c.g.tile(x, y, w, CARD, 17.0, [0.02, 0.025, 0.04, if over { 0.12 } else { 0.28 }]); sub = WHITE }
                _ => c.g.tile(x, y, w, CARD, 17.0, white(if over { 0.14 } else { 0.085 })),
            }
            // Among several, the picture that came last has a white edge for a moment.
            let new = if c.d.kit.lit.is_some_and(|l| l.0 == o.c.id) { c.edge() } else { 0.0 };
            if new > 0.0 { c.g.frame(x - 1.0, y - 1.0, w + 2.0, CARD + 2.0, 18.0, 3.0, white(new)) }
            if c.d.kit.typing && c.d.kit.sel == i { c.g.frame(x + 1.0, y + 1.0, w - 2.0, CARD - 2.0, 16.0, 2.0, c.d.hot.sun) }
            match o.c.kind {
                Kind::Picture => {}
                Kind::Files => {
                    let (name, more) = copies::files(&o.c.text);
                    let first = o.c.text.lines().next().unwrap_or("");
                    doc(c.g, if rtl { x + w - 12.0 - 27.0 } else { x + 12.0 }, y + 12.0, 34.0, first, o.c.size.0 == 1, 1.0);
                    let words = match (more, rtl) { (0, _) => name, (1, true) => format!("{name} ועוד אחד"), (n, true) => format!("{name} ועוד {n}"), (n, _) => format!("{name} and {n} more") };
                    c.g.block(&words, if rtl { x + 12.0 } else { x + 47.0 }, y + 11.0, w - 59.0, 3, 13.5, 600, INK);
                }
                _ => c.g.block(&copies::brief(&o.c.text), x + 12.0, y + 11.0, w - 24.0, 3, 14.0, 600, ink),
            }
            c.g.text(&copies::ago(c.d.kit.time - o.c.at, rtl), if rtl { x + w - 12.0 } else { x + 12.0 }, y + 87.0, 12.5, 500, sub, if rtl { At::Right } else { At::Left }, w - 54.0);
            c.felt(x, y, w, CARD, act);
            if over || o.c.pin { let cx = if rtl { x + 20.0 } else { x + w - 20.0 }; c.round("pin", cx, y + CARD - 20.0, 26.0, pin, o.c.pin); c.felt(cx - 18.0, y + CARD - 38.0, 36.0, 36.0, pin) }
            // A picture can be drawn on.
            if over && picture { let cx = if rtl { x + 20.0 } else { x + w - 20.0 }; c.round("pencil", cx, y + 20.0, 26.0, draw, false); c.felt(cx - 18.0, y + 2.0, 36.0, 36.0, draw) }
        });
    }

    pub(super) fn sound(&mut self) {
        let (rtl, k) = (self.m.rtl, &self.d.kit);
        if !k.ready[2] && k.voices.is_empty() { return }
        // Where it goes. All of them by name if there is room, or else only the one it goes to.
        let long = |s: &Self, o: &Out| s.g.width(&o.name, 13.0, 600).min(120.0);
        let a = self.signs();
        let all: f32 = k.outs.iter().map(|o| long(self, o) + 45.0).sum::<f32>() + 6.0;
        let named = all <= self.w - a - 30.0;
        let ws: Vec<f32> = k.outs.iter().map(|o| if named || o.on { long(self, o) + 45.0 } else { 36.0 }).collect();
        let (n, all) = (ws.len(), ws.iter().sum::<f32>() + 6.0);
        if n > 0 {
            let x0 = self.far(16.0, all);
            self.piece(How::Rise, x0 + all / 2.0, 25.0, |c| {
                c.g.bar(x0, 9.0, all, 32.0, 16.0, white(0.09));
                let mut b = 3.0;
                for (i, w) in ws.into_iter().enumerate() {
                    let (o, act) = (&c.d.kit.outs[i], Act::Out(i as u8));
                    let x = if rtl { x0 + all - b - w } else { x0 + b };
                    if o.on { c.g.bar(x, 12.0, w, 26.0, 13.0, WHITE) } else if c.d.hover == Some(act) { c.g.bar(x, 12.0, w, 26.0, 13.0, white(0.08)) }
                    let ink = if o.on { hex(0x0c0d11, 1.0) } else { hex(0xc3c6cf, 1.0) };
                    c.g.icon(o.icon, if rtl { x + w - 26.0 } else { x + 10.0 }, 17.0, 16.0, ink, false);
                    if w > 40.0 { c.g.text(&o.name, if rtl { x + w - 32.0 } else { x + 32.0 }, 25.0, 13.0, 600, ink, if rtl { At::Right } else { At::Left }, 120.0); }
                    c.hit(x, 6.0, w, 38.0, act);
                    b += w;
                }
            });
        }
        if self.d.kit.voices.is_empty() { return self.none("volume-2", if rtl { "שום תוכנה לא משמיעה עכשיו" } else { "No program makes sound now" }) }
        for i in 0..self.d.kit.voices.len() { self.voice(i) }
        self.slider(Page::Sound);
    }
    fn voice(&mut self, i: usize) {
        let (y, w) = (TOP + i as f32 * ROW, self.w - 2.0 * PAD);
        self.moved(How::Rise, PAD, y, w, ROW, |c, y| {
            let (v, cy, level, quiet) = (&c.d.kit.voices[i], y + ROW / 2.0, Act::Level(i as u8), Act::Quiet(i as u8));
            let a = if v.mute { 0.4 } else { 1.0 };
            let x = c.x(PAD, 32.0);
            let keep = c.g.alpha;
            c.g.alpha = keep * a;
            match c.d.kit.signs.iter().find(|s| s.0 == v.key).and_then(|s| s.1.as_ref()) {
                Some(b) => c.g.image(b, x, cy - 16.0, 32.0, 32.0),
                None => { c.g.tile(x, cy - 16.0, 32.0, 32.0, 10.0, hex(noon::toast::colour(&v.key), 1.0)); match v.name.chars().find(|c| c.is_alphanumeric()) { Some(l) if !v.key.is_empty() => { c.g.text(&l.to_uppercase().to_string(), x + 16.0, cy, 15.0, 700, WHITE, At::Mid, 32.0); } _ => c.g.icon("bell", x + 8.0, cy - 8.0, 16.0, WHITE, false) } }
            }
            c.g.alpha = keep;
            c.start(&v.name, PAD + 44.0, cy, 14.5, 600, fade(INK, if v.mute { 0.6 } else { 1.0 }), 118.0);
            let (l, at) = (c.w - 2.0 * PAD - 44.0 - 130.0 - 92.0, PAD + 44.0 + 130.0);
            let bx = c.x(at, l);
            let t = if c.d.hover == Some(level) || c.d.down == Some(level) { 9.0 } else { 7.0 };
            let part = if v.mute { 0.0 } else { v.level.clamp(0.0, 1.0) };
            c.g.bar(bx, cy - t / 2.0, l, t, t / 2.0, white(0.2 * a));
            if part > 0.0 { c.g.bar(bx, cy - t / 2.0, (l * part).max(t), t, t / 2.0, WHITE) }
            c.end(&format!("{:.0}", part * 100.0), PAD + 46.0, cy, 14.0, 700, INK);
            let q = c.far(PAD, 34.0) + 17.0;
            if c.d.hover == Some(quiet) { c.g.dot(q, cy, 17.0, white(0.13)) }
            c.g.icon(if v.mute { "volume-x" } else { "volume-2" }, q - 8.5, cy - 8.5, 17.0, if v.mute { RED } else { INK }, false);
            c.felt(bx - 6.0, cy - 19.0, l + 12.0, 38.0, level);
            c.felt(q - 19.0, cy - 19.0, 38.0, 38.0, quiet);
        });
    }
}

/// How wide a small picture is when it is this high, and no wider than `max`.
fn wide(b: &ID2D1Bitmap1, max: f32, h: f32) -> f32 { let s = unsafe { b.GetSize() }; (h * s.width / s.height.max(1.0)).clamp(h * 0.7, max) }
