//! How busy the computer is, and which programs weigh the most. A thread that lives only while somebody looks at it.
use crate::second::far;
use crate::services::{News, Post};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::{MIB_IF_ROW2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::core::{BOOL, HSTRING, s, w};

/// The processor in percent, the memory in bytes with how much there is, the disks in bytes and the network in bits for a second.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Sample { pub cpu: f32, pub used: u64, pub all: u64, pub disk: f32, pub net: f32 }
/// A program and how much memory all of its parts take: the file, the name, the bytes.
pub type Heavy = (String, String, u64);
pub enum Mail { Sample(Sample), Heavy(Vec<Heavy>),
    /// What a program is called, and its picture, for the page.
    Face(String, String, Option<crate::gfx::Pixels>) }

/// Until what it returns is dropped, there is something new every second.
pub fn start(post: Post) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let _ = std::thread::Builder::new().name("load".into()).spawn(move || {
        crate::mix::with_com(|| {
            let mut told: Vec<(String, String)> = vec![];
            let mut disks = Disks::new();
            let mut was = Counts::now(&mut disks);
            // The first one soon, so that nobody waits for it.
            let mut wait = 250;
            for i in 0.. {
                match rx.recv_timeout(Duration::from_millis(wait)) { Err(RecvTimeoutError::Timeout) => {} _ => return }
                wait = 1000;
                let now = Counts::now(&mut disks);
                post.send(News::Load(Mail::Sample(now.since(&was))));
                was = now;
                if i % 3 == 0 && let Some(l) = heaviest() {
                    let l = l.into_iter().map(|(path, n)| {
                        let name = told.iter().find(|t| t.0 == path).map(|t| t.1.clone()).unwrap_or_else(|| { let (name, sign) = crate::mix::face(&path); told.push((path.clone(), name.clone())); post.send(News::Load(Mail::Face(path.clone(), name.clone(), sign))); name });
                        (path, name, n)
                    }).collect();
                    post.send(News::Load(Mail::Heavy(l)));
                }
            }
        });
    });
    tx
}
/// How these programs are called and look.
pub fn faces(post: Post, all: Vec<String>) {
    let _ = std::thread::Builder::new().name("load".into()).spawn(move || crate::mix::with_com(|| for p in all { let (name, sign) = crate::mix::face(&p); post.send(News::Load(Mail::Face(p, name, sign))) }));
}

struct Counts { at: std::time::Instant, idle: u64, busy: u64, disk: u64, net: u64 }
impl Counts {
    fn now(disks: &mut Disks) -> Self {
        let mut t = [FILETIME::default(); 3];
        let [i, k, u] = &mut t;
        unsafe { let _ = GetSystemTimes(Some(i), Some(k), Some(u)); }
        let [idle, kernel, user] = t.map(|t| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64);
        // The time of the kernel has the idle time in it.
        Self { at: std::time::Instant::now(), idle, busy: (kernel + user).saturating_sub(idle), disk: disks.moved(), net: net().unwrap_or(0) }
    }
    fn since(&self, o: &Self) -> Sample {
        let s = (self.at - o.at).as_secs_f32().max(0.05);
        let (busy, idle) = (self.busy.saturating_sub(o.busy) as f32, self.idle.saturating_sub(o.idle) as f32);
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe { let _ = GlobalMemoryStatusEx(&mut m); }
        Sample {
            cpu: if busy + idle > 0.0 { busy / (busy + idle) * 100.0 } else { 0.0 },
            used: m.ullTotalPhys - m.ullAvailPhys.min(m.ullTotalPhys), all: m.ullTotalPhys,
            // A disk or a cable that went away takes its count with it.
            disk: self.disk.saturating_sub(o.disk) as f32 / s, net: self.net.saturating_sub(o.net) as f32 * 8.0 / s,
        }
    }
}

/// Everything that went through real network cards, both ways.
fn net() -> Option<u64> {
    unsafe {
        let ask = far::<unsafe extern "system" fn(*mut *mut MIB_IF_TABLE2) -> WIN32_ERROR>(w!("iphlpapi.dll"), s!("GetIfTable2"))?;
        let free = far::<unsafe extern "system" fn(*const core::ffi::c_void)>(w!("iphlpapi.dll"), s!("FreeMibTable"))?;
        let mut t = std::ptr::null_mut();
        if ask(&mut t) != ERROR_SUCCESS || t.is_null() { return None }
        let rows = std::slice::from_raw_parts((&raw const (*t).Table).cast::<MIB_IF_ROW2>(), (*t).NumEntries as usize);
        // The first bit: it is a card, and not something that only looks like one. The second: a filter on top of a card counts the same again.
        let n = rows.iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 3 == 1 && r.OperStatus == IfOperStatusUp).map(|r| r.InOctets.saturating_add(r.OutOctets)).fold(0u64, u64::saturating_add);
        free(t.cast());
        Some(n)
    }
}

