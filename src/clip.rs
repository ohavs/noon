//! What was copied, remembered. It is read aside, and written so that only this user on this computer can read it again.
//! Nothing of it stays in memory: the list is opened, changed and put back.
use crate::drop::{bytes, paths, wide};
use crate::gfx::{Pics, Pixels};
use crate::services::{News, Post};
use crate::snap::{bits, lump, open, png_format};
use crate::tools::Mail;
use noon::copies::{self, Copies, Copy, Kind};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Ole::{CF_BITMAP, CF_DIB, CF_HDROP, CF_UNICODETEXT};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::HDROP;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

/// Words longer than this, in bytes, and pictures larger than this, in pixels, are not kept.
const WORDS: usize = 1 << 20;
const DOTS: u64 = 60_000_000;
/// As much of long words as is enough to show and to look through.
const SEEN: usize = 32 << 10;

/// One at a time, in the order things were copied.
static LOCK: Mutex<()> = Mutex::new(());
static WAITS: AtomicBool = AtomicBool::new(false);
static LAST: AtomicU32 = AtomicU32::new(0);

fn folder() -> PathBuf { crate::app::folder().join("copies") }
fn picture(id: u64) -> PathBuf { folder().join(format!("{id}.bin")) }
fn named(n: PCWSTR) -> u32 { unsafe { RegisterClipboardFormatW(n) } }
/// The mark on what we put there ourselves.
pub fn ours() -> u32 { named(w!("Noon")) }
fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }

pub fn crypt(b: &[u8], seal: bool) -> Option<Vec<u8>> {
    unsafe {
        let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr().cast_mut() };
        let mut to = CRYPT_INTEGER_BLOB::default();
        if seal { CryptProtectData(&from, w!("Noon"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) } else { CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) }.ok()?;
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(to.pbData.cast())));
        Some(out)
    }
}
/// How many there are is written in front, so that nothing has to be opened to know it.
fn many() -> usize { std::fs::read(folder().join("list")).ok().and_then(|b| b.first_chunk().map(|n| u32::from_le_bytes(*n) as usize)).unwrap_or(0) }
fn load() -> Copies { std::fs::read(folder().join("list")).ok().and_then(|b| crypt(b.get(4..)?, false)).and_then(|b| Copies::read(&b)).unwrap_or_default() }
fn store(c: &Copies) {
    let dir = folder();
    let _ = std::fs::create_dir_all(&dir);
    if let Some(b) = crypt(&c.write(), true) { crate::app::put(&dir.join("list"), &[&(c.all.len() as u32).to_le_bytes()[..], &b].concat()) }
}
/// A picture is kept as two: a small one to show, and the whole.
fn keep(id: u64, thumb: &[u8], full: &[u8]) {
    let _ = std::fs::create_dir_all(folder());
    if let (Some(t), Some(f)) = (crypt(thumb, true), crypt(full, true)) { let _ = std::fs::write(picture(id), [&(t.len() as u32).to_le_bytes()[..], &t, &f].concat()); }
}
fn small(id: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut f = std::fs::File::open(picture(id)).ok()?;
    let mut n = [0; 4];
    f.read_exact(&mut n).ok()?;
    let mut b = vec![];
    f.take(u32::from_le_bytes(n) as u64).read_to_end(&mut b).ok()?;
    crypt(&b, false)
}
fn whole(id: u64) -> Option<Vec<u8>> { let b = std::fs::read(picture(id)).ok()?; let (n, r) = b.split_first_chunk()?; crypt(r.get(u32::from_le_bytes(*n) as usize..)?, false) }

fn aside(post: Post, f: impl FnOnce(&Post) + Send + 'static) {
    let _ = std::thread::Builder::new().name("copies".into()).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        f(&post);
        CoUninitialize();
    });
}

