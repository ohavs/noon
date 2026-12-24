//! A colour from the screen: the screen stands still, and a round magnifying glass goes with the mouse and shows its points, large.
//! No graphics card: only the place where the glass was and the one where it is now are put on the window.
use crate::desk::outline;
use crate::gfx::{Need, Type};
use crate::snap::{Frozen, top_down};
use noon::hue;
use noon::raster::{Raster, lay};
use noon::shape;
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

#[derive(Clone, Copy, PartialEq)]
enum In { Move(i32, i32), Up(i32, i32), Step(i32, i32), Take, Cancel, Paint }
thread_local! { static IN: RefCell<Vec<In>> = const { RefCell::new(Vec::new()) } }
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let note = |i| IN.with(|v| v.borrow_mut().push(i));
    let (x, y) = ((lp.0 & 0xffff) as i16 as i32, ((lp.0 >> 16) & 0xffff) as i16 as i32);
    unsafe {
        match m {
            WM_MOUSEMOVE => note(In::Move(x, y)),
            WM_LBUTTONDOWN => { SetCapture(h); }
            WM_LBUTTONUP => { let _ = ReleaseCapture(); note(In::Up(x, y)) }
            WM_RBUTTONUP | WM_CLOSE => note(In::Cancel),
            // The glass is the pointer now.
            WM_SETCURSOR => { SetCursor(None); return LRESULT(1) }
            WM_KEYDOWN => { let far = if GetKeyState(VK_SHIFT.0 as i32) < 0 { 10 } else { 1 }; match VIRTUAL_KEY(wp.0 as u16) { VK_ESCAPE => note(In::Cancel), VK_RETURN | VK_SPACE => note(In::Take), VK_LEFT => note(In::Step(-far, 0)), VK_RIGHT => note(In::Step(far, 0)), VK_UP => note(In::Step(0, -far)), VK_DOWN => note(In::Step(0, far)), _ => {} } }
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => { let _ = ValidateRect(Some(h), None); note(In::Paint) }
            _ => return DefWindowProcW(h, m, wp, lp),
        }
    }
    LRESULT(0)
}

pub enum Got { Wait, Colour(u32), Cancel }
/// So many points of the screen are seen from side to side, and how wide each is.
const SEEN: i32 = 11;
const EACH: f32 = 12.0;
/// What lies over the screen: where, and its points, dark by as much as they cover.
struct Over { at: RECT, data: Vec<u8> }
pub struct Lens { hwnd: HWND, still: Frozen, at: (i32, i32), drawn: Option<Over>, ty: Type, s: f32, glass: Vec<u8>, half: i32 }
impl Drop for Lens { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }

