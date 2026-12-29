//! Presets: the settings as they were at one moment, with a name to come back to. And the code that brings one to another computer:
//! only what is not as it comes with Noon is in it, so it is short enough to be written by hand.
use crate::layout::{Desk, Element, FACES, Kind};
use crate::model::{Order, Tiles};
use crate::scene::{Look, SCENES, Scene, WINDOWS, scene};
use crate::widget::{Board, KINDS};

/// So many can be kept, and so long a name may be.
pub const MOST: usize = 24;
pub const NAME: usize = 18;

/// `text`: the settings as lines, like in the file of the settings. After them how the desktop looks: `scene`, `design` and `widget`.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Preset { pub id: u16, pub name: String, pub text: String }
/// Why something was put aside: another preset was chosen before it was saved, a code came in its place, or it was deleted.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why { Left, Over, Gone }
const WHY: [(Why, &str); 3] = [(Why::Left, "left"), (Why::Over, "over"), (Why::Gone, "gone")];
/// All of them, and the last thing that would have been lost.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Shelf { pub all: Vec<Preset>, pub aside: Option<(Why, Preset)> }

const ON: &[&str] = &["on", "off"];
const OFF: &[&str] = &["off", "on"];
/// Those that are more than one word of a few.
const ODD: &[&str] = &[];
/// What belongs to a preset, and what each can be, beginning with how it comes. **Codes that were made long ago are read with this**: only add, and only at the end.
const KEYS: &[(&str, &[&str])] = &[
    ("pages", ODD), ("home", ODD), ("shape", &["attached", "pill"]), ("rest", &["line", "hidden", "full"]), ("opens", &["hover", "click"]), ("stay", &["usual", "short", "long"]), ("always-home", OFF), ("music-look", &["cover", "cassette"]), ("music-bars", &["bars", "wave", "dots", "off"]),
    ("messages", ON), ("messages-hidden", OFF), ("messages-only-here", OFF), ("water", OFF), ("water-word", OFF), ("expenses", OFF), ("rest-after", &["off", "45", "60", "90"]), ("waiting", OFF), ("teleprompter", OFF), ("calendar-look", &["month", "week"]), ("shelf-look", &["cards", "list"]),
    ("calendar", ON), ("tasks", ON), ("weather", ON), ("shelf", ON), ("copies", ON), ("notes", ON), ("screen-time", ON), ("load", ON), ("program-sound", ON), ("search", ON), ("shots", ON), ("shot-file", OFF),
    ("song", ON), ("volume", ON), ("keyboard", ON), ("caps", ON), ("num", ON), ("power", ON), ("bluetooth", ON), ("brightness", ON), ("microphone", ON), ("camera", ON), ("game", ON),
    ("meetings", ON), ("reminders", ON), ("rain", ON), ("hebrew-calendar", ON), ("rest-times", ON), ("rest-word", OFF), ("players", ON), ("players-alone", OFF),
    ("wheel", &["volume", "light", "song", "none"]), ("ctrl-wheel", &["volume", "light", "song", "none"]), ("screen", &["mouse", "main", "all"]),
    ("peek", ON), ("convert", ON), ("phone", ON), ("copies-stay", ON), ("shot-key", ON), ("task-key", ON), ("note-key", ON), ("teleprompter-key", ON), ("teleprompter-unseen", ON), ("pick-colour", ON), ("search-in", ODD),
    ("cups", &["8", "1", "2", "3", "4", "5", "6", "7", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20"]), ("waiting-after", &["5", "10", "20", "30"]), ("waiting-look", &["sun", "cards", "plain"]), ("waiting-moves", ON), ("shapes", ON),
];
/// The same for the desktop. Which background it is comes by itself; one from the user's own list goes along as the one it is made of, with everything that was done to it.
const DESK: &[(&str, &[&str])] = &[("desk", ON), ("widgets", OFF), ("colour", &["all", "widgets", "none"]), ("colour-clock", OFF), ("motion", OFF), ("into-windows", OFF),
    ("changes", OFF), ("changes-every", &["30", "1", "2", "5", "10", "15", "20", "45", "60", "90", "120", "180", "240", "360", "480", "720", "1440", "2880", "10080"]), ("changes-only-mine", OFF)];
/// The pages, the tiles of the first one and what the search looks in, by their place in a code. Here too: only at the end.
const PAGE: &[&str] = &["home", "music", "focus", "calendar", "tasks", "weather", "shelf", "copies", "notes", "teleprompter", "screen-time", "water-money", "sound"];
const TILE: &[&str] = &["song", "date", "meeting", "tasks", "weather", "volume"];
const PLACE: &[&str] = &["programs", "files", "windows", "sums", "noon"];

/// The lines that belong to a preset; those of the desktop only if they are wanted, and those of its picture only if that is there.
pub fn lines(text: &str, desk: bool) -> String {
    let there = get(text, "picture").is_some_and(|p| p == "own" || scene(p).is_some());
    let ours = |l: &str| { let k = l.split(' ').next().unwrap_or(""); KEYS.iter().any(|e| e.0 == k) || desk && (there || k != "into-windows") && (k == "picture" && there || DESK.iter().any(|e| e.0 == k)) };
    text.lines().filter(|l| ours(l)).map(|l| format!("{l}\n")).collect()
}
pub fn get<'a>(text: &'a str, key: &str) -> Option<&'a str> { text.lines().filter_map(|l| l.split_once(' ')).find(|l| l.0 == key).map(|l| l.1) }
/// All lines that begin with a word, without it.
pub fn part(text: &str, key: &str) -> String { text.lines().filter_map(|l| l.split_once(' ')).filter(|l| l.0 == key).map(|l| format!("{}\n", l.1)).collect() }
/// Puts together what a preset keeps.
pub fn whole(settings: &str, scene: &str, design: &str, widgets: &str) -> String {
    lines(settings, true) + &format!("scene {scene}\n") + &design.lines().map(|l| format!("design {l}\n")).collect::<String>() + &widget_lines(widgets)
}
fn widget_lines(t: &str) -> String { t.lines().map(|l| format!("widget {l}\n")).collect() }
/// A name as it may be.
pub fn name(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(NAME).collect::<String>().trim().into() }

impl Shelf {
    pub fn read(text: &str) -> Self {
        let mut s = Self::default();
        let mut aside = false;
        for l in text.lines() {
            let Some((k, v)) = l.split_once(' ') else { continue };
            let new = |v: &str| { let (id, n) = v.split_once(' ')?; Some(Preset { id: id.parse().ok().filter(|i| *i > 0)?, name: Some(name(n)).filter(|n| !n.is_empty())?, text: String::new() }) };
            match k {
                "preset" => if let Some(p) = new(v) && s.all.len() < MOST && !s.all.iter().any(|a| a.id == p.id) { s.all.push(p); aside = false },
                "aside" => if let Some((w, v)) = v.split_once(' ') && let (Some(w), Some(p)) = (WHY.iter().find(|y| y.1 == w), new(v)) { s.aside = Some((w.0, p)); aside = true },
                _ => if let Some(p) = if aside { s.aside.as_mut().map(|a| &mut a.1) } else { s.all.last_mut() } { p.text.push_str(l); p.text.push('\n') },
            }
        }
        s
    }
    pub fn text(&self) -> String {
        let one = |p: &Preset| format!("{} {}\n{}", p.id, p.name, p.text);
        self.all.iter().map(|p| format!("preset {}", one(p))).chain(self.aside.iter().map(|(w, p)| format!("aside {} {}", WHY.iter().find(|y| y.0 == *w).unwrap().1, one(p)))).collect()
    }
    pub fn get(&self, id: u16) -> Option<&Preset> { self.all.iter().find(|p| p.id == id) }
    pub fn get_mut(&mut self, id: u16) -> Option<&mut Preset> { self.all.iter_mut().find(|p| p.id == id) }
    /// The one after this.
    pub fn next(&self, id: u16) -> Option<u16> { let i = self.all.iter().position(|p| p.id == id).map_or(0, |i| i + 1); self.all.get(i % self.all.len().max(1)).map(|p| p.id) }
    pub fn add(&mut self, name: String, text: String) -> Option<u16> {
        if self.all.len() >= MOST { return None }
        let id = self.all.iter().chain(self.aside.iter().map(|a| &a.1)).map(|p| p.id).max().unwrap_or(0).checked_add(1)?;
        self.all.push(Preset { id, name, text });
        Some(id)
    }
    /// A name nobody has yet.
    pub fn free(&self, word: &str) -> String { (1..).map(|n| format!("{word} {n}")).find(|n| !self.all.iter().any(|p| p.name == *n)).unwrap() }
    pub fn drop(&mut self, id: u16) { if let Some(i) = self.all.iter().position(|p| p.id == id) { self.aside = Some((Why::Gone, self.all.remove(i))) } }
    /// Puts back what was put aside. Returns which preset it is about.
    pub fn back(&mut self) -> Option<u16> {
        let (_, p) = self.aside.take()?;
        let id = p.id;
        match self.get_mut(id) { Some(old) => old.text = p.text, None => if self.all.len() < MOST { let i = self.all.iter().position(|a| a.id > id).unwrap_or(self.all.len()); self.all.insert(i, p) } else { self.aside = Some((Why::Gone, p)); return None } }
        Some(id)
    }
}

// ---------- the code ----------

/// Why a code was of no use.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum No { Bad, Newer }

/// How much of the desktop is in a code: nothing, all of it, or all but a picture that is only on one computer.
const WITH: u32 = 4;
/// Numbers, each with how many different ones there could be in its place. Together they are one large number, and what is nothing at the end takes no room.
#[derive(Default)]
struct Out(Vec<(u32, u32)>);
impl Out { fn put(&mut self, v: u32, of: u32) { debug_assert!(v < of); self.0.push((v.min(of - 1), of)) } fn flag(&mut self, v: bool) -> bool { self.put(v as u32, 2); v } }
struct In(Vec<u32>);
impl In {
    fn take(&mut self, of: u32) -> u32 {
        let mut rest = 0u64;
        for d in self.0.iter_mut().rev() { let v = rest << 32 | *d as u64; *d = (v / of as u64) as u32; rest = v % of as u64 }
        rest as u32
    }
    fn flag(&mut self) -> bool { self.take(2) == 1 }
}
fn grow(n: &mut Vec<u32>, by: u32, add: u32) {
    let mut c = add as u64;
    for d in n.iter_mut() { let v = *d as u64 * by as u64 + c; *d = v as u32; c = v >> 32 }
    if c > 0 { n.push(c as u32) }
}
/// Letters that cannot be taken for one another.
const SIGNS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// The last three letters of a code, which tell whether the others were written down right.
fn seal(s: &[u8]) -> [u8; 3] { let h = s.iter().fold(0x811c_9dc5u32, |h, b| (h ^ *b as u32).wrapping_mul(0x0100_0193)); let h = h ^ h >> 15; [0, 5, 10].map(|b| SIGNS[(h >> b & 31) as usize]) }
/// A number for a word that stays the same however many others come.
fn stamp(w: &str, of: u32) -> u32 { let h = w.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)); (h ^ h >> 13) % (of - 1) + 1 }

