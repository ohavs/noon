//! The depth clock: a layer between the wallpaper and the desktop icons.
//! Windows has no official door there, so there are several ways in, and after each one we look at the screen to know whether it really shows.
use crate::gfx::*;
use crate::picture::{self, Cut, Ready};
use crate::win;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use noon::dates::Date;
use noon::editor::{Spot, pin};
use noon::layout::{self, Desk, Element, Frame, Kind, Rect};
use noon::raster::{Raster, lay};
use noon::scene::{self, Look};
use noon::shape::Seg;
use noon::tone::{self, Tone};
use std::ffi::c_void;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dwm::{DWMWINDOWATTRIBUTE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, IUnknown, Interface, Ref, Result, implement, w};
use windows_numerics::Vector2;

/// The user's own wallpaper, or one of our backgrounds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pic { Own, Scene(&'static str) }
impl Pic { pub fn scene(self) -> Option<&'static scene::Scene> { match self { Self::Own => None, Self::Scene(id) => scene::scene(id) } } }
/// Still: a few plain windows, no graphics card, almost no memory. Moving: near and far things follow the mouse, at the price of keeping the card awake.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way { Still, Moving }

/// The picture taken apart: what is behind the clock and what stands in front of it. And how light and warmth change the colour of letters.
pub struct Apart { pub back: Pixels, pub front: Option<Pixels>, pub mask: Option<(Vec<u8>, usize, usize)>, pub summit: f32, pub focus: (f32, f32), pub tone: ([f32; 3], f32), pub home: Desk }

impl Apart {
    pub fn load(dev: &Pics, pic: Pic, look: &Look, doc: &Desk, max: u32) -> Result<Self> {
        let Some(s) = pic.scene() else { return Ok(Self { back: dev.decode_file(&wallpaper(), max)?, front: None, mask: None, summit: 0.4, focus: (0.5, 0.5), tone: ([1.0; 3], 1.0), home: Desk::default() }) };
        let (all, over, c) = picture::apart(dev, s, look, clock_x(doc), max).map_err(|e| windows::core::Error::new(E_FAIL, e))?;
        let (w, h) = c.full();
        let back = scene::behind(&all, &over, w, h);
        drop(all);
        let front = scene::Sheet { w, h, n: 4, data: over };
        // A small copy answers "how much is hidden" quickly.
        let small = front.small(320, 180).data.chunks_exact(4).map(|p| p[3]).collect();
        let px = |data| Pixels { w: w as u32, h: h as u32, data };
        Ok(Self { back: px(back), summit: scene::summit(&front.data, w), front: Some(px(front.data)), mask: Some((small, 320, 180)), focus: s.focus(), tone: (scene::grade(look), s.alpha()), home: picture::home(s, doc) })
    }
}
/// Where the clock stands across the picture.
pub fn clock_x(d: &Desk) -> f32 { d.els.iter().find(|e| e.kind == Kind::Clock).and_then(|e| e.at).map_or(0.5, |a| a.0) }
/// Path of the picture the user has now.
pub fn wallpaper() -> String {
    let mut b = [0u16; 520];
    unsafe { let _ = SystemParametersInfoW(SPI_GETDESKWALLPAPER, b.len() as u32, Some(b.as_mut_ptr().cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)])
}

/// The one colour of Windows' own wallpaper. Without a picture, the plain colour that shows instead.
pub fn hue() -> Tone {
    match Pics::new().and_then(|d| d.decode_file(&wallpaper(), 160)) {
        Ok(p) => tone::of(&p.data),
        Err(_) => { let c = unsafe { GetSysColor(COLOR_BACKGROUND) }; tone::of(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]) }
    }
}
/// White letters in that colour.
pub fn dyed(t: &Tone) -> [f32; 3] { t.at(0.95, 0.7, 0.0) }

/// What stands where, and in which words. Knows letters but no drawing.
pub struct Plan { pub ty: Rc<Type>, pub doc: Desk, pub frame: Frame, pub summit: f32, pub he: bool, pub unit: f32, pub time: (u16, u16), pub date: Date, pub tone: ([f32; 3], f32), pub home: Desk,
    /// White letters get this instead: the colour of the picture, when that is wanted.
    pub tint: Option<[f32; 3]> }
impl Plan {
    /// Fonts this arrangement needs.
    pub fn fonts(doc: &Desk) -> Vec<&'static str> { doc.els.iter().map(|e| e.font).collect() }
    pub fn words(&self, e: &Element) -> String {
        match e.kind {
            Kind::Clock => format!("{}:{:02}", self.time.0, self.time.1),
            Kind::Date => self.date.write(e.format, self.he),
            Kind::Text => if e.text.trim().is_empty() { if self.he { "טקסט".into() } else { "Text".into() } } else { e.text.clone() },
        }
    }
    fn ink(&self, e: &Element, px: f32) -> Option<(IDWriteTextLayout, [f32; 4])> {
        // An English date in a face without Latin digits would look broken; clock-only faces draw only the clock.
        let f = layout::face(e.font);
        self.ty.face(if f.digits_only && e.kind != Kind::Clock { "gs" } else { f.id }, f.track, &self.words(e), px)
    }
    /// The colour letters really get: the light of the picture falls on them too, unless they lie above everything.
    pub fn color(&self, e: &Element) -> Rgba { let c = match self.tint { Some([r, g, b]) if e.color == 0xffffff => [r, g, b, 1.0], _ => hex(e.color, 1.0) }; if e.front { return c } let (t, a) = self.tone; [(c[0] * t[0]).min(1.0), (c[1] * t[1]).min(1.0), (c[2] * t[2]).min(1.0), a] }
    /// Writes everything on a finished picture in memory, as wide and high as the screen this plan is for. `over`: what stands in front of letters.
    pub fn write(&self, out: &mut [u8], over: &[u8]) -> Result<()> {
        let (w, h) = (self.frame.sw as usize, self.frame.sh as usize);
        for front in [false, true] { for e in self.doc.els.iter().filter(|e| e.on && e.front == front) {
            let (x, y, px) = self.spot(e);
            let Some((l, i)) = self.ink(e, px) else { continue };
            let b = Rect::around(x, y, i[2], i[3]);
            let (x0, y0, x1, y1) = ((b.l - 2.0).max(0.0) as usize, (b.t - 2.0).max(0.0) as usize, ((b.r + 2.0).max(0.0) as usize).min(w), ((b.b + 2.0).max(0.0) as usize).min(h));
            if x1 <= x0 || y1 <= y0 { continue }
            let mut paint = Raster::new(x1 - x0, y1 - y0);
            paint.path(&outline(&l, b.l - i[0] - x0 as f32, b.t - i[1] - y0 as f32)?, 1.0, 0.0, 0.0);
            let c = self.color(e);
            for (k, cover) in paint.cover().chunks_exact(x1 - x0).enumerate() {
                let at = ((y0 + k) * w + x0) * 4..((y0 + k) * w + x1) * 4;
                if front { lay(&mut out[at], cover, c, None) } else { scene::letters(&mut out[at.clone()], &over[at], cover, [c[0], c[1], c[2]], c[3]) }
            }
        } }
        Ok(())
    }
    /// Centre and letter size on screen.
    pub fn spot(&self, e: &Element) -> (f32, f32, f32) {
        let size = |e: &Element, px: f32| self.ink(e, px).map_or((px, px), |i| (i.1[2], i.1[3]));
        let (x, y, px) = layout::place(&self.doc, e, &self.frame, self.summit, 50.0 * self.unit, &size);
        // A clock nobody moved fits itself to screens of other shapes: not wider than the screen, and with room for the date.
        if e.kind != Kind::Clock || e.at.is_none() || !self.home.els.iter().any(|h| h.kind == Kind::Clock && h.at == e.at && h.font == e.font) { return (x, y, px) }
        let (w, h) = size(e, px);
        let k = (self.frame.sw * 0.92 / w.max(1.0)).min(1.0);
        (x, y.max(self.frame.y + self.least(h * k) * self.frame.h), px * k)
    }
    /// How high the clock may stand with the date above it: the least y on the picture. Nothing to mind when the date is off or has a place of its own. `h`: how high the clock is on screen.
    fn least(&self, h: f32) -> f32 { if self.doc.els.iter().any(|e| e.kind == Kind::Date && e.on && e.at.is_none()) { layout::room(&self.frame, 50.0 * self.unit, h) } else { 0.0 } }
    pub fn room(&self) -> f32 { self.doc.els.iter().find(|e| e.kind == Kind::Clock).map_or(0.0, |c| self.least(self.bounds(c).h())) }
    /// What the eye sees of an element, on screen.
    pub fn bounds(&self, e: &Element) -> Rect { let (x, y, px) = self.spot(e); let i = self.ink(e, px).map_or([0.0; 4], |i| i.1); Rect::around(x, y, i[2], i[3]) }
    pub fn spots(&self) -> Vec<Spot> { self.doc.els.iter().filter(|e| e.on).map(|e| { let (x, y, px) = self.spot(e); let i = self.ink(e, px).map_or([0.0; 4], |i| i.1); Spot { id: e.id, r: Rect::around(x, y, i[2], i[3]), px } }).collect() }
}

