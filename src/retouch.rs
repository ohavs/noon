//! Drawing on a screenshot: the island opens until the picture fits, with every tool in the same place. It exists only while it is open.
use crate::gfx::*;
use crate::snap::{self, Shot};
use crate::win::Canvas;
use noon::forms;
use noon::marks::*;
use noon::motion::{SOFT, Spring, progress};
use noon::shape::{self, P, Seg};
use std::cell::RefCell;
use std::path::PathBuf;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Gdi::{BLACK_BRUSH, GetStockObject, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

#[derive(Clone, Copy)]
enum In { Move(f32, f32), Leave, Down(f32, f32), Up, /// With Ctrl, with Shift: as they were when it was pressed. A moment later a quick hand has let them go.
    Key(u16, bool, bool), Char(u16), Front(bool), Close, Paint }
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
            WM_KEYDOWN => note(In::Key(wp.0 as u16, GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0)),
            WM_CHAR => note(In::Char(wp.0 as u16)),
            WM_ACTIVATE => { note(In::Front(wp.0 & 0xffff != 0)); return DefWindowProcW(h, m, wp, lp) }
            WM_CLOSE => note(In::Close),
            WM_DISPLAYCHANGE => note(In::Paint),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
    }
    LRESULT(0)
}

unsafe extern "system" fn quiet(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { unsafe { DefWindowProcW(h, m, wp, lp) } }

const SUN: Rgba = hex(0xff9a62, 1.0);
const DARK: Rgba = hex(0x0c0d11, 1.0);
/// Rows: the first line, the picture, the tools, the colours. All in units.
const ROW: f32 = 44.0;
const GAP: f32 = 10.0;
const SIDE: f32 = 18.0;
const TOP: f32 = GAP + ROW + GAP;
const FOOT: f32 = GAP + ROW + GAP + ROW + 12.0;
/// How far the ears reach out beside the body, and a little air for the spring.
const EAR: f32 = 17.0;
const AIR: f32 = 5.0;
const BELOW: f32 = 14.0;
/// How long a hand has to rest at the end of its line, how far it may tremble meanwhile, and how long the line takes to become the form it stands for.
const REST: f64 = 0.65;
const CALM: f32 = 4.0;
const TURN: f64 = 0.18;

/// What the user leaves with.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Out { Close, Copy, Save }
pub enum Step { Open(f64), Leaves(Out), Gone }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Do { Close, Undo, Redo, Wipe, Save, Copy, Whole, Chop, Take(Tool), Ink(u8), Width(usize) }

pub struct Retouch {
    c: Canvas, g: Gfx, dim: HWND, s: f32, he: bool, pill: bool, calm: bool, t0: Instant, last: f64, w: f32, h: f32, y: f32, small: (f32, f32), bw: Spring, bh: Spring, br: Spring,
    pub id: u32, file: PathBuf, size: (u32, u32), pub k: f32, pub sheet: Sheet, start: Sheet, low: Low,
    pic: Option<ID2D1Bitmap1>, part: Rect, at: Rect, view: f32,
    hits: Vec<(Do, [f32; 4])>, hover: Option<Do>, down: Option<Do>, mouse: (f32, f32), typing: Option<(Option<usize>, Mark)>, half: u16, press: Option<(Instant, P)>, held: bool,
    /// Where the pencil rests and since when, if a form may come of it. And since when one does.
    shapes: bool, rest: Option<(P, f64)>, turn: Option<f64>,
    leaves: Option<(Out, f64)>, told: bool, front: bool, dirty: bool, busy: bool, blink: f64,
}
impl Drop for Retouch { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.dim); } } }

