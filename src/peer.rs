//! A look into a file from the shelf, and what can be done with it there: play it, turn it into another kind, hand it to a phone.
//! The work itself is done by short second processes. They start when they are asked for, and are gone once nobody needs them.
use crate::app::{Settings, log};
use crate::gfx::Pixels;
use crate::second::Second;
use crate::services::{News, Post};
use crate::tools;
use crate::view::Act;
use crate::view::peek::{Link, Peek, Side, VIEW};
use crate::win::{Ev, Notch};
use noon::model::{Page, View};
use noon::peek::{Form, Kind};
use noon::qr::Code;
use noon::stash;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::core::HSTRING;

/// Which of the second processes it is from: each has a number, and one that was sent away is not listened to any more. Nothing in it: it has ended.
pub struct Mail { id: u32, m: Option<(u8, Vec<u8>)> }
/// A file on its way to another kind. Nothing half done stays behind.
struct Turn { id: u32, it: Second, from: String, to: Option<String>, far: u8, name: String }
impl Drop for Turn { fn drop(&mut self) { if let Some(to) = self.to.take() { self.it.end(); let _ = std::fs::remove_file(to); } } }
/// What a phone can reach now. It goes on when the island is closed.
struct Give { id: u32, _it: Second, files: Vec<String>, link: Link, sent: usize, got: usize, coming: Option<u8>, since: f64 }
#[derive(Default)]
pub struct Peer {
    look: Option<(u32, Second)>, turn: Option<Turn>, give: Option<Give>, last: u32,
    /// The page is open. Where to go in a sound that is only just beginning. The keyboard was taken at this time.
    open: bool, jump: Option<f64>, took: Option<f64>,
}
/// So long the code stays in front when nobody comes: the link itself lives on.
const WAITS: f64 = 120.0;
fn here(n: &Notch) -> bool { n.m.view == View::Page(Page::Peek) }
fn start(post: Post, flag: &str, id: u32) -> Option<Second> {
    Second::start(flag, move |m| post.send(News::Peer(Mail { id, m }))).map_err(|e| log(&format!("{flag}: {e}"))).ok()
}
fn number<T: std::str::FromStr + Default>(s: Option<&str>) -> T { s.and_then(|s| s.parse().ok()).unwrap_or_default() }

