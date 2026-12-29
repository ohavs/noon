//! Paints the notch. Every number here comes from the approved prototype, measured in its own units (1 unit = 1 pixel at 100%).
use crate::gfx::*;
use noon::model::*;
use noon::motion::*;
use noon::shape;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

pub mod ask;
pub mod day;
pub mod deck;
pub mod kit;
pub mod note;
pub mod peek;
pub mod read;
pub mod tally;
pub mod used;

pub const W: f32 = 920.0;
pub const H: f32 = 400.0;
pub const TIMER: Rgba = hex(0xff7f5c, 1.0);
const GREEN: Rgba = hex(0x5fd08a, 1.0);
const RED: Rgba = hex(0xff6b57, 1.0);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act { Go(Page), Play, Next, Prev, Seek, Timer, Mode(u8), Ruler, Update,
    /// Back to the screenshots at hand; one of them; and what can be done with the last.
    Shots, Shot(u8), Edit, Keep, Clear, Way(u8), Cancel,
    /// A message: open its program, copy its code, or send it away. The brightness, and the microphone.
    Open, Code, Shut, Slide, Mic,
    /// A file on the shelf, away with it, all of them together, and away with all.
    File(u8), Rid(u8), All, Clean,
    /// Something copied: put it where the user writes, pin it; which kind to show, and the words to look for.
    Paste(u8), Pin(u8), Retouch(u8), Of(u8), Find,
    /// How loud a program is, silence it, and where all sound goes.
    Level(u8), Quiet(u8), Out(u8),
    /// A page, by what the first one shows of it; the way to connect what it needs.
    Tile(Page), Connect(Page),
    /// Another month, a day, and the other way to see them; a line of the open page; a meeting to go to, there or as it is said.
    Month(i8), Day(i32), Week, Row(u8), Join(u16), Attend,
    /// To write something to do, do it, and take it away; and what a reminder is answered with.
    Write, Check(u8), Erase(u8), Did, Wait,
    /// The line of the search, one of what was found, and one of the programs that are used most.
    Ask, Take(u8), Used(u8),
    /// Another colour from the screen, one way to write the last one, and one of those before it.
    Rest, Aim, Copy(u8), Back(u8),
    /// A new note from anywhere. On the page: the paper, the mouse going over it while it is pressed, another note, a clean one, away with it, back with it, its colour.
    Jot, Paper, Trace, Leaf(u8), Fresh, Bin, Undo, Stain(u8),
    /// A look into a file: what the side is about, what it shall become and how good, do that or stop it. Open it in its program; play it, or another time of it, by its picture or its line; another page.
    /// Another one of those that play.
    Player(u8),
    /// The load of the computer, or the time in front of the screen; an hour of the day; and one of the last seconds of what is measured.
    Usage(bool), Hour(u8), Gauge(u8, u8),
    /// One cup more or less, or one when it was asked for; writing down what was spent, taking the last of it back, and moving it to another kind.
    Cup(bool), Drunk, Spend, Unspend, Kind(u8),
    /// The teleprompter with the note that lies open. There: go or stop, from the start, how fast, how large, and other words from what was copied.
    Aloud, Read, Again, Fast, Big, Fill,
    Phone, Side(u8), Form(u8), Good, Make, Halt, Launch, Roll, Spot, Track, Sheet(i8) }
#[derive(Clone, Copy)]
pub struct Hit { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub act: Act }

pub struct Media { pub by: String, pub title: String, pub artist: String, pub pos: f32, pub dur: f32, pub playing: bool, pub art: Option<ID2D1Bitmap1>, pub tint: Rgba }

