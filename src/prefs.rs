//! The settings window: pages in the look of the notch. It exists only while it is open.
use crate::app::Settings;
use crate::desk::{Pic, wallpaper};
use crate::picture;
use crate::gfx::*;
use crate::win::Canvas;
use std::cell::RefCell;
use std::time::Instant;
use noon::model::Tuck;
use noon::motion::{SOFT, progress};
use noon::release::VERSION;
use noon::shape;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

#[derive(Clone, Copy)]
enum In { Move(f32, f32), Leave, Down(f32, f32), Up, Key(u16), Close, Paint }
thread_local! { static IN: RefCell<Vec<In>> = const { RefCell::new(Vec::new()) } }
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let note = |i| IN.with(|v| v.borrow_mut().push(i));
    let (x, y) = ((lp.0 & 0xffff) as i16 as f32, ((lp.0 >> 16) & 0xffff) as i16 as f32);
    match m {
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 1 };
            unsafe { let _ = TrackMouseEvent(&mut t); }
            note(In::Move(x, y))
        }
        windows::Win32::UI::Controls::WM_MOUSELEAVE => note(In::Leave),
        WM_LBUTTONDOWN => note(In::Down(x, y)),
        WM_LBUTTONUP => note(In::Up),
        WM_KEYDOWN => note(In::Key(wp.0 as u16)),
        WM_CLOSE => note(In::Close),
        WM_SETFOCUS | WM_KILLFOCUS | WM_DISPLAYCHANGE => note(In::Paint),
        _ => return unsafe { DefWindowProcW(h, m, wp, lp) },
    }
    LRESULT(0)
}

/// What the user asked for by a press.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Want { Page(usize), Lang(bool), Startup, Auto, Check, Update, Install, Tuck(Tuck), Pill(bool), Click(bool), Volume, Keys, Caps, Num, Power, Song, Stay(u8), Game, Games, Said(bool), Desk, Pic(Pic), Scenes, Motion, Card, Edit, Report, Remove, Quit, Close }
/// What the pages show. Asked for anew before every drawing.
#[derive(Clone, PartialEq)]
pub struct Facts { pub set: Settings, pub startup: Option<bool>, pub updates: bool, pub ready: Option<String>, pub rest: Option<usize>, pub games: noon::games::Notes, pub now: usize }

const W: f32 = 730.0;
const H: f32 = 506.0;
const M: f32 = 40.0;
const SIDE: f32 = 188.0;
const GREEN: Rgba = hex(0x5fd08a, 1.0);
const DARK: Rgba = hex(0x0c0d11, 1.0);
const SUN: Rgba = hex(0xff9a62, 1.0);

/// The body of a window of ours: a soft shadow, a dark sheet, a little light from above.
pub fn sheet(g: &mut Gfx, w: f32, h: f32, r: f32, light: (f32, f32)) {
    // Many faint tiles, each a little smaller and darker than the last, so that no edge shows on a bright wallpaper.
    for i in 0..26 {
        let (grow, near) = (27.0 - i as f32, i as f32 / 25.0);
        g.tile(-grow, 6.0 + 6.0 * (1.0 - near) - grow, w + 2.0 * grow, h + 2.0 * grow, r + grow, [0.0, 0.0, 0.0, 0.004 + 0.019 * near]);
    }
    g.tile(0.0, 0.0, w, h, r, BODY);
    g.clip(20.0, 1.0, w - 40.0, 150.0, |g| g.glow(light.0, -20.0, light.1, 150.0, fade(SUN, 0.30)));
    g.frame(0.5, 0.5, w - 1.0, h - 1.0, r - 1.0, 1.0, white(0.10));
}

