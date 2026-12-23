//! How bright the screens are. Asking a screen may take a tenth of a second, so all of it happens aside, and only for as long as the brightness is being changed.
use crate::services::{News, Post};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HANDLE, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Variant::{VARIANT, VariantToInt32};
use windows::Win32::System::Wmi::*;
use windows::core::{BSTR, GUID, PCWSTR, Result, s, w};

/// Windows says so when the keys of a laptop, or anyone else, change it.
pub const BRIGHT: GUID = GUID::from_u128(0xaded5e82_b909_4619_9949_f5d71dac0bcb);

#[derive(Clone, Copy, Debug)]
pub enum Do { Set(f32), Add(f32) }
/// The way to the screens. Nothing runs until something is asked for, and it ends a few seconds after the last word.
#[derive(Default)]
pub struct Light { tx: Option<Sender<Do>> }
impl Light {
    pub fn ask(&mut self, d: Do, post: &Post) {
        if self.tx.as_ref().is_some_and(|t| t.send(d).is_ok()) { return }
        let ((tx, rx), post) = (channel(), post.clone());
        let _ = tx.send(d);
        let _ = std::thread::Builder::new().name("light".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            {
                let screens = Screens::find();
                let mut v = screens.now();
                if v.is_none() { crate::app::log("brightness: no screen lets us") }
                post.send(News::Light(v));
                while let Ok(d) = rx.recv_timeout(Duration::from_secs(6)) {
                    let mut goal = v;
                    // Only where the finger is now counts, not every step on the way.
                    for d in std::iter::once(d).chain(std::iter::from_fn(|| rx.try_recv().ok())) { goal = goal.map(|g| match d { Do::Set(v) => v, Do::Add(a) => g + a }.clamp(0.0, 1.0)) }
                    if goal != v && let Some(g) = goal { v = goal; post.send(News::Light(v)); screens.set(g) }
                }
            }
            unsafe { CoUninitialize() }
        });
        self.tx = Some(tx);
    }
}