enum Got { Words(String), Files(Vec<String>), Picture { size: (u32, u32), thumb: Vec<u8>, full: Vec<u8> } }
/// Takes what lies on the clipboard, unless whoever put it there asks to leave it alone: programs that keep passwords do.
fn read() -> Option<Got> {
    unsafe {
        let has = |f: u32| IsClipboardFormatAvailable(f).is_ok();
        if [named(w!("ExcludeClipboardContentFromMonitorProcessing")), named(w!("Clipboard Viewer Ignore")), ours()].into_iter().any(has) { return None }
        if !open(None) { return None }
        let get = |f: u32| GetClipboardData(f).ok().and_then(|h| bytes(HGLOBAL(h.0)));
        let secret = named(w!("CanIncludeInClipboardHistory"));
        let mut raw = None;
        let got = if has(secret) && get(secret).is_some_and(|b| b.iter().take(4).all(|b| *b == 0)) { None }
            else if has(CF_HDROP.0 as u32) { GetClipboardData(CF_HDROP.0 as u32).ok().map(|h| paths(HDROP(h.0))).filter(|p| !p.is_empty()).map(Got::Files) }
            else if has(CF_UNICODETEXT.0 as u32) { get(CF_UNICODETEXT.0 as u32).filter(|b| b.len() <= 2 * WORDS + 16).map(|b| wide(&b)).filter(|t| !t.trim().is_empty() && t.len() <= WORDS).map(Got::Words) }
            else {
                let png = if has(png_format()) { get(png_format()) } else { None };
                if png.is_none() && has(CF_BITMAP.0 as u32) { raw = GetClipboardData(CF_BITMAP.0 as u32).and_then(|h| bits(windows::Win32::Graphics::Gdi::HBITMAP(h.0))).ok() }
                png.map(|full| Got::Picture { size: (0, 0), thumb: vec![], full })
            };
        let _ = CloseClipboard();
        // From here on nobody waits for us.
        let pics = Pics::new().ok()?;
        match got {
            Some(Got::Picture { full, .. }) => {
                let size = pics.size(&full).ok().filter(|s| s.0 as u64 * s.1 as u64 <= DOTS)?;
                Some(Got::Picture { size, thumb: pics.pack(&pics.decode(&full, 360).ok()?).ok()?, full })
            }
            None => {
                let (w, h, data) = raw.filter(|r| r.0 as u64 * r.1 as u64 <= DOTS && r.0 * r.1 > 0)?;
                let (tw, th, t) = noon::raster::shrink(&data, w as usize * 4, (w as usize, h as usize), 360);
                let thumb = pics.pack(&Pixels { w: tw as u32, h: th as u32, data: t }).ok()?;
                Some(Got::Picture { size: (w, h), thumb, full: pics.pack(&Pixels { w, h, data }).ok()? })
            }
            g => g,
        }
    }
}
fn mark(b: &[u8]) -> String { use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); b.hash(&mut h); format!("{:016x}", h.finish()) }