pub struct Data {
    pub clock: String, pub date: String, pub weekday: String, pub day: String, pub month: String, pub hebrew: String,
    pub battery: Option<(u8, bool)>, pub volume: f32, pub shown_volume: Spring, pub muted: bool,
    pub lang: (String, String), pub caps: bool, pub num: bool, pub game: bool,
    pub media: Option<Media>, pub timer: Timer, pub odo: [Spring; 4],
    pub eq: [f32; 5],
    /// The newer version that waits, and the words of a passing note.
    pub update: Option<String>, pub note: (&'static str, String),
    /// Screenshots at hand, the way to choose the next one, the seconds before it, and whether the last was copied and saved.
    pub shots: Vec<crate::snap::Shot>, pub way: u8, pub count: f32, pub done: (bool, bool),
    /// The bars of what plays, low tones first, and how they look: bars, a wave, dots, or none.
    pub bars: [f32; crate::listen::BARS], pub look: u8,
    /// Messages of other programs: the ones on show, the picture of the last, its code, whether that was copied, and whether only the program is told.
    pub pile: noon::toast::Pile, pub sign: Option<(crate::gfx::Pixels, Option<ID2D1Bitmap1>)>, pub code: Option<String>, pub copied: bool, pub veil: bool,
    /// The device that came or went, the brightness, whether the microphone is silenced, and who uses it or the camera.
    pub blue: Option<crate::ears::Blue>, pub around: Vec<crate::ears::Near>, pub light: Spring,
    /// The wheel turns something while a page is open: whether that is the brightness, since when, and when it moved last.
    pub turned: Option<(bool, f64, f64)>,
    pub hushed: bool, pub uses: Vec<noon::gear::Use>, pub sample: bool,
    /// Everything that can play, when there is more than one, which of them is shown, and whether that is shown as a cassette.
    pub bands: Vec<deck::Band>, pub who: usize, pub tape: bool,
    /// The pages that can be left out.
    pub kit: kit::Kit,
    pub hot: Hot,
    pub hover: Option<Act>, pub down: Option<Act>,
}
/// What stands out in the island: orange, or the colour of the wallpaper. Then the words on a faint ground of it, and the dots on it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hot { pub sun: Rgba, pub pale: Rgba, pub deep: Rgba, pub own: bool }
impl Default for Hot { fn default() -> Self { Self { sun: hex(0xff9a62, 1.0), pale: hex(0xffc09b, 1.0), deep: hex(0xe06a2c, 1.0), own: false } } }
impl Hot { pub fn of(t: &noon::tone::Tone) -> Self { let c = |[r, g, b]: [f32; 3]| [r, g, b, 1.0]; Self { sun: c(t.at(0.8, 1.0, 0.055)), pale: c(t.at(0.89, 1.0, 0.0)), deep: c(t.at(0.55, 1.0, 0.055)), own: true } }
    /// What a tile or a chosen page lies on.
    pub fn ground(&self, a: f32) -> Rgba { if self.own { let s = self.sun; [0.5 + s[0] * 0.5, 0.5 + s[1] * 0.5, 0.5 + s[2] * 0.5, a * 1.3] } else { white(a) } }
}
/// Green for the camera, orange for the microphone alone.
pub fn lamp(uses: &[noon::gear::Use]) -> Rgba { if uses.iter().any(|u| u.cam) { GREEN } else { hex(0xffa042, 1.0) } }

impl Data {
    /// What the resting line tells: how much of the timer is left, or how far the song is.
    pub fn line(&self) -> Option<(f32, Rgba)> {
        if self.timer.active() { return Some((self.timer.part(), TIMER)) }
        self.media.as_ref().filter(|m| m.playing && m.dur > 0.0).map(|m| (m.pos / m.dur, m.tint))
    }
    pub fn tint(&self, v: View) -> Rgba {
        match v {
            View::Page(Page::Focus) | View::Rest(Rest::Timer) | View::Hud(Hud::TimerDone) => TIMER,
            View::Hud(Hud::LowBattery) => RED,
            View::Hud(Hud::Light) => hex(0xffd38a, 1.0),
            View::Page(Page::Cal) | View::Hud(Hud::Meet) => self.hot.sun,
            View::Hud(Hud::Mind) => hex(0xffd56b, 1.0),
            View::Hud(Hud::Wet) | View::Page(Page::Sky) => hex(0x8fc3ff, 1.0),
            View::Page(Page::Todo) => GREEN,
            View::Page(Page::Used) => hex(0x6aa8ff, 1.0),
            View::Page(Page::Tally) => if self.kit.tally.has.0 { hex(0x4aa3f0, 1.0) } else { GREEN },
            View::Hud(Hud::Drink) => hex(0x4aa3f0, 1.0),
            View::Hud(Hud::Tired) => hex(0xffd38a, 1.0),
            View::Page(Page::Notes) => hex(0xffe9a8, 1.0),
            View::Page(Page::Read) => hex(0x8f7bff, 1.0),
            View::Hud(Hud::Drop) | View::Page(Page::Shelf | Page::Clips | Page::Peek) => if self.hot.own { self.hot.sun } else { hex(0x8fb4ff, 1.0) },
            View::Hud(_) => GREEN,
            _ => self.media.as_ref().map_or(if self.hot.own { self.hot.sun } else { hex(0x8fb4ff, 1.0) }, |m| m.tint),
        }
    }
}
pub fn mmss(s: f32) -> String { let s = s.max(0.0) as u32; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }

struct Ctx<'a> { g: &'a mut Gfx, m: &'a Model, d: &'a Data, v: View, now: f64, w: f32, out: Option<f32>, i: usize, hits: Option<&'a mut Vec<Hit>>, ox: f32, oy: f32 }
#[derive(PartialEq, Clone, Copy)]
enum How { Rise, Pop, Glow }

impl Ctx<'_> {
    /// Left edge of something `w` wide that begins `a` from the reading start.
    fn x(&self, a: f32, w: f32) -> f32 { if self.m.rtl { self.w - a - w } else { a } }
    fn start(&self, s: &str, a: f32, cy: f32, size: f32, weight: u32, c: Rgba, max: f32) -> f32 { self.g.text(s, self.x(a, 0.0), cy, size, weight, c, if self.m.rtl { At::Right } else { At::Left }, max) }
    fn end(&self, s: &str, a: f32, cy: f32, size: f32, weight: u32, c: Rgba) -> f32 { self.g.text(s, if self.m.rtl { a } else { self.w - a }, cy, size, weight, c, if self.m.rtl { At::Left } else { At::Right }, 600.0) }
    fn hit(&mut self, x: f32, y: f32, w: f32, h: f32, act: Act) { let (ox, oy) = (self.ox, self.oy); if let Some(l) = &mut self.hits { l.push(Hit { x: x + ox, y: y + oy, w, h, act }) } }
    /// One piece of a view, with its own place in the entrance.
    fn piece(&mut self, how: How, cx: f32, cy: f32, f: impl FnOnce(&mut Self)) {
        let i = self.i;
        self.i += 1;
        let (alpha, xf, blur) = if self.out.is_some() { (1.0, shift(0.0, 0.0), 0.0) } else {
            let live = matches!(self.v, View::Rest(_));
            let delay = if how == How::Glow { 0.24 } else { (if self.m.dir != 0.0 { 0.02 } else if live { 0.11 } else { 0.06 }) + i as f64 * 0.026 };
            let p = progress(self.now, self.m.born, delay, if how == How::Pop { 0.76 } else if how == How::Glow { 0.7 } else { 0.54 });
            let k = if how == How::Pop { POP } else { SOFT }.at(p);
            match how {
                How::Glow => (p * (2.0 - p), shift(0.0, 0.0), 0.0),
                How::Pop => (k.min(1.0), rotate_at(-18.0 * (1.0 - k), cx, cy) * scale_at(lerp(0.3, 1.0, k), cx, cy), 9.0 * (1.0 - k).max(0.0)),
                How::Rise => {
                    let dx = self.m.dir * 26.0;
                    let dy = if self.m.dir != 0.0 || live { 0.0 } else { 12.0 };
                    (k.min(1.0), scale_at(lerp(if live { 0.9 } else { 0.96 }, 1.0, k), cx, cy) * shift(dx * (1.0 - k), dy * (1.0 - k)), 9.0 * (1.0 - k).max(0.0))
                }
            }
        };
        if alpha <= 0.004 { return }
        let blur = if self.m.calm { 0.0 } else { blur };
        // Hand the context over to the closure while the drawing layer has its transform set.
        let g: *mut Gfx = self.g;
        // SAFETY: `piece` only sets alpha, transform and target around the call; the closure draws through the same Gfx.
        unsafe { (*g).piece(alpha, xf, blur, |_| f(self)) }
    }
    fn button(&mut self, name: &'static str, cx: f32, cy: f32, area: f32, size: f32, act: Act) {
        if self.d.hover == Some(act) { self.g.dot(cx, cy, area / 2.0, white(0.12)) }
        let k = if self.d.down == Some(act) { 0.86 } else { 1.0 };
        self.g.icon(name, cx - size * k / 2.0, cy - size * k / 2.0, size * k, WHITE, true);
        self.hit(cx - area / 2.0, cy - area / 2.0, area, area, act);
    }
    fn cover(&mut self, s: Sq) {
        let (x, y) = (s.x + self.w / 2.0, s.y);
        match self.d.media.as_ref().and_then(|m| m.art.clone()) {
            Some(b) => self.g.picture(&b, x, y, s.s, s.s * 0.22),
            None => {
                self.g.tile(x, y, s.s, s.s, s.s * 0.22, hex(0x232732, 1.0));
                self.g.icon("music", x + s.s * 0.3, y + s.s * 0.3, s.s * 0.4, white(0.55), false);
            }
        }
    }
    fn halo(&mut self, s: Sq) {
        let (x, y, t) = (s.x + self.w / 2.0 + s.s / 2.0, s.y + s.s / 2.0 + 6.0, self.d.tint(self.v));
        self.piece(How::Glow, x, y, |c| c.g.glow(x, y, s.s * 0.92, s.s * 0.92, fade(t, 0.62)));
    }
    /// Where the bars of the open page are: their top and height.
    fn band(&self) -> Option<(f32, f32)> {
        let n = self.d.bands.len() > 1;
        let base = self.m.size(self.v).1 - if n { deck::ROW } else { 0.0 };
        (self.m.band > 0.0 && self.d.media.is_some()).then_some((base - self.m.band - 14.0, self.m.band + if n { -8.0 } else { 14.0 }))
    }
    fn sounds(&mut self) {
        let Some((y, h)) = self.band() else { return };
        // A line that is loud goes over its band.
        let more = if self.d.look == 1 { h * 0.32 + 3.0 } else { 0.0 };
        self.g.beneath_all(18.0, y - more, self.w - 36.0, h + more + 14.0);
        self.bars(20.0, y, self.w - 40.0, h, false);
    }
    /// Where the line of the song is on the open page: left, top and width.
    fn song_at(&self) -> (f32, f32, f32) {
        let (a, y, end) = if self.d.tape { (deck::PAST, deck::TOP + 72.0, 22.0) } else { (188.0, 123.0, 20.0) };
        let w = self.w - a - end;
        (self.x(a, w), y, w)
    }
    /// Only what moves by itself, over what stands still and was kept.
    fn movers(&mut self) {
        match self.v {
            View::Page(Page::Music) => {
                self.sounds();
                self.g.lay();
                self.small_bars();
                let (x, y, w) = self.song_at();
                self.progress(x, y, w);
                if self.turns() { self.hubs(self.x(deck::SIDE, noon::players::TAPE.0), deck::TOP) }
            }
            View::Page(Page::Read) => self.words(),
            _ => {}
        }
    }
    /// Playing: a moving wave. Paused: it settles into a straight line.
    fn progress(&mut self, x: f32, y: f32, w: f32) {
        let Some(m) = self.d.media.as_ref() else { return };
        self.g.beneath(x - 3.0, y, w + 6.0, 18.0);
        let f = if m.dur > 0.0 { (m.pos / m.dur).clamp(0.0, 1.0) } else { 0.0 };
        let (px, cy, t) = (x + w * f, y + 9.0, m.tint);
        self.g.bar(px, cy - 1.5, w * (1.0 - f), 3.0, 1.5, white(0.2));
        if f > 0.004 {
            let phase = if m.playing { (self.now * 24.0 / 1.15).rem_euclid(24.0) as f32 } else { 0.0 };
            let amp = if m.playing { 2.5 } else { 0.0 };
            let mut path = Vec::new();
            let mut a = 0.0;
            while a <= px - x {
                let p = (x + a, cy - amp * ((a + phase) / 24.0 * std::f32::consts::TAU).sin());
                path.push(if path.is_empty() { shape::Seg::M(p) } else { shape::Seg::L(p) });
                a += 1.5;
            }
            if path.len() > 1 { self.g.stroke(&path, t, 3.0) }
        }
        self.g.bar(px - 2.0, y + 2.0, 4.0, 14.0, 2.0, WHITE);
        self.hit(x - 4.0, y - 4.0, w + 8.0, 26.0, Act::Seek);
    }
    fn transport(&mut self, cx: f32, cy: f32, big: bool) {
        let (gap, a, p) = if big { (52.0, (36.0, 19.0), (42.0, 25.0)) } else { (40.0, (30.0, 16.0), (30.0, 19.0)) };
        let on = self.d.media.as_ref().is_some_and(|m| m.playing);
        self.button("skip-back", cx - gap, cy, a.0, a.1, Act::Prev);
        self.button(if on { "pause" } else { "play" }, cx, cy, p.0, p.1, Act::Play);
        self.button("skip-forward", cx + gap, cy, a.0, a.1, Act::Next);
    }
    fn battery(&self, x: f32, y: f32, c: Rgba) {
        let Some((v, _)) = self.d.battery else { return };
        self.g.frame(x + 0.6, y + 0.6, 21.0, 10.8, 3.6, 1.2, fade(c, 0.45));
        self.g.bar(x + 2.3, y + 2.3, (17.6 * v as f32 / 100.0).max(2.0), 7.4, 1.9, c);
        self.g.fill(&shape::svg("M23 4v4c.9-.3 1.5-1.1 1.500-2S23.900 4.300 23 4z").iter().map(|s| nudge(*s, x, y)).collect::<Vec<_>>(), fade(c, 0.45));
    }
    /// The sign and the name of a page.
    fn label(&self, p: Page) -> (&'static str, &'static str) {
        let (icon, he, en) = match p { Page::Home => ("house", "בית", "Home"), Page::Music => ("music", "מוזיקה", "Music"), Page::Focus => ("timer", "מיקוד", "Focus"), Page::Cal => ("calendar-days", "יומן", "Calendar"), Page::Todo => ("list-todo", "משימות", "Tasks"), Page::Read => ("scroll-text", "טלפרומפטר", "Teleprompter"), Page::Tally => match self.d.kit.tally.has { (true, true) => ("droplets", "מים והוצאות", "Water, money"), (_, true) => ("wallet", "הוצאות", "Expenses"), _ => ("droplets", "מים", "Water") }, Page::Used => if self.d.kit.used.load { ("gauge", "המחשב", "Computer") } else { ("gauge", "היום שלך", "Your day") }, Page::Sky => ("cloud-sun", "מזג אוויר", "Weather"), Page::Shelf => ("archive", "קבצים", "Files"), Page::Notes => ("sticky-note", "פתקים", "Notes"), Page::Clips => ("clipboard-list", "העתקות", "Copied"), Page::Sound => ("volume-2", "צליל", "Sound"), Page::Find => ("search", "חיפוש", "Search"), Page::Hue => ("pipette", "צבע", "Colour"), Page::Peek => ("archive", "קובץ", "File") };
        (icon, if self.m.rtl { he } else { en })
    }
    /// How much of the first line a page needs for buttons of its own, from its far end.
    fn keeps(&self, p: Page) -> f32 {
        let (rtl, k) = (self.m.rtl, &self.d.kit);
        let wide = |s: &str, size: f32, weight| self.g.width(s, size, weight);
        match p {
            Page::Home | Page::Music | Page::Focus => 30.0 + wide(&self.d.clock, 13.0, 600),
            Page::Shelf => match (k.files.len(), k.phone) { (0, false) => 0.0, (0, true) => 56.0, (n, phone) => 56.0 + if phone { 40.0 } else { 0.0 } + if n > 1 { wide(if rtl { "הכול יחד" } else { "All together" }, 13.0, 600) + 52.0 } else { 0.0 } },
            Page::Clips if k.clips.is_empty() => 0.0,
            Page::Clips => if k.typing || !k.find.is_empty() { 222.0 } else { 240.0 },
            Page::Sound => k.outs.iter().map(|o| if o.on { wide(&o.name, 13.0, 600).min(120.0) + 45.0 } else { 36.0 }).sum::<f32>() + 30.0,
            Page::Cal if k.diary.week => 68.0 + wide(if rtl { "שבעת הימים הבאים" } else { "The next seven days" }, 14.0, 600),
            Page::Cal => 230.0,
            Page::Todo => 90.0,
            Page::Sky => k.diary.place.as_ref().map_or(0.0, |p| wide(&p.name, 14.5, 600) + 50.0),
            Page::Used => 26.0 + if rtl { 170.0 } else { 190.0 },
            Page::Notes => 58.0 + wide(if rtl { "פתק" } else { "Note" }, 14.0, 700),
            Page::Read => if k.read.text.is_empty() { 0.0 } else { 86.0 },
            _ => 0.0,
        }
    }
    /// How far it is from one sign to the next on a page, and whether its name fits there too. With many pages they move closer together.
    fn step(&self, p: Page) -> (f32, bool) {
        let n = self.m.pages().count().max(1) as f32;
        let room = self.m.size(View::Page(p)).0 - 12.0 - self.keeps(p);
        let each = (room - self.g.width(self.label(p).1, 12.5, 600) - 5.0) / n;
        if each >= 23.0 { (each.min(34.0), true) } else { ((room / n).clamp(20.0, 34.0), false) }
    }
    fn header(&mut self) {
        let k = if self.m.dir != 0.0 { SNAPPY.at(progress(self.now, self.m.born, 0.0, 0.42)) } else { 1.0 };
        let before = match self.m.old { Some((View::Page(p), _)) => Some(p), _ => self.m.prev_page };
        let (mut each, mut named) = if let View::Page(p) = self.v { self.step(p) } else { (34.0, true) };
        if let Some(p) = before && k < 1.0 { let was = self.step(p); (each, named) = (lerp(was.0, each, k), named || was.1) }
        let mut a = 12.0;
        for p in self.m.pages() {
            let (icon, label) = self.label(p);
            let on = if View::Page(p) == self.v { k } else if before == Some(p) && self.m.dir != 0.0 { 1.0 - k } else { 0.0 };
            let on = if named { on } else { on.min(1.0) };
            let tw = if named { self.g.width(label, 12.5, 600) } else { 0.0 };
            let w = each - 2.0 + on * if named { tw + 5.0 } else { 0.0 };
            let edge = (each - 17.0) / 2.0;
            let x = self.x(a, w);
            let hot = self.d.hover == Some(Act::Go(p));
            let sky = self.v == View::Page(Page::Sky) && self.d.kit.diary.sky.is_some() && self.d.kit.diary.place.is_some();
            self.g.bar(x, 11.0, w, 28.0, 14.0, if sky { hex(0x000000, 0.24 * on.clamp(0.0, 1.0)) } else if self.d.hot.own { fade(self.d.hot.sun, 0.36 * on.clamp(0.0, 1.0)) } else { white(0.13 * on.clamp(0.0, 1.0)) });
            let c = if on > 0.5 || hot { WHITE } else if sky { white(0.85) } else { MUTE };
            self.g.icon(icon, self.x(a + edge, 15.0), 17.5, 15.0, c, false);
            if on > 0.15 && named { self.start(label, a + edge + 21.0, 25.0, 12.5, 600, fade(c, ((on - 0.15) / 0.85).clamp(0.0, 1.0)), tw * on.min(1.0) + 1.0); }
            self.hit(x, 8.0, w, 34.0, Act::Go(p));
            a += w + 2.0;
        }
        // Those pages have buttons of their own there.
        if let View::Page(p) = self.v && (p.tool().is_some() || matches!(p, Page::Notes | Page::Read)) { if p == Page::Read { self.aloud() } return }
        // What does not fit any more is left out: the date first, then the word, the battery, and the clock last.
        let (name, small) = (if self.m.rtl { "עדכון" } else { "Update" }, 36.0);
        let (long, clock) = (self.g.width(name, 12.5, 600) + 44.0, self.g.width(&self.d.clock, 13.0, 600) + 24.0);
        let battery = if self.d.battery.is_some() { 35.0 } else { 0.0 };
        let shots = if self.d.shots.is_empty() { 0.0 } else { 48.0 };
        let new = if self.d.update.is_none() { 0.0 } else if a + long + shots + clock + battery < self.w { long } else { small };
        a += 6.0;
        if new > 0.0 {
            let w = new - 6.0;
            let x = self.x(a, w);
            self.g.bar(x, 11.0, w, 28.0, 14.0, fade(GREEN, if self.d.hover == Some(Act::Update) { 0.34 } else { 0.2 }));
            self.g.icon("download", self.x(a + if new > small { 9.0 } else { 8.0 }, 14.0), 18.0, 14.0, GREEN, false);
            if new > small { self.start(name, a + 28.0, 25.0, 12.5, 600, GREEN, w); }
            self.hit(x, 8.0, w, 34.0, Act::Update);
            a += new;
        }
        if let Some(s) = self.d.shots.last() {
            let (over, w) = (self.d.hover == Some(Act::Shots), 34.0);
            let x = self.x(a + 2.0, w);
            if let Some(b) = &s.art { self.g.photo(b, x, 13.5, w, 23.0, 6.0) }
            self.g.frame(x + 0.6, 14.1, w - 1.2, 21.8, 5.6, 1.2, white(if over { 0.9 } else { 0.35 }));
            self.hit(x - 5.0, 8.0, w + 10.0, 34.0, Act::Shots);
            a += shots;
        }
        let mut e = 20.0;
        if a + clock > self.w { return }
        if battery > 0.0 && a + clock + battery < self.w { self.battery(if self.m.rtl { e } else { self.w - e - 25.0 }, 19.0, INK); e += 35.0 }
        e += self.end(&self.d.clock, e, 24.0, 13.0, 600, INK) + 10.0;
        if a + e + self.g.width(&self.d.date, 13.0, 500) + 6.0 < self.w { self.end(&self.d.date, e, 24.0, 13.0, 500, MUTE); }
    }
    /// How far the signs of the pages reach.
    fn signs(&self) -> f32 {
        let View::Page(now) = self.v else { return 0.0 };
        let (each, named) = self.step(now);
        12.0 + self.m.pages().count() as f32 * each + if named && self.m.pages().any(|p| p == now) { self.g.width(self.label(now).1, 12.5, 600) + 5.0 } else { 0.0 }
    }