/// Paints the desktop with the graphics card: for the edit screen, for the moving layer and for pictures.
pub struct Painter { pub hue: Tone, pub g: Gfx, pub back: ID2D1Bitmap1, pub front: Option<ID2D1Bitmap1>, mask: Option<(Vec<u8>, usize, usize)>, pub plan: Plan }
impl std::ops::Deref for Painter { type Target = Plan; fn deref(&self) -> &Plan { &self.plan } }
impl std::ops::DerefMut for Painter { fn deref_mut(&mut self) -> &mut Plan { &mut self.plan } }
impl Painter {
    pub fn new(dev: Rc<Device>, scene: Apart, size: (f32, f32), unit: f32, doc: Desk, he: bool) -> Result<Self> {
        let ty = dev.ty.clone();
        let g = Gfx::new(dev, he)?;
        let back = g.bitmap(&scene.back)?;
        let front = match &scene.front { Some(f) => Some(g.bitmap(f)?), None => None };
        let frame = Frame::cover((scene.back.w as f32, scene.back.h as f32), size, scene.focus);
        Ok(Self { hue: tone::of(&scene.back.data), g, back, front, mask: scene.mask, plan: Plan { ty, doc, frame, summit: scene.summit, he, unit, time: (10, 42), date: Date { y: 2026, m: 12, d: 23 }, tone: scene.tone, home: scene.home, tint: None } })
    }
    pub fn text(&self, front: bool) {
        for e in self.doc.els.iter().filter(|e| e.on && e.front == front) {
            let (x, y, px) = self.spot(e);
            if let Some((l, i)) = self.ink(e, px) { self.g.face_at(&l, x - i[2] / 2.0 - i[0], y - i[3] / 2.0 - i[1], self.color(e)) }
        }
    }
    pub fn picture(&self, b: &ID2D1Bitmap1) { let f = &self.frame; self.g.image(b, f.x, f.y, f.w, f.h) }
    /// Picture layers at screen size, so moving things around stays quick.
    pub fn layers(&mut self) -> Result<(ID2D1Bitmap1, Option<ID2D1Bitmap1>)> {
        let f = self.plan.frame;
        let g = &mut self.g;
        let mut one = |b: &ID2D1Bitmap1| -> Result<ID2D1Bitmap1> {
            let t = g.target(f.sw as u32, f.sh as u32)?;
            unsafe { g.dc.SetTarget(&t); g.dc.BeginDraw(); g.set(shift(0.0, 0.0)); g.dc.Clear(None); g.image(b, f.x, f.y, f.w, f.h); g.dc.EndDraw(None, None)?; g.dc.SetTarget(None); }
            Ok(t)
        };
        let (b, f) = (self.back.clone(), self.front.clone());
        Ok((one(&b)?, match f { Some(f) => Some(one(&f)?), None => None }))
    }
    /// The element's own shape, as small as the small mask: coverage, width, and its left edge there.
    fn small(&mut self, e: &Element) -> Option<(Vec<u8>, usize, i32, f32)> {
        let (_, mw, _) = self.mask.as_ref()?;
        let k = *mw as f32 / self.frame.w;
        let (x, _, px) = self.spot(e);
        let (l, i) = self.ink(e, px)?;
        let (w, h) = (((i[2] * k).ceil() as u32 + 2).min(2000), ((i[3] * k).ceil() as u32 + 2).min(2000));
        let t = self.g.target(w, h).ok()?;
        unsafe {
            self.g.dc.SetTarget(&t);
            self.g.dc.BeginDraw();
            self.g.dc.Clear(None);
            self.g.set(m(k, 0.0, 0.0, k, 1.0, 1.0));
            self.g.face_at(&l, -i[0], -i[1], WHITE);
            self.g.dc.EndDraw(None, None).ok()?;
            self.g.dc.SetTarget(None);
        }
        let v = self.read(&t, w, h).ok()?.chunks_exact(4).map(|c| c[3]).collect();
        Some((v, w as usize, ((x - i[2] / 2.0 - self.frame.x) * k) as i32 - 1, i[3]))
    }
    /// How much of an element the front object hides, 0..1. None when nothing stands in front.
    pub fn hidden(&mut self, id: u32) -> Option<f32> {
        let e = self.doc.get(id)?.clone();
        if e.front { return None }
        let (ink, w, x, h) = self.small(&e)?;
        let (mask, mw, mh) = self.mask.as_ref()?;
        let y = ((self.spot(&e).1 - h / 2.0 - self.frame.y) * *mw as f32 / self.frame.w) as i32 - 1;
        Some(layout::hidden(&ink, w, x, y, mask, *mw, *mh))
    }
    /// Moves an element up or down until the front object hides this much of it.
    pub fn hide(&mut self, id: u32, want: f32) {
        let Some(e) = self.doc.get(id).cloned() else { return };
        let Some((ink, w, x, h)) = self.small(&e) else { return };
        let Some((mask, mw, mh)) = self.mask.as_ref() else { return };
        let (cx, _, px) = self.spot(&e);
        let (f, k) = (self.frame, *mw as f32 / self.frame.w);
        let mut best = (f32::MAX, 0.0);
        for i in 0..=180 {
            let cy = f.sh * (0.06 + i as f32 * 0.005);
            let d = (layout::hidden(&ink, w, x, ((cy - h / 2.0 - f.y) * k) as i32 - 1, mask, *mw, *mh) - want).abs();
            if d < best.0 - 0.002 { best = (d, cy) }
        }
        if let Some(e) = self.doc.get_mut(id) { e.at = Some(pin(&f, cx, best.1, px)) }
    }
    /// Everything in one picture, `k` times the real size.
    pub fn flat(&mut self, k: f32) -> Result<(ID2D1Bitmap1, u32, u32)> {
        let (w, h) = (((self.frame.sw * k) as u32).max(1), ((self.frame.sh * k) as u32).max(1));
        let t = self.g.target(w, h)?;
        unsafe {
            self.g.dc.SetTarget(&t);
            self.g.dc.BeginDraw();
            self.g.set(m(k, 0.0, 0.0, k, 0.0, 0.0));
            self.picture(&self.back);
            self.text(false);
            if let Some(f) = &self.front { self.picture(f) }
            self.text(true);
            self.g.dc.EndDraw(None, None)?;
            self.g.dc.SetTarget(None);
        }
        Ok((t, w, h))
    }
    pub fn read(&self, b: &ID2D1Bitmap1, w: u32, h: u32) -> Result<Vec<u8>> {
        unsafe {
            let cpu = self.g.dc.CreateBitmap(windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U { width: w, height: h }, None, 0, &props(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW))?;
            cpu.CopyFromBitmap(None, b, None)?;
            let map = cpu.Map(D2D1_MAP_OPTIONS_READ)?;
            let mut v = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h { v.extend_from_slice(std::slice::from_raw_parts(map.bits.add((y * map.pitch) as usize), w as usize * 4)) }
            cpu.Unmap()?;
            Ok(v)
        }
    }
}