/// Letters of names. The first number stands for a large letter after it, the second for anything else.
const LETTERS: &str = "אבגדהוזחטיכלמנסעפצקרשתךםןףץ abcdefghijklmnopqrstuvwxyz0123456789-'\"׳״.,&+!?/():#_";
const ROOM: u32 = 96;
fn write_name(o: &mut Out, n: &str) {
    let all: Vec<char> = n.chars().take(NAME).collect();
    o.put(all.len() as u32, 32);
    for c in all {
        if let Some(i) = LETTERS.chars().position(|l| l == c) { o.put(i as u32 + 2, ROOM) }
        else if c.is_ascii_uppercase() { o.put(0, ROOM); o.put(c as u32 - 65, 26) }
        else { o.put(1, ROOM); o.put(c as u32, 0x11_0000) }
    }
}
fn read_name(i: &mut In) -> Result<String, No> {
    let n = i.take(32);
    (0..n).map(|_| match i.take(ROOM) { 0 => Ok((65 + i.take(26) as u8) as char), 1 => char::from_u32(i.take(0x11_0000)).ok_or(No::Bad), v => LETTERS.chars().nth(v as usize - 2).ok_or(No::Newer) }).collect()
}

/// How many values there is room for: two need none, and lists that may get longer have some to spare.
fn room(of: &[&str]) -> u32 { if of == ON || of == OFF { 1 } else if of.len() <= 8 { 8 } else { 32 } }
fn odd(k: &str) -> String { match k { "pages" => Order::default().text(), "home" => Tiles::default().text(), _ => PLACE.join(" ") } }
/// What is not as it comes: how many are before it, and what it is.
fn write_keys(o: &mut Out, keys: &[(&str, &[&str])], text: &str) {
    let mut gap = 0;
    for (k, of) in keys {
        let v = get(text, k).unwrap_or("");
        let at = of.iter().position(|w| *w == v);
        if v.is_empty() || if of.is_empty() { v == odd(k) } else { matches!(at, None | Some(0)) } { gap += 1; continue }
        while gap >= 6 { o.put(7, 8); gap -= 6 }
        o.put(gap + 1, 8);
        gap = 0;
        match (*k, at) { ("pages", _) => write_pages(o, v), ("home", _) => write_tiles(o, v), (_, None) => for i in 0..8 { o.flag(PLACE.get(i).is_some_and(|p| !v.split(' ').any(|w| w == *p))); }, (_, Some(i)) => if room(of) > 1 { o.put(i as u32, room(of)) } }
    }
    o.put(0, 8);
}
fn read_keys(i: &mut In, keys: &[(&str, &[&str])]) -> Result<String, No> {
    let mut all: Vec<String> = keys.iter().map(|(k, of)| if of.is_empty() { odd(k) } else { of[0].into() }).collect();
    let mut at = 0;
    loop {
        match i.take(8) {
            0 => break,
            7 => at += 6,
            g => {
                at += g as usize - 1;
                let (k, of) = keys.get(at).ok_or(No::Newer)?;
                all[at] = match (*k, room(of)) {
                    ("pages", _) => read_pages(i)?,
                    ("home", _) => read_tiles(i)?,
                    (_, _) if of.is_empty() => { let off: Vec<bool> = (0..8).map(|_| i.flag()).collect(); if off[PLACE.len()..].contains(&true) { return Err(No::Newer) } let on: Vec<&str> = PLACE.iter().zip(&off).filter(|p| !p.1).map(|p| *p.0).collect(); if on.is_empty() { "none".into() } else { on.join(" ") } }
                    (_, 1) => of[1].into(),
                    (_, r) => (*of.get(i.take(r) as usize).ok_or(No::Newer)?).into(),
                };
                at += 1;
            }
        }
        if at > 4096 { return Err(No::Bad) }
    }
    Ok(keys.iter().zip(&all).map(|(k, v)| format!("{} {v}\n", k.0)).collect())
}
/// Which are hidden; and only if somebody moved them, where they are.
fn write_pages(o: &mut Out, v: &str) {
    let all: Vec<(usize, bool)> = v.split(' ').filter_map(|w| { let (n, off) = w.strip_prefix('-').map_or((w, false), |n| (n, true)); Some((PAGE.iter().position(|p| *p == n)?, off)) }).collect();
    o.put(all.len().min(31) as u32, 32);
    let mut rest: Vec<usize> = usual().into_iter().filter(|p| all.iter().any(|a| a.0 == *p)).collect();
    for p in &rest { o.flag(all.iter().any(|a| a.0 == *p && a.1)); }
    if o.flag(!rest.iter().eq(all.iter().map(|a| &a.0))) { for a in &all { let i = rest.iter().position(|p| *p == a.0).unwrap_or(0); o.put(i as u32, rest.len() as u32); rest.remove(i); } }
}
/// The pages as they come, by their place in the list.
fn usual() -> Vec<usize> { (0..PAGE.len()).collect() }
fn read_pages(i: &mut In) -> Result<String, No> {
    let n = i.take(32) as usize;
    if n > PAGE.len() { return Err(No::Newer) }
    let mut rest: Vec<usize> = (0..n).collect();
    let off: Vec<bool> = rest.iter().map(|_| i.flag()).collect();
    let all: Vec<usize> = if i.flag() { (0..n).map(|_| { let at = i.take(rest.len() as u32) as usize; rest.remove(at) }).collect() } else { rest };
    Ok(Order::read(&all.iter().map(|p| format!("{}{}", if off[*p] { "-" } else { "" }, PAGE[*p])).collect::<Vec<_>>().join(" ")).text())
}
fn write_tiles(o: &mut Out, v: &str) { let all: Vec<usize> = v.split(' ').filter_map(|w| TILE.iter().position(|t| *t == w)).collect(); o.put(all.len().min(7) as u32, 8); for t in all.iter().take(7) { o.put(*t as u32, 16) } }
fn read_tiles(i: &mut In) -> Result<String, No> { let n = i.take(8); let all: Vec<&str> = (0..n).map(|_| TILE.get(i.take(16) as usize).copied().ok_or(No::Newer)).collect::<Result<_, _>>()?; Ok(Tiles::read(&all.join(" ")).text()) }

