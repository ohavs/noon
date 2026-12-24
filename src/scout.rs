//! The second, short Noon behind the search: it knows the programs, their pictures, and asks the index that Windows keeps for files.
//! It ends as soon as the search closes, so nothing of what Windows loads for all this stays with the first one.
use crate::app::log;
use crate::gfx::Pixels;
use crate::services::{News, Post};
use noon::find;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Search::*;
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::UI::Shell::*;
use windows::core::{GUID, HSTRING, Interface, PWSTR, Result, w};

/// A program: its name, how Windows calls it, and how much it is used.
#[derive(Clone, Debug, PartialEq)]
pub struct Program { pub name: String, pub key: String, pub worth: u32 }
/// What comes back. Each says of which second Noon it is: one that ended may still have something on its way.
pub enum Mail { Programs(u32, Vec<Program>), Sign(u32, u16, Option<Pixels>),
    /// The files that go with a question: where they are, and whether each is a folder.
    Files(u32, u32, Vec<(String, bool)>) }

// ---------- the first one ----------
pub struct Scout { child: Option<Child>, to: ChildStdin, pub id: u32 }
impl Scout {
    pub fn start(post: Post, id: u32) -> std::io::Result<Self> {
        let mut c = Command::new(std::env::current_exe()?).arg("--find").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let (to, from) = (c.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?, c.stdout.take().ok_or(std::io::ErrorKind::BrokenPipe)?);
        std::thread::Builder::new().name("search".into()).spawn(move || { let mut r = BufReader::new(from); while let Some(m) = read(&mut r, id) { post.send(News::Find(m)) } })?;
        Ok(Self { child: Some(c), to, id })
    }
    fn say(&mut self, s: String) { let _ = self.to.write_all(s.as_bytes()).and_then(|_| self.to.flush()); }
    pub fn sign(&mut self, i: u16) { self.say(format!("s {i}\n")) }
    pub fn files(&mut self, n: u32, q: &str) { self.say(format!("f {n} {}\n", q.replace(['\n', '\r'], " "))) }
}
impl Drop for Scout { fn drop(&mut self) { if let Some(mut c) = self.child.take() { let _ = c.kill(); let _ = std::thread::Builder::new().spawn(move || c.wait()); } } }
fn read(r: &mut impl Read, id: u32) -> Option<Mail> {
    let mut head = [0u8; 5];
    r.read_exact(&mut head).ok()?;
    let n = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
    if n > 16 << 20 { return None }
    let mut b = vec![0; n];
    r.read_exact(&mut b).ok()?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    Some(match head[0] {
        b'P' => Mail::Programs(id, text(&b).lines().filter_map(|l| { let mut p = l.splitn(3, '\t'); Some(Program { worth: p.next()?.parse().ok()?, key: p.next()?.into(), name: p.next()?.into() }) }).collect()),
        b'S' => {
            let v = |i: usize| b.get(i * 2..i * 2 + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
            let (i, w, h) = (v(0)?, v(1)? as u32, v(2)? as u32);
            let data = b.split_off(6);
            Mail::Sign(id, i, (w > 0 && data.len() == (w * h * 4) as usize).then_some(Pixels { w, h, data }))
        }
        b'F' => { let t = text(&b); let mut l = t.lines(); Mail::Files(id, l.next()?.parse().ok()?, l.filter_map(|l| l.split_once('\t').map(|(d, p)| (p.to_string(), d == "d"))).collect()) }
        _ => return None,
    })
}

// ---------- the second one ----------
fn tell(kind: u8, b: &[&[u8]]) {
    let mut o = std::io::stdout().lock();
    let mut all = vec![kind];
    all.extend((b.iter().map(|b| b.len()).sum::<usize>() as u32).to_le_bytes());
    for b in b { all.extend(*b) }
    // Nobody listens any more.
    if o.write_all(&all).and_then(|_| o.flush()).is_err() { std::process::exit(0) }
}
pub fn work() {
    let (signs, wanted) = channel::<u16>();
    let (asks, asked) = channel::<(u32, String)>();
    // What is asked is read aside, and with its end this one ends at once, whatever it is doing.
    std::thread::spawn(move || {
        for l in std::io::stdin().lock().lines().map_while(|l| l.ok()) {
            match l.split_once(' ') {
                Some(("s", i)) => if let Ok(i) = i.parse() { let _ = signs.send(i); },
                Some(("f", q)) => if let Some((n, q)) = q.split_once(' ') && let Ok(n) = n.parse() { let _ = asks.send((n, q.into())); },
                _ => {}
            }
        }
        std::process::exit(0)
    });
    std::thread::spawn(move || files(asked));
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    let all = programs().unwrap_or_else(|e| { log(&format!("search: programs: {e:?}")); vec![] });
    let used = used();
    let n = |k: &str| used.iter().filter(|u| u.0.eq_ignore_ascii_case(k)).map(|u| u.1).max().unwrap_or(0);
    #[cfg(debug_assertions)]
    let all = if all.is_empty() { return pretend(wanted) } else { all };
    tell(b'P', &[all.iter().map(|a| format!("{}\t{}\t{}\n", n(&a.1), a.1, a.0)).collect::<String>().as_bytes()]);
    for i in wanted {
        let p = all.get(i as usize).and_then(|a| crate::ears::drawn(&a.2.cast().ok()?)).filter(|p| p.w <= 256 && p.h <= 256);
        let h: Vec<u8> = [i, p.as_ref().map_or(0, |p| p.w as u16), p.as_ref().map_or(0, |p| p.h as u16)].iter().flat_map(|v| v.to_le_bytes()).collect();
        tell(b'S', &[&h, p.as_ref().map_or(&[], |p| &p.data)]);
    }
}
/// Where there is no such list, to look at the page.
#[cfg(debug_assertions)]
fn pretend(wanted: Receiver<u16>) {
    let all = ["Spotify", "Google Chrome", "WhatsApp", "Adobe Photoshop 2026", "Word", "Excel", "Discord", "Steam", "Visual Studio Code", "Calculator", "Notepad", "Snipping Tool"];
    tell(b'P', &[all.iter().enumerate().map(|(i, a)| format!("{}\t{a}\t{a}\n", 100 - i)).collect::<String>().as_bytes()]);
    for i in wanted { tell(b'S', &[&[i, 0, 0].iter().flat_map(|v: &u16| v.to_le_bytes()).collect::<Vec<u8>>()]) }
}
unsafe fn word(s: PWSTR) -> String { unsafe { let t = s.to_string().unwrap_or_default(); CoTaskMemFree(Some(s.0.cast())); t } }
/// Every program in the menu of Windows: its name, how it is called, and the thing itself.
fn programs() -> Result<Vec<(String, String, IShellItem)>> {
    unsafe {
        let f: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let e: IEnumShellItems = f.BindToHandler(None, &BHID_EnumItems)?;
        let mut all = vec![];
        loop {
            let (mut some, mut n) = ([const { None }; 32], 0u32);
            let r = e.Next(&mut some, Some(&mut n));
            for i in some.into_iter().flatten() {
                let (Ok(name), Ok(key)) = (i.GetDisplayName(SIGDN_NORMALDISPLAY), i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)) else { continue };
                let (name, key) = (word(name).replace(['\t', '\n', '\r'], " "), word(key));
                if !name.is_empty() && !key.contains(['\t', '\n', '\r']) && !find::aside(&name) { all.push((name, key, i)) }
            }
            if r.is_err() || n == 0 || all.len() > 4000 { return Ok(all) }
        }
    }
}
/// What Windows itself noted about how often programs are used. Empty when it was told not to.
fn used() -> Vec<(String, u32)> {
    let mut all = vec![];
    unsafe {
        let now = { let t = GetSystemTimeAsFileTime(); (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64 };
        for of in ["{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}", "{F4E57C4B-2036-45F0-A9AB-443BCFE33D9F}"] {
            let mut k = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(format!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\UserAssist\\{of}\\Count")), None, KEY_READ, &mut k).is_err() { continue }
            for i in 0..5000 {
                let (mut name, mut n, mut b, mut l) = ([0u16; 1024], 1024u32, [0u8; 128], 128u32);
                let r = RegEnumValueW(k, i, Some(PWSTR(name.as_mut_ptr())), &mut n, None, None, Some(b.as_mut_ptr()), Some(&mut l));
                if r.is_err() { if r == windows::Win32::Foundation::ERROR_MORE_DATA { continue } break }
                if l < 68 { continue }
                let v = |at: usize| u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
                let last = FILETIME { dwLowDateTime: v(60), dwHighDateTime: v(64) };
                let last = (last.dwHighDateTime as u64) << 32 | last.dwLowDateTime as u64;
                if last == 0 { continue }
                all.push((find::turned(&String::from_utf16_lossy(&name[..n as usize])), find::worth(v(4), v(12) / 60_000, now.saturating_sub(last) as f32 / 864e9)));
            }
            let _ = RegCloseKey(k);
        }
    }
    all
}

/// Answers questions about files, always the newest one.
fn files(asked: Receiver<(u32, String)>) {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    let mut index = None;
    let mut told = false;
    while let Ok(mut q) = asked.recv() {
        while let Ok(n) = asked.try_recv() { q = n }
        let mut all: Vec<String> = vec![];
        // First names with words that begin like this. Only when there are few, also those that have it inside.
        for part in [false, true] {
            let Some(s) = find::query(&q.1, part) else { break };
            if index.is_none() { index = Index::open().map_err(|e| if !std::mem::replace(&mut told, true) { log(&format!("search: files: {e:?}")) }).ok() }
            let Some(i) = &index else { break };
            match i.ask(&s) { Ok(f) => for p in f { if !all.contains(&p) { all.push(p) } }, Err(e) => { if !std::mem::replace(&mut told, true) { log(&format!("search: files: {e:?}")) } index = None; break } }
            if all.len() > 4 { break }
        }
        let mut s = format!("{}\n", q.0);
        for p in all.iter().filter(|p| !find::dull(p) && !p.contains(['\n', '\r'])).take(12) { if let Ok(m) = std::fs::metadata(p) { s += &format!("{}\t{p}\n", if m.is_dir() { "d" } else { "f" }) } }
        tell(b'F', &[s.as_bytes()]);
    }
}
/// The index of Windows, as a place that can be asked.
struct Index(IDBCreateCommand);
const COLLATOR: GUID = GUID::from_u128(0x9E175B8B_F52A_11D8_B9A5_505054503030);
const PLAIN: GUID = GUID::from_u128(0xC8B521FB_5CF3_11CE_ADE5_00AA0044773D);
/// The longest path that is read, in letters.
const LONG: usize = 1024;
impl Index {
    fn open() -> Result<Self> {
        unsafe {
            let d: IDBInitialize = CoCreateInstance(&COLLATOR, None, CLSCTX_INPROC_SERVER)?;
            d.Initialize()?;
            Ok(Self(d.cast::<IDBCreateSession>()?.CreateSession(None, &IDBCreateCommand::IID)?.cast()?))
        }
    }
    fn ask(&self, q: &str) -> Result<Vec<String>> {
        unsafe {
            let c: ICommandText = self.0.CreateCommand(None, &ICommandText::IID)?.cast()?;
            c.SetCommandText(&PLAIN, &HSTRING::from(q))?;
            let mut rows = None;
            c.Execute(None, &IRowset::IID, None, None, Some(&mut rows))?;
            let Some(rows) = rows else { return Ok(vec![]) };
            let (rows, a): (IRowset, IAccessor) = (rows.cast()?, rows.cast()?);
            // One row: whether it is there, then the words.
            let bind = DBBINDING { iOrdinal: 1, obValue: 8, obStatus: 0, dwPart: (DBPART_VALUE.0 | DBPART_STATUS.0) as u32, cbMaxLen: LONG * 2, wType: DBTYPE_WSTR.0 as u16, ..Default::default() };
            let mut h = HACCESSOR::default();
            a.CreateAccessor(DBACCESSOR_ROWDATA.0 as u32, 1, &bind, 0, &mut h, None)?;
            let mut all = vec![];
            loop {
                let (mut n, mut at) = (0usize, [std::ptr::null_mut::<usize>(); 16]);
                let r = rows.GetNextRows(0, 0, &mut n, &mut at);
                if n == 0 || at[0].is_null() { break }
                let these = std::slice::from_raw_parts(at[0], n);
                for row in these {
                    let mut b = vec![0u64; 1 + LONG / 4];
                    if rows.GetData(*row, h, b.as_mut_ptr().cast()).is_ok() && b[0] as u32 == 0 {
                        let s = std::slice::from_raw_parts(b.as_ptr().add(1).cast::<u16>(), LONG);
                        all.push(String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(0)]));
                    }
                }
                let _ = rows.ReleaseRows(n, at[0], std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut());
                CoTaskMemFree(Some(at[0].cast()));
                if r.is_err() { break }
            }
            let _ = a.ReleaseAccessor(h, None);
            all.retain(|p| !p.is_empty());
            Ok(all)
        }
    }
}
/// Opens a file, a folder or a page of Windows' settings.
pub fn open(what: String) {
    let _ = std::thread::Builder::new().name("open".into()).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL);
        CoUninitialize();
    });
}