impl Retouch {
    /// `small`: the island as it is now, from which this one grows. `mid`, `top`: where it hangs. `s`: how large a unit is.
    pub fn open(shot: &Shot, he: bool, plain: bool, pill: bool, shapes: bool, calm: bool, small: (f32, f32), (s, mid, top): (f32, i32, i32)) -> Result<Self> {
        unsafe {
            let g = Gfx::new(Device::new(Need::Ui)?, he)?;
            let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN) as f32 / s, GetSystemMetrics(SM_CYSCREEN) as f32 / s);
            let y = if pill { 12.0 } else { 0.0 };
            // As large as it can be, and no larger than the picture needs.
            let room = (sw * 0.96 - 2.0 * SIDE, sh - 64.0 - y - TOP - FOOT);
            let natural = (shot.size.0 as f32 / s, shot.size.1 as f32 / s);
            let v = (room.0 / natural.0).min(room.1 / natural.1);
            // On a picture that has to be shown smaller, lines and words are larger, so they look the same while drawing.
            let k = if shot.sheet.is_some() { shot.k } else { s / v.min(1.0) };
            let mut sheet = shot.sheet.clone().unwrap_or_else(|| Sheet::new(shot.size.0 as f32 / k, shot.size.1 as f32 / k, windows::Win32::System::SystemInformation::GetTickCount()));
            // It always begins with the pencil in hand.
            sheet.take(Tool::Pen);
            let part = sheet.part();
            let v = (room.0 / part.w).min(room.1 / part.h).min(1.6 * k / s);
            // An even number of pixels, so that both edges are sharp.
            let even = |v: f32| (v * s / 2.0).round() * 2.0 / s;
            let (w, h) = (even((part.w * v + 2.0 * SIDE).clamp(600.0f32.min(sw * 0.96), sw * 0.96)), (part.h * v).clamp(190.0f32.min(room.1), room.1).round() + TOP + FOOT);
            let inst = HINSTANCE(GetModuleHandleW(None)?.0);
            let icon = LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default();
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, hIcon: icon, lpszClassName: w!("NoonRetouch"), ..Default::default() });
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(quiet), hInstance: inst, hCursor: LoadCursorW(None, IDC_ARROW)?, hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), lpszClassName: w!("NoonDim"), ..Default::default() });
            // The rest of the screen gets darker, by a window that has no picture of its own.
            let dim = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, w!("NoonDim"), w!("Noon"), WS_POPUP, mid - (sw * s / 2.0) as i32, top, (sw * s) as i32, (sh * s) as i32, None, None, Some(inst), None)?;
            SetLayeredWindowAttributes(dim, COLORREF(0), 0, LWA_ALPHA)?;
            let (pw, ph) = (((w + 2.0 * (EAR + AIR)) * s).ceil() as i32 / 2 * 2, ((y + h + BELOW) * s).ceil() as i32);
            let c = Canvas::new(&g, pw as u32, ph as u32, plain, |ex| CreateWindowExW(ex | WS_EX_TOPMOST | WS_EX_APPWINDOW, w!("NoonRetouch"), w!("Noon"), WS_POPUP, mid - pw / 2, top, pw, ph, None, None, Some(inst), None))?;
            IN.with(|v| v.borrow_mut().clear());
            let low = snap::low(&g.dev.pics, &shot.file)?;
            let (mut bw, mut bh, mut br) = (Spring::new(small.0), Spring::new(small.1), Spring::new(30.0f32.min(small.1 / 2.0)));
            bw.tune(0.44, 0.90);
            bh.tune(0.46, 0.84);
            br.tune(0.38, 1.0);
            for (a, b) in [(&mut bw, w), (&mut bh, h), (&mut br, 36.0)] { a.to(b) }
            let mut r = Self {
                c, g, dim, s, he, pill, calm, t0: Instant::now(), last: 0.0, w, h, y, small, bw, bh, br, id: shot.id, file: shot.file.clone(), size: shot.size, k, start: sheet.clone(), sheet, low, pic: None, part, at: Rect::default(), view: 1.0,
                hits: vec![], hover: None, down: None, mouse: (-1.0, -1.0), typing: None, half: 0, press: None, held: false, shapes, rest: None, turn: None, leaves: None, told: false, front: true, dirty: true, busy: true, blink: 0.0,
            };
            r.look()?;
            // The first picture is the island exactly as it was, so nothing jumps.
            r.t0 = Instant::now();
            r.paint()?;
            let _ = ShowWindow(r.dim, SW_SHOWNA);
            let _ = ShowWindow(r.c.hwnd, SW_SHOW);
            let _ = SetForegroundWindow(r.c.hwnd);
            let _ = SetFocus(Some(r.c.hwnd));
            r.t0 = Instant::now();
            Ok(r)
        }
    }
    /// Where it goes back to is another view than the one it came from.
    pub fn back(&mut self, small: (f32, f32)) { self.small = small }
    pub fn front(&self) { unsafe { let _ = ShowWindow(self.c.hwnd, SW_SHOW); let _ = SetForegroundWindow(self.c.hwnd); } }
    pub fn file(&self) -> &std::path::Path { &self.file }
    /// Whether anything is different from how it was opened.
    pub fn changed(&self) -> bool { (&self.sheet.marks, self.sheet.crop) != (&self.start.marks, self.start.crop) }
    fn now(&self) -> f64 { self.t0.elapsed().as_secs_f64() }
    /// Gets the part of the picture that is seen now, no larger than it is shown.
    fn look(&mut self) -> Result<()> {
        let (s, p) = (self.s, self.sheet.part());
        let (rw, rh) = (self.w - 2.0 * SIDE, self.h - TOP - FOOT);
        self.view = (rw / p.w).min(rh / p.h).min(1.6 * self.k / s);
        let on = |v: f32| (v * s).round() / s;
        let (w, h) = (on(p.w * self.view), on(p.h * self.view));
        // Whole pixels, so letters in it stay sharp.
        let left = self.c.w as f32 / s / 2.0 - w / 2.0;
        self.at = Rect { x: on(left), y: on(self.y + TOP + (rh - h) / 2.0), w, h };
        if self.pic.is_some() && self.part == p { return Ok(()) }
        self.part = p;
        let q = (self.view * s / self.k).min(1.0);
        let full = (((self.size.0 as f32 * q).round() as u32).max(1), ((self.size.1 as f32 * q).round() as u32).max(1));
        let px = |v: f32| (v * self.k * q).round() as u32;
        let (x, y) = (px(p.x).min(full.0 - 1), px(p.y).min(full.1 - 1));
        let r = (x, y, px(p.w).clamp(1, full.0 - x), px(p.h).clamp(1, full.1 - y));
        self.pic = None;
        self.pic = Some(self.g.bitmap(&self.g.dev.pics.part_file(&self.file, full, r)?)?);
        Ok(())
    }

    /// Takes in what happened and draws if needed.
    pub fn run(&mut self) -> Result<Step> {
        let q = IN.with(|v| std::mem::take(&mut *v.borrow_mut()));
        for (i, e) in q.iter().enumerate() {
            // While nothing is drawn by hand, only the last of a run of moves matters.
            if matches!(e, In::Move(..)) && matches!(q.get(i + 1), Some(In::Move(..))) && self.sheet.live.is_none() { continue }
            if self.leaves.is_none() || matches!(e, In::Paint | In::Front(_)) { self.take(*e) }
        }
        if self.leaves.is_some() && !self.told { self.told = true; return Ok(Step::Leaves(self.leaves.unwrap().0)) }
        let now = self.now();
        // Asked once, when the hand has rested long enough. It has to move on before it is asked again.
        if let Some((at, t)) = self.rest && now - t >= REST { self.rest = Some((at, f64::MAX)); if self.sheet.settle() { (self.turn, self.dirty) = ((!self.calm).then_some(now), true) } }
        if self.typing.is_some() && now >= self.blink { (self.blink, self.dirty) = (now + 0.53, true) }
        if self.dirty || self.busy { self.look()?; self.paint()? }
        if self.leaves.is_some() && !self.busy { return Ok(Step::Gone) }
        Ok(Step::Open(if self.busy || self.dirty { 0.0 } else if self.typing.is_some() { (self.blink - now).clamp(0.02, 0.5) } else { self.rest.map_or(0.5, |r| (r.1 + REST - now).clamp(0.01, 0.5)) }))
    }
    fn leave(&mut self, o: Out) {
        self.words();
        self.sheet.take(Tool::Move);
        self.leaves = Some((o, self.now()));
        for (a, b) in [(&mut self.bw, self.small.0), (&mut self.bh, self.small.1), (&mut self.br, 30.0f32.min(self.small.1 / 2.0))] { a.tune(0.34, 1.0); a.to(b) }
        (self.busy, self.hover) = (true, None);
    }
    fn point(&self) -> P { ((self.mouse.0 - self.at.x) / self.view + self.part.x, (self.mouse.1 - self.at.y) / self.view + self.part.y) }
    fn find(&self) -> Option<Do> { let (x, y) = self.mouse; self.hits.iter().rev().find(|h| x >= h.1[0] && x < h.1[0] + h.1[2] && y >= h.1[1] && y < h.1[1] + h.1[3]).map(|h| h.0) }
    fn cursor(&self) {
        let p = self.point();
        let c = if self.hover.is_some() || !self.at.grow(12.0).has(self.mouse) { IDC_ARROW } else if self.sheet.cut.is_some() {
            match self.sheet.corner(p, self.view) { Some(0 | 2) => IDC_SIZENWSE, Some(_) => IDC_SIZENESW, None => IDC_SIZEALL }
        } else if self.sheet.end(p, self.view).is_some() { IDC_CROSS } else if let Some(i) = self.sheet.pulled().or_else(|| self.sheet.grip(p, self.view)) {
            match i { 0 | 2 => IDC_SIZENWSE, 1 | 3 => IDC_SIZENESW, 4 | 6 => IDC_SIZENS, _ => IDC_SIZEWE }
        } else if self.sheet.moves() || !self.held && self.sheet.holds(p, self.view) { IDC_SIZEALL } else { match self.sheet.tool { Tool::Move => if self.sheet.hit(p, self.view).is_some() { IDC_SIZEALL } else { IDC_ARROW }, Tool::Text => IDC_IBEAM, _ => IDC_CROSS } };
        unsafe { if let Ok(c) = LoadCursorW(None, c) { SetCursor(Some(c)); } }
    }
    fn take(&mut self, e: In) {
        let key = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        let to = |x: f32, y: f32| (x / self.s, y / self.s);
        match e {
            In::Move(x, y) => {
                self.mouse = to(x, y);
                if self.held { let p = self.point(); self.sheet.drag(p, self.view, key(VK_SHIFT));
                    if self.rest.is_some_and(|r| (r.0.0 - self.mouse.0).hypot(r.0.1 - self.mouse.1) > CALM) { self.rest = Some((self.mouse, self.now())) }
                    self.dirty = true
                } else { let h = self.find(); if h != self.hover { (self.hover, self.dirty) = (h, true) } }
                self.cursor();
            }
            In::Leave => { self.mouse = (-1.0, -1.0); self.dirty |= self.hover.take().is_some() }
            In::Down(x, y) => {
                self.mouse = to(x, y);
                self.dirty = true;
                self.down = self.find();
                self.hover = self.down;
                if self.down.is_some() { return }
                // A press beside words that are being typed ends them, and nothing else.
                if self.typing.is_some() { return self.words() }
                let p = self.point();
                if !self.at.grow(12.0).has(self.mouse) { self.sheet.sel = None; return }
                let twice = self.press.replace((Instant::now(), p)).is_some_and(|(t, q)| t.elapsed().as_millis() < 450 && (p.0 - q.0).abs() + (p.1 - q.1).abs() < 8.0 / self.view);
                if twice && self.sheet.tool == Tool::Move && let Some(i) = self.sheet.sel && self.sheet.marks[i].kind == Tool::Text { return self.write(p, Some(i)) }
                match self.sheet.down(p, self.view) { Press::Done => self.held = true, Press::Write(p, i) => self.write(p, i) }
                self.rest = (self.shapes && self.sheet.live.as_ref().is_some_and(|m| m.drawn())).then(|| (self.mouse, self.now()));
            }
            In::Up => {
                self.dirty = true;
                (self.rest, self.turn) = (None, None);
                if std::mem::take(&mut self.held) { self.sheet.up() }
                if let Some(d) = self.down.take() && self.find() == Some(d) { self.act(d) }
                self.cursor();
            }
            In::Char(c) => if self.typing.is_some() {
                // Signs beyond the common ones come in two halves.
                let s = if (0xd800..0xdc00).contains(&c) { self.half = c; return } else if (0xdc00..0xe000).contains(&c) { char::decode_utf16([self.half, c]).next().and_then(|r| r.ok()) } else { char::from_u32(c as u32) };
                if let (Some(s), Some((_, m))) = (s.filter(|s| !s.is_control()), &mut self.typing) && m.text.chars().count() < 200 { m.text.push(s) }
                self.typed();
            },
            In::Key(k, ctrl, shift) => self.key(VIRTUAL_KEY(k), ctrl, shift),
            In::Front(on) => {
                if on != self.front {
                    self.front = on;
                    // Behind another program it is a window like any other.
                    unsafe { let _ = ShowWindow(self.dim, if on { SW_SHOWNA } else { SW_HIDE }); for h in [self.dim, self.c.hwnd] { let _ = SetWindowPos(h, Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE); } }
                }
                self.dirty = true;
            }
            In::Close => self.leave(Out::Close),
            In::Paint => self.dirty = true,
        }
    }
    fn key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) {
        self.dirty = true;
        if let Some((_, m)) = &mut self.typing {
            match k { VK_ESCAPE => self.typing = None, VK_RETURN => self.words(), VK_BACK => { if ctrl { let t = m.text.trim_end().rfind(' ').map_or(0, |i| i + 1); m.text.truncate(t) } else { m.text.pop(); } self.typed() } _ => {} }
            return;
        }
        if self.held { return }
        let step = if shift { 10.0 } else { 1.0 };
        match k {
            VK_Z if ctrl && shift => self.act(Do::Redo),
            VK_Z if ctrl => self.act(Do::Undo),
            VK_Y if ctrl => self.act(Do::Redo),
            VK_C if ctrl => self.act(Do::Copy),
            VK_S if ctrl => self.act(Do::Save),
            VK_DELETE | VK_BACK => self.act(Do::Wipe),
            VK_RETURN if self.sheet.cut.is_some() => self.act(Do::Chop),
            VK_LEFT => self.sheet.nudge(-step, 0.0),
            VK_RIGHT => self.sheet.nudge(step, 0.0),
            VK_UP => self.sheet.nudge(0.0, -step),
            VK_DOWN => self.sheet.nudge(0.0, step),
            VK_ESCAPE => if self.sheet.cut.is_some() { self.sheet.take(Tool::Move) } else if self.sheet.sel.is_some() { self.sheet.sel = None } else { self.leave(Out::Close) },
            _ => {}
        }
    }
    fn act(&mut self, d: Do) {
        if self.typing.is_some() { self.words() }
        let s = &mut self.sheet;
        match d {
            Do::Close => self.leave(Out::Close),
            Do::Save => self.leave(Out::Save),
            Do::Copy => self.leave(Out::Copy),
            Do::Undo => s.undo(),
            Do::Redo => s.redo(),
            Do::Wipe => s.wipe(),
            Do::Whole => s.chop(true),
            Do::Chop => s.chop(false),
            Do::Take(t) => s.take(t),
            Do::Ink(i) => s.color(i),
            Do::Width(n) => s.thick(n),
        }
    }
    fn write(&mut self, p: P, i: Option<usize>) {
        let m = match i { Some(i) => self.sheet.marks[i].clone(), None => self.sheet.make(Tool::Text, vec![p]) };
        (self.typing, self.blink) = (Some((i, m)), self.now() + 0.53);
        self.typed();
    }
    fn typed(&mut self) { if let Some((_, m)) = &mut self.typing { m.wide = if m.text.is_empty() { 0.0 } else { self.g.width(&m.text, 100.0, 600) / 100.0 }; self.dirty = true } }
    /// Done typing.
    fn words(&mut self) { if let Some((i, m)) = self.typing.take() { self.sheet.write(i, m); self.dirty = true } }

    fn paint(&mut self) -> Result<()> {
        let now = self.now();
        let dt = (now - self.last).min(0.05) as f32;
        self.last = now;
        self.busy = false;
        for s in [&mut self.bw, &mut self.bh, &mut self.br] { s.step(dt); if self.calm || s.rest(0.05) { s.snap() } else { self.busy = true } }
        // What is inside comes when there is room for it, and goes first.
        let seen = match self.leaves { Some((_, t)) => 1.0 - progress(now, t, 0.0, 0.12), None => SOFT.at(progress(now, 0.0, 0.10, 0.34)).min(1.0) };
        let seen = if self.calm { self.leaves.map_or(1.0, |_| 0.0) } else { seen };
        self.busy |= seen < 1.0 && self.leaves.is_none();
        let dark = match self.leaves { Some((_, t)) => 1.0 - progress(now, t, 0.05, 0.25), None => progress(now, 0.0, 0.0, 0.25) };
        let dark = if self.calm { self.leaves.map_or(1.0, |_| 0.0) } else { dark };
        unsafe { let _ = SetLayeredWindowAttributes(self.dim, COLORREF(0), (dark * 107.0) as u8, LWA_ALPHA); }
        let c: *const Canvas = &self.c;
        let g: *mut Gfx = &mut self.g;
        // SAFETY: the canvas and the drawing layer are separate fields that live as long as self; `inside` never replaces either of them.
        unsafe { (*c).show(&mut *g, |g| {
            g.set(scale_at(self.s, 0.0, 0.0));
            let (cx, w, h, r) = (self.c.w as f32 / self.s / 2.0, self.bw.v, self.bh.v, self.br.v);
            let body = shape::notch(cx, w, h, r.min(h / 2.0), if self.pill { -r.min(h / 2.0) } else { EAR.min(h / 3.0) }, self.y);
            g.fill(&body, BODY);
            if seen >= 1.0 && !self.busy { self.inside(g, cx) } else if seen > 0.0 { g.within(&body, seen, |g| self.inside(g, cx)) }
        })? }
        self.dirty = false;
        let h = if self.mouse.0 < 0.0 || self.held { self.hover } else { self.find() };
        if h != self.hover && self.down.is_none() { (self.hover, self.dirty) = (h, true) }
        Ok(())
    }
    /// A box `w` wide, `a` from the reading start.
    fn x(&self, cx: f32, a: f32, w: f32) -> f32 { if self.he { cx + self.w / 2.0 - a - w } else { cx - self.w / 2.0 + a } }
    fn t<'a>(&self, he: &'a str, en: &'a str) -> &'a str { if self.he { he } else { en } }
    fn button(&mut self, g: &mut Gfx, x: f32, y: f32, icon: &'static str, act: Do, on: bool) {
        let over = on && self.hover == Some(act);
        if over { g.bar(x, y, ROW, ROW, 14.0, white(if self.down == Some(act) { 0.14 } else { 0.08 })) }
        g.icon(icon, x + 12.0, y + 12.0, 20.0, fade(INK, if on { 1.0 } else { 0.35 }), false);
        if on { self.hits.push((act, [x, y, ROW, ROW])) }
    }
    /// A button with words, that ends `a` from the reading end. Returns its width.
    fn named(&mut self, g: &mut Gfx, cx: f32, a: f32, y: f32, icon: &'static str, name: &str, act: Do, sun: bool) -> f32 {
        let extra = if icon.is_empty() { 0.0 } else { 28.0 };
        let w = g.width(name, 15.0, 600) + extra + 32.0;
        let x = self.x(cx, self.w - a - w, w);
        let (over, d) = (self.hover == Some(act), if self.down == Some(act) && self.hover == Some(act) { 1.0 } else { 0.0 });
        g.bar(x + d, y + d, w - 2.0 * d, ROW - 2.0 * d, 14.0, match (sun, over) { (true, false) => SUN, (true, true) => hex(0xffb081, 1.0), (false, o) => white(if o { 0.15 } else { 0.08 }) });
        let c = if sun { hex(0x1c0d05, 1.0) } else { INK };
        if extra > 0.0 { g.icon(icon, if self.he { x + w - 16.0 - 20.0 } else { x + 16.0 }, y + 12.0, 20.0, c, false) }
        g.text(name, if self.he { x + w - 16.0 - extra } else { x + 16.0 + extra }, y + ROW / 2.0, 15.0, 600, c, if self.he { At::Right } else { At::Left }, 200.0);
        self.hits.push((act, [x, y, w, ROW]));
        w
    }
    fn inside(&mut self, g: &mut Gfx, cx: f32) {
        self.hits.clear();
        let y = self.y + GAP;
        let (undo, redo) = self.sheet.can();
        let mut a = SIDE - 6.0;
        for (icon, act, on) in [("x", Do::Close, true), ("undo-2", Do::Undo, undo), ("redo-2", Do::Redo, redo)] { let x = self.x(cx, a, ROW); self.button(g, x, y, icon, act, on); a += ROW + 4.0 }
        if self.sheet.sel.is_some() && self.typing.is_none() { let x = self.x(cx, a, ROW); self.button(g, x, y, "trash-2", Do::Wipe, true) }
        let (b, c) = if self.sheet.cut.is_some() { ((self.t("הכול", "All"), "", Do::Whole), (self.t("חתוך", "Crop"), "check", Do::Chop)) } else { ((self.t("שמור", "Save"), "download", Do::Save), (self.t("העתק", "Copy"), "copy", Do::Copy)) };
        let (b, c) = ((b.0.to_string(), b.1, b.2), (c.0.to_string(), c.1, c.2));
        let w = self.named(g, cx, SIDE, y, c.1, &c.0, c.2, true);
        self.named(g, cx, SIDE + w + 6.0, y, b.1, &b.0, b.2, false);
        self.picture(g);
        self.tools(g, cx, self.y + self.h - 12.0 - ROW - GAP - ROW);
        self.inks(g, cx, self.y + self.h - 12.0 - ROW);
    }
    fn picture(&mut self, g: &mut Gfx) {
        let (r, v, p) = (self.at, self.view, self.part);
        // On its way from the line to the form.
        let t = self.turn.map_or(1.0, |t| progress(self.now(), t, 0.0, TURN));
        let true_one = if t < 1.0 && let (Some(h), Some(m)) = (self.sheet.hand(), &self.sheet.live) { let p = forms::between(&h.p, m.form, &m.p, SOFT.at(t)); let h = Mark { p, ..h.clone() }; self.busy = true; self.sheet.live.replace(h) } else { self.turn = None; None };
        if let Some(b) = &self.pic { g.plain(b, r.x, r.y, r.w, r.h) }
        let keep = g.xf;
        g.clip(r.x, r.y, r.w, r.h, |g| {
            g.set(shift(-p.x, -p.y) * scale_at(v, 0.0, 0.0) * shift(r.x, r.y) * keep);
            marks(g, &self.sheet, &self.low, self.typing.as_ref().and_then(|t| t.0));
            if let Some((_, m)) = &self.typing {
                one(g, m, 0, false);
                let (q, z) = (m.rect(), m.letters());
                let rtl = if m.text.is_empty() { self.he } else { m.text.chars().find(|c| c.is_alphabetic()).is_some_and(|c| ('\u{590}'..='\u{6ff}').contains(&c)) };
                // The sign that says where the next letter goes. It blinks.
                if (self.blink - self.now()) > 0.0 && (self.now() / 0.53) as i64 % 2 == 0 { let x = q.x + q.w / 2.0 + m.wide * z / 2.0 * if rtl { -1.0 } else { 1.0 }; g.bar(x - 0.8, q.y + z * 0.3, 1.6 / v.min(1.0), q.h - z * 0.6, 0.8, if dark_on(m.ink) { hex(0x14161d, 1.0) } else { WHITE }) }
                g.frame(q.x - 3.0, q.y - 3.0, q.w + 6.0, q.h + 6.0, 10.0, 1.6 / v, fade(WHITE, 0.9));
            }
            if let Some(c) = self.sheet.cut {
                let dim = [0.024, 0.027, 0.043, 0.62];
                for q in [[0.0, 0.0, p.w, c.y], [0.0, c.y + c.h, p.w, p.h - c.y - c.h], [0.0, c.y, c.x, c.h], [c.x + c.w, c.y, p.w - c.x - c.w, c.h]] { g.bar(q[0], q[1], q[2], q[3], 0.0, dim) }
                for i in 1..3 { let f = i as f32 / 3.0; g.bar(c.x + c.w * f, c.y, 0.9 / v, c.h, 0.0, white(0.5)); g.bar(c.x, c.y + c.h * f, c.w, 0.9 / v, 0.0, white(0.5)) }
                g.frame(c.x, c.y, c.w, c.h, 0.0, 2.0 / v, WHITE);
            }
        });
        g.set(keep);
        if true_one.is_some() { self.sheet.live = true_one }
        // Its corners are round like everything here: what sticks out is covered in the colour of the island.
        let q = 12.0f32.min(r.w / 2.0).min(r.h / 2.0);
        for (x, y, dx, dy) in [(r.x, r.y, 1.0, 1.0), (r.x + r.w, r.y, -1.0, 1.0), (r.x + r.w, r.y + r.h, -1.0, -1.0), (r.x, r.y + r.h, 1.0, -1.0f32)] {
            let (x, y) = (x - 0.6 * dx, y - 0.6 * dy);
            g.fill(&[Seg::M((x, y)), Seg::L((x + (q + 0.6) * dx, y)), Seg::Q((x + 0.6 * dx, y + 0.6 * dy), (x, y + (q + 0.6) * dy)), Seg::Z], BODY);
        }
        // The handles lie above it all and are never cut off.
        let on = |q: P| (r.x + (q.0 - p.x) * v, r.y + (q.1 - p.y) * v);
        let dot = |g: &Gfx, q: P| { let q = on(q); g.dot(q.0, q.1, 7.2, [0.0, 0.0, 0.0, 0.45]); g.dot(q.0, q.1, 6.0, WHITE) };
        if let Some(c) = self.sheet.cut { for q in c.corners() { dot(g, q) } } else if let Some(m) = self.sheet.sel.and_then(|i| self.sheet.marks.get(i)) && self.typing.is_none() {
            if !m.thin() { let b = m.frame(v); let (a, b) = (on((b.x, b.y)), on((b.x + b.w, b.y + b.h))); g.clip(r.x, r.y, r.w, r.h, |g| g.dashes(a.0, a.1, b.0 - a.0, b.1 - a.1, 1.5)) }
            if m.ends() { for q in &m.p { dot(g, *q) } }
            for (i, q) in self.sheet.grips(v) { if i < 4 { dot(g, q) } else { let q = on(q); let (w, h) = if i % 2 == 0 { (16.0, 7.0) } else { (7.0, 16.0) }; g.bar(q.0 - w / 2.0 - 1.2, q.1 - h / 2.0 - 1.2, w + 2.4, h + 2.4, 4.7, [0.0, 0.0, 0.0, 0.45]); g.bar(q.0 - w / 2.0, q.1 - h / 2.0, w, h, 3.5, WHITE) } }
        }
    }
    fn tools(&mut self, g: &mut Gfx, cx: f32, y: f32) {
        let mut a = self.w / 2.0 - TOOLS.len() as f32 * (ROW + 2.0) / 2.0;
        let mut tip = None;
        for t in TOOLS {
            let (x, act) = (self.x(cx, a, ROW), Do::Take(t));
            let (on, over) = (self.sheet.tool == t, self.hover == Some(act));
            if on || over { g.bar(x, y, ROW, ROW, 13.0, if on { hex(0xffffff, 1.0) } else { white(0.08) }) }
            let c = if on { DARK } else { INK };
            let icon = match t { Tool::Move => "mouse-pointer-2", Tool::Pen => "pencil", Tool::Marker => "highlighter", Tool::Arrow => "move-up-right", Tool::Box => "square", Tool::Text => "type", Tool::Crop => "crop", Tool::Blur | Tool::Number => "" };
            match t {
                Tool::Blur => censor(g, x + 13.0, y + 13.0, 18.0, c),
                Tool::Number => { g.frame(x + 12.0, y + 12.0, 20.0, 20.0, 10.0, 2.0, c); g.text("1", x + 22.0, y + 22.0, 13.0, 700, c, At::Mid, 20.0); }
                _ => g.icon(icon, x + 12.0, y + 12.0, 20.0, c, false),
            }
            if over { tip = Some((x + ROW / 2.0, match t { Tool::Move => self.t("הזזה", "Move"), Tool::Pen if self.shapes => self.t("עט. עצירה בסוף מיישרת לצורה", "Pen. Hold at the end for an exact shape"), Tool::Pen => self.t("עט", "Pen"), Tool::Marker => self.t("מרקר", "Marker"), Tool::Arrow => self.t("חץ", "Arrow"), Tool::Box => self.t("מסגרת", "Frame"), Tool::Text => self.t("טקסט", "Text"), Tool::Blur => self.t("טשטוש", "Blur"), Tool::Number => self.t("מספרים", "Numbers"), Tool::Crop => self.t("חיתוך", "Crop") }.to_string())) }
            self.hits.push((act, [x - 1.0, y, ROW + 2.0, ROW]));
            a += ROW + 2.0;
        }
        if let Some((x, name)) = tip {
            let w = g.width(&name, 12.5, 600) + 20.0;
            g.bar(x - w / 2.0, y - 29.0, w, 25.0, 12.5, hex(0x2a2e39, 1.0));
            g.text(&name, x, y - 16.5, 12.5, 600, INK, At::Mid, w);
        }
    }
    fn inks(&mut self, g: &mut Gfx, cx: f32, y: f32) {
        const ONE: f32 = 36.0;
        let mut a = self.w / 2.0 - (10.0 * ONE + 17.0) / 2.0;
        for (i, c) in INKS.iter().enumerate() {
            let (x, act) = (self.x(cx, a, ONE) + ONE / 2.0, Do::Ink(i as u8));
            if self.sheet.ink == i as u8 { g.dot(x, y + 22.0, 16.0, WHITE); g.dot(x, y + 22.0, 14.0, BODY) }
            g.dot(x, y + 22.0, if self.hover == Some(act) { 12.0 } else { 11.0 }, white(0.32));
            g.dot(x, y + 22.0, if self.hover == Some(act) { 11.0 } else { 10.0 }, hex(*c, 1.0));
            self.hits.push((act, [x - ONE / 2.0, y, ONE, ROW]));
            a += ONE;
        }
        let x = self.x(cx, a + 8.0, 1.0);
        g.bar(x, y + 10.0, 1.0, 24.0, 0.0, white(0.18));
        a += 17.0;
        for (i, w) in WIDTHS.iter().enumerate() {
            let (x, act) = (self.x(cx, a, ONE), Do::Width(i));
            g.bar(x + 8.0, y + 22.0 - w / 2.0, 20.0, *w, w / 2.0, if self.sheet.width == i { WHITE } else if self.hover == Some(act) { hex(0xc4c8d2, 1.0) } else { hex(0x8c919f, 1.0) });
            self.hits.push((act, [x, y, ONE, ROW]));
            a += ONE;
        }
    }
}