/// Something was copied. Programs often do it in several steps, so a moment later it is read once.
pub fn look(post: Post) {
    if WAITS.swap(true, Relaxed) { return }
    aside(post, |post| {
        std::thread::sleep(Duration::from_millis(60));
        let _one = LOCK.lock();
        WAITS.store(false, Relaxed);
        let n = unsafe { GetClipboardSequenceNumber() };
        if LAST.swap(n, Relaxed) == n { return }
        let Some(got) = read() else { return };
        let mut c = load();
        let (id, gone) = match got {
            Got::Words(t) => c.add(copies::kind(&t), t, (0, 0), now()),
            Got::Files(p) => { let size = (std::path::Path::new(&p[0]).is_dir() as u32, p.len() as u32); c.add(Kind::Files, p.join("\n"), size, now()) }
            Got::Picture { size, thumb, full } => { let r = c.add(Kind::Picture, mark(&full), size, now()); if !picture(r.0).exists() { keep(r.0, &thumb, &full) } r }
        };
        let _ = id;
        for g in gone { let _ = std::fs::remove_file(picture(g)); }
        store(&c);
        post.send(News::Kit(Mail::Copied(c.all.len())));
    });
}
/// Noon starts. `keep`: what was there before stays; or else it goes now.
pub fn start(post: Post, keep: bool) { aside(post, move |post| { let _one = LOCK.lock(); if !keep { let _ = std::fs::remove_dir_all(folder()); } post.send(News::Kit(Mail::Copied(many()))) }) }
/// Nothing is remembered any more.
pub fn forget(post: Post) { start(post, false) }
/// The page is open: everything on it, long words only as far as they matter there.
pub fn show(post: Post) {
    aside(post, |post| {
        let _one = LOCK.lock();
        let pics = Pics::new();
        let all = load().all.into_iter().map(|mut c| {
            if c.text.len() > SEEN { let mut n = SEEN; while !c.text.is_char_boundary(n) { n -= 1 } c.text.truncate(n); c.text.shrink_to_fit() }
            let art = if c.kind == Kind::Picture { small(c.id).and_then(|b| pics.as_ref().ok()?.decode(&b, 360).ok()) } else { None };
            (c, art)
        }).collect();
        post.send(News::Kit(Mail::Clips(all)));
    });
}
/// Changes the list and says that it is another one now.
fn change(post: Post, f: impl FnOnce(&mut Copies) + Send + 'static) {
    aside(post, |post| {
        let _one = LOCK.lock();
        let mut c = load();
        let was: Vec<u64> = c.all.iter().map(|c| c.id).collect();
        f(&mut c);
        for id in was { if !c.all.iter().any(|c| c.id == id) { let _ = std::fs::remove_file(picture(id)); } }
        store(&c);
        post.send(News::Kit(Mail::Copied(c.all.len())));
    });
}
pub fn pin(post: Post, id: u64) { change(post, move |c| { c.pin(id); }) }
/// All but the pinned ones go.
pub fn clear(post: Post) { change(post, |c| c.clear()) }

/// Lays a picture out to be drawn on. The one that is kept stays as it is.
pub fn retouch(post: Post, id: u64, he: bool, scale: f32) {
    aside(post, move |post| {
        let all = { let _one = LOCK.lock(); whole(id) };
        post.send(match all { Some(b) => News::Snap(crate::snap::given(b, he, scale)), None => News::Kit(Mail::Gone) });
    });
}