pub struct Prefs { c: Canvas, g: Gfx, s: f32, page: usize, turned: f64, tab: f32, t0: Instant, last: f64, hits: Vec<(Want, [f32; 4])>, hover: Option<Want>, down: Option<Want>, at: (f32, f32), knobs: Vec<(Want, f32)>, word: ID2D1Bitmap1, pics: [Option<ID2D1Bitmap1>; 3], ours: &'static str, own: String, busy: bool, dirty: bool, shown: Option<Facts> }

impl Prefs {
    pub fn open(he: bool, plain: bool) -> Result<Self> {
        unsafe {
            let g = Gfx::new(Device::new(Need::Ui)?, he)?;
            let s = (GetDpiForSystem() as f32 / 96.0).min(GetSystemMetrics(SM_CYSCREEN) as f32 / (H + 2.0 * M));
            let (w, h) = (((W + 2.0 * M) * s) as u32, ((H + 2.0 * M) * s) as u32);
            let inst = HINSTANCE(GetModuleHandleW(None)?.0);
            let icon = LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default();
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: icon, lpszClassName: w!("NoonSettings"), ..Default::default() });
            let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - w as i32) / 2, (GetSystemMetrics(SM_CYSCREEN) - h as i32) / 2);
            let c = Canvas::new(&g, w, h, plain, |ex| CreateWindowExW(ex | WS_EX_APPWINDOW, w!("NoonSettings"), w!("Noon"), WS_POPUP, x, y, w as i32, h as i32, None, None, Some(inst), None))?;
            let word = g.bitmap(&g.dev.pics.decode(include_bytes!("../assets/word.png"), (96.0 * s) as u32 * 2)?)?;
            IN.with(|v| v.borrow_mut().clear());
            Ok(Self { c, g, s, page: 0, turned: 0.0, tab: 0.0, t0: Instant::now(), last: 0.0, hits: vec![], hover: None, down: None, at: (-1.0, -1.0), knobs: vec![], word, pics: [None, None, None], ours: "", own: String::new(), busy: true, dirty: true, shown: None })
        }
    }
    pub fn front(&self) { unsafe { let _ = ShowWindow(self.c.hwnd, SW_SHOW); let _ = SetForegroundWindow(self.c.hwnd); } }
    fn find(&self, x: f32, y: f32) -> Option<Want> { let (x, y) = (x / self.s - M, y / self.s - M); self.hits.iter().rev().find(|h| x >= h.1[0] && x < h.1[0] + h.1[2] && y >= h.1[1] && y < h.1[1] + h.1[3]).map(|h| h.0) }

    /// Takes in what happened and draws if needed. Returns what was pressed, and in how many seconds it wants to be asked again.
    pub fn run(&mut self, f: &Facts) -> Result<(Vec<Want>, f64)> {
        let mut out = vec![];
        for e in IN.with(|v| std::mem::take(&mut *v.borrow_mut())) {
            match e {
                In::Move(x, y) => { self.at = (x, y); let n = self.find(x, y); self.dirty |= n != self.hover; self.hover = n }
                In::Leave => { self.at = (-1.0, -1.0); self.dirty |= self.hover.take().is_some() }
                In::Down(x, y) => {
                    self.at = (x, y);
                    self.hover = self.find(x, y);
                    (self.down, self.dirty) = (self.hover, true);
                    if self.down.is_none() { unsafe { SendMessageW(self.c.hwnd, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), None); } }
                }
                In::Up => { if let Some(d) = self.down.take() && self.hover == Some(d) { out.push(d) } self.dirty = true }
                In::Key(k) => match VIRTUAL_KEY(k) {
                    VK_ESCAPE => out.push(Want::Close),
                    VK_UP | VK_DOWN => out.push(Want::Page((self.page + if VIRTUAL_KEY(k) == VK_DOWN { 1 } else { PAGES - 1 }) % PAGES)),
                    _ => {}
                },
                In::Close => out.push(Want::Close),
                In::Paint => self.dirty = true,
            }
        }
        out.retain(|w| if let Want::Page(p) = w { if *p != self.page { (self.page, self.turned) = (*p, self.t0.elapsed().as_secs_f64()) } self.dirty = true; false } else { true });
        if self.shown.as_ref() != Some(f) { self.dirty = true }
        if self.dirty || self.busy { self.paint(f)? }
        Ok((out, if self.busy { 0.0 } else { 0.5 }))
    }

    fn paint(&mut self, f: &Facts) -> Result<()> {
        let first = self.shown.is_none();
        self.g.rtl = f.set.rtl;
        if self.page == 3 || self.page == 1 {
            let small = |id| self.g.dev.pics.decode(picture::small(id), 320).and_then(|p| self.g.bitmap(&p)).ok();
            if self.pics[0].is_none() { self.pics[0] = small("dawn") }
            if self.ours != f.set.last { (self.pics[1], self.ours) = (small(f.set.last), f.set.last) }
            let own = wallpaper();
            if self.page == 3 && (self.pics[2].is_none() && self.own.is_empty() || own != self.own) { self.pics[2] = self.g.dev.pics.decode_file(&own, 420).and_then(|p| self.g.bitmap(&p)).ok(); self.own = own + " "; self.own.pop(); }
        }
        let t = self.t0.elapsed().as_secs_f64();
        let dt = (t - self.last).min(0.05) as f32;
        self.last = t;
        self.busy = t < 0.5 || t - self.turned < 0.35;
        let k = 1.0 - (-dt / 0.055).exp();
        let goal = self.page as f32;
        self.tab += (goal - self.tab) * k;
        if (goal - self.tab).abs() < 0.004 { self.tab = goal } else { self.busy = true }
        let mut p = Pen { he: f.set.rtl, l: 0.0, r: 0.0, hover: self.hover, down: self.down, hits: vec![], knobs: std::mem::take(&mut self.knobs), k, busy: false, first };
        let (s, page, tab, word, pics, turned) = (self.s, self.page, self.tab, &self.word, &self.pics, self.turned);
        self.c.show(&mut self.g, |g| {
            let a = SOFT.at(progress(t, 0.0, 0.0, 0.4));
            g.set(scale_at(0.96 + 0.04 * a, W / 2.0, H / 2.0) * shift(M, M) * scale_at(s, 0.0, 0.0));
            g.alpha = a.min(1.0);
            let he = p.he;
            sheet(g, W, H, 34.0, (if he { W - 150.0 } else { 150.0 }, 130.0));
            p.side(g, page, tab, word, f);
            (p.l, p.r) = if he { (26.0, W - SIDE - 18.0) } else { (SIDE + 18.0, W - 26.0) };
            let turn = SOFT.at(progress(t, turned, 0.0, 0.3)).min(1.0);
            let keep = g.xf;
            g.set(shift(0.0, 8.0 * (1.0 - turn)) * keep);
            g.alpha = a.min(1.0) * turn;
            match page { 0 => p.general(g, f), 1 => p.island(g, f, pics), 2 => p.alerts(g, f), 3 => p.desk(g, f, pics), 4 => p.game(g, f), _ => p.about(g, f) }
            g.set(keep);
            g.alpha = 1.0;
        })?;
        self.busy |= p.busy;
        (self.hits, self.knobs) = (p.hits, p.knobs);
        (self.shown, self.dirty) = (Some(f.clone()), false);
        if first { self.front() }
        // What lies under a resting mouse may be something else now.
        let n = if self.at.0 < 0.0 { None } else { self.find(self.at.0, self.at.1) };
        if n != self.hover && self.down.is_none() { self.hover = n; self.dirty = true; self.busy = true }
        Ok(())
    }
}

