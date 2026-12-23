//! Paints the notch. Every number here comes from the approved prototype, measured in its own units (1 unit = 1 pixel at 100%).
use crate::gfx::*;
use noon::model::*;
use noon::motion::*;
use noon::shape;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

pub const W: f32 = 920.0;
pub const H: f32 = 360.0;
pub const TIMER: Rgba = hex(0xff7f5c, 1.0);
const GREEN: Rgba = hex(0x5fd08a, 1.0);
const RED: Rgba = hex(0xff6b57, 1.0);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act { Go(Page), Play, Next, Prev, Seek, Timer, Mode(u8), Ruler, Update,
    /// Back to the screenshots at hand; one of them; and what can be done with the last.
    Shots, Shot(u8), Edit, Keep, Clear, Way(u8), Cancel }
#[derive(Clone, Copy)]
pub struct Hit { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub act: Act }

pub struct Media { pub title: String, pub artist: String, pub pos: f32, pub dur: f32, pub playing: bool, pub art: Option<ID2D1Bitmap1>, pub tint: Rgba }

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
    pub hover: Option<Act>, pub down: Option<Act>,
}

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
            View::Hud(_) => GREEN,
            _ => self.media.as_ref().map_or(hex(0x8fb4ff, 1.0), |m| m.tint),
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
    /// Playing: a moving wave. Paused: it settles into a straight line.
    fn progress(&mut self, x: f32, y: f32, w: f32) {
        let Some(m) = self.d.media.as_ref() else { return };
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
    fn header(&mut self) {
        let k = if self.m.dir != 0.0 { SNAPPY.at(progress(self.now, self.m.born, 0.0, 0.42)) } else { 1.0 };
        let before = match self.m.old { Some((View::Page(p), _)) => Some(p), _ => self.m.prev_page };
        let mut a = 12.0;
        for p in PAGES {
            let (icon, label) = match p { Page::Home => ("house", if self.m.rtl { "בית" } else { "Home" }), Page::Music => ("music", if self.m.rtl { "מוזיקה" } else { "Music" }), Page::Focus => ("timer", if self.m.rtl { "מיקוד" } else { "Focus" }) };
            let on = if View::Page(p) == self.v { k } else if before == Some(p) && self.m.dir != 0.0 { 1.0 - k } else { 0.0 };
            let tw = self.g.width(label, 12.5, 600);
            let w = 32.0 + on * (tw + 5.0);
            let x = self.x(a, w);
            let hot = self.d.hover == Some(Act::Go(p));
            self.g.bar(x, 11.0, w, 28.0, 14.0, white(0.13 * on.clamp(0.0, 1.0)));
            let c = if on > 0.5 || hot { WHITE } else { MUTE };
            self.g.icon(icon, self.x(a + 8.5, 15.0), 17.5, 15.0, c, false);
            if on > 0.15 { self.start(label, a + 29.5, 25.0, 12.5, 600, fade(c, ((on - 0.15) / 0.85).clamp(0.0, 1.0)), tw * on.min(1.0) + 1.0); }
            self.hit(x, 8.0, w, 34.0, Act::Go(p));
            a += w + 2.0;
        }
        if self.d.update.is_some() {
            let label = if self.m.rtl { "עדכון" } else { "Update" };
            let w = self.g.width(label, 12.5, 600) + 38.0;
            let x = self.x(a + 6.0, w);
            self.g.bar(x, 11.0, w, 28.0, 14.0, fade(GREEN, if self.d.hover == Some(Act::Update) { 0.34 } else { 0.2 }));
            self.g.icon("download", self.x(a + 15.0, 14.0), 18.0, 14.0, GREEN, false);
            self.start(label, a + 34.0, 25.0, 12.5, 600, GREEN, w);
            self.hit(x, 8.0, w, 34.0, Act::Update);
        }
        if let Some(s) = self.d.shots.last() {
            let (over, w) = (self.d.hover == Some(Act::Shots), 34.0);
            let x = self.x(a + if self.d.update.is_some() { self.g.width(if self.m.rtl { "עדכון" } else { "Update" }, 12.5, 600) + 54.0 } else { 8.0 }, w);
            if let Some(b) = &s.art { self.g.photo(b, x, 13.5, w, 23.0, 6.0) }
            self.g.frame(x + 0.6, 14.1, w - 1.2, 21.8, 5.6, 1.2, white(if over { 0.9 } else { 0.35 }));
            self.hit(x - 5.0, 8.0, w + 10.0, 34.0, Act::Shots);
        }
        let mut e = 20.0;
        if self.d.battery.is_some() { self.battery(if self.m.rtl { e } else { self.w - e - 25.0 }, 19.0, INK); e += 35.0 }
        e += self.end(&self.d.clock, e, 24.0, 13.0, 600, INK) + 10.0;
        self.end(&self.d.date, e, 24.0, 13.0, 500, MUTE);
    }
    fn sep(&mut self, a: f32) { let x = self.x(a, 1.0); self.piece(How::Glow, x, 130.0, |c| c.g.bar(x, 55.0, 1.0, 151.0, 0.0, white(0.11))) }

    fn home(&mut self) {
        let s = self.m.slot(self.v, Shared::Cover).unwrap();
        if self.d.media.is_some() { self.halo(s) }
        let x = self.x(147.0, 128.0);
        self.piece(How::Rise, x + 64.0, 130.0, |c| match &c.d.media {
            Some(m) => {
                c.start(&m.title, 147.0, 90.5, 16.0, 700, INK, 130.0);
                c.start(&m.artist, 147.0, 110.0, 13.0, 400, MUTE, 130.0);
                c.progress(x, 128.8, 128.0);
                c.transport(x + 64.0, 165.8, false);
            }
            None => {
                c.start(if c.m.rtl { "שקט כאן" } else { "All quiet" }, 147.0, 120.0, 16.0, 700, INK, 130.0);
                c.start(if c.m.rtl { "הפעל מוזיקה" } else { "Play something" }, 147.0, 141.0, 13.0, 400, MUTE, 130.0);
            }
        });
        self.sep(293.2);
        self.piece(How::Rise, self.x(400.0, 0.0), 130.0, |c| {
            c.start(&c.d.weekday, 312.0, 80.0, 14.0, 700, hex(0xff8a78, 1.0), 190.0);
            c.start(&c.d.day, 311.0, 124.0, 60.0, 700, INK, 190.0);
            c.start(&c.d.month, 312.0, 168.0, 14.0, 600, INK, 190.0);
            c.start(&c.d.hebrew, 312.0, 189.0, 13.0, 400, MUTE, 190.0);
        });
        self.sep(516.8);
        let x = self.x(546.0, 74.0);
        self.piece(How::Rise, x + 37.0, 130.0, |c| {
            let (f, t, col, label) = match c.d.battery {
                Some((v, ch)) => (v as f32 / 100.0, v.to_string(), if v <= 20 && !ch { RED } else { GREEN }, if ch { if c.m.rtl { "בטעינה" } else { "Charging" } } else if c.m.rtl { "סוללה" } else { "Battery" }),
                None => (c.d.volume, format!("{:.0}", c.d.volume * 100.0), hex(0x6aa8ff, 1.0), if c.m.rtl { "ווליום" } else { "Volume" }),
            };
            c.g.ring(x, 82.0, 74.0, f, 6.0, col, white(0.14));
            c.g.text(&t, x + 37.0, 119.0, 21.0, 700, INK, At::Mid, 70.0);
            c.g.text(label, x + 37.0, 176.0, 13.0, 400, MUTE, At::Mid, 90.0);
        });
    }
    fn music(&mut self) {
        let s = self.m.slot(self.v, Shared::Cover).unwrap();
        if self.d.media.is_some() { self.halo(s) }
        let w = 262.0;
        let x = self.x(188.0, w);
        self.piece(How::Rise, x + w / 2.0, 135.0, |c| match &c.d.media {
            Some(m) => {
                c.start(&m.title, 188.0, 81.4, 20.0, 700, INK, w);
                c.start(&m.artist, 188.0, 104.0, 14.0, 400, MUTE, w);
                c.progress(x, 123.0, w);
                c.g.text(&mmss(m.pos), x, 148.0, 11.5, 600, MUTE, At::Left, 60.0);
                c.g.text(&mmss(m.dur), x + w, 148.0, 11.5, 600, MUTE, At::Right, 60.0);
                c.transport(x + w / 2.0, 181.0, true);
            }
            None => {
                c.start(if c.m.rtl { "לא מתנגן כלום" } else { "Nothing playing" }, 188.0, 122.0, 20.0, 700, INK, w);
                c.start(if c.m.rtl { "Spotify, YouTube או כל נגן אחר" } else { "Spotify, YouTube or any player" }, 188.0, 147.0, 13.5, 400, MUTE, w);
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
                let x = if self.m.rtl { 13.0 } else { self.w - 38.0 };
                self.piece(How::Rise, x + 12.5, 18.0, |c| {
                    let t = c.d.tint(c.v);
                    for i in 0..5 { let h = 3.0 + 13.0 * c.d.eq[i].clamp(0.0, 1.0); c.g.bar(x + i as f32 * 5.5, 18.0 - h / 2.0, 3.0, h, 1.5, t) }
                });
            }
            Rest::Timer => self.piece(How::Rise, self.x(self.w - 30.0, 0.0), 18.0, |c| { c.end(&mmss(c.d.timer.shown()), 14.0, 18.0, 13.5, 600, TIMER); }),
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
                self.piece(How::Pop, x + 15.0, 26.0, |c| { c.g.ring(x, 11.0, 30.0, c.d.count / 3.0, 3.0, hex(0xff9a62, 1.0), white(0.18)); c.g.text(&format!("{:.0}", c.d.count.max(0.01).ceil()), x + 15.0, 26.0, 14.0, 700, INK, At::Mid, 30.0); });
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
            c.hit(x, 14.0, w, h, act);
        });
    }
    fn shots(&mut self) {
        let (n, rtl) = (self.d.shots.len(), self.m.rtl);
        if n > 1 {
            // The newest first.
            let mut a = 14.0;
            for i in (0..n).rev() { let w = self.d.shots[i].wide(crate::snap::TALL, EACH); let x = self.x(a, w); self.small(i, x, w); a += w + 8.0 }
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
        let (room, words) = (self.w - 64.0 - edit - 8.0 - a, self.x(a, self.w - 64.0 - edit - 8.0 - a));
        self.piece(How::Rise, self.x(a + 70.0, 0.0), 52.0, |c| {
            c.hit(words, 14.0, room, 76.0, Act::Shot(0));
            let t = |h: &'static str, e: &'static str| if rtl { h } else { e };
            c.start(match c.d.done { (true, true) => t("הועתק ונשמר", "Copied and saved"), (true, false) => t("הצילום הועתק", "Copied"), (false, true) => t("הצילום נשמר", "Saved"), _ => t("הצילום כאן", "Your screenshot") }, a, 32.0, 16.0, 600, INK, 150.0);
            let two = if c.d.done.1 { [t("בתיקיית צילומי", "In the Screenshots"), t("המסך", "folder")] } else { [t("לוחצים כדי לערוך,", "Click to edit,"), t("או גוררים החוצה", "or drag it out")] };
            for (i, s) in two.into_iter().enumerate() { c.start(s, a, 53.0 + 18.5 * i as f32, 13.5, 400, MUTE, 150.0); }
        });
        let x = self.x(self.w - 58.0, 44.0);
        self.piece(How::Rise, x + 22.0, 52.0, |c| { c.g.bar(x, 30.0, 44.0, 44.0, 14.0, white(if c.d.hover == Some(Act::Keep) { 0.15 } else { 0.08 })); let d = if c.d.down == Some(Act::Keep) { 1.0 } else { 0.0 }; c.g.icon(if c.d.done.1 { "check" } else { "download" }, x + 12.0 + d, 42.0 + d, 20.0 - 2.0 * d, INK, false); c.hit(x, 26.0, 47.0, 52.0, Act::Keep) });
        let w = edit;
        let x = self.x(self.w - 64.0 - w, w);
        self.piece(How::Pop, x + w / 2.0, 52.0, |c| {
            let d = if c.d.down == Some(Act::Edit) { 1.2 } else { 0.0 };
            c.g.bar(x + d, 30.0 + d, w - 2.0 * d, 44.0 - 2.0 * d, 14.0, if c.d.hover == Some(Act::Edit) { WHITE } else { hex(0xe9ebef, 1.0) });
            c.g.icon("pencil", if rtl { x + w - 16.0 - 18.0 } else { x + 16.0 }, 43.0, 18.0, hex(0x0c0d11, 1.0), false);
            c.g.text(name, if rtl { x + w - 42.0 } else { x + 42.0 }, 52.0, 15.0, 600, hex(0x0c0d11, 1.0), if rtl { At::Right } else { At::Left }, 120.0);
            c.hit(x, 26.0, w, 52.0, Act::Edit);
        });
    }
    fn body(&mut self) {
        match self.v {
            View::Page(p) => {
                if self.m.from_rest && self.out.is_none() { let w = self.w; self.piece(How::Rise, w / 2.0, 25.0, |c| c.header()) } else if self.out.is_none() || !self.m.is_open() { self.header() }
                match p { Page::Home => self.home(), Page::Music => self.music(), Page::Focus => self.focus() }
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

/// How wide each is at most when there are a few.
const EACH: f32 = 108.0;
/// How wide the island has to be for the screenshots at hand.
pub fn shots(d: &Data) -> f32 {
    match &d.shots[..] { [] => 470.0, [s] => 340.0 + s.wide(crate::snap::TALL, crate::snap::WIDE), all => (70.0 + all.iter().map(|s| s.wide(crate::snap::TALL, EACH) + 8.0).sum::<f32>()).max(300.0) }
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
        g.glow(if m.rtl { W * 0.76 } else { W * 0.24 }, -36.0, 420.0, 210.0, fade(d.tint(m.view), 0.24));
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
    c.body();
    for (what, is) in [(Shared::Cover, true), (Shared::Ring, false)] {
        let Some(s) = m.shared(what, now) else { continue };
        if m.fly[what as usize].is_some() { if is { c.cover(s) } else { c.ring(s) } } else { let mid = (s.x + w / 2.0 + s.s / 2.0, s.y + s.s / 2.0); c.i = 0; c.piece(How::Rise, mid.0, mid.1, |c| if is { c.cover(s) } else { c.ring(s) }) }
    }
    c.g.alpha = 1.0;
}

/// Cuts the body out of `content` and adds the shadow and the drop. The target must be cleared already.
pub fn compose(g: &mut Gfx, m: &Model, d: &Data, inner: &ID2D1Bitmap1, scale: f32, origin: (f32, f32)) {
    let zoom = scale_at(scale, 0.0, 0.0) * shift(origin.0, origin.1);
    g.set(zoom);
    let (w, h, y, o) = (m.w.v, m.h.v, m.y.v, m.o.v.clamp(0.0, 1.0));
    if h < 1.0 { return }
    let cx = W / 2.0;
    if o > 0.01 {
        // A soft shadow from a few wide, faint tiles: cheap, and the same on every GPU.
        const N: i32 = 22;
        for (blur, drop, spread, a) in [(56.0f32, 26.0, -12.0, 0.60), (18.0, 6.0, 0.0, 0.28)] {
            for i in 0..N {
                let grow = spread + blur * (0.5 - (i as f32 + 0.5) / N as f32) * 1.5;
                let bell = 1.0 - (2.0 * (i as f32 + 0.5) / N as f32 - 1.0).powi(2);
                let (sw, sh) = (w + 2.0 * grow, h + y + 2.0 * grow);
                if sw > 0.0 && sh > 0.0 { g.bar(cx - sw / 2.0, drop - grow, sw, sh, (m.r.v + grow).max(4.0), [0.0, 0.0, 0.0, a * o * bell * 1.5 / N as f32]) }
            }
        }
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
/// Where the coloured part of the resting line is, from its middle: left, top, width, height.
pub fn line_mark(w: f32, h: f32, part: f32, rtl: bool) -> [f32; 4] {
    let (all, t) = (w - 14.0, 2.0);
    let l = (all * part.clamp(0.0, 1.0)).max(t);
    [if rtl { all / 2.0 - l } else { -all / 2.0 }, (h - t) / 2.0, l, t]
}
