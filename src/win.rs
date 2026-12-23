//! The notch as a living window: one window that is only seen, one that is only felt, and a loop that sleeps whenever nothing moves.
use crate::gfx::*;
use crate::services::{self, Audio, News, Order, Post};
use crate::view::{self, Act, Data, Hit, Media};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;
use noon::dates::Date;
use noon::model::*;
use noon::motion::Spring;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCWSTR, Result, w};

pub const TRAY: u32 = WM_APP + 2;
/// Sent by a second start of the program: the one that runs shows itself.
pub const SHOW: u32 = WM_APP + 3;

/// What the window procedure saw. It only notes things down; the loop acts on them, so nothing ever runs twice at once.
#[derive(Clone, Copy, Debug)]
pub enum Ev { Move(i32, i32), Leave, Down, Up, Wheel(f32), Beat, Power, Screen, Tray, TrayKey, Hotkey(i32), Colors, Update, Quit }
thread_local! { static EVENTS: RefCell<Vec<Ev>> = const { RefCell::new(Vec::new()) } }
pub fn note(e: Ev) { EVENTS.with(|v| v.borrow_mut().push(e)) }
pub fn noted() -> Vec<Ev> { EVENTS.with(|v| std::mem::take(&mut *v.borrow_mut())) }

const HOVER: u32 = 1;
const BEAT: usize = 1;
const KEY_OPEN: i32 = 1;
const KEY_ESC: i32 = 2;
pub const KEY_EDIT: i32 = 3;
const KEY_SHOW: i32 = 4;

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let xy = || { let mut p = POINT::default(); let _ = GetCursorPos(&mut p); p };
        match m {
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: HOVER };
                let _ = TrackMouseEvent(&mut t);
                let p = xy();
                note(Ev::Move(p.x, p.y));
            }
            WM_MOUSELEAVE => note(Ev::Leave),
            WM_LBUTTONDOWN => { SetCapture(h); let p = xy(); note(Ev::Move(p.x, p.y)); note(Ev::Down) }
            WM_LBUTTONUP => { let _ = ReleaseCapture(); note(Ev::Up) }
            WM_MOUSEWHEEL => note(Ev::Wheel((wp.0 >> 16) as i16 as f32 / 120.0)),
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_TIMER => note(Ev::Beat),
            WM_POWERBROADCAST => { note(Ev::Power); return LRESULT(1) }
            WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => note(Ev::Screen),
            WM_HOTKEY => note(Ev::Hotkey(wp.0 as i32)),
            WM_CLOSE | WM_ENDSESSION => note(Ev::Quit),
            services::WAKE => {}
            SHOW => note(Ev::Hotkey(KEY_SHOW)),
            TRAY => match lp.0 as u32 & 0xffff { WM_LBUTTONUP | WM_RBUTTONUP | WM_CONTEXTMENU => note(Ev::Tray), 0x401 => note(Ev::TrayKey), _ => {} },
            _ => {
                if m == taskbar_created() { note(Ev::Colors) }
                return DefWindowProcW(h, m, wp, lp);
            }
        }
        LRESULT(0)
    }
}
/// Explorer restarted: the tray icon and the desktop layer must come back.
fn taskbar_created() -> u32 { thread_local! { static M: u32 = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) } } M.with(|m| *m) }

pub fn window(name: PCWSTR, ex: WINDOW_EX_STYLE, style: WINDOW_STYLE, parent: Option<HWND>) -> Result<HWND> {
    unsafe {
        let inst = HINSTANCE(GetModuleHandleW(None)?.0);
        let c = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: w!("Noon"), ..Default::default() };
        RegisterClassExW(&c);
        CreateWindowExW(ex, w!("Noon"), name, style, 0, 0, 1, 1, parent, None, Some(inst), None)
    }
}

/// How finished frames reach the screen.
enum Screen {
    /// Straight from the graphics card, in step with the display.
    Composed { swap: IDXGISwapChain2, back: ID2D1Bitmap1, ready: HANDLE, _dcomp: (IDCompositionDevice, IDCompositionTarget, IDCompositionVisual) },
    /// Through memory. Works everywhere, costs more.
    Layered { cpu: ID2D1Bitmap1, dc: HDC, bits: *mut u8, _bmp: HBITMAP },
}
impl Drop for Screen { fn drop(&mut self) { unsafe { match self { Self::Composed { ready, .. } => { let _ = CloseHandle(*ready); } Self::Layered { dc, _bmp, .. } => { let _ = DeleteDC(*dc); let _ = DeleteObject((*_bmp).into()); } } } } }

