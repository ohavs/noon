//! The desktop: which elements exist, where they are, and how they stick to each other while being moved. No drawing here.
//! Positions are relative to the picture (0..1), so the same arrangement fits any screen.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Clock, Date, Text }

/// (id, name, embedded font, width of the space between letters)
pub struct Face { pub id: &'static str, pub he: &'static str, pub en: &'static str, pub track: f32, pub digits_only: bool }
const fn f(id: &'static str, he: &'static str, en: &'static str, track: f32, digits_only: bool) -> Face { Face { id, he, en, track, digits_only } }
pub const FACES: [Face; 29] = [
    f("classic", "קלאסי", "Classic", -0.02, true), f("round", "מעוגל", "Round", -0.035, true), f("tall", "גבוה", "Tall", -0.01, true), f("poster", "פוסטר", "Poster", 0.0, true),
    f("heavy", "כבד", "Heavy", -0.01, true), f("soft", "רך", "Soft", -0.03, true), f("book", "ספר", "Book", -0.02, true), f("fine", "עדין", "Fine", -0.02, true),
    f("thin", "דק", "Thin", 0.0, true), f("wide", "רחב", "Wide", -0.04, true), f("tech", "טכני", "Tech", -0.05, true), f("dots", "נקודות", "Dots", -0.04, true),
    f("neon", "ניאון", "Neon", 0.0, true), f("lines", "קווים", "Lines", 0.0, true), f("deco", "ארט דקו", "Art deco", 0.0, true), f("block", "בלוק", "Block", -0.06, true), f("hand", "כתב יד", "Handwritten", 0.0, true),
    f("gs", "Google Sans", "Google Sans", 0.0, false), f("rubik", "רוביק", "Rubik", 0.0, false), f("heebo", "חיבו", "Heebo", 0.0, false), f("frank", "פרנק־ריהל", "Frank Ruhl", 0.0, false), f("suez", "סואץ", "Suez", 0.0, false),
    f("secular", "סקולר", "Secular", 0.0, false), f("karantina", "קרנטינה", "Karantina", 0.0, false), f("amatic", "אמטיק", "Amatic", 0.0, false), f("varela", "ורלה", "Varela", 0.0, false), f("bella", "בלפייר", "Bellefair", 0.0, false),
    f("playpen", "כתב יד", "Playpen", 0.0, false), f("fredoka", "פרדוקה", "Fredoka", 0.0, false),
];
pub fn face(id: &str) -> &'static Face { FACES.iter().find(|f| f.id == id).unwrap_or(&FACES[0]) }

#[derive(Clone, PartialEq, Debug)]
pub struct Element {
    pub id: u32, pub kind: Kind, pub font: &'static str, pub color: u32, pub front: bool, pub on: bool,
    /// Centre and size, relative to the picture. None: placed by itself.
    pub at: Option<(f32, f32, f32)>,
    /// Which way of writing the date.
    pub format: u8,
    pub text: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Desk { pub els: Vec<Element>, pub next: u32 }
impl Default for Desk {
    fn default() -> Self {
        let e = |id, kind, font| Element { id, kind, font, color: 0xffffff, front: false, on: true, at: None, format: 0, text: String::new() };
        Self { els: vec![e(0, Kind::Clock, "classic"), e(1, Kind::Date, "gs")], next: 2 }
    }
}
impl Desk {
    pub fn get(&self, id: u32) -> Option<&Element> { self.els.iter().find(|e| e.id == id) }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Element> { self.els.iter_mut().find(|e| e.id == id) }
    pub fn add_text(&mut self, text: &str) -> u32 {
        let id = self.next;
        self.next += 1;
        self.els.push(Element { id, kind: Kind::Text, font: "gs", color: 0xffffff, front: true, on: true, at: None, format: 0, text: text.into() });
        id
    }
    /// One line per element; the free text is last, so it may hold anything but a line break.
    pub fn write(&self) -> String {
        self.els.iter().map(|e| {
            let k = match e.kind { Kind::Clock => "clock", Kind::Date => "date", Kind::Text => "text" };
            let at = e.at.map_or("auto".into(), |p| format!("{:.5},{:.5},{:.5}", p.0, p.1, p.2));
            format!("{k} {} {} {:06x} {} {} {} {}\n", e.id, e.font, e.color, e.front as u8, e.on as u8, at, if e.kind == Kind::Date { e.format.to_string() } else { e.text.replace(['\n', '\r'], " ") })
        }).collect()
    }
    /// Reads what `write` made. Damaged lines are skipped; a missing clock or date comes back.
    pub fn read(s: &str) -> Self {
        let mut d = Self { els: vec![], next: 2 };
        for l in s.lines() {
            let p: Vec<&str> = l.splitn(8, ' ').collect();
            if p.len() < 7 { continue }
            let kind = match p[0] { "clock" => Kind::Clock, "date" => Kind::Date, "text" => Kind::Text, _ => continue };
            let (Ok(id), Ok(color)) = (p[1].parse::<u32>(), u32::from_str_radix(p[3], 16)) else { continue };
            if d.get(id).is_some() || kind != Kind::Text && d.els.iter().any(|e| e.kind == kind) { continue }
            let n: Vec<f32> = p[6].split(',').filter_map(|v| v.parse().ok()).filter(|v: &f32| v.is_finite()).collect();
            let at = (n.len() == 3).then(|| (n[0].clamp(-0.5, 1.5), n[1].clamp(-0.5, 1.5), n[2].clamp(0.005, 1.5)));
            let last = p.get(7).copied().unwrap_or("");
            d.els.push(Element { id, kind, font: face(p[2]).id, color: color & 0xffffff, front: p[4] == "1", on: p[5] != "0", at, format: last.parse().unwrap_or(0).min(4), text: if kind == Kind::Text { last.into() } else { String::new() } });
            d.next = d.next.max(id.saturating_add(1));
        }
        for e in Self::default().els.into_iter().rev() { if !d.els.iter().any(|x| x.kind == e.kind) { let mut e = e; if d.get(e.id).is_some() { e.id = d.next; d.next += 1 } d.els.insert(0, e) } }
        d
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect { pub l: f32, pub t: f32, pub r: f32, pub b: f32 }
impl Rect {
    pub fn cx(&self) -> f32 { (self.l + self.r) / 2.0 }
    pub fn cy(&self) -> f32 { (self.t + self.b) / 2.0 }
    pub fn w(&self) -> f32 { self.r - self.l }
    pub fn h(&self) -> f32 { self.b - self.t }
    pub fn around(cx: f32, cy: f32, w: f32, h: f32) -> Self { Self { l: cx - w / 2.0, t: cy - h / 2.0, r: cx + w / 2.0, b: cy + h / 2.0 } }
    pub fn has(&self, x: f32, y: f32, pad: f32) -> bool { x > self.l - pad && x < self.r + pad && y > self.t - pad && y < self.b + pad }
}

/// Picture scaled to cover the screen. The picture is a little larger than the screen, to leave room for depth movement.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Frame { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub sw: f32, pub sh: f32 }
impl Frame {
    pub const ROOM: f32 = 1.035;
    pub fn cover(pic: (f32, f32), screen: (f32, f32), focus: (f32, f32)) -> Self {
        let k = (screen.0 / pic.0).max(screen.1 / pic.1) * Self::ROOM;
        let (w, h) = (pic.0 * k, pic.1 * k);
        let edge = |s: f32, p: f32, f: f32| { let slack = s * (Self::ROOM - 1.0) / 2.0; (s / 2.0 - p * f).max(s - p + slack).min(-slack) };
        Self { x: edge(screen.0, w, focus.0), y: edge(screen.1, h, focus.1), w, h, sw: screen.0, sh: screen.1 }
    }
}

/// The date may come this much closer to the edge than a clock that finds its own place: only the resting line is there.
const CLOSE: f32 = 0.3;
fn sizes(f: &Frame) -> (f32, f32) { let base = (f.sw * 0.27).min(f.sh * 0.48); (base, (base * 0.092).clamp(f.sh * 0.018, f.sh * 0.034)) }
/// How high a clock may stand, `h` high on screen, so that the date above it still has room. On the picture, 0..1.
pub fn room(f: &Frame, top: f32, h: f32) -> f32 { (top * CLOSE + h / 2.0 + sizes(f).1 * 1.65 - f.y) / f.h }
/// Where an element goes before anyone moves it: the clock just behind the top of the front object, the date above the clock.
/// `size` measures an element's ink for a letter size.
pub fn place(d: &Desk, e: &Element, f: &Frame, summit: f32, top: f32, size: &dyn Fn(&Element, f32) -> (f32, f32)) -> (f32, f32, f32) {
    if let Some((x, y, s)) = e.at { return (f.x + x * f.w, f.y + y * f.h, s * f.h) }
    let (base, small) = sizes(f);
    let Some(clock) = d.els.iter().find(|e| e.kind == Kind::Clock) else { return (f.sw / 2.0, f.sh * 0.3, small) };
    match e.kind {
        // Wide faces shrink until they leave the sky some air.
        Kind::Clock => { let (w, h) = size(e, base); let k = (f.sw * 0.66 / w.max(1.0)).min(1.0); let (base, h) = (base * k, h * k); (f.sw / 2.0, (f.y + summit * f.h - h * 0.16).max(top + small * 1.9 + h / 2.0), base) }
        Kind::Date => { let c = place(d, clock, f, summit, top, size); let h = size(clock, c.2).1; (c.0, (c.1 - h / 2.0 - small * 1.15).max(top * CLOSE + small / 2.0), small) }
        Kind::Text => (f.sw / 2.0, f.sh * 0.6, f.sh * 0.036),
    }
}

/// A line things may stick to. `s`, `m`, `e`: whether a start, middle or end edge may.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Line { pub v: f32, pub s: bool, pub m: bool, pub e: bool, pub pull: f32 }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge { Start, Middle, End }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Snap { pub v: f32, pub edge: Edge, pub by: f32 }

/// The magnet. A held line keeps its grip until it is pulled further than it took to catch, so it never flickers.
pub fn magnet(s: Option<f32>, m: Option<f32>, e: Option<f32>, lines: &[Line], held: Option<Snap>, unit: f32) -> Option<Snap> {
    let (grab, brk) = (8.0 * unit, 14.0 * unit);
    let mut best: Option<(f32, Snap)> = None;
    for l in lines {
        for (ok, at, edge) in [(l.s, s, Edge::Start), (l.m, m, Edge::Middle), (l.e, e, Edge::End)] {
            let (true, Some(at)) = (ok, at) else { continue };
            let by = l.v - at;
            let keep = held.is_some_and(|h| h.edge == edge && (h.v - l.v).abs() < 0.01);
            if by.abs() > if keep { brk } else { grab } { continue }
            let score = by.abs() - if keep { 7.0 * unit } else { 0.0 } - l.pull * 2.0 * unit;
            if best.is_none_or(|b| score < b.0) { best = Some((score, Snap { v: l.v, edge, by })) }
        }
    }
    best.map(|b| b.1)
}

/// Everything worth lining up with along one axis: middle, margins, thirds, and the other elements with an even gap.
pub fn lines(size: f32, unit: f32, others: &[(f32, f32)]) -> Vec<Line> {
    let l = |v, s, m, e, pull| Line { v, s, m, e, pull };
    let margin = 28.0 * unit;
    let mut out = vec![l(size / 2.0, false, true, false, 3.0), l(margin, true, false, false, 1.0), l(size - margin, false, false, true, 1.0), l(size / 3.0, false, true, false, 0.0), l(size * 2.0 / 3.0, false, true, false, 0.0)];
    for &(a, b) in others {
        let gap = 22.0 * unit;
        out.extend([l(a, true, false, false, 1.0), l(b, false, false, true, 1.0), l((a + b) / 2.0, false, true, false, 2.0), l(b + gap, true, false, false, 0.0), l(a - gap, false, false, true, 0.0)]);
    }
    out
}

/// How much of the text the front object hides, 0..1. `ink` and `mask` are coverage pictures at the same scale.
pub fn hidden(ink: &[u8], iw: usize, x: i32, y: i32, mask: &[u8], mw: usize, mh: usize) -> f32 {
    let (mut sum, mut hid) = (0u64, 0u64);
    for (i, &a) in ink.iter().enumerate() {
        if a == 0 { continue }
        sum += a as u64 * 255;
        let (px, py) = (x + (i % iw) as i32, y + (i / iw) as i32);
        if py >= mh as i32 { hid += a as u64 * 255 } else if px >= 0 && py >= 0 && px < mw as i32 { hid += a as u64 * mask[py as usize * mw + px as usize] as u64 }
    }
    if sum == 0 { 0.0 } else { hid as f32 / sum as f32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn survives_saving_and_damage() {
        let mut d = Desk::default();
        let id = d.add_text("עוד יום יפה, 100% שלי");
        d.get_mut(id).unwrap().at = Some((0.25, 0.75, 0.04));
        d.get_mut(0).unwrap().font = "neon";
        d.get_mut(1).unwrap().format = 4;
        assert_eq!(Desk::read(&d.write()), d);
        assert_eq!(Desk::read("").els.len(), 2);
        let odd = Desk::read("clock 0 nosuch zz 0 1 auto \nclock 0 nosuch ffffff 0 1 9e99,nan,1 \nclock 7 tall ffffff 0 1 auto \nגיבריש\ntext 3 gs 00ff00 1 1 auto שלום עולם");
        assert_eq!(odd.els.iter().filter(|e| e.kind == Kind::Clock).count(), 1);
        assert_eq!(odd.get(0).unwrap().font, "classic");
        assert_eq!(odd.get(3).unwrap().text, "שלום עולם");
        assert!(odd.els.iter().any(|e| e.kind == Kind::Date) && odd.next == 4);
        let mut ids: Vec<u32> = odd.els.iter().map(|e| e.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), odd.els.len());
    }
    #[test]
    fn magnet_catches_holds_and_lets_go() {
        let l = lines(1000.0, 1.0, &[]);
        let at = |c: f32, held| magnet(Some(c - 100.0), Some(c), Some(c + 100.0), &l, held, 1.0);
        assert_eq!(at(480.0, None), None);
        let s = at(493.0, None).expect("catches within 8");
        assert_eq!((s.v, s.edge, s.by), (500.0, Edge::Middle, 7.0));
        assert!(at(488.0, Some(s)).is_some(), "keeps hold at 12");
        assert!(at(485.0, Some(s)).is_none(), "lets go at 15");
        assert_eq!(at(131.0, None).unwrap().edge, Edge::Start);
        assert!(magnet(Some(393.0), Some(493.0), Some(593.0), &l, None, 0.5).is_none(), "the feel follows the screen scale");
    }
    #[test]
    fn neighbours_get_an_even_gap() {
        let l = lines(1000.0, 1.0, &[(100.0, 200.0)]);
        assert_eq!(magnet(Some(219.0), None, None, &l, None, 1.0).unwrap().v, 222.0);
    }
    #[test]
    fn picture_always_covers_the_screen_with_room_to_move() {
        for (pic, scr) in [((2400.0, 1350.0), (1920.0, 1080.0)), ((2400.0, 1350.0), (3440.0, 1440.0)), ((800.0, 1600.0), (1366.0, 768.0)), ((2400.0, 1350.0), (1080.0, 1920.0))] {
            for fo in [(0.0, 0.0), (0.5, 0.4), (1.0, 1.0)] {
                let f = Frame::cover(pic, scr, fo);
                let (rx, ry) = (scr.0 * 0.0174, scr.1 * 0.0174);
                assert!(f.x <= -rx && f.y <= -ry && f.x + f.w >= scr.0 + rx && f.y + f.h >= scr.1 + ry, "{pic:?} {scr:?} {f:?}");
            }
        }
    }
    #[test]
    fn there_is_room_for_the_date() {
        let ink = |e: &Element, s: f32| if e.kind == Kind::Clock { (s * 1.9, s * 0.72) } else { (s * 8.0, s) };
        for scr in [(1920.0, 1080.0), (1366.0, 768.0), (3440.0, 1440.0), (1080.0, 1920.0)] { for size in [0.2, 0.4, 0.6] {
            let f = Frame::cover((1600.0, 900.0), scr, (0.5, 0.46));
            let h = size * f.h * 0.72;
            let mut d = Desk::default();
            d.get_mut(0).unwrap().at = Some((0.5, room(&f, 50.0, h), size));
            let (c, t) = (place(&d, d.get(0).unwrap(), &f, 0.33, 50.0, &ink), place(&d, d.get(1).unwrap(), &f, 0.33, 50.0, &ink));
            assert!(t.1 + t.2 / 2.0 < c.1 - h / 2.0 - 5.0 && t.1 - t.2 / 2.0 > 10.0, "{scr:?} {size}");
        } }
    }
    #[test]
    fn date_follows_the_clock_until_moved() {
        let mut d = Desk::default();
        let f = Frame::cover((2400.0, 1350.0), (1920.0, 1080.0), (0.5, 0.5));
        let ink = |e: &Element, s: f32| if e.kind == Kind::Clock { (s * 1.9, s * 0.72) } else { (s * 8.0, s) };
        let a = place(&d, d.get(1).unwrap(), &f, 0.33, 50.0, &ink);
        d.get_mut(0).unwrap().at = Some((0.3, 0.6, 0.2));
        let b = place(&d, d.get(1).unwrap(), &f, 0.33, 50.0, &ink);
        let c = place(&d, d.get(0).unwrap(), &f, 0.33, 50.0, &ink);
        assert!(a.1 < b.1 && (b.0 - c.0).abs() < 0.01 && b.1 < c.1);
    }
    #[test]
    fn coverage_counts_only_what_is_hidden() {
        let ink = vec![255u8; 4];
        let mut mask = vec![0u8; 100];
        for i in 50..100 { mask[i] = 255 }
        assert_eq!(hidden(&ink, 2, 0, 0, &mask, 10, 10), 0.0);
        assert_eq!(hidden(&ink, 2, 3, 4, &mask, 10, 10), 0.5);
        assert_eq!(hidden(&ink, 2, 3, 20, &mask, 10, 10), 1.0);
    }
}