// ---------- the way behind the icons ----------
#[derive(Clone)]
pub struct Place { pub parent: HWND, pub under: Option<HWND>, pub raised: bool, pub tree: String }

fn child(p: HWND, class: windows::core::PCWSTR) -> Option<HWND> { unsafe { FindWindowExW(Some(p), None, class, None).ok().filter(|h| !h.is_invalid()) } }

/// Finds where a window can live between the wallpaper and the icons.
pub fn find_place() -> Option<Place> {
    unsafe {
        let progman = FindWindowW(w!("Progman"), None).ok()?;
        // Asks Explorer to split the wallpaper from the icons. It answers at once when that is already done.
        for (wp, lp) in [(0xD, 0), (0xD, 1), (0, 0)] { SendMessageTimeoutW(progman, 0x052C, WPARAM(wp), LPARAM(lp), SMTO_NORMAL, 1000, None); }
        let raised = GetWindowLongW(progman, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP.0 != 0;
        let icons = child(progman, w!("SHELLDLL_DefView"));
        let mut tree = format!("Progman {:x} raised={raised}\n", progman.0 as usize);
        walk(progman, 1, &mut tree);
        if raised && let Some(i) = icons { return Some(Place { parent: progman, under: Some(i), raised: true, tree }) }
        // Until 24H2: the icons sit in one window, the wallpaper in the next one below it.
        struct Look { behind: Option<HWND>, tree: String }
        unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
            unsafe {
                let s = &mut *(l.0 as *mut Look);
                if win::class_of(h) == "WorkerW" { s.tree += &format!("WorkerW {:x} visible={}\n", h.0 as usize, IsWindowVisible(h).as_bool()); walk(h, 1, &mut s.tree) }
                if child(h, w!("SHELLDLL_DefView")).is_some() { s.behind = FindWindowExW(None, Some(h), w!("WorkerW"), None).ok().filter(|h| !h.is_invalid()) }
            }
            true.into()
        }
        let mut s = Look { behind: None, tree };
        let _ = EnumWindows(Some(each), LPARAM(&mut s as *mut Look as isize));
        match (s.behind, icons) {
            (Some(p), _) => Some(Place { parent: p, under: None, raised: false, tree: s.tree }),
            // The icons are still inside Progman: right below them is good too.
            (None, Some(i)) => Some(Place { parent: progman, under: Some(i), raised: false, tree: s.tree }),
            _ => Some(Place { parent: progman, under: None, raised: false, tree: s.tree }),
        }
    }
}
fn walk(p: HWND, depth: usize, out: &mut String) {
    unsafe {
        let mut c = GetWindow(p, GW_CHILD).unwrap_or_default();
        let mut n = 0;
        while !c.is_invalid() && n < 24 {
            let (mut r, st) = (RECT::default(), GetWindowLongW(c, GWL_EXSTYLE) as u32);
            let _ = GetWindowRect(c, &mut r);
            *out += &format!("{}{} {:x} ex={st:x} visible={} {}x{}\n", "  ".repeat(depth), win::class_of(c), c.0 as usize, IsWindowVisible(c).as_bool(), r.right - r.left, r.bottom - r.top);
            if depth < 3 { walk(c, depth + 1, out) }
            c = GetWindow(c, GW_HWNDNEXT).unwrap_or_default();
            n += 1;
        }
    }
}

const PAINTED: isize = 1;
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_ERASEBKGND => LRESULT(1),
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        // Nobody asks a window for paint that still has it.
        // While we move things ourselves, our own coming and going over one another is no loss.
        WM_PAINT => unsafe { let _ = ValidateRect(Some(h), None); if GetWindowLongPtrW(h, GWLP_USERDATA) == PAINTED && OURS.load(Ordering::SeqCst) == 0 { win::lost() } LRESULT(0) },
        _ => unsafe { DefWindowProcW(h, m, wp, lp) },
    }
}