/// A window one can draw on, whichever way works on this computer.
pub struct Canvas { pub hwnd: HWND, screen: Screen, out: ID2D1Bitmap1, pub w: u32, pub h: u32 }
impl Drop for Canvas { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }
impl Canvas {
    pub fn new(g: &Gfx, w: u32, h: u32, plain: bool, make: impl Fn(WINDOW_EX_STYLE) -> Result<HWND>) -> Result<Self> {
        let mut made = None;
        if !plain {
            let hwnd = make(WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP)?;
            match Self::composed(g, hwnd, w, h) { Ok(s) => made = Some((hwnd, s)), Err(e) => { crate::app::log(&format!("composition: {e:?}")); unsafe { let _ = DestroyWindow(hwnd); } } }
        }
        let (hwnd, screen) = match made { Some(m) => m, None => (make(WS_EX_LAYERED)?, Self::layered(g, w, h)?) };
        Ok(Self { hwnd, screen, out: g.target(w, h)?, w, h })
    }
    fn composed(g: &Gfx, hwnd: HWND, w: u32, h: u32) -> Result<Screen> {
        unsafe {
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
            let dxgi: IDXGIDevice = g.dev.d3d.cast()?;
            let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let d = DXGI_SWAP_CHAIN_DESC1 { Width: w, Height: h, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, Flags: DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32, ..Default::default() };
            let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let swap: IDXGISwapChain2 = factory.CreateSwapChainForComposition(&g.dev.d3d, &d, None)?.cast()?;
            swap.SetMaximumFrameLatency(1)?;
            let (target, visual) = (dcomp.CreateTargetForHwnd(hwnd, true)?, dcomp.CreateVisual()?);
            visual.SetContent(&swap)?;
            target.SetRoot(&visual)?;
            dcomp.Commit()?;
            let back = g.dc.CreateBitmapFromDxgiSurface(&swap.GetBuffer::<IDXGISurface>(0)?, Some(&props(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)))?;
            Ok(Screen::Composed { ready: swap.GetFrameLatencyWaitableObject(), swap, back, _dcomp: (dcomp, target, visual) })
        }
    }
    fn layered(g: &Gfx, w: u32, h: u32) -> Result<Screen> {
        unsafe {
            let cpu = g.dc.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &props(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW))?;
            let dc = CreateCompatibleDC(None);
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            SelectObject(dc, bmp.into());
            Ok(Screen::Layered { cpu, dc, bits: bits.cast(), _bmp: bmp })
        }
    }
    pub fn show(&self, g: &mut Gfx, paint: impl FnOnce(&mut Gfx)) -> Result<()> {
        unsafe {
            g.dc.SetTarget(if let Screen::Composed { back, .. } = &self.screen { back } else { &self.out });
            g.dc.BeginDraw();
            g.set(shift(0.0, 0.0));
            g.dc.Clear(None);
            paint(g);
            let done = g.dc.EndDraw(None, None);
            g.dc.SetTarget(None);
            done?;
            match &self.screen {
                Screen::Composed { swap, .. } => swap.Present(1, DXGI_PRESENT(0)).ok()?,
                Screen::Layered { cpu, dc, bits, .. } => {
                    cpu.CopyFromBitmap(None, &self.out, None)?;
                    let map = cpu.Map(D2D1_MAP_OPTIONS_READ)?;
                    let row = self.w as usize * 4;
                    for y in 0..self.h as usize { std::ptr::copy_nonoverlapping(map.bits.add(y * map.pitch as usize), bits.add(y * row), row) }
                    cpu.Unmap()?;
                    let (size, zero) = (SIZE { cx: self.w as i32, cy: self.h as i32 }, POINT::default());
                    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                    UpdateLayeredWindow(self.hwnd, None, None, Some(&size), Some(*dc), Some(&zero), COLORREF(0), Some(&blend), ULW_ALPHA)?;
                }
            }
        }
        Ok(())
    }
}

