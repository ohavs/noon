//! The background editor: a live picture, controls beside it that never leave the limits of each background, and all backgrounds below.
//! Small in the middle of the screen or as large as the screen, and in each the backgrounds can be looked at in three sizes.
//! It draws at the size of the window only, and everything goes with the window. The desktop changes only when the user saves.
use crate::desk::Plan;
use crate::gfx::*;
use crate::own::{self, Step, Take};
use crate::picture::{self, Cut, Raw};
use crate::prefs::{full, plus, question, sheet, sizes};
use crate::win::{self, Canvas};
use noon::dates::Date;
use noon::editor::pin;
use noon::grid::{self, FIRST, PAD, Room, SMALL, Shape, TOP};
use noon::layout::{Desk, Element, FACES, Kind, face};
use noon::motion::{SOFT, progress};
use noon::scene::{self, Bake, Look, Paint, SCENES, Scene, Sheet, sky};
use noon::shape::Seg;
use std::cell::RefCell;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::DirectWrite::IDWriteTextLayout;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

#[derive(Clone, Copy)]
enum In { Move(f32, f32), Leave, Down(f32, f32), Up, Wheel(f32), Key(u16), Close, Paint }
thread_local! { static IN: RefCell<Vec<In>> = const { RefCell::new(Vec::new()) } }
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let note = |i| IN.with(|v| v.borrow_mut().push(i));
    let (x, y) = ((lp.0 & 0xffff) as i16 as f32, ((lp.0 >> 16) & 0xffff) as i16 as f32);
    unsafe {
        match m {
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 1 };
                let _ = TrackMouseEvent(&mut t);
                note(In::Move(x, y))
            }
            windows::Win32::UI::Controls::WM_MOUSELEAVE => note(In::Leave),
            WM_LBUTTONDOWN => { SetCapture(h); note(In::Down(x, y)) }
            WM_LBUTTONUP => { let _ = ReleaseCapture(); note(In::Up) }
            WM_MOUSEWHEEL => note(In::Wheel((wp.0 >> 16) as i16 as f32 / 120.0)),
            WM_KEYDOWN => note(In::Key(wp.0 as u16)),
            WM_CLOSE => note(In::Close),
            WM_SETFOCUS | WM_KILLFOCUS | WM_DISPLAYCHANGE => note(In::Paint),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
    }
    LRESULT(0)
}

