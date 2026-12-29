//! The settings window: the names of the pages at the side and the open one beside them, in the look of the notch or as large as the screen. It exists only while it is open.
use crate::app::Settings;
use crate::easel;
use crate::desk::{Pic, wallpaper};
use crate::picture;
use crate::sets::Told;
use crate::stage::{self, Stage};
use crate::gfx::*;
use crate::win::{self, Canvas};
use std::cell::RefCell;
use std::time::Instant;
use noon::field::{Field, Go};
use noon::model::{self, Page, TILES, Tile, Tuck};
use noon::motion::{SOFT, progress, lerp};
use noon::preset::Why;
use noon::release::VERSION;
use noon::scene;
use noon::shape;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{ClientToScreen, MONITOR_DEFAULTTONEAREST, MonitorFromRect, ScreenToClient};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, PCWSTR, Result, w};

#[derive(Clone, Copy)]
enum In { Move(f32, f32), Leave, Down(f32, f32), Up(u32), Wheel(f32), Key(u16), Type(u16), Close, Paint, /// Its size, and whether it is as large as the screen; it was put away.
    Size(u32, u32, bool), Low }
/// What the window has to know about its picture, in pixels: where something can be pressed, how high the strip is by which it is held, and where the button is that makes it large. `least`: how small it may get. `plain`: Windows draws no edge of its own around it.
#[derive(Default)]
struct Lay { hits: Vec<[f32; 4]>, strip: f32, large: [f32; 4], least: (i32, i32), plain: bool }
thread_local! { static IN: RefCell<Vec<In>> = const { RefCell::new(Vec::new()) }; static LAY: RefCell<Lay> = RefCell::new(Lay::default()) }
fn inside(b: &[f32; 4], x: f32, y: f32) -> bool { x >= b[0] && x < b[0] + b[2] && y >= b[1] && y < b[1] + b[3] }
const HELD: usize = 9;
/// The mouse left what is an edge to Windows, or what is not. That may be told only after it is on a button on the other side already.
fn gone(h: HWND) -> In {
    let mut p = POINT::default();
    unsafe {
        if GetCursorPos(&mut p).is_err() || WindowFromPoint(p) != h { return In::Leave }
        let _ = ScreenToClient(h, &mut p);
    }
    let (x, y) = (p.x as f32, p.y as f32);
    if LAY.with(|l| { let l = l.borrow(); inside(&l.large, x, y) || l.hits.iter().any(|b| inside(b, x, y)) }) { In::Move(x, y) } else { In::Leave }
}
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let note = |i| IN.with(|v| v.borrow_mut().push(i));
    let (x, y) = ((lp.0 & 0xffff) as i16 as f32, ((lp.0 >> 16) & 0xffff) as i16 as f32);
    match m {
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 1 };
            unsafe { let _ = TrackMouseEvent(&mut t); }
            note(In::Move(x, y))
        }
        windows::Win32::UI::Controls::WM_MOUSELEAVE => note(gone(h)),
        WM_LBUTTONDOWN => note(In::Down(x, y)),
        WM_LBUTTONUP => note(In::Up(unsafe { GetMessageTime() } as u32)),
        WM_MOUSEWHEEL => note(In::Wheel((wp.0 >> 16) as i16 as f32 / 120.0)),
        WM_KEYDOWN => note(In::Key(wp.0 as u16)),
        WM_CHAR => note(In::Type(wp.0 as u16)),
        WM_CLOSE => note(In::Close),
        WM_SETFOCUS | WM_KILLFOCUS | WM_DISPLAYCHANGE => note(In::Paint),
        _ => return unsafe { edge(h, m, wp, lp) },
    }
    LRESULT(0)
}
/// What makes it a window like all others: its top holds it, its edges change its size, and Windows knows its button for large.
unsafe fn edge(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let note = |i| IN.with(|v| v.borrow_mut().push(i));
    let plain = LAY.with(|l| l.borrow().plain);
    // Where the mouse is, in the picture.
    let here = || { let mut p = POINT { x: (lp.0 & 0xffff) as i16 as i32, y: ((lp.0 >> 16) & 0xffff) as i16 as i32 }; unsafe { let _ = ScreenToClient(h, &mut p); } (p.x as f32, p.y as f32) };
    unsafe {
        let usual = || DefWindowProcW(h, m, wp, lp);
        let large = wp.0 as u32 == HTMAXBUTTON;
        match m {
            // The picture goes up to the very top. The thin edges at the sides and below stay with Windows.
            WM_NCCALCSIZE => {
                // Both ways to ask begin with the same box.
                let now = lp.0 as *mut RECT;
                let was = *now;
                if !plain { usual(); }
                let now = &mut *now;
                if IsZoomed(h).as_bool() { *now = win::room_on(MonitorFromRect(&was, MONITOR_DEFAULTTONEAREST)) } else { now.top = was.top }
                LRESULT(0)
            }
            WM_GETMINMAXINFO => {
                let p = lp.0 as *mut MINMAXINFO;
                let least = LAY.with(|l| l.borrow().least);
                (*p).ptMinTrackSize = POINT { x: least.0, y: least.1 };
                // Without an edge there is nothing that may stick out over the screen.
                if plain { let (r, at) = (win::room(h), win::home(h)); (*p).ptMaxPosition = POINT { x: r.left - at.x, y: r.top - at.y }; (*p).ptMaxSize = POINT { x: r.right - r.left, y: r.bottom - r.top } }
                LRESULT(0)
            }
            WM_NCHITTEST => {
                let r = if plain { LRESULT(HTCLIENT as isize) } else { usual() };
                if r.0 != HTCLIENT as isize { return r }
                let ((x, y), mut c) = (here(), RECT::default());
                let _ = GetClientRect(h, &mut c);
                let (w, tall, zoomed) = (c.right as f32, c.bottom as f32, IsZoomed(h).as_bool());
                let line = (GetSystemMetricsForDpi(SM_CYSIZEFRAME, GetDpiForWindow(h)) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, GetDpiForWindow(h))) as f32;
                if !zoomed {
                    let (l, r) = (x < line * 2.0, x >= w - line * 2.0);
                    if y < line { return LRESULT(if l { HTTOPLEFT } else if r { HTTOPRIGHT } else { HTTOP } as isize) }
                    if plain && y >= tall - line { return LRESULT(if l { HTBOTTOMLEFT } else if r { HTBOTTOMRIGHT } else { HTBOTTOM } as isize) }
                    if plain && (x < line || x >= w - line) { return LRESULT(if x < line { HTLEFT } else { HTRIGHT } as isize) }
                }
                LAY.with(|l| {
                    let l = l.borrow();
                    LRESULT(if inside(&l.large, x, y) { HTMAXBUTTON } else if l.hits.iter().any(|b| inside(b, x, y)) { HTCLIENT } else if y < l.strip || !zoomed { HTCAPTION } else { HTCLIENT } as isize)
                })
            }
            // Windows shows its ways to lay out windows over the button for large. So it is an edge to Windows, and to us a button like the others.
            WM_NCMOUSEMOVE if large => {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 1 };
                let _ = TrackMouseEvent(&mut t);
                let (x, y) = here();
                note(In::Move(x, y));
                LRESULT(0)
            }
            // It asks where that button is, to put them below it and not over the other buttons.
            WM_GETTITLEBARINFOEX if !plain => {
                let r = usual();
                let p = lp.0 as *mut TITLEBARINFOEX;
                if !p.is_null() {
                    let mut at = POINT::default();
                    let _ = ClientToScreen(h, &mut at);
                    LAY.with(|l| {
                        let [x, y, w, tall] = l.borrow().large.map(|v| v.round() as i32);
                        (*p).rgrect[3] = RECT { left: at.x + x, top: at.y + y, right: at.x + x + w, bottom: at.y + y + tall };
                        (*p).rgstate[3] = 0;
                        (*p).rcTitleBar.bottom = at.y + l.borrow().strip as i32;
                    });
                }
                r
            }
            WM_NCMOUSELEAVE => { note(gone(h)); usual() }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if large => { let (x, y) = here(); note(In::Down(x, y)); LRESULT(0) }
            WM_NCLBUTTONUP if large => { note(In::Up(GetMessageTime() as u32)); LRESULT(0) }
            // A press where there is nothing: what was being written ends.
            WM_NCLBUTTONDOWN => { let (x, y) = here(); note(In::Down(x, y)); usual() }
            // Large by its top only, not by any empty place.
            WM_NCLBUTTONDBLCLK if wp.0 as u32 == HTCAPTION && here().1 >= LAY.with(|l| l.borrow().strip) => LRESULT(0),
            WM_ENTERSIZEMOVE | WM_ENTERMENULOOP => { SetTimer(Some(h), HELD, 15, None); usual() }
            WM_EXITSIZEMOVE | WM_EXITMENULOOP => { let _ = KillTimer(Some(h), HELD); usual() }
            WM_TIMER if wp.0 == HELD => { win::live(); LRESULT(0) }
            WM_SIZE => {
                if wp.0 as u32 == SIZE_MINIMIZED { note(In::Low) } else { note(In::Size((lp.0 & 0xffff) as u32, ((lp.0 >> 16) & 0xffff) as u32, wp.0 as u32 == SIZE_MAXIMIZED)) }
                win::live();
                LRESULT(0)
            }
            // Another screen, where things are larger or smaller.
            WM_DPICHANGED => { let r = *(lp.0 as *const RECT); let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); LRESULT(0) }
            WM_ERASEBKGND => LRESULT(1),
            _ => usual(),
        }
    }
}

/// What the user asked for by a press.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Want { Wall, Cell(u8), Tidy, Hue(u8), HueClock, Page(usize), Lang(bool), Startup, Auto, Check, Update, Install, Tuck(Tuck), Pill(bool), Click(bool), Volume, Keys, Caps, Num, Power, Song, Stay(u8), Game, Games, Said(bool), Shots, ShotKey, ShotFile, Shapes, ShotNow, Desk, Pic(Pic), Edit(Pic), Fresh, Motion,
    /// Backgrounds that change by themselves: at all, a longer or a shorter time, only those of the user's list, the next one now; whether one of them takes part, and all that are seen or none.
    Cycle, Sooner(bool), Only, Next, Tick(Pic), Ticks,
    /// The user's own list instead of all backgrounds; one into it, and one off it.
    Mine(bool), Keep(Pic), Unkeep(Pic),
    Card, Report, Remove, Quit, /// The buttons of the window; and whether it is as large as the screen from now on.
    Large, Least, Close, Wide(bool), Size(u8),
    /// Messages: at all, only who wrote, only here, from one program, and the page of Windows that allows it. Then the other new ones.
    Toasts, Veil, Hush, Writer(u16), Allow, Blue, Light, Mic, Uses, Bars(u8), Tape(bool), Many, Alone, Wheel(u8, u8),
    /// Files at hand, and as a list; what was copied, whether it stays, away with it; the sound of each program.
    Shelf, List(bool), Peek, Turn, Phone, Clips, ClipsStay, ClipsClear, Mixer,
    /// The calendar, by the week or not, a word before a meeting, a link to add as it was copied, one to take away, and the page where such a link is found.
    Cal, Week(bool), Meet, Paste, Part(u8), Site(u8),
    /// Things to do, their shortcut, reminders; the weather, a word before rain; the name of a city, looking for it, and one of those found.
    Todo, TodoKey, Mind, Sky, Wet, Heb, Rests, Eve, City,
    /// Screen time, after how long to say something about a rest, the load of the computer, and away with what was counted.
    Screen, Breaks(u8), Gauge, Forget,
    /// Cups of water, how many a day, a word about them; expenses, a file of them, and away with them.
    Water, Goal(u8), Drink, Money, Table, Empty, Search, Place(u8),
    /// The pages of the island by their number: one that is held, put somewhere else, shown or hidden. What the first one shows, and beginning there.
    Lift(u8), Put(u8, u8), Eye(u8), Tile(u8), Home,
    /// On the picture of the island: a sign of a page, a tile that becomes another one; another picture, by its number or beside this one; the island itself.
    Sign(u8), Swap(u8), Look(u8), Step(i8), Touch,
    /// The search, and one of the things it looks for.
    Find, Seek(u8),
    /// A colour from the screen.
    HueKey,
    /// Notes, and the shortcut for a new one.
    Notes, NoteKey,
    /// The teleprompter, its shortcut, and that it is not seen when the screen is shared.
    Prompt, PromptKey, Unseen,
    /// The clock on the whole screen while nobody is here: at all, after how long, how it looks, whether it wanders, and to see it now.
    /// Where the island is, when there are several screens; and which one the desktop's page is about.
    Screens(u8), On(u32), /// The background of that screen on all of them.
    Every, Wait, WaitAfter(u8), WaitLook(u8), WaitMoves, WaitNow,
    /// Presets: one of them, a new one, writing its name and the name as it was written, away with it; saving what was changed or going back; what was put aside back again, or not needed. The desktop with them, the shortcut.
    Preset(u16), PresetNew, Rename(u16), Named(u16), Bin(u16), PresetSave, PresetBack, Restore, Forgo, PresetDesk, PresetKey,
    /// The code of the chosen one, the line for a code from elsewhere, and taking that in.
    CodeCopy, CodeLine, CodeAdd }
/// One of the presets, as much as is shown of it.
#[derive(Clone, PartialEq, Debug)]
pub struct Card { pub id: u16, pub name: String, pub pill: bool, pub tuck: Tuck, pub pages: Vec<Page>, pub scene: String }
/// All of them; whether something was changed since one was chosen, what was put aside, the code of the chosen one and whether its picture stays behind; and what to say about the last press. `here`, `desk`, `on`: what the pictures and the code were made for.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Sets { pub all: Vec<Card>, pub changed: bool, pub aside: Option<(Why, String)>, pub code: String, pub alone: bool, pub told: Told, pub about: String, pub here: &'static str, pub desk: bool, pub on: u16 }
/// The user's own list, and what changes by itself: which take part, whether that list is what is seen, when the next one comes and how many there are of them; one that is being put into the list, one that is in it since a moment ago, and one whose next press takes it off.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Ring { pub cycle: noon::cycle::Cycle, pub mine: bool, pub next: String, pub many: usize, pub busy: Option<&'static str>, pub new: Option<&'static str>, pub asks: Option<&'static str> }
/// What the pages show. Asked for anew before every drawing.
#[derive(Clone, PartialEq)]
pub struct Facts { pub sets: Sets, pub cells: [bool; 8], /// The wallpaper of Windows with the clock in it, while that is what is wanted.
    pub deep: Option<&'static scene::Scene>,
    /// The screens, when there is more than one, by number and name; which of them the desktop's page is about, what is on it, and whether something is on its way to another one.
    pub screens: Vec<(u32, String, String)>, pub aimed: u32, pub there: Option<Pic>, pub coming: bool, /// All of them show the same.
    pub every: bool, pub ring: Ring,
    pub set: Settings, pub startup: Option<bool>, pub updates: bool, pub ready: Option<String>, pub rest: Option<usize>, pub games: noon::games::Notes, pub now: usize,
    /// Whether the chosen background is on the desktop (0), on its way there (1), or could not be fetched (2).
    pub soon: u8,
    /// Whether the shortcut for screenshots is ours and not another program's.
    pub free: bool, pub mic_free: bool, pub clips_free: bool, pub task_free: bool, pub keys_free: [bool; 4],
    /// The calendars: name, colour, when it was read, whether it could not be; and why a link was of no use. The city of the weather, whether its forecast could not be read, the cities found, and whether they are being looked for.
    pub cals: Vec<(String, u32, i64, bool)>, pub why: Option<&'static str>, pub place: Option<String>, pub dim: bool, pub places: Option<Vec<(String, String)>>, pub searching: bool,
    /// Whether Windows lets us hear messages (1 yes, 2 no), and the programs that send them: name, and whether they show.
    pub access: u8, pub writers: Vec<(String, bool)>,
    /// Whether there is anything of the screen time kept.
    pub counted: bool,
    /// Whether any expenses are written down, whether the next click deletes them, and whether they were just put in a file.
    pub spent: bool, pub sure: bool, pub saved: bool }

const W: f32 = 730.0;
const H: f32 = 656.0;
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

/// Asks something in the middle of a window this large, `v` of the way in. `hover` and `down`: the button under the mouse and the one that is pressed.
/// Returns where the buttons are.
pub fn question(g: &Gfx, he: bool, (w, h): (f32, f32), v: f32, title: &str, more: &str, names: &[&str], hover: Option<usize>, down: Option<usize>) -> Vec<[f32; 4]> {
    // As wide as its words need.
    let cw = (g.width(title, 19.0, 700).max(g.width(more, 13.5, 400)) + 44.0).max(names.iter().map(|n| g.width(n, 13.5, 600) + 30.0).fold(0.0, f32::max) * names.len() as f32 + 34.0 + 10.0 * names.len() as f32).clamp(416.0, (w - 40.0).max(416.0));
    let ch = 178.0;
    let (x, y) = ((w - cw) / 2.0, (h - ch) / 2.0 + 10.0 * (1.0 - v));
    for i in 0..9 { let grow = 3.0 + 3.0 * i as f32; g.tile(x - grow, y - grow + 8.0, cw + 2.0 * grow, ch + 2.0 * grow, 28.0 + grow, [0.0, 0.0, 0.0, 0.035 * v]) }
    g.tile(x, y, cw, ch, 28.0, fade(hex(0x1b1e26, 1.0), v));
    g.frame(x + 0.5, y + 0.5, cw - 1.0, ch - 1.0, 27.0, 1.0, white(0.12 * v));
    g.text(title, x + cw / 2.0, y + 44.0, 19.0, 700, fade(INK, v), At::Mid, cw - 40.0);
    g.text(more, x + cw / 2.0, y + 74.0, 13.5, 400, fade(MUTE, v), At::Mid, cw - 40.0);
    let n = names.len() as f32;
    let one = (cw - 44.0 - 10.0 * (n - 1.0)) / n;
    let at: Vec<_> = (0..names.len()).map(|i| { let a = 22.0 + i as f32 * (one + 10.0); [if he { x + cw - a - one } else { x + a }, y + ch - 62.0, one, 42.0] }).collect();
    for (i, (n, [x, y, w, h])) in names.iter().zip(at.iter().copied()).enumerate() {
        let over = hover == Some(i);
        let d = if over && down == Some(i) { 1.0 } else { 0.0 };
        g.bar(x + d, y + d, w - 2.0 * d, h - 2.0 * d, 15.0, if i == 0 { fade(if over { hex(0xffb088, 1.0) } else { SUN }, v) } else { white(v * if over { 0.19 } else { 0.11 }) });
        g.text(n, x + w / 2.0, y + h / 2.0, 13.5, 600, fade(if i == 0 { DARK } else { INK }, v), At::Mid, w);
    }
    at
}

/// The body of a window as large as the screen.
pub fn full(g: &mut Gfx, w: f32, h: f32, light: f32) {
    g.bar(0.0, 0.0, w, h, 0.0, BODY);
    g.clip(0.0, 0.0, w, 240.0, |g| g.glow(light, -30.0, 420.0, 230.0, fade(SUN, 0.24)));
}

pub struct Prefs {
    c: Canvas, g: Gfx, s: f32, page: usize, turned: f64, tab: f32, t0: Instant, last: f64, hits: Vec<(Want, [f32; 4])>, hover: Option<Want>, down: Option<Want>, at: (f32, f32), knobs: Vec<(Want, f32)>, word: Option<ID2D1Bitmap1>, dawn: Option<ID2D1Bitmap1>, own: String, busy: bool, dirty: bool, shown: Option<Facts>,
    /// As large as the screen; the window in units, every page's height, how far it is moved, and all backgrounds, small. `seek`: the chosen one has to come into sight.
    big: bool, wide: bool, low: bool, w: f32, h: f32, tall: [f32; PAGES], scroll: f32, goal: f32, all: Vec<Small>, smalls: Option<picture::Smalls>, going: Option<Want>, list: Vec<&'static scene::Scene>, tile: f32, begun: f64, seek: bool,
    /// The city that is being written, and whether it is; where a page of the island was taken, and that it moves now.
    city: Field, typing: bool, /// The name of a preset or a code that is being written, which of them, and how it was when it was done.
    line: Field, into: Option<Want>, said: String, held: Option<(f32, f32)>, lifted: bool, pace: Option<Pace>, touched: Option<f64>,
    /// The picture of the island above the page, which of the page's pictures it is, and how much it and its line take.
    stage: Stage, nth: usize, extra: f32,
    /// How much of the parts of the island is seen in the list.
    fold: f32,
}
/// How long after a press its result is seen, and the longest time that nothing moved then, in milliseconds.
struct Pace { what: Want, at: u32, first: u32, skip: bool, last: Instant, worst: u32 }
/// The slowest presses since the start, for the report: what, until it was seen, and the longest standstill after that.
pub static SLOW: std::sync::Mutex<Vec<(String, u32, u32)>> = std::sync::Mutex::new(vec![]);
/// Notes one that was slow; a check on a real Windows hears of all of them.
pub fn slow(what: String, first: u32, worst: u32) {
    if std::env::var_os("NOON_TIMES").is_some() { crate::app::log(&format!("press: {what}, seen after {first} ms, then still for {worst} ms at most")) }
    if first.max(worst) < 90 { return }
    let mut s = SLOW.lock().unwrap();
    s.push((what, first, worst));
    s.sort_by_key(|s| std::cmp::Reverse(s.1.max(s.2)));
    s.truncate(8);
}