const SCENE: u32 = 4096;
const FACE: u32 = 1024;
/// A number between -2 and 2, close enough for the eye.
fn write_part(o: &mut Out, v: f32) { o.put(((v + 2.0) * 500.0).round().clamp(0.0, 2047.0) as u32, 2048) }
fn read_part(i: &mut In) -> f32 { i.take(2048) as f32 / 500.0 - 2.0 }
fn parts(l: &mut Look) -> [&mut f32; 11] { [&mut l.warm, &mut l.light, &mut l.haze, &mut l.stars, &mut l.mx, &mut l.my, &mut l.mr, &mut l.a, &mut l.b, &mut l.d, &mut l.near] }
fn write_look(o: &mut Out, s: &Scene, l: &Look) {
    let (mut l, mut was) = (Look { day: s.look().day, ..*l }, s.look());
    if !o.flag(l != was) { return }
    if o.flag(l.sky != was.sky) { o.put(s.skies.iter().position(|k| *k == l.sky).unwrap_or(0) as u32, 32) }
    if o.flag((l.depth, l.seed) != (was.depth, was.seed)) { o.put(l.depth.min(7) as u32, 8); o.put(l.seed.min(127) as u32, 128) }
    o.flag(l.moon != was.moon);
    o.flag(l.lit != was.lit);
    for (v, w) in parts(&mut l).into_iter().zip(parts(&mut was)) { if o.flag(v != w) { write_part(o, *v) } }
}
fn read_look(i: &mut In, s: &Scene) -> Result<Look, No> {
    let mut l = s.look();
    if !i.flag() { return Ok(l) }
    if i.flag() { l.sky = s.skies.get(i.take(32) as usize).copied().ok_or(No::Newer)? }
    if i.flag() { (l.depth, l.seed) = (i.take(8) as u8, i.take(128) as u8) }
    l.moon ^= i.flag();
    l.lit ^= i.flag();
    for v in parts(&mut l) { if i.flag() { *v = read_part(i) } }
    Ok(s.tame(&l))
}
/// The clock and the date. What somebody wrote on the desktop belongs to the computer it is on.
fn write_letters(o: &mut Out, s: &Scene, d: &Desk) {
    let home = s.desk();
    for k in [Kind::Clock, Kind::Date] {
        let of = |d: &Desk| d.els.iter().find(|e| e.kind == k).cloned();
        let (Some(e), Some(h)) = (of(d), of(&home)) else { o.flag(false); continue };
        let bare = |e: &Element| Element { id: 0, text: String::new(), ..e.clone() };
        if !o.flag(bare(&e) != bare(&h)) { continue }
        o.flag(e.on);
        o.flag(e.front);
        o.put(e.format.min(7) as u32, 8);
        if o.flag(e.font != h.font) { o.put(stamp(e.font, FACE), FACE) }
        if o.flag(e.color != h.color) { o.put(e.color & 0xff_ffff, 1 << 24) }
        if o.flag(e.at != h.at) && o.flag(e.at.is_some()) { let (x, y, z) = e.at.unwrap(); for v in [x + 0.5, y + 0.5, z] { o.put((v * 1000.0).round().clamp(0.0, 2047.0) as u32, 2048) } }
    }
}
fn read_letters(i: &mut In, s: &Scene) -> Result<Desk, No> {
    let mut d = s.desk();
    for k in [Kind::Clock, Kind::Date] {
        if !i.flag() { continue }
        let h = d.els.iter_mut().find(|e| e.kind == k).ok_or(No::Bad)?;
        (h.on, h.front, h.format) = (i.flag(), i.flag(), i.take(8) as u8);
        if i.flag() { let f = i.take(FACE); h.font = FACES.iter().find(|a| stamp(a.id, FACE) == f).ok_or(No::Newer)?.id }
        if i.flag() { h.color = i.take(1 << 24) }
        if i.flag() { h.at = if i.flag() { let v = [(); 3].map(|_| i.take(2048) as f32 / 1000.0); Some((v[0] - 0.5, v[1] - 0.5, v[2])) } else { None } }
    }
    Ok(d)
}
/// Which widgets are there and how large. Where they stand goes with the screen, so on another one they find a place by themselves.
fn write_board(o: &mut Out, b: &Board) {
    let of = |b: &Board| KINDS.map(|k| { let w = b.get(k); (w.on, w.big) });
    if o.flag(of(b) != of(&Board::default())) { o.put(KINDS.len() as u32, 32); for (on, big) in of(b) { o.flag(on); o.flag(big); } }
}
fn read_board(i: &mut In) -> Result<Board, No> {
    let mut b = Board::default();
    if i.flag() {
        let n = i.take(32) as usize;
        if n > KINDS.len() { return Err(No::Newer) }
        for k in &KINDS[..n] { let (on, big) = (i.flag(), i.flag()); if let Some(w) = b.all.iter_mut().find(|w| w.kind == *k) { (w.on, w.big) = (on, big) } }
    }
    Ok(b)
}

