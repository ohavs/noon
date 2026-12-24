//! The edit screen: the desktop as it will be, with handles, magnet lines and one panel. It asks before work that is not saved gets lost.
use crate::easel::{SAVING, STAYS};
use crate::desk::Painter;
use crate::gfx::*;
use crate::prefs::question;
use crate::win::Canvas;
use std::cell::RefCell;
use noon::editor::{Editor, Grip, Spot, from_size, pin, to_size};
use noon::layout::{self, Desk, FACES, Kind};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

#[derive(Clone, Copy, Debug, PartialEq)]
enum In { Move(f32, f32), Down(f32, f32), Up, Wheel(f32), Key(u16), Char(u16), Close, Paint }
thread_local! { static IN: RefCell<Vec<In>> = const { RefCell::new(Vec::new()) } }
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let note = |i| IN.with(|v| v.borrow_mut().push(i));
    let (x, y) = ((lp.0 & 0xffff) as i16 as f32, ((lp.0 >> 16) & 0xffff) as i16 as f32);
    unsafe {
        match m {
            WM_MOUSEMOVE => note(In::Move(x, y)),
            WM_LBUTTONDOWN => { SetCapture(h); note(In::Down(x, y)) }
            WM_LBUTTONUP => { let _ = ReleaseCapture(); note(In::Up) }
            WM_MOUSEWHEEL => note(In::Wheel((wp.0 >> 16) as i16 as f32 / 120.0)),
            WM_KEYDOWN | WM_SYSKEYDOWN => { note(In::Key(wp.0 as u16)); if m == WM_SYSKEYDOWN { return DefWindowProcW(h, m, wp, lp) } }
            WM_CHAR => note(In::Char(wp.0 as u16)),
            WM_CLOSE => note(In::Close),
            WM_SETFOCUS => note(In::Paint),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
    }
    LRESULT(0)
}

pub const COLORS: [u32; 6] = [0xffffff, 0xfff1d6, 0xffc9a3, 0xff9a62, 0x9fc4ff, 0x10151d];
const ACCENT: Rgba = hex(0xff9a62, 1.0);
const DARK: Rgba = hex(0x10131a, 1.0);
const PW: f32 = 332.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Do { Done, Undo, Reset, Pick(u32), Add, Text, Format(u8), Face(usize), Size, Cover, Front(bool), Color(u32), Remove, ShowDate, Hold, Scroll, Drop, Stay }
/// How the edit screen stands: still open, to be saved and closed, or closed as if nothing was.
#[derive(Clone, Copy, PartialEq)]
pub enum End { Open, Save, Drop }
#[derive(Clone, Copy)]
struct Spotted { x: f32, y: f32, w: f32, h: f32, act: Do }

pub struct Studio {
    c: Canvas, p: Painter, back: ID2D1Bitmap1, front: Option<ID2D1Bitmap1>,
    ed: Editor, spots: Vec<Spot>, unit: f32, hits: Vec<Spotted>, tall: f32, at: (f32, f32), hold: Option<Do>, grab: (f32, f32), off: (f32, f32),
    scroll: f32, room: f32, cover: Option<f32>, typing: bool, fresh: bool, dirty: bool, cover_old: bool, hover: Option<Do>, before: Option<Desk>, start: Desk, end: End, asking: bool, down: Option<Do>,
}