struct Stage { g: Gfx, c: Canvas, inner: ID2D1Bitmap1 }
impl Stage {
    fn new(dev: Rc<Device>, rtl: bool, scale: f32, plain: bool) -> Result<Self> {
        let g = Gfx::new(dev, rtl)?;
        let (w, h) = ((view::W * scale).ceil() as u32, (view::H * scale).ceil() as u32);
        let c = Canvas::new(&g, w, h, plain, |ex| window(w!("Noon"), ex | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, WS_POPUP, None))?;
        let inner = g.target(w, h)?;
        Ok(Self { g, c, inner })
    }
    fn draw(&mut self, m: &Model, d: &Data, now: f64, scale: f32, hits: &mut Vec<Hit>) -> Result<()> {
        unsafe {
            self.g.dc.SetTarget(&self.inner);
            self.g.dc.BeginDraw();
            view::content(&mut self.g, m, d, now, scale, hits);
            self.g.dc.EndDraw(None, None)?;
        }
        let inner = &self.inner;
        self.c.show(&mut self.g, |g| view::compose(g, m, d, inner, scale, (0.0, 0.0)))
    }
}

pub struct Notch {
    stage: Stage, feel: HWND, felt: RECT, dev: Rc<Device>, plain: bool,
    pub m: Model, pub d: Data, hits: Vec<Hit>, at: (f32, f32), last_move: Option<(f32, f32)>,
    scale: f32, mid: i32, top: i32, t0: Instant, last: f64, minute: (u16, u16), art: Option<Pixels>, tag: f32, looks: u32, shown: bool,
    audio: Option<Audio>, orders: Sender<Order>, pub post: Post, news: Receiver<News>, lang: u16, plugged: Option<(u8, bool)>, dirty: bool, front: isize, seen: bool, beat: f64, level: f32, quiet: Option<f64>, gap: Option<f32>,
}

enum Pace { Full, Easy, Until(f64), Sleep }

impl Notch {
    pub fn new(dev: Rc<Device>, rtl: bool, pill: bool, plain: bool) -> Result<Self> {
        let (tx, news) = channel();
        let post = Post(tx);
        let (scale, mid, top) = place();
        let stage = Stage::new(dev.clone(), rtl, scale, plain)?;
        let feel = window(w!("Noon input"), WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED, WS_POPUP, None)?;
        unsafe {
            // Invisible, but still felt by the mouse.
            SetLayeredWindowAttributes(feel, COLORREF(0), 1, LWA_ALPHA)?;
            services::UI.store(feel.0 as isize, std::sync::atomic::Ordering::Relaxed);
            SetCoalescableTimer(Some(feel), BEAT, 300, None, 100);
            if let Err(e) = RegisterHotKey(Some(feel), KEY_OPEN, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32) { crate::app::log(&format!("shortcut: {e:?}")) }
            let _ = RegisterHotKey(Some(feel), KEY_EDIT, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_E.0 as u32);
        }
        let audio = Audio::new(post.clone()).ok();
        let (volume, muted) = audio.as_ref().and_then(|a| a.level()).unwrap_or((0.5, false));
        let battery = services::battery();
        let mut m = Model::new(rtl);
        m.pill = pill;
        m.calm = calm();
        m.aim();
        let d = Data {
            clock: String::new(), date: String::new(), weekday: String::new(), day: String::new(), month: String::new(), hebrew: String::new(), battery, volume, shown_volume: Spring::new(volume), muted,
            lang: Default::default(), media: None, timer: Timer { total: 600.0, left: 600.0, run: false, mode: 0 }, odo: [Spring::new(1.0), Spring::new(0.0), Spring::new(0.0), Spring::new(0.0)],
            eq: [0.0; 5], lyrics: vec![], scroll: Spring::new(0.0), update: None, note: ("check", String::new()), hover: None, down: None,
        };
        let mut n = Self {
            stage, feel, felt: RECT::default(), dev, plain, m, d, hits: vec![], at: (0.0, -99.0), last_move: None, scale, mid, top, t0: Instant::now(), last: 0.0, minute: (99, 99), art: None, tag: 0.0, looks: 0, shown: true,
            audio, orders: services::music(post.clone()), post, news, lang: services::keyboard().unwrap_or(0), plugged: battery, dirty: true, front: 0, seen: false, beat: 0.0, level: 0.0, quiet: None, gap: None,
        };
        n.words();
        n.put()?;
        Ok(n)
    }
    pub fn now(&self) -> f64 { self.t0.elapsed().as_secs_f64() }
    /// Puts both windows where they belong on the main screen.
    fn put(&mut self) -> Result<()> {
        unsafe { SetWindowPos(self.stage.c.hwnd, Some(HWND_TOPMOST), self.mid - self.stage.c.w as i32 / 2, self.top, self.stage.c.w as i32, self.stage.c.h as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW)? }
        self.felt = RECT::default();
        self.touch();
        Ok(())
    }
    /// The part that feels the mouse is always exactly the body, never the empty space around it.
    fn touch(&mut self) {
        let (l, t, w, h) = self.m.bounds();
        let s = self.scale;
        let r = RECT { left: self.mid + (l * s) as i32, top: self.top + (t * s).min(0.0) as i32, right: self.mid + ((l + w) * s) as i32, bottom: self.top + ((t + h) * s) as i32 };
        if r == self.felt { return }
        self.felt = r;
        unsafe { let _ = SetWindowPos(self.feel, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | if self.m.hidden { SWP_HIDEWINDOW } else { SWP_SHOWWINDOW }); }
    }
    pub fn rebuild(&mut self, dev: Rc<Device>) -> Result<()> {
        (self.scale, self.mid, self.top) = place();
        self.dev = dev.clone();
        self.stage = Stage::new(dev, self.m.rtl, self.scale, self.plain)?;
        self.upload();
        self.dirty = true;
        self.put()
    }
    fn upload(&mut self) { if let Some(m) = &mut self.d.media { m.art = self.art.as_ref().and_then(|a| self.stage.g.bitmap(a).ok()) } }