// ---------- a thread that is always ready ----------
// Windows ties the mouse of a window to that of the window it lies in, and ours lie in one of Explorer's. As long as the thread that owns them is busy, the mouse of
// everything tied to it waits. So they belong to a thread that does nothing else, and even that one is untied again right away: Noon and the mouse have nothing to do with each other.
static OURS: AtomicU32 = AtomicU32::new(0);
const MAKE: u32 = WM_APP + 11;
const CLOSE: u32 = WM_APP + 12;
const REST: u32 = WM_APP + 13;
/// `widget`: not a window inside of that one but one that belongs to it, and its number.
struct Make { ex: WINDOW_EX_STYLE, r: (i32, i32, i32, i32), parent: HWND, widget: Option<usize>, made: Result<HWND> }
unsafe extern "system" fn keep(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            MAKE => {
                let o = &mut *(lp.0 as *mut Make);
                if let Some(i) = o.widget {
                    // Without a desktop it stands alone. That is fine too.
                    let owner = Some(o.parent).filter(|p| !p.is_invalid());
                    o.made = GetModuleHandleW(None).and_then(|inst| CreateWindowExW(o.ex | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("NoonWidget"), w!("Noon widget"), WS_POPUP, o.r.0, o.r.1, o.r.2, o.r.3, owner, None, Some(HINSTANCE(inst.0)), None));
                    if let Ok(h) = &o.made { SetWindowLongPtrW(*h, GWLP_USERDATA, i as isize); }
                    if let Some(p) = owner { let _ = AttachThreadInput(GetCurrentThreadId(), GetWindowThreadProcessId(p, None), false); }
                    return LRESULT(1);
                }
                o.made = GetModuleHandleW(None).and_then(|i| CreateWindowExW(o.ex | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, w!("NoonDesk"), w!("Noon desktop"), WS_CHILD | WS_CLIPSIBLINGS, o.r.0, o.r.1, o.r.2, o.r.3, Some(o.parent), None, Some(HINSTANCE(i.0)), None));
                let _ = AttachThreadInput(GetCurrentThreadId(), GetWindowThreadProcessId(o.parent, None), false);
            }
            CLOSE => { let _ = DestroyWindow(HWND(wp.0 as _)); }
            REST => {}
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        LRESULT(1)
    }
}
/// The window through which that thread is asked. It starts with the first question.
fn keeper() -> HWND {
    static K: OnceLock<isize> = OnceLock::new();
    HWND(*K.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = std::thread::Builder::new().name("desktop".into()).stack_size(128 << 10).spawn(move || unsafe {
            let inst = GetModuleHandleW(None).map(|i| HINSTANCE(i.0)).unwrap_or_default();
            for (name, proc) in [(w!("NoonDesk"), proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), (w!("NoonKeeper"), keep), (w!("NoonWidget"), crate::board::proc)] { RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: name, ..Default::default() }); }
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("NoonKeeper"), w!("Noon desktop"), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(inst), None);
            let _ = tx.send(h.map_or(0, |h| h.0 as isize));
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).0 > 0 { DispatchMessageW(&m); }
        });
        rx.recv().unwrap_or(0)
    }) as _)
}
/// A small window on the desktop that belongs to `owner`, so that it stays where the icons stay. Number 255 is only a line, which the mouse does not feel.
pub fn widget(owner: HWND, i: usize, r: (i32, i32, i32, i32)) -> Result<HWND> {
    let mut m = Make { ex: if i == 255 { WS_EX_TRANSPARENT } else { WINDOW_EX_STYLE(0) }, r, parent: owner, widget: Some(i), made: Err(E_FAIL.into()) };
    unsafe { SendMessageW(keeper(), MAKE, None, Some(LPARAM(&raw mut m as isize))); }
    m.made
}
/// The window that holds the icons, and whether they begin at the right.
pub fn icons() -> Option<(HWND, bool)> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL { unsafe { if win::class_of(h) == "WorkerW" && child(h, w!("SHELLDLL_DefView")).is_some() { *(l.0 as *mut HWND) = h; return false.into() } } true.into() }
    unsafe {
        let mut host = FindWindowW(w!("Progman"), None).ok().filter(|p| child(*p, w!("SHELLDLL_DefView")).is_some()).unwrap_or_default();
        if host.is_invalid() { let _ = EnumWindows(Some(each), LPARAM(&raw mut host as isize)); }
        let view = child(host, w!("SHELLDLL_DefView"))?;
        let list = child(view, w!("SysListView32")).unwrap_or(view);
        Some((host, GetWindowLongW(list, GWL_EXSTYLE) as u32 & WS_EX_LAYOUTRTL.0 != 0))
    }
}
pub fn close(h: HWND) { if !h.is_invalid() { unsafe { SendMessageW(keeper(), CLOSE, Some(WPARAM(h.0 as usize)), None); } } }
/// Lives as long as we change things there.
struct Ours;
impl Ours { fn new() -> Self { OURS.fetch_add(1, Ordering::SeqCst); Self } }
// Whatever that thread is in the middle of is over once it answers.
impl Drop for Ours { fn drop(&mut self) { unsafe { SendMessageW(keeper(), REST, None, None); } OURS.fetch_sub(1, Ordering::SeqCst); } }

