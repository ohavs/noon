//! Installing, for this Windows user only: one folder, one Start menu entry, one line that starts it with Windows.
use std::path::PathBuf;
use std::os::windows::process::CommandExt;
use std::process::Command;
use noon::release::{self, Home, VERSION};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Interface, PCWSTR, Result, w};

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_OK: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const LIST: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Noon");
const LINK: &str = "Noon.lnk";

fn local() -> Option<PathBuf> { std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(PathBuf::from) }
pub fn home() -> Option<Home> { local().map(|p| Home(p.join("Programs").join("Noon"))) }
/// The home, when this very program runs from it.
pub fn here() -> Option<Home> { let h = home()?; release::same(&std::env::current_exe().ok()?, &h.exe()).then_some(h) }
pub fn installed() -> Option<String> { home().filter(|h| h.exe().exists()).and_then(|_| text(LIST, w!("DisplayVersion"))) }

fn text(key: PCWSTR, name: PCWSTR) -> Option<String> {
    let (mut b, mut n) = ([0u16; 1024], 2048u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n)).is_ok().then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])) }
}
fn set(key: PCWSTR, name: PCWSTR, v: &str) -> Result<()> {
    let v: Vec<u16> = v.encode_utf16().chain([0]).collect();
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_SZ.0, Some(v.as_ptr().cast()), v.len() as u32 * 2).ok() }
}
fn set_number(key: PCWSTR, name: PCWSTR, v: u32) -> Result<()> { unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_DWORD.0, Some((&v as *const u32).cast()), 4).ok() } }

/// One Noon at a time. Holds until the program ends.
pub fn only(wait: u32) -> Result<bool> {
    unsafe {
        let h = CreateMutexW(None, false, w!("Local\\Noon.running"))?;
        let r = WaitForSingleObject(h, wait);
        if r == WAIT_OBJECT_0 || r == WAIT_ABANDONED { return Ok(true) }
        let _ = CloseHandle(h);
        Ok(false)
    }
}
fn running() -> Option<HWND> { unsafe { FindWindowW(w!("Noon"), w!("Noon input")).ok().filter(|h| !h.is_invalid()) } }
/// The first test build had another name. Its settings move along, and it makes room.
pub fn follow_first_test() -> bool {
    let Some(l) = local() else { return false };
    let (old, new) = (l.join("Tzohar"), l.join("Noon"));
    if new.join("settings.txt").exists() || new.join("desk.txt").exists() || !old.is_dir() { return false }
    unsafe { if let Ok(h) = FindWindowW(w!("Tzohar"), w!("Tzohar input")) && !h.is_invalid() { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); } }
    let _ = std::fs::create_dir_all(&new);
    for f in ["settings.txt", "desk.txt"] { let _ = std::fs::copy(old.join(f), new.join(f)); }
    true
}
/// Asks the one that runs to open its settings. The user started us, so we may pass on the right to come to the front.
pub fn call() { if let Some(h) = running() { unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); let _ = PostMessageW(Some(h), crate::win::SHOW, WPARAM(0), LPARAM(0)); } } }
fn quit_running() -> bool {
    unsafe {
        if let Some(h) = running() { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
        let Ok(h) = CreateMutexW(None, false, w!("Local\\Noon.running")) else { return false };
        let r = WaitForSingleObject(h, 8000);
        let free = r == WAIT_OBJECT_0 || r == WAIT_ABANDONED;
        if free { let _ = ReleaseMutex(h); }
        let _ = CloseHandle(h);
        free
    }
}
/// Not behind everything else, as the one that starts it may be.
const NORMAL: u32 = windows::Win32::System::Threading::NORMAL_PRIORITY_CLASS.0;
pub fn launch(args: &[&str]) -> bool { home().is_some_and(|h| Command::new(h.exe()).args(args).current_dir(&h.0).creation_flags(NORMAL).spawn().is_ok()) }

/// Starts this very program again: the installed one, or the file it runs from.
pub fn again(args: &[String]) -> bool { std::env::current_exe().is_ok_and(|e| Command::new(if here().is_some() { home().unwrap().exe() } else { e }).args(args).creation_flags(NORMAL).spawn().is_ok()) }

pub fn starts_with_windows() -> bool { text(RUN, w!("Noon")).is_some() }
pub fn start_with_windows(on: bool) {
    unsafe { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_OK, w!("Noon")); }
    let Some(h) = home() else { return };
    if on { if let Err(e) = set(RUN, w!("Noon"), &format!("\"{}\" --startup", h.exe().display())) { crate::app::log(&format!("start with Windows: {e:?}")) } } else { unsafe { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("Noon")); } }
}

