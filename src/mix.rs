//! The sound of each program, and where all of it goes. A thread of its own, only while its page is open.
use crate::gfx::Pixels;
use crate::services::{News, Post};
use crate::tools::Mail;
use crate::view::kit::{Out, Voice};
use noon::voices::{self, Place};
use std::collections::HashMap;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;
use windows::Win32::Devices::FunctionDiscovery::{PKEY_Device_DeviceDesc, PKEY_DeviceInterface_FriendlyName};
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::Storage::EnhancedStorage::PKEY_FileDescription;
use windows::Win32::System::Com::StructuredStorage::{PropVariantToStringAlloc, PropVariantToUInt32};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{IShellItem2, IShellItemImageFactory, SHCreateItemFromParsingName};
use windows::core::{HRESULT, HSTRING, IUnknown, Interface, PCWSTR, PWSTR, Result};

pub enum Do { Level(String, f32), Mute(String, bool), Out(String) }
/// Lives as long as the page. When this is dropped the thread ends.
pub struct Mix(Sender<Do>);
impl Mix {
    pub fn new(post: Post, he: bool) -> Self {
        let (tx, rx) = channel();
        let _ = std::thread::Builder::new().name("mixer".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            if let Ok(all) = unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) } {
                let mut t = Table { all, he, post, heard: vec![], paths: HashMap::new(), names: HashMap::new(), last: None, sinks: vec![] };
                loop {
                    t.look();
                    match rx.recv_timeout(Duration::from_millis(300)) {
                        Ok(d) => { t.obey(d); while let Ok(d) = rx.try_recv() { t.obey(d) } }
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
            }
            unsafe { CoUninitialize() }
        });
        Self(tx)
    }
    pub fn ask(&self, d: Do) { let _ = self.0.send(d); }
}

struct Table { all: IMMDeviceEnumerator, he: bool, post: Post,
    /// Programs that made sound since the page was opened, in the order they were heard.
    heard: Vec<String>, paths: HashMap<u32, String>, names: HashMap<String, String>, last: Option<(Vec<Voice>, Vec<Out>)>, sinks: Vec<(String, ISimpleAudioVolume)> }
