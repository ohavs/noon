//! The depth clock: a layer between the wallpaper and the desktop icons.
//! Windows has no official door there, so there are several ways in, and after each one we look at the screen to know whether it really shows.
use crate::gfx::*;
use crate::win;
use std::cell::RefCell;
use std::rc::Rc;
use noon::dates::Date;
use noon::editor::{Spot, pin};
use noon::layout::{self, Desk, Element, Frame, Kind, Rect};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Interface, Result, w};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pic { Dawn, Night, Own }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way { Composed, Plain }

/// The picture taken apart: what is behind the clock and what stands in front of it.
pub struct Scene { pub back: Pixels, pub front: Option<Pixels>, pub mask: Option<(Vec<u8>, usize, usize)>, pub summit: f32, pub focus: (f32, f32) }

impl Scene {
    pub fn load(dev: &Device, pic: Pic, max: u32) -> Result<Self> {
        let (back, full) = match pic {
            Pic::Dawn => (&include_bytes!("../assets/dawn-back.jpg")[..], &include_bytes!("../assets/dawn-full.jpg")[..]),
            Pic::Night => (&include_bytes!("../assets/night-back.jpg")[..], &include_bytes!("../assets/night-full.jpg")[..]),
            Pic::Own => return Ok(Self { back: dev.decode_file(&wallpaper(), max)?, front: None, mask: None, summit: 0.4, focus: (0.5, 0.5) }),
        };
        let mut front = dev.decode(full, max)?;
        let m = dev.decode(include_bytes!("../assets/mask.png"), max)?;
        for (p, a) in front.data.chunks_exact_mut(4).zip(m.data.chunks_exact(4)) { for c in p { *c = ((*c as u32 * a[0] as u32 + 127) / 255) as u8 } }
        // A small copy of the mask answers "how much is hidden" quickly.
        const W: usize = 320;
        let h = (W * m.h as usize / m.w as usize).max(1);
        let small: Vec<u8> = (0..W * h).map(|i| m.data[((i / W * m.h as usize / h) * m.w as usize + i % W * m.w as usize / W) * 4]).collect();
        // The summit: the highest place where the front object stands in the middle of the picture.
        let summit = (0..h).find(|y| (W / 4..W * 3 / 4).any(|x| small[y * W + x] > 128)).unwrap_or(0) as f32 / h as f32;
        Ok(Self { back: dev.decode(back, max)?, front: Some(front), mask: Some((small, W, h)), summit, focus: (0.5, 0.46) })
    }
}
/// Path of the picture the user has now.
pub fn wallpaper() -> String {
    let mut b = [0u16; 520];
    unsafe { let _ = SystemParametersInfoW(SPI_GETDESKWALLPAPER, b.len() as u32, Some(b.as_mut_ptr().cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)])
}