/// The desktop behind the icons, one way or the other, and proof that it really shows.
pub struct Layer { pub way: Way, pub place: Place, body: Body, pub verdict: Option<f32>, check_at: f64, tries: u32, looks: u32, expect: Vec<(POINT, u32)>, origin: POINT, replaced: bool }
enum Body { Still(Still), Moving(Box<Moving>) }
impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            let _ours = Ours::new();
            for h in self.windows() { close(h) }
            if self.replaced { return }
            let _ = RedrawWindow(Some(self.place.parent), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW);
        }
    }
}
/// What every way gets to work with.
pub struct Room { pub place: Place, origin: POINT, at: POINT, direct: std::cell::Cell<bool> }
impl Room {
    pub fn find() -> Result<Self> {
        unsafe {
            let place = find_place().ok_or_else(|| { crate::app::log("no desktop window was found"); windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL) })?;
            let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), &mut mi);
            let origin = POINT { x: mi.rcMonitor.left, y: mi.rcMonitor.top };
            let mut at = [origin];
            MapWindowPoints(None, Some(place.parent), &mut at);
            Ok(Self { direct: std::cell::Cell::new(place.raised && crate::app::build() >= 26100), place, origin, at: at[0] })
        }
    }
    /// A window that takes no part in anything, right below the icons and above whatever was put there before. Place and size are on our screen.
    fn window(&self, ex: WINDOW_EX_STYLE, r: (i32, i32, i32, i32)) -> Result<HWND> {
        let mut m = Make { ex, r: (self.at.x + r.0, self.at.y + r.1, r.2, r.3), parent: self.place.parent, widget: None, made: Err(E_FAIL.into()) };
        unsafe { SendMessageW(keeper(), MAKE, None, Some(LPARAM(&raw mut m as isize))); }
        m.made
    }
    /// A window for a finished picture with clear parts. On the desktop of 24H2 Windows ignores pictures handed over the usual way, but there it allows painted windows to have clear parts.
    fn leaf(&self, r: (i32, i32, i32, i32)) -> Result<HWND> {
        let h = self.window(WS_EX_LAYERED, r)?;
        if self.direct.get() {
            const CLEAR_PARTS: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(39);
            let yes = BOOL(1);
            unsafe {
                self.direct.set(DwmSetWindowAttribute(h, CLEAR_PARTS, (&raw const yes).cast(), size_of::<BOOL>() as u32).is_ok());
                if self.direct.get() { SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA)? }
            }
        }
        Ok(h)
    }
    fn put(&self, h: HWND, new: bool, size: (i32, i32), fill: impl FnOnce(&mut [u8]) -> Result<()>) -> Result<()> {
        if !self.direct.get() { win::pixels(h, size.0, size.1, None, fill)?; if new { self.show(h) } return Ok(()) }
        // A hidden window keeps no paint.
        if new { self.show(h) }
        win::paint(h, size.0, size.1, fill)?;
        // From here on a request to paint means that Windows lost it.
        unsafe { let _ = ValidateRect(Some(h), None); SetWindowLongPtrW(h, GWLP_USERDATA, PAINTED); }
        Ok(())
    }
    fn show(&self, h: HWND) { unsafe { let _ = SetWindowPos(h, Some(self.place.under.unwrap_or(HWND_TOP)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW); } }
    fn shift(&self, h: HWND, r: (i32, i32, i32, i32)) { unsafe { let _ = SetWindowPos(h, None, self.at.x + r.0, self.at.y + r.1, r.2, r.3, SWP_NOZORDER | SWP_NOACTIVATE); } }
}

