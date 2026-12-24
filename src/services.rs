//! Everything the notch hears from Windows. Each source only sends messages; nothing here draws.
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status};
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Globalization::*;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTimeAsFileTime};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyState, GetKeyboardLayout, VIRTUAL_KEY, VK_CAPITAL, VK_NUMLOCK};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, implement};

pub const WAKE: u32 = WM_APP + 1;
/// The window that is woken when a message waits. 0 until it exists.
pub static UI: AtomicIsize = AtomicIsize::new(0);
pub fn wake() { let h = UI.load(Ordering::Relaxed); if h != 0 { unsafe { let _ = PostMessageW(Some(HWND(h as _)), WAKE, WPARAM(0), LPARAM(0)); } } }

pub struct Track { pub title: String, pub artist: String, pub playing: bool, pub pos: f32, pub dur: f32, pub art: Option<Vec<u8>>, pub new: bool }
pub enum News { Volume(f32, bool), Device, Music(Option<Track>), Update(crate::update::Found), Snap(crate::snap::Mail), Kit(crate::tools::Mail), Day(crate::day::Mail), Find(crate::scout::Mail), Peer(crate::peer::Mail),
    /// The microphone was silenced or not; the brightness now, if any screen lets us; a message of another program with its picture; who uses the camera; a Bluetooth device.
    Mic(bool), Light(Option<f32>), Toast(noon::toast::Toast, Option<crate::gfx::Pixels>), Uses(Vec<noon::gear::Use>), Blue(crate::ears::Blue),
    /// Everything connected that tells its battery.
    Around(Vec<crate::ears::Near>) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Order { Toggle, Next, Prev, Seek(f32), Look }

#[derive(Clone)]
pub struct Post(pub Sender<News>);
impl Post { pub fn send(&self, n: News) { if self.0.send(n).is_ok() { wake() } } }

// ---------- volume ----------
#[implement(IAudioEndpointVolumeCallback)]
struct OnVolume(Post);
impl IAudioEndpointVolumeCallback_Impl for OnVolume_Impl {
    fn OnNotify(&self, d: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if let Some(d) = unsafe { d.as_ref() } { self.0.send(News::Volume(d.fMasterVolume, d.bMuted.as_bool())) }
        Ok(())
    }
}
#[implement(IAudioEndpointVolumeCallback)]
struct OnMic(Post);
impl IAudioEndpointVolumeCallback_Impl for OnMic_Impl {
    fn OnNotify(&self, d: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if let Some(d) = unsafe { d.as_ref() } { self.0.send(News::Mic(d.bMuted.as_bool())) }
        Ok(())
    }
}
#[implement(IMMNotificationClient)]
struct OnDevice(Post);
impl IMMNotificationClient_Impl for OnDevice_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> { Ok(()) }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if role == eMultimedia { self.0.send(News::Device) }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &windows::Win32::Foundation::PROPERTYKEY) -> Result<()> { Ok(()) }
}
pub struct Audio { all: IMMDeviceEnumerator, on: IAudioEndpointVolumeCallback, _dev: IMMNotificationClient, vol: Option<IAudioEndpointVolume>, meter: Option<IAudioMeterInformation>,
    /// The microphone, only while somebody wants to know about it.
    mic: Option<IAudioEndpointVolume>, on_mic: IAudioEndpointVolumeCallback, ears: bool }