impl Studio {
    pub fn open(p: Painter, plain: bool) -> Result<Self> {
        let mut p = p;
        unsafe {
            let inst = HINSTANCE(GetModuleHandleW(None)?.0);
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: w!("NoonStudio"), ..Default::default() });
            let (w, h) = (p.frame.sw as u32, p.frame.sh as u32);
            let c = Canvas::new(&p.g, w, h, plain, |ex| CreateWindowExW(ex | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("NoonStudio"), w!("Noon"), WS_POPUP, 0, 0, w as i32, h as i32, None, None, Some(inst), None))?;
            let (back, front) = p.layers()?;
            IN.with(|v| v.borrow_mut().clear());
            let unit = p.unit;
            let mut s = Self { c, back, front, ed: Editor::default(), spots: vec![], unit, hits: vec![], tall: 0.0, at: (0.0, 0.0), hold: None, grab: (0.0, 0.0), off: (0.0, 0.0), scroll: 0.0, room: 0.0, cover: None, typing: false, fresh: false, dirty: true, cover_old: true, hover: None, before: None, start: p.doc.clone(), end: End::Open, asking: false, down: None, p };
            s.ed.sel = s.p.doc.els.iter().find(|e| e.kind == Kind::Clock).map_or(0, |e| e.id);
            s.changed();
            s.paint()?;
            let _ = ShowWindow(s.c.hwnd, SW_SHOW);
            let _ = SetForegroundWindow(s.c.hwnd);
            let _ = SetFocus(Some(s.c.hwnd));
            Ok(s)
        }
    }
    pub fn doc(&self) -> &Desk { &self.p.doc }
    pub fn edited(&self) -> bool { self.p.doc != self.start }
    fn leave(&mut self) { if self.edited() { (self.asking, self.typing, self.hold, self.dirty) = (true, false, None, true); self.ed.up() } else { self.end = End::Drop } }
    pub fn time(&mut self, t: (u16, u16)) { if self.p.time != t { self.p.time = t; self.changed() } }
    fn changed(&mut self) { self.spots = self.p.spots(); self.cover_old = true; self.dirty = true; self.tall = 0.0 }
    fn el(&self) -> Option<&layout::Element> { self.p.doc.get(self.ed.sel) }
    fn list(&self) -> Vec<usize> {
        let clock = self.el().is_some_and(|e| e.kind == Kind::Clock);
        (0..FACES.len()).filter(|&i| if clock { !matches!(FACES[i].id, "gs" | "playpen") } else { !FACES[i].digits_only }).collect()
    }

    /// Handles what came in and draws once.
    pub fn run(&mut self) -> Result<End> {
        let q = IN.with(|v| std::mem::take(&mut *v.borrow_mut()));
        for (i, e) in q.iter().enumerate() {
            // Only the last of a run of moves matters.
            if matches!(e, In::Move(..)) && matches!(q.get(i + 1), Some(In::Move(..))) { continue }
            self.take(*e);
            if self.end != End::Open { return Ok(self.end) }
        }
        if self.dirty { self.paint()? }
        Ok(End::Open)
    }
    fn hit(&self) -> Option<Do> { let (x, y) = (self.at.0 / self.unit, self.at.1 / self.unit); self.hits.iter().rev().find(|h| x >= h.x && x < h.x + h.w && y >= h.y && y < h.y + h.h).map(|h| h.act) }
    fn take(&mut self, e: In) {
        let key = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        if self.asking {
            match e {
                In::Move(x, y) => { self.at = (x, y); let h = self.hit(); if h != self.hover { self.hover = h; self.dirty = true } unsafe { if let Ok(c) = LoadCursorW(None, IDC_ARROW) { SetCursor(Some(c)); } } }
                In::Down(x, y) => { self.at = (x, y); self.down = self.hit(); self.dirty = true }
                In::Up => if let Some(d) = self.down.take() { self.dirty = true; if self.hit() == Some(d) { self.act(d) } },
                In::Key(k) if VIRTUAL_KEY(k) == VK_RETURN => self.act(Do::Done),
                In::Key(k) if VIRTUAL_KEY(k) == VK_ESCAPE => self.act(Do::Stay),
                In::Paint => self.dirty = true,
                _ => {}
            }
            return;
        }
        match e {
            In::Move(x, y) => {
                self.at = (x, y);
                if self.ed.dragging() {
                    self.ed.drag(&mut self.p.plan.doc, &self.p.plan.frame, x, y, key(VK_MENU), self.unit);
                    self.spots = self.p.spots();
                    (self.dirty, self.cover_old) = (true, true);
                } else if self.hold.is_some() { self.slide() } else {
                    let h = self.hit();
                    if h != self.hover { self.hover = h; self.dirty = true }
                    let c = if h.is_some() { IDC_ARROW } else { match self.ed.find(&self.spots, x, y, self.unit) { Some((_, Grip::Size)) => IDC_SIZENWSE, Some(_) => IDC_SIZEALL, None => IDC_ARROW } };
                    unsafe { if let Ok(c) = LoadCursorW(None, c) { SetCursor(Some(c)); } }
                }
            }
            In::Down(x, y) => {
                self.at = (x, y);
                if let Some(h) = self.hit() {
                    self.typing = h == Do::Text;
                    self.fresh &= self.typing;
                    self.dirty = true;
                    match h {
                        Do::Size | Do::Cover => { self.before = Some(self.p.doc.clone()); self.hold = Some(h); self.slide() }
                        Do::Hold => { self.hold = Some(h); self.grab = (x - self.off.0 * self.unit, y - self.off.1 * self.unit) }
                        _ => self.act(h),
                    }
                } else {
                    let old = self.ed.sel;
                    self.typing = false;
                    self.ed.down(&self.p.doc, &self.spots, (self.p.frame.sw, self.p.frame.sh), x, y, self.unit);
                    if old != self.ed.sel { self.scroll = 0.0; self.changed() }
                    self.dirty = true;
                }
            }
            In::Up => {
                self.ed.up();
                if let (Some(Do::Size | Do::Cover), Some(b)) = (self.hold, self.before.take()) && b != self.p.doc { self.ed.mark(&b) }
                self.hold = None;
                self.dirty = true;
            }
            In::Wheel(n) => if self.hits.iter().any(|h| h.act == Do::Scroll) { self.scroll = (self.scroll - n * 68.0).clamp(0.0, self.room); self.dirty = true },
            In::Char(c) => if self.typing && let Some(ch) = char::from_u32(c as u32) && !ch.is_control() {
                let id = self.ed.sel;
                self.pin_now(id);
                if self.fresh { self.ed.mark(&self.p.doc); }
                let fresh = std::mem::take(&mut self.fresh);
                if let Some(e) = self.p.doc.get_mut(id) { if fresh { e.text.clear() } if e.text.chars().count() < 60 { e.text.push(ch) } }
                self.changed();
            },
            In::Key(k) => {
                let k = VIRTUAL_KEY(k);
                let step = if key(VK_SHIFT) { 10.0 } else { 1.0 };
                match k {
                    VK_ESCAPE => { if self.typing { self.typing = false; self.dirty = true } else { self.leave() } }
                    VK_RETURN if self.typing => { self.typing = false; self.dirty = true }
                    VK_BACK if self.typing => { let f = std::mem::take(&mut self.fresh); let id = self.ed.sel; if let Some(e) = self.p.doc.get_mut(id) { if f { e.text.clear() } else { e.text.pop(); } } self.changed() }
                    VK_S if key(VK_CONTROL) => self.act(Do::Done),
                    VK_Z if key(VK_CONTROL) => { self.ed.undo(&mut self.p.doc); self.changed() }
                    VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if !self.typing => {
                        let (dx, dy) = match k { VK_LEFT => (-step, 0.0), VK_RIGHT => (step, 0.0), VK_UP => (0.0, -step), _ => (0.0, step) };
                        self.ed.nudge(&mut self.p.plan.doc, &self.p.plan.frame, &self.spots, dx, dy);
                        self.changed();
                    }
                    VK_DELETE if !self.typing => { self.ed.remove(&mut self.p.doc); self.changed() }
                    _ => {}
                }
            }
            In::Close => self.leave(),
            In::Paint => self.dirty = true,
        }
    }
    /// Text that placed itself keeps its place while its words change.
    fn pin_now(&mut self, id: u32) { if let Some(s) = self.spots.iter().find(|s| s.id == id).copied() { let f = self.p.frame; if let Some(e) = self.p.doc.get_mut(id) && e.at.is_none() { e.at = Some(pin(&f, s.r.cx(), s.r.cy(), s.px)) } } }
    fn slide(&mut self) {
        let Some(h) = self.hold else { return };
        self.dirty = true;
        if h == Do::Hold { self.off = ((self.at.0 - self.grab.0) / self.unit, (self.at.1 - self.grab.1) / self.unit); return }
        let Some(b) = self.hits.iter().find(|b| b.act == h).copied() else { return };
        let v = ((self.at.0 / self.unit - b.x - 9.0) / (b.w - 18.0)).clamp(0.0, 1.0);
        let id = self.ed.sel;
        let Some(s) = self.spots.iter().find(|s| s.id == id).copied() else { return };
        if h == Do::Size {
            let f = self.p.frame;
            if let Some(e) = self.p.doc.get_mut(id) { e.at = Some(pin(&f, s.r.cx(), s.r.cy(), to_size(e.kind, v) * f.h)) }
            self.cover_old = true;
        } else { self.p.hide(id, v * 0.7); self.cover = Some(v * 0.7) }
        self.spots = self.p.spots();
    }
    fn act(&mut self, a: Do) {
        let id = self.ed.sel;
        match a {
            Do::Done => { self.end = End::Save; return }
            Do::Drop => { self.end = End::Drop; return }
            Do::Stay => { (self.asking, self.dirty) = (false, true); return }
            Do::Undo => self.ed.undo(&mut self.p.doc),
            Do::Pick(i) => { self.ed.sel = i; self.scroll = 0.0 }
            Do::Text | Do::Hold | Do::Size | Do::Cover | Do::Scroll => {}
            Do::Remove => self.ed.remove(&mut self.p.doc),
            _ => {
                self.ed.mark(&self.p.doc);
                match a {
                    Do::Reset => { self.p.plan.doc = self.p.plan.home.clone(); self.ed.sel = 0; self.scroll = 0.0 }
                    Do::Add => {
                        let words = if self.p.he { "בוקר טוב" } else { "Good morning" };
                        let id = self.p.doc.add_text(words);
                        // Below what is already there, never on top of it.
                        let f = self.p.frame;
                        let n = self.p.doc.els.iter().filter(|e| e.kind == Kind::Text).count() as f32 - 1.0;
                        self.p.doc.get_mut(id).unwrap().at = Some(pin(&f, f.sw / 2.0, f.sh * (0.62 + 0.07 * (n % 5.0)), f.sh * 0.042));
                        self.ed.sel = id;
                        (self.typing, self.fresh, self.scroll) = (true, true, 0.0);
                    }
                    Do::ShowDate => if let Some(e) = self.p.doc.get_mut(id) { e.on = true },
                    Do::Format(n) => if let Some(e) = self.p.doc.get_mut(id) { e.format = n },
                    Do::Front(v) => if let Some(e) = self.p.doc.get_mut(id) { e.front = v },
                    Do::Color(c) => if let Some(e) = self.p.doc.get_mut(id) { e.color = c },
                    Do::Face(i) => {
                        // A clock keeps its height when the face changes, so it hides as much as before.
                        let old = self.spots.iter().find(|s| s.id == id).copied();
                        if let Some(e) = self.p.doc.get_mut(id) { e.font = FACES[i].id }
                        if let (Some(o), Some(n)) = (old, self.p.spots().into_iter().find(|s| s.id == id)) && self.p.doc.get(id).is_some_and(|e| e.kind == Kind::Clock && e.at.is_some()) && n.r.h() > 1.0 {
                            let f = self.p.frame;
                            self.p.doc.get_mut(id).unwrap().at = Some(pin(&f, o.r.cx(), o.r.cy(), o.px * o.r.h() / n.r.h()));
                        }
                    }
                    _ => {}
                }
            }
        }
        self.changed();
    }

    pub fn paint(&mut self) -> Result<()> {
        self.dirty = false;
        if self.cover_old { let id = self.ed.sel; self.cover = self.p.hidden(id); self.cover_old = false }
        let u = self.unit;
        let (w, h) = (self.p.frame.sw / u, self.p.frame.sh / u);
        let c: *const Canvas = &self.c;
        let g: *mut Gfx = &mut self.p.g;
        // SAFETY: the canvas and the drawing layer are separate fields that live as long as self; `draw` never replaces either of them.
        unsafe { (*c).show(&mut *g, |_| {
            if self.tall == 0.0 { self.p.g.alpha = 0.0; self.tall = self.panel(0.0, 0.0); self.p.g.alpha = 1.0 }
            self.p.g.set(shift(0.0, 0.0));
            let (sw, sh) = (self.p.frame.sw, self.p.frame.sh);
            self.p.g.image(&self.back, 0.0, 0.0, sw, sh);
            self.p.text(false);
            if let Some(f) = &self.front { self.p.g.image(f, 0.0, 0.0, sw, sh) }
            self.p.text(true);
            self.p.g.bar(0.0, 0.0, sw, sh, 0.0, [0.03, 0.05, 0.09, 0.07]);
            self.p.g.set(scale_at(u, 0.0, 0.0));
            self.frames(w, h);
            let x = (if self.p.he { w - 24.0 - PW } else { 24.0 } + self.off.0).clamp(0.0, (w - PW).max(0.0));
            let y = (h - 24.0 - self.tall + self.off.1).clamp(0.0, (h - self.tall).max(0.0));
            self.panel(x, y);
            if self.asking {
                let he = self.p.he;
                self.p.g.bar(0.0, 0.0, w, h, 0.0, [0.02, 0.024, 0.032, 0.5]);
                let of = [Do::Done, Do::Drop, Do::Stay];
                let which = |a: Option<Do>| of.iter().position(|o| a == Some(*o));
                let at = question(&self.p.g, he, (w, h), 1.0, if he { "לשמור את השינויים?" } else { "Save the changes?" }, if he { STAYS.0 } else { STAYS.1 }, &if he { SAVING.0 } else { SAVING.1 }, which(self.hover), which(self.down));
                self.hits = of.into_iter().zip(at).map(|(act, [x, y, w, h])| Spotted { x, y, w, h, act }).collect();
            }
        })? }
        // The panel may have moved under the mouse.
        let hv = if self.hold.is_none() { self.hit() } else { self.hover };
        if hv != self.hover { self.hover = hv; self.dirty = true }
        Ok(())
    }
    fn frames(&self, w: f32, h: f32) {
        let (g, u) = (&self.p.g, self.unit);
        for (i, v) in self.ed.guides.iter().enumerate() {
            let Some(v) = v.map(|v| v / u) else { continue };
            let c = hex(0xff5a3c, 1.0);
            if i == 0 { g.bar(v - 2.5, 0.0, 5.0, h, 0.0, fade(c, 0.22)); g.bar(v - 0.75, 0.0, 1.5, h, 0.0, c) } else { g.bar(0.0, v - 2.5, w, 5.0, 0.0, fade(c, 0.22)); g.bar(0.0, v - 0.75, w, 1.5, 0.0, c) }
        }
        for s in &self.spots {
            let on = s.id == self.ed.sel;
            let (x, y, w, h) = (s.r.l / u - 9.0, s.r.t / u - 9.0, s.r.w() / u + 18.0, s.r.h() / u + 18.0);
            if on { g.frame(x - 1.0, y - 1.0, w + 2.0, h + 2.0, 11.0, 1.0, [0.0, 0.0, 0.0, 0.3]) }
            g.frame(x, y, w, h, 10.0, if on { 2.0 } else { 1.5 }, white(if on { 1.0 } else { 0.45 }));
            if on { for (cx, cy) in [(x, y), (x + w, y), (x, y + h), (x + w, y + h)] { g.dot(cx, cy + 0.8, 8.2, [0.0, 0.0, 0.0, 0.3]); g.dot(cx, cy, 7.0, WHITE) } }
        }
    }
    /// Draws the panel with its top left corner here and returns its height.
    fn panel(&mut self, px: f32, py: f32) -> f32 {
        self.hits.clear();
        let he = self.p.he;
        let t = |a: &'static str, b: &'static str| if he { a } else { b };
        let g: *mut Gfx = &mut self.p.g;
        // SAFETY: only the drawing layer is used through this pointer while other fields of self are read.
        let g = unsafe { &mut *g };
        let mut hits: Vec<Spotted> = vec![];
        let tall = self.tall;
        for (grow, drop, a) in [(18.0, 16.0, 0.05), (12.0, 13.0, 0.06), (7.0, 10.0, 0.07), (3.0, 6.0, 0.08)] { g.tile(px - grow, py - grow + drop, PW + 2.0 * grow, tall + 2.0 * grow, 28.0 + grow, [0.0, 0.0, 0.0, a]) }
        g.tile(px, py, PW, tall, 28.0, [0.078, 0.086, 0.118, 0.95]);
        g.frame(px + 0.5, py + 0.5, PW - 1.0, tall - 1.0, 27.0, 1.0, white(0.12));
        hits.push(Spotted { x: px, y: py, w: PW, h: tall, act: Do::Hold });
        let (l, r) = (px + 16.0, px + PW - 16.0);
        let hover = self.hover;
        // One rounded button. Returns its width.
        let pill = |g: &Gfx, hits: &mut Vec<Spotted>, start: f32, y: f32, label: &str, act: Do, on: bool, accent: bool, dim: bool| -> f32 {
            let w = g.width(label, 13.5, 600) + 26.0;
            let x = if he { start - w } else { start };
            let (bg, fg) = if on { (WHITE, DARK) } else if accent { (ACCENT, DARK) } else { (white(if hover == Some(act) && !dim { 0.22 } else { 0.13 }), WHITE) };
            g.bar(x, y, w, 34.0, 17.0, fade(bg, if dim { 0.5 } else { 1.0 }));
            g.text(label, x + w / 2.0, y + 17.0, 13.5, 600, fade(fg, if dim { 0.4 } else { 1.0 }), At::Mid, 260.0);
            if !dim { hits.push(Spotted { x, y, w, h: 34.0, act }) }
            w
        };
        // Buttons one after another, on as many lines as they need. Returns where the next row begins.
        let flow = |g: &Gfx, hits: &mut Vec<Spotted>, mut y: f32, items: &[(String, Do, bool)]| -> f32 {
            let mut s = if he { r } else { l };
            for (label, act, on) in items {
                let w = g.width(label, 13.5, 600) + 26.0;
                if if he { s - w < l - 0.5 } else { s + w > r + 0.5 } { s = if he { r } else { l }; y += 40.0 }
                pill(g, hits, s, y, label, *act, *on, false, false);
                s += if he { -(w + 6.0) } else { w + 6.0 };
            }
            y + 34.0 + 11.0
        };
        let start = if he { r } else { l };
        let side = if he { At::Right } else { At::Left };
        let mut y = py + 14.0;
        g.text(t("עריכה", "Edit"), start, y + 17.0, 17.0, 700, WHITE, side, 120.0);
        // The three commands sit at the far end.
        let names = [(t("שמור", "Save"), Do::Done, true, false), (t("אפס", "Reset"), Do::Reset, false, false), (t("בטל פעולה", "Undo"), Do::Undo, false, !self.ed.can_undo())];
        let mut e0 = if he { l } else { r };
        for (n, a, acc, dim) in names { let w = g.width(n, 13.5, 600) + 26.0; pill(g, &mut hits, if he { e0 + w } else { e0 - w }, y, n, a, false, acc, dim); e0 += if he { w + 6.0 } else { -(w + 6.0) } }
        y += 45.0;
        let mut tabs: Vec<(String, Do, bool)> = self.p.doc.els.iter().map(|e| (match e.kind { Kind::Clock => t("שעון", "Clock").to_string(), Kind::Date => t("תאריך", "Date").into(), Kind::Text => { let s: String = e.text.chars().take(10).collect(); if s.trim().is_empty() { t("טקסט", "Text").into() } else { s } } }, Do::Pick(e.id), e.id == self.ed.sel)).collect();
        if self.p.doc.els.iter().filter(|e| e.kind == Kind::Text).count() < 8 { tabs.push((t("+ טקסט", "+ Text").into(), Do::Add, false)) }
        y = flow(g, &mut hits, y, &tabs);
        let Some(e) = self.p.doc.get(self.ed.sel).cloned() else { self.hits = hits; return y - py + 5.0 };
        if !e.on {
            g.text(t("התאריך מוסתר.", "The date is hidden."), start, y + 10.0, 14.0, 400, hex(0xc5c9d3, 1.0), side, 290.0);
            y = flow(g, &mut hits, y + 28.0, &[(t("הצג תאריך", "Show the date").into(), Do::ShowDate, false)]);
            self.hits = hits;
            return y - py + 5.0;
        }
        if e.kind == Kind::Text {
            g.bar(l, y, r - l, 42.0, 13.0, white(if self.typing { 0.18 } else { 0.12 }));
            if self.typing { g.frame(l + 0.75, y + 0.75, r - l - 1.5, 40.5, 12.5, 1.5, ACCENT) }
            let empty = e.text.is_empty();
            let s = if empty { t("כתוב כאן", "Write here") } else { &e.text };
            let first_he = e.text.chars().find(|c| c.is_alphabetic()).map_or(he, |c| ('\u{590}'..='\u{6ff}').contains(&c));
            let w = g.width(s, 16.0, 600).min(r - l - 30.0);
            let x0 = if first_he { r - 13.0 } else { l + 13.0 };
            if self.fresh && !empty { g.bar(if first_he { x0 - w - 2.0 } else { x0 - 2.0 }, y + 9.0, w + 4.0, 24.0, 5.0, fade(ACCENT, 0.45)) }
            g.text(s, x0, y + 21.0, 16.0, 600, if empty { white(0.4) } else { WHITE }, if first_he { At::Right } else { At::Left }, r - l - 30.0);
            if self.typing && !self.fresh { let cx = if empty { x0 } else if first_he { x0 - w - 2.0 } else { x0 + w + 1.0 }; g.bar(cx, y + 11.0, 1.6, 20.0, 0.8, ACCENT) }
            hits.push(Spotted { x: l, y, w: r - l, h: 42.0, act: Do::Text });
            y += 53.0;
        }
        if e.kind == Kind::Date {
            let n: Vec<(String, Do, bool)> = [t("יום ותאריך", "Day and date"), t("קצר", "Short"), t("יום בשבוע", "Weekday"), t("חודש", "Month"), t("עברי", "Hebrew")].iter().enumerate().map(|(i, n)| (n.to_string(), Do::Format(i as u8), e.format == i as u8)).collect();
            y = flow(g, &mut hits, y, &n);
        }
        // Faces, each drawn with its own letters.
        let list = self.list();
        let sample = match e.kind { Kind::Clock => "10:42", Kind::Date => t("יום ג׳", "Tue"), Kind::Text => t("שלום", "Hello") };
        let (cw, view) = ((r - l - 12.0) / 3.0, 172.0);
        self.room = ((list.len() as f32 / 3.0).ceil() * 68.0 - 6.0 - view).max(0.0);
        self.scroll = self.scroll.min(self.room);
        let (top, sc) = (y, self.scroll);
        g.clip(l, top, r - l, view, |g| for (n, &i) in list.iter().enumerate() {
            let (col, row) = ((n % 3) as f32, (n / 3) as f32);
            let cx = if he { r - cw - col * (cw + 6.0) } else { l + col * (cw + 6.0) };
            let cy = top + row * 68.0 - sc;
            if cy > top + view || cy + 62.0 < top { continue }
            let (f, on) = (&FACES[i], e.font == FACES[i].id);
            let fg = if on { DARK } else { WHITE };
            g.bar(cx, cy, cw, 62.0, 15.0, if on { WHITE } else { white(if hover == Some(Do::Face(i)) { 0.15 } else { 0.08 }) });
            if let Some((_, k)) = g.face(f.id, f.track, sample, 100.0) {
                // The same visual size for every face, whatever its numbers say.
                let size = (100.0 * 19.0 / k[3].max(1.0)).min(100.0 * (cw - 18.0) / k[2].max(1.0));
                if let Some((ly, k)) = g.face(f.id, f.track, sample, size) { g.face_at(&ly, cx + (cw - k[2]) / 2.0 - k[0], cy + 23.0 - k[3] / 2.0 - k[1], fg) }
            }
            g.text(if he { f.he } else { f.en }, cx + cw / 2.0, cy + 48.0, 12.0, 400, fade(fg, 0.75), At::Mid, cw - 6.0);
            let (a, b) = (cy.max(top), (cy + 62.0).min(top + view));
            hits.push(Spotted { x: cx, y: a, w: cw, h: b - a, act: Do::Face(i) });
        });
        hits.insert(1, Spotted { x: l, y: top, w: r - l, h: view, act: Do::Scroll });
        if self.room > 0.0 { let h = view * view / (view + self.room); g.bar(if he { l - 8.0 } else { r + 5.0 }, top + (view - h) * sc / self.room, 3.0, h, 1.5, white(0.3)) }
        y += view + 11.0;
        let slider = |g: &Gfx, hits: &mut Vec<Spotted>, y: f32, label: &str, value: Option<String>, v: f32, act: Do| -> f32 {
            g.text(label, start, y + 9.0, 14.0, 600, WHITE, side, 200.0);
            if let Some(s) = value { g.text(&s, if he { l } else { r }, y + 9.0, 14.0, 600, WHITE, if he { At::Left } else { At::Right }, 80.0); }
            let (x, w, cy) = (l + 9.0, r - l - 18.0, y + 33.0);
            g.bar(l, cy - 3.0, r - l, 6.0, 3.0, white(0.2));
            g.bar(l, cy - 3.0, 9.0 + w * v, 6.0, 3.0, WHITE);
            g.dot(x + w * v, cy + 1.0, 10.0, [0.0, 0.0, 0.0, 0.25]);
            g.dot(x + w * v, cy, 9.0, WHITE);
            hits.push(Spotted { x: l, y: y + 20.0, w: r - l, h: 26.0, act });
            y + 46.0 + 9.0
        };
        let size = self.spots.iter().find(|s| s.id == e.id).map_or(0.0, |s| from_size(e.kind, s.px / self.p.frame.h));
        y = slider(g, &mut hits, y, t("גודל", "Size"), None, size, Do::Size);
        if let Some(c) = self.cover { y = slider(g, &mut hits, y, t("כמה מוסתר", "How much is hidden"), Some(format!("{:.0}%", c * 100.0)), (c / 0.7).clamp(0.0, 1.0), Do::Cover) }
        // In front or behind, and colours.
        if self.front.is_some() {
            let n = [(t("מאחור", "Behind"), false), (t("מלפנים", "In front"), true)];
            let ws = n.map(|n| g.width(n.0, 13.0, 600) + 24.0);
            let all = ws[0] + ws[1] + 6.0;
            let x0 = if he { r - all } else { l };
            g.bar(x0, y, all, 36.0, 18.0, white(0.1));
            let mut s = if he { r - 3.0 } else { l + 3.0 };
            for i in 0..2 {
                let x = if he { s - ws[i] } else { s };
                if e.front == n[i].1 { g.bar(x, y + 3.0, ws[i], 30.0, 15.0, WHITE) }
                g.text(n[i].0, x + ws[i] / 2.0, y + 18.0, 13.0, 600, if e.front == n[i].1 { DARK } else { hex(0xb9bbc4, 1.0) }, At::Mid, 120.0);
                hits.push(Spotted { x, y, w: ws[i], h: 36.0, act: Do::Front(n[i].1) });
                s += if he { -ws[i] } else { ws[i] };
            }
        }
        for (i, c) in COLORS.iter().enumerate() {
            let x = if he { l + 11.0 + (5 - i) as f32 * 26.0 } else { r - 11.0 - (5 - i) as f32 * 26.0 };
            g.dot(x, y + 18.0, 11.0, white(0.35));
            g.dot(x, y + 18.0, 10.0, hex(*c, 1.0));
            if e.color == *c { g.frame(x - 13.5, y + 4.5, 27.0, 27.0, 13.5, 2.0, WHITE) }
            hits.push(Spotted { x: x - 13.0, y, w: 26.0, h: 36.0, act: Do::Color(*c) });
        }
        y += 47.0;
        if e.kind != Kind::Clock { y = flow(g, &mut hits, y, &[(if e.kind == Kind::Date { t("הסתר תאריך", "Hide the date") } else { t("מחק טקסט", "Delete text") }.into(), Do::Remove, false)]) }
        self.hits = hits;
        y - py + 5.0
    }
}
