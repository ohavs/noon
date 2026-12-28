//! What the notch shows and how it moves between states. No drawing and no Windows calls here.
use crate::motion::{FLY, Spring, lerp, progress};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page { Home, Music, Focus,
    /// The calendar, what there is to do, and the weather.
    Cal, Todo, Sky,
    /// Files at hand, what was copied lately, and the sound of each program. Each is there only if it is wanted.
    Shelf, Clips, Sound,
    /// What the user wrote down.
    Notes,
    /// How long one sits in front of what, and how busy the computer is.
    Used,
    /// Cups of water, and what was spent.
    Tally,
    /// Words that go by under the camera while one talks.
    Read,
    /// The search. It is called by a shortcut and has no sign in the row.
    Find,
    /// A colour that was taken from the screen. It comes after it was taken.
    Hue,
    /// A look into a file from the shelf. Opened from there only.
    Peek }
/// All of them, in the order they have until the user makes another one.
pub const PAGES: [Page; 13] = [Page::Home, Page::Music, Page::Focus, Page::Cal, Page::Todo, Page::Sky, Page::Shelf, Page::Clips, Page::Notes, Page::Read, Page::Used, Page::Tally, Page::Sound];
/// So many of them are as large as what is on them.
pub const GROWS: usize = 9;
impl Page {
    /// Which of the pages that are as large as what is on them this is.
    pub fn tool(self) -> Option<usize> { match self { Self::Shelf => Some(0), Self::Clips => Some(1), Self::Sound => Some(2), Self::Cal => Some(3), Self::Todo => Some(4), Self::Sky => Some(5), Self::Find => Some(6), Self::Used => Some(7), Self::Tally => Some(8), _ => None } }
    /// The name it has in the settings file.
    pub fn id(self) -> &'static str { match self { Self::Home => "home", Self::Music => "music", Self::Focus => "focus", Self::Cal => "calendar", Self::Todo => "tasks", Self::Sky => "weather", Self::Used => "screen-time", Self::Tally => "water-money", Self::Shelf => "shelf", Self::Clips => "copies", Self::Sound => "sound", Self::Notes => "notes", Self::Read => "teleprompter", Self::Find => "search", Self::Hue => "colour", Self::Peek => "file" } }
}