    /// Clock and date, once a minute.
    fn words(&mut self) {
        let n = services::now();
        if (n.h, n.m) == self.minute { return }
        self.minute = (n.h, n.m);
        let (date, he) = (Date { y: n.y, m: n.mo as u32, d: n.d as u32 }, self.m.rtl);
        self.d.clock = format!("{}:{:02}", n.h, n.m);
        self.d.date = date.brief(he);
        self.d.weekday = date.weekday_name(he).into();
        self.d.day = date.d.to_string();
        self.d.month = format!("{} {}", date.month_name(he), date.y);
        self.d.hebrew = if he { date.hebrew() } else { String::new() };
        self.dirty = true;
    }
    pub fn language(&mut self, rtl: bool) { self.m.rtl = rtl; self.stage.g.rtl = rtl; self.minute = (99, 99); self.words(); self.m.aim(); self.dirty = true }
    pub fn pill(&mut self, on: bool) { self.m.pill = on; self.m.aim(); self.dirty = true }
    fn alive(&mut self) { let (now, d) = (self.now(), &self.d); let (a, b) = (d.media.as_ref().is_some_and(|m| m.playing) || self.quiet.is_some_and(|q| now < q), d.timer.active()); self.m.activity(a, b, now) }

    pub fn on(&mut self, e: Ev) {
        let now = self.now();
        let was = (self.m.view, self.m.hidden);
        match e {
            Ev::Move(x, y) => {
                self.at = ((x - self.mid) as f32 / self.scale, (y - self.top) as f32 / self.scale);
                self.m.pointer(Some(self.at), now);
                self.drag();
                let h = self.find();
                if h != self.d.hover { self.d.hover = h; self.dirty = true }
            }
            Ev::Leave => { if !self.m.drag { self.m.pointer(None, now); self.dirty |= self.d.hover.take().is_some() } }
            Ev::Down => {
                self.d.down = self.find();
                self.last_move = Some(self.at);
                match self.d.down {
                    Some(Act::Seek) => { self.m.drag = true; self.drag() }
                    Some(Act::Ruler) => { self.m.drag = true; self.d.timer.run = false; if self.d.timer.mode == 2 { self.d.timer.choose(0) } self.tag = self.d.timer.left / 60.0 }
                    None if !self.m.is_open() => self.m.open(self.m.page, false, now),
                    _ => {}
                }
                self.dirty = true;
            }
            Ev::Up => {
                let was = self.d.down.take();
                if self.m.drag {
                    self.m.drag = false;
                    match was {
                        Some(Act::Seek) => if let Some(m) = &self.d.media { let _ = self.orders.send(Order::Seek(m.pos / m.dur.max(1.0))); },
                        Some(Act::Ruler) => self.d.timer.set(self.tag.round()),
                        _ => {}
                    }
                    // Let go outside the notch: it may close now.
                    let mut p = POINT::default();
                    unsafe { let _ = GetCursorPos(&mut p); }
                    let r = self.felt;
                    if !(p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom) { self.m.inside = true; self.m.pointer(None, now) }
                } else if was.is_some() && was == self.find() { self.act(was.unwrap()) }
                self.last_move = None;
                self.alive();
                self.dirty = true;
            }
            Ev::Wheel(n) => if self.m.is_open() {
                let i = PAGES.iter().position(|p| *p == self.m.page).unwrap_or(0) as i32 - n.signum() as i32;
                if now - self.m.born > 0.25 && let Some(p) = PAGES.get(i as usize) { self.m.open(*p, false, now) }
            } else if let Some(a) = &self.audio { a.set(self.d.volume + n * 0.04) },
            Ev::Hotkey(k @ (KEY_OPEN | KEY_SHOW)) => if self.m.is_open() { if k == KEY_OPEN { self.shut() } } else { self.m.open(self.m.page, true, now); unsafe { let _ = RegisterHotKey(Some(self.feel), KEY_ESC, MOD_NOREPEAT, VK_ESCAPE.0 as u32); } },
            Ev::Hotkey(KEY_ESC) => self.shut(),
            Ev::Power => {
                let b = services::battery();
                self.d.battery = b;
                if let (Some((_, was)), Some((v, is))) = (self.plugged, b) {
                    if is != was { self.m.hud(if is { Hud::Charge } else { Hud::Unplugged }, now) } else if !is && v <= 20 && self.plugged.unwrap().0 > 20 { self.m.hud(Hud::LowBattery, now) }
                }
                self.plugged = b;
                self.dirty = true;
            }
            Ev::Beat => self.beat(now),
            Ev::Screen => if place() != (self.scale, self.mid, self.top) && let Err(e) = self.rebuild(self.dev.clone()) { crate::app::log(&format!("screen change: {e:?}")) },
            _ => {}
        }
        self.dirty |= self.m.moving(now) || was != (self.m.view, self.m.hidden);
        self.touch();
    }
    /// A few passing words.
    pub fn say(&mut self, icon: &'static str, words: String) { let now = self.now(); self.d.note = (icon, words); self.m.hud(Hud::Note, now); self.dirty = true }
    fn shut(&mut self) { let now = self.now(); self.m.close(now); unsafe { let _ = UnregisterHotKey(Some(self.feel), KEY_ESC); } }
    fn find(&self) -> Option<Act> {
        if !self.m.is_open() && self.m.view != View::Hud(Hud::Update) { return None }
        let (x, y) = (self.at.0 + view::W / 2.0, self.at.1);
        self.hits.iter().rev().find(|h| x >= h.x && x < h.x + h.w && y >= h.y && y < h.y + h.h).map(|h| h.act)
    }
    fn drag(&mut self) {
        if !self.m.drag { return }
        match self.d.down {
            Some(Act::Seek) => if let (Some(m), Some(h)) = (&mut self.d.media, self.hits.iter().find(|h| h.act == Act::Seek)) { m.pos = ((self.at.0 + view::W / 2.0 - h.x - 4.0) / (h.w - 8.0)).clamp(0.0, 1.0) * m.dur },
            Some(Act::Ruler) => if let Some(p) = self.last_move && p != self.at { self.tag = (self.tag - (self.at.0 - p.0) / 11.0).clamp(1.0, 90.0); self.d.timer.total = self.tag * 60.0; self.d.timer.left = self.d.timer.total; self.last_move = Some(self.at) },
            _ => {}
        }
        self.dirty = true;
    }
    fn act(&mut self, a: Act) {
        let now = self.now();
        match a {
            Act::Go(p) => self.m.open(p, false, now),
            Act::Play => { if let Some(m) = &mut self.d.media { m.playing = !m.playing } let _ = self.orders.send(Order::Toggle); }
            Act::Next => { let _ = self.orders.send(Order::Next); }
            Act::Prev => { let _ = self.orders.send(Order::Prev); }
            Act::Timer => { let t = &mut self.d.timer; if t.left <= 0.0 { t.left = t.total } t.run = !t.run }
            Act::Mode(m) => self.d.timer.choose(m),
            Act::Seek | Act::Ruler => {}
            Act::Update => note(Ev::Update),
        }
    }
    /// Three times a second: the few things Windows has no message for.
    fn beat(&mut self, now: f64) {
        self.words();
        unsafe {
            let h = GetForegroundWindow();
            if h.0 as isize != self.front {
                self.front = h.0 as isize;
                // Another window may have climbed above us.
                for w in [self.stage.c.hwnd, self.feel] { let _ = SetWindowPos(w, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER); }
            }
            let full = fullscreen(h);
            if full != self.m.hidden {
                self.m.hidden = full;
                if full { self.shut() }
                self.m.aim();
                self.felt = RECT::default();
            }
            // Opened from the keyboard: a click anywhere else closes it.
            let click = GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 1 != 0;
            if click && self.m.is_open() && !self.m.inside && !self.m.drag { self.shut() }
        }
        if let Some(l) = services::keyboard() && l != self.lang {
            if self.lang != 0 {
                self.d.lang = (services::language(self.lang), services::language(l));
                self.m.hud(Hud::Lang, now);
            }
            self.lang = l;
        }
        if self.quiet.is_some_and(|q| now >= q) { self.quiet = None; self.alive() }
        self.prove(now);
    }
    /// Looks at the real screen once after the start: is the notch truly there? If not, draws it the simple way.
    fn prove(&mut self, now: f64) {
        if self.looks > 3 || self.plain || now < 1.5 || self.m.hidden || !matches!(self.m.view, View::Rest(Rest::Idle | Rest::Music)) || now - self.m.born < 1.0 { return }
        let dark = unsafe {
            let dc = GetDC(None);
            let y = self.top + ((self.m.y.v + self.m.h.v - 5.0) * self.scale) as i32;
            let n = [-40.0f32, 0.0, 40.0].iter().filter(|x| { let c = GetPixel(dc, self.mid + (**x * self.scale) as i32, y).0; [0, 8, 16].iter().all(|s| (c >> s) & 255 < 40) }).count();
            ReleaseDC(None, dc);
            n == 3
        };
        if dark { self.looks = 9; return }
        self.looks += 1;
        if self.looks == 4 { crate::app::log("the notch did not show; drawing it the simple way"); self.plain = true; if let Err(e) = self.rebuild(self.dev.clone()) { crate::app::log(&format!("{e:?}")) } }
    }
    fn hear(&mut self) {
        while let Ok(n) = self.news.try_recv() {
            let now = self.now();
            self.dirty = true;
            match n {
                News::Volume(v, mute) => {
                    let new = (v - self.d.volume).abs() > 0.002 || mute != self.d.muted;
                    (self.d.volume, self.d.muted) = (v, mute);
                    self.d.shown_volume.tune(0.22, 1.0);
                    self.d.shown_volume.to(v);
                    if new { self.m.hud(Hud::Volume, now) }
                }
                News::Device => if let Some(a) = &mut self.audio { a.follow(); if let Some((v, m)) = a.level() { (self.d.volume, self.d.muted) = (v, m); self.d.shown_volume = Spring::new(v) } },
                News::Update(crate::update::Found::Ready(v)) => if self.d.update.as_ref() != Some(&v) { self.d.update = Some(v); self.m.hud(Hud::Update, now) },
                News::Update(crate::update::Found::Newest) => { let v = noon::release::VERSION; self.say("check", if self.m.rtl { format!("הגרסה הכי חדשה, {v}") } else { format!("Up to date, {v}") }) }
                News::Update(crate::update::Found::Failed) => self.say("globe", if self.m.rtl { "לא הצלחתי לבדוק כרגע" } else { "Could not check right now" }.into()),
                News::Music(None) => { self.d.media = None; self.art = None; self.quiet = None; self.alive() }
                News::Music(Some(t)) => {
                    if t.new { self.art = None }
                    if let Some(a) = &t.art { self.art = self.dev.decode(a, 480).ok() }
                    let was = self.d.media.as_ref().is_some_and(|m| m.playing);
                    let tint = self.art.as_ref().map_or(hex(0x8fb4ff, 1.0), |a| a.accent());
                    let pos = if self.m.drag { self.d.media.as_ref().map_or(t.pos, |m| m.pos) } else { t.pos };
                    self.d.media = Some(Media { title: t.title, artist: t.artist, pos, dur: t.dur, playing: t.playing, art: None, tint });
                    self.upload();
                    // Paused: keep the cover on show for a while, then let it go.
                    self.quiet = if t.playing { None } else if was { Some(now + 12.0) } else { self.quiet };
                    self.alive();
                }
            }
        }
        self.touch();
    }
    fn pace(&self) -> Pace {
        if self.dirty { return Pace::Full }
        let music = self.d.media.as_ref().is_some_and(|m| m.playing);
        if self.m.hidden { return Pace::Sleep }
        let shown = matches!(self.m.view, View::Rest(Rest::Music) | View::Page(Page::Home | Page::Music));
        if music && shown || self.level > 0.01 && self.m.view == View::Rest(Rest::Music) { return Pace::Easy }
        let now = self.now();
        let mut t = self.m.next();
        if self.d.timer.run { let n = now + 0.05f64.max((self.d.timer.left % 1.0) as f64 + 0.01); t = Some(t.map_or(n, |t| t.min(n))) }
        t.map_or(Pace::Sleep, Pace::Until)
    }
    /// Moves everything on by the time that really passed, and draws it.
    fn frame(&mut self) -> Result<()> {
        let now = self.now();
        let step = (now - self.last).min(0.05) as f32;
        self.gap = (self.dirty && self.seen).then_some((now - self.last) as f32 * 1000.0);
        self.last = now;
        let mut moving = self.m.tick(now, step);
        if self.d.timer.tick((now - self.beat) as f32) { self.m.hud(Hud::TimerDone, now); self.alive(); moving = true; unsafe { let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK); } }
        if let Some(m) = &mut self.d.media && m.playing && !self.m.drag { m.pos = if m.dur > 0.0 { (m.pos + (now - self.beat) as f32).min(m.dur) } else { m.pos + (now - self.beat) as f32 } }
        self.beat = now;
        // The big digits roll, always the short way round.
        let s = self.d.timer.shown() as u32;
        for (i, d) in [s / 600 % 10, s / 60 % 10, s / 10 % 6, s % 10].into_iter().enumerate() {
            let o = &mut self.d.odo[i];
            let delta = (d as f32 - o.t).rem_euclid(10.0);
            if delta.abs() > 0.01 && delta < 9.99 { let t = o.t + if delta > 5.0 { delta - 10.0 } else { delta }; o.tune(0.36, 0.86); o.to(t) }
            o.step(step);
            if o.rest(0.004) { o.snap() } else if self.m.view == View::Page(Page::Focus) { moving = true }
        }
        self.d.shown_volume.step(step);
        if self.d.shown_volume.rest(0.002) { self.d.shown_volume.snap() } else { moving = true }
        if self.m.view == View::Rest(Rest::Music) {
            let on = self.d.media.as_ref().is_some_and(|m| m.playing);
            let loud = if on { self.audio.as_ref().map_or(0.0, |a| a.loud()).sqrt() } else { 0.0 };
            self.level += (loud - self.level) * (1.0 - (-step / if loud > self.level { 0.03 } else { 0.16 }).exp());
            for (i, b) in self.d.eq.iter_mut().enumerate() {
                let w = 0.62 + 0.38 * ((now * [7.3, 9.1, 11.7, 8.3, 10.1][i] + i as f64 * 1.7).sin() as f32) * [0.8, 0.9, 1.0, 0.9, 0.8][i];
                *b = (self.level * 1.15 * w).clamp(0.0, 1.0);
            }
        }
        self.touch();
        self.dirty = moving;
        // Nothing of ours stays above a film or a game, not even an empty window.
        let show = !(self.m.hidden && !moving);
        if show != self.shown { self.shown = show; unsafe { let _ = ShowWindow(self.stage.c.hwnd, if show { SW_SHOWNA } else { SW_HIDE }); } }
        let r = self.stage.draw(&self.m, &self.d, now, self.scale, &mut self.hits);
        // The buttons may have moved under a resting mouse.
        let h = if self.m.inside { self.find() } else { None };
        if h != self.d.hover && !self.m.drag { self.d.hover = h; self.dirty = true }
        self.seen = true;
        r
    }
    pub fn how(&self) -> &'static str { if matches!(self.stage.c.screen, Screen::Composed { .. }) { "composition" } else { "layered" } }
    pub fn simpler(&mut self) { self.stage.g.stop_blur(); self.dirty = true }
    pub fn blurs(&self) -> bool { self.stage.g.can_blur() }
    /// Milliseconds between the last two frames of one movement.
    pub fn took(&mut self) -> Option<f32> { self.gap.take() }
    pub fn feel(&self) -> HWND { self.feel }
    pub fn scale(&self) -> f32 { self.scale }
}