type Get = unsafe extern "system" fn(HANDLE, *mut u32, *mut u32, *mut u32) -> i32;
type Put = unsafe extern "system" fn(HANDLE, u32) -> i32;
/// The screen of the laptop, through Windows, and those on a cable that listen.
struct Screens { own: Option<Own>, far: Vec<(HANDLE, u32, u32, u32)>, dxva: Option<(Put, unsafe extern "system" fn(HANDLE) -> i32)> }
struct Own { service: IWbemServices, path: BSTR, now: f32 }
impl Screens {
    fn find() -> Self {
        let own = Own::find().ok().flatten();
        let mut s = Self { own, far: vec![], dxva: None };
        unsafe {
            // Loaded only now: most of the time nobody needs it.
            let Ok(d) = LoadLibraryW(w!("dxva2.dll")) else { return s };
            #[repr(C, packed(1))]
            struct Physical { h: HANDLE, name: [u16; 128] }
            let (Some(count), Some(list), Some(get), Some(put), Some(end)) = (GetProcAddress(d, s!("GetNumberOfPhysicalMonitorsFromHMONITOR")), GetProcAddress(d, s!("GetPhysicalMonitorsFromHMONITOR")), GetProcAddress(d, s!("GetMonitorBrightness")), GetProcAddress(d, s!("SetMonitorBrightness")), GetProcAddress(d, s!("DestroyPhysicalMonitor"))) else { return s };
            let count: unsafe extern "system" fn(HMONITOR, *mut u32) -> i32 = std::mem::transmute(count);
            let list: unsafe extern "system" fn(HMONITOR, u32, *mut Physical) -> i32 = std::mem::transmute(list);
            let get: Get = std::mem::transmute(get);
            let end: unsafe extern "system" fn(HANDLE) -> i32 = std::mem::transmute(end);
            s.dxva = Some((std::mem::transmute::<_, Put>(put), end));
            unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, p: LPARAM) -> windows::core::BOOL { unsafe { (*(p.0 as *mut Vec<HMONITOR>)).push(m) } true.into() }
            let mut all: Vec<HMONITOR> = vec![];
            let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&raw mut all as isize));
            for m in all {
                let mut n = 0;
                if count(m, &mut n) == 0 || n == 0 || n > 8 { continue }
                let mut ps: Vec<Physical> = (0..n).map(|_| Physical { h: HANDLE::default(), name: [0; 128] }).collect();
                if list(m, n, ps.as_mut_ptr()) == 0 { continue }
                for p in ps {
                    let (mut lo, mut now, mut hi) = (0, 0, 0);
                    // A screen that was busy may miss the first question.
                    let ok = (0..2).any(|i| { if i > 0 { std::thread::sleep(Duration::from_millis(60)) } get(p.h, &mut lo, &mut now, &mut hi) != 0 }) && hi > lo;
                    if ok { s.far.push((p.h, lo, now, hi)) } else { end(p.h); }
                }
            }
        }
        s
    }
    fn now(&self) -> Option<f32> { self.own.as_ref().map(|o| o.now).or(self.far.first().map(|(_, lo, now, hi)| (now.saturating_sub(*lo)) as f32 / (hi - lo) as f32)) }
    fn set(&self, v: f32) {
        if let Some(o) = &self.own && let Err(e) = o.set(v) { crate::app::log(&format!("brightness: {e:?}")) }
        let from = Instant::now();
        if let Some((put, _)) = self.dxva { for (h, lo, _, hi) in &self.far { unsafe { put(*h, lo + ((hi - lo) as f32 * v).round() as u32); } } }
        // Some screens lose their way when asked again too soon.
        if !self.far.is_empty() { std::thread::sleep(Duration::from_millis(45).saturating_sub(from.elapsed())) }
    }
}
impl Drop for Screens { fn drop(&mut self) { if let Some((_, end)) = self.dxva { for f in &self.far { unsafe { end(f.0); } } } } }
impl Own {
    fn find() -> Result<Option<Self>> {
        unsafe {
            let l: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
            let service = l.ConnectServer(&BSTR::from("ROOT\\WMI"), &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None)?;
            CoSetProxyBlanket(&service, 10, 0, PCWSTR::null(), RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE)?;
            let one = |q: &str| -> Result<Option<IWbemClassObject>> {
                let e = service.ExecQuery(&BSTR::from("WQL"), &BSTR::from(q), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None)?;
                let (mut o, mut n) = ([None], 0);
                e.Next(3000, &mut o, &mut n).ok()?;
                Ok(o[0].take())
            };
            let get = |o: &IWbemClassObject, name: PCWSTR| -> Result<VARIANT> { let mut v = VARIANT::default(); o.Get(name, 0, &mut v, None, None)?; Ok(v) };
            let Some(level) = one("SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active=TRUE")? else { return Ok(None) };
            let now = VariantToInt32(&get(&level, w!("CurrentBrightness"))?)? as f32 / 100.0;
            let Some(way) = one("SELECT * FROM WmiMonitorBrightnessMethods WHERE Active=TRUE")? else { return Ok(None) };
            let path = BSTR::try_from(&get(&way, w!("__PATH"))?)?;
            Ok(Some(Self { service, path, now }))
        }
    }
    fn set(&self, v: f32) -> Result<()> {
        unsafe {
            let mut c = None;
            self.service.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), WBEM_GENERIC_FLAG_TYPE(0), None, Some(&mut c), None)?;
            let mut i = None;
            c.ok_or_else(windows::core::Error::empty)?.GetMethod(w!("WmiSetBrightness"), 0, &mut i, std::ptr::null_mut())?;
            let i = i.ok_or_else(windows::core::Error::empty)?.SpawnInstance(0)?;
            i.Put(w!("Timeout"), 0, &VARIANT::from(0i32), 0)?;
            i.Put(w!("Brightness"), 0, &VARIANT::from((v * 100.0).round() as i32 as u8), 0)?;
            self.service.ExecMethod(&self.path, &BSTR::from("WmiSetBrightness"), WBEM_GENERIC_FLAG_TYPE(0), None, &i, None, None)
        }
    }
}