/// Everything a program may want to take it by. What is not handed over in the end is freed.
struct Heap(Vec<(u32, usize)>);
impl Drop for Heap { fn drop(&mut self) { for h in &self.0 { unsafe { let _ = GlobalFree(Some(HGLOBAL(h.1 as _))); } } } }
impl Heap { fn put(&mut self, kind: u32, b: &[u8]) { if let Ok(h) = lump(b.len(), |o| { o.copy_from_slice(b); Ok(()) }) { self.0.push((kind, h)) } } }
/// Puts one of them on the clipboard again.
fn give(c: &Copy) -> bool {
    let mut all = Heap(vec![]);
    let words = |s: &str| s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
    match c.kind {
        Kind::Files => {
            // How Windows writes a list of files: where the names begin, that they are wide, and the names.
            let there: Vec<&str> = c.text.lines().filter(|p| std::path::Path::new(p).exists()).collect();
            if there.is_empty() { return false }
            let mut b = [20u32, 0, 0, 0, 1].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
            for p in there { b.extend(words(p)) }
            b.extend([0, 0]);
            all.put(CF_HDROP.0 as u32, &b);
            all.put(named(w!("Preferred DropEffect")), &1u32.to_le_bytes());
        }
        Kind::Picture => {
            let Some(b) = whole(c.id) else { return false };
            let Some(p) = Pics::new().ok().and_then(|p| p.decode(&b, u32::MAX).ok()) else { return false };
            all.put(png_format(), &b);
            drop(b);
            let (w, row) = (p.w as usize * 4, (p.w as usize * 3).div_ceil(4) * 4);
            if let Ok(h) = lump(40 + row * p.h as usize, |o| {
                for (i, v) in [40u32, p.w, p.h, 1 | 24 << 16, 0, (row * p.h as usize) as u32, 3780, 3780, 0, 0].iter().enumerate() { o[i * 4..][..4].copy_from_slice(&v.to_le_bytes()) }
                // From the last row to the first, as this format wants it, and on white where one can see through.
                for (to, from) in o[40..].chunks_exact_mut(row).rev().zip(p.data.chunks_exact(w)) { for (a, b) in to.chunks_exact_mut(3).zip(from.chunks_exact(4)) { for i in 0..3 { a[i] = b[i].saturating_add(255 - b[3]) } } }
                Ok(())
            }) { all.0.push((CF_DIB.0 as u32, h)) }
        }
        _ => all.put(CF_UNICODETEXT.0 as u32, &words(&c.text)),
    }
    let n = all.0.len();
    if n == 0 { return false }
    all.put(ours(), &[1]);
    unsafe {
        // Windows wants to know a window of ours for it.
        let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) else { return false };
        let ok = open(Some(h));
        let mut done = 0;
        if ok {
            let _ = EmptyClipboard();
            all.0.retain(|(k, m)| { let gone = SetClipboardData(*k, Some(HANDLE(*m as _))).is_ok(); done += gone as usize; !gone });
            let _ = CloseClipboard();
            // Our own: nothing to look at.
            LAST.store(GetClipboardSequenceNumber(), Relaxed);
        }
        let _ = DestroyWindow(h);
        ok && done > 0
    }
}
/// Puts one on the clipboard and presses Ctrl+V in the window the user writes in.
pub fn paste(post: Post, id: u64, to: isize) {
    aside(post, move |post| {
        let ok = { let _one = LOCK.lock(); load().all.iter().find(|c| c.id == id).is_some_and(give) };
        if ok { if !press(to) { crate::app::log("a copy stays on the clipboard: nobody in front to write it to") } } else { post.send(News::Kit(Mail::Gone)) }
    });
}
fn press(mut to: isize) -> bool {
    let given = Instant::now();
    let held = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) as u16 & 0x8000 != 0 };
    let keys = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, VK_RETURN];
    // While Windows moves the front from one window to another there is a moment with none. Then it is the one that comes.
    let mut front = || unsafe {
        let h = GetForegroundWindow();
        let mut whose = 0;
        if to == 0 && !h.is_invalid() && GetWindowThreadProcessId(h, Some(&mut whose)) != 0 && whose != std::process::id() { to = h.0 as isize }
        to != 0 && h.0 as isize == to
    };
    let t = Instant::now();
    // That window is in front again, and nothing is held that would make another shortcut of it.
    while t.elapsed() < Duration::from_millis(700) && (!front() || keys.iter().any(|k| held(*k))) { std::thread::sleep(Duration::from_millis(8)) }
    // Others look at the clipboard as well when it changes. A program that finds it taken pastes nothing, so they go first.
    std::thread::sleep(Duration::from_millis(130).saturating_sub(given.elapsed()));
    if open(None) { unsafe { let _ = CloseClipboard(); } }
    // Never into another one. It is on the clipboard anyway.
    if !front() { return false }
    let key = |k: VIRTUAL_KEY, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, wScan: unsafe { MapVirtualKeyW(k.0 as u32, MAPVK_VK_TO_VSC) as u16 }, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } };
    let mut all: Vec<INPUT> = keys[1..5].iter().filter(|k| held(**k)).map(|k| key(*k, true)).collect();
    all.extend([key(VK_CONTROL, false), key(VK_V, false), key(VK_V, true), key(VK_CONTROL, true)]);
    unsafe { SendInput(&all, size_of::<INPUT>() as i32) as usize == all.len() }
}
