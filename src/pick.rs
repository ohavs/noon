//! Choosing what to take: the screen stands still and gets darker, and the part under the mouse or between two corners stays bright.
//! No graphics card and no second copy of the screen: only what changed since the last move is put on the window.
use crate::desk::outline;
use crate::gfx::{Need, Type};
use crate::snap::{Frozen, top_down};
use crate::win::class_of;
use noon::raster::{Raster, lay};
use noon::shape;
use std::cell::RefCell;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Result, w};

#[derive(Clone, Copy, PartialEq)]
enum In { Move(i32, i32), Down(i32, i32), Up(i32, i32), Cancel, Paint }
thread_local! { static IN: RefCell<Vec<In>> = const { RefCell::new(Vec::new()) } }
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let note = |i| IN.with(|v| v.borrow_mut().push(i));
    let (x, y) = ((lp.0 & 0xffff) as i16 as i32, ((lp.0 >> 16) & 0xffff) as i16 as i32);
    unsafe {
        match m {
            WM_MOUSEMOVE => note(In::Move(x, y)),
            WM_LBUTTONDOWN => { SetCapture(h); note(In::Down(x, y)) }
            WM_LBUTTONUP => { let _ = ReleaseCapture(); note(In::Up(x, y)) }
            WM_RBUTTONUP | WM_CLOSE => note(In::Cancel),
            WM_KEYDOWN if VIRTUAL_KEY(wp.0 as u16) == VK_ESCAPE => note(In::Cancel),
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => { let _ = ValidateRect(Some(h), None); note(In::Paint) }
            _ => return DefWindowProcW(h, m, wp, lp),
        }
    }
    LRESULT(0)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way { Area, Window, Screen }
pub enum Got { Wait(f64), Part(RECT), Cancel }

pub struct Pick { hwnd: HWND, still: Option<Frozen>, wins: Vec<RECT>, way: Way, from: Option<(i32, i32)>, at: Option<(i32, i32)>, drawn: Option<RECT>, label: Option<(RECT, Vec<u8>)>, first: bool, ty: Type, s: f32, t0: Instant }
impl Drop for Pick { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }

/// Every window that is seen, the topmost first, as rectangles on the still picture.
fn windows(still: &Frozen) -> Vec<RECT> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let all = &mut *(l.0 as *mut Vec<RECT>);
            let mut hidden = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut hidden).cast(), 4);
            // Windows one can click through are decoration, and so is our own island.
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || hidden != 0 || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0 || matches!(class_of(h).as_str(), "Noon" | "NoonPick" | "NoonDim") { return true.into() }
            let mut r = RECT::default();
            // Without the invisible border around it, that is there for the mouse.
            if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size_of::<RECT>() as u32).is_err() && GetWindowRect(h, &mut r).is_err() { return true.into() }
            all.push(r);
        }
        true.into()
    }
    let mut all: Vec<RECT> = vec![];
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&raw mut all as isize)); }
    all.iter().map(|r| cross(&RECT { left: r.left - still.x, top: r.top - still.y, right: r.right - still.x, bottom: r.bottom - still.y }, &RECT { left: 0, top: 0, right: still.w, bottom: still.h })).filter(|r| r.right - r.left > 24 && r.bottom - r.top > 24).collect()
}
fn cross(a: &RECT, b: &RECT) -> RECT { RECT { left: a.left.max(b.left), top: a.top.max(b.top), right: a.right.min(b.right), bottom: a.bottom.min(b.bottom) } }
fn has(r: &RECT, x: i32, y: i32) -> bool { x >= r.left && x < r.right && y >= r.top && y < r.bottom }