/// Lays out one page from top to bottom, for either reading direction.
struct Pen { he: bool, l: f32, r: f32, hover: Option<Want>, down: Option<Want>, hits: Vec<(Want, [f32; 4])>, knobs: Vec<(Want, f32)>, k: f32, busy: bool, first: bool }
impl Pen {
    fn t<'a>(&self, he: &'a str, en: &'a str) -> &'a str { if self.he { he } else { en } }
    fn start(&self) -> (f32, At) { if self.he { (self.r, At::Right) } else { (self.l, At::Left) } }
    /// A box `w` wide, `a` from the reading start.
    fn x(&self, a: f32, w: f32) -> f32 { if self.he { self.r - a - w } else { self.l + a } }
    /// A box `w` wide, `a` from the reading end.
    fn end(&self, a: f32, w: f32) -> f32 { if self.he { self.l + a } else { self.r - a - w } }
    /// Eases towards on or off, separately for every control.
    fn knob(&mut self, w: Want, on: bool) -> f32 {
        let goal = on as u8 as f32;
        let i = match self.knobs.iter().position(|k| k.0 == w) { Some(i) => i, None => { self.knobs.push((w, goal)); self.knobs.len() - 1 } };
        let v = &mut self.knobs[i].1;
        *v += (goal - *v) * if self.first { 1.0 } else { self.k };
        if (goal - *v).abs() < 0.004 { *v = goal } else { self.busy = true }
        *v
    }
    fn title(&self, g: &Gfx, s: &str) { let (x, at) = self.start(); g.text(s, x, 43.0, 21.0, 700, INK, at, 300.0); }
    fn head(&self, g: &Gfx, y: f32, s: &str) { let (x, at) = self.start(); g.text(s, x + if self.he { -4.0 } else { 4.0 }, y, 13.0, 600, MUTE, at, 400.0); }
    fn group(&self, g: &Gfx, y: f32, rows: usize) {
        g.tile(self.l, y, self.r - self.l, ROW * rows as f32, 18.0, white(0.055));
        for i in 1..rows { g.bar(self.l + 16.0, y + ROW * i as f32 - 0.5, self.r - self.l - 32.0, 1.0, 0.0, white(0.06)) }
    }
    fn words(&self, g: &Gfx, y: f32, name: &str, sub: &str, max: f32) {
        let (x, at) = self.start();
        let x = x + if self.he { -16.0 } else { 16.0 };
        if sub.is_empty() { g.text(name, x, y + ROW / 2.0, 14.5, 600, INK, at, max); } else {
            g.text(name, x, y + 19.0, 14.5, 600, INK, at, max);
            g.text(sub, x, y + 37.5, 12.5, 400, MUTE, at, max);
        }
    }
    fn switch(&mut self, g: &Gfx, x: f32, y: f32, want: Want, on: bool) {
        let v = self.knob(want, on);
        g.bar(x, y, 42.0, 25.0, 12.5, white(0.18));
        g.bar(x, y, 42.0, 25.0, 12.5, fade(GREEN, v));
        g.dot(x + 12.5 + 17.0 * if self.he { 1.0 - v } else { v }, y + 12.5, 9.5, WHITE);
    }
    fn toggle(&mut self, g: &Gfx, y: f32, name: &str, sub: &str, want: Want, on: bool) {
        if self.hover == Some(want) { g.tile(self.l + 4.0, y + 4.0, self.r - self.l - 8.0, ROW - 8.0, 14.0, white(0.05)) }
        self.words(g, y, name, sub, self.r - self.l - 100.0);
        self.switch(g, self.end(16.0, 42.0), y + (ROW - 25.0) / 2.0, want, on);
        self.hits.push((want, [self.l, y, self.r - self.l, ROW]));
    }
    /// A button at the reading end of a row.
    fn button(&mut self, g: &Gfx, y: f32, name: &str, want: Want, strong: bool) {
        let w = g.width(name, 13.5, 600) + 30.0;
        let x = self.end(12.0, w);
        let (over, d) = (self.hover == Some(want), if self.down == Some(want) && self.hover == Some(want) { 1.0 } else { 0.0 });
        let c = if strong { if over { WHITE } else { hex(0xf0f1f4, 1.0) } } else { white(if over { 0.20 } else { 0.12 }) };
        g.bar(x + d, y + 11.0 + d, w - 2.0 * d, ROW - 22.0 - 2.0 * d, 16.0, c);
        g.text(name, x + w / 2.0, y + ROW / 2.0, 13.5, 600, if strong { DARK } else { INK }, At::Mid, w);
        self.hits.push((want, [x, y + 9.0, w, ROW - 18.0]));
    }
    /// One of a few, side by side.
    fn pick(&mut self, g: &Gfx, y: f32, name: &str, sub: &str, of: &[(&str, Want, bool)]) {
        self.words(g, y, name, sub, 200.0);
        let ws: Vec<f32> = of.iter().map(|o| g.width(o.0, 13.0, 600) + 26.0).collect();
        let all = ws.iter().sum::<f32>() + 6.0;
        let x0 = self.end(12.0, all);
        g.bar(x0, y + 10.0, all, ROW - 20.0, 17.0, white(0.09));
        let mut a = 3.0;
        for (o, w) in of.iter().zip(&ws) {
            let x = if self.he { x0 + all - a - w } else { x0 + a };
            let v = self.knob(o.1, o.2);
            if self.hover == Some(o.1) && !o.2 { g.bar(x, y + 13.0, *w, ROW - 26.0, 14.0, white(0.07)) }
            g.bar(x, y + 13.0, *w, ROW - 26.0, 14.0, fade(WHITE, v));
            let ink = |i: usize| MUTE[i] + (DARK[i] - MUTE[i]) * v;
            g.text(o.0, x + w / 2.0, y + ROW / 2.0, 13.0, 600, [ink(0), ink(1), ink(2), 1.0], At::Mid, *w);
            self.hits.push((o.1, [x, y + 8.0, *w, ROW - 16.0]));
            a += w;
        }
    }
    /// A small picture to choose by, `i` of three.
    fn choice(&mut self, g: &mut Gfx, i: usize, y: f32, name: &str, want: Want, on: bool, f: impl FnOnce(&mut Gfx, f32, f32, f32, f32)) {
        let gap = 10.0;
        let w = (self.r - self.l - 2.0 * gap) / 3.0;
        let x = self.x(i as f32 * (w + gap), w);
        let v = self.knob(want, on);
        let h = PICTURE + 30.0;
        g.tile(x, y, w, h, 18.0, white(if self.hover == Some(want) { 0.10 } else { 0.055 }));
        f(g, x + 6.0, y + 6.0, w - 12.0, PICTURE - 6.0);
        g.text(name, x + w / 2.0, y + PICTURE + 14.5, 13.0, 600, if on { INK } else { MUTE }, At::Mid, w - 10.0);
        if v > 0.01 { g.frame(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 17.0, 2.0, fade(SUN, v)) }
        self.hits.push((want, [x, y, w, h]));
    }

