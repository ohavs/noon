//! The depth clock: a layer between the wallpaper and the desktop icons.
//! Windows has no official door there, so there are several ways in, and after each one we look at the screen to know whether it really shows.
use crate::gfx::*;
use crate::win;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use noon::dates::Date;
use noon::editor::{Spot, pin};
use noon::layout::{self, Desk, Element, Frame, Kind, Rect};
use noon::raster::{Raster, lay};
use noon::shape::Seg;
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
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, IUnknown, Interface, Ref, Result, implement, w};
use windows_numerics::Vector2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pic { Dawn, Night, Own }
/// Still: a few plain windows, no graphics card, almost no memory. Moving: near and far things follow the mouse, at the price of keeping the card awake.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way { Still, Moving }

const MASK: &[u8] = include_bytes!("../assets/mask.png");
/// The picture whole, and what is behind the front object.
fn files(p: Pic) -> Option<(&'static [u8], &'static [u8])> {
    match p {
        Pic::Dawn => Some((include_bytes!("../assets/dawn-full.jpg"), include_bytes!("../assets/dawn-back.jpg"))),
        Pic::Night => Some((include_bytes!("../assets/night-full.jpg"), include_bytes!("../assets/night-back.jpg"))),
        Pic::Own => None,
    }
}
/// A small copy of the mask answers "how much is hidden" quickly, and knows the summit: the highest place where the front object stands in the middle.
fn small_mask(p: &Pics) -> Result<(Vec<u8>, usize, usize, f32)> {
    let (w, h) = p.size(MASK)?;
    const W: usize = 320;
    let h = (W * h as usize / w as usize).max(1);
    let mut small = vec![0; W * h];
    p.part(MASK, (W as u32, h as u32), (0, 0, W as u32, h as u32), true, &mut small)?;
    let summit = (0..h).find(|y| (W / 4..W * 3 / 4).any(|x| small[y * W + x] > 128)).unwrap_or(0) as f32 / h as f32;
    Ok((small, W, h, summit))
}
const FOCUS: (f32, f32) = (0.5, 0.46);

/// The picture taken apart: what is behind the clock and what stands in front of it.
pub struct Scene { pub back: Pixels, pub front: Option<Pixels>, pub mask: Option<(Vec<u8>, usize, usize)>, pub summit: f32, pub focus: (f32, f32) }

impl Scene {
    pub fn load(dev: &Pics, pic: Pic, max: u32) -> Result<Self> {
        let Some((full, back)) = files(pic) else { return Ok(Self { back: dev.decode_file(&wallpaper(), max)?, front: None, mask: None, summit: 0.4, focus: (0.5, 0.5) }) };
        let mut front = dev.decode(full, max)?;
        let m = dev.decode(MASK, max)?;
        for (p, a) in front.data.chunks_exact_mut(4).zip(m.data.chunks_exact(4)) { for c in p { *c = ((*c as u32 * a[0] as u32 + 127) / 255) as u8 } }
        let (small, w, h, summit) = small_mask(dev)?;
        Ok(Self { back: dev.decode(back, max)?, front: Some(front), mask: Some((small, w, h)), summit, focus: FOCUS })
    }
}
/// Path of the picture the user has now.
pub fn wallpaper() -> String {
    let mut b = [0u16; 520];
    unsafe { let _ = SystemParametersInfoW(SPI_GETDESKWALLPAPER, b.len() as u32, Some(b.as_mut_ptr().cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)])
}