/// What the disks tell about themselves to anyone who asks.
#[repr(C)] #[derive(Default)]
struct Told { read: i64, written: i64, times: [i64; 3], counts: [u32; 4], at: i64, number: u32, who: [u16; 8] }
type Control = unsafe extern "system" fn(HANDLE, u32, *const core::ffi::c_void, u32, *mut core::ffi::c_void, u32, *mut u32, *mut core::ffi::c_void) -> BOOL;
struct Disks(Vec<HANDLE>, Option<Control>);
impl Disks {
    fn new() -> Self {
        let ask = unsafe { far::<Control>(w!("kernel32.dll"), s!("DeviceIoControl")) };
        // Opened without the right to read: that is enough for this, and needs no administrator.
        Self((0..8).filter_map(|i| unsafe { CreateFileW(&HSTRING::from(format!("\\\\.\\PhysicalDrive{i}")), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }.ok()).collect(), ask)
    }
    fn moved(&mut self) -> u64 {
        const PERFORMANCE: u32 = 0x70020;
        let Some(ask) = self.1 else { return 0 };
        self.0.iter().map(|h| { let (mut t, mut n) = (Told::default(), 0); if unsafe { ask(*h, PERFORMANCE, std::ptr::null(), 0, (&raw mut t).cast(), size_of::<Told>() as u32, &mut n, std::ptr::null_mut()) }.as_bool() { (t.read.max(0) + t.written.max(0)) as u64 } else { 0 } }).sum()
    }
}
impl Drop for Disks { fn drop(&mut self) { for h in &self.0 { unsafe { let _ = CloseHandle(*h); } } } }

/// The three programs that take the most memory, each with all of its parts.
fn heaviest() -> Option<Vec<(String, u64)>> {
    type Ask = unsafe extern "system" fn(u32, *mut u8, u32, *mut u32) -> i32;
    let ask = unsafe { far::<Ask>(w!("ntdll.dll"), s!("NtQuerySystemInformation")) }?;
    let mut b: Vec<u64> = vec![0; 1 << 16];
    let mut need = 0;
    // There may be more of them by the time it is asked again.
    for _ in 0..5 {
        let r = unsafe { ask(5, b.as_mut_ptr().cast(), (b.len() * 8) as u32, &mut need) };
        if r == 0 { break }
        if r != 0xC000_0004_u32 as i32 { return None }
        b.resize((need as usize / 8 + (1 << 13)).min(1 << 22), 0);
    }
    let bytes = unsafe { std::slice::from_raw_parts(b.as_ptr().cast::<u8>(), b.len() * 8) };
    let num = |at: usize| bytes.get(at..at + 8).map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()));
    // By name: how much altogether, and the largest part, which is asked for its file.
    let mut all: std::collections::HashMap<String, (u64, u64, u64)> = Default::default();
    let mut at = 0;
    loop {
        let (next, mine, len, name, pid) = (num(at) as u32 as usize, num(at + 8), num(at + 0x38) as u16 as usize, num(at + 0x40) as usize, num(at + 0x50));
        let from = name.wrapping_sub(b.as_ptr() as usize);
        if len > 0 && let Some(n) = bytes.get(from..from.wrapping_add(len)) {
            let n = String::from_utf16_lossy(&n.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).to_lowercase();
            let e = all.entry(n).or_default();
            e.0 += mine;
            if mine >= e.1 { (e.1, e.2) = (mine, pid) }
        }
        if next == 0 || at + next + 0x58 > bytes.len() { break }
        at += next;
    }
    let mut all: Vec<_> = all.into_iter().map(|(n, (sum, _, pid))| (n, sum, pid)).filter(|a| a.1 > 20 << 20).collect();
    all.sort_by_key(|a| std::cmp::Reverse(a.1));
    let own = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()).to_lowercase();
    // Parts of Windows itself are not programs one could close.
    Some(all.into_iter().take(30).filter_map(|(n, sum, pid)| { let p = crate::mix::path(pid as u32); let l = p.to_lowercase(); (!p.is_empty() && (!l.starts_with(&own) || n == "explorer.exe")).then_some((p, sum)) }).take(3).collect())
}