impl Peer {
    pub fn on(&mut self, n: &mut Notch, set: &Settings, e: &Ev) {
        if !set.shelf { return }
        match *e {
            Ev::Tool(Act::File(i)) if set.peek => if let Some(f) = n.d.kit.files.get(i as usize).filter(|f| f.there) {
                let p = f.path.clone();
                self.show(n, set, p);
                n.m.visit(Page::Peek, false, n.now());
                self.keyboard(n);
                // The second of two quick presses opens it for real, wherever the page put its things.
                n.twice();
            },
            Ev::Tool(Act::Phone) if set.phone => {
                n.d.kit.peek = Peek { side: Side::Phone, phone: true, ..Default::default() };
                n.m.visit(Page::Peek, false, n.now());
                self.keyboard(n);
                self.hand(n, set);
            }
            Ev::Tool(a) if here(n) => self.act(n, set, a),
            Ev::Key(k, ..) if here(n) => self.key(n, set, VIRTUAL_KEY(k)),
            Ev::Blur if here(n) && self.took.take().is_some_and(|t| n.now() - t < 0.5) => n.focus(true),
            _ => {}
        }
    }
    fn keyboard(&mut self, n: &mut Notch) { self.took = Some(n.now()); n.focus(false) }
    fn number(&mut self) -> u32 { self.last += 1; self.last }
    /// Begins to look into a file. What was there of another one is over.
    fn show(&mut self, n: &mut Notch, set: &Settings, path: String) {
        let k = &mut n.d.kit;
        let dir = k.files.iter().any(|f| f.path == path && f.dir);
        k.peek = Peek {
            kind: Kind::of(&path, dir), good: 80, turns: set.turn, phone: set.phone, more: k.files.iter().filter(|f| f.there).count() > 1,
            busy: self.turn.as_ref().map(|t| (t.far, t.name.clone())), path, ..Default::default()
        };
        (self.jump, self.look) = (None, None);
        let (id, s) = (self.number(), n.scale());
        if let Some(mut it) = start(n.post.clone(), "--peek", id) {
            it.say(&format!("o {} {} {}", (VIEW.0 * s).round(), (VIEW.1 * s).round(), n.d.kit.peek.path));
            self.look = Some((id, it));
        } else { n.d.kit.peek.fault = Some("read".into()) }
        n.again();
    }
    fn ask(&mut self, s: &str) { if let Some((_, it)) = &mut self.look { it.say(s) } }
    fn act(&mut self, n: &mut Notch, set: &Settings, a: Act) {
        let p = &mut n.d.kit.peek;
        match a {
            Act::Side(0) => p.side = Side::Facts,
            Act::Side(1) => { p.side = Side::Turn; p.fault = None; if p.form.is_none() { p.form = p.kind.first(&p.path) } self.weigh(n) }
            Act::Side(_) => { p.side = Side::Phone; self.hand(n, set) }
            Act::Form(i) => { p.form = p.kind.forms().get(i as usize).copied(); p.heavy = None; self.weigh(n) }
            Act::Good => self.weigh(n),
            Act::Make => self.make(n),
            Act::Halt => { self.turn = None; p.busy = None }
            Act::Launch => {
                let p = HSTRING::from(p.path.as_str());
                let _ = std::thread::Builder::new().name("open".into()).spawn(move || unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); crate::app::launch(&p); CoUninitialize(); });
                return n.shut();
            }
            Act::Roll => self.roll(n),
            Act::Track | Act::Spot => if let Some(v) = p.hand.take() {
                let t = v as f64 * p.secs;
                if let Some(o) = &mut p.play { o.0 = t; self.ask(&format!("j {t}")) } else { self.jump = Some(t); self.roll(n) }
            },
            Act::Sheet(d) => { let to = (p.page as i64 + d as i64).clamp(0, p.pages.max(1) as i64 - 1) as u32; if to != p.page { p.page = to; self.ask(&format!("p {to}")) } }
            _ => return,
        }
        n.again();
    }
    fn key(&mut self, n: &mut Notch, set: &Settings, k: VIRTUAL_KEY) {
        let p = &n.d.kit.peek;
        let (lone, pdf) = (p.path.is_empty(), p.kind == Kind::Pdf && p.side == Side::Facts);
        match k {
            VK_ESCAPE if p.side != Side::Facts && !lone => self.act(n, set, Act::Side(0)),
            VK_ESCAPE => n.shut(),
            VK_SPACE => { n.press(Act::Go(Page::Shelf)); let t = n.now(); n.m.leave(t + 1.6) }
            VK_RETURN if p.side == Side::Turn => if p.busy.is_none() { self.act(n, set, Act::Make) },
            VK_RETURN if !lone => self.act(n, set, Act::Launch),
            VK_PRIOR => self.act(n, set, Act::Sheet(-1)),
            VK_NEXT => self.act(n, set, Act::Sheet(1)),
            VK_UP if pdf => self.act(n, set, Act::Sheet(-1)),
            VK_DOWN if pdf => self.act(n, set, Act::Sheet(1)),
            // The next one is where the shelf has it: to the left in Hebrew.
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if !lone => {
                let on = match k { VK_LEFT => set.rtl, VK_RIGHT => !set.rtl, k => k == VK_DOWN };
                let all: Vec<&String> = n.d.kit.files.iter().filter(|f| f.there).map(|f| &f.path).collect();
                if all.len() < 2 { return }
                let at = all.iter().position(|f| **f == p.path).unwrap_or(0);
                let to = all[(at + if on { 1 } else { all.len() - 1 }) % all.len()].clone();
                self.show(n, set, to);
            }
            _ => {}
        }
    }
    /// Plays it, or holds it and lets it go on.
    fn roll(&mut self, n: &mut Notch) {
        let p = &mut n.d.kit.peek;
        if !p.plays() { return }
        let film = (p.kind == Kind::Film).then(|| p.film(n.m.rtl));
        match &mut p.play { Some(o) => o.1 = !o.1, None => p.play = Some((0.0, true)) }
        p.fault = None;
        let at = film.map(|r| n.place_of(r)).map(|(x, y, w, h)| format!("{} {x} {y} {w} {h}", n.feel().0 as isize)).unwrap_or_default();
        self.ask(format!("f {at}").trim_end());
    }
    /// How heavy a picture would be: that is known only once it is made. A sound or a film has as many bits as it is given.
    fn weigh(&mut self, n: &mut Notch) {
        let p = &n.d.kit.peek;
        if p.kind == Kind::Picture && let Some(f) = p.form { let s = format!("e {} {} {}", f.ending(), p.good, p.path); self.ask(&s) }
    }
    fn make(&mut self, n: &mut Notch) {
        let id = self.number();
        let p = &mut n.d.kit.peek;
        let Some(f) = p.form.filter(|_| self.turn.is_none()) else { return };
        let Some(mut it) = start(n.post.clone(), "--peek", id) else { return p.fault = Some("turn".into()) };
        it.say(&format!("c {} {} {}", f.ending(), p.good, p.path));
        let name = format!("{}.{}", stash::name(&p.path).rsplit_once('.').map_or(stash::name(&p.path), |a| a.0), f.ending());
        p.busy = Some((0, name.clone()));
        self.turn = Some(Turn { id, it, from: p.path.clone(), to: None, far: 0, name });
    }
    /// Opens the way for a phone, or shows the one that is open already.
    fn hand(&mut self, n: &mut Notch, set: &Settings) {
        let p = &n.d.kit.peek;
        let files: Vec<String> = if p.path.is_empty() { n.d.kit.files.iter().filter(|f| f.there && !f.dir).map(|f| f.path.clone()).collect() } else { vec![p.path.clone()] };
        let alive = |g: &Give| matches!(g.link, Link::Coming | Link::Open(_) | Link::There) && g.files == files;
        if !self.give.as_ref().is_some_and(alive) {
            self.give = None;
            let id = self.number();
            let Some(mut it) = start(n.post.clone(), "--share", id) else { n.d.kit.peek.link = Link::None; return n.again() };
            for f in &files { it.say(&format!("f {f}")) }
            it.say(if set.rtl { "g he" } else { "g en" });
            self.give = Some(Give { id, _it: it, files, link: Link::Coming, sent: 0, got: 0, coming: None, since: 0.0 });
        }
        if let Some(g) = &mut self.give { g.since = n.now() }
        self.linked(n);
    }
    fn linked(&self, n: &mut Notch) {
        let p = &mut n.d.kit.peek;
        if let Some(g) = &self.give && (p.path.is_empty() || g.files.len() == 1 && g.files[0] == p.path) { (p.link, p.sent, p.got, p.coming) = (g.link.clone(), g.sent, g.got, g.coming); n.again() }
    }
    /// Takes in what came back. Returns when it wants to be asked again.
    pub fn run(&mut self, n: &mut Notch, set: &Settings) -> Option<f64> {
        for m in std::mem::take(&mut n.peers) { self.mail(n, set, m) }
        let (t, on) = (n.now(), here(n) && !n.m.hidden);
        if !on {
            // What is seen while it goes away stays as it is, and is forgotten with the rest of the shelf.
            if self.open { (self.open, self.look, self.jump, n.m.held) = (false, None, None, false); n.d.kit.peek.play = None; n.unfocus(); n.tidy() }
            return None;
        }
        self.open = true;
        // It stays while something plays, is being made, or waits for the phone, even when the mouse goes.
        let p = &n.d.kit.peek;
        let waits = if p.side == Side::Phone && matches!(p.link, Link::Coming | Link::Open(_)) { self.give.as_ref().map(|g| g.since + WAITS - t).filter(|l| *l > 0.0) } else { None };
        let hold = p.play.is_some_and(|p| p.1) || p.side == Side::Turn && p.busy.is_some() || waits.is_some();
        if hold != n.m.held { n.m.held = hold; if !hold && !n.m.inside { n.m.leave(t + 2.0); n.again() } }
        waits
    }
    fn mail(&mut self, n: &mut Notch, set: &Settings, m: Mail) {
        if self.look.as_ref().is_some_and(|l| l.0 == m.id) { return self.seen(n, m.m) }
        if self.turn.as_ref().is_some_and(|t| t.id == m.id) { return self.turned(n, set, m.m) }
        if self.give.as_ref().is_some_and(|g| g.id == m.id) { self.given(n, set, m.m) }
    }
    fn seen(&mut self, n: &mut Notch, m: Option<(u8, Vec<u8>)>) {
        let Some((c, b)) = m else { self.look = None; let p = &mut n.d.kit.peek; p.play = None; if !p.known { p.fault = Some("read".into()) } return n.again() };
        if c == b'P' {
            let two = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]) as u32;
            if b.len() < 6 || two(0) != n.d.kit.peek.page { return }
            let px = Pixels { w: two(2), h: two(4), data: b[6..].to_vec() };
            if px.data.len() == (px.w * px.h * 4) as usize { n.d.kit.peek.art = n.art(&px); n.again() }
            return;
        }
        if c == b'W' { n.d.kit.peek.wave = if b.is_empty() { vec![36; crate::look::BARS] } else { b }; return n.again() }
        let s = String::from_utf8_lossy(&b).into_owned();
        let p = &mut n.d.kit.peek;
        match c {
            b'F' => {
                let (head, more) = s.split_once('\n').unwrap_or((&s, ""));
                let mut h = head.split('\t');
                if h.next() == Some("Folder") { p.kind = Kind::Folder }
                (p.size, p.wide, p.high, p.secs, p.many) = (number(h.next()), number(h.next()), number(h.next()), number(h.next()), number(h.next()));
                p.words = more.lines().take(60).map(|l| l.into()).collect();
                (p.known, p.fault) = (true, None);
            }
            b'N' => p.pages = number(Some(&s)),
            b'S' => { let v: f64 = number(Some(&s)); if v > 0.0 { p.secs = v } }
            b'E' => { let mut h = s.split(' '); if h.next().and_then(Form::read) == p.form { h.next(); p.heavy = h.next().and_then(|v| v.parse().ok()) } }
            b'T' => {
                let mut h = s.split(' ');
                let (at, long, how): (f64, f64, u8) = (number(h.next()), number(h.next()), number(h.next()));
                if p.secs <= 0.0 { p.secs = long }
                p.play = (how < 2).then_some((at, how == 1));
                if let Some(t) = self.jump.take_if(|_| how == 1) { if let Some(o) = &mut p.play { o.0 = t } self.ask(&format!("j {t}")) }
            }
            b'X' => { if s == "play" { p.play = None } log(&format!("a look into a file: {s}")); p.fault = Some(s) }
            _ => return,
        }
        n.again();
    }
    fn turned(&mut self, n: &mut Notch, set: &Settings, m: Option<(u8, Vec<u8>)>) {
        let Some(t) = &mut self.turn else { return };
        let s = m.as_ref().map(|m| String::from_utf8_lossy(&m.1).into_owned()).unwrap_or_default();
        let bad = match m.as_ref().map(|m| m.0) {
            Some(b'B') => { t.name = stash::name(&s).into(); t.to = Some(s); None }
            Some(b'C') => { t.far = m.and_then(|m| m.1.first().copied()).unwrap_or(0).min(100); None }
            Some(b'D') => {
                let (size, to) = s.split_once('\t').unwrap_or(("0", &s));
                let (from, size, to) = (t.from.clone(), stash::size(number(Some(size))), to.to_string());
                t.to = None;
                (self.turn, n.d.kit.peek.busy) = (None, None);
                log(&format!("a file was turned into {}", stash::ending(&to)));
                let shown = here(n) && n.d.kit.peek.path == from;
                if shown || n.m.view == View::Page(Page::Shelf) { n.kits.push(tools::Mail::Landed(vec![to])); return n.again() }
                let name = stash::name(&to).to_string();
                n.kits.push(tools::Mail::Kept(vec![to]));
                return n.say("archive", if set.rtl { format!("\u{200f}{name} במדף, \u{2066}{size}\u{2069}") } else { format!("{name} is on the shelf, {size}") });
            }
            Some(b'X') => Some(s),
            None => Some("turn".into()),
            _ => None,
        };
        if let Some(e) = bad {
            log(&format!("turning a file into another kind: {e}"));
            let from = t.from.clone();
            (self.turn, n.d.kit.peek.busy) = (None, None);
            if here(n) && n.d.kit.peek.path == from { (n.d.kit.peek.fault, n.d.kit.peek.side) = (Some(e), Side::Facts) }
            else { n.say("refresh-cw", if set.rtl { "ההמרה לא הצליחה" } else { "The file could not be converted" }.into()) }
        } else { n.d.kit.peek.busy = Some((t.far, t.name.clone())) }
        n.again();
    }
    fn given(&mut self, n: &mut Notch, set: &Settings, m: Option<(u8, Vec<u8>)>) {
        let Some(g) = &mut self.give else { return };
        let s = m.as_ref().map(|m| String::from_utf8_lossy(&m.1).into_owned()).unwrap_or_default();
        match m.as_ref().map(|m| m.0) {
            Some(b'U') => g.link = Code::new(&s).map_or(Link::None, Link::Open),
            Some(b'V') => g.link = Link::There,
            Some(b'S') => (g.sent, g.link) = (g.sent + 1, Link::There),
            Some(b'C') => g.coming = m.and_then(|m| m.1.first().copied()),
            Some(b'G') => {
                (g.got, g.coming) = (g.got + 1, None);
                let name = stash::name(&s).to_string();
                n.kits.push(tools::Mail::Kept(vec![s]));
                if !n.m.is_open() { n.say("smartphone", if set.rtl { format!("\u{200f}{name} הגיע מהטלפון") } else { format!("{name} came from the phone") }) }
            }
            Some(b'O') => g.link = Link::Over,
            // Ended without a word, or there is no way to it at all.
            Some(b'X') | None => { if !matches!(g.link, Link::Over) { g.link = if matches!(g.link, Link::Coming) { Link::None } else { Link::Over } } }
            _ => {}
        }
        self.linked(n);
        if self.give.as_ref().is_some_and(|g| matches!(g.link, Link::Over | Link::None)) && !here(n) { self.give = None }
    }
}