/// Paints the desktop. The same code draws for the screen, for the plain fallback and for checking.
pub struct Painter { pub g: Gfx, pub scene: Scene, pub back: ID2D1Bitmap1, pub front: Option<ID2D1Bitmap1>, pub frame: Frame, pub doc: Desk, pub he: bool, pub unit: f32, pub time: (u16, u16), pub date: Date }
impl Painter {
    pub fn new(dev: Rc<Device>, mut scene: Scene, size: (f32, f32), unit: f32, doc: Desk, he: bool) -> Result<Self> {
        let g = Gfx::new(dev, he)?;
        let back = g.bitmap(&scene.back)?;
        let front = match &scene.front { Some(f) => Some(g.bitmap(f)?), None => None };
        let frame = Frame::cover((scene.back.w as f32, scene.back.h as f32), size, scene.focus);
        // The graphics card has them now.
        scene.back.data = vec![];
        scene.front = None;
        Ok(Self { g, back, front, frame, scene, doc, he, unit, time: (10, 42), date: Date { y: 2026, m: 12, d: 23 } })
    }
    pub fn words(&self, e: &Element) -> String {
        match e.kind {
            Kind::Clock => format!("{}:{:02}", self.time.0, self.time.1),
            Kind::Date => self.date.write(e.format, self.he),
            Kind::Text => if e.text.trim().is_empty() { if self.he { "טקסט".into() } else { "Text".into() } } else { e.text.clone() },
        }
    }
    fn ink(&self, e: &Element, px: f32) -> Option<(windows::Win32::Graphics::DirectWrite::IDWriteTextLayout, [f32; 4])> {
        // An English date in a face without Latin digits would look broken; clock-only faces draw only the clock.
        let f = layout::face(e.font);
        self.g.face(if f.digits_only && e.kind != Kind::Clock { "gs" } else { f.id }, f.track, &self.words(e), px)
    }
    /// Centre and letter size on screen.
    pub fn spot(&self, e: &Element) -> (f32, f32, f32) {
        layout::place(&self.doc, e, &self.frame, self.scene.summit, 50.0 * self.unit, &|e, px| self.ink(e, px).map_or((px, px), |i| (i.1[2], i.1[3])))
    }
    /// What the eye sees of an element, on screen.
    pub fn bounds(&self, e: &Element) -> Rect { let (x, y, px) = self.spot(e); let i = self.ink(e, px).map_or([0.0; 4], |i| i.1); Rect::around(x, y, i[2], i[3]) }
    pub fn text(&self, front: bool) {
        for e in self.doc.els.iter().filter(|e| e.on && e.front == front) {
            let (x, y, px) = self.spot(e);
            if let Some((l, i)) = self.ink(e, px) { self.g.face_at(&l, x - i[2] / 2.0 - i[0], y - i[3] / 2.0 - i[1], hex(e.color, 1.0)) }
        }
    }
    pub fn picture(&self, b: &ID2D1Bitmap1) { let f = &self.frame; self.g.image(b, f.x, f.y, f.w, f.h) }
    /// Picture layers at screen size, so moving things around stays quick.
    pub fn layers(&mut self) -> Result<(ID2D1Bitmap1, Option<ID2D1Bitmap1>)> {
        let mut one = |b: &ID2D1Bitmap1| -> Result<ID2D1Bitmap1> {
            let t = self.g.target(self.frame.sw as u32, self.frame.sh as u32)?;
            unsafe { self.g.dc.SetTarget(&t); self.g.dc.BeginDraw(); self.g.set(shift(0.0, 0.0)); self.g.dc.Clear(None); let f = &self.frame; self.g.image(b, f.x, f.y, f.w, f.h); self.g.dc.EndDraw(None, None)?; self.g.dc.SetTarget(None); }
            Ok(t)
        };
        let (b, f) = (self.back.clone(), self.front.clone());
        Ok((one(&b)?, match f { Some(f) => Some(one(&f)?), None => None }))
    }
    pub fn spots(&self) -> Vec<Spot> { self.doc.els.iter().filter(|e| e.on).map(|e| { let (x, y, px) = self.spot(e); let i = self.ink(e, px).map_or([0.0; 4], |i| i.1); Spot { id: e.id, r: Rect::around(x, y, i[2], i[3]), px } }).collect() }
    /// The element's own shape, as small as the small mask: coverage, width, and its left edge there.
    fn small(&mut self, e: &Element) -> Option<(Vec<u8>, usize, i32, f32)> {
        let (_, mw, _) = self.scene.mask.as_ref()?;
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
        let (mask, mw, mh) = self.scene.mask.as_ref()?;
        let y = ((self.spot(&e).1 - h / 2.0 - self.frame.y) * *mw as f32 / self.frame.w) as i32 - 1;
        Some(layout::hidden(&ink, w, x, y, mask, *mw, *mh))
    }
    /// Moves an element up or down until the front object hides this much of it.
    pub fn hide(&mut self, id: u32, want: f32) {
        let Some(e) = self.doc.get(id).cloned() else { return };
        let Some((ink, w, x, h)) = self.small(&e) else { return };
        let Some((mask, mw, mh)) = self.scene.mask.as_ref() else { return };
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

struct Plain { w: i32, h: i32, bits: Vec<u8> }
thread_local! { static PLAIN: RefCell<Option<Plain>> = const { RefCell::new(None) } }
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_ERASEBKGND => LRESULT(1),
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                PLAIN.with(|b| if let Some(b) = &*b.borrow() {
                    let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: b.w, biHeight: -b.h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
                    SetDIBitsToDevice(dc, 0, 0, b.w as u32, b.h as u32, 0, 0, 0, b.h as u32, b.bits.as_ptr().cast(), &bi, DIB_RGB_COLORS);
                });
                let _ = EndPaint(h, &p);
                LRESULT(0)
            }
            _ => DefWindowProcW(h, m, wp, lp),
        }
    }
}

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

pub struct Layer { pub hwnd: HWND, pub way: Way, pub place: Place, pub p: Painter, layers: Option<Layers>, pub verdict: Option<f32>, check_at: f64, tries: u32, expect: Option<(Vec<u8>, u32, u32)>, origin: POINT }
impl Drop for Layer { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); let _ = RedrawWindow(Some(self.place.parent), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW); } } }

