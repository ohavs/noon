//! The background editor: a live picture, controls beside it that never leave the limits of each background, and all backgrounds below.
//! It draws at the size of the window only, and everything goes with the window.
use crate::desk::Plan;
use crate::gfx::*;
use crate::picture::{self, Cut, Raw};
use crate::prefs::sheet;
use crate::win::Canvas;
use noon::dates::Date;
use noon::editor::pin;
use noon::layout::{Desk, Element, FACES, Kind, face};
use noon::motion::{SOFT, progress};
use noon::scene::{self, Bake, Look, Paint, SCENES, Scene, Sheet, sky};
use noon::shape::Seg;
use std::cell::RefCell;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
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

const M: f32 = 40.0;
const PAD: f32 = 24.0;
const TOP: f32 = 66.0;
/// The live picture, at most.
const VW: f32 = 828.0;
const VH: f32 = 466.0;
const STRIP: f32 = TOP + VH + 16.0;
const TH: f32 = 74.0;
const TW: f32 = 132.0;
/// The controls.
const PW: f32 = 308.0;
const W: f32 = PAD + VW + 20.0 + PW + PAD;
const H: f32 = STRIP + TH + 10.0 + PAD;
const DARK: Rgba = hex(0x0c0d11, 1.0);
const SUN: Rgba = hex(0xff9a62, 1.0);
const GREEN: Rgba = hex(0x5fd08a, 1.0);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Dial { Size, Sunk, Haze, A, B, D, Moon, Stars, Warm, Light }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Act { Close, Luck, Undo, Reset, Tab(bool), Sky(&'static str), Moon, Depth(u8), Slide(Dial), Seed, Font(bool), Ink(u32), Date, Studio, Open(usize), Strip(f32), View }
/// What is being held with the mouse. The two numbers: from the mouse to the middle of the thing.
#[derive(Clone, Copy, PartialEq)]
enum Hold { Slide(Dial), Clock(f32, f32), Moon(f32, f32) }
/// What the app is asked for.
#[derive(Clone, Copy, PartialEq)]
pub enum Ask { Close, Studio }
/// Whether the desktop shows what the window shows.
#[derive(Clone, Copy, PartialEq)]
pub enum Shown { Yes, Soon, No }

/// One background and everything the user did to it.
#[derive(Clone, PartialEq)]
pub struct State { pub scene: &'static Scene, pub look: Look, pub doc: Desk }

pub struct Easel {
    c: Canvas, g: Gfx, s: f32, he: bool, t0: Instant, last: f64,
    st: State, past: Vec<State>, clock: bool, plan: Plan, cut: Cut, raw: Option<Raw>, half: Vec<u8>, load: Option<(Receiver<std::result::Result<Raw, String>>, f64)>, failed: bool, fresh: bool,
    all: Vec<u8>, over: Vec<u8>, out: Vec<u8>, shot: Option<ID2D1Bitmap1>, was: Option<ID2D1Bitmap1>, turned: f64,
    hits: Vec<(Act, [f32; 4])>, hover: Option<Act>, down: Option<Act>, hold: Option<Hold>, at: (f32, f32), knobs: Vec<(Act, f32)>, view: [f32; 4],
    word: ID2D1Bitmap1, small: Vec<Option<ID2D1Bitmap1>>, dots: Vec<(&'static str, ID2D1Bitmap1)>, scroll: f32, goal: f32,
    /// The background has to be drawn again; only the letters; drawn small for speed; how long the last full one took.
    bake: bool, write: bool, rough: bool, took: f32, busy: bool, dirty: bool, first: bool, shown: Shown, seed: u32, touched: bool, changed: bool, came: bool,
}

/// Where a small picture stands in the strip, from its start. A little more air between the groups.
fn slot(i: usize) -> f32 { (0..i).map(|k| TW + if SCENES[k].group != SCENES[k + 1].group { 26.0 } else { 10.0 }).sum() }
fn strip() -> f32 { slot(SCENES.len() - 1) + TW }
fn clocks() -> Vec<usize> { (0..FACES.len()).filter(|i| !matches!(FACES[*i].id, "gs" | "playpen")).collect() }

impl Easel {
    pub fn open(he: bool, plain: bool, st: State, screen: (f32, f32), unit: f32, time: (u16, u16), date: Date) -> Result<Self> {
        unsafe {
            let g = Gfx::new(Device::new(Need::All)?, he)?;
            let s = (GetDpiForSystem() as f32 / 96.0).min(GetSystemMetrics(SM_CYSCREEN) as f32 / (H + 2.0 * M)).min(GetSystemMetrics(SM_CXSCREEN) as f32 / (W + 2.0 * M));
            let (w, h) = (((W + 2.0 * M) * s) as u32, ((H + 2.0 * M) * s) as u32);
            let inst = HINSTANCE(GetModuleHandleW(None)?.0);
            let icon = LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default();
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: icon, lpszClassName: w!("NoonBackgrounds"), ..Default::default() });
            let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - w as i32) / 2, (GetSystemMetrics(SM_CYSCREEN) - h as i32) / 2);
            let c = Canvas::new(&g, w, h, plain, |ex| CreateWindowExW(ex | WS_EX_APPWINDOW, w!("NoonBackgrounds"), w!("Noon"), WS_POPUP, x, y, w as i32, h as i32, None, None, Some(inst), None))?;
            let word = g.bitmap(&g.dev.pics.decode(include_bytes!("../assets/word.png"), (96.0 * s) as u32 * 2)?)?;
            // The part of the background this very screen will show, on whole pixels.
            let k = (VW / screen.0).min(VH / screen.1);
            let size = ((screen.0 * k * s).round(), (screen.1 * k * s).round());
            let left = if he { W - PAD - VW } else { PAD } + (VW - size.0 / s) / 2.0;
            let on = |v: f32| ((v + M) * s).round() / s - M;
            let view = [on(left), on(TOP + (VH - size.1 / s) / 2.0), size.0 / s, size.1 / s];
            let frame = Cut::frame(st.scene, size);
            let plan = Plan { ty: g.dev.ty.clone(), doc: st.doc.clone(), frame, summit: 0.4, he, unit: unit * size.0 / screen.0, time, date, tone: ([1.0; 3], 1.0), home: Desk::default() };
            let n = (size.0 * size.1) as usize * 4;
            IN.with(|v| v.borrow_mut().clear());
            let mut e = Self {
                c, g, s, he, t0: Instant::now(), last: 0.0, st, past: vec![], clock: false, plan, cut: Cut::of(&frame), raw: None, half: vec![], load: None, failed: false, fresh: false,
                all: vec![0; n], over: vec![0; n], out: vec![0; n], shot: None, was: None, turned: -1.0, hits: vec![], hover: None, down: None, hold: None, at: (-1.0, -1.0), knobs: vec![], view,
                word, small: vec![], dots: vec![], scroll: 0.0, goal: 0.0, bake: false, write: false, rough: false, took: 0.0, busy: true, dirty: true, first: true, shown: Shown::Yes, seed: windows::Win32::System::SystemInformation::GetTickCount(), touched: false, changed: false, came: false,
            };
            e.small = SCENES.iter().map(|s| e.g.dev.pics.decode(picture::small(s.id), (TW * e.s) as u32).and_then(|p| e.g.bitmap(&p)).ok()).collect();
            e.turn(false);
            e.scroll = e.goal;
            Ok(e)
        }
    }
    pub fn front(&self) { unsafe { let _ = ShowWindow(self.c.hwnd, SW_SHOW); let _ = SetForegroundWindow(self.c.hwnd); } }
    pub fn state(&self) -> &State { &self.st }
    /// Whether something is in the hand right now.
    pub fn held(&self) -> bool { self.hold.is_some() }
    /// True once after every change that the desktop should show too.
    pub fn news(&mut self) -> bool { std::mem::take(&mut self.changed) }
    /// True once after a background has arrived.
    pub fn came(&mut self) -> bool { std::mem::take(&mut self.came) }
    pub fn tell(&mut self, s: Shown) { if self.shown != s { (self.shown, self.dirty) = (s, true) } }
    pub fn time(&mut self, t: (u16, u16), d: Date) { if self.plan.time != t || self.plan.date != d { (self.plan.time, self.plan.date, self.write) = (t, d, true) } }
    fn now(&self) -> f64 { self.t0.elapsed().as_secs_f64() }
    fn t<'a>(&self, he: &'a str, en: &'a str) -> &'a str { if self.he { he } else { en } }

    /// Another background: its small picture right away, the real one as soon as it is here.
    fn turn(&mut self, mine: bool) {
        let s = self.st.scene;
        let size = (self.plan.frame.sw, self.plan.frame.sh);
        self.plan.frame = Cut::frame(s, size);
        (self.cut, self.raw, self.half, self.failed, self.fresh) = (Cut::of(&self.plan.frame), None, vec![], false, mine);
        self.was = self.shot.take();
        self.shot = self.g.dev.pics.decode(picture::small(s.id), 320).and_then(|p| self.g.bitmap(&p)).ok();
        self.turned = self.now();
        (self.plan.doc, self.plan.home) = (self.st.doc.clone(), s.desk());
        self.load = Some((picture::load(s, self.cut), self.turned));
        self.dots = s.skies.iter().filter_map(|k| Some((*k, self.g.bitmap(&dot(s, k, &self.g)?).ok()?))).collect();
        let i = SCENES.iter().position(|o| o.id == s.id).unwrap_or(0);
        self.goal = (slot(i) + TW / 2.0 - VW / 2.0).clamp(0.0, strip() - VW);
        (self.busy, self.dirty) = (true, true);
    }
    /// Keeps what was, so that it can come back.
    fn mark(&mut self) { if self.past.last() != Some(&self.st) { self.past.push(self.st.clone()); if self.past.len() > 80 { self.past.remove(0); } } }
    fn go(&mut self, to: State) {
        // Nothing that was done to a background is lost by looking at another.
        if to.scene.id != self.st.scene.id {
            if self.touched { picture::write(self.st.scene, &self.st.look, &self.st.doc) }
            self.st = to;
            self.touched = false;
            self.turn(true);
        } else { self.st = to; self.moved(true) }
    }
    /// After any change. `deep`: not only the letters.
    fn moved(&mut self, deep: bool) { self.bake |= deep; self.write = true; self.dirty = true; self.touched = true; self.changed = self.raw.is_some() }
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
        match d { Dial::Size => { let k = self.ratio(); (g.s.0 * k, g.s.1 * k) } Dial::Sunk => (g.y.0.max(self.here().room()).min(g.y.1), g.y.1), Dial::Haze => g.haze, Dial::A => g.a, Dial::B => g.b, Dial::D => g.d, Dial::Moon => g.mr, Dial::Stars => (0.0, 1.0), Dial::Warm => g.warm, Dial::Light => g.light }
    }
    fn get(&self, d: Dial) -> f32 { let l = &self.st.look; match d { Dial::Size => self.place().2, Dial::Sunk => self.place().1, Dial::Haze => l.haze, Dial::A => l.a, Dial::B => l.b, Dial::D => l.d, Dial::Moon => l.mr, Dial::Stars => l.stars, Dial::Warm => l.warm, Dial::Light => l.light } }
    fn set(&mut self, d: Dial, v: f32) {
        let l = &mut self.st.look;
        match d {
            Dial::Size => { let p = self.place(); return self.put((p.0, p.1, v)) }
            Dial::Sunk => { let p = self.place(); return self.put((p.0, v, p.2)) }
            Dial::Haze => l.haze = v, Dial::A => l.a = v, Dial::B => l.b = v, Dial::D => l.d = v, Dial::Moon => l.mr = v, Dial::Stars => l.stars = v, Dial::Warm => l.warm = v, Dial::Light => l.light = v,
        }
        self.moved(true);
    }
    /// Letters that had the colour of the old sky get that of the new one. A colour the user chose stays.
    fn ink(&mut self, old: &str, new: &str) { let s = self.st.scene; for e in &mut self.st.doc.els { if e.color == s.ink(old) { e.color = s.ink(new) } } }

    // ---------- what the hand does ----------
    fn find(&self, x: f32, y: f32) -> Option<Act> { let (x, y) = (x / self.s - M, y / self.s - M); self.hits.iter().rev().find(|h| x >= h.1[0] && x < h.1[0] + h.1[2] && y >= h.1[1] && y < h.1[1] + h.1[3]).map(|h| h.0) }
    /// The mouse on the picture, 0..1.
    fn on_picture(&self) -> (f32, f32) { let f = &self.plan.frame; ((self.at.0 - (self.view[0] + M) * self.s - f.x) / f.w, (self.at.1 - (self.view[1] + M) * self.s - f.y) / f.h) }
    fn drag(&mut self) {
        let Some(h) = self.hold else { return };
        let g = self.st.scene.go();
        match h {
            Hold::Slide(d) => {
                let Some(b) = self.hits.iter().find(|b| b.0 == Act::Slide(d)).map(|b| b.1) else { return };
                let v = ((self.at.0 / self.s - M - b[0] - 9.0) / (b[2] - 18.0)).clamp(0.0, 1.0);
                let (lo, hi) = self.span(d);
                self.set(d, lo + (hi - lo) * if self.he { 1.0 - v } else { v });
            }
            Hold::Clock(dx, dy) => {
                let (x, y) = self.on_picture();
                let mut x = (x + dx).clamp(g.x.0, g.x.1);
                // The middle of the picture holds on a little.
                if (x - 0.5).abs() < 0.008 && g.x.0 < 0.5 && g.x.1 > 0.5 { x = 0.5 }
                let p = self.place();
                self.put((x, y + dy, p.2));
            }
            Hold::Moon(dx, dy) => { let (x, y) = self.on_picture(); (self.st.look.mx, self.st.look.my) = ((x + dx).clamp(g.mx.0, g.mx.1), (y + dy).clamp(g.my.0, g.my.1)); self.moved(true) }
        }
    }
    fn act(&mut self, a: Act) -> Option<Ask> {
        let s = self.st.scene;
        match a {
            Act::Close => return Some(Ask::Close),
            Act::Studio => return Some(Ask::Studio),
            Act::Tab(c) => { self.clock = c; self.dirty = true }
            Act::Strip(by) => { self.goal = (self.goal + by).clamp(0.0, strip() - VW); self.dirty = true }
            Act::Slide(_) | Act::View => {}
            Act::Undo => if let Some(p) = self.past.pop() { self.go(p) },
            // A press on the one that is open shows it on the desktop, or tries again to fetch it.
            Act::Open(i) => if SCENES[i].id == s.id { if self.failed { self.turn(true) } else { self.changed = self.raw.is_some() } } else {
                self.mark();
                let (look, doc) = picture::read(&SCENES[i], &self.st.doc);
                self.go(State { scene: &SCENES[i], look, doc })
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
                    Act::Font(next) => {
                        let (all, before) = (clocks(), self.ratio());
                        let p = self.place();
                        if let Some(e) = self.st.doc.els.iter_mut().find(|e| e.kind == Kind::Clock) {
                            let i = all.iter().position(|i| FACES[*i].id == e.font).unwrap_or(0);
                            e.font = FACES[all[(i + if next { 1 } else { all.len() - 1 }) % all.len()]].id;
                        }
                        // As high as before, so it hides as much as before.
                        let k = self.ratio() / before;
                        self.put((p.0, p.1, p.2 * k));
                        return None;
                    }
                    Act::Ink(c) => { for e in &mut self.st.doc.els { if e.kind != Kind::Text { e.color = c } } self.moved(false); return None }
                    Act::Date => { for e in &mut self.st.doc.els { if e.kind == Kind::Date { e.on ^= true } } let p = self.place(); self.put(p); return None }
                    _ => {}
                }
                self.moved(true);
            }
        }
        None
    }
    /// Takes in what happened and draws if needed. Returns what the app should do, and in how many seconds it wants to be asked again.
    pub fn run(&mut self) -> Result<(Option<Ask>, f64)> {
        let mut ask = None;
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
                    match self.down {
                        Some(Act::Slide(d)) if self.raw.is_some() => { self.mark(); self.hold = Some(Hold::Slide(d)); self.drag() }
                        Some(Act::View) if self.raw.is_some() => {
                            self.mark();
                            let ((x, y), l) = (self.on_picture(), &self.st.look);
                            // The moon when it is under the hand, otherwise the clock, wherever the hand is.
                            let moon = l.moon && self.st.scene.has_moon(l) && ((x - l.mx) * 16.0 / 9.0).hypot(y - l.my) < l.mr * 1.15;
                            let p = self.place();
                            self.hold = Some(if moon { Hold::Moon(l.mx - x, l.my - y) } else { Hold::Clock(p.0 - x, p.1 - y) });
                        }
                        None => unsafe { let _ = ReleaseCapture(); SendMessageW(self.c.hwnd, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), None); },
                        _ => {}
                    }
                }
                In::Up => {
                    if self.hold.take().is_some() {
                        // A press that moved nothing is nothing to undo.
                        if self.past.last() == Some(&self.st) { self.past.pop(); }
                        self.bake |= self.rough;
                        self.write = true;
                        self.down = None;
                    } else if let Some(d) = self.down.take() && self.hover == Some(d) && (self.raw.is_some() || matches!(d, Act::Close | Act::Open(_) | Act::Strip(_) | Act::Tab(_) | Act::Undo)) { ask = ask.or(self.act(d)) }
                    self.dirty = true;
                }
                In::Wheel(n) => { self.goal = (self.goal - n * (TW + 10.0)).clamp(0.0, strip() - VW); self.dirty = true }
                In::Key(k) => {
                    let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
                    match VIRTUAL_KEY(k) {
                        VK_ESCAPE => ask = Some(Ask::Close),
                        VK_Z if ctrl => { self.act(Act::Undo); }
                        k @ (VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) if self.raw.is_some() => {
                            self.mark();
                            let (g, p) = (self.st.scene.go(), self.place());
                            let (dx, dy) = match k { VK_LEFT => (-1.0, 0.0), VK_RIGHT => (1.0, 0.0), VK_UP => (0.0, -1.0), _ => (0.0, 1.0) };
                            self.put(((p.0 + dx * 0.004).clamp(g.x.0, g.x.1), p.1 + dy * 0.004, p.2));
                        }
                        _ => {}
                    }
                }
                In::Close => ask = Some(Ask::Close),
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
                    self.changed |= self.fresh;
                    (self.was, self.turned) = (self.shot.take(), self.now());
                }
                e => {
                    crate::app::log(&format!("background {}: {}", self.st.scene.id, match e { Ok(Err(e)) => e, _ => "stopped".into() }));
                    (self.load, self.failed, self.dirty) = (None, true, true);
                }
            }
        }
        if self.raw.is_some() && (self.bake || self.write) { self.draw()? }
        if self.dirty || self.busy { self.paint()? }
        Ok((ask, if self.busy { 0.0 } else if self.load.is_some() || self.hold.is_some() { 0.02 } else { 0.5 }))
    }

    /// Draws the live picture again: all of it, or only the letters on it.
    fn draw(&mut self) -> Result<()> {
        let (s, look, Some(raw)) = (self.st.scene, self.st.look, &self.raw) else { return Ok(()) };
        let ((l, t, w, h), full, x) = (self.cut.window(), self.cut.full(), self.place().0);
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
        self.plan.write(&mut self.out, &self.over)?;
        match &self.shot {
            Some(b) => unsafe { b.CopyFromMemory(None, self.out.as_ptr().cast(), w as u32 * 4)? },
            None => { let p = Pixels { w: w as u32, h: h as u32, data: std::mem::take(&mut self.out) }; self.shot = Some(self.g.bitmap(&p)?); self.out = p.data }
        }
        (self.bake, self.write, self.dirty) = (false, false, true);
        Ok(())
    }

    /// What can be changed here, from top to bottom. Nothing else is ever offered.
    fn rows(&self) -> Vec<Row> {
        let (s, l, g) = (self.st.scene, &self.st.look, self.st.scene.go());
        let mut out = vec![];
        let dial = |name, d: Dial| { let (lo, hi) = self.span(d); Row::Dial(name, d, ((self.get(d) - lo) / (hi - lo).max(1e-6)).clamp(0.0, 1.0)) };
        if self.clock {
            out.push(dial(self.t("גודל", "Size"), Dial::Size));
            out.push(dial(self.t("כמה הוא שקוע", "How far it sinks"), Dial::Sunk));
            let f = face(self.clock_el().map_or("", |e| e.font));
            out.push(Row::Font(self.t(f.he, f.en)));
            let now = self.clock_el().map_or(0, |e| e.color);
            let mut c = vec![s.ink(l.sky)];
            for i in crate::studio::COLORS { if !c.contains(&i) { c.push(i) } }
            c.truncate(7);
            out.push(Row::Inks(c.into_iter().map(|c| (c, c == now)).collect()));
            out.push(Row::Switch(self.t("תאריך מעל השעון", "Date above the clock"), Act::Date, self.st.doc.els.iter().any(|e| e.kind == Kind::Date && e.on)));
            out.push(Row::Button(self.t("עריכה חופשית על כל המסך", "Edit freely on the whole screen"), Act::Studio));
            out.push(Row::Note(self.t("הזזה לכל מקום, טקסט משלך וגדלים. גם Ctrl+Alt+E", "Move anywhere, your own text, sizes. Also Ctrl+Alt+E")));
            return out;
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
        out
    }
    /// The area the thing in the hand may be moved in, on the picture in the window.
    fn area(&self) -> Option<[f32; 4]> {
        let (g, f, k) = (self.st.scene.go(), &self.plan.frame, 1.0 / self.s);
        let (x, y, w, h) = match self.hold? {
            Hold::Moon(..) => { let r = self.st.look.mr; (g.mx, g.my, r * 2.0 * 9.0 / 16.0, r * 2.0) }
            Hold::Clock(..) => { let b = self.plan.bounds(self.clock_el()?); (g.x, self.span(Dial::Sunk), b.w() / f.w, b.h() / f.h) }
            Hold::Slide(_) => return None,
        };
        let at = |v: f32, o: f32, n: f32| (o + v * n) * k;
        let [vx, vy, vw, vh] = self.view;
        let (l, t) = ((vx + at(x.0 - w / 2.0, f.x, f.w)).max(vx + 3.0), (vy + at(y.0 - h / 2.0, f.y, f.h)).max(vy + 3.0));
        let (r, b) = ((vx + at(x.1 + w / 2.0, f.x, f.w)).min(vx + vw - 3.0), (vy + at(y.1 + h / 2.0, f.y, f.h)).min(vy + vh - 3.0));
        Some([l, t, r - l, b - t])
    }

    fn paint(&mut self) -> Result<()> {
        let t = self.now();
        let dt = (t - self.last).min(0.05) as f32;
        self.last = t;
        self.busy = t < 0.5 || t - self.turned < 0.35 || self.load.is_some();
        let k = 1.0 - (-dt / 0.060).exp();
        self.scroll += (self.goal - self.scroll) * k;
        if (self.goal - self.scroll).abs() < 0.4 { self.scroll = self.goal } else { self.busy = true }
        let (rows, area, he, view, scroll, cur) = (self.rows(), self.area(), self.he, self.view, self.scroll, self.st.scene);
        let (title, undo, tab, shown) = (self.t(cur.he, cur.en), !self.past.is_empty(), self.clock, self.shown);
        let wait = if self.failed { Some(self.t("הרקע לא ירד. לבדוק את האינטרנט וללחוץ כאן", "It did not arrive. Check the internet and press here")) } else if self.load.as_ref().is_some_and(|l| t - l.1 > 0.35) { Some(if picture::have(cur) { self.t("טוען", "Loading") } else { self.t("מוריד", "Downloading") }) } else { None };
        let mut p = Pad { he, l: 0.0, r: 0.0, y: 0.0, hover: self.hover, down: self.down, hits: vec![], knobs: std::mem::take(&mut self.knobs), k, first: self.first, busy: false };
        let (s, word, shot, was, small, dots, turned) = (self.s, &self.word, &self.shot, &self.was, &self.small, &self.dots, self.turned);
        self.c.show(&mut self.g, |g| {
            let a = SOFT.at(progress(t, 0.0, 0.0, 0.4));
            g.set(scale_at(0.97 + 0.03 * a, W / 2.0, H / 2.0) * shift(M, M) * scale_at(s, 0.0, 0.0));
            let a = a.min(1.0);
            g.alpha = a;
            sheet(g, W, H, 34.0, (if he { W - 170.0 } else { 170.0 }, 150.0));
            // The first line: whose background this is, and whether the desktop shows it.
            let (left, panel) = if he { (W - PAD - VW, PAD) } else { (PAD, W - PAD - PW) };
            let (from, to) = if he { (At::Right, At::Left) } else { (At::Left, At::Right) };
            g.image(word, if he { W - PAD - 100.0 } else { PAD + 4.0 }, 24.0, 96.0, 96.0 * 28.8 / 124.0);
            g.text(title, if he { W - PAD - 120.0 } else { PAD + 124.0 }, 35.0, 21.0, 700, INK, from, 400.0);
            let (mark, words) = match shown { Shown::Yes => (GREEN, p.t("על שולחן העבודה", "On the desktop")), Shown::Soon => (SUN, p.t("עובר לשולחן העבודה", "On its way to the desktop")), Shown::No if wait.is_some() => (white(0.0), ""), Shown::No => (white(0.3), p.t("עוד לא על שולחן העבודה. כל שינוי שם אותו", "Not on the desktop yet. Any change puts it there")) };
            let x = if he { left + 4.0 } else { left + VW - 4.0 };
            let wide = g.text(words, x, 36.0, 13.0, 500, MUTE, to, 420.0);
            g.dot(if he { x + wide + 12.0 } else { x - wide - 12.0 }, 36.5, 3.5, mark);
            let x = if he { 18.0 } else { W - 50.0 };
            if p.hover == Some(Act::Close) { g.dot(x + 16.0, 34.0, 16.0, white(0.12)) }
            g.icon("x", x + 8.0, 26.0, 16.0, MUTE, false);
            p.hits.push((Act::Close, [x, 18.0, 32.0, 32.0]));

            // The picture.
            let [vx, vy, vw, vh] = view;
            g.tile(vx, vy, vw, vh, 20.0, hex(0x14161c, 1.0));
            let new = SOFT.at(progress(t, turned, 0.0, 0.28)).min(1.0);
            if let Some(b) = was && new < 1.0 { g.photo(b, vx, vy, vw, vh, 20.0) }
            g.alpha = a * new;
            if let Some(b) = shot { g.photo(b, vx, vy, vw, vh, 20.0) }
            g.alpha = a;
            g.frame(vx + 0.5, vy + 0.5, vw - 1.0, vh - 1.0, 19.5, 1.0, white(0.07));
            p.hits.push((Act::View, view));
            if let Some([x, y, w, h]) = area { g.frame(x, y, w, h, 14.0, 3.0, [0.0, 0.0, 0.0, 0.18]); g.frame(x, y, w, h, 14.0, 1.4, white(0.75)) }
            if let Some(m) = wait {
                let w = g.width(m, 14.0, 600) + 36.0;
                let (cx, cy) = (vx + vw / 2.0, vy + vh - 40.0);
                g.bar(cx - w / 2.0, cy - 19.0, w, 38.0, 19.0, [0.03, 0.035, 0.045, 0.82]);
                g.text(m, cx, cy, 14.0, 600, INK, At::Mid, vw - 40.0);
                if let Some(i) = SCENES.iter().position(|o| o.id == cur.id) { p.hits.push((Act::Open(i), [cx - w / 2.0, cy - 19.0, w, 38.0])) }
            }

            // All of them.
            g.clip(left - 4.0, STRIP - 6.0, VW + 8.0, TH + 14.0, |g| for (i, o) in SCENES.iter().enumerate() {
                let x = if he { left + VW - slot(i) + scroll - TW } else { left + slot(i) - scroll };
                if x > left + VW || x + TW < left { continue }
                let (act, on) = (Act::Open(i), o.id == cur.id);
                let over = p.hover == Some(act);
                match &small[i] { Some(b) => g.photo(b, x, STRIP, TW, TH, 13.0), None => g.tile(x, STRIP, TW, TH, 13.0, white(0.08)) }
                if over && !on { g.frame(x + 1.0, STRIP + 1.0, TW - 2.0, TH - 2.0, 12.0, 2.0, white(0.55)) }
                if over || on {
                    let n = p.t(o.he, o.en);
                    let w = g.width(n, 11.5, 600).min(TW - 26.0) + 16.0;
                    g.bar(x + (TW - w) / 2.0, STRIP + TH - 25.0, w, 19.0, 9.5, [0.03, 0.035, 0.045, 0.78]);
                    g.text(n, x + TW / 2.0, STRIP + TH - 15.5, 11.5, 600, INK, At::Mid, TW - 24.0);
                }
                let v = p.knob(act, on);
                if v > 0.01 { g.frame(x + 1.0, STRIP + 1.0, TW - 2.0, TH - 2.0, 12.0, 2.5, fade(SUN, v)) }
                let (l, r) = (x.max(left), (x + TW).min(left + VW));
                p.hits.push((act, [l, STRIP, r - l, TH]));
            });
            for (start, there) in [(true, scroll > 4.0), (false, scroll < strip() - VW - 4.0)] {
                if !there { continue }
                let right = start == he;
                let (cx, cy, act) = (if right { left + VW - 20.0 } else { left + 20.0 }, STRIP + TH / 2.0, Act::Strip(if start { -VW * 0.72 } else { VW * 0.72 }));
                g.dot(cx, cy, 16.0, [0.03, 0.035, 0.045, if p.hover == Some(act) { 0.95 } else { 0.72 }]);
                chevron(g, cx, cy, right, INK);
                p.hits.push((act, [cx - 18.0, cy - 18.0, 36.0, 36.0]));
            }

            // The controls.
            g.tile(panel, TOP, PW, H - TOP - PAD, 24.0, white(0.05));
            (p.l, p.r, p.y) = (panel + 16.0, panel + PW - 16.0, TOP + 14.0);
            p.pick(g, 34.0, &[(p.t("רקע", "Background"), Act::Tab(false), !tab), (p.t("שעון", "Clock"), Act::Tab(true), tab)]);
            p.y += 10.0;
            // Nothing to change until it is here.
            if wait.is_some() { g.alpha = a * 0.35 }
            for r in &rows { p.row(g, r, dots) }
            g.alpha = a;
            p.y = H - PAD - 12.0 - 38.0;
            let (x0, gap) = (p.l, 8.0);
            let names = [(p.t("הפתע אותי", "Surprise me"), Act::Luck, true, true), (p.t("בטל", "Undo"), Act::Undo, false, undo), (p.t("חזרה למקור", "Original"), Act::Reset, false, true)];
            let ws = names.map(|n| g.width(n.0, 13.0, 600));
            let spare = (p.r - p.l - 2.0 * gap - ws.iter().sum::<f32>()) / 3.0;
            let mut a = 0.0;
            for (n, w) in names.iter().zip(ws) {
                let w = w + spare;
                p.press(g, if he { p.r - a - w } else { x0 + a }, p.y, w, 38.0, n.0, n.1, n.2, n.3);
                a += w + gap;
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

/// One control, or a few that belong together.
enum Row { Dots(&'static str, &'static str), Switch(&'static str, Act, bool), Pick(&'static str, Vec<(&'static str, Act, bool)>), Dial(&'static str, Dial, f32), Button(&'static str, Act), Font(&'static str), Inks(Vec<(u32, bool)>), Note(&'static str) }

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
    fn press(&mut self, g: &Gfx, x: f32, y: f32, w: f32, h: f32, name: &str, act: Act, strong: bool, can: bool) {
        let over = can && self.hover == Some(act);
        let d = if over && self.down == Some(act) { 1.0 } else { 0.0 };
        let c = if strong { if over { hex(0xffb088, 1.0) } else { SUN } } else { white(if !can { 0.05 } else if over { 0.19 } else { 0.11 }) };
        g.bar(x + d, y + d, w - 2.0 * d, h - 2.0 * d, 14.0, c);
        g.text(name, x + w / 2.0, y + h / 2.0, 13.0, 600, if strong { DARK } else if can { INK } else { white(0.3) }, At::Mid, w);
        if can { self.hits.push((act, [x, y, w, h])) }
    }
    fn row(&mut self, g: &mut Gfx, r: &Row, dots: &[(&'static str, ID2D1Bitmap1)]) {
        match r {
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
                    let x = self.x(i as f32 * 48.0 + 2.0, 34.0);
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
            Row::Button(name, act) => { self.press(g, self.l, self.y + 2.0, self.r - self.l, 36.0, name, *act, false, true); self.y += 44.0 }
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
                    let x = self.x(i as f32 * 39.5 + 3.0, 30.0) + 15.0;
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
    if id == "own" { return g.dev.pics.decode(picture::small(s.id), 86).ok().map(|p| { let (x0, y0) = ((p.w - 48.min(p.w)) / 2, 0); let data = (0..N * N).flat_map(|i| { let k = (((y0 + i / N).min(p.h - 1) * p.w + (x0 + i % N).min(p.w - 1)) * 4) as usize; [p.data[k], p.data[k + 1], p.data[k + 2], 255] }).collect(); Pixels { w: N, h: N, data } }) }
    let k = sky(id);
    let of: Vec<Rgba> = if s.paint == Paint::Silk { vec![hex(k.p[2], 1.0), hex(k.p[0], 1.0), hex(k.p[1], 1.0)] } else { k.c.iter().map(|c| hex(*c, 1.0)).collect() };
    let data = (0..N * N).flat_map(|i| {
        let v = if s.paint == Paint::Silk { (i % N + i / N) as f32 / (2 * N) as f32 } else { (i / N) as f32 / N as f32 } * 1.999;
        let (a, b, f) = (of[v as usize], of[v as usize + 1], v.fract());
        [2, 1, 0].map(|c| ((a[c] + (b[c] - a[c]) * f) * 255.0) as u8).into_iter().chain([255])
    }).collect();
    Some(Pixels { w: N, h: N, data })
}