impl Audio {
    pub fn new(post: Post) -> Result<Self> {
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let dev: IMMNotificationClient = OnDevice(post.clone()).into();
            let _ = all.RegisterEndpointNotificationCallback(&dev);
            let mut a = Self { all, on: OnVolume(post.clone()).into(), _dev: dev, vol: None, meter: None, mic: None, on_mic: OnMic(post).into(), ears: false };
            a.follow();
            Ok(a)
        }
    }
    /// Listens to whatever output is the default one now.
    pub fn follow(&mut self) {
        unsafe {
            if let Some(v) = self.vol.take() { let _ = v.UnregisterControlChangeNotify(&self.on); }
            self.meter = None;
            let Ok(d) = self.all.GetDefaultAudioEndpoint(eRender, eMultimedia) else { return };
            self.vol = d.Activate(CLSCTX_ALL, None).ok();
            self.meter = d.Activate(CLSCTX_ALL, None).ok();
            if let Some(v) = &self.vol { let _ = v.RegisterControlChangeNotify(&self.on); }
        }
        self.hear(self.ears);
    }
    /// Listens to whether the microphone is silenced, or stops to.
    pub fn hear(&mut self, on: bool) {
        self.ears = on;
        unsafe {
            if let Some(v) = self.mic.take() { let _ = v.UnregisterControlChangeNotify(&self.on_mic); }
            if on { self.mic = self.all.GetDefaultAudioEndpoint(eCapture, eMultimedia).ok().and_then(|d| d.Activate(CLSCTX_ALL, None).ok()); }
            if let Some(v) = &self.mic { let _ = v.RegisterControlChangeNotify(&self.on_mic); }
        }
    }
    pub fn hears(&self) -> bool { self.ears }
    /// Whether the microphone is silenced. None: there is no microphone.
    pub fn hushed(&self) -> Option<bool> { unsafe { self.mic.as_ref()?.GetMute().ok().map(|b| b.as_bool()) } }
    /// Silences every microphone, or none, for all programs.
    pub fn hush(&self, on: bool) {
        unsafe {
            let Ok(all) = self.all.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) else { return };
            for i in 0..all.GetCount().unwrap_or(0) { if let Ok(v) = all.Item(i).and_then(|d| d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)) { let _ = v.SetMute(on, std::ptr::null()); } }
        }
    }
    pub fn level(&self) -> Option<(f32, bool)> { let v = self.vol.as_ref()?; unsafe { Some((v.GetMasterVolumeLevelScalar().ok()?, v.GetMute().ok()?.as_bool())) } }
    pub fn set(&self, to: f32) {
        if let Some(v) = &self.vol { unsafe { let _ = v.SetMasterVolumeLevelScalar(to.clamp(0.0, 1.0), std::ptr::null()); if to > 0.0 { let _ = v.SetMute(false, std::ptr::null()); } } }
    }
    /// How loud it is right now, 0..1.
    pub fn loud(&self) -> f32 { self.meter.as_ref().and_then(|m| unsafe { m.GetPeakValue().ok() }).unwrap_or(0.0) }
}

