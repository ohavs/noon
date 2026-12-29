//! The background editor, as large as the screen: the picture with everything on it to take hold of, all backgrounds under it, and beside it the controls of the background and those of the letters.
//! It draws at the size of the window only, and everything goes with the window. The desktop changes only when the user saves, and then the settings come back.
use crate::desk::Plan;
use crate::gfx::*;
use crate::own::{self, Step, Take};
use crate::picture::{self, Cut, Raw};
use crate::prefs::{full, on_windows, plus, question};
use crate::win::{self, Canvas};
use noon::dates::Date;
use noon::editor::{Editor, Grip, Spot, from_size, pin, to_size};
use noon::grid::{self, PAD, Room, TOP};
use noon::layout::{Desk, Element, FACES, Kind, face};
use noon::motion::{SOFT, progress};
use noon::scene::{self, Bake, Look, NEW, Paint, SCENES, Scene, Sheet, WINDOWS, sky};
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
enum In { Move(f32, f32), Leave, Down(f32, f32), Up, Wheel(f32), /// With Ctrl, with Shift: as they were when it was pressed.
    Key(u16, bool, bool), Char(u16), Close, Paint }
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
            WM_KEYDOWN => note(In::Key(wp.0 as u16, GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0)),
            WM_CHAR => note(In::Char(wp.0 as u16)),
            WM_CLOSE => note(In::Close),
            WM_SETFOCUS | WM_KILLFOCUS | WM_DISPLAYCHANGE => note(In::Paint),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
    }
    LRESULT(0)
}

