//! The screen while nobody is at the computer: a big clock on all of it, gone at the first touch.
//! Painted by the processor once a minute, a few rows at a time, and then everything it took for that is given back: no graphics card, no picture in memory.
use crate::app::{Settings, log};
use crate::desk::outline;
use crate::gfx::{Need, Pixels, Type};
use crate::second::far;
use crate::services;
use crate::win::{self, Ev, Notch};
use noon::dates::Date;
use noon::layout::face;
use noon::raster::{Patch, lay};
use noon::shape;
use noon::vigil::{self, AFTER, Card, Plan, TURN};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM, COLORREF};
use windows::Win32::Graphics::Gdi::{BLACK_BRUSH, EnumDisplayMonitors, GetStockObject, HBRUSH, HDC, HMONITOR, ValidateRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{HPOWERNOTIFY, POWERBROADCAST_SETTING, RegisterPowerSettingNotification, UnregisterPowerSettingNotification};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Shell::{QUNS_ACCEPTS_NOTIFICATIONS, QUNS_APP, QUNS_QUIET_TIME, SHQueryUserNotificationState};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w, s};

const INK: [f32; 4] = [1.0; 4];
const SOFT: [f32; 4] = [1.0, 1.0, 1.0, 0.74];
const FACE: [f32; 4] = [0.933, 0.941, 0.961, 1.0];
const SUN: [f32; 4] = [1.0, 0.604, 0.384, 1.0];
const CARD: [f32; 4] = [0.086, 0.094, 0.122, 1.0];

/// For checks: the minutes of waiting are seconds.
pub static SOON: AtomicBool = AtomicBool::new(false);

thread_local! { static OFF: Cell<bool> = const { Cell::new(false) }; static SEEN: Cell<bool> = const { Cell::new(false) }; static LOST: Cell<bool> = const { Cell::new(false) }; static FROM: Cell<(i32, i32)> = const { Cell::new((0, 0)) }; }
extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_SETCURSOR => { SetCursor(None); return LRESULT(1) }
            // A window that comes under the mouse hears of it although nobody moved. A table that trembles is nobody either.
            WM_MOUSEMOVE => { let mut p = POINT::default(); let _ = GetCursorPos(&mut p); let f = FROM.get(); if (p.x - f.0).abs() + (p.y - f.1).abs() > 5 { touched() } return LRESULT(0) }
            WM_KEYDOWN | WM_SYSKEYDOWN | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN | WM_MOUSEWHEEL | WM_CLOSE => { touched(); return LRESULT(0) }
            // Nobody sees cards turn on a dark screen.
            WM_POWERBROADCAST if wp.0 as u32 == PBT_POWERSETTINGCHANGE => { let p = &*(lp.0 as *const POWERBROADCAST_SETTING); if p.PowerSetting == GUID_CONSOLE_DISPLAY_STATE { OFF.set(p.Data[0] == 0); LOST.set(true) } return LRESULT(1) }
            WM_PAINT => { let _ = ValidateRect(Some(h), None); LOST.set(true); return LRESULT(0) }
            _ => {}
        }
        DefWindowProcW(h, m, wp, lp)
    }
}
fn touched() { if !SEEN.replace(true) { win::note(Ev::Awake) } }

/// How long nobody has touched the computer, in seconds, and when that was.
pub fn alone() -> (f64, u32) {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if !unsafe { GetLastInputInfo(&mut i) }.as_bool() { return (0.0, 0) }
    (unsafe { GetTickCount() }.wrapping_sub(i.dwTime) as f64 / 1000.0, i.dwTime)
}
/// A film, a call or a presentation: a program asked Windows to keep the screen on, or fills all of it.
fn watched() -> bool {
    let mut on = 0u32;
    // 16: what all programs together ask for. 2: the screen.
    let asks = unsafe { far::<unsafe extern "system" fn(i32, *const u8, u32, *mut u32, u32) -> i32>(w!("powrprof.dll"), s!("CallNtPowerInformation")).is_some_and(|f| f(16, std::ptr::null(), 0, &mut on, 4) == 0 && on & 2 != 0) };
    asks || unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| ![QUNS_ACCEPTS_NOTIFICATIONS, QUNS_QUIET_TIME, QUNS_APP].contains(&s)) || win::covers(unsafe { GetForegroundWindow() })
}

/// The screens, the main one first.
fn screens() -> Vec<RECT> {
    extern "system" fn each(_: HMONITOR, _: HDC, r: *mut RECT, p: LPARAM) -> windows::core::BOOL { unsafe { (*(p.0 as *mut Vec<RECT>)).push(*r) } true.into() }
    let mut v: Vec<RECT> = vec![];
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&raw mut v as isize)) };
    v.sort_by_key(|r| (r.left, r.top) != (0, 0));
    v
}