/// What stands where, and in which words. Knows letters but no drawing.
pub struct Plan { pub ty: Rc<Type>, pub doc: Desk, pub frame: Frame, pub summit: f32, pub he: bool, pub unit: f32, pub time: (u16, u16), pub date: Date }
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
    /// Centre and letter size on screen.
    pub fn spot(&self, e: &Element) -> (f32, f32, f32) {
        layout::place(&self.doc, e, &self.frame, self.summit, 50.0 * self.unit, &|e, px| self.ink(e, px).map_or((px, px), |i| (i.1[2], i.1[3])))
    }
    /// What the eye sees of an element, on screen.
    pub fn bounds(&self, e: &Element) -> Rect { let (x, y, px) = self.spot(e); let i = self.ink(e, px).map_or([0.0; 4], |i| i.1); Rect::around(x, y, i[2], i[3]) }
    pub fn spots(&self) -> Vec<Spot> { self.doc.els.iter().filter(|e| e.on).map(|e| { let (x, y, px) = self.spot(e); let i = self.ink(e, px).map_or([0.0; 4], |i| i.1); Spot { id: e.id, r: Rect::around(x, y, i[2], i[3]), px } }).collect() }
}

/// Paints the desktop with the graphics card: for the edit screen, for the moving layer and for pictures.
pub struct Painter { pub g: Gfx, pub back: ID2D1Bitmap1, pub front: Option<ID2D1Bitmap1>, mask: Option<(Vec<u8>, usize, usize)>, pub plan: Plan }
impl std::ops::Deref for Painter { type Target = Plan; fn deref(&self) -> &Plan { &self.plan } }
impl std::ops::DerefMut for Painter { fn deref_mut(&mut self) -> &mut Plan { &mut self.plan } }
impl Painter {
    pub fn new(dev: Rc<Device>, scene: Scene, size: (f32, f32), unit: f32, doc: Desk, he: bool) -> Result<Self> {
        let ty = dev.ty.clone();
        let g = Gfx::new(dev, he)?;
        let back = g.bitmap(&scene.back)?;
        let front = match &scene.front { Some(f) => Some(g.bitmap(f)?), None => None };
        let frame = Frame::cover((scene.back.w as f32, scene.back.h as f32), size, scene.focus);
        Ok(Self { g, back, front, mask: scene.mask, plan: Plan { ty, doc, frame, summit: scene.summit, he, unit, time: (10, 42), date: Date { y: 2026, m: 12, d: 23 } } })
    }
    pub fn text(&self, front: bool) {
        for e in self.doc.els.iter().filter(|e| e.on && e.front == front) {
            let (x, y, px) = self.spot(e);
            if let Some((l, i)) = self.ink(e, px) { self.g.face_at(&l, x - i[2] / 2.0 - i[0], y - i[3] / 2.0 - i[1], hex(e.color, 1.0)) }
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
        WM_PAINT => unsafe { let _ = ValidateRect(Some(h), None); if GetWindowLongPtrW(h, GWLP_USERDATA) == PAINTED { win::note(win::Ev::Lost) } LRESULT(0) },
        _ => unsafe { DefWindowProcW(h, m, wp, lp) },
    }
}

/// The desktop behind the icons, one way or the other, and proof that it really shows.
pub struct Layer { pub way: Way, pub place: Place, body: Body, pub verdict: Option<f32>, check_at: f64, tries: u32, expect: Vec<(POINT, u32)>, origin: POINT }
enum Body { Still(Still), Moving(Box<Moving>) }
impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            for h in self.windows() { let _ = DestroyWindow(h); }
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
        unsafe {
            let inst = HINSTANCE(GetModuleHandleW(None)?.0);
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("NoonDesk"), ..Default::default() });
            CreateWindowExW(ex | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, w!("NoonDesk"), w!("Noon desktop"), WS_CHILD | WS_CLIPSIBLINGS, self.at.x + r.0, self.at.y + r.1, r.2, r.3, Some(self.place.parent), None, Some(inst), None)
        }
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
struct Part { id: u32, hwnd: HWND, r: (i32, i32, i32, i32), hold: Option<Vec<u8>>, said: String }
struct Still { plan: Plan, pics: Pics, pic: Pic, room: Room, base: Option<HWND>, parts: Vec<Part>, drawn: Desk, he: bool }
impl Still {
    fn new(room: Room, pic: Pic, size: (f32, f32), unit: f32, doc: Desk, he: bool, time: (u16, u16), date: Date, expect: &mut Vec<(POINT, u32)>) -> Result<Self> {
        let pics = Pics::new()?;
        let (shape, summit, focus) = match files(pic) {
            Some((full, _)) => (pics.size(full)?, small_mask(&pics)?.3, FOCUS),
            // Over the user's own wallpaper: only its proportions matter. A plain colour has none.
            None => (pics.size_file(&wallpaper()).unwrap_or((size.0 as u32, size.1 as u32)), 0.4, (0.5, 0.5)),
        };
        let ty = Rc::new(Type::new(Need::Only(&Plan::fonts(&doc)))?);
        let plan = Plan { ty, frame: Frame::cover((shape.0 as f32, shape.1 as f32), size, focus), doc, summit, he, unit, time, date };
        let mut s = Self { plan, pics, pic, room, base: None, parts: vec![], drawn: Desk { els: vec![], next: 0 }, he };
        if let Some((full, _)) = files(pic) {
            let (w, h) = (size.0 as i32, size.1 as i32);
            let hwnd = s.room.leaf((0, 0, w, h))?;
            s.base = Some(hwnd);
            let (f, o) = (s.whole(), s.room.origin);
            // Windows keeps the finished picture; nothing of it stays with us.
            s.room.put(hwnd, true, (w, h), |out| {
                s.pics.part(full, (f.2, f.3), (f.0, f.1, w as u32, h as u32), false, out)?;
                for i in 0..19 * 11 { let (x, y) = ((i % 19 * 2 + 1) * w / 38, (i / 19 * 2 + 1) * h / 22); let p = ((y * w + x) * 4) as usize; expect.push((POINT { x: o.x + x, y: o.y + y }, u32::from_le_bytes([out[p + 2], out[p + 1], out[p], 0]))) }
                Ok(())
            })?;
        }
        s.refresh(Some(expect))?;
        Ok(s)
    }
    /// Where the screen lies on the whole picture, and how large that is, in whole pixels.
    fn whole(&self) -> (u32, u32, u32, u32) {
        let f = &self.plan.frame;
        let (w, h) = (f.w.round().max(f.sw) as u32, f.h.round().max(f.sh) as u32);
        ((-f.x).round().clamp(0.0, w as f32 - f.sw) as u32, (-f.y).round().clamp(0.0, h as f32 - f.sh) as u32, w, h)
    }
    /// Draws what changed, and only that.
    fn refresh(&mut self, mut expect: Option<&mut Vec<(POINT, u32)>>) -> Result<()> {
        let mut old = vec![];
        if self.drawn != self.plan.doc || self.he != self.plan.he {
            self.plan.ty = Rc::new(Type::new(Need::Only(&Plan::fonts(&self.plan.doc)))?);
            (old, self.drawn, self.he) = (std::mem::take(&mut self.parts), self.plan.doc.clone(), self.plan.he);
            // Those in front come later, so they lie higher.
            for front in [false, true] { for e in self.drawn.els.iter().filter(|e| e.on && e.front == front) { self.parts.push(Part { id: e.id, hwnd: HWND::default(), r: (0, 0, 0, 0), hold: None, said: String::new() }) } }
        }
        let mut parts = std::mem::take(&mut self.parts);
        let done: Result<Vec<()>> = parts.iter_mut().map(|p| self.draw(p, expect.as_deref_mut())).collect();
        self.parts = parts;
        for p in old { unsafe { let _ = DestroyWindow(p.hwnd); } }
        // Our own coming and going over one another is no loss of paint.
        for h in self.base.iter().chain(self.parts.iter().map(|p| &p.hwnd)) { unsafe { let _ = ValidateRect(Some(*h), None); } }
        done.map(|_| ())
    }
    fn draw(&self, p: &mut Part, expect: Option<&mut Vec<(POINT, u32)>>) -> Result<()> {
        let Some(e) = self.plan.doc.get(p.id) else { return Ok(()) };
        let said = self.plan.words(e);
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
            p.hold = None;
            // What the front object covers here.
            if !e.front && self.pic != Pic::Own {
                let w = self.whole();
                let mut m = vec![0; (p.r.2 * p.r.3) as usize];
                self.pics.part(MASK, (w.2, w.3), (w.0 + p.r.0 as u32, w.1 + p.r.1 as u32, p.r.2 as u32, p.r.3 as u32), true, &mut m)?;
                for v in &mut m { *v = 255 - *v }
                p.hold = Some(m);
            }
        }
        let r = p.r;
        let mut paint = Raster::new(r.2 as usize, r.3 as usize);
        paint.path(&outline(&l, x - ink[2] / 2.0 - ink[0] - r.0 as f32, y - ink[3] / 2.0 - ink[1] - r.1 as f32)?, 1.0, 0.0, 0.0);
        let cover = paint.cover();
        drop(paint);
        self.room.put(p.hwnd, p.said.is_empty(), (r.2, r.3), |out| { lay(out, &cover, hex(e.color, 1.0), p.hold.as_deref()); Ok(()) })?;
        p.said = said;
        if let Some(x) = expect {
            // The letters' own colour is expected inside them; what they lie on is not asked about.
            let o = self.room.origin;
            x.retain(|(q, _)| { let (a, b) = (q.x - o.x - r.0, q.y - o.y - r.1); a < 0 || b < 0 || a >= r.2 || b >= r.3 });
            let full: Vec<usize> = (0..cover.len()).filter(|i| cover[*i] == 255 && p.hold.as_ref().is_none_or(|h| h[*i] == 255)).collect();
            let c = u32::from_be_bytes([0, e.color as u8, (e.color >> 8) as u8, (e.color >> 16) as u8]);
            for i in full.iter().step_by((full.len() / 24).max(1)) { x.push((POINT { x: o.x + r.0 + *i as i32 % r.2, y: o.y + r.1 + *i as i32 / r.2 }, c)) }
        }
        Ok(())
    }
}