const DARK: Rgba = hex(0x0c0d11, 1.0);
const SUN: Rgba = hex(0xff9a62, 1.0);
const GREEN: Rgba = hex(0x5fd08a, 1.0);
const COLORS: [u32; 6] = [0xffffff, 0xfff1d6, 0xffc9a3, 0xff9a62, 0x9fc4ff, 0x10151d];
/// How many texts of the user's own there may be, and how long each.
const TEXTS: usize = 8;
const LONG: usize = 60;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Dial { Hour, Near, Size, Sunk, Haze, A, B, D, Moon, Stars, Warm, Light }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Act { Back, Save, /// Into the user's own list.
    Keep, Yes, No, Stay, Luck, Undo, Reset, Sky(&'static str), Moon, Depth(u8), Slide(Dial), Seed, Ride, Present, Lit, Open(usize), Bar, View,
    /// The clock inside the wallpaper of Windows; a picture of the user's own, and away with it.
    Into, New, Drop,
    /// The letters: which of them, another text, its words, away with it; then what belongs to the chosen one.
    Pick(u32), Add, Field, Remove, Face(usize), Ink(u32), Front(bool), Date, Format(u8), Follow }
impl Act {
    /// What can be done before the background itself is here.
    fn early(self) -> bool { matches!(self, Self::Back | Self::Yes | Self::No | Self::Stay | Self::New | Self::Drop | Self::Open(_) | Self::Undo) }
}
/// What is being held with the mouse. The two numbers: from the mouse to the middle of the moon, and from the top of the mark to the mouse.
#[derive(Clone, Copy, PartialEq)]
enum Hold { Slide(Dial), Letters, Moon(f32, f32), Bar(f32) }
/// What lies under the mouse on the picture.
#[derive(Clone, Copy, PartialEq)]
enum Thing { Letters(u32, Grip), Moon }
/// What the app is asked for: to put what is seen here on the desktop, to put it into the user's list, to go back to the settings, to look what is near and what is far in Windows' wallpaper, and to take one of the user's own pictures away.
#[derive(Clone, Copy, PartialEq)]
pub enum Ask { Save, Keep, Back, Deepen, Drop(&'static Scene) }
/// What the window asks in its middle.
#[derive(Clone, Copy, PartialEq)]
enum Card { Leave, New, Drop(&'static Scene) }
/// Whether the desktop shows what the window shows.
#[derive(Clone, Copy, PartialEq)]
pub enum Shown { Yes, Soon, No }

/// One background and everything the user did to it.
#[derive(Clone, PartialEq)]
pub struct State { pub scene: &'static Scene, pub look: Look, pub doc: Desk }

/// Everything there is to choose from: what Windows shows (`first`: as it is, or with the clock in it), the place for a new picture, the user's own, and ours.
/// The wallpaper of Windows with the clock in it is not one more picture.
/// `kept`: with the user's list among them, before everything else.
pub fn list(first: &'static Scene, kept: bool) -> Vec<&'static Scene> {
    let deep = own::followed().map(|f| f.0.id);
    [first, &NEW].into_iter().chain(if kept { scene::kept() } else { vec![] }).chain(scene::mine().into_iter().filter(|s| s.id != first.id && Some(s.id) != deep)).chain(SCENES).collect()
}
/// Where everything stands in the window, and where the window is.
fn room(he: bool, h: HWND, screen: (f32, f32), n: usize) -> (Room, RECT) {
    let (at, dpi) = (win::room(h), unsafe { GetDpiForSystem() } as f32 / 96.0);
    let r = grid::room(((at.right - at.left) as f32, (at.bottom - at.top) as f32), dpi, screen.1 / screen.0, n);
    (if he { r.mirror() } else { r }, at)
}
fn clock(d: &Desk) -> Option<&Element> { d.els.iter().find(|e| e.kind == Kind::Clock) }

pub struct Easel {
    c: Canvas, g: Gfx, he: bool, t0: Instant, last: f64, room: Room, screen: (f32, f32), unit: f32,
    st: State, past: Vec<State>, plan: Plan, cut: Cut, raw: Option<Raw>, half: Vec<u8>, load: Option<(Receiver<std::result::Result<Raw, String>>, f64)>, failed: bool,
    /// Every background looked at, the way it is kept; those changed and left aside; and the one that was here at the start or was saved last.
    seen: Vec<State>, aside: Vec<State>, kept: &'static str, asks: Vec<Ask>, asking: Option<Card>,
    /// The wallpaper of Windows with the clock in it, once there is one; how far it is while it is being made for this window. A new picture on its way here, whether the window was opened only for one, and what there is to say about it, until when.
    deep: Option<&'static Scene>, step: Option<Step>, way: Option<(Receiver<Step>, Step)>, errand: bool, news: Option<(&'static str, f64, bool)>, /// What is being put into the user's list, as it was then.
    keeping: Option<State>,
    /// A front that is being cut finely, and whether the one that is seen is only about right.
    cutting: Option<Receiver<(f32, Sheet, Sheet)>>, coarse: bool,
    /// White letters get the colour of the picture.
    pub dye: bool,
    /// For the background that goes through the day: the hour that is looked at, if not the present one, and whether it goes on by itself. Then what time it really is.
    hour: Option<f32>, ride: bool, real: ((u16, u16), Date),
    all: Vec<u8>, over: Vec<u8>, out: Vec<u8>, shot: Option<ID2D1Bitmap1>, was: Option<ID2D1Bitmap1>, turned: f64, begun: f64,
    hits: Vec<(Act, [f32; 4])>, hover: Option<Act>, down: Option<Act>, hold: Option<Hold>, at: (f32, f32), knobs: Vec<(Act, f32)>, view: [f32; 4], pressed: Option<(Instant, f32, f32)>,
    /// The letters on the picture: which is chosen, where each is now, what is under the mouse, whether words are being written and whether the first one written replaces them all, and whether anything was moved yet.
    ed: Editor, spots: Vec<Spot>, under: Option<Thing>, typing: bool, fresh: bool, moved: bool,
    list: Vec<&'static Scene>, small: Vec<Option<ID2D1Bitmap1>>, smalls: Option<picture::Smalls>, soon: Vec<&'static str>, dots: Vec<(&'static str, ID2D1Bitmap1)>, faces: Vec<(usize, IDWriteTextLayout, [f32; 4])>, faces_of: (Kind, usize, i32, i32), scroll: f32, goal: f32,
    /// The background has to be drawn again; only the letters; drawn small for speed; how long the last full one took.
    bake: bool, write: bool, rough: bool, took: f32, busy: bool, dirty: bool, first: bool, shown: Shown, seed: u32, came: bool,
}

impl Easel {
    pub fn open(he: bool, plain: bool, st: State, deep: Option<&'static Scene>, screen: (f32, f32), unit: f32, time: (u16, u16), date: Date) -> Result<Self> {
        unsafe {
            let g = Gfx::new(Device::new(Need::All)?, he)?;
            let inst = HINSTANCE(GetModuleHandleW(None)?.0);
            let icon = LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default();
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: icon, lpszClassName: w!("NoonBackgrounds"), ..Default::default() });
            let list = list(if deep.is_some_and(|d| d.id == st.scene.id) { st.scene } else { &WINDOWS }, true);
            let (room, r) = room(he, HWND::default(), screen, list.len());
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let c = Canvas::new(&g, w as u32, h as u32, plain, |ex| CreateWindowExW(ex | WS_EX_APPWINDOW, w!("NoonBackgrounds"), w!("Noon"), WS_POPUP, r.left, r.top, w, h, None, None, Some(inst), None))?;
            let frame = Cut::frame(st.scene, (16.0, 9.0));
            let plan = Plan { ty: g.dev.ty.clone(), doc: st.doc.clone(), frame, summit: 0.4, he, unit, time, date, tone: ([1.0; 3], 1.0), home: Desk::default(), tint: None };
            IN.with(|v| v.borrow_mut().clear());
            let ed = Editor::of(clock(&st.doc).map_or(0, |e| e.id));
            let mut e = Self {
                c, g, he, t0: Instant::now(), last: 0.0, room, screen, unit, seen: vec![st.clone()], aside: vec![], kept: st.scene.id, asks: vec![], asking: None, deep, step: None, way: None, errand: false, news: None, keeping: None, cutting: None, coarse: false, dye: false, hour: None, ride: false, real: (time, date), st, past: vec![], plan, cut: Cut::of(&frame), raw: None, half: vec![], load: None, failed: false,
                all: vec![], over: vec![], out: vec![], shot: None, was: None, turned: -1.0, begun: 0.0, hits: vec![], hover: None, down: None, hold: None, at: (-1.0, -1.0), knobs: vec![], view: [0.0; 4], pressed: None,
                ed, spots: vec![], under: None, typing: false, fresh: false, moved: false,
                list, small: vec![], smalls: None, soon: vec![], dots: vec![], faces: vec![], faces_of: (Kind::Clock, 0, 0, 0), scroll: 0.0, goal: 0.0, bake: false, write: false, rough: false, took: 0.0, busy: true, dirty: true, first: true, shown: Shown::Yes, seed: windows::Win32::System::SystemInformation::GetTickCount(), came: false,
            };
            e.settle()?;
            Ok(e)
        }
    }
    /// As large as the screen is now.
    pub fn fit(&mut self, screen: (f32, f32), unit: f32) -> Result<()> {
        (self.screen, self.unit) = (screen, unit);
        let (room, r) = room(self.he, self.c.hwnd, self.screen, self.list.len());
        self.c.fit(&self.g, r)?;
        self.room = room;
        (self.hold, self.down, self.hover, self.under, self.at) = (None, None, None, None, (-1.0, -1.0));
        self.ed.up();
        self.hits.clear();
        // What is seen stays, only larger or smaller, until it is drawn anew at its size.
        let shot = self.shot.take();
        self.settle()?;
        if shot.is_some() { self.shot = shot }
        self.was = None;
        (self.begun, self.dirty, self.busy) = (self.now(), true, true);
        Ok(())
    }
    /// Everything that depends on the size of the window.
    fn settle(&mut self) -> Result<()> {
        let (he, screen, s) = (self.he, self.screen, self.room.s);
        // The part of the background this very screen will show, on whole pixels.
        let [vx, vy, vw, vh] = self.room.view;
        let k = (vw / screen.0).min(vh / screen.1);
        let size = ((screen.0 * k * s).round(), (screen.1 * k * s).round());
        let on = |v: f32| (v * s).round() / s;
        self.view = [on(vx + (vw - size.0 / s) / 2.0), on(vy + (vh - size.1 / s) / 2.0), size.0 / s, size.1 / s];
        (self.plan.frame.sw, self.plan.frame.sh, self.plan.unit, self.plan.he) = (size.0, size.1, self.unit * size.0 / screen.0, he);
        let n = (size.0 * size.1) as usize * 4;
        (self.all, self.over, self.out) = (vec![0; n], vec![0; n], vec![0; n]);
        self.small = self.list.iter().map(|_| None).collect();
        (self.smalls, self.soon) = (None, vec![]);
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
    /// Back to the settings, but not with work that is not saved: then it asks.
    pub fn leave(&mut self) {
        if !self.open_end() { return self.asks.push(Ask::Back) }
        self.card(Card::Leave);
    }
    fn card(&mut self, c: Card) {
        (self.asking, self.typing, self.hold, self.down, self.dirty) = (Some(c), false, None, None, true);
        self.ed.up();
        self.knobs.retain(|k| k.0 != Act::Stay);
        self.knobs.push((Act::Stay, 0.0));
    }
    /// From the settings: a new picture, and nothing else.
    pub fn fresh(&mut self) { self.errand = true; self.act(Act::New) }
    /// Asks which picture to take.
    fn choose(&mut self) { (self.way, self.news, self.dirty) = (Some((own::add(Take::Ask), Step::Choosing)), None, true) }
    /// No picture came. Who came only for one goes back.
    fn nothing(&mut self) { if std::mem::take(&mut self.errand) { self.leave() } }
    /// True once after a background has arrived.
    pub fn came(&mut self) -> bool { std::mem::take(&mut self.came) }
    pub fn tell(&mut self, s: Shown) { if self.shown != s { (self.shown, self.dirty) = (s, true) } }
    pub fn time(&mut self, t: (u16, u16), d: Date) { self.real = (t, d); if self.hour.is_none() && (self.plan.time != t || self.plan.date != d) { (self.plan.time, self.plan.date, self.write) = (t, d, true) } }
    /// The hour that is looked at, and the light then.
    fn moment(&self) -> f32 { self.hour.unwrap_or(self.real.0.0 as f32 + self.real.0.1 as f32 / 60.0) }
    fn look(&self) -> Look { let l = self.st.look; if self.st.scene.hours() { Look { day: crate::day::light(self.he, self.hour), ..l } } else { l } }
    fn at(&mut self, hour: Option<f32>) {
        self.hour = hour;
        self.plan.time = hour.map_or(self.real.0, |h| ((h as u16).min(23), (h.fract() * 60.0) as u16));
        let day = self.look().day;
        if let Some(r) = &mut self.raw { r.light(day) }
        self.halve();
        self.moved(true);
    }
    /// The picture at half its size, for while something moves.
    fn halve(&mut self) {
        let (w, h) = (self.cut.size.0 as usize, self.cut.size.1 as usize);
        let Some(r) = &mut self.raw else { return };
        self.half = if r.photo.is_some() { let p = Sheet { w, h, n: 4, data: std::mem::take(&mut r.pic) }; let half = p.small(w / 2, h / 2).data; r.pic = p.data; half } else { vec![0; (w / 2) * (h / 2) * 4] };
    }
    fn now(&self) -> f64 { self.t0.elapsed().as_secs_f64() }
    fn t<'a>(&self, he: &'a str, en: &'a str) -> &'a str { if self.he { he } else { en } }

    /// Another background: its small picture right away, the real one as soon as it is here.
    fn turn(&mut self) {
        let s = self.st.scene;
        let size = (self.plan.frame.sw, self.plan.frame.sh);
        self.plan.frame = Cut::frame(s, size);
        (self.cut, self.raw, self.half, self.failed) = (Cut::of(&self.plan.frame), None, vec![], false);
        (self.cutting, self.coarse) = (None, false);
        self.was = self.shot.take();
        self.shot = picture::thumb(&self.g.dev.pics, s, 320).and_then(|p| self.g.bitmap(&p).ok());
        self.turned = self.now();
        (self.plan.doc, self.plan.home) = (self.st.doc.clone(), s.desk());
        (self.hour, self.ride, self.plan.time, self.plan.date) = (None, false, self.real.0, self.real.1);
        self.load = Some((picture::load(s, self.look(), self.cut), self.turned));
        self.dots = s.skies.iter().filter_map(|k| Some((*k, self.g.bitmap(&dot(s, k, &self.g)?).ok()?))).collect();
        self.goal = self.aim(false);
        (self.spots, self.under, self.typing) = (vec![], None, false);
        self.ed.up();
        if self.el().is_none() { self.ed.sel = clock(&self.st.doc).map_or(0, |e| e.id) }
        (self.busy, self.dirty) = (true, true);
    }
    /// Which of the small pictures is the chosen one.
    fn chosen(&self) -> usize { self.list.iter().position(|o| o.id == self.st.scene.id).unwrap_or(0) }
    fn limit(&self) -> f32 { self.room.limit(self.list.len()) }
    /// How far to move the small pictures so that the chosen one is seen. `middle`: even when it is seen already.
    fn aim(&self, middle: bool) -> f32 {
        let (r, i) = (&self.room, self.chosen());
        let y = r.place(self.he, i, self.goal).1;
        if !middle && y >= r.wall[1] - 1.0 && y + r.tile.1 <= r.wall[1] + r.wall[3] + 1.0 { self.goal } else { r.onto(i, self.list.len()) }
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
            // The wallpaper of Windows has one place in the list, with the clock in it or without.
            if self.of_windows() && self.list[0].id != self.st.scene.id { (self.list[0], self.small[0]) = (self.st.scene, None) }
            self.turn();
        } else { self.st = to; if self.el().is_none() { self.ed.sel = clock(&self.st.doc).map_or(0, |e| e.id) } self.moved(true) }
    }
    fn of_windows(&self) -> bool { let id = self.st.scene.id; id == WINDOWS.id || self.deep.is_some_and(|d| d.id == id) }
    /// Another background the way it was left here, or the way it is kept.
    fn left(&mut self, s: &'static Scene) -> State {
        if let Some(a) = self.aside.iter().chain(&self.seen).find(|a| a.scene.id == s.id) { return a.clone() }
        let (look, doc) = picture::read(s, &self.st.doc);
        self.seen.push(State { scene: s, look, doc });
        self.seen[self.seen.len() - 1].clone()
    }
    /// After any change. `deep`: not only the letters.
    fn moved(&mut self, deep: bool) { self.bake |= deep; self.write = true; self.dirty = true; self.spots = self.here().spots() }
    fn clock_el(&self) -> Option<&Element> { clock(&self.st.doc) }
    /// The letters that are chosen now.
    fn el(&self) -> Option<&Element> { self.st.doc.get(self.ed.sel) }
    fn spot(&self) -> Option<Spot> { self.spots.iter().find(|s| s.id == self.ed.sel).copied() }
    /// How much smaller letters of the present face must be than those the limits were made for.
    fn ratio(&self) -> f32 {
        let tall = |id: &str| self.g.dev.ty.face(id, 0.0, "0", 100.0).map_or(1.0, |f| f.1[3].max(1.0));
        self.clock_el().map_or(1.0, |e| tall(self.st.scene.font) / tall(e.font))
    }
    /// Where the clock is: centre and size on the picture.
    fn place(&self) -> (f32, f32, f32) { self.clock_el().map_or(self.st.scene.clock(), |e| { let p = self.here().spot(e); pin(&self.plan.frame, p.0, p.1, p.2) }) }
    /// Puts the clock somewhere. A date that follows it keeps its place above.
    fn put(&mut self, p: (f32, f32, f32)) {
        let first = self.st.scene.moon_first(&self.st.look, self.place().0);
        if let Some(e) = self.st.doc.els.iter_mut().find(|e| e.kind == Kind::Clock) { e.at = Some(p) }
        let y = p.1.max(self.here().room());
        if let Some(e) = self.st.doc.els.iter_mut().find(|e| e.kind == Kind::Clock) { e.at = Some((p.0, y, p.2)) }
        self.moved(first != self.st.scene.moon_first(&self.st.look, p.0));
    }
    /// After the chosen letters were moved: for the clock there is more to it.
    fn after(&mut self) { match self.el() { Some(Element { kind: Kind::Clock, at: Some(p), .. }) => { let p = *p; self.put(p) } _ => self.moved(false) } }
    /// What stands where at this very moment.
    fn here(&self) -> Plan { let p = &self.plan; Plan { ty: p.ty.clone(), doc: self.st.doc.clone(), home: p.home.clone(), ..*p } }
    fn span(&self, d: Dial) -> (f32, f32) {
        let g = self.st.scene.go();
        match d { Dial::Hour => (0.0, 23.98), Dial::Near => g.near, Dial::Size | Dial::Stars => (0.0, 1.0), Dial::Sunk => (g.y.0.max(self.here().room()).min(g.y.1), g.y.1), Dial::Haze => g.haze, Dial::A => g.a, Dial::B => g.b, Dial::D => g.d, Dial::Moon => g.mr, Dial::Warm => g.warm, Dial::Light => g.light }
    }
    fn get(&self, d: Dial) -> f32 { let l = &self.st.look; match d { Dial::Hour => self.moment(), Dial::Near => l.near, Dial::Size => self.el().zip(self.spot()).map_or(0.0, |(e, s)| from_size(e.kind, s.px / self.plan.frame.h)), Dial::Sunk => self.place().1, Dial::Haze => l.haze, Dial::A => l.a, Dial::B => l.b, Dial::D => l.d, Dial::Moon => l.mr, Dial::Stars => l.stars, Dial::Warm => l.warm, Dial::Light => l.light } }
    fn set(&mut self, d: Dial, v: f32) {
        let l = &mut self.st.look;
        match d {
            Dial::Size => {
                let (Some(s), f, id) = (self.spot(), self.plan.frame, self.ed.sel) else { return };
                if let Some(e) = self.st.doc.get_mut(id) { e.at = Some(pin(&f, s.r.cx(), s.r.cy(), to_size(e.kind, v) * f.h)) }
                return self.after();
            }
            Dial::Sunk => { let p = self.place(); return self.put((p.0, v, p.2)) }
            Dial::Hour => { self.ride = false; return self.at(Some(v)) }
            Dial::Near => l.near = v, Dial::Haze => l.haze = v, Dial::A => l.a = v, Dial::B => l.b = v, Dial::D => l.d = v, Dial::Moon => l.mr = v, Dial::Stars => l.stars = v, Dial::Warm => l.warm = v, Dial::Light => l.light = v,
        }
        self.moved(true);
    }
    /// Letters that had the colour of the old sky get that of the new one. A colour the user chose stays.
    fn ink(&mut self, old: &str, new: &str) { let s = self.st.scene; for e in &mut self.st.doc.els { if e.color == s.ink(old) { e.color = s.ink(new) } } }


    // ---------- what the hand does ----------
    fn find(&self, x: f32, y: f32) -> Option<Act> { let (x, y) = (x / self.room.s, y / self.room.s); self.hits.iter().rev().find(|h| x >= h.1[0] && x < h.1[0] + h.1[2] && y >= h.1[1] && y < h.1[1] + h.1[3]).map(|h| h.0) }
    /// The mouse on the picture in the window, in its own points, and on the whole background, 0..1.
    fn in_view(&self) -> (f32, f32) { let s = self.room.s; (self.at.0 - self.view[0] * s, self.at.1 - self.view[1] * s) }
    fn on_picture(&self) -> (f32, f32) { let (f, (x, y)) = (&self.plan.frame, self.in_view()); ((x - f.x) / f.w, (y - f.y) / f.h) }
    fn look_under(&self) -> Option<Thing> {
        if self.raw.is_none() || self.hover != Some(Act::View) { return None }
        let ((x, y), (px, py), l) = (self.in_view(), self.on_picture(), &self.st.look);
        let it = self.ed.find(&self.spots, x, y, self.room.s);
        if let Some((id, Grip::Size)) = it { return Some(Thing::Letters(id, Grip::Size)) }
        // The moon comes before the clock, which is much larger, but not before small letters.
        let moon = l.moon && self.st.scene.has_moon(l) && ((px - l.mx) * 16.0 / 9.0).hypot(py - l.my) < l.mr * 1.15;
        if moon && it.is_none_or(|i| self.st.doc.get(i.0).is_some_and(|e| e.kind == Kind::Clock)) { return Some(Thing::Moon) }
        it.map(|i| Thing::Letters(i.0, i.1))
    }
    /// Looks what the mouse is over now. True when something else is.
    fn feel(&mut self) -> bool {
        let was = (self.hover, self.under);
        self.hover = if self.at.0 < 0.0 { None } else { self.find(self.at.0, self.at.1) };
        self.under = self.look_under();
        was != (self.hover, self.under)
    }
    fn drag(&mut self) {
        let Some(h) = self.hold else { return };
        let g = self.st.scene.go();
        match h {
            Hold::Slide(d) => {
                let Some(b) = self.hits.iter().find(|b| b.0 == Act::Slide(d)).map(|b| b.1) else { return };
                let v = ((self.at.0 / self.room.s - b[0] - 9.0) / (b[2] - 18.0)).clamp(0.0, 1.0);
                let (lo, hi) = self.span(d);
                // Whatever the language, the clock comes nearer to the right.
                self.set(d, lo + (hi - lo) * if self.he && !matches!(d, Dial::Near | Dial::Hour) { 1.0 - v } else { v });
            }
            Hold::Letters => {
                let ((x, y), free, was) = (self.in_view(), unsafe { GetKeyState(VK_MENU.0 as i32) } < 0, self.st.doc.clone());
                self.ed.drag(&mut self.st.doc, &self.plan.frame, x, y, free, self.room.s);
                if self.st.doc != was { self.moved = true; self.after() }
            }
            Hold::Bar(by) => { let (max, [_, y, _, h]) = (self.limit(), self.room.wall); self.goal = ((self.at.1 / self.room.s - y - by) / (h - bar(h, max)) * max).clamp(0.0, max); self.scroll = self.goal; self.dirty = true }
            Hold::Moon(dx, dy) => { let (x, y) = self.on_picture(); (self.st.look.mx, self.st.look.my) = ((x + dx).clamp(g.mx.0, g.mx.1), (y + dy).clamp(g.my.0, g.my.1)); self.moved = true; self.moved(true) }
        }
    }
    /// Letters that placed themselves keep their place while their words change.
    fn pin_now(&mut self) { if let Some(s) = self.spot() { let f = self.plan.frame; if let Some(e) = self.st.doc.get_mut(s.id) && e.at.is_none() { e.at = Some(pin(&f, s.r.cx(), s.r.cy(), s.px)) } } }
    fn act(&mut self, a: Act) {
        let (s, id) = (self.st.scene, self.ed.sel);
        match a {
            Act::Back => self.leave(),
            Act::Save => if self.can_save() { self.asks.extend([Ask::Save, Ask::Back]) },
            Act::Keep => if self.can_keep() { (self.keeping, self.news, self.dirty) = (Some(self.st.clone()), None, true); self.asks.push(Ask::Keep) },
            Act::Yes | Act::No | Act::Stay => if let Some(c) = self.asking.take() {
                self.dirty = true;
                match c {
                    Card::New => if a == Act::Yes { self.choose() } else { self.nothing() },
                    _ if a == Act::Stay => {}
                    Card::Leave => { if a == Act::Yes { self.asks.push(Ask::Save) } self.asks.push(Ask::Back) }
                    Card::Drop(s) => self.asks.push(Ask::Drop(s)),
                }
            },
            // The first time something large has to be fetched for it: not without asking.
            Act::New => if self.way.is_none() && self.asking.is_none() { if own::met() { self.choose() } else { self.card(Card::New) } },
            Act::Drop => self.card(Card::Drop(s)),
            Act::Into => if !s.is_windows() { self.mark(); let to = self.left(&WINDOWS); self.go(to) } else if let Some(d) = self.deep { self.mark(); let to = self.left(d); self.go(to) } else if self.step.is_none() { (self.step, self.news, self.dirty) = (Some(Step::Looking), None, true); self.asks.push(Ask::Deepen) },
            Act::Slide(_) | Act::View | Act::Bar => {}
            // Only looked at: nothing of the background changes.
            Act::Ride => { self.ride ^= true; (self.dirty, self.last) = (true, self.now()) }
            Act::Present => { self.ride = false; self.at(None) }
            Act::Undo => if let Some(p) = self.past.pop() { self.go(p) },
            Act::Pick(i) => { self.ed.sel = i; self.dirty = true }
            Act::Field => { (self.typing, self.dirty) = (true, true) }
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
                    Act::Reset => { self.st.look = s.look(); self.st.doc = picture::home(s, &self.st.doc); self.ed.sel = clock(&self.st.doc).map_or(0, |e| e.id) }
                    Act::Sky(k) => { *l = s.under(l, k); self.ink(old, k) }
                    Act::Moon => l.moon ^= true,
                    Act::Depth(d) => l.depth = d,
                    Act::Seed => l.seed = l.seed % 90 + 1,
                    Act::Lit => l.lit ^= true,
                    // From here on only the letters change.
                    _ => {
                        match a {
                            Act::Add => {
                                // Below what is already there, never on top of it.
                                let (f, n) = (self.plan.frame, self.st.doc.els.iter().filter(|e| e.kind == Kind::Text).count() as f32);
                                let new = self.st.doc.add_text(if self.he { "בוקר טוב" } else { "Good morning" });
                                if let Some(e) = self.st.doc.get_mut(new) { e.at = Some(pin(&f, f.sw / 2.0, f.sh * (0.62 + 0.07 * (n % 5.0)), f.sh * 0.042)) }
                                self.ed.sel = new;
                                (self.typing, self.fresh) = (true, true);
                            }
                            Act::Remove => { self.ed.remove(&mut self.st.doc); self.typing = false }
                            Act::Face(i) => if self.el().is_some_and(|e| e.kind == Kind::Clock) { return self.wear(i) } else if let Some(e) = self.st.doc.get_mut(id) { e.font = FACES[i].id },
                            // The date takes the colour of the clock it belongs to.
                            Act::Ink(c) => { let clock = self.el().is_some_and(|e| e.kind == Kind::Clock); for e in &mut self.st.doc.els { if e.id == id || clock && e.kind == Kind::Date && e.at.is_none() { e.color = c } } }
                            Act::Front(v) => if let Some(e) = self.st.doc.get_mut(id) { e.front = v },
                            Act::Format(n) => if let Some(e) = self.st.doc.get_mut(id) { e.format = n },
                            Act::Date => { for e in &mut self.st.doc.els { if e.kind == Kind::Date { e.on ^= true } } let p = self.place(); return self.put(p) }
                            Act::Follow => { if self.el().is_some_and(|e| e.at.is_none()) { self.pin_now() } else if let Some(e) = self.st.doc.get_mut(id) { e.at = None } let p = self.place(); return self.put(p) }
                            _ => {}
                        }
                        return self.moved(false);
                    }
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
    /// Gets the small pictures that are in sight.
    fn gather(&mut self) {
        let r = &self.room;
        for (i, s) in self.list.iter().enumerate().filter(|l| l.1.id != NEW.id) {
            let y = r.place(false, i, self.scroll).1;
            let far = r.tile.1 * 1.5;
            if y > r.wall[1] + r.wall[3] + far || y + r.tile.1 < r.wall[1] - far { self.small[i] = None }
            else if self.small[i].is_none() && !self.soon.contains(&s.id) && y < r.wall[1] + r.wall[3] && y + r.tile.1 > r.wall[1] { self.soon.push(s.id); self.smalls.get_or_insert_with(picture::Smalls::new).ask(s, r.tile.0 * r.s) }
        }
        // They are read aside, so the window is there at once and they come into it.
    }
    /// Takes in those that are there by now.
    fn come(&mut self) {
        for (id, p) in self.smalls.iter().flat_map(|s| s.got()) {
            // One that cannot be read is not asked for again.
            let Some(b) = p.and_then(|p| self.g.bitmap(&p).ok()) else { continue };
            self.soon.retain(|s| *s != id);
            if let Some(i) = self.list.iter().position(|s| s.id == id) { self.small[i] = Some(b); self.dirty = true }
        }
    }
    fn can_keep(&self) -> bool { self.raw.is_some() && self.keeping.is_none() && !self.st.scene.is_windows() }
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
                    if self.hold.is_some() { self.drag() } else { self.dirty |= self.feel() }
                    let c = match self.hold.is_some_and(|h| matches!(h, Hold::Letters | Hold::Moon(..))) { true => None, false => Some(match self.under { Some(Thing::Letters(_, Grip::Size)) => IDC_SIZENWSE, Some(_) => IDC_SIZEALL, None if self.hover == Some(Act::Field) => IDC_IBEAM, None => IDC_ARROW }) };
                    if let Some(c) = c { unsafe { if let Ok(c) = LoadCursorW(None, c) { SetCursor(Some(c)); } } }
                }
                In::Leave => if self.hold.is_none() { self.at = (-1.0, -1.0); self.dirty |= self.feel() },
                In::Down(x, y) => self.press(x, y),
                In::Up => {
                    if matches!(self.hold, Some(Hold::Bar(_))) { (self.hold, self.down) = (None, None) } else if self.hold.take().is_some() {
                        self.ed.up();
                        // A press that moved nothing is nothing to undo.
                        if self.past.last() == Some(&self.st) { self.past.pop(); }
                        self.bake |= self.rough;
                        self.write = true;
                        self.down = None;
                    } else if let Some(d) = self.down.take() && self.hover == Some(d) && (self.raw.is_some() || d.early()) { self.act(d) }
                    self.dirty = true;
                }
                In::Wheel(n) => if self.asking.is_none() { self.goal = (self.goal - n * (self.room.tile.1 + 10.0)).clamp(0.0, self.limit()); self.dirty = true }
                In::Char(c) => if self.typing && self.asking.is_none() && let Some(ch) = char::from_u32(c as u32) && !ch.is_control() {
                    let id = self.ed.sel;
                    if self.fresh || self.past.last().is_none_or(|p| p.doc.get(id).map(|e| &e.text) == self.el().map(|e| &e.text)) { self.mark() }
                    self.pin_now();
                    let fresh = std::mem::take(&mut self.fresh);
                    if let Some(e) = self.st.doc.get_mut(id) { if fresh { e.text.clear() } if e.text.chars().count() < LONG { e.text.push(ch) } }
                    self.moved(false);
                },
                In::Key(k, ctrl, shift) => self.key(VIRTUAL_KEY(k), ctrl, shift),
                In::Close => self.leave(),
                In::Paint => self.dirty = true,
            }
        }
        if let Some((rx, _)) = &self.load {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => {}
                Ok(Ok(r)) => {
                    (self.raw, self.load) = (Some(r), None);
                    self.halve();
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
        // A whole day in a quarter of a minute.
        if self.ride && self.raw.is_some() { let t = self.now(); let d = (t - self.last).clamp(0.0, 0.1) as f32; self.at(Some((self.moment() + d * 1.7) % 24.0)); self.busy = true }
        if self.raw.is_some() && (self.bake || self.write) { self.draw()? }
        self.come();
        if self.dirty || self.busy { self.paint()? }
        Ok((std::mem::take(&mut self.asks), if self.busy { 0.0 } else if self.load.is_some() || self.hold.is_some() || self.cutting.is_some() { 0.02 } else if self.way.is_some() || self.step.is_some() { 0.1 } else { 0.5 }))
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
                            self.errand = false;
                            self.relist()?;
                            self.mark();
                            let to = self.left(s);
                            self.go(to);
                            self.front();
                        }
                        Step::Bad(e) => {
                            let t = |he, en| if self.he { he } else { en };
                            self.news = Some((if e.starts_with("not a picture") { t("את הקובץ הזה Windows לא יודע לפתוח", "Windows cannot open this file") } else if e.contains("too small") { t("התמונה קטנה מדי", "The picture is too small") } else if e.contains("enough") { t("יש כבר 12 תמונות. אפשר למחוק אחת", "There are 12 already. Delete one first") } else { t("לא הצליח. לבדוק את האינטרנט ולנסות שוב", "It failed. Check the internet and try again") }, self.now() + 9.0, false));
                            self.errand = false;
                        }
                        _ => self.nothing(),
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
    /// It is in the user's list now, or it could not be put there. From here on it is that one that is edited, and what it was made of is as it was before.
    pub fn listed(&mut self, r: std::result::Result<&'static Scene, String>) -> Result<()> {
        let Some(was) = self.keeping.take() else { return Ok(()) };
        let (now, dirty) = (self.now(), true);
        self.dirty = dirty;
        let k = match r {
            Ok(k) => k,
            Err(e) => { self.news = Some((if e.contains("enough") { self.t("הרשימה שלך מלאה. אפשר להסיר ממנה", "Your list is full. Take one off first") } else { self.t("לא נשמר ברשימה. לנסות שוב", "Not saved to your list. Try again") }, now + 9.0, false)); return Ok(()) }
        };
        self.news = Some((self.t("נשמר ברשימה שלך", "Saved to your list"), now + 3.5, true));
        let of = was.scene.id;
        self.seen.push(State { scene: k, ..was });
        if self.st.scene.id == of {
            self.aside.retain(|a| a.scene.id != of);
            self.past.clear();
            (self.st.scene, self.kept) = (k, k.id);
        }
        self.relist()
    }
    /// The list again, after a picture came or went.
    fn relist(&mut self) -> Result<()> { self.list = list(self.list[0], true); self.fit(self.screen, self.unit) }
    /// Whether the user wants the clock in the wallpaper of Windows and is waiting for it. How far that is, and that it is done.
    pub fn asked(&self) -> bool { self.step.is_some() && self.st.scene.is_windows() }
    pub fn step(&mut self, s: Step) { if self.step.is_some() { (self.step, self.dirty) = (Some(s), true) } }
    pub fn deepened(&mut self, new: Option<&'static Scene>) -> Result<()> {
        let (asked, was) = (self.step.take().is_some(), self.st.scene.id);
        self.dirty = true;
        let Some(new) = new else {
            if asked { self.news = Some((self.t("לא הצליח. לבדוק את האינטרנט ולנסות שוב", "It failed. Check the internet and try again"), self.now() + 9.0, false)) }
            return Ok(());
        };
        // One that was made before of another wallpaper is gone now.
        if let Some(old) = self.deep.replace(new).filter(|o| o.id != new.id) {
            for v in [&mut self.seen, &mut self.aside, &mut self.past] { v.retain(|o| o.scene.id != old.id) }
            if self.kept == old.id { self.kept = new.id }
            if self.list[0].id == old.id { self.list[0] = new }
            if was == old.id { self.st = self.left(new) }
        }
        self.relist()?;
        if asked && was == WINDOWS.id && self.hold.is_none() { self.mark(); let to = self.left(new); self.go(to) }
        Ok(())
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


    fn press(&mut self, x: f32, y: f32) {
        self.at = (x, y);
        self.feel();
        (self.down, self.dirty) = (self.hover, true);
        let twice = self.pressed.take().is_some_and(|(t, px, py)| t.elapsed().as_millis() < 500 && (x - px).abs() + (y - py).abs() < 8.0);
        if !twice { self.pressed = Some((Instant::now(), x, y)) }
        self.typing &= self.down == Some(Act::Field);
        self.fresh &= self.typing;
        match self.down {
            Some(Act::Slide(d)) if self.raw.is_some() => { self.mark(); self.hold = Some(Hold::Slide(d)); self.drag() }
            Some(Act::Bar) => { let (max, [_, wy, _, h]) = (self.limit(), self.room.wall); let (top, long, y) = (wy + (h - bar(h, max)) * self.scroll / max.max(1.0), bar(h, max), y / self.room.s); self.hold = Some(Hold::Bar(if y >= top && y <= top + long { y - top } else { long / 2.0 })); self.drag() }
            Some(Act::View) => match self.under {
                Some(Thing::Letters(id, _)) => {
                    self.ed.sel = id;
                    // Two presses on words of the user's own: write them.
                    if twice && self.el().is_some_and(|e| e.kind == Kind::Text) { (self.typing, self.down) = (true, None); return }
                    self.mark();
                    let ((x, y), f) = (self.in_view(), self.plan.frame);
                    self.ed.down(&self.st.doc, &self.spots, (f.sw, f.sh), x, y, self.room.s, self.plan.unit);
                    self.hold = Some(Hold::Letters);
                }
                Some(Thing::Moon) => { self.mark(); let ((x, y), l) = (self.on_picture(), &self.st.look); self.hold = Some(Hold::Moon(l.mx - x, l.my - y)) }
                None => {}
            },
            _ => {}
        }
    }
    fn key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) {
        match k {
            VK_ESCAPE if self.typing => (self.typing, self.dirty) = (false, true),
            VK_ESCAPE => self.act(if self.asking.is_some() { Act::Stay } else { Act::Back }),
            VK_RETURN if self.asking.is_some() => self.act(Act::Yes),
            _ if self.asking.is_some() => {}
            VK_RETURN if self.typing => (self.typing, self.dirty) = (false, true),
            VK_S if ctrl => self.act(Act::Save),
            VK_Z if ctrl => { self.typing = false; self.act(Act::Undo) }
            VK_BACK if self.typing => {
                if self.past.last() != Some(&self.st) { self.mark() }
                let (id, fresh) = (self.ed.sel, std::mem::take(&mut self.fresh));
                self.pin_now();
                if let Some(e) = self.st.doc.get_mut(id) { if fresh { e.text.clear() } else { e.text.pop(); } }
                self.moved(false);
            }
            VK_DELETE if !self.typing && self.raw.is_some() => { self.mark(); self.ed.remove(&mut self.st.doc); self.moved(false) }
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if !self.typing && self.raw.is_some() => {
                self.mark();
                let step = if shift { 10.0 } else { 1.0 };
                let (dx, dy) = match k { VK_LEFT => (-step, 0.0), VK_RIGHT => (step, 0.0), VK_UP => (0.0, -step), _ => (0.0, step) };
                self.ed.nudge(&mut self.st.doc, &self.plan.frame, &self.spots, dx, dy);
                self.after();
            }
            _ => {}
        }
    }

    /// Draws the live picture again: all of it, or only the letters on it.
    fn draw(&mut self) -> Result<()> {
        let (s, look, Some(raw)) = (self.st.scene, self.look(), &self.raw) else { return Ok(()) };
        let ((l, t, w, h), full, x) = (self.cut.window(), self.cut.full(), self.place().0);
        let fresh = self.bake || self.plan.tint.is_none();
        if self.bake {
            // While something moves under the hand, half as fine where that is needed to follow it.
            self.rough = (self.hold.is_some() || self.ride) && self.took > 0.022;
            if s.is_windows() { self.all.copy_from_slice(&raw.pic); self.over.fill(0) } else if self.rough {
                // A painted one that takes long: a quarter as fine.
                let k = if raw.photo.is_none() && self.took > 0.18 { 4 } else { 2 };
                let (sw, sh) = (w / k, h / k);
                let (mut a, mut o) = (if k == 2 { self.half.clone() } else { vec![0; sw * sh * 4] }, vec![0; sw * sh * 4]);
                Bake::new(s, &look, raw.photo.as_ref(), Some(&raw.moon), (full.0 / k, full.1 / k), (l / k, t / k, sw, sh), x, true).draw(0, &mut a, &mut o, false);
                for (p, out) in [(a, &mut self.all), (o, &mut self.over)] {
                    let p = if k == 2 { p } else { let mut b = vec![0; (w / 2) * (h / 2) * 4]; scene::double(&p, sw, sh, &mut b, w / 2); b };
                    scene::double(&p, w / 2, h / 2, out, w);
                }
            } else {
                let at = Instant::now();
                self.all.copy_from_slice(&raw.pic);
                Bake::new(s, &look, raw.photo.as_ref(), Some(&raw.moon), full, (l, t, w, h), x, true).draw(0, &mut self.all, &mut self.over, false);
                self.took = at.elapsed().as_secs_f32();
            }
        }
        self.out.copy_from_slice(&self.all);
        self.plan.doc = s.worn(&look, &self.st.doc);
        self.plan.tone = (scene::grade(&look), s.alpha());
        if !self.dye { self.plan.tint = None } else if fresh { self.plan.tint = Some(crate::desk::dyed(&noon::tone::of(&self.all))) }
        self.plan.write(&mut self.out, &self.over)?;
        match &self.shot {
            Some(b) => unsafe { b.CopyFromMemory(None, self.out.as_ptr().cast(), w as u32 * 4)? },
            None => { let p = Pixels { w: w as u32, h: h as u32, data: std::mem::take(&mut self.out) }; self.shot = Some(self.g.bitmap(&p)?); self.out = p.data }
        }
        self.spots = self.plan.spots();
        (self.bake, self.write, self.dirty) = (false, false, true);
        Ok(())
    }

    /// What can be changed in this background, from top to bottom. Nothing else is ever offered.
    fn ground(&self) -> Vec<Row> {
        let (s, l, g) = (self.st.scene, &self.st.look, self.st.scene.go());
        let mut out = vec![Row::Head(self.t("רקע", "Background"))];
        if self.of_windows() { out.push(Row::Switch(self.t("השעון בתוך התמונה", "The clock is in the picture"), Act::Into, !s.is_windows() || self.step.is_some())) }
        if s.is_windows() {
            out.extend([Row::Note(self.t("מה שקרוב בתמונה יעמוד לפני השעון,", "What is near in it stands before the clock,")), Row::Note(self.t("גם כשהרקע מתחלף לבד.", "also when it changes by itself."))]);
            if !own::met() { out.push(Row::Note(self.t("בפעם הראשונה יורד קובץ עזר של \u{200e}49MB.", "The first time, 49 MB are downloaded."))) }
            return out;
        }
        if g.near.1 > 0.0 {
            // The clock comes nearer to the right in every language.
            let v = l.near;
            out.push(Row::Ends(self.t("איפה השעון עומד", "Where the clock stands"), Dial::Near, if self.he { 1.0 - v } else { v }, if self.he { ("קדימה", "בפנים") } else { ("Inside", "In front") }));
        }
        let dial = |name, d: Dial| self.dial(name, d);
        if s.hours() {
            let t = self.plan.time;
            out.push(Row::Hour(format!("{} {}:{:02}", self.t("השעה", "The hour"), t.0, t.1), self.moment() / 24.0));
            out.push(self.chips(vec![(self.t("יום שלם", "A whole day").into(), Act::Ride, self.ride, true), (self.t("עכשיו", "Now").into(), Act::Present, self.hour.is_none(), true)]));
            out.push(Row::Switch(self.t("צבע השעון משתנה איתה", "The clock takes its colour"), Act::Lit, l.lit));
        }
        if s.skies.len() > 1 { out.push(Row::Dots(self.t(if s.paint == Paint::Photo { "שמיים" } else { "צבעים" }, if s.paint == Paint::Photo { "Sky" } else { "Colours" }), l.sky)) }
        let moon = s.paint == Paint::Photo || sky(l.sky).moon;
        if s.has_moon(l) { out.push(Row::Switch(if moon { self.t("ירח", "Moon") } else { self.t("שמש", "Sun") }, Act::Moon, l.moon)) }
        if g.depth.1 > 0 { out.push(Row::Pick(self.t("השעון עומד", "The clock stands"), [("רחוק", "Far"), ("באמצע", "Middle"), ("קרוב", "Near"), ("הכי קרוב", "Nearest")].iter().zip(1..).filter(|(_, d)| (g.depth.0..=g.depth.1).contains(d)).map(|(n, d)| (self.t(n.0, n.1), Act::Depth(d), l.depth == d)).collect())) }
        match s.paint {
            Paint::Photo => if g.haze.1 > 0.0 { out.push(dial(self.t("ערפל", "Mist"), Dial::Haze)) },
            Paint::Hills => out.extend([dial(self.t("עצים", "Trees"), Dial::B), dial(self.t("ערפל", "Mist"), Dial::Haze)]),
            Paint::Sea => out.extend([dial(self.t("גלים", "Waves"), Dial::A), dial(self.t("עננים", "Clouds"), Dial::Haze)]),
            Paint::Silk => out.extend([dial(self.t("גובה הגלים", "Height of the waves"), Dial::A), dial(self.t("זווית", "Angle"), Dial::B), dial(self.t("עומק הצל", "Depth of the shade"), Dial::D)]),
            Paint::Clouds => out.extend([dial(self.t("גובה העננים", "Height of the clouds"), Dial::A), dial(self.t("ערפל", "Mist"), Dial::Haze)]),
            Paint::Aurora => out.extend([dial(self.t("עוצמת הזוהר", "Strength of the lights"), Dial::A), dial(self.t("אורך הקרניים", "Length of the rays"), Dial::D), dial(self.t("גובה העצים", "Height of the trees"), Dial::B)]),
            Paint::City => out.extend([dial(self.t("חלונות מוארים", "Lit windows"), Dial::A), dial(self.t("ערפל", "Mist"), Dial::Haze)]),
            Paint::Palms => out.extend([dial(self.t("גודל הדקלים", "Size of the palms"), Dial::B), dial(self.t("גלים", "Waves"), Dial::A), dial(self.t("עננים", "Clouds"), Dial::Haze)]),
            Paint::Meadow => out.extend([dial(self.t("גובה העשב", "Height of the grass"), Dial::A), dial(self.t("פרחים", "Flowers"), Dial::D), dial(self.t("רוח", "Wind"), Dial::B)]),
            Paint::Paper => out.extend([dial(self.t("כמה גלי", "How wavy"), Dial::A), dial(self.t("עומק הצל", "Depth of the shade"), Dial::D)]),
            Paint::Balls => out.extend([dial(self.t("כמה כדורים", "How many spheres"), Dial::A), dial(self.t("ברק", "Shine"), Dial::B), dial(self.t("עומק הצל", "Depth of the shade"), Dial::D)]),
            Paint::Grid => out.extend([dial(self.t("עוצמת האור", "Strength of the light"), Dial::A), dial(self.t("גובה ההרים", "Height of the mountains"), Dial::B)]),
        }
        if s.has_moon(l) && l.moon { out.push(dial(if moon { self.t("גודל הירח", "Size of the moon") } else { self.t("גודל השמש", "Size of the sun") }, Dial::Moon)) }
        if s.has_stars(l) { out.push(dial(self.t("כוכבים", "Stars"), Dial::Stars)) }
        out.extend([dial(self.t("קר או חם", "Cold or warm"), Dial::Warm), dial(self.t("אור", "Light"), Dial::Light)]);
        let other = match s.paint {
            Paint::Photo => None,
            Paint::Hills => Some(("גבעות אחרות", "Other hills")), Paint::Sea | Paint::Palms => Some(("חוף אחר", "Another shore")), Paint::Silk | Paint::Paper => Some(("צורה אחרת", "Another shape")),
            Paint::Clouds => Some(("עננים אחרים", "Other clouds")), Paint::Aurora => Some(("זוהר אחר", "Other lights")), Paint::City => Some(("עיר אחרת", "Another city")),
            Paint::Meadow => Some(("אחו אחר", "Another meadow")), Paint::Balls => Some(("סידור אחר", "Another order")), Paint::Grid => Some(("הרים אחרים", "Other mountains")),
        };
        if let Some((he, en)) = other { out.push(Row::Button(self.t(he, en), Act::Seed)) }
        if s.is_kept() { out.push(Row::Button(self.t("הסרה מהרשימה שלי", "Take off my list"), Act::Drop)) }
        else if own::mine(s) && !self.of_windows() { out.push(Row::Button(self.t("מחיקת התמונה מהרשימה", "Take this picture off the list"), Act::Drop)) }
        out
    }
    fn dial(&self, name: &'static str, d: Dial) -> Row { let (lo, hi) = self.span(d); Row::Dial(name, d, ((self.get(d) - lo) / (hi - lo).max(1e-6)).clamp(0.0, 1.0)) }
    /// Buttons one after another, on as many lines as they need.
    fn chips(&self, of: Vec<Chip>) -> Row {
        let (all, mut a, mut line) = (self.room.pad - 32.0, 0.0, 0);
        let at = of.iter().map(|c| { let w = (self.g.width(&c.0, 13.0, 600) + 24.0).min(all); if a > 0.0 && a + w > all { (a, line) = (0.0, line + 1) } let at = (a, line, w); a += w + 6.0; at }).collect();
        Row::Chips(of, at, line + 1)
    }
    /// The letters: which there are, and what belongs to the chosen one, above the fonts and below them. Without fonts there is nothing more to choose.
    fn letters(&self, face: &'static str) -> (Vec<Row>, Vec<Row>, bool) {
        let (s, l, doc) = (self.st.scene, &self.st.look, &self.st.doc);
        let mut chips: Vec<Chip> = doc.els.iter().map(|e| (match e.kind { Kind::Clock => self.t("שעון", "Clock").to_string(), Kind::Date => self.t("תאריך", "Date").into(), Kind::Text => { let t: String = e.text.trim().chars().take(12).collect(); if t.is_empty() { self.t("טקסט", "Text").into() } else { t } } }, Act::Pick(e.id), e.id == self.ed.sel, e.on)).collect();
        if doc.els.iter().filter(|e| e.kind == Kind::Text).count() < TEXTS { chips.push((self.t("+ טקסט", "+ Text").into(), Act::Add, false, true)) }
        let mut above = vec![Row::Head(self.t("שעון וטקסט", "Clock and text")), self.chips(chips)];
        let Some(e) = self.el() else { return (above, vec![], false) };
        match e.kind {
            Kind::Clock => {}
            Kind::Date => {
                above.push(Row::Switch(self.t("התאריך מוצג", "Show the date"), Act::Date, e.on));
                if !e.on { return (above, vec![], false) }
                above.push(Row::Switch(self.t("צמוד לשעון", "Follows the clock"), Act::Follow, e.at.is_none()));
                above.push(self.chips([("יום ותאריך", "Day and date"), ("קצר", "Short"), ("יום בשבוע", "Weekday"), ("חודש", "Month"), ("עברי", "Hebrew")].iter().enumerate().map(|(i, n)| (self.t(n.0, n.1).to_string(), Act::Format(i as u8), e.format == i as u8, true)).collect()));
            }
            Kind::Text => above.push(Row::Field(e.text.clone(), self.typing, self.fresh)),
        }
        above.push(Row::Pair(self.t("גופן", "Font"), face));
        let mut below = vec![self.dial(self.t("גודל", "Size"), Dial::Size)];
        if e.kind == Kind::Clock && !e.front && !s.is_windows() { below.push(self.dial(self.t("כמה הוא שקוע", "How far it sinks"), Dial::Sunk)) }
        let mut c = vec![s.ink(l.sky)];
        for i in COLORS { if !c.contains(&i) { c.push(i) } }
        below.push(Row::Inks(c.into_iter().map(|c| (c, c == e.color)).collect()));
        if !s.is_windows() { below.push(Row::Pick(self.t("ביחס לתמונה", "In the picture"), vec![(self.t("מאחור", "Behind"), Act::Front(false), !e.front), (self.t("מלפנים", "In front"), Act::Front(true), e.front)])) }
        match e.kind {
            Kind::Clock => below.push(Row::Switch(self.t("תאריך", "Date"), Act::Date, doc.els.iter().any(|e| e.kind == Kind::Date && e.on))),
            Kind::Text => below.push(Row::Button(self.t("מחיקת הטקסט", "Delete the text"), Act::Remove)),
            Kind::Date => {}
        }
        (above, below, true)
    }
    /// The area the moon may be moved in, on the picture in the window.
    fn area(&self) -> Option<[f32; 4]> {
        let Some(Hold::Moon(..)) = self.hold else { return None };
        let (g, f, k, r) = (self.st.scene.go(), &self.plan.frame, 1.0 / self.room.s, self.st.look.mr);
        let (w, h) = (r * 2.0 * 9.0 / 16.0, r * 2.0);
        let at = |v: f32, o: f32, n: f32| (o + v * n) * k;
        let [vx, vy, vw, vh] = self.view;
        let (l, t) = ((vx + at(g.mx.0 - w / 2.0, f.x, f.w)).max(vx + 3.0), (vy + at(g.my.0 - h / 2.0, f.y, f.h)).max(vy + 3.0));
        let (r, b) = ((vx + at(g.mx.1 + w / 2.0, f.x, f.w)).min(vx + vw - 3.0), (vy + at(g.my.1 + h / 2.0, f.y, f.h)).min(vy + vh - 3.0));
        Some([l, t, r - l, b - t])
    }

    /// The fonts to choose from in a space this wide and high: how many in a line, and one of them. Their letters are laid out once.
    fn fonts(&mut self, wide: f32, high: f32) -> (usize, f32, f32) {
        let kind = self.el().map_or(Kind::Clock, |e| e.kind);
        let all: Vec<usize> = (0..FACES.len()).filter(|i| if kind == Kind::Clock { !matches!(FACES[*i].id, "gs" | "playpen") } else { !FACES[*i].digits_only }).collect();
        let (n, w, h) = grid::share(wide, high, all.len(), 6.0);
        let h = h.min(64.0);
        let of = (kind, n, w as i32, h as i32);
        if self.faces.is_empty() || self.faces_of != of {
            self.faces.clear();
            self.faces_of = of;
            let sample = match kind { Kind::Clock => "10:42", Kind::Date => self.t("יום ג׳", "Tue"), Kind::Text => self.t("שלום", "Hello") };
            for i in all {
                let f = &FACES[i];
                let Some((_, k)) = self.g.face(f.id, f.track, sample, 100.0) else { continue };
                // The same visual size for every face, whatever its numbers say.
                let px = (100.0 * h * 0.46 / k[3].max(1.0)).min(100.0 * (w - 16.0) / k[2].max(1.0));
                if let Some((l, k)) = self.g.face(f.id, f.track, sample, px) { self.faces.push((i, l, k)) }
            }
        }
        (n, w, h)
    }
    fn paint(&mut self) -> Result<()> {
        let t = self.now();
        let dt = (t - self.last).min(0.05) as f32;
        self.last = t;
        self.busy = t - self.begun < 0.5 || t - self.turned < 0.35 || self.load.is_some();
        let k = 1.0 - (-dt / 0.060).exp();
        self.scroll += (self.goal - self.scroll) * k;
        if (self.goal - self.scroll).abs() < 0.4 { self.scroll = self.goal } else { self.busy = true }
        self.gather();
        // On whole dots, so that nothing swims while it moves.
        let scroll = (self.scroll * self.room.s).round() / self.room.s;
        let ground = self.ground();
        let font = match self.hover { Some(Act::Face(i)) => FACES[i].id, _ => self.el().map_or("", |e| e.font) };
        let name = face(font);
        let (above, below, some) = self.letters(self.t(name.he, name.en));
        let sum = |r: &[Row]| r.iter().map(Row::tall).sum::<f32>();
        let (from, wide) = (TOP + 14.0 + sum(&above), self.room.pad - 32.0);
        let (of, fw, fh) = if some { self.fonts(wide, self.room.h - PAD - 14.0 - sum(&below) - 10.0 - from) } else { self.faces.clear(); (1, 0.0, 0.0) };
        let (he, view, cur, r) = (self.he, self.view, self.st.scene, &self.room);
        // How far a new picture is: in words, and as a part of the whole.
        let far = |s: &Step| match s { Step::Fetching(n) => (if he { format!("מוריד קובץ עזר, {n}%") } else { format!("Downloading, {n}%") }, *n as f32 / 100.0), Step::Looking => (self.t("מודד מרחקים", "Measuring").to_string(), 1.0), _ => (self.t("בוחרים תמונה", "Choosing").to_string(), 0.0) };
        let (way, deepens) = (self.way.as_ref().map(|w| far(&w.1)), self.step.as_ref().map(|s| far(s).0));
        let (news, asking, keep, keeps) = (self.news.map(|n| (n.0, n.2)), self.asking, self.can_keep(), self.keeping.is_some());
        self.busy |= self.step.is_some();
        // The wallpaper of Windows keeps its name, with the clock in it too.
        let named = |i: usize| if i == 0 { &WINDOWS } else { self.list[i] };
        let (title, undo, shown, can, open_end, edited) = (self.t(named(self.chosen()).he, named(self.chosen()).en), !self.past.is_empty(), self.shown, self.can_save(), self.open_end(), self.edited());
        let font = self.el().map_or("", |e| e.font);
        let wait = if self.failed { Some(self.t("הרקע לא ירד. לבדוק את האינטרנט וללחוץ כאן", "It did not arrive. Check the internet and press here")) } else if self.load.as_ref().is_some_and(|l| t - l.1 > 0.35) { Some(if picture::have(cur) { self.t("עוד רגע", "One moment") } else { self.t("מוריד את הרקע", "Fetching the background") }) } else { None };
        let mut p = Pad { he, l: 0.0, r: 0.0, y: 0.0, hover: self.hover, down: self.down, hits: vec![], knobs: std::mem::take(&mut self.knobs), k, first: self.first, busy: false };
        let (area, limit, now, held) = (self.area(), self.limit(), self.chosen(), matches!(self.hold, Some(Hold::Letters)));
        let (start, stop) = (r.left, r.w - r.left);
        self.c.show(&mut self.g, |g| {
            // The window comes in once. After a change of size only what is in it does.
            let a = if self.begun > 0.0 { SOFT.at(progress(t, self.begun, 0.0, 0.3)) } else { SOFT.at(progress(t, 0.0, 0.0, 0.3)) }.min(1.0);
            g.set(scale_at(r.s, 0.0, 0.0));
            g.alpha = 1.0;
            full(g, r.w, r.h, if he { stop - 146.0 } else { start + 146.0 });
            g.alpha = a;
            // The first line: the way back, whose background this is, whether it is saved, and the button that saves.
            let (ahead, to) = if he { (At::Right, At::Left) } else { (At::Left, At::Right) };
            let back = p.t("חזרה", "Back");
            let w = g.width(back, 14.0, 600) + 50.0;
            let (x, over) = (if he { stop - w } else { start }, p.hover == Some(Act::Back));
            let d = if over && p.down == Some(Act::Back) { 1.0 } else { 0.0 };
            g.bar(x + d, 16.0 + d, w - 2.0 * d, 36.0 - 2.0 * d, 18.0, white(if over { 0.20 } else { 0.11 }));
            chevron(g, if he { x + w - 20.0 } else { x + 20.0 }, 34.0, he, INK);
            g.text(back, if he { x + w - 34.0 } else { x + 34.0 }, 34.0, 14.0, 600, INK, ahead, w);
            p.hits.push((Act::Back, [x, 14.0, w, 40.0]));
            g.text(title, if he { x - 18.0 } else { x + w + 18.0 }, 34.5, 21.0, 700, INK, ahead, 360.0);
            let end = |a: f32, w: f32| if he { start + a } else { stop - a - w };
            let (yes, done) = (p.t("שמור", "Save"), p.t("נשמר", "Saved"));
            let w = g.width(yes, 14.0, 700).max(g.width(done, 14.0, 600) + 20.0) + 46.0;
            let (x, v) = (end(0.0, w), p.knob(Act::Save, can));
            let d = if can && p.hover == Some(Act::Save) && p.down == Some(Act::Save) { 1.0 } else { 0.0 };
            g.bar(x + d, 16.0 + d, w - 2.0 * d, 36.0 - 2.0 * d, 18.0, white(0.07));
            g.bar(x + d, 16.0 + d, w - 2.0 * d, 36.0 - 2.0 * d, 18.0, fade(if p.hover == Some(Act::Save) { hex(0xffb088, 1.0) } else { SUN }, v));
            if can || open_end || shown == Shown::No { g.text(yes, x + w / 2.0, 34.0, 14.0, 700, if can { DARK } else { white(0.3) }, At::Mid, w); } else {
                let n = g.text(done, x + w / 2.0 + if he { -10.0 } else { 10.0 }, 34.0, 14.0, 600, MUTE, At::Mid, w);
                g.icon("check", if he { x + w / 2.0 - 10.0 + n / 2.0 + 5.0 } else { x + w / 2.0 + 10.0 - n / 2.0 - 20.0 }, 26.5, 15.0, MUTE, false);
            }
            if can { p.hits.push((Act::Save, [x, 16.0, w, 36.0])) }
            let (mark, words) = if edited { (SUN, p.t("יש שינויים שלא נשמרו", "Changes are not saved yet")) } else if open_end || shown == Shown::No { (white(0.35), if wait.is_some() { "" } else { p.t("עוד לא על שולחן העבודה", "Not on the desktop yet") }) } else if shown == Shown::Soon { (SUN, p.t("עובר לשולחן העבודה", "On its way to the desktop")) } else { (GREEN, p.t("על שולחן העבודה", "On the desktop")) };
            let (mark, words) = news.map_or((mark, words), |n| (if n.1 { GREEN } else { SUN }, n.0));
            // The same for the user's own list, whatever is on the desktop.
            let w = if cur.is_windows() { w } else {
                let (name, a) = (if keeps { p.t("רגע, שומר", "Saving") } else { p.t("לרשימה שלי", "To my list") }, w + 10.0);
                let w = g.width(p.t("לרשימה שלי", "To my list"), 14.0, 600).max(g.width(p.t("רגע, שומר", "Saving"), 14.0, 600)) + 56.0;
                let (x, over) = (end(a, w), keep && p.hover == Some(Act::Keep));
                let d = if over && p.down == Some(Act::Keep) { 1.0 } else { 0.0 };
                g.bar(x + d, 16.0 + d, w - 2.0 * d, 36.0 - 2.0 * d, 18.0, white(if over { 0.20 } else { 0.11 }));
                let c = if keep { INK } else { white(0.35) };
                g.icon("bookmark", if he { x + w - 33.0 } else { x + 16.0 }, 26.0, 16.0, c, false);
                g.text(name, if he { x + w - 40.0 } else { x + 39.0 }, 34.0, 14.0, 600, c, ahead, w);
                if keep { p.hits.push((Act::Keep, [x, 16.0, w, 36.0])) }
                a + w
            };
            if !words.is_empty() {
                let x = end(w + 18.0, 0.0);
                g.dot(if he { x + 4.0 } else { x - 4.0 }, 35.0, 3.5, mark);
                g.text(words, if he { x + 15.0 } else { x - 15.0 }, 34.5, 13.0, 500, MUTE, to, 260.0);
            }

            // The picture itself, and everything on it that can be taken hold of.
            let [vx, vy, vw, vh] = view;
            g.tile(vx, vy, vw, vh, 20.0, hex(0x14161c, 1.0));
            let new = SOFT.at(progress(t, self.turned, 0.0, 0.28)).min(1.0);
            if let Some(b) = &self.was && new < 1.0 { g.photo(b, vx, vy, vw, vh, 20.0) }
            g.alpha = a * if self.was.is_some() { new } else { 1.0 };
            if let Some(b) = &self.shot { g.photo(b, vx, vy, vw, vh, 20.0) }
            g.alpha = a;
            p.hits.push((Act::View, view));
            g.clip(vx, vy, vw, vh, |g| {
                if let Some([x, y, w, h]) = area { g.frame(x, y, w, h, 14.0, 3.0, [0.0, 0.0, 0.0, 0.18]); g.frame(x, y, w, h, 14.0, 1.4, white(0.75)) }
                if wait.is_none() { frames(g, view, 1.0 / r.s, (&self.ed, &self.spots, self.under), self.hover == Some(Act::View) || self.hold.is_some(), held) }
            });
            g.frame(vx + 0.5, vy + 0.5, vw - 1.0, vh - 1.0, 19.5, 1.0, white(0.07));
            let hint = (!self.moved && self.hold.is_none() && self.hover == Some(Act::View) && self.raw.is_some()).then(|| p.t("אפשר לגרור כל דבר בתמונה. הפינות משנות גודל", "Drag anything on the picture. Its corners change the size"));
            if let Some(m) = wait.or(deepens.as_deref()).or(hint) {
                let w = (g.width(m, 14.0, 600) + 36.0).min(vw - 16.0);
                let (cx, cy) = (vx + vw / 2.0, vy + vh - 36.0);
                g.bar(cx - w / 2.0, cy - 18.0, w, 36.0, 18.0, [0.03, 0.035, 0.045, 0.82]);
                g.text(m, cx, cy, 14.0, 600, INK, At::Mid, w - 16.0);
                if wait.is_some() { p.hits.push((Act::Open(now), [cx - w / 2.0, cy - 18.0, w, 36.0])) }
            }

            // All the others under it.
            let ([wx, wy, ww, wh], (tw, th)) = (r.wall, r.tile);
            g.clip(wx - 4.0, wy, ww + 8.0, wh + 1.0, |g| for (i, s) in self.list.iter().enumerate() {
                let (x, y) = r.place(he, i, scroll);
                if y > wy + wh || y + th < wy { continue }
                let (act, on) = (Act::Open(i), i == now);
                if s.id == NEW.id { p.fresh(g, [x, y, tw, th], way.as_ref().map(|w| (w.0.as_str(), w.1)), t); p.hits.push((Act::New, within([x, y, tw, th], r.wall))); continue }
                match &self.small[i] { Some(b) => g.photo(b, x, y, tw, th, 13.0), None => g.tile(x, y, tw, th, 13.0, white(0.06)) }
                if s.is_windows() { on_windows(g, x, y, tw, th) }
                p.hits.push((act, within([x, y, tw, th], r.wall)));
                let over = p.hover == Some(act);
                if over && !on { g.frame(x + 1.0, y + 1.0, tw - 2.0, th - 2.0, 12.0, 2.0, white(0.55)) }
                if over || on {
                    let n = p.t(named(i).he, named(i).en);
                    let w = g.width(n, 11.5, 600).min(tw - 26.0) + 16.0;
                    g.bar(x + (tw - w) / 2.0, y + th - 25.0, w, 19.0, 9.5, [0.03, 0.035, 0.045, 0.78]);
                    g.text(n, x + tw / 2.0, y + th - 15.5, 11.5, 600, INK, At::Mid, tw - 24.0);
                }
                let v = p.knob(act, on);
                if v > 0.01 { g.frame(x + 1.0, y + 1.0, tw - 2.0, th - 2.0, 12.0, 2.5, fade(SUN, v)) }
            });
            if limit > 0.0 {
                let (long, x, over) = (bar(wh, limit), if he { wx - 11.0 } else { wx + ww + 7.0 }, p.hover == Some(Act::Bar) || p.down == Some(Act::Bar));
                g.bar(x, wy + (wh - long) * scroll / limit, 4.0, long, 2.0, white(if over { 0.5 } else { 0.22 }));
                p.hits.push((Act::Bar, [x - 5.0, wy, 14.0, wh]));
            }

            // The controls: the background, and the letters on it. Nothing to change until it is here.
            for x in r.pads { g.tile(x, TOP, r.pad, r.h - TOP - PAD, 24.0, white(0.05)) }
            if wait.is_some() { g.alpha = a * 0.35 }
            (p.l, p.r, p.y) = (r.pads[0] + 16.0, r.pads[0] + r.pad - 16.0, TOP + 14.0);
            for q in &ground { p.row(g, q, &self.dots) }
            let mut names = vec![(p.t("בטל", "Undo"), Act::Undo, false, undo), (p.t("חזרה למקור", "Original"), Act::Reset, false, true)];
            if !cur.is_windows() { names.insert(0, (p.t("הפתע אותי", "Surprise me"), Act::Luck, true, true)) }
            let ws: Vec<f32> = names.iter().map(|n| g.width(n.0, 13.0, 600)).collect();
            let spare = (p.r - p.l - 8.0 * (names.len() - 1) as f32 - ws.iter().sum::<f32>()) / names.len() as f32;
            let mut from = 0.0;
            for (n, w) in names.iter().zip(ws) {
                p.press(g, [p.x(from, w + spare), r.h - PAD - 50.0, w + spare, 38.0], n.0, n.1, if n.2 { Tone::Warm } else { Tone::Plain }, n.3);
                from += w + spare + 8.0;
            }
            (p.l, p.r, p.y) = (r.pads[1] + 16.0, r.pads[1] + r.pad - 16.0, TOP + 14.0);
            for q in &above { p.row(g, q, &self.dots) }
            for (n, (i, l, k)) in self.faces.iter().enumerate() {
                let (act, x, y) = (Act::Face(*i), p.x((n % of) as f32 * (fw + 6.0), fw), p.y + (n / of) as f32 * (fh + 6.0));
                let v = p.knob(act, FACES[*i].id == font);
                g.bar(x, y, fw, fh, 13.0, white(if p.hover == Some(act) { 0.15 } else { 0.075 }));
                g.bar(x, y, fw, fh, 13.0, fade(WHITE, v));
                let c = |i: usize| 1.0 + (DARK[i] - 1.0) * v;
                g.face_at(l, x + (fw - k[2]) / 2.0 - k[0], y + (fh - k[3]) / 2.0 - k[1], [c(0), c(1), c(2), 1.0]);
                p.hits.push((act, [x, y, fw, fh]));
            }
            if some { p.y += self.faces.len().div_ceil(of) as f32 * (fh + 6.0) + 6.0 }
            for q in &below { p.row(g, q, &self.dots) }

            // Not without asking.
            if let Some(card) = asking {
                let v = p.knob(Act::Stay, true);
                p.hits.clear();
                g.alpha = 1.0;
                g.bar(0.0, 0.0, r.w, r.h, 0.0, [0.02, 0.024, 0.032, 0.66 * v]);
                let (of, title, more, names): (&[Act], _, _, &[&str]) = match card {
                    Card::Leave => (&[Act::Yes, Act::No, Act::Stay], if edited { p.t("לשמור את השינויים?", "Save the changes?") } else { p.t("לשים את הרקע הזה על שולחן העבודה?", "Put this background on the desktop?") }, p.t("בלי לשמור, שולחן העבודה נשאר כמו שהוא.", "Without saving, the desktop stays as it is."), &if he { ["שמור", "לא לשמור", "המשך עריכה"] } else { ["Save", "Do not save", "Keep editing"] }),
                    Card::New => (&[Act::Yes, Act::Stay], p.t("רקע מתמונה שלך", "A background from your picture"), p.t("בפעם הראשונה יורד קובץ עזר של \u{200e}49MB. התמונה נשארת במחשב שלך.", "The first time, 49 MB are downloaded. The picture stays on your computer."), &if he { ["בחירת תמונה", "ביטול"] } else { ["Choose a picture", "Cancel"] }),
                    Card::Drop(s) if s.is_kept() => (&[Act::Yes, Act::Stay], p.t("להסיר מהרשימה שלך?", "Take this off your list?"), p.t("הרקע שממנו הוא נעשה נשאר כמו שהוא.", "The background it was made of stays as it is."), &if he { ["להסיר", "ביטול"] } else { ["Take off", "Cancel"] }),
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
        if self.hold.is_none() && self.down.is_none() && self.feel() { (self.dirty, self.busy) = (true, true) }
        Ok(())
    }
}

/// A button among others like it: its name, what it does, whether it is the chosen one, and whether what it stands for is seen.
type Chip = (String, Act, bool, bool);
#[derive(Clone, Copy, PartialEq)]
enum Tone { Plain, Warm }
/// One control, or a few that belong together.
enum Row { Head(&'static str), Hour(String, f32), Dots(&'static str, &'static str), Switch(&'static str, Act, bool), Pick(&'static str, Vec<(&'static str, Act, bool)>), Dial(&'static str, Dial, f32), Ends(&'static str, Dial, f32, (&'static str, &'static str)), Button(&'static str, Act), Inks(Vec<(u32, bool)>), Note(&'static str), Pair(&'static str, &'static str),
    /// Buttons, where each is (from the start, line, wide), and how many lines there are. Then words to write: what they are, whether they are being written, and whether the first letter replaces them.
    Chips(Vec<Chip>, Vec<(f32, usize, f32)>, usize), Field(String, bool, bool) }
impl Row {
    /// How much of the height it takes.
    fn tall(&self) -> f32 { match self { Self::Head(_) => 38.0, Self::Dots(..) | Self::Inks(_) => 66.0, Self::Switch(..) => 42.0, Self::Pick(..) => 64.0, Self::Dial(..) | Self::Hour(..) => 38.0, Self::Ends(..) => 56.0, Self::Button(..) => 44.0, Self::Note(_) => 20.0, Self::Pair(..) => 26.0, Self::Chips(_, _, n) => *n as f32 * 36.0 + 8.0, Self::Field(..) => 52.0 } }
}

/// The part of a box that lies in another.
fn within(r: [f32; 4], of: [f32; 4]) -> [f32; 4] { let (l, t) = (r[0].max(of[0]), r[1].max(of[1])); [l, t, ((r[0] + r[2]).min(of[0] + of[2]) - l).max(0.0), ((r[1] + r[3]).min(of[1] + of[3]) - t).max(0.0)] }
/// How long the mark beside pictures that move is, for this height and this way to go.
fn bar(h: f32, max: f32) -> f32 { (h * h / (h + max)).max(40.0) }
fn chevron(g: &Gfx, x: f32, y: f32, right: bool, c: Rgba) { let d = if right { 2.5 } else { -2.5 }; g.stroke(&[Seg::M((x - d, y - 5.0)), Seg::L((x + d, y)), Seg::L((x - d, y + 5.0))], c, 2.0) }

/// Lays out the panel from top to bottom, for either reading direction.
struct Pad { he: bool, l: f32, r: f32, y: f32, hover: Option<Act>, down: Option<Act>, hits: Vec<(Act, [f32; 4])>, knobs: Vec<(Act, f32)>, k: f32, first: bool, busy: bool }
impl Pad {
    fn t<'a>(&self, he: &'a str, en: &'a str) -> &'a str { if self.he { he } else { en } }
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
    fn fresh(&mut self, g: &mut Gfx, [x, y, w, h]: [f32; 4], way: Option<(&str, f32)>, t: f64) {
        let round = 13.0;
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
    fn press(&mut self, g: &Gfx, [x, y, w, h]: [f32; 4], name: &str, act: Act, tone: Tone, can: bool) {
        let over = can && self.hover == Some(act);
        let d = if over && self.down == Some(act) { 1.0 } else { 0.0 };
        let c = match tone { Tone::Warm => fade(SUN, if over { 0.34 } else { 0.22 }), Tone::Plain => white(if !can { 0.05 } else if over { 0.19 } else { 0.11 }) };
        g.bar(x + d, y + d, w - 2.0 * d, h - 2.0 * d, 14.0, c);
        g.text(name, x + w / 2.0, y + h / 2.0, 13.0, 600, match tone { Tone::Warm => hex(0xffc7a6, 1.0), Tone::Plain => if can { INK } else { white(0.3) } }, At::Mid, w);
        if can { self.hits.push((act, [x, y, w, h])) }
    }
    /// A line with a knob on it.
    fn slide(&mut self, g: &mut Gfx, d: Dial, v: f32) {
        let (y, x0, w, act) = (self.y + 27.0, self.l + 9.0, self.r - self.l - 18.0, Act::Slide(d));
        let x = x0 + w * if self.he { 1.0 - v } else { v };
        g.bar(self.l, y - 2.0, w + 18.0, 4.0, 2.0, white(0.16));
        if self.he { g.bar(x, y - 2.0, self.r - x, 4.0, 2.0, white(0.55)) } else { g.bar(self.l, y - 2.0, x - self.l, 4.0, 2.0, white(0.55)) }
        let held = self.down == Some(act);
        g.dot(x, y + 1.0, 9.5, [0.0, 0.0, 0.0, 0.25]);
        g.dot(x, y, if held { 10.0 } else if self.hover == Some(act) { 9.5 } else { 8.5 }, WHITE);
        self.hits.push((act, [self.l, y - 13.0, w + 18.0, 26.0]));
        self.y += 38.0;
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
            Row::Hour(name, v) => { self.name(g, self.y + 10.0, name); let he = std::mem::take(&mut self.he); self.slide(g, Dial::Hour, *v); self.he = he }
            Row::Dial(name, d, v) => { self.name(g, self.y + 10.0, name); self.slide(g, *d, *v) }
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
            Row::Button(name, act) => { self.press(g, [self.l, self.y + 2.0, self.r - self.l, 36.0], name, *act, Tone::Plain, true); self.y += 44.0 }
            Row::Pair(name, of) => { self.name(g, self.y + 9.0, name); g.text(of, if self.he { self.l + 2.0 } else { self.r - 2.0 }, self.y + 9.0, 13.0, 500, MUTE, if self.he { At::Left } else { At::Right }, 180.0); self.y += 26.0 }
            Row::Chips(of, at, lines) => {
                for ((name, act, on, seen), (a, line, w)) in of.iter().zip(at) {
                    let (x, y, v) = (self.x(*a, *w), self.y + *line as f32 * 36.0, self.knob(*act, *on));
                    g.bar(x, y, *w, 30.0, 15.0, white(if self.hover == Some(*act) { 0.19 } else { 0.10 }));
                    g.bar(x, y, *w, 30.0, 15.0, fade(WHITE, v));
                    let ink = |i: usize| INK[i] + (DARK[i] - INK[i]) * v;
                    g.text(name, x + w / 2.0, y + 15.0, 13.0, 600, [ink(0), ink(1), ink(2), if *seen { 1.0 } else { 0.5 }], At::Mid, w - 14.0);
                    self.hits.push((*act, [x, y, *w, 30.0]));
                }
                self.y += *lines as f32 * 36.0 + 8.0;
            }
            Row::Field(text, typing, fresh) => {
                let (l, r, y) = (self.l, self.r, self.y);
                g.bar(l, y, r - l, 42.0, 13.0, white(if *typing { 0.16 } else if self.hover == Some(Act::Field) { 0.13 } else { 0.10 }));
                if *typing { g.frame(l + 0.75, y + 0.75, r - l - 1.5, 40.5, 12.5, 1.5, SUN) }
                let empty = text.is_empty();
                let s = if empty { self.t("כתוב כאן", "Write here") } else { text };
                // Words begin where their own language begins.
                let he = text.chars().find(|c| c.is_alphabetic()).map_or(self.he, |c| ('\u{590}'..='\u{6ff}').contains(&c));
                let w = g.width(s, 16.0, 600).min(r - l - 30.0);
                let x = if he { r - 13.0 } else { l + 13.0 };
                if *typing && *fresh && !empty { g.bar(if he { x - w - 2.0 } else { x - 2.0 }, y + 9.0, w + 4.0, 24.0, 5.0, fade(SUN, 0.45)) }
                g.text(s, x, y + 21.0, 16.0, 600, if empty { white(0.4) } else { INK }, if he { At::Right } else { At::Left }, r - l - 30.0);
                if *typing && !fresh { let cx = if empty { x } else if he { x - w - 2.0 } else { x + w + 1.0 }; g.bar(cx, y + 11.0, 1.6, 20.0, 0.8, SUN) }
                self.hits.push((Act::Field, [l, y, r - l, 42.0]));
                self.y += 52.0;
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
            Row::Note(s) => { g.text(s, self.x(2.0, 0.0), self.y + 6.0, 12.5, 400, MUTE, if self.he { At::Right } else { At::Left }, self.r - self.l); self.y += 20.0 }
        }
    }
}

/// The lines around the letters on the picture: what can be taken hold of, the chosen one with its corners, and what it lines up with. `k`: units for a point of the picture. `inside`: the mouse is there.
fn frames(g: &mut Gfx, [vx, vy, vw, vh]: [f32; 4], k: f32, (ed, spots, under): (&Editor, &[Spot], Option<Thing>), inside: bool, held: bool) {
    for (i, v) in ed.guides.iter().enumerate() {
        let (Some(v), c) = (v.map(|v| v * k), hex(0xff5a3c, 1.0)) else { continue };
        if i == 0 { g.bar(vx + v - 2.0, vy, 4.0, vh, 0.0, fade(c, 0.22)); g.bar(vx + v - 0.6, vy, 1.2, vh, 0.0, c) } else { g.bar(vx, vy + v - 2.0, vw, 4.0, 0.0, fade(c, 0.22)); g.bar(vx, vy + v - 0.6, vw, 1.2, 0.0, c) }
    }
    for s in spots {
        let (on, over) = (s.id == ed.sel, matches!(under, Some(Thing::Letters(i, _)) if i == s.id));
        if !on && (!inside || held) { continue }
        let (x, y, w, h) = (vx + s.r.l * k - 9.0, vy + s.r.t * k - 9.0, s.r.w() * k + 18.0, s.r.h() * k + 18.0);
        let a = if on { if inside { 1.0 } else { 0.6 } } else if over { 0.9 } else { 0.4 };
        g.frame(x - 1.0, y - 1.0, w + 2.0, h + 2.0, 11.0, 1.0, [0.0, 0.0, 0.0, 0.3 * a]);
        g.frame(x, y, w, h, 10.0, if on { 1.8 } else { 1.4 }, white(a));
        if on && inside { for (cx, cy) in [(x, y), (x + w, y), (x, y + h), (x + w, y + h)] { g.dot(cx, cy + 0.8, 7.2, [0.0, 0.0, 0.0, 0.3]); g.dot(cx, cy, 6.0, WHITE) } }
    }
}
/// A round sample of a sky.
fn dot(s: &Scene, id: &str, g: &Gfx) -> Option<Pixels> {
    const N: u32 = 48;
    if id == "own" { return g.dev.pics.decode(&picture::small(s.photo()), 180).ok().map(|p| { let (x0, y0) = (0, 0); let data = (0..N * N).flat_map(|i| { let k = (((y0 + i / N).min(p.h - 1) * p.w + (x0 + i % N).min(p.w - 1)) * 4) as usize; [p.data[k], p.data[k + 1], p.data[k + 2], 255] }).collect(); Pixels { w: N, h: N, data } }) }
    let k = sky(id);
    let flat = matches!(s.paint, Paint::Silk | Paint::Paper | Paint::Balls | Paint::Grid);
    let of: Vec<Rgba> = if flat { vec![hex(k.p[2], 1.0), hex(k.p[0], 1.0), hex(k.p[1], 1.0)] } else { k.c.iter().map(|c| hex(*c, 1.0)).collect() };
    let data = (0..N * N).flat_map(|i| {
        let v = if flat { (i % N + i / N) as f32 / (2 * N) as f32 } else { (i / N) as f32 / N as f32 } * 1.999;
        let (a, b, f) = (of[v as usize], of[v as usize + 1], v.fract());
        [2, 1, 0].map(|c| ((a[c] + (b[c] - a[c]) * f) * 255.0) as u8).into_iter().chain([255])
    }).collect();
    Some(Pixels { w: N, h: N, data })
}