impl Layer {
    pub fn new(p: Painter, way: Way, now: f64) -> Result<Self> {
        unsafe {
            let place = find_place().ok_or_else(|| { crate::app::log("no desktop window was found"); windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL) })?;
            let inst = HINSTANCE(GetModuleHandleW(None)?.0);
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("NoonDesk"), ..Default::default() });
            let ex = WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | if way == Way::Composed { WS_EX_NOREDIRECTIONBITMAP } else { WINDOW_EX_STYLE(0) } | if place.raised { WS_EX_LAYERED } else { WINDOW_EX_STYLE(0) };
            let (w, h) = (p.frame.sw as i32, p.frame.sh as i32);
            let mon = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
            let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let origin = POINT { x: mi.rcMonitor.left, y: mi.rcMonitor.top };
            let mut at = [origin];
            MapWindowPoints(None, Some(place.parent), &mut at);
            let hwnd = CreateWindowExW(ex, w!("NoonDesk"), w!("Noon desktop"), WS_CHILD | WS_CLIPSIBLINGS, at[0].x, at[0].y, w, h, Some(place.parent), None, Some(inst), None)?;
            let mut l = Self { hwnd, way, place, p, layers: None, verdict: None, check_at: now + 1.2, tries: 0, expect: None, origin };
            if l.place.raised { let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA); }
            if way == Way::Composed { l.compose()? } else { l.plain()? }
            // Right below the icons, above the wallpaper.
            let _ = SetWindowPos(hwnd, Some(l.place.under.unwrap_or(HWND_TOP)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            Ok(l)
        }
    }
    fn plain(&mut self) -> Result<()> {
        let (b, w, h) = self.p.flat(1.0)?;
        let bits = self.p.read(&b, w, h)?;
        self.expect = Some(shrink(&bits, w, h));
        PLAIN.with(|p| *p.borrow_mut() = Some(Plain { w: w as i32, h: h as i32, bits }));
        unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); }
        Ok(())
    }
    fn compose(&mut self) -> Result<()> {
        unsafe {
            let dev: IDCompositionDesktopDevice = DCompositionCreateDevice2(&self.p.g.dev.d2d)?;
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
    pub fn refresh(&mut self) -> Result<()> {
        if self.way == Way::Plain { return self.plain() }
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
        let k = 480.0 / self.p.frame.sw;
        let (b, w, h) = self.p.flat(k)?;
        self.expect = Some((self.p.read(&b, w, h)?, w, h));
        Ok(())
    }
    /// The mouse moved over the desktop: near things follow it a little more than far ones. -1..1 on each axis.
    pub fn look(&mut self, x: f32, y: f32, now: f64) {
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
    /// Looks at the real screen, at points where only the desktop is visible, and compares with what we drew. 0..1, or None when it cannot tell.
    pub fn check(&mut self, now: f64) -> Option<f32> {
        if self.verdict.is_some() || now < self.check_at { return None }
        self.tries += 1;
        self.check_at = now + 1.5;
        let (bits, w, h) = self.expect.as_ref()?;
        let (mut same, mut all) = (0, 0);
        unsafe {
            let dc = GetDC(None);
            for i in 0..19 * 11 {
                let (fx, fy) = (((i % 19) as f32 + 0.5) / 19.0, ((i / 19) as f32 + 0.5) / 11.0);
                let pt = POINT { x: self.origin.x + (fx * self.p.frame.sw) as i32, y: self.origin.y + (fy * self.p.frame.sh) as i32 };
                if !matches!(win::class_of(GetAncestor(WindowFromPoint(pt), GA_ROOT)).as_str(), "Progman" | "WorkerW") { continue }
                let c = GetPixel(dc, pt.x, pt.y).0;
                let o = (((fy * *h as f32) as u32 * w + (fx * *w as f32) as u32) * 4) as usize;
                all += 1;
                same += (0..3).all(|k| ((c >> (k * 8)) as u8).abs_diff(bits[o + 2 - k]) < 34) as i32;
            }
            ReleaseDC(None, dc);
        }
        // Fewer than a dozen free points say nothing: a window covers the desktop.
        if all < 12 { return None }
        let r = same as f32 / all as f32;
        // The first frames may come late; give it two more looks before calling it hidden.
        if r > 0.6 || self.tries > 3 { self.verdict = Some(r) }
        self.verdict
    }
    pub fn gone(&self) -> bool { unsafe { !IsWindow(Some(self.hwnd)).as_bool() } }
}
fn shrink(b: &[u8], w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    let k = (w / 480).max(1);
    let (nw, nh) = (w / k, h / k);
    let mut v = Vec::with_capacity((nw * nh * 4) as usize);
    for y in 0..nh { for x in 0..nw { let o = ((y * k * w + x * k) * 4) as usize; v.extend_from_slice(&b[o..o + 4]) } }
    (v, nw, nh)
}
