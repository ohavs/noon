//! The widgets on the desktop. Each is a small window of its own that belongs to the window with the icons, so it stays when all others are swept aside.
//! Nothing here runs by itself: whoever changed is painted once, and Windows keeps the only copy of the picture.
use crate::desk;
use crate::gfx::{Need, Pics, Pixels, Type};
use crate::paper::{Paper, cut};
use crate::view::{Act, Data};
use crate::win::{self, Ev, Item, KEY_TASK, Notch};
use crate::{app, services};
use noon::face::{self, Charge, Hit, News, Op, Paint, Sheet, Song, Watch};
use noon::model::Page;
use noon::motion::SNAPPY;
use noon::widget::{Area, Board, Box4, KINDS, Kind, pull};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

/// What the thread that owns the windows tells: which widget, what happened, and where the mouse was.
pub const TOLD: u32 = WM_APP + 5;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Say { Move, Leave, Down, Up, Cut, Menu, Gone }
const SAYS: [Say; 7] = [Say::Move, Say::Leave, Say::Down, Say::Up, Say::Cut, Say::Menu, Say::Gone];
/// Reads such a note.
pub fn heard(wp: WPARAM, lp: LPARAM) -> Option<Ev> { Some(Ev::Widget(*KINDS.get(wp.0 & 255)?, *SAYS.get(wp.0 >> 8)?, lp.0 as i32, (lp.0 >> 32) as i32)) }
/// Where the mouse is now, and whether that was already told. A mouse tells it a thousand times a second; it is enough to know the last.
static AT: AtomicU64 = AtomicU64::new(0);
static WAITS: AtomicBool = AtomicBool::new(false);
static OVER: AtomicIsize = AtomicIsize::new(0);
/// The mouse is on something that can be pressed.
static HAND: AtomicBool = AtomicBool::new(false);
pub unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let say = |s: Say| {
            let p = GetMessagePos();
            let at = (p as i16 as i32 as u32 as u64) | ((p >> 16) as i16 as i32 as u32 as u64) << 32;
            if s == Say::Move && (AT.swap(at, Ordering::SeqCst) == at || WAITS.swap(true, Ordering::SeqCst)) { return }
            // One that is gone tells which it was: another may stand in its place already.
            let at = if s == Say::Gone { h.0 as u64 } else { at };
            let _ = PostMessageW(Some(HWND(services::UI.load(Ordering::Relaxed) as _)), TOLD, WPARAM(GetWindowLongPtrW(h, GWLP_USERDATA) as usize | (s as usize) << 8), LPARAM(at as isize));
        };
        match m {
            WM_MOUSEMOVE => {
                if OVER.swap(h.0 as isize, Ordering::Relaxed) != h.0 as isize { let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); }
                say(Say::Move)
            }
            WM_MOUSELEAVE => { let _ = OVER.compare_exchange(h.0 as isize, 0, Ordering::Relaxed, Ordering::Relaxed); say(Say::Leave) }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { SetCapture(h); say(Say::Down) }
            WM_LBUTTONUP => { say(Say::Up); let _ = ReleaseCapture(); }
            WM_CAPTURECHANGED => say(Say::Cut),
            WM_RBUTTONUP => say(Say::Menu),
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            // Whoever closed it, we have to know.
            WM_DESTROY => say(Say::Gone),
            WM_ERASEBKGND => return LRESULT(1),
            WM_SETCURSOR => { SetCursor(LoadCursorW(None, if HAND.load(Ordering::Relaxed) { IDC_HAND } else { IDC_ARROW }).ok()); return LRESULT(1) }
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        LRESULT(0)
    }
}