/// The outlines of a line of text.
fn outline(l: &IDWriteTextLayout, x: f32, y: f32) -> Result<Vec<Seg>> {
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
        if let Err(e) = m.compose() { unsafe { let _ = DestroyWindow(hwnd); } return Err(e) }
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
    pub fn still(pic: Pic, size: (f32, f32), unit: f32, doc: Desk, he: bool, time: (u16, u16), date: Date, now: f64) -> Result<Self> {
        let mut expect = vec![];
        let s = Still::new(Room::find()?, pic, size, unit, doc, he, time, date, &mut expect)?;
        let place = s.room.place.clone();
        Ok(Self { way: Way::Still, origin: s.room.origin, place, body: Body::Still(s), verdict: None, check_at: now + 1.2, tries: 0, expect })
    }
    pub fn moving(p: Painter, now: f64) -> Result<Self> {
        let room = Room::find()?;
        let m = Moving::new(p, &room)?;
        Ok(Self { way: Way::Moving, origin: room.origin, place: room.place, body: Body::Moving(Box::new(m)), verdict: None, check_at: now + 1.2, tries: 0, expect: vec![] })
    }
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
        self.tries += 1;
        self.check_at = now + 1.5;
        if self.expect.is_empty() {
            match &mut self.body { Body::Still(s) => { s.drawn.els.clear(); let _ = s.refresh(Some(&mut self.expect)); } Body::Moving(m) => self.expect = m.expect(self.origin).unwrap_or_default() }
            return None;
        }
        let free: Vec<_> = self.expect.iter().filter(|(p, _)| unsafe { matches!(win::class_of(GetAncestor(WindowFromPoint(*p), GA_ROOT)).as_str(), "Progman" | "WorkerW") }).collect();
        let all = free.len();
        let near = |c: u32, want: u32| (0..3).all(|k| ((c >> (k * 8)) as u8).abs_diff((want >> (k * 8)) as u8) < 34);
        let same = win::seen(&free.iter().map(|f| f.0).collect::<Vec<_>>()).iter().zip(&free).filter(|(c, f)| near(**c, f.1)).count();
        // Fewer than a dozen free points say nothing: a window covers the desktop.
        if all < 12 { return None }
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