impl Lens {
    pub fn open(still: Frozen, s: f32) -> Result<Self> {
        unsafe {
            let inst = HINSTANCE(GetModuleHandleW(None)?.0);
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("NoonLens"), ..Default::default() });
            let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("NoonLens"), w!("Noon"), WS_POPUP, still.x, still.y, still.w, still.h, None, None, Some(inst), None)?;
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA)?;
            IN.with(|v| v.borrow_mut().clear());
            let mut m = POINT::default();
            let _ = GetCursorPos(&mut m);
            let (glass, half) = glass(s);
            let mut l = Self { hwnd, at: (m.x - still.x, m.y - still.y), still, drawn: None, ty: Type::new(Need::Only(&[]))?, s, glass, half };
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
            l.paint(true);
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
            Ok(l)
        }
    }
    fn point(&self, x: i32, y: i32) -> [u8; 4] { let f = &self.still; let i = (y.clamp(0, f.h - 1) as usize * f.w as usize + x.clamp(0, f.w - 1) as usize) * 4; [f.data[i], f.data[i + 1], f.data[i + 2], 255] }
    fn colour(&self) -> u32 { let p = self.point(self.at.0, self.at.1); (p[2] as u32) << 16 | (p[1] as u32) << 8 | p[0] as u32 }
    pub fn run(&mut self) -> Got {
        let q = IN.with(|v| std::mem::take(&mut *v.borrow_mut()));
        let (mut moved, mut all) = (false, false);
        for e in q {
            match e {
                In::Cancel => return Got::Cancel,
                In::Move(x, y) => { moved |= self.at != (x, y); self.at = (x, y) }
                In::Up(x, y) => { self.at = (x, y); return Got::Colour(self.colour()) }
                In::Take => return Got::Colour(self.colour()),
                // One point at a time, for whoever wants exactly that one.
                In::Step(x, y) => { self.at = ((self.at.0 + x).clamp(0, self.still.w - 1), (self.at.1 + y).clamp(0, self.still.h - 1)); moved = true; unsafe { let _ = SetCursorPos(self.at.0 + self.still.x, self.at.1 + self.still.y); } }
                In::Paint => all = true,
            }
        }
        if moved || all { self.paint(all) }
        Got::Wait
    }
    /// The glass with what is under it, and the colour in words below it, or above when there is no room.
    fn over(&self) -> Over {
        let ((x, y), n, s) = (self.at, self.half * 2, self.s);
        let c = self.colour();
        let (tag, tw, th) = self.tag(&hue::text(c, 0, false)).unwrap_or_default();
        let (r, gap) = ((SEEN as f32 * EACH / 2.0 * s) as i32, (10.0 * s) as i32);
        let below = y + r + gap + th < self.still.h;
        let ty = if below { self.half + r + gap } else { self.half - r - gap - th };
        // The tag may be lower than the shadow of the glass reaches.
        let (up, down) = ((-ty).max(0), (ty + th - n).max(0));
        let (w, h) = (n, n + up + down);
        let mut data = vec![0u8; (w * h * 4) as usize];
        let e = EACH * s;
        let side = SEEN as f32 * e / 2.0;
        for j in 0..n {
            for i in 0..n {
                let g = &self.glass[((j * n + i) * 4) as usize..][..4];
                let o = &mut data[(((j + up) * w + i) * 4) as usize..][..4];
                // How much of the picture shows here is kept where the glass has no colour of its own.
                let (fx, fy) = (i as f32 + 0.5 - self.half as f32 + side, j as f32 + 0.5 - self.half as f32 + side);
                let seen = g[2] as u32;
                if seen > 0 {
                    let p = self.point(x + (fx / e).floor() as i32 - SEEN / 2, y + (fy / e).floor() as i32 - SEEN / 2);
                    for k in 0..3 { o[k] = (p[k] as u32 * seen / 255) as u8 }
                }
                let white = g[0] as u32;
                for k in 0..3 { o[k] = (o[k] as u32 + white).min(255) as u8 }
                o[3] = g[3];
            }
        }
        let tx = (w - tw) / 2;
        for j in 0..th { for i in 0..tw {
            let q = &tag[((j * tw + i) * 4) as usize..][..4];
            let o = &mut data[(((j + up + ty) * w + i + tx) * 4) as usize..][..4];
            for k in 0..4 { o[k] = (q[k] as u32 + o[k] as u32 * (255 - q[3] as u32) / 255).min(255) as u8 }
        } }
        let (l, t) = (x - self.half, y - self.half - up);
        Over { at: RECT { left: l, top: t, right: l + w, bottom: t + h }, data }
    }
    fn tag(&self, words: &str) -> Option<(Vec<u8>, i32, i32)> {
        let s = self.s;
        let (l, ink) = self.ty.face("gs", 0.0, words, 14.5 * s)?;
        let (w, h) = (((ink[2] + 22.0 * s) / 2.0).ceil() as i32 * 2, (28.0 * s) as i32);
        let mut out = vec![0u8; (w * h * 4) as usize];
        let mut body = Raster::new(w as usize, h as usize);
        body.path(&shape::tile(0.0, 0.0, w as f32, h as f32, 11.0 * s), 1.0, 0.0, 0.0);
        lay(&mut out, &body.cover(), [0.027, 0.031, 0.043, 1.0], None);
        let mut ws = Raster::new(w as usize, h as usize);
        ws.path(&outline(&l, (w as f32 - ink[2]) / 2.0 - ink[0], (h as f32 - ink[3]) / 2.0 - ink[1]).ok()?, 1.0, 0.0, 0.0);
        lay(&mut out, &ws.cover(), [1.0; 4], None);
        Some((out, w, h))
    }
    fn paint(&mut self, all: bool) {
        let new = self.over();
        let (f, old) = (&self.still, self.drawn.take().map(|o| o.at));
        let cut = |r: RECT| RECT { left: r.left.max(0), top: r.top.max(0), right: r.right.min(f.w), bottom: r.bottom.min(f.h) };
        // Where it was and where it is go in one piece when they are near, so that nothing flickers in between.
        let mut parts = vec![];
        match old {
            _ if all => parts.push(RECT { left: 0, top: 0, right: f.w, bottom: f.h }),
            Some(o) => {
                let u = RECT { left: o.left.min(new.at.left), top: o.top.min(new.at.top), right: o.right.max(new.at.right), bottom: o.bottom.max(new.at.bottom) };
                let size = |r: &RECT| (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
                if size(&u) < (size(&o) + size(&new.at)) * 3 / 2 { parts.push(u) } else { parts.extend([new.at, o]) }
            }
            None => parts.push(new.at),
        }
        unsafe {
            let dc = GetDC(Some(self.hwnd));
            let mut out: Vec<u8> = vec![];
            for r in parts.into_iter().map(cut).filter(|r| r.right > r.left && r.bottom > r.top) {
                // Only the whole screen is so high that it goes in bands.
                let band = if all { 128 } else { r.bottom - r.top };
                for top in (r.top..r.bottom).step_by(band as usize) {
                    let r = RECT { top, bottom: (top + band).min(r.bottom), ..r };
                    out.clear();
                    for y in r.top..r.bottom {
                        let line = out.len();
                        out.extend_from_slice(&f.data[(y as usize * f.w as usize + r.left as usize) * 4..][..(r.right - r.left) as usize * 4]);
                        if y < new.at.top || y >= new.at.bottom { continue }
                        for x in r.left.max(new.at.left)..r.right.min(new.at.right) {
                            let q = &new.data[(((y - new.at.top) * (new.at.right - new.at.left) + x - new.at.left) * 4) as usize..][..4];
                            if q[3] == 0 { continue }
                            let o = &mut out[line + ((x - r.left) * 4) as usize..][..4];
                            for i in 0..3 { o[i] = (q[i] as u32 + o[i] as u32 * (255 - q[3] as u32) / 255).min(255) as u8 }
                        }
                    }
                    SetDIBitsToDevice(dc, r.left, r.top, (r.right - r.left) as u32, (r.bottom - r.top) as u32, 0, 0, 0, (r.bottom - r.top) as u32, out.as_ptr().cast(), &top_down(r.right - r.left, r.bottom - r.top), DIB_RGB_COLORS);
                }
            }
            let _ = GdiFlush();
            ReleaseDC(Some(self.hwnd), dc);
        }
        self.drawn = Some(new);
    }
    /// Whether the mouse is where something of ours is.
    pub fn mouse(&self) -> (i32, i32) { (self.at.0 + self.still.x, self.at.1 + self.still.y) }
}
/// The glass itself, which stays the same: for each point how much white, nothing, how much of the picture, and how much of the screen it covers. And half its width.
fn glass(s: f32) -> (Vec<u8>, i32) {
    let (e, line) = (EACH * s, (2.0 * s).max(1.0));
    let r = SEEN as f32 * e / 2.0;
    let half = (r + 3.0 * s + 22.0 * s).ceil() as i32;
    let n = half * 2;
    let mut out = vec![0u8; (n * n * 4) as usize];
    for j in 0..n {
        for i in 0..n {
            let (x, y) = (i as f32 + 0.5 - half as f32, j as f32 + 0.5 - half as f32);
            let d = (x * x + y * y).sqrt();
            let (inside, ring) = ((r + 0.5 - d).clamp(0.0, 1.0), (r + 3.0 * s + 0.5 - d).clamp(0.0, 1.0));
            // A soft shadow, a little lower than the glass.
            let sh = { let y = y - 6.0 * s; let k = (((x * x + y * y).sqrt() - r) / (16.0 * s)).clamp(0.0, 1.0); (1.0 - k) * (1.0 - k) * 0.42 };
            // The point that is taken: a white frame in a thin dark one. The others: thin lines between them.
            let m = x.abs().max(y.abs()) - e / 2.0;
            let frame = ((line - (m - line / 2.0).abs() * 2.0) / 2.0 + 0.5).clamp(0.0, 1.0);
            let dark = if m > line { ((line + 1.5 * s - m) + 0.5).clamp(0.0, 1.0) * 0.8 } else { 0.0 };
            let grid = if (x + r).rem_euclid(e).min((y + r).rem_euclid(e)) < 1.0 { 0.14 } else { 0.0 };
            let pic = inside * (1.0 - frame) * (1.0 - dark.max(grid));
            let white = inside * frame + (ring - inside).max(0.0);
            let a = ring + (1.0 - ring) * sh;
            let o = &mut out[((j * n + i) * 4) as usize..][..4];
            o.copy_from_slice(&[white, 0.0, pic, a].map(|v| (v * 255.0).round() as u8));
        }
    }
    (out, half)
}