    fn music(&mut self) {
        let base = self.m.size(self.v).1 - if self.d.bands.len() > 1 { deck::ROW } else { 0.0 };
        self.row(base);
        if let Some((y, h)) = self.band() && !self.g.still.bare { self.piece(How::Rise, self.w / 2.0, y + h, |c| c.sounds()) }
        if self.d.tape { return self.deck() }
        let s = self.m.slot(self.v, Shared::Cover).unwrap();
        if self.d.media.is_some() { self.halo(s) }
        let (x, y, w) = self.song_at();
        self.piece(How::Rise, x + w / 2.0, 135.0, |c| match &c.d.media {
            Some(m) => {
                c.start(&m.title, 188.0, 81.4, 20.0, 700, INK, w);
                c.start(&m.artist, 188.0, 104.0, 14.0, 400, MUTE, w);
                c.progress(x, y, w);
                c.g.text(&mmss(m.pos), x, 148.0, 11.5, 600, MUTE, At::Left, 60.0);
                c.g.text(&mmss(m.dur), x + w, 148.0, 11.5, 600, MUTE, At::Right, 60.0);
                c.transport(x + w / 2.0, 181.0, true);
            }
            None => {
                c.start(if c.m.rtl { "לא מתנגן כלום" } else { "Nothing playing" }, 188.0, 122.0, 20.0, 700, INK, w);
                c.start(if c.m.rtl { "\u{200f}Spotify, YouTube או כל נגן אחר" } else { "Spotify, YouTube or any player" }, 188.0, 147.0, 13.5, 400, MUTE, w);
            }
        });
    }
    fn focus(&mut self) {
        self.piece(How::Rise, self.x(210.0, 0.0), 79.0, |c| {
            // Rolling digits, right next to the reading start.
            let (dw, cw) = (30.8, 13.7);
            let total = dw * 4.0 + cw;
            let left = c.x(20.0, total);
            let xs = [0.0, dw, dw * 2.0 + cw, dw * 3.0 + cw];
            for (i, s) in c.d.odo.iter().enumerate() {
                let v = s.v.rem_euclid(10.0);
                let (lo, fr) = (v.floor(), v.fract());
                c.g.clip(left + xs[i], 54.0, dw, 51.0, |g| {
                    for (n, off) in [(lo, -fr), (lo + 1.0, 1.0 - fr)] { if off.abs() < 0.999 { g.text(&format!("{}", n as u32 % 10), left + xs[i] + dw / 2.0, 79.5 + off * 54.0, 54.0, 700, INK, At::Mid, 60.0); } }
                });
            }
            c.g.text(":", left + dw * 2.0 + cw / 2.0, 76.5, 54.0, 700, INK, At::Mid, 40.0);
            // Mode switch.
            let names = if c.m.rtl { ["טיימר", "פומודורו", "סטופר"] } else { ["Timer", "Pomodoro", "Stopwatch"] };
            let ws: Vec<f32> = names.iter().map(|n| c.g.width(n, 12.5, 600) + 26.0).collect();
            let all = ws.iter().sum::<f32>() + 6.0;
            let mut a = 430.0 - all;
            let x = c.x(a, all);
            c.g.bar(x, 64.0, all, 32.0, 16.0, white(0.10));
            a += 3.0;
            for (i, n) in names.iter().enumerate() {
                let (bx, on) = (c.x(a, ws[i]), c.d.timer.mode == i as u8);
                if on { c.g.bar(bx, 67.0, ws[i], 26.0, 13.0, WHITE) }
                c.g.text(n, bx + ws[i] / 2.0, 80.0, 12.5, 600, if on { hex(0x0c0d11, 1.0) } else { hex(0xb9bbc4, 1.0) }, At::Mid, 120.0);
                c.hit(bx, 64.0, ws[i], 32.0, Act::Mode(i as u8));
                a += ws[i];
            }
        });
        let (x0, w) = (self.x(20.0, 410.0), 410.0);
        self.piece(How::Rise, x0 + w / 2.0, 167.0, |c| {
            let (cx, v) = (x0 + w / 2.0, if c.d.timer.mode == 2 { c.d.timer.shown() } else { c.d.timer.left } / 60.0);
            for i in ((v - 19.0).max(0.0) as i32)..=((v + 20.0).min(90.0) as i32) {
                let x = cx + (i as f32 - v) * 11.0;
                let a = ((w / 2.0 - (x - cx).abs()) / (w * 0.18)).clamp(0.0, 1.0);
                let five = i % 5 == 0;
                c.g.bar(x - 1.0, 137.5, 2.0, if five { 24.0 } else { 14.0 }, 1.0, white(a * if five { 0.75 } else { 0.30 }));
                if five { c.g.text(&i.to_string(), x, 179.5, 12.0, 600, fade(MUTE, a), At::Mid, 40.0); }
            }
            c.g.bar(cx - 1.5, 137.5, 3.0, 30.0, 1.5, TIMER);
            c.hit(x0, 132.0, w, 62.0, Act::Ruler);
        });
    }
    fn ring(&mut self, s: Sq) {
        let (x, t) = (s.x + self.w / 2.0, &self.d.timer);
        let big = ((s.s - 21.0) / 71.0).clamp(0.0, 1.0);
        let f = t.part();
        if big > 0.02 { self.g.dot(x + s.s / 2.0, s.y + s.s / 2.0, s.s / 2.0, fade(TIMER, 0.2 * big)) }
        self.g.ring(x, s.y, s.s, f, lerp(3.2, 5.0, big), TIMER, fade(TIMER, 0.28));
        if big > 0.3 { let i = 30.0 * s.s / 92.0; self.g.icon(if t.run { "pause" } else { "play" }, x + (s.s - i) / 2.0, s.y + (s.s - i) / 2.0, i, fade(TIMER, (big - 0.3) / 0.7), true) }
        if matches!(self.v, View::Page(_)) { self.hit(x, s.y, s.s, s.s, Act::Timer) }
    }
    fn rest(&mut self, r: Rest) {
        match r {
            Rest::Idle => {
                self.piece(How::Rise, self.x(28.0, 0.0), 17.0, |c| { c.start(&c.d.clock, 14.0, 17.0, 13.5, 600, INK, 90.0); });
                self.piece(How::Rise, self.x(self.w - 30.0, 0.0), 17.0, |c| match c.d.battery {
                    Some((v, _)) => { c.battery(if c.m.rtl { 14.0 } else { c.w - 39.0 }, 11.0, INK); c.end(&v.to_string(), 45.0, 17.0, 13.5, 600, MUTE); }
                    None => { c.end(&c.d.date, 14.0, 17.0, 13.0, 500, MUTE); }
                });
            }
            Rest::Music => {
                if self.d.look < 3 { let x = if self.m.rtl { 11.0 } else { self.w - 65.0 }; return self.piece(How::Rise, x + 27.0, 18.0, |c| c.bars(x, 6.0, 54.0, 24.0, true)) }
                let x = if self.m.rtl { 13.0 } else { self.w - 38.0 };
                self.piece(How::Rise, x + 12.5, 18.0, |c| {
                    let t = c.d.tint(c.v);
                    for i in 0..5 { let h = 3.0 + 13.0 * c.d.eq[i].clamp(0.0, 1.0); c.g.bar(x + i as f32 * 5.5, 18.0 - h / 2.0, 3.0, h, 1.5, t) }
                });
            }
            Rest::Timer => self.piece(How::Rise, self.x(self.w - 30.0, 0.0), 18.0, |c| { c.end(&mmss(c.d.timer.shown()), 14.0, 18.0, 13.5, 600, TIMER); }),
        }
    }
    /// What plays, low tones on the left. Large it stands on the edge of the island, small it is as high as the cover beside it.
    fn bars(&mut self, x: f32, y: f32, w: f32, h: f32, small: bool) {
        let (t, all) = (self.d.tint(self.v), &self.d.bars);
        let n = match (self.d.look, small) { (1, true) => 10, (_, true) => 5, (0, _) => 34, (1, _) => 24, _ => 30 };
        // Fewer bars than were heard: each takes the strongest of its share.
        let v: Vec<f32> = (0..n).map(|i| { let (a, b) = (i * all.len() / n, ((i + 1) * all.len() / n).max(i * all.len() / n + 1)); all[a..b].iter().copied().fold(0.0, f32::max) }).collect();
        let (p, tone) = (w / n as f32, |i: usize| blend(t, [0.80, 0.90, 1.0, 1.0], 0.55 * i as f32 / n as f32));
        match self.d.look {
            0 => for (i, v) in v.iter().enumerate() {
                let bw = if small { 4.0 } else { p * 0.52 };
                let b = (v * (h - if small { 4.0 } else { 6.0 })).max(bw);
                self.g.bar(x + i as f32 * p + (p - bw) / 2.0, if small { y + (h - b) / 2.0 } else { y + h - b - 8.0 }, bw, b + if small { 0.0 } else { 20.0 }, bw / 2.0, tone(i));
            },
            1 => for (k, a) in [(0.3, 0.22), (0.62, 0.4), (1.0, 1.0)].into_iter().skip(if small { 2 } else { 0 }) {
                let m = y + if small { h / 2.0 } else { h * 0.44 };
                let at = |i: usize| m - if i % 2 == 1 { -1.0 } else { 1.0 } * v[i] * k * h * if small { 0.8 } else { 0.74 } * (std::f32::consts::PI * (i as f32 + 0.5) / (n as f32 + 1.0)).sin().sqrt();
                // Bent lines are cut into short straight ones: sharp turns of a drawn curve grow thorns.
                let (mut path, mut from) = (vec![shape::Seg::M((x, m))], (x, m));
                for i in 0..n {
                    let (a, b) = (x + (i as f32 + 0.5) * p, x + (i as f32 + 1.5) * p);
                    let (mid, to) = ((a, at(i)), if i == n - 1 { (x + w, m) } else { ((a + b) / 2.0, (at(i) + at(i + 1)) / 2.0) });
                    for j in 1..=6 { let k = j as f32 / 6.0; let q = |a: f32, b: f32, c: f32| (1.0 - k) * (1.0 - k) * a + 2.0 * k * (1.0 - k) * b + k * k * c; path.push(shape::Seg::L((q(from.0, mid.0, to.0), q(from.1, mid.1, to.1)))) }
                    from = to;
                }
                self.g.stroke(&path, fade(blend(t, WHITE, 0.15), a), if small { 2.2 } else { 3.0 });
            },
            _ => {
                let rows = if small { 4 } else { 6 };
                let q = ((h - if small { 0.0 } else { 12.0 }) / rows as f32).min(p);
                for (i, v) in v.iter().enumerate() { for j in 0..rows {
                    let on = v * rows as f32 > j as f32 + 0.2;
                    self.g.dot(x + (i as f32 + 0.5) * p, y + (h - if small { 0.0 } else { 12.0 }) - (j as f32 + 0.5) * q, p.min(q) * 0.3, if on { tone(i) } else { white(0.12) });
                } }
            }
        }
    }
    /// The picture of a program, or its first letter on a colour of its own.
    fn sign(&mut self, x: f32, y: f32, s: f32) {
        let Some(t) = self.d.pile.all.last() else { return };
        match self.d.sign.as_ref().and_then(|s| s.1.as_ref()) {
            Some(b) => self.g.image(b, x, y, s, s),
            None => {
                let c = noon::toast::colour(&t.key);
                self.g.tile(x, y, s, s, s * 0.27, hex(c, 1.0));
                match t.app.chars().find(|c| c.is_alphanumeric()) { Some(l) => { self.g.text(&l.to_uppercase().to_string(), x + s / 2.0, y + s / 2.0, s * 0.46, 700, WHITE, At::Mid, s); } None => self.g.icon("message-circle", x + s * 0.24, y + s * 0.24, s * 0.52, WHITE, false) }
            }
        }
    }
    fn toast(&mut self) {
        let (h, rtl) = (self.m.size(self.v).1, self.m.rtl);
        let (cy, n) = (h / 2.0, self.d.pile.all.len());
        let Some(last) = self.d.pile.all.last().cloned() else { return };
        self.hit(0.0, 0.0, self.w, h, Act::Open);
        let x = self.x(16.0, 46.0);
        self.piece(How::Pop, x + 23.0, cy, |c| c.sign(x, cy - 23.0, 46.0));
        // Away with it, at the far end.
        let shut = self.x(self.w - 46.0, 34.0);
        let mut room = self.w - 76.0 - 56.0;
        if self.d.code.is_some() && !self.d.veil {
            let name = match (self.d.copied, rtl) { (true, true) => "הועתק", (true, _) => "Copied", (_, true) => "העתק קוד", _ => "Copy code" };
            let w = self.g.width(if rtl { "העתק קוד" } else { "Copy code" }, 14.0, 700) + 54.0;
            let bx = self.x(self.w - 54.0 - w, w);
            room -= w + 10.0;
            self.piece(How::Pop, bx + w / 2.0, cy, |c| {
                let d = if c.d.down == Some(Act::Code) { 1.2 } else { 0.0 };
                c.g.bar(bx + d, cy - 20.0 + d, w - 2.0 * d, 40.0 - 2.0 * d, 18.0, if c.d.hover == Some(Act::Code) { WHITE } else { hex(0xe9ebef, 1.0) });
                c.g.icon(if c.d.copied { "check" } else { "copy" }, if rtl { bx + w - 32.0 } else { bx + 16.0 }, cy - 8.0, 16.0, hex(0x0c0d11, 1.0), false);
                c.g.text(name, if rtl { bx + w - 39.0 } else { bx + 39.0 }, cy, 14.0, 700, hex(0x0c0d11, 1.0), if rtl { At::Right } else { At::Left }, w);
                c.hit(bx - 3.0, cy - 26.0, w + 6.0, 52.0, Act::Code);
            });
        }
        let one = |s: String| (s, String::new());
        let new = match (n, rtl) { (1, true) => "הודעה חדשה".into(), (1, _) => "New message".into(), (_, true) => format!("{n} הודעות חדשות"), _ => format!("{n} new messages") };
        let (title, (a, b)) = if self.d.veil { (if self.d.pile.one().is_some() { last.app.clone() } else { "Noon".into() }, one(new)) }
            else if n > 1 && self.d.code.is_none() { (new, one(self.d.pile.names())) }
            else { (if last.title.is_empty() { last.app.clone() } else { last.title.clone() }, if self.d.code.is_some() { one(noon::toast::joined(&last.body)) } else { self.g.split(&last.body, 14.0, 400, room) }) };
        let when = n == 1 && self.d.code.is_none() && !self.d.veil;
        self.piece(How::Rise, self.x(180.0, 0.0), cy, |c| {
            let word = if rtl { "עכשיו" } else { "now" };
            let side = if when { c.g.width(word, 12.5, 400) + 10.0 } else { 0.0 };
            let top = if b.is_empty() { cy - 10.5 } else { cy - 20.0 };
            let l = c.start(&title, 76.0, top, 15.5, 700, INK, room - side);
            if when { c.start(word, 76.0 + l + 9.0, top + 0.5, 12.5, 400, MUTE, 80.0); }
            if a.is_empty() { return }
            c.start(&a, 76.0, if b.is_empty() { cy + 11.5 } else { cy + 1.5 }, 14.0, 400, if b.is_empty() && !when { MUTE } else { white(0.86) }, room);
            if !b.is_empty() { c.start(&b, 76.0, cy + 21.0, 14.0, 400, white(0.86), room); }
        });
        self.piece(How::Rise, shut + 17.0, cy, |c| c.button("x", shut + 17.0, cy, 34.0, 16.0, Act::Shut));
    }
    fn blue(&mut self) {
        use crate::ears::Told;
        use noon::gear::Kind;
        let Some(b) = self.d.blue.clone() else { return };
        let (h, rtl) = (self.m.size(self.v).1, self.m.rtl);
        let cy = h / 2.0;
        let of = |f: &'static str, k: &'static str, m: &'static str| match b.kind { Kind::Ears => f, Kind::Keys => k, _ => m };
        if b.told == Told::Off {
            let x = self.x(18.0, 22.0);
            self.piece(How::Rise, x + 11.0, cy, |c| c.g.icon(b.kind.icon(), x, cy - 11.0, 22.0, MUTE, false));
            let word = if rtl { of("התנתקו", "התנתקה", "התנתק") } else { "Disconnected" };
            let w = self.g.width(word, 13.0, 400);
            let room = self.w - 52.0 - 20.0 - w - 12.0;
            self.piece(How::Rise, self.x(120.0, 0.0), cy, |c| { c.start(&b.name, 52.0, cy, 15.0, 600, INK, room); });
            return self.piece(How::Rise, self.x(self.w - 40.0, 0.0), cy, |c| { c.end(word, 20.0, cy, 13.0, 400, MUTE); });
        }
        let (low, x) = (b.battery.is_some_and(|v| v < 20), self.x(18.0, 40.0));
        self.piece(How::Pop, x + 20.0, cy, |c| c.g.icon(b.kind.icon(), x, cy - 20.0, 40.0, if low { RED } else { WHITE }, false));
        let room = self.w - 74.0 - if b.battery.is_some() { 82.0 } else { 20.0 };
        let say = match (b.told, rtl) { (Told::Low, true) => "כדאי להטעין בקרוב", (Told::Low, _) => "Charge it soon", (_, true) => of("מחוברות", "מחוברת", "מחובר"), _ => "Connected" };
        self.piece(How::Rise, self.x(150.0, 0.0), cy, |c| { c.start(&b.name, 74.0, cy - 11.0, 16.0, 700, INK, room); c.start(say, 74.0, cy + 12.0, 13.5, 400, MUTE, room); });
        if let Some(v) = b.battery {
            let x = self.x(self.w - 72.0, 54.0);
            self.piece(How::Pop, x + 27.0, cy, |c| {
                let k = if c.out.is_some() || c.m.calm { 1.0 } else { SOFT.at(progress(c.now, c.m.born, 0.18, 0.9)).clamp(0.0, 1.0) };
                c.g.ring(x + 1.0, cy - 26.0, 52.0, v as f32 / 100.0 * k, 4.6, if low { RED } else { GREEN }, white(0.16));
                c.g.text(&format!("{v}%"), x + 27.0, cy, 14.0, 700, INK, At::Mid, 50.0);
            });
        }
    }
    fn hud(&mut self, h: Hud) {
        let rtl = self.m.rtl;
        let line = |c: &mut Self, icon: &'static str, filled: bool, text: &str, col: Rgba| {
            let x = c.x(15.0, 18.0);
            c.piece(How::Pop, x + 9.0, 20.0, |c| c.g.icon(icon, x, 11.0, 18.0, col, filled));
            c.piece(How::Rise, c.x(70.0, 0.0), 20.0, |c| { c.start(text, 45.0, 20.0, 14.0, 600, col, 160.0); });
            if h == Hud::TimerDone { return }
            c.piece(How::Rise, c.x(c.w - 40.0, 0.0), 20.0, |c| if let Some((v, _)) = c.d.battery {
                c.battery(if rtl { 15.0 } else { c.w - 40.0 }, 14.0, col);
                c.end(&format!("{v}%"), 52.0, 20.0, 14.0, 600, col);
            });
        };
        match h {
            Hud::Volume => {
                let x = self.x(18.0, 19.0);
                self.piece(How::Rise, x + 9.5, 23.0, |c| c.g.icon(if c.d.muted || c.d.volume < 0.005 { "volume-x" } else { "volume-2" }, x, 13.5, 19.0, INK, false));
                let bx = self.x(49.0, 215.0);
                self.piece(How::Rise, bx + 107.0, 23.0, |c| { c.g.bar(bx, 20.0, 215.0, 6.0, 3.0, white(0.2)); c.g.bar(bx, 20.0, 215.0 * c.d.shown_volume.v.clamp(0.0, 1.0), 6.0, 3.0, if c.d.muted { white(0.4) } else { WHITE }) });
                self.piece(How::Rise, self.x(self.w - 30.0, 0.0), 23.0, |c| { c.end(&format!("{:.0}", c.d.volume * 100.0), 18.0, 23.0, 13.0, 700, INK); });
            }
            Hud::Charge => line(self, "zap", true, if rtl { "בטעינה" } else { "Charging" }, GREEN),
            Hud::Unplugged => line(self, "zap", false, if rtl { "מנותק מהחשמל" } else { "On battery" }, INK),
            Hud::LowBattery => line(self, "battery-warning", false, if rtl { "סוללה חלשה" } else { "Low battery" }, RED),
            Hud::TimerDone => line(self, "bell", false, if rtl { "הזמן נגמר" } else { "Time's up" }, TIMER),
            Hud::Note => {
                let x = self.x(15.0, 18.0);
                let icon = self.d.note.0;
                self.piece(How::Pop, x + 9.0, 20.0, |c| c.g.icon(icon, x, 11.0, 18.0, GREEN, false));
                self.piece(How::Rise, self.x(100.0, 0.0), 20.0, |c| { c.start(&c.d.note.1, 45.0, 20.0, 14.0, 600, INK, 215.0); });
            }
            Hud::Update => {
                let x = self.x(17.0, 19.0);
                self.piece(How::Pop, x + 9.5, 24.0, |c| c.g.icon("download", x, 14.5, 19.0, GREEN, false));
                self.piece(How::Rise, self.x(100.0, 0.0), 24.0, |c| { let v = c.d.update.clone().unwrap_or_default(); c.start(&if rtl { format!("גרסה {v} מוכנה") } else { format!("Version {v} is ready") }, 48.0, 24.0, 14.0, 600, INK, 170.0); });
                let label = if rtl { "עדכן" } else { "Update" };
                let w = self.g.width(label, 13.5, 700) + 30.0;
                let x = self.x(self.w - w - 8.0, w);
                self.piece(How::Pop, x + w / 2.0, 24.0, |c| {
                    let d = if c.d.down == Some(Act::Update) { 1.2 } else { 0.0 };
                    c.g.bar(x + d, 8.0 + d, w - 2.0 * d, 32.0 - 2.0 * d, 16.0, if c.d.hover == Some(Act::Update) { WHITE } else { hex(0xe9ebef, 1.0) });
                    c.g.text(label, x + w / 2.0, 24.0, 13.5, 700, hex(0x0c0d11, 1.0), At::Mid, 120.0);
                    c.hit(x - 4.0, 2.0, w + 8.0, 44.0, Act::Update);
                });
            }
            Hud::Caps | Hud::Num | Hud::Game => {
                let (icon, name, on) = match h { Hud::Caps => ("arrow-big-up", "Caps Lock", self.d.caps), Hud::Num => ("hash", "Num Lock", self.d.num), _ => ("gamepad-2", if self.m.rtl { "מצב משחק" } else { "Game mode" }, self.d.game) };
                let x = self.x(14.0, 18.0);
                self.piece(How::Pop, x + 9.0, 20.0, |c| c.g.icon(icon, x, 11.0, 18.0, if on { GREEN } else { MUTE }, false));
                self.piece(How::Rise, self.x(80.0, 0.0), 20.0, |c| { c.start(name, 41.0, 20.0, 14.5, 600, INK, 100.0); });
                let state = match (rtl, on) { (true, true) => "פועל", (true, false) => "כבוי", (false, true) => "On", _ => "Off" };
                let w = self.g.width(state, 13.5, 700) + 22.0;
                let x = self.x(self.w - w - 8.0, w);
                self.piece(How::Pop, x + w / 2.0, 20.0, |c| { c.g.bar(x, 7.6, w, 24.8, 12.4, if on { WHITE } else { white(0.14) }); c.g.text(state, x + w / 2.0, 20.0, 13.5, 700, if on { hex(0x0c0d11, 1.0) } else { INK }, At::Mid, 80.0); });
            }
            Hud::Shot => self.shots(),
            Hud::Drop => self.drop_here(),
            Hud::Toast => self.toast(),
            Hud::Meet => self.meet(),
            Hud::Mind => self.mind(),
            Hud::Wet => self.wet(),
            Hud::Eve => self.eve(),
            Hud::Tired => self.tired(),
            Hud::Drink => self.thirst(),
            Hud::Aim => {
                let (word, end) = if rtl { ("לוחצים על הצבע", "Esc לביטול") } else { ("Click the colour", "Esc to stop") };
                let (a, b) = (self.g.width(word, 15.0, 600), self.g.width(end, 13.0, 500));
                let from = (self.w - (30.0 + a + 14.0 + b)) / 2.0;
                self.piece(How::Rise, self.w / 2.0, 27.0, |c| {
                    c.g.icon("pipette", c.x(from, 20.0), 17.0, 20.0, hex(0xff9a62, 1.0), false);
                    c.start(word, from + 30.0, 27.0, 15.0, 600, INK, a + 4.0);
                    c.start(&noon::find::read(end, rtl), from + 30.0 + a + 14.0, 27.5, 13.0, 500, MUTE, b + 6.0);
                });
            }
            Hud::Blue => self.blue(),
            Hud::Light => {
                let (x, v) = (self.x(18.0, 20.0), self.d.light.v.clamp(0.0, 1.0));
                self.piece(How::Rise, x + 10.0, 25.0, |c| c.g.icon("sun", x, 15.0, 20.0, fade(INK, 0.5 + 0.5 * v), false));
                let (w, on) = (226.0, matches!(self.d.hover, Some(Act::Slide)) || self.d.down == Some(Act::Slide));
                let bx = self.x(50.0, w);
                self.piece(How::Rise, bx + w / 2.0, 25.0, |c| {
                    let t = if on { 9.0 } else { 7.0 };
                    c.g.bar(bx, 25.0 - t / 2.0, w, t, t / 2.0, white(0.2));
                    c.g.bar(bx, 25.0 - t / 2.0, (w * v).max(t), t, t / 2.0, WHITE);
                    c.hit(bx - 6.0, 0.0, w + 12.0, 50.0, Act::Slide);
                });
                self.piece(How::Rise, self.x(self.w - 30.0, 0.0), 25.0, |c| { c.end(&format!("{:.0}", c.d.light.t.clamp(0.0, 1.0) * 100.0), 18.0, 25.0, 13.5, 700, INK); });
            }
            Hud::Mic => {
                let (x, off) = (self.x(18.0, 20.0), self.d.hushed);
                self.piece(How::Pop, x + 10.0, 25.0, |c| c.g.icon(if off { "mic-off" } else { "mic" }, x, 15.0, 20.0, if off { RED } else { GREEN }, false));
                self.piece(How::Rise, self.x(100.0, 0.0), 25.0, |c| { c.start(if rtl { "המיקרופון" } else { "Microphone" }, 50.0, 25.0, 15.0, 600, INK, 130.0); });
                let state = match (rtl, off) { (true, true) => "מושתק", (true, _) => "פועל", (_, true) => "Muted", _ => "On" };
                let w = self.g.width(state, 14.0, 700) + 28.0;
                let x = self.x(self.w - w - 10.0, w);
                self.piece(How::Pop, x + w / 2.0, 25.0, |c| {
                    let over = c.d.hover == Some(Act::Mic);
                    c.g.bar(x, 10.0, w, 30.0, 15.0, if off { white(if over { 0.22 } else { 0.14 }) } else if over { WHITE } else { hex(0xe9ebef, 1.0) });
                    c.g.text(state, x + w / 2.0, 25.0, 14.0, 700, if off { INK } else { hex(0x0c0d11, 1.0) }, At::Mid, 90.0);
                    c.hit(x - 4.0, 2.0, w + 8.0, 46.0, Act::Mic);
                });
            }
            Hud::Using => {
                let (x, cam) = (self.x(19.0, 22.0), self.d.uses.iter().any(|u| u.cam));
                let t = lamp(&self.d.uses);
                self.piece(How::Pop, x + 11.0, 29.0, |c| c.g.icon(if cam { "video" } else { "mic" }, x, 18.0, 22.0, t, false));
                let words = format!("{}{}", if rtl { "\u{200f}" } else { "" }, noon::gear::sentence(&self.d.uses, rtl));
                self.piece(How::Rise, self.x(self.w / 2.0, 0.0), 29.0, |c| { c.start(&words, 53.0, 29.0, 15.0, 600, INK, c.w - 53.0 - 18.0); });
            }
            Hud::Pick => {
                let of = [("square-dashed", "אזור", "Area"), ("app-window", "חלון", "Window"), ("monitor", "כל המסך", "Screen"), ("timer", "3 שנ׳", "3 sec")].map(|(i, h, e)| (i, if rtl { h } else { e }));
                let ws = of.map(|o| self.g.width(o.1, 14.5, 500) + 49.0);
                let mut a = (self.w - ws.iter().sum::<f32>() - 3.0 * 4.0 - 44.0) / 2.0;
                for (i, (icon, name)) in of.into_iter().enumerate() {
                    let (w, act) = (ws[i], Act::Way(i as u8));
                    let x = self.x(a, w);
                    a += w + 4.0;
                    self.piece(How::Rise, x + w / 2.0, 29.0, |c| {
                        let on = c.d.way == i as u8;
                        if on || c.d.hover == Some(act) { c.g.bar(x, 9.0, w, 40.0, 14.0, white(if on { 0.17 } else { 0.08 })) }
                        c.g.icon(icon, if rtl { x + w - 12.0 - 18.0 } else { x + 12.0 }, 20.0, 18.0, INK, false);
                        c.g.text(name, if rtl { x + w - 37.0 } else { x + 37.0 }, 29.0, 14.5, 500, INK, if rtl { At::Right } else { At::Left }, 120.0);
                        c.hit(x, 4.0, w, 52.0, act);
                    });
                }
                let x = self.x(a + 4.0, 36.0);
                self.piece(How::Rise, x + 18.0, 29.0, |c| c.button("x", x + 18.0, 29.0, 36.0, 17.0, Act::Cancel));
            }
            Hud::Count => {
                let x = self.x(14.0, 30.0);
                self.piece(How::Pop, x + 15.0, 26.0, |c| { c.g.ring(x, 11.0, 30.0, c.d.count / 3.0, 3.0, c.d.hot.sun, white(0.18)); c.g.text(&format!("{:.0}", c.d.count.max(0.01).ceil()), x + 15.0, 26.0, 14.0, 700, INK, At::Mid, 30.0); });
                self.piece(How::Rise, self.x(110.0, 0.0), 26.0, |c| { c.start(if rtl { "הצילום עוד רגע" } else { "Get ready" }, 56.0, 26.0, 14.5, 600, INK, 140.0); });
                let x = self.x(self.w - 46.0, 36.0);
                self.piece(How::Rise, x + 18.0, 26.0, |c| c.button("x", x + 18.0, 26.0, 34.0, 16.0, Act::Cancel));
            }
            Hud::Lang => {
                let (a, b) = (self.g.width(&self.d.lang.0, 14.5, 600), self.g.width(&self.d.lang.1, 14.5, 600));
                let total = a + 14.0 + b + 26.0;
                let s0 = (self.w - total) / 2.0;
                self.piece(How::Rise, self.x(s0, a) + a / 2.0, 20.0, |c| { c.start(&c.d.lang.0, s0, 20.0, 14.5, 600, MUTE, 120.0); });
                let x = self.x(s0 + a + 14.0, b + 26.0);
                self.piece(How::Pop, x + b / 2.0 + 13.0, 20.0, |c| { c.g.bar(x, 7.6, b + 26.0, 24.8, 12.4, WHITE); c.g.text(&c.d.lang.1, x + b / 2.0 + 13.0, 20.0, 14.5, 600, hex(0x0c0d11, 1.0), At::Mid, 120.0); });
            }
        }
    }
    /// How much there is of the white edge around the newest picture. It goes with its view, not with the next one.
    pub(self) fn edge(&self) -> f32 { fresh(self.d, self.m.view, self.now) }
    /// A screenshot in the island: pressed it opens, pulled it goes along.
    fn small(&mut self, i: usize, x: f32, w: f32) {
        let act = Act::Shot(i as u8);
        self.piece(How::Rise, x + w / 2.0, 52.0, |c| {
            let (h, over, down) = (crate::snap::TALL, c.d.hover == Some(act), c.d.down == Some(act));
            let d = if down { 1.5 } else { 0.0 };
            match c.d.shots.get(i).and_then(|s| s.art.clone()) { Some(b) => c.g.photo(&b, x + d, 14.0 + d, w - 2.0 * d, h - 2.0 * d, 12.0), None => c.g.tile(x, 14.0, w, h, 12.0, hex(0x232732, 1.0)) }
            if over {
                c.g.tile(x + d, 14.0 + d, w - 2.0 * d, h - 2.0 * d, 12.0, [0.03, 0.035, 0.05, 0.45]);
                c.g.icon("pencil", x + w / 2.0 - 10.0, 42.0, 20.0, WHITE, false);
            }
            c.g.frame(x + 0.5, 14.5, w - 1.0, h - 1.0, 11.5, 1.0, white(if over { 0.7 } else { 0.14 }));
            // Among several, the one that just came has a white edge for a moment.
            let new = if i + 1 == c.d.shots.len() { c.edge() } else { 0.0 };
            if new > 0.0 { c.g.frame(x - 1.0, 13.0, w + 2.0, h + 2.0, 13.0, 3.0, white(new)) }
            c.hit(x, 14.0, w, h, act);
        });
    }
    fn shots(&mut self) {
        let (n, rtl) = (self.d.shots.len(), self.m.rtl);
        if n > 1 {
            // The newest is always the leftmost, in both languages.
            let mut a = 14.0;
            for k in 0..n { let i = if rtl { k } else { n - 1 - k }; let w = self.d.shots[i].wide(crate::snap::TALL, EACH); let x = self.x(a, w); self.small(i, x, w); a += w + 8.0 }
            let x = self.x(self.w - 50.0, 36.0);
            return self.piece(How::Rise, x + 18.0, 52.0, |c| c.button("x", x + 18.0, 52.0, 38.0, 18.0, Act::Clear));
        }
        let Some(w) = self.d.shots.last().map(|s| s.wide(crate::snap::TALL, crate::snap::WIDE)) else { return };
        let x = self.x(14.0, w);
        self.small(0, x, w);
        let a = 14.0 + w + 14.0;
        let name = if rtl { "ערוך" } else { "Edit" };
        let edit = self.g.width(name, 15.0, 600) + 58.0;
        // The words do what they say too.
        let (room, words) = (self.w - 104.0 - edit - 8.0 - a, self.x(a, self.w - 104.0 - edit - 8.0 - a));
        self.piece(How::Rise, self.x(a + 70.0, 0.0), 52.0, |c| {
            c.hit(words, 14.0, room, 76.0, Act::Shot(0));
            let t = |h: &'static str, e: &'static str| if rtl { h } else { e };
            c.start(match c.d.done { (true, true) => t("הועתק ונשמר", "Copied and saved"), (true, false) => t("הצילום הועתק", "Copied"), (false, true) => t("הצילום נשמר", "Saved"), _ => t("הצילום כאן", "Your screenshot") }, a, 32.0, 16.0, 600, INK, 150.0);
            let two = if c.d.done.1 { [t("בתיקיית צילומי", "In the Screenshots"), t("המסך", "folder")] } else { [t("לוחצים כדי לערוך,", "Click to edit,"), t("או גוררים החוצה", "or drag it out")] };
            for (i, s) in two.into_iter().enumerate() { c.start(s, a, 53.0 + 18.5 * i as f32, 13.5, 400, MUTE, 150.0); }
        });
        let x = self.x(self.w - 46.0, 34.0);
        self.piece(How::Rise, x + 17.0, 52.0, |c| c.button("x", x + 17.0, 52.0, 34.0, 16.0, Act::Clear));
        let x = self.x(self.w - 98.0, 44.0);
        self.piece(How::Rise, x + 22.0, 52.0, |c| { c.g.bar(x, 30.0, 44.0, 44.0, 14.0, white(if c.d.hover == Some(Act::Keep) { 0.15 } else { 0.08 })); let d = if c.d.down == Some(Act::Keep) { 1.0 } else { 0.0 }; c.g.icon(if c.d.done.1 { "check" } else { "download" }, x + 12.0 + d, 42.0 + d, 20.0 - 2.0 * d, INK, false); c.hit(x, 26.0, 47.0, 52.0, Act::Keep) });
        let w = edit;
        let x = self.x(self.w - 104.0 - w, w);
        self.piece(How::Pop, x + w / 2.0, 52.0, |c| {
            let d = if c.d.down == Some(Act::Edit) { 1.2 } else { 0.0 };
            c.g.bar(x + d, 30.0 + d, w - 2.0 * d, 44.0 - 2.0 * d, 14.0, if c.d.hover == Some(Act::Edit) { WHITE } else { hex(0xe9ebef, 1.0) });
            c.g.icon("pencil", if rtl { x + w - 16.0 - 18.0 } else { x + 16.0 }, 43.0, 18.0, hex(0x0c0d11, 1.0), false);
            c.g.text(name, if rtl { x + w - 42.0 } else { x + 42.0 }, 52.0, 15.0, 600, hex(0x0c0d11, 1.0), if rtl { At::Right } else { At::Left }, 120.0);
            c.hit(x, 26.0, w, 52.0, Act::Edit);
        });
    }
    /// The view, and over it what flies from one view to the next.
    fn full(&mut self) {
        self.body();
        for (what, is) in [(Shared::Cover, true), (Shared::Ring, false)] {
            let Some(s) = self.m.shared(what, self.now) else { continue };
            if self.m.fly[what as usize].is_some() { if is { self.cover(s) } else { self.ring(s) } } else { let mid = (s.x + self.w / 2.0 + s.s / 2.0, s.y + s.s / 2.0); self.i = 0; self.piece(How::Rise, mid.0, mid.1, |c| if is { c.cover(s) } else { c.ring(s) }) }
        }
    }
    fn body(&mut self) {
        match self.v {
            // It has a look of its own, without the row of signs.
            View::Page(Page::Find) => self.search(),
            View::Page(Page::Hue) => self.hue(),
            View::Page(Page::Peek) => self.peep(),
            // The row of signs gets out of the way of the words, and nothing there is felt.
            View::Page(Page::Read) => {
                self.d.kit.read.lay(self.g.types(), self.m.rtl);
                let (up, was) = (self.d.kit.read.up(), self.hits.as_ref().map_or(0, |h| h.len()));
                if up < 0.99 && self.out.is_none() { let w = self.w; self.piece(How::Rise, w / 2.0, 25.0, |c| { c.g.alpha *= 1.0 - up; c.header() }) }
                if up > 0.3 && let Some(h) = &mut self.hits { h.truncate(was) }
                self.read()
            }
            View::Page(p) => {
                if self.m.from_rest && self.out.is_none() { let w = self.w; self.piece(How::Rise, w / 2.0, 25.0, |c| c.header()) } else if self.out.is_none() || !self.m.is_open() { self.header() }
                match p { Page::Read => {} Page::Home => self.home(), Page::Music => self.music(), Page::Focus => self.focus(), Page::Cal => self.calendar(), Page::Todo => self.tasks(), Page::Notes => self.notes(), Page::Sky => self.forecast(), Page::Used => self.used(), Page::Tally => self.tally(), Page::Shelf => self.shelf(), Page::Clips => self.clips(), Page::Sound => self.sound(), Page::Find | Page::Hue | Page::Peek => {} }
            }
            View::Rest(r) => self.rest(r),
            View::Hud(h) => self.hud(h),
        }
    }
}
fn nudge(s: shape::Seg, x: f32, y: f32) -> shape::Seg {
    use shape::Seg::*;
    let f = |p: shape::P| (p.0 + x, p.1 + y);
    match s { M(p) => M(f(p)), L(p) => L(f(p)), Q(a, p) => Q(f(a), f(p)), C(a, b, p) => C(f(a), f(b), f(p)), A(r, t, l, w, p) => A(r, t, l, w, f(p)), Z => Z }
}