/// Scale, centre and top of the main screen.
fn place() -> (f32, i32, i32) {
    unsafe {
        let m = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut i);
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        (x as f32 / 96.0, (i.rcMonitor.left + i.rcMonitor.right) / 2, i.rcMonitor.top)
    }
}
/// The user asked Windows for less motion.
fn calm() -> bool {
    let mut on = windows::core::BOOL(1);
    unsafe { let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&mut on as *mut windows::core::BOOL).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
    !on.as_bool()
}
pub fn class_of(h: HWND) -> String { let mut b = [0u16; 128]; let n = unsafe { GetClassNameW(h, &mut b) }; String::from_utf16_lossy(&b[..n.max(0) as usize]) }
/// A film, a game or a presentation covers the main screen. The desktop itself does not count.
fn fullscreen(h: HWND) -> bool {
    unsafe {
        if h.is_invalid() || !IsWindowVisible(h).as_bool() { return false }
        let mut r = RECT::default();
        let m = MonitorFromWindow(h, MONITOR_DEFAULTTONULL);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if m != MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) || GetWindowRect(h, &mut r).is_err() || !GetMonitorInfoW(m, &mut i).as_bool() { return false }
        let s = i.rcMonitor;
        if r.left > s.left || r.top > s.top || r.right < s.right || r.bottom < s.bottom { return false }
        // A maximised window with a title bar is not a film, even when the taskbar hides itself.
        if GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 { return false }
        !matches!(class_of(h).as_str(), "Progman" | "WorkerW" | "Noon" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame" | "ForegroundStaging")
    }
}