/// The digits on a card, and the card itself, as pictures: what it shows and what it is turning to.
struct Flip { card: Card, now: String, old: Vec<u8>, new: Vec<u8>, from: f64 }
#[derive(Default)]
pub struct Idle {
    main: Option<HWND>, more: Vec<HWND>, told: Option<HPOWERNOTIFY>, size: (i32, i32), scale: f32, look: u8, moves: bool, he: bool, heb: bool,
    /// When it came, when somebody touched the computer last before that, who had the keyboard, and which minute is shown.
    since: f64, tick: u32, back: isize, minute: i64, cards: Vec<Flip>, ty: Option<Type>, seen: u8,
    /// When to look again whether anybody is here, and whether the user wanted to see it now.
    asked: f64, forced: bool,
}
impl Idle {
    pub fn on(&mut self, n: &mut Notch, set: &Settings, e: &Ev) {
        match e {
            Ev::Beat if self.main.is_some() => {
                // Without the keyboard not every touch comes to our window.
                let (_, tick) = alone();
                if tick != self.tick {
                    self.tick = tick;
                    let mut p = POINT::default();
                    unsafe { let _ = GetCursorPos(&mut p); }
                    let f = FROM.get();
                    if n.now() > self.since + 0.7 && (p.x, p.y) == f && unsafe { GetForegroundWindow() } != self.main.unwrap_or_default() || (p.x - f.0).abs() + (p.y - f.1).abs() > 5 { return self.end(n) }
                }
                if !set.wait && !self.forced { self.end(n) }
            }
            Ev::Beat if set.wait && n.now() >= self.asked => {
                self.asked = n.now() + 1.0;
                let after = AFTER[(set.wait_after as usize).min(3)] as f64 * if SOON.load(Relaxed) { 1.0 } else { 60.0 };
                if alone().0 >= after && !n.m.stays && !n.m.held { if watched() { self.asked = n.now() + if SOON.load(Relaxed) { 1.0 } else { 20.0 } } else { self.begin(n, set, false) } }
            }
            // The hand that pressed the button is still there for a moment.
            Ev::Tool(crate::view::Act::Rest) => self.begin(n, set, true),
            Ev::Awake => if n.now() > self.since + 0.7 || !self.forced { self.end(n) } else { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } FROM.set((p.x, p.y)); SEEN.set(false) },
            Ev::Screen if self.main.is_some() => self.end(n),
            _ => {}
        }
    }
    /// `forced`: the user wants to see it now.
    pub fn begin(&mut self, n: &mut Notch, set: &Settings, forced: bool) {
        if self.main.is_some() { return }
        let all = screens();
        let Some(r) = all.first().copied() else { return };
        *self = Self { size: (r.right - r.left, r.bottom - r.top), scale: n.scale(), look: set.wait_look.min(2), moves: set.wait_moves, he: set.rtl, heb: set.heb, since: n.now(), tick: alone().1, minute: -1, forced, ..Self::default() };
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); }
        FROM.set((p.x, p.y));
        (SEEN.set(false), LOST.set(false), OFF.set(false));
        let made: Result<Vec<HWND>> = all.iter().map(window).collect();
        match made {
            Ok(v) => { self.main = v.first().copied(); self.more = v[1..].to_vec() }
            Err(e) => return log(&format!("the clock on the whole screen: {e:?}")),
        }
        if let Err(e) = self.draw(n.now()) { log(&format!("the clock on the whole screen: {e:?}")); return self.end(n) }
        unsafe {
            for h in self.more.iter().chain(&self.main) { let _ = SetWindowPos(*h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW); }
            let h = self.main.unwrap_or_default();
            // The key that wakes it is for nobody else.
            self.back = GetForegroundWindow().0 as isize;
            let _ = SetForegroundWindow(h);
            self.told = RegisterPowerSettingNotification(HANDLE(h.0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE).ok();
        }
        self.glow(n);
        n.dark(true);
        log("the clock on the whole screen");
        n.tidy();
    }
    /// How much of it is seen: it comes slowly.
    fn glow(&mut self, n: &Notch) {
        let v = if n.m.calm { 255 } else { (((n.now() - self.since) / 0.7).clamp(0.0, 1.0) * 255.0) as u8 };
        if v == self.seen { return }
        self.seen = v;
        for h in self.more.iter().chain(&self.main) { unsafe { let _ = SetLayeredWindowAttributes(*h, COLORREF(0), v, LWA_ALPHA); } }
    }
    pub fn end(&mut self, n: &mut Notch) {
        let Some(h) = self.main.take() else { return };
        unsafe {
            if let Some(t) = self.told.take() { let _ = UnregisterPowerSettingNotification(t); }
            if GetForegroundWindow() == h && self.back != 0 { let _ = SetForegroundWindow(HWND(self.back as _)); }
            for h in self.more.drain(..).chain([h]) { let _ = DestroyWindow(h); }
        }
        *self = Self::default();
        n.dark(false);
        n.tidy();
    }
    /// Returns when it wants to be asked again.
    pub fn run(&mut self, n: &Notch) -> Option<f64> {
        self.main?;
        self.glow(n);
        let now = n.now();
        if OFF.get() { return Some(1.0) }
        if LOST.replace(false) { self.minute = -1 }
        if let Err(e) = self.draw(now) { log(&format!("the clock on the whole screen: {e:?}")) }
        let turning = self.cards.iter().any(|c| now - c.from < TURN as f64);
        Some(if self.seen < 255 || turning { 0.012 } else if self.look == 1 { 1.0 - (services::now().ms as f64 / 1000.0).min(0.99) + 0.005 } else { 0.3 })
    }
    fn draw(&mut self, now: f64) -> Result<()> {
        let Some(h) = self.main else { return Ok(()) };
        let t = services::now();
        let day = Date { y: t.y, m: t.mo as u32, d: t.d as u32 };
        let minute = day.days() * 1440 + t.h as i64 * 60 + t.m as i64;
        let (w, high) = self.size;
        if minute != self.minute {
            self.minute = minute;
            let ty = Type::new(Need::Only(&["heavy", "gs"]))?;
            let p = vigil::plan(self.look, w as f32, high as f32, self.scale, minute, self.moves);
            let words = [t.h.to_string(), format!("{:02}", t.m), format!("{:02}", t.s)];
            if self.look == 1 {
                // The cards stand somewhere else now, with what they showed; then they turn.
                let old = std::mem::take(&mut self.cards);
                for (i, c) in p.cards.iter().enumerate() { let was = old.get(i).map_or(&words[i], |o| &o.now); self.cards.push(Flip { card: *c, now: was.clone(), old: vec![], new: picture(c, was, i == 2, &ty), from: -9.0 }) }
                paint(h, &p, None, &self.cards, &ty, &date(day, self.he, self.heb))?;
                self.ty = Some(ty);
            } else { paint(h, &p, Some(&format!("{}:{}", words[0], words[1])), &[], &ty, &date(day, self.he, self.heb))? }
        }
        if self.look != 1 { return Ok(()) }
        let Some(ty) = &self.ty else { return Ok(()) };
        for (i, c) in self.cards.iter_mut().enumerate() {
            let word = match i { 0 => t.h.to_string(), 1 => format!("{:02}", t.m), _ => format!("{:02}", t.s) };
            if word != c.now {
                c.old = std::mem::replace(&mut c.new, picture(&c.card, &word, i == 2, ty));
                (c.now, c.from) = (word, now);
            }
            if c.old.is_empty() { continue }
            let part = ((now - c.from) / TURN as f64) as f32;
            if part >= 1.0 { c.old = vec![]; show(h, &c.card, &c.new)?; continue }
            let (cw, ch) = (c.card.b[2] as usize, c.card.b[3] as usize);
            win::paint_at(h, (c.card.b[0] as i32, c.card.b[1] as i32), cw as i32, ch as i32, |out| { vigil::turn(&c.old, &c.new, cw, ch, part, out); Ok(()) })?;
        }
        Ok(())
    }
}
fn window(r: &RECT) -> Result<HWND> {
    unsafe {
        let inst = GetModuleHandleW(None)?.into();
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), lpszClassName: w!("NoonIdle"), ..Default::default() });
        let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED, w!("NoonIdle"), w!("Noon"), WS_POPUP, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, Some(inst), None)?;
        // Nothing of it is seen before it is painted.
        SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA)?;
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        Ok(h)
    }
}
fn date(d: Date, he: bool, heb: bool) -> String { let s = d.write(0, he); if he && heb { format!("{s} · {}", d.hebrew()) } else { s } }

