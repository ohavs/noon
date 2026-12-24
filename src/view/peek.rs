//! A look into a file: a picture of it at one side, and what can be done with it at the other.
use super::*;
use noon::peek::{self, Form, Kind};
use noon::qr::Code;
use noon::stash;

/// What the side is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Side { #[default] Facts, Turn, Phone }
/// The phone: waiting for the code, waiting for the phone, there, over, or no network at all.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Link { #[default] Off, Coming, Open(Code), There, Over, None }
#[derive(Default)]
pub struct Peek {
    pub path: String, pub kind: Kind, pub side: Side,
    /// Said by the one that looked: size, width, height, seconds, pages, how many are inside, and the words or names.
    pub known: bool, pub size: u64, pub wide: u32, pub high: u32, pub secs: f64, pub pages: u32, pub many: usize, pub words: Vec<String>,
    pub art: Option<ID2D1Bitmap1>, pub page: u32, pub wave: Vec<u8>,
    /// Why it cannot be seen, or could not be done.
    pub fault: Option<String>,
    /// Where it is and whether it goes on; None while it does not play. What the hand is on while it moves.
    pub play: Option<(f64, bool)>, pub hand: Option<f32>,
    pub form: Option<Form>, pub good: u8, pub heavy: Option<u64>,
    /// How far the turning is, in hundredths, and into what.
    pub busy: Option<(u8, String)>,
    pub link: Link, pub sent: usize, pub got: usize, pub coming: Option<u8>,
    /// Whether these are there at all.
    pub turns: bool, pub phone: bool,
    /// Another file lies beside this one on the shelf.
    pub more: bool,
}
const TOP: f32 = 54.0;
const EDGE: f32 = 18.0;
const SIDE: f32 = 218.0;
/// The place for the picture.
pub const VIEW: (f32, f32) = (700.0 - 2.0 * EDGE - SIDE - 16.0, 276.0);
/// Where a film or a sound has its buttons.
const STRIP: f32 = 42.0;
const PAPER: Rgba = hex(0xf7f5f0, 1.0);
const PEN: Rgba = hex(0x1d2230, 1.0);
/// As large as it can be, and in the middle: left, top, width, height.
fn inside((x, y, w, h): (f32, f32, f32, f32), (a, b): (f32, f32)) -> (f32, f32, f32, f32) { let k = (w / a.max(1.0)).min(h / b.max(1.0)); (x + (w - a * k) / 2.0, y + (h - b * k) / 2.0, a * k, b * k) }
impl Peek {
    pub fn plays(&self) -> bool { matches!(self.kind, Kind::Sound | Kind::Film) && self.known }
    /// Where the film is, from the left and the top of the island.
    pub fn film(&self, rtl: bool) -> (f32, f32, f32, f32) { inside((if rtl { 700.0 - EDGE - VIEW.0 } else { EDGE } + 10.0, TOP + 10.0, VIEW.0 - 20.0, VIEW.1 - STRIP - 12.0), if self.wide > 0 { (self.wide as f32, self.high as f32) } else { (16.0, 9.0) }) }
    pub fn heavy(&self) -> Option<u64> { if self.kind == Kind::Picture { self.heavy } else { self.form.filter(|_| self.secs > 0.0).map(|f| peek::weigh(f, self.size, self.secs, self.good)) } }
}
impl Ctx<'_> {
    pub(super) fn peep(&mut self) {
        let (rtl, p) = (self.m.rtl, &self.d.kit.peek);
        // Back to where it lies, at the beginning of the first line.
        let word = if rtl { "חזרה למדף" } else { "Back to the shelf" };
        let w = self.g.width(word, 14.0, 700) + 50.0;
        let (all, side, more, empty) = (self.w, p.side, p.more, p.path.is_empty());
        self.pill(Some("archive"), word, all - 16.0 - w, 25.0, 32.0, false, Act::Go(Page::Shelf));
        let hint = if empty { "" } else if more { if rtl { "רווח סוגר · חיצים לקובץ הבא" } else { "Space closes, arrows go on" } } else if rtl { "רווח סוגר את ההצצה" } else { "Space closes it" };
        self.piece(How::Rise, all / 2.0, 25.0, |c| { c.end(hint, EDGE, 25.0, 13.0, 500, MUTE); });
        let x = self.x(EDGE, VIEW.0);
        self.piece(How::Rise, x + VIEW.0 / 2.0, TOP + VIEW.1 / 2.0, |c| if side == Side::Phone { c.code(x) } else { c.seen(x) });
        let x = self.x(EDGE + VIEW.0 + 16.0, SIDE);
        self.piece(How::Rise, x + SIDE / 2.0, TOP + VIEW.1 / 2.0, |c| match side { Side::Facts => c.facts(x), Side::Turn => c.turning(x), Side::Phone => c.phone(x) });
    }
    fn seen(&mut self, x: f32) {
        let (rtl, p, (w, h)) = (self.m.rtl, &self.d.kit.peek, VIEW);
        let light = p.fault.is_none() && matches!(p.kind, Kind::Text | Kind::Zip | Kind::Folder) && p.known;
        self.g.tile(x, TOP, w, h, 20.0, if light { PAPER } else { hex(0x15171c, 1.0) });
        if !p.known && p.fault.is_none() { return }
        if let Some(f) = &p.fault && !p.known {
            let s = match (f.as_str(), rtl) { ("gone", true) => "הקובץ כבר לא שם", ("gone", _) => "The file is not there any more", (_, true) => "אי אפשר להציץ בקובץ הזה", _ => "There is no looking into this one" };
            self.g.text(s, x + w / 2.0, TOP + h / 2.0, 15.0, 500, MUTE, At::Mid, w - 40.0);
            return;
        }
        match p.kind {
            Kind::Text => {
                self.g.push(x, TOP + 12.0, w, h - 24.0);
                let mut y = TOP + 14.0;
                for l in &p.words {
                    if y > TOP + h { break }
                    if l.trim().is_empty() { y += 9.0; continue }
                    let way = noon::field::leans(l).unwrap_or(rtl);
                    if let Some((lay, tall)) = self.g.types().paragraph(l, w - 44.0, 13.5, 500, 19.5, way) { self.g.face_at(&lay, x + 22.0, y, PEN); y += tall + 2.0 }
                }
                self.g.pop();
            }
            Kind::Zip | Kind::Folder => {
                let s = match (p.many, rtl) { (0, _) => peek::files(0, rtl), (n, true) => format!("{} בפנים", peek::files(n, true)), (n, _) => format!("{} inside", peek::files(n, false)) };
                let (tx, at) = if rtl { (x + w - 24.0, At::Right) } else { (x + 24.0, At::Left) };
                self.g.text(&s, tx, TOP + 32.0, 19.0, 700, PEN, at, w - 48.0);
                for (i, n) in p.words.iter().take(7).enumerate() {
                    let y = TOP + 64.0 + i as f32 * 28.0;
                    let dir = n.ends_with(['\\', '/']);
                    let n = n.trim_end_matches(['\\', '/']);
                    kit::doc(self.g, if rtl { x + w - 24.0 - 17.0 } else { x + 24.0 }, y - 10.0, 21.0, n, dir, 1.0);
                    self.g.text(stash::name(n), if rtl { tx - 28.0 } else { tx + 28.0 }, y, 14.0, 500, PEN, at, w - 80.0);
                }
            }
            Kind::Sound => {
                let (mid, n) = (TOP + (h - STRIP) / 2.0 + 6.0, p.wave.len().max(1));
                let (each, from) = ((w - 44.0) / n as f32, x + 22.0);
                let at = p.hand.map(|v| v as f64).or(p.play.map(|t| t.0 / p.secs.max(0.1)));
                for (i, v) in p.wave.iter().enumerate() {
                    let l = 5.0 + *v as f32 / 255.0 * (h - STRIP - 50.0);
                    let done = at.is_none_or(|a| (i as f64 + 0.5) / n as f64 <= a);
                    self.g.bar(from + i as f32 * each + each * 0.18, mid - l / 2.0, each * 0.64, l, each * 0.32, fade(self.d.hot.sun, if done { 0.95 } else { 0.3 }));
                }
                self.strip(x);
                self.hit(x + 14.0, TOP, w - 28.0, h - STRIP, Act::Spot);
            }
            Kind::Film => {
                let (l, t, a, b) = p.film(rtl);
                self.g.tile(l, t, a, b, 8.0, hex(0x000000, 1.0));
                if let Some(i) = &p.art { let (l, t, a, b) = inside((l, t, a, b), size(i)); self.g.photo(i, l, t, a, b, 8.0) }
                // The film itself lies over this while it plays.
                if p.play.is_none() {
                    let over = matches!(self.d.hover, Some(Act::Roll));
                    let (cx, cy) = (l + a / 2.0, t + b / 2.0);
                    self.g.dot(cx, cy, if over { 31.0 } else { 29.0 }, hex(0x0b0c11, 0.72));
                    self.g.icon("play", cx - 11.0, cy - 13.0, 26.0, WHITE, true);
                }
                self.hit(x, TOP, w, h - STRIP, Act::Roll);
                self.strip(x);
            }
            _ => {
                if let Some(i) = &p.art {
                    let (a, b) = size(i);
                    let small = p.kind == Kind::Other && a.max(b) <= 256.0;
                    let room = if p.kind == Kind::Pdf { (x + 12.0, TOP + 12.0, w - 24.0, h - 24.0) } else { (x, TOP, w, h) };
                    let (l, t, a, b) = if small { inside((x + w / 2.0 - 56.0, TOP + h / 2.0 - 56.0, 112.0, 112.0), (a, b)) } else { inside(room, (a, b)) };
                    // What nearly fills the place fills it. Nothing small is blown up.
                    let r = if p.kind == Kind::Pdf { 4.0 } else if a > w - 2.0 && b > h - 2.0 { 20.0 } else { 10.0 };
                    if p.kind == Kind::Pdf { self.g.tile(l, t, a, b, r, WHITE) }
                    if small { self.g.image(i, l, t, a, b) } else { self.g.photo(i, l, t, a, b, r) }
                }
                if p.kind == Kind::Pdf && p.pages > 1 {
                    let words = format!("{} / {}", p.page + 1, p.pages);
                    let (now, last) = (p.page, p.pages - 1);
                    let tw = self.g.width(&words, 13.0, 600) + 22.0;
                    let (cx, cy) = (x + w / 2.0, TOP + h - 28.0);
                    self.g.bar(cx - tw / 2.0, cy - 13.0, tw, 26.0, 13.0, hex(0x0b0c11, 0.78));
                    self.g.text(&words, cx, cy, 13.0, 600, WHITE, At::Mid, tw);
                    for (to, icon, side) in [(-1i8, if rtl { "chevron-right" } else { "chevron-left" }, if rtl { 1.0 } else { -1.0 }), (1, if rtl { "chevron-left" } else { "chevron-right" }, if rtl { -1.0 } else { 1.0 })] {
                        if to < 0 && now == 0 || to > 0 && now == last { continue }
                        let bx = cx + side * (w / 2.0 - 30.0);
                        let act = Act::Sheet(to);
                        self.g.dot(bx, TOP + h / 2.0, 17.0, hex(if self.d.hover == Some(act) { 0x3a3f4c } else { 0x262a34 }, 0.94));
                        self.g.icon(icon, bx - 9.0, TOP + h / 2.0 - 9.0, 18.0, WHITE, false);
                        self.hit(bx - 24.0, TOP + 40.0, 48.0, h - 80.0, act);
                    }
                }
            }
        }
    }
    /// The button and the time of what plays. Time runs from left to right everywhere.
    fn strip(&mut self, x: f32) {
        let (p, (w, h)) = (&self.d.kit.peek, VIEW);
        let (y, on) = (TOP + h - STRIP / 2.0 - 3.0, p.play.is_some_and(|t| t.1));
        let at = p.hand.map(|v| v as f64 * p.secs).or(p.play.map(|t| t.0)).unwrap_or(0.0);
        let k = if self.d.down == Some(Act::Roll) { 0.92 } else { 1.0 };
        self.g.dot(x + 30.0, y, 15.0 * k, if self.d.hover == Some(Act::Roll) { WHITE } else { hex(0xe9ebef, 1.0) });
        self.g.icon(if on { "pause" } else { "play" }, x + if on { 23.0 } else { 23.8 }, y - 7.0, 14.0, hex(0x0c0d11, 1.0), true);
        let end = peek::long(p.secs);
        let now = peek::long(at);
        let tw = self.g.width(&end.replace(|c: char| c.is_ascii_digit(), "0"), 13.0, 600);
        self.g.text(&now, x + 56.0, y, 13.0, 600, INK, At::Left, 70.0);
        self.g.text(&end, x + w - 18.0, y, 13.0, 600, MUTE, At::Right, 70.0);
        let (l, r) = (x + 56.0 + tw + 12.0, x + w - 18.0 - tw - 12.0);
        let f = (at / p.secs.max(0.1)).clamp(0.0, 1.0) as f32;
        self.g.bar(l, y - 2.5, r - l, 5.0, 2.5, white(0.16));
        if f > 0.0 { self.g.bar(l, y - 2.5, ((r - l) * f).max(5.0), 5.0, 2.5, self.d.hot.sun); self.g.dot(l + (r - l) * f, y, 6.0, WHITE) }
        self.hit(l - 6.0, y - 16.0, r - l + 12.0, 32.0, Act::Track);
        self.hit(x + 10.0, y - 20.0, 40.0, 40.0, Act::Roll);
    }
    /// A button as wide as the side. `i`: which one, from below.
    fn wide(&mut self, x: f32, i: usize, icon: Option<&'static str>, word: &str, hot: bool, act: Act) {
        let (y, over, k) = (TOP + VIEW.1 - 42.0 - i as f32 * 50.0, self.d.hover == Some(act), if self.d.down == Some(act) { 1.2 } else { 0.0 });
        self.g.tile(x + k, y + k, SIDE - 2.0 * k, 42.0 - 2.0 * k, 15.0, match (hot, over) { (true, true) => WHITE, (true, _) => hex(0xe9ebef, 1.0), (_, o) => white(if o { 0.17 } else { 0.1 }) });
        let (ink, rtl) = (if hot { hex(0x0c0d11, 1.0) } else { INK }, self.m.rtl);
        let l = if let Some(n) = icon { self.g.icon(n, if rtl { x + SIDE - 14.0 - 18.0 } else { x + 14.0 }, y + 12.0, 18.0, ink, false); 42.0 } else { 14.0 };
        self.g.text(word, if rtl { x + SIDE - l } else { x + l }, y + 21.0, 15.0, 600, ink, if rtl { At::Right } else { At::Left }, SIDE - l - 10.0);
        self.hit(x, y - 4.0, SIDE, 50.0, act);
    }
    /// A title that may take two lines, and words under it. Returns where they end.
    fn head(&mut self, x: f32, title: &str, words: &[String]) -> f32 {
        let rtl = self.m.rtl;
        let (tx, at) = if rtl { (x + SIDE, At::Right) } else { (x, At::Left) };
        let (a, b) = self.g.split(title, 18.0, 700, SIDE);
        let mut y = TOP + 13.0;
        self.g.text(&a, tx, y, 18.0, 700, INK, at, SIDE);
        if !b.is_empty() { y += 23.0; self.g.text(&b, tx, y, 18.0, 700, INK, at, SIDE); }
        y += 25.0;
        for w in words { if !w.is_empty() { self.g.text(w, tx, y, 14.0, 500, MUTE, at, SIDE); y += 21.0 } }
        y
    }
    /// Words that go on over several lines. Returns where they end.
    fn say(&mut self, x: f32, y: f32, words: &str, c: Rgba) -> f32 { match self.g.types().paragraph(words, SIDE, 14.0, 500, 21.0, self.m.rtl) { Some((l, h)) => { self.g.face_at(&l, x, y, c); y + h } None => y } }
    fn facts(&mut self, x: f32) {
        let (rtl, p) = (self.m.rtl, &self.d.kit.peek);
        let kind = if p.kind == Kind::Folder { if rtl { "תיקייה" } else { "Folder" }.to_string() } else { stash::ending(&p.path).to_uppercase() };
        // A size is read from left to right, also between Hebrew words.
        let size = format!("\u{2066}{}\u{2069}", stash::size(p.size));
        let first = if p.kind == Kind::Folder || !p.known { kind } else if kind.is_empty() { size } else if rtl { format!("\u{200f}{kind} · {size}") } else { format!("{kind} · {size}") };
        let more = match p.kind {
            Kind::Picture if p.wide > 0 => format!("\u{2066}{} × {}\u{2069}", p.wide, p.high),
            Kind::Film if p.wide > 0 => format!("\u{2066}{} × {}\u{2069}{}", p.wide, p.high, if p.secs > 0.0 { format!(" · {}", peek::long(p.secs)) } else { String::new() }),
            Kind::Sound | Kind::Film if p.secs > 0.0 => if rtl { format!("{} דקות", peek::long(p.secs)) } else { format!("{} minutes", peek::long(p.secs)) },
            Kind::Pdf if p.pages > 0 => peek::pages(p.pages, rtl),
            Kind::Zip | Kind::Folder if p.known => peek::files(p.many, rtl),
            _ => String::new(),
        };
        let (name, known, folder) = (stash::name(&p.path).to_string(), p.known, p.kind == Kind::Folder);
        let (turns, phone, busy) = (p.turns && !p.kind.forms().is_empty() && known, p.phone && !folder && known, p.busy.is_some());
        // Why something did not work is said here, where one looks next.
        let why = p.fault.as_deref().filter(|_| known).map(|f| match (f, rtl) {
            ("play", true) => "ל-Windows הזה אין מפענח לקובץ".to_string(), ("play", _) => "This Windows cannot play it".into(),
            ("locked", true) => "הקובץ נעול בסיסמה".into(), ("locked", _) => "It is locked with a password".into(),
            ("write", true) => "אי אפשר לשמור כאן".into(), ("write", _) => "Nothing can be kept here".into(),
            (f, true) if f.starts_with("turn") => "ההמרה לא הצליחה. המקור לא השתנה.".into(), (f, _) if f.starts_with("turn") => "It did not work. The file is as it was.".into(),
            (_, true) => "אי אפשר להציץ בקובץ הזה".into(), _ => "There is no looking into this one".into(),
        });
        let y = self.head(x, &name, &[first, more]);
        if let Some(w) = why { self.say(x, y - 4.0, &w, hex(0xffb1a5, 1.0)); }
        self.wide(x, 0, Some("external-link"), if rtl { "פתיחה" } else { "Open" }, true, Act::Launch);
        let mut i = 1;
        if phone { self.wide(x, i, Some("smartphone"), if rtl { "לטלפון" } else { "To the phone" }, false, Act::Side(2)); i += 1 }
        if turns { self.wide(x, i, Some("refresh-cw"), match (busy, rtl) { (true, true) => "ממיר…", (true, _) => "Converting…", (_, true) => "המרה", _ => "Convert" }, false, Act::Side(1)) }
    }
    fn turning(&mut self, x: f32) {
        let (rtl, p) = (self.m.rtl, &self.d.kit.peek);
        let (tx, at) = if rtl { (x + SIDE, At::Right) } else { (x, At::Left) };
        if let Some((far, name)) = &p.busy {
            let (far, name) = (*far, name.clone());
            self.head(x, stash::name(&name), &[if rtl { "המקור נשאר כמו שהוא." } else { "The file stays as it is." }.into()]);
            let y = TOP + VIEW.1 - 42.0 - 50.0;
            self.g.tile(x, y, SIDE, 42.0, 15.0, white(0.1));
            let l = SIDE * far as f32 / 100.0;
            self.g.push(if rtl { x + SIDE - l } else { x }, y, l, 42.0);
            self.g.tile(x, y, SIDE, 42.0, 15.0, white(0.2));
            self.g.pop();
            let s = match (far, rtl) { (0, true) => "ממיר…".to_string(), (0, _) => "Converting…".into(), (n, true) => format!("ממיר… {n}%"), (n, _) => format!("Converting… {n}%") };
            self.g.text(&s, x + SIDE / 2.0, y + 21.0, 15.0, 600, INK, At::Mid, SIDE);
            return self.wide(x, 0, None, if rtl { "ביטול" } else { "Cancel" }, false, Act::Halt);
        }
        let (forms, form, good, heavy) = (p.kind.forms(), p.form, p.good, p.heavy());
        self.g.text(if rtl { "המרה" } else { "Convert" }, tx, TOP + 13.0, 18.0, 700, INK, at, SIDE);
        let mut a = 0.0;
        for (i, f) in forms.iter().enumerate() {
            let (word, act, on) = (f.ending().to_uppercase(), Act::Form(i as u8), form == Some(*f));
            let w = self.g.width(&word, 14.0, 700) + 27.0;
            let bx = if rtl { x + SIDE - a - w } else { x + a };
            self.g.tile(bx, TOP + 34.0, w, 36.0, 13.0, if on { WHITE } else { white(if self.d.hover == Some(act) { 0.17 } else { 0.1 }) });
            self.g.text(&word, bx + w / 2.0, TOP + 52.0, 14.0, 700, if on { hex(0x0c0d11, 1.0) } else { INK }, At::Mid, w);
            self.hit(bx - 3.0, TOP + 30.0, w + 6.0, 44.0, act);
            a += w + 6.0;
        }
        let mut y = TOP + 96.0;
        if form.is_some_and(|f| f.bends()) {
            self.g.text(if rtl { "איכות" } else { "Quality" }, tx, y, 14.0, 600, INK, at, SIDE);
            self.g.text(&good.to_string(), if rtl { x } else { x + SIDE }, y, 14.0, 700, INK, if rtl { At::Left } else { At::Right }, 60.0);
            let f = (good as f32 - 20.0) / 80.0;
            let (sy, l) = (y + 24.0, (SIDE - 16.0) * f);
            self.g.bar(x, sy - 3.0, SIDE, 6.0, 3.0, white(0.16));
            self.g.bar(if rtl { x + SIDE - l - 8.0 } else { x }, sy - 3.0, l + 8.0, 6.0, 3.0, self.d.hot.sun);
            self.g.dot(if rtl { x + SIDE - 8.0 - l } else { x + 8.0 + l }, sy, if self.d.hover == Some(Act::Good) || self.d.down == Some(Act::Good) { 9.5 } else { 8.5 }, WHITE);
            self.hit(x - 6.0, sy - 17.0, SIDE + 12.0, 34.0, Act::Good);
            y += 56.0;
        }
        let s = match heavy { Some(h) => format!("\u{2066}{}\u{2069}", stash::size(h)), None => "…".into() };
        self.g.text(&if rtl { format!("המשקל החדש: {s}") } else { format!("New size: {s}") }, tx, y, 14.0, 500, MUTE, at, SIDE);
        self.wide(x, 1, Some("refresh-cw"), if rtl { "המר ושמור במדף" } else { "Convert and keep" }, true, Act::Make);
        self.wide(x, 0, None, if rtl { "חזרה" } else { "Back" }, false, Act::Side(0));
    }
    fn phone(&mut self, x: f32) {
        let (rtl, p) = (self.m.rtl, &self.d.kit.peek);
        let (link, sent, got, coming, all) = (p.link.clone(), p.sent, p.got, p.coming, p.path.is_empty());
        let title = match (&link, rtl) { (Link::There, true) => "הטלפון מחובר", (Link::There, _) => "The phone is here", (Link::Over, true) => "הקישור נסגר", (Link::Over, _) => "The link has ended", (Link::None, true) => "אין רשת", (Link::None, _) => "No network", (_, true) => "סורקים עם המצלמה", _ => "Scan it with the camera" };
        self.g.text(title, if rtl { x + SIDE } else { x }, TOP + 13.0, 18.0, 700, INK, if rtl { At::Right } else { At::Left }, SIDE);
        let s = match (&link, rtl) {
            (Link::None, true) => "המחשב לא מחובר עכשיו לרשת, ולכן הטלפון לא יכול להגיע אליו.", (Link::None, _) => "This computer is in no network now, so the phone cannot reach it.",
            (Link::Over, true) => "עברו 10 דקות. אפשר לפתוח קוד חדש בכל רגע.", (Link::Over, _) => "Ten minutes are over. A new code can be opened at any time.",
            (Link::There, true) => "הקבצים עוברים ישר ביניהם. גם מהטלפון למחשב, והם נוחתים במדף.", (Link::There, _) => "Files go straight between them. Those from the phone land on the shelf.",
            (_, true) => "הטלפון והמחשב באותה רשת Wi\u{2011}Fi. הקובץ עובר ישר ביניהם, גם מהטלפון למחשב, והקישור נסגר אחרי 10\u{a0}דקות.", _ => "Phone and computer are in the same Wi\u{2011}Fi. Files go straight between them, both ways, and the link ends after 10\u{a0}minutes.",
        };
        let mut y = self.say(x, TOP + 30.0, s, MUTE) + 10.0;
        let count = |n: usize, he: (&str, &str), en: &str| match (rtl, n) { (true, 1) => he.0.to_string(), (true, n) => format!("{n} {}", he.1), (_, n) => format!("{n} {en}") };
        if let Some(c) = coming { y = self.say(x, y, &if rtl { format!("מגיע קובץ… {c}%") } else { format!("A file is coming… {c}%") }, INK) }
        else if got > 0 { y = self.say(x, y, &count(got, ("הגיע קובץ אחד", "קבצים הגיעו"), "came"), GREEN) }
        if sent > 0 { self.say(x, y, &count(sent, ("נשלח קובץ אחד", "קבצים נשלחו"), "sent"), GREEN); }
        // Windows asks once whether others may come in at all.
        else if coming.is_none() && got == 0 && matches!(link, Link::Open(_)) { self.say(x, y, if rtl { "אם Windows שואל, בוחרים לאפשר." } else { "If Windows asks, allow it." }, hex(0xe9d9a8, 1.0)); }
        if matches!(link, Link::Over | Link::None) { self.wide(x, 1, Some("smartphone"), match (link == Link::None, rtl) { (true, true) => "לנסות שוב", (true, _) => "Try again", (_, true) => "קוד חדש", _ => "A new code" }, true, Act::Side(2)) }
        self.wide(x, 0, None, if rtl { "חזרה" } else { "Back" }, false, if all { Act::Go(Page::Shelf) } else { Act::Side(0) });
    }
    fn code(&mut self, x: f32) {
        let (p, (w, h)) = (&self.d.kit.peek, VIEW);
        let (cx, cy, s) = (x + w / 2.0, TOP + h / 2.0, 236.0);
        match &p.link {
            Link::Open(c) => {
                self.g.tile(cx - s / 2.0, cy - s / 2.0, s, s, 20.0, WHITE);
                // Four squares of white around it, and each square as many whole points of the screen as fit.
                let k = self.g.scale();
                let e = ((s / (c.n + 8) as f32) * k).floor().max(1.0) / k;
                let (l, t) = (((cx - e * c.n as f32 / 2.0) * k).round() / k, ((cy - e * c.n as f32 / 2.0) * k).round() / k);
                for y in 0..c.n {
                    let mut a = 0;
                    while a < c.n {
                        if !c.dark(a, y) { a += 1; continue }
                        let from = a;
                        while a < c.n && c.dark(a, y) { a += 1 }
                        self.g.block_of(l + from as f32 * e, t + y as f32 * e, (a - from) as f32 * e, e, hex(0x0b0c11, 1.0));
                    }
                }
            }
            o => {
                self.g.tile(x, TOP, w, h, 20.0, hex(0x15171c, 1.0));
                let on = matches!(o, Link::There);
                self.g.dot(cx, cy, 52.0, if on { fade(GREEN, 0.16) } else { white(0.06) });
                self.g.icon(if on { "check" } else { "smartphone" }, cx - 22.0, cy - 22.0, 44.0, if on { GREEN } else { white(0.45) }, false);
            }
        }
    }
}
fn size(b: &ID2D1Bitmap1) -> (f32, f32) { let s = unsafe { b.GetSize() }; (s.width, s.height) }