/// The loop. `other` gets every note first and may ask to be called again after so many seconds.
pub fn run(n: &mut Notch, mut other: impl FnMut(&mut Notch, &[Ev]) -> Option<f64>) -> Result<()> {
    let mut ready = false;
    let mut last = -1.0f64;
    loop {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT { return Ok(()) }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let ev = noted();
        for e in &ev { if matches!(e, Ev::Quit) { return Ok(()) } n.on(*e) }
        n.hear();
        let again = other(n, &ev);
        let now = n.now();
        let pace = n.pace();
        let due = match pace { Pace::Full => true, Pace::Easy => now - last >= 0.030, Pace::Until(t) => now >= t, Pace::Sleep => false };
        if due && ready {
            last = now;
            // Woken after a rest: do not count the sleep as motion.
            if matches!(pace, Pace::Full) && now - n.last > 0.1 { n.last = now - 0.008; n.seen = false }
            n.frame()?;
            ready = false;
        }
        let now = n.now();
        let mut wait = match n.pace() { Pace::Full => 0.1, Pace::Easy => (last + 0.030 - now).max(0.0), Pace::Until(t) => (t - now).max(0.0), Pace::Sleep => 1e6 };
        if let Some(a) = again { wait = wait.min(a) }
        let ms = if wait > 1e5 { u32::MAX } else { (wait * 1000.0).ceil() as u32 };
        unsafe {
            match (&n.stage.c.screen, ready) {
                (Screen::Composed { ready: h, .. }, false) => { if MsgWaitForMultipleObjectsEx(Some(&[*h]), ms.min(1000), QS_ALLINPUT, MWMO_INPUTAVAILABLE) == WAIT_OBJECT_0 { ready = true } }
                (Screen::Layered { .. }, false) => { if DwmFlush().is_err() { std::thread::sleep(std::time::Duration::from_millis(8)) } ready = true }
                _ => { if ms > 0 { MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE); } }
            }
        }
    }
}