    fn side(&mut self, g: &mut Gfx, page: usize, tab: f32, word: &ID2D1Bitmap1, f: &Facts) {
        let (l, r) = if self.he { (W - SIDE, W - 14.0) } else { (14.0, SIDE) };
        g.bar(if self.he { l - 1.0 } else { r }, 24.0, 1.0, H - 48.0, 0.0, white(0.07));
        let w = 96.0;
        g.image(word, if self.he { r - 14.0 - w } else { l + 14.0 }, 32.0, w, w * 28.8 / 124.0);
        let (l, r) = if self.he { (l + 10.0, r) } else { (l, r - 10.0) };
        let row = |i: f32| 84.0 + i * 46.0;
        g.tile(l, row(tab), r - l, 40.0, 14.0, white(0.11));
        for (i, (he, en)) in [("כללי", "General"), ("האי", "Island"), ("התראות", "Alerts"), ("שולחן העבודה", "Desktop"), ("מצב משחק", "Game mode"), ("אודות", "About")].iter().enumerate() {
            let (y, on, want) = (row(i as f32), i == page, Want::Page(i));
            if self.hover == Some(want) && !on { g.tile(l, y, r - l, 40.0, 14.0, white(0.05)) }
            let c = if on { INK } else { MUTE };
            let x = if self.he { r - 13.0 - 18.0 } else { l + 13.0 };
            match i {
                1 => { g.frame(x + 1.0, y + 12.5, 16.0, 14.5, 4.0, 1.5, c); g.fill(&shape::notch(x + 9.0, 8.0, 4.0, 2.0, 1.0, y + 12.5), c) }
                _ => g.icon(["sliders-horizontal", "", "bell", "image", "gamepad-2", "info"][i], x, y + 11.0, 18.0, c, false),
            }
            g.text(self.t(he, en), if self.he { x - 10.0 } else { x + 28.0 }, y + 20.0, 14.5, 600, c, if self.he { At::Right } else { At::Left }, 120.0);
            self.hits.push((want, [l, y, r - l, 40.0]));
        }
        let (x, at) = if self.he { (r - 13.0, At::Right) } else { (l + 13.0, At::Left) };
        g.text(&format!("{} {VERSION}", self.t("גרסה", "Version")), x, H - 40.0, 12.5, 400, MUTE, at, 150.0);
        if let Some(r) = f.rest { g.text(&format!("{} {}", mb(r), self.t("במנוחה", "at rest")), x, H - 59.0, 12.5, 400, MUTE, at, 150.0); }
        // Close, in the far corner.
        let x = if self.he { 18.0 } else { W - 18.0 - 32.0 };
        if self.hover == Some(Want::Close) { g.dot(x + 16.0, 34.0, 16.0, white(0.12)) }
        g.icon("x", x + 8.0, 26.0, 16.0, MUTE, false);
        self.hits.push((Want::Close, [x, 18.0, 32.0, 32.0]));
    }
    fn general(&mut self, g: &mut Gfx, f: &Facts) {
        self.title(g, self.t("כללי", "General"));
        let y = 76.0;
        self.group(g, y, 2);
        self.pick(g, y, self.t("שפה", "Language"), "", &[("עברית", Want::Lang(true), f.set.rtl), ("English", Want::Lang(false), !f.set.rtl)]);
        match f.startup {
            Some(on) => self.toggle(g, y + ROW, self.t("הפעלה עם Windows", "Start with Windows"), "", Want::Startup, on),
            None => { self.words(g, y + ROW, self.t("Noon עוד לא מותקן", "Noon is not installed yet"), self.t("אחרי ההתקנה הוא עולה לבד ומתעדכן", "Once installed it starts and updates by itself"), 300.0); self.button(g, y + ROW, self.t("התקן", "Install"), Want::Install, true) }
        }
        if !f.updates { return }
        let y = y + 2.0 * ROW + 16.0;
        self.group(g, y, 2);
        self.toggle(g, y, self.t("עדכון אוטומטי", "Update by itself"), self.t("גרסה חדשה נכנסת בהפעלה הבאה", "A new version comes in at the next start"), Want::Auto, f.set.auto);
        match &f.ready {
            Some(v) => { self.words(g, y + ROW, &if self.he { format!("גרסה {v} מוכנה") } else { format!("Version {v} is ready") }, self.t("לוקח כמה שניות", "Takes a few seconds"), 300.0); self.button(g, y + ROW, self.t("עדכן עכשיו", "Update now"), Want::Update, true) }
            None => { self.words(g, y + ROW, &format!("{} {VERSION}", self.t("גרסה", "Version")), "", 300.0); self.button(g, y + ROW, self.t("בדוק עדכונים", "Check for updates"), Want::Check, false) }
        }
    }
    fn island(&mut self, g: &mut Gfx, f: &Facts, pics: &[Option<ID2D1Bitmap1>; 3]) {
        self.title(g, self.t("האי", "Island"));
        self.head(g, 80.0, self.t("כשהעכבר לא עליו", "While the mouse is elsewhere"));
        for (i, (he, en, tuck)) in [("קו דק", "Thin line", Tuck::Line), ("מוסתר", "Hidden", Tuck::Gone), ("תמיד גלוי", "Always there", Tuck::Full)].into_iter().enumerate() {
            let pill = f.set.pill;
            self.choice(g, i, 94.0, self.t(he, en), Want::Tuck(tuck), f.set.tuck == tuck, |g, x, y, w, h| {
                if let Some(p) = &pics[0] { g.photo(p, x, y, w, h, 13.0) }
                let cx = x + w / 2.0;
                let (bw, bh) = match tuck { Tuck::Line => (38.0, 3.5), Tuck::Full => (58.0, 13.0), Tuck::Gone => return };
                let top = y + if !pill { 0.0 } else if tuck == Tuck::Line { 2.5 } else { 5.0 };
                g.fill(&shape::notch(cx, bw, bh, if pill || tuck == Tuck::Line { bh / 2.0 } else { 5.0 }, if pill { -bh / 2.0 } else { 3.0 }, top), BODY);
                if tuck == Tuck::Full { g.bar(cx - 23.0, top + 5.0, 11.0, 3.0, 1.5, white(0.85)); g.bar(cx + 13.0, top + 5.0, 10.0, 3.0, 1.5, white(0.5)) }
            });
        }
        let y = 94.0 + PICTURE + 30.0 + 14.0;
        self.group(g, y, 2);
        self.pick(g, y, self.t("צורה", "Shape"), "", &[(self.t("צמוד לקצה", "On the edge"), Want::Pill(false), !f.set.pill), (self.t("צף", "Floating"), Want::Pill(true), f.set.pill)]);
        self.pick(g, y + ROW, self.t("נפתח", "Opens"), "", &[(self.t("כשמצביעים", "When pointed at"), Want::Click(false), !f.set.click), (self.t("בלחיצה", "By a click"), Want::Click(true), f.set.click)]);
    }
    fn alerts(&mut self, g: &mut Gfx, f: &Facts) {
        self.title(g, self.t("התראות", "Alerts"));
        self.head(g, 80.0, self.t("מופיעות לרגע באי כשמשהו משתנה", "Show on the island for a moment when something changes"));
        let (y, all, rows) = (94.0, (self.r - self.l - 10.0) / 2.0, 54.0);
        let s = &f.set;
        for (i, (he, en, icon, want, on)) in [
            ("ווליום", "Volume", "volume-2", Want::Volume, s.volume), ("שיר חדש", "New song", "music", Want::Song, s.song),
            ("שפת מקלדת", "Keyboard language", "keyboard", Want::Keys, s.lang), ("טעינה וסוללה", "Battery", "zap", Want::Power, s.power),
            ("Caps Lock", "Caps Lock", "arrow-big-up", Want::Caps, s.caps), ("Num Lock", "Num Lock", "hash", Want::Num, s.num),
        ].into_iter().enumerate() {
            let (x, y) = (self.x((i % 2) as f32 * (all + 10.0), all), y + (i / 2) as f32 * (rows + 8.0));
            g.tile(x, y, all, rows, 18.0, white(if self.hover == Some(want) { 0.09 } else { 0.055 }));
            g.icon(icon, if self.he { x + all - 15.0 - 18.0 } else { x + 15.0 }, y + rows / 2.0 - 9.0, 18.0, if on { INK } else { MUTE }, false);
            g.text(self.t(he, en), if self.he { x + all - 43.0 } else { x + 43.0 }, y + rows / 2.0, 14.0, 600, if on { INK } else { MUTE }, if self.he { At::Right } else { At::Left }, all - 108.0);
            self.switch(g, if self.he { x + 12.0 } else { x + all - 54.0 }, y + (rows - 25.0) / 2.0, want, on);
            self.hits.push((want, [x, y, all, rows]));
        }
        let y = y + 3.0 * (rows + 8.0) + 8.0;
        self.group(g, y, 1);
        self.pick(g, y, self.t("כמה זמן נשארות", "How long they stay"), "", &[(self.t("קצר", "Short"), Want::Stay(0), s.stay == 0), (self.t("רגיל", "Usual"), Want::Stay(1), s.stay == 1), (self.t("ארוך", "Long"), Want::Stay(2), s.stay == 2)]);
        let (x, at) = self.start();
        g.text(self.t("כשמדליקים התראה רואים אותה מיד למעלה.", "Turn one on and it shows at the top right away."), x + if self.he { -4.0 } else { 4.0 }, y + ROW + 20.0, 12.5, 400, MUTE, at, 440.0);
    }
    fn desk(&mut self, g: &mut Gfx, f: &Facts, pics: &[Option<ID2D1Bitmap1>; 3]) {
        self.title(g, self.t("שולחן העבודה", "Desktop"));
        let y = 76.0;
        self.group(g, y, 1);
        self.toggle(g, y, self.t("שעון גדול מאחורי האייקונים", "Big clock behind the icons"), "", Want::Desk, f.set.desk);
        let y = y + ROW + 14.0;
        // The background of ours: as it is now, and the way to all the others.
        let (one, h) = ((self.r - self.l - 20.0) / 3.0, PICTURE + 30.0);
        let (w, on) = (one * 2.0 + 10.0, f.set.desk && f.set.pic != Pic::Own);
        let (x, want) = (self.x(0.0, w), if on { Want::Scenes } else { Want::Pic(Pic::Scene(f.set.last)) });
        g.tile(x, y, w, h, 18.0, white(if self.hover == Some(want) { 0.10 } else { 0.055 }));
        let (pw, ph) = (160.0, 90.0);
        let px = if self.he { x + w - 13.0 - pw } else { x + 13.0 };
        if let Some(p) = &pics[1] { g.photo(p, px, y + 13.0, pw, ph, 12.0) }
        self.hits.push((want, [x, y, w, h]));
        let room = w - pw - 13.0 - 14.0 - 13.0;
        let bx = if self.he { x + 13.0 } else { x + w - 13.0 - room };
        let (tx, at) = if self.he { (bx + room, At::Right) } else { (bx, At::Left) };
        if let Some(s) = noon::scene::scene(f.set.last) { g.text(self.t(s.he, s.en), tx, y + 25.0, 14.5, 600, INK, at, room); }
        g.text(self.t("26 רקעים לבחירה", "26 to choose from"), tx, y + 45.0, 12.5, 400, MUTE, at, room);
        let over = self.hover == Some(Want::Scenes);
        g.bar(bx, y + h - 13.0 - 36.0, room, 36.0, 14.0, if over { WHITE } else { hex(0xf0f1f4, 1.0) });
        g.text(self.t("בחירה ועריכה", "Choose and edit"), bx + room / 2.0, y + h - 31.0, 13.5, 600, DARK, At::Mid, room);
        self.hits.push((Want::Scenes, [bx, y + h - 51.0, room, 40.0]));
        let v = self.knob(Want::Pic(Pic::Scene("")), on);
        if v > 0.01 { g.frame(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 17.0, 2.0, fade(SUN, v)) }
        self.choice(g, 2, y, self.t("הרקע שלי", "My wallpaper"), Want::Pic(Pic::Own), f.set.desk && f.set.pic == Pic::Own, |g, x, y, w, h| match &pics[2] { Some(p) => g.photo(p, x, y, w, h, 13.0), None => { g.tile(x, y, w, h, 13.0, hex(0x232732, 1.0)); g.icon("image", x + w / 2.0 - 11.0, y + h / 2.0 - 11.0, 22.0, white(0.4), false) } });
        let y = y + PICTURE + 30.0 + 14.0;
        self.group(g, y, 2);
        self.words(g, y, self.t("עריכה חופשית על כל המסך", "Edit freely on the whole screen"), self.t("שעון, תאריך וטקסט משלך. גם Ctrl+Alt+E", "Clock, date and your own text. Also Ctrl+Alt+E"), 300.0);
        self.button(g, y, self.t("עריכה", "Edit"), Want::Edit, false);
        self.toggle(g, y + ROW, self.t("התמונה זזה עם העכבר", "The picture follows the mouse"), self.t("תחושת עומק חזקה יותר, צורך יותר זיכרון", "A stronger sense of depth, uses more memory"), Want::Motion, f.set.motion);
        if f.set.pic == Pic::Own { let (x, at) = self.start(); g.text(self.t("ברקע שלך השעון עוד לא מסתתר מאחורי התמונה.", "On your own wallpaper the clock does not hide behind things yet."), x + if self.he { -4.0 } else { 4.0 }, y + 2.0 * ROW + 20.0, 12.5, 400, MUTE, at, 440.0); }
    }
    fn game(&mut self, g: &mut Gfx, f: &Facts) {
        self.title(g, self.t("מצב משחק", "Game mode"));
        let small = |s: &Self, g: &Gfx, y: f32, w: &str| { let (x, at) = s.start(); g.text(w, x + if s.he { -4.0 } else { 4.0 }, y, 12.5, 400, MUTE, at, 450.0); };
        let y = 76.0;
        self.group(g, y, 2);
        self.words(g, y, self.t("סוגר הכול ומפנה זיכרון", "Closes everything and frees memory"), self.t("נשאר רק סמל אפור ליד השעון של Windows. גם Ctrl+Alt+G", "Only a grey icon near the clock stays. Also Ctrl+Alt+G"), 330.0);
        self.button(g, y, self.t("הפעל", "Turn on"), Want::Game, true);
        self.toggle(g, y + ROW, self.t("לבד, כשמשחק נפתח", "By itself, when a game opens"), self.t("וחוזר לבד כשהמשחק נסגר", "And back by itself when the game closes"), Want::Games, f.set.game);
        let y = y + 2.0 * ROW + 16.0;
        if let Some((name, game)) = &f.games.last {
            self.group(g, y, 1);
            self.toggle(g, y, name, self.t("התוכנה האחרונה שמילאה את המסך. דולק: זה משחק", "The last program that filled the screen. On: it is a game"), Want::Said(!game), *game);
            small(self, g, y + ROW + 20.0, self.t("הזיהוי טעה? שנה כאן, והוא יזכור.", "Guessed wrong? Change it here and it is remembered."));
        } else {
            small(self, g, y + 8.0, self.t("אחרי שתפתח משחק במסך מלא הוא יופיע כאן, ותוכל לתקן אם הזיהוי טעה.", "Open a game in full screen and it shows here, so you can correct a wrong guess."));
        }
        if let Some(b) = f.games.took {
            let y = y + ROW + 48.0;
            self.group(g, y, 1);
            self.words(g, y, self.t("זיכרון במצב משחק", "Memory in game mode"), self.t("נמדד בפעם האחרונה", "Measured the last time"), 300.0);
            g.text(&mb(b), self.end(18.0, 0.0), y + ROW / 2.0, 16.0, 700, INK, if self.he { At::Left } else { At::Right }, 140.0);
        }
    }
    fn about(&mut self, g: &mut Gfx, f: &Facts) {
        self.title(g, self.t("אודות", "About"));
        let y = 76.0;
        let value = |s: &Self, g: &Gfx, y: f32, v: &str| { let x = s.end(18.0, 0.0); g.text(v, x, y + ROW / 2.0, 16.0, 700, INK, if s.he { At::Left } else { At::Right }, 140.0); };
        self.group(g, y, 3);
        self.words(g, y, self.t("זיכרון במנוחה", "Memory at rest"), self.t("כשהאי מוסתר וההגדרות סגורות", "While the island hides and this window is closed"), 300.0);
        value(self, g, y, &f.rest.map_or(self.t("עוד לא נמדד", "Not measured yet").to_string(), mb));
        self.words(g, y + ROW, self.t("זיכרון עכשיו", "Memory now"), self.t("עם החלון הזה פתוח", "With this window open"), 300.0);
        value(self, g, y + ROW, &mb(f.now));
        self.toggle(g, y + 2.0 * ROW, self.t("ציור בכרטיס המסך", "Draw with the graphics card"), self.t("רק אם התנועה לא חלקה. מוסיף הרבה זיכרון", "Only if motion is not smooth. Takes much more memory"), Want::Card, f.set.card);
        let y = y + 3.0 * ROW + 16.0;
        self.group(g, y, if f.startup.is_some() { 3 } else { 2 });
        self.words(g, y, self.t("דוח בדיקה", "Test report"), self.t("עובדות טכניות בלבד, בלי פרטים אישיים", "Technical facts only, nothing personal"), 300.0);
        self.button(g, y, self.t("פתח", "Open"), Want::Report, false);
        self.words(g, y + ROW, self.t("סגירת Noon", "Quit Noon"), self.t("יחזור בהפעלה הבאה של Windows", "Comes back with the next start of Windows"), 300.0);
        self.button(g, y + ROW, self.t("סגור", "Quit"), Want::Quit, false);
        if f.startup.is_some() {
            self.words(g, y + 2.0 * ROW, self.t("הסרה מהמחשב", "Remove from this computer"), "", 300.0);
            self.button(g, y + 2.0 * ROW, self.t("הסר", "Remove"), Want::Remove, false);
        }
    }
}
const ROW: f32 = 56.0;
const PAGES: usize = 6;
const PICTURE: f32 = 86.0;
fn mb(b: usize) -> String { let v = b as f32 / 1048576.0; if v < 10.0 { format!("{v:.1} MB") } else { format!("{v:.0} MB") } }

