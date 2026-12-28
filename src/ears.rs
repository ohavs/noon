//! One thread that sleeps until Windows says that something changed: messages of other programs, who uses the camera or the microphone, Bluetooth devices.
//! Nothing here asks again and again, and nothing here ever touches the mouse or waits on the main thread.
use crate::gfx::Pixels;
use crate::services::{News, Post};
use noon::gear::{self, Kind, Use};
use noon::toast::{self, Pile, Toast};
use std::sync::atomic::{AtomicIsize, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows::UI::Notifications::Management::{UserNotificationListener as Listener, UserNotificationListenerAccessStatus as Access};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::DEVPROPTYPE;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::{GetSystemTimeAsFileTime, GetTickCount64};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{GUID, HSTRING, PCWSTR, Result, s, w};

/// What to listen to.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Wants { pub toasts: bool, pub uses: bool, pub blue: bool, pub around: bool }
/// Something connected: its name, what it is, and its battery.
pub type Near = (String, Kind, u8);
impl Wants { fn any(self) -> bool { self.toasts || self.uses || self.blue } }
pub enum Say { Want(Wants), Gone(Vec<u32>), Radio(u64, bool), Devices }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Told { On, More, Off, Low }
#[derive(Clone, PartialEq, Debug)]
pub struct Blue { pub name: String, pub kind: Kind, pub battery: Option<u8>, pub told: Told }

/// Whether Windows lets us hear the messages of other programs. 0: nobody asked yet, 1: yes, 2: no.
pub static ACCESS: AtomicU8 = AtomicU8::new(0);
/// The Bluetooth radio, held open so that Windows tells about its devices. The window procedure lets go of it when the radio leaves.
static RADIO: AtomicIsize = AtomicIsize::new(0);
static TELLS: AtomicIsize = AtomicIsize::new(0);
/// Lets go of the radio. Windows waits for this before it takes the device away.
pub fn let_go() { let h = RADIO.swap(0, Ordering::Relaxed); if h != 0 { unsafe { let _ = CloseHandle(HANDLE(h as _)); } } }

fn quit_telling() { let t = TELLS.swap(0, Ordering::Relaxed); if t != 0 { unsafe { let _ = UnregisterDeviceNotification(HDEVNOTIFY(t as _)); } } }

/// The way to the thread. The thread exists only while there is something to listen to.
#[derive(Default)]
pub struct Ears { tx: Option<(Sender<Say>, Bell)>, wants: Wants }
#[derive(Clone, Copy)]
struct Bell(isize);
impl Bell { fn h(self) -> HANDLE { HANDLE(self.0 as _) } fn ring(self) { unsafe { let _ = SetEvent(self.h()); } } }
impl Ears {
    pub fn want(&mut self, w: Wants, post: &Post, window: HWND) {
        if w == self.wants && self.tx.is_some() == w.any() { return }
        self.wants = w;
        if self.tx.is_none() && w.any() {
            let Ok(b) = (unsafe { CreateEventW(None, false, false, None) }) else { return };
            let (bell, (tx, rx), post, window) = (Bell(b.0 as isize), channel(), post.clone(), window.0 as isize);
            if std::thread::Builder::new().name("ears".into()).stack_size(256 << 10).spawn(move || { listen(&rx, bell, &post, window); unsafe { let _ = CloseHandle(bell.h()); } }).is_ok() { self.tx = Some((tx, bell)) }
        }
        self.say(Say::Want(w));
        // Told to want nothing it ends by itself.
        if !w.any() { self.tx = None }
    }
    pub fn say(&self, s: Say) { if let Some((tx, bell)) = &self.tx && tx.send(s).is_ok() { bell.ring() } }
}

// Whoever leaves tells the thread, or it would sleep forever.
impl Drop for Ears { fn drop(&mut self) { self.say(Say::Want(Wants::default())) } }

/// A part of the registry that rings when anything in it changes.
struct Watch { key: HKEY, bell: HANDLE }
impl Watch {
    /// Windows makes some of them only when it needs them for the first time. With `make` this one is there from now on.
    fn new(path: PCWSTR, make: bool) -> Option<Self> {
        unsafe {
            let mut key = HKEY::default();
            if make { RegCreateKeyExW(HKEY_CURRENT_USER, path, None, None, REG_OPTION_NON_VOLATILE, KEY_NOTIFY | KEY_READ, None, &mut key, None) } else { RegOpenKeyExW(HKEY_CURRENT_USER, path, None, KEY_NOTIFY | KEY_READ, &mut key) }.ok().ok()?;
            let Ok(bell) = CreateEventW(None, false, false, None) else { let _ = RegCloseKey(key); return None };
            let w = Self { key, bell };
            w.arm().then_some(w)
        }
    }
    /// Once for each ring. Always before looking, so that nothing is missed.
    fn arm(&self) -> bool { unsafe { RegNotifyChangeKeyValue(self.key, true, REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME, Some(self.bell), true).is_ok() } }
}
impl Drop for Watch { fn drop(&mut self) { unsafe { let _ = RegCloseKey(self.key); let _ = CloseHandle(self.bell); } } }
const TOLD: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings");
const ASKED: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore");

/// How often a place in the registry may make us look. Asking Windows can itself write there, and then one look would ring for the next, without end.
/// Many in a row are fine, but nothing that goes on and on gets more than a look every two seconds.
struct Often { left: f32, at: Instant, due: Option<Instant>, much: bool }
impl Often {
    const ROW: f32 = 20.0;
    const EVERY: f32 = 2.0;
    fn new(now: Instant) -> Self { Self { left: Self::ROW, at: now, due: None, much: false } }
    fn fill(&mut self, now: Instant) { self.left = (self.left + (now - self.at).as_secs_f32() / Self::EVERY).min(Self::ROW); self.at = now }
    /// It rang: plans when to look.
    fn rang(&mut self, now: Instant) {
        self.fill(now);
        if self.left < 1.0 && !std::mem::replace(&mut self.much, true) { crate::app::log("Windows writes down who asks and who tells without end: looking less often") }
        self.due.get_or_insert(now + Duration::from_secs_f32((1.0 - self.left).max(0.0) * Self::EVERY));
    }
    /// Whether it is time. Then the place has to be armed again, before looking.
    fn due(&mut self, now: Instant) -> bool {
        if self.due.is_none_or(|d| now < d) { return false }
        self.fill(now);
        (self.due, self.left) = (None, (self.left - 1.0).max(0.0));
        true
    }
}

fn listen(rx: &Receiver<Say>, bell: Bell, post: &Post, window: isize) {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    let mut w = Wants::default();
    let (mut told, mut asked): (Option<Watch>, Option<Watch>) = (None, None);
    let mut hears: Option<Listener> = None;
    let (mut pile, mut again) = (Pile::default(), Vec::<Instant>::new());
    // In how many seconds to ask for the messages again after nobody answered.
    let mut late = 1u64;
    let mut uses: Vec<Use> = vec![];
    let mut air = Air::default();
    let (mut tells, mut asks) = (Often::new(Instant::now()), Often::new(Instant::now()));
    loop {
        // Whatever comes first: a word from the island, a change in the registry, or a moment that was planned.
        let next = again.iter().copied().chain(air.next()).chain(tells.due).chain(asks.due).min();
        let ms = next.map_or(INFINITE, |t| t.saturating_duration_since(Instant::now()).as_millis() as u32 + 1);
        let all: Vec<HANDLE> = [Some(bell.h()), told.as_ref().map(|t| t.bell), asked.as_ref().map(|t| t.bell)].into_iter().flatten().collect();
        let r = unsafe { WaitForMultipleObjects(&all, false, ms) };
        if r == WAIT_FAILED { std::thread::sleep(Duration::from_secs(1)) }
        let rang = all.get((r.0.wrapping_sub(WAIT_OBJECT_0.0)) as usize).copied().unwrap_or_default();
        let now = Instant::now();
        let (mut look, mut check) = (false, false);
        if told.as_ref().is_some_and(|t| t.bell == rang) { tells.rang(now) }
        if asked.as_ref().is_some_and(|t| t.bell == rang) { asks.rang(now) }
        if tells.due(now) && let Some(t) = &told {
            // Windows writes down that a message came a moment before one can ask for it, sometimes after.
            t.arm();
            look = true;
            again = vec![now + Duration::from_millis(120), now + Duration::from_millis(600)];
        }
        if asks.due(now) && let Some(t) = &asked { t.arm(); check = true }
        while let Ok(s) = rx.try_recv() {
            match s {
                Say::Want(n) => {
                    let was = std::mem::replace(&mut w, n);
                    if !n.any() { air.end(); drop((told.take(), asked.take(), hears.take())); unsafe { CoUninitialize() } return }
                    if n.toasts && !was.toasts { check = true }
                    if !n.toasts { (told, hears, pile) = (None, None, Pile::default()); again.clear() }
                    if n.uses && !was.uses { check = true }
                    if !n.uses && was.uses { uses.clear(); post.send(News::Uses(vec![])) }
                    if n.toasts || n.uses { if asked.is_none() { asked = Watch::new(ASKED, false); check = true } } else { asked = None }
                    if n.blue && !was.blue { air.begin(window) }
                    if !n.blue && was.blue { air.end() }
                    air.shares = n.around;
                    if n.around && !was.around { air.round = Some(now) }
                }
                Say::Gone(ids) => if let Some(l) = &hears { for i in ids { let _ = l.RemoveNotification(i); } },
                Say::Radio(a, on) => air.event(a, on),
                Say::Devices => if w.blue { air.soon(window) },
            }
        }
        if check && w.toasts {
            let l = Listener::Current().ok();
            let ok = l.as_ref().and_then(|l| l.GetAccessStatus().ok()) == Some(Access::Allowed);
            if ACCESS.swap(if ok { 1 } else { 2 }, Ordering::Relaxed) != if ok { 1 } else { 2 } { crate::services::wake() }
            if ok && hears.is_none() { (hears, told, look) = (l, Watch::new(TOLD, true), true); if told.is_none() { crate::app::log("messages: nothing to wake by") } } else if !ok { (hears, told, pile) = (None, None, Pile::default()) }
        }
        if check && w.uses {
            let u = gear::uses(using(w!("webcam")), using(w!("microphone")));
            if u != uses { uses = u.clone(); post.send(News::Uses(u)) }
        }
        look |= again.iter().any(|t| now >= *t);
        again.retain(|t| now < *t);
        if look && let Some(l) = &hears {
            match fresh(l, &mut pile, post) {
                Ok(()) => late = 1,
                // Just after Windows started nobody may answer yet. Until somebody does, what is there already cannot be told from what is new, and the first message would be taken for an old one.
                Err(e) => { if late == 1 { crate::app::log(&format!("messages: {e:?}")) } again.push(now + Duration::from_secs(late)); late = (late * 2).min(300) }
            }
        }
        air.tick(now, window, post);
    }
}

// ---------- messages of other programs ----------
fn fresh(l: &Listener, pile: &mut Pile, post: &Post) -> Result<()> {
    let all: Vec<UserNotification> = l.GetNotificationsAsync(NotificationKinds::Toast)?.join()?.into_iter().collect();
    let ids: Vec<u32> = all.iter().filter_map(|n| n.Id().ok()).collect();
    let new = pile.fresh(&ids);
    if new.is_empty() { return Ok(()) }
    // The user asked Windows not to be disturbed. That goes for us too.
    if quiet().is_some_and(|q| q > 0) { return Ok(()) }
    let t = unsafe { GetSystemTimeAsFileTime() };
    let now = (t.dwHighDateTime as i64) << 32 | t.dwLowDateTime as i64;
    for n in all.iter().filter(|n| n.Id().is_ok_and(|i| new.contains(&i))) {
        // An old one that came back after Windows started again is no news.
        if n.CreationTime().is_ok_and(|c| now - c.universal_time > 120 * 10_000_000) { continue }
        if let Ok(t) = read(n) { let art = sign(&t.key); post.send(News::Toast(t, art)) }
    }
    Ok(())
}
fn read(n: &UserNotification) -> Result<Toast> {
    let i = n.AppInfo()?;
    let v = n.Notification()?.Visual()?;
    let b = v.GetBinding(&KnownNotificationBindings::ToastGeneric()?).or_else(|e| v.Bindings()?.into_iter().next().ok_or(e))?;
    let mut words = b.GetTextElements()?.into_iter().filter_map(|t| t.Text().ok()).map(|t| toast::tidy(&t.to_string_lossy())).filter(|t| !t.is_empty());
    let title = words.next().unwrap_or_default();
    Ok(Toast { id: n.Id()?, app: toast::tidy(&i.DisplayInfo()?.DisplayName()?.to_string_lossy()), key: i.AppUserModelId()?.to_string_lossy(), title, body: words.collect::<Vec<_>>().join(" ") })
}
/// 0: not quiet, 1: only what is important, 2: only alarms. Windows offers no written down way to ask.
fn quiet() -> Option<u32> {
    unsafe {
        let f = GetProcAddress(GetModuleHandleW(w!("ntdll.dll")).ok()?, s!("NtQueryWnfStateData"))?;
        let f: unsafe extern "system" fn(*const u64, *const u8, *const u8, *mut u32, *mut u32, *mut u32) -> i32 = std::mem::transmute(f);
        let (name, mut stamp, mut v, mut n) = (0x0D83_063E_A3BF_1C75u64, 0u32, 0u32, 4u32);
        (f(&name, std::ptr::null(), std::ptr::null(), &mut stamp, &mut v, &mut n) == 0 && n == 4).then_some(v)
    }
}
/// The program as Windows shows it in its menu.
fn item<T: windows::core::Interface>(key: &str) -> Result<T> { unsafe { SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{key}")), None) } }
/// Its name there and its picture.
pub fn known(key: &str) -> (Option<String>, Option<Pixels>) {
    let name = item::<IShellItem>(key).and_then(|i| unsafe { i.GetDisplayName(SIGDN_NORMALDISPLAY) }).ok().map(|p| unsafe { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0.cast())); s }).filter(|s| !s.trim().is_empty());
    (name, sign(key))
}
/// Its picture, small.
fn sign(key: &str) -> Option<Pixels> { drawn(&item(key).ok()?) }
/// The sign Windows has for something.
pub fn drawn(f: &IShellItemImageFactory) -> Option<Pixels> { pixels(unsafe { f.GetImage(SIZE { cx: 64, cy: 64 }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK) }.ok()?).filter(|p| p.w <= 512 && p.h <= 512) }
/// A picture as Windows hands it over, which is let go of.
pub fn pixels(b: HBITMAP) -> Option<Pixels> {
    unsafe {
        let dc = GetDC(None);
        let mut i = BITMAP::default();
        GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some((&raw mut i).cast()));
        let (w, h) = (i.bmWidth.max(0) as u32, i.bmHeight.unsigned_abs());
        let mut p = Pixels { w, h, data: vec![0; (w * h * 4) as usize] };
        let mut o = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let n = if w * h > 0 && w <= 4096 && h <= 4096 { GetDIBits(dc, b, 0, h, Some(p.data.as_mut_ptr().cast()), &mut o, DIB_RGB_COLORS) } else { 0 };
        ReleaseDC(None, dc);
        let _ = DeleteObject(b.into());
        // One without any see-through part says nothing there: all of it is there.
        if p.data.chunks_exact(4).all(|c| c[3] == 0) { for c in p.data.chunks_exact_mut(4) { c[3] = 255 } }
        // Some come with colours that were not yet weakened by how see-through they are.
        if p.data.chunks_exact(4).any(|c| c[..3].iter().any(|v| *v > c[3])) { for c in p.data.chunks_exact_mut(4) { let a = c[3] as u32; for v in &mut c[..3] { *v = (*v as u32 * a / 255) as u8 } } }
        (n > 0).then_some(p)
    }
}
/// Opens the program that wrote: the window that is there already, or the program anew.
pub fn open(key: String) {
    let _ = std::thread::Builder::new().name("open".into()).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        // {6D809377-6AF0-444B-8957-A3773F02200E}\x\y.exe and the like come out as a real path.
        let exe = item::<IShellItem2>(&key).and_then(|i| i.GetString(&windows::Win32::Storage::EnhancedStorage::PKEY_Link_TargetParsingPath)).ok().map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0.cast())); s }).filter(|p| p.to_lowercase().ends_with(".exe"));
        if let Some(h) = exe.and_then(|e| window(&e)) {
            if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); }
            if SetForegroundWindow(h).as_bool() { return }
        }
        crate::app::launch(&HSTRING::from(format!("shell:AppsFolder\\{key}")));
        CoUninitialize();
    });
}
/// The front window of a program that runs.
fn window(exe: &str) -> Option<HWND> {
    struct Find { exe: String, found: Option<HWND> }
    unsafe extern "system" fn each(h: HWND, p: LPARAM) -> windows::core::BOOL {
        unsafe {
            let f = &mut *(p.0 as *mut Find);
            if !IsWindowVisible(h).as_bool() || GetWindowTextLengthW(h) == 0 || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()) || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 { return true.into() }
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true.into() };
            let (mut b, mut n) = ([0u16; 512], 512u32);
            let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, windows::core::PWSTR(b.as_mut_ptr()), &mut n).is_ok();
            let _ = CloseHandle(p);
            if ok && String::from_utf16_lossy(&b[..n as usize]).eq_ignore_ascii_case(&f.exe) { f.found = Some(h); return false.into() }
            true.into()
        }
    }
    let mut f = Find { exe: exe.into(), found: None };
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&raw mut f as isize)); }
    f.found
}