// ---------- music, from any player Windows knows ----------
const TICKS: f64 = 10_000_000.0;
pub fn music(post: Post) -> Sender<Order> {
    let (tx, rx) = channel();
    let me = tx.clone();
    let _ = std::thread::Builder::new().name("music".into()).spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        if follow(&post, &rx, me).is_err() { post.send(News::Music(None)) }
    });
    tx
}
struct Watch { s: Session, id: String, tokens: (Option<i64>, Option<i64>, Option<i64>) }
impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(t) = self.tokens.0 { let _ = self.s.RemoveMediaPropertiesChanged(t); }
        if let Some(t) = self.tokens.1 { let _ = self.s.RemovePlaybackInfoChanged(t); }
        if let Some(t) = self.tokens.2 { let _ = self.s.RemoveTimelinePropertiesChanged(t); }
    }
}
fn follow(post: &Post, rx: &Receiver<Order>, me: Sender<Order>) -> Result<()> {
    let man = Manager::RequestAsync()?.join()?;
    let look = |tx: &Sender<Order>| { let tx = tx.clone(); move || { let _ = tx.send(Order::Look); } };
    let f = look(&me);
    let _a = man.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| { f(); Ok(()) }))?;
    let f = look(&me);
    let _b = man.SessionsChanged(&TypedEventHandler::new(move |_, _| { f(); Ok(()) }))?;
    let mut now: Option<Watch> = None;
    let mut last = (String::new(), String::new(), String::new());
    let mut art_tries = 0;
    let mut had = true;
    loop {
        // The one that plays wins; otherwise the one Windows points at.
        let mut best = man.GetCurrentSession().ok();
        if let Ok(all) = man.GetSessions() {
            let playing = |s: &Session| s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).is_ok_and(|p| p == Status::Playing);
            if !best.as_ref().is_some_and(playing) && let Some(s) = all.into_iter().find(playing) { best = Some(s) }
        }
        let id = best.as_ref().and_then(|s| s.SourceAppUserModelId().ok()).map(|h| h.to_string_lossy()).unwrap_or_default();
        match &best {
            None => now = None,
            Some(s) if now.as_ref().is_none_or(|w| w.id != id || w.s != *s) => {
                let (a, b, c) = (look(&me), look(&me), look(&me));
                now = Some(Watch {
                    tokens: (s.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| { a(); Ok(()) })).ok(), s.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| { b(); Ok(()) })).ok(), s.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| { c(); Ok(()) })).ok()),
                    s: s.clone(), id: id.clone(),
                });
            }
            _ => {}
        }
        let track = now.as_ref().and_then(|w| read(&w.s, &id, &mut last, &mut art_tries).ok().flatten());
        let missing_art = track.is_some() && art_tries > 0;
        if track.is_some() || had { had = track.is_some(); post.send(News::Music(track)) }
        // Sleep until something happens. Players often send the picture a moment after the name.
        let mut order = if missing_art { rx.recv_timeout(Duration::from_millis(600)) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        loop {
            match order {
                Ok(o) => if let Some(w) = &now { obey(&w.s, o) },
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
            // Events come in bursts: take them all, then look once.
            order = rx.recv_timeout(Duration::from_millis(30));
            if order == Err(RecvTimeoutError::Timeout) { break }
        }
    }
}
fn obey(s: &Session, o: Order) {
    let _ = match o {
        Order::Toggle => s.TryTogglePlayPauseAsync(), Order::Next => s.TrySkipNextAsync(), Order::Prev => s.TrySkipPreviousAsync(),
        Order::Seek(f) => match s.GetTimelineProperties().and_then(|t| Ok((t.StartTime()?.duration, t.EndTime()?.duration))) { Ok((a, b)) => s.TryChangePlaybackPositionAsync(a + ((b - a) as f64 * f as f64) as i64), Err(_) => return },
        Order::Look => return,
    };
}
fn read(s: &Session, id: &str, last: &mut (String, String, String), tries: &mut u8) -> Result<Option<Track>> {
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let (title, artist) = (p.Title()?.to_string_lossy(), p.Artist()?.to_string_lossy());
    if title.trim().is_empty() { return Ok(None) }
    let status = s.GetPlaybackInfo()?.PlaybackStatus()?;
    if status == Status::Closed || status == Status::Stopped { return Ok(None) }
    let playing = status == Status::Playing;
    let t = s.GetTimelineProperties()?;
    let (start, end) = (t.StartTime()?.duration as f64 / TICKS, t.EndTime()?.duration as f64 / TICKS);
    let mut pos = t.Position()?.duration as f64 / TICKS - start;
    let upd = t.LastUpdatedTime()?.universal_time;
    if playing && upd > 0 {
        let ft = unsafe { GetSystemTimeAsFileTime() };
        let ago = ((((ft.dwHighDateTime as i64) << 32) | ft.dwLowDateTime as i64) - upd) as f64 / TICKS;
        if (0.0..36000.0).contains(&ago) { pos += ago }
    }
    let dur = (end - start).max(0.0);
    let key = (id.to_string(), title.clone(), artist.clone());
    let new = *last != key;
    if new { *last = key; *tries = 6 }
    let mut art = None;
    if *tries > 0 {
        art = p.Thumbnail().ok().and_then(|r| picture(&r).ok()).filter(|b| b.len() > 64);
        *tries = if art.is_some() { 0 } else { *tries - 1 };
    }
    Ok(Some(Track { title, artist, playing, pos: if dur > 0.0 { pos.clamp(0.0, dur) } else { pos.max(0.0) } as f32, dur: dur as f32, art, new }))
}
fn picture(r: &windows::Storage::Streams::IRandomAccessStreamReference) -> Result<Vec<u8>> {
    let s = r.OpenReadAsync()?.join()?;
    let n = (s.Size()? as u32).min(12_000_000);
    let d = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
    let n = d.LoadAsync(n)?.join()?;
    let mut v = vec![0; n as usize];
    d.ReadBytes(&mut v)?;
    Ok(v)
}

/// Puts words on the clipboard. A code is a `secret`: it is kept out of what Windows remembers of it.
pub fn copy(h: HWND, text: &str, secret: bool) -> bool {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    use windows::core::w;
    let put = |kind: u32, bytes: &[u8]| unsafe {
        let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, bytes.len()) else { return false };
        let p = GlobalLock(m);
        if p.is_null() { return false }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p.cast(), bytes.len());
        let _ = GlobalUnlock(m);
        SetClipboardData(kind, Some(HANDLE(m.0))).is_ok()
    };
    unsafe {
        // Another program may hold it for a moment.
        if !(0..5).any(|i| { if i > 0 { std::thread::sleep(Duration::from_millis(8)) } OpenClipboard(Some(h)).is_ok() }) { return false }
        let _ = EmptyClipboard();
        let ok = put(13, &text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>());
        if secret { for n in [w!("CanIncludeInClipboardHistory"), w!("CanUploadToCloudClipboard")] { put(RegisterClipboardFormatW(n), &[0; 4]); } }
        let _ = CloseClipboard();
        ok
    }
}