/// How long the newest of several pictures has a white edge, and how long that takes to go, in seconds.
pub const FRESH: (f64, f64) = (3.0, 0.5);
/// Since when it has one: beside other screenshots since it came, among the copies since it is seen there.
pub fn since(d: &Data, v: View) -> Option<f64> {
    match v { View::Hud(Hud::Shot) if d.shots.len() > 1 => d.shots.last().map(|s| s.at), View::Page(Page::Clips) if d.kit.shown.len() > 1 => d.kit.lit.map(|l| l.1), _ => None }
}
/// How much of that edge there is now.
pub fn fresh(d: &Data, v: View, now: f64) -> f32 { since(d, v).map_or(0.0, |t| (1.0 - (now - t - FRESH.0) / FRESH.1).clamp(0.0, 1.0) as f32) }
/// How wide each is at most when there are a few.
const EACH: f32 = 108.0;
/// How wide the island has to be for the screenshots at hand.
pub fn shots(d: &Data) -> f32 {
    match &d.shots[..] { [] => 510.0, [s] => 380.0 + s.wide(crate::snap::TALL, crate::snap::WIDE), all => (70.0 + all.iter().map(|s| s.wide(crate::snap::TALL, EACH) + 8.0).sum::<f32>()).max(300.0) }
}

/// Everything inside the body, on an opaque ground; the outline is cut afterwards.
pub fn content(g: &mut Gfx, m: &Model, d: &Data, now: f64, scale: f32, hits: &mut Vec<Hit>) {
    hits.clear();
    let base = shift(W / 2.0, m.y.v);
    let zoom = scale_at(scale, 0.0, 0.0);
    unsafe { g.dc.Clear(Some(&windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F { r: BODY[0], g: BODY[1], b: BODY[2], a: 1.0 })) }
    if m.is_open() {
        g.set(zoom);
        let a = SOFT.at(progress(now, m.born, 0.0, 0.5)).min(1.0);
        g.alpha = if m.from_rest { a } else { 1.0 };
        let sky = m.view == View::Page(Page::Sky);
        if sky || matches!(m.old, Some((View::Page(Page::Sky), _))) { let p = m.old.map_or(1.0, |o| progress(now, o.1, 0.0, 0.34)); let k = if sky { if m.from_rest { a } else { p } } else { 1.0 - p }; day::behind(g, m, d, now, k, false); }
        if !sky { g.glow(if m.rtl { W * 0.76 } else { W * 0.24 }, -36.0, 420.0, 210.0, fade(d.tint(m.view), 0.24)) }
        g.alpha = 1.0;
    }
    // What is leaving.
    if let Some((v, died)) = m.old {
        let p = progress(now, died, 0.0, LEAVE);
        let w = if matches!(v, View::Rest(_)) { m.w.v } else { m.size(v).0 };
        g.set(shift(-w / 2.0, 0.0) * base * zoom);
        let paged = matches!(v, View::Page(_)) && m.is_open();
        let k = 1.0 - 0.03 * p;
        let xf = if paged { shift(-m.dir * 18.0 * p, 0.0) } else { scale_at(k, w / 2.0, 80.0) };
        let gp: *mut Gfx = g;
        // SAFETY: as in Ctx::piece.
        unsafe { (*gp).piece((1.0 - p) * (1.0 - p), xf, 7.0 * p, |_| {
            let mut c = Ctx { g: &mut *gp, m, d, v, now, w, out: Some(p), i: 0, hits: None, ox: 0.0, oy: 0.0 };
            c.body();
            for (what, is) in [(Shared::Cover, true), (Shared::Ring, false)] {
                if m.slot(m.view, what).is_none() && let Some(s) = m.slot(v, what) { if is { c.cover(s) } else { c.ring(s) } }
            }
        }) }
    }
    // What is on.
    let w = if matches!(m.view, View::Rest(_)) { m.w.v } else { m.size(m.view).0 };
    g.set(shift(-w / 2.0, 0.0) * base * zoom);
    // What rests on the closed notch appears only as the body comes down.
    if matches!(m.view, View::Rest(_)) { g.alpha = ((m.h.v - 12.0) / 18.0).clamp(0.0, 1.0) }
    let mut c = Ctx { g, m, d, v: m.view, now, w, out: None, i: 0, hits: Some(hits), ox: W / 2.0 - w / 2.0, oy: m.y.v };
    c.full();
    c.g.alpha = 1.0;
    if let Some((light, from, last)) = d.turned && m.is_open() { turning(g, m, d, light, ((now - from) / 0.12).min((last + TURNED - now) / 0.25).clamp(0.0, 1.0) as f32, base * zoom) }
}
/// How long it stays on a page after the wheel stopped.
pub const TURNED: f64 = 1.3;
/// What the wheel turns, over the open page.
fn turning(g: &mut Gfx, m: &Model, d: &Data, light: bool, a: f32, xf: windows_numerics::Matrix3x2) {
    let (w, h, y) = (252.0, 40.0, m.h.v - 54.0 + 6.0 * (1.0 - a));
    let (x, v, icon) = (-w / 2.0, if light { d.light.v } else { d.shown_volume.v }.clamp(0.0, 1.0), if light { "sun" } else if d.muted || d.volume < 0.005 { "volume-x" } else { "volume-2" });
    let from = |a: f32, w2: f32| if m.rtl { x + w - a - w2 } else { x + a };
    g.set(xf);
    g.alpha = a;
    g.bar(x, y, w, h, h / 2.0, hex(0x24262d, 0.97));
    g.frame(x + 0.5, y + 0.5, w - 1.0, h - 1.0, h / 2.0 - 0.5, 1.0, white(0.10));
    g.icon(icon, from(15.0, 18.0), y + 11.0, 18.0, INK, false);
    let b = x + if m.rtl { 58.0 } else { 45.0 };
    g.bar(b, y + 17.0, 149.0, 6.0, 3.0, white(0.2));
    g.bar(b, y + 17.0, 149.0 * v, 6.0, 3.0, if d.muted && !light { white(0.4) } else { WHITE });
    g.text(&format!("{:.0}", if light { d.light.t.clamp(0.0, 1.0) } else { d.volume } * 100.0), from(w - 32.0, 0.0), y + 20.0, 13.0, 700, INK, At::Mid, 40.0);
    g.alpha = 1.0;
}