/// Draws every page to a picture file, for looking at the design without a screen.
pub fn shots(dir: &str, s: f32) -> Result<()> {
    let mut g = Gfx::new(Device::new(Need::Ui)?, true)?;
    let (w, h) = (((W + 2.0 * M) * s) as u32, ((H + 2.0 * M) * s) as u32);
    let out = g.target(w, h)?;
    let word = g.bitmap(&g.dev.pics.decode(include_bytes!("../assets/word.png"), 400)?)?;
    let pics = ["dawn", "dune"].map(|id| g.dev.pics.decode(picture::small(id), 320).and_then(|p| g.bitmap(&p)).ok());
    let pics = [pics[0].clone(), pics[1].clone(), None];
    for he in [true, false] {
        for page in 0..PAGES {
            let set = Settings { rtl: he, pic: Pic::Scene("dune"), last: "dune", ..Default::default() };
            let f = Facts { set, startup: Some(true), updates: true, ready: None, rest: Some(9_437_184), games: noon::games::Notes { last: Some(("hades2".into(), true)), took: Some(1_300_000), ..Default::default() }, now: 52 << 20 };
            g.rtl = he;
            let mut p = Pen { he, l: 0.0, r: 0.0, hover: None, down: None, hits: vec![], knobs: vec![], k: 1.0, busy: false, first: true };
            unsafe {
                g.dc.SetTarget(&out);
                g.dc.BeginDraw();
                g.dc.Clear(Some(&windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F { r: 0.62, g: 0.70, b: 0.82, a: 1.0 }));
                g.set(shift(M, M) * scale_at(s, 0.0, 0.0));
                sheet(&mut g, W, H, 34.0, (if he { W - 150.0 } else { 150.0 }, 130.0));
                p.side(&mut g, page, page as f32, &word, &f);
                (p.l, p.r) = if he { (26.0, W - SIDE - 18.0) } else { (SIDE + 18.0, W - 26.0) };
                match page { 0 => p.general(&mut g, &f), 1 => p.island(&mut g, &f, &pics), 2 => p.alerts(&mut g, &f), 3 => p.desk(&mut g, &f, &pics), 4 => p.game(&mut g, &f), _ => p.about(&mut g, &f) }
                g.dc.EndDraw(None, None)?;
            }
            crate::shot::save(&g, &out, w, h, &format!("{dir}/set-{}-{page}.bmp", if he { "he" } else { "en" }))?;
        }
    }
    Ok(())
}