/// Every part of the registry below this one, with the last write of each that has the value `mark`.
fn below(root: HKEY, path: &str, mark: PCWSTR, out: &mut Vec<(String, u64)>, deep: u8) {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ, &mut key).is_err() { return }
        for i in 0.. {
            let (mut b, mut n) = ([0u16; 256], 256u32);
            if RegEnumKeyExW(key, i, Some(windows::core::PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() { break }
            let name = String::from_utf16_lossy(&b[..n as usize]);
            let (mut v, mut len) = ([0u8; 8], 8u32);
            let sub = HSTRING::from(&name);
            if RegGetValueW(key, &sub, mark, RRF_RT_ANY, None, Some(v.as_mut_ptr().cast()), Some(&mut len)).is_ok() { out.push((format!("{path}\\{name}"), u64::from_le_bytes(v))) }
            if deep > 0 { below(root, &format!("{path}\\{name}"), mark, out, deep - 1) }
        }
        let _ = RegCloseKey(key);
    }
}
/// Every program that ever sent a message: its key and its name, the last one first. Takes a while: not for the main thread.
pub fn programs() -> Vec<(String, String)> {
    let base = unsafe { TOLD.to_string().unwrap_or_default() };
    let mut all = vec![];
    below(HKEY_CURRENT_USER, &base, w!("LastNotificationAddedTime"), &mut all, 6);
    all.sort_by_key(|a| std::cmp::Reverse(a.1));
    let mut out: Vec<(String, String)> = vec![];
    for (k, _) in all {
        let key = k[base.len() + 1..].to_string();
        // Those of Windows itself have no name in the menu.
        let Some(name) = item::<IShellItem>(&key).ok().and_then(|i| unsafe { let p = i.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0.cast())); s }) else { continue };
        if !name.is_empty() && !out.iter().any(|o| o.1 == name) { out.push((key, name)) }
    }
    out
}
/// Windows' own window for the messages of one program: off, or as it was. Returns what stood there before.
pub fn banner(key: &str, to: Option<u32>) -> Option<u32> {
    unsafe {
        let path = HSTRING::from(format!("{}\\{key}", TOLD.to_string().unwrap_or_default()));
        let (mut v, mut n) = (0u32, 4u32);
        let was = RegGetValueW(HKEY_CURRENT_USER, &path, w!("ShowBanner"), RRF_RT_REG_DWORD, None, Some((&raw mut v).cast()), Some(&mut n)).is_ok().then_some(v);
        match to {
            Some(to) => { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &path, w!("ShowBanner"), REG_DWORD.0, Some((&raw const to).cast()), 4); }
            None => { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &path, w!("ShowBanner")); }
        }
        was
    }
}