/// What can be on the home page: one next to the other, three at most.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile { Song, Date, Next, Todo, Sky, Volume }
pub const TILES: [Tile; 6] = [Tile::Song, Tile::Date, Tile::Next, Tile::Todo, Tile::Sky, Tile::Volume];
impl Tile { pub fn id(self) -> &'static str { match self { Self::Song => "song", Self::Date => "date", Self::Next => "meeting", Self::Todo => "tasks", Self::Sky => "weather", Self::Volume => "volume" } } }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tiles { all: [Tile; 3], n: usize }
impl Default for Tiles { fn default() -> Self { Self { all: [Tile::Song, Tile::Next, Tile::Sky], n: 3 } } }
impl Tiles {
    pub fn all(&self) -> &[Tile] { &self.all[..self.n] }
    pub fn read(text: &str) -> Self { let mut s = Self { n: 0, ..Self::default() }; for t in text.split(' ').filter_map(|w| TILES.iter().find(|t| t.id() == w)) { if s.n < 3 && !s.all().contains(t) { s.all[s.n] = *t; s.n += 1 } } if s.n == 0 { Self::default() } else { s } }
    pub fn text(&self) -> String { self.all().iter().map(|t| t.id()).collect::<Vec<_>>().join(" ") }
    /// Puts one there or takes it away. A fourth one takes the place of the first, and the last one stays.
    pub fn turn(&mut self, t: Tile) {
        match self.all().iter().position(|o| *o == t) {
            Some(_) if self.n == 1 => {}
            Some(i) => { self.all[i..].rotate_left(1); self.n -= 1 }
            None => { if self.n == 3 { self.all.rotate_left(1); self.n = 2 } self.all[self.n] = t; self.n += 1 }
        }
    }
    /// Another one in the place of this one: the next that is not there yet.
    pub fn swap(&mut self, i: usize) {
        let Some(at) = self.all().get(i).and_then(|t| TILES.iter().position(|o| o == t)) else { return };
        if let Some(t) = (1..TILES.len()).map(|k| TILES[(at + k) % TILES.len()]).find(|t| !self.all().contains(t)) { self.all[i] = t }
    }
    /// How wide the home page is.
    pub fn wide(&self) -> f32 { [500.0, 560.0, 650.0][self.n.clamp(1, 3) - 1] }
    /// Where a tile begins, from the reading start, and how wide it is.
    pub fn place(&self, i: usize) -> (f32, f32) { let w = (self.wide() - 36.0 + 12.0) / self.n as f32 - 12.0; (18.0 + i as f32 * (w + 12.0), w) }
}

/// The order of the pages, and which of them are not in the row of signs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Order { pub all: [Page; 13], pub off: u16 }
impl Default for Order { fn default() -> Self { Self { all: PAGES, off: 0 } } }
impl Order {
    /// `home music -focus …`: a dash before those that are not shown. Pages that are not named come where they always were.
    pub fn read(text: &str) -> Self {
        let mut all: Vec<Page> = vec![];
        let mut off = 0;
        for w in text.split(' ') { let (hide, w) = match w.strip_prefix('-') { Some(w) => (true, w), None => (false, w) }; if let Some(p) = PAGES.iter().find(|p| p.id() == w && !all.contains(p)) { all.push(*p); if hide && *p != Page::Home { off |= 1 << *p as u16 } } }
        for (i, p) in PAGES.iter().enumerate() { if !all.contains(p) { all.insert(i.min(all.len()), *p) } }
        Self { all: all.try_into().unwrap_or(PAGES), off }
    }
    pub fn text(&self) -> String { self.all.iter().map(|p| format!("{}{}", if self.hides(*p) { "-" } else { "" }, p.id())).collect::<Vec<_>>().join(" ") }
    pub fn hides(&self, p: Page) -> bool { self.off & 1 << p as u16 != 0 }
    /// Home stays: from there one gets to all the others.
    pub fn turn(&mut self, p: Page) { if p != Page::Home { self.off ^= 1 << p as u16 } }
    /// Puts one of them in the place of another. Those between move over.
    pub fn put(&mut self, p: Page, to: usize) {
        let Some(from) = self.all.iter().position(|q| *q == p) else { return };
        let to = to.min(self.all.len() - 1);
        if from < to { self.all[from..=to].rotate_left(1) } else { self.all[to..=from].rotate_right(1) }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rest { Idle, Music, Timer }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hud { Volume, Charge, Unplugged, LowBattery, Lang, Caps, Num, Game, TimerDone, Update, Note,
    /// Screenshots that were just taken; choosing what to take; and the seconds before it.
    Shot, Pick, Count,
    /// A message of another program; a Bluetooth device; the brightness; the microphone; who uses it or the camera.
    Toast, Blue, Light, Mic, Using,
    /// A meeting that begins soon; something to do whose time has come; rain on its way.
    Meet, Mind, Wet, Eve,
    /// The user sits here for a long time already.
    Tired,
    /// Two hours without a cup of water.
    Drink,
    /// Something is being dragged here and can be let go; a colour is being taken from the screen.
    Drop, Aim }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View { Rest(Rest), Page(Page), Hud(Hud) }

impl View {
    /// Has buttons of its own: the mouse on it opens no page, and it stays as long as the mouse does.
    pub fn asks(self) -> bool { matches!(self, View::Hud(Hud::Update | Hud::Shot | Hud::Pick | Hud::Count | Hud::Toast | Hud::Light | Hud::Mic | Hud::Using | Hud::Drop | Hud::Meet | Hud::Mind | Hud::Wet | Hud::Eve | Hud::Tired | Hud::Drink)) }
}

/// Elements that fly from one view to the next instead of fading.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shared { Cover = 0, Ring = 1 }

/// A square in notch space: x from the centre line, y from the top of the body.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Sq { pub x: f32, pub y: f32, pub s: f32 }

pub struct Timer { pub total: f32, pub left: f32, pub run: bool, pub mode: u8 }

/// How long a screenshot waits for a mouse that rests on it, in seconds.
const HELD: f64 = 6.0;
/// How long the word about game mode stays, in seconds.
pub const GAME_SAYS: f64 = 2.2;

impl Timer {
    /// Returns true at the moment it reaches zero.
    pub fn tick(&mut self, dt: f32) -> bool {
        if !self.run || self.left <= 0.0 { return false }
        self.left = (self.left - dt).max(0.0);
        if self.left == 0.0 { self.run = false }
        !self.run
    }
    pub fn active(&self) -> bool { self.run || (self.left > 0.0 && self.left < self.total) }
    pub fn shown(&self) -> f32 { if self.mode == 2 { self.total - self.left } else { self.left.ceil() } }
    /// Share of the ring that is lit. A stopwatch goes round once a minute.
    pub fn part(&self) -> f32 { if self.mode == 2 { self.shown() % 60.0 / 60.0 } else if self.total > 0.0 { self.left / self.total } else { 0.0 } }
    pub fn choose(&mut self, mode: u8) {
        (self.mode, self.run) = (mode, false);
        if mode == 2 { (self.total, self.left) = (359_999.0, 359_999.0) } else { self.set(if mode == 1 { 25.0 } else { 10.0 }) }
    }
    pub fn set(&mut self, minutes: f32) { self.total = minutes.clamp(1.0, 90.0) * 60.0; self.left = self.total }
}

/// What is left of the notch while the mouse is elsewhere and nothing happens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tuck { Line, Gone, Full }
/// The line that stays: width and height.
pub const LINE: (f32, f32) = (104.0, 4.0);
/// The middle of the little drop, from the edge of the body.
pub const DROP: f32 = 20.0;

pub struct Model {
    pub w: Spring, pub h: Spring, pub r: Spring, pub e: Spring, pub y: Spring, pub b: Spring, pub o: Spring,
    pub view: View, pub born: f64, pub dir: f32, pub from_rest: bool,
    pub old: Option<(View, f64)>,
    pub fly: [Option<Sq>; 2],
    pub page: Page, pub prev_page: Option<Page>, pub rest: Rest, pub split: bool,
    pub pill: bool, pub rtl: bool, pub hidden: bool, pub calm: bool,
    pub inside: bool, pub drag: bool, pub turned: f64, last: Option<(f32, f32)>,
    pub tuck: Tuck,
    /// Opens only by a click; the mouse alone just brings it down.
    pub by_click: bool,
    /// How long moments stay, against the usual.
    pub stay: f32,
    /// How wide the island has to be for the screenshots in it.
    pub shots: f32,
    /// How large a message, a word about a device, and one about the camera are; and how much higher the music page is for its bars.
    pub toast: (f32, f32), pub blue: (f32, f32), pub using: f32, pub band: f32,
    /// What plays is shown as a cassette, and how many can play.
    pub tape: bool, pub players: usize,
    /// The little drop beside the island: somebody uses the camera or the microphone.
    pub dot: bool, pub p: Spring,
    /// The pages in the row of signs, in their order; how large those that grow are now; and whether the open one is being written in: then it stays.
    pub row: Vec<Page>, pub tiles: Tiles, pub grown: [(f32, f32); GROWS], pub held: bool,
    /// Nothing but its own buttons closes it: not a click elsewhere, not a program over the whole screen.
    pub stays: bool,
    /// Always begins at the first page.
    pub home: bool,
    /// The page to come back to, after one that was opened for a moment.
    back: Option<Page>,
    up: Option<f64>,
    /// The page that is open came by itself, and nobody touched it yet: a click elsewhere does not close it.
    pub came: bool,
    pinned: bool, open_at: Option<f64>, close_at: Option<f64>, hud_until: Option<f64>,
}

pub const LEAVE: f64 = 0.13;
const FLIGHT: f64 = 0.56;

impl Model {
    pub fn new(rtl: bool) -> Self {
        let mut m = Self {
            w: Spring::new(184.0), h: Spring::new(0.0), r: Spring::new(10.0), e: Spring::new(10.0), y: Spring::new(0.0), b: Spring::new(0.0), o: Spring::new(0.0),
            view: View::Rest(Rest::Idle), born: -9.0, dir: 0.0, from_rest: false, old: None, fly: [None; 2],
            page: Page::Home, prev_page: None, rest: Rest::Idle, split: false, pill: false, rtl, hidden: false, calm: false,
            inside: false, came: false, drag: false, turned: -9.0, last: None, tuck: Tuck::Full, by_click: false, stay: 1.0, shots: 470.0, toast: (470.0, 88.0), blue: (360.0, 82.0), using: 340.0, band: 0.0, tape: false, players: 0, dot: false, p: Spring::new(0.0), row: vec![Page::Home, Page::Music, Page::Focus], tiles: Tiles::default(), grown: [(620.0, 176.0); GROWS], held: false, stays: false, home: false, back: None, up: None, pinned: false, open_at: None, close_at: None, hud_until: None,
        };
        m.aim();
        m
    }
    pub fn size(&self, v: View) -> (f32, f32) {
        match v {
            View::Rest(Rest::Idle) => (184.0, 34.0),
            View::Rest(Rest::Music) => (236.0, 36.0),
            View::Rest(Rest::Timer) => (212.0, 36.0),
            View::Page(Page::Home) => (self.tiles.wide(), 226.0),
            View::Page(Page::Music) => { let (w, h) = if self.tape { (660.0, 268.0) } else { (if self.players > 2 { 560.0 } else { 470.0 }, 236.0) }; (w, h + self.band + if self.players > 1 { 58.0 } else { 0.0 }) }
            View::Page(Page::Focus) => (560.0, 214.0),
            View::Page(Page::Hue) => (430.0, 211.0),
            View::Page(Page::Peek) => (700.0, 346.0),
            View::Page(Page::Notes) => (640.0, 318.0),
            View::Page(Page::Read) => (620.0, 250.0),
            View::Page(p) => self.grown[p.tool().unwrap_or(0)],
            View::Hud(Hud::Volume) => (320.0, 46.0),
            View::Hud(Hud::Lang) => (200.0, 40.0),
            View::Hud(Hud::Caps | Hud::Num) => (216.0, 40.0),
            View::Hud(Hud::Game) => (236.0, 42.0),
            View::Hud(Hud::Update) => (312.0, 48.0),
            View::Hud(Hud::Note) => (280.0, 40.0),
            View::Hud(Hud::Shot) => (self.shots, 104.0),
            View::Hud(Hud::Pick) => (446.0, 60.0),
            View::Hud(Hud::Count) => (250.0, 52.0),
            View::Hud(Hud::Toast) => self.toast,
            View::Hud(Hud::Blue) => self.blue,
            View::Hud(Hud::Light) => (340.0, 50.0),
            View::Hud(Hud::Mic) => (286.0, 50.0),
            View::Hud(Hud::Using) => (self.using, 58.0),
            View::Hud(Hud::Drop) => (470.0, 132.0),
            View::Hud(Hud::Meet | Hud::Mind) => (520.0, 82.0),
            View::Hud(Hud::Wet | Hud::Eve | Hud::Tired) => (380.0, 82.0),
            View::Hud(Hud::Drink) => (430.0, 82.0),
            View::Hud(Hud::Aim) => (330.0, 54.0),
            View::Hud(_) => (268.0, 40.0),
        }
    }
    /// The pages in the row of signs. One that is open without being there comes last.
    pub fn pages(&self) -> impl Iterator<Item = Page> { let more = match self.view { View::Page(p) if !self.row.contains(&p) => Some(p), _ => None }; self.row.iter().copied().chain(more) }
    /// Which pages are in the row from now on. `gone`: those that are not there at all any more.
    pub fn offer(&mut self, row: Vec<Page>, gone: &[Page], now: f64) {
        if !row.contains(&self.page) { self.page = Page::Home }
        self.back = self.back.filter(|p| row.contains(p));
        self.row = row;
        if let View::Page(p) = self.view && gone.contains(&p) { self.close(now) }
    }
    pub fn is_open(&self) -> bool { matches!(self.view, View::Page(_)) }
    /// Out of the way: only the line, or nothing.
    pub fn low(&self) -> bool { self.tuck != Tuck::Full && matches!(self.view, View::Rest(_)) && !self.inside && self.up.is_none() }
    /// Nothing is shown and nobody is on it: it may as well be somewhere else.
    pub fn idle(&self) -> bool { matches!(self.view, View::Rest(_)) && !self.inside && self.up.is_none() && !self.drag }
    /// Comes down for a moment to show what plays.
    pub fn peek(&mut self, secs: f64, now: f64) { if !self.is_open() && !self.hidden { self.up = Some(now + secs); self.aim() } }
    /// Be where it should be, without a flight there.
    pub fn settle(&mut self) { self.aim(); for s in self.springs() { s.snap() } (self.old, self.born, self.fly) = (None, -9.0, [None; 2]) }
    /// Drawing began late: everything planned waits as long.
    pub fn delay(&mut self, by: f64) {
        self.born += by;
        if let Some(o) = &mut self.old { o.1 += by }
        for t in [&mut self.open_at, &mut self.hud_until, &mut self.up] { if let Some(t) = t { *t += by } }
    }

    /// Points every spring at where the current view wants it.
    pub fn aim(&mut self) {
        let low = self.low();
        let (w, h) = if low { LINE } else { self.size(self.view) };
        let (open, hud) = (self.is_open(), matches!(self.view, View::Hud(_)));
        self.w.tune(if open { 0.40 } else { 0.34 }, if open { 0.80 } else { 0.98 });
        self.h.tune(if open { 0.44 } else { 0.36 }, if open { 0.74 } else { 0.98 });
        self.r.tune(0.38, 1.0);
        self.e.tune(0.40, 0.9);
        self.y.tune(0.42, if low { 1.0 } else { 0.78 });
        self.b.tune(0.50, 0.72);
        self.o.tune(0.40, 1.0);
        self.w.to(w);
        self.h.to(h);
        let r = if open { 38.0 } else if hud { 30.0f32.min(h / 2.0) } else if self.pill || low { h / 2.0 } else { 14.0 };
        self.r.to(r.min(h / 2.0));
        self.y.to(if self.hidden { -h - 24.0 } else if low && self.tuck == Tuck::Gone { -h - 3.0 } else if self.pill { if low { 3.0 } else { 12.0 } } else { 0.0 });
        self.e.to(if self.pill { -self.r.t } else if open { 17.0 } else if low { 1.1 } else { 10.0 });
        self.o.to(if open || hud { 1.0 } else { 0.0 });
        self.p.tune(0.42, 0.8);
        self.p.to(if self.dot && !self.hidden && matches!(self.view, View::Rest(_)) { 1.0 } else { 0.0 });
        self.b.to(if self.split && matches!(self.view, View::Rest(_)) && !self.hidden && !low { 1.0 } else { 0.0 });
        if self.calm { for s in self.springs() { s.snap() } }
    }
    fn springs(&mut self) -> [&mut Spring; 8] {
        [&mut self.w, &mut self.h, &mut self.r, &mut self.e, &mut self.y, &mut self.b, &mut self.o, &mut self.p]
    }

    /// Where a shared element sits in a view, for the width the body has right now.
    pub fn slot(&self, v: View, what: Shared) -> Option<Sq> {
        let live = if matches!(v, View::Rest(_)) { self.w.v } else { self.size(v).0 };
        let (start, y, s) = match (v, what) {
            (View::Rest(Rest::Music), Shared::Cover) => (8.0, 6.5, 23.0),
            (View::Page(Page::Home), Shared::Cover) => (self.tiles.place(self.tiles.all().iter().position(|t| *t == Tile::Song)?).0 + 14.0, 68.0, 52.0),
            (View::Page(Page::Music), Shared::Cover) if !self.tape => (20.0, 60.5, 150.0),
            (View::Rest(Rest::Timer), Shared::Ring) => (9.0, 7.5, 21.0),
            (View::Page(Page::Focus), Shared::Ring) => (448.0, 78.5, 92.0),
            _ => return None,
        };
        let x = if self.rtl { live / 2.0 - start - s } else { -live / 2.0 + start };
        Some(Sq { x, y, s })
    }
    /// Where it is on screen now, in flight or at rest.
    pub fn shared(&self, what: Shared, now: f64) -> Option<Sq> {
        let to = self.slot(self.view, what)?;
        let Some(from) = self.fly[what as usize] else { return Some(to) };
        let k = FLY.at(progress(now, self.born, 0.0, FLIGHT));
        Some(Sq { x: lerp(from.x, to.x, k), y: lerp(from.y, to.y, k), s: lerp(from.s, to.s, k) })
    }

    pub fn show(&mut self, v: View, now: f64) {
        if v == self.view { return }
        let seen = [self.shared(Shared::Cover, now), self.shared(Shared::Ring, now)];
        self.dir = match (self.view, v) {
            (View::Page(a), View::Page(b)) => { let at = |p| self.row.iter().position(|q| *q == p).unwrap_or(99) as i32; (at(b) - at(a)).signum() as f32 * if self.rtl { -1.0 } else { 1.0 } }
            _ => 0.0,
        };
        self.from_rest = !matches!(self.view, View::Page(_));
        // Another page may be narrower than where the mouse just pressed: it gets time to come back in.
        if !self.from_rest && matches!(v, View::Page(_)) { self.turned = now }
        // Out of the line nothing was seen, so nothing leaves.
        self.old = (!self.calm && !self.low()).then_some((self.view, now));
        self.view = v;
        self.born = if self.calm { -9.0 } else { now };
        for i in 0..2 {
            self.fly[i] = if self.slot(v, if i == 0 { Shared::Cover } else { Shared::Ring }).is_some() { seen[i] } else { None };
        }
        self.prev_page = if let Some((View::Page(p), _)) = self.old { Some(p) } else { None };
        if let View::Page(p) = v { self.page = p }
        self.aim();
    }
    pub fn open(&mut self, p: Page, pin: bool, now: f64) {
        (self.pinned, self.back, self.came) = (pin, None, false);
        (self.hud_until, self.open_at, self.close_at) = (None, None, None);
        self.show(View::Page(p), now);
    }
    /// Opens one for a moment. The next time the mouse comes, the one from before is there.
    pub fn visit(&mut self, p: Page, pin: bool, now: f64) { let was = self.back.unwrap_or(self.page); self.open(p, pin, now); self.back = Some(was) }
    /// One comes by itself for a moment, unless something is there that somebody asked for or that waits for an answer.
    pub fn come(&mut self, p: Page, secs: f64, now: f64) {
        if self.came && self.view == View::Page(p) { return self.leave(now + secs) }
        if self.hidden || self.is_open() || self.view.asks() { return }
        self.visit(p, false, now);
        self.came = true;
        self.leave(now + secs);
    }
    pub fn close(&mut self, now: f64) {
        self.came = false;
        (self.hud_until, self.open_at, self.close_at) = (None, None, None);
        (self.pinned, self.held, self.stays) = (false, false, false);
        if let Some(p) = self.back.take() { self.page = p }
        if self.home { self.page = Page::Home }
        self.show(View::Rest(self.rest), now);
        self.aim();
    }
    /// A moment that comes and goes by itself. Never interrupts an open page.
    pub fn hud(&mut self, h: Hud, now: f64) {
        let small = matches!(h, Hud::Lang | Hud::Caps | Hud::Num);
        // Screenshots are asked for, so they may take the place of a page. While one is being taken nothing else talks.
        let shot = matches!(h, Hud::Shot | Hud::Pick | Hud::Count | Hud::Drop | Hud::Aim);
        if self.is_open() && !shot || self.hidden && small || matches!(self.view, View::Hud(Hud::Pick | Hud::Count | Hud::Drop | Hud::Aim)) && !shot || matches!(self.view, View::Hud(Hud::Shot | Hud::Toast | Hud::Meet | Hud::Mind | Hud::Wet | Hud::Eve | Hud::Tired | Hud::Drink)) && small { return }
        // Nor does one that the mouse is on give way to one that comes by itself.
        if self.inside && self.view.asks() && View::Hud(h) != self.view && matches!(h, Hud::Toast | Hud::Blue | Hud::Using | Hud::Meet | Hud::Mind | Hud::Wet | Hud::Eve | Hud::Tired | Hud::Drink) { return }
        if shot { (self.open_at, self.close_at, self.pinned) = (None, None, false) }
        self.hud_until = Some(now + match h { Hud::Shot if self.inside => HELD, h if self.inside && View::Hud(h).asks() && h != Hud::Update => 1e9, Hud::Toast => 6.0 * self.stay.max(1.0) as f64, Hud::Meet | Hud::Mind => 12.0 * self.stay.max(1.0) as f64, Hud::Wet | Hud::Eve | Hud::Tired | Hud::Drink => 7.0 * self.stay.max(1.0) as f64, Hud::Blue => 4.0 * self.stay.max(1.0) as f64, Hud::Using => 3.2, Hud::Mic => 2.2, Hud::Shot => 4.0 * self.stay.max(0.75) as f64, Hud::Pick | Hud::Count | Hud::Drop | Hud::Aim => 1e9, Hud::TimerDone => 6.0, Hud::Update => 9.0, Hud::Note => 3.2, Hud::Game => GAME_SAYS, Hud::Lang | Hud::Caps | Hud::Num => 1.4 * self.stay as f64, Hud::Volume => 1.7 * self.stay as f64, _ => 2.6 * self.stay as f64 });
        self.show(View::Hud(h), now);
    }
    /// Picks what the closed notch shows from what is really going on.
    pub fn activity(&mut self, music: bool, timer: bool, now: f64) {
        let (rest, split) = match (music, timer) {
            (true, t) => (Rest::Music, t),
            (false, true) => (Rest::Timer, false),
            _ => (Rest::Idle, false),
        };
        if (rest, split) == (self.rest, self.split) { return }
        (self.rest, self.split) = (rest, split);
        if matches!(self.view, View::Rest(_)) { self.show(View::Rest(rest), now) }
        self.aim();
    }

    /// Body rectangle once everything settles: left from the centre, top, width, height.
    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        // Nothing is seen, but the very edge of the screen still answers.
        if self.low() && self.tuck == Tuck::Gone && !self.hidden { return (-self.w.t / 2.0, 0.0, self.w.t, 2.0) }
        (-self.w.t / 2.0, self.y.t, self.w.t, self.h.t)
    }

    /// The drop hangs at the reading start: the running timer has the other side.
    pub fn side(&self) -> f32 { if self.rtl { 1.0 } else { -1.0 } }
    /// Where the little drop is felt, once everything settles: left from the centre, top, width, height.
    pub fn drop(&self) -> Option<(f32, f32, f32, f32)> {
        (self.dot && !self.hidden && matches!(self.view, View::Rest(_))).then(|| (self.side() * (self.w.t / 2.0 + DROP) - 12.0, 0.0, 24.0, 16.0))
    }

    pub fn pointer(&mut self, at: Option<(f32, f32)>, now: f64) {
        if self.drag { return }
        let m = if self.is_open() { 16.0 } else { 5.0 };
        let over = at.is_some_and(|(x, y)| x.abs() < self.w.t / 2.0 + m && y < self.y.t + self.h.t + m);
        // A screenshot stays for a mouse that does something there, not for one that was left on it.
        let moved = at != self.last;
        self.last = at;
        if over && moved && self.view == View::Hud(Hud::Shot) { self.hud_until = Some(now + HELD) }
        if over == self.inside { return }
        let low = self.low();
        self.inside = over;
        if over {
            (self.close_at, self.came) = (None, false);
            // This one has a button of its own: it waits for the mouse instead of opening a page.
            if self.view.asks() { if self.view != View::Hud(Hud::Shot) { self.hud_until = None } return }
            if self.is_open() { self.pinned = false; return }
            // From the line it takes a moment longer, so a mouse on its way to a window's edge opens nothing.
            self.open_at = (!self.by_click).then_some(now + if low { 0.28 } else { 0.19 });
            if let View::Rest(_) = self.view {
                self.aim();
                let (w, h) = self.size(self.view);
                self.w.tune(0.30, 0.70);
                self.h.tune(0.30, 0.60);
                self.w.to(w + 16.0);
                self.h.to(h + 5.0);
            }
        } else {
            self.open_at = None;
            if self.view.asks() { self.hud_until = match self.view { View::Hud(Hud::Pick | Hud::Count | Hud::Drop) => None, View::Hud(Hud::Using) => Some(now + 0.35), View::Hud(Hud::Light | Hud::Mic | Hud::Shot) => Some(now + 1.2), _ => Some(now + 2.5) }; return }
            if self.is_open() { if !self.pinned && !self.held && !self.stays { self.close_at = Some(now + if now - self.turned < 1.2 { 2.4 } else { 0.26 }) } } else { self.aim() }
        }
    }
    /// Opened from the keyboard, but the mouse may close it from here on.
    pub fn free(&mut self) { self.pinned = false }
    /// Closes then, unless the mouse comes to it.
    pub fn leave(&mut self, at: f64) { if !self.inside { self.close_at = Some(at) } }
    pub fn click_outside(&mut self, now: f64) { if self.is_open() && !self.drag { self.inside = false; self.close(now) } }

    /// Moves everything on. Returns true while something is still moving.
    pub fn tick(&mut self, now: f64, dt: f32) -> bool {
        if self.open_at.is_some_and(|t| now >= t) { self.open(self.page, false, now) }
        // Somebody writes there again: it stays after all.
        if self.close_at.is_some_and(|t| now >= t) { self.close_at = None; if !self.held && !self.stays { self.close(now) } }
        if self.hud_until.is_some_and(|t| now >= t) { self.close(now) }
        if self.up.is_some_and(|t| now >= t) { self.up = None; self.aim() }
        let mut moving = false;
        for s in self.springs() {
            s.step(dt);
            if s.rest(0.03) { s.snap() } else { moving = true }
        }
        if self.old.is_some_and(|o| now - o.1 > LEAVE) { self.old = None }
        moving || self.old.is_some() || now - self.born < 1.0
    }
    /// Whether there is anything to draw, asked without moving anything.
    pub fn moving(&self, now: f64) -> bool {
        [&self.w, &self.h, &self.r, &self.e, &self.y, &self.b, &self.o, &self.p].iter().any(|s| !s.rest(0.03)) || self.old.is_some() || now - self.born < 1.0
    }
    /// The next moment something happens by itself, so the app can sleep until then.
    pub fn next(&self) -> Option<f64> {
        [self.open_at, self.close_at, self.hud_until, self.up].into_iter().flatten().reduce(f64::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(m: &mut Model, t: &mut f64, secs: f64) {
        let end = *t + secs;
        while *t < end { *t += 1.0 / 120.0; m.tick(*t, 1.0 / 120.0); }
    }
    #[test]
    fn hover_opens_after_intent_and_closes_after_grace() {
        let (mut m, mut t) = (Model::new(true), 10.0);
        m.pointer(Some((0.0, 10.0)), t);
        run(&mut m, &mut t, 0.1);
        assert!(!m.is_open(), "a quick pass must not open it");
        run(&mut m, &mut t, 0.2);
        assert!(m.is_open());
        m.pointer(None, t);
        run(&mut m, &mut t, 0.1);
        assert!(m.is_open(), "a short slip keeps it open");
        run(&mut m, &mut t, 1.5);
        assert!(!m.is_open() && m.w.v == 184.0);
    }
    #[test]
    fn a_narrower_page_waits_for_the_mouse() {
        let (mut m, mut t) = (Model::new(true), 10.0);
        m.pointer(Some((240.0, 10.0)), t);
        m.pointer(Some((0.0, 10.0)), t);
        run(&mut m, &mut t, 0.4);
        m.open(Page::Music, false, t);
        m.pointer(None, t);
        run(&mut m, &mut t, 1.5);
        assert!(m.is_open(), "the press was on its edge, which moved in");
        m.pointer(Some((200.0, 10.0)), t);
        run(&mut m, &mut t, 2.0);
        assert!(m.is_open());
        m.pointer(None, t);
        run(&mut m, &mut t, 0.5);
        assert!(!m.is_open(), "from then on it leaves as always");
    }
    #[test]
    fn a_message_waits_for_the_mouse_and_gives_way_to_nothing_small() {
        let (mut m, mut t) = (Model::new(true), 10.0);
        m.tuck = Tuck::Line;
        m.hud(Hud::Toast, t);
        run(&mut m, &mut t, 1.0);
        m.hud(Hud::Caps, t);
        assert_eq!(m.view, View::Hud(Hud::Toast));
        m.pointer(Some((0.0, 20.0)), t);
        run(&mut m, &mut t, 20.0);
        assert_eq!(m.view, View::Hud(Hud::Toast), "stays under the mouse and opens nothing");
        m.hud(Hud::Blue, t);
        assert_eq!(m.view, View::Hud(Hud::Toast));
        m.hud(Hud::Volume, t);
        assert_eq!(m.view, View::Hud(Hud::Volume), "what the user does comes first");
        m.hud(Hud::Toast, t);
        m.pointer(None, t);
        run(&mut m, &mut t, 3.5);
        assert!(m.low());
    }
    #[test]
    fn the_drop_stays_beside_the_line() {
        let (mut m, mut t) = (Model::new(true), 10.0);
        (m.tuck, m.dot) = (Tuck::Line, true);
        m.aim();
        run(&mut m, &mut t, 2.0);
        assert_eq!((m.p.v, m.drop().unwrap().0), (1.0, 60.0));
        assert!(!m.moving(t) && m.next().is_none(), "nothing to do while it rests");
        m.hud(Hud::Using, t);
        assert!(m.drop().is_none());
        m.hidden = true;
        assert!(m.drop().is_none());
    }
    #[test]
    fn rests_as_a_line_and_comes_back_for_the_mouse() {
        let (mut m, mut t) = (Model::new(true), 10.0);
        m.tuck = Tuck::Line;
        m.aim();
        run(&mut m, &mut t, 2.0);
        assert_eq!((m.w.v, m.h.v), LINE);
        assert!(m.low() && !m.moving(t) && m.next().is_none(), "nothing to do while it rests");
        m.pointer(Some((0.0, 2.0)), t);
        run(&mut m, &mut t, 0.22);
        assert!(m.h.v > 20.0 && !m.is_open(), "comes down first");
        run(&mut m, &mut t, 0.2);
        assert!(m.is_open());
        m.pointer(None, t);
        run(&mut m, &mut t, 2.0);
        assert_eq!((m.w.v, m.h.v), LINE);
        // A moment shows itself and leaves nothing behind.
        m.hud(Hud::Volume, t);
        run(&mut m, &mut t, 1.0);
        assert!(m.h.v > 40.0);
        run(&mut m, &mut t, 3.0);
        assert!(m.low() && m.h.v == LINE.1);
        m.activity(true, false, t);
        m.peek(3.0, t);
        run(&mut m, &mut t, 1.0);
        assert_eq!((m.w.v, m.h.v), m.size(View::Rest(Rest::Music)));
        run(&mut m, &mut t, 4.0);
        assert!(m.low() && !m.moving(t));
    }
    #[test]
    fn a_new_song_brings_its_page_for_a_moment() {
        let (mut m, mut t) = (Model::new(true), 10.0);
        m.activity(true, false, t);
        m.come(Page::Music, 3.8, t);
        assert!(m.view == View::Page(Page::Music) && m.came);
        run(&mut m, &mut t, 3.0);
        // The next one while it is there: it stays as long again.
        m.come(Page::Music, 3.8, t);
        run(&mut m, &mut t, 3.0);
        assert!(m.is_open());
        run(&mut m, &mut t, 1.5);
        assert!(!m.is_open() && !m.came && m.page == Page::Home, "it goes, and the mouse finds the page from before");
        // The mouse comes to it: it is like any other page.
        m.come(Page::Music, 3.8, t);
        m.pointer(Some((0.0, 20.0)), t);
        run(&mut m, &mut t, 6.0);
        assert!(m.is_open() && !m.came);
        m.pointer(None, t);
        run(&mut m, &mut t, 3.0);
        assert!(!m.is_open());
        // Another page is open, or something waits for an answer: neither is taken away.
        m.open(Page::Cal, true, t);
        m.come(Page::Music, 3.8, t);
        assert_eq!(m.view, View::Page(Page::Cal));
        m.close(t);
        m.hud(Hud::Shot, t);
        m.come(Page::Music, 3.8, t);
        assert_eq!(m.view, View::Hud(Hud::Shot));
    }
    #[test]
    fn hides_completely_but_the_edge_still_answers() {
        for pill in [false, true] {
            let (mut m, mut t) = (Model::new(true), 0.0);
            (m.tuck, m.pill) = (Tuck::Gone, pill);
            m.aim();
            run(&mut m, &mut t, 2.0);
            assert!(m.y.v + m.h.v < 0.0);
            let (_, y, w, h) = m.bounds();
            assert!(y == 0.0 && h > 0.0 && w > 0.0);
            m.pointer(Some((0.0, 1.0)), t);
            run(&mut m, &mut t, 1.0);
            assert!(m.is_open());
        }
    }
    #[test]
    fn by_click_the_mouse_only_brings_it_down() {
        let (mut m, mut t) = (Model::new(true), 0.0);
        (m.tuck, m.by_click) = (Tuck::Line, true);
        m.aim();
        m.pointer(Some((0.0, 2.0)), t);
        run(&mut m, &mut t, 5.0);
        assert!(!m.is_open() && m.h.v > 30.0);
    }
    #[test]
    fn an_update_waits_under_the_mouse_and_then_leaves() {
        let (mut m, mut t) = (Model::new(true), 0.0);
        m.hud(Hud::Update, t);
        run(&mut m, &mut t, 1.0);
        m.pointer(Some((0.0, 10.0)), t);
        run(&mut m, &mut t, 20.0);
        assert_eq!(m.view, View::Hud(Hud::Update));
        m.pointer(None, t);
        run(&mut m, &mut t, 4.0);
        assert_eq!(m.view, View::Rest(Rest::Idle));
    }
    #[test]
    fn a_screenshot_waits_under_the_mouse_and_comes_over_a_page() {
        let (mut m, mut t) = (Model::new(true), 0.0);
        m.open(Page::Home, true, t);
        run(&mut m, &mut t, 1.0);
        m.hud(Hud::Shot, t);
        run(&mut m, &mut t, 1.0);
        assert_eq!((m.view, m.h.v), (View::Hud(Hud::Shot), 104.0));
        m.hud(Hud::Lang, t);
        assert_eq!(m.view, View::Hud(Hud::Shot), "a word about the keyboard does not push it away");
        for i in 0..8 { m.pointer(Some((i as f32, 40.0)), t); run(&mut m, &mut t, 4.0) }
        assert_eq!(m.view, View::Hud(Hud::Shot));
        // Another one is taken meanwhile: still under the mouse.
        m.hud(Hud::Shot, t);
        run(&mut m, &mut t, 5.0);
        assert_eq!(m.view, View::Hud(Hud::Shot));
        m.pointer(None, t);
        run(&mut m, &mut t, 2.0);
        assert_eq!(m.view, View::Rest(Rest::Idle));
        m.hud(Hud::Shot, t);
        run(&mut m, &mut t, 5.0);
        assert_eq!(m.view, View::Rest(Rest::Idle), "it leaves by itself, and soon");
        // A mouse that was only left there does not keep it.
        m.hud(Hud::Shot, t);
        m.pointer(Some((3.0, 40.0)), t);
        for _ in 0..8 { m.pointer(Some((3.0, 40.0)), t); run(&mut m, &mut t, 1.0) }
        assert_eq!(m.view, View::Rest(Rest::Idle));
    }
    #[test]
    fn while_choosing_nothing_else_talks() {
        let (mut m, mut t) = (Model::new(true), 0.0);
        m.hud(Hud::Pick, t);
        for h in [Hud::Volume, Hud::Lang, Hud::Update] { m.hud(h, t) }
        run(&mut m, &mut t, 60.0);
        m.pointer(Some((0.0, 10.0)), t);
        run(&mut m, &mut t, 5.0);
        m.pointer(None, t);
        run(&mut m, &mut t, 60.0);
        assert_eq!(m.view, View::Hud(Hud::Pick));
        m.hud(Hud::Shot, t);
        assert_eq!(m.view, View::Hud(Hud::Shot));
    }
    #[test]
    fn passing_over_does_nothing() {
        let (mut m, mut t) = (Model::new(true), 0.0);
        m.pointer(Some((0.0, 10.0)), t);
        run(&mut m, &mut t, 0.12);
        m.pointer(None, t);
        run(&mut m, &mut t, 1.0);
        assert_eq!(m.view, View::Rest(Rest::Idle));
    }
    #[test]
    fn moments_leave_by_themselves_and_respect_an_open_page() {
        let (mut m, mut t) = (Model::new(true), 0.0);
        m.hud(Hud::Volume, t);
        run(&mut m, &mut t, 1.0);
        m.hud(Hud::Volume, t);
        run(&mut m, &mut t, 1.2);
        assert_eq!(m.view, View::Hud(Hud::Volume), "a second change extends it");
        run(&mut m, &mut t, 1.5);
        assert_eq!(m.view, View::Rest(Rest::Idle));
        m.open(Page::Music, true, t);
        m.hud(Hud::Lang, t);
        assert!(m.is_open());
    }
    #[test]
    fn cover_flies_from_where_it_is_even_mid_flight() {
        let (mut m, mut t) = (Model::new(true), 5.0);
        m.activity(true, false, t);
        run(&mut m, &mut t, 1.0);
        let a = m.shared(Shared::Cover, t).unwrap();
        m.open(Page::Music, true, t);
        assert_eq!(m.shared(Shared::Cover, t).unwrap(), a);
        run(&mut m, &mut t, 0.12);
        let b = m.shared(Shared::Cover, t).unwrap();
        assert!(b.s > a.s && b.s < 150.0);
        m.close(t);
        assert!((m.shared(Shared::Cover, t).unwrap().s - b.s).abs() < 0.01, "no jump on reversal");
    }
    #[test]
    fn hebrew_and_english_mirror() {
        let (h, e) = (Model::new(true), Model::new(false));
        for v in [View::Page(Page::Home), View::Page(Page::Music)] {
            let (a, b) = (h.slot(v, Shared::Cover).unwrap(), e.slot(v, Shared::Cover).unwrap());
            assert!((a.x + a.s + b.x).abs() < 0.001);
        }
    }
    #[test]
    fn sleeps_when_nothing_happens() {
        let (mut m, mut t) = (Model::new(true), 0.0);
        run(&mut m, &mut t, 3.0);
        assert!(!m.tick(t, 0.01) && m.next().is_none());
    }
    #[test]
    fn every_change_asks_to_be_drawn() {
        let mut t = 5.0;
        for f in [|m: &mut Model, t| m.open(Page::Home, true, t), |m: &mut Model, t| m.hud(Hud::Lang, t), |m: &mut Model, t| m.activity(true, false, t), |m: &mut Model, _| { m.hidden = true; m.aim() }] {
            let mut m = Model::new(true);
            run(&mut m, &mut t, 3.0);
            assert!(!m.moving(t));
            f(&mut m, t);
            assert!(m.moving(t));
        }
    }
    #[test]
    fn timer_counts_and_reports_once() {
        let mut t = Timer { total: 2.0, left: 2.0, run: true, mode: 0 };
        assert!(!t.tick(1.5) && t.tick(1.0) && !t.tick(1.0));
    }
    #[test]
    fn a_page_opened_for_a_moment_leaves_the_one_before() {
        let (mut m, mut t) = (Model::new(true), 0.0);
        run(&mut m, &mut t, 1.0);
        m.offer(vec![Page::Home, Page::Music, Page::Focus, Page::Shelf, Page::Sound], &[Page::Clips], t);
        m.open(Page::Music, false, t);
        m.close(t);
        m.visit(Page::Shelf, true, t);
        m.visit(Page::Shelf, true, t);
        assert_eq!(m.view, View::Page(Page::Shelf));
        m.close(t);
        assert_eq!(m.page, Page::Music);
        // Chosen by hand it is the one to come back to.
        m.open(Page::Shelf, false, t);
        m.close(t);
        assert_eq!(m.page, Page::Shelf);
        m.open(Page::Shelf, false, t);
        m.offer(vec![Page::Music, Page::Home], &[Page::Shelf], t);
        assert_eq!((m.page, m.is_open()), (Page::Home, false));
        // One that is not in the row can still be opened, and has its sign there meanwhile.
        m.visit(Page::Cal, true, t);
        assert_eq!(m.pages().collect::<Vec<_>>(), [Page::Music, Page::Home, Page::Cal]);
        m.close(t);
        assert_eq!((m.page, m.pages().count()), (Page::Home, 2));
        // The way they move follows the row.
        m.open(Page::Music, true, t);
        m.open(Page::Home, true, t);
        assert_eq!(m.dir, -1.0);
    }
    #[test]
    fn tiles_of_the_home_page() {
        let mut t = Tiles::default();
        assert_eq!((Tiles::read(&t.text()), t.text().as_str()), (t, "song meeting weather"));
        t.turn(Tile::Volume);
        assert_eq!(t.text(), "meeting weather volume");
        t.turn(Tile::Sky);
        t.turn(Tile::Next);
        t.turn(Tile::Volume);
        assert_eq!((t.text().as_str(), t.wide()), ("volume", 500.0));
        for n in ["song", "song date", "song date tasks"] { let t = Tiles::read(n); let (a, w) = t.place(t.all().len() - 1); assert!((a + w + 18.0 - t.wide()).abs() < 0.01) }
        assert_eq!((Tiles::read("x"), Tiles::read("song song tasks date volume").text().as_str()), (Tiles::default(), "song tasks date"));
    }
    #[test]
    fn the_order_is_kept_as_it_was_made() {
        let mut o = Order::default();
        assert_eq!(Order::read(&o.text()), o);
        o.put(Page::Sound, 1);
        o.turn(Page::Focus);
        o.turn(Page::Home);
        assert_eq!(o.text(), "home sound music -focus calendar tasks weather shelf copies notes teleprompter screen-time water-money");
        o.put(Page::Home, 99);
        assert_eq!((Order::read(&o.text()), o.all[12], o.all[0]), (o, Page::Home, Page::Sound));
        // What an older version wrote, or somebody by hand.
        assert_eq!(Order::read("music home rubbish music -home").text(), "music home focus calendar tasks weather shelf copies notes teleprompter screen-time water-money sound");
        assert_eq!(Order::read("").all, PAGES);
    }
    #[test]
    fn written_in_it_stays_and_a_drag_is_not_disturbed() {
        let (mut m, mut t) = (Model::new(true), 0.0);
        m.open(Page::Clips, false, t);
        run(&mut m, &mut t, 1.0);
        m.pointer(Some((0.0, 20.0)), t);
        m.held = true;
        m.pointer(None, t);
        run(&mut m, &mut t, 3.0);
        assert!(m.is_open());
        m.close(t);
        assert!(!m.held);
        // The teleprompter: neither leaving nor a planned end closes it while it goes.
        m.open(Page::Read, false, 100.0);
        m.stays = true;
        m.leave(100.5);
        m.tick(101.0, 0.01);
        assert!(m.is_open());
        m.stays = false;
        m.leave(101.5);
        m.tick(102.0, 0.01);
        assert!(!m.is_open());
        m.hud(Hud::Drop, t);
        for h in [Hud::Volume, Hud::Toast, Hud::Caps, Hud::Charge] { m.hud(h, t); }
        run(&mut m, &mut t, 9.0);
        assert_eq!(m.view, View::Hud(Hud::Drop));
    }
}