fn programs() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0.cast()));
        s
    }
}
fn shortcut(h: &Home, he: bool) -> Result<()> {
    let Some(dir) = programs() else { return Ok(()) };
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(h.exe().as_os_str()))?;
        l.SetWorkingDirectory(&HSTRING::from(h.0.as_os_str()))?;
        l.SetDescription(&HSTRING::from(if he { "ה-Notch ושעון העומק" } else { "The notch and the depth clock" }))?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(dir.join(LINK).as_os_str()), true)
    }
}
/// The entry in Windows' own list of installed apps. Also written after an update, so the version there is right.
pub fn list(h: &Home) -> Result<()> {
    let exe = h.exe();
    set(LIST, w!("DisplayName"), "Noon")?;
    set(LIST, w!("DisplayVersion"), VERSION)?;
    set(LIST, w!("DisplayIcon"), &format!("{},0", exe.display()))?;
    set(LIST, w!("Publisher"), "Noon")?;
    set(LIST, w!("InstallLocation"), &h.0.display().to_string())?;
    set(LIST, w!("UninstallString"), &format!("\"{}\" --uninstall", exe.display()))?;
    set(LIST, w!("QuietUninstallString"), &format!("\"{}\" --uninstall --quiet", exe.display()))?;
    set_number(LIST, w!("EstimatedSize"), std::fs::metadata(&exe).map_or(0, |m| (m.len() / 1024) as u32))?;
    set_number(LIST, w!("NoModify"), 1)?;
    set_number(LIST, w!("NoRepair"), 1)
}

pub fn install(startup: bool, he: bool) -> std::result::Result<(), String> {
    let h = home().ok_or("LOCALAPPDATA is missing")?;
    let bytes = std::env::current_exe().and_then(std::fs::read).map_err(|e| e.to_string())?;
    if !quit_running() { return Err(if he { "Noon כבר פתוח ולא נסגר. סגור אותו מהסמל ליד השעון ונסה שוב." } else { "Noon is already open and did not close. Quit it from the icon near the clock and try again." }.into()) }
    h.keep(&bytes, VERSION).and_then(|_| h.swap()).map_err(|e| format!("{}: {e}", h.0.display()))?;
    h.settled();
    if let Err(e) = shortcut(&h, he) { crate::app::log(&format!("Start menu: {e:?}")) }
    list(&h).map_err(|e| e.to_string())?;
    start_with_windows(startup);
    crate::app::log(&format!("installed {VERSION}"));
    Ok(())
}

/// Takes away exactly what `install` put there. The user's own settings only when asked.
pub fn uninstall(settings: bool) -> std::result::Result<(), String> {
    let h = home().ok_or("LOCALAPPDATA is missing")?;
    if !quit_running() { return Err("Noon is still open.".into()) }
    if let Some(p) = programs() { let _ = std::fs::remove_file(p.join(LINK)); }
    start_with_windows(false);
    unsafe { let _ = RegDeleteTreeW(HKEY_CURRENT_USER, LIST); }
    // A running program cannot delete itself, but it can move out; Windows clears the temporary folder later.
    if here().is_some() { let _ = std::fs::rename(h.exe(), std::env::temp_dir().join(format!("Noon-removed-{}.exe", std::process::id()))); }
    let _ = std::env::set_current_dir(std::env::temp_dir());
    for f in release::FILES { let _ = std::fs::remove_file(h.at(f)); }
    let _ = std::fs::remove_dir(&h.0);
    // What was silenced in Windows while Noon showed the messages speaks again.
    let choice = crate::app::folder().join("messages.txt");
    if let Ok(t) = std::fs::read_to_string(&choice) { let mut c = noon::toast::Choice::read(&t); for (k, v) in std::mem::take(&mut c.hushed) { crate::ears::banner(&k, v); } if !settings { crate::app::keep("messages.txt", &c.text()) } }
    // Screenshots, copies, files at hand and the meetings that were read are not settings: they never stay behind, and neither does what Noon can fetch again. The files on the shelf themselves are where they always were.
    if let Some(p) = local() { for d in ["shots", "copies"] { let _ = std::fs::remove_dir_all(p.join("Noon").join(d)); } for f in ["shelf.txt", "meetings.bin", "screen.bin", "money.bin", "teleprompter.bin", "water.txt", "weather.txt", "pictures/depth.bin"] { let _ = std::fs::remove_file(p.join("Noon").join(f)); } }
    if settings && let Some(p) = local() {
        let p = p.join("Noon");
        for f in ["settings.txt", "settings.new", "desk.txt", "desk.new", "games.txt", "games.new", "messages.txt", "messages.new", "calendars.bin", "calendars.new", "tasks.txt", "tasks.new", "city.txt", "city.new", "presets.txt", "presets.new", "widgets.txt", "widgets.new", "colours.txt", "colours.new", "report.txt", "report.new", "log.txt"] { let _ = std::fs::remove_file(p.join(f)); }
        crate::picture::remove(&p);
        let _ = std::fs::remove_dir(&p);
    }
    if h.exe().exists() { return Err(format!("{} could not be removed.", h.exe().display())) }
    Ok(())
}