// ---------- who uses the camera and the microphone ----------
/// Programs that began to use it and did not stop.
fn using(what: PCWSTR) -> Vec<String> {
    let base = unsafe { format!("{}\\{}", ASKED.to_string().unwrap_or_default(), what.to_string().unwrap_or_default()) };
    let (mut begun, mut ended) = (vec![], vec![]);
    below(HKEY_CURRENT_USER, &base, w!("LastUsedTimeStart"), &mut begun, 1);
    below(HKEY_CURRENT_USER, &base, w!("LastUsedTimeStop"), &mut ended, 1);
    // One that was cut off by a power cut never stopped, as far as Windows knows.
    let t = unsafe { GetSystemTimeAsFileTime() };
    let up = ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64).saturating_sub(unsafe { GetTickCount64() } * 10_000);
    let mut out: Vec<String> = vec![];
    for (k, at) in begun {
        if at < up || ended.iter().any(|e| e.0 == k && e.1 != 0) { continue }
        let id = k.rsplit('\\').next().unwrap_or(&k);
        if id.to_lowercase().ends_with("svchost.exe") { continue }
        let n = gear::program(id);
        if !n.is_empty() && !out.contains(&n) { out.push(n) }
    }
    out
}

// ---------- Bluetooth ----------
const PORT: GUID = GUID::from_u128(0x0850302a_b344_4fda_9be9_90576b8d46f0);
/// Said by the radio whenever a device comes or goes, old kind or Low Energy.
pub const LINK: GUID = GUID::from_u128(0xfc240062_1541_49be_b463_84c4dcd7bf7f);
const fn prop(id: u128, pid: u32) -> DEVPROPKEY { DEVPROPKEY { fmtid: GUID::from_u128(id), pid } }
const NAME: DEVPROPKEY = prop(0xa45c254e_df1c_4efd_8020_67d146a850e0, 14);
const GROUP: DEVPROPKEY = prop(0xa45c254e_df1c_4efd_8020_67d146a850e0, 9);
const CLASS: DEVPROPKEY = prop(0x2bd67d8b_8beb_48d5_87e0_6cda3428040a, 10);
const BATTERY: DEVPROPKEY = prop(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5, 2);
const HERE: DEVPROPKEY = prop(0x83da6326_97a6_4088_9453_a1923f573b29, 15);
/// How often to look at the batteries while something is connected.
const ROUND: Duration = Duration::from_secs(900);
const LOW: u8 = 20;