/// The code of a preset, the desktop with it if that is wanted, and its picture if it is one that other computers have too.
pub fn code(p: &Preset, desk: bool) -> String {
    let mut o = Out::default();
    write_name(&mut o, &p.name);
    write_keys(&mut o, KEYS, &p.text);
    let s = get(&p.text, "picture").and_then(|w| if w == "own" { Some(&WINDOWS) } else { scene(w).and_then(|k| SCENES.iter().find(|s| s.id == k.photo())) });
    let widgets = Board::read(&part(&p.text, "widget"));
    if desk && s.is_none() && get(&p.text, "widgets").is_some() {
        o.put(2, WITH);
        write_keys(&mut o, DESK, &lines(&p.text, true));
        write_board(&mut o, &widgets);
    }
    if let Some(s) = s.filter(|_| desk) {
        o.put(1, WITH);
        write_keys(&mut o, DESK, &p.text);
        o.put(if s.is_windows() { 0 } else { stamp(s.id, SCENE) }, SCENE);
        let design = part(&p.text, "design");
        // It may be of another picture than the one that is chosen: Windows' own with the clock in it.
        let same = get(&p.text, "scene").is_some_and(|w| if s.is_windows() { w == s.id } else { get(&p.text, "picture") == Some(w) }) && !design.is_empty();
        let (l, d) = if same { (Look::read(&design, s), Desk::read(&design)) } else { (s.look(), s.desk()) };
        write_look(&mut o, s, &l);
        write_letters(&mut o, s, &d);
        write_board(&mut o, &widgets);
    }
    let mut n = vec![];
    for (v, of) in o.0.iter().rev() { grow(&mut n, *of, *v) }
    let mut i = In(n);
    let mut s = vec![];
    while i.0.iter().any(|d| *d != 0) { s.push(SIGNS[i.take(32) as usize]) }
    let end = seal(&s);
    s.extend(end);
    std::iter::once("NOON".to_string()).chain(s.chunks(4).map(|c| String::from_utf8_lossy(c).into_owned())).collect::<Vec<_>>().join("-")
}
/// Reads a code that was copied or written by hand: small letters, letters that look like others, no lines between them, or with the keyboard still in Hebrew.
pub fn read(text: &str) -> Result<Preset, No> {
    const KEYS_HE: &str = "/'קראטוןםפשדגכעיחלךזסבהנמצ";
    const KEYS_EN: &str = "QWERTYUIOPASDFGHJKLZXCVBNM";
    let he = text.chars().any(|c| ('א'..='ת').contains(&c));
    let s: Vec<u8> = text.chars().filter_map(|c| {
        let c = if he { KEYS_HE.chars().position(|k| k == c).and_then(|i| KEYS_EN.chars().nth(i)).unwrap_or(c) } else { c };
        match c.to_ascii_uppercase() { 'O' => Some(b'0'), 'I' | 'L' => Some(b'1'), 'U' => Some(b'V'), c if c.is_ascii() && SIGNS.contains(&(c as u8)) => Some(c as u8), _ => None }
    }).collect();
    let fits = |s: &[u8]| s.len() > 3 && s.len() < 600 && { let (a, b) = s.split_at(s.len() - 3); seal(a) == b };
    let s = match s.strip_prefix(b"N00N") { Some(r) if fits(r) => r, _ if fits(&s) => &s, _ => return Err(No::Bad) };
    let mut n = vec![];
    for c in s[..s.len() - 3].iter().rev() { grow(&mut n, 32, SIGNS.iter().position(|k| k == c).unwrap_or(0) as u32) }
    let mut i = In(n);
    let name = name(&read_name(&mut i)?);
    if name.is_empty() { return Err(No::Bad) }
    let mut text = read_keys(&mut i, KEYS)?;
    let with = i.take(WITH);
    if with > 2 { return Err(No::Newer) }
    if with > 0 { text += &read_keys(&mut i, DESK)? }
    if with == 2 { text = lines(&text, true) + &widget_lines(&read_board(&mut i)?.text()) }
    if with == 1 {
        let at = i.take(SCENE);
        let s = if at == 0 { &WINDOWS } else { SCENES.iter().find(|s| stamp(s.id, SCENE) == at).ok_or(No::Newer)? };
        let (l, d, b) = (read_look(&mut i, s)?, read_letters(&mut i, s)?, read_board(&mut i)?);
        text += &format!("picture {}\n", if s.is_windows() { "own" } else { s.id });
        text = whole(&text, s.id, &(if s.is_windows() { String::new() } else { l.write() } + &d.write()), &b.text());
    }
    if i.0.iter().any(|d| *d != 0) { return Err(No::Newer) }
    Ok(Preset { id: 0, name, text })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{PAGES, TILES};
    /// The settings as they come, as this module knows them.
    fn usual_text() -> String { KEYS.iter().chain(DESK).map(|(k, of)| format!("{k} {}\n", if of.is_empty() { odd(k) } else { of[0].into() })).collect::<String>() + "picture dawn\n" }
    fn with(changes: &[(&str, &str)]) -> String { usual_text().lines().map(|l| { let k = l.split(' ').next().unwrap(); format!("{k} {}\n", changes.iter().find(|c| c.0 == k).map_or(&l[k.len() + 1..], |c| c.1)) }).collect() }
    fn there_and_back(name: &str, text: &str, desk: bool) -> (String, Preset) { let c = code(&Preset { id: 3, name: name.into(), text: text.into() }, desk); let p = read(&c).unwrap_or_else(|e| panic!("{c}: {e:?}")); assert_eq!(p.name, name); (c, p) }

    /// Every setting there is either belongs to a preset or is known to stay where it is.
    #[test] fn no_setting_is_forgotten() {
        const STAYS: [&str; 9] = ["language", "updates", "card", "large", "view-large", "background", "preset", "preset-desk", "preset-key"];
        let app = include_str!("app.rs");
        let from = app.find("    fn text(&self) -> String {").unwrap();
        let body = &app[from..from + app[from..].find("].iter()").unwrap()];
        let found: Vec<&str> = body.split("(\"").skip(1).map(|s| s.split('"').next().unwrap()).filter(|k| k.chars().all(|c| c.is_ascii_lowercase() || c == '-')).collect();
        assert!(found.len() > 70, "{found:?}");
        for k in &found { assert!(STAYS.contains(k) || *k == "picture" || KEYS.iter().chain(DESK).any(|e| e.0 == *k), "{k} is new: say in preset.rs whether it belongs to a preset") }
        for (k, _) in KEYS.iter().chain(DESK) { assert!(found.contains(k), "there is no {k}") }
    }
    #[test] fn lists_go_with_the_others() {
        for p in PAGES { assert!(PAGE.contains(&p.id()), "{} has to be added at the end of PAGE", p.id()) }
        assert_eq!(PAGES.map(|p| p.id()).to_vec(), PAGE.to_vec(), "when pages come in between, `usual` has to follow");
        for t in TILES { assert!(TILE.contains(&t.id())) }
        assert_eq!(crate::find::write(&[true; 5]), PLACE.join(" "));
        let once = |all: Vec<u32>| { let n = all.len(); let s: std::collections::HashSet<u32> = all.into_iter().collect(); assert_eq!(s.len(), n) };
        once(SCENES.iter().map(|s| stamp(s.id, SCENE)).collect());
        once(FACES.iter().map(|f| stamp(f.id, FACE)).collect());
        assert!(LETTERS.chars().count() < ROOM as usize - 2);
    }
    #[test] fn a_code_is_short_and_comes_back_whole() {
        let (c, p) = there_and_back("בית", &usual_text(), false);
        assert_eq!(p.text, lines(&usual_text(), false));
        assert!(c.len() <= 19, "{c}");
        let work = with(&[("shape", "pill"), ("rest", "hidden"), ("messages-hidden", "on"), ("water", "on"), ("expenses", "on"), ("rest-after", "60"), ("calendar-look", "week"), ("cups", "10"), ("wheel", "song"), ("search-in", "programs files"), ("home", "meeting tasks"), ("pages", "home music focus calendar tasks weather -shelf -copies notes teleprompter screen-time -water-money sound")]);
        let (c, p) = there_and_back("עבודה", &work, false);
        assert_eq!(p.text, lines(&work, false));
        assert!(c.len() <= 48, "{} {c}", c.len());
        let moved = with(&[("pages", "home sound tasks music focus calendar -weather shelf copies notes teleprompter screen-time water-money"), ("search-in", "none")]);
        assert_eq!(there_and_back("Work 2", &moved, false).1.text, lines(&moved, false));
        for n in ["Ünïcode 🙂", "A", "ערב, שקט!", "מצגת (3)"] { there_and_back(n, &moved, false); }
    }
    #[test] fn the_desktop_comes_along() {
        for s in SCENES.iter().chain([&WINDOWS]) {
            let mut r = 0.13f32;
            let mut luck = || { r = (r * 7.77 + 0.31).fract(); r };
            let (l, at) = if s.is_windows() { (s.look(), (0.4, 0.4, 0.3)) } else { s.luck(&s.look(), &mut luck) };
            let mut d = s.desk();
            for e in &mut d.els { if e.kind == Kind::Clock { (e.font, e.color, e.at) = ("neon", 0x12ab9f, Some(at)) } else { e.format = 2 } }
            d.add_text("רק כאן");
            let mut b = Board::default();
            b.turn(crate::widget::Kind::Focus);
            let set = with(&[("widgets", "on"), ("colour", "none"), ("picture", if s.is_windows() { "own" } else { s.id })]);
            let text = whole(&set, s.id, &(if s.is_windows() { String::new() } else { l.write() } + &d.write()), &b.text());
            let (c, p) = there_and_back("בית", &text, true);
            assert!(c.len() <= 90, "{} {c}", c.len());
            assert_eq!(lines(&p.text, true).lines().collect::<std::collections::BTreeSet<_>>(), lines(&text, true).lines().collect());
            assert_eq!(get(&p.text, "scene"), Some(s.id));
            let design = part(&p.text, "design");
            let (nl, nd) = (Look::read(&design, s), Desk::read(&design));
            let near = |a: f32, b: f32| assert!((a - b).abs() < 0.0021, "{} {a} {b}", s.id);
            assert_eq!((nl.sky, nl.moon, nl.depth, nl.seed, nl.lit), (l.sky, l.moon, l.depth, l.seed, l.lit), "{}", s.id);
            for (a, b) in parts(&mut nl.clone()).into_iter().zip(parts(&mut l.clone())) { near(*a, *b) }
            let c = nd.els.iter().find(|e| e.kind == Kind::Clock).unwrap();
            assert_eq!((c.font, c.color), ("neon", 0x12ab9f));
            near(c.at.unwrap().0, at.0); near(c.at.unwrap().1, at.1); near(c.at.unwrap().2, at.2);
            assert!(!nd.els.iter().any(|e| e.kind == Kind::Text), "what was written stays");
            assert_eq!(Board::read(&part(&p.text, "widget")).get(crate::widget::Kind::Focus).on, true);
            // Without the desktop nothing of it is in there.
            assert_eq!(there_and_back("בית", &text, false).1.text, lines(&text, false));
        }
    }
    #[test] fn a_picture_of_ones_own_stays() {
        let mut b = Board::default();
        b.turn(crate::widget::Kind::Focus);
        let text = usual_text().replace("picture dawn", "picture my7").replace("widgets off", "widgets on") + "scene my7\ndesign mist 0.4\n" + &widget_lines(&b.text());
        let (c, p) = there_and_back("בית", &text, true);
        assert!(c.len() <= 40, "{} {c}", c.len());
        assert_eq!((get(&p.text, "widgets"), get(&p.text, "picture"), get(&p.text, "scene"), get(&p.text, "into-windows")), (Some("on"), None, None, None));
        assert!(Board::read(&part(&p.text, "widget")).get(crate::widget::Kind::Focus).on);
        assert_eq!(lines(&p.text, true), lines(&text, true));
        assert_eq!(code(&p, true), c, "from there it goes on as it came");
        assert_eq!(there_and_back("בית", &text, false).1.text, lines(&text, false));
    }
    #[test] fn a_code_can_be_written_by_hand() {
        let work = with(&[("shape", "pill"), ("water", "on"), ("cups", "12")]);
        let c = code(&Preset { id: 1, name: "עבודה".into(), text: work }, false);
        let p = read(&c).unwrap();
        assert_eq!(read(&c.to_lowercase()), Ok(p.clone()));
        assert_eq!(read(&c.replace('-', " ")), Ok(p.clone()));
        assert_eq!(read(&c["NOON-".len()..]), Ok(p.clone()));
        assert_eq!(read(&c.replace('0', "o").replace('1', "l")), Ok(p.clone()));
        assert_eq!(read(&format!("  הנה\u{200f}: {c}\n")).is_ok(), false, "words around it are not a code");
        let he: String = c.to_lowercase().chars().map(|k| "QWERTYUIOPASDFGHJKLZXCVBNM".to_lowercase().chars().position(|e| e == k).map_or(k, |i| "/'קראטוןםפשדגכעיחלךזסבהנמצ".chars().nth(i).unwrap())).collect();
        assert_eq!(read(&he), Ok(p.clone()));
        // One wrong letter is noticed.
        let s: Vec<char> = c.chars().collect();
        for i in 5..s.len() { if s[i] == '-' { continue } for w in ['7', 'K', 'Z'] { if s[i] == w { continue } let mut t = s.clone(); t[i] = w; assert_eq!(read(&t.iter().collect::<String>()), Err(No::Bad)) } }
        // And two that changed places.
        for i in 5..s.len() - 1 { if s[i] == '-' || s[i + 1] == '-' || s[i] == s[i + 1] { continue } let mut t = s.clone(); t.swap(i, i + 1); assert_eq!(read(&t.iter().collect::<String>()), Err(No::Bad)) }
        for bad in ["", "NOON", "NOON-", "שלום", "https://example.com/abc", "000"] { assert!(read(bad).is_err(), "{bad}") }
    }
    /// A code that was made once has to be read forever.
    #[test] fn old_codes_stay_good() {
        for (c, name, some) in OLD { let p = read(c).unwrap(); assert_eq!(p.name, *name); for (k, v) in *some { assert_eq!(get(&p.text, k), Some(*v), "{k}") } }
    }
    const OLD: &[(&str, &str, &[(&str, &str)])] = &[
        // 0.14.0: the settings alone, with the desktop, and with a desktop whose picture stayed.
        ("NOON-5H9Z-8ATX-8XWB-W73W-ZZZW-4BHC-K", "עבודה", &[("shape", "pill"), ("rest", "hidden"), ("water", "on"), ("cups", "12"), ("volume", "on"), ("pages", "home music focus calendar tasks weather -shelf -copies notes teleprompter screen-time -water-money sound")]),
        ("NOON-60XF-J5R7-EAQC-SNA9-8F8D-BH4G-RXA4-264S-GDYA-WEH", "Home 2", &[("shape", "attached"), ("widgets", "on"), ("colour", "none"), ("picture", "night"), ("scene", "night")]),
        ("NOON-331G-PVMF-SGJZ-7ZVS", "בית", &[("shape", "attached"), ("widgets", "on"), ("colour", "none")]),
    ];
    #[test] fn anything_can_come() {
        // Letters at random with the right ending must never break anything.
        let mut r = 7u32;
        let mut next = || { r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); r >> 16 };
        let mut good = 0;
        for _ in 0..4000 { let mut s: Vec<u8> = (0..next() % 80).map(|_| SIGNS[(next() % 32) as usize]).collect(); let e = seal(&s); s.extend(e); if let Ok(p) = read(std::str::from_utf8(&s).unwrap()) { good += 1; assert!(!p.name.is_empty() && p.name.chars().count() <= NAME); code(&p, true); } }
        assert!(good > 0);
    }
    #[test] fn the_file_reads_what_it_wrote() {
        let mut s = Shelf::default();
        assert_eq!(s.next(0), None);
        let a = s.add("בית".into(), usual_text()).unwrap();
        let b = s.add("Work  1".into(), whole(&usual_text(), "dawn", "look x\nclock y", "clock on small")).unwrap();
        s.get_mut(b).unwrap().name = name(" Work   1 \n");
        assert_eq!((a, b, s.next(0), s.next(a), s.next(b)), (1, 2, Some(1), Some(2), Some(1)));
        assert_eq!(s.free("פריסט"), "פריסט 1");
        s.aside = Some((Why::Left, Preset { id: 1, name: "בית".into(), text: with(&[("shape", "pill")]) }));
        assert_eq!(Shelf::read(&s.text()), s);
        assert_eq!(part(&s.get(b).unwrap().text, "design"), "look x\nclock y\n");
        // What was not saved can be saved after all.
        assert_eq!(s.back(), Some(1));
        assert_eq!((get(&s.get(1).unwrap().text, "shape"), &s.aside), (Some("pill"), &None));
        // What was deleted comes back to its place.
        s.drop(1);
        assert_eq!(s.all.len(), 1);
        assert_eq!(Shelf::read(&s.text()), s);
        assert_eq!((s.back(), s.all[0].id, s.back()), (Some(1), 1, None));
        for i in 0..40 { s.add(format!("{i}"), String::new()); }
        assert_eq!(s.all.len(), MOST);
        assert_eq!(Shelf::read("preset x y\nvolume on\npreset 0 z\npreset 4 \naside what 3 a\nshape pill\n"), Shelf::default());
    }
    #[test] fn only_what_belongs_there() {
        let t = "updates off\nlanguage en\nvolume off\npicture dune\nwidgets on\nscene dune\n";
        assert_eq!(lines(t, false), "volume off\n");
        assert_eq!(lines(t, true), "volume off\npicture dune\nwidgets on\n");
        assert_eq!(lines("volume off\npicture own123\nwidgets on\n", true), "volume off\nwidgets on\n", "without its picture the rest of the desktop still belongs");
        assert_eq!(name("  a \t b\u{7}  "), "a b");
        assert_eq!(name(&"א".repeat(50)).chars().count(), NAME);
    }
}