/// How long one takes to its new place or size, and how near a press may end to be none.
const GLIDE: f64 = 0.36;
const STILL: i32 = 4;
struct One { kind: Kind, h: HWND, to: Box4, from: Option<(Box4, f64)>, sheet: Sheet, over: Option<Hit>, stale: bool, fresh: bool }
struct Grip { kind: Kind, start: (i32, i32), at: Box4, place: (f32, f32), moved: bool, hit: Option<Hit> }
/// All of them.
pub struct Wall {
    pub board: Board, on: bool, all: Vec<One>, owner: isize, area: RECT, k: f32, right: bool, he: bool, calm: bool, paint: Paint, to: Paint, dyed: Option<(Paint, f64)>,
    ty: Option<Type>, used: f64, cover: Option<(u64, u32, Pixels)>, grip: Option<Grip>, lines: Vec<(HWND, bool)>,
    /// The minute their places were last looked at, and when to look at what moves by itself.
    minute: i64, next: f64, power: Vec<Charge>,
}
/// What only the rest of the program can do.
pub enum Wish { Settings, Changed }
impl Wall {
    pub fn new() -> Self {
        Self { board: Board::read(&std::fs::read_to_string(app::folder().join("widgets.txt")).unwrap_or_default()), on: false, all: vec![], owner: 0, area: RECT::default(), k: 1.0, right: true, he: true, calm: false, paint: Paint::default(), to: Paint::default(), dyed: None, ty: None, used: 0.0, cover: None, grip: None, lines: vec![], minute: 0, next: 0.0, power: vec![] }
    }
    /// Other colours. They come softly.
    pub fn dye(&mut self, to: Paint, now: f64) {
        if to == self.to { return }
        self.to = to;
        if self.on && !self.calm { self.dyed = Some((self.paint, now)) } else { self.paint = to }
        self.next = 0.0;
    }
    fn write(&self) { app::keep("widgets.txt", &self.board.text()) }
    /// Whether one of these is to be seen: then what it tells has to be known.
    pub fn shows(&self, on: bool, k: Kind) -> bool { on && self.board.get(k).on }
    fn units(&self) -> Area { ((self.area.right - self.area.left) as f32 / self.k, (self.area.bottom - self.area.top) as f32 / self.k) }
    /// Shows them or takes them away.
    pub fn set(&mut self, on: bool, he: bool, calm: bool, now: f64) {
        self.calm = calm;
        if on && self.on { if he != self.he { self.he = he; self.next = 0.0 } return }
        self.he = he;
        self.on = on;
        if on { self.look(now) } else { self.clear() }
    }
    pub fn clear(&mut self) {
        for o in self.all.drain(..) { desk::close(o.h) }
        for l in self.lines.drain(..) { desk::close(l.0) }
        (self.ty, self.cover, self.grip) = (None, None, None);
    }
    /// The screen, its taskbar or the desktop itself may have changed.
    pub fn look(&mut self, now: f64) {
        if !self.on { return }
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe { if !GetMonitorInfoW(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), &mut i).as_bool() { return } }
        let (owner, k) = (desk::icons(), unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() } as f32 / 96.0);
        let (host, right) = owner.map_or((0, true), |o| (o.0.0 as isize, !o.1));
        if (host, k) != (self.owner, self.k) { self.clear() } else if (i.rcWork, right) == (self.area, self.right) && !self.all.is_empty() && !self.all.iter().any(|o| o.h.is_invalid()) { return }
        (self.owner, self.k, self.area, self.right) = (host, k, i.rcWork, right);
        self.place(now);
    }
    /// Everyone where the plan wants them; whoever is missing comes, whoever is too much goes.
    fn place(&mut self, now: f64) {
        if !self.on { return }
        let plan = self.board.places(self.units(), self.right);
        self.all.retain(|o| { let stays = !o.h.is_invalid() && plan.iter().any(|p| p.0 == o.kind); if !stays { desk::close(o.h) } stays });
        for (kind, to) in plan {
            if let Some(o) = self.all.iter_mut().find(|o| o.kind == kind) {
                if o.to != to { let from = o.from.map_or(o.to, |f| between(f, o.to, now)); (o.from, o.to) = ((!self.calm).then_some((from, now)), to); if self.calm { o.stale = true } }
                continue;
            }
            let r = pixels(&to, self.k, &self.area);
            match desk::widget(HWND(self.owner as _), kind as usize, r) {
                Ok(h) => self.all.push(One { kind, h, to, from: None, sheet: Sheet::default(), over: None, stale: true, fresh: true }),
                Err(e) => app::log(&format!("widget {}: {e:?}", kind.id())),
            }
        }
        self.next = 0.0;
    }
    /// One more or one less.
    pub fn turn(&mut self, k: Kind, now: f64) { self.board.turn(k); self.write(); self.place(now) }
    /// All of them as they were at another time.
    pub fn put(&mut self, b: Board, now: f64) { self.board = b; self.write(); self.place(now) }
    pub fn tidy(&mut self, now: f64) { self.board.tidy(); self.write(); self.place(now) }
    fn grow(&mut self, k: Kind, now: f64) { self.board.grow(k, self.units(), self.right); self.write(); self.place(now) }

    pub fn on(&mut self, n: &mut Notch, e: &Ev) -> Option<Wish> {
        let now = n.now();
        match *e {
            Ev::Screen | Ev::Colors => self.look(now),
            Ev::Widget(kind, say, x, y) => return self.felt(n, kind, say, (x, y), now),
            // What was pressed on the island or changed in the settings shows at once.
            Ev::Tool(_) | Ev::Power => self.next = 0.0,
            Ev::Beat => if n.d.kit.diary.now != self.minute { self.minute = n.d.kit.diary.now; self.look(now); self.next = 0.0 },
            _ => {}
        }
        None
    }
    fn felt(&mut self, n: &mut Notch, kind: Kind, say: Say, mut p: (i32, i32), now: f64) -> Option<Wish> {
        if say == Say::Move { WAITS.store(false, Ordering::SeqCst); let at = AT.load(Ordering::SeqCst); p = (at as i32, (at >> 32) as i32) }
        let i = self.all.iter().position(|o| o.kind == kind)?;
        let (k, units, area) = (self.k, self.units(), self.area);
        let hit = |o: &One| { let r = pixels(&o.to, k, &area); o.sheet.at((p.0 - r.0) as f32 / k, (p.1 - r.1) as f32 / k) };
        match say {
            Say::Down => { let o = &self.all[i]; self.grip = Some(Grip { kind, start: p, at: o.to, place: (o.to[0], o.to[1]), moved: false, hit: hit(o) }) }
            Say::Move => match &mut self.grip {
                Some(g) if g.kind == kind => {
                    let d = (p.0 - g.start.0, p.1 - g.start.1);
                    if !g.moved && d.0.abs().max(d.1.abs()) <= STILL { return None }
                    g.moved = true;
                    let others: Vec<Box4> = self.all.iter().filter(|o| o.kind != kind).map(|o| o.to).collect();
                    let (x, y, across, down) = pull([g.at[0] + d.0 as f32 / k, g.at[1] + d.1 as f32 / k, g.at[2], g.at[3]], &others, units);
                    g.place = (x, y);
                    let o = &mut self.all[i];
                    (o.from, o.to) = (None, [x, y, g.at[2], g.at[3]]);
                    if o.over.take().is_some() { self.next = 0.0 }
                    let r = pixels(&o.to, k, &area);
                    unsafe { let _ = SetWindowPos(o.h, None, r.0, r.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); }
                    self.guide(across, down);
                }
                _ => { let over = hit(&self.all[i]); HAND.store(over.is_some(), Ordering::Relaxed); if over != self.all[i].over { self.all[i].over = over; self.next = 0.0 } }
            },
            Say::Leave => if self.all[i].over.take().is_some() { self.next = 0.0 },
            Say::Up | Say::Cut => {
                let g = self.grip.take()?;
                self.guide(None, None);
                if g.moved { self.board.put(kind, g.place, units, self.right); self.write(); self.place(now) }
                // Taken away from us: nothing was pressed.
                else if say == Say::Cut {}
                else if let Some(h) = g.hit { if hit(&self.all[i]) == Some(h) { self.press(n, h) } }
                else { self.grow(kind, now) }
            }
            Say::Menu => {
                let t = |a: &'static str, b: &'static str| if self.he { a } else { b };
                let big = self.board.get(kind).big;
                match win::menu(n.feel(), &[Item::Do(1, if big { t("הקטן", "Smaller") } else { t("הגדל", "Larger") }), Item::Do(2, t("הסתר", "Hide")), Item::Line, Item::Do(3, t("הגדרות ווידג׳טים", "Widget settings"))], self.he) {
                    1 => self.grow(kind, now),
                    2 => { self.turn(kind, now); return Some(Wish::Changed) }
                    3 => return Some(Wish::Settings),
                    _ => {}
                }
            }
            // Explorer ended and took them along. They come back with it.
            Say::Gone => if self.all[i].h.0 as u64 == p.0 as u32 as u64 | (p.1 as u32 as u64) << 32 { self.all[i].h = HWND::default(); self.grip = None; self.minute = 0 }
        }
        None
    }
    fn press(&mut self, n: &mut Notch, h: Hit) {
        self.next = 0.0;
        match h {
            Hit::Play => n.press(Act::Play),
            Hit::Next => n.press(Act::Next),
            Hit::Prev => n.press(Act::Prev),
            Hit::Timer => n.press(Act::Timer),
            Hit::Join => win::note(Ev::Tool(Act::Join(u16::MAX))),
            Hit::Check(i) => win::note(Ev::Tool(Act::Check(i))),
            Hit::Write if n.d.kit.diary.has[1] => win::note(Ev::Hotkey(KEY_TASK)),
            Hit::Write => win::note(Ev::Tool(Act::Connect(Page::Todo))),
            Hit::Connect => win::note(Ev::Tool(Act::Connect(Page::Cal))),
            Hit::City => win::note(Ev::Tool(Act::Connect(Page::Sky))),
        }
    }
    /// The two lines that show what one snaps to.
    fn guide(&mut self, across: Option<f32>, down: Option<f32>) {
        if across.is_none() && down.is_none() && self.lines.is_empty() { return }
        let (a, wide) = (self.area, (1.5 * self.k).round().max(1.0) as i32);
        while self.lines.len() < 2 {
            let r = if self.lines.is_empty() { (a.left, a.top, wide, a.bottom - a.top) } else { (a.left, a.top, a.right - a.left, wide) };
            let Ok(h) = desk::widget(HWND(self.owner as _), 255, r) else { return };
            let c = self.paint.hot;
            let _ = win::pixels(h, r.2, r.3, None, |out| { for p in out.chunks_exact_mut(4) { p.copy_from_slice(&[c[2], c[1], c[0], 1.0].map(|v| (v * 0.9 * 255.0) as u8)) } Ok(()) });
            self.lines.push((h, false));
        }
        for (i, at) in [across, down].into_iter().enumerate() {
            let (h, was) = &mut self.lines[i];
            unsafe { match at {
                Some(v) => { let v = (v * self.k) as i32 - wide / 2; let (x, y) = if i == 0 { (a.left + v, a.top) } else { (a.left, a.top + v) }; let _ = SetWindowPos(*h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | if *was { SWP_NOACTIVATE } else { SWP_SHOWWINDOW }); }
                None => if *was { let _ = ShowWindow(*h, SW_HIDE); }
            } }
            *was = at.is_some();
        }
        if self.grip.is_none() { for l in self.lines.drain(..) { desk::close(l.0) } }
    }

    /// Paints whoever changed. Returns when to be asked again; between two words from Windows nothing here has to happen.
    pub fn run(&mut self, n: &Notch) -> Option<f64> {
        if !self.on || self.all.is_empty() { return None }
        let now = n.now();
        if let Some((from, at)) = self.dyed {
            let p = ((now - at) / 0.5).clamp(0.0, 1.0) as f32;
            self.paint = if p < 1.0 { from.toward(&self.to, p * p * (3.0 - 2.0 * p)) } else { self.dyed = None; self.to };
            self.next = 0.0;
        }
        let moves = self.all.iter().any(|o| o.from.is_some());
        if now >= self.next {
            self.power(&n.d);
            let mut soon = 1.0f64;
            for i in 0..self.all.len() {
                let (kind, h) = (self.all[i].kind, self.all[i].h);
                let ticks = matches!(kind, Kind::Song) && n.d.media.as_ref().is_some_and(|m| m.playing) || kind == Kind::Focus && n.d.timer.run;
                // What moves on by itself is not painted while something lies over it.
                if ticks && !self.all[i].fresh && self.all[i].from.is_none() && covered(h) { continue }
                if ticks { soon = soon.min(if kind == Kind::Focus { (n.left() % 1.0) as f64 + 0.02 } else { 1.0 }) }
                let big = self.all[i].to[2] > 200.0;
                let sheet = with(n, &self.power, self.he, |w| face::draw(kind, big, w, &self.paint, self.all[i].over));
                let o = &mut self.all[i];
                if o.sheet != sheet { (o.sheet, o.stale) = (sheet, true) }
            }
            self.next = now + soon.max(0.05);
        }
        for i in 0..self.all.len() { if self.all[i].stale || self.all[i].from.is_some() { if let Err(e) = self.show(i, n, now) { app::log(&format!("widget {}: {e:?}", self.all[i].kind.id())) } } }
        if moves { return Some(0.010) }
        if self.dyed.is_some() { return Some(0.04) }
        // The letters are kept as long as something may need them again right away.
        if self.ty.is_some() && now > self.used + 6.0 { (self.ty, self.cover) = (None, None); services::trim() }
        let ticks = n.d.timer.run && self.shows(true, Kind::Focus);
        if ticks { Some((self.next - now).max(0.01)) } else { self.ty.as_ref().map(|_| 1.0) }
    }
    fn show(&mut self, i: usize, n: &Notch, now: f64) -> Result<()> {
        let (k, area) = (self.k, self.area);
        let o = &mut self.all[i];
        // On its way: where it is now, and how far the new picture has come.
        let (at, alpha) = match o.from { Some(f) => { let p = ((now - f.1) / GLIDE) as f32; if p >= 1.0 { o.from = None } (between(f, o.to, now), (p * 1.6).clamp(0.0, 1.0)) } None => (o.to, 1.0) };
        let r = pixels(&at, k, &area);
        let same = o.from.is_none_or(|f| f.0[2] == o.to[2]);
        // Only moved: Windows has the picture already.
        if o.from.is_some() && same && !o.stale { unsafe { let _ = SetWindowPos(o.h, None, r.0, r.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE); } return Ok(()) }
        self.used = now;
        if self.ty.is_none() { self.ty = Some(Type::new(Need::Ui)?) }
        let o = &mut self.all[i];
        if let Some((b, id)) = o.sheet.ops.iter().find_map(|o| if let Op::Cover { b, id, .. } = o { Some((*b, *id)) } else { None }) {
            let side = (b[2] * k).round() as u32;
            if self.cover.as_ref().is_none_or(|c| (c.0, c.1) != (id, side)) {
                self.cover = n.sleeve().and_then(|a| { let p = Pics::new().ok()?; let (w, h) = p.size(a).ok()?; Some((id, side, p.decode(a, (side * w.max(h)).div_ceil(w.min(h).max(1))).ok()?)) });
            }
        }
        let (w, h) = (r.2 as usize, r.3 as usize);
        let (sheet, ty, cover, card) = (&o.sheet, self.ty.as_ref().unwrap(), self.cover.as_ref().map(|c| &c.2), self.paint.card);
        win::pixels(o.h, r.2, r.3, Some(POINT { x: r.0, y: r.1 }), |out| {
            if same { Paper { out, w, h, k, dx: 0.0, alpha: 1.0, ty, cover }.draw(&sheet.ops); return Ok(()) }
            // While the size changes the card is cut out of what will stand there, which already lies in its place.
            for p in out.chunks_exact_mut(4) { p.copy_from_slice(&[card[2] * card[3], card[1] * card[3], card[0] * card[3], card[3]].map(|v| (v * 255.0 + 0.5) as u8)) }
            Paper { out, w, h, k, dx: o.to[0] - at[0], alpha, ty, cover }.draw(&sheet.ops[2..]);
            Paper { out, w, h, k, dx: 0.0, alpha: 1.0, ty, cover }.draw(&[Op::Tile { b: [0.5, 0.5, at[2] - 1.0, at[3] - 1.0], r: 33.5, line: 1.0, c: [1.0, 1.0, 1.0, 0.12] }]);
            cut(out, w, h, k, at[2], 1.0);
            Ok(())
        })?;
        o.stale = false;
        if std::mem::take(&mut o.fresh) { unsafe { SetWindowPos(o.h, Some(above(HWND(self.owner as _))), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW)? } }
        Ok(())
    }
    /// The computer itself first, then what is connected to it.
    fn power(&mut self, d: &Data) {
        if !self.shows(true, Kind::Power) { return }
        self.power.clear();
        if let Some((level, fills)) = services::battery() { self.power.push(Charge { icon: "laptop", name: if self.he { "מחשב" } else { "Computer" }.into(), level, fills }) }
        self.power.extend(d.around.iter().map(|b| Charge { icon: b.1.icon(), name: b.1.name(self.he).map_or(b.0.clone(), Into::into), level: b.2, fills: false }));
    }
}
/// A number that tells one picture from another. Never 0.
pub fn mark(b: &[u8]) -> u64 { b.iter().step_by((b.len() / 4096).max(1)).fold(b.len() as u64 | 1, |h, v| (h ^ *v as u64).wrapping_mul(0x100_0000_01b3)).max(1) }
/// Everything the widgets tell, as it is now.
pub fn with<R>(n: &Notch, power: &[Charge], he: bool, f: impl FnOnce(&News) -> R) -> R { news(&n.d, n.song_at(), n.left(), n.cover, power, he, f) }
pub fn news<R>(d: &Data, pos: f32, left: f32, cover: u64, power: &[Charge], he: bool, f: impl FnOnce(&News) -> R) -> R {
    let (k, t) = (&d.kit.diary, noon::model::Timer { left, ..d.timer });
    // Whole seconds: nothing in between can be seen.
    let shown = t.shown().floor();
    let part = if t.mode == 2 { shown % 60.0 / 60.0 } else { shown / t.total.max(1.0) };
    f(&News {
        now: if k.now > 0 { k.now } else { crate::day::minutes() }, he, book: &k.book, cals: k.has[0] && !k.keys.is_empty(), tasks: &k.tasks, sky: k.sky.as_ref().zip(k.place.as_ref()).map(|(s, p)| (s, p.name.as_str(), k.there())),
        song: d.media.as_ref().map(|m| Song { title: &m.title, artist: &m.artist, playing: m.playing, part: if m.dur > 0.0 { pos / m.dur } else { 0.0 }, cover: (cover != 0).then_some(cover) }),
        watch: Watch { shown, part, run: t.run, mode: t.mode }, power, colour: &|key| k.colour(key),
    })
}
fn between(f: (Box4, f64), to: Box4, now: f64) -> Box4 { let p = SNAPPY.at(((now - f.1) / GLIDE) as f32); std::array::from_fn(|i| f.0[i] + (to[i] - f.0[i]) * p) }
fn pixels(b: &Box4, k: f32, a: &RECT) -> (i32, i32, i32, i32) { (a.left + (b[0] * k).round() as i32, a.top + (b[1] * k).round() as i32, (b[2] * k).round() as i32, (b[3] * k).round() as i32) }
/// Right above the window with the icons, and below all others.
fn above(owner: HWND) -> HWND { if owner.is_invalid() { return HWND_BOTTOM } unsafe { GetWindow(owner, GW_HWNDPREV) }.unwrap_or(HWND_TOP) }
/// Whether something lies over the middle of it.
fn covered(h: HWND) -> bool {
    unsafe {
        let front = GetForegroundWindow();
        if IsZoomed(front).as_bool() && MonitorFromWindow(front, MONITOR_DEFAULTTONULL) == MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) { return true }
        let mut r = RECT::default();
        GetWindowRect(h, &mut r).is_err() || WindowFromPoint(POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 }) != h
    }
}