struct Dev { addr: u64, name: String, kind: Kind, on: bool, level: Option<u8>, warned: bool, seen: Option<Instant> }
/// What is in the air: the devices we know, and what is to be looked at when.
#[derive(Default)]
struct Air { radio: bool, find: Option<Instant>, devs: Vec<Dev>, plan: Vec<(Instant, u64, Told)>, round: Option<Instant>,
    /// Whether all batteries are wanted, and what was told of them last.
    shares: bool, told: Vec<Near> }
impl Air {
    /// Holds on to the radio, if there is one. Without one nothing else here ever runs.
    fn begin(&mut self, window: isize) {
        self.find = None;
        if RADIO.load(Ordering::Relaxed) != 0 { return }
        self.radio = false;
        unsafe {
            let mut n = 0;
            if CM_Get_Device_Interface_List_SizeW(&mut n, &PORT, PCWSTR::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS || n < 3 { return }
            let mut b = vec![0u16; n as usize];
            if CM_Get_Device_Interface_ListW(&PORT, PCWSTR::null(), &mut b, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS { return }
            let Ok(h) = CreateFileW(PCWSTR(b.as_ptr()), GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return };
            let f = DEV_BROADCAST_HANDLE { dbch_size: size_of::<DEV_BROADCAST_HANDLE>() as u32, dbch_devicetype: DBT_DEVTYP_HANDLE.0, dbch_handle: h, dbch_eventguid: LINK, ..Default::default() };
            quit_telling();
            match RegisterDeviceNotificationW(HANDLE(window as _), (&raw const f).cast(), DEVICE_NOTIFY_WINDOW_HANDLE) {
                Ok(t) => TELLS.store(t.0 as isize, Ordering::Relaxed),
                Err(e) => { crate::app::log(&format!("Bluetooth: {e:?}")); let _ = CloseHandle(h); return }
            }
            RADIO.store(h.0 as isize, Ordering::Relaxed);
        }
        self.radio = true;
        // Whoever is here already is no news, but its battery may be.
        self.devs = paired().into_iter().filter(|p| p.2).map(|(addr, node, _)| { let (name, kind) = about(node); Dev { addr, name, kind, on: true, level: None, warned: false, seen: Some(Instant::now()) } }).collect();
        self.round = Some(Instant::now() + Duration::from_secs(20));
        crate::app::log(&format!("Bluetooth: {} connected", self.devs.len()));
    }
    fn end(&mut self) { quit_telling(); let_go(); *self = Self::default() }
    /// Something was plugged in or turned on: maybe a radio. They come in bursts, so once they are over.
    fn soon(&mut self, _: isize) { if RADIO.load(Ordering::Relaxed) == 0 { self.find = Some(Instant::now() + Duration::from_millis(1500)) } }
    fn next(&self) -> Option<Instant> { self.plan.iter().map(|p| p.0).chain(self.find).chain(self.round.filter(|_| self.devs.iter().any(|d| d.on))).min() }
    fn event(&mut self, addr: u64, on: bool) {
        // Links open and close a few times while two devices get to know each other. What is true a moment later counts.
        self.plan.retain(|p| p.1 != addr);
        let t = Instant::now();
        if on { for (s, k) in [(1600, Told::On), (5000, Told::More), (12_000, Told::More)] { self.plan.push((t + Duration::from_millis(s), addr, k)) } } else { self.plan.push((t + Duration::from_millis(1800), addr, Told::Off)) }
    }
    fn tick(&mut self, now: Instant, window: isize, post: &Post) {
        if self.find.is_some_and(|t| now >= t) { self.begin(window) }
        let due: Vec<_> = self.plan.iter().filter(|p| now >= p.0).copied().collect();
        self.plan.retain(|p| now < p.0);
        for (_, addr, what) in due { self.look(addr, what, now, post) }
        if self.round.is_some_and(|t| now >= t) {
            self.round = Some(now + ROUND);
            for a in self.devs.iter().filter(|d| d.on).map(|d| d.addr).collect::<Vec<_>>() { self.charge(a, post); }
        }
        let all: Vec<Near> = if self.shares { self.devs.iter().filter(|d| d.on).filter_map(|d| Some((d.name.clone(), d.kind, d.level?))).collect() } else { vec![] };
        if all != self.told { self.told = all.clone(); post.send(News::Around(all)) }
    }
    fn look(&mut self, addr: u64, what: Told, now: Instant, post: &Post) {
        let i = match self.devs.iter().position(|d| d.addr == addr) {
            Some(i) => i,
            None => {
                // Not one of ours: a phone that passed by.
                let Some(p) = paired().into_iter().find(|p| p.0 == addr) else { return };
                let (name, kind) = about(p.1);
                if name.is_empty() { return }
                self.devs.push(Dev { addr, name, kind, on: false, level: None, warned: false, seen: None });
                self.devs.len() - 1
            }
        };
        let d = &mut self.devs[i];
        match what {
            Told::On => {
                let (was, nap) = (std::mem::replace(&mut d.on, true), d.kind.naps() && d.seen.is_some_and(|t| now - t < Duration::from_secs(3 * 3600)));
                d.seen = Some(now);
                let (name, kind) = (d.name.clone(), d.kind);
                let battery = charge(addr);
                d.level = battery.or(d.level);
                if !was && !nap { post.send(News::Blue(Blue { name, kind, battery, told: Told::On })) }
                if self.round.is_none() { self.round = Some(now + ROUND) }
            }
            Told::More => if d.on { let (name, kind) = (d.name.clone(), d.kind); if let Some(b) = self.charge(addr, post) { post.send(News::Blue(Blue { name, kind, battery: Some(b), told: Told::More })) } },
            Told::Off => {
                let was = std::mem::replace(&mut d.on, false);
                d.seen = Some(now);
                if was && !d.kind.naps() { post.send(News::Blue(Blue { name: d.name.clone(), kind: d.kind, battery: None, told: Told::Off })) }
            }
            Told::Low => {}
        }
    }
    /// The battery of one, and a word about it the first time it is low.
    fn charge(&mut self, addr: u64, post: &Post) -> Option<u8> {
        let b = charge(addr)?;
        let d = self.devs.iter_mut().find(|d| d.addr == addr)?;
        d.level = Some(b);
        if b >= LOW + 10 { d.warned = false }
        if b < LOW && !d.warned { d.warned = true; post.send(News::Blue(Blue { name: d.name.clone(), kind: d.kind, battery: Some(b), told: Told::Low })) }
        Some(b)
    }
}
/// The devices of one kind that Windows knows now: long name and number of each.
fn nodes(of: PCWSTR) -> Vec<(String, u32)> {
    unsafe {
        let (mut n, flags) = (0, CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT);
        if CM_Get_Device_ID_List_SizeW(&mut n, of, flags) != CR_SUCCESS || n < 2 { return vec![] }
        let mut b = vec![0u16; n as usize];
        if CM_Get_Device_ID_ListW(of, &mut b, flags) != CR_SUCCESS { return vec![] }
        b.split(|c| *c == 0).filter(|s| !s.is_empty()).filter_map(|s| {
            let (id, mut node) = (String::from_utf16_lossy(s), 0);
            (CM_Locate_DevNodeW(&mut node, &HSTRING::from(&id), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS).then_some((id, node))
        }).collect()
    }
}
fn ask(node: u32, key: &DEVPROPKEY) -> Option<Vec<u8>> {
    let (mut kind, mut b, mut n) = (DEVPROPTYPE::default(), [0u8; 512], 512u32);
    (unsafe { CM_Get_DevNode_PropertyW(node, key, &mut kind, Some(b.as_mut_ptr()), &mut n, 0) } == CR_SUCCESS).then(|| b[..n as usize].to_vec())
}
fn word(node: u32, key: &DEVPROPKEY) -> String { ask(node, key).map(|b| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>())).unwrap_or_default() }
/// Devices that were paired: address, number, and whether each is connected.
fn paired() -> Vec<(u64, u32, bool)> {
    [w!("BTHENUM"), w!("BTHLE")].into_iter().flat_map(nodes).filter(|n| n.0.to_uppercase().contains("\\DEV_")).filter_map(|(id, node)| Some((gear::address(&id)?, node, ask(node, &HERE).is_some_and(|b| b.first().is_some_and(|b| *b != 0))))).collect()
}
fn about(node: u32) -> (String, Kind) {
    let name = toast::tidy(&word(node, &NAME));
    let class = ask(node, &CLASS).and_then(|b| Some(u32::from_le_bytes(b.get(..4)?.try_into().ok()?))).filter(|c| *c != 0);
    fn child(node: u32, deep: u8) -> Option<String> {
        let mut n = 0;
        let mut r = unsafe { CM_Get_Child(&mut n, node, 0) };
        while r == CR_SUCCESS {
            let g = word(n, &GROUP);
            if matches!(g.as_str(), "Mouse" | "Keyboard" | "MEDIA" | "AudioEndpoint") { return Some(g) }
            if deep > 0 && let Some(g) = child(n, deep - 1) { return Some(g) }
            let mut s = 0;
            r = unsafe { CM_Get_Sibling(&mut s, n, 0) };
            n = s;
        }
        None
    }
    let k = gear::kind(class, &child(node, 3).unwrap_or_default(), &name);
    (name, k)
}
/// The battery, from whichever part of the device tells it.
fn charge(addr: u64) -> Option<u8> { [w!("BTHENUM"), w!("BTHLE"), w!("BTHLEDEVICE"), w!("BTHHFENUM")].into_iter().flat_map(nodes).filter(|n| gear::address(&n.0) == Some(addr)).filter_map(|n| ask(n.1, &BATTERY)?.first().copied()).find(|b| (1..=100).contains(b)) }

#[cfg(test)]
mod tests {
    use super::*;
    /// What rings for itself is looked at twenty times, and then every two seconds.
    #[test]
    fn never_looks_without_end() {
        let from = Instant::now();
        let (mut o, mut now, mut n) = (Often::new(from), from, 0);
        while now - from < Duration::from_secs(60) { if o.due(now) { n += 1 } o.rang(now); now += Duration::from_millis(1) }
        assert!((45..=52).contains(&n), "{n} looks in a minute");
        // A quiet minute, and it hears at once again.
        now += Duration::from_secs(60);
        for _ in 0..15 { o.due(now); now += Duration::from_millis(5); o.rang(now); assert!(o.due(now)) }
    }
    /// On a new computer nothing was ever told, and the place where Windows writes it down is not there yet.
    #[test]
    fn hears_a_place_that_was_not_there() {
        const NONE: PCWSTR = w!("Software\\Noon checks\\Settings");
        let rings = |w: &Watch| unsafe { WaitForMultipleObjects(&[w.bell], false, 1000) } == WAIT_OBJECT_0;
        unsafe { let _ = RegDeleteTreeW(HKEY_CURRENT_USER, w!("Software\\Noon checks")); }
        assert!(Watch::new(NONE, false).is_none());
        let w = Watch::new(NONE, true).unwrap();
        let mut k = HKEY::default();
        assert!(unsafe { RegCreateKeyExW(HKEY_CURRENT_USER, w!("Software\\Noon checks\\Settings\\Some program"), None, None, REG_OPTION_NON_VOLATILE, KEY_ALL_ACCESS, None, &mut k, None) }.is_ok());
        assert!(rings(&w), "a program that tells something for the first time");
        unsafe { let _ = RegCloseKey(k); let _ = RegDeleteTreeW(HKEY_CURRENT_USER, w!("Software\\Noon checks")); }
    }
}