// ---------- still ----------
/// One element of the desktop in a window of its own, no larger than itself.
struct Part { id: u32, hwnd: HWND, r: (i32, i32, i32, i32), said: String }
struct Still { hue: Option<Tone>, plan: Plan, ready: Option<Ready>, room: Room, base: Option<HWND>, parts: Vec<Part>, drawn: Desk, he: bool }
impl Still {
    fn new(room: Room, ready: Option<(&'static scene::Scene, Look, Ready)>, size: (f32, f32), unit: f32, doc: Desk, he: bool, time: (u16, u16), date: Date, dye: (bool, Option<Tone>), expect: &mut Vec<(POINT, u32)>) -> Result<Self> {
        let (frame, summit, tone) = match &ready {
            Some((s, l, r)) => (Cut::frame(s, size), r.summit, (scene::grade(l), s.alpha())),
            // Over the user's own wallpaper: only its proportions matter. A plain colour has none.
            None => { let p = Pics::new()?.size_file(&wallpaper()).unwrap_or((size.0 as u32, size.1 as u32)); (Frame::cover((p.0 as f32, p.1 as f32), size, (0.5, 0.5)), 0.4, ([1.0; 3], 1.0)) }
        };
        let ty = Rc::new(Type::new(Need::Only(&Plan::fonts(&doc)))?);
        let home = ready.as_ref().map_or(Desk { els: vec![], next: 0 }, |r| r.0.desk());
        let plan = Plan { ty, frame, doc, summit, he, unit, time, date, tone, home, tint: None };
        let mut s = Self { hue: None, plan, ready: ready.map(|r| r.2), room, base: None, parts: vec![], drawn: Desk { els: vec![], next: 0 }, he };
        if let Some(r) = &s.ready {
            let (w, h) = (size.0 as i32, size.1 as i32);
            let hwnd = s.room.leaf((0, 0, w, h))?;
            s.base = Some(hwnd);
            let o = s.room.origin;
            let mut hue = None;
            // Windows keeps the finished picture; nothing of it stays with us.
            s.room.put(hwnd, true, (w, h), |out| {
                r.all(out).map_err(|e| windows::core::Error::new(E_FAIL, e))?;
                hue = Some(tone::of(out));
                for i in 0..19 * 11 { let (x, y) = ((i % 19 * 2 + 1) * w / 38, (i / 19 * 2 + 1) * h / 22); let p = ((y * w + x) * 4) as usize; expect.push((POINT { x: o.x + x, y: o.y + y }, u32::from_le_bytes([out[p + 2], out[p + 1], out[p], 0]))) }
                Ok(())
            })?;
            s.hue = hue;
        }
        if dye.0 { s.plan.tint = s.hue.or(dye.1).as_ref().map(dyed) }
        s.refresh(Some(expect))?;
        Ok(s)
    }
    /// Draws what changed, and only that.
    fn refresh(&mut self, mut expect: Option<&mut Vec<(POINT, u32)>>) -> Result<()> {
        let _ours = Ours::new();
        let mut old = vec![];
        if self.drawn != self.plan.doc || self.he != self.plan.he {
            self.plan.ty = Rc::new(Type::new(Need::Only(&Plan::fonts(&self.plan.doc)))?);
            (old, self.drawn, self.he) = (std::mem::take(&mut self.parts), self.plan.doc.clone(), self.plan.he);
            // Those in front come later, so they lie higher.
            for front in [false, true] { for e in self.drawn.els.iter().filter(|e| e.on && e.front == front) { self.parts.push(Part { id: e.id, hwnd: HWND::default(), r: (0, 0, 0, 0), said: String::new() }) } }
        }
        let mut parts = std::mem::take(&mut self.parts);
        let done: Result<Vec<()>> = parts.iter_mut().map(|p| self.draw(p, expect.as_deref_mut())).collect();
        self.parts = parts;
        for p in old { close(p.hwnd) }
        // Our own coming and going over one another is no loss of paint.
        for h in self.base.iter().chain(self.parts.iter().map(|p| &p.hwnd)) { unsafe { let _ = ValidateRect(Some(*h), None); } }
        done.map(|_| ())
    }
    fn draw(&self, p: &mut Part, expect: Option<&mut Vec<(POINT, u32)>>) -> Result<()> {
        let Some(e) = self.plan.doc.get(p.id) else { return Ok(()) };
        let said = format!("{}{:?}", self.plan.words(e), self.plan.tint);
        if said == p.said && !p.hwnd.is_invalid() { return Ok(()) }
        let (x, y, px) = self.plan.spot(e);
        let Some((l, ink)) = self.plan.ink(e, px) else { return Ok(()) };
        let b = Rect::around(x, y, ink[2], ink[3]);
        // Room for the next hours too, so that the window seldom moves.
        let side = 4.0 + if e.kind == Kind::Clock { b.h() * 0.35 } else { 0.0 };
        let f = &self.plan.frame;
        let want = Rect { l: (b.l - side).floor().max(0.0), t: (b.t - 4.0).floor().max(0.0), r: (b.r + side).ceil().min(f.sw), b: (b.b + 4.0).ceil().min(f.sh) };
        if want.w() < 1.0 || want.h() < 1.0 { return Ok(()) }
        let r = p.r;
        let fits = !p.hwnd.is_invalid() && b.l >= r.0 as f32 && b.t >= r.1 as f32 && b.r <= (r.0 + r.2) as f32 && b.b <= (r.1 + r.3) as f32;
        if !fits {
            p.r = (want.l as i32, want.t as i32, want.w() as i32, want.h() as i32);
            if p.hwnd.is_invalid() { p.hwnd = self.room.leaf(p.r)?; } else { self.room.shift(p.hwnd, p.r) }
        }
        let r = p.r;
        let mut paint = Raster::new(r.2 as usize, r.3 as usize);
        paint.path(&outline(&l, x - ink[2] / 2.0 - ink[0] - r.0 as f32, y - ink[3] / 2.0 - ink[1] - r.1 as f32)?, 1.0, 0.0, 0.0);
        let cover = paint.cover();
        drop(paint);
        let c = self.plan.color(e);
        // What stands in front of the letters here. When the picture on the disk is another one by now, a new layer is on its way.
        let over = match &self.ready { Some(k) if !e.front => match k.over(r) { Ok(o) => Some(o), Err(e) => { crate::app::log(&format!("picture: {e}")); return Ok(()) } }, _ => None };
        self.room.put(p.hwnd, p.said.is_empty(), (r.2, r.3), |out| { match &over { Some(o) => scene::letters(out, o, &cover, [c[0], c[1], c[2]], c[3]), None => lay(out, &cover, c, None) } Ok(()) })?;
        p.said = said;
        if let Some(x) = expect {
            // The letters' own colour is expected inside them; what they lie on is not asked about.
            let o = self.room.origin;
            x.retain(|(q, _)| { let (a, b) = (q.x - o.x - r.0, q.y - o.y - r.1); a < 0 || b < 0 || a >= r.2 || b >= r.3 });
            let full: Vec<usize> = (0..cover.len()).filter(|i| cover[*i] == 255 && c[3] == 1.0 && over.as_ref().is_none_or(|h| h[*i * 4 + 3] == 0)).collect();
            let c = u32::from_be_bytes([0, (c[2] * 255.0) as u8, (c[1] * 255.0) as u8, (c[0] * 255.0) as u8]);
            for i in full.iter().step_by((full.len() / 24).max(1)) { x.push((POINT { x: o.x + r.0 + *i as i32 % r.2, y: o.y + r.1 + *i as i32 / r.2 }, c)) }
        }
        Ok(())
    }
}

/// The outlines of a line of text.
pub fn outline(l: &IDWriteTextLayout, x: f32, y: f32) -> Result<Vec<Seg>> {
    type Out = Arc<Mutex<Vec<Seg>>>;
    #[implement(ID2D1SimplifiedGeometrySink)]
    struct Pen(Out, f32, f32);
    impl ID2D1SimplifiedGeometrySink_Impl for Pen_Impl {
        fn SetFillMode(&self, _: D2D1_FILL_MODE) {}
        fn SetSegmentFlags(&self, _: D2D1_PATH_SEGMENT) {}
        fn BeginFigure(&self, p: &Vector2, _: D2D1_FIGURE_BEGIN) { self.0.lock().unwrap().push(Seg::M((p.x + self.1, p.y + self.2))) }
        fn AddLines(&self, p: *const Vector2, n: u32) { let mut o = self.0.lock().unwrap(); for p in unsafe { std::slice::from_raw_parts(p, n as usize) } { o.push(Seg::L((p.x + self.1, p.y + self.2))) } }
        fn AddBeziers(&self, p: *const D2D1_BEZIER_SEGMENT, n: u32) {
            let mut o = self.0.lock().unwrap();
            let at = |p: Vector2| (p.x + self.1, p.y + self.2);
            for b in unsafe { std::slice::from_raw_parts(p, n as usize) } { o.push(Seg::C(at(b.point1), at(b.point2), at(b.point3))) }
        }
        fn EndFigure(&self, _: D2D1_FIGURE_END) { self.0.lock().unwrap().push(Seg::Z) }
        fn Close(&self) -> Result<()> { Ok(()) }
    }
    #[implement(IDWriteTextRenderer)]
    struct Hand(Out);
    impl IDWritePixelSnapping_Impl for Hand_Impl {
        fn IsPixelSnappingDisabled(&self, _: *const c_void) -> Result<BOOL> { Ok(true.into()) }
        fn GetCurrentTransform(&self, _: *const c_void, m: *mut DWRITE_MATRIX) -> Result<()> { unsafe { *m = DWRITE_MATRIX { m11: 1.0, m22: 1.0, ..Default::default() } } Ok(()) }
        fn GetPixelsPerDip(&self, _: *const c_void) -> Result<f32> { Ok(1.0) }
    }
    impl IDWriteTextRenderer_Impl for Hand_Impl {
        fn DrawGlyphRun(&self, _: *const c_void, x: f32, y: f32, _: DWRITE_MEASURING_MODE, run: *const DWRITE_GLYPH_RUN, _: *const DWRITE_GLYPH_RUN_DESCRIPTION, _: Ref<IUnknown>) -> Result<()> {
            let Some(r) = (unsafe { run.as_ref() }) else { return Ok(()) };
            let Some(face) = &*r.fontFace else { return Ok(()) };
            let pen: ID2D1SimplifiedGeometrySink = Pen(self.0.clone(), x, y).into();
            let some = |p: *const f32| (!p.is_null()).then_some(p);
            unsafe { face.GetGlyphRunOutline(r.fontEmSize, r.glyphIndices, some(r.glyphAdvances), (!r.glyphOffsets.is_null()).then_some(r.glyphOffsets), r.glyphCount, r.isSideways.as_bool(), r.bidiLevel & 1 == 1, &pen) }
        }
        fn DrawUnderline(&self, _: *const c_void, _: f32, _: f32, _: *const DWRITE_UNDERLINE, _: Ref<IUnknown>) -> Result<()> { Ok(()) }
        fn DrawStrikethrough(&self, _: *const c_void, _: f32, _: f32, _: *const DWRITE_STRIKETHROUGH, _: Ref<IUnknown>) -> Result<()> { Ok(()) }
        fn DrawInlineObject(&self, _: *const c_void, _: f32, _: f32, _: Ref<IDWriteInlineObject>, _: BOOL, _: BOOL, _: Ref<IUnknown>) -> Result<()> { Ok(()) }
    }
    let out: Out = Default::default();
    let hand: IDWriteTextRenderer = Hand(out.clone()).into();
    unsafe { l.Draw(None, &hand, x, y)? }
    drop(hand);
    Ok(std::mem::take(&mut *out.lock().unwrap()))
}

// ---------- moving ----------
/// A glide of one axis that Windows itself plays: it starts at the speed the layer already has and settles softly.
#[derive(Clone, Copy, Default)]
struct Glide { from: f32, v: f32, to: f32, at: f64 }
const GLIDE: f64 = 0.7;
impl Glide {
    fn cubic(&self) -> (f32, f32, f32, f32) { let (t, d) = (GLIDE as f32, self.to - self.from); (self.from, self.v, 3.0 * d / (t * t) - 2.0 * self.v / t, -2.0 * d / (t * t * t) + self.v / (t * t)) }
    fn now(&self, now: f64) -> (f32, f32) {
        let t = (now - self.at) as f32;
        if now - self.at >= GLIDE { return (self.to, 0.0) }
        let (a, b, c, d) = self.cubic();
        (a + t * (b + t * (c + t * d)), b + t * (2.0 * c + t * 3.0 * d))
    }
}
struct Layers { dev: IDCompositionDesktopDevice, _target: IDCompositionTarget, visuals: Vec<(IDCompositionVisual2, f32)>, texts: [Option<(IDCompositionVisual2, bool)>; 2], glide: [Glide; 2] }
struct Moving { p: Painter, hwnd: HWND, layers: Option<Layers> }
impl Moving {
    fn new(p: Painter, room: &Room) -> Result<Self> {
        let hwnd = room.window(WS_EX_NOREDIRECTIONBITMAP | if room.place.raised { WS_EX_LAYERED } else { WINDOW_EX_STYLE(0) }, (0, 0, p.frame.sw as i32, p.frame.sh as i32))?;
        if room.place.raised { unsafe { let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA); } }
        let mut m = Self { p, hwnd, layers: None };
        if let Err(e) = m.compose() { close(hwnd); return Err(e) }
        room.show(hwnd);
        Ok(m)
    }
    /// What the screen should show, at a few hundred points.
    fn expect(&mut self, o: POINT) -> Result<Vec<(POINT, u32)>> {
        let (b, w, h) = self.p.flat(480.0 / self.p.frame.sw)?;
        let v = self.p.read(&b, w, h)?;
        Ok((0..19 * 11).map(|i| {
            let (fx, fy) = (((i % 19) as f32 + 0.5) / 19.0, ((i / 19) as f32 + 0.5) / 11.0);
            let p = (((fy * h as f32) as u32 * w + (fx * w as f32) as u32) * 4) as usize;
            (POINT { x: o.x + (fx * self.p.frame.sw) as i32, y: o.y + (fy * self.p.frame.sh) as i32 }, u32::from_le_bytes([v[p + 2], v[p + 1], v[p], 0]))
        }).collect())
    }
    fn compose(&mut self) -> Result<()> {
        unsafe {
            let dev: IDCompositionDesktopDevice = DCompositionCreateDevice2(&self.p.g.dev.gpu.d2d)?;
            let target = dev.CreateTargetForHwnd(self.hwnd, true)?;
            let root = dev.CreateVisual()?;
            let mut l = Layers { dev, _target: target, visuals: vec![], texts: [None, None], glide: Default::default() };
            let mut last: Option<IDCompositionVisual> = None;
            // Far things move less than near ones; that is the whole trick.
            for (i, depth) in [(0, -0.35f32), (1, 0.15), (2, 1.0), (3, 1.25)] {
                if i == 2 && self.p.front.is_none() { continue }
                let v = l.dev.CreateVisual()?;
                root.AddVisual(&v, last.is_some(), last.as_ref())?;
                if i % 2 == 0 {
                    let b = if i == 0 { self.p.back.clone() } else { self.p.front.clone().unwrap() };
                    let (fw, fh) = (self.p.frame.w.ceil() as u32, self.p.frame.h.ceil() as u32);
                    let s = l.dev.CreateSurface(fw, fh, DXGI_FORMAT_B8G8R8A8_UNORM, if i == 0 { DXGI_ALPHA_MODE_IGNORE } else { DXGI_ALPHA_MODE_PREMULTIPLIED })?;
                    let (w, h) = (self.p.frame.w, self.p.frame.h);
                    self.surface(&s, |p| p.g.image(&b, 0.0, 0.0, w, h))?;
                    let holder = l.dev.CreateVisual()?;
                    holder.SetContent(&s)?;
                    holder.SetOffsetX2(self.p.frame.x)?;
                    holder.SetOffsetY2(self.p.frame.y)?;
                    v.AddVisual(&holder, false, None)?;
                } else {
                    let holder = l.dev.CreateVisual()?;
                    v.AddVisual(&holder, false, None)?;
                    l.texts[i / 2] = Some((holder, i == 3));
                }
                l.visuals.push((v.clone(), depth));
                last = Some(v.cast()?);
            }
            l._target.SetRoot(&root)?;
            self.layers = Some(l);
        }
        self.refresh()
    }
    /// Draws into a composition surface with the same painter.
    fn surface(&mut self, s: &IDCompositionSurface, f: impl FnOnce(&mut Painter)) -> Result<()> {
        unsafe {
            let mut o = POINT::default();
            let dc: ID2D1DeviceContext = s.BeginDraw(None, &mut o)?;
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let keep = std::mem::replace(&mut self.p.g.dc, dc);
            self.p.g.dc.Clear(None);
            self.p.g.set(shift(o.x as f32, o.y as f32));
            f(&mut self.p);
            self.p.g.dc = keep;
            s.EndDraw()
        }
    }
    /// After the time, the date or the arrangement changed.
    fn refresh(&mut self) -> Result<()> {
        let Some(mut l) = self.layers.take() else { return Ok(()) };
        for t in &mut l.texts {
            let Some((v, front)) = t else { continue };
            // Only as large as the text itself.
            let mut r: Option<Rect> = None;
            for e in self.p.doc.els.iter().filter(|e| e.on && e.front == *front) { let b = self.p.bounds(e); r = Some(r.map_or(b, |r| Rect { l: r.l.min(b.l), t: r.t.min(b.t), r: r.r.max(b.r), b: r.b.max(b.b) })) }
            unsafe {
                let Some(r) = r.map(|r| Rect { l: (r.l - 4.0).floor().max(-self.p.frame.sw), t: (r.t - 4.0).floor().max(-self.p.frame.sh), r: (r.r + 4.0).ceil().min(self.p.frame.sw * 2.0), b: (r.b + 4.0).ceil().min(self.p.frame.sh * 2.0) }).filter(|r| r.w() > 0.0 && r.h() > 0.0) else { v.SetContent(None)?; continue };
                let s = l.dev.CreateSurface(r.w() as u32, r.h() as u32, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
                let f = *front;
                self.surface(&s, |p| { let k = p.g.xf; p.g.set(shift(k.m31 - r.l, k.m32 - r.t)); p.text(f) })?;
                v.SetContent(&s)?;
                v.SetOffsetX2(r.l)?;
                v.SetOffsetY2(r.t)?;
            }
        }
        unsafe { l.dev.Commit()? }
        self.layers = Some(l);
        Ok(())
    }
    /// The mouse moved over the desktop: near things follow it a little more than far ones. -1..1 on each axis.
    fn look(&mut self, x: f32, y: f32, now: f64) {
        let Some(l) = &mut self.layers else { return };
        let to = [-x * 13.0 * self.p.unit, -y * 6.0 * self.p.unit];
        if (l.glide[0].to - to[0]).abs() + (l.glide[1].to - to[1]).abs() < 0.4 { return }
        for i in 0..2 { let (p, v) = l.glide[i].now(now); l.glide[i] = Glide { from: p, v, to: to[i], at: now } }
        let play = |g: &Glide, k: f32| -> Result<IDCompositionAnimation> {
            unsafe {
                let a = l.dev.CreateAnimation()?;
                let (p, q, r, s) = g.cubic();
                a.AddCubic(0.0, p * k, q * k, r * k, s * k)?;
                a.End(GLIDE, g.to * k)?;
                Ok(a)
            }
        };
        for (v, k) in &l.visuals { unsafe { if let (Ok(a), Ok(b)) = (play(&l.glide[0], *k), play(&l.glide[1], *k)) { let _ = v.SetOffsetX(&a); let _ = v.SetOffsetY(&b); } } }
        unsafe { let _ = l.dev.Commit(); }
    }
}

impl Layer {
    pub fn still(ready: Option<(&'static scene::Scene, Look, Ready)>, size: (f32, f32), unit: f32, doc: Desk, he: bool, time: (u16, u16), date: Date, dye: (bool, Option<Tone>), now: f64) -> Result<Self> {
        let _ours = Ours::new();
        let mut expect = vec![];
        let s = Still::new(Room::find()?, ready, size, unit, doc, he, time, date, dye, &mut expect)?;
        let place = s.room.place.clone();
        Ok(Self { way: Way::Still, origin: s.room.origin, place, body: Body::Still(s), verdict: None, check_at: now + 1.2, tries: 0, looks: 0, expect, replaced: false })
    }
    pub fn moving(p: Painter, now: f64) -> Result<Self> {
        let _ours = Ours::new();
        let room = Room::find()?;
        let m = Moving::new(p, &room)?;
        Ok(Self { way: Way::Moving, origin: room.origin, place: room.place, body: Body::Moving(Box::new(m)), verdict: None, check_at: now + 1.2, tries: 0, looks: 0, expect: vec![], replaced: false })
    }
    /// Goes away under the one that took its place, without a glimpse of the wallpaper in between.
    pub fn leave(mut self, new: &Layer) { let _ours = Ours::new(); self.replaced = true; drop(self); for h in new.windows() { unsafe { let _ = ValidateRect(Some(h), None); } } }
    /// The one colour of the picture, when it is known here: over Windows' own wallpaper only its proportions are.
    pub fn hue(&self) -> Option<Tone> { match &self.body { Body::Still(s) => s.hue, Body::Moving(m) => Some(m.p.hue) } }
    pub fn plan(&mut self) -> &mut Plan { match &mut self.body { Body::Still(s) => &mut s.plan, Body::Moving(m) => &mut m.p.plan } }
    /// After the time, the date, the language or the arrangement changed.
    pub fn refresh(&mut self) -> Result<()> {
        // What was expected on screen is no longer true: do not judge by it.
        if self.verdict.is_none() { self.expect.clear() }
        match &mut self.body { Body::Still(s) => s.refresh(None), Body::Moving(m) => m.refresh() }
    }
    /// Near things follow the mouse a little more than far ones. -1..1 on each axis.
    pub fn look(&mut self, x: f32, y: f32, now: f64) { if let Body::Moving(m) = &mut self.body { m.look(x, y, now) } }
    fn windows(&self) -> Vec<HWND> { match &self.body { Body::Still(s) => s.base.into_iter().chain(s.parts.iter().map(|p| p.hwnd)).collect(), Body::Moving(m) => vec![m.hwnd] } }
    pub fn gone(&self) -> bool { self.windows().iter().any(|h| !h.is_invalid() && unsafe { !IsWindow(Some(*h)).as_bool() }) }
    /// Looks at the real screen, at points where only the desktop is visible, and compares with what we drew. 0..1, or None when it cannot tell.
    pub fn check(&mut self, now: f64) -> Option<f32> {
        if self.verdict.is_some() || now < self.check_at { return None }
        self.check_at = now + 1.5;
        // Looking means asking other windows and reading the screen, and the mouse of the whole computer waits for that. So only twice at first, then only while the desktop is in front, and never without end.
        if self.looks >= 10 || self.looks >= 2 && !matches!(win::class_of(unsafe { GetForegroundWindow() }).as_str(), "Progman" | "WorkerW") { return None }
        self.looks += 1;
        if self.expect.is_empty() {
            match &mut self.body { Body::Still(s) => { s.drawn.els.clear(); let _ = s.refresh(Some(&mut self.expect)); } Body::Moving(m) => self.expect = m.expect(self.origin).unwrap_or_default() }
            // Nothing to know it by: then it stays unknown.
            if self.expect.len() < 12 { self.looks = u32::MAX }
            return None;
        }
        let free: Vec<_> = self.expect.iter().filter(|(p, _)| unsafe { matches!(win::class_of(GetAncestor(WindowFromPoint(*p), GA_ROOT)).as_str(), "Progman" | "WorkerW") }).collect();
        let all = free.len();
        let near = |c: u32, want: u32| (0..3).all(|k| ((c >> (k * 8)) as u8).abs_diff((want >> (k * 8)) as u8) < 34);
        // Fewer than a dozen free points say nothing: a window covers the desktop.
        if all < 12 { return None }
        let points: Vec<_> = free.iter().map(|f| f.0).collect();
        let same = win::seen(&points).iter().zip(&free).filter(|(c, f)| near(**c, f.1)).count();
        self.tries += 1;
        let r = same as f32 / all as f32;
        // The first frames may come late; give it two more looks before calling it hidden.
        if r > 0.6 || self.tries > 3 {
            (self.verdict, self.expect) = (Some(r), vec![]);
            // Windows has its own copies of the pictures; ours were only for this look.
            if let Body::Moving(m) = &mut self.body { m.p.front = None; if let Ok(b) = m.p.g.target(1, 1) { m.p.back = b } }
        }
        self.verdict
    }
}