impl Pick {
    pub fn open(still: Frozen, way: Way, s: f32) -> Result<Self> {
        unsafe {
            let wins = windows(&still);
            let inst = HINSTANCE(GetModuleHandleW(None)?.0);
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(None, IDC_CROSS)?, lpszClassName: w!("NoonPick"), ..Default::default() });
            let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("NoonPick"), w!("Noon"), WS_POPUP, still.x, still.y, still.w, still.h, None, None, Some(inst), None)?;
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA)?;
            IN.with(|v| v.borrow_mut().clear());
            let mut p = Self { hwnd, still: Some(still), wins, way, from: None, at: None, drawn: None, label: None, first: true, ty: Type::new(Need::Only(&[]))?, s, t0: Instant::now() };
            let mut m = POINT::default();
            let _ = GetCursorPos(&mut m);
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
            p.at = p.still.as_ref().map(|f| (m.x - f.x, m.y - f.y));
            p.paint();
            p.t0 = Instant::now();
            Ok(p)
        }
    }
    pub fn turn(&mut self, way: Way) { (self.way, self.from) = (way, None); self.paint() }
    /// Lets go of the picture of the screen, to keep a part of it.
    pub fn done(&mut self) -> Option<Frozen> { self.still.take() }

    /// The part that is chosen now.
    fn part(&self) -> Option<RECT> {
        let (f, (x, y)) = (self.still.as_ref()?, self.at?);
        if let Some((a, b)) = self.from.filter(|a| self.way == Way::Area && (a.0 - x).abs().max((a.1 - y).abs()) >= (4.0 * self.s) as i32) {
            let r = cross(&RECT { left: a.min(x), top: b.min(y), right: a.max(x), bottom: b.max(y) }, &RECT { left: 0, top: 0, right: f.w, bottom: f.h });
            return (r.right > r.left && r.bottom > r.top).then_some(r);
        }
        if self.way != Way::Screen && let Some(r) = self.wins.iter().find(|r| has(r, x, y)) { return Some(*r) }
        unsafe {
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x: x + f.x, y: y + f.y }, MONITOR_DEFAULTTONEAREST), &mut i);
            let r = i.rcMonitor;
            Some(cross(&RECT { left: r.left - f.x, top: r.top - f.y, right: r.right - f.x, bottom: r.bottom - f.y }, &RECT { left: 0, top: 0, right: f.w, bottom: f.h }))
        }
    }
    pub fn run(&mut self) -> Got {
        let q = IN.with(|v| std::mem::take(&mut *v.borrow_mut()));
        for (i, e) in q.iter().enumerate() {
            match *e {
                In::Cancel => return Got::Cancel,
                In::Move(x, y) => { self.at = Some((x, y)); if !matches!(q.get(i + 1), Some(In::Move(..))) { self.paint() } }
                In::Down(x, y) => { (self.at, self.from) = (Some((x, y)), Some((x, y))); self.paint() }
                In::Up(x, y) => {
                    // The point where it is let go still belongs to it.
                    self.at = Some((x, y));
                    let part = self.from.and_then(|_| self.part());
                    self.from = None;
                    if let Some(r) = part { return Got::Part(r) }
                }
                In::Paint => { (self.drawn, self.first) = (None, true); self.paint() }
            }
        }
        let a = (self.t0.elapsed().as_secs_f32() / 0.12).min(1.0);
        unsafe { let _ = SetLayeredWindowAttributes(self.hwnd, COLORREF(0), (a * 255.0) as u8, LWA_ALPHA); }
        Got::Wait(if a < 1.0 { 0.008 } else { 1.0 })
    }

    /// The size of the part, in a small dark tile below it, or in it when there is no room.
    fn tag(&self, r: &RECT) -> Option<(RECT, Vec<u8>)> {
        let (f, s) = (self.still.as_ref()?, self.s);
        let (l, ink) = self.ty.face("gs", 0.0, &format!("{} × {}", r.right - r.left, r.bottom - r.top), 13.5 * s)?;
        let (w, h) = ((ink[2] + 22.0 * s).ceil() as i32, (28.0 * s) as i32);
        let y = if r.bottom + h + (8.0 * s) as i32 <= f.h { r.bottom + (8.0 * s) as i32 } else { r.bottom - h - (8.0 * s) as i32 };
        let x = (r.right - w).clamp(0, (f.w - w).max(0));
        let at = RECT { left: x, top: y.max(0), right: x + w, bottom: y.max(0) + h };
        let mut out = vec![0u8; (w * h * 4) as usize];
        let mut body = Raster::new(w as usize, h as usize);
        body.path(&shape::tile(0.0, 0.0, w as f32, h as f32, 10.0 * s), 1.0, 0.0, 0.0);
        lay(&mut out, &body.cover(), [0.027, 0.031, 0.043, 1.0], None);
        let mut words = Raster::new(w as usize, h as usize);
        words.path(&outline(&l, (w as f32 - ink[2]) / 2.0 - ink[0], (h as f32 - ink[3]) / 2.0 - ink[1]).ok()?, 1.0, 0.0, 0.0);
        lay(&mut out, &words.cover(), [1.0; 4], None);
        Some((at, out))
    }
    fn paint(&mut self) {
        let new = self.part();
        if new == self.drawn && !self.first { return }
        let tag = new.and_then(|r| self.tag(&r));
        let line = (2.0 * self.s).round().max(1.0) as i32;
        let grown = |r: RECT| RECT { left: r.left - line, top: r.top - line, right: r.right + line, bottom: r.bottom + line };
        let Some(f) = &self.still else { return };
        let all = RECT { left: 0, top: 0, right: f.w, bottom: f.h };
        unsafe {
            // Everything the old and the new one touch, without the middle that is bright in both.
            let area = CreateRectRgnIndirect(&if self.first { all } else { RECT::default() });
            let add = |r: &RECT, how| { let g = CreateRectRgnIndirect(r); CombineRgn(Some(area), Some(area), Some(g), how); let _ = DeleteObject(g.into()); };
            if !self.first {
                for r in [self.drawn, new].into_iter().flatten() { add(&grown(r), RGN_OR) }
                if let (Some(a), Some(b)) = (self.drawn, new) { let m = cross(&a, &b); if m.right > m.left && m.bottom > m.top { add(&m, RGN_DIFF) } }
                for t in [&self.label, &tag].into_iter().flatten() { add(&t.0, RGN_OR) }
            }
            add(&all, RGN_AND);
            let n = GetRegionData(area, 0, None);
            // Words of four bytes, so that it lies in memory as Windows wants it.
            let mut data = vec![0u32; n as usize / 4 + 1];
            GetRegionData(area, n, Some(data.as_mut_ptr().cast()));
            let _ = DeleteObject(area.into());
            let count = data[2] as usize;
            let dc = GetDC(Some(self.hwnd));
            let mut out: Vec<u8> = vec![];
            for r in data[8..].chunks_exact(4).take(count) {
                let r = RECT { left: r[0] as i32, top: r[1] as i32, right: r[2] as i32, bottom: r[3] as i32 };
                // A high piece goes in bands, so little memory does.
                for top in (r.top..r.bottom).step_by(128) {
                    let r = RECT { top, bottom: (top + 128).min(r.bottom), ..r };
                    fill(f, &r, new.map(|n| (n, grown(n))), tag.as_ref(), &mut out);
                    SetDIBitsToDevice(dc, r.left, r.top, (r.right - r.left) as u32, (r.bottom - r.top) as u32, 0, 0, 0, (r.bottom - r.top) as u32, out.as_ptr().cast(), &top_down(r.right - r.left, r.bottom - r.top), DIB_RGB_COLORS);
                }
            }
            let _ = GdiFlush();
            ReleaseDC(Some(self.hwnd), dc);
        }
        (self.drawn, self.label, self.first) = (new, tag, false);
    }
}
/// Pixels of one rectangle: the screen, darker outside of the chosen part, the white line around that, and the tile with its size.
fn fill(f: &Frozen, r: &RECT, part: Option<(RECT, RECT)>, tag: Option<&(RECT, Vec<u8>)>, out: &mut Vec<u8>) {
    out.clear();
    for y in r.top..r.bottom {
        let row = &f.data[(y as usize * f.w as usize + r.left as usize) * 4..][..(r.right - r.left) as usize * 4];
        let line = out.len();
        for (i, p) in row.chunks_exact(4).enumerate() {
            let x = r.left + i as i32;
            match part {
                Some((a, _)) if has(&a, x, y) => out.extend_from_slice(p),
                Some((_, b)) if has(&b, x, y) => out.extend_from_slice(&[255; 4]),
                _ => out.extend_from_slice(&[(p[0] >> 1) + 5, (p[1] >> 1) + 3, (p[2] >> 1) + 3, 255]),
            }
        }
        let Some((t, data)) = tag.filter(|t| y >= t.0.top && y < t.0.bottom) else { continue };
        let w = t.right - t.left;
        for x in r.left.max(t.left)..r.right.min(t.right) {
            let q = &data[(((y - t.top) * w + x - t.left) * 4) as usize..][..4];
            let o = &mut out[line + ((x - r.left) * 4) as usize..][..4];
            for i in 0..3 { o[i] = (q[i] as u32 + o[i] as u32 * (255 - q[3] as u32) / 255).min(255) as u8 }
        }
    }
}