/// Around the small window, for its shadow.
const M: f32 = 40.0;
const DARK: Rgba = hex(0x0c0d11, 1.0);
const SUN: Rgba = hex(0xff9a62, 1.0);
const GREEN: Rgba = hex(0x5fd08a, 1.0);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Dial { Near, Size, Sunk, Haze, A, B, D, Moon, Stars, Warm, Light }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Act { Close, Large, Size(u8), Bar, Save, Yes, No, Stay, Luck, Undo, Reset, Tab(bool), Sky(&'static str), Moon, Depth(u8), Slide(Dial), Seed, Font(bool), Face(usize), Ink(u32), Date, Studio, New, Open(usize), Drop(usize), Strip(f32), View }
impl Act {
    /// What can be done before the background itself is here.
    fn early(self) -> bool { matches!(self, Self::Close | Self::Large | Self::Size(_) | Self::Yes | Self::No | Self::Stay | Self::New | Self::Open(_) | Self::Drop(_) | Self::Strip(_) | Self::Tab(_) | Self::Undo) }
}
/// What is being held with the mouse. The two numbers: from the mouse to the middle of the thing.
#[derive(Clone, Copy, PartialEq)]
enum Hold { Slide(Dial), Clock(f32, f32), Moon(f32, f32), Bar(f32) }
/// What the app is asked for.
#[derive(Clone, Copy, PartialEq)]
pub enum Ask { Save, Large, Size(u8), Close, Studio, /// One of the user's own pictures goes away.
    Drop(&'static Scene) }
/// What the window asks in its middle.
#[derive(Clone, Copy, PartialEq)]
enum Card { Leave(Ask), New, Drop(&'static Scene) }
/// Whether the desktop shows what the window shows.
#[derive(Clone, Copy, PartialEq)]
pub enum Shown { Yes, Soon, No }

/// One background and everything the user did to it.
#[derive(Clone, PartialEq)]
pub struct State { pub scene: &'static Scene, pub look: Look, pub doc: Desk }

/// Where everything stands in the window, and where the window is.
fn room(big: bool, size: u8, he: bool, h: HWND, screen: (f32, f32), n: usize) -> (Room, RECT) {
    let dpi = unsafe { GetDpiForSystem() } as f32 / 96.0;
    let (r, at) = if big {
        let at = win::room(h);
        (grid::large(size, ((at.right - at.left) as f32, (at.bottom - at.top) as f32), dpi, screen.1 / screen.0, n), at)
    } else {
        let (sw, sh) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        let s = dpi.min(sh as f32 / (SMALL.1 + 2.0 * M)).min(sw as f32 / (SMALL.0 + 2.0 * M));
        let (w, h) = (((SMALL.0 + 2.0 * M) * s) as i32, ((SMALL.1 + 2.0 * M) * s) as i32);
        let (x, y) = ((sw - w) / 2, (sh - h) / 2);
        (grid::small(size, s), RECT { left: x, top: y, right: x + w, bottom: y + h })
    };
    (if he { r.mirror() } else { r }, at)
}

pub struct Easel {
    c: Canvas, g: Gfx, he: bool, t0: Instant, last: f64, room: Room, big: bool, size: u8, m: f32, screen: (f32, f32), unit: f32,
    st: State, past: Vec<State>, clock: bool, plan: Plan, cut: Cut, raw: Option<Raw>, half: Vec<u8>, load: Option<(Receiver<std::result::Result<Raw, String>>, f64)>, failed: bool,
    /// Every background looked at, the way it is kept; those changed and left aside; and the one that was here at the start or was saved last.
    seen: Vec<State>, aside: Vec<State>, kept: &'static str, asks: Vec<Ask>, asking: Option<Card>,
    /// The backgrounds in the order they are shown: the user's own first. A picture that is on its way to them, and what there is to say about it, until when.
    list: Vec<&'static Scene>, way: Option<(Receiver<Step>, Step)>, news: Option<(&'static str, f64)>,
    /// A front that is being cut finely, and whether the one that is seen is only about right.
    cutting: Option<Receiver<(f32, Sheet, Sheet)>>, coarse: bool,
    /// White letters get the colour of the picture.
    pub dye: bool,
    all: Vec<u8>, over: Vec<u8>, out: Vec<u8>, shot: Option<ID2D1Bitmap1>, was: Option<ID2D1Bitmap1>, turned: f64, begun: f64,
    hits: Vec<(Act, [f32; 4])>, hover: Option<Act>, down: Option<Act>, hold: Option<Hold>, at: (f32, f32), knobs: Vec<(Act, f32)>, view: [f32; 4], pressed: Option<(Instant, f32, f32, bool)>,
    word: Option<ID2D1Bitmap1>, small: Vec<Option<ID2D1Bitmap1>>, dots: Vec<(&'static str, ID2D1Bitmap1)>, faces: Vec<(usize, IDWriteTextLayout, [f32; 4])>,
    /// This very background with every clock, as far as they are in sight, and whether each is up to date.
    worn: Vec<Option<(ID2D1Bitmap1, bool)>>, scroll: f32, goal: f32,
    /// The background has to be drawn again; only the letters; drawn small for speed; how long the last full one took.
    bake: bool, write: bool, rough: bool, took: f32, busy: bool, dirty: bool, first: bool, shown: Shown, seed: u32, came: bool,
}

/// Every background there is, the user's own first.
fn list() -> Vec<&'static Scene> { scene::mine().into_iter().chain(SCENES).collect() }
fn clocks() -> Vec<usize> { (0..FACES.len()).filter(|i| !matches!(FACES[*i].id, "gs" | "playpen")).collect() }

impl Easel {
    pub fn open(he: bool, plain: bool, (big, size): (bool, u8), st: State, screen: (f32, f32), unit: f32, time: (u16, u16), date: Date) -> Result<Self> {
        unsafe {
            let g = Gfx::new(Device::new(Need::All)?, he)?;
            let inst = HINSTANCE(GetModuleHandleW(None)?.0);
            let icon = LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default();
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: icon, lpszClassName: w!("NoonBackgrounds"), ..Default::default() });
            let list = list();
            let (room, r) = room(big, size, he, HWND::default(), screen, list.len() + 1);
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let c = Canvas::new(&g, w as u32, h as u32, plain, |ex| CreateWindowExW(ex | WS_EX_APPWINDOW, w!("NoonBackgrounds"), w!("Noon"), WS_POPUP, r.left, r.top, w, h, None, None, Some(inst), None))?;
            let frame = Cut::frame(st.scene, (16.0, 9.0));
            let plan = Plan { ty: g.dev.ty.clone(), doc: st.doc.clone(), frame, summit: 0.4, he, unit, time, date, tone: ([1.0; 3], 1.0), home: Desk::default(), tint: None };
            IN.with(|v| v.borrow_mut().clear());
            let mut e = Self {
                c, g, he, t0: Instant::now(), last: 0.0, room, big, size, m: if big { 0.0 } else { M }, screen, unit, seen: vec![st.clone()], aside: vec![], kept: st.scene.id, asks: vec![], asking: None, list, way: None, news: None, cutting: None, coarse: false, dye: false, st, past: vec![], clock: false, plan, cut: Cut::of(&frame), raw: None, half: vec![], load: None, failed: false,
                all: vec![], over: vec![], out: vec![], shot: None, was: None, turned: -1.0, begun: 0.0, hits: vec![], hover: None, down: None, hold: None, at: (-1.0, -1.0), knobs: vec![], view: [0.0; 4], pressed: None,
                word: None, small: vec![], dots: vec![], faces: vec![], worn: vec![], scroll: 0.0, goal: 0.0, bake: false, write: false, rough: false, took: 0.0, busy: true, dirty: true, first: true, shown: Shown::Yes, seed: windows::Win32::System::SystemInformation::GetTickCount(), came: false,
            };
            e.settle()?;
            Ok(e)
        }
    }
    /// Small or as large as the screen, whatever the screen is now, and the way to look at the backgrounds.
    pub fn fit(&mut self, (big, size): (bool, u8), screen: (f32, f32), unit: f32) -> Result<()> {
        (self.screen, self.unit) = (screen, unit);
        let (room, r) = room(big, size, self.he, self.c.hwnd, self.screen, self.list.len() + 1);
        // The small window stays where the user moved it.
        if big || self.big { self.c.fit(&self.g, r)? }
        (self.room, self.big, self.size, self.m) = (room, big, size, if big { 0.0 } else { M });
        (self.hold, self.down, self.hover, self.at) = (None, None, None, (-1.0, -1.0));
        self.hits.clear();
        // What is seen stays, only larger or smaller, until it is drawn anew at its size.
        let shot = self.shot.take();
        self.settle()?;
        if shot.is_some() { self.shot = shot }
        self.was = None;
        (self.begun, self.dirty, self.busy) = (self.now(), true, true);
        Ok(())
    }
    /// After a picture of the user's own came or went.
    fn relist(&mut self) -> Result<()> { self.list = list(); self.fit((self.big, self.size), self.screen, self.unit) }
    /// Where a small picture stands in the strip, from its start. A little more air between the groups. The one for a new picture is not in it.
    fn slot(&self, i: usize) -> f32 { let of = |k: usize| self.list[k - 1].group; (1..i).map(|k| 132.0 + if of(k) != of(k + 1) { 26.0 } else { 10.0 }).sum() }
    fn strip(&self) -> f32 { self.slot(self.list.len()) + 132.0 }
    /// Asks which picture to take. Also from the settings.
    pub fn fresh(&mut self) { if self.way.is_none() && self.asking.is_none() { self.card(Card::New) } }
    fn card(&mut self, c: Card) { (self.asking, self.hold, self.down, self.dirty) = (Some(c), None, None, true); self.knobs.retain(|k| k.0 != Act::Stay); self.knobs.push((Act::Stay, 0.0)) }
    /// Everything that depends on the size of the window.
    fn settle(&mut self) -> Result<()> {
        let (r, m, he, screen) = (self.room.clone(), self.m, self.he, self.screen);
        let s = r.s;
        self.word = Some(self.g.bitmap(&self.g.dev.pics.decode(include_bytes!("../assets/word.png"), (96.0 * s) as u32 * 2)?)?);
        // The part of the background this very screen will show, on whole pixels. Among large ones it is one of them.
        let [vx, vy, vw, vh] = r.view;
        let size = if r.shape == Shape::Wall { ((r.tile.0 * s).round(), (r.tile.1 * s).round()) } else { let k = (vw / screen.0).min(vh / screen.1); ((screen.0 * k * s).round(), (screen.1 * k * s).round()) };
        let on = |v: f32| ((v + m) * s).round() / s - m;
        self.view = [on(vx + (vw - size.0 / s) / 2.0), on(vy + (vh - size.1 / s) / 2.0), size.0 / s, size.1 / s];
        (self.plan.frame.sw, self.plan.frame.sh, self.plan.unit, self.plan.he) = (size.0, size.1, self.unit * size.0 / screen.0, he);
        let n = (size.0 * size.1) as usize * 4;
        (self.all, self.over, self.out) = (vec![0; n], vec![0; n], vec![0; n]);
        (self.small, self.worn) = ((0..=self.list.len()).map(|_| None).collect(), clocks().iter().map(|_| None).collect());
        self.faces.clear();
        self.turn();
        self.goal = self.aim(true);
        self.scroll = self.goal;
        Ok(())
    }
    pub fn front(&self) { unsafe { let _ = ShowWindow(self.c.hwnd, SW_SHOW); let _ = SetForegroundWindow(self.c.hwnd); } }
    /// The present one as it is seen, and the others that were changed. From now on this is how they are kept.
    pub fn save(&mut self) -> (State, Vec<State>) {
        let others = std::mem::take(&mut self.aside);
        for o in others.iter().chain([&self.st.clone()]) { match self.seen.iter_mut().find(|s| s.scene.id == o.scene.id) { Some(s) => *s = o.clone(), None => self.seen.push(o.clone()) } }
        (self.kept, self.dirty) = (self.st.scene.id, true);
        (self.st.clone(), others)
    }
    pub fn state(&self) -> &State { &self.st }
    /// Whether anything was changed since it was kept. Only looking at another background is not a change.
    pub fn edited(&self) -> bool { !self.aside.is_empty() || self.seen.iter().find(|s| s.scene.id == self.st.scene.id) != Some(&self.st) }
    /// Whether there is something the user may want on the desktop.
    fn open_end(&self) -> bool { self.edited() || self.st.scene.id != self.kept && self.raw.is_some() }
    /// Goes, but not with work that is not saved: then it asks.
    pub fn leave(&mut self, to: Ask) { if self.open_end() { self.card(Card::Leave(to)) } else { self.asks.push(to) } }
    /// True once after a background has arrived.
    pub fn came(&mut self) -> bool { std::mem::take(&mut self.came) }
    pub fn tell(&mut self, s: Shown) { if self.shown != s { (self.shown, self.dirty) = (s, true) } }
    pub fn time(&mut self, t: (u16, u16), d: Date) { if self.plan.time != t || self.plan.date != d { (self.plan.time, self.plan.date, self.write) = (t, d, true) } }
    fn now(&self) -> f64 { self.t0.elapsed().as_secs_f64() }
    fn t<'a>(&self, he: &'a str, en: &'a str) -> &'a str { if self.he { he } else { en } }

    /// Another background: its small picture right away, the real one as soon as it is here.
    fn turn(&mut self) {
        let s = self.st.scene;
        let size = (self.plan.frame.sw, self.plan.frame.sh);
        self.plan.frame = Cut::frame(s, size);
        (self.cut, self.raw, self.half, self.failed, self.cutting, self.coarse) = (Cut::of(&self.plan.frame), None, vec![], false, None, false);
        self.was = self.shot.take();
        self.shot = self.g.dev.pics.decode(&picture::small(s.id), 320).and_then(|p| self.g.bitmap(&p)).ok();
        self.turned = self.now();
        (self.plan.doc, self.plan.home) = (self.st.doc.clone(), s.desk());
        self.load = Some((picture::load(s, self.cut), self.turned));
        self.dots = s.skies.iter().filter_map(|k| Some((*k, self.g.bitmap(&dot(s, k, &self.g)?).ok()?))).collect();
        self.goal = self.aim(false);
        // Among large ones it is another place that changes, so nothing fades into anything.
        if self.room.shape == Shape::Wall && !self.trying() { self.was = None; self.turned -= 1.0 }
        for w in &mut self.worn { *w = None }
        (self.busy, self.dirty) = (true, true);
    }
    /// Whether the large pictures show clocks, not backgrounds.
    fn trying(&self) -> bool { self.clock && self.room.shape == Shape::Wall }
    /// How many small pictures there are, and which is the chosen one.
    fn chosen(&self) -> (usize, usize) {
        if self.trying() { let all = clocks(); let now = self.clock_el().map_or("", |e| e.font); return (all.len(), all.iter().position(|i| FACES[*i].id == now).unwrap_or(0)) }
        // The first is the one that brings a new one.
        (self.list.len() + 1, self.list.iter().position(|o| o.id == self.st.scene.id).map_or(0, |i| i + 1))
    }
    fn limit(&self) -> f32 { let r = &self.room; if r.shape == Shape::Strip { self.strip() - r.wall[2] } else { r.limit(self.chosen().0) } }
    /// How far to move the small pictures so that the chosen one is seen. `middle`: even when it is seen already.
    fn aim(&self, middle: bool) -> f32 {
        let (r, (n, i)) = (&self.room, self.chosen());
        if r.shape == Shape::Strip { return (self.slot(i) + (r.tile.0 - r.wall[2]) / 2.0).clamp(0.0, self.limit()) }
        let y = r.place(self.he, i, self.goal).1;
        if !middle && y >= r.wall[1] - 1.0 && y + r.tile.1 <= r.wall[1] + r.wall[3] + 1.0 { self.goal } else { r.onto(i, n) }
    }
    /// Keeps what was, so that it can come back.
    fn mark(&mut self) { if self.past.last() != Some(&self.st) { self.past.push(self.st.clone()); if self.past.len() > 80 { self.past.remove(0); } } }
    fn go(&mut self, to: State) {
        // Nothing that was done to a background is lost by looking at another.
        if to.scene.id != self.st.scene.id {
            let now = self.st.clone();
            self.aside.retain(|a| a.scene.id != now.scene.id && a.scene.id != to.scene.id);
            if self.seen.iter().find(|s| s.scene.id == now.scene.id) != Some(&now) { self.aside.push(now) }
            self.st = to;
            self.turn();
        } else { self.st = to; self.moved(true) }
    }
    /// Another background the way it was left here, or the way it is kept.
    fn left(&mut self, s: &'static Scene) -> State {
        if let Some(a) = self.aside.iter().chain(&self.seen).find(|a| a.scene.id == s.id) { return a.clone() }
        let (look, doc) = picture::read(s, &self.st.doc);
        self.seen.push(State { scene: s, look, doc });
        self.seen[self.seen.len() - 1].clone()
    }
    /// After any change. `deep`: not only the letters.
    fn moved(&mut self, deep: bool) { self.bake |= deep; self.write = true; self.dirty = true }
    fn clock_el(&self) -> Option<&Element> { self.st.doc.els.iter().find(|e| e.kind == Kind::Clock) }
    /// How much smaller letters of the present face must be than those the limits were made for.
    fn ratio(&self) -> f32 {
        let tall = |id: &str| self.g.dev.ty.face(id, 0.0, "0", 100.0).map_or(1.0, |f| f.1[3].max(1.0));
        self.clock_el().map_or(1.0, |e| tall(self.st.scene.font) / tall(e.font))
    }
    /// Where the clock is: centre and size on the picture.
    fn place(&self) -> (f32, f32, f32) { self.clock_el().map_or(self.st.scene.clock(), |e| { let p = self.here().spot(e); pin(&self.plan.frame, p.0, p.1, p.2) }) }
    fn put(&mut self, p: (f32, f32, f32)) {
        let first = self.st.scene.moon_first(&self.st.look, self.place().0);
        if let Some(e) = self.st.doc.els.iter_mut().find(|e| e.kind == Kind::Clock) { e.at = Some(p) }
        // The date keeps its place above.
        let p = (p.0, p.1.clamp(self.span(Dial::Sunk).0, self.st.scene.go().y.1), p.2);
        if let Some(e) = self.st.doc.els.iter_mut().find(|e| e.kind == Kind::Clock) { e.at = Some(p) }
        self.moved(first != self.st.scene.moon_first(&self.st.look, p.0));
    }
    /// What stands where at this very moment.
    fn here(&self) -> Plan { let p = &self.plan; Plan { ty: p.ty.clone(), doc: self.st.doc.clone(), home: p.home.clone(), ..*p } }
    fn span(&self, d: Dial) -> (f32, f32) {
        let g = self.st.scene.go();
        match d { Dial::Near => g.near, Dial::Size => { let k = self.ratio(); (g.s.0 * k, g.s.1 * k) } Dial::Sunk => (g.y.0.max(self.here().room()).min(g.y.1), g.y.1), Dial::Haze => g.haze, Dial::A => g.a, Dial::B => g.b, Dial::D => g.d, Dial::Moon => g.mr, Dial::Stars => (0.0, 1.0), Dial::Warm => g.warm, Dial::Light => g.light }
    }
    fn get(&self, d: Dial) -> f32 { let l = &self.st.look; match d { Dial::Near => l.near, Dial::Size => self.place().2, Dial::Sunk => self.place().1, Dial::Haze => l.haze, Dial::A => l.a, Dial::B => l.b, Dial::D => l.d, Dial::Moon => l.mr, Dial::Stars => l.stars, Dial::Warm => l.warm, Dial::Light => l.light } }
    fn set(&mut self, d: Dial, v: f32) {
        let l = &mut self.st.look;
        match d {
            Dial::Size => { let p = self.place(); return self.put((p.0, p.1, v)) }
            Dial::Sunk => { let p = self.place(); return self.put((p.0, v, p.2)) }
            Dial::Near => l.near = v, Dial::Haze => l.haze = v, Dial::A => l.a = v, Dial::B => l.b = v, Dial::D => l.d = v, Dial::Moon => l.mr = v, Dial::Stars => l.stars = v, Dial::Warm => l.warm = v, Dial::Light => l.light = v,
        }
        self.moved(true);
    }
    /// Letters that had the colour of the old sky get that of the new one. A colour the user chose stays.
    fn ink(&mut self, old: &str, new: &str) { let s = self.st.scene; for e in &mut self.st.doc.els { if e.color == s.ink(old) { e.color = s.ink(new) } } }

    // ---------- what the hand does ----------
    fn find(&self, x: f32, y: f32) -> Option<Act> { let (x, y) = (x / self.room.s - self.m, y / self.room.s - self.m); self.hits.iter().rev().find(|h| x >= h.1[0] && x < h.1[0] + h.1[2] && y >= h.1[1] && y < h.1[1] + h.1[3]).map(|h| h.0) }
    /// The mouse on the picture, 0..1.
    fn on_picture(&self) -> (f32, f32) { let (f, s) = (&self.plan.frame, self.room.s); ((self.at.0 - (self.view[0] + self.m) * s - f.x) / f.w, (self.at.1 - (self.view[1] + self.m) * s - f.y) / f.h) }
    fn drag(&mut self) {
        let Some(h) = self.hold else { return };
        let g = self.st.scene.go();
        match h {
            Hold::Slide(d) => {
                let Some(b) = self.hits.iter().find(|b| b.0 == Act::Slide(d)).map(|b| b.1) else { return };
                let v = ((self.at.0 / self.room.s - self.m - b[0] - 9.0) / (b[2] - 18.0)).clamp(0.0, 1.0);
                let (lo, hi) = self.span(d);
                // Whatever the language, the clock comes nearer to the right.
                self.set(d, lo + (hi - lo) * if self.he && d != Dial::Near { 1.0 - v } else { v });
            }
            Hold::Clock(dx, dy) => {
                let (x, y) = self.on_picture();
                let mut x = (x + dx).clamp(g.x.0, g.x.1);
                // The middle of the picture holds on a little.
                if (x - 0.5).abs() < 0.008 && g.x.0 < 0.5 && g.x.1 > 0.5 { x = 0.5 }
                let p = self.place();
                self.put((x, y + dy, p.2));
            }
            Hold::Bar(by) => { let (max, [_, y, _, h]) = (self.limit(), self.room.wall); self.goal = ((self.at.1 / self.room.s - self.m - y - by) / (h - bar(h, max)) * max).clamp(0.0, max); self.scroll = self.goal; self.dirty = true }
            Hold::Moon(dx, dy) => { let (x, y) = self.on_picture(); (self.st.look.mx, self.st.look.my) = ((x + dx).clamp(g.mx.0, g.mx.1), (y + dy).clamp(g.my.0, g.my.1)); self.moved(true) }
        }
    }
    fn act(&mut self, a: Act) {
        let s = self.st.scene;
        match a {
            Act::Close => self.leave(Ask::Close),
            Act::Large => self.asks.push(Ask::Large),
            Act::Size(n) => if n != self.size { self.asks.push(Ask::Size(n)) },
            Act::Save => if self.can_save() { self.asks.push(Ask::Save) },
            Act::Studio => { if self.open_end() { self.asks.push(Ask::Save) } self.asks.push(Ask::Studio) }
            Act::Yes | Act::No | Act::Stay => if let Some(c) = self.asking.take() {
                self.dirty = true;
                match c {
                    _ if a == Act::Stay => {}
                    Card::Leave(to) => { if a == Act::Yes { self.asks.push(Ask::Save) } self.asks.push(to) }
                    Card::New => { (self.way, self.news) = (Some((own::add(if a == Act::Yes { Take::Ask } else { Take::Desktop }), Step::Choosing)), None); if self.room.shape != Shape::Strip && !self.trying() { self.goal = 0.0 } }
                    Card::Drop(s) => self.asks.push(Ask::Drop(s)),
                }
            },
            Act::New => self.fresh(),
            Act::Drop(i) => if let Some(s) = self.list.get(i) { self.card(Card::Drop(s)) },
            Act::Tab(c) => { self.clock = c; self.dirty = true; if self.room.shape == Shape::Wall { self.goal = self.aim(true); self.scroll = self.goal } }
            Act::Strip(by) => { self.goal = (self.goal + by).clamp(0.0, self.limit()); self.dirty = true }
            Act::Slide(_) | Act::View | Act::Bar => {}
            Act::Undo => if let Some(p) = self.past.pop() { self.go(p) },
            // A press on the one that is open tries again to fetch it.
            Act::Open(i) => if self.list[i].id == s.id { if self.failed { self.turn() } } else {
                self.mark();
                let to = self.left(self.list[i]);
                self.go(to)
            },
            _ => {
                self.mark();
                let old = self.st.look.sky;
                let l = &mut self.st.look;
                match a {
                    Act::Luck => {
                        let mut n = self.seed;
                        let mut r = || { n = n.wrapping_mul(1664525).wrapping_add(1013904223); (n >> 8) as f32 / 16777216.0 };
                        let (l, at) = s.luck(&self.st.look, &mut r);
                        self.seed = n;
                        self.st.look = l;
                        let k = self.ratio();
                        self.put((at.0, at.1, at.2 * k));
                        self.ink(old, l.sky);
                    }
                    Act::Reset => { self.st.look = s.look(); self.st.doc = picture::home(s, &self.st.doc) }
                    Act::Sky(k) => { *l = s.under(l, k); self.ink(old, k) }
                    Act::Moon => l.moon ^= true,
                    Act::Depth(d) => l.depth = d,
                    Act::Seed => l.seed = l.seed % 90 + 1,
                    Act::Font(next) => { let (all, now) = (clocks(), self.clock_el().map_or("", |e| e.font)); let i = all.iter().position(|i| FACES[*i].id == now).unwrap_or(0); return self.wear(all[(i + if next { 1 } else { all.len() - 1 }) % all.len()]) }
                    Act::Face(i) => return self.wear(i),
                    Act::Ink(c) => { for e in &mut self.st.doc.els { if e.kind != Kind::Text { e.color = c } } return self.moved(false) }
                    Act::Date => { for e in &mut self.st.doc.els { if e.kind == Kind::Date { e.on ^= true } } let p = self.place(); return self.put(p) }
                    _ => {}
                }
                self.moved(true);
            }
        }
    }
    /// Another clock face, as high as before, so it hides as much as before.
    fn wear(&mut self, face: usize) {
        let (before, p) = (self.ratio(), self.place());
        if let Some(e) = self.st.doc.els.iter_mut().find(|e| e.kind == Kind::Clock) { e.font = FACES[face].id }
        let k = self.ratio() / before;
        self.put((p.0, p.1, p.2 * k));
    }
    /// This background with another clock, without choosing it.
    fn try_on(&mut self, face: usize) -> Result<ID2D1Bitmap1> {
        let (st, flags) = (self.st.clone(), (self.bake, self.write, self.dirty));
        self.wear(face);
        self.plan.doc = std::mem::replace(&mut self.st, st).doc;
        (self.bake, self.write, self.dirty) = flags;
        self.out.copy_from_slice(&self.all);
        let done = self.plan.write(&mut self.out, &self.over);
        self.plan.doc = self.st.doc.clone();
        done?;
        let p = Pixels { w: self.cut.size.0, h: self.cut.size.1, data: std::mem::take(&mut self.out) };
        let b = self.g.bitmap(&p);
        self.out = p.data;
        b
    }
    /// Gets what is in sight and lets go of what is far away. True when something is still missing.
    fn gather(&mut self) -> Result<bool> {
        let (r, (n, now), start) = (self.room.clone(), self.chosen(), Instant::now());
        let far = |i: usize, more: f32| {
            if r.shape == Shape::Strip { let x = self.slot(i) - self.scroll; return x > r.wall[2] || x + r.tile.0 < 0.0 }
            let y = r.place(false, i, self.scroll).1;
            y > r.wall[1] + r.wall[3] + more || y + r.tile.1 < r.wall[1] - more
        };
        let (seen, gone): (Vec<usize>, Vec<usize>) = ((0..n).filter(|i| !far(*i, 0.0)).collect(), (0..n).filter(|i| far(*i, r.tile.1 * 1.5)).collect());
        if self.trying() {
            for i in gone { self.worn[i] = None }
            if self.raw.is_none() || self.rough || self.hold.is_some_and(|h| !matches!(h, Hold::Bar(_))) { return Ok(false) }
            let all = clocks();
            for i in seen {
                if i == now || matches!(self.worn[i], Some((_, true))) { continue }
                // A few at a time: whatever moves goes on moving.
                if start.elapsed().as_millis() > 9 { return Ok(true) }
                self.worn[i] = Some((self.try_on(all[i])?, true));
            }
            return Ok(false);
        }
        if r.shape == Shape::Wall { for i in gone { self.small[i] = None } for w in &mut self.worn { *w = None } }
        for i in seen { if i > 0 && self.small[i].is_none() { self.small[i] = self.g.dev.pics.decode(&picture::small(self.list[i - 1].id), (r.tile.0 * r.s).ceil() as u32).and_then(|p| self.g.bitmap(&p)).ok() } }
        Ok(false)
    }
    fn can_save(&self) -> bool { self.raw.is_some() && (self.open_end() || self.shown == Shown::No) }
    /// Takes in what happened and draws if needed. Returns what the app should do, and in how many seconds it wants to be asked again.
    pub fn run(&mut self) -> Result<(Vec<Ask>, f64)> {
        let q = IN.with(|v| std::mem::take(&mut *v.borrow_mut()));
        for (i, e) in q.iter().enumerate() {
            match *e {
                // Only the last of a run of moves matters.
                In::Move(..) if matches!(q.get(i + 1), Some(In::Move(..))) => {}
                In::Move(x, y) => {
                    self.at = (x, y);
                    if self.hold.is_some() { self.drag() } else {
                        let n = self.find(x, y);
                        self.dirty |= n != self.hover;
                        self.hover = n;
                        unsafe { if let Ok(c) = LoadCursorW(None, if n == Some(Act::View) && self.raw.is_some() { IDC_SIZEALL } else { IDC_ARROW }) { SetCursor(Some(c)); } }
                    }
                }
                In::Leave => if self.hold.is_none() { self.at = (-1.0, -1.0); self.dirty |= self.hover.take().is_some() },
                In::Down(x, y) => {
                    self.at = (x, y);
                    self.hover = self.find(x, y);
                    (self.down, self.dirty) = (self.hover, true);
                    // Two presses in one place: on the empty first line the window gets large, or small again; on a large background the picture to edit comes.
                    let before = self.pressed.take().filter(|(t, px, py, _)| t.elapsed().as_millis() < 500 && (x - px).abs() + (y - py).abs() < 8.0);
                    let twice = before.is_some();
                    if !twice { self.pressed = Some((Instant::now(), x, y, self.down.is_none())) }
                    match self.down {
                        Some(Act::Slide(d)) if self.raw.is_some() => { self.mark(); self.hold = Some(Hold::Slide(d)); self.drag() }
                        Some(Act::Bar) => { let (max, [_, wy, _, h]) = (self.limit(), self.room.wall); let (top, long, y) = (wy + (h - bar(h, max)) * self.scroll / max.max(1.0), bar(h, max), y / self.room.s - self.m); self.hold = Some(Hold::Bar(if y >= top && y <= top + long { y - top } else { long / 2.0 })); self.drag() }
                        Some(Act::View) if twice && self.room.shape == Shape::Wall => self.asks.push(Ask::Size(0)),
                        Some(Act::View) if self.raw.is_some() => {
                            self.mark();
                            let ((x, y), l) = (self.on_picture(), &self.st.look);
                            // The moon when it is under the hand, otherwise the clock, wherever the hand is.
                            let moon = l.moon && self.st.scene.has_moon(l) && ((x - l.mx) * 16.0 / 9.0).hypot(y - l.my) < l.mr * 1.15;
                            let p = self.place();
                            self.hold = Some(if moon { Hold::Moon(l.mx - x, l.my - y) } else { Hold::Clock(p.0 - x, p.1 - y) });
                        }
                        None if self.asking.is_none() => {
                            // Not when the first press was on a button that is gone by now, such as Save.
                            if before.is_some_and(|b| b.3) && y / self.room.s - self.m < TOP { self.asks.push(Ask::Large) }
                            else if !self.big { unsafe { let _ = ReleaseCapture(); SendMessageW(self.c.hwnd, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), None); } }
                        }
                        _ => {}
                    }
                }
                In::Up => {
                    if matches!(self.hold, Some(Hold::Bar(_))) { (self.hold, self.down) = (None, None) } else if self.hold.take().is_some() {
                        // A press that moved nothing is nothing to undo.
                        if self.past.last() == Some(&self.st) { self.past.pop(); }
                        self.bake |= self.rough;
                        self.write = true;
                        self.down = None;
                    } else if let Some(d) = self.down.take() && self.hover == Some(d) && (self.raw.is_some() || d.early()) { self.act(d) }
                    self.dirty = true;
                }
                In::Wheel(n) => if self.asking.is_none() { let r = &self.room; self.goal = (self.goal - n * if r.shape == Shape::Strip { r.tile.0 + 10.0 } else { r.tile.1.min(170.0) + 10.0 }).clamp(0.0, self.limit()); self.dirty = true }
                In::Key(k) => {
                    let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
                    match VIRTUAL_KEY(k) {
                        VK_ESCAPE => self.act(if self.asking.is_some() { Act::Stay } else { Act::Close }),
                        VK_RETURN if self.asking.is_some() => self.act(Act::Yes),
                        _ if self.asking.is_some() => {}
                        VK_F11 => self.act(Act::Large),
                        VK_S if ctrl => self.act(Act::Save),
                        VK_Z if ctrl => self.act(Act::Undo),
                        k @ (VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) if self.raw.is_some() => {
                            self.mark();
                            let (g, p) = (self.st.scene.go(), self.place());
                            let (dx, dy) = match k { VK_LEFT => (-1.0, 0.0), VK_RIGHT => (1.0, 0.0), VK_UP => (0.0, -1.0), _ => (0.0, 1.0) };
                            self.put(((p.0 + dx * 0.004).clamp(g.x.0, g.x.1), p.1 + dy * 0.004, p.2));
                        }
                        _ => {}
                    }
                }
                In::Close => self.leave(Ask::Close),
                In::Paint => self.dirty = true,
            }
        }
        if let Some((rx, _)) = &self.load {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => {}
                Ok(Ok(mut r)) => {
                    let (w, h) = (self.cut.size.0 as usize, self.cut.size.1 as usize);
                    self.half = if r.photo.is_some() { let p = Sheet { w, h, n: 4, data: r.pic }; let half = p.small(w / 2, h / 2).data; r.pic = p.data; half } else { vec![0; (w / 2) * (h / 2) * 4] };
                    (self.raw, self.load) = (Some(r), None);
                    (self.bake, self.write, self.came) = (true, true, true);
                    (self.was, self.turned) = (self.shot.take(), self.now());
                }
                e => {
                    crate::app::log(&format!("background {}: {}", self.st.scene.id, match e { Ok(Err(e)) => e, _ => "stopped".into() }));
                    (self.load, self.failed, self.dirty) = (None, true, true);
                }
            }
        }
        self.arrive()?;
        self.recut();
        if self.raw.is_some() && (self.bake || self.write) { self.draw()? }
        if self.dirty || self.busy { self.paint()? }
        Ok((std::mem::take(&mut self.asks), if self.busy { 0.0 } else if self.load.is_some() || self.hold.is_some() || self.cutting.is_some() { 0.02 } else if self.way.is_some() { 0.1 } else { 0.5 }))
    }

    /// A picture of the user's own on its way here.
    fn arrive(&mut self) -> Result<()> {
        if self.news.is_some_and(|n| self.now() > n.1) { (self.news, self.dirty) = (None, true) }
        let Some((rx, was)) = &mut self.way else { return Ok(()) };
        loop {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => return Ok(()),
                Ok(s @ (Step::Choosing | Step::Fetching(_) | Step::Looking)) => (*was, self.dirty) = (s, true),
                e => {
                    let end = e.unwrap_or(Step::Nothing);
                    (self.way, self.dirty) = (None, true);
                    match end {
                        Step::Done(s) => {
                            // What is in the hand is put down first, where it is.
                            (self.hold, self.down) = (None, None);
                            self.relist()?;
                            self.mark();
                            let to = self.left(s);
                            self.go(to);
                            self.clock = false;
                            self.front();
                        }
                        Step::Bad(e) => {
                            let t = |he, en| if self.he { he } else { en };
                            self.news = Some((if e.starts_with("not a picture") { t("את הקובץ הזה Windows לא יודע לפתוח", "Windows cannot open this file") } else if e.contains("too small") { t("התמונה קטנה מדי", "The picture is too small") } else if e.contains("enough") { t("יש כבר 12 תמונות. אפשר למחוק אחת", "There are 12 already. Delete one first") } else { t("לא הצליח. לבדוק את האינטרנט ולנסות שוב", "It failed. Check the internet and try again") }, self.now() + 9.0));
                        }
                        _ => {}
                    }
                    return Ok(());
                }
            }
        }
    }
    /// The app took one of them away.
    pub fn gone(&mut self, s: &'static Scene) -> Result<()> {
        if self.kept == s.id { self.kept = SCENES[0].id }
        for v in [&mut self.seen, &mut self.aside, &mut self.past] { v.retain(|o| o.scene.id != s.id) }
        if self.st.scene.id == s.id {
            // Its neighbour comes in its place.
            let i = self.list.iter().position(|o| o.id == s.id).unwrap_or(0);
            let next = self.list.iter().filter(|o| o.id != s.id).nth(i).copied().unwrap_or(&SCENES[0]);
            self.st = self.left(next);
        }
        self.relist()
    }
    /// The front of a picture of the user's own, where the clock stands now: at once about right, and finely as soon as the hand is still.
    fn recut(&mut self) {
        let near = self.st.look.near;
        let done = self.cutting.as_ref().map(|c| c.try_recv());
        let Some(Raw { own: Some((cutter, now)), photo: Some(photo), .. }) = &mut self.raw else { return };
        match done {
            Some(Ok((n, plate, mask))) => { self.cutting = None; if (n - near).abs() < 1e-4 { photo.wear(mask, Some(plate)); (*now, self.coarse, self.bake) = (near, false, true) } }
            Some(Err(TryRecvError::Disconnected)) => (self.cutting, self.coarse) = (None, false),
            _ => {}
        }
        if (*now - near).abs() > 1e-4 { photo.wear(cutter.quick(near), None); (*now, self.coarse, self.bake) = (near, true, true) }
        if self.coarse && self.cutting.is_none() && self.hold != Some(Hold::Slide(Dial::Near)) {
            let (tx, rx) = std::sync::mpsc::channel();
            let c = cutter.clone();
            std::thread::spawn(move || { let mask = c.front(near); let _ = tx.send((near, c.plate(&mask), mask)); });
            self.cutting = Some(rx);
        }
    }

    /// Draws the live picture again: all of it, or only the letters on it.
    fn draw(&mut self) -> Result<()> {
        let (s, look, Some(raw)) = (self.st.scene, self.st.look, &self.raw) else { return Ok(()) };
        let ((l, t, w, h), full, x) = (self.cut.window(), self.cut.full(), self.place().0);
        let fresh = self.bake || self.plan.tint.is_none();
        if self.bake {
            // While something moves under the hand, half as fine where that is needed to follow it.
            self.rough = self.hold.is_some() && self.took > 0.022;
            if self.rough {
                let (mut a, mut o) = (self.half.clone(), vec![0; self.half.len()]);
                Bake::new(s, &look, raw.photo.as_ref(), Some(&raw.moon), (full.0 / 2, full.1 / 2), (l / 2, t / 2, w / 2, h / 2), x, true).draw(0, &mut a, &mut o, false);
                scene::double(&a, w / 2, h / 2, &mut self.all, w);
                scene::double(&o, w / 2, h / 2, &mut self.over, w);
            } else {
                let at = Instant::now();
                self.all.copy_from_slice(&raw.pic);
                Bake::new(s, &look, raw.photo.as_ref(), Some(&raw.moon), full, (l, t, w, h), x, true).draw(0, &mut self.all, &mut self.over, false);
                self.took = at.elapsed().as_secs_f32();
            }
        }
        self.out.copy_from_slice(&self.all);
        self.plan.doc = self.st.doc.clone();
        self.plan.tone = (scene::grade(&look), s.alpha());
        if !self.dye { self.plan.tint = None } else if fresh { self.plan.tint = Some(crate::desk::dyed(&noon::tone::of(&self.all))) }
        self.plan.write(&mut self.out, &self.over)?;
        match &self.shot {
            Some(b) => unsafe { b.CopyFromMemory(None, self.out.as_ptr().cast(), w as u32 * 4)? },
            None => { let p = Pixels { w: w as u32, h: h as u32, data: std::mem::take(&mut self.out) }; self.shot = Some(self.g.bitmap(&p)?); self.out = p.data }
        }
        for w in self.worn.iter_mut().flatten() { w.1 = false }
        (self.bake, self.write, self.dirty) = (false, false, true);
        Ok(())
    }

    /// What can be changed here, from top to bottom. Nothing else is ever offered.
    fn rows(&self, clock: bool) -> Vec<Row> {
        let (s, l, g) = (self.st.scene, &self.st.look, self.st.scene.go());
        let mut out = vec![];
        let dial = |name, d: Dial| { let (lo, hi) = self.span(d); Row::Dial(name, d, ((self.get(d) - lo) / (hi - lo).max(1e-6)).clamp(0.0, 1.0)) };
        if clock {
            out.push(dial(self.t("גודל", "Size"), Dial::Size));
            out.push(dial(self.t("כמה הוא שקוע", "How far it sinks"), Dial::Sunk));
            if self.room.shape == Shape::Strip { let f = face(self.clock_el().map_or("", |e| e.font)); out.push(Row::Font(self.t(f.he, f.en))) }
            let now = self.clock_el().map_or(0, |e| e.color);
            let mut c = vec![s.ink(l.sky)];
            for i in crate::studio::COLORS { if !c.contains(&i) { c.push(i) } }
            c.truncate(7);
            out.push(Row::Inks(c.into_iter().map(|c| (c, c == now)).collect()));
            out.push(Row::Switch(self.t("תאריך מעל השעון", "Date above the clock"), Act::Date, self.st.doc.els.iter().any(|e| e.kind == Kind::Date && e.on)));
            out.push(Row::Button(if self.open_end() { self.t("שמירה ועריכה חופשית על כל המסך", "Save and edit freely on the screen") } else { self.t("עריכה חופשית על כל המסך", "Edit freely on the whole screen") }, Act::Studio));
            out.push(Row::Note(self.t("טקסט משלך, גדלים. גם Ctrl+Alt+E", "Your own text. Also Ctrl+Alt+E")));
            return out;
        }
        if g.near.1 > 0.0 {
            // The clock comes nearer to the right in every language.
            let v = self.st.look.near;
            out.push(Row::Ends(self.t("איפה השעון עומד", "Where the clock stands"), Dial::Near, if self.he { 1.0 - v } else { v }, if self.he { ("קדימה", "בפנים") } else { ("Inside", "In front") }));
        }
        if s.skies.len() > 1 { out.push(Row::Dots(self.t(if s.paint == Paint::Photo { "שמיים" } else { "צבעים" }, if s.paint == Paint::Photo { "Sky" } else { "Colours" }), l.sky)) }
        let moon = s.paint == Paint::Photo || sky(l.sky).moon;
        if s.has_moon(l) { out.push(Row::Switch(if moon { self.t("ירח", "Moon") } else { self.t("שמש", "Sun") }, Act::Moon, l.moon)) }
        if g.depth.1 > 0 { out.push(Row::Pick(self.t("השעון עומד", "The clock stands"), [("רחוק", "Far"), ("באמצע", "Middle"), ("קרוב", "Near"), ("הכי קרוב", "Nearest")].iter().zip(1..).map(|(n, d)| (self.t(n.0, n.1), Act::Depth(d), l.depth == d)).collect())) }
        match s.paint {
            Paint::Photo => if g.haze.1 > 0.0 { out.push(dial(self.t("ערפל", "Mist"), Dial::Haze)) },
            Paint::Hills => out.extend([dial(self.t("עצים", "Trees"), Dial::B), dial(self.t("ערפל", "Mist"), Dial::Haze)]),
            Paint::Sea => out.extend([dial(self.t("גלים", "Waves"), Dial::A), dial(self.t("עננים", "Clouds"), Dial::Haze)]),
            Paint::Silk => out.extend([dial(self.t("גובה הגלים", "Height of the waves"), Dial::A), dial(self.t("זווית", "Angle"), Dial::B), dial(self.t("עומק הצל", "Depth of the shade"), Dial::D)]),
        }
        if s.has_moon(l) && l.moon { out.push(dial(if moon { self.t("גודל הירח", "Size of the moon") } else { self.t("גודל השמש", "Size of the sun") }, Dial::Moon)) }
        if s.has_stars(l) { out.push(dial(self.t("כוכבים", "Stars"), Dial::Stars)) }
        out.extend([dial(self.t("קר או חם", "Cold or warm"), Dial::Warm), dial(self.t("אור", "Light"), Dial::Light)]);
        match s.paint { Paint::Photo => {} Paint::Hills => out.push(Row::Button(self.t("גבעות אחרות", "Other hills"), Act::Seed)), Paint::Sea => out.push(Row::Button(self.t("חוף אחר", "Another shore"), Act::Seed)), Paint::Silk => out.push(Row::Button(self.t("צורה אחרת", "Another shape"), Act::Seed)) }
        if own::mine(s) && let Some(i) = self.list.iter().position(|o| o.id == s.id) { out.push(Row::Button(self.t("מחיקת התמונה מהרשימה", "Take this picture off the list"), Act::Drop(i))) }
        out
    }
    /// The area the thing in the hand may be moved in, on the picture in the window.
    fn area(&self) -> Option<[f32; 4]> {
        let (g, f, k) = (self.st.scene.go(), &self.plan.frame, 1.0 / self.room.s);
        let (x, y, w, h) = match self.hold? {
            Hold::Moon(..) => { let r = self.st.look.mr; (g.mx, g.my, r * 2.0 * 9.0 / 16.0, r * 2.0) }
            Hold::Clock(..) => { let b = self.plan.bounds(self.clock_el()?); (g.x, self.span(Dial::Sunk), b.w() / f.w, b.h() / f.h) }
            Hold::Slide(_) | Hold::Bar(_) => return None,
        };
        let at = |v: f32, o: f32, n: f32| (o + v * n) * k;
        let [vx, vy, vw, vh] = self.view;
        let (l, t) = ((vx + at(x.0 - w / 2.0, f.x, f.w)).max(vx + 3.0), (vy + at(y.0 - h / 2.0, f.y, f.h)).max(vy + 3.0));
        let (r, b) = ((vx + at(x.1 + w / 2.0, f.x, f.w)).min(vx + vw - 3.0), (vy + at(y.1 + h / 2.0, f.y, f.h)).min(vy + vh - 3.0));
        Some([l, t, r - l, b - t])
    }

    /// The clocks to choose from, when they have a place of their own: where, how many in a line, and one of them. Their letters are laid out once.
    fn letters(&mut self, under: f32) -> ([f32; 4], usize, f32, f32) {
        let r = &self.room;
        let [x, y, w, h] = r.faces;
        let at = match r.shape { Shape::Lines => [x, y, w, r.h - PAD - 14.0 - under - 12.0 - y], Shape::Side => { let head = if h > 250.0 { 30.0 } else { 0.0 }; [x + 14.0, y + 14.0 + head, w - 28.0, h - 28.0 - head] } _ => return Default::default() };
        let all = clocks();
        let (n, w, h) = grid::share(at[2], at[3], all.len(), 6.0);
        let h = h.min(96.0);
        if self.faces.is_empty() {
            let high = if h >= NAMED { h * 0.34 } else { h * 0.46 };
            for i in all {
                let f = &FACES[i];
                let Some((_, k)) = self.g.face(f.id, f.track, "10:42", 100.0) else { continue };
                // The same visual size for every face, whatever its numbers say.
                let px = (100.0 * high / k[3].max(1.0)).min(100.0 * (w - 16.0) / k[2].max(1.0));
                if let Some((l, k)) = self.g.face(f.id, f.track, "10:42", px) { self.faces.push((i, l, k)) }
            }
        }
        (at, n, w, h)
    }
    fn paint(&mut self) -> Result<()> {
        let t = self.now();
        let dt = (t - self.last).min(0.05) as f32;
        self.last = t;
        self.busy = t - self.begun < 0.5 || t - self.turned < 0.35 || self.load.is_some();
        let k = 1.0 - (-dt / 0.060).exp();
        self.scroll += (self.goal - self.scroll) * k;
        if (self.goal - self.scroll).abs() < 0.4 { self.scroll = self.goal } else { self.busy = true }
        let (big, shape) = (self.big, self.room.shape);
        // What the columns of controls hold.
        let head = |he, en| Row::Head(self.t(he, en));
        let (ground, clock) = (|| [vec![head("רקע", "Background")], self.rows(false)], || [vec![head("שעון", "Clock")], self.rows(true)]);
        let rows: Vec<Vec<Row>> = match shape {
            Shape::Lines => vec![ground().into_iter().flatten().collect(), self.rows(true)],
            Shape::Side if self.room.both => vec![ground().into_iter().chain(clock()).flatten().collect()],
            _ => vec![self.rows(self.clock)],
        };
        let tabs = shape != Shape::Lines && !self.room.both;
        let grid = self.letters(rows.last().map_or(0.0, |r| r.iter().map(Row::tall).sum()));
        // On whole dots, so that nothing swims while it moves.
        let scroll = (self.scroll * self.room.s).round() / self.room.s;
        self.busy |= self.gather()?;
        let (trying, all, (n, now), limit) = (self.trying(), clocks(), self.chosen(), self.limit());
        if shape == Shape::Wall { let (x, y) = self.room.place(self.he, now, scroll); let (s, m) = (self.room.s, self.m); (self.view[0], self.view[1]) = (((x + m) * s).round() / s - m, ((y + m) * s).round() / s - m) }
        let (area, he, view, cur, r, m, size) = (self.area(), self.he, self.view, self.st.scene, &self.room, self.m, self.size);
        let (title, undo, tab, shown, can, open_end, edited, asking) = (self.t(cur.he, cur.en), !self.past.is_empty(), self.clock, self.shown, self.can_save(), self.open_end(), self.edited(), self.asking);
        let (list, slots) = (&self.list, (0..=self.list.len()).map(|i| self.slot(i)).collect::<Vec<_>>());
        let news = self.news.map(|n| n.0);
        // How far a new picture is: in words, and as a part of the whole.
        let way = self.way.as_ref().map(|w| match &w.1 { Step::Fetching(n) => (if he { format!("מוריד קובץ עזר, {n}%") } else { format!("Downloading, {n}%") }, *n as f32 / 100.0), Step::Looking => (self.t("מודד מרחקים", "Measuring").to_string(), 1.0), _ => (self.t("בוחרים תמונה", "Choosing").to_string(), 0.0) });
        let font = self.clock_el().map_or("", |e| e.font);
        let wait = if self.failed { Some(if view[2] < 400.0 { self.t("לא ירד. לנסות שוב", "Failed. Try again") } else { self.t("הרקע לא ירד. לבדוק את האינטרנט וללחוץ כאן", "It did not arrive. Check the internet and press here") }) } else if self.load.as_ref().is_some_and(|l| t - l.1 > 0.35) { Some(if picture::have(cur) { self.t("טוען", "Loading") } else { self.t("מוריד", "Downloading") }) } else { None };
        let mut p = Pad { he, l: 0.0, r: 0.0, y: 0.0, hover: self.hover, down: self.down, hits: vec![], knobs: std::mem::take(&mut self.knobs), k, first: self.first, busy: false };
        let (word, shot, was, small, worn, dots, faces, turned, begun) = (&self.word, &self.shot, &self.was, &self.small, &self.worn, &self.dots, &self.faces, self.turned, self.begun);
        let (start, stop) = (r.left, r.w - r.left);
        self.c.show(&mut self.g, |g| {
            // The window comes in once. After a change of size only what is in it does.
            let a = if begun > 0.0 { 1.0 } else { SOFT.at(progress(t, 0.0, 0.0, 0.4)) };
            g.set(if big { shift(0.0, 0.0) } else { scale_at(0.97 + 0.03 * a, r.w / 2.0, r.h / 2.0) } * shift(m, m) * scale_at(r.s, 0.0, 0.0));
            g.alpha = a.min(1.0);
            let light = if he { stop - 146.0 } else { start + 146.0 };
            if big { full(g, r.w, r.h, light) } else { sheet(g, r.w, r.h, 34.0, (light, 150.0)) }
            let a = a.min(1.0) * if begun > 0.0 { SOFT.at(progress(t, begun, 0.0, 0.3)).min(1.0) } else { 1.0 };
            g.alpha = a;
            // The first line: whose background this is, whether it is saved, and the buttons of the window.
            let (from, to) = if he { (At::Right, At::Left) } else { (At::Left, At::Right) };
            let end = |a: f32, w: f32| if he { start + a } else { stop - a - w };
            if let Some(b) = word { g.image(b, if he { stop - 100.0 } else { start + 4.0 }, 24.0, 96.0, 96.0 * 28.8 / 124.0) }
            g.text(title, if he { stop - 120.0 } else { start + 124.0 }, 35.0, 21.0, 700, INK, from, 330.0);
            // Three sizes to look at the backgrounds in.
            let x = end(74.0, 108.0);
            g.bar(x, 18.0, 108.0, 32.0, 16.0, white(0.07));
            let mut hint = None;
            for (n, name) in [p.t("הכול יחד, קטן", "All at once, small"), p.t("בינוני", "Middle"), p.t("גדול", "Large")].into_iter().enumerate() {
                let (act, x) = (Act::Size(n as u8), if he { x + 105.0 - 34.0 * (n + 1) as f32 } else { x + 3.0 + 34.0 * n as f32 });
                let (v, over) = (p.knob(act, size == n as u8), p.hover == Some(act));
                if over { hint = Some(name) }
                sizes(g, x, 21.0, n as u8, v, over);
                p.hits.push((act, [x, 18.0, 34.0, 32.0]));
            }
            for (act, icon, a) in [(Act::Close, "x", -6.0), (Act::Large, if big { "minimize-2" } else { "maximize-2" }, 28.0)] {
                let x = end(a, 32.0);
                if p.hover == Some(act) { g.dot(x + 16.0, 34.0, 16.0, white(0.12)) }
                g.icon(icon, x + 8.0, 26.0, 16.0, if p.hover == Some(act) { INK } else { MUTE }, false);
                p.hits.push((act, [x, 18.0, 32.0, 32.0]));
            }
            let (yes, done) = (p.t("שמור", "Save"), p.t("נשמר", "Saved"));
            let w = g.width(yes, 14.0, 700).max(g.width(done, 14.0, 600) + 20.0) + 34.0;
            let (x, v) = (end(198.0, w), p.knob(Act::Save, can));
            let d = if can && p.hover == Some(Act::Save) && p.down == Some(Act::Save) { 1.0 } else { 0.0 };
            g.bar(x + d, 16.0 + d, w - 2.0 * d, 36.0 - 2.0 * d, 18.0, white(0.07));
            g.bar(x + d, 16.0 + d, w - 2.0 * d, 36.0 - 2.0 * d, 18.0, fade(if p.hover == Some(Act::Save) { hex(0xffb088, 1.0) } else { SUN }, v));
            if can || open_end || shown == Shown::No { g.text(yes, x + w / 2.0, 34.0, 14.0, 700, if can { DARK } else { white(0.3) }, At::Mid, w) } else {
                let n = g.text(done, x + w / 2.0 + if he { -10.0 } else { 10.0 }, 34.0, 14.0, 600, MUTE, At::Mid, w);
                g.icon("check", if he { x + w / 2.0 - 10.0 + n / 2.0 + 5.0 } else { x + w / 2.0 + 10.0 - n / 2.0 - 20.0 }, 26.5, 15.0, MUTE, false);
                n
            };
            if can { p.hits.push((Act::Save, [x, 16.0, w, 36.0])) }
            let (mark, words) = if edited { (SUN, p.t("יש שינויים שלא נשמרו", "Changes are not saved yet")) } else if open_end || shown == Shown::No { (white(0.35), if wait.is_some() { "" } else { p.t("עוד לא על שולחן העבודה", "Not on the desktop yet") }) } else if shown == Shown::Soon { (SUN, p.t("עובר לשולחן העבודה", "On its way to the desktop")) } else { (GREEN, p.t("על שולחן העבודה", "On the desktop")) };
            let x = end(198.0 + w + 16.0, 0.0);
            let words = hint.or(news).unwrap_or(words);
            let mark = if news.is_some() { SUN } else { mark };
            if hint.is_none() && !words.is_empty() { g.dot(if he { x + 4.0 } else { x - 4.0 }, 35.0, 3.5, mark); }
            g.text(words, if he { x + 15.0 } else { x - 15.0 }, 34.5, 13.0, 500, MUTE, to, 260.0);

            // The picture itself. Among large ones it is the chosen one.
            let ([wx, wy, ww, wh], (tw, th), [vx, vy, vw, vh]) = (r.wall, r.tile, view);
            let round = if tw > 200.0 { 17.0 } else { 13.0 };
            let edge = if shape == Shape::Wall { round } else { 20.0 };
            let live = |g: &mut Gfx, p: &mut Pad| {
                let keep = g.alpha;
                g.tile(vx, vy, vw, vh, edge, hex(0x14161c, 1.0));
                let new = SOFT.at(progress(t, turned, 0.0, 0.28)).min(1.0);
                if let Some(b) = was && new < 1.0 { g.photo(b, vx, vy, vw, vh, edge) }
                g.alpha = keep * if was.is_some() { new } else { 1.0 };
                if let Some(b) = shot { g.photo(b, vx, vy, vw, vh, edge) }
                g.alpha = keep;
                g.frame(vx + 0.5, vy + 0.5, vw - 1.0, vh - 1.0, edge - 0.5, 1.0, white(0.07));
                p.hits.push((Act::View, if shape == Shape::Wall { within(view, r.wall) } else { view }));
                if let Some([x, y, w, h]) = area { g.frame(x, y, w, h, 14.0, 3.0, [0.0, 0.0, 0.0, 0.18]); g.frame(x, y, w, h, 14.0, 1.4, white(0.75)) }
                if let Some(m) = wait {
                    let w = (g.width(m, 14.0, 600) + 36.0).min(vw - 16.0);
                    let (cx, cy) = (vx + vw / 2.0, vy + vh - 40.0);
                    g.bar(cx - w / 2.0, cy - 19.0, w, 38.0, 19.0, [0.03, 0.035, 0.045, 0.82]);
                    g.text(m, cx, cy, 14.0, 600, INK, At::Mid, w - 16.0);
                    if let Some(i) = list.iter().position(|o| o.id == cur.id) { p.hits.push((Act::Open(i), [cx - w / 2.0, cy - 19.0, w, 38.0])) }
                }
            };
            if shape != Shape::Wall { live(g, &mut p) }

            // The small ones: in one line that moves sideways, or in as many lines as it takes. Large ones of one background show every clock.
            if shape == Shape::Strip { let b = [if he { wx + ww + FIRST - tw } else { wx - FIRST }, wy, tw, th]; p.fresh(g, b, round, way.as_ref().map(|w| (w.0.as_str(), w.1)), t); p.hits.push((Act::New, b)) }
            g.clip(wx - 4.0, if shape == Shape::Strip { wy - 6.0 } else { wy }, ww + 8.0, if shape == Shape::Strip { wh + 14.0 } else { wh }, |g| for i in (shape == Shape::Strip) as usize..n {
                let (x, y) = if shape == Shape::Strip { let a = slots[i] - scroll; (if he { wx + ww - a - tw } else { wx + a }, wy) } else { r.place(he, i, scroll) };
                if x > wx + ww || x + tw < wx || y > wy + wh || y + th < wy { continue }
                if !trying && i == 0 { p.fresh(g, [x, y, tw, th], round, way.as_ref().map(|w| (w.0.as_str(), w.1)), t); p.hits.push((Act::New, within([x, y, tw, th], r.wall))); continue }
                let (act, on) = (if trying { Act::Face(all[i]) } else { Act::Open(i - 1) }, i == now);
                if on && shape == Shape::Wall { live(g, &mut p) } else {
                    match if trying { worn[i].as_ref().map(|w| &w.0) } else { small[i].as_ref() } { Some(b) => g.photo(b, x, y, tw, th, round), None => g.tile(x, y, tw, th, round, white(0.06)) }
                    p.hits.push((act, within([x, y, tw, th], r.wall)));
                }
                let over = p.hover == Some(act);
                if over && !on { g.frame(x + 1.0, y + 1.0, tw - 2.0, th - 2.0, round - 1.0, 2.0, white(0.55)) }
                if over || on && shape != Shape::Wall {
                    let n = if trying { p.t(FACES[all[i]].he, FACES[all[i]].en) } else { p.t(list[i - 1].he, list[i - 1].en) };
                    let (px, high) = if tw > 200.0 { (13.0, 24.0) } else { (11.5, 19.0) };
                    let w = g.width(n, px, 600).min(tw - 26.0) + high - 3.0;
                    g.bar(x + (tw - w) / 2.0, y + th - high - 6.0, w, high, high / 2.0, [0.03, 0.035, 0.045, 0.78]);
                    g.text(n, x + tw / 2.0, y + th - high / 2.0 - 6.0, px, 600, INK, At::Mid, tw - 24.0);
                }
                let v = p.knob(act, on);
                if v > 0.01 { g.frame(x + 1.0, y + 1.0, tw - 2.0, th - 2.0, round - 1.0, if tw > 200.0 { 3.0 } else { 2.5 }, fade(SUN, v)) }
                // One of the user's own can go again.
                if !trying && own::mine(list[i - 1]) {
                    let gone = Act::Drop(i - 1);
                    if over || p.hover == Some(gone) {
                        let (d, cy) = (if tw > 200.0 { 15.0 } else { 11.0 }, y + 6.0);
                        let cx = if he { x + 6.0 + d } else { x + tw - 6.0 - d };
                        g.dot(cx, cy + d, d, if p.hover == Some(gone) { hex(0xe5544f, 1.0) } else { [0.03, 0.035, 0.045, 0.82] });
                        g.icon("trash-2", cx - d * 0.52, cy + d * 0.48, d * 1.04, INK, false);
                        p.hits.push((gone, within([cx - d - 3.0, cy - 3.0, 2.0 * d + 6.0, 2.0 * d + 6.0], r.wall)));
                    }
                }
            });
            if shape == Shape::Strip { for (start, there) in [(true, scroll > 4.0), (false, scroll < limit - 4.0)] {
                if !there { continue }
                let right = start == he;
                let (cx, cy, act) = (if right { wx + ww - 20.0 } else { wx + 20.0 }, wy + th / 2.0, Act::Strip(if start { -ww * 0.72 } else { ww * 0.72 }));
                g.dot(cx, cy, 16.0, [0.03, 0.035, 0.045, if p.hover == Some(act) { 0.95 } else { 0.72 }]);
                chevron(g, cx, cy, right, INK);
                p.hits.push((act, [cx - 18.0, cy - 18.0, 36.0, 36.0]));
            } } else if limit > 0.0 {
                let (long, x, over) = (bar(wh, limit), if he { wx - 11.0 } else { wx + ww + 7.0 }, p.hover == Some(Act::Bar) || p.down == Some(Act::Bar));
                g.bar(x, wy + (wh - long) * scroll / limit, 4.0, long, 2.0, white(if over { 0.5 } else { 0.22 }));
                p.hits.push((Act::Bar, [x - 5.0, wy, 14.0, wh]));
            }

            // The clocks, where they have a place of their own.
            if !faces.is_empty() {
                let ([x0, y0, wide, _], of, w, h) = grid;
                let (start, end, far) = (if he { x0 + wide } else { x0 }, if he { x0 + 2.0 } else { x0 + wide - 2.0 }, if he { At::Left } else { At::Right });
                if shape == Shape::Side { let [x, y, w, h] = r.faces; g.tile(x, y, w, h, 22.0, white(0.05)); }
                if wait.is_some() { g.alpha = a * 0.35 }
                let mut name = "";
                for (n, (i, l, k)) in faces.iter().enumerate() {
                    let (act, f) = (Act::Face(*i), &FACES[*i]);
                    let ahead = (n % of) as f32 * (w + 6.0);
                    let (x, y) = (if he { start - ahead - w } else { start + ahead }, y0 + (n / of) as f32 * (h + 6.0));
                    let (on, over) = (f.id == font, p.hover == Some(act));
                    if over || on && name.is_empty() { name = p.t(f.he, f.en) }
                    let v = p.knob(act, on);
                    g.bar(x, y, w, h, 13.0, white(if over { 0.15 } else { 0.075 }));
                    g.bar(x, y, w, h, 13.0, fade(WHITE, v));
                    let ink = |a: f32| { let c = |i: usize| 1.0 + (DARK[i] - 1.0) * v; [c(0), c(1), c(2), a] };
                    let mid = if h >= NAMED { h * 0.39 } else { h / 2.0 };
                    g.face_at(l, x + (w - k[2]) / 2.0 - k[0], y + mid - k[3] / 2.0 - k[1], ink(1.0));
                    if h >= NAMED { g.text(p.t(f.he, f.en), x + w / 2.0, y + h - 14.0, 11.5, 500, ink(0.7), At::Mid, w - 8.0); }
                    p.hits.push((act, [x, y, w, h]));
                }
                let above = y0 - if shape == Shape::Lines { 23.0 } else { 17.0 };
                if shape == Shape::Lines || y0 - r.faces[1] > 30.0 {
                    if shape == Shape::Side { g.text(p.t("השעון", "The clock"), if he { start - 2.0 } else { start + 2.0 }, above, 15.0, 700, INK, from, 160.0); }
                    if h < NAMED || shape == Shape::Side { g.text(name, end, above, 13.0, 500, MUTE, far, 160.0); }
                }
                g.alpha = a;
            }

            // The controls: two columns, or one that is either.
            for (n, (x, rows)) in r.pads.iter().zip(&rows).enumerate() {
                g.tile(*x, TOP, r.pad, r.h - TOP - PAD, 24.0, white(0.05));
                (p.l, p.r, p.y) = (x + 16.0, x + r.pad - 16.0, TOP + 14.0);
                if tabs {
                    p.pick(g, 34.0, &[(p.t("רקע", "Background"), Act::Tab(false), !tab), (p.t("שעון", "Clock"), Act::Tab(true), tab)]);
                    p.y += 10.0;
                }
                if n == 1 {
                    p.row(g, &Row::Head(p.t("שעון", "Clock")), dots);
                    p.y = r.h - PAD - 14.0 - rows.iter().map(Row::tall).sum::<f32>();
                }
                // Nothing to change until it is here.
                if wait.is_some() { g.alpha = a * 0.35 }
                for r in rows { p.row(g, r, dots) }
                g.alpha = a;
                if n == 1 { continue }
                p.y = r.h - PAD - 12.0 - 38.0;
                let gap = 8.0;
                let names = [(p.t("הפתע אותי", "Surprise me"), Act::Luck, true, true), (p.t("בטל", "Undo"), Act::Undo, false, undo), (p.t("חזרה למקור", "Original"), Act::Reset, false, true)];
                let ws = names.map(|n| g.width(n.0, 13.0, 600));
                let spare = (p.r - p.l - 2.0 * gap - ws.iter().sum::<f32>()) / 3.0;
                let mut a = 0.0;
                for (n, w) in names.iter().zip(ws) {
                    let w = w + spare;
                    p.press(g, p.x(a, w), p.y, w, 38.0, n.0, n.1, if n.2 { Tone::Warm } else { Tone::Plain }, n.3);
                    a += w + gap;
                }
            }

            // Not without asking.
            if let Some(card) = asking {
                let v = p.knob(Act::Stay, true);
                p.hits.clear();
                let dark = [0.02, 0.024, 0.032, 0.66 * v];
                if big { g.bar(0.0, 0.0, r.w, r.h, 0.0, dark) } else { g.tile(0.0, 0.0, r.w, r.h, 34.0, dark) }
                let (of, title, more, names): (&[Act], _, _, &[&str]) = match card {
                    Card::Leave(_) => (&[Act::Yes, Act::No, Act::Stay], if edited { p.t("לשמור את השינויים?", "Save the changes?") } else { p.t("לשים את הרקע הזה על שולחן העבודה?", "Put this background on the desktop?") }, p.t(STAYS.0, STAYS.1), &if he { SAVING.0 } else { SAVING.1 }),
                    Card::New => (&[Act::Yes, Act::No, Act::Stay], p.t("רקע מתמונה שלך", "A background from your picture"), if own::met() { p.t("החישוב לוקח כמה שניות, ורק במחשב שלך.", "It takes a few seconds, and only on your computer.") } else { p.t("בפעם הראשונה יורד קובץ עזר של \u{200e}49MB. התמונה נשארת במחשב שלך.", "The first time, 49 MB are downloaded. The picture stays on your computer.") }, &if he { ["בחירת תמונה", "הרקע של Windows", "ביטול"] } else { ["Choose a picture", "Windows' background", "Cancel"] }),
                    Card::Drop(_) => (&[Act::Yes, Act::Stay], p.t("למחוק את הרקע הזה מהרשימה?", "Take this background off the list?"), p.t("התמונה המקורית שלך נשארת במקומה.", "Your picture itself stays where it is."), &if he { ["למחוק", "ביטול"] } else { ["Take off", "Cancel"] }),
                };
                let which = |a: Option<Act>| of.iter().position(|o| a == Some(*o));
                p.hits.extend(of.iter().copied().zip(question(g, he, (r.w, r.h), v, title, more, names, which(p.hover), which(p.down))));
            }
            g.alpha = 1.0;
        })?;
        self.busy |= p.busy;
        (self.hits, self.knobs, self.dirty) = (p.hits, p.knobs, false);
        if t - self.turned > 0.35 { self.was = None }
        if self.first { self.first = false; self.front() }
        // What lies under a resting mouse may be something else now.
        if self.hold.is_none() && self.down.is_none() { let n = if self.at.0 < 0.0 { None } else { self.find(self.at.0, self.at.1) }; if n != self.hover { (self.hover, self.dirty, self.busy) = (n, true, true) } }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tone { Plain, Warm }
/// What is asked before work is lost, here and on the edit screen.
pub const STAYS: (&str, &str) = ("בלי לשמור, שולחן העבודה נשאר כמו שהוא.", "Without saving, the desktop stays as it is.");
pub const SAVING: ([&str; 3], [&str; 3]) = (["שמור", "לא לשמור", "המשך עריכה"], ["Save", "Do not save", "Keep editing"]);
/// A clock to choose that is at least this high also says its name.
const NAMED: f32 = 54.0;
/// The part of a box that lies in another.
fn within(r: [f32; 4], of: [f32; 4]) -> [f32; 4] { let (l, t) = (r[0].max(of[0]), r[1].max(of[1])); [l, t, ((r[0] + r[2]).min(of[0] + of[2]) - l).max(0.0), ((r[1] + r[3]).min(of[1] + of[3]) - t).max(0.0)] }
/// One control, or a few that belong together.
enum Row { Head(&'static str), Dots(&'static str, &'static str), Switch(&'static str, Act, bool), Pick(&'static str, Vec<(&'static str, Act, bool)>), Dial(&'static str, Dial, f32), Ends(&'static str, Dial, f32, (&'static str, &'static str)), Button(&'static str, Act), Font(&'static str), Inks(Vec<(u32, bool)>), Note(&'static str) }
impl Row {
    /// How much of the height it takes.
    fn tall(&self) -> f32 { match self { Self::Head(_) => 38.0, Self::Dots(..) | Self::Inks(_) => 66.0, Self::Switch(..) => 42.0, Self::Pick(..) => 64.0, Self::Dial(..) => 38.0, Self::Ends(..) => 56.0, Self::Button(..) => 44.0, Self::Font(_) => 70.0, Self::Note(_) => 20.0 } }
}

/// How long the mark beside pictures that move is, for this height and this way to go.
fn bar(h: f32, max: f32) -> f32 { (h * h / (h + max)).max(40.0) }
fn chevron(g: &Gfx, x: f32, y: f32, right: bool, c: Rgba) { let d = if right { 2.5 } else { -2.5 }; g.stroke(&[Seg::M((x - d, y - 5.0)), Seg::L((x + d, y)), Seg::L((x - d, y + 5.0))], c, 2.0) }

/// Lays out the panel from top to bottom, for either reading direction.
struct Pad { he: bool, l: f32, r: f32, y: f32, hover: Option<Act>, down: Option<Act>, hits: Vec<(Act, [f32; 4])>, knobs: Vec<(Act, f32)>, k: f32, first: bool, busy: bool }
impl Pad {
    fn t(&self, he: &'static str, en: &'static str) -> &'static str { if self.he { he } else { en } }
    /// A box `w` wide, `a` from the reading start.
    fn x(&self, a: f32, w: f32) -> f32 { if self.he { self.r - a - w } else { self.l + a } }
    fn knob(&mut self, a: Act, on: bool) -> f32 {
        let goal = on as u8 as f32;
        let i = match self.knobs.iter().position(|k| k.0 == a) { Some(i) => i, None => { self.knobs.push((a, goal)); self.knobs.len() - 1 } };
        let v = &mut self.knobs[i].1;
        *v += (goal - *v) * if self.first { 1.0 } else { self.k };
        if (goal - *v).abs() < 0.004 { *v = goal } else { self.busy = true }
        *v
    }
    /// The place a new picture comes from, and how far it is while it comes.
    fn fresh(&mut self, g: &mut Gfx, [x, y, w, h]: [f32; 4], round: f32, way: Option<(&str, f32)>, t: f64) {
        let Some((s, part)) = way else { return plus(g, [x, y, w, h], round, self.hover == Some(Act::New), self.t("תמונה שלך", "Your picture")) };
        g.tile(x, y, w, h, round, white(0.08));
        g.frame(x + 0.5, y + 0.5, w - 1.0, h - 1.0, round - 0.5, 1.0, white(0.16));
        let big = w > 200.0;
        let (cx, d, px) = (x + w / 2.0, if big { 22.0 } else { (h * 0.19).min(15.0) }, if big { 14.0 } else { 11.5 });
        let (cy, ty) = (y + h * 0.40, y + h * if big { 0.72 } else { 0.79 });
        self.busy = true;
        g.ring(cx - d, cy - d, 2.0 * d, if part < 1.0 { part } else { 0.0 }, 3.0, SUN, white(0.14));
        // What cannot be counted turns.
        if part <= 0.0 || part >= 1.0 { for i in 0..3 { let a = (t * 4.2) as f32 + i as f32 * 0.42; g.dot(cx + a.sin() * (d - 2.0), cy - a.cos() * (d - 2.0), 1.7 + 0.35 * i as f32, fade(SUN, 0.45 + 0.27 * i as f32)) } }
        g.text(s, cx, ty, px, 600, INK, At::Mid, w - 8.0);
    }
    fn name(&self, g: &Gfx, y: f32, s: &str) { g.text(s, self.x(2.0, 0.0), y, 13.0, 600, hex(0xc9ccd4, 1.0), if self.he { At::Right } else { At::Left }, 220.0); }
    fn pick(&mut self, g: &Gfx, h: f32, of: &[(&'static str, Act, bool)]) {
        let all = self.r - self.l;
        g.bar(self.l, self.y, all, h, h / 2.0, white(0.08));
        let ws: Vec<f32> = of.iter().map(|o| g.width(o.0, 13.0, 600)).collect();
        let spare = (all - 6.0 - ws.iter().sum::<f32>()) / of.len() as f32;
        let mut a = 3.0;
        for (o, w) in of.iter().zip(ws) {
            let w = w + spare;
            let x = self.x(a, w);
            let v = self.knob(o.1, o.2);
            if self.hover == Some(o.1) && !o.2 { g.bar(x, self.y + 3.0, w, h - 6.0, h / 2.0 - 3.0, white(0.07)) }
            g.bar(x, self.y + 3.0, w, h - 6.0, h / 2.0 - 3.0, fade(WHITE, v));
            let ink = |i: usize| MUTE[i] + (DARK[i] - MUTE[i]) * v;
            g.text(o.0, x + w / 2.0, self.y + h / 2.0, 13.0, 600, [ink(0), ink(1), ink(2), 1.0], At::Mid, w);
            self.hits.push((o.1, [x, self.y, w, h]));
            a += w;
        }
        self.y += h;
    }
    fn press(&mut self, g: &Gfx, x: f32, y: f32, w: f32, h: f32, name: &str, act: Act, tone: Tone, can: bool) {
        let over = can && self.hover == Some(act);
        let d = if over && self.down == Some(act) { 1.0 } else { 0.0 };
        let c = match tone { Tone::Warm => fade(SUN, if over { 0.34 } else { 0.22 }), Tone::Plain => white(if !can { 0.05 } else if over { 0.19 } else { 0.11 }) };
        g.bar(x + d, y + d, w - 2.0 * d, h - 2.0 * d, 14.0, c);
        g.text(name, x + w / 2.0, y + h / 2.0, 13.0, 600, match tone { Tone::Warm => hex(0xffc7a6, 1.0), Tone::Plain => if can { INK } else { white(0.3) } }, At::Mid, w);
        if can { self.hits.push((act, [x, y, w, h])) }
    }
    fn row(&mut self, g: &mut Gfx, r: &Row, dots: &[(&'static str, ID2D1Bitmap1)]) {
        match r {
            Row::Head(name) => { g.text(name, self.x(2.0, 0.0), self.y + 15.0, 16.0, 700, INK, if self.he { At::Right } else { At::Left }, 200.0); self.y += 38.0 }
            Row::Ends(name, d, v, (a, b)) => {
                self.row(g, &Row::Dial(name, *d, *v), dots);
                let y = self.y + 6.0;
                g.text(a, self.x(2.0, 0.0), y, 11.5, 500, MUTE, if self.he { At::Right } else { At::Left }, 120.0);
                g.text(b, if self.he { self.l + 2.0 } else { self.r - 2.0 }, y, 11.5, 500, MUTE, if self.he { At::Left } else { At::Right }, 120.0);
                self.y += 18.0;
            }
            Row::Dial(name, d, v) => {
                self.name(g, self.y + 10.0, name);
                let (y, x0, w, act) = (self.y + 27.0, self.l + 9.0, self.r - self.l - 18.0, Act::Slide(*d));
                let x = x0 + w * if self.he { 1.0 - v } else { *v };
                g.bar(self.l, y - 2.0, w + 18.0, 4.0, 2.0, white(0.16));
                if self.he { g.bar(x, y - 2.0, self.r - x, 4.0, 2.0, white(0.55)) } else { g.bar(self.l, y - 2.0, x - self.l, 4.0, 2.0, white(0.55)) }
                let held = self.down == Some(act);
                g.dot(x, y + 1.0, 9.5, [0.0, 0.0, 0.0, 0.25]);
                g.dot(x, y, if held { 10.0 } else if self.hover == Some(act) { 9.5 } else { 8.5 }, WHITE);
                self.hits.push((act, [self.l, y - 13.0, w + 18.0, 26.0]));
                self.y += 38.0;
            }
            Row::Dots(name, now) => {
                self.name(g, self.y + 10.0, name);
                let shown = dots.iter().find(|d| self.hover == Some(Act::Sky(d.0))).map_or(*now, |d| d.0);
                g.text(self.t(sky(shown).he, sky(shown).en), if self.he { self.l + 2.0 } else { self.r - 2.0 }, self.y + 10.0, 13.0, 500, MUTE, if self.he { At::Left } else { At::Right }, 150.0);
                for (i, (id, b)) in dots.iter().enumerate() {
                    let (act, y) = (Act::Sky(id), self.y + 23.0);
                    let x = self.x(i as f32 * 48f32.min((self.r - self.l - 38.0) / (dots.len().max(2) - 1) as f32) + 2.0, 34.0);
                    let v = self.knob(act, id == now);
                    g.photo(b, x, y, 34.0, 34.0, 17.0);
                    g.frame(x + 0.5, y + 0.5, 33.0, 33.0, 16.5, 1.0, white(if self.hover == Some(act) { 0.5 } else { 0.16 }));
                    if v > 0.01 { g.frame(x - 2.5, y - 2.5, 39.0, 39.0, 19.5, 2.0, fade(WHITE, v)) }
                    self.hits.push((act, [x - 5.0, y - 4.0, 44.0, 42.0]));
                }
                self.y += 66.0;
            }
            Row::Switch(name, act, on) => {
                self.name(g, self.y + 17.0, name);
                let v = self.knob(*act, *on);
                let x = if self.he { self.l } else { self.r - 42.0 };
                g.bar(x, self.y + 4.5, 42.0, 25.0, 12.5, white(if self.hover == Some(*act) { 0.24 } else { 0.18 }));
                g.bar(x, self.y + 4.5, 42.0, 25.0, 12.5, fade(GREEN, v));
                g.dot(x + 12.5 + 17.0 * if self.he { 1.0 - v } else { v }, self.y + 17.0, 9.5, WHITE);
                self.hits.push((*act, [self.l, self.y, self.r - self.l, 34.0]));
                self.y += 42.0;
            }
            Row::Pick(name, of) => { self.name(g, self.y + 9.0, name); self.y += 21.0; self.pick(g, 34.0, of); self.y += 9.0 }
            Row::Button(name, act) => { self.press(g, self.l, self.y + 2.0, self.r - self.l, 36.0, name, *act, Tone::Plain, true); self.y += 44.0 }
            Row::Font(name) => {
                self.name(g, self.y + 10.0, self.t("גופן", "Font"));
                let (y, all) = (self.y + 22.0, self.r - self.l);
                g.bar(self.l, y, all, 38.0, 14.0, white(0.08));
                g.text(name, self.l + all / 2.0, y + 19.0, 14.5, 600, INK, At::Mid, all - 90.0);
                for (right, x) in [(false, self.l), (true, self.r - 42.0)] {
                    // Forward is where reading goes.
                    let act = Act::Font(right != self.he);
                    if self.hover == Some(act) { g.bar(x, y, 42.0, 38.0, 14.0, white(if self.down == Some(act) { 0.20 } else { 0.12 })) }
                    chevron(g, x + 21.0, y + 19.0, right, INK);
                    self.hits.push((act, [x, y, 42.0, 38.0]));
                }
                self.y += 70.0;
            }
            Row::Inks(of) => {
                self.name(g, self.y + 10.0, self.t("צבע", "Colour"));
                for (i, (c, on)) in of.iter().enumerate() {
                    let (act, y) = (Act::Ink(*c), self.y + 39.0);
                    let x = self.x(i as f32 * 39.5f32.min((self.r - self.l - 36.0) / (of.len().max(2) - 1) as f32) + 3.0, 30.0) + 15.0;
                    let v = self.knob(act, *on);
                    g.dot(x, y, 14.0, hex(*c, 1.0));
                    g.frame(x - 13.5, y - 13.5, 27.0, 27.0, 13.5, 1.0, white(if self.hover == Some(act) { 0.6 } else { 0.2 }));
                    if v > 0.01 { g.frame(x - 17.5, y - 17.5, 35.0, 35.0, 17.5, 2.0, fade(WHITE, v)) }
                    self.hits.push((act, [x - 19.0, y - 18.0, 38.0, 36.0]));
                }
                self.y += 66.0;
            }
            Row::Note(s) => { g.text(s, self.l + (self.r - self.l) / 2.0, self.y + 6.0, 11.5, 400, MUTE, At::Mid, self.r - self.l); self.y += 20.0 }
        }
    }
}

/// A round sample of a sky.
fn dot(s: &Scene, id: &str, g: &Gfx) -> Option<Pixels> {
    const N: u32 = 48;
    if id == "own" { return g.dev.pics.decode(&picture::small(s.id), 180).ok().map(|p| { let (x0, y0) = (0, 0); let data = (0..N * N).flat_map(|i| { let k = (((y0 + i / N).min(p.h - 1) * p.w + (x0 + i % N).min(p.w - 1)) * 4) as usize; [p.data[k], p.data[k + 1], p.data[k + 2], 255] }).collect(); Pixels { w: N, h: N, data } }) }
    let k = sky(id);
    let of: Vec<Rgba> = if s.paint == Paint::Silk { vec![hex(k.p[2], 1.0), hex(k.p[0], 1.0), hex(k.p[1], 1.0)] } else { k.c.iter().map(|c| hex(*c, 1.0)).collect() };
    let data = (0..N * N).flat_map(|i| {
        let v = if s.paint == Paint::Silk { (i % N + i / N) as f32 / (2 * N) as f32 } else { (i / N) as f32 / N as f32 } * 1.999;
        let (a, b, f) = (of[v as usize], of[v as usize + 1], v.fract());
        [2, 1, 0].map(|c| ((a[c] + (b[c] - a[c]) * f) * 255.0) as u8).into_iter().chain([255])
    }).collect();
    Some(Pixels { w: N, h: N, data })
}