/// Letters by their middle, as pixels of a screen of this size.
fn letters(ty: &Type, s: &str, (cx, cy, px): (f32, f32, f32), size: (usize, usize)) -> Option<Patch> {
    let f = face("heavy");
    let (l, ink) = ty.face(f.id, f.track, s, px)?;
    Patch::fill(&outline(&l, cx - ink[2] / 2.0 - ink[0], cy - ink[3] / 2.0 - ink[1]).ok()?, 1.0, 0.0, 0.0, size)
}
fn line(ty: &Type, s: &str, (cx, cy, px): (f32, f32, f32), size: (usize, usize)) -> Option<Patch> {
    let (l, w) = ty.line(s, px, 500, size.0 as f32)?;
    Patch::fill(&outline(&l, cx - w / 2.0, cy - unsafe { l.GetMaxHeight() } / 2.0).ok()?, 1.0, 0.0, 0.0, size)
}
/// Everything there is to see, a few rows at a time.
fn rows(p: &Plan, clock: Option<&str>, cards: &[Flip], ty: &Type, date: &str, mut each: impl FnMut(usize, usize, &dyn Fn(&mut [u8])) -> Result<()>) -> Result<()> {
    let size = (p.w as usize, p.h as usize);
    let mut all = vec![];
    if let Some(s) = clock && let Some(c) = letters(ty, s, p.clock, size) { all.push((c, INK)) }
    if let Some(c) = line(ty, date, p.date, size) { all.push((c, SOFT)) }
    for y in (0..size.1).step_by(BAND) {
        let n = BAND.min(size.1 - y);
        each(y, n, &|out| {
            p.back((0, y, size.0), out);
            for (c, ink) in &all {
                for (j, row) in c.cover.chunks_exact(c.w).enumerate() {
                    let at = c.y as usize + j;
                    if at >= y && at < y + n { let i = ((at - y) * size.0 + c.x as usize) * 4; lay(&mut out[i..i + c.w * 4], row, *ink, None) }
                }
            }
            for c in cards {
                let (b, row) = (c.card.b, c.card.b[2] as usize * 4);
                for (j, r) in c.new.chunks_exact(row).enumerate() {
                    let at = b[1] as usize + j;
                    if at >= y && at < y + n { let i = ((at - y) * size.0 + b[0] as usize) * 4; out[i..i + row].copy_from_slice(r) }
                }
            }
        })?;
    }
    Ok(())
}
const BAND: usize = 90;
fn paint(h: HWND, p: &Plan, clock: Option<&str>, cards: &[Flip], ty: &Type, date: &str) -> Result<()> { rows(p, clock, cards, ty, date, |y, n, fill| win::paint_at(h, (0, y as i32), p.w as i32, n as i32, |out| { fill(out); Ok(()) })) }
fn show(h: HWND, c: &Card, face: &[u8]) -> Result<()> { win::paint_at(h, (c.b[0] as i32, c.b[1] as i32), c.b[2] as i32, c.b[3] as i32, |out| { out.copy_from_slice(face); Ok(()) }) }
/// A card with its digits, on black.
fn picture(c: &Card, s: &str, small: bool, ty: &Type) -> Vec<u8> {
    let (w, h) = (c.b[2] as usize, c.b[3] as usize);
    let mut out = [0, 0, 0, 255].repeat(w * h);
    if let Some(p) = Patch::fill(&shape::tile(0.0, 0.0, w as f32, h as f32, c.r), 1.0, 0.0, 0.0, (w, h)) { p.lay(&mut out, w, CARD) }
    // As large as two of the widest digits may be, the same for every number.
    let f = face("heavy");
    let px = ty.face(f.id, f.track, "00", c.px).map_or(c.px, |(_, ink)| c.px * (w as f32 * 0.80 / ink[2]).min(1.0));
    if let Some(p) = letters(ty, s, (w as f32 / 2.0, h as f32 / 2.0, px), (w, h)) { p.lay(&mut out, w, if small { SUN } else { FACE }) }
    // The seam it turns around.
    let half = ((h as f32 / 190.0).round() as usize).max(1);
    out[(h / 2 - half) * w * 4..(h / 2 + half) * w * 4].copy_from_slice(&[0, 0, 0, 255].repeat(w * 2 * half));
    out
}
/// How it will look, small, to choose from; or as large as wanted. `minute`: where it has wandered to.
pub fn sample(look: u8, w: u32, h: u32, he: bool, minute: i64) -> Result<Pixels> {
    let ty = Type::new(Need::Only(&["heavy", "gs"]))?;
    let p = vigil::plan(look, w as f32, h as f32, h as f32 / 1080.0, minute, false);
    let mut data = vec![0; (w * h * 4) as usize];
    let day = Date { y: 2026, m: 12, d: 24 };
    let cards: Vec<Flip> = p.cards.iter().zip(["10", "42", "36"]).enumerate().map(|(i, (c, s))| Flip { card: *c, now: s.into(), old: vec![], new: picture(c, s, i == 2, &ty), from: 0.0 }).collect();
    rows(&p, (look != 1).then_some("10:42"), &cards, &ty, &date(day, he, he), |y, n, fill| { let row = w as usize * 4; fill(&mut data[y * row..(y + n) * row]); Ok(()) })?;
    Ok(Pixels { w, h, data })
}
