//! Game mode. All of Noon ends, and a process with nothing but the tray icon waits for the game to end: no drawing, no music, no timer that ticks.
use crate::app::{folder, keep, log};
use crate::win::{self, Ev, Item, KEY_GAME};
use crate::{services, setup};
use noon::games::{self, Notes};
use noon::model::Timer;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PWSTR, Result, w};

pub fn notes() -> Notes {
    let mut n = Notes::read(&std::fs::read_to_string(folder().join("games.txt")).unwrap_or_default());
    // Versions before 0.6.0 noted their own edit screen.
    if n.last.as_ref().is_some_and(|l| l.0 == "noon") { n.last = None }
    n
}
pub fn write(n: &Notes) { keep("games.txt", &n.text()) }

/// The process a window belongs to, and the file it runs. Asks only for what Windows tells anyone: the game itself is never touched.
pub fn owner(h: HWND) -> Option<(u32, String)> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        // Store apps sit in a frame that belongs to Windows.
        if win::class_of(h) == "ApplicationFrameWindow" && let Ok(c) = FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None) { GetWindowThreadProcessId(c, Some(&mut pid)); }
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 1024], 1024u32);
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok()?;
        Some((pid, String::from_utf16_lossy(&b[..n as usize])))
    }
}
/// The list the Game Bar of Windows keeps of games it has met.
fn listed(path: &str) -> bool {
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!("System\\GameConfigStore\\Children"), None, KEY_READ, &mut k).is_err() { return false }
        let mut found = false;
        for i in 0..2000 {
            let (mut name, mut n) = ([0u16; 128], 128u32);
            if RegEnumKeyExW(k, i, Some(PWSTR(name.as_mut_ptr())), &mut n, None, None, None, None).is_err() { break }
            let (mut b, mut size) = ([0u16; 1024], 2048u32);
            if RegGetValueW(k, &HSTRING::from_wide(&name[..n as usize]), w!("MatchedExeFullPath"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut size)).is_ok() && String::from_utf16_lossy(&b[..(size as usize / 2).saturating_sub(1)]).eq_ignore_ascii_case(path) { found = true; break }
        }
        let _ = RegCloseKey(k);
        found
    }
}

/// Looks at the window in front, a few times a second. Costs one question to Windows unless a new window fills a screen.
#[derive(Default)]
pub struct Watch { front: isize, since: f64, pid: u32, name: String, game: bool, asked: bool, skip: isize }
impl Watch {
    /// After coming back by hand inside a game, that same window does not send it away again.
    pub fn but_not_this() -> Self { let h = unsafe { GetForegroundWindow() }; Self { skip: h.0 as isize, ..Default::default() } }
    /// The process of a game that has filled the screen for a while. `notes` learns what was seen last.
    pub fn look(&mut self, now: f64, notes: &mut Notes) -> Option<u32> {
        let h = unsafe { GetForegroundWindow() };
        if h.0 as isize != self.skip { self.skip = 0 }
        if !win::covers(h) { self.front = 0; return None }
        if h.0 as isize != self.front {
            let (pid, path) = owner(h)?;
            // Editing on the whole screen is not a game either.
            if pid == std::process::id() { self.front = 0; return None }
            let name = games::name(&path);
            *self = Self { front: h.0 as isize, since: now, pid, game: notes.word(&name).unwrap_or_else(|| games::looks(&path, || listed(&path))), name, asked: false, skip: self.skip };
        }
        // Games begin with small windows, splash screens and changes of size. A few quiet seconds, and it is surely there.
        if now - self.since < 3.0 { return None }
        if !self.asked {
            self.asked = true;
            // The whole screen given to one program by the graphics system: only games ask for that.
            if !self.game && notes.word(&self.name).is_none() && !games::never(&self.name) { self.game = unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN) }
            let last = Some((self.name.clone(), self.game));
            if self.name != "explorer" && notes.last != last { notes.last = last; write(notes) }
        }
        (self.game && self.skip == 0).then_some(self.pid)
    }
    /// The user changed their word: look at the window anew.
    pub fn again(&mut self) { self.front = 0 }
}

pub fn timer_text(t: &Timer) -> String { format!("{},{},{},{}", t.run as u8, t.left, t.total, t.mode) }
pub fn timer_read(s: &str) -> Option<Timer> {
    let v: Vec<f32> = s.split(',').filter_map(|v| v.parse().ok()).collect();
    (v.len() == 4 && v[2] > 0.0 && v[1] >= 0.0).then(|| Timer { run: v[0] > 0.5 && v[1] > 0.0, left: v[1].min(v[2]), total: v[2], mode: v[3] as u8 })
}

/// All that is left of Noon during a game. Sleeps until the game ends, the icon is pressed or the shortcut is used; then starts Noon again.
pub fn rest(pid: u32, he: bool, mut timer: Option<Timer>) -> Result<()> {
    let from = std::time::Instant::now();
    let h = win::window(w!("Noon input"), WS_EX_TOOLWINDOW, WS_POPUP, None)?;
    let t = |a: &'static str, b: &'static str| if he { a } else { b };
    let tip = t("Noon במצב משחק. לחיצה מחזירה אותו", "Noon is in game mode. Click to bring it back");
    win::tray(h, true, 2, tip);
    unsafe { let _ = RegisterHotKey(Some(h), KEY_GAME, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_G.0 as u32); }
    let game = if pid > 0 { unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.ok() } else { None };
    log(&format!("game mode, {}", if pid == 0 { "by hand" } else if game.is_some() { "until the game ends" } else { "until the icon is pressed; the game does not let itself be waited for" }));
    let mut measured = false;
    services::trim();
    // Some(true): the user wants it back. Some(false): the game ended.
    let back = loop {
        let mut wait = if measured { u32::MAX } else { 4000 };
        if let Some(t) = &mut timer && t.run {
            let left = (t.left - from.elapsed().as_secs_f32()).max(0.0);
            if left == 0.0 { (t.run, t.left) = (false, 0.0); unsafe { let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK); } } else { wait = wait.min((left * 1000.0) as u32 + 10) }
        }
        let r = unsafe { MsgWaitForMultipleObjectsEx(game.as_ref().map(std::slice::from_ref), wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
        if game.is_some() && r == WAIT_OBJECT_0 { break Some(false) }
        let mut msg = MSG::default();
        unsafe { while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); } }
        let mut end = None;
        for e in win::noted() {
            match e {
                Ev::Settings | Ev::Hotkey(KEY_GAME) => end = Some(Some(true)),
                Ev::Tray => match win::menu(h, &[Item::Do(1, t("צא ממצב משחק", "Leave game mode")), Item::Line, Item::Do(2, t("יציאה", "Quit"))], he) { 1 => end = Some(Some(true)), 2 => end = Some(None), _ => services::trim() },
                Ev::Colors => win::tray(h, true, 2, tip),
                Ev::Quit => end = Some(None),
                _ => {}
            }
        }
        if let Some(e) = end { break e }
        if !measured && from.elapsed().as_secs() >= 4 { measured = true; services::trim(); let mut n = notes(); n.took = Some(services::memory().1); write(&n); services::trim() }
    };
    win::tray(h, false, 2, tip);
    if let Some(hand) = back {
        let mut a = vec!["--wait".to_string(), if hand { "--back-by-hand" } else { "--game-over" }.into()];
        if let Some(mut t) = timer { if t.run { t.left = (t.left - from.elapsed().as_secs_f32()).max(0.0) } a.extend(["--timer".into(), timer_text(&t)]) }
        log(&format!("game mode ends, {}", if hand { "by hand" } else { "the game is over" }));
        setup::again(&a);
    }
    Ok(())
}