/// What the body surely covers, in whole pixels: its corners and edges are left out.
fn hollow(m: &Model, scale: f32, origin: (f32, f32)) -> Option<[i32; 4]> {
    let (w, h, y, r) = (m.w.v, m.h.v, m.y.v, m.r.v.max(0.0) + 1.0);
    let at = |v: f32, o: f32| (v + o) * scale;
    let top = if y > 0.01 || m.pill { at(y + r, origin.1) } else { 0.0 };
    let [l, t, r, b] = [at(W / 2.0 - w / 2.0, origin.0).ceil() as i32 + 1, top.ceil() as i32, at(W / 2.0 + w / 2.0, origin.0).floor() as i32 - 1, at(y + h - r, origin.1).floor() as i32];
    (r - l > 40 && b - t > 12 && l > 0 && t >= 0).then_some([l, t, r, b])
}
/// Of these boxes: what lies surely inside the body, and is the same there as in `content`, and what is on its edge.
pub fn parted(m: &Model, scale: f32, boxes: impl Iterator<Item = [i32; 4]>) -> (Vec<[i32; 4]>, Vec<[i32; 4]>) {
    let (mut inside, mut edge) = (vec![], vec![]);
    let both = |a: [i32; 4], b: [i32; 4]| [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])];
    const FAR: i32 = i32::MAX;
    for x in boxes {
        let Some([l, t, r, b]) = hollow(m, scale, (0.0, 0.0)).filter(|_| m.b.v <= 0.02) else { edge.push(x); continue };
        // Between the two round corners it reaches down to the last line.
        let (round, low) = (((m.r.v.max(0.0) + 1.0) * scale).ceil() as i32, (((m.y.v + m.h.v) * scale).floor() as i32 - 1).max(b));
        for (to, a) in [(true, [l, t, r, b]), (true, [l + round, b, r - round, low]), (false, [0, 0, FAR, t]), (false, [0, t, l, b]), (false, [r, t, FAR, b]), (false, [0, b, l + round, low]), (false, [r - round, b, FAR, low]), (false, [0, low, FAR, FAR])] {
            let a = both(a, x);
            if a[2] > a[0] && a[3] > a[1] { if to { inside.push(a) } else { edge.push(a) } }
        }
    }
    (inside, edge)
}
/// The page that is open, once more on the same picture, on which what was kept already lies again: only what moves by itself. What cannot be felt is not told again.
pub fn again(g: &mut Gfx, m: &Model, d: &Data, now: f64, scale: f32) {
    let zoom = scale_at(scale, 0.0, 0.0);
    g.alpha = 1.0;
    if m.view == View::Page(Page::Sky) {
        g.set(zoom);
        day::behind(g, m, d, now, 1.0, true);
        return g.lay();
    }
    let w = m.size(m.view).0;
    g.set(shift(-w / 2.0, 0.0) * shift(W / 2.0, m.y.v) * zoom);
    Ctx { g, m, d, v: m.view, now, w, out: None, i: 0, hits: None, ox: 0.0, oy: 0.0 }.movers();
}
/// After `content` that kept something: what lies over what moves, alone, as far as its box goes.
pub fn over(g: &mut Gfx, m: &Model, d: &Data, now: f64, scale: f32) -> windows::core::Result<()> {
    g.still.keeps = false;
    let Some(b) = g.still.low.map(|i| g.still.under[i].0) else { return Ok(()) };
    let to = g.target((b[2] - b[0]) as u32, (b[3] - b[1]) as u32)?;
    let w = m.size(m.view).0;
    unsafe { g.dc.SetTarget(&to); g.dc.BeginDraw(); g.dc.Clear(None) }
    g.alpha = 1.0;
    g.set(shift(-w / 2.0, 0.0) * shift(W / 2.0, m.y.v) * scale_at(scale, 0.0, 0.0) * shift(-b[0] as f32, -b[1] as f32));
    g.still.bare = true;
    Ctx { g, m, d, v: m.view, now, w, out: None, i: 0, hits: None, ox: 0.0, oy: 0.0 }.full();
    g.still.bare = false;
    unsafe { g.dc.EndDraw(None, None)?; g.dc.SetTarget(None) }
    g.still.over = Some((b, to));
    Ok(())
}
/// Cuts the body out of `content` and adds the shadow and the drop. The target must be cleared already.
pub fn compose(g: &mut Gfx, m: &Model, d: &Data, inner: &ID2D1Bitmap1, scale: f32, origin: (f32, f32), part: Option<[i32; 4]>) {
    let zoom = shift(origin.0, origin.1) * scale_at(scale, 0.0, 0.0);
    g.set(zoom);
    let (w, h, y, o) = (m.w.v, m.h.v, m.y.v, m.o.v.clamp(0.0, 1.0));
    if h < 1.0 && m.p.v < 0.01 { return }
    let cx = W / 2.0;
    if o > 0.01 {
        // A soft shadow from a few wide, faint tiles: the same on every GPU. Under the body nobody sees it, and drawing it there cost more than everything else.
        const N: i32 = 22;
        let shade = |g: &Gfx| for (blur, drop, spread, a) in [(56.0f32, 26.0, -12.0, 0.60), (18.0, 6.0, 0.0, 0.28)] {
            for i in 0..N {
                let grow = spread + blur * (0.5 - (i as f32 + 0.5) / N as f32) * 1.5;
                let bell = 1.0 - (2.0 * (i as f32 + 0.5) / N as f32 - 1.0).powi(2);
                let (sw, sh) = (w + 2.0 * grow, h + y + 2.0 * grow);
                if sw > 0.0 && sh > 0.0 { g.bar(cx - sw / 2.0, drop - grow, sw, sh, (m.r.v + grow).max(4.0), [0.0, 0.0, 0.0, a * o * bell * 1.5 / N as f32]) }
            }
        };
        match hollow(m, scale, origin) {
            Some([l, t, r, b]) => {
                let (all, far) = (((W + origin.0) * scale).ceil() as i32 + 1, ((H + origin.1) * scale).ceil() as i32 + 1);
                let p = part.unwrap_or([0, 0, all, far]);
                for a in [[0, 0, all, t], [0, t, l, b], [r, t, all, b], [0, b, all, far]] {
                    let a = [a[0].max(p[0]), a[1].max(p[1]), a[2].min(p[2]), a[3].min(p[3])];
                    if a[2] > a[0] && a[3] > a[1] { g.whole(a); shade(g); g.pop() }
                }
            }
            None => shade(g),
        }
    }
    if m.p.v > 0.01 {
        let (body, dot) = drop(cx + m.side() * (w / 2.0 + DROP), if m.pill { y.max(3.0) } else { 0.0 }, m.p.v, m.pill);
        g.fill(&body, BODY);
        g.dot(dot.0, dot.1, dot.2, lamp(&d.uses));
    }
    let s = if m.rtl { -1.0 } else { 1.0 };
    let b = m.b.v;
    if b > 0.02 {
        let (edge, r) = (cx + s * w / 2.0, 6.0 + 11.0 * b.clamp(0.0, 1.0));
        let (x, cy) = (cx + s * (w / 2.0 - 14.0 + b * 41.0), y + 18.0);
        g.dot(x, cy, r, BODY);
        if let Some(n) = shape::neck(edge, cy, x, r, s) { g.fill(&n, BODY) }
        let k = 0.5 + 0.5 * b;
        g.alpha = (b * 2.0 - 1.0).clamp(0.0, 1.0);
        let t = &d.timer;
        g.ring(x - 12.0 * k, cy - 12.0 * k, 24.0 * k, t.part(), 3.5 * k, TIMER, fade(TIMER, 0.3));
        g.alpha = 1.0;
    }
    if let Ok(path) = g.geometry(&shape::notch(cx, w, h, m.r.v.max(0.0), m.e.v, y)) { g.stencil(&path, inner, 1.0 / scale) }
    let k = 1.0 - (h - LINE.1) / 9.0;
    if k > 0.0 && let Some((part, tint)) = d.line() { let t = line_mark(w, h, part, m.rtl); g.bar(cx + t[0], y + t[1], t[2], t[3], t[3] / 2.0, fade(tint, k.min(1.0))) }
}
/// How large a message is for what it says.
pub fn toast(d: &Data) -> (f32, f32) {
    let Some(t) = d.pile.all.last() else { return (360.0, 72.0) };
    if d.veil { (360.0, 72.0) } else if d.code.is_some() { (470.0, 84.0) } else if d.pile.all.len() > 1 { (420.0, 76.0) } else if t.body.chars().count() > 44 { (470.0, 88.0) } else { ((190.0 + 8.0 * t.body.chars().count().max(t.title.chars().count() + 6) as f32).clamp(330.0, 470.0), 74.0) }
}
/// How wide the island is to say who uses the camera. Letters differ, and there is room for all.
pub fn using(d: &Data, rtl: bool) -> f32 { (84.0 + noon::gear::sentence(&d.uses, rtl).chars().count() as f32 * 8.6).clamp(250.0, 460.0) }
/// The little drop: its shape at rest and the dot in it, the middle at `cx`. `k`: how far it is out.
pub fn drop(cx: f32, y: f32, k: f32, pill: bool) -> (Vec<shape::Seg>, (f32, f32, f32)) {
    let up = (1.0 - k) * 18.0;
    if pill { return (shape::tile(cx - 9.0, y - up, 18.0, 18.0, 9.0), (cx, y + 9.0 - up, 3.8)) }
    (shape::notch(cx, 20.0, 15.0, 9.0, 4.0, y - up), (cx, y + 6.6 - up, 3.8))
}
/// Where the coloured part of the resting line is, from its middle: left, top, width, height.
pub fn line_mark(w: f32, h: f32, part: f32, rtl: bool) -> [f32; 4] {
    let (all, t) = (w - 14.0, 2.0);
    let l = (all * part.clamp(0.0, 1.0)).max(t);
    [if rtl { all / 2.0 - l } else { -all / 2.0 }, (h - t) / 2.0, l, t]
}