/// The sign for hiding something: squares, like a censor's.
pub fn censor(g: &Gfx, x: f32, y: f32, s: f32, c: Rgba) { let q = s / 4.0; for i in 0..16 { g.bar(x + (i % 4) as f32 * q, y + (i / 4) as f32 * q, q, q, 0.0, fade(c, if (i % 4 + i / 4) % 2 == 0 { 1.0 } else { 0.35 })) } }

/// Everything on a picture, in the units of its sheet. Here for the screen and just the same for the finished file. `skip`: the one that is being typed.
pub fn marks(g: &mut Gfx, s: &Sheet, low: &Low, skip: Option<usize>) {
    let all = || s.marks.iter().enumerate().chain(s.live.iter().map(|m| (usize::MAX, m)));
    for (_, m) in all().filter(|m| m.1.kind == Tool::Blur) {
        let r = m.rect();
        if r.w < 2.0 || r.h < 2.0 { continue }
        let (w, h, data) = squares(low, r, (s.w, s.h), m.seed);
        if let Ok(b) = g.bitmap(&Pixels { w: w as u32, h: h as u32, data }) { g.mosaic(&b, r.x, r.y, r.w, r.h, 6.0f32.min(r.w / 2.0).min(r.h / 2.0)) }
    }
    for (i, m) in all().filter(|(i, m)| m.kind != Tool::Blur && Some(*i) != skip) { one(g, m, s.number(i), m.kind == Tool::Marker && low.light(m.rect(), (s.w, s.h)) < 0.42) }
}
fn one(g: &mut Gfx, m: &Mark, n: usize, light: bool) {
    let (c, on) = (hex(INKS[m.ink as usize % INKS.len()], 1.0), if dark_on(m.ink) { hex(0x14161d, 1.0) } else { WHITE });
    let r = m.rect();
    match m.kind {
        Tool::Pen => g.stroke(&m.curve(), c, m.line()),
        Tool::Marker => g.marker(&m.curve(), c, m.line(), light),
        Tool::Arrow => { let a = m.arrow(); for (wide, a1) in [(5.0, 0.07), (2.5, 0.12)] { g.stroke(&a, [0.0, 0.0, 0.0, a1], m.size + wide) } g.stroke(&a, c, m.size) }
        Tool::Box => g.frame(r.x, r.y, r.w, r.h, 8.0f32.min(r.w / 2.0).min(r.h / 2.0), m.size, c),
        Tool::Text => { g.bar(r.x, r.y, r.w, r.h, 8.0, c); if !m.text.is_empty() { g.text(&m.text, r.x + r.w / 2.0, r.y + r.h / 2.0, m.letters(), 600, on, At::Mid, 4000.0); } }
        Tool::Number => { let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0); g.dot(x, y, r.w / 2.0 + 1.0, WHITE); g.dot(x, y, r.w / 2.0 - 1.0, c); g.text(&n.to_string(), x, y, r.w * 0.56, 700, on, At::Mid, r.w * 2.0); }
        _ => {}
    }
}
