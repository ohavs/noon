//! What plays: the cassette, and the row of everything that can play.
use super::*;
use noon::players::{self, REELS, TAPE};

/// A program that can play. Its picture comes from aside, and is asked for once.
#[derive(Default)]
pub struct Band { pub id: String, pub name: String, pub title: String, pub on: bool, pub sign: Option<crate::gfx::Pixels>, pub art: Option<ID2D1Bitmap1>, pub asked: bool }

pub(super) const SIDE: f32 = 18.0;
pub(super) const TOP: f32 = 62.0;
/// Where the words beside the cassette begin.
pub(super) const PAST: f32 = SIDE + TAPE.0 + 24.0;
const WORDS: Rgba = hex(0x22201b, 1.0);
/// So much higher the page is with the row.
pub const ROW: f32 = 58.0;

impl Ctx<'_> {
    pub(super) fn deck(&mut self) {
        let x = self.x(SIDE, TAPE.0);
        let (cx, cy, t) = (x + TAPE.0 / 2.0, TOP + TAPE.1 / 2.0, self.d.tint(self.v));
        if self.d.media.is_some() { self.piece(How::Glow, cx, cy, |c| c.g.glow(cx, cy, 210.0, 150.0, fade(t, 0.4))) }
        self.piece(How::Rise, cx, cy, |c| c.tape(x, TOP));
        let a = PAST;
        let (x, y, w) = self.song_at();
        self.piece(How::Rise, x + w / 2.0, cy, |c| match &c.d.media {
            Some(m) => {
                c.start(&m.title, a, TOP + 24.0, 22.0, 700, INK, w);
                c.start(&m.artist, a, TOP + 50.0, 15.0, 400, MUTE, w);
                c.progress(x, y, w);
                c.g.text(&mmss(m.pos), x, TOP + 99.0, 12.0, 600, MUTE, At::Left, 60.0);
                c.g.text(&mmss(m.dur), x + w, TOP + 99.0, 12.0, 600, MUTE, At::Right, 60.0);
                c.transport(x + w / 2.0, TOP + 144.0, true);
            }
            None => {
                c.start(if c.m.rtl { "לא מתנגן כלום" } else { "Nothing playing" }, a, TOP + 80.0, 20.0, 700, INK, w);
                c.start(if c.m.rtl { "\u{200f}Spotify, YouTube או כל נגן אחר" } else { "Spotify, YouTube or any player" }, a, TOP + 106.0, 13.5, 400, MUTE, w);
            }
        });
    }
    fn tape(&mut self, x: f32, y: f32) {
        let (w, h) = TAPE;
        let (at, title, tint) = match &self.d.media { Some(m) => (if m.dur > 0.0 { m.pos / m.dur } else { 0.0 }, m.title.as_str(), m.tint), None => (0.0, "", hex(0xff9a62, 1.0)) };
        self.g.slope(x, y, w, h, 14.0, hex(0x3c404d, 1.0), hex(0x23262f, 1.0));
        self.g.line((x + 14.0, y + 0.8), (x + w - 14.0, y + 0.8), 1.2, white(0.22));
        for (a, b) in [(9.0, 9.0), (w - 9.0, 9.0), (9.0, h - 9.0), (w - 9.0, h - 9.0)] { self.g.dot(x + a, y + b, 3.4, hex(0x14161c, 1.0)); self.g.line((x + a - 1.8, y + b), (x + a + 1.8, y + b), 1.0, hex(0x5b6070, 1.0)) }
        // The label: paper, a line to write on, and three stripes in the colours of the cover.
        let s = players::stripes([tint[0], tint[1], tint[2]]).map(|[r, g, b]| [r, g, b, 1.0]);
        self.g.tile(x + 16.0, y + 14.0, 258.0, 122.0, 10.0, hex(0xf6efe2, 1.0));
        for (i, (t, h)) in [(56.0, 14.0), (70.0, 14.0), (84.0, 38.0)].into_iter().enumerate() { self.g.block_of(x + 16.0, y + t, 258.0, h, s[i]) }
        self.g.line((x + 30.0, y + 49.0), (x + 260.0, y + 49.0), 1.0, hex(0xc9bfab, 1.0));
        let rtl = self.m.rtl;
        let (tx, ta) = if rtl { (x + w - 32.0, At::Right) } else { (x + 32.0, At::Left) };
        self.g.text(title, tx, y + 34.0, 16.0, 700, WORDS, ta, 196.0);
        self.g.text("A", if rtl { x + 38.0 } else { x + w - 38.0 }, y + 34.0, 19.0, 700, s[0], At::Mid, 30.0);
        // The window, and in it the reels.
        let edge = hex(0x1d2028, 1.0);
        self.g.tile(x + 62.0, y + 58.0, 166.0, 60.0, 16.0, edge);
        let (l, r) = players::wound(at);
        self.g.clip(x + 78.0, y + 66.0, 134.0, 44.0, |g| {
            g.block_of(x + 78.0, y + 66.0, 134.0, 44.0, hex(0x0e1015, 1.0));
            for (cx, r) in [(x + REELS.0, l), (x + REELS.1, r)] {
                let cy = y + REELS.2;
                g.dot(cx, cy, r, hex(0x4b3126, 1.0));
                g.dot(cx, cy, r - 1.2, hex(0x3a241c, 1.0));
                if r > 24.0 { for k in [6.0, 11.0] { if r - k > 17.0 { g.dot(cx, cy, r - k, hex(0x4b3126, 1.0)); g.dot(cx, cy, r - k - 1.0, hex(0x3a241c, 1.0)) } } }
            }
        });
        self.hubs(x, y);
        // The window has round corners; a cut along them for every frame would cost more than drawing them over.
        self.g.frame(x + 75.75, y + 63.75, 138.5, 48.5, 12.25, 4.5, edge);
        self.g.line((x + 84.0, y + 70.5), (x + 122.0, y + 70.5), 3.0, white(0.16));
        // Where the machine takes hold of it.
        let foot = [shape::Seg::M((x + 58.0, y + h)), shape::Seg::L((x + 67.0, y + 150.0)), shape::Seg::L((x + 223.0, y + 150.0)), shape::Seg::L((x + 232.0, y + h)), shape::Seg::Z];
        self.g.fill(&foot, hex(0x1a1c23, 1.0));
        self.g.line((x + 68.0, y + 150.0), (x + 222.0, y + 150.0), 1.0, white(0.1));
        for a in [92.0, 198.0] { self.g.dot(x + a, y + 168.0, 6.0, hex(0x0b0c11, 1.0)) }
        for a in [122.0, 168.0] { self.g.tile(x + a - 4.0, y + 164.0, 8.0, 8.0, 2.0, hex(0x0b0c11, 1.0)) }
    }
    pub(super) fn turns(&self) -> bool { self.d.tape && !self.m.calm && self.d.media.as_ref().is_some_and(|m| m.playing) }
    /// The two middles of the reels: all that turns.
    pub(super) fn hubs(&mut self, x: f32, y: f32) {
        let on = self.turns();
        // Everything is wound to the same side in both languages: that is how a cassette is.
        let turn = if on { -(self.now * std::f64::consts::TAU / 3.4).rem_euclid(std::f64::consts::TAU) as f32 } else { 0.0 };
        for cx in [x + REELS.0, x + REELS.1] {
            let cy = y + REELS.2;
            if on { self.g.beneath(cx - 14.5, cy - 14.5, 29.0, 29.0) }
            let g = &self.g;
            g.dot(cx, cy, 14.0, hex(0xf4eee4, 1.0));
            g.dot(cx, cy, 8.5, hex(0x1b1d24, 1.0));
            for i in 0..6 {
                let a = turn + i as f32 * std::f32::consts::FRAC_PI_3;
                let at = |a: f32, r: f32| (cx + a.cos() * r, cy + a.sin() * r);
                g.line(at(a, 7.6), at(a, 6.0), 2.8, hex(0xf4eee4, 1.0));
                let b = a + std::f32::consts::FRAC_PI_6;
                g.line(at(b, 11.6), at(b, 10.4), 2.0, hex(0x1b1d24, 0.85));
            }
        }
    }
    /// Left edge and width of its button.
    fn seat(&self, i: usize) -> (f32, f32) {
        let n = self.d.bands.len();
        let w = (self.w - 32.0 - (n - 1) as f32 * 8.0) / n as f32;
        (self.x(16.0 + i as f32 * (w + 8.0), w), w)
    }
    /// Three small bars: whether it plays shows also without words.
    fn plays(&mut self, i: usize, y: f32) {
        let ((x, w), on, calm) = (self.seat(i), self.d.bands[i].on, self.m.calm);
        let bx = if self.m.rtl { x + 12.0 } else { x + w - 12.0 - 14.0 };
        let tint = if !on { hex(0x7c818e, 1.0) } else if i == self.d.who { self.d.tint(self.v) } else { hex(0xc3c6cf, 1.0) };
        if on && !calm { self.g.beneath(bx - 1.0, y + 14.0, 16.0, 18.0) }
        for j in 0..3 {
            let h = if !on { 4.0 } else if calm { [9.0, 15.0, 11.0][j] } else { 4.0 + 12.0 * (0.5 + 0.5 * ((self.now * 7.8 + j as f64 * 2.1 + i as f64).sin() as f32)) };
            self.g.bar(bx + j as f32 * 5.5, y + 23.0 - h / 2.0, 3.0, h, 1.5, tint);
        }
    }
    /// The small bars of all that play now.
    pub(super) fn small_bars(&mut self) {
        let n = self.d.bands.len();
        if n < 2 || self.m.calm { return }
        let y = self.m.size(self.v).1 - ROW;
        for i in 0..n { if self.d.bands[i].on && self.seat(i).1 >= 128.0 { self.plays(i, y) } }
    }
    /// Everything that can play, one beside the other. The one that is shown stands out.
    pub(super) fn row(&mut self, y: f32) {
        let n = self.d.bands.len();
        if n < 2 { return }
        for i in 0..n {
            let (x, w) = self.seat(i);
            self.piece(How::Rise, x + w / 2.0, y + 23.0, |c| {
                let (b, act, rtl) = (&c.d.bands[i], Act::Player(i as u8), c.m.rtl);
                let k = if c.d.down == Some(act) { 1.2 } else { 0.0 };
                c.g.tile(x + k, y + k, w - 2.0 * k, 46.0 - 2.0 * k, 16.0, white(if i == c.d.who { 0.17 } else if c.d.hover == Some(act) { 0.12 } else { 0.07 }));
                let px = if rtl { x + w - 8.0 - 30.0 } else { x + 8.0 };
                match &b.art {
                    Some(a) => c.g.image(a, px, y + 8.0, 30.0, 30.0),
                    None => { c.g.tile(px, y + 8.0, 30.0, 30.0, 9.0, hex(noon::toast::colour(&b.id), 1.0)); if let Some(l) = b.name.chars().find(|c| c.is_alphanumeric()) { c.g.text(&l.to_uppercase().to_string(), px + 15.0, y + 23.0, 15.0, 700, WHITE, At::Mid, 26.0); } }
                }
                let tight = w < 128.0;
                let room = w - 47.0 - if tight { 8.0 } else { 34.0 };
                let (tx, at) = if rtl { (px - 9.0, At::Right) } else { (px + 39.0, At::Left) };
                c.g.text(&b.name, tx, y + 15.5, 14.0, 600, INK, at, room);
                c.g.text(&b.title, tx, y + 32.0, 12.5, 500, MUTE, at, room);
                c.hit(x, y - 4.0, w, 54.0, act);
                if !tight { c.plays(i, y) }
            });
        }
    }
}