impl Facts {
    /// Where the backgrounds begin.
    fn shelf(&self) -> f32 { self.tabs() + 45.0 }
    /// Where one chooses between all of them and the user's list.
    fn tabs(&self) -> f32 { self.ways() + if self.set.cycle { 2.0 * ROW + 14.0 } else { 0.0 } }
    /// Where it says how they change by themselves.
    fn ways(&self) -> f32 { 114.0 + if self.screens.len() > 1 { 42.0 } else { 0.0 } }
    /// Whether those that are seen can take part.
    fn ticks(&self) -> bool { self.set.cycle && (self.ring.mine || !self.set.only) }
}
impl Prefs {
    /// Size of a unit in a window this large, in pixels, and whether there is room for the large way to show things.
    fn unit(w: u32, h: u32, dpi: f32, zoomed: bool) -> (f32, bool) {
        let (w, h) = (w as f32, h as f32);
        let big = zoomed || w >= 1240.0 * dpi && h >= 700.0 * dpi;
        (if big { dpi.max(h / 900.0).min(w / 1240.0) } else { dpi.min(h / H).min(w / W) }.max(0.4), big)
    }
    pub fn open(he: bool, plain: bool, big: bool, page: usize) -> Result<Self> {
        unsafe {
            let g = Gfx::new(Device::new(Need::Ui)?, he)?;
            // In the middle of the main screen. As large as the screen it gets once it is seen, so that Windows knows where to go back to.
            let (dpi, sw, sh) = (GetDpiForSystem() as f32 / 96.0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let s = dpi.min(sh as f32 / (H + 80.0)).min(sw as f32 / (W + 20.0));
            let (w, h) = ((W * s) as i32, (H * s) as i32);
            let inst = HINSTANCE(GetModuleHandleW(None)?.0);
            let icon = LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default();
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: icon, lpszClassName: w!("NoonSettings"), ..Default::default() });
            let c = Canvas::new(&g, w as u32, h as u32, plain, |ex| {
                let plain = !ex.contains(WS_EX_NOREDIRECTIONBITMAP);
                // What Windows keeps for itself around the picture.
                let mut r = RECT { right: w, bottom: h, ..Default::default() };
                if !plain { AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, false, WS_EX_APPWINDOW, GetDpiForSystem())?; r.top = 0 }
                let size = (r.right - r.left, r.bottom - r.top);
                LAY.with(|l| *l.borrow_mut() = Lay { least: (size.0 - w + (w as f32 * 0.9) as i32, size.1 - h + (h as f32 * 0.72) as i32), plain, ..Default::default() });
                let hwnd = CreateWindowExW(if plain { ex } else { WS_EX_NOREDIRECTIONBITMAP } | WS_EX_APPWINDOW, w!("NoonSettings"), w!("Noon"), WS_OVERLAPPEDWINDOW, (sw - w) / 2 + r.left, (sh - h) / 2, size.0, size.1, None, None, Some(inst), None)?;
                if !plain {
                    // Dark, with the shadow and the corners that all windows have.
                    let (dark, line) = (windows::core::BOOL(1), COLORREF(0x2e2a28));
                    let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), 4);
                    let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, (&raw const line).cast(), 4);
                }
                let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                Ok(hwnd)
            })?;
            IN.with(|v| v.borrow_mut().clear());
            Ok(Self {
                c, g, s, page, turned: 0.0, tab: page as f32, t0: Instant::now(), last: 0.0, hits: vec![], hover: None, down: None, at: (-1.0, -1.0), knobs: vec![], word: None, dawn: None, own: String::new(), busy: true, dirty: true, shown: None,
                big: false, wide: big, low: false, w: w as f32 / s, h: h as f32 / s, tall: [212.0, 500.0, 314.0, 330.0, 900.0, 760.0, 440.0, 340.0, 420.0, 290.0, 430.0, 450.0, 430.0, 430.0, 400.0, 480.0, 960.0, 420.0, 470.0, 280.0, 400.0], scroll: 0.0, goal: 0.0, all: vec![], smalls: None, going: None, list: vec![], tile: 0.0, begun: 0.0, seek: true, city: Field::default(), typing: false, line: Field::default(), into: None, said: String::new(), held: None, lifted: false, pace: None, touched: Some(0.0), stage: Stage::default(), nth: 0, extra: 0.0, fold: 0.0,
            })
        }
    }
    /// The screen is another one now.
    pub fn again(&mut self) { self.dirty = true }
    /// The small picture of one of them is another one now.
    pub fn fresh(&mut self, id: &str) { for (s, k) in self.list.iter().zip(&mut self.all) { if s.id == id { *k = Small::Away } } self.dirty = true }
    /// The window has another size now.
    fn fit(&mut self, w: u32, h: u32, zoomed: bool) -> Result<()> {
        let (s, big) = Self::unit(w, h, unsafe { GetDpiForWindow(self.c.hwnd) } as f32 / 96.0, zoomed);
        self.c.resize(&self.g, w, h)?;
        if s != self.s { (self.word, self.dawn) = (None, None) }
        // Another way to show things comes softly; the same one only gets wider.
        if big != self.big { (self.begun, self.scroll, self.goal, self.seek) = (self.t0.elapsed().as_secs_f64(), 0.0, 0.0, true) }
        (self.s, self.big, self.w, self.h, self.dirty) = (s, big, w as f32 / s, h as f32 / s, true);
        self.hits.clear();
        Ok(())
    }
    fn sized(&mut self, e: In, out: &mut Vec<Want>) -> Result<()> {
        let In::Size(w, h, zoomed) = e else { self.low = true; return Ok(()) };
        (self.low, self.dirty) = (false, true);
        // The large way to show things goes with the size, but a window as large as the screen always has it.
        if (w, h) != (self.c.w, self.c.h) || zoomed != self.wide { self.fit(w, h, zoomed)? }
        if zoomed != self.wide { self.wide = zoomed; out.push(Want::Wide(zoomed)) }
        Ok(())
    }
    /// What the window itself has to know about where things are.
    fn lay(&self) {
        let px = |b: &[f32; 4]| b.map(|v| v * self.s);
        LAY.with(|l| {
            let mut l = l.borrow_mut();
            l.strip = (UNDER + if self.big { DOWN } else { 0.0 }) * self.s;
            l.large = self.hits.iter().find(|h| h.0 == Want::Large).map_or([0.0; 4], |h| px(&h.1));
            l.hits.clear();
            l.hits.extend(self.hits.iter().map(|h| px(&h.1)));
        })
    }
    /// As large as the screen, or as before.
    fn turn(&self) { unsafe { let _ = ShowWindow(self.c.hwnd, if IsZoomed(self.c.hwnd).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); } }
    /// Where the list of pages and the open one are.
    fn plan(&self, he: bool) -> Plan {
        if !self.big {
            let free = self.w - SIDE - 44.0;
            let one = free.min(if self.page == DESK { 1080.0 } else { 760.0 });
            let l = (free - one) / 2.0 + if he { 26.0 } else { SIDE + 18.0 };
            return Plan { wide: self.wide, w: self.w, h: self.h, rail: SIDE, l, r: l + one, down: 0.0, low: self.h - 14.0 }
        }
        // In the middle of what the list leaves free. Backgrounds take as much of it as they can use.
        let free = self.w - RAIL;
        let one = (free - 96.0).min(if self.page == DESK { 1080.0 } else { 760.0 });
        let l = (free - one) / 2.0 + if he { 0.0 } else { RAIL };
        Plan { wide: self.wide, w: self.w, h: self.h, rail: RAIL, l, r: l + one, down: DOWN, low: self.h }
    }
    fn limit(&self) -> f32 { (self.tall[self.page] + self.extra + 28.0 + if self.big { DOWN + 44.0 - self.h } else { 22.0 - self.h }).max(0.0) }
    pub fn city(&self) -> &str { &self.city.text }
    pub fn page(&self) -> usize { self.page }
    /// What was written last.
    pub fn said(&self) -> &str { &self.said }
    /// The code was taken in.
    pub fn clear(&mut self) { (self.line, self.into, self.dirty) = (Field::default(), None, true) }
    /// A preset waits for its name.
    pub fn rename(&mut self, id: u16) { (self.line, self.into, self.dirty) = (Field::default(), Some(Want::Rename(id)), true) }
    /// The line that is being written in.
    fn pen(&mut self) -> &mut Field { if self.into.is_some() { &mut self.line } else { &mut self.city } }
    /// Shows one of the pages.
    pub fn go(&mut self, page: usize) { if page != self.page { (self.page, self.turned, self.scroll, self.goal, self.typing, self.into) = (page, self.t0.elapsed().as_secs_f64(), 0.0, 0.0, false, None); self.line.clear(); self.nth = 0; self.stage.turn(true) } self.dirty = true }
    pub fn front(&self) { unsafe { let h = self.c.hwnd; let _ = ShowWindow(h, if IsIconic(h).as_bool() { SW_RESTORE } else if self.wide && !IsWindowVisible(h).as_bool() { SW_MAXIMIZE } else { SW_SHOW }); let _ = SetForegroundWindow(h); } }
    fn find(&self, x: f32, y: f32) -> Option<Want> { let (x, y) = (x / self.s, y / self.s); self.hits.iter().rev().find(|h| inside(&h.1, x, y)).map(|h| h.0) }

    /// Takes in what happened and draws if needed. Returns what was pressed, and in how many seconds it wants to be asked again.
    pub fn run(&mut self, f: &Facts) -> Result<(Vec<Want>, f64)> {
        // What was pressed the last time is done, and what is told here now is true.
        self.dirty |= self.going.take().is_some();
        let mut out = vec![];
        if IN.with(|v| !v.borrow().is_empty()) { self.touched = Some(self.t0.elapsed().as_secs_f64()) }
        // Seen for the first time as large as the screen: it is drawn like that before it is there.
        if self.shown.is_none() && self.wide && !self.big { let r = win::room(self.c.hwnd); self.fit((r.right - r.left) as u32, (r.bottom - r.top) as u32, true)?; self.begun = 0.0 }
        while let Some(e) = IN.with(|v| { let mut v = v.borrow_mut(); (!v.is_empty()).then(|| v.remove(0)) }) {
            match e {
                In::Move(x, y) if self.held.is_some() => {
                    let (Some(d @ (Want::Lift(p) | Want::Sign(p))), Some((a, b))) = (self.down, self.held) else { continue };
                    if (x - a).hypot(y - b) > 6.0 * self.s { self.lifted = true }
                    self.at = (x, y);
                    // The others make way as it passes over them.
                    if self.lifted { self.dirty = true; let (x, y) = (x / self.s, y / self.s); let cells: Vec<_> = self.hits.iter().filter(|h| std::mem::discriminant(&h.0) == std::mem::discriminant(&d)).collect(); if let Some(i) = cells.iter().position(|h| x >= h.1[0] && x < h.1[0] + h.1[2] && y >= h.1[1] && y < h.1[1] + h.1[3]) && cells[i].0 != d { out.push(Want::Put(p, i as u8)) } }
                }
                In::Move(x, y) => { self.at = (x, y); let n = self.find(x, y); self.dirty |= n != self.hover; self.hover = n }
                In::Size(..) | In::Low => self.sized(e, &mut out)?,
                In::Leave => { self.at = (-1.0, -1.0); self.dirty |= self.hover.take().is_some() }
                In::Down(x, y) => {
                    self.at = (x, y);
                    self.hover = self.find(x, y);
                    (self.down, self.dirty) = (self.hover, true);
                    if self.typing && !matches!(self.down, Some(Want::City | Want::Search)) { self.typing = false }
                    match self.into {
                        // A press elsewhere is the end of the name.
                        Some(Want::Rename(id)) if !matches!(self.down, Some(Want::Rename(i) | Want::Named(i) | Want::Bin(i)) if i == id) => out.push(Want::Named(id)),
                        Some(Want::CodeLine) if !matches!(self.down, Some(Want::CodeLine | Want::CodeAdd)) => self.into = None,
                        _ => {}
                    }
                    if let Some(Want::Lift(_) | Want::Sign(_)) = self.down { (self.held, self.lifted) = (Some((x, y)), false); unsafe { SetCapture(self.c.hwnd); } }
                }
                In::Up(_) if self.held.take().is_some() => { unsafe { let _ = ReleaseCapture(); }
                    // A sign that was only pressed hides its page or brings it back.
                    if let (Some(Want::Sign(n)), false) = (self.down, self.lifted) { out.push(if model::PAGES[n as usize] == Page::Home { Want::Home } else { Want::Eye(n) }) }
                    (self.down, self.lifted, self.dirty) = (None, false, true); self.hover = self.find(self.at.0, self.at.1) }
                In::Up(at) => { if let Some(d) = self.down.take() && self.hover == Some(d) { out.push(d); self.going = Some(d); self.pace = Some(Pace { what: d, at, first: 0, skip: !matches!(d, Want::Page(_) | Want::City | Want::Rename(_) | Want::CodeLine), last: Instant::now(), worst: 0 }) } self.dirty = true }
                In::Wheel(n) => { self.goal = (self.goal - n * 150.0).clamp(0.0, self.limit()); self.dirty = true }
                In::Type(c) => if self.typing || self.into.is_some() {
                    let most = match self.into { None => 60, Some(Want::CodeLine) => Field::MOST, _ => noon::preset::NAME };
                    let room = most.saturating_sub(self.pen().len());
                    match c { 8 => self.pen().go(Go::Back), 127 => self.pen().go(Go::Word), 22 => if let Some(s) = crate::services::pasted(self.c.hwnd) { let s: String = s.lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(room).collect(); self.pen().put(&s) }, 32.. if room > 0 => if let Some(c) = char::from_u32(c as u32) { self.pen().put(c.encode_utf8(&mut [0; 4])) }, _ => {} }
                    self.dirty = true;
                },
                In::Key(k) if self.into.is_some() && !matches!(VIRTUAL_KEY(k), VK_F11 | VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT) => {
                    let into = self.into;
                    let rtl = self.line.rtl().unwrap_or(f.set.rtl);
                    match VIRTUAL_KEY(k) { VK_ESCAPE => self.into = None, VK_RETURN => out.push(match into { Some(Want::Rename(id)) => Want::Named(id), _ => Want::CodeAdd }), VK_LEFT => self.line.go(if rtl { Go::After } else { Go::Before }), VK_RIGHT => self.line.go(if rtl { Go::Before } else { Go::After }), VK_HOME => self.line.go(Go::Home), VK_END => self.line.go(Go::End), VK_DELETE => self.line.go(Go::Delete), _ => {} }
                    self.dirty = true;
                }
                In::Key(k) if self.typing && !matches!(VIRTUAL_KEY(k), VK_F11 | VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT) => {
                    let rtl = self.city.rtl().unwrap_or(f.set.rtl);
                    match VIRTUAL_KEY(k) { VK_ESCAPE => self.typing = false, VK_RETURN => out.push(Want::Search), VK_LEFT => self.city.go(if rtl { Go::After } else { Go::Before }), VK_RIGHT => self.city.go(if rtl { Go::Before } else { Go::After }), VK_HOME => self.city.go(Go::Home), VK_END => self.city.go(Go::End), VK_DELETE => self.city.go(Go::Delete), _ => {} }
                    self.dirty = true;
                }
                In::Key(k) => match VIRTUAL_KEY(k) {
                    VK_ESCAPE => out.push(Want::Close),
                    VK_F11 => self.turn(),
                    k @ (VK_PRIOR | VK_NEXT) => { let by = self.h * 0.7; self.goal = (self.goal + if k == VK_NEXT { by } else { -by }).clamp(0.0, self.limit()); self.dirty = true }
                    VK_UP | VK_DOWN => { let what = Want::Page((self.page + if VIRTUAL_KEY(k) == VK_DOWN { 1 } else { PAGES - 1 }) % PAGES); out.push(what); self.pace = Some(Pace { what, at: unsafe { windows::Win32::System::SystemInformation::GetTickCount() }, first: 0, skip: false, last: Instant::now(), worst: 0 }) }
                    _ => {}
                },
                In::Close => out.push(Want::Close),
                In::Paint => self.dirty = true,
            }
        }
        out.retain(|w| match w {
            Want::Page(p) => { self.go(*p); false }
            Want::Large => { self.turn(); false }
            // Nothing of it is seen until the window is back, so there is nothing to time.
            Want::Least => { self.pace = None; unsafe { let _ = ShowWindow(self.c.hwnd, SW_MINIMIZE); } false }
            Want::Look(n) => { if self.nth != *n as usize { self.nth = *n as usize; self.stage.turn(false) } self.dirty = true; false }
            Want::Step(d) => { let n = stage::ALERTS.len() as i32; self.nth = (self.nth as i32 + *d as i32).rem_euclid(n) as usize; self.stage.turn(false); self.dirty = true; false }
            Want::Touch => { if f.set.click { self.stage.opens() } self.dirty = true; false }
            Want::City => { (self.typing, self.into, self.dirty) = (true, None, true); false }
            Want::Rename(id) => { if self.into != Some(*w) { self.rename(*id); if let Some(c) = f.sets.all.iter().find(|c| c.id == *id) { self.line.put(&c.name) } } false }
            Want::CodeLine => { if self.into != Some(*w) { if matches!(self.into, Some(Want::Rename(_))) { self.line.clear() } (self.into, self.typing, self.dirty) = (Some(*w), false, true) } false }
            Want::Named(_) => { self.said = std::mem::take(&mut self.line).text; (self.into, self.dirty) = (None, true); true }
            Want::CodeAdd => { self.said = self.line.text.clone(); true }
            Want::Bin(_) => { (self.line, self.into) = (Field::default(), None); true }
            Want::Place(_) => { self.typing = false; self.city.clear(); true }
            _ => true,
        });
        if self.shown.as_ref() != Some(f) { self.dirty = true }
        // What the last press did to the window is seen with this very picture.
        while let Some(e) = IN.with(|v| { let mut v = v.borrow_mut(); let i = v.iter().position(|e| matches!(e, In::Size(..) | In::Low)); i.map(|i| v.remove(i)) }) {
            self.sized(e, &mut out)?
        }
        // Put away: nobody sees it, so nothing is drawn.
        if self.low { self.aside(2.0); return Ok((out, 0.5)) }
        if self.dirty || self.busy {
            self.paint(f)?;
            if let Some(p) = &mut self.pace {
                let since = p.last.elapsed().as_millis() as u32;
                if std::mem::take(&mut p.skip) {} else if p.first == 0 { p.first = unsafe { windows::Win32::System::SystemInformation::GetTickCount() }.wrapping_sub(p.at).max(1) } else { p.worst = p.worst.max(since) }
                p.last = Instant::now();
            }
        }
        // Whatever it started has come to rest.
        if !self.busy && let Some(p) = self.pace.take_if(|p| p.first > 0) { slow(format!("{:?}", p.what), p.first, p.worst) }
        if !self.busy { self.aside(20.0) }
        // What was pressed is done right after this, and then seen at once, not only when it is time to look around again.
        let soon = self.busy || self.going.is_some() || !out.is_empty();
        Ok((out, if soon { 0.0 } else { 0.5 }))
    }
    /// Put away, or not touched for a while: it takes no more than at rest, until somebody comes back to it.
    fn aside(&mut self, after: f64) { if self.touched.is_some_and(|t| self.t0.elapsed().as_secs_f64() > t + after) { self.touched = None; crate::services::trim() } }

    fn paint(&mut self, f: &Facts) -> Result<()> {
        let first = self.shown.is_none();
        self.g.rtl = f.set.rtl;
        if self.word.is_none() { self.word = Some(self.g.bitmap(&self.g.dev.pics.decode(include_bytes!("../assets/word.png"), (96.0 * self.s) as u32 * 2)?)?) }
        if self.page == 2 && self.dawn.is_none() { self.dawn = self.g.dev.pics.decode(&picture::small("dawn"), (220.0 * self.s) as u32).and_then(|p| self.g.bitmap(&p)).ok() }
        let (at, size) = (self.plan(f.set.rtl), self.big.then_some(f.set.sight));
        if self.page == DESK {
            let (cols, tile) = shelf(at.r - at.l, size);
            let (own, list) = (wallpaper(), if f.ring.mine { scene::kept() } else { easel::list(f.deep.unwrap_or(&scene::WINDOWS), false) });
            self.tile = tile;
            // The other list begins at its top.
            if self.shown.as_ref().is_some_and(|s| s.ring.mine != f.ring.mine) { (self.scroll, self.goal, self.seek) = (0.0, 0.0, false) }
            if list != self.list || self.all.len() != list.len() {
                // Those that stay keep their pictures.
                let mut old: Vec<_> = std::mem::take(&mut self.list).into_iter().zip(std::mem::take(&mut self.all)).collect();
                self.all = list.iter().map(|s| old.iter().position(|o| o.0 == *s).map_or(Small::Away, |i| old.swap_remove(i).1)).collect();
                self.list = list;
            }
            if own != self.own { self.own = own; if !f.ring.mine && let Some(first) = self.all.first_mut() { *first = Small::Away } }
            // The chosen one is in the middle when the page opens.
            // Where they take turns, how they do is what is looked for.
            if std::mem::take(&mut self.seek) && !f.set.cycle && let Some(i) = (match f.there.unwrap_or(f.set.pic) { Pic::Own if !f.ring.mine => Some(0), p => self.list.iter().position(|s| Pic::of(s) == p) }) {
                let high = tile * 9.0 / 16.0 + 10.0;
                self.tall[DESK] = f.shelf() + self.all.len().div_ceil(cols) as f32 * high - 38.0;
                // One that is seen without that stays where it is, and so does what stands above it.
                let row = (i / cols) as f32;
                self.goal = if f.shelf() + (row + 1.0) * high < at.low - at.down { 0.0 } else { (f.shelf() + (row + 0.5) * high - (UNDER + at.low - at.down) / 2.0).clamp(0.0, self.limit()) };
                self.scroll = self.goal;
            }
        } else if self.tile > 0.0 { (self.tile, self.all, self.seek, self.smalls) = (0.0, vec![], true, None) }
        let looks = stage::looks(self.page, f, self.nth);
        let nth = if self.page == 7 { 0 } else { self.nth.min(looks.len().saturating_sub(1)) };
        let high = if looks.is_empty() { 0.0 } else { stage::high(self.page, at.r - at.l, self.big, &looks) };
        self.extra = if looks.is_empty() { 0.0 } else { high + stage::UNDER };
        let t = self.t0.elapsed().as_secs_f64();
        let dt = (t - self.last).min(0.05) as f32;
        self.last = t;
        self.busy = t - self.begun < 0.5 || t - self.turned < 0.35;
        let k = 1.0 - (-dt / 0.055).exp();
        let goal = self.page as f32;
        self.tab += (goal - self.tab) * k;
        if (goal - self.tab).abs() < 0.004 { self.tab = goal } else { self.busy = true }
        let goal = Rail::open(self.page);
        self.fold += (goal - self.fold) * if first { 1.0 } else { 1.0 - (-dt / 0.065).exp() };
        if (goal - self.fold).abs() < 0.004 { self.fold = goal } else { self.busy = true }
        self.goal = self.goal.min(self.limit());
        self.scroll += (self.goal - self.scroll) * (1.0 - (-dt / 0.060).exp());
        if (self.goal - self.scroll).abs() < 0.4 { self.scroll = self.goal } else { self.busy = true }
        // Small pictures are in memory only while they are in sight, or one row from it.
        if self.page == DESK {
            let (cols, tile) = shelf(at.r - at.l, size);
            let (high, end, wide) = (tile * 9.0 / 16.0 + 10.0, at.low - at.down, tile * self.s);
            // They are read aside. Until one is there its place is seen, and everything can be pressed.
            let from = self.smalls.get_or_insert_with(picture::Smalls::new);
            for (id, p) in from.got() {
                let Some(i) = self.list.iter().position(|s| s.id == id) else { continue };
                let v = if let Small::Here(_, _, v) = self.all[i] { v } else { 0.0 };
                self.all[i] = match p.and_then(|p| Some((self.g.bitmap(&p).ok()?, p.w))) { Some((b, _)) => Small::Here(b, wide, v), None => Small::Bad };
            }
            for (i, (b, s)) in self.all.iter_mut().zip(&self.list).enumerate() {
                let y = f.shelf() + (i / cols) as f32 * high - self.scroll;
                if let Small::Here(_, _, v) = b { *v += (1.0 - *v) * k; if *v > 0.99 { *v = 1.0 } else { self.busy = true } }
                if s.id == scene::NEW.id { continue }
                if y + high < UNDER - high || y > end + high { *b = Small::Away }
                else if y + high > UNDER && y < end {
                    match b { Small::Away => { from.ask(s, wide); *b = Small::Soon } Small::Here(_, of, _) if wide > *of * 1.15 => { from.ask(s, wide); *of = wide } _ => {} }
                }
            }
        }
        let extra = self.extra;
        let room = stage::Room { x: at.l, y: at.down + UNDER + 2.0, w: at.r - at.l, h: high, s: self.s, big: self.big };
        if let Some(look) = looks.get(nth) { self.busy |= self.stage.ready(&mut self.g, f, self.page, look, room, self.hover == Some(Want::Touch), t)? }
        let mut p = Pen { now: t, going: self.going, he: f.set.rtl, l: 0.0, r: 0.0, hover: self.hover, down: self.down, hits: vec![], knobs: std::mem::take(&mut self.knobs), k, busy: false, first, city: self.city.clone(), typing: self.typing, line: self.line.clone(), into: self.into, lifted: self.down.filter(|_| self.lifted), at: (self.at.0 / self.s, self.at.1 / self.s - at.down - extra + self.scroll), fixed: false, name: "" };
        let (fold, (s, page, tab, word, dawn, turned)) = (self.fold, (self.s, self.page, self.tab, self.word.as_ref(), self.dawn.as_ref(), self.turned));
        let (big, all, list, begun, mut tall, limit) = (self.big, &self.all, &self.list, self.begun, self.tall, self.limit());
        let scroll = (self.scroll * s).round() / s;
        let (stage, alert) = (&self.stage, self.nth);
        let mouse = stage::Mouse { over: self.hover, at: (self.at.0 / s, self.at.1 / s), held: p.lifted };
        self.c.show(&mut self.g, |g| {
            let (he, Plan { w, h, l, r, down, low, .. }) = (p.he, at);
            g.set(scale_at(s, 0.0, 0.0));
            let a = if begun > 0.0 { SOFT.at(progress(t, begun, 0.0, 0.3)).min(1.0) } else { 1.0 };
            full(g, w, h, if he { w - 150.0 } else { 150.0 });
            g.alpha = a;
            p.side(g, page, (tab, fold), word, f, &at, big);
            (p.l, p.r) = (l, r);
            let turn = SOFT.at(progress(t, turned, 0.0, 0.3)).min(1.0);
            let (keep, mine, top) = (g.xf, p.hits.len(), UNDER + down + extra);
            g.alpha = a * turn;
            let mut open = |p: &mut Pen, g: &mut Gfx| {
                g.set(shift(0.0, down + extra + 8.0 * (1.0 - turn) - scroll) * keep);
                tall[page] = p.page(g, page, f, dawn, (all, list, size)) - 28.0;
                g.set(keep);
            };
            // A page higher than the window moves under its name, and under the lower edge.
            if limit > 0.0 || extra > 0.0 {
                p.fixed = true;
                g.clip(l - 10.0, top, r - l + 20.0, low - top, |g| open(&mut p, g));
                p.fixed = false;
                let name = p.name;
                g.set(shift(0.0, down) * keep);
                p.title(g, name);
                g.set(keep);
                if scroll > 0.5 && extra == 0.0 { g.bar(l, top - 1.0, r - l, 1.0, 0.0, white(0.07 * (scroll / 20.0).min(1.0))) }
                let view = low - top - 16.0;
                if limit > 0.0 {
                let long = view * view / (view + limit);
                g.bar(if he { 9.0 } else { w - 13.0 }, top + (view - long) * scroll / limit, 4.0, long, 2.0, white(0.22));
                }
            } else { open(&mut p, g) }
            // What moved out of sight cannot be pressed.
            for q in &mut p.hits[mine..] { q.1[1] += down + extra - scroll; if limit > 0.0 { let (t, b) = (q.1[1].max(top), (q.1[1] + q.1[3]).min(low)); (q.1[1], q.1[3]) = (t, (b - t).max(0.0)) } }
            if !looks.is_empty() { p.stage(g, stage, f, page, (&looks, nth, alert), room, &mouse, t) }
            g.alpha = 1.0;
        })?;
        // A page that got higher can be moved further, with the next picture.
        self.busy |= p.busy || tall.iter().zip(&self.tall).any(|(a, b)| (a - b).abs() > 0.5);
        self.tall = tall;
        (self.hits, self.knobs) = (p.hits, p.knobs);
        self.lay();
        (self.shown, self.dirty) = (Some(f.clone()), false);
        if first { self.front() }
        // What lies under a resting mouse may be something else now.
        let n = if self.at.0 < 0.0 { None } else { self.find(self.at.0, self.at.1) };
        if n != self.hover && self.down.is_none() { self.hover = n; self.dirty = true; self.busy = true }
        Ok(())
    }
}