// ---------- small questions ----------
/// Memory only this program uses, in bytes: what Task Manager shows, and all of it including what Windows put aside.
pub fn memory() -> (usize, usize) {
    use windows::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
    unsafe {
        let mut m = PROCESS_MEMORY_COUNTERS_EX2 { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
        if K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut m).cast(), m.cb).as_bool() && m.PrivateWorkingSetSize > 0 { return (m.PrivateWorkingSetSize, m.PrivateUsage) }
        // Before Windows 10 22H2 the first of the two is not told.
        let mut m = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
        let _ = K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut m).cast(), m.cb);
        (m.WorkingSetSize, m.PrivateUsage)
    }
}
/// Names of the graphics drivers Windows loaded into this program. They are what makes memory jump.
pub fn drivers() -> Vec<String> {
    use windows::Win32::{Foundation::HMODULE, System::{ProcessStatus::*, Threading::GetCurrentProcess}};
    unsafe {
        let (mut all, mut n) = ([HMODULE::default(); 512], 0u32);
        if !K32EnumProcessModules(GetCurrentProcess(), all.as_mut_ptr(), size_of_val(&all) as u32, &mut n).as_bool() { return vec![] }
        all.iter().take(n as usize / size_of::<HMODULE>()).filter_map(|m| {
            let mut b = [0u16; 400];
            let len = K32GetModuleFileNameExW(Some(GetCurrentProcess()), Some(*m), &mut b) as usize;
            let path = String::from_utf16_lossy(&b[..len]).to_lowercase();
            path.contains("driverstore").then(|| path.rsplit('\\').next().unwrap_or("").to_string())
        }).collect()
    }
}
/// Going to rest: whatever was needed only for the start or for the last movement goes back to Windows.
pub fn trim() {
    use windows::Win32::System::{Memory::*, ProcessStatus::K32EmptyWorkingSet, Threading::GetCurrentProcess};
    unsafe { if let Ok(h) = GetProcessHeap() { HeapCompact(h, HEAP_FLAGS(0)); } let _ = K32EmptyWorkingSet(GetCurrentProcess()); }
}
/// Percent and whether it charges. None on a computer without a battery.
pub fn battery() -> Option<(u8, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()? }
    (s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then_some((s.BatteryLifePercent, s.ACLineStatus == 1))
}
/// Keyboard language of the window in front.
pub fn keyboard() -> Option<u16> {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() { return None }
        let l = GetKeyboardLayout(GetWindowThreadProcessId(h, None)).0 as usize as u32 as u16;
        (l != 0).then_some(l)
    }
}
/// Whether Caps Lock and Num Lock are on. Only their lamps: which other keys are pressed is never looked at.
/// Windows tells a thread in the background what they were when it last had the keyboard, so a new one is asked, which starts with the truth.
pub fn locks() -> Option<(bool, bool)> {
    let on = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) & 1 != 0 };
    std::thread::Builder::new().stack_size(64 << 10).spawn(move || (on(VK_CAPITAL), on(VK_NUMLOCK))).ok()?.join().ok()
}
/// Whether one of them was pressed since the last time this was asked.
pub fn locked() -> bool { [VK_CAPITAL, VK_NUMLOCK].iter().fold(false, |a, k| unsafe { GetAsyncKeyState(k.0 as i32) != 0 } || a) }
fn locale(id: u16, what: u32) -> String {
    let mut b = [0u16; 80];
    let n = unsafe { GetLocaleInfoW(id as u32, what, Some(&mut b)) };
    String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize])
}
/// The language's own name for itself: עברית, English.
pub fn language(id: u16) -> String {
    let n = locale(id, LOCALE_SNATIVELANGUAGENAME);
    let mut c = n.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The words that were copied last.
pub fn pasted(h: HWND) -> Option<String> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    unsafe {
        if !(0..5).any(|i| { if i > 0 { std::thread::sleep(Duration::from_millis(8)) } OpenClipboard(Some(h)).is_ok() }) { return None }
        let s = GetClipboardData(13).ok().and_then(|m| {
            let m = HGLOBAL(m.0);
            let p = GlobalLock(m) as *const u16;
            if p.is_null() { return None }
            let n = (0..(GlobalSize(m) / 2).min(8000)).take_while(|i| *p.add(*i) != 0).count();
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            let _ = GlobalUnlock(m);
            Some(s)
        });
        let _ = CloseClipboard();
        s
    }
}

pub struct Now { pub h: u16, pub m: u16, pub s: u16, pub ms: u16, pub y: i32, pub mo: u16, pub d: u16 }
pub fn now() -> Now { let t = unsafe { GetLocalTime() }; Now { h: t.wHour, m: t.wMinute, s: t.wSecond, ms: t.wMilliseconds, y: t.wYear as i32, mo: t.wMonth, d: t.wDay } }
