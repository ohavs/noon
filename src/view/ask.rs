//! The search: a line to write in and what goes with it, or the programs that are used most while nothing is written.
use super::*;
use noon::field::Field;

/// What stands before a line: a sign on a colour, a program by its number, or a file.
pub enum Sign { Icon(&'static str, u32), Program(u16), File(String, bool) }
/// Something found. `large`: the answer to a sum.
pub struct Row { pub sign: Sign, pub name: String, pub sub: String, pub large: bool }
#[derive(Default)]
pub struct Ask {
    pub field: Field, pub typing: bool, pub rows: Vec<Row>, pub sel: usize,
    /// The programs that are used most, by number and name; and the pictures that came already.
    pub used: Vec<(u16, String)>, pub signs: Vec<(u16, String, Option<ID2D1Bitmap1>)>,
    /// There was an answer to what is written now, so nothing found means that there is nothing.
    pub sure: bool,
}
pub const ORANGE: u32 = 0xc2571d;
pub const GREY: u32 = 0x4b5163;
const SIDE: f32 = 18.0;
const HEAD: f32 = 62.0;
const EACH: f32 = 54.0;
/// So many programs are shown while nothing is written.
pub const USED: usize = 8;
impl Ask {
    pub fn blank(&self) -> bool { self.field.text.trim().is_empty() }
    pub fn size(&self) -> (f32, f32) { (620.0, HEAD + if self.blank() { 106.0 } else if self.rows.is_empty() { 60.0 } else { self.rows.len() as f32 * EACH + 12.0 }) }
}
impl Ctx<'_> {
    pub(super) fn search(&mut self) {
        let rtl = self.m.rtl;
        self.piece(How::Rise, self.w / 2.0, 34.0, |c| {
            c.g.icon("search", c.x(SIDE + 4.0, 22.0), 23.0, 22.0, MUTE, false);
            let key = "Ctrl+Alt+Space";
            let kw = c.g.width(key, 12.5, 600) + 18.0;
            let room = c.w - 2.0 * SIDE - 38.0 - kw - 14.0;
            let kx = c.far(SIDE, kw);
            c.g.bar(kx, 22.0, kw, 24.0, 9.0, white(0.1));
            c.g.text(key, kx + kw / 2.0, 34.0, 12.5, 600, hex(0xc3c6cf, 1.0), At::Mid, kw);
            let k = &c.d.kit.ask;
            c.line(&k.field, c.x(SIDE + 38.0, room), 34.0, room, 21.0, k.typing, if rtl { "תוכנה, קובץ, הגדרה או חישוב" } else { "A program, a file, a setting or a sum" });
            c.hit(SIDE, 12.0, c.w - 2.0 * SIDE, 44.0, Act::Ask);
        });
        let k = &self.d.kit.ask;
        if k.blank() { for i in 0..k.used.len().min(USED) { self.often(i) } return }
        if k.rows.is_empty() {
            if !k.sure { return }
            let (mid, s) = (self.w / 2.0, if rtl { "לא נמצא. אפשר לנסות שם של תוכנה, קובץ או הגדרה" } else { "Nothing found. Try the name of a program, a file or a setting" });
            return self.piece(How::Rise, mid, 86.0, |c| { c.g.text(s, mid, HEAD + 26.0, 14.5, 500, MUTE, At::Mid, c.w - 40.0); });
        }
        for i in 0..k.rows.len() { self.found(i) }
    }
    /// The picture of a program, or its first letter until that comes.
    fn program(&mut self, n: u16, name: &str, x: f32, y: f32, s: f32) {
        match self.d.kit.ask.signs.iter().find(|a| a.0 == n) {
            Some((_, _, Some(b))) => self.g.image(b, x, y, s, s),
            // Nothing jumps: the letter only shows when there is no picture at all.
            None => self.g.tile(x, y, s, s, s * 0.31, white(0.06)),
            Some((_, key, None)) => { self.g.tile(x, y, s, s, s * 0.31, hex(noon::toast::colour(key), 1.0)); if let Some(l) = name.chars().find(|c| c.is_alphanumeric()) { self.g.text(&l.to_uppercase().to_string(), x + s / 2.0, y + s / 2.0, s * 0.46, 700, WHITE, At::Mid, s); } }
        }
    }
    fn often(&mut self, i: usize) {
        let w = (self.w - 2.0 * 12.0) / USED as f32;
        let x = self.x(12.0 + i as f32 * w, w);
        self.piece(How::Rise, x + w / 2.0, HEAD + 46.0, |c| {
            let (n, name) = &c.d.kit.ask.used[i];
            let over = c.d.hover == Some(Act::Used(i as u8));
            if over { c.g.tile(x + 2.0, HEAD, w - 4.0, 94.0, 18.0, white(0.07)) }
            let s = if over && c.d.down == Some(Act::Used(i as u8)) { 43.0 } else { 46.0 };
            c.program(*n, name, x + (w - s) / 2.0, HEAD + 10.0 + (46.0 - s) / 2.0, s);
            let few = if c.g.width(name, 12.5, 600) > w - 4.0 { noon::find::brief(name) } else { name };
            // A little smaller is better than cut.
            let size = [12.5, 12.0, 11.5, 11.0].into_iter().find(|s| c.g.width(few, *s, 600) <= w - 2.0).unwrap_or(12.5);
            c.g.text(&short(c.g, few, size, 600, w - 4.0), x + w / 2.0, HEAD + 74.0, size, 600, INK, At::Mid, w);
            c.hit(x, HEAD, w, 94.0, Act::Used(i as u8));
        });
    }
    fn found(&mut self, i: usize) {
        let (x, w, y) = (10.0, self.w - 20.0, HEAD + i as f32 * EACH);
        self.piece(How::Rise, self.w / 2.0, y + EACH / 2.0, |c| {
            let (k, rtl, act) = (&c.d.kit.ask, c.m.rtl, Act::Take(i as u8));
            let (o, on, cy) = (&k.rows[i], k.sel == i, y + EACH / 2.0 - 1.0);
            if on || c.d.hover == Some(act) { c.g.tile(x, y, w, EACH - 2.0, 16.0, white(if on { 0.13 } else { 0.06 })) }
            c.hit(x, y, w, EACH, act);
            let sx = c.x(SIDE + 2.0, 36.0);
            match &o.sign {
                Sign::Icon(icon, of) => { c.g.tile(sx, cy - 18.0, 36.0, 36.0, 11.0, hex(*of, 1.0)); c.g.icon(icon, sx + 8.5, cy - 9.5, 19.0, WHITE, false) }
                Sign::Program(n) => c.program(*n, &o.name, sx, cy - 18.0, 36.0),
                Sign::File(p, dir) => kit::doc(c.g, sx + 4.0, cy - 17.0, 34.0, p, *dir, 1.0),
            }
            let mut room = w - 72.0;
            if on {
                let kw = 13.0 + 6.0 + c.g.width("Enter", 12.5, 600) + 18.0;
                let kx = c.far(SIDE + 2.0, kw);
                c.g.bar(kx, cy - 12.0, kw, 24.0, 9.0, white(0.1));
                c.g.text("Enter", if rtl { kx + kw - 9.0 } else { kx + 9.0 }, cy, 12.5, 600, hex(0xc3c6cf, 1.0), if rtl { At::Right } else { At::Left }, kw);
                c.g.icon("corner-down-left", if rtl { kx + 9.0 } else { kx + kw - 22.0 }, cy - 6.5, 13.0, hex(0xc3c6cf, 1.0), false);
                room -= kw + 12.0;
            }
            let size = if o.large { 27.0 } else { 16.0 };
            let (name, sub) = (noon::find::read(&o.name, rtl), noon::find::read(&o.sub, rtl));
            let much = c.g.width(&sub, 13.5, 500).min(room * 0.45);
            let weight = if o.large { 700 } else { 600 };
            let l = c.start(&short(c.g, &name, size, weight, room - much - 14.0), SIDE + 50.0, cy, size, weight, INK, room);
            c.start(&short(c.g, &sub, 13.5, 500, much + 1.0), SIDE + 50.0 + l + 12.0, cy + if o.large { 3.0 } else { 0.5 }, 13.5, 500, MUTE, much + 4.0);
        });
    }
}
/// A colour that was taken from the screen, those before it, and which way of writing it was copied just now and until when that shows.
#[derive(Default)]
pub struct Tone { pub now: u32, pub was: noon::hue::Hues, pub copied: Option<(u8, f64)> }
impl Ctx<'_> {
    pub(super) fn hue(&mut self) {
        let (rtl, c) = (self.m.rtl, self.d.kit.tone.now);
        let (x, wide) = (self.x(SIDE, 118.0), self.w - 2.0 * SIDE - 118.0 - 16.0);
        self.piece(How::Rise, x + 59.0, 81.0, |s| {
            s.g.tile(x, SIDE, 118.0, 126.0, 24.0, hex(c, 1.0));
            // A dark one would not be seen on the island.
            s.g.frame(x + 0.5, SIDE + 0.5, 117.0, 125.0, 23.5, 1.0, white(0.16));
        });
        let x = self.x(SIDE + 118.0 + 16.0, wide);
        for (i, name) in ["HEX", "RGB", "HSL"].into_iter().enumerate() {
            let (y, act) = (SIDE + i as f32 * 43.0, Act::Copy(i as u8));
            self.piece(How::Rise, x + wide / 2.0, y + 20.0, |s| {
                let done = s.d.kit.tone.copied.is_some_and(|k| k.0 == i as u8);
                s.g.tile(x, y, wide, 40.0, 13.0, white(if s.d.down == Some(act) { 0.18 } else if s.d.hover == Some(act) { 0.13 } else { 0.07 }));
                // Such lines are written from left to right everywhere.
                s.g.text(name, x + 12.0, y + 20.0, 12.0, 600, MUTE, At::Left, 40.0);
                s.g.text(&noon::hue::text(c, i as u8, false), x + 54.0, y + 20.0, 15.0, 600, INK, At::Left, wide - 90.0);
                s.g.icon(if done { "check" } else { "copy" }, x + wide - 28.0, y + 12.0, 16.0, if done { hex(0x5fd08a, 1.0) } else { MUTE }, false);
                s.hit(x, y - 1.0, wide, 43.0, act);
            });
        }
        for i in 0..self.d.kit.tone.was.0.len().min(6) {
            let (v, act) = (self.d.kit.tone.was.0[i], Act::Back(i as u8));
            let x = self.x(SIDE + i as f32 * 38.0, 30.0);
            self.piece(How::Pop, x + 15.0, 178.0, |s| {
                let k = if s.d.down == Some(act) { 2.0 } else if s.d.hover == Some(act) { -1.5 } else { 0.0 };
                s.g.tile(x + k, 163.0 + k, 30.0 - 2.0 * k, 30.0 - 2.0 * k, 10.0, hex(v, 1.0));
                s.g.frame(x + k + 0.5, 163.5 + k, 29.0 - 2.0 * k, 29.0 - 2.0 * k, 9.5, 1.0, white(if v == c { 0.7 } else { 0.18 }));
                s.hit(x - 4.0, 158.0, 38.0, 40.0, act);
            });
        }
        self.pill(Some("pipette"), if rtl { "עוד צבע" } else { "Another" }, SIDE, 178.0, 36.0, false, Act::Aim);
    }
}
/// The words, cut where there is no room for more.
fn short(g: &Gfx, s: &str, size: f32, weight: u32, room: f32) -> String {
    if g.width(s, size, weight) <= room { return s.into() }
    let c: Vec<char> = s.chars().collect();
    let (mut a, mut b) = (0, c.len());
    while a + 1 < b { let m = (a + b) / 2; if g.width(&(c[..m].iter().collect::<String>() + "…"), size, weight) <= room { a = m } else { b = m } }
    c[..a].iter().collect::<String>().trim_end().to_string() + "…"
}