impl Table {
    fn look(&mut self) {
        let (outs, parts) = self.gather().unwrap_or_default();
        for p in parts.iter().filter(|p| p.1) { if !self.heard.contains(&p.0) { self.heard.push(p.0.clone()) } }
        let mut all = vec![];
        for key in self.heard.clone() {
            let mine: Vec<_> = parts.iter().filter(|p| p.0 == key).collect();
            // The one that plays says how loud it is.
            let Some(first) = mine.iter().find(|p| p.1).or(mine.first()) else { continue };
            all.push(Voice { name: self.name(&key), level: first.2, mute: mine.iter().all(|p| p.3), key });
        }
        self.sinks = parts.into_iter().map(|p| (p.0, p.4)).collect();
        let now = Some((all, outs));
        if now != self.last { self.last = now.clone(); if let Some((v, o)) = now { self.post.send(News::Kit(Mail::Voices(v, o))) } }
    }
    /// Every part of every program: whose it is, whether it plays now, how loud, silenced, and the handle to change that.
    #[allow(clippy::type_complexity)]
    fn gather(&mut self) -> Result<(Vec<Out>, Vec<(String, bool, f32, bool, ISimpleAudioVolume)>)> {
        unsafe {
            let main = self.all.GetDefaultAudioEndpoint(eRender, eMultimedia).and_then(|d| d.GetId()).map(text).unwrap_or_default();
            let list = self.all.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            let (mut ids, mut places, mut parts) = (vec![], vec![], vec![]);
            for i in 0..list.GetCount()?.min(24) {
                let Ok(d) = list.Item(i) else { continue };
                ids.push(d.GetId().map(text).unwrap_or_default());
                places.push(place(&d));
                let Ok(s) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).and_then(|m| m.GetSessionEnumerator()) else { continue };
                for i in 0..s.GetCount().unwrap_or(0) {
                    let Ok(c) = s.GetSession(i).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue };
                    let state = c.GetState().unwrap_or(AudioSessionStateExpired);
                    if state == AudioSessionStateExpired { continue }
                    let key = if c.IsSystemSoundsSession() == S_OK { String::new() } else { let pid = c.GetProcessId().unwrap_or(0); self.paths.entry(pid).or_insert_with(|| path(pid)).clone() };
                    if key.is_empty() && c.IsSystemSoundsSession() != S_OK { continue }
                    if let Ok(v) = c.cast::<ISimpleAudioVolume>() { parts.push((key, state == AudioSessionStateActive, v.GetMasterVolume().unwrap_or(1.0), v.GetMute().is_ok_and(|m| m.as_bool()), v)) }
                }
            }
            let outs = ids.into_iter().zip(voices::places(&places, self.he)).map(|(id, (icon, name))| Out { on: id == main, id, icon, name }).collect();
            Ok((outs, parts))
        }
    }
    /// How a program is called. The first time also its picture is sent.
    fn name(&mut self, key: &str) -> String {
        if key.is_empty() { return if self.he { "צלילי Windows" } else { "Windows sounds" }.into() }
        if let Some(n) = self.names.get(key) { return n.clone() }
        let n = called(key);
        self.names.insert(key.into(), n.clone());
        self.post.send(News::Kit(Mail::Sign(key.into(), sign(key))));
        n
    }
    fn obey(&mut self, d: Do) {
        unsafe {
            match d {
                Do::Level(k, v) => for (_, s) in self.sinks.iter().filter(|s| s.0 == k) { let _ = s.SetMasterVolume(v.clamp(0.0, 1.0), std::ptr::null()); if v > 0.0 { let _ = s.SetMute(false, std::ptr::null()); } },
                Do::Mute(k, on) => for (_, s) in self.sinks.iter().filter(|s| s.0 == k) { let _ = s.SetMute(on, std::ptr::null()); },
                Do::Out(id) => if let Err(e) = turn(&id) { crate::app::log(&format!("sound to another place: {e:?}")) },
            }
        }
    }
}
/// How a program calls itself.
fn called(path: &str) -> String { voices::program(&unsafe { SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(path), None).and_then(|i| i.GetString(&PKEY_FileDescription)).map(text).unwrap_or_default() }, path) }
/// The name of a program and its picture.
pub fn face(path: &str) -> (String, Option<Pixels>) { (called(path), sign(path)) }
pub fn with_com(f: impl FnOnce()) { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); f(); CoUninitialize() } }
fn text(p: PWSTR) -> String { unsafe { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0.cast())); s } }
pub fn path(pid: u32) -> String {
    use windows::Win32::System::Threading::*;
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let (mut b, mut n) = ([0u16; 512], 512u32);
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        if ok { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() }
    }
}
fn sign(path: &str) -> Option<Pixels> { unsafe { crate::ears::drawn(&SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(&HSTRING::from(path), None).ok()?) } }
fn place(d: &IMMDevice) -> Place {
    unsafe {
        let s: Option<IPropertyStore> = d.OpenPropertyStore(STGM_READ).ok();
        let words = |k: &PROPERTYKEY| s.as_ref().and_then(|s| s.GetValue(k).and_then(|v| PropVariantToStringAlloc(&v)).ok()).map(text).unwrap_or_default();
        Place { form: s.as_ref().and_then(|s| s.GetValue(&PKEY_AudioEndpoint_FormFactor).and_then(|v| PropVariantToUInt32(&v)).ok()).unwrap_or(10), short: words(&PKEY_Device_DeviceDesc), long: words(&PKEY_DeviceInterface_FriendlyName) }
    }
}

/// Windows has no written down way to choose where sound goes. This is the one its own settings use, the same since Windows 7.
#[windows::core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    unsafe fn mix_format(&self) -> HRESULT;
    unsafe fn device_format(&self) -> HRESULT;
    unsafe fn reset_format(&self) -> HRESULT;
    unsafe fn set_format(&self) -> HRESULT;
    unsafe fn period(&self) -> HRESULT;
    unsafe fn set_period(&self) -> HRESULT;
    unsafe fn share(&self) -> HRESULT;
    unsafe fn set_share(&self) -> HRESULT;
    unsafe fn value(&self) -> HRESULT;
    unsafe fn set_value(&self) -> HRESULT;
    unsafe fn set_main(&self, id: PCWSTR, role: ERole) -> HRESULT;
}
fn turn(id: &str) -> Result<()> {
    unsafe {
        let p: IPolicyConfig = CoCreateInstance(&windows::core::GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9), None, CLSCTX_ALL)?;
        let id = HSTRING::from(id);
        for role in [eConsole, eMultimedia, eCommunications] { p.set_main(PCWSTR(id.as_ptr()), role).ok()? }
        Ok(())
    }
}