// ---------- tray ----------
pub fn tray(h: HWND, add: bool) {
    unsafe {
        let mut d = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP, uCallbackMessage: TRAY, ..Default::default() };
        if !add { let _ = Shell_NotifyIconW(NIM_DELETE, &d); return }
        // Windows picks the drawing made for this very size.
        let (inst, size) = (GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).ok(), GetSystemMetrics(SM_CXSMICON));
        d.hIcon = LoadImageW(inst, PCWSTR(1 as _), IMAGE_ICON, size, size, LR_SHARED).map(|h| HICON(h.0)).unwrap_or_default();
        for (i, c) in "Noon".encode_utf16().enumerate() { d.szTip[i] = c }
        let _ = Shell_NotifyIconW(NIM_ADD, &d);
    }
}
pub enum Item<'a> { Do(usize, &'a str, bool), Line, More(&'a str, Vec<Item<'a>>) }
unsafe fn build(items: &[Item]) -> Result<HMENU> {
    unsafe {
        let m = CreatePopupMenu()?;
        let z = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        for i in items {
            match i {
                Item::Do(id, t, on) => AppendMenuW(m, MF_STRING | if *on { MF_CHECKED } else { MF_UNCHECKED }, *id, PCWSTR(z(t).as_ptr()))?,
                Item::Line => AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null())?,
                Item::More(t, sub) => AppendMenuW(m, MF_POPUP, build(sub)?.0 as usize, PCWSTR(z(t).as_ptr()))?,
            }
        }
        Ok(m)
    }
}
/// Shows a menu at the mouse and returns what was chosen.
pub fn menu(h: HWND, items: &[Item], rtl: bool) -> usize {
    unsafe {
        let Ok(m) = build(items) else { return 0 };
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(h);
        let r = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON).0 | if rtl { TPM_LAYOUTRTL.0 } else { 0 }, p.x, p.y, h, None);
        let _ = DestroyMenu(m);
        r.0 as usize
    }
}