/// A small picture of a background: out of sight and not in memory, drawn, or one that cannot be read.
enum Small { Away, /// On its way.
    Soon, /// How wide it was asked for, and how much of it is seen by now.
    Here(ID2D1Bitmap1, f32, f32), Bad }
/// The window in units, how wide the list of pages in it is, where the open one is, how much lower than in the small window it begins, and where what is seen of it ends.
#[derive(Clone, Copy)]
struct Plan { /// As large as the screen.
    wide: bool, w: f32, h: f32, rail: f32, l: f32, r: f32, down: f32, low: f32 }
/// Lays out one page from top to bottom, for either reading direction.
struct Pen { now: f64, going: Option<Want>, he: bool, l: f32, r: f32, hover: Option<Want>, down: Option<Want>, hits: Vec<(Want, [f32; 4])>, knobs: Vec<(Want, f32)>, k: f32, busy: bool, first: bool, city: Field, typing: bool, line: Field, into: Option<Want>, lifted: Option<Want>, at: (f32, f32), fixed: bool, name: &'static str }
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
    /// The picture of the island, and the line below it.
    #[allow(clippy::too_many_arguments)]
    fn stage(&mut self, g: &mut Gfx, stage: &Stage, f: &Facts, page: usize, (looks, nth, alert): (&[stage::Look], usize, usize), room: stage::Room, mouse: &stage::Mouse, t: f64) {
        let (hits, tip) = stage.draw(g, f, page, &looks[nth], room, mouse, t);
        self.hits.extend(hits);
        let y = room.y + room.h + 7.0;
        // Buttons for the other pictures, at the reading end, and what to do in what is left.
        let mut a = 0.0;
        if looks.len() > 1 {
            let ws: Vec<f32> = looks.iter().map(|l| g.width(l.title, 12.5, 600) + 22.0).collect();
            let all = ws.iter().sum::<f32>() + 6.0;
            let x0 = self.end(0.0, all);
            g.bar(x0, y, all, 28.0, 14.0, white(0.07));
            let mut b = 3.0;
            for (i, (l, w)) in looks.iter().zip(&ws).enumerate() {
                let (x, want) = (if self.he { x0 + all - b - w } else { x0 + b }, Want::Look(i as u8));
                let v = self.knob(want, i == nth);
                if self.hover == Some(want) && i != nth { g.bar(x, y + 3.0, *w, 22.0, 11.0, white(0.08)) }
                g.bar(x, y + 3.0, *w, 22.0, 11.0, white(0.2 * v));
                g.text(l.title, x + w / 2.0, y + 14.0, 12.5, 600, blend(MUTE, INK, v), At::Mid, *w);
                self.hits.push((want, [x, y, *w, 28.0]));
                b += w;
            }
            a = all + 12.0;
        }
        let say = stage::hint(page, f, alert);
        let (x, at) = self.start();
        let left = self.r - self.l - a - 8.0;
        if g.width(&say, 12.5, 400) <= left { g.text(&say, x + if self.he { -4.0 } else { 4.0 }, y + 14.0, 12.5, 400, MUTE, at, left); }
        if let Some(t) = tip { stage::tip(g, t, room) }
    }
    fn title(&mut self, g: &Gfx, s: &'static str) { if self.fixed { self.name = s; return } let (x, at) = self.start(); g.text(s, x, 43.0, 21.0, 700, INK, at, 300.0); }
    fn head(&self, g: &Gfx, y: f32, s: &str) { let (x, at) = self.start(); g.text(s, x + if self.he { -4.0 } else { 4.0 }, y, 13.0, 600, MUTE, at, 400.0); }
    fn group(&self, g: &Gfx, y: f32, rows: usize) {
        g.tile(self.l, y, self.r - self.l, ROW * rows as f32, 18.0, white(0.055));
        for i in 1..rows { g.bar(self.l + 16.0, y + ROW * i as f32 - 0.5, self.r - self.l - 32.0, 1.0, 0.0, white(0.06)) }
    }
    fn words(&self, g: &Gfx, y: f32, name: &str, sub: &str, max: f32) { self.told(g, y, name, sub, max, false) }
    /// The same, in the colour of something that did not go well.
    fn told(&self, g: &Gfx, y: f32, name: &str, sub: &str, max: f32, bad: bool) {
        let (x, at) = self.start();
        let x = x + if self.he { -16.0 } else { 16.0 };
        if sub.is_empty() { g.text(name, x, y + ROW / 2.0, 14.5, 600, INK, at, max); } else {
            g.text(name, x, y + 19.0, 14.5, 600, INK, at, max);
            g.text(sub, x, y + 37.5, 12.5, 400, if bad { hex(0xffb1a5, 1.0) } else { MUTE }, at, max);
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
    fn button(&mut self, g: &Gfx, y: f32, name: &str, want: Want, strong: bool) { self.knock(g, 12.0, y, name, want, strong); }
    /// The same, `a` from the reading end. Returns where the next one begins.
    fn knock(&mut self, g: &Gfx, a: f32, y: f32, name: &str, want: Want, strong: bool) -> f32 {
        let w = g.width(name, 13.5, 600) + 30.0;
        let x = self.end(a, w);
        let (over, d) = (self.hover == Some(want), if self.down == Some(want) && self.hover == Some(want) { 1.0 } else { 0.0 });
        let c = if strong { if over { WHITE } else { hex(0xf0f1f4, 1.0) } } else { white(if over { 0.20 } else { 0.12 }) };
        g.bar(x + d, y + 11.0 + d, w - 2.0 * d, ROW - 22.0 - 2.0 * d, 16.0, c);
        g.text(name, x + w / 2.0, y + ROW / 2.0, 13.5, 600, if strong { DARK } else { INK }, At::Mid, w);
        self.hits.push((want, [x, y + 9.0, w, ROW - 18.0]));
        a + w + 8.0
    }
    /// A line to write in, with its sign where reading begins. `code`: something that is read from the left whatever the language.
    fn line(&self, g: &mut Gfx, [x, y, w, h]: [f32; 4], c: &Field, on: bool, icon: &'static str, hint: &str, code: bool) {
        g.bar(x, y, w, h, 16.0f32.min(h / 2.0), white(if on { 0.13 } else { 0.09 }));
        if on { g.frame(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 15.0f32.min(h / 2.0 - 1.0), 2.0, SUN) }
        let (cy, side) = (y + h / 2.0, if icon.is_empty() { 10.0 } else { 38.0 });
        if !icon.is_empty() { g.icon(icon, if self.he { x + w - 29.0 } else { x + 13.0 }, cy - 8.0, 16.0, MUTE, false) }
        let pad = if icon.is_empty() { 10.0 } else { 14.0 };
        let (tx, room) = (if self.he { x + pad } else { x + side }, w - side - pad);
        let bar = |g: &Gfx, x: f32| g.bar(x - 0.9, cy - 8.5, 1.8, 17.0, 0.9, WHITE);
        let (at, end) = if self.he { (At::Right, tx + room) } else { (At::Left, tx) };
        if c.text.is_empty() { g.text(hint, end, cy, 14.0, 400, hex(0x8e93a0, 1.0), at, room); if on { bar(g, if self.he { end + 2.0 } else { end - 2.0 }) } return }
        if code {
            // As much of its end as there is room for.
            let (all, till) = (g.width(&c.text, 14.0, 500), g.caret(&c.text, 14.0, 500, c.units()));
            let off = (till - room).clamp(0.0, (all - room).max(0.0));
            g.clip(tx - 2.0, y, room + 4.0, h, |g| { g.text(&c.text, tx - off, cy, 14.0, 500, INK, At::Left, 4000.0); });
            if on { bar(g, tx - off + till) }
            return;
        }
        let all = g.text(&c.text, end, cy, 14.5, 500, INK, at, room);
        if on { let l = if self.he { end - all } else { end }; bar(g, l + g.caret(&c.text, 14.5, 500, c.units()).min(room)) }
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

    /// One page, from its title on. Returns where it ends.
    fn page(&mut self, g: &mut Gfx, i: usize, f: &Facts, dawn: Option<&ID2D1Bitmap1>, (all, list, size): (&[Small], &[&'static scene::Scene], Option<u8>)) -> f32 { match i { 0 => self.general(g, f), PRESETS => self.presets(g, f), 2 => self.island(g, f, dawn), 3 => self.order(g, f), DAY => self.day(g, f), TODO => self.todo(g, f), 6 => self.music(g, f), 7 => self.alerts(g, f), 8 => self.messages(g, f), 9 => self.shots(g, f), 10 => self.files(g, f), 11 => self.tools(g, f), 12 => self.jots(g, f), 13 => self.seek(g, f), 14 => self.used(g, f), 15 => self.tally(g, f), DESK => self.desk(g, f, all, list, size), WALL => self.wall(g, f), IDLE => self.idle(g, f), 19 => self.game(g, f), _ => self.about(g, f) } }
    /// Close, large or as before, and away, in the far corner. `x`: where that corner is.
    fn corner(&mut self, g: &mut Gfx, x: f32, big: bool) {
        for (want, icon, a) in [(Want::Close, "x", 0.0), (Want::Large, if big { "minimize-2" } else { "maximize-2" }, 34.0), (Want::Least, "minus", 68.0)] {
            let x = if self.he { x + a } else { x - 32.0 - a };
            if self.hover == Some(want) { g.dot(x + 16.0, 34.0, 16.0, white(0.12)) }
            g.icon(icon, x + 8.0, 26.0, 16.0, if self.hover == Some(want) { INK } else { MUTE }, false);
            self.hits.push((want, [x, 18.0, 32.0, 32.0]));
        }
    }
    fn sizes(&mut self, g: &Gfx, x: f32, y: f32, size: u8) {
        g.bar(x, y, 108.0, 32.0, 16.0, white(0.07));
        for n in 0..3 {
            let (want, x) = (Want::Size(n), if self.he { x + 105.0 - 34.0 * (n + 1) as f32 } else { x + 3.0 + 34.0 * n as f32 });
            let (v, over) = (self.knob(want, size == n), self.hover == Some(want));
            sizes(g, x, y + 3.0, n, v, over);
            self.hits.push((want, [x, y, 34.0, 32.0]));
        }
    }

    /// The names of all pages, one below the other where reading starts.
    fn side(&mut self, g: &mut Gfx, page: usize, (tab, fold): (f32, f32), word: Option<&ID2D1Bitmap1>, f: &Facts, at: &Plan, big: bool) {
        let Plan { w: wide, h: high, rail, wide: whole, .. } = *at;
        let (l, r) = if self.he { (wide - rail, wide - 14.0) } else { (14.0, rail) };
        if big { g.bar(if self.he { l } else { 0.0 }, 0.0, rail, high, 0.0, white(0.03)); g.bar(if self.he { l - 1.0 } else { r }, 0.0, 1.0, high, 0.0, white(0.07)) } else { g.bar(if self.he { l - 1.0 } else { r }, 24.0, 1.0, high - 48.0, 0.0, white(0.07)) }
        let w = if big { 116.0 } else { 96.0 };
        if let Some(b) = word { g.image(b, if self.he { r - 14.0 - w } else { l + 14.0 }, 32.0, w, w * 28.8 / 124.0) }
        let (l, r) = if self.he { (l + 10.0, r) } else { (l, r - 10.0) };
        let list = Rail::of(high, big, fold);
        // The parts of the island stand under it, beside a thin line, and only while one of them is open.
        let deep = list.main + (ISLAND.end - ISLAND.start) as f32 * list.sub * fold;
        let inn = |l: f32, r: f32| if self.he { (l, r - 27.0) } else { (l + 27.0, r) };
        if fold > 0.02 { let x = if self.he { r - 22.0 } else { l + 21.0 }; g.bar(x - 0.5, list.at(ISLAND.start - 1).0 + list.main, 1.0, (deep - list.main - 5.0).max(0.0), 0.0, white(0.13 * fold)) }
        // The mark goes from one line to the next, also between long and short ones.
        let (a, b, k) = (list.at(tab.floor() as usize), list.at(tab.ceil() as usize), tab.fract());
        let part = |i: f32| ISLAND.contains(&(i as usize)) as u8 as f32;
        let (deeper, (il, ir)) = (lerp(part(tab.floor()), part(tab.ceil()), k), inn(l, r));
        g.tile(lerp(l, il, deeper), lerp(a.0, b.0, k), lerp(r - l, ir - il, deeper), lerp(a.1, b.1, k), 13.0f32.min(lerp(a.1, b.1, k) / 2.0), white(0.11));
        let keep = g.alpha;
        for (i, (he, en)) in [("כללי", "General"), ("פריסטים", "Presets"), ("האי", "Island"), ("עמודים", "Pages"), ("יומן", "Calendar"), ("משימות ותחזית", "Tasks, weather"), ("מוזיקה", "Music"), ("התראות", "Alerts"), ("הודעות", "Messages"), ("צילום מסך", "Screenshots"), ("קבצים", "Files"), ("כלים", "Tools"), ("פתקים והקראה", "Notes, reading"), ("חיפוש", "Search"), ("זמן מסך", "Screen time"), ("מים והוצאות", "Water, money"), ("שולחן העבודה", "Desktop"), ("ווידג׳טים", "Widgets"), ("מסך המתנה", "Idle screen"), ("מצב משחק", "Game mode"), ("אודות", "About")].iter().enumerate() {
            let (y, tall) = list.at(i);
            let (on, want, small) = (i == page, Want::Page(i), ISLAND.contains(&i));
            if small && fold < 0.35 { continue }
            g.alpha = keep * if small { ((fold - 0.35) / 0.65).clamp(0.0, 1.0) } else { 1.0 };
            let (l, r) = if small { inn(l, r) } else { (l, r) };
            if self.hover == Some(want) && !on { g.tile(l, y, r - l, tall, 13.0f32.min(tall / 2.0), white(0.05)) }
            let (c, mid) = (if on || i == ISLAND.start - 1 && ISLAND.contains(&page) { INK } else { MUTE }, y + tall / 2.0);
            let (size, a, gap, text) = if small { (15.0, 9.0, 8.0, 13.5) } else { (18.0, 13.0, 10.0, 14.5) };
            let x = if self.he { r - a - size } else { l + a };
            match i {
                2 => { let y = mid - 20.0; g.frame(x + 1.0, y + 12.5, 16.0, 14.5, 4.0, 1.5, c); g.fill(&shape::notch(x + 9.0, 8.0, 4.0, 2.0, 1.0, y + 12.5), c) }
                _ => g.icon(["sliders-horizontal", "bookmark", "", "layout-grid", "calendar-days", "list-todo", "music", "bell", "message-circle", "crop", "archive", "clipboard-list", "sticky-note", "search", "gauge", "droplets", "image", "layout-dashboard", "monitor", "gamepad-2", "info"][i], x, mid - size / 2.0, size, c, false),
            }
            g.text(self.t(he, en), if self.he { x - gap } else { x + size + gap }, mid, text, 600, c, if self.he { At::Right } else { At::Left }, 126.0);
            // Whether there is more under it, and whether that is seen.
            if i == ISLAND.start - 1 {
                let (cx, (sin, cos)) = (if self.he { l + 17.0 } else { r - 17.0 }, ((1.0 - fold) * if self.he { 1.0 } else { -1.0 } * std::f32::consts::FRAC_PI_2).sin_cos());
                let p = |x: f32, y: f32| (cx + x * cos - y * sin, mid + x * sin + y * cos);
                g.line(p(-4.0, -2.0), p(0.0, 2.0), 1.7, c);
                g.line(p(0.0, 2.0), p(4.0, -2.0), 1.7, c);
            }
            if !small || fold > 0.9 { self.hits.push((want, [l, y, r - l, tall])) }
        }
        g.alpha = keep;
        let (x, at) = if self.he { (r - 13.0, At::Right) } else { (l + 13.0, At::Left) };
        g.text(&format!("{} {VERSION}", self.t("גרסה", "Version")), x, high - if big { 40.0 } else { 25.0 }, 12.5, 400, MUTE, at, 150.0);
        if let Some(r) = f.rest { g.text(&format!("{} {}", mb(r), self.t("במנוחה", "at rest")), x, high - if big { 59.0 } else { 43.0 }, 12.5, 400, MUTE, at, 150.0); }
        self.corner(g, if self.he { 18.0 } else { wide - 18.0 }, whole);
    }
    fn general(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        self.title(g, self.t("כללי", "General"));
        let y = 76.0;
        self.group(g, y, 2);
        self.pick(g, y, self.t("שפה", "Language"), "", &[("עברית", Want::Lang(true), f.set.rtl), ("English", Want::Lang(false), !f.set.rtl)]);
        match f.startup {
            Some(on) => self.toggle(g, y + ROW, self.t("הפעלה עם Windows", "Start with Windows"), "", Want::Startup, on),
            None => { self.words(g, y + ROW, self.t("\u{200f}Noon עוד לא מותקן", "Noon is not installed yet"), self.t("אחרי ההתקנה הוא עולה לבד ומתעדכן", "Once installed it starts and updates by itself"), 300.0); self.button(g, y + ROW, self.t("התקן", "Install"), Want::Install, true) }
        }
        if !f.updates { return y + 2.0 * ROW }
        let y = y + 2.0 * ROW + 16.0;
        self.group(g, y, 2);
        self.toggle(g, y, self.t("עדכון אוטומטי", "Update by itself"), self.t("גרסה חדשה נכנסת בהפעלה הבאה", "A new version comes in at the next start"), Want::Auto, f.set.auto);
        match &f.ready {
            Some(v) => { self.words(g, y + ROW, &if self.he { format!("גרסה {v} מוכנה") } else { format!("Version {v} is ready") }, self.t("לוקח כמה שניות", "Takes a few seconds"), 300.0); self.button(g, y + ROW, self.t("עדכן עכשיו", "Update now"), Want::Update, true) }
            None => { self.words(g, y + ROW, &format!("{} {VERSION}", self.t("גרסה", "Version")), "", 300.0); self.button(g, y + ROW, self.t("בדוק עדכונים", "Check for updates"), Want::Check, false) }
        }
        y + 2.0 * ROW
    }
    /// The settings as they were at several moments, each with a name: a press moves to one. And the code that brings one to another computer.
    fn presets(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        self.title(g, self.t("פריסטים", "Presets"));
        let (s, on) = (&f.sets, f.set.preset);
        let mut y = 76.0;
        if s.all.is_empty() { self.small(g, 84.0, self.t("כל ההגדרות של עכשיו נשמרות עם שם, ובלחיצה אחת חוזרים אליהן", "All settings of now are kept with a name, and one press brings them back")); y = 104.0 }
        // Isolated, so that a name in one language does not turn over the words around it in the other.
        let he = self.he;
        let of = |n: &str| if he { format!("\u{200f}״\u{2068}{n}\u{2069}״") } else { format!("\u{200e}“\u{2068}{n}\u{2069}”") };
        if let Some((why, name)) = &s.aside {
            let n = of(name);
            let (head, sub, back) = match why {
                Why::Left => (self.t("השינויים ב", "Changes in ").to_string() + &n + self.t(" לא נשמרו", " were not saved"), self.t("עברת בלי לשמור. אפשר עדיין", "You moved on without saving. You still can"), self.t("שמור אותם", "Save them")),
                Why::Over => (n + self.t(" הוחלף במה שבקוד", " is now as in the code"), self.t("אפשר להחזיר אותו כמו שהיה", "It can be put back as it was"), self.t("החזר", "Put back")),
                Why::Gone => (n + self.t(" נמחק", " was deleted"), "", self.t("החזר", "Put back")),
            };
            self.strip(g, y, &head, sub, &[(back, Want::Restore, true)], Some(Want::Forgo));
            y += ROW + 10.0;
        }
        if s.changed && let Some(c) = s.all.iter().find(|c| c.id == on) {
            let head = self.t("שינית הגדרות מאז שבחרת ב", "Settings changed since you chose ").to_string() + &of(&c.name);
            self.strip(g, y, &head, "", &[(self.t("שמור", "Save"), Want::PresetSave, true), (self.t("חזרה", "Go back"), Want::PresetBack, false)], None);
            y += ROW + 10.0;
        }
        let (w, ph, h) = ((self.r - self.l - 20.0) / 3.0, 78.0, 128.0);
        for (i, c) in s.all.iter().enumerate() {
            let (x, y) = (self.x((i % 3) as f32 * (w + 10.0), w), y + (i / 3) as f32 * (h + 10.0));
            self.card(g, [x, y, w, h], ph, c, c.id == on);
        }
        let n = s.all.len();
        let more = n < noon::preset::MOST;
        if more {
            let (x, y) = (self.x((n % 3) as f32 * (w + 10.0), w), y + (n / 3) as f32 * (h + 10.0));
            plus(g, [x, y, w, h], 16.0, self.hover == Some(Want::PresetNew), self.t("פריסט חדש", "New preset"));
            self.hits.push((Want::PresetNew, [x, y, w, h]));
        }
        y += (n + more as usize).div_ceil(3) as f32 * (h + 10.0) + 6.0;
        if n > 0 {
            self.group(g, y, 2);
            self.toggle(g, y, self.t("גם שולחן העבודה", "The desktop too"), self.t("הרקע, השעון והווידג׳טים מתחלפים יחד עם הפריסט", "Background, clock and widgets change with the preset"), Want::PresetDesk, f.set.preset_desk);
            self.toggle(g, y + ROW, self.t("קיצור Ctrl+Alt+P", "Shortcut Ctrl+Alt+P"), if f.keys_free[3] { self.t("עובר לפריסט הבא, מכל תוכנה", "Moves to the next preset, from any program") } else { self.t("תוכנה אחרת כבר משתמשת בקיצור הזה", "Another program already uses this shortcut") }, Want::PresetKey, f.set.preset_key);
            y += 2.0 * ROW + 26.0;
        } else { y += 14.0 }
        self.head(g, y, self.t("להעביר למחשב אחר", "To another computer"));
        y += 16.0;
        let (x, at) = self.start();
        let x = x + if self.he { -16.0 } else { 16.0 };
        // The code, in as many lines as it needs.
        let mut high = 0.0;
        if n > 0 {
            let bw = g.width(self.t("העתק", "Copy"), 13.5, 600).max(g.width(self.t("הועתק", "Copied"), 13.5, 600)) + 30.0;
            let room = self.r - self.l - bw - 48.0;
            let mut rows: Vec<String> = vec![];
            // About as much in each of its lines.
            let all = g.width(&s.code, 15.0, 600);
            let line = if all <= room { room } else { (all / (all / (room - 50.0)).ceil() + 25.0).min(room) };
            for p in s.code.split_inclusive('-') { match rows.last_mut() { Some(r) if g.width(&format!("{r}{p}"), 15.0, 600) <= line => r.push_str(p), _ => rows.push(p.into()) } }
            high = if s.code.is_empty() { ROW } else { 42.0 + rows.len() as f32 * 21.0 + if s.alone { 20.0 } else { 0.0 } };
            g.tile(self.l, y, self.r - self.l, high + ROW + 24.0, 18.0, white(0.055));
            g.bar(self.l + 16.0, y + high - 0.5, self.r - self.l - 32.0, 1.0, 0.0, white(0.06));
            if s.code.is_empty() { g.text(self.t("בוחרים פריסט, והקוד שלו מופיע כאן", "Choose a preset and its code appears here"), x, y + ROW / 2.0, 14.0, 500, MUTE, at, self.r - self.l - 32.0); } else {
                let name = s.all.iter().find(|c| c.id == on).map_or(String::new(), |c| of(&c.name));
                g.text(&format!("{}{name}", self.t("הקוד של ", "Code of ")), x, y + 19.0, 13.0, 500, MUTE, at, room);
                let left = if self.he { self.r - 16.0 - rows.iter().map(|r| g.width(r, 15.0, 600)).fold(0.0, f32::max) } else { x };
                for (i, r) in rows.iter().enumerate() { g.text(&format!("\u{2066}{r}\u{2069}"), left, y + 42.0 + i as f32 * 21.0, 15.0, 600, INK, At::Left, 4000.0); }
                if s.alone { g.text(self.t("התמונה שלך נשארת במחשב הזה", "Your own picture stays on this computer"), x, y + high - 17.0, 12.5, 400, MUTE, at, room + 40.0); }
                let done = s.told == Told::Copied;
                self.button(g, y + (high - ROW) / 2.0, if done { self.t("הועתק", "Copied") } else { self.t("העתק", "Copy") }, Want::CodeCopy, !done);
            }
        } else { g.tile(self.l, y, self.r - self.l, ROW + 24.0, 18.0, white(0.055)) }
        y += high;
        let empty = self.line.text.is_empty() || matches!(self.into, Some(Want::Rename(_)));
        let word = if empty { self.t("הדבק", "Paste") } else { self.t("הוסף", "Add") };
        self.button(g, y, word, Want::CodeAdd, !empty);
        let w = self.r - self.l - g.width(word, 13.5, 600) - 30.0 - 34.0;
        let (lx, line) = (self.x(12.0, w), if empty { Field::default() } else { self.line.clone() });
        self.line(g, [lx, y + 9.0, w, ROW - 18.0], &line, self.into == Some(Want::CodeLine), "keyboard", self.t("קוד ממחשב אחר", "A code from another computer"), true);
        self.hits.push((Want::CodeLine, [lx, y + 5.0, w, ROW - 10.0]));
        let n = of(&s.about);
        let (word, bad) = match s.told {
            Told::Nothing | Told::Copied => (self.t("מדביקים, או מקלידים ביד. אותיות גדולות או קטנות, זה אותו דבר", "Paste it or write it by hand. Large or small letters are the same").to_string(), false),
            Told::Added => (n + self.t(" נוסף. לחיצה עליו עוברת אליו", " was added. Press it to move to it"), false),
            Told::Changed => (n + self.t(" כבר היה כאן, והתעדכן", " was here already and is up to date now"), false),
            Told::Bad => (self.t("יש טעות בקוד, או שחסר בו חלק", "There is a mistake in the code, or a part is missing").into(), true),
            Told::Newer => (self.t("הקוד מגרסה חדשה יותר. צריך לעדכן קודם את Noon", "This code is from a newer version. Update Noon first").into(), true),
            Told::NoCode => (self.t("מה שהועתק הוא לא קוד של Noon", "What was copied is not a code of Noon").into(), true),
            Told::Full => (self.t("אין מקום לעוד. מוחקים אחד ומנסים שוב", "There is no room for more. Delete one and try again").into(), true),
        };
        g.text(&word, x, y + ROW + 5.0, 12.5, 400, if bad { hex(0xffb1a5, 1.0) } else if matches!(s.told, Told::Added | Told::Changed) { INK } else { MUTE }, at, self.r - self.l - 32.0);
        y + ROW + 24.0
    }
    /// Something that asks for an answer, above everything else on a page.
    fn strip(&mut self, g: &mut Gfx, y: f32, name: &str, sub: &str, of: &[(&str, Want, bool)], away: Option<Want>) {
        g.tile(self.l, y, self.r - self.l, ROW, 18.0, fade(SUN, 0.13));
        g.frame(self.l + 0.5, y + 0.5, self.r - self.l - 1.0, ROW - 1.0, 17.5, 1.0, fade(SUN, 0.35));
        let mut a = 12.0;
        if let Some(w) = away {
            let x = self.end(10.0, 30.0);
            if self.hover == Some(w) { g.dot(x + 15.0, y + ROW / 2.0, 15.0, white(0.12)) }
            g.icon("x", x + 7.5, y + ROW / 2.0 - 7.5, 15.0, if self.hover == Some(w) { INK } else { MUTE }, false);
            self.hits.push((w, [x, y + 10.0, 30.0, ROW - 20.0]));
            a = 46.0;
        }
        for (n, w, strong) in of { a = self.knock(g, a, y, n, *w, *strong) }
        self.words(g, y, name, sub, self.r - self.l - a - 22.0);
    }
    /// One preset: how the island looks with it, its name, and the pencil. While it is renamed: a line for the name, and the bin.
    fn card(&mut self, g: &mut Gfx, [x, y, w, h]: [f32; 4], ph: f32, c: &Card, on: bool) {
        let (want, edit) = (Want::Preset(c.id), Want::Rename(c.id));
        let names = self.into == Some(edit);
        let pen = self.hover == Some(edit);
        let over = self.hover == Some(want) || pen;
        let v = self.knob(want, on);
        g.tile(x, y, w, h, 16.0, white(if over && !names { 0.10 } else { 0.055 }));
        let (px, py, pw) = (x + 5.0, y + 5.0, w - 10.0);
        let key = c.scene.bytes().fold(7u32, |k, b| k.wrapping_mul(31) ^ b as u32) & 0xff_ffff | 1 << 25;
        let of = if c.scene == "windows" { Some(&scene::WINDOWS) } else { scene::scene(&c.scene) };
        match of.and_then(|s| g.kept(key, || picture::thumb(&g.dev.pics, s, 400).ok_or(Error::empty()))) { Some(b) => g.photo(&b, px, py, pw, ph, 12.0), None => g.tile(px, py, pw, ph, 12.0, white(0.08)) }
        // The island as this preset has it, with its first pages.
        let some = &c.pages[..c.pages.len().min(6)];
        let (iw, ih) = (some.len() as f32 * 15.0 + 18.0, 21.0);
        let (ix, alpha) = (px + (pw - iw) / 2.0, if c.tuck == Tuck::Gone { 0.42 } else { 1.0 });
        let dark = [0.02, 0.022, 0.03, alpha];
        if c.pill { g.bar(ix, py + 6.0, iw, ih, ih / 2.0, dark) } else { g.clip(px, py, pw, ph, |g| g.bar(ix, py - 10.0, iw, ih + 10.0, 9.0, dark)) }
        let iy = py + if c.pill { 6.0 } else { 0.0 } + ih / 2.0 - 5.0;
        for (i, p) in some.iter().enumerate() { let icon = self.sign(*p).0; g.icon(icon, if self.he { ix + iw - 9.0 - 15.0 * (i + 1) as f32 + 2.5 } else { ix + 9.0 + 15.0 * i as f32 + 2.5 }, iy, 10.0, white(alpha), false) }
        if v > 0.01 { g.frame(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 15.0, 2.0, fade(SUN, v)) }
        // Where the pencil is, and while a name is written: done, and away with it.
        let circle = |s: &mut Self, g: &mut Gfx, near: bool, icon: &'static str, want: Want| {
            let cx = if s.he == near { px + 18.0 } else { px + pw - 18.0 };
            let o = s.hover == Some(want);
            g.dot(cx, py + ph - 18.0, 14.0, if o { WHITE } else { [0.03, 0.035, 0.045, 0.78] });
            g.icon(icon, cx - 7.0, py + ph - 25.0, 14.0, if o { DARK } else { INK }, false);
            s.hits.push((want, [cx - 18.0, py + ph - 36.0, 36.0, 36.0]));
        };
        if names {
            let line = self.line.clone();
            self.line(g, [x + 6.0, y + ph + 11.0, w - 12.0, 33.0], &line, true, "", &c.name, false);
            self.hits.push((edit, [x, y + ph, w, h - ph]));
            circle(self, g, true, "check", Want::Named(c.id));
            circle(self, g, false, "trash-2", Want::Bin(c.id));
            return;
        }
        let (tx, at) = if self.he { (x + w - 12.0, At::Right) } else { (x + 12.0, At::Left) };
        g.text(&c.name, tx, y + ph + 19.0, 14.0, 600, INK, at, w - 24.0);
        let n = c.pages.len();
        let shape = if c.tuck == Tuck::Gone { self.t("מוסתר", "hidden") } else if c.pill { self.t("צף", "floating") } else { self.t("צמוד", "attached") };
        g.text(&if self.he { if n == 1 { format!("עמוד אחד, {shape}") } else { format!("{n} עמודים, {shape}") } } else { format!("{n} page{}, {shape}", if n == 1 { "" } else { "s" }) }, tx, y + ph + 36.5, 12.0, 400, MUTE, at, w - 24.0);
        self.hits.push((want, [x, y, w, h]));
        if over { circle(self, g, true, "pencil", edit) }
    }
    fn island(&mut self, g: &mut Gfx, f: &Facts, dawn: Option<&ID2D1Bitmap1>) -> f32 {
        self.title(g, self.t("האי", "Island"));
        self.head(g, 80.0, self.t("כשהעכבר לא עליו", "While the mouse is elsewhere"));
        for (i, (he, en, tuck)) in [("קו דק", "Thin line", Tuck::Line), ("מוסתר", "Hidden", Tuck::Gone), ("תמיד גלוי", "Always there", Tuck::Full)].into_iter().enumerate() {
            let pill = f.set.pill;
            self.choice(g, i, 94.0, self.t(he, en), Want::Tuck(tuck), f.set.tuck == tuck, |g, x, y, w, h| {
                if let Some(p) = dawn { g.photo(p, x, y, w, h, 13.0) }
                let cx = x + w / 2.0;
                let (bw, bh) = match tuck { Tuck::Line => (38.0, 3.5), Tuck::Full => (58.0, 13.0), Tuck::Gone => return };
                let top = y + if !pill { 0.0 } else if tuck == Tuck::Line { 2.5 } else { 5.0 };
                g.fill(&shape::notch(cx, bw, bh, if pill || tuck == Tuck::Line { bh / 2.0 } else { 5.0 }, if pill { -bh / 2.0 } else { 3.0 }, top), BODY);
                if tuck == Tuck::Full { g.bar(cx - 23.0, top + 5.0, 11.0, 3.0, 1.5, white(0.85)); g.bar(cx + 13.0, top + 5.0, 10.0, 3.0, 1.5, white(0.5)) }
            });
        }
        let y = 94.0 + PICTURE + 30.0 + 14.0;
        let many = f.screens.len() > 1;
        self.group(g, y, if many { 3 } else { 2 });
        if many { self.pick(g, y + 2.0 * ROW, self.t("באיזה מסך", "On which screen"), "", &[(self.t("איפה שהעכבר", "With the mouse"), Want::Screens(0), f.set.screens == 0), (self.t("הראשי", "The main one"), Want::Screens(1), f.set.screens == 1), (self.t("בכולם", "All"), Want::Screens(2), f.set.screens == 2)]) }
        self.pick(g, y, self.t("צורה", "Shape"), "", &[(self.t("צמוד לקצה", "On the edge"), Want::Pill(false), !f.set.pill), (self.t("צף", "Floating"), Want::Pill(true), f.set.pill)]);
        self.pick(g, y + ROW, self.t("נפתח", "Opens"), "", &[(self.t("כשמצביעים", "When pointed at"), Want::Click(false), !f.set.click), (self.t("בלחיצה", "By a click"), Want::Click(true), f.set.click)]);
        let y = y + if many { 3.0 } else { 2.0 } * ROW + 14.0;
        self.group(g, y, 2);
        for (i, name) in [self.t("גלגלת על האי", "Wheel on the island"), self.t("\u{200f}Ctrl וגלגלת", "Ctrl and wheel")].into_iter().enumerate() {
            let of = [("ווליום", "Volume"), ("בהירות", "Brightness"), ("שיר", "Song"), ("כלום", "Nothing")];
            let of: Vec<_> = of.iter().enumerate().map(|(v, n)| (self.t(n.0, n.1), Want::Wheel(i as u8, v as u8), f.set.wheels[i] == v as u8)).collect();
            self.pick(g, y + i as f32 * ROW, name, "", &of);
        }
        y + 2.0 * ROW
    }
    fn alerts(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        self.title(g, self.t("התראות", "Alerts"));
        self.head(g, 80.0, self.t("מופיעות לרגע באי כשמשהו משתנה", "Show on the island for a moment when something changes"));
        let (y, all, rows) = (94.0, (self.r - self.l - 10.0) / 2.0, 54.0);
        let s = &f.set;
        for (i, (he, en, icon, want, on)) in [
            ("ווליום", "Volume", "volume-2", Want::Volume, s.volume), ("שיר חדש", "New song", "music", Want::Song, s.song),
            ("שפת מקלדת", "Keyboard language", "keyboard", Want::Keys, s.lang), ("טעינה וסוללה", "Battery", "zap", Want::Power, s.power),
            ("Caps Lock", "Caps Lock", "arrow-big-up", Want::Caps, s.caps), ("Num Lock", "Num Lock", "hash", Want::Num, s.num),
            ("Bluetooth", "Bluetooth", "bluetooth", Want::Blue, s.blue), ("בהירות", "Brightness", "sun", Want::Light, s.light),
            ("מיקרופון", "Microphone", "mic", Want::Mic, s.mic), ("מצלמה בשימוש", "Camera in use", "video", Want::Uses, s.uses),
        ].into_iter().enumerate() {
            let (x, y) = (self.x((i % 2) as f32 * (all + 10.0), all), y + (i / 2) as f32 * (rows + 8.0));
            g.tile(x, y, all, rows, 18.0, white(if self.hover == Some(want) { 0.09 } else { 0.055 }));
            g.icon(icon, if self.he { x + all - 15.0 - 18.0 } else { x + 15.0 }, y + rows / 2.0 - 9.0, 18.0, if on { INK } else { MUTE }, false);
            g.text(self.t(he, en), if self.he { x + all - 43.0 } else { x + 43.0 }, y + rows / 2.0, 14.0, 600, if on { INK } else { MUTE }, if self.he { At::Right } else { At::Left }, all - 108.0);
            self.switch(g, if self.he { x + 12.0 } else { x + all - 54.0 }, y + (rows - 25.0) / 2.0, want, on);
            self.hits.push((want, [x, y, all, rows]));
        }
        let y = y + 5.0 * (rows + 8.0) + 8.0;
        self.group(g, y, 1);
        self.pick(g, y, self.t("כמה זמן נשארות", "How long they stay"), "", &[(self.t("קצר", "Short"), Want::Stay(0), s.stay == 0), (self.t("רגיל", "Usual"), Want::Stay(1), s.stay == 1), (self.t("ארוך", "Long"), Want::Stay(2), s.stay == 2)]);
        let (x, at) = self.start();
        let mut end = y + ROW + 20.0;
        let mic = if f.mic_free { self.t("\u{200f}Ctrl+Alt+M משתיק את המיקרופון לכל התוכנות.", "Ctrl+Alt+M silences the microphone for all programs.") } else { self.t("תוכנה אחרת כבר משתמשת בקיצור Ctrl+Alt+M.", "Another program already uses Ctrl+Alt+M.") };
        if s.mic { g.text(mic, x + if self.he { -4.0 } else { 4.0 }, end, 12.5, 400, MUTE, at, self.r - self.l - 8.0); end += 19.0 }
        end - 6.0
    }
    fn messages(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        self.title(g, self.t("הודעות", "Messages"));
        let (mut y, s) = (76.0, &f.set);
        self.group(g, y, 1);
        self.toggle(g, y, self.t("הודעות של תוכנות מופיעות באי", "Messages of programs show on the island"), self.t("לוחצים על הודעה והתוכנה נפתחת", "Press one to open its program"), Want::Toasts, s.toasts);
        y += ROW + 14.0;
        if !s.toasts { return y - 14.0 }
        if f.access == 2 {
            self.group(g, y, 1);
            self.words(g, y, self.t("צריך אישור של Windows", "Windows has to allow it"), self.t("מדליקים שם גישה להודעות, וזה מתחיל לבד", "Turn on access to notifications there and it starts"), self.r - self.l - 150.0);
            self.button(g, y, self.t("פתח", "Open"), Want::Allow, true);
            return y + ROW;
        }
        self.group(g, y, 2);
        self.toggle(g, y, self.t("רק מי כתב, בלי התוכן", "Only who wrote, not what"), self.t("מופיע רק שם התוכנה", "Only the name of the program shows"), Want::Veil, s.veil);
        self.toggle(g, y + ROW, self.t("בלי החלונית של Windows", "Without the window of Windows"), self.t("כדי שלא תקפוץ פעמיים. חוזר כשמכבים או סוגרים את Noon", "So it shows once. Comes back when this or Noon is off"), Want::Hush, s.hush);
        y += 2.0 * ROW + 24.0;
        if f.writers.is_empty() { return y - 24.0 }
        self.head(g, y, self.t("של מי מופיעות", "Whose show"));
        y += 14.0;
        let (all, rows) = ((self.r - self.l - 10.0) / 2.0, 46.0);
        for (i, (name, on)) in f.writers.iter().enumerate() {
            let (x, y, want) = (self.x((i % 2) as f32 * (all + 10.0), all), y + (i / 2) as f32 * (rows + 8.0), Want::Writer(i as u16));
            g.tile(x, y, all, rows, 16.0, white(if self.hover == Some(want) { 0.09 } else { 0.055 }));
            g.text(name, if self.he { x + all - 16.0 } else { x + 16.0 }, y + rows / 2.0, 13.5, 600, if *on { INK } else { MUTE }, if self.he { At::Right } else { At::Left }, all - 82.0);
            self.switch(g, if self.he { x + 12.0 } else { x + all - 54.0 }, y + (rows - 25.0) / 2.0, want, *on);
            self.hits.push((want, [x, y, all, rows]));
        }
        y + f.writers.len().div_ceil(2) as f32 * (rows + 8.0) - 8.0
    }
    fn shots(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        self.title(g, self.t("צילום מסך", "Screenshots"));
        let (y, s) = (76.0, &f.set);
        self.group(g, y, 1);
        self.words(g, y, self.t("צילום של אזור, חלון או כל המסך", "Take an area, a window or the screen"), self.t("הצילום מופיע באי, ומשם עורכים או גוררים אותו", "It shows on the island, to edit or drag from there"), 330.0);
        self.button(g, y, self.t("צלם", "Take"), Want::ShotNow, true);
        let y = y + ROW + 16.0;
        self.group(g, y, 4);
        self.toggle(g, y, self.t("קיצור Ctrl+Alt+S", "Shortcut Ctrl+Alt+S"), if f.free { self.t("מצלמים בכל רגע, מכל מקום", "Take one at any moment, from anywhere") } else { self.t("תוכנה אחרת כבר משתמשת בקיצור הזה", "Another program already uses this shortcut") }, Want::ShotKey, s.shot_key);
        self.toggle(g, y + ROW, self.t("גם צילומים של Windows מופיעים באי", "Screenshots of Windows show on the island too"), "Win+Shift+S, Print Screen", Want::Shots, s.shots);
        self.toggle(g, y + 2.0 * ROW, self.t("שמירה גם כקובץ", "Also save as a file"), self.t("כל צילום נשמר לבד בתיקיית צילומי המסך", "Each one goes to the Screenshots folder by itself"), Want::ShotFile, s.shot_file);
        self.toggle(g, y + 3.0 * ROW, self.t("ציור ביד הופך לצורה מדויקת", "Drawn by hand, made exact"), self.t("עיגול, מרובע או קו: מחזיקים רגע בסוף הציור", "A circle, a rectangle or a line: hold still at the end"), Want::Shapes, s.shapes);
        let (x, at) = self.start();
        g.text(self.t("כל צילום מועתק מיד, אז אפשר להדביק אותו בלי ללחוץ על כלום.", "Each one is copied right away, ready to paste."), x + if self.he { -4.0 } else { 4.0 }, y + 4.0 * ROW + 20.0, 12.5, 400, MUTE, at, 450.0);
        y + 4.0 * ROW + 28.0
    }
    fn tools(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        self.title(g, self.t("כלים", "Tools"));
        self.head(g, 80.0, self.t("עמודים באי, לצד הבית והמוזיקה", "Pages of the island, beside home and music"));
        let (mut y, s) = (94.0, &f.set);
        self.group(g, y, if s.clips { 3 } else { 1 });
        self.toggle(g, y, self.t("היסטוריית העתקות", "Copy history"), if f.clips_free { self.t("30 האחרונות. לוחצים והיא מודבקת. גם Ctrl+Alt+V", "The last 30. Press one to paste it. Also Ctrl+Alt+V") } else { self.t("30 האחרונות. הקיצור Ctrl+Alt+V תפוס בתוכנה אחרת", "The last 30. Ctrl+Alt+V is taken by another program") }, Want::Clips, s.clips);
        if s.clips {
            self.toggle(g, y + ROW, self.t("נשארת גם אחרי כיבוי", "Stays after a restart"), self.t("שמורה מוצפנת, רק במחשב הזה", "Kept encrypted, only on this computer"), Want::ClipsStay, s.clips_stay);
            y += 2.0 * ROW;
            self.words(g, y, self.t("ניקוי ההיסטוריה", "Clear the history"), self.t("מה שנעצת נשאר", "What you pinned stays"), 300.0);
            self.button(g, y, self.t("נקה", "Clear"), Want::ClipsClear, false);
        }
        y += ROW + 14.0;
        self.group(g, y, 1);
        self.toggle(g, y, self.t("צליל לכל תוכנה", "Sound of each program"), self.t("ווליום נפרד, ומעבר בין רמקולים לאוזניות", "A volume of its own, and speakers or headphones"), Want::Mixer, s.mixer);
        y += ROW + 14.0;
        self.group(g, y, 1);
        self.toggle(g, y, self.t("צבע מהמסך", "Colour from the screen"), if f.keys_free[0] { self.t("\u{200f}Ctrl+Alt+C, לוחצים על צבע והוא מועתק", "Ctrl+Alt+C, click a colour and it is copied") } else { self.t("הקיצור Ctrl+Alt+C תפוס בתוכנה אחרת, אפשר מהחיפוש", "Another program uses Ctrl+Alt+C, use the search") }, Want::HueKey, s.hue_key);
        y += ROW;
        if s.clips { let (x, at) = self.start(); g.text(self.t("מה שמנהל סיסמאות מסמן כסודי לא נשמר. כיבוי ההיסטוריה מוחק את כולה.", "What password managers mark as secret is not kept. Off deletes it all."), x + if self.he { -4.0 } else { 4.0 }, y + 20.0, 12.5, 400, MUTE, at, 450.0); y += 28.0 }
        y
    }
    /// Notes, and reading them out.
    fn jots(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        self.title(g, self.t("פתקים והקראה", "Notes and reading out"));
        self.head(g, 80.0, self.t("פתקים", "Notes"));
        let (mut y, s) = (94.0, &f.set);
        self.group(g, y, if s.notes { 2 } else { 1 });
        self.toggle(g, y, self.t("פתקים", "Notes"), self.t("נשמרים לבד, מוצפנים, במחשב הזה בלבד", "Kept by themselves, encrypted, on this computer only"), Want::Notes, s.notes);
        if s.notes { y += ROW; self.toggle(g, y, self.t("קיצור Ctrl+Alt+N", "Shortcut Ctrl+Alt+N"), if f.keys_free[1] { self.t("פתק חדש מכל תוכנה", "A new note from any program") } else { self.t("תוכנה אחרת כבר משתמשת בקיצור הזה", "Another program already uses it") }, Want::NoteKey, s.note_key) }
        y += ROW + 32.0;
        self.head(g, y, self.t("הקראה מול המצלמה", "Reading out to the camera"));
        y += 14.0;
        self.group(g, y, if s.prompt { 3 } else { 1 });
        self.toggle(g, y, self.t("טלפרומפטר", "Teleprompter"), self.t("טקסט שנגלל מתחת למצלמה בזמן שמדברים", "Words that go by under the camera while you talk"), Want::Prompt, s.prompt);
        if s.prompt {
            self.toggle(g, y + ROW, self.t("לא נראה בשיתוף מסך", "Not seen when you share the screen"), self.t("רק אתה רואה אותו, גם בצילום ובהקלטה", "Only you see it, in recordings too"), Want::Unseen, s.unseen);
            y += 2.0 * ROW;
            self.toggle(g, y, self.t("קיצור Ctrl+Alt+R", "Shortcut Ctrl+Alt+R"), if f.keys_free[2] { self.t("מתחיל, עוצר וממשיך, בלי לגעת בעכבר", "Begins, stops and goes on without the mouse") } else { self.t("תוכנה אחרת כבר משתמשת בקיצור הזה", "Another program already uses it") }, Want::PromptKey, s.prompt_key);
        }
        self.small(g, y + ROW + 19.0, if s.prompt { self.t("מדביקים בו טקסט, או שולחים אליו פתק מהכפתור שעל הנייר.", "Paste words there, or send a note with the button on its paper.") } else { "" });
        y + ROW + 38.0
    }
    /// The shelf, and what can be done with a file that lies on it.
    fn files(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        self.title(g, self.t("קבצים", "Files"));
        let (mut y, s) = (78.0, &f.set);
        self.group(g, y, if s.shelf { 2 } else { 1 });
        self.toggle(g, y, self.t("מדף קבצים", "File shelf"), self.t("גוררים קובץ לקצה העליון של המסך, והוא בהישג יד", "Drag a file to the top of the screen to keep it at hand"), Want::Shelf, s.shelf);
        if !s.shelf { return y + ROW }
        self.pick(g, y + ROW, self.t("איך הקבצים נראים", "How the files look"), "", &[(self.t("כרטיסים", "Cards"), Want::List(false), !s.list), (self.t("רשימה", "List"), Want::List(true), s.list)]);
        y += 2.0 * ROW + 38.0;
        self.head(g, y - 14.0, self.t("מה עושים עם קובץ", "What to do with a file"));
        self.group(g, y, if s.peek { 3 } else { 2 });
        self.toggle(g, y, self.t("הצצה בלחיצה", "A look with one press"), if s.peek { self.t("רואים, שומעים וקוראים בלי לפתוח. לחיצה כפולה פותחת", "See, hear and read it without opening it. Twice opens it") } else { self.t("כבוי. לחיצה כפולה פותחת את הקובץ", "Off. Pressed twice, a file opens") }, Want::Peek, s.peek);
        if s.peek { y += ROW; self.toggle(g, y, self.t("המרה לסוג אחר", "Turn it into another kind"), self.t("תמונה, צליל וסרטון. המקור נשאר כמו שהוא", "Pictures, sound and films. The file stays as it is"), Want::Turn, s.turn) }
        y += ROW;
        self.toggle(g, y, self.t("לטלפון ובחזרה", "To the phone and back"), self.t("סורקים קוד, והקובץ עובר ישר ברשת שבבית", "Scan a code, and it goes straight over the network at home"), Want::Phone, s.phone);
        y += ROW;
        if s.phone { let (x, at) = self.start(); g.text(self.t("הקישור נסגר לבד אחרי 10 דקות. שום דבר לא עובר דרך האינטרנט.", "The link ends by itself after 10 minutes. Nothing goes over the internet."), x + if self.he { -4.0 } else { 4.0 }, y + 20.0, 13.0, 400, MUTE, at, self.r - self.l); y += 30.0 }
        y
    }
    /// What the page of the music looks like, and what happens when several programs play.
    fn music(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        self.title(g, self.t("מוזיקה", "Music"));
        let (mut y, s) = (78.0, &f.set);
        self.group(g, y, 2);
        self.pick(g, y, self.t("מראה הנגן", "How it looks"), "", &[(self.t("עטיפה", "Cover"), Want::Tape(false), !s.tape), (self.t("קסטה", "Cassette"), Want::Tape(true), s.tape)]);
        self.pick(g, y + ROW, self.t("אקולייזר", "Equalizer"), "", &[(self.t("פסים", "Bars"), Want::Bars(0), f.set.bars == 0), (self.t("גל", "Wave"), Want::Bars(1), f.set.bars == 1), (self.t("נקודות", "Dots"), Want::Bars(2), f.set.bars == 2), (self.t("כבוי", "Off"), Want::Bars(3), f.set.bars == 3)]);
        y += 2.0 * ROW + 38.0;
        self.head(g, y - 14.0, self.t("כשכמה תוכנות מנגנות", "When several programs play"));
        self.group(g, y, if s.many { 2 } else { 1 });
        self.toggle(g, y, self.t("כמה נגנים במקביל", "Several players"), self.t("כל תוכנה מקבלת כפתור משלה בעמוד המוזיקה", "Each program gets a button on the music page"), Want::Many, s.many);
        if s.many { y += ROW; self.toggle(g, y, self.t("רק אחד מנגן", "Only one plays"), self.t("מפעילים אחד, והאחרים נעצרים לבד", "Start one, and the others stop by themselves"), Want::Alone, s.alone) }
        y + ROW
    }
    /// The search, and what it looks for.
    fn seek(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        self.title(g, self.t("חיפוש", "Search"));
        let (mut y, s) = (78.0, &f.set);
        self.group(g, y, 1);
        self.toggle(g, y, self.t("חיפוש והפעלה", "Search and start"), if s.find { self.t("\u{200f}Ctrl+Alt+Space מכל מקום, ומתחילים לכתוב", "Ctrl+Alt+Space from anywhere, and start writing") } else { self.t("כבוי. Ctrl+Alt+Space פותח את האי כרגיל", "Off. Ctrl+Alt+Space opens the island as usual") }, Want::Find, s.find);
        if !s.find { return y + ROW }
        y += ROW + 38.0;
        self.head(g, y - 14.0, self.t("מה מחפשים", "What to look for"));
        self.group(g, y, 5);
        for (i, (he, en, he2, en2)) in [
            ("תוכנות", "Programs", "לפי מה שאתה משתמש בו הכי הרבה", "Those you use most come first"),
            ("קבצים", "Files", "מהאינדקס של Windows עצמו, אז Noon לא סורק את הדיסק", "From the index of Windows itself, so Noon does not read the disk"),
            ("הגדרות Windows", "Windows settings", "תצוגה, צליל, Bluetooth ועוד", "Display, sound, Bluetooth and more"),
            ("חישובים והמרות", "Sums and units", "כותבים 15% מ-240 או 5 ק״מ במייל", "Write 15% of 240, or 5 km in miles"),
            ("פעולות של Noon", "What Noon does", "טיימר 5, צילום מסך", "Timer 5, screenshot"),
        ].into_iter().enumerate() { self.toggle(g, y + i as f32 * ROW, self.t(he, en), self.t(he2, en2), Want::Seek(i as u8), s.seeks[i]) }
        y += 5.0 * ROW;
        let (x, at) = self.start();
        g.text(self.t("מה שכותבים בחיפוש לא נשמר ולא יוצא מהמחשב.", "What you write here is not kept and does not leave the computer."), x + if self.he { -4.0 } else { 4.0 }, y + 20.0, 12.5, 400, MUTE, at, 520.0);
        y + 30.0
    }
    /// The widgets of the desktop: whether, and which.
    fn wall(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        self.title(g, self.t("ווידג׳טים", "Widgets"));
        let (mut y, s) = (78.0, &f.set);
        self.group(g, y, 1);
        self.toggle(g, y, self.t("ווידג׳טים על שולחן העבודה", "Widgets on the desktop"), self.t("נעלמים במצב משחק ומחזירים את הזיכרון", "Gone in game mode, and their memory with them"), Want::Wall, s.wall);
        y += ROW + 28.0;
        self.head(g, y - 8.0, self.t("מה מופיע", "What shows"));
        let (name, over) = (self.t("סדר מחדש", "Tidy up"), self.hover == Some(Want::Tidy));
        let (w, x) = { let w = g.width(name, 12.5, 600) + 24.0; (w, self.end(0.0, w)) };
        g.bar(x, y - 20.0, w, 25.0, 12.5, white(if over { 0.18 } else { 0.10 }));
        g.text(name, x + w / 2.0, y - 7.5, 12.5, 600, INK, At::Mid, w);
        self.hits.push((Want::Tidy, [x, y - 22.0, w, 29.0]));
        y += 8.0;
        let (w, h) = ((self.r - self.l - 30.0) / 4.0, 82.0);
        for (i, k) in noon::widget::KINDS.iter().enumerate() {
            let (x, y, want) = (self.x((i % 4) as f32 * (w + 10.0), w), y + (i / 4) as f32 * (h + 10.0), Want::Cell(i as u8));
            let on = f.cells[i];
            // Those that were chosen are remembered while all are off, but nothing shines then.
            let v = self.knob(want, on);
            g.tile(x, y, w, h, 18.0, white(if self.hover == Some(want) { 0.10 } else { 0.055 }));
            g.tile(x, y, w, h, 18.0, fade(if s.wall { WHITE } else { hex(0x8d919d, 1.0) }, v));
            let ink = blend(hex(0xc3c6cf, 1.0), DARK, v);
            g.icon(k.icon(), x + w / 2.0 - 11.0, y + 17.0, 22.0, ink, false);
            g.text(k.name(self.he), x + w / 2.0, y + 59.0, 14.0, 600, ink, At::Mid, w - 12.0);
            self.hits.push((want, [x, y, w, h]));
        }
        y += 2.0 * (h + 10.0) + 6.0;
        self.group(g, y, 2);
        self.pick(g, y, self.t("צבע מהרקע", "Wallpaper colour"), self.t("מתחלף לבד יחד איתו", "Changes along with it"), &[(self.t("ווידג׳טים והאי", "Widgets, island"), Want::Hue(0), s.hue == 0), (self.t("רק ווידג׳טים", "Widgets"), Want::Hue(1), s.hue == 1), (self.t("בלי", "Off"), Want::Hue(2), s.hue == 2)]);
        y += ROW;
        self.toggle(g, y, self.t("גם השעון הגדול מקבל גוון", "The big clock too"), self.t("בלי זה הוא נשאר לבן", "Otherwise it stays white"), Want::HueClock, s.hue_clock && s.hue < 2);
        y += ROW;
        self.small(g, y + 20.0, self.t("גוררים לכל מקום, והם נצמדים לשוליים ולשכנים. לחיצה משנה גודל.", "Drag them anywhere: they snap to edges and neighbours. A click changes the size."));
        y + 34.0
    }
    /// Small words below a group.
    fn small(&self, g: &Gfx, y: f32, w: &str) { let (x, at) = self.start(); g.text(w, x + if self.he { -4.0 } else { 4.0 }, y, 12.5, 400, MUTE, at, self.r - self.l - 8.0); }
    fn order(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        self.title(g, self.t("עמודים", "Pages"));
        self.head(g, 80.0, self.t("גוררים כדי לסדר. העין מסתירה עמוד מהאי", "Drag to arrange. The eye hides a page"));
        let (y, w, h, s) = (94.0, (self.r - self.l - 20.0) / 3.0, 46.0, &f.set);
        let there = |p: Page| s.there(p);
        let mut last = None;
        for (i, p) in s.order.all.iter().enumerate() {
            let n = model::PAGES.iter().position(|q| q == p).unwrap_or(0) as u8;
            let (x, y, lift, eye) = (self.x((i % 3) as f32 * (w + 10.0), w), y + (i / 3) as f32 * (h + 9.0), Want::Lift(n), Want::Eye(n));
            let on = there(*p) && !s.order.hides(*p);
            if self.lifted == Some(lift) { g.dashed(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 15.0, 1.5, white(0.2)); last = Some((*p, on)) } else { self.cell(g, x, y, w, h, *p, on, matches!(self.hover, Some(o) if o == lift || o == eye || o == Want::Sign(n)), false) }
            self.hits.push((lift, [x, y, w, h]));
            if *p != Page::Home {
                let ex = if self.he { x + 5.0 } else { x + w - 41.0 };
                if self.hover == Some(eye) && self.lifted.is_none() { g.dot(ex + 18.0, y + h / 2.0, 17.0, white(0.12)) }
                if self.lifted != Some(lift) { g.icon(if on { "eye" } else { "eye-off" }, ex + 9.5, y + h / 2.0 - 8.5, 17.0, if self.hover == Some(eye) { INK } else { MUTE }, false) }
                self.hits.push((eye, [ex, y + 4.0, 36.0, h - 8.0]));
            }
        }
        let y = y + s.order.all.len().div_ceil(3) as f32 * (h + 9.0) + 14.0;
        self.head(g, y, self.t("מה מופיע בבית, עד שלושה", "What Home shows, three at most"));
        let y = y + 14.0;
        for (i, t) in TILES.iter().enumerate() {
            let (name, icon) = match t { Tile::Song => (self.t("השיר", "The song"), "music"), Tile::Date => (self.t("תאריך", "The date"), "calendar"), Tile::Next => (self.t("פגישות", "Meetings"), "video"), Tile::Todo => (self.t("משימות", "Tasks"), "list-todo"), Tile::Sky => (self.t("מזג אוויר", "Weather"), "cloud-sun"), Tile::Volume => (self.t("ווליום", "Volume"), "volume-2") };
            let (x, y, want) = (self.x((i % 3) as f32 * (w + 10.0), w), y + (i / 3) as f32 * (h + 1.0), Want::Tile(i as u8));
            let (h, on) = (h - 8.0, s.tiles.all().iter().position(|o| o == t));
            let v = self.knob(want, on.is_some());
            g.tile(x, y, w, h, 15.0, white(if self.hover == Some(want) || on.is_some_and(|n| self.hover == Some(Want::Swap(n as u8))) { 0.10 } else { 0.055 }));
            g.tile(x, y, w, h, 15.0, fade(WHITE, v));
            let ink = blend(hex(0xc3c6cf, 1.0), DARK, v);
            g.icon(icon, if self.he { x + w - 13.0 - 17.0 } else { x + 13.0 }, y + h / 2.0 - 8.5, 17.0, ink, false);
            g.text(name, if self.he { x + w - 39.0 } else { x + 39.0 }, y + h / 2.0, 14.0, 600, ink, if self.he { At::Right } else { At::Left }, w - 70.0);
            if let Some(n) = on { let cx = if self.he { x + 20.0 } else { x + w - 20.0 }; g.dot(cx, y + h / 2.0, 9.5, fade(SUN, v)); g.text(&(n + 1).to_string(), cx, y + h / 2.0, 12.0, 700, fade(DARK, v), At::Mid, 20.0); }
            self.hits.push((want, [x, y, w, h]));
        }
        let y = y + 2.0 * (h + 1.0) + 10.0;
        self.group(g, y, 1);
        self.toggle(g, y, self.t("האי נפתח תמיד בבית", "Always opens at Home"), self.t("בלי זה הוא נפתח בעמוד האחרון שהיית בו", "Otherwise at the page you were on last"), Want::Home, s.home);
        // The one that is held is above all others.
        if let Some((p, on)) = last { let (x, y) = (self.at.0 - w / 2.0, self.at.1 - h / 2.0); g.tile(x - 3.0, y + 1.0, w + 6.0, h + 7.0, 18.0, [0.0, 0.0, 0.0, 0.35]); g.tile(x, y, w, h, 16.0, hex(0x33261f, 1.0)); self.cell(g, x, y, w, h, p, on, false, true); g.frame(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 15.0, 2.0, SUN) }
        y + ROW
    }
    /// A page of the island in the list of them.
    fn cell(&self, g: &mut Gfx, x: f32, y: f32, w: f32, h: f32, p: Page, on: bool, over: bool, lifted: bool) {
        let (icon, name) = self.sign(p);
        if !lifted { g.tile(x, y, w, h, 16.0, white(if over { 0.10 } else { 0.055 })) }
        let (cy, at) = (y + h / 2.0, |a: f32, s: f32| if self.he { x + w - a - s } else { x + a });
        g.icon("grip-vertical", at(7.0, 14.0), cy - 7.0, 14.0, white(if over || lifted { 0.6 } else { 0.32 }), false);
        let c = if on { INK } else { white(0.42) };
        g.icon(icon, at(26.0, 17.0), cy - 8.5, 17.0, c, false);
        g.text(name, at(52.0, 0.0), cy, 14.0, 600, c, if self.he { At::Right } else { At::Left }, w - 52.0 - 42.0);
    }
    /// The sign and the name of a page of the island.
    fn sign(&self, p: Page) -> (&'static str, &'static str) {
        match p { Page::Home => ("house", self.t("בית", "Home")), Page::Music => ("music", self.t("מוזיקה", "Music")), Page::Focus => ("timer", self.t("מיקוד", "Focus")), Page::Cal => ("calendar-days", self.t("יומן", "Calendar")), Page::Todo => ("list-todo", self.t("משימות", "Tasks")), Page::Used => ("gauge", self.t("זמן מסך", "Screen time")), Page::Tally => ("droplets", self.t("מים והוצאות", "Water, money")), Page::Notes => ("sticky-note", self.t("פתקים", "Notes")), Page::Read => ("scroll-text", self.t("טלפרומפטר", "Teleprompter")), Page::Sky => ("cloud-sun", self.t("מזג אוויר", "Weather")), Page::Shelf | Page::Peek => ("archive", self.t("קבצים", "Files")), Page::Clips => ("clipboard-list", self.t("העתקות", "Copied")), Page::Sound => ("volume-2", self.t("צליל", "Sound")), Page::Find | Page::Hue => ("search", self.t("חיפוש", "Search")) }
    }
    /// Pages elsewhere, side by side at the reading end of a row.
    fn links(&mut self, g: &Gfx, y: f32, name: &str, sub: &str, of: &[(&str, Want)]) {
        self.words(g, y, name, sub, 230.0);
        let mut a = 12.0;
        for (name, want) in of.iter().rev() {
            let w = g.width(name, 13.0, 600) + 24.0;
            let x = self.end(a, w);
            g.bar(x, y + 12.0, w, ROW - 24.0, 15.0, white(if self.hover == Some(*want) { 0.20 } else { 0.10 }));
            g.text(name, x + w / 2.0, y + ROW / 2.0, 13.0, 600, INK, At::Mid, w);
            self.hits.push((*want, [x, y + 8.0, w, ROW - 16.0]));
            a += w + 7.0;
        }
    }
    fn day(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        let s = f.set;
        self.title(g, self.t("יומן", "Calendar"));
        let mut y = 76.0;
        let n = f.cals.len();
        self.group(g, y, if s.cal { 5 + n } else { 1 });
        self.toggle(g, y, self.t("יומן באי", "Calendar on the island"), self.t("עם הפגישות מ-Google, Outlook או iCloud. לקריאה בלבד", "With meetings from Google, Outlook or iCloud. Only read"), Want::Cal, s.cal);
        if s.cal {
            y += ROW;
            for (i, (name, colour, ok, failed)) in f.cals.iter().enumerate() {
                let at = if *ok > 0 { noon::tasks::clock(*ok) } else { String::new() };
                let sub = match (self.he, *ok > 0, *failed) { (true, true, true) => format!("אין תשובה כרגע. מוצג מה שנקרא ב-{at}"), (_, true, true) => format!("No answer right now. Showing what was read at {at}"), (true, true, _) => format!("מחובר, נקרא ב-{at}"), (_, true, _) => format!("Connected, read at {at}"), (true, _, true) => "הקישור לא נקרא. ננסה שוב עוד מעט".into(), (_, _, true) => "The link could not be read. Will try again soon".into(), (true, ..) => "נקרא עכשיו…".into(), _ => "Reading it now…".into() };
                let (x, at) = self.start();
                let d = if self.he { -1.0 } else { 1.0 };
                g.dot(x + d * 24.0, y + ROW / 2.0, 6.0, hex(*colour, 1.0));
                g.text(if name.is_empty() { self.t("היומן שלי", "My calendar") } else { name }, x + d * 42.0, y + 19.0, 14.5, 600, INK, at, 280.0);
                g.text(&sub, x + d * 42.0, y + 37.5, 12.5, 400, if *failed { hex(0xffb1a5, 1.0) } else { MUTE }, at, 320.0);
                self.button(g, y, self.t("הסר", "Remove"), Want::Part(i as u8), false);
                y += ROW;
            }
            self.words(g, y, if n == 0 { self.t("חיבור יומן", "Connect a calendar") } else { self.t("עוד יומן", "Another calendar") }, f.why.unwrap_or(self.t("מעתיקים את הקישור הסודי שלו ולוחצים כאן", "Copy its secret link, then press here")), 330.0);
            self.button(g, y, self.t("הדבק קישור", "Paste the link"), Want::Paste, n == 0);
            y += ROW;
            self.links(g, y, self.t("איפה הקישור?", "Where is the link?"), self.t("נפתח בדפדפן", "Opens in the browser"), &[("Google", Want::Site(0)), ("Outlook", Want::Site(1)), ("iCloud", Want::Site(2))]);
            y += ROW;
            self.pick(g, y, self.t("איך היומן נראה", "How it looks"), "", &[(self.t("חודש ויום", "Month and day"), Want::Week(false), !s.week), (self.t("שבוע", "Week"), Want::Week(true), s.week)]);
            y += ROW;
            self.toggle(g, y, self.t("התראה 5 דקות לפני פגישה", "A word 5 minutes before a meeting"), self.t("עם כפתור הצטרפות ל-Zoom, Meet ו-Teams", "With a button to join on Zoom, Meet or Teams"), Want::Meet, s.meet);
            y += ROW;
            for l in [self.t("\u{200f}Google: הגדרות היומן שלך, ואז ״כתובת סודית בפורמט iCal״.", "Google: the settings of your calendar, then “Secret address in iCal format”."), self.t("\u{200f}Outlook: ״פרסום לוח שנה״, ואז קישור ה-ICS.", "Outlook: “Publish a calendar”, then its ICS link."), self.t("\u{200f}iCloud: שיתוף היומן כיומן ציבורי. מי שיש לו את הקישור יכול לראות.", "iCloud: share it as a public calendar. Whoever has the link can see it.")] { y += 18.5; self.small(g, y, l) }
        } else { return y + ROW }
        y += 38.0;
        self.head(g, y, self.t("לוח עברי", "Hebrew calendar"));
        y += 14.0;
        self.group(g, y, if !s.heb { 1 } else if !s.rests { 2 } else { 3 + self.towns(f).1 });
        self.toggle(g, y, self.t("תאריך עברי וחגים בלוח", "Hebrew dates and feasts"), self.t("מתחת לכל יום, והחג הבא", "Under each day, and which feast is next"), Want::Heb, s.heb);
        y += ROW;
        if s.heb {
            self.toggle(g, y, self.t("כניסת שבת וחג ויציאתם", "When Shabbat and feasts begin and end"), self.t("לפי השמש בעיר שלך, בחישוב במחשב הזה", "By the sun in your city, worked out on this computer"), Want::Rests, s.rests);
            y += ROW;
            if s.rests {
                y = self.town(g, f, y);
                self.toggle(g, y, self.t("הודעה חצי שעה לפני הכניסה", "A word half an hour before"), "", Want::Eve, s.eve);
                y += ROW;
            }
        }
        y
    }
    fn todo(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        let s = f.set;
        self.title(g, self.t("משימות ומזג אוויר", "Tasks and weather"));
        self.head(g, 80.0, self.t("משימות", "Tasks"));
        let mut y = 94.0;
        self.group(g, y, if s.todo { 3 } else { 1 });
        self.toggle(g, y, self.t("משימות ותזכורות", "Tasks and reminders"), self.t("כותבים בחופשיות: מחר ב-9 להתקשר למוסך", "In plain words: call the garage tomorrow at 9"), Want::Todo, s.todo);
        y += ROW;
        if s.todo {
            self.toggle(g, y, self.t("תזכורת יורדת מהאי", "Reminders come down"), self.t("עם ״בוצע״ או דחייה ב-10 דקות", "With “Done” or ten more minutes"), Want::Mind, s.mind);
            self.toggle(g, y + ROW, self.t("קיצור Ctrl+Alt+T", "Shortcut Ctrl+Alt+T"), if f.task_free { self.t("משימה חדשה מכל תוכנה", "A new task from any program") } else { self.t("תוכנה אחרת כבר משתמשת בקיצור הזה", "Another program already uses this shortcut") }, Want::TodoKey, s.todo_key);
            y += 2.0 * ROW;
            self.small(g, y + 18.5, self.t("המשימות נשמרות רק במחשב הזה.", "Tasks are kept only on this computer."));
            y += 18.5;
        }
        y += 38.0;
        self.head(g, y, self.t("מזג אוויר", "Weather"));
        y += 14.0;
        self.group(g, y, if s.sky { 2 + self.towns(f).1 } else { 1 });
        self.toggle(g, y, self.t("מזג אוויר באי", "Weather on the island"), self.t("עכשיו, לפי שעה ולשבוע", "Now, by the hour and for the week"), Want::Sky, s.sky);
        y += ROW;
        if s.sky {
            y = self.town(g, f, y);
            self.toggle(g, y, self.t("התראה לפני שמתחיל גשם", "A word before it rains"), "", Want::Wet, s.wet);
            y += ROW;
            let (x, at) = self.start();
            let want = Want::Site(3);
            let over = self.hover == Some(want);
            let l = g.text(self.t("התחזית מ-Open-Meteo.com", "The forecast is by Open-Meteo.com"), x + if self.he { -4.0 } else { 4.0 }, y + 18.5, 12.5, 400, if over { INK } else { MUTE }, at, 400.0);
            self.hits.push((want, [if self.he { x - 4.0 - l } else { x + 4.0 }, y + 8.0, l, 22.0]));
            y += 28.0;
        }
        y
    }
    fn used(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        let s = &f.set;
        self.title(g, self.t("זמן מסך ועומס", "Screen time and load"));
        self.head(g, 80.0, self.t("זמן מסך", "Screen time"));
        let mut y = 94.0;
        self.group(g, y, if f.counted { 3 } else { 2 });
        self.toggle(g, y, self.t("כמה זמן בכל תוכנה", "How long in each program"), self.t("רק מה שבחזית, ורק כשאתם מול המסך", "Only what is in front, and only while you are there"), Want::Screen, s.screen);
        y += ROW;
        self.pick(g, y, self.t("תזכורת להפסקה", "A word about a rest"), self.t("אחרי זמן רצוף מול המסך", "After so long without one"), &[(self.t("כבוי", "Off"), Want::Breaks(0), s.breaks == 0), (self.t("45 דק׳", "45 min"), Want::Breaks(45), s.breaks == 45), (self.t("שעה", "1 hour"), Want::Breaks(60), s.breaks == 60), (self.t("שעה וחצי", "1½ hours"), Want::Breaks(90), s.breaks == 90)]);
        y += ROW;
        if f.counted {
            self.words(g, y, self.t("מה שנספר עד עכשיו", "What was counted so far"), self.t("נמחק לבד אחרי שבוע", "Goes by itself after a week"), 300.0);
            self.button(g, y, self.t("מחק עכשיו", "Delete now"), Want::Forget, false);
            y += ROW;
        }
        self.small(g, y + 19.0, self.t("נשמר מוצפן, במחשב הזה בלבד.", "Kept encrypted, on this computer only."));
        y += 57.0;
        self.head(g, y, self.t("עומס המחשב", "The load of the computer"));
        y += 14.0;
        self.group(g, y, 1);
        self.toggle(g, y, self.t("מעבד, זיכרון, דיסק ורשת", "Processor, memory, disk and network"), self.t("נמדד רק כשהעמוד פתוח באי", "Measured only while the page is open"), Want::Gauge, s.gauge);
        y + ROW
    }
    fn tally(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        let s = &f.set;
        self.title(g, self.t("מים והוצאות", "Water and expenses"));
        self.head(g, 80.0, self.t("מים", "Water"));
        let mut y = 94.0;
        self.group(g, y, if s.water { 3 } else { 1 });
        self.toggle(g, y, self.t("כוסות מים", "Cups of water"), self.t("עמוד באי, לחיצה אחת לכל כוס", "A page in the island, one click for a cup"), Want::Water, s.water);
        y += ROW;
        if s.water {
            self.pick(g, y, self.t("כמה ביום", "How many a day"), "", &[6, 8, 10, 12].map(|n| (["6", "8", "10", "12"][(n as usize - 6) / 2], Want::Goal(n), s.goal == n)));
            y += ROW;
            self.toggle(g, y, self.t("תזכורת עדינה", "A gentle word"), self.t("אחרי שעתיים בלי לשתות", "After two hours without a cup"), Want::Drink, s.drink);
            y += ROW;
        }
        y += 32.0;
        self.head(g, y, self.t("הוצאות", "Expenses"));
        y += 14.0;
        self.group(g, y, if f.spent { 3 } else { 1 });
        self.toggle(g, y, self.t("רישום מהיר", "Written down in a moment"), self.t("כותבים באי \"קפה 18\" ו-Enter", "Write \"coffee 18\" in the island, then Enter"), Want::Money, s.money);
        y += ROW;
        if f.spent {
            self.words(g, y, self.t("קובץ ל-Excel", "A file for Excel"), if f.saved { self.t("נשמר בתיקיית המסמכים", "It is in your documents") } else { self.t("כל מה שנרשם, לפי תאריך וסוג", "Everything, by date and kind") }, 300.0);
            self.button(g, y, self.t("שמור קובץ", "Save a file"), Want::Table, false);
            y += ROW;
            self.words(g, y, self.t("מחיקת ההוצאות", "Delete the expenses"), if f.sure { self.t("אי אפשר לבטל את זה", "This cannot be undone") } else { "" }, 300.0);
            self.button(g, y, if f.sure { self.t("כן, מחק הכול", "Yes, delete all") } else { self.t("מחק", "Delete") }, Want::Empty, f.sure);
            y += ROW;
        }
        self.small(g, y + 19.0, self.t("ההוצאות נשמרות מוצפנות, במחשב הזה בלבד, ונמחקות לבד אחרי שנה ועוד חודש.", "Kept encrypted, on this computer only, and gone after thirteen months."));
        y + 38.0
    }
    /// Whether the city is being chosen, and in how many lines.
    fn towns(&self, f: &Facts) -> (bool, usize) {
        let writes = f.place.is_none() || self.typing || f.places.is_some() || f.searching || !self.city.text.is_empty();
        (writes, 1 + if writes { f.places.as_ref().map_or(0, |p| p.len().max(1)) } else { 0 })
    }
    /// The city, for the weather and for when days of rest begin there: as it was chosen, or a line to write its name in and what was found.
    fn town(&mut self, g: &mut Gfx, f: &Facts, mut y: f32) -> f32 {
        let writes = self.towns(f).0;
        match &f.place {
            Some(p) if !writes => { self.told(g, y, p, if f.dim { self.t("התחזית לא נקראה. ננסה שוב עוד מעט", "The forecast could not be read. Will try again soon") } else { self.t("בלי מעקב אחרי המיקום. רק העיר נשלחת", "Your location is not followed. Only the city is sent") }, 330.0, f.dim); self.button(g, y, self.t("עיר אחרת", "Another city"), Want::City, false) }
            _ => {
                let word = if f.searching { self.t("מחפש…", "Looking…") } else { self.t("חיפוש", "Search") };
                self.button(g, y, word, Want::Search, true);
                let bw = g.width(word, 13.5, 600) + 30.0;
                let w = self.r - self.l - bw - 34.0;
                let x = self.x(12.0, w);
                self.line(g, [x, y + 9.0, w, ROW - 18.0], &self.city.clone(), self.typing, "map-pin", self.t("שם העיר", "Name of the city"), false);
                self.hits.push((Want::City, [x, y + 5.0, w, ROW - 10.0]));
            }
        }
        y += ROW;
        if writes && let Some(p) = &f.places {
            if p.is_empty() { self.words(g, y, self.t("לא מצאתי עיר כזאת", "No such city was found"), self.t("אפשר לנסות גם באנגלית", "Try another spelling"), 330.0); y += ROW }
            for (i, (name, area)) in p.iter().enumerate() {
                let want = Want::Place(i as u8);
                if self.hover == Some(want) { g.tile(self.l + 4.0, y + 4.0, self.r - self.l - 8.0, ROW - 8.0, 14.0, white(0.07)) }
                self.words(g, y, name, area, 380.0);
                g.icon("map-pin", self.end(20.0, 17.0), y + ROW / 2.0 - 8.5, 17.0, if self.hover == Some(want) { SUN } else { white(0.3) }, false);
                self.hits.push((want, [self.l, y, self.r - self.l, ROW]));
                y += ROW;
            }
        }
        y
    }
    /// Every background, and nothing else: a press puts it on the desktop, the pencil on it opens the editor.
    fn desk(&mut self, g: &mut Gfx, f: &Facts, all: &[Small], list: &[&'static scene::Scene], size: Option<u8>) -> f32 {
        self.title(g, self.t("שולחן העבודה", "Desktop"));
        let a = self.flick(g, 0.0, 74.0, self.t("שעון גדול", "Big clock"), Want::Desk, f.there.is_some());
        let a = if f.aimed == 0 { self.flick(g, a + 22.0, 74.0, self.t("זז עם העכבר", "Follows the mouse"), Want::Motion, f.set.motion) } else { a };
        self.flick(g, a + 22.0, 74.0, self.t("מתחלפים לבד", "Slideshow"), Want::Cycle, f.set.cycle);
        if f.screens.len() > 1 {
            let mut a = 0.0;
            for (id, he, en) in &f.screens { a = self.pill(g, a, 114.0, "monitor", if self.he { he } else { en }, Want::On(*id), f.aimed == *id) }
            // What this screen shows, on all of them with one press.
            self.other(g, 114.0, a, if f.every { "check" } else { "copy" }, self.t("כל המסכים", "All screens"), Want::Every, !f.every);
        }
        if f.set.cycle {
            let y = f.ways() + 2.0;
            self.group(g, y, 2);
            self.words(g, y, self.t("רקע חדש כל", "Another one every"), &f.ring.next, 200.0);
            self.stepper(g, y, &noon::cycle::name(f.set.every, self.he), f.set.every);
            let (n, only) = (f.ring.many, f.set.only);
            let many = if n == 0 && only && scene::kept().is_empty() { self.t("הרשימה עוד ריקה", "Your list is still empty").to_string() } else if n < 2 { self.t("צריך לסמן לפחות שניים", "Tick at least two").into() } else if self.he { format!("{n} משתתפים, {}", if only { "לפי הסדר" } else { "בסדר מעורבב" }) } else { format!("{n} take turns, {}", if only { "one after the other" } else { "in mixed order" }) };
            self.toggle(g, y + ROW, self.t("רק מהרשימה שלי", "Only from my list"), &many, Want::Only, only);
        }
        // All there is, or what the user kept.
        let y = f.tabs();
        let n = scene::kept().len();
        let mine = format!("{}{}", self.t("הרשימה שלי", "My list"), if n > 0 { format!("  {n}") } else { String::new() });
        let a = self.pill(g, 0.0, y, "image", self.t("כל הרקעים", "All backgrounds"), Want::Mine(false), !f.ring.mine);
        let a = self.pill(g, a, y, "bookmark", &mine, Want::Mine(true), f.ring.mine);
        let ids = || list.iter().filter(|s| s.id != scene::NEW.id && !s.is_windows() && f.deep != Some(**s));
        if f.ticks() && ids().next().is_some() { let all = ids().all(|s| f.ring.cycle.takes(s.id)); self.other(g, y, a, if all { "x" } else { "check" }, if all { self.t("ניקוי הסימון", "Tick none") } else { self.t("סימון הכול", "Tick all") }, Want::Ticks, true) }
        let top = f.shelf();
        if let Some(n) = size { self.sizes(g, self.end(0.0, 108.0), 71.0, n) }
        let (cols, w) = shelf(self.r - self.l, size);
        let h = w * 9.0 / 16.0;
        for (i, s) in list.iter().enumerate() {
            // The first is what Windows shows, with the clock in it or on it.
            let pic = if i == 0 && !f.ring.mine { Pic::Own } else { Pic::of(s) };
            let (x, y, want, edit) = (self.x((i % cols) as f32 * (w + 10.0), w), top + (i / cols) as f32 * (h + 10.0), Want::Pic(pic), Want::Edit(pic));
            if s.id == scene::NEW.id { plus(g, [x, y, w, h], 13.0, self.hover == Some(Want::Fresh), self.t(s.he, s.en)); self.hits.push((Want::Fresh, [x, y, w, h])); continue }
            // One that was just pressed is the chosen one at once, before anything is done about it.
            // What else can be done with it: into the user's list or off it, and whether it takes its turn.
            let side = if f.ring.mine { Want::Unkeep(pic) } else { Want::Keep(pic) };
            let (tick, takes) = ((f.ticks() && pic != Pic::Own).then_some(Want::Tick(pic)), f.ring.cycle.takes(s.id));
            let going = self.going == Some(want) || self.going == Some(edit);
            let on = match self.going { Some(Want::Pic(_)) => going, _ => f.there == Some(pic) };
            let wait = going || on && if f.aimed == 0 { f.soon > 0 } else { f.coming };
            let pen = self.hover == Some(edit) || self.going == Some(edit);
            let (mark, tip) = (self.hover == Some(side) && !s.is_windows(), tick.is_some() && self.hover == tick);
            let over = pen || mark || tip || self.hover == Some(want);
            let seen = match all.get(i) { Some(Small::Here(_, _, v)) => *v, _ => 0.0 };
            if seen < 1.0 { g.tile(x, y, w, h, 13.0, white(0.08)) }
            if let Some(Small::Here(b, ..)) = all.get(i) { let a = g.alpha; g.alpha *= seen; g.photo(b, x, y, w, h, 13.0); g.alpha = a }
            if s.is_windows() { on_windows(g, x, y, w, h) }
            // Those that do not take part stand back a little.
            if let Some(t) = tick { let v = self.knob(t, takes); if v < 0.99 { g.tile(x, y, w, h, 13.0, [0.03, 0.035, 0.045, 0.50 * (1.0 - v)]) } }
            self.hits.push((want, [x, y, w, h]));
            let v = self.knob(want, on);
            if pen || mark || tip || over && !on {
                // What a press here does.
                g.tile(x, y, w, h, 13.0, [0.03, 0.035, 0.045, 0.34]);
                g.frame(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 12.0, 2.0, white(0.55 * (1.0 - v)));
                let n = if self.going == Some(edit) { self.t("נפתח", "Opening") } else if pen { self.t("עריכה", "Edit") } else if tip { if takes { self.t("משתתף", "Takes part") } else { self.t("לא משתתף", "Left out") } } else if mark && f.ring.mine { if f.ring.asks == Some(s.id) { self.t("להסיר?", "Take it off?") } else { self.t("הסרה", "Take off") } } else if mark { if f.ring.new == Some(s.id) { self.t("ברשימה", "In my list") } else { self.t("לרשימה שלי", "To my list") } } else { self.t("בחירה", "Choose") };
                let l = g.width(n, 13.0, 700) + 28.0;
                // Between the signs above it and the name below it, also on a small one.
                let top = y + (h / 2.0 - 15.0).max(35.0).min(h - 54.0);
                g.bar(x + (w - l) / 2.0, top, l, 27.0, 13.5, WHITE);
                g.text(n, x + w / 2.0, top + 13.5, 13.0, 700, DARK, At::Mid, l);
            }
            if over || on {
                let n = if pic == Pic::Own { self.t(scene::WINDOWS.he, scene::WINDOWS.en) } else { self.t(s.he, s.en) };
                let n = if wait && on { if f.soon < 2 { self.t("עובר לשולחן העבודה", "On its way") } else { self.t("לא ירד. מנסה שוב", "Failed. Trying again") } } else { n };
                let l = g.width(n, 11.5, 600).min(w - 26.0) + 16.0;
                g.bar(x + (w - l) / 2.0, y + h - 25.0, l, 19.0, 9.5, [0.03, 0.035, 0.045, 0.78]);
                g.text(n, x + w / 2.0, y + h - 15.5, 11.5, 600, INK, At::Mid, w - 24.0);
                // The pencil: on whatever the mouse is over, and always on the chosen one.
                let px = if self.he { x + 7.0 } else { x + w - 37.0 };
                g.dot(px + 15.0, y + 20.0, 14.0, if pen { WHITE } else { [0.03, 0.035, 0.045, 0.78] });
                g.icon("pencil", px + 7.5, y + 12.5, 15.0, if pen { DARK } else { INK }, false);
                // Beside it the user's list.
                if !s.is_windows() {
                    let qx = px + if self.he { 32.0 } else { -32.0 };
                    let (sure, new) = (f.ring.asks == Some(s.id), f.ring.new == Some(s.id));
                    g.dot(qx + 15.0, y + 20.0, 14.0, if f.ring.mine && sure { hex(0xff6b5e, 1.0) } else if new { GREEN } else if mark { WHITE } else { [0.03, 0.035, 0.045, 0.78] });
                    if !f.ring.mine && f.ring.busy == Some(s.id) { g.dot(qx + 15.0, y + 20.0, 14.0, [0.03, 0.035, 0.045, 0.9]); self.wheel(g, qx + 15.0, y + 20.0, 6.5, 1.5) }
                    else { g.icon(if f.ring.mine { "trash-2" } else if new { "check" } else { "bookmark" }, qx + 7.5, y + 12.5, 15.0, if mark || sure || new { DARK } else { INK }, false) }
                    self.hits.push((side, [qx - 1.0, y, 32.0, 38.0]));
                }
                self.hits.push((edit, [px - 4.0, y, 36.0, 38.0]));
            }
            if let Some(t) = tick {
                let (cx, v) = (if self.he { x + w - 20.0 } else { x + 20.0 }, self.knob(t, takes));
                g.dot(cx, y + 20.0, 11.5, [0.03, 0.035, 0.045, 0.62]);
                g.frame(cx - 10.5, y + 9.5, 21.0, 21.0, 10.5, 1.8, white(if self.hover == Some(t) { 0.95 } else { 0.6 } * (1.0 - v)));
                if v > 0.01 { g.dot(cx, y + 20.0, 11.0, fade(GREEN, v)); let a = g.alpha; g.alpha *= v; g.icon("check", cx - 7.0, y + 13.0, 14.0, DARK, false); g.alpha = a }
                self.hits.push((t, [cx - 20.0, y, 40.0, 38.0]));
            }
            if v > 0.01 { g.frame(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 12.0, 2.5, fade(SUN, v)) }
            if wait && !pen {
                g.dot(x + w / 2.0, y + h * 0.40, 19.0, [0.03, 0.035, 0.045, 0.72]);
                self.spin(g, x + w / 2.0, y + h * 0.40);
            }
        }
        if list.is_empty() {
            // What it is for, and how something comes into it.
            g.tile(self.l, top, self.r - self.l, 176.0, 18.0, white(0.04));
            let x = (self.l + self.r) / 2.0;
            g.dot(x, top + 48.0, 22.0, white(0.09));
            g.icon("bookmark", x - 11.0, top + 37.0, 22.0, SUN, false);
            g.text(self.t("כאן נשמרים הרקעים שסידרת", "Backgrounds you made are kept here"), x, top + 96.0, 15.0, 700, INK, At::Mid, self.r - self.l - 40.0);
            g.text(self.t("כל אחד עם השעון, הצבעים והטקסטים שלו", "Each with its clock, colours and words"), x, top + 121.0, 13.0, 400, MUTE, At::Mid, self.r - self.l - 40.0);
            g.text(self.t("הסימנייה על רקע, או “לרשימה שלי” בעריכה", "The bookmark on a background, or “To my list” while editing"), x, top + 143.0, 13.0, 400, MUTE, At::Mid, self.r - self.l - 40.0);
            return top + 176.0;
        }
        top + list.len().div_ceil(cols) as f32 * (h + 10.0) - 10.0
    }
    /// One of a few that belong together, with its sign, `a` from the reading start. Returns where the next one begins.
    #[allow(clippy::too_many_arguments)]
    fn pill(&mut self, g: &mut Gfx, a: f32, y: f32, icon: &'static str, n: &str, want: Want, on: bool) -> f32 {
        let w = g.width(n, 13.0, 600) + 46.0;
        let (x, v) = (self.x(a, w), self.knob(want, on));
        g.bar(x, y, w, 32.0, 16.0, white(if self.hover == Some(want) { 0.13 } else { 0.07 }));
        if v > 0.01 { g.bar(x, y, w, 32.0, 16.0, fade(WHITE, v)) }
        let c = if on { DARK } else { INK };
        g.icon(icon, if self.he { x + w - 28.0 } else { x + 12.0 }, y + 8.0, 16.0, c, false);
        g.text(n, if self.he { x + w - 34.0 } else { x + 34.0 }, y + 16.0, 13.0, 600, c, if self.he { At::Right } else { At::Left }, w);
        self.hits.push((want, [x, y, w, 32.0]));
        a + w + 8.0
    }
    /// Something to do with all of them at once, at the reading end of the same line; only its sign when `a` leaves no room. `can`: there is something to do.
    #[allow(clippy::too_many_arguments)]
    fn other(&mut self, g: &mut Gfx, y: f32, a: f32, icon: &'static str, n: &str, want: Want, can: bool) {
        let (w, room) = (g.width(n, 13.0, 600) + 46.0, self.r - self.l - a);
        let (w, over) = (if w > room { 40.0 } else { w }, self.hover == Some(want) && can);
        let x = self.end(0.0, w);
        g.frame(x + 0.75, y + 0.75, w - 1.5, 30.5, 15.25, 1.5, if !can { white(0.10) } else if over { SUN } else { white(0.24) });
        if over { g.bar(x, y, w, 32.0, 16.0, fade(SUN, 0.14)) }
        let c = if can { INK } else { MUTE };
        g.icon(icon, if self.he { x + w - 28.0 } else { x + 12.0 }, y + 8.0, 16.0, c, false);
        if w > 40.0 { g.text(n, if self.he { x + w - 34.0 } else { x + 34.0 }, y + 16.0, 13.0, 600, c, if self.he { At::Right } else { At::Left }, w); }
        self.hits.push((want, [x, y, w, 32.0]));
    }
    /// A time that can be made shorter or longer, and beside it the next one at once.
    fn stepper(&mut self, g: &mut Gfx, y: f32, n: &str, now: u16) {
        const WIDE: f32 = 178.0;
        let (x, h) = (self.end(12.0, WIDE), ROW - 20.0);
        g.bar(x, y + 10.0, WIDE, h, h / 2.0, white(0.09));
        g.text(n, x + WIDE / 2.0, y + ROW / 2.0, 14.0, 600, INK, At::Mid, WIDE - 76.0);
        for (longer, icon) in [(false, "minus"), (true, "plus")] {
            let (want, can) = (Want::Sooner(longer), noon::cycle::step(now, longer) != now);
            let left = longer == self.he;
            let cx = if left { x + 20.0 } else { x + WIDE - 20.0 };
            if can { g.dot(cx, y + ROW / 2.0, 14.0, white(if self.hover == Some(want) { 0.24 } else { 0.12 })); self.hits.push((want, [cx - 20.0, y + 8.0, 40.0, ROW - 16.0])) }
            g.icon(icon, cx - 7.0, y + ROW / 2.0 - 7.0, 14.0, if can { INK } else { white(0.25) }, false);
        }
        let (want, cx) = (Want::Next, self.end(12.0 + WIDE + 10.0, 36.0) + 18.0);
        g.dot(cx, y + ROW / 2.0, 18.0, white(if self.hover == Some(want) { 0.20 } else { 0.09 }));
        g.icon(if self.he { "skip-back" } else { "skip-forward" }, cx - 7.5, y + ROW / 2.0 - 7.5, 15.0, INK, false);
        self.hits.push((want, [cx - 20.0, y + 8.0, 40.0, ROW - 16.0]));
    }
    /// Something is on its way: eight dots, one after the other.
    fn spin(&mut self, g: &Gfx, x: f32, y: f32) { self.wheel(g, x, y, 9.5, 2.0) }
    fn wheel(&mut self, g: &Gfx, x: f32, y: f32, r: f32, dot: f32) {
        let turn = (self.now * 1.1).fract() as f32 * 8.0;
        for i in 0..8 {
            let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            g.dot(x + r * s, y - r * c, dot, white(0.20 + 0.80 * (1.0 - (turn - i as f32).rem_euclid(8.0) / 8.0).powi(2)));
        }
        self.busy = true;
    }
    /// A switch and its name in one short line, `a` from the reading start. Returns where it ends.
    fn flick(&mut self, g: &Gfx, a: f32, y: f32, name: &str, want: Want, on: bool) -> f32 {
        let w = g.width(name, 13.5, 600);
        self.switch(g, self.x(a, 42.0), y, want, on);
        g.text(name, self.x(a + 50.0, 0.0), y + 12.5, 13.5, 600, if self.hover == Some(want) { WHITE } else { INK }, if self.he { At::Right } else { At::Left }, w + 4.0);
        self.hits.push((want, [self.x(a, w + 54.0), y - 5.0, w + 54.0, 35.0]));
        a + 50.0 + w
    }
    fn idle(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        self.title(g, self.t("מסך המתנה", "Idle screen"));
        let s = f.set;
        self.group(g, 76.0, 2);
        self.toggle(g, 76.0, self.t("שעון גדול כשאף אחד לא ליד המחשב", "A big clock while nobody is here"), self.t("נעלם בתנועה הראשונה, ולא מופיע באמצע סרט או שיחה", "Gone at the first touch, and never during a film or a call"), Want::Wait, s.wait);
        self.pick(g, 76.0 + ROW, self.t("אחרי כמה דקות", "After how many minutes"), "", &[0u8, 1, 2, 3].map(|n| (["5", "10", "20", "30"][n as usize], Want::WaitAfter(n), s.wait_after == n)));
        let y = 76.0 + 2.0 * ROW + 20.0;
        self.head(g, y + 4.0, self.t("איך הוא נראה", "How it looks"));
        let (y, he) = (y + 22.0, self.he);
        for (i, (h, e)) in [("זריחה", "Sunrise"), ("קלפים", "Cards"), ("שעון בלבד", "Only the clock")].into_iter().enumerate() {
            self.choice(g, i, y, self.t(h, e), Want::WaitLook(i as u8), s.wait_look == i as u8, |g, x, y, w, h| if let Some(b) = g.kept(1 << 24 | (i as u32) << 1 | he as u32, || crate::idle::sample(i as u8, 480, (480.0 * h / w) as u32, he, 20)) { g.photo(&b, x, y, w, h, 13.0) });
        }
        let y = y + PICTURE + 30.0 + 16.0;
        self.group(g, y, 2);
        self.toggle(g, y, self.t("השעון זז קצת כל דקה", "The clock moves a little every minute"), self.t("שומר על מסכי OLED", "Spares OLED screens"), Want::WaitMoves, s.wait_moves);
        self.words(g, y + ROW, self.t("לראות אותו עכשיו", "See it now"), self.t("תנועה של העכבר או מקש מחזירים", "Move the mouse or press a key to come back"), 330.0);
        self.button(g, y + ROW, self.t("הצג", "Show"), Want::WaitNow, false);
        y + 2.0 * ROW + 16.0
    }
    fn game(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
        self.title(g, self.t("מצב משחק", "Game mode"));
        let small = |s: &Self, g: &Gfx, y: f32, w: &str| { let (x, at) = s.start(); g.text(w, x + if s.he { -4.0 } else { 4.0 }, y, 12.5, 400, MUTE, at, 450.0); };
        let y = 76.0;
        self.group(g, y, 2);
        self.words(g, y, self.t("סוגר הכול ומפנה זיכרון", "Closes everything and frees memory"), self.t("נשאר רק סמל אפור ליד השעון של Windows. גם Ctrl+Alt+G", "Only a grey icon near the clock stays. Also Ctrl+Alt+G"), 330.0);
        self.button(g, y, self.t("הפעל", "Turn on"), Want::Game, true);
        self.toggle(g, y + ROW, self.t("לבד, כשמשחק נפתח", "By itself, when a game opens"), self.t("וחוזר לבד כשהמשחק נסגר", "And back by itself when the game closes"), Want::Games, f.set.game);
        let y = y + 2.0 * ROW + 16.0;
        let mut end = y + 16.0;
        if let Some((name, game)) = &f.games.last {
            end = y + ROW + 28.0;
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
            return y + ROW;
        }
        end
    }
    fn about(&mut self, g: &mut Gfx, f: &Facts) -> f32 {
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
        y + if f.startup.is_some() { 3.0 } else { 2.0 } * ROW
    }
}
const ROW: f32 = 56.0;
const PAGES: usize = 21;
/// The parts of the island: they stand under it in the list.
const ISLAND: std::ops::Range<usize> = 3..16;
/// Where the lines of the list are, for a window this high. `fold`: how much of the parts of the island is seen.
struct Rail { from: f32, main: f32, sub: f32, fold: f32 }
impl Rail {
    fn of(high: f32, big: bool, fold: f32) -> Self {
        // With all of them open it goes down to what is written below it, and no line moves when they close.
        let (from, main, sub, end) = if big { (100.0, 40.0, 30.0, 88.0) } else { (78.0, 28.5, 23.0, 51.0) };
        let k = ((high - from - end) / (main * (PAGES - ISLAND.len()) as f32 + sub * ISLAND.len() as f32)).clamp(0.7, 1.25);
        Self { from, main: main * k, sub: sub * k, fold }
    }
    fn open(page: usize) -> f32 { (page + 1 >= ISLAND.start && page < ISLAND.end) as u8 as f32 }
    /// Where a line begins and how high it is.
    fn at(&self, i: usize) -> (f32, f32) {
        let (n, parts) = (ISLAND.len() as f32, self.sub * self.fold);
        if ISLAND.contains(&i) { (self.from + ISLAND.start as f32 * self.main + (i - ISLAND.start) as f32 * parts, self.sub - 2.0) }
        else if i < ISLAND.start { (self.from + i as f32 * self.main, self.main - 3.0) }
        else { (self.from + (i as f32 - n) * self.main + n * parts, self.main - 3.0) }
    }
}
/// The page of the presets.
pub const PRESETS: usize = 1;
/// The page of the calendar, and the one of things to do and the weather.
pub const DAY: usize = 4;
pub const TODO: usize = 5;
/// The page that shows backgrounds.
pub const DESK: usize = 16;
/// The page of the widgets.
pub const WALL: usize = 17;
/// The page of the clock on the whole screen.
const IDLE: usize = 18;
const PICTURE: f32 = 86.0;
/// The large window: how wide the list of pages is, and how much lower the open one begins.
const RAIL: f32 = 252.0;
const DOWN: f32 = 40.0;
/// Where the name of a page ends.
const UNDER: f32 = 66.0;
/// The place where a new picture comes from.
pub fn plus(g: &mut Gfx, [x, y, w, h]: [f32; 4], round: f32, over: bool, name: &str) {
    g.tile(x, y, w, h, round, white(if over { 0.14 } else { 0.08 }));
    g.frame(x + 0.5, y + 0.5, w - 1.0, h - 1.0, round - 0.5, 1.0, white(if over { 0.4 } else { 0.16 }));
    let big = w > 200.0;
    let (cx, cy, d) = (x + w / 2.0, y + h * 0.40, if big { 22.0 } else { (h * 0.19).min(15.0) });
    g.dot(cx, cy, d, fade(SUN, if over { 1.0 } else { 0.9 }));
    g.icon("plus", cx - d * 0.55, cy - d * 0.55, d * 1.1, DARK, false);
    g.text(name, cx, y + h * if big { 0.72 } else { 0.79 }, if big { 14.0 } else { 11.5 }, 600, INK, At::Mid, w - 10.0);
}
/// How many backgrounds go in a line this wide, and how wide each is. Only the large window has sizes.
fn shelf(wide: f32, size: Option<u8>) -> (usize, f32) { let n = size.map_or(3, |s| [4, 3, 2][s.min(2) as usize]); (n, (wide + 10.0) / n as f32 - 10.0) }
/// The clock that stands on Windows' own picture, on a small one of it.
pub fn on_windows(g: &Gfx, x: f32, y: f32, w: f32, h: f32) { g.text("10:42", x + w / 2.0, y + h * 0.42, h * 0.30, 700, white(0.95), At::Mid, w); }
/// The sign for one of three sizes: many small ones, four, or a single large one. `v`: how much it is the chosen one.
pub fn sizes(g: &Gfx, x: f32, y: f32, n: u8, v: f32, over: bool) {
    if over { g.bar(x, y, 34.0, 26.0, 13.0, white(0.08)) }
    g.bar(x, y, 34.0, 26.0, 13.0, white(0.16 * v));
    let c = if over { INK } else { [MUTE[0] + (1.0 - MUTE[0]) * v, MUTE[1] + (1.0 - MUTE[1]) * v, MUTE[2] + (1.0 - MUTE[2]) * v, 1.0] };
    let (of, w, h) = [(3, 4.2, 3.4), (2, 6.8, 5.4), (1, 15.0, 11.5)][n.min(2) as usize];
    let at = |i: usize, w: f32| (i as f32 - (of as f32 - 1.0) / 2.0) * (w + 1.6) - w / 2.0;
    for i in 0..of { for k in 0..of { g.bar(x + 17.0 + at(i, w), y + 13.0 + at(k, h), w, h, if n == 2 { 2.6 } else { 1.2 }, c) } }
}
fn mb(b: usize) -> String { let v = b as f32 / 1048576.0; if v < 10.0 { format!("{v:.1} MB") } else { format!("{v:.0} MB") } }

/// Presets to look at the page with.
fn sample(he: bool) -> Sets {
    let card = |id, a: &str, b: &str, pill, tuck, pages: &[Page], scene: &str| Card { id, name: if he { a } else { b }.into(), pill, tuck, pages: pages.to_vec(), scene: scene.into() };
    let all = vec![card(1, "בבית", "Home", false, Tuck::Line, &[Page::Home, Page::Music, Page::Sky, Page::Focus, Page::Shelf, Page::Tally], "dawn"), card(2, "עבודה", "Work", false, Tuck::Line, &[Page::Home, Page::Cal, Page::Todo, Page::Notes, Page::Shelf, Page::Used, Page::Clips], "skyline"), card(3, "מצגת", "Talk", true, Tuck::Gone, &[Page::Home, Page::Focus, Page::Read], "night")];
    Sets { all, changed: he, aside: (!he).then(|| (Why::Left, "Home".into())), code: "NOON-7K3F-9QXM-2ABC-H40P-RW".into(), alone: !he, told: if he { Told::Nothing } else { Told::Bad }, about: "Work".into(), here: "dawn", desk: true, on: 1 }
}
/// Draws every page to a picture file, for looking at the design without a screen.
pub fn shots(dir: &str, s: f32) -> Result<()> {
    let mut g = Gfx::new(Device::new(Need::Ui)?, true)?;
    // Those that are higher than the window show whole.
    let sizes = [H, 1260.0].map(|h| (((W + 2.0 * M) * s) as u32, ((h + 2.0 * M) * s) as u32));
    let outs = [g.target(sizes[0].0, sizes[0].1)?, g.target(sizes[1].0, sizes[1].1)?];
    let word = g.bitmap(&g.dev.pics.decode(include_bytes!("../assets/word.png"), 400)?)?;
    let dawn = g.dev.pics.decode(&picture::small("dawn"), (220.0 * s) as u32).and_then(|p| g.bitmap(&p)).ok();
    let list = easel::list(&scene::WINDOWS, false);
    let all: Vec<_> = list.iter().map(|k| picture::thumb(&g.dev.pics, k, (160.0 * s) as u32).and_then(|p| g.bitmap(&p).ok()).map_or(Small::Bad, |b| Small::Here(b, 160.0, 1.0))).collect();
    // The user's own list, as somebody might have filled it.
    let mut kept = vec![];
    for (i, id) in ["night", "sea", "dawn", "palms", "town"].into_iter().enumerate() {
        let s = scene::copy(990 + i as u32, scene::Of::Ours(scene::scene(id).unwrap()));
        let (mut look, mut doc) = (s.look(), s.desk());
        if let Some(k) = s.skies.get(i % 3) { look = s.under(&look, k) }
        if let Some(e) = doc.get_mut(0) { e.font = ["poster", "tech", "bella", "neon", "wide"][i]; if let Some(a) = &mut e.at { a.0 += [0.0, -0.06, 0.05, 0.0, 0.04][i] } }
        if i % 2 == 0 { let t = doc.add_text("בוקר טוב"); if let Some(e) = doc.get_mut(t) { e.at = Some((0.5, 0.80, 0.06)) } }
        kept.push((s, picture::portrait(s, &look, &doc, true).ok().and_then(|p| g.bitmap(&p).ok()).map_or(Small::Bad, |b| Small::Here(b, 160.0, 1.0))));
    }
    let (kept, theirs): (Vec<_>, Vec<_>) = kept.into_iter().unzip();
    // How far the lines of each page stand below their old place, for the checks that press on them.
    let mut lower = String::new();
    for he in [true, false] {
        for page in 0..PAGES {
            let set = Settings { preset: 1, preset_desk: he, rtl: he, wall: he, prompt: he, pic: Pic::Scene("dune"), last: "dune", ..Default::default() };
            let mut f = Facts { ring: Ring::default(), screens: if he { vec![(0, "המסך הראשי".into(), "Main screen".into()), (7, "המסך משמאל".into(), "Left screen".into())] } else { vec![] }, aimed: 0, there: Some(Pic::Scene("dune")), coming: false, every: false, counted: he, spent: true, sure: !he, saved: false, cells: [false, true, true, true, true, true, false, false], deep: None, set, soon: 0, startup: Some(true), updates: true, ready: None, rest: Some(9_437_184), games: noon::games::Notes { last: Some(("hades2".into(), true)), took: Some(1_300_000), ..Default::default() }, now: 52 << 20, free: true, mic_free: true, clips_free: true, access: 1, task_free: true, keys_free: [true; 4], sets: sample(he), cals: vec![("עבודה".into(), 0x6aa8ff, 29_698_242, false), ("Family".into(), 0xff9a62, 29_698_100, true)], why: None, place: (page != DAY || he).then(|| "חיפה".into()), dim: false, places: (!he).then(|| vec![("Haifa".into(), "Haifa District, Israel".into()), ("Haifa".into(), "Tyre, Lebanon".into())]), searching: false, writers: ["WhatsApp", "Outlook", "Chrome", "Discord", "Telegram Desktop", "Microsoft Teams", "Slack", "Spotify"].iter().enumerate().map(|(i, n)| (n.to_string(), i != 7)).collect() };
            let (high, (w, h), out) = if stage::has(page) || page == DESK { (1260.0, sizes[1], &outs[1]) } else { (H, sizes[0], &outs[0]) };
            g.rtl = he;
            let mut stage = Stage::default();
            // Every picture of the island that belongs to it.
            for n in 0..if page == 7 { stage::ALERTS.len() } else if page == DESK { 4 } else { stage::looks(page, &f, 0).len().max(1) } {
            // The backgrounds as they come, then with some that take turns, then the user's own list, at first with nothing in it.
            let (mut all, mut list) = (&all, &list);
            let none = (vec![], vec![]);
            if page == DESK && n > 0 {
                f.set = Settings { cycle: true, every: [30, 90, 1440][n - 1], only: n > 1, ..f.set };
                f.ring = Ring { mine: n > 1, next: if he { "הבא ב־\u{200e}11:42" } else { "Next at 11:42" }.into(), many: [47, 0, 4][n - 1], new: Some("dawn").filter(|_| n == 1), asks: Some(kept[0].id).filter(|_| n == 3), ..Default::default() };
                for i in ["dolomites", "lake", "peaks", kept[2].id] { f.ring.cycle.turn(i) }
                (all, list) = if n == 2 { (&none.0, &none.1) } else if n == 3 { for k in &kept { scene::keep(k) } (&theirs, &kept) } else { (all, list) };
            }
            let looks = stage::looks(page, &f, n);
            let nth = n.min(looks.len().saturating_sub(1));
            let mut p = Pen { now: 0.0, going: None, he, l: 0.0, r: 0.0, hover: if page == DESK { Some(if he { Want::Pic(Pic::Scene("night")) } else { Want::Edit(Pic::Scene("night")) }).map(|w| match n { 1 if he => Want::Keep(Pic::Scene("dawn")), 1 => Want::Tick(Pic::Scene("lake")), 3 => Want::Unkeep(Pic::Scene(kept[0].id)), _ => w }) } else { (page == PRESETS).then_some(Want::Preset(3)) }, down: None, hits: vec![], knobs: vec![], k: 1.0, busy: false, first: true, city: Field::default(), typing: !he, line: Field { text: if he { "" } else { "NOON-7K3F-9Q" }.into(), at: if he { 0 } else { 12 }, from: 0, lines: false }, into: Some(if he { Want::Rename(2) } else { Want::CodeLine }), lifted: (page == 3 && !he).then_some(Want::Lift(4)), at: (430.0, 130.0), fixed: false, name: "" };
            let (l, r) = if he { (26.0, W - SIDE - 18.0) } else { (SIDE + 18.0, W - 26.0) };
            let room = stage::Room { x: l, y: UNDER + 2.0, w: r - l, h: if looks.is_empty() { 0.0 } else { stage::high(page, r - l, false, &looks) }, s, big: false };
            if he && n == 0 { lower += &format!("{page} {}\n", if looks.is_empty() { 0.0 } else { room.h + stage::UNDER }) }
            if let Some(look) = looks.get(nth) { stage.turn(false); stage.ready(&mut g, &f, page, look, room, he, 1.0)?; for i in 0..60 { stage.ready(&mut g, &f, page, look, room, he, 1.0 + i as f64 / 30.0)?; } }
            unsafe {
                g.dc.SetTarget(out);
                g.dc.BeginDraw();
                g.dc.Clear(Some(&windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F { r: 0.62, g: 0.70, b: 0.82, a: 1.0 }));
                g.set(shift(M, M) * scale_at(s, 0.0, 0.0));
                g.clip(0.0, 0.0, W, high, |g| full(g, W, high, if he { W - 150.0 } else { 150.0 }));
                p.side(&mut g, page, (page as f32, Rail::open(page)), Some(&word), &f, &Plan { wide: false, w: W, h: H, rail: SIDE, l: 0.0, r: 0.0, down: 0.0, low: H }, false);
                (p.l, p.r) = (l, r);
                if let Some(look) = looks.get(nth) {
                    g.clip(0.0, 0.0, W, UNDER, |g| { p.page(g, page, &f, dawn.as_ref(), (&all, &list, None)); });
                    // One of its parts as it is under the mouse.
                    let over = look.at(if he { 0 } else { usize::MAX });
                    p.stage(&mut g, &stage, &f, page, (&looks, nth, n), room, &stage::Mouse { over, at: (-1.0, -1.0), held: None }, 99.0);
                    let keep = g.xf;
                    g.clip(0.0, UNDER + room.h + stage::UNDER, W, high, |g| { g.set(shift(0.0, room.h + stage::UNDER) * keep); p.page(g, page, &f, dawn.as_ref(), (&all, &list, None)); });
                } else { g.clip(0.0, 0.0, W, high, |g| { p.page(g, page, &f, dawn.as_ref(), (&all, &list, None)); }); }
                g.dc.EndDraw(None, None)?;
            }
            crate::shot::save(&g, out, w, h, &format!("{dir}/set-{}-{page}{}.bmp", if he { "he" } else { "en" }, if n > 0 { format!("-{n}") } else { String::new() }))?;
            }
        }
    }
    let _ = std::fs::write(format!("{dir}/lower.txt"), lower);
    Ok(())
}
